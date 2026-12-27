// Regenerate the offline guide with cargo test help_capture -- --ignored.
// Rasterize egui's actual tessellated frames without a desktop or a production database.
use super::WorkspacePage::*;
use crate::{database::*, theme};
use eframe::egui::{self, ColorImage, TextureId};
use std::collections::HashMap;

fn paint(
    ctx: &egui::Context,
    output: egui::FullOutput,
    textures: &HashMap<TextureId, ColorImage>,
    name: &str,
) {
    let (w, h) = (1440, 960);
    let mut img = image::RgbImage::from_pixel(w, h, image::Rgb([246, 245, 249]));
    for prim in ctx.tessellate(output.shapes, output.pixels_per_point) {
        let egui::epaint::Primitive::Mesh(mesh) = prim.primitive else {
            continue;
        };
        let tex = &textures[&mesh.texture_id];
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
            let u = b.pos - a.pos;
            let v = c.pos - a.pos;
            let det = u.x * v.y - u.y * v.x;
            if det.abs() < 0.00001 {
                continue;
            }
            let bounds = egui::Rect::from_two_pos(a.pos, b.pos)
                .union(egui::Rect::from_min_max(c.pos, c.pos))
                .intersect(prim.clip_rect);
            for y in bounds.top().floor() as u32..(bounds.bottom().ceil() as u32).min(h) {
                for x in bounds.left().floor() as u32..(bounds.right().ceil() as u32).min(w) {
                    let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                    let j = (p.x * v.y - p.y * v.x) / det;
                    let k = (p.y * u.x - p.x * u.y) / det;
                    let i = 1. - j - k;
                    if i < -0.00001 || j < -0.00001 || k < -0.00001 {
                        continue;
                    }
                    let uv = a.uv + (b.uv - a.uv) * j + (c.uv - a.uv) * k;
                    let tx = ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1);
                    let ty = ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1);
                    let mut t = tex[(tx, ty)].to_array();
                    if a.uv != b.uv || a.uv != c.uv {
                        let px = (uv.x * tex.width() as f32 - 0.5).max(0.);
                        let py = (uv.y * tex.height() as f32 - 0.5).max(0.);
                        let x0 = (px as usize).min(tex.width() - 1);
                        let y0 = (py as usize).min(tex.height() - 1);
                        let x1 = (x0 + 1).min(tex.width() - 1);
                        let y1 = (y0 + 1).min(tex.height() - 1);
                        let fx = px.fract();
                        let fy = py.fract();
                        for n in 0..4 {
                            t[n] = ((1. - fy)
                                * ((1. - fx) * tex[(x0, y0)][n] as f32
                                    + fx * tex[(x1, y0)][n] as f32)
                                + fy * ((1. - fx) * tex[(x0, y1)][n] as f32
                                    + fx * tex[(x1, y1)][n] as f32))
                                .round() as u8;
                        }
                    }
                    let col = [0, 1, 2, 3].map(|n| {
                        (a.color[n] as f32 * i + b.color[n] as f32 * j + c.color[n] as f32 * k)
                            * t[n] as f32
                            / 255.
                    });
                    let dst = img.get_pixel_mut(x, y);
                    for n in 0..3 {
                        dst[n] = (col[n] + dst[n] as f32 * (1. - col[3] / 255.)).round() as u8;
                    }
                }
            }
        }
    }
    img.save(if name == "help" {
        String::from("target/help.png")
    } else {
        format!("docs/screens/{name}.png")
    })
    .unwrap();
}
#[test]
#[ignore = "Regenerates embedded screenshot assets"]
fn help_capture() {
    let root = std::env::temp_dir().join(format!(
        "aster-guide-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let db = Database::open_at(root).unwrap();
    db.create_financial_year(2040).unwrap();
    let conn = db.year_connection(2040).unwrap();
    conn.execute_batch("INSERT INTO company_settings(id,legal_name,state_code) VALUES(1,'Sample Wholesale','33') ON CONFLICT(id) DO UPDATE SET legal_name=excluded.legal_name,state_code=excluded.state_code;
 INSERT INTO customers(id,name,city,state_code) VALUES(1,'Maple Pharmacy','Chennai','33'),(2,'Oak Medicals','Madurai','33');
 INSERT INTO suppliers(id,name,city,state_code) VALUES(1,'Cedar Distributors','Chennai','33');
 INSERT INTO products(id,name,gst_percent) VALUES(1,'Sample dressing pack',5),(2,'Sample bandage',5);").unwrap();
    let y = 2040;
    let day = "2040-04-02";
    let (purchase, _) = db
        .post_purchase(
            y,
            &PurchaseDraft {
                supplier_id: 1,
                supplier_invoice_no: "DEMO-102".into(),
                invoice_date: day.into(),
                lines: vec![PurchaseLineDraft {
                    product_id: 1,
                    batch_no: "LOT-42".into(),
                    expiry_date: "2042-01-01".into(),
                    quantity_milli: 50000,
                    free_quantity_milli: 5000,
                    rate_paise: 10000,
                    mrp_paise: 20000,
                    sale_rate_paise: 15000,
                    ..Default::default()
                }],
                ..Default::default()
            },
        )
        .unwrap();
    db.post_sales_invoice(
        y,
        &SalesInvoiceDraft {
            customer_id: 1,
            invoice_date: day.into(),
            payment_mode: "Cash".into(),
            amount_received_paise: 50000,
            lines: vec![SalesLineDraft {
                product_id: 1,
                quantity_milli: 10000,
                rate_paise: 15000,
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    db.record_supplier_payment(
        y,
        &SupplierPaymentDraft {
            supplier_id: 1,
            payment_date: day.into(),
            payment_mode: "UPI".into(),
            allocations: vec![(purchase, 100000)],
            ..Default::default()
        },
        "Demo",
    )
    .unwrap();
    db.cash_entry(y, day, books::Action::Opening, 200000, "", "Demo")
        .unwrap();
    db.cash_entry(
        y,
        day,
        books::Action::Out,
        12500,
        "Delivery charges",
        "Demo",
    )
    .unwrap();
    let mut app = super::stock::movements::tests::fixture_app();
    app.db = Some(db);
    app.current_user = "Demo".into();
    app.display_name = "Demo".into();
    app.preferences.reduced_motion = true;
    std::fs::create_dir_all("docs/screens").unwrap();
    for (page, name) in [
        (Books, "help"),
        (Books, "day"),
        (Audit, "audit"),
        (Books, "cash"),
        (PurchaseReturns, "purchase-return"),
        (SalesReturns, "sales-return"),
        (Stock, "stock"),
        (Stock, "movements"),
        (Stock, "adjustments"),
        (Accounts, "accounts"),
        (Payments, "suppliers-ledger"),
        (Payments, "customers-ledger"),
        (Payments, "transaction-ledger"),
        (Payments, "payment-history"),
        (Invoices, "invoices"),
        (Sales, "sales"),
        (Purchase, "purchase"),
        (Reports, "reports"),
        (Customers, "customers"),
        (Suppliers, "suppliers"),
        (Products, "products"),
        (Company, "company"),
        (Dashboard, "dashboard"),
        (Dashboard, "about"),
        (UserPreferences, "preferences"),
        (Settings, "settings"),
        (Dashboard, "start"),
    ] {
        if std::env::var_os("ASTER_HELP_CHECK").is_some() && name != "help" {
            continue;
        }
        if let Ok(only) = std::env::var("ASTER_HELP_ONLY") {
            if !only.split(',').any(|id| id == name) {
                continue;
            }
        }
        eprintln!("Capturing {name}");
        let ctx = egui::Context::default();
        theme::set_light_theme(&ctx);
        ctx.set_zoom_factor(1.);
        theme::motion::set_context(&ctx, true, false);
        app.workspace_page = page;
        app.open_pages = vec![page];
        app.document_viewer = Default::default();
        match name {
            "about" => {
                let image = image::load_from_memory(include_bytes!("../../assets/Aster-logo.png"))
                    .unwrap()
                    .to_rgba8();
                app.logo = Some(ctx.load_texture(
                    "about_logo",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width() as usize, image.height() as usize],
                        image.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
                super::about::open(&ctx, &app, false);
            }
            "help" => app.document_viewer.open("day"),
            "cash" => super::books::guide_cash(&ctx, &app),
            "suppliers-ledger" | "customers-ledger" | "transaction-ledger" | "payment-history" => {
                super::accounts::payments::guide(&ctx, &app, name)
            }
            "movements" | "adjustments" => super::stock::guide_tab(&ctx, name == "adjustments"),
            "purchase-return" | "sales-return" => {
                super::purchase_returns::guide_form(&ctx, &app, name == "sales-return")
            }
            _ => {}
        }
        let mut tex = HashMap::<TextureId, ColorImage>::new();
        for frame in 0..5 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1440., 960.),
                    )),
                    time: Some(frame as f64),
                    events: if name == "settings" && frame == 2 {
                        vec![
                            egui::Event::PointerMoved(egui::pos2(680., 500.)),
                            egui::Event::MouseWheel {
                                source: egui::MouseWheelSource::Unknown,
                                phase: egui::TouchPhase::Move,
                                unit: egui::MouseWheelUnit::Point,
                                delta: egui::vec2(0., -1500.),
                                modifiers: Default::default(),
                            },
                        ]
                    } else {
                        vec![]
                    },
                    ..Default::default()
                },
                |ui| {
                    if name == "start" {
                        app.show_year_and_date(ui)
                    } else {
                        app.show_main(ui)
                    }
                },
            );
            for (id, deltas) in out.textures_delta.set.drain() {
                for delta in deltas {
                    let egui::ImageData::Color(data) = delta.image;
                    if let Some([x, y]) = delta.pos {
                        let t = tex.get_mut(&id).unwrap();
                        for j in 0..data.height() {
                            for i in 0..data.width() {
                                t[(x + i, y + j)] = data[(i, j)];
                            }
                        }
                    } else {
                        tex.insert(id, (*data).clone());
                    }
                }
            }
            out.textures_delta.clear();
            if frame == 4 {
                paint(&ctx, out, &tex, name);
                if name == "about" {
                    app.logo = None;
                }
            }
        }
    }
}
