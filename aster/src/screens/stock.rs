use crate::app::AsterApp;
use crate::theme::color as c;
use crate::utils::currency::format_paise;
use crate::widgets::{card, pill};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Layout, Margin, Pos2, Rect,
    Response, RichText, ScrollArea, Sense, Shape, Stroke, TextStyle, Ui, Vec2,
};
use std::f32::consts::{PI, TAU};
pub(super) mod movements;
use movements::{Control, Tab};

// ───────────────────────── Palette ─────────────────────────

const STATE_ID: &str = "aster-stock-screen-state-v2";
const EXPIRY_WINDOW_DAYS: i64 = 90;

// ───────────────────────── Data ─────────────────────────
#[derive(Clone, Default)]
struct Batch {
    batch: String,
    expiry: String,
    qty: f64,
    free_qty: f64,
    mrp: i64,
    sale_rate: i64,
    cost: i64,
}

impl Batch {
    fn has_stock(&self) -> bool {
        self.qty + self.free_qty > 0.0
    }

    fn days_left(&self, today: i64) -> Option<i64> {
        parse_date(&self.expiry).map(|d| d - today)
    }

    fn value(&self) -> i64 {
        (self.qty * self.cost as f64).round() as i64
    }
}

#[derive(Clone, Default)]
struct ProductLite {
    id: i64,
    name: String,
    brand: String,
    unit: String,
    reorder: f64,
}

#[derive(Clone, Default)]
struct StockRow {
    product: ProductLite,
    qty: f64,
    free_qty: f64,
    stock_value: i64,
    batches: Vec<Batch>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Health {
    Healthy,
    Low,
    Expiring,
    Expired,
    OutOfStock,
}

impl Health {
    fn label(self) -> &'static str {
        match self {
            Health::Healthy => "Healthy",
            Health::Low => "Low stock",
            Health::Expiring => "Expiring",
            Health::Expired => "Expired",
            Health::OutOfStock => "Out of stock",
        }
    }

    fn colors(self) -> (Color32, Color32) {
        match self {
            Health::Healthy => (c::SUCCESS_TEXT, c::SUCCESS_CONTAINER),
            Health::Low => (c::WARNING, c::WARNING_CONTAINER),
            Health::Expiring => (c::YELLOW, c::YELLOW_CONTAINER),
            Health::Expired => (c::ERROR, c::ERROR_CONTAINER),
            Health::OutOfStock => (c::OUTLINE, c::SURFACE_CONTAINER),
        }
    }
}

impl StockRow {
    fn total_qty(&self) -> f64 {
        self.qty + self.free_qty
    }

    fn is_low(&self) -> bool {
        self.product.reorder > 0.0 && self.qty <= self.product.reorder
    }

    fn has_expired(&self, today: i64) -> bool {
        self.batches
            .iter()
            .any(|b| b.has_stock() && b.days_left(today).is_some_and(|d| d < 0))
    }

    fn has_expiring(&self, today: i64) -> bool {
        self.batches.iter().any(|b| {
            b.has_stock()
                && b.days_left(today)
                    .is_some_and(|d| (0..=EXPIRY_WINDOW_DAYS).contains(&d))
        })
    }

    fn next_expiry(&self, today: i64) -> Option<(&str, i64)> {
        self.batches
            .iter()
            .filter(|b| b.has_stock())
            .filter_map(|b| b.days_left(today).map(|d| (b.expiry.as_str(), d)))
            .min_by_key(|(_, d)| *d)
    }

    fn health(&self, today: i64) -> Health {
        if self.total_qty() <= 0.0 {
            Health::OutOfStock
        } else if self.has_expired(today) {
            Health::Expired
        } else if self.has_expiring(today) {
            Health::Expiring
        } else if self.is_low() {
            Health::Low
        } else {
            Health::Healthy
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum StockFilter {
    #[default]
    All,
    Healthy,
    Low,
    Expiring,
    Expired,
    OutOfStock,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SortBy {
    #[default]
    Name,
    Value,
    QtyLow,
    Expiry,
}

fn sort_label(sort: SortBy) -> &'static str {
    match sort {
        SortBy::Name => "Name  (A–Z)",
        SortBy::Value => "Stock value  (high to low)",
        SortBy::QtyLow => "Quantity  (lowest first)",
        SortBy::Expiry => "Expiry  (soonest first)",
    }
}

fn row_matches(row: &StockRow, filter: StockFilter, today: i64) -> bool {
    match filter {
        StockFilter::All => true,
        StockFilter::Healthy => row.health(today) == Health::Healthy,
        StockFilter::Low => row.is_low(),
        StockFilter::Expiring => row.has_expiring(today),
        StockFilter::Expired => row.has_expired(today),
        StockFilter::OutOfStock => row.total_qty() <= 0.0,
    }
}

#[derive(Clone, Default)]
struct State {
    year: i32,
    search: String,
    loaded_search: String,
    rows: Vec<StockRow>,
    summary: StockSummary,
    order: Option<(StockFilter, SortBy)>,
    visible: Vec<usize>,
    visible_value: i64,
    selected: Option<i64>,
    error: String,
    loaded: bool,
    filter: StockFilter,
    sort: SortBy,
    // UI only
    last_pass: u64,
    entered_at: f64,
    shown_detail: Option<i64>,
    selected_at: f64,
    refreshed_at: Option<f64>,
    scroll_to_register: bool,
    tab: Tab,
    control: Control,
}

// ───────────────────────── Entry point ─────────────────────────
pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    crate::theme::page_fade_in(ui, "stock_overview", |ui| {
        let state_id = Id::unique(STATE_ID);

        let mut state = ui
            .ctx()
            .data_mut(|d| d.remove_temp::<State>(state_id).unwrap_or_default());

        let frame = ui.ctx().cumulative_frame_nr();
        let reopened = !state.loaded || frame > state.last_pass + 1;
        if reopened {
            state.control.invalidate();
        }
        if reopened
            || !state.loaded
            || state.year != app.selected_year
            || state.loaded_search != state.search
        {
            state.year = app.selected_year;
            state.loaded_search = state.search.clone();
            state.loaded = true;
            reload(app, &mut state);
        }

        let today = today_days();
        let now = ui.input(|i| i.time);

        // Replay the entrance animation each time the screen is opened.
        if reopened {
            state.entered_at = now;
        }
        state.last_pass = frame;

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.selected = None;
        }

        // Height of the visible window, used to size the register.
        let view_h = ui.available_height();

        ScrollArea::vertical()
            .id_salt("aster_stock_full_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 10.0);
                apply_style(ui);
                ui.add_space(8.0);
                let start = state.entered_at;

                reveal(ui, start, 0, |ui| draw_header(ui, app, &mut state));
                ui.add_space(crate::theme::density(ui.ctx()).gap() + 4.0);

                let previous = state.tab;
                let width = ((ui.available_width() - 12.0) / 3.0).clamp(100.0, 150.0);
                crate::widgets::segmented_value(
                    ui,
                    &mut state.tab,
                    &[
                        (Tab::Overview, "Overview"),
                        (Tab::Movements, "Movements"),
                        (Tab::Adjustments, "Adjustments"),
                    ],
                    width,
                    c::SURFACE_CONTAINER_LOW,
                    "stock_workspace_tabs",
                );
                if previous != state.tab {
                    state.control.invalidate();
                }
                ui.add_space(crate::theme::density(ui.ctx()).gap());
                if state.tab != Tab::Overview {
                    let tab = state.tab;
                    crate::theme::page_fade_in(
                        ui,
                        if tab == Tab::Movements {
                            "stock_movements_tab"
                        } else {
                            "stock_adjustments_tab"
                        },
                        |ui| {
                            if state.control.show(ui, app, tab) {
                                reload(app, &mut state);
                            }
                        },
                    );
                    ui.add_space(28.0);
                    return;
                }

                if !state.error.is_empty() {
                    egui::Frame::new()
                        .fill(c::ERROR_CONTAINER)
                        .stroke(Stroke::new(1.0_f32, c::ERROR))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new(&state.error)
                                    .font(crate::theme::body(13.5))
                                    .color(c::ERROR),
                            );
                        });
                    ui.add_space(crate::theme::density(ui.ctx()).gap());
                }

                if state.summary.day != Some(today) {
                    state.summary = StockSummary::build(&state, today);
                    state.order = None;
                }
                draw_alert(ui, &mut state);
                reveal(ui, start, 1, |ui| draw_metrics(ui, &mut state));
                ui.add_space(crate::theme::density(ui.ctx()).gap());

                reveal(ui, start, 2, |ui| {
                    draw_workspace(ui, &mut state, today, view_h)
                });
                ui.add_space(crate::theme::density(ui.ctx()).gap());

                reveal(ui, start, 3, |ui| {
                    if ui.available_width() >= 900.0 {
                        ui.columns(2, |cols| {
                            health_card(&mut cols[0], &mut state);
                            top_value_card(&mut cols[1], &mut state);
                        });
                    } else {
                        health_card(ui, &mut state);
                        ui.add_space(crate::theme::density(ui.ctx()).gap());
                        top_value_card(ui, &mut state);
                    }
                });
                ui.add_space(crate::theme::density(ui.ctx()).gap());
                reveal(ui, start, 4, |ui| expiry_card(ui, &state));

                ui.add_space(28.0);
            });

        ui.ctx().data_mut(|d| d.insert_temp(state_id, state));
    });
}

fn reload(app: &AsterApp, state: &mut State) {
    state.rows.clear();
    state.summary = StockSummary::default();
    state.order = None;
    state.error.clear();

    let Some(db) = app.db.as_ref() else {
        state.error = "Database is not available.".into();
        return;
    };

    let records = match db.stock_batches(app.selected_year, &state.search) {
        Ok(records) => records,
        Err(error) => {
            state.error = error;
            return;
        }
    };

    let mut positions = std::collections::HashMap::new();
    for record in records {
        let product_id = record.product_id;

        let index = *positions.entry(product_id).or_insert_with(|| {
            state.rows.push(StockRow {
                product: ProductLite {
                    id: record.product_id,
                    name: record.product_name.clone(),
                    brand: record.brand_name.clone(),
                    unit: record.unit_name.clone(),
                    reorder: record.reorder_level,
                },
                ..Default::default()
            });

            state.rows.len() - 1
        });
        let row = &mut state.rows[index];

        if record.batch_id.is_some() {
            let qty = record.quantity_milli as f64 / 1000.0;
            let free_qty = record.free_quantity_milli as f64 / 1000.0;

            row.qty += qty;
            row.free_qty += free_qty;

            row.stock_value += (qty * record.purchase_rate_paise as f64).round() as i64;

            row.batches.push(Batch {
                batch: record.batch_no.clone(),
                expiry: record.expiry_date.clone(),
                qty,
                free_qty,
                mrp: record.mrp_paise,
                sale_rate: record.sale_rate_paise,
                cost: record.purchase_rate_paise as i64,
            });
        }
    }
}

// ───────────────────────── Page sections ─────────────────────────
fn draw_header(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    crate::widgets::page_header(
        ui,
        "Inventory",
        "Stock",
        "On-hand inventory, batch movements and stock corrections",
        |ui| {
            if crate::theme::refresh_button(ui, "stock_refresh", "Refresh").clicked() {
                let now = ui.input(|i| i.time);
                state.year = app.selected_year;
                state.loaded_search = state.search.clone();
                state.loaded = true;
                reload(app, state);
                state.control.invalidate();
                state.refreshed_at = state.error.is_empty().then_some(now);
            }
        },
    );
}

fn draw_alert(ui: &mut Ui, state: &mut State) {
    let (batches, value) = state.summary.expired;
    if batches == 0 {
        return;
    }

    egui::Frame::new()
        .fill(c::ERROR_CONTAINER)
        .stroke(Stroke::new(1.0_f32, c::ERROR))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                dot(ui, c::ERROR);
                ui.label(
                    RichText::new(format!(
                        "{batches} expired batch{} still on the shelf  ·  {} at cost",
                        if batches == 1 { "" } else { "es" },
                        format_paise(value)
                    ))
                    .font(crate::theme::body(14.0))
                    .strong()
                    .color(c::ERROR),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, "Show expired products", None, Kind::Secondary).clicked() {
                        state.filter = StockFilter::Expired;
                        state.scroll_to_register = true;
                    }
                });
            });
        });
    ui.add_space(12.0);
}

fn draw_metrics(ui: &mut Ui, state: &mut State) {
    let total_products = state.rows.len();
    let StockSummary {
        in_stock,
        total_qty,
        total_value,
        low,
        out,
        expired: (expired_batches, expired_value),
        expiring_batches,
        ..
    } = state.summary;
    ui.columns(4, |cols| {
        metric(
            &mut cols[0],
            "PRODUCTS",
            &total_products.to_string(),
            &format!("{in_stock} in stock · {out} out of stock"),
            c::PRIMARY,
        );
        metric(
            &mut cols[1],
            "STOCK VALUATION",
            &format_paise(total_value),
            &format!("{} units on hand", format_qty(total_qty)),
            c::PRIMARY,
        );
        let low_card = metric(
            &mut cols[2],
            "LOW STOCK",
            &low.to_string(),
            "At or below reorder level",
            if low > 0 { c::WARNING } else { c::SUCCESS_TEXT },
        );
        if clickable(&mut cols[2], low_card, "stock_metric_low").clicked() {
            state.filter = StockFilter::Low;
            state.scroll_to_register = true;
        }
        let expiry = metric(
            &mut cols[3],
            "EXPIRY ALERTS",
            &(expired_batches + expiring_batches).to_string(),
            &format!(
                "{expired_batches} expired · {expiring_batches} within {EXPIRY_WINDOW_DAYS} days{}",
                if expired_batches > 0 {
                    format!(" · {} at risk", format_paise(expired_value))
                } else {
                    String::new()
                }
            ),
            if expired_batches > 0 {
                c::ERROR
            } else if expiring_batches > 0 {
                c::YELLOW
            } else {
                c::SUCCESS_TEXT
            },
        );
        if clickable(&mut cols[3], expiry, "stock_metric_expiry").clicked() {
            state.filter = if expired_batches > 0 {
                StockFilter::Expired
            } else {
                StockFilter::Expiring
            };
            state.scroll_to_register = true;
        }
    });
}

// Recompute only when the catalogue changes or the calendar rolls over.
#[derive(Clone, Default)]
struct StockSummary {
    day: Option<i64>,
    in_stock: usize,
    total_qty: f64,
    total_value: i64,
    low: usize,
    out: usize,
    expired: (usize, i64),
    expiring_batches: usize,
    counts: [usize; 5],
    matches: [usize; 6],
    top: Vec<(i64, String, i64)>,
    value: [i64; 7],
    units: [f64; 7],
    batches: [usize; 7],
}
impl StockSummary {
    fn build(state: &State, today: i64) -> Self {
        let total_products = state.rows.len();
        let in_stock = state.rows.iter().filter(|r| r.total_qty() > 0.0).count();
        let total_qty: f64 = state.rows.iter().map(|r| r.qty).sum();
        let total_value: i64 = state.rows.iter().map(|r| r.stock_value).sum();
        let low = state.rows.iter().filter(|r| r.is_low()).count();
        let out = state.rows.iter().filter(|r| r.total_qty() <= 0.0).count();
        let (expired_batches, expired_value) = expired_exposure(&state.rows, today);
        let expiring_batches: usize = state
            .rows
            .iter()
            .flat_map(|r| r.batches.iter())
            .filter(|b| {
                b.has_stock()
                    && b.days_left(today)
                        .is_some_and(|d| (0..=EXPIRY_WINDOW_DAYS).contains(&d))
            })
            .count();

        let mut counts = [0_usize; 5];
        for row in &state.rows {
            let idx = match row.health(today) {
                Health::Healthy => 0,
                Health::Low => 1,
                Health::Expiring => 2,
                Health::Expired => 3,
                Health::OutOfStock => 4,
            };
            counts[idx] += 1;
        }

        let mut rows: Vec<(i64, String, i64)> = state
            .rows
            .iter()
            .filter(|r| r.stock_value > 0)
            .map(|r| (r.product.id, r.product.name.clone(), r.stock_value))
            .collect();
        rows.sort_by(|a, b| b.2.cmp(&a.2));
        rows.truncate(6);

        let mut value = [0_i64; 7];
        let mut units = [0.0_f64; 7];
        let mut batches = [0_usize; 7];
        for batch in state.rows.iter().flat_map(|r| r.batches.iter()) {
            if !batch.has_stock() {
                continue;
            }
            let idx = expiry_bucket(batch.days_left(today));
            value[idx] += batch.value();
            units[idx] += batch.qty + batch.free_qty;
            batches[idx] += 1;
        }

        let matches = [
            total_products,
            counts[0],
            low,
            state.rows.iter().filter(|r| r.has_expiring(today)).count(),
            state.rows.iter().filter(|r| r.has_expired(today)).count(),
            out,
        ];
        Self {
            day: Some(today),
            in_stock,
            total_qty,
            total_value,
            low,
            out,
            expired: (expired_batches, expired_value),
            expiring_batches,
            counts,
            matches,
            top: rows,
            value,
            units,
            batches,
        }
    }
}

fn expired_exposure(rows: &[StockRow], today: i64) -> (usize, i64) {
    let mut count = 0;
    let mut value = 0;
    for batch in rows.iter().flat_map(|r| r.batches.iter()) {
        if batch.has_stock() && batch.days_left(today).is_some_and(|d| d < 0) {
            count += 1;
            value += batch.value();
        }
    }
    (count, value)
}

struct Seg {
    label: &'static str,
    count: usize,
    color: Color32,
    filter: StockFilter,
}

fn health_card(ui: &mut Ui, state: &mut State) {
    card(ui, |ui| {
        ui.set_min_height(250.0);
        section_title(
            ui,
            "Stock health",
            "Products by condition · click to filter",
        );
        ui.add_space(12.0);

        let counts = state.summary.counts;
        let segs = [
            Seg {
                label: "Healthy",
                count: counts[0],
                color: c::SUCCESS_TEXT,
                filter: StockFilter::Healthy,
            },
            Seg {
                label: "Low stock",
                count: counts[1],
                color: c::WARNING,
                filter: StockFilter::Low,
            },
            Seg {
                label: "Expiring soon",
                count: counts[2],
                color: c::YELLOW,
                filter: StockFilter::Expiring,
            },
            Seg {
                label: "Expired",
                count: counts[3],
                color: c::ERROR,
                filter: StockFilter::Expired,
            },
            Seg {
                label: "Out of stock",
                count: counts[4],
                color: c::OUTLINE,
                filter: StockFilter::OutOfStock,
            },
        ];
        let total: usize = counts.iter().sum();

        ui.horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(172.0), Sense::hover());
            donut(ui, rect, &resp, &segs, &total.to_string(), "products");

            ui.add_space(10.0);
            ui.vertical(|ui| {
                for seg in &segs {
                    ui.horizontal(|ui| {
                        dot(ui, seg.color);
                        let r = ui.add(
                            egui::Button::new(
                                RichText::new(seg.label)
                                    .font(crate::theme::body(14.0))
                                    .color(c::ON_SURFACE),
                            )
                            .frame(false),
                        );
                        if r.on_hover_text("Filter the stock table").clicked() {
                            state.filter = seg.filter;
                            state.scroll_to_register = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(seg.count.to_string())
                                    .font(crate::theme::body(14.0))
                                    .strong()
                                    .color(c::ON_SURFACE),
                            );
                        });
                    });
                }
            });
        });
    });
}

fn top_value_card(ui: &mut Ui, state: &mut State) {
    card(ui, |ui| {
        ui.set_min_height(250.0);
        section_title(
            ui,
            "Highest stock value",
            "Top six products at cost · click to open",
        );
        ui.add_space(12.0);

        let rows = &state.summary.top;
        if rows.is_empty() {
            ui.add_space(40.0);
            crate::widgets::empty_state(
                ui,
                "No stock value yet",
                "Received batches will appear here.",
            );
            return;
        }

        let max = rows.iter().map(|r| r.2).max().unwrap_or(1).max(1);
        let total = state.summary.total_value;

        for (id, name, value) in rows {
            let selected = state.selected == Some(*id);
            ui.horizontal(|ui| {
                let text = RichText::new(truncate(name, 26))
                    .font(crate::theme::body(14.0))
                    .color(if selected { c::PRIMARY } else { c::ON_SURFACE });
                let text = if selected { text.strong() } else { text };
                let r = ui.add(egui::Button::new(text).frame(false));
                if r.on_hover_text(name.as_str()).clicked() {
                    state.selected = if selected { None } else { Some(*id) };
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {:.0}%",
                            format_paise(*value),
                            *value as f64 / total.max(1) as f64 * 100.0
                        ))
                        .font(crate::theme::body(13.5))
                        .strong()
                        .color(c::ON_SURFACE),
                    );
                });
            });
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), c::PRIMARY_CONTAINER);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    rect.min,
                    Vec2::new(rect.width() * (*value as f32 / max as f32), rect.height()),
                ),
                CornerRadius::same(4),
                if selected {
                    c::PRIMARY
                } else {
                    c::PRIMARY_SOFT
                },
            );
            ui.add_space(5.0);
        }
    });
}

fn expiry_card(ui: &mut Ui, state: &State) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                section_title(
                    ui,
                    "Expiry exposure",
                    "Stock value at cost, grouped by time left to expiry",
                );
            });
        });
        ui.add_space(12.0);

        const LABELS: [&str; 7] = [
            "Expired",
            "0–30 days",
            "31–60 days",
            "61–90 days",
            "91–180 days",
            "180+ days",
            "No expiry",
        ];
        let colors = [
            c::ERROR,
            c::WARNING,
            c::YELLOW,
            c::SUCCESS,
            c::SUCCESS,
            c::SUCCESS_TEXT,
            c::OUTLINE,
        ];

        let StockSummary {
            value,
            units,
            batches,
            ..
        } = state.summary;
        if batches.iter().sum::<usize>() == 0 {
            ui.add_space(30.0);
            crate::widgets::empty_state(
                ui,
                "No batches on hand",
                "Expiry exposure will appear once stock is received.",
            );
            return;
        }

        let max = value.iter().copied().max().unwrap_or(0);
        let top = nice_max(max);

        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.0), Sense::hover());
        let painter = ui.painter_at(rect.expand(2.0));
        let plot = Rect::from_min_max(
            Pos2::new(rect.left() + 62.0, rect.top() + 22.0),
            Pos2::new(rect.right() - 4.0, rect.bottom() - 28.0),
        );
        let group_w = plot.width() / 7.0;

        let hovered = resp.hover_pos().and_then(|p| {
            if plot.expand2(Vec2::new(0.0, 14.0)).contains(p) {
                Some((((p.x - plot.left()) / group_w) as usize).min(6))
            } else {
                None
            }
        });

        for i in 0..=4 {
            let y = plot.bottom() - plot.height() * i as f32 / 4.0;
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                Stroke::new(
                    1.0_f32,
                    if i == 0 {
                        c::ON_SURFACE_VARIANT
                    } else {
                        c::OUTLINE_VARIANT
                    },
                ),
            );
            painter.text(
                Pos2::new(plot.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                compact(top / 4 * i),
                FontId::proportional(12.0),
                c::ON_SURFACE_VARIANT,
            );
        }

        let bar_w = (group_w * 0.5).clamp(16.0, 70.0);
        for i in 0..7 {
            let cx = plot.left() + group_w * (i as f32 + 0.5);

            if hovered == Some(i) {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(cx - group_w / 2.0 + 3.0, plot.top() - 8.0),
                        Pos2::new(cx + group_w / 2.0 - 3.0, plot.bottom()),
                    ),
                    CornerRadius::same(6),
                    c::PRIMARY_CONTAINER,
                );
            }

            if value[i] > 0 {
                let h = (plot.height() * value[i] as f32 / top as f32).max(3.0);
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(cx - bar_w / 2.0, plot.bottom() - h),
                        Pos2::new(cx + bar_w / 2.0, plot.bottom()),
                    ),
                    CornerRadius {
                        nw: 5,
                        ne: 5,
                        sw: 0,
                        se: 0,
                    },
                    colors[i],
                );
                painter.text(
                    Pos2::new(cx, plot.bottom() - h - 4.0),
                    Align2::CENTER_BOTTOM,
                    compact(value[i]),
                    FontId::proportional(12.0),
                    c::ON_SURFACE,
                );
            }

            painter.text(
                Pos2::new(cx, plot.bottom() + 8.0),
                Align2::CENTER_TOP,
                LABELS[i],
                FontId::proportional(12.0),
                if hovered == Some(i) {
                    c::ON_SURFACE
                } else {
                    c::ON_SURFACE_VARIANT
                },
            );
        }

        if let Some(i) = hovered {
            resp.on_hover_ui_at_pointer(|ui| {
                ui.label(
                    RichText::new(LABELS[i])
                        .font(crate::theme::body(14.0))
                        .strong()
                        .color(colors[i]),
                );
                ui.label(
                    RichText::new(format!("Batches: {}", batches[i]))
                        .font(crate::theme::body(13.0)),
                );
                ui.label(
                    RichText::new(format!("Units: {}", format_qty(units[i])))
                        .font(crate::theme::body(13.0)),
                );
                ui.label(
                    RichText::new(format!("Value at cost: {}", format_paise(value[i])))
                        .font(crate::theme::body(13.0))
                        .strong(),
                );
            });
        }
    });
}

fn expiry_bucket(days: Option<i64>) -> usize {
    match days {
        None => 6,
        Some(d) if d < 0 => 0,
        Some(d) if d <= 30 => 1,
        Some(d) if d <= 60 => 2,
        Some(d) if d <= 90 => 3,
        Some(d) if d <= 180 => 4,
        Some(_) => 5,
    }
}

fn draw_workspace(ui: &mut Ui, state: &mut State, today: i64, view_h: f32) {
    let now = ui.input(|i| i.time);
    let newly_opened = state.selected.is_some() && state.selected != state.shown_detail;
    if newly_opened {
        state.selected_at = now;
    }
    state.shown_detail = state.selected;

    let table_h = (view_h - 120.0).clamp(480.0, 860.0);
    let available = ui.available_width();
    let detail_open = state.selected.is_some();

    if !detail_open {
        draw_register(ui, state, today, table_h);
        return;
    }

    // Narrow window: report above the register instead of squeezing both.
    if available < 1050.0 {
        let shown = reveal(ui, state.selected_at, 0, |ui| draw_detail(ui, state, today));
        if newly_opened {
            shown.scroll_to_me(None);
        }
        ui.add_space(crate::theme::density(ui.ctx()).gap());
        draw_register(ui, state, today, table_h);
        return;
    }

    let detail_w = (available * 0.32).clamp(350.0, 440.0);
    let table_w = available - detail_w - crate::theme::density(ui.ctx()).gap();

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            Vec2::new(table_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.set_width(table_w);
                draw_register(ui, state, today, table_h)
            },
        );
        ui.add_space(crate::theme::density(ui.ctx()).gap());
        ui.allocate_ui_with_layout(
            Vec2::new(detail_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.set_width(detail_w);
                let shown = reveal(ui, state.selected_at, 0, |ui| draw_detail(ui, state, today));
                if newly_opened {
                    shown.scroll_to_me(None);
                }
            },
        );
    });
}

fn draw_register(ui: &mut Ui, state: &mut State, today: i64, table_h: f32) {
    if std::mem::take(&mut state.scroll_to_register) {
        ui.scroll_to_cursor(Some(Align::TOP));
    }
    card(ui, |ui| {
        section_title(
            ui,
            "Stock register",
            "Search, filter and sort the catalogue. Click a row for the batch report.",
        );
        ui.add_space(14.0);

        // Toolbar
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(caps("SEARCH"));
                ui.add_sized(
                    [340.0, 36.0],
                    egui::TextEdit::singleline(&mut state.search)
                        .hint_text("Medicine, brand, batch or barcode")
                        .margin(Margin::symmetric(12, 9)),
                );
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(caps("SORT BY"));
                egui::ComboBox::from_id_salt("stock_sort")
                    .width(230.0)
                    .selected_text(
                        RichText::new(sort_label(state.sort)).font(crate::theme::body(14.0)),
                    )
                    .show_ui(ui, |ui| {
                        for s in [SortBy::Name, SortBy::Value, SortBy::QtyLow, SortBy::Expiry] {
                            ui.selectable_value(&mut state.sort, s, sort_label(s));
                        }
                    });
            });
            if !state.search.is_empty() || state.filter != StockFilter::All {
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(caps(" "));
                    if action(ui, "Clear filters", Some(Icon::Close), Kind::Secondary).clicked() {
                        state.search.clear();
                        state.filter = StockFilter::All;
                    }
                });
            }
        });

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for (label, filter) in [
                ("All", StockFilter::All),
                ("Healthy", StockFilter::Healthy),
                ("Low stock", StockFilter::Low),
                ("Expiring in 90 days", StockFilter::Expiring),
                ("Expired", StockFilter::Expired),
                ("Out of stock", StockFilter::OutOfStock),
            ] {
                let n = state.summary.matches[filter as usize];
                let kind = Kind::Chip(state.filter == filter);
                if action(ui, &format!("{label}  {n}"), None, kind).clicked() {
                    state.filter = filter;
                }
            }
        });

        ui.add_space(14.0);

        // Visible rows
        if state.order != Some((state.filter, state.sort)) {
            let rows = &state.rows;
            let view = &mut state.visible;
            view.clear();
            view.extend((0..rows.len()).filter(|&i| row_matches(&rows[i], state.filter, today)));
            match state.sort {
                SortBy::Name => view.sort_by_cached_key(|&i| rows[i].product.name.to_lowercase()),
                SortBy::Value => view.sort_by_key(|&i| std::cmp::Reverse(rows[i].stock_value)),
                SortBy::QtyLow => view.sort_by(|&a, &b| {
                    rows[a]
                        .total_qty()
                        .partial_cmp(&rows[b].total_qty())
                        .unwrap_or(std::cmp::Ordering::Equal)
                }),
                SortBy::Expiry => view.sort_by_cached_key(|&i| {
                    rows[i].next_expiry(today).map_or(i64::MAX, |(_, d)| d)
                }),
            }
            state.visible_value = view.iter().map(|&i| rows[i].stock_value).sum();
            state.order = Some((state.filter, state.sort));
        }
        let view = &state.visible;
        if view.is_empty() {
            crate::widgets::empty_state(
                ui,
                "No matching stock items",
                "Try another search, filter or sort.",
            );
            return;
        }

        // 24 = side margins, 60 = five column gaps
        let inner = (ui.available_width() - 84.0).max(520.0);
        let w = [
            inner * 0.27, // medicine
            inner * 0.13, // status
            inner * 0.12, // on hand
            inner * 0.08, // batches
            inner * 0.20, // next expiry
            inner * 0.20, // value
        ];

        egui::Frame::new()
            .fill(c::SURFACE_CONTAINER_LOW)
            .corner_radius(CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            })
            .inner_margin(Margin::symmetric(12, 4))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (i, (label, align)) in [
                        ("MEDICINE / BRAND", Align::Min),
                        ("STATUS", Align::Min),
                        ("ON HAND", Align::Max),
                        ("BATCHES", Align::Max),
                        ("NEXT EXPIRY", Align::Max),
                        ("VALUE AT COST", Align::Max),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        cell(ui, w[i], 30.0, align, |ui| {
                            ui.label(caps(label));
                        });
                    }
                });
            });

        let mut clicked: Option<i64> = None;

        egui::Frame::new()
            .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
            .corner_radius(CornerRadius {
                nw: 0,
                ne: 0,
                sw: 8,
                se: 8,
            })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                let row_height = STOCK_CELL_HEIGHT + 12.;
                ScrollArea::vertical()
                    .id_salt("stock_table_rows")
                    .min_scrolled_height(table_h)
                    .max_height(table_h)
                    .auto_shrink([false, true])
                    .show_rows(ui, row_height, view.len(), |ui, range| {
                        for idx in range {
                            let row = &state.rows[view[idx]];
                            let selected = state.selected == Some(row.product.id);
                            let bg = if selected {
                                c::PRIMARY_CONTAINER
                            } else if idx % 2 == 0 {
                                c::SURFACE
                            } else {
                                c::SURFACE_LOW
                            };

                            let area = Rect::from_min_size(
                                ui.cursor().min,
                                Vec2::new(ui.available_width(), row_height),
                            );
                            let hover = ui.ctx().animate_bool_with_time(
                                Id::unique(("stock_row", row.product.id)),
                                ui.rect_contains_pointer(area),
                                crate::theme::anim(ui.ctx()),
                            );

                            let frame = egui::Frame::new()
                                .fill(if selected {
                                    bg
                                } else {
                                    mix(bg, c::PRIMARY_CONTAINER, hover * 0.7)
                                })
                                .inner_margin(Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    // so a click on text still selects the row
                                    ui.style_mut().interaction.selectable_labels = false;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        stock_row(ui, row, today, &w);
                                    });
                                });

                            let resp = frame
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);

                            let accent = if selected { 1.0 } else { hover };
                            if accent > 0.0 {
                                let r = resp.rect;
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        r.min + Vec2::new(0.0, 10.0),
                                        Vec2::new(3.0, r.height() - 20.0),
                                    ),
                                    CornerRadius::same(2),
                                    c::PRIMARY.gamma_multiply(accent),
                                );
                            }
                            if resp.clicked() {
                                clicked = Some(row.product.id);
                            }
                        }
                    });
            });

        let shown_value = state.visible_value;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Showing {} of {} products",
                    view.len(),
                    state.rows.len()
                ))
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Value in view: {}", format_paise(shown_value)))
                        .font(crate::theme::body(13.0))
                        .strong()
                        .color(c::ON_SURFACE),
                );
            });
        });

        if let Some(id) = clicked {
            state.selected = if state.selected == Some(id) {
                None
            } else {
                Some(id)
            };
        }
    });
}

const STOCK_CELL_HEIGHT: f32 = 58.;
fn stock_row(ui: &mut Ui, row: &StockRow, today: i64, w: &[f32; 6]) {
    let health = row.health(today);
    let (fg, bg) = health.colors();

    cell(ui, w[0], STOCK_CELL_HEIGHT, Align::Min, |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(&row.product.name)
                    .font(crate::theme::body(15.0))
                    .color(c::ON_SURFACE),
            )
            .truncate(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(if row.product.brand.is_empty() {
                    "—"
                } else {
                    &row.product.brand
                })
                .font(crate::theme::body(12.0))
                .color(c::MUTED_SOFT),
            )
            .truncate(),
        );
    });

    cell(ui, w[1], STOCK_CELL_HEIGHT, Align::Min, |ui| {
        badge(ui, health.label(), fg, bg);
    });

    cell(ui, w[2], STOCK_CELL_HEIGHT, Align::Max, |ui| {
        ui.label(
            RichText::new(format!("{} {}", format_qty(row.qty), row.product.unit))
                .font(crate::theme::body(14.0))
                .strong()
                .color(if row.is_low() {
                    c::WARNING
                } else {
                    c::ON_SURFACE
                }),
        );
        if row.product.reorder > 0.0 {
            ui.label(
                RichText::new(format!("reorder at {}", format_qty(row.product.reorder)))
                    .font(crate::theme::body(11.5))
                    .color(c::ON_SURFACE_VARIANT),
            );
        }
    });

    cell(ui, w[3], STOCK_CELL_HEIGHT, Align::Max, |ui| {
        ui.label(
            RichText::new(row.batches.len().to_string())
                .font(crate::theme::body(14.0))
                .color(c::ON_SURFACE),
        );
    });

    cell(ui, w[4], STOCK_CELL_HEIGHT, Align::Max, |ui| {
        match row.next_expiry(today) {
            Some((date, days)) => {
                let (color, _) = expiry_tone(days);
                ui.label(
                    RichText::new(date)
                        .font(crate::theme::body(13.5))
                        .color(c::ON_SURFACE),
                );
                ui.label(
                    RichText::new(expiry_text(days))
                        .font(crate::theme::body(12.0))
                        .strong()
                        .color(color),
                );
            }
            None => {
                ui.label(
                    RichText::new("—")
                        .font(crate::theme::body(14.0))
                        .color(c::ON_SURFACE_VARIANT),
                );
            }
        }
    });

    cell(ui, w[5], STOCK_CELL_HEIGHT, Align::Max, |ui| {
        ui.label(
            RichText::new(format_paise(row.stock_value))
                .font(crate::theme::mono(14.0))
                .strong()
                .color(c::ON_SURFACE),
        );
    });
}

fn draw_detail(ui: &mut Ui, state: &mut State, today: i64) {
    let Some(id) = state.selected else {
        return;
    };
    let Some(row) = state.rows.iter().find(|r| r.product.id == id) else {
        return;
    };

    let mut close = false;
    let health = row.health(today);
    let (fg, bg) = health.colors();

    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(caps("PRODUCT REPORT"));
                ui.label(
                    RichText::new(&row.product.name)
                        .font(crate::theme::body(22.0))
                        .color(c::ON_SURFACE),
                );
                if !row.product.brand.is_empty() {
                    ui.label(
                        RichText::new(&row.product.brand)
                            .font(crate::theme::body(13.5))
                            .color(c::ON_SURFACE_VARIANT),
                    );
                }
                ui.add_space(2.0);
                badge(ui, health.label(), fg, bg);
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if action(ui, "", Some(Icon::Close), Kind::Secondary)
                    .on_hover_text("Close report  (Esc)")
                    .clicked()
                {
                    close = true;
                }
            });
        });

        ui.add_space(14.0);
        ui.columns(2, |cols| {
            mini_stat(
                &mut cols[0],
                "ON HAND",
                &format!("{} {}", format_qty(row.qty), row.product.unit),
                c::ON_SURFACE,
            );
            mini_stat(
                &mut cols[1],
                "FREE QTY",
                &format_qty(row.free_qty),
                c::ON_SURFACE,
            );
        });
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            mini_stat(
                &mut cols[0],
                "BATCHES",
                &row.batches.len().to_string(),
                c::ON_SURFACE,
            );
            mini_stat(
                &mut cols[1],
                "STOCK VALUE",
                &format_paise(row.stock_value),
                c::PRIMARY,
            );
        });

        // Stock level vs reorder
        if row.product.reorder > 0.0 {
            ui.add_space(12.0);
            ui.label(caps("STOCK LEVEL VS REORDER POINT"));
            let cap = (row.product.reorder * 2.0).max(row.qty).max(1.0);
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), c::PRIMARY_CONTAINER);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    rect.min,
                    Vec2::new(rect.width() * (row.qty / cap) as f32, rect.height()),
                ),
                CornerRadius::same(6),
                if row.is_low() {
                    c::WARNING
                } else {
                    c::SUCCESS_TEXT
                },
            );
            let marker_x = rect.left() + rect.width() * (row.product.reorder / cap) as f32;
            ui.painter().line_segment(
                [
                    Pos2::new(marker_x, rect.top() - 3.0),
                    Pos2::new(marker_x, rect.bottom() + 3.0),
                ],
                Stroke::new(2.0_f32, c::ON_SURFACE),
            );
            ui.label(
                RichText::new(format!(
                    "{} on hand · reorder at {}",
                    format_qty(row.qty),
                    format_qty(row.product.reorder)
                ))
                .font(crate::theme::body(12.5))
                .color(if row.is_low() {
                    c::WARNING
                } else {
                    c::ON_SURFACE_VARIANT
                }),
            );
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(10.0);
        ui.label(caps("BATCH BREAKDOWN  ·  SOONEST EXPIRY FIRST"));
        ui.add_space(6.0);

        if row.batches.is_empty() {
            crate::widgets::empty_state(
                ui,
                "No batches recorded",
                "Receive stock to create batches.",
            );
            return;
        }

        let mut batches: Vec<&Batch> = row.batches.iter().collect();
        batches.sort_by_key(|b| b.days_left(today).unwrap_or(i64::MAX));
        let max_qty = batches
            .iter()
            .map(|b| b.qty + b.free_qty)
            .fold(0.0_f64, f64::max)
            .max(1.0);

        ScrollArea::vertical()
            .id_salt("stock_detail_batches")
            .min_scrolled_height(420.0)
            .max_height(420.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for batch in batches {
                    let days = batch.days_left(today);
                    let (tone, tone_bg) = match days {
                        Some(d) => expiry_tone(d),
                        None => (c::OUTLINE, c::SURFACE_CONTAINER),
                    };

                    egui::Frame::new()
                        .fill(c::SURFACE_LOW)
                        .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Batch {}", batch.batch))
                                        .font(crate::theme::body(14.5))
                                        .strong()
                                        .color(c::ON_SURFACE),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let text = match days {
                                        Some(d) => format!("{} · {}", batch.expiry, expiry_text(d)),
                                        None => "No expiry".to_owned(),
                                    };
                                    badge(ui, &text, tone, tone_bg);
                                });
                            });

                            ui.add_space(4.0);
                            let total = batch.qty + batch.free_qty;
                            ui.label(
                                RichText::new(format!(
                                    "Qty {}  +  {} free",
                                    format_qty(batch.qty),
                                    format_qty(batch.free_qty)
                                ))
                                .font(crate::theme::body(13.0))
                                .color(c::ON_SURFACE),
                            );
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 8.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(4),
                                c::PRIMARY_CONTAINER,
                            );
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    rect.min,
                                    Vec2::new(
                                        rect.width() * (total / max_qty) as f32,
                                        rect.height(),
                                    ),
                                ),
                                CornerRadius::same(4),
                                tone,
                            );

                            ui.add_space(4.0);
                            ui.columns(3, |cols| {
                                cols[0].label(
                                    RichText::new(format!("MRP  {}", format_paise(batch.mrp)))
                                        .font(crate::theme::body(12.5))
                                        .color(c::ON_SURFACE_VARIANT),
                                );
                                cols[1].label(
                                    RichText::new(format!(
                                        "Sale  {}",
                                        format_paise(batch.sale_rate)
                                    ))
                                    .font(crate::theme::body(12.5))
                                    .color(c::ON_SURFACE_VARIANT),
                                );
                                cols[2].label(
                                    RichText::new(format!("Cost  {}", format_paise(batch.cost)))
                                        .font(crate::theme::body(12.5))
                                        .color(c::ON_SURFACE_VARIANT),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Value  {}",
                                        format_paise(batch.value())
                                    ))
                                    .font(crate::theme::body(13.0))
                                    .strong()
                                    .color(c::ON_SURFACE),
                                );
                                if batch.sale_rate > 0 && batch.cost > 0 {
                                    let margin = (batch.sale_rate - batch.cost) as f64
                                        / batch.sale_rate as f64
                                        * 100.0;
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!("Margin {margin:.1}%"))
                                                .font(crate::theme::body(13.0))
                                                .strong()
                                                .color(if margin >= 0.0 {
                                                    c::SUCCESS_TEXT
                                                } else {
                                                    c::ERROR
                                                }),
                                        );
                                    });
                                }
                            });
                        });
                }
            });
    });

    if close {
        state.selected = None;
    }
}

// ───────────────────────── Charts ─────────────────────────
fn arc_points(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = (((a1 - a0).abs() * radius) / 3.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

fn donut(
    ui: &mut Ui,
    rect: Rect,
    resp: &Response,
    segs: &[Seg],
    center_top: &str,
    center_bottom: &str,
) {
    let painter = ui.painter_at(rect.expand(6.0));
    let center = rect.center();
    let thickness = 24.0_f32;
    let radius = rect.width() / 2.0 - thickness / 2.0 - 4.0;
    let total: f32 = segs.iter().map(|s| s.count as f32).sum();

    if total <= 0.0 {
        painter.circle_stroke(center, radius, Stroke::new(thickness, c::PRIMARY_CONTAINER));
    } else {
        let nonzero = segs.iter().filter(|s| s.count > 0).count();
        let gap = if nonzero > 1 { 0.06 } else { 0.0 };

        let hovered = resp.hover_pos().and_then(|p| {
            let d = p - center;
            if (d.length() - radius).abs() > thickness / 2.0 + 3.0 {
                return None;
            }
            let mut ang = d.y.atan2(d.x) + PI / 2.0;
            if ang < 0.0 {
                ang += TAU;
            }
            let mut acc = 0.0;
            for (i, s) in segs.iter().enumerate() {
                let sweep = s.count as f32 / total * TAU;
                if s.count > 0 && ang >= acc && ang < acc + sweep {
                    return Some(i);
                }
                acc += sweep;
            }
            None
        });

        let mut start = -PI / 2.0;
        for (i, seg) in segs.iter().enumerate() {
            if seg.count == 0 {
                continue;
            }
            let sweep = seg.count as f32 / total * TAU;
            let width = if hovered == Some(i) {
                thickness + 5.0
            } else {
                thickness
            };
            if nonzero == 1 {
                painter.circle_stroke(center, radius, Stroke::new(width, seg.color));
            } else {
                let points =
                    arc_points(center, radius, start + gap / 2.0, start + sweep - gap / 2.0);
                painter.add(Shape::line(points, Stroke::new(width, seg.color)));
            }
            start += sweep;
        }

        if let Some(i) = hovered {
            let seg = &segs[i];
            resp.clone().on_hover_text(format!(
                "{}: {} products ({:.0}%)",
                seg.label,
                seg.count,
                seg.count as f32 / total * 100.0
            ));
        }
    }

    painter.text(
        center - Vec2::new(0.0, 9.0),
        Align2::CENTER_CENTER,
        center_top,
        FontId::proportional(30.0),
        c::ON_SURFACE,
    );
    painter.text(
        center + Vec2::new(0.0, 17.0),
        Align2::CENTER_CENTER,
        center_bottom,
        FontId::proportional(13.0),
        c::ON_SURFACE_VARIANT,
    );
}

fn nice_max(max: i64) -> i64 {
    if max <= 0 {
        return 10_000;
    }
    let mag = 10f64.powf((max as f64).log10().floor());
    for m in [1.0, 2.0, 4.0, 5.0, 8.0, 10.0] {
        let v = m * mag;
        if v >= max as f64 {
            return v as i64;
        }
    }
    (10.0 * mag) as i64
}

// ───────────────────────── UI helpers ─────────────────────────
fn apply_style(ui: &mut Ui) {
    let style = ui.style_mut();
    style.visuals.extreme_bg_color = c::ON_PRIMARY;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c::OUTLINE_VARIANT);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c::PRIMARY);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
    style.spacing.interact_size.y = 36.0;
    style.spacing.item_spacing = Vec2::new(12.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.0));
}

fn caps(text: &str) -> RichText {
    RichText::new(text)
        .font(crate::theme::body(10.5))
        .color(c::MUTED_SOFT)
}

fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(crate::theme::body(16.0))
            .family(crate::theme::heading_family())
            .color(c::ON_SURFACE),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(subtitle)
            .font(crate::theme::body(12.0))
            .color(c::MUTED_SOFT),
    );
}

fn metric(ui: &mut Ui, label: &str, value: &str, hint: &str, accent: Color32) -> Response {
    card(ui, |ui| {
        ui.set_min_height(92.0);
        ui.horizontal(|ui| {
            dot(ui, accent);
            ui.label(caps(label));
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(value)
                .font(crate::theme::body(26.0))
                .family(crate::theme::display_family())
                .color(c::ON_SURFACE),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(hint)
                .font(crate::theme::body(12.0))
                .color(c::MUTED_SOFT),
        )
    })
}

/// Makes a card clickable, with an animated outline on hover.
fn clickable(ui: &mut Ui, card: Response, salt: &str) -> Response {
    let response = ui
        .interact(card.rect, Id::unique(salt), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Show these in the stock register");
    let t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::theme::anim(ui.ctx()),
    );
    if t > 0.0 {
        ui.painter().rect_stroke(
            card.rect,
            CornerRadius::same(14),
            Stroke::new(1.5_f32, c::PRIMARY.gamma_multiply(t)),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// Fade and slide a section in, starting `order` steps after `start`.
fn reveal(ui: &mut Ui, start: f64, order: usize, add: impl FnOnce(&mut Ui)) -> Response {
    let now = ui.input(|i| i.time);
    let duration = crate::theme::motion::enter_secs(ui.ctx());
    let t = if duration <= 0.0 {
        1.0
    } else {
        ((now - start - order as f64 * 0.06) / f64::from(duration)).clamp(0.0, 1.0) as f32
    };
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    let eased = 1.0 - (1.0 - t).powi(3);
    ui.scope(|ui| {
        ui.set_opacity(eased);
        ui.add_space((1.0 - eased) * 14.0);
        add(ui);
    })
    .response
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    crate::theme::lerp_color(a, b, t)
}

#[derive(Clone, Copy)]
enum Icon {
    #[allow(dead_code)] // The stock refresh action is reserved for the shared action style.
    Refresh,
    Close,
}

#[derive(Clone, Copy)]
enum Kind {
    #[allow(dead_code)] // Retained for the shared action style used by future stock actions.
    Primary,
    Secondary,
    Chip(bool),
}

/// Button with animated hover and an icon drawn in code.
fn action(ui: &mut Ui, label: &str, icon: Option<Icon>, kind: Kind) -> Response {
    let height = if matches!(kind, Kind::Chip(_)) {
        32.0
    } else {
        36.0
    };
    let font = FontId::proportional(13.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), c::ON_SURFACE)
        .size()
        .x;
    let icon_w = match (icon.is_some(), label.is_empty()) {
        (false, _) => 0.0,
        (true, true) => 12.0,
        (true, false) => 20.0,
    };
    let width = (text_w + icon_w + 28.0).max(height);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        crate::theme::anim(ui.ctx()),
    );

    let dark = c::PRIMARY_DEEP;
    let (fill, border, fg) = match kind {
        Kind::Primary => (
            mix(c::PRIMARY, dark, t),
            mix(c::PRIMARY, dark, t),
            c::ON_PRIMARY,
        ),
        Kind::Secondary => (
            mix(c::SURFACE, c::PRIMARY_CONTAINER, t),
            mix(c::OUTLINE_VARIANT, c::PRIMARY, t * 0.6),
            c::ON_SURFACE,
        ),
        Kind::Chip(true) => (c::PRIMARY_CONTAINER, c::PRIMARY, c::PRIMARY),
        Kind::Chip(false) => (
            mix(c::SURFACE, c::PRIMARY_CONTAINER, t),
            mix(c::OUTLINE_VARIANT, c::PRIMARY, t * 0.6),
            c::ON_SURFACE_VARIANT,
        ),
    };
    let draw = if response.is_pointer_button_down_on() {
        rect.shrink(1.0)
    } else {
        rect
    };
    let radius = CornerRadius::same(if matches!(kind, Kind::Chip(_)) { 16 } else { 9 });
    ui.painter().rect_filled(draw, radius, fill);
    ui.painter().rect_stroke(
        draw,
        radius,
        Stroke::new(
            if response.has_focus() {
                2.0_f32
            } else {
                1.0_f32
            },
            border,
        ),
        egui::StrokeKind::Inside,
    );

    let left = draw.center().x - (text_w + icon_w) / 2.0;
    if let Some(icon) = icon {
        let c = Pos2::new(left + 6.0, draw.center().y);
        let stroke = Stroke::new(1.6_f32, fg);
        match icon {
            Icon::Close => {
                for (x, y) in [(4.0, 4.0), (4.0, -4.0)] {
                    ui.painter()
                        .line_segment([c - Vec2::new(x, y), c + Vec2::new(x, y)], stroke);
                }
            }
            Icon::Refresh => {
                // the arrow turns while hovered
                let spin = t * PI;
                let end = spin + 5.0;
                let points = arc_points(c, 5.0, spin, end);
                ui.painter().add(Shape::line(points, stroke));
                let tip = c + Vec2::angled(end) * 5.0;
                let back = Vec2::angled(end - PI / 2.0) * 3.5;
                let side = Vec2::angled(end) * 2.5;
                ui.painter().line_segment([tip, tip + back + side], stroke);
                ui.painter().line_segment([tip, tip + back - side], stroke);
            }
        }
    }
    ui.painter().text(
        Pos2::new(left + icon_w, draw.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn mini_stat(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    egui::Frame::new()
        .fill(c::PRIMARY_CONTAINER)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(label)
                    .font(crate::theme::body(10.5))
                    .strong()
                    .color(c::ON_SURFACE_VARIANT),
            );
            ui.label(
                RichText::new(value)
                    .font(crate::theme::body(16.0))
                    .family(crate::theme::heading_family())
                    .color(color),
            );
        });
}

fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    pill(ui, text, fg, bg);
}

fn cell(ui: &mut Ui, width: f32, height: f32, align: Align, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        Layout::top_down(align).with_main_align(Align::Center),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        text.to_owned()
    }
}

// ───────────────────────── Formatting & dates ─────────────────────────
fn trim_num(value: f64) -> String {
    let s = format!("{value:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn compact(paise: i64) -> String {
    let rupees = paise as f64 / 100.0;
    if rupees >= 1e7 {
        format!("₹{}Cr", trim_num(rupees / 1e7))
    } else if rupees >= 1e5 {
        format!("₹{}L", trim_num(rupees / 1e5))
    } else if rupees >= 1e3 {
        format!("₹{}K", trim_num(rupees / 1e3))
    } else {
        format!("₹{}", trim_num(rupees))
    }
}

fn format_qty(value: f64) -> String {
    format!("{value:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn expiry_text(days: i64) -> String {
    match days {
        d if d < 0 => format!("expired {}d ago", -d),
        0 => "expires today".to_owned(),
        d => format!("in {d} days"),
    }
}

fn expiry_tone(days: i64) -> (Color32, Color32) {
    if days < 0 {
        (c::ERROR, c::ERROR_CONTAINER)
    } else if days <= 30 {
        (c::WARNING, c::WARNING_CONTAINER)
    } else if days <= EXPIRY_WINDOW_DAYS {
        (c::YELLOW, c::YELLOW_CONTAINER)
    } else {
        (c::SUCCESS_TEXT, c::SUCCESS_CONTAINER)
    }
}

fn today_days() -> i64 {
    let (year, month, day) = crate::date::local_date();
    crate::date::days_from_civil(year.into(), month.into(), day.into())
}

fn parse_date(date: &str) -> Option<i64> {
    let (year, month, day) = crate::date::parse_iso(date)?;
    Some(crate::date::days_from_civil(
        year.into(),
        month.into(),
        day.into(),
    ))
}

pub(crate) fn invalidate_after_return(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        let id = egui::Id::unique(STATE_ID);
        if let Some(mut s) = d.get_temp::<State>(id) {
            s.loaded = false;
            d.insert_temp(id, s);
        }
    });
}
#[cfg(test)]
pub(super) fn guide_tab(ctx: &egui::Context, adjust: bool) {
    let mut state = State::default();
    state.tab = if adjust {
        Tab::Adjustments
    } else {
        Tab::Movements
    };
    ctx.data_mut(|d| d.insert_temp(Id::unique(STATE_ID), state));
}
pub(super) fn help_topic(ctx: &egui::Context) -> &'static str {
    match ctx
        .data(|d| d.get_temp::<State>(Id::unique(STATE_ID)))
        .map(|s| s.tab)
    {
        Some(Tab::Movements) => "movements",
        Some(Tab::Adjustments) => "adjustments",
        _ => "stock",
    }
}
