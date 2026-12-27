// Aster dashboard screen.
//
// UI follows the Stitch design (tokens: 12px card radius, 20px card padding, 16px KPI gap,
// 24px section gap, 1.75fr / 1fr two-column rows). The data layer (SQL, structs, `money`,
// `load_dashboard`) is unchanged; only the presentation below it was rewritten.

use std::{cell::Cell, sync::Arc, time::Duration};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Layout, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use rusqlite::Connection;

use crate::{app::AsterApp, screens::WorkspacePage};

// ---- colours come from theme.rs (single source of truth) ---------------------------------
use crate::theme::color as c;
const INK: Color32 = c::ON_SURFACE;
const MUTED: Color32 = c::ON_SURFACE_VARIANT;
const SOFT: Color32 = c::OUTLINE;
const PURPLE: Color32 = c::PRIMARY;
const PURPLE_DARK: Color32 = c::PRIMARY_DEEP;
const PURPLE_INK: Color32 = c::ON_PRIMARY_CONTAINER;
const PURPLE_PALE: Color32 = c::PRIMARY_CONTAINER;
const PURPLE_SOFT: Color32 = c::PRIMARY_SOFT;
const PURPLE_BAR: Color32 = c::PRIMARY_SOFT;
const GREEN: Color32 = c::SUCCESS;
const GREEN_INK: Color32 = c::ON_SUCCESS_CONTAINER;
const GREEN_PALE: Color32 = c::SUCCESS_CONTAINER;
const AMBER: Color32 = c::WARNING;
const AMBER_INK: Color32 = c::ON_WARNING_CONTAINER;
const AMBER_PALE: Color32 = c::WARNING_CONTAINER;
const RED: Color32 = c::ERROR;
const RED_INK: Color32 = c::ON_ERROR_CONTAINER;
const RED_PALE: Color32 = c::ERROR_CONTAINER;
const BORDER: Color32 = c::OUTLINE_VARIANT;
const SURFACE: Color32 = c::SURFACE;
const SURFACE_LOW: Color32 = c::SURFACE_LOW;

const CARD_PAD: f32 = 20.0;
const GUTTER: f32 = 24.0;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Today,
    SevenDays,
    ThirtyDays,
}

impl Period {
    fn days(self) -> i64 {
        match self {
            Self::Today => 1,
            Self::SevenDays => 7,
            Self::ThirtyDays => 30,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Today => "Working day",
            Self::SevenDays => "7 days",
            Self::ThirtyDays => "30 days",
        }
    }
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
struct DailyPoint {
    label: String,
    sales: i64,
    gst: i64,
}
#[derive(Clone, Default)]
struct MonthPoint {
    label: String,
    sales: i64,
    purchases: i64,
}
#[derive(Clone, Default)]
struct PaymentPart {
    mode: String,
    amount: i64,
}
#[derive(Clone, Default)]
struct Activity {
    kind: String,
    title: String,
    detail: String,
    amount: i64,
    date: String,
}
#[derive(Clone, Default)]
struct WatchItem {
    product: String,
    batch: String,
    detail: String,
    quantity: f64,
    expiry_days: Option<i64>,
    critical: bool,
}
#[derive(Clone)]
struct Cached {
    year: i32,
    period: u8,
    working_date: String,
    loaded_at: f64,
    data: Result<DashboardData, String>,
}

fn money(paise: i64) -> String {
    let rupees = paise / 100;
    let cents = (paise % 100).abs();
    let s = rupees.abs().to_string();
    let mut grouped = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i == 3 || (i > 3 && (i - 3) % 2 == 1) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    format!(
        "₹{}{}.{:02}",
        if rupees < 0 { "-" } else { "" },
        grouped,
        cents
    )
}

fn period_dates(period: Period, today: &str) -> (String, String) {
    let days = period.days() - 1;
    let start = if days == 0 {
        today.to_owned()
    } else {
        // SQLite performs the calendar arithmetic, avoiding local timezone assumptions.
        let mut result = today.to_owned();
        if let Ok(conn) = Connection::open_in_memory() {
            if let Ok(value) = conn.query_row(
                "SELECT date(?1, ?2)",
                rusqlite::params![today, format!("-{days} days")],
                |r| r.get::<_, String>(0),
            ) {
                result = value;
            }
        }
        result
    };
    (start, today.to_owned())
}

#[cfg(test)]
mod dashboard_date_tests {
    use super::*;
    #[test]
    fn working_day_controls_sales_and_chart_not_wall_clock() {
        let root = std::env::temp_dir().join(format!(
            "aster-dashboard-date-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = crate::database::Database::open_at(root.clone()).unwrap();
        db.create_financial_year(2040).unwrap();
        let conn = db.year_connection(2040).unwrap();
        conn.execute_batch("INSERT INTO customers(id,name) VALUES(1,'Test customer');
            INSERT INTO sales_invoices(id,invoice_no,customer_id,customer_name_snap,invoice_date,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise,received_paise,payment_mode)
            VALUES(1,'S1',1,'Test customer','2040-12-22',10000,0,0,0,10000,0,'Credit'),
            (2,'S2',1,'Test customer','2041-03-11',20000,0,0,0,20000,0,'Credit');").unwrap();
        let day = crate::date::parse_dmy_or_iso("11/03/2041")
            .map(crate::date::format_iso)
            .unwrap();
        let selected = load_dashboard(&conn, Period::Today, &day, "2040-12-22").unwrap();
        assert_eq!(selected.today_sales, 20000);
        assert_eq!(selected.daily.len(), 1);
        assert_eq!(selected.daily[0].label, "11/03");
        assert_eq!(selected.daily[0].sales, 20000);
        let week = load_dashboard(&conn, Period::SevenDays, &day, "2040-12-22").unwrap();
        assert_eq!(week.daily.first().unwrap().label, "05/03");
        assert_eq!(week.daily.last().unwrap().label, "11/03");
        assert_eq!(week.period_sales, 20000);
        conn.execute_batch("INSERT INTO sales_returns(id,return_no,invoice_id,customer_id,return_date,reason,notes,created_by,taxable,cgst,sgst,igst,total) VALUES (1,'CN-1',2,1,'2041-03-12','Wrong item','','admin',5000,0,0,0,5000);").unwrap();
        let credit_day = load_dashboard(&conn, Period::Today, "2041-03-12", "2040-12-22").unwrap();
        assert_eq!(credit_day.today_sales, -5000);
        assert_eq!(credit_day.daily[0].sales, -5000);
        assert_eq!(credit_day.receivables, 25000);
        assert_eq!(credit_day.monthly.len(), 6);
        assert_eq!(credit_day.monthly.last().unwrap().sales, 15000);
        drop(conn);
        drop(db);
        let _ = std::fs::remove_dir_all(root);
    }
}

fn load_dashboard(
    conn: &Connection,
    period: Period,
    today: &str,
    calendar_date: &str,
) -> Result<DashboardData, String> {
    let (start, end) = period_dates(period, today);
    let mut data = DashboardData::default();

    let today_row = conn.query_row(
        "SELECT COALESCE(SUM(total_paise),0), COALESCE(SUM(cgst_paise+sgst_paise+igst_paise),0), COALESCE(SUM(adjustment=0),0) FROM sales_financial_events WHERE status='posted' AND invoice_date=?1",
        [today], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read today's sales: {e}"))?;
    data.today_sales = today_row.0;
    data.today_gst = today_row.1;
    data.today_invoices = today_row.2;

    let period_row = conn.query_row(
        "SELECT COALESCE(SUM(total_paise),0), COALESCE(SUM(cgst_paise+sgst_paise+igst_paise),0), COALESCE(SUM(adjustment=0),0) FROM sales_financial_events WHERE status='posted' AND invoice_date BETWEEN ?1 AND ?2",
        rusqlite::params![start, end], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read selected-period sales: {e}"))?;
    data.period_sales = period_row.0;
    data.period_gst = period_row.1;
    data.period_invoices = period_row.2;

    data.receivables = conn.query_row(
        "WITH balances AS (
            SELECT customer_id,SUM(total_paise-received_paise) AS due
            FROM net_sales_invoices WHERE status='posted' GROUP BY customer_id
         )
         SELECT COALESCE(SUM(MAX(0,c.opening_balance_paise-COALESCE(t.opening_paid_paise,0)+COALESCE(b.due,0))),0)
         FROM customers c LEFT JOIN customer_opening_receipt_totals t ON c.id=t.customer_id
         LEFT JOIN balances b ON b.customer_id=c.id",
        [], |r| r.get(0)
    ).map_err(|e| format!("Read customer receivables: {e}"))?;
    data.overdue_receivables = conn.query_row(
        "SELECT COALESCE(SUM(total_paise-received_paise),0) FROM net_sales_invoices WHERE status='posted' AND total_paise>received_paise AND invoice_date < date(?1,'-30 days')",
        [calendar_date], |r| r.get(0)
    ).map_err(|e| format!("Read aged receivables: {e}"))?;

    let stock_row = conn.query_row(
        "SELECT COALESCE(SUM(b.qty_on_hand_milli*b.purchase_rate_paise/1000),0),\
         COUNT(DISTINCT CASE WHEN p.active=1 AND COALESCE(s.qty,0)>0 AND COALESCE(s.qty,0)<p.reorder_level THEN p.id END),\
         COUNT(DISTINCT CASE WHEN p.active=1 AND COALESCE(s.qty,0)<=0 THEN p.id END)\
         FROM products p LEFT JOIN batches b ON b.product_id=p.id AND b.active=1 \
         LEFT JOIN (SELECT product_id,SUM(qty_on_hand_milli+free_qty_on_hand_milli)/1000.0 AS qty FROM batches WHERE active=1 GROUP BY product_id) s ON s.product_id=p.id",
        [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).map_err(|e| format!("Read stock valuation and alerts: {e}"))?;
    data.stock_cost = stock_row.0;
    data.low_stock = stock_row.1;
    data.out_of_stock = stock_row.2;

    let expiry_row = conn.query_row(
        "SELECT COUNT(CASE WHEN b.expiry_date BETWEEN ?1 AND date(?1,'+30 days') THEN 1 END), COUNT(CASE WHEN b.expiry_date < ?1 THEN 1 END) FROM batches b WHERE b.active=1 AND (b.qty_on_hand_milli>0 OR b.free_qty_on_hand_milli>0)",
        [calendar_date], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
    ).map_err(|e| format!("Read batch expiry alerts: {e}"))?;
    data.expiring = expiry_row.0;
    data.expired = expiry_row.1;

    {
        let mut stmt = conn.prepare(
            "WITH RECURSIVE days(n,day) AS (
                SELECT 0,date(?1) UNION ALL SELECT n+1,date(day,'+1 day') FROM days WHERE n+1<?2
             ), daily AS (
                SELECT invoice_date,SUM(total_paise) AS sales,SUM(cgst_paise+sgst_paise+igst_paise) AS gst
                FROM sales_financial_events WHERE status='posted' AND invoice_date BETWEEN ?1 AND ?3
                GROUP BY invoice_date
             )
             SELECT substr(day,9,2)||'/'||substr(day,6,2),COALESCE(s.sales,0),COALESCE(s.gst,0)
             FROM days LEFT JOIN daily s ON s.invoice_date=days.day ORDER BY days.n"
        ).map_err(|e| format!("Prepare daily sales chart: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![start, period.days(), end], |r| {
                Ok(DailyPoint {
                    label: r.get(0)?,
                    sales: r.get(1)?,
                    gst: r.get(2)?,
                })
            })
            .map_err(|e| format!("Query daily sales chart: {e}"))?;
        for row in rows {
            data.daily
                .push(row.map_err(|e| format!("Read daily sales point: {e}"))?);
        }
    }

    {
        let mut stmt = conn.prepare(
            "WITH RECURSIVE months(n,month) AS (
                SELECT 0,date(?1,'start of month','-5 months') UNION ALL SELECT n+1,date(month,'+1 month') FROM months WHERE n<5
             ), sales AS (
                SELECT substr(invoice_date,1,7) AS bucket,SUM(total_paise) AS amount FROM sales_financial_events
                WHERE status='posted' AND invoice_date>=date(?1,'start of month','-5 months')
                AND invoice_date<date(?1,'start of month','+1 month') GROUP BY bucket
             ), purchases AS (
                SELECT substr(event_date,1,7) AS bucket,SUM(total) AS amount FROM purchase_financial_events
                WHERE event_date>=date(?1,'start of month','-5 months')
                AND event_date<date(?1,'start of month','+1 month') GROUP BY bucket
             )
             SELECT substr(month,6,2)||'/'||substr(month,3,2),COALESCE(s.amount,0),COALESCE(p.amount,0)
             FROM months LEFT JOIN sales s ON s.bucket=substr(month,1,7)
             LEFT JOIN purchases p ON p.bucket=substr(month,1,7) ORDER BY n"
        ).map_err(|e| format!("Prepare monthly comparison chart: {e}"))?;
        let rows = stmt
            .query_map([today], |r| {
                Ok(MonthPoint {
                    label: r.get(0)?,
                    sales: r.get(1)?,
                    purchases: r.get(2)?,
                })
            })
            .map_err(|e| format!("Query monthly comparison chart: {e}"))?;
        for row in rows {
            data.monthly
                .push(row.map_err(|e| format!("Read monthly comparison point: {e}"))?);
        }
    }

    {
        let mut stmt = conn.prepare("SELECT mode,SUM(flow) FROM book_events WHERE kind='Receipt' AND day BETWEEN ?1 AND ?2 GROUP BY mode ORDER BY SUM(flow) DESC")
            .map_err(|e| format!("Prepare payment mix: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![start, end], |r| {
                Ok(PaymentPart {
                    mode: r.get(0)?,
                    amount: r.get(1)?,
                })
            })
            .map_err(|e| format!("Query payment mix: {e}"))?;
        for row in rows {
            data.payments
                .push(row.map_err(|e| format!("Read payment mix: {e}"))?);
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT kind,title,detail,amount,activity_date FROM (\
             SELECT 'sale' AS kind, invoice_no||' · '||customer_name_snap AS title, payment_mode||' · Sales invoice' AS detail,total_paise AS amount,invoice_date AS activity_date,id AS sort_id FROM sales_invoices WHERE status='posted' \
             UNION ALL SELECT 'purchase',purchase_no||' · '||supplier_name_snap,'Purchase received',total_paise,invoice_date,id FROM purchase_documents WHERE status='posted' \
             ) ORDER BY activity_date DESC,sort_id DESC LIMIT 8"
        ).map_err(|e| format!("Prepare recent activity: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Activity {
                    kind: r.get(0)?,
                    title: r.get(1)?,
                    detail: r.get(2)?,
                    amount: r.get(3)?,
                    date: r.get(4)?,
                })
            })
            .map_err(|e| format!("Query recent activity: {e}"))?;
        for row in rows {
            data.activities
                .push(row.map_err(|e| format!("Read recent activity: {e}"))?);
        }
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
        let rows = stmt
            .query_map([calendar_date], |r| {
                Ok(WatchItem {
                    product: r.get(0)?,
                    batch: r.get(1)?,
                    detail: r.get(2)?,
                    quantity: r.get(3)?,
                    expiry_days: r.get(4)?,
                    critical: r.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(|e| format!("Query stock watch list: {e}"))?;
        for row in rows {
            data.watch
                .push(row.map_err(|e| format!("Read stock watch item: {e}"))?);
        }
    }

    {
        let mut stmt = conn.prepare("SELECT product_name_snap,COALESCE(SUM(quantity_milli),0) AS qty FROM sales_item_events WHERE invoice_date>=date(?1,'-29 days') AND invoice_date<=?1 GROUP BY product_id,product_name_snap HAVING qty>0 ORDER BY qty DESC LIMIT 5")
            .map_err(|e| format!("Prepare best sellers: {e}"))?;
        let rows = stmt
            .query_map([today], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(|e| format!("Query best sellers: {e}"))?;
        for row in rows {
            data.top_products
                .push(row.map_err(|e| format!("Read best seller: {e}"))?);
        }
    }

    Ok(data)
}

// =========================================================================================
//  UI
// =========================================================================================

/// Where a click should take the user. Mapped to `WorkspacePage` once drawing is finished.
#[derive(Clone, Copy)]
enum Go {
    Sales,
    Purchase,
    Products,
    Stock,
    Reports,
}

#[derive(Clone, Copy)]
enum Icon {
    Plus,
    Receipt,
    Box,
    Grid,
    Bars,
    Warning,
    Refresh,
}

/// Time-based animation helper. `page_*` restarts whenever the screen is (re)opened,
/// `data_*` restarts on refresh / period change (count-ups, chart draw-in).
#[derive(Clone)]
struct Motion {
    ctx: egui::Context,
    now: f64,
    page_born: f64,
    data_born: f64,
}

impl Motion {
    fn progress(&self, born: f64, delay: f64, dur: f64) -> f32 {
        let raw = ((self.now - born - delay) / dur).clamp(0.0, 1.0) as f32;
        if raw < 1.0 {
            self.ctx.request_repaint();
        }
        ease_out(raw)
    }
    fn page(&self, delay: f64, dur: f64) -> f32 {
        self.progress(self.page_born, delay, dur)
    }
    fn data(&self, delay: f64, dur: f64) -> f32 {
        self.progress(self.data_born, delay, dur)
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    // Content is capped at 1400px and centred, like the design's `max-w-[1400px] mx-auto`.
    let avail = ui.available_width();
    let content_w = avail.min(1400.0);
    let side = ((avail - content_w) / 2.0).max(0.0);
    let nav: Cell<Option<Go>> = Cell::new(None);
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(content_w);
            page(ui, &*app, &nav);
        });
    });
    if let Some(go) = nav.take() {
        app.open_page(match go {
            Go::Sales => WorkspacePage::Sales,
            Go::Purchase => WorkspacePage::Purchase,
            Go::Products => WorkspacePage::Products,
            Go::Stock => WorkspacePage::Stock,
            Go::Reports => WorkspacePage::Reports,
        });
    }
}

struct Kpi {
    label: String,
    badge: String,
    badge_bg: Color32,
    badge_fg: Color32,
    value: KpiValue,
    value_color: Color32,
    sub: String,
    go: Go,
}

enum KpiValue {
    Money(i64),
    Count(i64),
}

struct FeedRow {
    kind: u8, // 0 sale, 1 purchase, 2 alert
    title: String,
    detail: String,
    main: String,
    main_color: Color32,
    sub: String,
    sub_color: Color32,
    go: Go,
}

fn page(ui: &mut Ui, app: &AsterApp, nav: &Cell<Option<Go>>) {
    let ctx = ui.ctx().clone();
    let now = ui.input(|i| i.time);

    let period_id = Id::new("aster_dashboard_period");
    let period_code = ctx.data(|d| d.get_temp::<u8>(period_id).unwrap_or(1));
    let mut period = match period_code {
        0 => Period::Today,
        2 => Period::ThirtyDays,
        _ => Period::SevenDays,
    };
    let period_before = period;
    let calendar_date = crate::date::format_iso(crate::date::local_date());
    let today = crate::date::parse_dmy_or_iso(&app.date_text)
        .map(crate::date::format_iso)
        .filter(|date| crate::date::in_financial_year(date, app.selected_year));
    let Some(today) = today else {
        ui.colored_label(
            RED_INK,
            "Select a valid working date in this financial year.",
        );
        return;
    };

    // Animation clocks: restart when the screen is reopened (no frames for a while).
    let motion_id = Id::new("aster_dashboard_motion");
    let (page_born, mut data_born) = match ctx.data(|d| d.get_temp::<(f64, f64, f64)>(motion_id)) {
        Some((pb, db, seen)) if now - seen < 1.5 => (pb, db),
        _ => (now, now),
    };
    let spin_id = Id::new("aster_dashboard_spin");
    let spin_start = ctx.data(|d| d.get_temp::<f64>(spin_id)).unwrap_or(-100.0);
    let connected = app.db.is_some();
    let mut refresh = false;

    // ---- page title & top actions -----------------------------------------------------
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new("BUSINESS OVERVIEW")
                    .size(11.0)
                    .family(crate::theme::label_family())
                    .color(MUTED),
            );
            ui.label(
                RichText::new("Dashboard")
                    .size(26.0)
                    .family(crate::theme::display_family())
                    .color(INK),
            );
            ui.label(
                RichText::new(format!(
                    "Working date: {} · Stock expiry uses calendar date",
                    app.date_text
                ))
                .size(14.0)
                .color(MUTED),
            );
        });
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 74.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let sp = ((now - spin_start) / 0.7) as f32;
                let angle = if sp < 1.0 {
                    ctx.request_repaint();
                    ease_out(sp.max(0.0)) * std::f32::consts::TAU
                } else {
                    0.0
                };
                if action_button(
                    ui,
                    "Refresh",
                    Icon::Refresh,
                    false,
                    vec2(104.0, 32.0),
                    angle,
                )
                .clicked()
                {
                    refresh = true;
                    ctx.data_mut(|d| d.insert_temp(spin_id, now));
                }
                let (bg, fg, text) = if connected {
                    (GREEN_PALE, GREEN_INK, "●  Database connected")
                } else {
                    (RED_PALE, RED_INK, "●  Database offline")
                };
                pill(ui, text, bg, fg, 12.0, 6);
                let selected = match period {
                    Period::Today => 0,
                    Period::SevenDays => 1,
                    Period::ThirtyDays => 2,
                };
                if let Some(i) = segmented(
                    ui,
                    Id::new("aster_dash_period_seg"),
                    &["Working day", "7 days", "30 days"],
                    selected,
                    SURFACE,
                ) {
                    period = [Period::Today, Period::SevenDays, Period::ThirtyDays][i];
                }
            },
        );
    });
    if period != period_before {
        refresh = true;
    }
    if refresh {
        data_born = now;
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            period_id,
            match period {
                Period::Today => 0u8,
                Period::SevenDays => 1,
                Period::ThirtyDays => 2,
            },
        )
    });
    ui.add_space(GUTTER);

    // ---- data (cache logic unchanged) -------------------------------------------------
    let cache_id = Id::new("aster_dashboard_data_cache");
    let cached = ctx.data(|d| d.get_temp::<Cached>(cache_id));
    let period_num = match period {
        Period::Today => 0,
        Period::SevenDays => 1,
        Period::ThirtyDays => 2,
    };
    let should_load = refresh
        || cached
            .as_ref()
            .map(|c| {
                c.year != app.selected_year
                    || c.period != period_num
                    || c.working_date != today
                    || now - c.loaded_at > 30.0
            })
            .unwrap_or(true);
    if should_load {
        let result = match &app.db {
            Some(db) => db
                .year_connection(app.selected_year)
                .and_then(|conn| load_dashboard(&conn, period, &today, &calendar_date)),
            None => Err("The database is not connected.".to_owned()),
        };
        ctx.data_mut(|d| {
            d.insert_temp(
                cache_id,
                Cached {
                    year: app.selected_year,
                    period: period_num,
                    working_date: today.clone(),
                    loaded_at: now,
                    data: result,
                },
            )
        });
    }
    ctx.data_mut(|d| d.insert_temp(motion_id, (page_born, data_born, now)));
    ctx.request_repaint_after(Duration::from_millis(500));

    let m = Motion {
        ctx: ctx.clone(),
        now,
        page_born,
        data_born,
    };
    let Some(cached) = ctx.data(|d| d.get_temp::<Cached>(cache_id)) else {
        ui.label(RichText::new("Loading dashboard…").color(MUTED));
        return;
    };
    let loaded_at = cached.loaded_at;
    let data = match cached.data {
        Ok(data) => data,
        Err(error) => {
            card(ui, &m, 0.0, 0.0, |ui, _| {
                ui.label(
                    RichText::new("Dashboard data could not be loaded")
                        .size(16.0)
                        .family(crate::theme::heading_family())
                        .color(RED),
                );
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(13.0).color(MUTED));
                ui.add_space(12.0);
                if action_button(ui, "Retry", Icon::Refresh, false, vec2(96.0, 32.0), 0.0).clicked()
                {
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            cache_id,
                            Cached {
                                year: 0,
                                period: 255,
                                working_date: String::new(),
                                loaded_at: 0.0,
                                data: Err("Refresh requested".into()),
                            },
                        )
                    });
                }
            });
            return;
        }
    };

    let w = ui.available_width();
    let wide = w >= 980.0;

    // ---- KPI strip --------------------------------------------------------------------
    let kpis = build_kpis(&data, period);
    let cols = if wide { 4 } else { 2 };
    let kgap = 16.0;
    let cw = (w - kgap * (cols as f32 - 1.0)) / cols as f32;
    let mut n = 0usize;
    for chunk in kpis.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = kgap;
            for k in chunk {
                ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                    kpi_card(ui, &m, n, k, nav)
                });
                n += 1;
            }
        });
        ui.add_space(kgap);
    }
    ui.add_space(GUTTER - kgap);

    // ---- row 2: sales & GST chart + quick actions -------------------------------------
    let n_days = data.daily.len();
    let chart_sub = if period == Period::Today {
        format!("Billing volume and tax collected on {}.", app.date_text)
    } else {
        format!("Daily billing volume and tax collected over the last {n_days} days.")
    };
    two_col(
        ui,
        wide,
        1,
        true,
        |ui, _w, min_h| {
            card(ui, &m, 0.16, min_h, |ui, inner_min| {
                let top = ui.cursor().top();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| section_title(ui, "Sales & GST overview", &chart_sub));
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 38.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            legend_swatch(ui, PURPLE_PALE, Some(PURPLE.gamma_multiply(0.4)), "GST");
                            legend_swatch(ui, PURPLE, None, "Sales");
                        },
                    );
                });
                ui.add_space(8.0);
                line_chart(ui, &m, &data.daily);
                // keep the totals pinned to the bottom when the row is stretched
                let used = ui.cursor().top() - top;
                if inner_min > used + 44.0 {
                    ui.add_space(inner_min - used - 44.0);
                }
                divider(ui, 6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let label = if period == Period::Today {
                        "Total:".to_owned()
                    } else {
                        format!("{n_days}-day total:")
                    };
                    ui.label(RichText::new(label).size(12.0).color(MUTED));
                    ui.label(
                        RichText::new(money(data.period_sales))
                            .size(12.0)
                            .family(crate::theme::label_family())
                            .color(INK),
                    );
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 18.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(
                                RichText::new(money(data.period_gst))
                                    .size(12.0)
                                    .family(crate::theme::label_family())
                                    .color(INK),
                            );
                            ui.label(
                                RichText::new("CGST + SGST collected:")
                                    .size(12.0)
                                    .color(MUTED),
                            );
                        },
                    );
                });
            })
            .1
        },
        |ui, _w, min_h| {
            card(ui, &m, 0.20, min_h, |ui, inner_min| {
                let top = ui.cursor().top();
                section_title(ui, "Quick actions", "Jump straight into common work.");
                ui.add_space(12.0);
                if action_button(
                    ui,
                    "New sales invoice",
                    Icon::Plus,
                    true,
                    vec2(ui.available_width(), 40.0),
                    0.0,
                )
                .clicked()
                {
                    nav.set(Some(Go::Sales));
                }
                ui.add_space(8.0);
                let bw = (ui.available_width() - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if action_button(ui, "Record purchase", Icon::Box, false, vec2(bw, 32.0), 0.0)
                        .clicked()
                    {
                        nav.set(Some(Go::Purchase));
                    }
                    if action_button(ui, "Add product", Icon::Plus, false, vec2(bw, 32.0), 0.0)
                        .clicked()
                    {
                        nav.set(Some(Go::Products));
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if action_button(ui, "Check stock", Icon::Grid, false, vec2(bw, 32.0), 0.0)
                        .clicked()
                    {
                        nav.set(Some(Go::Stock));
                    }
                    if action_button(ui, "Open reports", Icon::Bars, false, vec2(bw, 32.0), 0.0)
                        .clicked()
                    {
                        nav.set(Some(Go::Reports));
                    }
                });
                // payment mix pinned to the bottom of the card
                let used = ui.cursor().top() - top;
                const MIX_H: f32 = 92.0;
                if inner_min > used + MIX_H {
                    ui.add_space(inner_min - used - MIX_H);
                }
                ui.add_space(8.0);
                divider(ui, 4.0);
                payment_mix(ui, &m, &data, period);
            })
            .1
        },
    );
    ui.add_space(GUTTER);

    // ---- row 3: recent activity + stock & expiry watch --------------------------------
    let filter_id = Id::new("aster_dashboard_activity_filter");
    let mut filter = ctx.data(|d| d.get_temp::<usize>(filter_id)).unwrap_or(0);
    let feed = build_feed(&data, filter);
    two_col(
        ui,
        wide,
        2,
        false,
        |ui, _w, min_h| {
            card(ui, &m, 0.24, min_h, |ui, _| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        section_title(
                            ui,
                            "Recent activity",
                            "Latest posted invoices, purchases, and stock alerts.",
                        )
                    });
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 38.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if let Some(i) = segmented(
                                ui,
                                Id::new("aster_dash_activity_seg"),
                                &["All", "Sales", "Purchases", "Alerts"],
                                filter,
                                SURFACE_LOW,
                            ) {
                                filter = i;
                            }
                        },
                    );
                });
                ui.add_space(12.0);
                list_box(ui, |ui| {
                    if feed.is_empty() {
                        empty_state(ui, "Nothing to show for this filter yet.");
                    }
                    let count = feed.len();
                    for (i, row) in feed.iter().enumerate() {
                        feed_row(ui, row, i, i == 0, i + 1 == count, nav);
                    }
                });
            })
            .1
        },
        |ui, _w, min_h| {
            card(ui, &m, 0.28, min_h, |ui, _| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Stock & expiry watch")
                            .size(16.0)
                            .family(crate::theme::heading_family())
                            .color(INK),
                    );
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 22.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            let r = ui.add(
                                egui::Label::new(
                                    RichText::new("View all")
                                        .size(12.0)
                                        .family(crate::theme::label_family())
                                        .color(PURPLE),
                                )
                                .sense(Sense::click()),
                            );
                            let r = r.on_hover_cursor(CursorIcon::PointingHand);
                            if r.hovered() {
                                ui.painter().hline(
                                    r.rect.x_range(),
                                    r.rect.bottom() - 1.0,
                                    Stroke::new(1.0_f32, PURPLE),
                                );
                            }
                            if r.clicked() {
                                nav.set(Some(Go::Stock));
                            }
                        },
                    );
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    pill(
                        ui,
                        &format!("{} low stock", data.low_stock),
                        AMBER_PALE,
                        AMBER_INK,
                        11.0,
                        3,
                    );
                    pill(
                        ui,
                        &format!("{} expiring", data.expiring),
                        RED_PALE,
                        RED_INK,
                        11.0,
                        3,
                    );
                    pill(
                        ui,
                        &format!("{} expired", data.expired),
                        RED_PALE,
                        RED_INK,
                        11.0,
                        3,
                    );
                });
                ui.add_space(12.0);
                list_box(ui, |ui| {
                    if data.watch.is_empty() {
                        empty_state(ui, "No low-stock or near-expiry batches found.");
                    }
                    let count = data.watch.len();
                    for (i, item) in data.watch.iter().enumerate() {
                        watch_row(ui, item, i, i == 0, i + 1 == count, nav);
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(
                        RichText::new("Stock at purchase cost:")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.label(
                        RichText::new(money(data.stock_cost))
                            .size(12.0)
                            .family(crate::theme::label_family())
                            .color(INK),
                    );
                });
            })
            .1
        },
    );
    ctx.data_mut(|d| d.insert_temp(filter_id, filter));
    ui.add_space(GUTTER);

    // ---- row 4: monthly comparison + best sellers (kept from the previous dashboard) ---
    two_col(
        ui,
        wide,
        3,
        true,
        |ui, _w, min_h| {
            card(ui, &m, 0.32, min_h, |ui, _| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        section_title(
                            ui,
                            "Sales vs purchases",
                            "Monthly posted totals · comparison, not profit",
                        )
                    });
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 38.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            legend_swatch(ui, PURPLE_BAR, None, "Purchases");
                            legend_swatch(ui, PURPLE, None, "Sales");
                        },
                    );
                });
                ui.add_space(8.0);
                bar_chart(ui, &m, &data.monthly);
            })
            .1
        },
        |ui, _w, min_h| {
            card(ui, &m, 0.36, min_h, |ui, _| {
                section_title(
                    ui,
                    "Top-selling products",
                    "By quantity sold in the last 30 days",
                );
                ui.add_space(14.0);
                top_products(ui, &m, &data.top_products);
            })
            .1
        },
    );

    // ---- status line ------------------------------------------------------------------
    ui.add_space(GUTTER);
    let age = (now - loaded_at).max(0.0) as u64;
    let updated = if age < 5 {
        "just now".to_owned()
    } else if age < 60 {
        format!("{age}s ago")
    } else {
        format!("{}m ago", age / 60)
    };
    ui.label(
        RichText::new(format!(
            "Ready  ·  {}  ·  FY {}–{}  ·  Updated {updated}",
            if connected {
                "Database connected"
            } else {
                "Database offline"
            },
            app.selected_year,
            app.selected_year + 1
        ))
        .size(12.0)
        .color(SOFT),
    );
    ui.add_space(8.0);
}

// ---- view-model builders -------------------------------------------------------------

fn build_kpis(data: &DashboardData, period: Period) -> Vec<Kpi> {
    let (sales_label, sales_value, invoices, gst) = match period {
        Period::Today => (
            "Working-day sales".to_owned(),
            data.today_sales,
            data.today_invoices,
            data.today_gst,
        ),
        Period::SevenDays => (
            "7-day sales".to_owned(),
            data.period_sales,
            data.period_invoices,
            data.period_gst,
        ),
        Period::ThirtyDays => (
            "30-day sales".to_owned(),
            data.period_sales,
            data.period_invoices,
            data.period_gst,
        ),
    };
    // Trend: latest day vs the day before, derived from the chart series (no extra queries).
    let trend = {
        let n = data.daily.len();
        if n >= 2 && data.daily[n - 2].sales > 0 {
            let (last, prev) = (
                data.daily[n - 1].sales as f64,
                data.daily[n - 2].sales as f64,
            );
            Some((last - prev) / prev * 100.0)
        } else {
            None
        }
    };
    let (badge, badge_bg, badge_fg) = match trend {
        Some(p) if p >= 0.0 => (format!("+{p:.1}% vs prev day"), GREEN_PALE, GREEN_INK),
        Some(p) => (format!("{p:.1}% vs prev day"), RED_PALE, RED_INK),
        None => (format!("{invoices} invoices"), PURPLE_PALE, PURPLE_INK),
    };
    let alerts = data.low_stock + data.out_of_stock;
    vec![
        Kpi {
            label: sales_label,
            badge,
            badge_bg,
            badge_fg,
            value: KpiValue::Money(sales_value),
            value_color: INK,
            sub: format!("{invoices} invoices posted · GST {}", money(gst)),
            go: Go::Reports,
        },
        Kpi {
            label: "Stock alerts".into(),
            badge: "Reorder".into(),
            badge_bg: AMBER_PALE,
            badge_fg: AMBER_INK,
            value: KpiValue::Count(alerts),
            value_color: AMBER_INK,
            sub: format!(
                "{} out of stock · {} below reorder level",
                data.out_of_stock, data.low_stock
            ),
            go: Go::Stock,
        },
        Kpi {
            label: "Receivables".into(),
            badge: if data.overdue_receivables > 0 {
                "Overdue".into()
            } else {
                "All current".into()
            },
            badge_bg: if data.overdue_receivables > 0 {
                AMBER_PALE
            } else {
                GREEN_PALE
            },
            badge_fg: if data.overdue_receivables > 0 {
                AMBER_INK
            } else {
                GREEN_INK
            },
            value: KpiValue::Money(data.receivables),
            value_color: INK,
            sub: format!("{} aged over 30 days", money(data.overdue_receivables)),
            go: Go::Reports,
        },
        Kpi {
            label: "Expiring batches".into(),
            badge: "30 days".into(),
            badge_bg: RED_PALE,
            badge_fg: RED_INK,
            value: KpiValue::Count(data.expiring),
            value_color: RED_INK,
            sub: format!("{} already expired", data.expired),
            go: Go::Stock,
        },
    ]
}

fn watch_badge(item: &WatchItem) -> (String, Color32, Color32) {
    if item.critical {
        ("Expired".to_owned(), RED_INK, RED_PALE)
    } else if let Some(d) = item.expiry_days.filter(|d| (0..=30).contains(d)) {
        (format!("Exp {d}d"), RED_INK, RED_PALE)
    } else {
        (format!("{} left", item.quantity), AMBER_INK, AMBER_PALE)
    }
}

/// filter: 0 all, 1 sales, 2 purchases, 3 alerts. Alerts come from the stock watch list.
fn build_feed(data: &DashboardData, filter: usize) -> Vec<FeedRow> {
    let acts: Vec<FeedRow> = data
        .activities
        .iter()
        .map(|a| {
            let sale = a.kind == "sale";
            FeedRow {
                kind: if sale { 0 } else { 1 },
                title: a.title.clone(),
                detail: format!("{}  ·  {}", a.detail, a.date),
                main: money(a.amount),
                main_color: INK,
                sub: if sale {
                    "Posted".into()
                } else {
                    "Received".into()
                },
                sub_color: if sale { GREEN_INK } else { MUTED },
                go: if sale { Go::Sales } else { Go::Purchase },
            }
        })
        .collect();
    let alerts: Vec<FeedRow> = data
        .watch
        .iter()
        .map(|w| {
            let (text, fg, _) = watch_badge(w);
            let prefix = if w.critical {
                "Expired"
            } else if text.starts_with("Exp") {
                "Expiring"
            } else {
                "Low stock"
            };
            FeedRow {
                kind: 2,
                title: format!("{prefix} · {}", w.product),
                detail: format!("Batch {}  ·  {}", w.batch, w.detail),
                main: text,
                main_color: fg,
                sub: "Stock alert".into(),
                sub_color: MUTED,
                go: Go::Stock,
            }
        })
        .collect();
    match filter {
        1 => acts.into_iter().filter(|r| r.kind == 0).take(8).collect(),
        2 => acts.into_iter().filter(|r| r.kind == 1).take(8).collect(),
        3 => alerts.into_iter().take(8).collect(),
        _ => acts
            .into_iter()
            .take(6)
            .chain(alerts.into_iter().take(2))
            .collect(),
    }
}

// ---- layout helpers ------------------------------------------------------------------

/// Two columns at 1.75fr / 1fr (64% / 36%) with a 24px gap. When `equalize` is set the two
/// cards are stretched to the same height (the design's `items-stretch`); the height is
/// remembered between frames. On narrow windows the columns stack.
fn two_col(
    ui: &mut Ui,
    wide: bool,
    row: u8,
    equalize: bool,
    left: impl FnOnce(&mut Ui, f32, f32) -> f32,
    right: impl FnOnce(&mut Ui, f32, f32) -> f32,
) {
    let full = ui.available_width();
    if !wide {
        left(ui, full, 0.0);
        ui.add_space(GUTTER);
        right(ui, full, 0.0);
        return;
    }
    let lw = (full - GUTTER) * 1.75 / 2.75;
    let rw = full - GUTTER - lw;
    let id = Id::new(("aster_dash_row_h", row));
    let min_h = if equalize {
        ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0)
    } else {
        0.0
    };
    let (mut ha, mut hb) = (0.0, 0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GUTTER;
        ha = ui
            .allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
                left(ui, lw, min_h)
            })
            .inner;
        hb = ui
            .allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
                right(ui, rw, min_h)
            })
            .inner;
    });
    if equalize {
        let tallest = ha.max(hb);
        if (tallest - min_h).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(id, tallest));
            ui.ctx().request_repaint();
        }
    }
}

/// White surface card (12px radius, 20px padding, 1px outline-variant border) that fades in.
/// Returns (outer rect, natural height of the content incl. padding).
fn card(
    ui: &mut Ui,
    m: &Motion,
    delay: f64,
    min_h: f32,
    add: impl FnOnce(&mut Ui, f32),
) -> (Rect, f32) {
    let t = m.page(delay, 0.32);
    ui.scope(|ui| {
        ui.set_opacity(t);
        let mut natural = 0.0;
        let out = crate::theme::card_frame()
            .inner_margin(egui::Margin::same(CARD_PAD as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let inner_min = (min_h - CARD_PAD * 2.0 - 2.0).max(0.0);
                if inner_min > 0.0 {
                    ui.set_min_height(inner_min);
                }
                let top = ui.cursor().top();
                add(ui, inner_min);
                natural = ui.cursor().top() - top;
            });
        (out.response.rect, natural + CARD_PAD * 2.0 + 2.0)
    })
    .inner
}

fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        RichText::new(title)
            .size(16.0)
            .family(crate::theme::heading_family())
            .color(INK),
    );
    ui.label(RichText::new(subtitle).size(12.0).color(MUTED));
}

fn divider(ui: &mut Ui, pad: f32) {
    ui.add_space(pad);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, BORDER);
    ui.add_space(pad + 2.0);
}

fn pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32, size: f32, vpad: i8) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(99)
        .inner_margin(egui::Margin::symmetric(10, vpad))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(size)
                    .family(crate::theme::label_family())
                    .color(fg),
            );
        });
}

fn legend_swatch(ui: &mut Ui, fill: Color32, border: Option<Color32>, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(label).size(12.0).color(MUTED));
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, 2.0, fill);
        if let Some(b) = border {
            ui.painter()
                .rect_stroke(r, 2.0, Stroke::new(1.0, b), StrokeKind::Inside);
        }
    });
}

fn list_box(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(8)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn empty_state(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        crate::theme::body(13.0),
        SOFT,
    );
}

fn fit_text(
    p: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(20.0));
    p.layout_job(job)
}

fn row_radius(first: bool, last: bool) -> CornerRadius {
    CornerRadius {
        nw: if first { 7 } else { 0 },
        ne: if first { 7 } else { 0 },
        sw: if last { 7 } else { 0 },
        se: if last { 7 } else { 0 },
    }
}

/// A clickable list row with an animated hover background and a top divider.
fn row_base(ui: &mut Ui, h: f32, first: bool, last: bool) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    if t > 0.0 {
        ui.painter().rect_filled(
            rect.shrink2(vec2(1.0, 0.0)),
            row_radius(first, last),
            SURFACE_LOW
                .lerp_to_gamma(PURPLE_PALE, 0.5)
                .gamma_multiply(t),
        );
    }
    if !first {
        ui.painter()
            .hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, BORDER));
    }
    (rect, resp.on_hover_cursor(CursorIcon::PointingHand))
}

fn feed_row(
    ui: &mut Ui,
    row: &FeedRow,
    _i: usize,
    first: bool,
    last: bool,
    nav: &Cell<Option<Go>>,
) {
    let (rect, resp) = row_base(ui, 60.0, first, last);
    let p = ui.painter();
    let (bg, fg, icon) = match row.kind {
        0 => (PURPLE_PALE, PURPLE_INK, Icon::Receipt),
        1 => (SURFACE_LOW, MUTED, Icon::Box),
        _ => (AMBER_PALE, AMBER_INK, Icon::Warning),
    };
    let ib = Rect::from_center_size(pos2(rect.left() + 32.0, rect.center().y), vec2(32.0, 32.0));
    p.rect_filled(ib, 8, bg);
    if row.kind == 1 {
        p.rect_stroke(ib, 8, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    }
    paint_icon(p, icon, ib.center(), 16.0, fg, 0.0);

    let main_g = p.layout_no_wrap(row.main.clone(), crate::theme::mono(13.0), row.main_color);
    let sub_g = p.layout_no_wrap(row.sub.clone(), crate::theme::body(12.0), row.sub_color);
    let right_w = main_g.size().x.max(sub_g.size().x);
    let tx = ib.right() + 12.0;
    let max_w = rect.right() - 16.0 - right_w - 16.0 - tx;
    let title = fit_text(p, &row.title, crate::theme::body(14.0), INK, max_w);
    let detail = fit_text(p, &row.detail, crate::theme::body(12.0), MUTED, max_w);
    let ty = rect.center().y - (title.size().y + detail.size().y + 2.0) / 2.0;
    let th = title.size().y;
    p.galley(pos2(tx, ty), title, INK);
    p.galley(pos2(tx, ty + th + 2.0), detail, MUTED);

    let rx = rect.right() - 16.0;
    let mh = main_g.size().y;
    let total = mh + sub_g.size().y + 1.0;
    let y0 = rect.center().y - total / 2.0;
    p.galley(pos2(rx - main_g.size().x, y0), main_g, row.main_color);
    p.galley(
        pos2(rx - sub_g.size().x, y0 + mh + 1.0),
        sub_g,
        row.sub_color,
    );
    if resp.clicked() {
        nav.set(Some(row.go));
    }
}

fn watch_row(
    ui: &mut Ui,
    item: &WatchItem,
    _i: usize,
    first: bool,
    last: bool,
    nav: &Cell<Option<Go>>,
) {
    let (rect, resp) = row_base(ui, 56.0, first, last);
    let p = ui.painter();
    let (text, fg, bg) = watch_badge(item);
    let pw = paint_pill(p, rect.right() - 14.0, rect.center().y, &text, fg, bg);
    let tx = rect.left() + 14.0;
    let max_w = rect.right() - 14.0 - pw - 12.0 - tx;
    let title = fit_text(p, &item.product, crate::theme::body(14.0), INK, max_w);
    let detail = fit_text(
        p,
        &format!("Batch {}  ·  {}", item.batch, item.detail),
        crate::theme::body(12.0),
        MUTED,
        max_w,
    );
    let ty = rect.center().y - (title.size().y + detail.size().y + 2.0) / 2.0;
    let th = title.size().y;
    p.galley(pos2(tx, ty), title, INK);
    p.galley(pos2(tx, ty + th + 2.0), detail, MUTED);
    if resp.clicked() {
        nav.set(Some(Go::Stock));
    }
}

/// Pill drawn straight onto the painter, right edge at `right`. Returns its width.
fn paint_pill(p: &egui::Painter, right: f32, cy: f32, text: &str, fg: Color32, bg: Color32) -> f32 {
    let g = p.layout_no_wrap(text.to_owned(), crate::theme::body(11.5), fg);
    let w = g.size().x + 18.0;
    let h = g.size().y + 6.0;
    let r = Rect::from_min_size(pos2(right - w, cy - h / 2.0), vec2(w, h));
    p.rect_filled(r, h / 2.0, bg);
    let gy = cy - g.size().y / 2.0;
    p.galley(pos2(r.left() + 9.0, gy), g, fg);
    w
}

// ---- KPI card ------------------------------------------------------------------------

fn kpi_card(ui: &mut Ui, m: &Motion, idx: usize, k: &Kpi, nav: &Cell<Option<Go>>) {
    let delay = idx as f64 * 0.05;
    let (rect, _) = card(ui, m, delay, 120.0, |ui, _| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(k.label.to_uppercase())
                    .size(11.0)
                    .family(crate::theme::label_family())
                    .color(MUTED),
            );
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 22.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    pill(ui, &k.badge, k.badge_bg, k.badge_fg, 11.0, 2);
                },
            );
        });
        let t = m.data(delay + 0.08, 0.8);
        let shown = match k.value {
            KpiValue::Money(v) => money((v as f64 * t as f64).round() as i64),
            KpiValue::Count(v) => format!("{}", (v as f64 * t as f64).round() as i64),
        };
        ui.add(
            egui::Label::new(
                RichText::new(shown)
                    .size(26.0)
                    .family(crate::theme::display_family())
                    .color(k.value_color),
            )
            .truncate(),
        );
        ui.label(RichText::new(&k.sub).size(12.0).color(MUTED));
    });
    let id = ui.id().with(("aster_kpi", idx));
    let resp = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let h = ui
        .ctx()
        .animate_bool_with_time(id.with("hov"), resp.hovered(), 0.14);
    if h > 0.0 {
        ui.painter().rect_stroke(
            rect,
            12,
            Stroke::new(1.0_f32, PURPLE.gamma_multiply(0.55 * h)),
            StrokeKind::Inside,
        );
    }
    if resp.clicked() {
        nav.set(Some(k.go));
    }
}

// ---- buttons & segmented control -------------------------------------------------------

fn action_button(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    primary: bool,
    size: Vec2,
    spin: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    let r = if resp.is_pointer_button_down_on() {
        rect.shrink(1.0)
    } else {
        rect
    };
    let (fill, fg) = if primary {
        (PURPLE.lerp_to_gamma(PURPLE_DARK, h), c::ON_PRIMARY)
    } else {
        (
            SURFACE_LOW.lerp_to_gamma(PURPLE_PALE, h),
            INK.lerp_to_gamma(PURPLE_INK, h),
        )
    };
    let p = ui.painter();
    p.rect_filled(r, 8, fill);
    if !primary {
        p.rect_stroke(r, 8, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    }
    if resp.has_focus() {
        p.rect_stroke(
            r.expand(2.0),
            10,
            Stroke::new(2.0_f32, PURPLE.gamma_multiply(0.6)),
            StrokeKind::Outside,
        );
    }
    let g = p.layout_no_wrap(label.to_owned(), crate::theme::label(13.0), fg);
    let group = 14.0 + 7.0 + g.size().x;
    let x = r.center().x - group / 2.0;
    paint_icon(p, icon, pos2(x + 7.0, r.center().y), 14.0, fg, spin);
    let gy = r.center().y - g.size().y / 2.0;
    p.galley(pos2(x + 21.0, gy), g, fg);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Segmented control whose highlight pill slides between options.
fn segmented(
    ui: &mut Ui,
    id: Id,
    labels: &[&str],
    selected: usize,
    track: Color32,
) -> Option<usize> {
    let font = crate::theme::label(12.5);
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap((*l).to_owned(), font.clone(), INK)
                .size()
                .x
                + 24.0
        })
        .collect();
    let inset = 3.0;
    let seg_h = 28.0;
    let total = widths.iter().sum::<f32>() + inset * 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, seg_h + inset * 2.0), Sense::hover());
    let mut lefts = Vec::with_capacity(widths.len());
    let mut x = inset;
    for w in &widths {
        lefts.push(x);
        x += w;
    }
    let l = ui
        .ctx()
        .animate_value_with_time(id.with("l"), lefts[selected], 0.22);
    let r =
        ui.ctx()
            .animate_value_with_time(id.with("r"), lefts[selected] + widths[selected], 0.22);
    {
        let p = ui.painter();
        p.rect_filled(rect, 8, track);
        p.rect_stroke(rect, 8, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.rect_filled(
            Rect::from_min_max(
                pos2(rect.left() + l, rect.top() + inset),
                pos2(rect.left() + r, rect.bottom() - inset),
            ),
            6,
            PURPLE_PALE,
        );
    }
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let seg = Rect::from_min_size(
            pos2(rect.left() + lefts[i], rect.top() + inset),
            vec2(widths[i], seg_h),
        );
        let resp = ui
            .interact(seg, id.with(("seg", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let sel = ui
            .ctx()
            .animate_bool_with_time(id.with(("sel", i)), i == selected, 0.2);
        let hov = ui
            .ctx()
            .animate_bool_with_time(id.with(("hov", i)), resp.hovered(), 0.14);
        let col = MUTED.lerp_to_gamma(INK, hov).lerp_to_gamma(PURPLE_INK, sel);
        ui.painter().text(
            seg.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            col,
        );
        if resp.clicked() && i != selected {
            clicked = Some(i);
        }
    }
    clicked
}

// ---- vector icons (no icon font needed) ---------------------------------------------

fn paint_icon(p: &egui::Painter, icon: Icon, c: egui::Pos2, s: f32, color: Color32, spin: f32) {
    let st = Stroke::new(1.6_f32, color);
    let thin = Stroke::new(1.2_f32, color);
    let h = s / 2.0;
    match icon {
        Icon::Plus => {
            p.line_segment([c + vec2(-h * 0.7, 0.0), c + vec2(h * 0.7, 0.0)], st);
            p.line_segment([c + vec2(0.0, -h * 0.7), c + vec2(0.0, h * 0.7)], st);
        }
        Icon::Receipt => {
            let r = Rect::from_center_size(c, vec2(s * 0.72, s * 0.95));
            p.rect_stroke(r, 2.0, st, StrokeKind::Inside);
            for dy in [-0.14, 0.18] {
                p.line_segment(
                    [
                        pos2(r.left() + 3.0, c.y + dy * s),
                        pos2(r.right() - 3.0, c.y + dy * s),
                    ],
                    thin,
                );
            }
        }
        Icon::Box => {
            let r = Rect::from_center_size(c, vec2(s * 0.92, s * 0.78));
            p.rect_stroke(r, 2.0, st, StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(r.left(), c.y - s * 0.1),
                    pos2(r.right(), c.y - s * 0.1),
                ],
                thin,
            );
        }
        Icon::Grid => {
            let r = Rect::from_center_size(c, vec2(s * 0.9, s * 0.9));
            p.rect_stroke(r, 2.0, st, StrokeKind::Inside);
            p.line_segment([pos2(c.x, r.top()), pos2(c.x, r.bottom())], thin);
            p.line_segment([pos2(r.left(), c.y), pos2(r.right(), c.y)], thin);
        }
        Icon::Bars => {
            for (i, f) in [0.45f32, 0.9, 0.65].iter().enumerate() {
                let x = c.x + (i as f32 - 1.0) * s * 0.3;
                p.line_segment(
                    [pos2(x, c.y + h * 0.85), pos2(x, c.y + h * 0.85 - s * f)],
                    Stroke::new(2.2_f32, color),
                );
            }
        }
        Icon::Warning => {
            let top = c + vec2(0.0, -h * 0.9);
            let bl = c + vec2(-h * 0.95, h * 0.8);
            let br = c + vec2(h * 0.95, h * 0.8);
            p.add(Shape::closed_line(vec![top, br, bl], thin));
            p.line_segment([c + vec2(0.0, -h * 0.25), c + vec2(0.0, h * 0.18)], st);
            p.circle_filled(c + vec2(0.0, h * 0.5), 0.9, color);
        }
        Icon::Refresh => {
            let rad = s * 0.36;
            let start = -0.6 + spin;
            let sweep = std::f32::consts::TAU * 0.78;
            let pts: Vec<egui::Pos2> = (0..=20)
                .map(|i| {
                    let a = start + sweep * i as f32 / 20.0;
                    c + vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            let end = pts[pts.len() - 1];
            let a = start + sweep;
            p.add(Shape::line(pts, st));
            let tangent = vec2(-a.sin(), a.cos());
            let normal = vec2(a.cos(), a.sin());
            let tip = end + tangent * 3.5;
            p.add(Shape::convex_polygon(
                vec![tip, end + normal * 3.0, end - normal * 3.0],
                color,
                Stroke::NONE,
            ));
        }
    }
}

// ---- charts --------------------------------------------------------------------------

fn compact_money(paise: i64) -> String {
    let v = paise as f64 / 100.0;
    if v >= 100000.0 {
        format!("₹{:.0}L", v / 100000.0)
    } else if v >= 1000.0 {
        format!("₹{:.0}k", v / 1000.0)
    } else {
        format!("₹{:.0}", v)
    }
}

fn format_quantity(milli: i64) -> String {
    let q = milli as f64 / 1000.0;
    if (q - q.round()).abs() < 0.0001 {
        format!("{} units", q.round() as i64)
    } else {
        format!("{q:.3} units")
    }
}

/// "dd/mm" -> "08 Dec"
fn pretty_day(label: &str) -> String {
    let mut it = label.split('/');
    match (it.next(), it.next()) {
        (Some(d), Some(mo)) => mo
            .parse::<usize>()
            .ok()
            .and_then(|mo| MONTHS.get(mo.wrapping_sub(1)))
            .map(|name| format!("{d} {name}"))
            .unwrap_or_else(|| label.to_owned()),
        _ => label.to_owned(),
    }
}

/// "mm/yy" -> ("Dec", "Dec '26")
fn pretty_month(label: &str) -> (String, String) {
    let mut it = label.split('/');
    match (it.next(), it.next()) {
        (Some(mo), Some(yy)) => match mo
            .parse::<usize>()
            .ok()
            .and_then(|mo| MONTHS.get(mo.wrapping_sub(1)))
        {
            Some(name) => ((*name).to_owned(), format!("{name} '{yy}")),
            None => (label.to_owned(), label.to_owned()),
        },
        _ => (label.to_owned(), label.to_owned()),
    }
}

/// Round `raw` up to a "nice" axis step (1, 2, 2.5, 5 x 10^k). Input is in paise.
fn nice_step(raw: f64) -> f64 {
    if raw <= 100.0 {
        return 100.0;
    }
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    let f = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 2.5 {
        2.5
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    f * mag
}

fn grid(p: &egui::Painter, plot: Rect, step: f64) {
    for i in 0..=3 {
        let y = plot.bottom() - plot.height() * i as f32 / 3.0;
        if i == 0 {
            p.hline(plot.x_range(), y, Stroke::new(1.0_f32, BORDER));
        } else {
            p.extend(Shape::dashed_line(
                &[pos2(plot.left(), y), pos2(plot.right(), y)],
                Stroke::new(1.0_f32, BORDER),
                4.0,
                4.0,
            ));
        }
        p.text(
            pos2(plot.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            compact_money((step * i as f64) as i64),
            crate::theme::mono(11.0),
            SOFT,
        );
    }
}

/// Catmull-Rom smoothing so the line looks like the design's bezier curve.
fn smooth(pts: &[egui::Pos2], bottom: f32, top: f32) -> Vec<egui::Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 10);
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for s in 0..10 {
            let t = s as f32 / 10.0;
            let (t2, t3) = (t * t, t * t * t);
            let cr = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * ((2.0 * b)
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push(pos2(
                cr(p0.x, p1.x, p2.x, p3.x),
                cr(p0.y, p1.y, p2.y, p3.y).clamp(top, bottom),
            ));
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// Keep only the part of the polyline left of `x_limit` (used for the draw-in animation).
fn clip_to_x(pts: &[egui::Pos2], x_limit: f32) -> Vec<egui::Pos2> {
    if pts.len() < 2 {
        return pts.iter().copied().filter(|p| p.x <= x_limit).collect();
    }
    let mut out = Vec::new();
    for w in pts.windows(2) {
        if w[0].x > x_limit {
            return out;
        }
        out.push(w[0]);
        if w[1].x > x_limit {
            let t = (x_limit - w[0].x) / (w[1].x - w[0].x).max(0.0001);
            out.push(pos2(x_limit, w[0].y + (w[1].y - w[0].y) * t));
            return out;
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

fn paint_tip(
    ctx: &egui::Context,
    anchor: egui::Pos2,
    bounds: Rect,
    lines: &[(String, Color32, f32)],
) {
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::new("aster_dash_tip"),
    ));
    let galleys: Vec<_> = lines
        .iter()
        .map(|(t, c, s)| p.layout_no_wrap(t.clone(), crate::theme::body(*s), *c))
        .collect();
    let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 22.0;
    let h =
        galleys.iter().map(|g| g.size().y).sum::<f32>() + 18.0 + (galleys.len() as f32 - 1.0) * 3.0;
    let mut x = anchor.x + 14.0;
    if x + w > bounds.right() {
        x = anchor.x - 14.0 - w;
    }
    let y = (anchor.y - h / 2.0).clamp(bounds.top(), (bounds.bottom() - h).max(bounds.top()));
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
    p.rect_filled(
        r.translate(vec2(0.0, 2.0)),
        8,
        Color32::from_black_alpha(36),
    );
    p.rect_filled(r, 8, INK);
    let mut cy = y + 9.0;
    for (g, (_, c, _)) in galleys.into_iter().zip(lines.iter()) {
        let gh = g.size().y;
        p.galley(pos2(x + 11.0, cy), g, *c);
        cy += gh + 3.0;
    }
}

fn signed_grid(p: &egui::Painter, plot: Rect, raw_min: f64, raw_max: f64) -> (f32, f32) {
    let raw_max = raw_max.max(0.0);
    let step = nice_step((raw_max - raw_min) / 3.0);
    let lower = (raw_min / step).floor() * step;
    let upper = if raw_min < 0.0 {
        (raw_max / step).ceil() * step
    } else {
        step * 3.0
    };
    let span = (upper - lower).max(step) as f32;
    let zero_y = plot.bottom() + (lower as f32 / span) * plot.height();
    if raw_min >= 0.0 {
        grid(p, plot, step);
    } else {
        let ticks = ((upper - lower) / step).round() as usize;
        for i in 0..=ticks {
            let value = lower + i as f64 * step;
            let y = plot.bottom() - ((value - lower) as f32 / span) * plot.height();
            p.hline(plot.x_range(), y, Stroke::new(1.0, BORDER));
            p.text(
                pos2(plot.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                compact_money(value as i64),
                crate::theme::mono(11.0),
                SOFT,
            );
        }
    }

    (zero_y, span)
}
fn line_chart(ui: &mut Ui, m: &Motion, points: &[DailyPoint]) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 196.0), Sense::hover());
    let p = ui.painter().clone();
    if points.is_empty() {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No sales data for this period",
            crate::theme::body(12.0),
            SOFT,
        );
        return;
    }
    let plot = Rect::from_min_max(rect.min + vec2(50.0, 16.0), rect.max - vec2(12.0, 28.0));
    let raw_max = points.iter().map(|v| v.sales.max(v.gst)).max().unwrap_or(0) as f64;
    let raw_min = points
        .iter()
        .map(|v| v.sales.min(v.gst))
        .min()
        .unwrap_or(0)
        .min(0) as f64;
    let (zero_y, span) = signed_grid(&p, plot, raw_min, raw_max);
    let n = points.len();
    let inset = 22.0f32;
    let x_at = |i: usize| {
        if n > 1 {
            plot.left() + inset + (plot.width() - inset * 2.0) * i as f32 / (n - 1) as f32
        } else {
            plot.center().x
        }
    };
    let y_at = |v: i64| zero_y - (v as f32 / span) * plot.height();
    let sales: Vec<egui::Pos2> = points
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(x_at(i), y_at(v.sales)))
        .collect();
    let gst: Vec<egui::Pos2> = points
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(x_at(i), y_at(v.gst)))
        .collect();

    let t = m.data(0.12, 0.9);
    let x_limit = plot.left() + plot.width() * t + 1.0;

    // GST (dashed) under the sales line
    let gst_line = clip_to_x(&smooth(&gst, plot.bottom(), plot.top()), x_limit);
    if gst_line.len() > 1 {
        p.extend(Shape::dashed_line(
            &gst_line,
            Stroke::new(2.0_f32, PURPLE_SOFT),
            4.0,
            3.0,
        ));
    }

    // Sales: gradient area + line
    let sales_line = clip_to_x(&smooth(&sales, plot.bottom(), plot.top()), x_limit);
    if sales_line.len() > 1 {
        let top_col = Color32::from_rgba_unmultiplied(PURPLE.r(), PURPLE.g(), PURPLE.b(), 42);
        let bot_col = Color32::from_rgba_unmultiplied(PURPLE.r(), PURPLE.g(), PURPLE.b(), 0);
        let mut mesh = egui::Mesh::default();
        for w in sales_line.windows(2) {
            let i = mesh.vertices.len() as u32;
            mesh.colored_vertex(w[0], top_col);
            mesh.colored_vertex(pos2(w[0].x, zero_y), bot_col);
            mesh.colored_vertex(w[1], top_col);
            mesh.colored_vertex(pos2(w[1].x, zero_y), bot_col);
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 3, i + 2);
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::line(sales_line, Stroke::new(2.5_f32, PURPLE)));
    }

    // points & value labels
    for (i, pt) in sales.iter().enumerate() {
        if pt.x > x_limit {
            break;
        }
        let last = i + 1 == n;
        if n <= 14 {
            if last {
                p.circle(*pt, 4.5, PURPLE, Stroke::new(2.0_f32, Color32::WHITE));
            } else {
                p.circle(*pt, 4.0, Color32::WHITE, Stroke::new(2.0_f32, PURPLE));
            }
        }
        if n <= 8 {
            let c = if last { PURPLE } else { MUTED };
            p.text(
                pos2(pt.x, pt.y - 13.0),
                Align2::CENTER_CENTER,
                compact_money(points[i].sales),
                crate::theme::mono(10.5),
                c,
            );
        }
    }

    // Label the actual plotted date, not the system clock.
    let every = if n <= 8 {
        1
    } else {
        (n as f32 / 6.0).ceil() as usize
    };
    for (i, v) in points.iter().enumerate() {
        let last = i + 1 == n;
        if last || (i % every == 0 && n - 1 - i >= every) {
            let (text, color) = if last {
                (pretty_day(&v.label), PURPLE)
            } else {
                (pretty_day(&v.label), MUTED)
            };
            p.text(
                pos2(x_at(i), plot.bottom() + 15.0),
                Align2::CENTER_CENTER,
                text,
                crate::theme::body(11.0),
                color,
            );
        }
    }

    // hover: crosshair + tooltip
    if t > 0.95 {
        if let Some(pos) = resp.hover_pos() {
            let idx = (0..n)
                .min_by(|a, b| {
                    (x_at(*a) - pos.x)
                        .abs()
                        .partial_cmp(&(x_at(*b) - pos.x).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap_or(0);
            let x = x_at(idx);
            p.line_segment(
                [pos2(x, plot.top()), pos2(x, plot.bottom())],
                Stroke::new(1.0_f32, PURPLE.gamma_multiply(0.3)),
            );
            p.circle(
                sales[idx],
                5.5,
                PURPLE,
                Stroke::new(2.0_f32, Color32::WHITE),
            );
            p.circle(
                gst[idx],
                4.0,
                PURPLE_SOFT,
                Stroke::new(2.0_f32, Color32::WHITE),
            );
            let label = pretty_day(&points[idx].label);
            paint_tip(
                ui.ctx(),
                pos2(x, sales[idx].y),
                ui.clip_rect(),
                &[
                    (label, Color32::WHITE, 12.0),
                    (
                        format!("Sales   {}", money(points[idx].sales)),
                        Color32::WHITE,
                        12.0,
                    ),
                    (
                        format!("GST      {}", money(points[idx].gst)),
                        PURPLE_BAR,
                        12.0,
                    ),
                ],
            );
        }
    }
}

fn bar_chart(ui: &mut Ui, _m: &Motion, points: &[MonthPoint]) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 184.0), Sense::hover());
    let p = ui.painter().clone();
    if points.is_empty() {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No monthly data",
            crate::theme::body(12.0),
            SOFT,
        );
        return;
    }
    let plot = Rect::from_min_max(rect.min + vec2(50.0, 10.0), rect.max - vec2(12.0, 28.0));
    let raw_max = points
        .iter()
        .map(|v| v.sales.max(v.purchases))
        .max()
        .unwrap_or(0) as f64;
    let raw_min = points
        .iter()
        .map(|v| v.purchases.min(v.sales))
        .min()
        .unwrap_or(0)
        .min(0) as f64;
    let (zero_y, span) = signed_grid(&p, plot, raw_min, raw_max);
    let n = points.len();
    let group = plot.width() / n as f32;
    let bw = (group * 0.26).min(24.0);
    let hover = resp
        .hover_pos()
        .filter(|pos| plot.expand2(vec2(0.0, 12.0)).contains(*pos))
        .map(|pos| {
            (((pos.x - plot.left()) / group).floor() as isize).clamp(0, n as isize - 1) as usize
        });
    for (i, v) in points.iter().enumerate() {
        let cx = plot.left() + group * (i as f32 + 0.5);
        if hover == Some(i) {
            p.rect_filled(
                Rect::from_min_max(
                    pos2(cx - group / 2.0 + 4.0, plot.top()),
                    pos2(cx + group / 2.0 - 4.0, plot.bottom()),
                ),
                6,
                PURPLE_PALE.gamma_multiply(0.7),
            );
        }
        let t = 1.0_f32;
        let hs = v.sales as f32 / span * plot.height() * t;
        let hp = v.purchases as f32 / span * plot.height() * t;
        let round = CornerRadius {
            nw: 4,
            ne: 4,
            sw: 0,
            se: 0,
        };
        if hs.abs() > 0.5 {
            p.rect_filled(
                Rect::from_min_max(
                    pos2(cx - bw - 1.5, zero_y.min(zero_y - hs)),
                    pos2(cx - 1.5, zero_y.max(zero_y - hs)),
                ),
                round,
                PURPLE,
            );
        }
        if hp.abs() > 0.5 {
            p.rect_filled(
                Rect::from_min_max(
                    pos2(cx + 1.5, zero_y.min(zero_y - hp)),
                    pos2(cx + bw + 1.5, zero_y.max(zero_y - hp)),
                ),
                round,
                PURPLE_BAR,
            );
        }
        let (short, _) = pretty_month(&v.label);
        p.text(
            pos2(cx, plot.bottom() + 15.0),
            Align2::CENTER_CENTER,
            short,
            crate::theme::body(11.0),
            if i + 1 == n { PURPLE } else { MUTED },
        );
    }
    if let (Some(i), Some(pos)) = (hover, resp.hover_pos()) {
        let v = &points[i];
        let (_, long) = pretty_month(&v.label);
        paint_tip(
            ui.ctx(),
            pos,
            ui.clip_rect(),
            &[
                (long, Color32::WHITE, 12.0),
                (
                    format!("Sales        {}", money(v.sales)),
                    Color32::WHITE,
                    12.0,
                ),
                (
                    format!("Net purchases  {}", money(v.purchases)),
                    PURPLE_BAR,
                    12.0,
                ),
            ],
        );
    }
}

fn payment_mix(ui: &mut Ui, _m: &Motion, data: &DashboardData, period: Period) {
    let title = match period {
        Period::Today => "WORKING-DAY GROSS RECEIPTS".to_owned(),
        Period::SevenDays => "7-DAY GROSS RECEIPTS".to_owned(),
        Period::ThirtyDays => "30-DAY GROSS RECEIPTS".to_owned(),
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(11.0)
                .family(crate::theme::label_family())
                .color(MUTED),
        );
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 16.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(format!("{} invoices", data.period_invoices))
                        .size(11.0)
                        .color(MUTED),
                );
            },
        );
    });
    ui.add_space(6.0);
    let total: i64 = data.payments.iter().map(|p| p.amount).sum();
    if total <= 0 {
        ui.label(
            RichText::new("No recorded receipts in this period.")
                .size(12.0)
                .color(SOFT),
        );
        return;
    }
    // top 4 modes, the rest grouped as "Other"
    let mut parts: Vec<(String, i64)> = data
        .payments
        .iter()
        .take(4)
        .map(|p| (p.mode.clone(), p.amount))
        .collect();
    let rest: i64 = data.payments.iter().skip(4).map(|p| p.amount).sum();
    if rest > 0 {
        parts.push(("Other".to_owned(), rest));
    }
    let colors = [PURPLE, GREEN, PURPLE_BAR, AMBER, SOFT];
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 4, SURFACE_LOW);
    let t = 1.0_f32;
    let gap = 2.0;
    let usable = rect.width() - gap * (parts.len() as f32 - 1.0);
    let mut x = rect.left();
    for (i, (_, amount)) in parts.iter().enumerate() {
        let w = usable * (*amount as f32 / total as f32) * t;
        if w > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_max(pos2(x, rect.top()), pos2(x + w, rect.bottom())),
                4,
                colors[i % colors.len()],
            );
        }
        x += w + gap * t;
    }
    let tip: Vec<String> = parts
        .iter()
        .map(|(mode, amount)| format!("{mode}: {}  ({}%)", money(*amount), amount * 100 / total))
        .collect();
    resp.on_hover_text(tip.join("\n"));
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 4.0);
        for (i, (mode, amount)) in parts.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter()
                    .circle_filled(r.center(), 4.0, colors[i % colors.len()]);
                ui.label(
                    RichText::new(format!("{mode} {}%", amount * 100 / total))
                        .size(12.0)
                        .color(MUTED),
                );
            });
        }
    });
}

fn top_products(ui: &mut Ui, _m: &Motion, items: &[(String, i64)]) {
    if items.is_empty() {
        empty_state(ui, "No sales recorded in the last 30 days.");
        return;
    }
    let max = items.iter().map(|x| x.1).max().unwrap_or(1).max(1);
    for (_i, (name, qty)) in items.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let p = ui.painter();
        let qg = p.layout_no_wrap(format_quantity(*qty), crate::theme::mono(12.0), PURPLE);
        let name_g = fit_text(
            p,
            name,
            crate::theme::body(14.0),
            INK,
            rect.width() - qg.size().x - 12.0,
        );
        let gy = rect.center().y - name_g.size().y / 2.0;
        p.galley(pos2(rect.left(), gy), name_g, INK);
        let qy = rect.center().y - qg.size().y / 2.0;
        p.galley(pos2(rect.right() - qg.size().x, qy), qg, PURPLE);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        ui.painter().rect_filled(bar, 3, PURPLE_PALE);
        let t = 1.0_f32;
        let w = bar.width() * (*qty as f32 / max as f32) * t;
        if w > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, vec2(w.max(6.0), bar.height())),
                3,
                PURPLE,
            );
        }
        ui.add_space(12.0);
    }
}

pub(crate) fn invalidate_after_return(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Cached>(egui::Id::new("aster_dashboard_data_cache")));
}

#[cfg(test)]
pub(super) fn reconciliation_totals(conn: &Connection, day: &str) -> [i64; 5] {
    let data = load_dashboard(conn, Period::SevenDays, day, day).unwrap();
    [
        data.period_sales,
        data.period_gst,
        data.receivables,
        data.stock_cost,
        data.payments.iter().map(|p| p.amount).sum(),
    ]
}
