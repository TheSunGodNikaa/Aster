BEGIN IMMEDIATE;
CREATE TABLE cash_opening(id INTEGER PRIMARY KEY CHECK(id=1), amount INTEGER NOT NULL, actor TEXT NOT NULL, created_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE cash_vouchers(id INTEGER PRIMARY KEY, day TEXT NOT NULL, amount INTEGER NOT NULL CHECK(amount<>0), reason TEXT NOT NULL CHECK(length(trim(reason))>0), actor TEXT NOT NULL, reversal_of INTEGER UNIQUE REFERENCES cash_vouchers(id), created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE VIEW book_events(day,kind,document,party,mode,value,flow,reference,notes,actor,stamp,voucher) AS
 SELECT invoice_date,'Sale',invoice_no,customer_name_snap,'',total_paise,0,'',notes,'',created_at,NULL FROM sales_invoices WHERE status='posted'
 UNION ALL SELECT invoice_date,'Purchase',purchase_no,supplier_name_snap,'',total_paise,0,supplier_invoice_no,notes,'',created_at,NULL FROM purchase_documents WHERE status='posted'
 UNION ALL SELECT p.payment_date,'Receipt','IP-'||p.id,i.customer_name_snap,p.payment_mode,0,p.amount_paise,i.invoice_no||' '||p.reference_no,p.notes,'',p.created_at,NULL FROM sales_payments p JOIN sales_invoices i ON p.invoice_id=i.id WHERE p.receipt_id IS NULL AND i.status='posted' AND p.amount_paise>0
 UNION ALL SELECT payment_date,'Receipt','CR-'||id,customer_name_snap,payment_mode,0,amount_paise,reference_no,notes,created_by,created_at,NULL FROM customer_receipts
 UNION ALL SELECT reversed_date,'Receipt reversal','CR-'||id,customer_name_snap,payment_mode,0,-amount_paise,reference_no,reversal_reason,reversed_by,reversed_at,NULL FROM customer_receipts WHERE reversed_date IS NOT NULL
 UNION ALL SELECT payment_date,'Payment','SP-'||id,supplier_name_snap,payment_mode,0,-amount_paise,reference_no,notes,created_by,created_at,NULL FROM supplier_payments
 UNION ALL SELECT reversed_date,'Payment reversal','SP-'||id,supplier_name_snap,payment_mode,0,amount_paise,reference_no,reversal_reason,reversed_by,reversed_at,NULL FROM supplier_payments WHERE reversed_date IS NOT NULL
 UNION ALL SELECT e.event_date,CASE e.sign WHEN -1 THEN 'Credit note' ELSE 'Credit reversal' END,r.return_no,i.customer_name_snap,'',e.sign*r.total,0,i.invoice_no,CASE e.sign WHEN -1 THEN r.reason ELSE r.reversal_reason END,CASE e.sign WHEN -1 THEN r.created_by ELSE r.reversed_by END,CASE e.sign WHEN -1 THEN r.created_at ELSE r.reversed_at END,NULL FROM sales_credit_events e JOIN sales_returns r ON r.id=e.id JOIN sales_invoices i ON i.id=r.invoice_id
 UNION ALL SELECT r.return_date,'Purchase return',r.return_no,p.supplier_name_snap,'',-r.total,0,p.purchase_no,r.reason,r.created_by,r.created_at,NULL FROM purchase_returns r JOIN purchase_documents p ON p.id=r.purchase_id
 UNION ALL SELECT r.reversed_date,'Return reversal',r.return_no,p.supplier_name_snap,'',r.total,0,p.purchase_no,r.reversal_reason,r.reversed_by,r.reversed_at,NULL FROM purchase_returns r JOIN purchase_documents p ON p.id=r.purchase_id WHERE r.reversed_date IS NOT NULL
 UNION ALL SELECT day,CASE WHEN reversal_of IS NOT NULL THEN 'Cash reversal' WHEN amount>0 THEN 'Cash in' ELSE 'Cash out' END,'CV-'||id,reason,'Cash',0,amount,COALESCE('CV-'||reversal_of,''),reason,actor,created_at,CASE WHEN reversal_of IS NULL AND NOT EXISTS(SELECT 1 FROM cash_vouchers x WHERE x.reversal_of=v.id) THEN id END FROM cash_vouchers v;
INSERT INTO schema_migrations(version) VALUES(16);
PRAGMA user_version=16;
COMMIT;
