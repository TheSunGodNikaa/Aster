use super::{
    Database,
    purchase_returns::{err, latest},
    validate_transaction_date,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

#[derive(Clone, Default)]
pub(crate) struct Entry {
    pub kind: String,
    pub document: String,
    pub party: String,
    pub mode: String,
    pub value: i64,
    pub flow: i64,
    pub reference: String,
    pub notes: String,
    pub actor: String,
    pub voucher: Option<i64>,
    pub balance: Option<i64>,
}
#[derive(Clone, Default)]
pub(crate) struct Book {
    pub entries: Vec<Entry>,
    pub opening: Option<i64>,
    pub closing: Option<i64>,
    pub incoming: i64,
    pub outgoing: i64,
    pub cash_in: i64,
    pub cash_out: i64,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Action {
    Opening,
    In,
    Out,
    Reverse(i64),
}
impl Database {
    pub(crate) fn book(&self, year: i32, day: &str) -> Result<Book, String> {
        validate_transaction_date(year, day, "Book date")?;
        let mut c = self.year_connection(year)?;
        let tx = c.transaction().map_err(err)?;
        let base: Option<i64> = tx
            .query_row("SELECT amount FROM cash_opening", [], |r| r.get(0))
            .optional()
            .map_err(err)?;
        let prior: i64 = tx
            .query_row(
                "SELECT COALESCE(SUM(flow),0) FROM book_events WHERE day<?1 AND mode='Cash'",
                [day],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut b = Book::default();
        if let Some(v) = base {
            b.opening = Some(v.checked_add(prior).ok_or("Opening cash overflow")?);
        }
        b.closing = b.opening;
        let mut stmt=tx.prepare("SELECT kind,document,party,mode,value,flow,reference,notes,actor,voucher FROM book_events WHERE day=?1 ORDER BY stamp,CASE kind WHEN 'Sale' THEN 0 WHEN 'Purchase' THEN 0 WHEN 'Receipt' THEN 1 WHEN 'Payment' THEN 1 WHEN 'Cash in' THEN 1 WHEN 'Cash out' THEN 1 ELSE 2 END,document,kind").map_err(err)?;
        let rows = stmt
            .query_map([day], |r| {
                Ok(Entry {
                    kind: r.get(0)?,
                    document: r.get(1)?,
                    party: r.get(2)?,
                    mode: r.get(3)?,
                    value: r.get(4)?,
                    flow: r.get(5)?,
                    reference: r.get(6)?,
                    notes: r.get(7)?,
                    actor: r.get(8)?,
                    voucher: r.get(9)?,
                    balance: None,
                })
            })
            .map_err(err)?;
        for row in rows {
            let mut e = row.map_err(err)?;
            let amt = e.flow.checked_abs().ok_or("Amount overflow")?;
            let sum = if e.flow > 0 {
                &mut b.incoming
            } else {
                &mut b.outgoing
            };
            *sum = sum.checked_add(amt).ok_or("Daily total overflow")?;
            if e.mode == "Cash" {
                let sum = if e.flow > 0 {
                    &mut b.cash_in
                } else {
                    &mut b.cash_out
                };
                *sum = sum.checked_add(amt).ok_or("Cash total overflow")?;
                if let Some(v) = b.closing {
                    b.closing = Some(v.checked_add(e.flow).ok_or("Cash balance overflow")?);
                    e.balance = b.closing;
                }
            }
            b.entries.push(e);
        }
        Ok(b)
    }
    pub(crate) fn cash_entry(
        &self,
        year: i32,
        day: &str,
        action: Action,
        amount: i64,
        reason: &str,
        actor: &str,
    ) -> Result<(), String> {
        validate_transaction_date(year, day, "Cash date")?;
        if actor.trim().is_empty() {
            return Err("Sign in before recording cash.".into());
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
        if action == Action::Opening {
            if amount < 0 {
                return Err("Opening cash cannot be negative.".into());
            }
            tx.execute(
                "INSERT INTO cash_opening(id,amount,actor) VALUES(1,?1,?2)",
                params![amount, actor],
            )
            .map_err(err)?;
        } else {
            if reason.trim().is_empty() {
                return Err("Enter a reason for the cash movement.".into());
            }
            let (signed, link) = match action {
                Action::Reverse(id) => {
                    let original:i64=tx.query_row("SELECT amount FROM cash_vouchers v WHERE id=?1 AND day<=?2 AND reversal_of IS NULL AND NOT EXISTS(SELECT 1 FROM cash_vouchers x WHERE x.reversal_of=v.id)",params![id,day],|r|r.get(0)).optional().map_err(err)?.ok_or("Voucher already reversed or unavailable on this date.")?;
                    (-original, Some(id))
                }
                Action::In | Action::Out if amount > 0 => (
                    if action == Action::Out {
                        -amount
                    } else {
                        amount
                    },
                    None,
                ),
                _ => return Err("Enter an amount greater than zero.".into()),
            };
            tx.execute("INSERT INTO cash_vouchers(day,amount,reason,actor,reversal_of) VALUES(?1,?2,?3,?4,?5)",params![day,signed,reason.trim(),actor,link]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipts_cash_and_reversals_reconcile() {
        let root = std::env::temp_dir().join(format!(
            "aster-books-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Database::open_at(root).unwrap();
        let y = 2040;
        db.create_financial_year(y).unwrap();
        let day = "2040-04-02";
        assert!(db.book(y, "2040-03-31").is_err());
        assert_eq!(db.book(y, day).unwrap().opening, None);
        let c = db.year_connection(y).unwrap();
        c.execute_batch("INSERT INTO customers(id,name) VALUES(1,'Customer');
INSERT INTO suppliers(id,name) VALUES(1,'Vendor');
INSERT INTO sales_invoices(id,invoice_no,customer_id,customer_name_snap,invoice_date,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise,received_paise,payment_mode)
VALUES (1,'S1',1,'Customer','2040-04-02',10000,0,0,0,10000,5000,'Cash');
INSERT INTO customer_receipts(id,customer_id,customer_name_snap,payment_date,amount_paise,opening_paise,payment_mode,created_by,reversed_date,reversed_by,reversal_reason,reversed_at)
VALUES(1,1,'Customer','2040-04-02',3000,0,'Cash','admin','2040-04-03','admin','Error',CURRENT_TIMESTAMP);
INSERT INTO sales_payments(invoice_id,amount_paise,payment_mode,payment_date,receipt_id) VALUES(1,3000,'Cash','2040-04-02',1),(1,2000,'UPI','2040-04-02',NULL);
INSERT INTO supplier_payments(supplier_id,supplier_name_snap,payment_date,amount_paise,opening_paise,payment_mode,created_by) VALUES(1,'Vendor','2040-04-02',1500,0,'Cash','admin');").unwrap();
        db.cash_entry(y, day, Action::Opening, 10000, "", "admin")
            .unwrap();
        assert!(
            db.cash_entry(y, day, Action::Opening, 1, "", "admin")
                .is_err()
        );
        db.cash_entry(y, day, Action::Out, 500, "Transport", "admin")
            .unwrap();
        let b = db.book(y, day).unwrap();
        assert_eq!(b.entries.len(), 5);
        assert_eq!(
            (b.incoming, b.outgoing, b.cash_in, b.cash_out),
            (5000, 2000, 3000, 2000)
        );
        assert_eq!(b.closing, Some(11000));
        let next = "2040-04-03";
        db.cash_entry(y, next, Action::Reverse(1), 0, "Correction", "admin")
            .unwrap();
        assert!(
            db.cash_entry(y, next, Action::Reverse(1), 0, "Again", "admin")
                .is_err()
        );
        let b = db.book(y, next).unwrap();
        assert_eq!((b.opening, b.closing), (Some(11000), Some(8500)));
        assert_eq!(db.book(y, day).unwrap().closing, Some(11000));
        drop(c);
        db.create_financial_year(y + 1).unwrap();
        assert_eq!(db.book(y + 1, "2041-04-01").unwrap().opening, Some(8500));
        assert!(
            db.cash_entry(y, day, Action::In, 100, "Other", "admin")
                .is_err()
        );
    }
}
