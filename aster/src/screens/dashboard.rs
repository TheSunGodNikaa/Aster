use eframe::egui::{self, Align, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use rusqlite::Connection;

use crate::{app::AsterApp, screens::WorkspacePage};

const INK: Color32 = Color32::from_rgb(43, 39, 52);
const MUTED: Color32 = Color32::from_rgb(100, 94, 111);
const SOFT: Color32 = Color32::from_rgb(127, 120, 139);
const PURPLE: Color32 = Color32::from_rgb(91, 65, 139);
const PURPLE_DARK: Color32 = Color32::from_rgb(74, 50, 120);
const PURPLE_PALE: Color32 = Color32::from_rgb(241, 237, 248);
const GREEN: Color32 = Color32::from_rgb(45, 146, 94);
const GREEN_PALE: Color32 = Color32::from_rgb(232, 245, 238);
const AMBER: Color32 = Color32::from_rgb(166, 104, 8);
const AMBER_PALE: Color32 = Color32::from_rgb(254, 243, 220);
const RED: Color32 = Color32::from_rgb(176, 58, 58);
const RED_PALE: Color32 = Color32::from_rgb(253, 240, 240);
const BORDER: Color32 = Color32::from_rgb(226, 223, 232);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period { Today, SevenDays, ThirtyDays }

impl Period {
    fn days(self) -> i64 { match self { Self::Today => 1, Self::SevenDays => 7, Self::ThirtyDays => 30 } }
    fn label(self) -> &'static str { match self { Self::Today => "Today", Self::SevenDays => "7 days", Self::ThirtyDays => "30 days" } }
}

#[derive(Clone, Default)]
struct DashboardData {
    today_sales: i64,
    today_gst: i64,
    today_invoices: i64,
    period_sales: i64,
    period_gst: i64,
    period_invoices: i64,
    receivables: i64,
    overdue_receivables: i64,
    stock_cost: i64,
    low_stock: i64,
    out_of_stock: i64,
    expiring: i64,
    expired: i64,
    daily: Vec<DailyPoint>,
    monthly: Vec<MonthPoint>,
    payments: Vec<PaymentPart>,
    activities: Vec<Activity>,
    watch: Vec<WatchItem>,
    top_products: Vec<(String, i64)>,
}

#[derive(Clone, Default)]
struct DailyPoint { label: String, sales: i64, gst: i64 }
#[derive(Clone, Default)]
struct MonthPoint { label: String, sales: i64, purchases: i64 }
#[derive(Clone, Default)]
struct PaymentPart { mode: String, amount: i64 }
#[derive(Clone, Default)]
struct Activity { kind: String, title: String, detail: String, amount: i64, date: String }
#[derive(Clone, Default)]
struct WatchItem { product: String, batch: String, detail: String, quantity: f64, expiry_days: Option<i64>, critical: bool }
#[derive(Clone)]
struct Cached { year: i32, period: u8, loaded_at: f64, data: Result<DashboardData, String> }

fn money(paise: i64) -> String {
    let rupees = paise / 100;
    let cents = (paise % 100).abs();
    let s = rupees.abs().to_string();
    let mut grouped = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i == 3 || (i > 3 && (i - 3) % 2 == 1) { grouped.push(','); }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!("₹{}{}.{:02}", if rupees < 0 { "-" } else { "" }, grouped, cents)
}

fn period_dates(period: Period, today: &str) -> (String, String) {
    let days = period.days() - 1;
    let start = if days == 0 { today.to_owned() } else {
        // SQLite performs the calendar arithmetic, avoiding local timezone assumptions.
        let mut result = today.to_owned();
        if let Ok(conn) = Connection::open_in_memory() {
            if let Ok(value) = conn.query_row("SELECT date(?1, ?2)", rusqlite::params![today, format!("-{days} days")], |r| r.get::<_, String>(0)) { result = value; }
        }
        result
    };
    (start, today.to_owned())
}

fn load_dashboard(conn: &Connection, period: Period, today: &str) -> Result<DashboardData, String> {
    let (start, end) = period_dates(period, today);
    let mut data = DashboardData::default();

    let today_row = conn.query_row(
        "SELECT COALESCE(SUM(total_paise),0), COALESCE(SUM(cgst_paise+sgst_paise+igst_paise),0), COUNT(*) FROM sales_invoices WHERE status='posted' AND invoice_date=?1",
        [today], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read today's sales: {e}"))?;
    data.today_sales = today_row.0; data.today_gst = today_row.1; data.today_invoices = today_row.2;

    let period_row = conn.query_row(
        "SELECT COALESCE(SUM(total_paise),0), COALESCE(SUM(cgst_paise+sgst_paise+igst_paise),0), COUNT(*) FROM sales_invoices WHERE status='posted' AND invoice_date BETWEEN ?1 AND ?2",
        rusqlite::params![start, end], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read selected-period sales: {e}"))?;
    data.period_sales = period_row.0; data.period_gst = period_row.1; data.period_invoices = period_row.2;

    data.receivables = conn.query_row(
        "SELECT COALESCE(SUM(total_paise-received_paise),0) FROM sales_invoices WHERE status='posted' AND total_paise>received_paise",
        [], |r| r.get(0)
    ).map_err(|e| format!("Read customer receivables: {e}"))?;
    data.overdue_receivables = conn.query_row(
        "SELECT COALESCE(SUM(total_paise-received_paise),0) FROM sales_invoices WHERE status='posted' AND total_paise>received_paise AND invoice_date < date(?1,'-30 days')",
        [today], |r| r.get(0)
    ).map_err(|e| format!("Read aged receivables: {e}"))?;

    let stock_row = conn.query_row(
        "SELECT COALESCE(SUM(b.qty_on_hand_milli*b.purchase_rate_paise/1000),0),\
         COUNT(DISTINCT CASE WHEN p.active=1 AND COALESCE(s.qty,0)>0 AND COALESCE(s.qty,0)<p.reorder_level THEN p.id END),\
         COUNT(DISTINCT CASE WHEN p.active=1 AND COALESCE(s.qty,0)<=0 THEN p.id END)\
         FROM products p LEFT JOIN batches b ON b.product_id=p.id AND b.active=1 \
         LEFT JOIN (SELECT product_id,SUM(qty_on_hand_milli+free_qty_on_hand_milli)/1000.0 AS qty FROM batches WHERE active=1 GROUP BY product_id) s ON s.product_id=p.id",
        [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read stock valuation and alerts: {e}"))?;
    data.stock_cost = stock_row.0; data.low_stock = stock_row.1; data.out_of_stock = stock_row.2;

    let expiry_row = conn.query_row(
        "SELECT COUNT(CASE WHEN b.expiry_date BETWEEN ?1 AND date(?1,'+30 days') THEN 1 END), COUNT(CASE WHEN b.expiry_date < ?1 THEN 1 END) FROM batches b WHERE b.active=1 AND (b.qty_on_hand_milli>0 OR b.free_qty_on_hand_milli>0)",
        [today], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
    ).map_err(|e| format!("Read batch expiry alerts: {e}"))?;
    data.expiring = expiry_row.0; data.expired = expiry_row.1;

    {
        let mut stmt = conn.prepare(
            "WITH RECURSIVE days(n,day) AS (SELECT 0,date(?1) UNION ALL SELECT n+1,date(day,'+1 day') FROM days WHERE n+1<?2) \
             SELECT substr(day,9,2)||'/'||substr(day,6,2), COALESCE(SUM(s.total_paise),0), COALESCE(SUM(s.cgst_paise+s.sgst_paise+s.igst_paise),0) \
             FROM days LEFT JOIN sales_invoices s ON s.invoice_date=days.day AND s.status='posted' GROUP BY days.n,days.day ORDER BY days.n"
        ).map_err(|e| format!("Prepare daily sales chart: {e}"))?;
        let rows = stmt.query_map(rusqlite::params![start, period.days()], |r| Ok(DailyPoint { label:r.get(0)?, sales:r.get(1)?, gst:r.get(2)? }))
            .map_err(|e| format!("Query daily sales chart: {e}"))?;
        for row in rows { data.daily.push(row.map_err(|e| format!("Read daily sales point: {e}"))?); }
    }

    {
        let mut stmt = conn.prepare(
            "WITH RECURSIVE months(n,month) AS (SELECT 0,date(?1,'start of month','-5 months') UNION ALL SELECT n+1,date(month,'+1 month') FROM months WHERE n<5) \
             SELECT substr(month,6,2)||'/'||substr(month,3,2),\
             COALESCE((SELECT SUM(total_paise) FROM sales_invoices WHERE status='posted' AND invoice_date>=month AND invoice_date<date(month,'+1 month')),0),\
             COALESCE((SELECT SUM(total_paise) FROM purchase_documents WHERE status='posted' AND invoice_date>=month AND invoice_date<date(month,'+1 month')),0)\
             FROM months ORDER BY n"
        ).map_err(|e| format!("Prepare monthly comparison chart: {e}"))?;
        let rows = stmt.query_map([today], |r| Ok(MonthPoint { label:r.get(0)?, sales:r.get(1)?, purchases:r.get(2)? }))
            .map_err(|e| format!("Query monthly comparison chart: {e}"))?;
        for row in rows { data.monthly.push(row.map_err(|e| format!("Read monthly comparison point: {e}"))?); }
    }

    {
        let mut stmt = conn.prepare("SELECT payment_mode,COALESCE(SUM(amount_paise),0) FROM sales_payments WHERE payment_date BETWEEN ?1 AND ?2 GROUP BY payment_mode ORDER BY SUM(amount_paise) DESC")
            .map_err(|e| format!("Prepare payment mix: {e}"))?;
        let rows = stmt.query_map(rusqlite::params![start,end], |r| Ok(PaymentPart { mode:r.get(0)?, amount:r.get(1)? }))
            .map_err(|e| format!("Query payment mix: {e}"))?;
        for row in rows { data.payments.push(row.map_err(|e| format!("Read payment mix: {e}"))?); }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT kind,title,detail,amount,activity_date FROM (\
             SELECT 'sale' AS kind, invoice_no||' · '||customer_name_snap AS title, payment_mode||' · Sales invoice' AS detail,total_paise AS amount,invoice_date AS activity_date,id AS sort_id FROM sales_invoices WHERE status='posted' \
             UNION ALL SELECT 'purchase',purchase_no||' · '||supplier_name_snap,'Purchase received',total_paise,invoice_date,id FROM purchase_documents WHERE status='posted' \
             ) ORDER BY activity_date DESC,sort_id DESC LIMIT 8"
        ).map_err(|e| format!("Prepare recent activity: {e}"))?;
        let rows = stmt.query_map([], |r| Ok(Activity { kind:r.get(0)?,title:r.get(1)?,detail:r.get(2)?,amount:r.get(3)?,date:r.get(4)? }))
            .map_err(|e| format!("Query recent activity: {e}"))?;
        for row in rows { data.activities.push(row.map_err(|e| format!("Read recent activity: {e}"))?); }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT p.name,b.batch_no,\
             CASE WHEN b.expiry_date<?1 THEN 'Expired' ELSE 'Expires in '||CAST(julianday(b.expiry_date)-julianday(?1) AS INTEGER)||' days' END,\
             (b.qty_on_hand_milli+b.free_qty_on_hand_milli)/1000.0,\
             CASE WHEN b.expiry_date>=?1 THEN CAST(julianday(b.expiry_date)-julianday(?1) AS INTEGER) ELSE -1 END,\
             CASE WHEN b.expiry_date<?1 THEN 1 ELSE 0 END \
             FROM batches b JOIN products p ON p.id=b.product_id \
             WHERE b.active=1 AND (b.qty_on_hand_milli>0 OR b.free_qty_on_hand_milli>0) \
             AND (b.expiry_date<=date(?1,'+30 days') OR (p.reorder_level>0 AND (SELECT COALESCE(SUM(qty_on_hand_milli+free_qty_on_hand_milli),0)/1000.0 FROM batches bx WHERE bx.product_id=p.id AND bx.active=1)<p.reorder_level)) \
             ORDER BY CASE WHEN b.expiry_date<?1 THEN 0 ELSE 1 END,b.expiry_date LIMIT 7"
        ).map_err(|e| format!("Prepare stock watch list: {e}"))?;
        let rows = stmt.query_map([today], |r| Ok(WatchItem { product:r.get(0)?,batch:r.get(1)?,detail:r.get(2)?,quantity:r.get(3)?,expiry_days:r.get(4)?,critical:r.get::<_,i64>(5)?!=0 }))
            .map_err(|e| format!("Query stock watch list: {e}"))?;
        for row in rows { data.watch.push(row.map_err(|e| format!("Read stock watch item: {e}"))?); }
    }

    {
        let mut stmt = conn.prepare("SELECT product_name_snap,COALESCE(SUM(quantity_milli),0) AS qty FROM sales_invoice_items i JOIN sales_invoices s ON s.id=i.invoice_id WHERE s.status='posted' AND s.invoice_date>=date(?1,'-29 days') AND s.invoice_date<=?1 GROUP BY i.product_id,product_name_snap ORDER BY qty DESC LIMIT 5")
            .map_err(|e| format!("Prepare best sellers: {e}"))?;
        let rows = stmt.query_map([today], |r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))
            .map_err(|e| format!("Query best sellers: {e}"))?;
        for row in rows { data.top_products.push(row.map_err(|e| format!("Read best seller: {e}"))?); }
    }

    Ok(data)
}

pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    let ctx = ui.ctx().clone();
    let period_id = egui::Id::new("aster_dashboard_period");
    let period_code = ctx.data(|d| d.get_temp::<u8>(period_id).unwrap_or(1));
    let mut period = match period_code { 0 => Period::Today, 2 => Period::ThirtyDays, _ => Period::SevenDays };
    let (year, month, day) = crate::date::local_date();
    let today = format!("{year:04}-{month:02}-{day:02}");

    let mut refresh = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("BUSINESS OVERVIEW").size(10.5).strong().color(PURPLE));
            ui.label(RichText::new("Dashboard").size(25.0).strong().color(INK));
            ui.label(RichText::new("A clear view of your billing and stock activity.").size(13.0).color(MUTED));
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ui.add(egui::Button::new("↻  Refresh").fill(Color32::WHITE).stroke(Stroke::new(1.0,BORDER))).clicked() { refresh = true; }
            ui.add_space(8.0);
            ui.label(RichText::new(format!("FY {}–{}",app.selected_year,app.selected_year+1)).size(12.0).color(MUTED));
            ui.add_space(10.0);
            egui::Frame::new().fill(GREEN_PALE).corner_radius(8).inner_margin(egui::Margin::symmetric(9,6)).show(ui,|ui|{ui.label(RichText::new("● Database connected").size(11.5).color(Color32::from_rgb(38,110,72)));});
        });
    });
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("ANALYTICS PERIOD").size(10.0).strong().color(SOFT));
        ui.add_space(6.0);
        for p in [Period::Today,Period::SevenDays,Period::ThirtyDays] {
            let selected = period==p;
            let button=egui::Button::new(RichText::new(p.label()).size(11.5).color(if selected {PURPLE_DARK} else {MUTED}).strong())
                .fill(if selected {PURPLE_PALE} else {Color32::WHITE})
                .stroke(Stroke::new(1.0,if selected {PURPLE.gamma_multiply(0.25)} else {BORDER}));
            if ui.add(button).clicked(){period=p;refresh=true;}
        }
    });
    ctx.data_mut(|d|d.insert_temp(period_id,match period {Period::Today=>0,Period::SevenDays=>1,Period::ThirtyDays=>2}));

    let cache_id=egui::Id::new("aster_dashboard_data_cache");
    let now=ui.input(|i|i.time);
    let cached=ctx.data(|d|d.get_temp::<Cached>(cache_id));
    let period_num=match period {Period::Today=>0,Period::SevenDays=>1,Period::ThirtyDays=>2};
    let should_load=refresh || cached.as_ref().map(|c|c.year!=app.selected_year||c.period!=period_num||now-c.loaded_at>30.0).unwrap_or(true);
    if should_load {
        let result=match &app.db {
            Some(db)=>db.year_connection(app.selected_year).and_then(|conn|load_dashboard(&conn,period,&today)),
            None=>Err("The database is not connected.".to_owned()),
        };
        ctx.data_mut(|d|d.insert_temp(cache_id,Cached{year:app.selected_year,period:period_num,loaded_at:now,data:result}));
    }
    let cached=ctx.data(|d|d.get_temp::<Cached>(cache_id));
    let Some(cached)=cached else {ui.label("Loading dashboard…");return;};
    let data=match cached.data {Ok(data)=>data,Err(error)=>{panel(ui,|ui|{ui.label(RichText::new("Dashboard data could not be loaded").strong().color(RED));ui.label(RichText::new(error).color(MUTED));if ui.button("Retry").clicked(){ctx.data_mut(|d|d.insert_temp(cache_id,Cached{year:0,period:255,loaded_at:0.0,data:Err("Refresh requested".into())}));}});return;}};

    ui.add_space(14.0);
    let metrics=[
        ("Today's sales".to_owned(),money(data.today_sales),format!("{} invoices · GST {}",data.today_invoices,money(data.today_gst)),PURPLE),
        (format!("{} sales",period.label()),money(data.period_sales),format!("{} invoices · GST {}",data.period_invoices,money(data.period_gst)),GREEN),
        ("Receivables".to_owned(),money(data.receivables),format!("{} aged over 30 days",money(data.overdue_receivables)),AMBER),
        ("Stock at purchase cost".to_owned(),money(data.stock_cost),format!("{} low · {} out of stock",data.low_stock,data.out_of_stock),PURPLE),
    ];
    ui.columns(4,|cols|for (i,col) in cols.iter_mut().enumerate(){metric_card(col,&metrics[i].0,&metrics[i].1,&metrics[i].2,metrics[i].3);});
    ui.add_space(14.0);

    let full=ui.available_width();let gap=14.0;let left=(full-gap)*0.64;let right=full-gap-left;
    ui.horizontal_top(|ui|{ui.spacing_mut().item_spacing.x=gap;ui.allocate_ui_with_layout(Vec2::new(left,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Sales & GST overview","Daily billing value and tax collected");ui.add_space(8.0);line_chart(ui,&data.daily);ui.add_space(6.0);ui.horizontal(|ui|{legend(ui,PURPLE,"Sales");legend(ui,GREEN,"GST collected");ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(format!("{} total",money(data.period_sales))).strong().color(INK));});});});});ui.allocate_ui_with_layout(Vec2::new(right,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Quick actions","Go directly to everyday tasks");ui.add_space(10.0);for (label,page) in [("＋  New sales invoice",WorkspacePage::Sales),("＋  Record purchase",WorkspacePage::Purchase),("＋  Add product",WorkspacePage::Products),("▦  Check stock",WorkspacePage::Stock),("▤  Open reports",WorkspacePage::Reports)]{if ui.add_sized([ui.available_width(),34.0],egui::Button::new(RichText::new(label).size(12.0).strong()).fill(Color32::from_rgb(250,249,252)).stroke(Stroke::new(1.0,BORDER))).clicked(){app.open_page(page);}}});});});

    ui.add_space(14.0);
    ui.horizontal_top(|ui|{ui.spacing_mut().item_spacing.x=gap;ui.allocate_ui_with_layout(Vec2::new(left,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Sales vs purchases","Monthly posted totals · comparison, not profit");ui.add_space(8.0);bar_chart(ui,&data.monthly);legend(ui,PURPLE,"Sales");legend(ui,Color32::from_rgb(170,158,194),"Purchases");});});ui.allocate_ui_with_layout(Vec2::new(right,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Payment mix",&format!("Recorded receipts · {}",period.label()));payment_mix(ui,&data.payments);});});});

    ui.add_space(14.0);
    ui.horizontal_top(|ui|{ui.spacing_mut().item_spacing.x=gap;ui.allocate_ui_with_layout(Vec2::new(left,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Recent activity","Latest posted sales and purchases");ui.add_space(8.0);if data.activities.is_empty(){empty(ui,"No posted transactions yet.");}else{for item in &data.activities{activity_row(ui,item);}}});});ui.allocate_ui_with_layout(Vec2::new(right,0.0),egui::Layout::top_down(Align::Min),|ui|{panel(ui,|ui|{section_title(ui,"Stock & expiry watch","Batches needing attention");ui.add_space(8.0);ui.horizontal_wrapped(|ui|{status_pill(ui,&format!("{} low stock",data.low_stock),AMBER_PALE,AMBER);status_pill(ui,&format!("{} expiring",data.expiring),RED_PALE,RED);status_pill(ui,&format!("{} expired",data.expired),RED_PALE,RED);});ui.add_space(8.0);if data.watch.is_empty(){empty(ui,"No low-stock or near-expiry batches found.");}else{for item in &data.watch{watch_row(ui,item);}}});});});

    if !data.top_products.is_empty(){ui.add_space(14.0);panel(ui,|ui|{section_title(ui,"Top-selling products","By quantity sold in the last 30 days");ui.add_space(8.0);for (name,qty) in &data.top_products{ui.horizontal(|ui|{ui.label(RichText::new(name).size(12.0).color(INK));ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(format_quantity(*qty)).size(11.5).strong().color(PURPLE));});});ui.add_space(4.0);}});}
    ui.add_space(18.0);
    ui.horizontal(|ui|{ui.label(RichText::new(format!("Ready  ·  FY {}–{}  ·  Updated just now",app.selected_year,app.selected_year+1)).size(10.5).color(SOFT));});
}

fn panel(ui:&mut egui::Ui,content:impl FnOnce(&mut egui::Ui)){egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0,BORDER)).corner_radius(12.0).inner_margin(egui::Margin::same(15)).show(ui,|ui|content(ui));}
fn metric_card(ui:&mut egui::Ui,title:&str,value:&str,note:&str,accent:Color32){egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0,BORDER)).corner_radius(12.0).inner_margin(egui::Margin::same(14)).show(ui,|ui|{ui.set_min_height(100.0);ui.horizontal(|ui|{ui.label(RichText::new(title).size(11.5).strong().color(MUTED));ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{ui.painter().circle_filled(ui.cursor().min+Vec2::new(0.0,7.0),4.0,accent);});});ui.add_space(6.0);ui.label(RichText::new(value).size(22.0).strong().color(INK));ui.add_space(2.0);ui.label(RichText::new(note).size(10.5).color(SOFT));});}
fn section_title(ui:&mut egui::Ui,title:&str,subtitle:&str){ui.label(RichText::new(title).size(15.0).strong().color(INK));ui.label(RichText::new(subtitle).size(10.5).color(MUTED));}
fn legend(ui:&mut egui::Ui,color:Color32,label:&str){ui.horizontal(|ui|{let (r,_)=ui.allocate_exact_size(Vec2::new(14.0,8.0),Sense::hover());ui.painter().line_segment([r.left_center(),r.right_center()],Stroke::new(2.0,color));ui.label(RichText::new(label).size(10.0).color(MUTED));});}
fn empty(ui:&mut egui::Ui,text:&str){ui.add_space(10.0);ui.label(RichText::new(text).size(11.5).color(SOFT));ui.add_space(8.0);}
fn status_pill(ui:&mut egui::Ui,text:&str,bg:Color32,fg:Color32){egui::Frame::new().fill(bg).corner_radius(20.0).inner_margin(egui::Margin::symmetric(7,4)).show(ui,|ui|{ui.label(RichText::new(text).size(9.5).strong().color(fg));});}
fn format_quantity(milli:i64)->String{let q=milli as f64/1000.0;if (q-q.round()).abs()<0.0001{format!("{} units",q.round() as i64)}else{format!("{q:.3} units")}}

fn line_chart(ui:&mut egui::Ui,points:&[DailyPoint]){
    let width=ui.available_width();let height=178.0;let (rect,_)=ui.allocate_exact_size(Vec2::new(width,height),Sense::hover());let p=ui.painter();let plot=Rect::from_min_max(rect.min+Vec2::new(38.0,8.0),rect.max-Vec2::new(8.0,23.0));
    if points.is_empty(){p.text(rect.center(),egui::Align2::CENTER_CENTER,"No sales data for this period",FontId::proportional(11.0),SOFT);return;}
    let max=points.iter().map(|v|v.sales.max(v.gst)).max().unwrap_or(0).max(100) as f32;
    for i in 0..=3{let y=plot.bottom()-plot.height()*i as f32/3.0;p.line_segment([Pos2::new(plot.left(),y),Pos2::new(plot.right(),y)],Stroke::new(1.0,Color32::from_rgb(240,238,244)));p.text(Pos2::new(plot.left()-5.0,y),egui::Align2::RIGHT_CENTER,compact_money((max*i as f32/3.0) as i64),FontId::proportional(8.5),SOFT);}
    let coords=|index:usize,value:i64|Pos2::new(plot.left()+if points.len()>1{plot.width()*index as f32/(points.len()-1) as f32}else{plot.width()/2.0},plot.bottom()-(value.max(0) as f32/max)*plot.height());
    for (values,color) in [ (points.iter().map(|x|x.sales).collect::<Vec<_>>(),PURPLE),(points.iter().map(|x|x.gst).collect::<Vec<_>>(),GREEN) ]{let pts:Vec<Pos2>=values.iter().enumerate().map(|(i,v)|coords(i,*v)).collect();if pts.len()>1{p.add(egui::Shape::line(pts.clone(),Stroke::new(2.2,color)));}for pt in pts{p.circle_filled(pt,3.0,color);}}
    let step=(points.len()/5).max(1);for (i,v) in points.iter().enumerate(){if i%step==0||i+1==points.len(){let x=coords(i,0).x;p.text(Pos2::new(x,plot.bottom()+13.0),egui::Align2::CENTER_CENTER,&v.label,FontId::proportional(8.5),SOFT);}}
}
fn compact_money(paise:i64)->String{let v=paise as f64/100.0;if v>=100000.0{format!("₹{:.0}L",v/100000.0)}else if v>=1000.0{format!("₹{:.0}k",v/1000.0)}else{format!("₹{:.0}",v)}}
fn bar_chart(ui:&mut egui::Ui,points:&[MonthPoint]){let width=ui.available_width();let height=158.0;let (rect,_)=ui.allocate_exact_size(Vec2::new(width,height),Sense::hover());let p=ui.painter();let plot=Rect::from_min_max(rect.min+Vec2::new(8.0,8.0),rect.max-Vec2::new(8.0,23.0));if points.is_empty(){p.text(rect.center(),egui::Align2::CENTER_CENTER,"No monthly data",FontId::proportional(11.0),SOFT);return;}let max=points.iter().map(|v|v.sales.max(v.purchases)).max().unwrap_or(0).max(100) as f32;let group=plot.width()/points.len() as f32;for (i,v) in points.iter().enumerate(){let center=plot.left()+group*(i as f32+0.5);let bw=(group*0.25).min(16.0);let hs=v.sales as f32/max*plot.height();let hp=v.purchases as f32/max*plot.height();p.rect_filled(Rect::from_min_max(Pos2::new(center-bw-1.0,plot.bottom()-hs),Pos2::new(center-1.0,plot.bottom())),3.0,PURPLE);p.rect_filled(Rect::from_min_max(Pos2::new(center+1.0,plot.bottom()-hp),Pos2::new(center+bw+1.0,plot.bottom())),3.0,Color32::from_rgb(170,158,194));p.text(Pos2::new(center,plot.bottom()+12.0),egui::Align2::CENTER_CENTER,&v.label,FontId::proportional(8.5),SOFT);}}
fn payment_mix(ui:&mut egui::Ui,parts:&[PaymentPart]){let total:i64=parts.iter().map(|p|p.amount).sum();if total<=0{empty(ui,"No recorded receipts in this period.");return;}let colors=[PURPLE,GREEN,Color32::from_rgb(170,158,194),AMBER,Color32::from_rgb(80,130,160)];let width=ui.available_width();let (rect,_)=ui.allocate_exact_size(Vec2::new(width,12.0),Sense::hover());let mut x=rect.left();for (i,item) in parts.iter().enumerate(){let w=rect.width()*item.amount as f32/total as f32;ui.painter().rect_filled(Rect::from_min_max(Pos2::new(x,rect.top()),Pos2::new(x+w,rect.bottom())),2.0,colors[i%colors.len()]);x+=w;}ui.add_space(12.0);for (i,item) in parts.iter().enumerate(){ui.horizontal(|ui|{ui.painter().circle_filled(ui.cursor().min+Vec2::new(3.0,7.0),3.5,colors[i%colors.len()]);ui.add_space(8.0);ui.label(RichText::new(&item.mode).size(11.0).color(INK));ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(format!("{}%  ·  {}",item.amount*100/total,money(item.amount))).size(10.0).color(MUTED));});});}}
fn activity_row(ui:&mut egui::Ui,item:&Activity){ui.horizontal(|ui|{let (r,_)=ui.allocate_exact_size(Vec2::splat(28.0),Sense::hover());let (bg,fg)=if item.kind=="sale"{(PURPLE_PALE,PURPLE)}else{(GREEN_PALE,GREEN)};ui.painter().rect_filled(r,6.0,bg);ui.painter().text(r.center(),egui::Align2::CENTER_CENTER,if item.kind=="sale"{"↗"}else{"▦"},FontId::proportional(14.0),fg);ui.vertical(|ui|{ui.label(RichText::new(&item.title).size(11.0).strong().color(INK));ui.label(RichText::new(format!("{}  ·  {}",item.detail,item.date)).size(9.5).color(SOFT));});ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(money(item.amount)).size(10.5).strong().color(INK));});});ui.add_space(6.0);ui.separator();ui.add_space(6.0);}
fn watch_row(ui:&mut egui::Ui,item:&WatchItem){ui.horizontal(|ui|{ui.vertical(|ui|{ui.label(RichText::new(&item.product).size(10.8).strong().color(INK));ui.label(RichText::new(format!("Batch {}  ·  {}",item.batch,item.detail)).size(9.3).color(SOFT));});ui.with_layout(egui::Layout::right_to_left(Align::Center),|ui|{let (bg,fg)=if item.critical{(RED_PALE,RED)}else if item.expiry_days.map(|d|d<=30).unwrap_or(false){(AMBER_PALE,AMBER)}else{(PURPLE_PALE,PURPLE)};egui::Frame::new().fill(bg).corner_radius(10.0).inner_margin(egui::Margin::symmetric(6,4)).show(ui,|ui|{ui.label(RichText::new(format!("{} left",item.quantity)).size(9.5).strong().color(fg));});});});ui.add_space(6.0);ui.separator();ui.add_space(6.0);}
