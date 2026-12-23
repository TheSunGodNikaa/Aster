use super::{Database, validate_transaction_date};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::HashSet;

pub(super) const MIGRATION: &str = "BEGIN IMMEDIATE;
CREATE TABLE supplier_payments (
    id INTEGER PRIMARY KEY,
    supplier_id INTEGER NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    supplier_name_snap TEXT NOT NULL,
    payment_date TEXT NOT NULL,
    amount_paise INTEGER NOT NULL CHECK(amount_paise > 0),
    opening_paise INTEGER NOT NULL CHECK(opening_paise >= 0 AND opening_paise <= amount_paise),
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
CREATE INDEX idx_supplier_payments_supplier ON supplier_payments(supplier_id,payment_date,id);
CREATE TABLE supplier_payment_allocations (
    payment_id INTEGER NOT NULL REFERENCES supplier_payments(id) ON DELETE RESTRICT,
    purchase_id INTEGER NOT NULL REFERENCES purchase_documents(id) ON DELETE RESTRICT,
    amount_paise INTEGER NOT NULL CHECK(amount_paise > 0),
    PRIMARY KEY(payment_id,purchase_id)
);
CREATE INDEX idx_supplier_payment_purchase ON supplier_payment_allocations(purchase_id);
CREATE VIEW supplier_payment_totals AS
    SELECT supplier_id, SUM(amount_paise) AS paid_paise, SUM(opening_paise) AS opening_paid_paise
    FROM supplier_payments WHERE reversed_date IS NULL GROUP BY supplier_id;
CREATE VIEW purchase_payment_totals AS
    SELECT a.purchase_id, SUM(a.amount_paise) AS paid_paise
    FROM supplier_payment_allocations a JOIN supplier_payments p ON p.id=a.payment_id
    WHERE p.reversed_date IS NULL GROUP BY a.purchase_id;
CREATE TRIGGER protect_supplier_opening_payment BEFORE UPDATE OF opening_balance_paise ON suppliers
WHEN NEW.opening_balance_paise <> OLD.opening_balance_paise
 AND EXISTS(SELECT 1 FROM supplier_payments WHERE supplier_id=OLD.id AND opening_paise>0)
BEGIN SELECT RAISE(ABORT,'Opening balance cannot be edited after an opening-balance payment; use an audited correction.'); END;
INSERT OR IGNORE INTO schema_migrations(version) VALUES(11);
PRAGMA user_version=11;
COMMIT;";

#[derive(Clone, Debug, Default)]
pub(crate) struct SupplierPaymentDraft {
    pub supplier_id: i64,
    pub payment_date: String,
    pub payment_mode: String,
    pub reference_no: String,
    pub notes: String,
    pub opening_paise: i64,
    pub allocations: Vec<(i64, i64)>,
}

#[derive(Clone, Debug)]
pub(crate) struct SupplierPaymentRecord {
    pub id: i64,
    pub date: String,
    pub amount: i64,
    pub opening: i64,
    pub mode: String,
    pub reference: String,
    pub notes: String,
    pub created_by: String,
    pub allocations: String,
    pub reversed_date: Option<String>,
    pub reversal_reason: Option<String>,
}

fn ensure_latest_year(conn: &Connection, year: i32) -> Result<(), String> {
    let newer: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM financial_years WHERE start_year>?1)",
            [year],
            |r| r.get(0),
        )
        .map_err(|e| format!("Check carry-forward status: {e}"))?;
    if newer {
        return Err("A later financial year already exists. Record the settlement against its carried opening balance instead; historical supplier payments cannot be changed.".into());
    }
    Ok(())
}

impl Database {
    pub(crate) fn record_supplier_payment(
        &self,
        year: i32,
        draft: &SupplierPaymentDraft,
        actor: &str,
    ) -> Result<i64, String> {
        validate_transaction_date(year, &draft.payment_date, "Payment date")?;
        if draft.supplier_id <= 0 || draft.opening_paise < 0 || actor.trim().is_empty() {
            return Err("Select a supplier and enter valid payment allocations.".into());
        }
        if !["Cash", "UPI", "Bank transfer", "Cheque"].contains(&draft.payment_mode.as_str()) {
            return Err("Select a valid payment method.".into());
        }
        let mut ids = HashSet::new();
        let mut amount = draft.opening_paise;
        for &(id, allocated) in &draft.allocations {
            if id <= 0 || allocated <= 0 || !ids.insert(id) {
                return Err("Each purchase must have one positive allocation.".into());
            }
            amount = amount
                .checked_add(allocated)
                .ok_or("Payment amount overflow.")?;
        }
        if amount <= 0 {
            return Err("Enter a payment greater than zero.".into());
        }

        // Match financial-year creation's global-then-year locking order so a payment
        // cannot race with the creation of the next year's opening balances.
        let mut global = self.connection()?;
        let guard = global
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        ensure_latest_year(&guard, year)?;
        let mut conn = self.year_connection(year)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let (name, opening, paid, opening_paid, purchases): (String,i64,i64,i64,i64) = tx.query_row(
            "SELECT s.name,s.opening_balance_paise,COALESCE(t.paid_paise,0),COALESCE(t.opening_paid_paise,0),
             COALESCE((SELECT SUM(total_paise) FROM purchase_documents WHERE supplier_id=s.id AND status='posted'),0)-COALESCE((SELECT total FROM supplier_return_totals WHERE supplier_id=s.id),0)
             FROM suppliers s LEFT JOIN supplier_payment_totals t ON t.supplier_id=s.id WHERE s.id=?1",
            [draft.supplier_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)),
        ).map_err(|e| format!("Read supplier balance: {e}"))?;
        if i128::from(amount) > i128::from(opening) + i128::from(purchases) - i128::from(paid) {
            return Err("Payment exceeds the supplier's outstanding balance.".into());
        }
        if i128::from(draft.opening_paise) > (i128::from(opening) - i128::from(opening_paid)).max(0)
        {
            return Err("Opening balance allocation exceeds the remaining opening balance.".into());
        }
        for &(id, allocated) in &draft.allocations {
            let purchase: Option<(i64, i64, String)> = tx.query_row(
                "SELECT p.total_paise-COALESCE((SELECT total FROM purchase_return_totals WHERE purchase_id=p.id),0),COALESCE(t.paid_paise,0),p.invoice_date FROM purchase_documents p
                 LEFT JOIN purchase_payment_totals t ON t.purchase_id=p.id
                 WHERE p.id=?1 AND p.supplier_id=?2 AND p.status='posted'",
                params![id,draft.supplier_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
            ).optional().map_err(|e| format!("Read purchase balance: {e}"))?;
            let Some((total, settled, date)) = purchase else {
                return Err("Purchase is not a posted document for this supplier.".into());
            };
            if draft.payment_date < date {
                return Err("Payment date cannot precede the allocated purchase date.".into());
            }
            if i128::from(allocated) > i128::from(total) - i128::from(settled) {
                return Err(
                    "Allocation exceeds a purchase's remaining balance. Reload and try again."
                        .into(),
                );
            }
        }
        tx.execute("INSERT INTO supplier_payments(supplier_id,supplier_name_snap,payment_date,amount_paise,opening_paise,payment_mode,reference_no,notes,created_by) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![draft.supplier_id,name,draft.payment_date,amount,draft.opening_paise,draft.payment_mode,draft.reference_no.trim(),draft.notes.trim(),actor.trim()]).map_err(|e| format!("Save supplier payment: {e}"))?;
        let payment_id = tx.last_insert_rowid();
        for &(id, allocated) in &draft.allocations {
            tx.execute("INSERT INTO supplier_payment_allocations(payment_id,purchase_id,amount_paise) VALUES(?1,?2,?3)",params![payment_id,id,allocated]).map_err(|e| format!("Save payment allocation: {e}"))?;
        }
        tx.commit()
            .map_err(|e| format!("Commit supplier payment: {e}"))?;
        drop(guard);
        Ok(payment_id)
    }

    pub(crate) fn supplier_payments(
        &self,
        year: i32,
        supplier_id: i64,
    ) -> Result<Vec<SupplierPaymentRecord>, String> {
        let conn = self.year_connection(year)?;
        let mut stmt = conn.prepare("SELECT p.id,p.payment_date,p.amount_paise,p.opening_paise,p.payment_mode,p.reference_no,p.notes,p.created_by,
            COALESCE((SELECT GROUP_CONCAT(d.purchase_no || ': ' || printf('%d.%02d',a.amount_paise/100,a.amount_paise%100), ', ')
            FROM supplier_payment_allocations a JOIN purchase_documents d ON d.id=a.purchase_id WHERE a.payment_id=p.id),''),
            p.reversed_date,p.reversal_reason FROM supplier_payments p WHERE p.supplier_id=?1 ORDER BY p.payment_date DESC,p.id DESC").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([supplier_id], |r| {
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

    pub(crate) fn reverse_supplier_payment(
        &self,
        year: i32,
        payment_id: i64,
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
        let changed = tx.execute("UPDATE supplier_payments SET reversed_date=?1,reversed_by=?2,reversal_reason=?3,reversed_at=CURRENT_TIMESTAMP WHERE id=?4 AND reversed_date IS NULL AND payment_date<=?1",params![date,actor.trim(),reason.trim(),payment_id]).map_err(|e| e.to_string())?;
        if changed != 1 {
            return Err(
                "Payment not found, already reversed, or reversal date precedes payment.".into(),
            );
        }
        tx.commit().map_err(|e| e.to_string())?;
        drop(guard);
        Ok(())
    }
}
