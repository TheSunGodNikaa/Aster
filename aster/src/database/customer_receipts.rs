use super::{Database, SupplierPaymentRecord, validate_transaction_date};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::HashSet;

pub(super) const MIGRATION: &str = "BEGIN IMMEDIATE;
CREATE TABLE customer_receipts (
    id INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name_snap TEXT NOT NULL,
    payment_date TEXT NOT NULL,
    amount_paise INTEGER NOT NULL CHECK(amount_paise>0),
    opening_paise INTEGER NOT NULL CHECK(opening_paise>=0 AND opening_paise<=amount_paise),
    payment_mode TEXT NOT NULL CHECK(payment_mode IN ('Cash','UPI','Bank transfer','Cheque')),
    reference_no TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    reversed_date TEXT,
    reversed_by TEXT,
    reversal_reason TEXT,
    reversed_at TEXT
);
ALTER TABLE sales_payments ADD COLUMN receipt_id INTEGER REFERENCES customer_receipts(id) ON DELETE RESTRICT;
CREATE UNIQUE INDEX idx_receipt_invoice ON sales_payments(receipt_id,invoice_id) WHERE receipt_id IS NOT NULL;
CREATE INDEX idx_customer_receipts_customer ON customer_receipts(customer_id,payment_date,id);
CREATE VIEW active_sales_payments AS SELECT p.* FROM sales_payments p
    LEFT JOIN customer_receipts r ON r.id=p.receipt_id
    WHERE p.receipt_id IS NULL OR r.reversed_date IS NULL;
CREATE VIEW customer_opening_receipt_totals AS
    SELECT customer_id,SUM(opening_paise) AS opening_paid_paise
    FROM customer_receipts WHERE reversed_date IS NULL GROUP BY customer_id;
CREATE VIEW customer_collection_rows AS
    SELECT p.payment_date,i.invoice_no AS document_no,i.customer_name_snap,p.payment_mode,p.reference_no,p.amount_paise
    FROM sales_payments p JOIN sales_invoices i ON i.id=p.invoice_id
    WHERE p.receipt_id IS NULL AND i.status='posted'
    UNION ALL
    SELECT r.payment_date,'Receipt #'||r.id,r.customer_name_snap,r.payment_mode,r.reference_no,r.amount_paise
    FROM customer_receipts r WHERE r.reversed_date IS NULL;
CREATE TRIGGER protect_customer_opening_receipt BEFORE UPDATE OF opening_balance_paise ON customers
WHEN NEW.opening_balance_paise<>OLD.opening_balance_paise
 AND EXISTS(SELECT 1 FROM customer_receipts WHERE customer_id=OLD.id AND opening_paise>0)
BEGIN SELECT RAISE(ABORT,'Opening balance cannot be edited after an opening-balance receipt; use an audited correction.'); END;
INSERT OR IGNORE INTO schema_migrations(version) VALUES(12);
PRAGMA user_version=12;
COMMIT;";

#[derive(Clone, Debug, Default)]
pub(crate) struct CustomerReceiptDraft {
    pub customer_id: i64,
    pub payment_date: String,
    pub payment_mode: String,
    pub reference_no: String,
    pub notes: String,
    pub opening_paise: i64,
    pub allocations: Vec<(i64, i64)>,
}

pub(super) fn ensure_latest_year(conn: &rusqlite::Connection, year: i32) -> Result<(), String> {
    let newer: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM financial_years WHERE start_year>?1)",
            [year],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if newer {
        return Err("A later financial year already exists. Record the receipt against its carried opening balance instead.".into());
    }
    Ok(())
}

impl Database {
    pub(crate) fn record_customer_receipt(
        &self,
        year: i32,
        draft: &CustomerReceiptDraft,
        actor: &str,
    ) -> Result<i64, String> {
        validate_transaction_date(year, &draft.payment_date, "Receipt date")?;
        if draft.customer_id <= 0 || draft.opening_paise < 0 || actor.trim().is_empty() {
            return Err("Select a customer and enter valid receipt allocations.".into());
        }
        if !["Cash", "UPI", "Bank transfer", "Cheque"].contains(&draft.payment_mode.as_str()) {
            return Err("Select a valid payment method.".into());
        }
        let mut ids = HashSet::new();
        let mut amount = draft.opening_paise;
        for &(id, value) in &draft.allocations {
            if id <= 0 || value <= 0 || !ids.insert(id) {
                return Err("Each invoice must have one positive allocation.".into());
            }
            amount = amount
                .checked_add(value)
                .ok_or("Receipt amount overflow.")?;
        }
        if amount <= 0 {
            return Err("Enter a receipt greater than zero.".into());
        }
        let mut global = self.connection()?;
        let guard = global
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        ensure_latest_year(&guard, year)?;
        let mut conn = self.year_connection(year)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let (name,opening,opening_paid,invoice_due):(String,i64,i64,i64)=tx.query_row(
            "SELECT c.name,c.opening_balance_paise,COALESCE(t.opening_paid_paise,0),
            COALESCE((SELECT SUM(total_paise-received_paise) FROM net_sales_invoices WHERE customer_id=c.id AND status='posted'),0)
            FROM customers c LEFT JOIN customer_opening_receipt_totals t ON t.customer_id=c.id WHERE c.id=?1",
            [draft.customer_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|e|format!("Read customer balance: {e}"))?;
        let opening_remaining = i128::from(opening) - i128::from(opening_paid);
        if i128::from(draft.opening_paise) > opening_remaining.max(0)
            || i128::from(amount) > opening_remaining + i128::from(invoice_due)
        {
            return Err("Receipt exceeds the customer's outstanding balance.".into());
        }
        for &(id, value) in &draft.allocations {
            let invoice:Option<(i64,i64,String)>=tx.query_row("SELECT total_paise,received_paise,invoice_date FROM net_sales_invoices WHERE id=?1 AND customer_id=?2 AND status='posted'",params![id,draft.customer_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
            let Some((total, received, date)) = invoice else {
                return Err("Invoice is not a posted document for this customer.".into());
            };
            if received < 0 || received > total || value > total - received {
                return Err("Allocation exceeds the invoice balance.".into());
            }
            if draft.payment_date < date {
                return Err("Receipt date cannot precede the allocated invoice date.".into());
            }
        }
        tx.execute("INSERT INTO customer_receipts(customer_id,customer_name_snap,payment_date,amount_paise,opening_paise,payment_mode,reference_no,notes,created_by) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![draft.customer_id,name,draft.payment_date,amount,draft.opening_paise,draft.payment_mode,draft.reference_no.trim(),draft.notes.trim(),actor.trim()]).map_err(|e|e.to_string())?;
        let id = tx.last_insert_rowid();
        for &(invoice, value) in &draft.allocations {
            tx.execute("INSERT INTO sales_payments(invoice_id,amount_paise,payment_mode,payment_date,reference_no,notes,receipt_id) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![invoice,value,draft.payment_mode,draft.payment_date,draft.reference_no.trim(),draft.notes.trim(),id]).map_err(|e|e.to_string())?;
            let changed=tx.execute("UPDATE sales_invoices SET received_paise=received_paise+?1 WHERE id=?2 AND received_paise+?1<=total_paise",params![value,invoice]).map_err(|e|e.to_string())?;
            if changed != 1 {
                return Err("Invoice balance changed; reload and try again.".into());
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        drop(guard);
        Ok(id)
    }

    pub(crate) fn customer_receipts(
        &self,
        year: i32,
        customer: i64,
    ) -> Result<Vec<SupplierPaymentRecord>, String> {
        let conn = self.year_connection(year)?;
        let mut stmt=conn.prepare("SELECT r.id,r.payment_date,r.amount_paise,r.opening_paise,r.payment_mode,r.reference_no,r.notes,r.created_by,
            COALESCE((SELECT GROUP_CONCAT(i.invoice_no||': '||printf('%d.%02d',p.amount_paise/100,p.amount_paise%100),', ') FROM sales_payments p JOIN sales_invoices i ON i.id=p.invoice_id WHERE p.receipt_id=r.id),''),
            r.reversed_date,r.reversal_reason FROM customer_receipts r WHERE r.customer_id=?1
            UNION ALL
            SELECT -p.id,p.payment_date,p.amount_paise,0,p.payment_mode,p.reference_no,p.notes,'',
            i.invoice_no,NULL,NULL FROM sales_payments p JOIN sales_invoices i ON i.id=p.invoice_id
            WHERE i.customer_id=?1 AND p.receipt_id IS NULL AND i.status='posted'
            ORDER BY 2 DESC,1 DESC").map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map([customer], |r| {
                Ok(SupplierPaymentRecord {
                    id: r.get(0)?,
                    date: r.get(1)?,
                    amount: r.get(2)?,
                    opening: r.get(3)?,
                    mode: r.get(4)?,
                    reference: r.get(5)?,
                    notes: r.get(6)?,
                    created_by: r.get(7)?,
                    allocations: r.get(8)?,
                    reversed_date: r.get(9)?,
                    reversal_reason: r.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub(crate) fn reverse_customer_receipt(
        &self,
        year: i32,
        id: i64,
        date: &str,
        actor: &str,
        reason: &str,
    ) -> Result<(), String> {
        validate_transaction_date(year, date, "Reversal date")?;
        if actor.trim().is_empty() || reason.trim().is_empty() {
            return Err("A reversal reason is required.".into());
        }
        let mut global = self.connection()?;
        let guard = global
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        ensure_latest_year(&guard, year)?;
        let mut conn = self.year_connection(year)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed=tx.execute("UPDATE customer_receipts SET reversed_date=?1,reversed_by=?2,reversal_reason=?3,reversed_at=CURRENT_TIMESTAMP WHERE id=?4 AND reversed_date IS NULL AND payment_date<=?1",params![date,actor.trim(),reason.trim(),id]).map_err(|e|e.to_string())?;
        if changed != 1 {
            return Err(
                "Receipt not found, already reversed, or reversal date precedes receipt.".into(),
            );
        }
        let allocations: Vec<(i64, i64)> = {
            let mut stmt = tx
                .prepare("SELECT invoice_id,amount_paise FROM sales_payments WHERE receipt_id=?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        for (invoice, value) in allocations {
            let changed=tx.execute("UPDATE sales_invoices SET received_paise=received_paise-?1 WHERE id=?2 AND status='posted' AND received_paise>=?1",params![value,invoice]).map_err(|e|e.to_string())?;
            if changed != 1 {
                return Err(
                    "Invoice no longer has a compatible balance; reversal cancelled.".into(),
                );
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        drop(guard);
        Ok(())
    }
}
