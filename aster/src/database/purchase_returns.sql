BEGIN IMMEDIATE;
CREATE TABLE purchase_returns (
 id INTEGER PRIMARY KEY, return_no TEXT NOT NULL UNIQUE,
 purchase_id INTEGER NOT NULL REFERENCES purchase_documents(id), supplier_id INTEGER NOT NULL REFERENCES suppliers(id),
 return_date TEXT NOT NULL, reason TEXT NOT NULL, notes TEXT NOT NULL, created_by TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 taxable INTEGER NOT NULL CHECK(taxable>=0), cgst INTEGER NOT NULL CHECK(cgst>=0),
 sgst INTEGER NOT NULL CHECK(sgst>=0), igst INTEGER NOT NULL CHECK(igst>=0),
 total INTEGER NOT NULL CHECK(total=taxable+cgst+sgst+igst),
 reversed_date TEXT, reversed_by TEXT, reversal_reason TEXT, reversed_at TEXT
);
CREATE TABLE purchase_return_items (
 return_id INTEGER NOT NULL REFERENCES purchase_returns(id), item_id INTEGER NOT NULL REFERENCES purchase_items(id),
 batch_id INTEGER NOT NULL REFERENCES batches(id), qty INTEGER NOT NULL CHECK(qty>=0), free INTEGER NOT NULL CHECK(free>=0),
 taxable INTEGER NOT NULL CHECK(taxable>=0), cgst INTEGER NOT NULL CHECK(cgst>=0),
 sgst INTEGER NOT NULL CHECK(sgst>=0), igst INTEGER NOT NULL CHECK(igst>=0),
 PRIMARY KEY(return_id,item_id), CHECK(qty+free>0)
);
CREATE INDEX idx_purchase_returns_supplier ON purchase_returns(supplier_id,return_date);
CREATE INDEX idx_purchase_return_item ON purchase_return_items(item_id);
CREATE VIEW purchase_return_totals AS SELECT purchase_id,SUM(total) AS total FROM purchase_returns WHERE reversed_date IS NULL GROUP BY purchase_id;
CREATE VIEW supplier_return_totals AS SELECT supplier_id,SUM(total) AS total FROM purchase_returns WHERE reversed_date IS NULL GROUP BY supplier_id;
CREATE VIEW purchase_return_line_totals AS SELECT item_id,SUM(qty) AS qty,SUM(free) AS free,SUM(i.taxable) AS taxable,SUM(i.cgst) AS cgst,SUM(i.sgst) AS sgst,SUM(i.igst) AS igst FROM purchase_return_items i JOIN purchase_returns r ON r.id=i.return_id WHERE r.reversed_date IS NULL GROUP BY item_id;

CREATE VIEW purchase_financial_events AS
SELECT purchase_no AS document,invoice_date AS event_date,supplier_name_snap AS supplier,taxable_paise AS taxable,cgst_paise AS cgst,sgst_paise AS sgst,igst_paise AS igst,total_paise AS total FROM purchase_documents WHERE status='posted'
UNION ALL SELECT r.return_no,r.return_date,p.supplier_name_snap,-r.taxable,-r.cgst,-r.sgst,-r.igst,-r.total FROM purchase_returns r JOIN purchase_documents p ON p.id=r.purchase_id
UNION ALL SELECT r.return_no||' reversal',r.reversed_date,p.supplier_name_snap,r.taxable,r.cgst,r.sgst,r.igst,r.total FROM purchase_returns r JOIN purchase_documents p ON p.id=r.purchase_id WHERE r.reversed_date IS NOT NULL;
DROP VIEW stock_movement_register;
CREATE VIEW stock_movement_register AS
SELECT m.id,m.batch_id,p.id AS product_id,p.name AS product_name,b.batch_no,b.expiry_date,
    COALESCE(u.short_name,'') AS unit,
    COALESCE(a.adjustment_date,pd.invoice_date,si.invoice_date,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversed_date ELSE pr.return_date END,
       CASE WHEN m.reference_type='opening_stock' THEN printf('%04d-04-01',(SELECT financial_year_start FROM aster_meta WHERE id=1)) END,
       substr(m.created_at,1,10)) AS movement_date,
    CASE WHEN m.reference_type='opening_stock' THEN 'Opening stock'
         WHEN a.reversal_of IS NOT NULL THEN 'Adjustment reversal'
         WHEN a.id IS NOT NULL THEN 'Adjustment'
         WHEN m.movement_type='purchase' THEN 'Purchase'
         WHEN m.movement_type='sale' THEN 'Sale'
         WHEN m.reference_type='purchase_return' THEN 'Purchase return'
         WHEN m.reference_type='purchase_return_reversal' THEN 'Purchase return reversal'
         WHEN m.movement_type='purchase_reversal' THEN 'Purchase reversal'
         WHEN m.movement_type='sale_return' THEN 'Sales return'
         ELSE 'Other' END AS movement_kind,
    COALESCE(pd.purchase_no,si.invoice_no,pr.return_no,
       CASE WHEN a.id IS NOT NULL THEN 'ADJ-'||a.id END,
       CASE WHEN m.reference_type='opening_stock' THEN 'Opening balance' END,
       m.reference_type||' #'||m.reference_id) AS document,
    m.quantity_change_milli,m.free_quantity_change_milli,
    COALESCE(a.reason,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversal_reason ELSE pr.reason END,'') AS reason,COALESCE(a.notes,pr.notes,'') AS notes,
    COALESCE(a.created_by,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversed_by ELSE pr.created_by END,'') AS actor,a.id AS adjustment_id,a.reversal_of,
    EXISTS(SELECT 1 FROM stock_adjustments r WHERE r.reversal_of=a.id) AS reversed,
    m.created_at,
    (a.id IS NULL AND pd.id IS NULL AND si.id IS NULL AND pr.id IS NULL AND m.reference_type<>'opening_stock') AS date_from_log,
    a.before_quantity_milli,a.before_free_milli,a.after_quantity_milli,a.after_free_milli
FROM stock_movements m JOIN batches b ON b.id=m.batch_id JOIN products p ON p.id=b.product_id
LEFT JOIN units u ON u.id=p.unit_id
LEFT JOIN purchase_documents pd ON m.reference_type='purchase' AND pd.id=m.reference_id
LEFT JOIN sales_invoices si ON m.reference_type='sales_invoice' AND si.id=m.reference_id
LEFT JOIN purchase_returns pr ON m.reference_type IN ('purchase_return','purchase_return_reversal') AND pr.id=m.reference_id
LEFT JOIN stock_adjustments a ON m.reference_type='stock_adjustment' AND a.id=m.reference_id;
INSERT OR IGNORE INTO schema_migrations(version) VALUES(14);
PRAGMA user_version=14;
COMMIT;
