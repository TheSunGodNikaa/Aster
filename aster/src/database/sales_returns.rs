use super::{Database, validate_transaction_date};
use rusqlite::{Connection, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

pub(super) const MIGRATION: &str = include_str!("sales_returns.sql");

use super::purchase_returns::{
    PurchaseReturnDraft, ReturnLine, ReturnPreview, ReturnPurchase, ReturnRecord, check_batch_date,
    err, latest,
};
fn read_lines(c: &Connection, purchase: i64) -> Result<Vec<ReturnLine>, String> {
    let mut s = c.prepare("SELECT src.source_id,i.product_name_snap,src.batch_no_snap,src.batch_id,
        src.qty-COALESCE(bt.qty,0),src.free-COALESCE(bt.free,0),
        b.qty_on_hand_milli,b.free_qty_on_hand_milli,i.quantity_milli,COALESCE(t.qty,0),
        i.taxable_paise,i.cgst_paise,i.sgst_paise,i.igst_paise,
        COALESCE(t.taxable,0),COALESCE(t.cgst,0),COALESCE(t.sgst,0),COALESCE(t.igst,0),i.id
        FROM sales_invoice_items i JOIN sales_return_sources src ON src.item_id=i.id JOIN batches b ON b.id=src.batch_id LEFT JOIN sales_return_batch_totals bt ON bt.item_id=i.id AND bt.batch_id=b.id
        LEFT JOIN sales_return_line_totals t ON t.item_id=i.id WHERE i.invoice_id=?1 ORDER BY i.line_no").map_err(err)?;
    let rows = s
        .query_map([purchase], |r| {
            Ok(ReturnLine {
                id: r.get(0)?,
                name: r.get(1)?,
                batch: r.get(2)?,
                batch_id: r.get(3)?,
                item_id: r.get(18)?,
                remaining: r.get(4)?,
                free: r.get(5)?,
                stock: r.get(6)?,
                free_stock: r.get(7)?,
                original: r.get(8)?,
                prior: r.get(9)?,
                original_amounts: [r.get(10)?, r.get(11)?, r.get(12)?, r.get(13)?],
                prior_amounts: [r.get(14)?, r.get(15)?, r.get(16)?, r.get(17)?],
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}
fn preview(c: &Connection, year: i32, d: &PurchaseReturnDraft) -> Result<ReturnPreview, String> {
    validate_transaction_date(year, &d.date, "Return date")?;
    if d.reason.trim().is_empty() || d.lines.is_empty() {
        return Err("Enter a reason and at least one return quantity.".into());
    }
    let date: String = c
        .query_row(
            "SELECT invoice_date FROM sales_invoices WHERE id=?1 AND status='posted'",
            [d.purchase_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if d.date < date {
        return Err("Return date cannot precede the original invoice.".into());
    }
    let original = read_lines(c, d.purchase_id)?;
    let mut seen = HashSet::new();
    let mut by_item = HashMap::<i64, (i64, [i64; 4])>::new();
    let mut result = ReturnPreview {
        round_off: 0,
        amounts: [0; 4],
        lines: Vec::new(),
        snapshots: Vec::new(),
    };
    for &(id, q, f) in &d.lines {
        let l = original
            .iter()
            .find(|l| l.id == id)
            .ok_or("Invalid original invoice line.")?;
        if !seen.insert(id) || q < 0 || f < 0 || (q == 0 && f == 0) || q > l.remaining || f > l.free
        {
            return Err(format!(
                "{}: quantities exceed the available original invoice quantities.",
                l.name
            ));
        }
        check_batch_date(c, l.batch_id, &d.date)?;
        // One sold line can span multiple batches. Round once cumulatively per invoice line.
        let (prior, credited) = by_item
            .entry(l.item_id)
            .or_insert((l.prior, l.prior_amounts));
        *prior = prior.checked_add(q).ok_or("Quantity overflow.")?;
        if *prior > l.original {
            return Err("Quantity exceeds the original invoice.".into());
        }
        let mut a = [0; 4];
        if q > 0 {
            for n in 0..4 {
                let denom = i128::from(l.original);
                if denom <= 0 {
                    return Err("Invalid original quantity.".into());
                }
                let cumulative =
                    (i128::from(l.original_amounts[n]) * i128::from(*prior) + denom / 2) / denom;
                a[n] = i64::try_from(cumulative - i128::from(credited[n]))
                    .map_err(|_| "Credit overflow.")?;
                credited[n] += a[n];
                if a[n] < 0 {
                    return Err("Return rounding conflict.".into());
                }
                result.amounts[n] = result.amounts[n]
                    .checked_add(a[n])
                    .ok_or("Credit overflow.")?;
            }
        }
        result.lines.push((id, q, f, a));
        result
            .snapshots
            .push((id, l.remaining, l.free, l.stock, l.free_stock));
    }
    result
        .amounts
        .iter()
        .try_fold(0i64, |acc, &v| acc.checked_add(v))
        .ok_or("Credit overflow.")?;
    // Allocate the original whole-rupee invoice rounding across successive notes.
    let (gross,net,previous,paid):(i64,i64,i64,i64)=c.query_row("SELECT taxable_paise+cgst_paise+sgst_paise+igst_paise,total_paise,COALESCE((SELECT SUM(taxable+cgst+sgst+igst) FROM sales_returns WHERE invoice_id=s.id AND reversed_date IS NULL),0),COALESCE((SELECT total FROM sales_return_totals WHERE invoice_id=s.id),0) FROM sales_invoices s WHERE id=?1",[d.purchase_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(err)?;
    let exact = result.total();
    let cumulative = previous.checked_add(exact).ok_or("Credit overflow.")?;
    if cumulative > gross {
        return Err("Credit exceeds invoice value.".into());
    }
    if gross > 0 {
        let target =
            ((cumulative as i128 * net as i128 + gross as i128 / 2) / gross as i128) as i64;
        if target < paid {
            return Err("Invalid prior credits.".into());
        }
        result.round_off = target - paid - exact;
    }
    Ok(result)
}
impl Database {
    pub(crate) fn return_sales(
        &self,
        year: i32,
        search: &str,
    ) -> Result<Vec<ReturnPurchase>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT p.id,p.invoice_no,p.customer_name_snap,p.invoice_date,p.total_paise,COALESCE(t.total,0)
            FROM sales_invoices p LEFT JOIN sales_return_totals t ON t.invoice_id=p.id WHERE p.status='posted'
            AND (p.invoice_no LIKE ?1 OR p.customer_name_snap LIKE ?1)
            ORDER BY p.invoice_date DESC,p.id DESC LIMIT 100").map_err(err)?;
        let rows = s
            .query_map([format!("%{}%", search.trim())], |r| {
                Ok(ReturnPurchase {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    supplier: r.get(2)?,
                    date: r.get(3)?,
                    total: r.get(4)?,
                    returned: r.get(5)?,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }
    pub(crate) fn sales_return_lines(&self, year: i32, id: i64) -> Result<Vec<ReturnLine>, String> {
        read_lines(&self.year_connection(year)?, id)
    }
    pub(crate) fn preview_sales_return(
        &self,
        year: i32,
        d: &PurchaseReturnDraft,
    ) -> Result<ReturnPreview, String> {
        preview(&self.year_connection(year)?, year, d)
    }
    pub(crate) fn post_sales_return(
        &self,
        year: i32,
        d: &PurchaseReturnDraft,
        expected: &ReturnPreview,
        actor: &str,
    ) -> Result<i64, String> {
        if actor.trim().is_empty() {
            return Err("User identity required.".into());
        }
        let mut g = self.connection()?;
        let guard = g
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        latest(&guard, year)?;
        let mut c = self.year_connection(year)?;
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let actual = preview(&tx, year, d)?;
        if &actual != expected {
            return Err("Return changed. Review the updated quantities and credit.".into());
        }
        let id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id),0)+1 FROM sales_returns", [], |r| {
                r.get(0)
            })
            .map_err(err)?;
        tx.execute("INSERT INTO sales_returns(id,return_no,invoice_id,customer_id,return_date,reason,notes,created_by,taxable,cgst,sgst,igst,total)
            SELECT ?1,?2,id,customer_id,?3,?4,?5,?6,?7,?8,?9,?10,?11 FROM sales_invoices WHERE id=?12",
            params![id,format!("CN-{id:06}"),d.date,d.reason.trim(),d.notes.trim(),actor,actual.amounts[0],actual.amounts[1],actual.amounts[2],actual.amounts[3],actual.total(),d.purchase_id]).map_err(err)?;
        for &(item, q, f, a) in &actual.lines {
            let (item, batch): (i64, i64) = tx
                .query_row(
                    "SELECT item_id,batch_id FROM sales_return_sources WHERE source_id=?1",
                    [item],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(err)?;
            tx.execute("INSERT INTO sales_return_items(return_id,item_id,batch_id,qty,free,taxable,cgst,sgst,igst) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,item,batch,q,f,a[0],a[1],a[2],a[3]]).map_err(err)?;
            tx.execute("UPDATE batches SET qty_on_hand_milli=qty_on_hand_milli+?1,free_qty_on_hand_milli=free_qty_on_hand_milli+?2 WHERE id=?3",params![q,f,batch]).map_err(err)?;
            tx.execute("INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli,free_quantity_change_milli) VALUES(?1,'sale_return','sales_return',?2,?3,?4)",params![batch,id,q,f]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
        Ok(id)
    }
    pub(crate) fn sales_return_history(&self, year: i32) -> Result<Vec<ReturnRecord>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT r.id,r.return_no,p.invoice_no,p.customer_name_snap,r.return_date,r.total,r.reason,r.reversed_date,r.notes,r.created_by,r.reversal_reason,r.reversed_by,r.taxable,r.cgst,r.sgst,r.igst FROM sales_returns r JOIN sales_invoices p ON p.id=r.invoice_id ORDER BY r.id DESC LIMIT 200").map_err(err)?;
        let rows = s
            .query_map([], |r| {
                Ok(ReturnRecord {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    purchase: r.get(2)?,
                    supplier: r.get(3)?,
                    date: r.get(4)?,
                    total: r.get(5)?,
                    reason: r.get(6)?,
                    reversed: r.get(7)?,
                    notes: r.get(8)?,
                    actor: r.get(9)?,
                    reversal_reason: r.get(10)?,
                    reversal_actor: r.get(11)?,
                    amounts: [r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?],
                })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }
    pub(crate) fn sales_return_document_lines(
        &self,
        year: i32,
        id: i64,
    ) -> Result<Vec<(String, String, i64, i64, i64)>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT p.product_name_snap,src.batch_no_snap,i.qty,i.free,i.taxable+i.cgst+i.sgst+i.igst FROM sales_return_items i JOIN sales_invoice_items p ON p.id=i.item_id JOIN sales_return_sources src ON src.item_id=p.id AND src.batch_id=i.batch_id WHERE i.return_id=?1 ORDER BY p.line_no").map_err(err)?;
        let rows = s
            .query_map([id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }
    pub(crate) fn reverse_sales_return(
        &self,
        year: i32,
        id: i64,
        date: &str,
        reason: &str,
        actor: &str,
    ) -> Result<(), String> {
        validate_transaction_date(year, date, "Reversal date")?;
        if reason.trim().is_empty() || actor.trim().is_empty() {
            return Err("A reversal reason and user identity are required.".into());
        }
        let mut g = self.connection()?;
        let guard = g
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        latest(&guard, year)?;
        let mut c = self.year_connection(year)?;
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let original: String = tx
            .query_row(
                "SELECT return_date FROM sales_returns WHERE id=?1 AND reversed_date IS NULL",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if date < original.as_str() {
            return Err("Reversal date cannot precede the return.".into());
        }
        let later:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM sales_returns WHERE invoice_id=(SELECT invoice_id FROM sales_returns WHERE id=?1) AND id>?1 AND reversed_date IS NULL)",[id],|r|r.get(0)).map_err(err)?;
        if later {
            return Err("Reverse newer credit notes for this invoice first.".into());
        }
        let rows = {
            let mut s = tx
                .prepare("SELECT batch_id,qty,free FROM sales_return_items WHERE return_id=?1")
                .map_err(err)?;
            let rows = s
                .query_map([id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(err)?
        };
        for (batch, q, f) in rows {
            check_batch_date(&tx, batch, date)?;
            if tx.execute("UPDATE batches SET qty_on_hand_milli=qty_on_hand_milli-?1,free_qty_on_hand_milli=free_qty_on_hand_milli-?2 WHERE id=?3 AND qty_on_hand_milli>=?1 AND free_qty_on_hand_milli>=?2",params![q,f,batch]).map_err(err)?!=1{return Err("Insufficient stock.".into());}
            tx.execute("INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli,free_quantity_change_milli) VALUES(?1,'sale_return','sales_return_reversal',?2,?3,?4)",params![batch,id,-q,-f]).map_err(err)?;
        }
        tx.execute("UPDATE sales_returns SET reversed_date=?1,reversed_by=?2,reversal_reason=?3,reversed_at=CURRENT_TIMESTAMP WHERE id=?4",params![date,actor,reason.trim(),id]).map_err(err)?;
        tx.commit().map_err(err)
    }
}
