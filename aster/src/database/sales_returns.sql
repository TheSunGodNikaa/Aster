BEGIN IMMEDIATE;
CREATE TABLE sales_returns (
 id INTEGER PRIMARY KEY, return_no TEXT NOT NULL UNIQUE,
 invoice_id INTEGER NOT NULL REFERENCES sales_invoices(id), customer_id INTEGER NOT NULL REFERENCES customers(id),
 return_date TEXT NOT NULL, reason TEXT NOT NULL, notes TEXT NOT NULL, created_by TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 taxable INTEGER NOT NULL CHECK(taxable>=0), cgst INTEGER NOT NULL CHECK(cgst>=0),
 sgst INTEGER NOT NULL CHECK(sgst>=0), igst INTEGER NOT NULL CHECK(igst>=0),
 total INTEGER NOT NULL CHECK(total>=0),
 reversed_date TEXT, reversed_by TEXT, reversal_reason TEXT, reversed_at TEXT
);
CREATE TABLE sales_return_items (
 return_id INTEGER NOT NULL REFERENCES sales_returns(id), item_id INTEGER NOT NULL REFERENCES sales_invoice_items(id),
 batch_id INTEGER NOT NULL REFERENCES batches(id), qty INTEGER NOT NULL CHECK(qty>=0), free INTEGER NOT NULL CHECK(free>=0),
 taxable INTEGER NOT NULL CHECK(taxable>=0), cgst INTEGER NOT NULL CHECK(cgst>=0),
 sgst INTEGER NOT NULL CHECK(sgst>=0), igst INTEGER NOT NULL CHECK(igst>=0),
 PRIMARY KEY(return_id,item_id,batch_id), CHECK(qty+free>0)
);
CREATE INDEX idx_sales_returns_customer ON sales_returns(customer_id,return_date);
CREATE INDEX idx_sales_return_item ON sales_return_items(item_id);
CREATE VIEW sales_return_totals AS SELECT invoice_id,SUM(total) AS total FROM sales_returns WHERE reversed_date IS NULL GROUP BY invoice_id;
CREATE VIEW customer_return_totals AS SELECT customer_id,SUM(total) AS total FROM sales_returns WHERE reversed_date IS NULL GROUP BY customer_id;
CREATE VIEW sales_return_line_totals AS SELECT item_id,SUM(qty) AS qty,SUM(free) AS free,SUM(i.taxable) AS taxable,SUM(i.cgst) AS cgst,SUM(i.sgst) AS sgst,SUM(i.igst) AS igst FROM sales_return_items i JOIN sales_returns r ON r.id=i.return_id WHERE r.reversed_date IS NULL GROUP BY item_id;


CREATE VIEW sales_return_sources AS
WITH allocations AS (
 SELECT id,invoice_item_id,batch_id,batch_no_snap,quantity_milli AS qty,0 AS free FROM sales_invoice_batches
 UNION ALL SELECT -id,invoice_item_id,batch_id,batch_no_snap,0,quantity_milli FROM sales_invoice_free_batches
)
SELECT MIN(id) AS source_id,invoice_item_id AS item_id,batch_id,batch_no_snap,SUM(qty) AS qty,SUM(free) AS free
FROM allocations GROUP BY invoice_item_id,batch_id;
CREATE VIEW sales_return_batch_totals AS SELECT i.item_id,i.batch_id,SUM(i.qty) qty,SUM(i.free) free
FROM sales_return_items i JOIN sales_returns r ON r.id=i.return_id WHERE r.reversed_date IS NULL GROUP BY i.item_id,i.batch_id;
CREATE VIEW net_sales_invoices AS
SELECT s.id,s.invoice_no,s.customer_id,s.customer_name_snap,s.invoice_date,s.status,s.total_paise-COALESCE(t.total,0) total_paise,s.received_paise,s.payment_mode
FROM sales_invoices s LEFT JOIN sales_return_totals t ON t.invoice_id=s.id;
CREATE VIEW sales_credit_events AS
SELECT id,invoice_id,return_no AS document,return_date AS event_date,-1 AS sign FROM sales_returns
UNION ALL SELECT id,invoice_id,return_no||' reversal',reversed_date,1 FROM sales_returns WHERE reversed_date IS NOT NULL;
CREATE VIEW sales_financial_events AS
SELECT id,invoice_no,invoice_date,customer_name_snap,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise,received_paise,status,0 AS adjustment FROM sales_invoices
UNION ALL SELECT s.id,e.document,e.event_date,s.customer_name_snap,e.sign*r.taxable,e.sign*r.cgst,e.sign*r.sgst,e.sign*r.igst,e.sign*r.total,0,s.status,e.sign
FROM sales_credit_events e JOIN sales_returns r ON r.id=e.id JOIN sales_invoices s ON s.id=e.invoice_id;
CREATE VIEW sales_item_events AS
SELECT i.invoice_id,i.hsn_snap,i.product_id,i.product_name_snap,i.quantity_milli,i.taxable_paise,i.cgst_paise,i.sgst_paise,i.igst_paise,s.invoice_date
FROM sales_invoice_items i JOIN sales_invoices s ON s.id=i.invoice_id WHERE s.status='posted'
UNION ALL SELECT e.invoice_id,i.hsn_snap,i.product_id,i.product_name_snap,e.sign*b.qty,e.sign*b.taxable,e.sign*b.cgst,e.sign*b.sgst,e.sign*b.igst,e.event_date
FROM sales_credit_events e JOIN sales_return_items b ON b.return_id=e.id JOIN sales_invoice_items i ON i.id=b.item_id;
DROP VIEW stock_movement_register;
CREATE VIEW stock_movement_register AS
SELECT m.id,m.batch_id,p.id AS product_id,p.name AS product_name,b.batch_no,b.expiry_date,
    COALESCE(u.short_name,'') AS unit,
    COALESCE(a.adjustment_date,pd.invoice_date,si.invoice_date,CASE WHEN m.reference_type='sales_return_reversal' THEN cr.reversed_date ELSE cr.return_date END,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversed_date ELSE pr.return_date END,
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
         WHEN m.reference_type='sales_return_reversal' THEN 'Sales return reversal' WHEN m.movement_type='sale_return' THEN 'Sales return'
         ELSE 'Other' END AS movement_kind,
    COALESCE(pd.purchase_no,si.invoice_no,cr.return_no,pr.return_no,
       CASE WHEN a.id IS NOT NULL THEN 'ADJ-'||a.id END,
       CASE WHEN m.reference_type='opening_stock' THEN 'Opening balance' END,
       m.reference_type||' #'||m.reference_id) AS document,
    m.quantity_change_milli,m.free_quantity_change_milli,
    COALESCE(a.reason,CASE WHEN m.reference_type='sales_return_reversal' THEN cr.reversal_reason ELSE cr.reason END,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversal_reason ELSE pr.reason END,'') AS reason,COALESCE(a.notes,cr.notes,pr.notes,'') AS notes,
    COALESCE(a.created_by,CASE WHEN m.reference_type='sales_return_reversal' THEN cr.reversed_by ELSE cr.created_by END,CASE WHEN m.reference_type='purchase_return_reversal' THEN pr.reversed_by ELSE pr.created_by END,'') AS actor,a.id AS adjustment_id,a.reversal_of,
    EXISTS(SELECT 1 FROM stock_adjustments r WHERE r.reversal_of=a.id) AS reversed,
    m.created_at,
    (a.id IS NULL AND pd.id IS NULL AND si.id IS NULL AND cr.id IS NULL AND pr.id IS NULL AND m.reference_type<>'opening_stock') AS date_from_log,
    a.before_quantity_milli,a.before_free_milli,a.after_quantity_milli,a.after_free_milli
FROM stock_movements m JOIN batches b ON b.id=m.batch_id JOIN products p ON p.id=b.product_id
LEFT JOIN units u ON u.id=p.unit_id
LEFT JOIN purchase_documents pd ON m.reference_type='purchase' AND pd.id=m.reference_id
LEFT JOIN sales_invoices si ON m.reference_type='sales_invoice' AND si.id=m.reference_id
LEFT JOIN sales_returns cr ON m.reference_type IN ('sales_return','sales_return_reversal') AND cr.id=m.reference_id
LEFT JOIN purchase_returns pr ON m.reference_type IN ('purchase_return','purchase_return_reversal') AND pr.id=m.reference_id
LEFT JOIN stock_adjustments a ON m.reference_type='stock_adjustment' AND a.id=m.reference_id;
INSERT OR IGNORE INTO schema_migrations(version) VALUES(15);
PRAGMA user_version=15;
COMMIT;
