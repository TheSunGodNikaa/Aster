use rusqlite::Connection;

#[derive(Clone, Debug)]
pub(crate) struct LedgerRow {
    pub date: String,
    pub document: String,
    pub debit: i64,
    pub credit: i64,
    pub balance: i64,
}

/// Positive running balance means money owed by the customer or to the supplier.
/// The debit/credit columns use the corresponding receivable/payable convention.
pub(crate) fn read_party_ledger(
    conn: &Connection,
    year: i32,
    id: i64,
    customer: bool,
) -> Result<Vec<LedgerRow>, String> {
    let opening: i64 = conn
        .query_row(
            if customer {
                "SELECT opening_balance_paise FROM customers WHERE id=?1"
            } else {
                "SELECT opening_balance_paise FROM suppliers WHERE id=?1"
            },
            [id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let sql = if customer {
        "SELECT invoice_date,0,id,invoice_no,total_paise FROM sales_invoices WHERE customer_id=?1 AND status='posted'
        UNION ALL SELECT p.payment_date,1,p.id,'Invoice payment: '||i.invoice_no,-p.amount_paise
        FROM sales_payments p JOIN sales_invoices i ON i.id=p.invoice_id WHERE i.customer_id=?1 AND i.status='posted' AND p.receipt_id IS NULL
        UNION ALL SELECT payment_date,2,id,'Receipt #'||id,-amount_paise FROM customer_receipts WHERE customer_id=?1
        UNION ALL SELECT reversed_date,3,id,'Receipt reversal #'||id,amount_paise FROM customer_receipts WHERE customer_id=?1 AND reversed_date IS NOT NULL
        UNION ALL SELECT return_date,4,id,return_no,-total FROM sales_returns WHERE customer_id=?1
        UNION ALL SELECT reversed_date,5,id,'Credit note reversal '||return_no,total FROM sales_returns WHERE customer_id=?1 AND reversed_date IS NOT NULL
        ORDER BY 1,2,3"
    } else {
        "SELECT invoice_date,0,id,purchase_no,total_paise FROM purchase_documents WHERE supplier_id=?1 AND status='posted'
        UNION ALL SELECT payment_date,1,id,'Payment #'||id,-amount_paise FROM supplier_payments WHERE supplier_id=?1
        UNION ALL SELECT reversed_date,2,id,'Payment reversal #'||id,amount_paise FROM supplier_payments WHERE supplier_id=?1 AND reversed_date IS NOT NULL
        UNION ALL SELECT return_date,3,id,return_no,-total FROM purchase_returns WHERE supplier_id=?1
        UNION ALL SELECT reversed_date,4,id,'Return reversal: '||return_no,total FROM purchase_returns WHERE supplier_id=?1 AND reversed_date IS NOT NULL
        ORDER BY 1,2,3"
    };
    let mut running = 0i64;
    let mut result = Vec::new();
    let mut add = |date: String, document: String, change: i64| -> Result<(), String> {
        running = running
            .checked_add(change)
            .ok_or("Ledger balance overflow.")?;
        let magnitude = change.checked_abs().ok_or("Ledger amount overflow.")?;
        let is_debit = if customer { change >= 0 } else { change < 0 };
        result.push(LedgerRow {
            date,
            document,
            debit: if is_debit { magnitude } else { 0 },
            credit: if is_debit { 0 } else { magnitude },
            balance: running,
        });
        Ok(())
    };
    add(
        format!("{year:04}-04-01"),
        "Opening balance".into(),
        opening,
    )?;
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (date, document, change) = row.map_err(|e| e.to_string())?;
        add(date, document, change)?;
    }
    Ok(result)
}
