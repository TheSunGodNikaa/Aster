use super::*;
use crate::database::*;

#[test]
fn reconciliation_across_reports_books_and_year_end() {
    let year = 2040;
    let root = std::env::temp_dir().join(format!(
        "aster-reconcile-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let db = Database::open_at(root.clone()).unwrap();
    db.create_financial_year(year).unwrap();
    let c = db.year_connection(year).unwrap();
    c.execute_batch("INSERT INTO company_settings(id,legal_name,state_code) VALUES(1,'Demo','33') ON CONFLICT(id) DO UPDATE SET state_code='33';
    INSERT INTO customers(id,name,state_code) VALUES(1,'Buyer','33');
    INSERT INTO suppliers(id,name,state_code) VALUES(1,'Seller','33');
    INSERT INTO products(id,name,gst_percent) VALUES(1,'Sample',18);").unwrap();
    let day = "2041-03-29";
    let correction = "2041-03-30";
    let last = "2041-03-31";
    db.cash_entry(year, day, books::Action::Opening, 50000, "Opening", "admin")
        .unwrap();
    let (purchase, _) = db
        .post_purchase(
            year,
            &PurchaseDraft {
                supplier_id: 1,
                supplier_invoice_no: "P1".into(),
                invoice_date: day.into(),
                lines: vec![PurchaseLineDraft {
                    product_id: 1,
                    batch_no: "A".into(),
                    expiry_date: "2042-04-01".into(),
                    quantity_milli: 10000,
                    free_quantity_milli: 2000,
                    rate_paise: 10000,
                    mrp_paise: 20000,
                    sale_rate_paise: 15000,
                    ..Default::default()
                }],
                ..Default::default()
            },
        )
        .unwrap();
    let (sale, _) = db
        .post_sales_invoice(
            year,
            &SalesInvoiceDraft {
                customer_id: 1,
                invoice_date: day.into(),
                payment_mode: "Cash".into(),
                amount_received_paise: 5000,
                lines: vec![SalesLineDraft {
                    product_id: 1,
                    quantity_milli: 3000,
                    free_quantity_milli: 1000,
                    rate_paise: 15000,
                    ..Default::default()
                }],
                ..Default::default()
            },
        )
        .unwrap();
    let receipt = db
        .record_customer_receipt(
            year,
            &CustomerReceiptDraft {
                customer_id: 1,
                payment_date: day.into(),
                payment_mode: "UPI".into(),
                allocations: vec![(sale, 10000)],
                ..Default::default()
            },
            "admin",
        )
        .unwrap();
    let payment = db
        .record_supplier_payment(
            year,
            &SupplierPaymentDraft {
                supplier_id: 1,
                payment_date: day.into(),
                payment_mode: "Cash".into(),
                allocations: vec![(purchase, 20000)],
                ..Default::default()
            },
            "admin",
        )
        .unwrap();
    let b = db.book(year, day).unwrap();
    assert_eq!(
        (b.incoming, b.outgoing, b.closing),
        (15000, 20000, Some(35000))
    );
    db.reverse_customer_receipt(year, receipt, correction, "admin", "Correction")
        .unwrap();
    db.reverse_supplier_payment(year, payment, correction, "admin", "Correction")
        .unwrap();
    let b = db.book(year, correction).unwrap();
    assert_eq!(
        (b.incoming, b.outgoing, b.closing),
        (20000, 10000, Some(55000))
    );
    let sold = db.sales_return_lines(year, sale).unwrap()[0].id;
    let bought = db.purchase_return_lines(year, purchase).unwrap()[0].id;
    let mut ret = PurchaseReturnDraft {
        purchase_id: sale,
        date: last.into(),
        reason: "Correction".into(),
        lines: vec![(sold, 1000, 500)],
        ..Default::default()
    };
    let preview = db.preview_sales_return(year, &ret).unwrap();
    db.post_sales_return(year, &ret, &preview, "admin").unwrap();
    ret.purchase_id = purchase;
    ret.lines = vec![(bought, 2000, 500)];
    let preview = db.preview_purchase_return(year, &ret).unwrap();
    db.post_purchase_return(year, &ret, &preview, "admin")
        .unwrap();

    let ledger = |conn: &Connection, y, customer| {
        read_party_ledger(conn, y, 1, customer)
            .unwrap()
            .last()
            .unwrap()
            .balance
    };
    assert_eq!(ledger(&c, year, true), 30400);
    assert_eq!(ledger(&c, year, false), 94400);
    assert_eq!(
        super::super::dashboard::reconciliation_totals(&c, last),
        [35400, 5400, 30400, 60000, 15000]
    );
    let mut r = ReportState::for_year(year);
    load_sales(&c, &mut r).unwrap();
    assert_eq!([7, 8, 9].map(|i| sum_col(&r.rows, i)), [35400, 5000, 30400]);
    load_receivables(&c, &mut r).unwrap();
    assert_eq!(sum_col(&r.rows, 6), 30400);
    load_purchases(&c, &mut r).unwrap();
    assert_eq!(sum_col(&r.rows, 8), 94400);
    load_gst(&c, &mut r).unwrap();
    assert_eq!(
        [2, 3, 4, 5].map(|i| sum_col(&r.rows, i)),
        [30000, 2700, 2700, 0]
    );
    assert_eq!(r.metrics[2].value, format_paise(14400));
    assert_eq!(r.metrics[3].value, format_paise(9000));
    load_payments(&c, &mut r).unwrap();
    assert_eq!(sum_col(&r.rows, 5), 5000);
    db.create_financial_year(year + 1).unwrap();
    let next = db.year_connection(year + 1).unwrap();
    assert_eq!(ledger(&next, year + 1, true), 30400);
    assert_eq!(ledger(&next, year + 1, false), 94400);
    assert_eq!(
        db.book(year + 1, "2041-04-01").unwrap().opening,
        Some(55000)
    );
    for conn in [&c, &next] {
        let diff:i64=conn.query_row("SELECT COUNT(*) FROM stock_batch_reconciliation WHERE actual_quantity<>ledger_quantity OR actual_free<>ledger_free",[],|row|row.get(0)).unwrap();
        assert_eq!(diff, 0);
        load_stock(conn, &mut r).unwrap();
        assert_eq!(sum_col(&r.rows, 6), 60000);
        assert_eq!(sum_col(&r.rows, 4), 7000);
    }
    for (date, flow) in [(day, 15000), (correction, -10000)] {
        r.from_date = date.into();
        r.to_date = date.into();
        load_payments(&c, &mut r).unwrap();
        assert_eq!(sum_col(&r.rows, 5), flow);
    }
    // Sell all six purchased units. The single free unit remains in stock at zero cost.
    db.post_sales_invoice(
        year + 1,
        &SalesInvoiceDraft {
            customer_id: 1,
            invoice_date: "2041-04-01".into(),
            payment_mode: "Cash".into(),
            lines: vec![SalesLineDraft {
                product_id: 1,
                quantity_milli: 6000,
                rate_paise: 15000,
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    load_stock(&next, &mut r).unwrap();
    assert_eq!(sum_col(&r.rows, 4), 1000);
    assert_eq!(sum_col(&r.rows, 6), 0);
    drop((next, c, db));
    std::fs::remove_dir_all(root).unwrap();
}
