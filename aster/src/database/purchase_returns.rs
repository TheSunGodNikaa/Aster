use super::{Database, validate_transaction_date};
use rusqlite::{Connection, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

pub(super) const MIGRATION: &str = include_str!("purchase_returns.sql");

#[derive(Clone, Debug)]
pub(crate) struct ReturnPurchase {
    pub id: i64,
    pub number: String,
    pub supplier: String,
    pub date: String,
    pub total: i64,
    pub returned: i64,
}
#[derive(Clone, Debug)]
pub(crate) struct ReturnLine {
    pub id: i64,
    pub name: String,
    pub batch: String,
    pub batch_id: i64,
    pub(super) item_id: i64,
    pub remaining: i64,
    pub free: i64,
    pub stock: i64,
    pub free_stock: i64,
    pub(super) original: i64,
    pub(super) prior: i64,
    pub(super) original_amounts: [i64; 4],
    pub(super) prior_amounts: [i64; 4],
}
#[derive(Clone, Debug, Default)]
pub(crate) struct PurchaseReturnDraft {
    pub purchase_id: i64,
    pub date: String,
    pub reason: String,
    pub notes: String,
    pub lines: Vec<(i64, i64, i64)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReturnPreview {
    pub round_off: i64,
    pub amounts: [i64; 4],
    pub lines: Vec<(i64, i64, i64, [i64; 4])>,
    pub(super) snapshots: Vec<(i64, i64, i64, i64, i64)>,
}
impl ReturnPreview {
    pub fn total(&self) -> i64 {
        self.amounts.iter().sum::<i64>() + self.round_off
    }
}
#[derive(Clone, Debug)]
pub(crate) struct ReturnRecord {
    pub id: i64,
    pub number: String,
    pub purchase: String,
    pub supplier: String,
    pub date: String,
    pub total: i64,
    pub reason: String,
    pub reversed: Option<String>,
    pub notes: String,
    pub actor: String,
    pub reversal_reason: Option<String>,
    pub reversal_actor: Option<String>,
    pub amounts: [i64; 4],
}
fn read_lines(c: &Connection, purchase: i64) -> Result<Vec<ReturnLine>, String> {
    let mut s = c.prepare("SELECT i.id,i.product_name_snap,i.batch_no_snap,i.batch_id,
        i.quantity_milli-COALESCE(t.qty,0),i.free_quantity_milli-COALESCE(t.free,0),
        b.qty_on_hand_milli,b.free_qty_on_hand_milli,i.quantity_milli,COALESCE(t.qty,0),
        i.taxable_paise,i.cgst_paise,i.sgst_paise,i.igst_paise,
        COALESCE(t.taxable,0),COALESCE(t.cgst,0),COALESCE(t.sgst,0),COALESCE(t.igst,0)
        FROM purchase_items i JOIN batches b ON b.id=i.batch_id
        LEFT JOIN purchase_return_line_totals t ON t.item_id=i.id WHERE i.purchase_id=?1 ORDER BY i.line_no").map_err(err)?;
    let rows = s
        .query_map([purchase], |r| {
            Ok(ReturnLine {
                id: r.get(0)?,
                name: r.get(1)?,
                batch: r.get(2)?,
                batch_id: r.get(3)?,
                item_id: r.get(0)?,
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
pub(super) fn err(e: rusqlite::Error) -> String {
    e.to_string()
}
pub(super) fn latest(c: &Connection, year: i32) -> Result<(), String> {
    if c.query_row(
        "SELECT EXISTS(SELECT 1 FROM financial_years WHERE start_year>?1)",
        [year],
        |r| r.get::<_, bool>(0),
    )
    .map_err(err)?
    {
        return Err("This financial year has already been carried forward.".into());
    }
    Ok(())
}
pub(super) fn check_batch_date(c: &Connection, batch: i64, date: &str) -> Result<(), String> {
    let later:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM stock_movement_register WHERE batch_id=?1 AND movement_date>?2)",params![batch,date],|r|r.get(0)).map_err(err)?;
    if later {
        return Err("Return date precedes a later movement of this batch.".into());
    }
    Ok(())
}
fn preview(c: &Connection, year: i32, d: &PurchaseReturnDraft) -> Result<ReturnPreview, String> {
    validate_transaction_date(year, &d.date, "Return date")?;
    if d.reason.trim().is_empty() || d.lines.is_empty() {
        return Err("Enter a reason and at least one return quantity.".into());
    }
    let date: String = c
        .query_row(
            "SELECT invoice_date FROM purchase_documents WHERE id=?1 AND status='posted'",
            [d.purchase_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if d.date < date {
        return Err("Return date cannot precede the original purchase.".into());
    }
    let original = read_lines(c, d.purchase_id)?;
    let mut seen = HashSet::new();
    let mut batches = HashMap::<i64, (i64, i64)>::new();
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
            .ok_or("Invalid original purchase line.")?;
        if !seen.insert(id) || q < 0 || f < 0 || (q == 0 && f == 0) || q > l.remaining || f > l.free
        {
            return Err(format!(
                "{}: quantities exceed the available original purchase quantities.",
                l.name
            ));
        }
        check_batch_date(c, l.batch_id, &d.date)?;
        let b = batches.entry(l.batch_id).or_insert((0, 0));
        b.0 = b.0.checked_add(q).ok_or("Quantity overflow.")?;
        b.1 = b.1.checked_add(f).ok_or("Quantity overflow.")?;
        if b.0 > l.stock || b.1 > l.free_stock {
            return Err(format!("{}: insufficient batch stock.", l.name));
        }
        let mut a = [0; 4];
        if q > 0 {
            for n in 0..4 {
                let denom = i128::from(l.original);
                if denom <= 0 {
                    return Err("Invalid original quantity.".into());
                }
                let cumulative = (i128::from(l.original_amounts[n]) * i128::from(l.prior + q)
                    + denom / 2)
                    / denom;
                a[n] = i64::try_from(cumulative - i128::from(l.prior_amounts[n]))
                    .map_err(|_| "Credit overflow.")?;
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
    Ok(result)
}
impl Database {
    pub(crate) fn return_purchases(
        &self,
        year: i32,
        search: &str,
    ) -> Result<Vec<ReturnPurchase>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT p.id,p.purchase_no,p.supplier_name_snap,p.invoice_date,p.total_paise,COALESCE(t.total,0)
            FROM purchase_documents p LEFT JOIN purchase_return_totals t ON t.purchase_id=p.id WHERE p.status='posted'
            AND (p.purchase_no LIKE ?1 OR p.supplier_name_snap LIKE ?1 OR p.supplier_invoice_no LIKE ?1)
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
    pub(crate) fn purchase_return_lines(
        &self,
        year: i32,
        id: i64,
    ) -> Result<Vec<ReturnLine>, String> {
        read_lines(&self.year_connection(year)?, id)
    }
    pub(crate) fn preview_purchase_return(
        &self,
        year: i32,
        d: &PurchaseReturnDraft,
    ) -> Result<ReturnPreview, String> {
        preview(&self.year_connection(year)?, year, d)
    }
    pub(crate) fn post_purchase_return(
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
            .query_row(
                "SELECT COALESCE(MAX(id),0)+1 FROM purchase_returns",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        tx.execute("INSERT INTO purchase_returns(id,return_no,purchase_id,supplier_id,return_date,reason,notes,created_by,taxable,cgst,sgst,igst,total)
            SELECT ?1,?2,id,supplier_id,?3,?4,?5,?6,?7,?8,?9,?10,?11 FROM purchase_documents WHERE id=?12",
            params![id,format!("PR-{id:06}"),d.date,d.reason.trim(),d.notes.trim(),actor,actual.amounts[0],actual.amounts[1],actual.amounts[2],actual.amounts[3],actual.total(),d.purchase_id]).map_err(err)?;
        for &(item, q, f, a) in &actual.lines {
            let batch: i64 = tx
                .query_row(
                    "SELECT batch_id FROM purchase_items WHERE id=?1",
                    [item],
                    |r| r.get(0),
                )
                .map_err(err)?;
            tx.execute("INSERT INTO purchase_return_items(return_id,item_id,batch_id,qty,free,taxable,cgst,sgst,igst) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,item,batch,q,f,a[0],a[1],a[2],a[3]]).map_err(err)?;
            if tx.execute("UPDATE batches SET qty_on_hand_milli=qty_on_hand_milli-?1,free_qty_on_hand_milli=free_qty_on_hand_milli-?2 WHERE id=?3 AND qty_on_hand_milli>=?1 AND free_qty_on_hand_milli>=?2",params![q,f,batch]).map_err(err)?!=1{return Err("Insufficient stock.".into());}
            tx.execute("INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli,free_quantity_change_milli) VALUES(?1,'purchase_reversal','purchase_return',?2,?3,?4)",params![batch,id,-q,-f]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
        Ok(id)
    }
    pub(crate) fn purchase_return_history(&self, year: i32) -> Result<Vec<ReturnRecord>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT r.id,r.return_no,p.purchase_no,p.supplier_name_snap,r.return_date,r.total,r.reason,r.reversed_date,r.notes,r.created_by,r.reversal_reason,r.reversed_by,r.taxable,r.cgst,r.sgst,r.igst FROM purchase_returns r JOIN purchase_documents p ON p.id=r.purchase_id ORDER BY r.id DESC LIMIT 200").map_err(err)?;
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
    pub(crate) fn purchase_return_document_lines(
        &self,
        year: i32,
        id: i64,
    ) -> Result<Vec<(String, String, i64, i64, i64)>, String> {
        let c = self.year_connection(year)?;
        let mut s=c.prepare("SELECT p.product_name_snap,p.batch_no_snap,i.qty,i.free,i.taxable+i.cgst+i.sgst+i.igst FROM purchase_return_items i JOIN purchase_items p ON p.id=i.item_id WHERE i.return_id=?1 ORDER BY p.line_no").map_err(err)?;
        let rows = s
            .query_map([id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }
    pub(crate) fn reverse_purchase_return(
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
                "SELECT return_date FROM purchase_returns WHERE id=?1 AND reversed_date IS NULL",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if date < original.as_str() {
            return Err("Reversal date cannot precede the return.".into());
        }
        let later:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM purchase_return_items a JOIN purchase_return_items b ON a.item_id=b.item_id JOIN purchase_returns r ON r.id=b.return_id WHERE a.return_id=?1 AND b.return_id>?1 AND r.reversed_date IS NULL)",[id],|r|r.get(0)).map_err(err)?;
        if later {
            return Err("Reverse newer returns of the same purchase lines first.".into());
        }
        let rows = {
            let mut s = tx
                .prepare("SELECT batch_id,qty,free FROM purchase_return_items WHERE return_id=?1")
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
            tx.execute("UPDATE batches SET qty_on_hand_milli=qty_on_hand_milli+?1,free_qty_on_hand_milli=free_qty_on_hand_milli+?2 WHERE id=?3",params![q,f,batch]).map_err(err)?;
            tx.execute("INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli,free_quantity_change_milli) VALUES(?1,'purchase_reversal','purchase_return_reversal',?2,?3,?4)",params![batch,id,q,f]).map_err(err)?;
        }
        tx.execute("UPDATE purchase_returns SET reversed_date=?1,reversed_by=?2,reversal_reason=?3,reversed_at=CURRENT_TIMESTAMP WHERE id=?4",params![date,actor,reason.trim(),id]).map_err(err)?;
        tx.commit().map_err(err)
    }
}

#[cfg(test)]
impl ReturnLine {
    pub(crate) fn sample() -> Self {
        Self {
            id: 1,
            name: "Test medicine — extended description".into(),
            batch: "LOT-EXAMPLE-123".into(),
            batch_id: 1,
            item_id: 1,
            remaining: 10000,
            free: 2000,
            stock: 8000,
            free_stock: 1000,
            original: 10000,
            prior: 0,
            original_amounts: [10000, 900, 900, 0],
            prior_amounts: [0; 4],
        }
    }
}
