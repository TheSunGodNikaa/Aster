use super::{Database, validate_transaction_date};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

pub(super) const MIGRATION: &str = "BEGIN IMMEDIATE;
CREATE TABLE stock_adjustments (
    id INTEGER PRIMARY KEY,
    batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE RESTRICT,
    adjustment_date TEXT NOT NULL,
    reason TEXT NOT NULL CHECK(reason IN ('Count correction','Found stock','Damage','Expired','Missing','Opening correction','Reversal')),
    notes TEXT NOT NULL CHECK(length(trim(notes))>0),
    quantity_change_milli INTEGER NOT NULL,
    free_change_milli INTEGER NOT NULL,
    before_quantity_milli INTEGER NOT NULL CHECK(before_quantity_milli>=0),
    before_free_milli INTEGER NOT NULL CHECK(before_free_milli>=0),
    after_quantity_milli INTEGER NOT NULL CHECK(after_quantity_milli>=0),
    after_free_milli INTEGER NOT NULL CHECK(after_free_milli>=0),
    created_by TEXT NOT NULL CHECK(length(trim(created_by))>0),
    reversal_of INTEGER UNIQUE REFERENCES stock_adjustments(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK(quantity_change_milli<>0 OR free_change_milli<>0),
    CHECK(after_quantity_milli=before_quantity_milli+quantity_change_milli),
    CHECK(after_free_milli=before_free_milli+free_change_milli),
    CHECK((reason='Reversal')=(reversal_of IS NOT NULL))
);
CREATE INDEX idx_adjustments_batch ON stock_adjustments(batch_id,adjustment_date,id);
CREATE VIEW stock_movement_register AS
SELECT m.id,m.batch_id,p.id AS product_id,p.name AS product_name,b.batch_no,b.expiry_date,
    COALESCE(u.short_name,'') AS unit,
    COALESCE(a.adjustment_date,pd.invoice_date,si.invoice_date,
       CASE WHEN m.reference_type='opening_stock' THEN printf('%04d-04-01',(SELECT financial_year_start FROM aster_meta WHERE id=1)) END,
       substr(m.created_at,1,10)) AS movement_date,
    CASE WHEN m.reference_type='opening_stock' THEN 'Opening stock'
         WHEN a.reversal_of IS NOT NULL THEN 'Adjustment reversal'
         WHEN a.id IS NOT NULL THEN 'Adjustment'
         WHEN m.movement_type='purchase' THEN 'Purchase'
         WHEN m.movement_type='sale' THEN 'Sale'
         WHEN m.movement_type='purchase_reversal' THEN 'Purchase reversal'
         WHEN m.movement_type='sale_return' THEN 'Sales return'
         ELSE 'Other' END AS movement_kind,
    COALESCE(pd.purchase_no,si.invoice_no,
       CASE WHEN a.id IS NOT NULL THEN 'ADJ-'||a.id END,
       CASE WHEN m.reference_type='opening_stock' THEN 'Opening balance' END,
       m.reference_type||' #'||m.reference_id) AS document,
    m.quantity_change_milli,m.free_quantity_change_milli,
    COALESCE(a.reason,'') AS reason,COALESCE(a.notes,'') AS notes,
    COALESCE(a.created_by,'') AS actor,a.id AS adjustment_id,a.reversal_of,
    EXISTS(SELECT 1 FROM stock_adjustments r WHERE r.reversal_of=a.id) AS reversed,
    m.created_at,
    (a.id IS NULL AND pd.id IS NULL AND si.id IS NULL AND m.reference_type<>'opening_stock') AS date_from_log,
    a.before_quantity_milli,a.before_free_milli,a.after_quantity_milli,a.after_free_milli
FROM stock_movements m JOIN batches b ON b.id=m.batch_id JOIN products p ON p.id=b.product_id
LEFT JOIN units u ON u.id=p.unit_id
LEFT JOIN purchase_documents pd ON m.reference_type='purchase' AND pd.id=m.reference_id
LEFT JOIN sales_invoices si ON m.reference_type='sales_invoice' AND si.id=m.reference_id
LEFT JOIN stock_adjustments a ON m.reference_type='stock_adjustment' AND a.id=m.reference_id;
CREATE VIEW stock_batch_reconciliation AS
SELECT b.id AS batch_id,p.name AS product_name,b.batch_no,b.expiry_date,
 b.qty_on_hand_milli AS actual_quantity,b.free_qty_on_hand_milli AS actual_free,
 COALESCE(m.quantity,0) AS ledger_quantity,COALESCE(m.free,0) AS ledger_free
FROM batches b JOIN products p ON p.id=b.product_id
LEFT JOIN (SELECT batch_id,SUM(quantity_change_milli) AS quantity,SUM(free_quantity_change_milli) AS free FROM stock_movements GROUP BY batch_id) m ON m.batch_id=b.id;
INSERT OR IGNORE INTO schema_migrations(version) VALUES(13);
PRAGMA user_version=13;
COMMIT;";

pub(crate) const MOVEMENT_PAGE_SIZE: i64 = 50;
pub(crate) const ADJUSTMENT_REASONS: [&str; 6] = [
    "Count correction",
    "Found stock",
    "Damage",
    "Expired",
    "Missing",
    "Opening correction",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MovementFilter {
    pub search: String,
    pub kind: String,
    pub from: String,
    pub to: String,
    pub batch_id: Option<i64>,
    pub page: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct StockMovement {
    pub id: i64,
    pub batch_id: i64,
    pub date: String,
    pub product: String,
    pub batch: String,
    pub expiry: String,
    pub unit: String,
    pub kind: String,
    pub document: String,
    pub quantity: i64,
    pub free: i64,
    pub reason: String,
    pub notes: String,
    pub actor: String,
    pub adjustment_id: Option<i64>,
    pub reversal_of: Option<i64>,
    pub reversed: bool,
    pub recorded_at: String,
    pub date_from_log: bool,
    pub before_quantity: Option<i64>,
    pub before_free: Option<i64>,
    pub after_quantity: Option<i64>,
    pub after_free: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MovementPage {
    pub rows: Vec<StockMovement>,
    pub total: i64,
    pub inward: i64,
    pub outward: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct StockMismatch {
    pub batch_id: i64,
    pub product: String,
    pub batch: String,
    pub expiry: String,
    pub actual_quantity: i64,
    pub actual_free: i64,
    pub ledger_quantity: i64,
    pub ledger_free: i64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StockReconciliation {
    pub batches: i64,
    pub discrepancies: i64,
    pub examples: Vec<StockMismatch>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AdjustmentDraft {
    pub batch_id: i64,
    pub date: String,
    pub reason: String,
    pub notes: String,
    pub quantity: i64,
    pub free: i64,
    pub expected_quantity: i64,
    pub expected_free: i64,
}

fn latest_year(conn: &Connection, year: i32) -> Result<(), String> {
    let newer: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM financial_years WHERE start_year>?1)",
            [year],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if newer {
        return Err("A later financial year exists. Adjust its carried stock instead of changing historical inventory.".into());
    }
    Ok(())
}

impl Database {
    pub(crate) fn stock_movement_page(
        &self,
        year: i32,
        filter: &MovementFilter,
    ) -> Result<MovementPage, String> {
        if (!filter.from.is_empty() && crate::date::parse_iso(&filter.from).is_none())
            || (!filter.to.is_empty() && crate::date::parse_iso(&filter.to).is_none())
            || (!filter.from.is_empty() && !filter.to.is_empty() && filter.from > filter.to)
        {
            return Err("Enter a valid date range.".into());
        }
        let conn = self.year_connection(year)?;
        let search = format!("%{}%", filter.search.trim());
        let conditions=" WHERE (?1='' OR movement_kind=?1 OR (?1='Adjustments' AND movement_kind IN ('Adjustment','Adjustment reversal')))
            AND (?2='' OR movement_date>=?2) AND (?3='' OR movement_date<=?3)
            AND (?4 IS NULL OR batch_id=?4)
            AND (product_name LIKE ?5 COLLATE NOCASE OR batch_no LIKE ?5 COLLATE NOCASE OR document LIKE ?5 COLLATE NOCASE OR reason LIKE ?5 COLLATE NOCASE)";
        let (total,inward,outward)=conn.query_row(&format!("SELECT COUNT(*),COALESCE(SUM(CASE WHEN quantity_change_milli>0 OR free_quantity_change_milli>0 THEN 1 ELSE 0 END),0),
            COALESCE(SUM(CASE WHEN quantity_change_milli<0 OR free_quantity_change_milli<0 THEN 1 ELSE 0 END),0) FROM stock_movement_register{conditions}"),
            params![filter.kind,filter.from,filter.to,filter.batch_id,search],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())?;
        let offset = filter.page.max(0).saturating_mul(MOVEMENT_PAGE_SIZE);
        let mut stmt=conn.prepare(&format!("SELECT id,batch_id,movement_date,product_name,batch_no,expiry_date,unit,movement_kind,document,quantity_change_milli,
            free_quantity_change_milli,reason,notes,actor,adjustment_id,reversal_of,reversed,created_at,date_from_log,before_quantity_milli,before_free_milli,after_quantity_milli,after_free_milli
            FROM stock_movement_register{conditions} ORDER BY movement_date DESC,id DESC LIMIT ?6 OFFSET ?7")).map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map(
                params![
                    filter.kind,
                    filter.from,
                    filter.to,
                    filter.batch_id,
                    search,
                    MOVEMENT_PAGE_SIZE,
                    offset
                ],
                |r| {
                    Ok(StockMovement {
                        id: r.get(0)?,
                        batch_id: r.get(1)?,
                        date: r.get(2)?,
                        product: r.get(3)?,
                        batch: r.get(4)?,
                        expiry: r.get(5)?,
                        unit: r.get(6)?,
                        kind: r.get(7)?,
                        document: r.get(8)?,
                        quantity: r.get(9)?,
                        free: r.get(10)?,
                        reason: r.get(11)?,
                        notes: r.get(12)?,
                        actor: r.get(13)?,
                        adjustment_id: r.get(14)?,
                        reversal_of: r.get(15)?,
                        reversed: r.get(16)?,
                        recorded_at: r.get(17)?,
                        date_from_log: r.get(18)?,
                        before_quantity: r.get(19)?,
                        before_free: r.get(20)?,
                        after_quantity: r.get(21)?,
                        after_free: r.get(22)?,
                    })
                },
            )
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(MovementPage {
            rows,
            total,
            inward,
            outward,
        })
    }

    pub(crate) fn stock_reconciliation(&self, year: i32) -> Result<StockReconciliation, String> {
        let conn = self.year_connection(year)?;
        let (batches,discrepancies)=conn.query_row("SELECT COUNT(*),COALESCE(SUM(CASE WHEN actual_quantity<>ledger_quantity OR actual_free<>ledger_free THEN 1 ELSE 0 END),0) FROM stock_batch_reconciliation",[],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
        let mut stmt=conn.prepare("SELECT batch_id,product_name,batch_no,expiry_date,actual_quantity,actual_free,ledger_quantity,ledger_free FROM stock_batch_reconciliation WHERE actual_quantity<>ledger_quantity OR actual_free<>ledger_free ORDER BY product_name,batch_no LIMIT 50").map_err(|e|e.to_string())?;
        let examples = stmt
            .query_map([], |r| {
                Ok(StockMismatch {
                    batch_id: r.get(0)?,
                    product: r.get(1)?,
                    batch: r.get(2)?,
                    expiry: r.get(3)?,
                    actual_quantity: r.get(4)?,
                    actual_free: r.get(5)?,
                    ledger_quantity: r.get(6)?,
                    ledger_free: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(StockReconciliation {
            batches,
            discrepancies,
            examples,
        })
    }

    pub(crate) fn post_stock_adjustment(
        &self,
        year: i32,
        draft: &AdjustmentDraft,
        actor: &str,
    ) -> Result<i64, String> {
        if !ADJUSTMENT_REASONS.contains(&draft.reason.as_str()) {
            return Err("Choose a valid adjustment reason.".into());
        }
        if (draft.quantity > 0 && draft.free < 0) || (draft.quantity < 0 && draft.free > 0) {
            return Err("Paid and free quantities must move in the same direction.".into());
        }
        if ["Damage", "Expired", "Missing"].contains(&draft.reason.as_str())
            && (draft.quantity > 0 || draft.free > 0)
        {
            return Err("This reason requires stock removal.".into());
        }
        if draft.reason == "Found stock" && (draft.quantity < 0 || draft.free < 0) {
            return Err("Found stock must increase inventory.".into());
        }
        let mut global = self.connection()?;
        let guard = global
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        latest_year(&guard, year)?;
        let mut conn = self.year_connection(year)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let id = apply(&tx, year, draft, actor, None)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub(crate) fn reverse_stock_adjustment(
        &self,
        year: i32,
        id: i64,
        date: &str,
        notes: &str,
        actor: &str,
        expected_quantity: i64,
        expected_free: i64,
    ) -> Result<i64, String> {
        let mut global = self.connection()?;
        let guard = global
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        latest_year(&guard, year)?;
        let mut conn = self.year_connection(year)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let original:Option<(i64,i64,i64,String)>=tx.query_row("SELECT batch_id,quantity_change_milli,free_change_milli,adjustment_date FROM stock_adjustments a WHERE a.id=?1 AND a.reversal_of IS NULL AND NOT EXISTS(SELECT 1 FROM stock_adjustments r WHERE r.reversal_of=a.id)",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|e|e.to_string())?;
        let Some((batch, qty, free, original_date)) = original else {
            return Err("Adjustment not found or already reversed.".into());
        };
        if date < original_date.as_str() {
            return Err("Reversal date cannot precede the adjustment.".into());
        }
        let draft = AdjustmentDraft {
            batch_id: batch,
            date: date.into(),
            reason: "Reversal".into(),
            notes: notes.into(),
            quantity: qty.checked_neg().ok_or("Quantity overflow.")?,
            free: free.checked_neg().ok_or("Quantity overflow.")?,
            expected_quantity,
            expected_free,
        };
        let reversal = apply(&tx, year, &draft, actor, Some(id))?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(reversal)
    }
}

fn apply(
    tx: &Transaction<'_>,
    year: i32,
    d: &AdjustmentDraft,
    actor: &str,
    reversal: Option<i64>,
) -> Result<i64, String> {
    validate_transaction_date(year, &d.date, "Adjustment date")?;
    if d.batch_id <= 0
        || d.notes.trim().is_empty()
        || actor.trim().is_empty()
        || (d.quantity == 0 && d.free == 0)
    {
        return Err("Select a batch, enter a non-zero quantity and provide a reason note.".into());
    }
    let row:Option<(i64,i64,String,bool,bool)>=tx.query_row("SELECT b.qty_on_hand_milli,b.free_qty_on_hand_milli,b.expiry_date,b.active=1,p.active=1 FROM batches b JOIN products p ON p.id=b.product_id WHERE b.id=?1",[d.batch_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(|e|e.to_string())?;
    let Some((qty, free, expiry, batch_active, product_active)) = row else {
        return Err("Batch not found.".into());
    };
    if !batch_active || !product_active {
        return Err("Select an active product and batch.".into());
    }
    if (qty, free) != (d.expected_quantity, d.expected_free) {
        return Err(
            "Stock changed since you opened this form. Refresh and review the quantities.".into(),
        );
    }
    let (ledger_qty, ledger_free): (i64, i64) = tx
        .query_row(
            "SELECT ledger_quantity,ledger_free FROM stock_batch_reconciliation WHERE batch_id=?1",
            [d.batch_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    if (qty, free) != (ledger_qty, ledger_free) {
        return Err(
            "This batch has a stock-ledger discrepancy. Investigate it before adjusting stock."
                .into(),
        );
    }
    let latest:Option<String>=tx.query_row("SELECT MAX(movement_date) FROM stock_movement_register WHERE batch_id=?1 AND date_from_log=0",[d.batch_id],|r|r.get(0)).map_err(|e|e.to_string())?;
    if latest.is_some_and(|v| v > d.date) {
        return Err(
            "Adjustment date cannot precede the batch's latest recorded transaction.".into(),
        );
    }
    if d.reason == "Expired" && expiry >= d.date {
        return Err("This batch has not expired on the adjustment date.".into());
    }
    if d.reason == "Opening correction" {
        let carried:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_movements WHERE batch_id=?1 AND reference_type='opening_stock')",[d.batch_id],|r|r.get(0)).map_err(|e|e.to_string())?;
        if !carried {
            return Err("Opening correction requires a carried opening-stock batch.".into());
        }
    }
    let new_qty = qty
        .checked_add(d.quantity)
        .filter(|v| *v >= 0)
        .ok_or("Paid quantity would become negative or overflow.")?;
    let new_free = free
        .checked_add(d.free)
        .filter(|v| *v >= 0)
        .ok_or("Free quantity would become negative or overflow.")?;
    tx.execute("INSERT INTO stock_adjustments(batch_id,adjustment_date,reason,notes,quantity_change_milli,free_change_milli,before_quantity_milli,before_free_milli,after_quantity_milli,after_free_milli,created_by,reversal_of)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![d.batch_id,d.date,d.reason,d.notes.trim(),d.quantity,d.free,qty,free,new_qty,new_free,actor.trim(),reversal]).map_err(|e|e.to_string())?;
    let id = tx.last_insert_rowid();
    let changed=tx.execute("UPDATE batches SET qty_on_hand_milli=?1,free_qty_on_hand_milli=?2 WHERE id=?3 AND qty_on_hand_milli=?4 AND free_qty_on_hand_milli=?5",params![new_qty,new_free,d.batch_id,qty,free]).map_err(|e|e.to_string())?;
    if changed != 1 {
        return Err("Stock changed; refresh and try again.".into());
    }
    tx.execute("INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli,free_quantity_change_milli) VALUES(?1,'adjustment','stock_adjustment',?2,?3,?4)",params![d.batch_id,id,d.quantity,d.free]).map_err(|e|e.to_string())?;
    Ok(id)
}
