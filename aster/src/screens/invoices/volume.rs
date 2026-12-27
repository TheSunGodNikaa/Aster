use super::*;
use crate::database::Database;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[test]
#[ignore = "large synthetic fiscal year"]
fn shop_volume() {
    let dir = std::env::temp_dir().join(format!(
        "aster-volume-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut app = crate::screens::stock::movements::tests::fixture_app();
    let db = Database::open_at(dir.clone()).unwrap();
    db.create_financial_year(2040).unwrap();
    let c = db.year_connection(2040).unwrap();
    let start = Instant::now();
    c.execute_batch("BEGIN;
    CREATE TEMP TABLE n(i INTEGER PRIMARY KEY);
    WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<100000) INSERT INTO n SELECT i FROM seq;
    INSERT INTO customers(id,name) SELECT i,printf('Buyer %04d',i) FROM n WHERE i<=2000;
    INSERT INTO suppliers(id,name) SELECT i,'Supplier '||i FROM n WHERE i<=500;
    INSERT INTO products(id,name,gst_percent) SELECT i,'Product '||i,18 FROM n WHERE i<=10000;
    INSERT INTO batches(id,product_id,batch_no,expiry_date,mrp_paise,purchase_rate_paise,sale_rate_paise,qty_on_hand_milli)
      SELECT i,i,'B'||i,'2043-01-01',20000,10000,15000,5000 FROM n WHERE i<=10000;
    INSERT INTO purchase_documents(id,purchase_no,supplier_id,supplier_name_snap,supplier_invoice_no,invoice_date,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise)
      SELECT i,'P'||i,1+(i-1)%500,'Supplier '||(1+(i-1)%500),'V'||i,'2040-04-01',50000,4500,4500,0,59000 FROM n WHERE i<=20000;
    INSERT INTO purchase_items(purchase_id,line_no,product_id,batch_id,product_name_snap,gst_basis_points,batch_no_snap,expiry_date_snap,quantity_milli,rate_paise,taxable_paise,cgst_paise,sgst_paise,igst_paise,mrp_paise,sale_rate_paise)
      SELECT i,1,b.product_id,b.id,'Product '||b.id,1800,b.batch_no,b.expiry_date,5000,10000,50000,4500,4500,0,20000,15000 FROM n JOIN batches b ON b.id=1+(i-1)%10000 WHERE i<=20000;
    INSERT INTO sales_invoices(id,invoice_no,customer_id,customer_name_snap,invoice_date,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise,received_paise,payment_mode)
      SELECT i,printf('S%05d',i),1+(i-1)%2000,printf('Buyer %04d',1+(i-1)%2000),date('2040-04-01','+'||((i-1)%365)||' days'),15000,1350,1350,0,17700,0,'Credit' FROM n WHERE i<=50000;
    INSERT INTO sales_invoice_items(id,invoice_id,line_no,product_id,product_name_snap,gst_basis_points,quantity_milli,rate_paise,discount_basis_points,taxable_paise,cgst_paise,sgst_paise,igst_paise)
      SELECT i,i,1,1+(i-1)%10000,'Product '||(1+(i-1)%10000),1800,1000,15000,0,15000,1350,1350,0 FROM n WHERE i<=50000;
    INSERT INTO sales_invoice_batches(invoice_item_id,batch_id,quantity_milli,batch_no_snap,expiry_date_snap)
      SELECT i,b.id,1000,b.batch_no,b.expiry_date FROM n JOIN batches b ON b.id=1+(i-1)%10000 WHERE i<=50000;
    INSERT INTO stock_movements(batch_id,movement_type,reference_type,reference_id,quantity_change_milli)
      SELECT 1+(i-1)%10000,'purchase','purchase',i,5000 FROM n WHERE i<=20000
      UNION ALL SELECT 1+(i-1)%10000,'sale','sales_invoice',i,-1000 FROM n WHERE i<=50000
      UNION ALL SELECT 1+(i-1)%10000,'adjustment','opening_stock',i,CASE WHEN i<=10000 THEN 100 WHEN i<=20000 THEN 100 ELSE -200 END FROM n WHERE i<=30000;
    COMMIT;").unwrap();
    println!("BENCH seed {:?}", start.elapsed());
    let t = Instant::now();
    let d = crate::screens::dashboard::reconciliation_totals(&c, "2041-03-31");
    println!("BENCH dashboard {:?}", t.elapsed());
    assert_eq!(d[2], 885000000);
    let t = Instant::now();
    assert!(!db.products(2040, "Product 9999").unwrap().is_empty());
    println!("BENCH product search {:?}", t.elapsed());
    app.db = Some(db);
    app.selected_year = 2040;
    let mut state = State::default();
    let t = Instant::now();
    load(&app, &mut state);
    assert!(state.error.is_empty(), "{}", state.error);
    println!("BENCH register {} {:?}", state.invoices.len(), t.elapsed());
    drop(state);
    let ctx = egui::Context::default();
    crate::theme::set_light_theme(&ctx);
    for i in 0..5 {
        let t = Instant::now();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400., 900.))),
                time: Some(i as f64),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui, &mut app));
            },
        );
        output.textures_delta.clear();
        println!("BENCH frame {i} {:?}", t.elapsed());
    }
    #[cfg(windows)]
    if let Ok(out) = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "[Diagnostics.Process]::GetProcessById({}).PeakWorkingSet64",
                std::process::id()
            ),
        ])
        .output()
    {
        if let Ok(bytes) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
            println!("BENCH peak process working set {} MiB", bytes / 1048576);
        }
    }
    let mut state = ctx.data_mut(|d| {
        d.remove_temp::<State>(Id::unique("aster_invoice_register_state"))
            .unwrap()
    });
    assert_eq!(state.invoices.len(), 50000);
    let scope = state.scope();
    let v = state.view(&scope);
    assert_eq!(v.totals, [885000000, 0, 885000000]);
    assert!(Arc::ptr_eq(&v, &state.view(&scope)));
    let t = Instant::now();
    state.search = "s00001".into();
    let v = state.view(&scope);
    assert_eq!(v.indices.len(), 1);
    assert_eq!(scope.list[v.indices[0]].id, 1);
    println!("BENCH invoice search {:?}", t.elapsed());
    state.search.clear();
    state.customer = Some("Buyer 0001".into());
    let scope = state.scope();
    assert_eq!(state.view(&scope).indices.len(), 25);
    state.filter = Filter::Paid;
    assert!(state.view(&scope).indices.is_empty());
    for page in ["stock", "accounts"] {
        let ctx = egui::Context::default();
        crate::theme::set_light_theme(&ctx);
        for i in 0..6 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1440. - i as f32 * 14., 900. - i as f32 * 6.),
                )),
                time: Some(1. + i as f64 / 60.),
                ..Default::default()
            };
            input
                .events
                .push(egui::Event::PointerMoved(Pos2::new(215., 650.)));
            input.events.push(egui::Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0., -1.),
                modifiers: Default::default(),
                phase: egui::TouchPhase::Move,
            });
            let t = Instant::now();
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| match page {
                    "stock" => crate::screens::stock::show(ui, &mut app),
                    _ => crate::screens::accounts::show(ui, &mut app),
                });
            });
            out.textures_delta.clear();
            let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
            println!("BENCH {page} {i} {:?} {} meshes", t.elapsed(), meshes.len());
        }
    }
    drop((app, c));
    std::fs::remove_dir_all(dir).unwrap();
}
