use crate::app::AsterApp;
use crate::utils::currency::format_inr;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Label, Layout, Margin, Pos2, Rect,
    Response, RichText, ScrollArea, Sense, Shape, Stroke, Vec2,
};
use rusqlite::{Connection, Row, params};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

// ───────────────────────────── palette ─────────────────────────────

const INK: Color32 = crate::theme::color::ON_SURFACE;
const MUTED: Color32 = crate::theme::color::ON_SURFACE_VARIANT;
const PURPLE: Color32 = crate::theme::color::PRIMARY;
const PURPLE_TINT: Color32 = crate::theme::color::PRIMARY_CONTAINER;
const BORDER: Color32 = crate::theme::color::OUTLINE_VARIANT;
const GREEN: Color32 = crate::theme::color::ON_SUCCESS_CONTAINER;
const RED: Color32 = crate::theme::color::ERROR;
const RED_TINT: Color32 = crate::theme::color::ERROR_CONTAINER;
const RED_BORDER: Color32 = crate::theme::color::ERROR_CONTAINER;
const AMBER: Color32 = crate::theme::color::WARNING;
const BLUE: Color32 = Color32::from_rgb(52, 98, 170);
const WHITE: Color32 = Color32::WHITE;

// Financial-year month order (April → March).
const FY_MONTHS: [(&str, u32); 12] = [
    ("April", 4),
    ("May", 5),
    ("June", 6),
    ("July", 7),
    ("August", 8),
    ("September", 9),
    ("October", 10),
    ("November", 11),
    ("December", 12),
    ("January", 1),
    ("February", 2),
    ("March", 3),
];

// ───────────────────────────── types ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ReportKind {
    #[default]
    Sales,
    Purchases,
    Stock,
    Receivables,
    Payments,
    Gst,
}

impl ReportKind {
    const ALL: [Self; 6] = [
        Self::Sales,
        Self::Purchases,
        Self::Stock,
        Self::Receivables,
        Self::Payments,
        Self::Gst,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Sales => "Sales",
            Self::Purchases => "Purchases",
            Self::Stock => "Stock",
            Self::Receivables => "Receivables",
            Self::Payments => "Payments",
            Self::Gst => "GST summary",
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Self::Gst => "Output tax by HSN code",
            other => other.title(),
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Sales => "sales",
            Self::Purchases => "purchases",
            Self::Stock => "stock",
            Self::Receivables => "receivables",
            Self::Payments => "payments",
            Self::Gst => "gst_summary",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Sales => "Posted sales invoices within the selected period",
            Self::Purchases => "Posted purchase documents within the selected period",
            Self::Stock => "Current batch-wise stock, expiry and inventory valuation",
            Self::Receivables => "Outstanding balances with ageing, by invoice date",
            Self::Payments => "Customer receipts recorded within the selected period",
            Self::Gst => "Output tax by HSN, input tax credit and net GST position",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColKind {
    Text,
    Money,  // paise, summed in footer
    Rate,   // paise, not summed
    Qty,    // milli-units, summed in footer
    Count,  // integer, summed in footer
    Number, // any other number, not summed
}

impl ColKind {
    fn right_aligned(self) -> bool {
        self != Self::Text
    }

    fn summable(self) -> bool {
        matches!(self, Self::Money | Self::Qty | Self::Count)
    }

    fn min_width(self) -> f32 {
        match self {
            Self::Text => 70.0,
            Self::Money | Self::Rate => 100.0,
            Self::Qty => 85.0,
            Self::Count | Self::Number => 70.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Normal,
    Good,
    Warn,
    Bad,
    Muted,
}

impl Tone {
    fn color(self) -> Color32 {
        match self {
            Self::Normal => INK,
            Self::Good => GREEN,
            Self::Warn => AMBER,
            Self::Bad => RED,
            Self::Muted => MUTED,
        }
    }
}

#[derive(Clone)]
struct Column {
    title: &'static str,
    kind: ColKind,
}

#[derive(Clone)]
struct Cell {
    text: String,
    num: Option<f64>,
    tone: Tone,
}

impl Cell {
    fn text(value: impl Into<String>) -> Self {
        let text: String = value.into();
        let text = if text.trim().is_empty() {
            "—".to_owned()
        } else {
            text
        };
        Self {
            text,
            num: None,
            tone: Tone::Normal,
        }
    }

    fn money(paise: i64) -> Self {
        Self {
            text: money(paise),
            num: Some(paise as f64),
            tone: Tone::Normal,
        }
    }

    fn qty(milli: i64) -> Self {
        Self {
            text: format!("{:.3}", milli as f64 / 1000.0),
            num: Some(milli as f64),
            tone: Tone::Normal,
        }
    }

    fn count(value: i64) -> Self {
        Self {
            text: value.to_string(),
            num: Some(value as f64),
            tone: Tone::Normal,
        }
    }

    fn number(text: String, value: f64) -> Self {
        Self {
            text,
            num: Some(value),
            tone: Tone::Normal,
        }
    }

    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

#[derive(Clone)]
struct ReportRow {
    cells: Vec<Cell>,
}

#[derive(Clone)]
struct Metric {
    label: String,
    value: String,
    note: String,
    accent: Color32,
}

fn metric(
    label: &str,
    value: impl Into<String>,
    note: impl Into<String>,
    accent: Color32,
) -> Metric {
    Metric {
        label: label.to_owned(),
        value: value.into(),
        note: note.into(),
        accent,
    }
}

#[derive(Clone)]
struct Breakdown {
    title: String,
    items: Vec<(String, i64)>,
    total: i64,
}

#[derive(Clone)]
struct ReportError {
    summary: String,
    detail: String,
}

impl ReportError {
    fn user(summary: &str) -> Self {
        Self {
            summary: summary.to_owned(),
            detail: String::new(),
        }
    }

    fn technical(kind: ReportKind, detail: String) -> Self {
        Self {
            summary: format!(
                "The {} report could not be generated. Please try again. If the problem continues, \
                 share the technical details below with support.",
                kind.title().to_lowercase()
            ),
            detail,
        }
    }
}

#[derive(Clone, Default)]
struct ReportState {
    year: i32,
    kind: ReportKind,
    from_date: String,
    to_date: String,
    search: String,
    columns: Vec<Column>,
    rows: Vec<ReportRow>,
    metrics: Vec<Metric>,
    breakdown: Option<Breakdown>,
    footnote: String,
    error: Option<ReportError>,
    notice: String,
    notice_is_error: bool,
    loaded: bool,
    sort_col: Option<usize>,
    sort_desc: bool,
    page: usize,
    page_size: usize,
    from_text: String,
    to_text: String,
    picker: Option<PickerTarget>,
    picker_anchor: Option<egui::Rect>,
    picker_year: i32,
    picker_month: u32,
    // animation clocks
    generation: u64,
    shown_generation: u64,
    opened_at: f64,
    data_at: f64,
    last_pass: u64,
}

impl ReportState {
    fn for_year(year: i32) -> Self {
        let (from_date, to_date) = fy_range(year);
        Self {
            year,
            from_text: display_date(&from_date),
            to_text: display_date(&to_date),
            from_date,
            to_date,
            page_size: 50,
            ..Default::default()
        }
    }
}

// ───────────────────────────── entry point ─────────────────────────────

pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    crate::theme::page_fade_in(ui, "reports", |ui| {
        let id = Id::new("aster_reports_workspace_v2");
        let mut state = ui
            .ctx()
            .data_mut(|data| data.get_temp::<ReportState>(id).unwrap_or_default());

        if state.year != app.selected_year {
            let kind = state.kind;
            state = ReportState::for_year(app.selected_year);
            state.kind = kind;
        }

        if !state.loaded && state.error.is_none() {
            load_report(app, &mut state);
        }

        // Two animation clocks: one for opening the screen, one for fresh data.
        let now = ui.input(|i| i.time);
        let pass = ui.ctx().cumulative_pass_nr();
        if state.last_pass == 0 || pass > state.last_pass + 1 {
            state.opened_at = now;
            state.data_at = now;
        }
        state.last_pass = pass;
        if state.generation != state.shown_generation {
            state.shown_generation = state.generation;
            state.data_at = now;
        }

        // No ScrollArea here: the app already scrolls this screen.
        ui.scope(|ui| {
            ui.set_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
            let opened = state.opened_at;

            reveal(ui, opened, 0, |ui| draw_header(ui, app, &mut state));
            ui.add_space(SECTION_GAP);
            reveal(ui, opened, 1, |ui| {
                draw_report_selector(ui, app, &mut state)
            });
            ui.add_space(14.0);
            reveal(ui, opened, 2, |ui| draw_filters(ui, app, &mut state));
            ui.add_space(SECTION_GAP);

            let data = state.data_at;
            if state.error.is_some() {
                reveal(ui, data, 0, |ui| draw_error(ui, app, &mut state));
            } else {
                reveal(ui, data, 1, |ui| draw_metrics(ui, &state));
                reveal(ui, data, 2, |ui| draw_breakdown(ui, &state));
                ui.add_space(SECTION_GAP);
                reveal(ui, data, 3, |ui| draw_table(ui, &mut state));
            }

            ui.add_space(32.0);
        });

        ui.ctx().data_mut(|data| data.insert_temp(id, state));
    });
}

// ───────────────────────────── ui helpers ─────────────────────────────

const SECTION_GAP: f32 = 18.0;
const FAINT: Color32 = Color32::from_rgb(138, 132, 150);
const SURFACE: Color32 = Color32::from_rgb(249, 248, 252);
const SERIES: [Color32; 6] = [
    PURPLE,
    BLUE,
    GREEN,
    AMBER,
    Color32::from_rgb(172, 70, 128),
    Color32::from_rgb(32, 132, 140),
];

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Eased 0..1 since `start`, repainting until finished.
fn progress(ui: &egui::Ui, start: f64, duration: f64) -> f32 {
    let t = ((ui.input(|i| i.time) - start) / duration).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    ease(t)
}

fn reveal(ui: &mut egui::Ui, start: f64, order: usize, add: impl FnOnce(&mut egui::Ui)) {
    let t = progress(ui, start + order as f64 * 0.06, 0.3);
    ui.scope(|ui| {
        ui.set_opacity(t);
        ui.add_space((1.0 - t) * 12.0);
        add(ui);
    });
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn card(ui: &egui::Ui, margin: f32) -> egui::Frame {
    egui::Frame::group(ui.style())
        .fill(WHITE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(14))
        .shadow(egui::epaint::Shadow {
            offset: [0, 2],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(10),
        })
        .inner_margin(margin)
}

/// One line of text, truncated with an ellipsis.
fn paint_line(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    color: Color32,
    max_width: f32,
) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: FontId::proportional(size),
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(12.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
}

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    None,
    Refresh,
    Download,
    Close,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Secondary,
    Chip(bool),
}

fn paint_icon(painter: &egui::Painter, icon: Icon, c: Pos2, color: Color32, hover: f32) {
    let stroke = Stroke::new(1.6_f32, color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([c + Vec2::new(a.0, a.1), c + Vec2::new(b.0, b.1)], stroke);
    };
    match icon {
        Icon::None => {}
        Icon::Close => {
            line((-4.0, -4.0), (4.0, 4.0));
            line((-4.0, 4.0), (4.0, -4.0));
        }
        Icon::Left => {
            line((2.0, -4.0), (-2.0, 0.0));
            line((-2.0, 0.0), (2.0, 4.0));
        }
        Icon::Right => {
            line((-2.0, -4.0), (2.0, 0.0));
            line((2.0, 0.0), (-2.0, 4.0));
        }
        Icon::Download => {
            let y = hover * 1.5;
            line((0.0, -6.0 + y), (0.0, 2.0 + y));
            line((-3.5, -1.5 + y), (0.0, 2.0 + y));
            line((3.5, -1.5 + y), (0.0, 2.0 + y));
            line((-5.5, 6.0), (5.5, 6.0));
        }
        Icon::Refresh => {
            let spin = hover * std::f32::consts::PI;
            let points = arc_points(c, 5.0, spin, spin + 5.0);
            painter.add(Shape::line(points, stroke));
            let end = spin + 5.0;
            let tip = c + Vec2::angled(end) * 5.0;
            let back = Vec2::angled(end - std::f32::consts::FRAC_PI_2) * 3.5;
            let side = Vec2::angled(end) * 2.5;
            painter.line_segment([tip, tip + back + side], stroke);
            painter.line_segment([tip, tip + back - side], stroke);
        }
    }
}

fn action(ui: &mut egui::Ui, label: &str, icon: Icon, look: Look, enabled: bool) -> Response {
    let height = if matches!(look, Look::Chip(_)) {
        30.0
    } else {
        36.0
    };
    let font = FontId::proportional(13.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), INK)
        .size()
        .x;
    let icon_w = match (icon == Icon::None, label.is_empty()) {
        (true, _) => 0.0,
        (false, true) => 12.0,
        (false, false) => 20.0,
    };
    let width = (text_w + icon_w + 28.0).max(height);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let t = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        0.14,
    );
    let dark = Color32::from_rgb(70, 47, 112);
    let (fill, border, mut fg) = match look {
        Look::Primary => (mix(PURPLE, dark, t), mix(PURPLE, dark, t), WHITE),
        Look::Chip(true) => (PURPLE, PURPLE, WHITE),
        _ => (
            mix(WHITE, PURPLE_TINT, t),
            mix(BORDER, PURPLE, t * 0.6),
            INK,
        ),
    };
    if !enabled {
        fg = mix(fg, WHITE, 0.55);
    }
    let draw = if enabled && response.is_pointer_button_down_on() {
        rect.shrink(1.0)
    } else {
        rect
    };
    let radius = CornerRadius::same(if matches!(look, Look::Chip(_)) { 15 } else { 9 });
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
    paint_icon(
        ui.painter(),
        icon,
        Pos2::new(left + 6.0, draw.center().y),
        fg,
        t,
    );
    ui.painter().text(
        Pos2::new(left + icon_w, draw.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

// Also used by the date picker.
fn chip(ui: &mut egui::Ui, text: &str) -> bool {
    action(ui, text, Icon::None, Look::Chip(false), true).clicked()
}

fn arc_points(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = (((a1 - a0).abs() * radius) / 3.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|k| center + Vec2::angled(a0 + (a1 - a0) * k as f32 / steps as f32) * radius)
        .collect()
}

// ───────────────────────────── sections ─────────────────────────────

fn draw_header(ui: &mut egui::Ui, app: &AsterApp, state: &mut ReportState) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("BUSINESS INTELLIGENCE")
                    .size(11.0)
                    .family(crate::theme::label_family())
                    .color(PURPLE),
            );
            ui.label(
                RichText::new("Reports")
                    .size(26.0)
                    .family(crate::theme::display_family())
                    .color(INK),
            );
            ui.label(
                RichText::new(format!(
                    "Financial year {}–{}  ·  {}",
                    app.selected_year,
                    app.selected_year + 1,
                    state.kind.description()
                ))
                .size(12.5)
                .color(FAINT),
            );
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if action(ui, "Export CSV", Icon::Download, Look::Primary, true).clicked() {
                match export_csv(state) {
                    Ok(path) => {
                        state.notice = format!("Exported to {path}");
                        state.notice_is_error = false;
                    }
                    Err(error) => {
                        state.notice = error;
                        state.notice_is_error = true;
                    }
                }
            }
            if crate::theme::refresh_button(ui, "reports_refresh", "Refresh").clicked() {
                load_report(app, state);
            }
        });
    });

    if !state.notice.is_empty() {
        ui.add_space(8.0);
        let (color, fill) = if state.notice_is_error {
            (RED, RED_TINT)
        } else {
            (GREEN, Color32::from_rgb(232, 245, 238))
        };
        let mut dismiss = false;
        egui::Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&state.notice).size(12.5).color(color));
                    dismiss = action(ui, "", Icon::Close, Look::Chip(false), true).clicked();
                });
            });
        if dismiss {
            state.notice.clear();
        }
    }
}

fn draw_report_selector(ui: &mut egui::Ui, app: &AsterApp, state: &mut ReportState) {
    const TAB_W: f32 = 124.0;
    const TAB_H: f32 = 36.0;
    const GAP: f32 = 4.0;
    const PAD: f32 = 5.0;

    let count = ReportKind::ALL.len() as f32;
    let avail = ui.available_width();
    // Width the tabs need on one row, capped so the strip wraps on narrow windows.
    let tabs_w = (count * TAB_W + (count - 1.0) * GAP).min((avail - PAD * 2.0).max(TAB_W));
    let side = ((avail - (tabs_w + PAD * 2.0)) / 2.0).max(0.0);

    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(side);
        egui::Frame::new()
            .fill(PURPLE_TINT)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(PAD as i8))
            .show(ui, |ui| {
                ui.set_width(tabs_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                    for kind in ReportKind::ALL {
                        let selected = state.kind == kind;
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(TAB_W, TAB_H), Sense::click());
                        let on = ui.ctx().animate_bool_with_time(
                            Id::new(("rep_tab_on", kind.slug())),
                            selected,
                            0.2,
                        );
                        let hover =
                            ui.ctx()
                                .animate_bool_with_time(response.id, response.hovered(), 0.14);
                        let fill = mix(mix(PURPLE_TINT, WHITE, hover * 0.6), WHITE, on);
                        ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
                        if on > 0.0 {
                            let bar = Rect::from_center_size(
                                Pos2::new(rect.center().x, rect.bottom() - 4.0),
                                Vec2::new(36.0 * on, 3.0),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(2), PURPLE);
                        }
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            kind.title(),
                            crate::theme::label_font(13.0),
                            if selected { PURPLE } else { MUTED },
                        );
                        let response = response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(kind.description());
                        if response.clicked() && !selected {
                            chosen = Some(kind);
                        }
                    }
                });
            });
    });

    if let Some(kind) = chosen {
        state.kind = kind;
        state.search.clear();
        state.sort_col = None;
        state.sort_desc = false;
        load_report(app, state);
    }
}

fn draw_filters(ui: &mut egui::Ui, app: &AsterApp, state: &mut ReportState) {
    let fy = state.year;
    let mut preset: Option<(String, String)> = None;

    card(ui, 18.0).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let current = (state.from_date.clone(), state.to_date.clone());

        ui.label(
            RichText::new("Period")
                .size(16.0)
                .family(crate::theme::heading_family())
                .color(INK),
        );
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            let full = fy_range(fy);
            let look = Look::Chip(current == full);
            if action(ui, "Full year", Icon::None, look, true).clicked() {
                preset = Some(full);
            }
            for (index, label) in ["Q1", "Q2", "Q3", "Q4"].iter().enumerate() {
                let range = quarter_range(fy, index);
                let look = Look::Chip(current == range);
                if action(ui, label, Icon::None, look, true).clicked() {
                    preset = Some(range);
                }
            }
            let month_name = FY_MONTHS
                .iter()
                .find(|(_, m)| month_range(fy, *m) == current)
                .map_or("Month", |(name, _)| *name);
            egui::ComboBox::from_id_salt("aster_reports_month")
                .selected_text(month_name)
                .width(120.0)
                .show_ui(ui, |ui| {
                    for (name, month) in FY_MONTHS {
                        if ui.selectable_label(month_name == name, name).clicked() {
                            preset = Some(month_range(fy, month));
                        }
                    }
                });

            ui.add_space(18.0);
            ui.label(RichText::new("From").size(12.0).color(FAINT));
            let from_btn = date_button(
                ui,
                &state.from_text,
                state.picker == Some(PickerTarget::From),
            );
            if from_btn.clicked() {
                open_picker(state, PickerTarget::From, from_btn.rect);
            }
            ui.label(RichText::new("To").size(12.0).color(FAINT));
            let to_btn = date_button(ui, &state.to_text, state.picker == Some(PickerTarget::To));
            if to_btn.clicked() {
                open_picker(state, PickerTarget::To, to_btn.rect);
            }
            // keep the calendar attached to its button while scrolling
            match state.picker {
                Some(PickerTarget::From) => state.picker_anchor = Some(from_btn.rect),
                Some(PickerTarget::To) => state.picker_anchor = Some(to_btn.rect),
                None => {}
            }
        });

        let note = match state.kind {
            ReportKind::Stock => {
                Some("Stock is a live snapshot; the period does not change quantities.")
            }
            ReportKind::Receivables => {
                Some("Age is counted in days from the invoice date to today.")
            }
            _ => None,
        };
        if let Some(note) = note {
            ui.add_space(6.0);
            ui.label(RichText::new(note).size(11.5).color(FAINT));
        }
    });

    let picked = draw_date_picker(ui.ctx(), state);

    if let Some((from, to)) = preset {
        state.from_text = display_date(&from);
        state.to_text = display_date(&to);
        state.from_date = from;
        state.to_date = to;
        state.picker = None;
        load_report(app, state);
    } else if let Some((target, iso)) = picked {
        match target {
            PickerTarget::From => {
                state.from_date = iso.clone();
                if state.to_date < iso {
                    state.to_date = iso;
                }
            }
            PickerTarget::To => {
                state.to_date = iso.clone();
                if state.from_date > iso {
                    state.from_date = iso;
                }
            }
        }
        state.from_text = display_date(&state.from_date);
        state.to_text = display_date(&state.to_date);
        state.picker = None;
        load_report(app, state);
    }
}

fn draw_error(ui: &mut egui::Ui, app: &AsterApp, state: &mut ReportState) {
    let mut retry = false;

    card(ui, 20.0)
        .fill(RED_TINT)
        .stroke(Stroke::new(1.0_f32, RED_BORDER))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new("Unable to load this report")
                    .size(17.0)
                    .color(RED),
            );
            ui.add_space(6.0);

            if let Some(error) = &state.error {
                ui.label(RichText::new(&error.summary).size(13.0).color(INK));
                if !error.detail.is_empty() {
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(
                        RichText::new("Technical details").size(11.5).color(MUTED),
                    )
                    .id_salt("aster_reports_error_details")
                    .show(ui, |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(&error.detail)
                                    .monospace()
                                    .size(11.0)
                                    .color(MUTED),
                            )
                            .selectable(true),
                        );
                    });
                }
            }

            ui.add_space(12.0);
            retry = action(ui, "Try again", Icon::Refresh, Look::Primary, true).clicked();
        });

    if retry {
        load_report(app, state);
    }
}

fn draw_metrics(ui: &mut egui::Ui, state: &ReportState) {
    if state.metrics.is_empty() {
        return;
    }
    let per_row = if ui.available_width() >= 900.0 {
        state.metrics.len()
    } else {
        2
    };

    for chunk in state.metrics.chunks(per_row) {
        ui.columns(per_row, |columns| {
            for (metric, column) in chunk.iter().zip(columns.iter_mut()) {
                let rect = card(column, 18.0)
                    .show(column, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(86.0);
                        ui.label(RichText::new(&metric.label).size(12.0).color(MUTED));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&metric.value)
                                .size(26.0)
                                .family(crate::theme::display_family())
                                .color(INK),
                        );
                        ui.add_space(2.0);
                        ui.label(RichText::new(&metric.note).size(11.0).color(FAINT));
                    })
                    .response
                    .rect;

                // accent stripe that grows on hover
                let t = column.ctx().animate_bool_with_time(
                    Id::new(("rep_metric", &metric.label)),
                    column.rect_contains_pointer(rect),
                    0.18,
                );
                let height = 28.0 + (rect.height() - 56.0).max(0.0) * t;
                column.painter().rect_filled(
                    Rect::from_center_size(
                        Pos2::new(rect.left() + 2.5, rect.center().y),
                        Vec2::new(4.0, height),
                    ),
                    CornerRadius::same(2),
                    metric.accent,
                );
            }
        });
        ui.add_space(4.0);
    }
}

fn draw_breakdown(ui: &mut egui::Ui, state: &ReportState) {
    let Some(breakdown) = &state.breakdown else {
        return;
    };
    if breakdown.items.is_empty() {
        return;
    }

    ui.add_space(SECTION_GAP - 4.0);
    card(ui, 22.0).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(&breakdown.title).size(18.0).color(INK));
        ui.label(
            RichText::new("Hover to see each share")
                .size(11.5)
                .color(FAINT),
        );
        ui.add_space(16.0);

        if breakdown.total <= 0 {
            ui.label(
                RichText::new("Nothing to chart for this period.")
                    .size(13.0)
                    .color(MUTED),
            );
            return;
        }

        let grow = progress(ui, state.data_at + 0.15, 0.8);
        if state.kind == ReportKind::Receivables {
            column_chart(ui, breakdown, grow);
        } else {
            donut_chart(ui, breakdown, grow);
        }
    });
}

/// Ageing buckets are ordered, so they read best as columns.
fn column_chart(ui: &mut egui::Ui, data: &Breakdown, grow: f32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 250.0), Sense::hover());
    let max = data.items.iter().map(|i| i.1).max().unwrap_or(1).max(1) as f32;
    let slot = rect.width() / data.items.len() as f32;
    let base = rect.bottom() - 42.0;
    let plot_h = base - rect.top() - 24.0;
    let painter = ui.painter();
    painter.hline(rect.x_range(), base, Stroke::new(1.0_f32, BORDER));

    for (i, (name, value)) in data.items.iter().enumerate() {
        let color = match name.as_str() {
            "0–30 days" => GREEN,
            "31–60 days" => AMBER,
            "61–90 days" => Color32::from_rgb(204, 92, 36),
            "90+ days" => RED,
            _ => FAINT,
        };
        let cx = rect.left() + slot * (i as f32 + 0.5);
        let hot = response
            .hover_pos()
            .is_some_and(|p| (p.x - cx).abs() < slot / 2.0);
        let t = ui
            .ctx()
            .animate_bool_with_time(Id::new(("rep_col", i)), hot, 0.14);
        let width = (slot * 0.42).min(84.0) + 8.0 * t;
        let height = (plot_h * (*value).max(0) as f32 / max * grow).max(2.0);
        let bar = Rect::from_min_max(
            Pos2::new(cx - width / 2.0, base - height),
            Pos2::new(cx + width / 2.0, base),
        );
        painter.rect_filled(
            bar,
            CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            },
            mix(mix(color, WHITE, 0.15), color, t),
        );
        paint_line(
            painter,
            Pos2::new(cx, bar.top() - 6.0),
            Align2::CENTER_BOTTOM,
            &money(*value),
            13.0,
            INK,
            slot,
        );
        paint_line(
            painter,
            Pos2::new(cx, base + 8.0),
            Align2::CENTER_TOP,
            name,
            12.0,
            MUTED,
            slot,
        );
        paint_line(
            painter,
            Pos2::new(cx, base + 25.0),
            Align2::CENTER_TOP,
            &format!("{:.1}%", percent(*value, data.total)),
            11.0,
            FAINT,
            slot,
        );
    }
}

/// Parts of a whole: donut on the left, ranked legend on the right.
fn donut_chart(ui: &mut egui::Ui, data: &Breakdown, grow: f32) {
    let mut slices: Vec<(String, i64, Color32)> = data
        .items
        .iter()
        .enumerate()
        .map(|(i, (name, value))| (name.clone(), *value, SERIES[i % SERIES.len()]))
        .collect();
    let rest = data.total - data.items.iter().map(|i| i.1).sum::<i64>();
    if rest > 0 {
        slices.push((
            "All others".to_owned(),
            rest,
            Color32::from_rgb(196, 191, 208),
        ));
    }

    // legend hover from the previous frame, so both sides highlight together
    let legend_id = Id::new("rep_legend_hover");
    let legend_hover: Option<usize> = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<usize>>(legend_id))
        .flatten();
    let mut next_legend = None;

    let narrow = ui.available_width() < 640.0;
    let mut body = |ui: &mut egui::Ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(230.0), Sense::hover());
        let center = rect.center();
        let radius = 92.0;
        let total: f32 = slices
            .iter()
            .map(|s| s.1.max(0) as f32)
            .sum::<f32>()
            .max(1.0);
        let top = -std::f32::consts::FRAC_PI_2;
        let tau = std::f32::consts::TAU;

        let mut hovered = legend_hover;
        if let Some(p) = response.hover_pos() {
            let d = p - center;
            if (d.length() - radius).abs() < 24.0 {
                let angle = (d.y.atan2(d.x) - top).rem_euclid(tau);
                let mut end = 0.0;
                hovered = slices.iter().position(|s| {
                    end += s.1.max(0) as f32 / total * tau;
                    angle < end
                });
            }
        }

        ui.painter()
            .circle_stroke(center, radius, Stroke::new(28.0_f32, SURFACE));
        let mut start = top;
        for (i, slice) in slices.iter().enumerate() {
            let sweep = slice.1.max(0) as f32 / total * tau * grow;
            if sweep > 0.001 {
                let t = ui.ctx().animate_bool_with_time(
                    Id::new(("rep_slice", i)),
                    hovered == Some(i),
                    0.15,
                );
                let gap = 0.025_f32.min(sweep * 0.3);
                let points =
                    arc_points(center, radius, start + gap / 2.0, start + sweep - gap / 2.0);
                ui.painter()
                    .add(Shape::line(points, Stroke::new(28.0 + 9.0 * t, slice.2)));
            }
            start += sweep;
        }

        let focus = hovered.and_then(|i| slices.get(i));
        let (value, caption) = match focus {
            Some(s) => (
                money(s.1),
                format!("{:.1}% · {}", percent(s.1, data.total), s.0),
            ),
            None => (money(data.total), "Total".to_owned()),
        };
        let size = if value.chars().count() > 12 {
            17.0
        } else {
            22.0
        };
        paint_line(
            ui.painter(),
            center - Vec2::new(0.0, 9.0),
            Align2::CENTER_CENTER,
            &value,
            size,
            INK,
            148.0,
        );
        paint_line(
            ui.painter(),
            center + Vec2::new(0.0, 15.0),
            Align2::CENTER_CENTER,
            &caption,
            11.5,
            FAINT,
            140.0,
        );

        ui.add_space(24.0);

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, (name, value, color)) in slices.iter().enumerate() {
                let (row, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
                if resp.hovered() {
                    next_legend = Some(i);
                }
                let painter = ui.painter();
                if hovered == Some(i) {
                    painter.rect_filled(row, CornerRadius::same(8), SURFACE);
                }
                painter.circle_filled(Pos2::new(row.left() + 14.0, row.center().y), 6.0, *color);
                paint_line(
                    painter,
                    Pos2::new(row.left() + 30.0, row.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    13.5,
                    INK,
                    row.width() - 230.0,
                );
                paint_line(
                    painter,
                    Pos2::new(row.right() - 70.0, row.center().y),
                    Align2::RIGHT_CENTER,
                    &money(*value),
                    13.5,
                    INK,
                    140.0,
                );
                paint_line(
                    painter,
                    Pos2::new(row.right() - 10.0, row.center().y),
                    Align2::RIGHT_CENTER,
                    &format!("{:.1}%", percent(*value, data.total)),
                    11.5,
                    FAINT,
                    56.0,
                );
            }
        });
    };

    if narrow {
        ui.vertical(|ui| body(ui));
    } else {
        ui.horizontal(|ui| body(ui));
    }

    ui.ctx().data_mut(|d| d.insert_temp(legend_id, next_legend));
}

// ───────────────────────────── table ─────────────────────────────

fn draw_table(ui: &mut egui::Ui, state: &mut ReportState) {
    let mut click_col: Option<usize> = None;
    let mut page_req: Option<usize> = None;
    let mut size_req: Option<usize> = None;

    card(ui, 18.0).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(state.kind.heading())
                    .size(16.0)
                    .family(crate::theme::heading_family())
                    .color(INK),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !state.search.is_empty()
                    && action(ui, "", Icon::Close, Look::Secondary, true)
                        .on_hover_text("Clear search")
                        .clicked()
                {
                    state.search.clear();
                    state.page = 0;
                }
                let search = ui.add(
                    egui::TextEdit::singleline(&mut state.search)
                        .desired_width(240.0)
                        .margin(Margin::symmetric(12, 9))
                        .hint_text("Search this report"),
                );
                if search.changed() {
                    state.page = 0;
                }
            });
        });

        let rows = visible_rows(state);
        let total_rows = rows.len();
        let page_size = state.page_size.max(1);
        let pages = total_rows.div_ceil(page_size).max(1);
        let page = state.page.min(pages - 1);
        let start = page * page_size;
        let end = (start + page_size).min(total_rows);

        let count = if state.search.trim().is_empty() {
            format!("{total_rows} records")
        } else {
            format!("{total_rows} of {} records", state.rows.len())
        };
        ui.label(RichText::new(count).size(11.5).color(FAINT));
        ui.add_space(12.0);

        if state.columns.is_empty() {
            ui.label(RichText::new("No report columns are available.").color(MUTED));
            return;
        }

        // totals over every filtered row
        let totals: Vec<String> = state
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                if index == 0 {
                    return "TOTAL".to_owned();
                }
                if !column.kind.summable() {
                    return String::new();
                }
                let sum: f64 = rows
                    .iter()
                    .map(|row| row.cells[index].num.unwrap_or(0.0))
                    .sum();
                match column.kind {
                    ColKind::Money => money(sum as i64),
                    ColKind::Qty => format!("{:.3}", sum / 1000.0),
                    _ => (sum as i64).to_string(),
                }
            })
            .collect();

        // column widths fit the content, then share any spare room
        let measure = |text: &str, size: f32| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), FontId::proportional(size), INK)
                .size()
                .x
        };
        let mut widths: Vec<f32> = state
            .columns
            .iter()
            .enumerate()
            .map(|(i, column)| {
                let mut w = column
                    .kind
                    .min_width()
                    .max(measure(&column.title.to_uppercase(), 11.0) + 14.0)
                    .max(measure(&totals[i], 13.5));
                for row in &rows[start..end] {
                    if let Some(cell) = row.cells.get(i) {
                        w = w.max(measure(&cell.text, 13.0) + 18.0);
                    }
                }
                (w + 24.0).min(360.0)
            })
            .collect();
        let used: f32 = widths.iter().sum();
        let spare = (ui.available_width() - used).max(0.0) / widths.len() as f32;
        widths.iter_mut().for_each(|w| *w += spare);
        let table_w: f32 = widths.iter().sum();

        ScrollArea::horizontal()
            .id_salt("aster_reports_horizontal")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let cell_rects = |row: Rect| {
                    let mut x = row.left();
                    widths
                        .iter()
                        .map(|w| {
                            let r = Rect::from_min_size(
                                Pos2::new(x, row.top()),
                                Vec2::new(*w, row.height()),
                            );
                            x += w;
                            r.shrink2(Vec2::new(12.0, 0.0))
                        })
                        .collect::<Vec<_>>()
                };
                let anchor = |r: Rect, right: bool| {
                    if right {
                        (r.right_center(), Align2::RIGHT_CENTER)
                    } else {
                        (r.left_center(), Align2::LEFT_CENTER)
                    }
                };

                // header (click to sort)
                let (header, _) = ui.allocate_exact_size(Vec2::new(table_w, 40.0), Sense::hover());
                ui.painter()
                    .rect_filled(header, CornerRadius::same(8), PURPLE_TINT);
                for (index, rect) in cell_rects(header).into_iter().enumerate() {
                    let column = &state.columns[index];
                    let active = state.sort_col == Some(index);
                    let response = ui
                        .interact(rect, Id::new(("rep_head", index)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Click to sort");
                    if response.clicked() {
                        click_col = Some(index);
                    }
                    let color = if active || response.hovered() {
                        PURPLE
                    } else {
                        MUTED
                    };
                    let right = column.kind.right_aligned();
                    let inner = if right {
                        Rect::from_min_max(rect.min, rect.max - Vec2::new(14.0, 0.0))
                    } else {
                        rect
                    };
                    let (pos, align) = anchor(inner, right);
                    let title = column.title.to_uppercase();
                    paint_line(ui.painter(), pos, align, &title, 11.0, color, inner.width());
                    if active {
                        let x = if right {
                            rect.right() - 4.0
                        } else {
                            (rect.left() + measure_width(ui, &title) + 10.0).min(rect.right())
                        };
                        let c = Pos2::new(x, rect.center().y);
                        let dir = if state.sort_desc { 1.0 } else { -1.0 };
                        ui.painter().add(Shape::convex_polygon(
                            vec![
                                c + Vec2::new(-4.0, -2.5 * dir),
                                c + Vec2::new(4.0, -2.5 * dir),
                                c + Vec2::new(0.0, 3.0 * dir),
                            ],
                            PURPLE,
                            Stroke::NONE,
                        ));
                    }
                }

                // current page
                for (n, row) in rows[start..end].iter().enumerate() {
                    let (line, _) =
                        ui.allocate_exact_size(Vec2::new(table_w, 42.0), Sense::hover());
                    if !ui.is_rect_visible(line) {
                        continue;
                    }
                    if ui.rect_contains_pointer(line) {
                        ui.painter()
                            .rect_filled(line, CornerRadius::same(6), PURPLE_TINT);
                    } else if n % 2 == 1 {
                        ui.painter()
                            .rect_filled(line, CornerRadius::same(6), SURFACE);
                    }
                    for (index, (cell, rect)) in row.cells.iter().zip(cell_rects(line)).enumerate()
                    {
                        let column = &state.columns[index];
                        let (pos, align) = anchor(rect, column.kind.right_aligned());
                        let color = cell.tone.color();
                        if matches!(column.title, "Status" | "Ageing") {
                            let pill = Rect::from_min_size(
                                Pos2::new(rect.left(), rect.center().y - 11.0),
                                Vec2::new(measure_width(ui, &cell.text) + 20.0, 22.0),
                            );
                            ui.painter().rect_filled(
                                pill,
                                CornerRadius::same(11),
                                mix(WHITE, color, 0.13),
                            );
                            ui.painter().text(
                                pill.center(),
                                Align2::CENTER_CENTER,
                                &cell.text,
                                FontId::proportional(11.5),
                                color,
                            );
                        } else {
                            let size = if index == 0 { 13.5 } else { 13.0 };
                            paint_line(
                                ui.painter(),
                                pos,
                                align,
                                &cell.text,
                                size,
                                color,
                                rect.width(),
                            );
                        }
                    }
                }

                if total_rows > 0 {
                    ui.add_space(4.0);
                    let (line, _) =
                        ui.allocate_exact_size(Vec2::new(table_w, 44.0), Sense::hover());
                    ui.painter()
                        .hline(line.x_range(), line.top(), Stroke::new(1.5_f32, PURPLE));
                    for (index, rect) in cell_rects(line).into_iter().enumerate() {
                        let (pos, align) = anchor(rect, state.columns[index].kind.right_aligned());
                        paint_line(
                            ui.painter(),
                            pos,
                            align,
                            &totals[index],
                            13.5,
                            PURPLE,
                            rect.width(),
                        );
                    }
                }
            });

        if total_rows == 0 {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                let headline = if state.search.trim().is_empty() {
                    "No records for this period".to_owned()
                } else {
                    format!("No records match “{}”", state.search.trim())
                };
                ui.label(RichText::new(headline).size(15.0).color(INK));
                ui.label(
                    RichText::new(
                        "Try a different date range, a period preset or clear the search.",
                    )
                    .size(12.0)
                    .color(FAINT),
                );
            });
            ui.add_space(24.0);
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("aster_reports_page_size")
                .selected_text(format!("{page_size} / page"))
                .width(100.0)
                .show_ui(ui, |ui| {
                    for size in [25usize, 50, 100, 250] {
                        if ui
                            .selectable_label(page_size == size, format!("{size} rows"))
                            .clicked()
                        {
                            size_req = Some(size);
                        }
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "Next", Icon::Right, Look::Secondary, page + 1 < pages).clicked() {
                    page_req = Some(page + 1);
                }
                ui.label(
                    RichText::new(format!("Page {} of {}", page + 1, pages))
                        .size(12.0)
                        .color(MUTED),
                );
                if action(ui, "Prev", Icon::Left, Look::Secondary, page > 0).clicked() {
                    page_req = Some(page - 1);
                }
            });
        });
    });

    if !state.footnote.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(&state.footnote).size(11.0).color(FAINT));
    }

    if let Some(column) = click_col {
        if state.sort_col == Some(column) {
            if state.sort_desc {
                state.sort_col = None;
                state.sort_desc = false;
            } else {
                state.sort_desc = true;
            }
        } else {
            state.sort_col = Some(column);
            state.sort_desc = false;
        }
        state.page = 0;
    }
    if let Some(page) = page_req {
        state.page = page;
    }
    if let Some(size) = size_req {
        state.page_size = size;
        state.page = 0;
    }
}

fn measure_width(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), INK)
        .size()
        .x
}

// ───────────────────────────── row filtering / sorting ─────────────────────────────

fn visible_rows(state: &ReportState) -> Vec<&ReportRow> {
    let search = state.search.trim().to_lowercase();

    let mut rows: Vec<&ReportRow> = state
        .rows
        .iter()
        .filter(|row| {
            search.is_empty()
                || row
                    .cells
                    .iter()
                    .any(|cell| cell.text.to_lowercase().contains(&search))
        })
        .collect();

    if let Some(column) = state.sort_col {
        rows.sort_by(|a, b| {
            let (Some(x), Some(y)) = (a.cells.get(column), b.cells.get(column)) else {
                return Ordering::Equal;
            };
            let order = match (x.num, y.num) {
                (Some(p), Some(q)) => p.partial_cmp(&q).unwrap_or(Ordering::Equal),
                _ => x.text.to_lowercase().cmp(&y.text.to_lowercase()),
            };
            if state.sort_desc {
                order.reverse()
            } else {
                order
            }
        });
    }

    rows
}

// ───────────────────────────── CSV export ─────────────────────────────

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn csv_line(values: impl Iterator<Item = String>) -> String {
    let mut line = values
        .map(|value| csv_escape(&value))
        .collect::<Vec<_>>()
        .join(",");
    line.push_str("\r\n");
    line
}

fn csv_value(cell: &Cell, kind: ColKind) -> String {
    match (kind, cell.num) {
        (ColKind::Money | ColKind::Rate, Some(n)) => format!("{:.2}", n / 100.0),
        (ColKind::Qty, Some(n)) => format!("{:.3}", n / 1000.0),
        _ => cell.text.clone(),
    }
}

fn export_csv(state: &ReportState) -> Result<String, String> {
    if state.columns.is_empty() {
        return Err("Export failed: there is nothing to export.".into());
    }
    let rows = visible_rows(state);
    if rows.is_empty() {
        return Err("Export failed: there are no rows to export.".into());
    }

    // BOM so Excel opens the file as UTF-8.
    let mut out = String::from("\u{feff}");
    out.push_str(&csv_line(state.columns.iter().map(|c| c.title.to_owned())));
    for row in rows {
        out.push_str(&csv_line(
            row.cells
                .iter()
                .zip(&state.columns)
                .map(|(cell, column)| csv_value(cell, column.kind)),
        ));
    }

    let dir = std::path::Path::new("exports");
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Export failed: could not create the exports folder ({e})."))?;
    let path = dir.join(format!(
        "{}_{}_to_{}.csv",
        state.kind.slug(),
        state.from_date,
        state.to_date
    ));
    std::fs::write(&path, out)
        .map_err(|e| format!("Export failed: could not write the file ({e})."))?;

    Ok(path.display().to_string())
}

// ───────────────────────────── loading ─────────────────────────────

fn load_report(app: &AsterApp, state: &mut ReportState) {
    state.generation += 1;
    state.error = None;
    state.notice.clear();
    state.rows.clear();
    state.columns.clear();
    state.metrics.clear();
    state.breakdown = None;
    state.footnote.clear();
    state.loaded = false;
    state.page = 0;
    state.from_date = state.from_date.trim().to_owned();
    state.to_date = state.to_date.trim().to_owned();

    if !valid_date_range(&state.from_date, &state.to_date) {
        state.error = Some(ReportError::user(
            "Enter valid dates in DD-MM-YYYY format. The From date must not be after the To date.",
        ));
        return;
    }

    let Some(db) = app.db.as_ref() else {
        state.error = Some(ReportError::user("The database is not available."));
        return;
    };

    let connection = match db.year_connection(app.selected_year) {
        Ok(connection) => connection,
        Err(error) => {
            state.error = Some(ReportError::technical(state.kind, error));
            return;
        }
    };

    let result = match state.kind {
        ReportKind::Sales => load_sales(&connection, state),
        ReportKind::Purchases => load_purchases(&connection, state),
        ReportKind::Stock => load_stock(&connection, state),
        ReportKind::Receivables => load_receivables(&connection, state),
        ReportKind::Payments => load_payments(&connection, state),
        ReportKind::Gst => load_gst(&connection, state),
    };

    match result {
        Ok(()) => {
            state.loaded = true;
            if state.sort_col.is_some_and(|c| c >= state.columns.len()) {
                state.sort_col = None;
            }
        }
        Err(detail) => {
            state.rows.clear();
            state.columns.clear();
            state.metrics.clear();
            state.breakdown = None;
            state.error = Some(ReportError::technical(state.kind, detail));
        }
    }
}

fn cols(list: &[(&'static str, ColKind)]) -> Vec<Column> {
    list.iter()
        .map(|&(title, kind)| Column { title, kind })
        .collect()
}

fn text_at(row: &Row<'_>, index: usize) -> rusqlite::Result<String> {
    Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
}

fn int_at(row: &Row<'_>, index: usize) -> rusqlite::Result<i64> {
    Ok(row.get::<_, Option<i64>>(index)?.unwrap_or(0))
}

fn query_rows<P, F>(
    connection: &Connection,
    what: &str,
    sql: &str,
    args: P,
    mut map: F,
) -> Result<Vec<ReportRow>, String>
where
    P: rusqlite::Params,
    F: FnMut(&Row<'_>) -> rusqlite::Result<Vec<Cell>>,
{
    let mut statement = connection
        .prepare(sql)
        .map_err(|e| format!("{what}: could not prepare query: {e}\n\nSQL:\n{sql}"))?;

    let rows = statement
        .query_map(args, |row| map(row).map(|cells| ReportRow { cells }))
        .map_err(|e| format!("{what}: query failed: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{what}: could not read rows: {e}"))
}

fn sum_col(rows: &[ReportRow], index: usize) -> i64 {
    rows.iter()
        .map(|row| row.cells.get(index).and_then(|c| c.num).unwrap_or(0.0))
        .sum::<f64>() as i64
}

fn group_sum(rows: &[ReportRow], key: usize, value: usize) -> Vec<(String, i64)> {
    let mut map: HashMap<String, i64> = HashMap::new();
    for row in rows {
        let amount = row.cells[value].num.unwrap_or(0.0) as i64;
        *map.entry(row.cells[key].text.clone()).or_insert(0) += amount;
    }
    let mut items: Vec<(String, i64)> = map.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
}

fn distinct(rows: &[ReportRow], index: usize) -> usize {
    rows.iter()
        .map(|row| row.cells[index].text.as_str())
        .collect::<HashSet<_>>()
        .len()
}

fn percent(part: i64, whole: i64) -> f64 {
    if whole > 0 {
        part as f64 * 100.0 / whole as f64
    } else {
        0.0
    }
}

fn average(total: i64, count: usize) -> i64 {
    if count > 0 { total / count as i64 } else { 0 }
}

fn set_breakdown(
    state: &mut ReportState,
    title: &str,
    mut items: Vec<(String, i64)>,
    total: i64,
    limit: usize,
) {
    items.truncate(limit);
    state.breakdown = Some(Breakdown {
        title: title.to_owned(),
        items,
        total,
    });
}

fn load_sales(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Money, Text};
    let (from, to) = (state.from_date.clone(), state.to_date.clone());

    state.columns = cols(&[
        ("Invoice no.", Text),
        ("Date", Text),
        ("Customer", Text),
        ("Taxable", Money),
        ("CGST", Money),
        ("SGST", Money),
        ("IGST", Money),
        ("Total", Money),
        ("Received", Money),
        ("Due", Money),
        ("Status", Text),
    ]);

    state.rows = query_rows(
        connection,
        "Sales report",
        "SELECT invoice_no, invoice_date, customer_name_snap,
                taxable_paise, cgst_paise, sgst_paise, igst_paise,
                total_paise, received_paise
         FROM sales_invoices
         WHERE status = 'posted'
           AND invoice_date BETWEEN ?1 AND ?2
         ORDER BY invoice_date DESC, id DESC",
        params![from, to],
        |r| {
            let total = int_at(r, 7)?;
            let received = int_at(r, 8)?;
            let due = (total - received).max(0);
            let (label, tone) = if due == 0 {
                ("Paid", Tone::Good)
            } else if received > 0 {
                ("Partial", Tone::Warn)
            } else {
                ("Unpaid", Tone::Bad)
            };
            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::text(text_at(r, 1)?),
                Cell::text(text_at(r, 2)?),
                Cell::money(int_at(r, 3)?),
                Cell::money(int_at(r, 4)?),
                Cell::money(int_at(r, 5)?),
                Cell::money(int_at(r, 6)?),
                Cell::money(total),
                Cell::money(received),
                Cell::money(due).tone(if due > 0 { Tone::Bad } else { Tone::Muted }),
                Cell::text(label).tone(tone),
            ])
        },
    )?;

    let count = state.rows.len();
    let taxable = sum_col(&state.rows, 3);
    let total = sum_col(&state.rows, 7);
    let received = sum_col(&state.rows, 8);
    let due = sum_col(&state.rows, 9);

    state.metrics = vec![
        metric(
            "Invoices",
            count.to_string(),
            format!("Average {}", money(average(total, count))),
            PURPLE,
        ),
        metric(
            "Sales total",
            money(total),
            format!("Taxable {}", money(taxable)),
            BLUE,
        ),
        metric(
            "Amount received",
            money(received),
            format!("{:.1}% collected", percent(received, total)),
            GREEN,
        ),
        metric(
            "Outstanding",
            money(due),
            if due > 0 {
                "Unpaid balance on these invoices"
            } else {
                "Everything is settled"
            },
            if due > 0 { RED } else { GREEN },
        ),
    ];

    let top = group_sum(&state.rows, 2, 7);
    set_breakdown(state, "Top customers by sales", top, total, 6);
    Ok(())
}

fn load_purchases(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Money, Text};
    let (from, to) = (state.from_date.clone(), state.to_date.clone());

    state.columns = cols(&[
        ("Purchase no.", Text),
        ("Date", Text),
        ("Supplier", Text),
        ("Taxable", Money),
        ("CGST", Money),
        ("SGST", Money),
        ("IGST", Money),
        ("Total tax", Money),
        ("Total", Money),
    ]);

    state.rows = query_rows(
        connection,
        "Purchase report",
        "SELECT purchase_no, invoice_date, supplier_name_snap,
                taxable_paise, cgst_paise, sgst_paise, igst_paise, total_paise
         FROM purchase_documents
         WHERE status = 'posted'
           AND invoice_date BETWEEN ?1 AND ?2
         ORDER BY invoice_date DESC, id DESC",
        params![from, to],
        |r| {
            let (cgst, sgst, igst) = (int_at(r, 4)?, int_at(r, 5)?, int_at(r, 6)?);
            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::text(text_at(r, 1)?),
                Cell::text(text_at(r, 2)?),
                Cell::money(int_at(r, 3)?),
                Cell::money(cgst),
                Cell::money(sgst),
                Cell::money(igst),
                Cell::money(cgst + sgst + igst),
                Cell::money(int_at(r, 7)?),
            ])
        },
    )?;

    let count = state.rows.len();
    let taxable = sum_col(&state.rows, 3);
    let tax = sum_col(&state.rows, 7);
    let total = sum_col(&state.rows, 8);

    state.metrics = vec![
        metric(
            "Purchase documents",
            count.to_string(),
            format!("Average {}", money(average(total, count))),
            PURPLE,
        ),
        metric("Purchase total", money(total), "Including tax", BLUE),
        metric("Taxable value", money(taxable), "Before tax", GREEN),
        metric("Input tax", money(tax), "Available as credit", AMBER),
    ];

    let top = group_sum(&state.rows, 2, 8);
    set_breakdown(state, "Top suppliers by purchase value", top, total, 6);
    Ok(())
}

fn load_stock(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Count as _Count, Money, Number, Qty, Rate, Text};
    let _ = _Count;

    state.columns = cols(&[
        ("Product", Text),
        ("Batch", Text),
        ("Expiry", Text),
        ("Days left", Number),
        ("Qty", Qty),
        ("Purchase rate", Rate),
        ("Stock value", Money),
        ("Status", Text),
    ]);

    state.rows = query_rows(
        connection,
        "Stock report",
        "SELECT p.name, b.batch_no, b.expiry_date,
                b.qty_on_hand_milli, b.purchase_rate_paise,
                CASE WHEN b.expiry_date IS NULL OR b.expiry_date = '' THEN NULL
                     ELSE CAST(julianday(b.expiry_date) - julianday('now') AS INTEGER)
                END AS days_left
         FROM batches b
         JOIN products p ON p.id = b.product_id
         WHERE b.active = 1 AND b.qty_on_hand_milli > 0
         ORDER BY p.name, b.expiry_date, b.batch_no",
        [],
        |r| {
            let qty = int_at(r, 3)?;
            let rate = int_at(r, 4)?;
            let value = ((qty as i128 * rate as i128) / 1000) as i64;
            let days: Option<i64> = r.get::<_, Option<i64>>(5)?;

            let (status, tone) = match days {
                Some(d) if d < 0 => ("Expired", Tone::Bad),
                Some(d) if d <= 90 => ("Expiring soon", Tone::Warn),
                Some(_) => ("In date", Tone::Good),
                None => ("No expiry", Tone::Muted),
            };
            let days_cell = match days {
                Some(d) => Cell::number(d.to_string(), d as f64).tone(if d < 0 {
                    Tone::Bad
                } else if d <= 90 {
                    Tone::Warn
                } else {
                    Tone::Normal
                }),
                None => Cell::text("—"),
            };

            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::text(text_at(r, 1)?),
                Cell::text(text_at(r, 2)?),
                days_cell,
                Cell::qty(qty),
                Cell::money(rate),
                Cell::money(value),
                Cell::text(status).tone(tone),
            ])
        },
    )?;

    let batches = state.rows.len();
    let products = distinct(&state.rows, 0);
    let quantity = sum_col(&state.rows, 4);
    let value = sum_col(&state.rows, 6);
    let expired = state
        .rows
        .iter()
        .filter(|r| r.cells[7].text == "Expired")
        .count();
    let expiring = state
        .rows
        .iter()
        .filter(|r| r.cells[7].text == "Expiring soon")
        .count();

    state.metrics = vec![
        metric(
            "Active batches",
            batches.to_string(),
            format!("{products} products"),
            PURPLE,
        ),
        metric(
            "Quantity on hand",
            format!("{:.3}", quantity as f64 / 1000.0),
            "Across all batches",
            BLUE,
        ),
        metric("Stock valuation", money(value), "At purchase rate", GREEN),
        metric(
            "Needs attention",
            (expired + expiring).to_string(),
            format!("{expired} expired · {expiring} within 90 days"),
            if expired > 0 {
                RED
            } else if expiring > 0 {
                AMBER
            } else {
                GREEN
            },
        ),
    ];

    let top = group_sum(&state.rows, 0, 6);
    set_breakdown(state, "Highest-value products in stock", top, value, 6);
    Ok(())
}

fn age_bucket(age: Option<i64>) -> (&'static str, Tone) {
    match age {
        Some(d) if d <= 30 => ("0–30 days", Tone::Good),
        Some(d) if d <= 60 => ("31–60 days", Tone::Warn),
        Some(d) if d <= 90 => ("61–90 days", Tone::Warn),
        Some(_) => ("90+ days", Tone::Bad),
        None => ("Unknown", Tone::Muted),
    }
}

fn load_receivables(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Money, Number, Text};
    let (from, to) = (state.from_date.clone(), state.to_date.clone());

    state.columns = cols(&[
        ("Invoice no.", Text),
        ("Date", Text),
        ("Customer", Text),
        ("Age (days)", Number),
        ("Invoice total", Money),
        ("Received", Money),
        ("Outstanding", Money),
        ("Ageing", Text),
    ]);

    state.rows = query_rows(
        connection,
        "Receivables report",
        "SELECT invoice_no, invoice_date, customer_name_snap,
                total_paise, received_paise,
                CAST(julianday('now') - julianday(invoice_date) AS INTEGER) AS age_days
         FROM sales_invoices
         WHERE status = 'posted'
           AND invoice_date BETWEEN ?1 AND ?2
           AND total_paise > received_paise
         ORDER BY invoice_date, id",
        params![from, to],
        |r| {
            let total = int_at(r, 3)?;
            let received = int_at(r, 4)?;
            let age: Option<i64> = r.get::<_, Option<i64>>(5)?;
            let (bucket, tone) = age_bucket(age);
            let age_cell = match age {
                Some(d) => Cell::number(d.to_string(), d as f64).tone(tone),
                None => Cell::text("—"),
            };
            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::text(text_at(r, 1)?),
                Cell::text(text_at(r, 2)?),
                age_cell,
                Cell::money(total),
                Cell::money(received),
                Cell::money((total - received).max(0)).tone(Tone::Bad),
                Cell::text(bucket).tone(tone),
            ])
        },
    )?;

    let count = state.rows.len();
    let customers = distinct(&state.rows, 2);
    let outstanding = sum_col(&state.rows, 6);

    let mut overdue = 0_i64;
    let mut overdue_count = 0_usize;
    let mut oldest: Option<(i64, String)> = None;
    for row in &state.rows {
        if let Some(age) = row.cells[3].num {
            let age = age as i64;
            if age > 30 {
                overdue += row.cells[6].num.unwrap_or(0.0) as i64;
                overdue_count += 1;
            }
            if oldest.as_ref().is_none_or(|(a, _)| age > *a) {
                oldest = Some((age, row.cells[0].text.clone()));
            }
        }
    }

    state.metrics = vec![
        metric(
            "Invoices due",
            count.to_string(),
            format!("{customers} customers"),
            PURPLE,
        ),
        metric("Outstanding", money(outstanding), "Total receivable", RED),
        metric(
            "Older than 30 days",
            money(overdue),
            format!("{overdue_count} invoices"),
            if overdue > 0 { AMBER } else { GREEN },
        ),
        match oldest {
            Some((age, invoice)) => metric("Oldest invoice", format!("{age} days"), invoice, BLUE),
            None => metric("Oldest invoice", "—", "Nothing outstanding", GREEN),
        },
    ];

    let buckets = [
        "0–30 days",
        "31–60 days",
        "61–90 days",
        "90+ days",
        "Unknown",
    ];
    let sums: HashMap<String, i64> = group_sum(&state.rows, 7, 6).into_iter().collect();
    let items: Vec<(String, i64)> = buckets
        .iter()
        .filter_map(|b| sums.get(*b).map(|v| ((*b).to_owned(), *v)))
        .collect();
    set_breakdown(state, "Outstanding by ageing bucket", items, outstanding, 5);
    Ok(())
}

fn load_payments(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Money, Text};
    let (from, to) = (state.from_date.clone(), state.to_date.clone());

    state.columns = cols(&[
        ("Payment date", Text),
        ("Invoice no.", Text),
        ("Customer", Text),
        ("Mode", Text),
        ("Reference", Text),
        ("Amount", Money),
    ]);

    state.rows = query_rows(
        connection,
        "Payment report",
        "SELECT p.payment_date, i.invoice_no, i.customer_name_snap,
                p.payment_mode, p.reference_no, p.amount_paise
         FROM sales_payments p
         JOIN sales_invoices i ON i.id = p.invoice_id
         WHERE i.status = 'posted'
           AND p.payment_date BETWEEN ?1 AND ?2
         ORDER BY p.payment_date DESC, p.id DESC",
        params![from, to],
        |r| {
            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::text(text_at(r, 1)?),
                Cell::text(text_at(r, 2)?),
                Cell::text(text_at(r, 3)?),
                Cell::text(text_at(r, 4)?),
                Cell::money(int_at(r, 5)?),
            ])
        },
    )?;

    let count = state.rows.len();
    let total = sum_col(&state.rows, 5);
    let customers = distinct(&state.rows, 2);
    let modes = group_sum(&state.rows, 3, 5);

    let top_mode = modes.first().cloned();
    state.metrics = vec![
        metric(
            "Receipts",
            count.to_string(),
            format!("Average {}", money(average(total, count))),
            PURPLE,
        ),
        metric("Collected", money(total), "In the selected period", GREEN),
        match top_mode {
            Some((name, value)) => metric(
                "Top payment mode",
                name,
                format!("{:.1}% of collections", percent(value, total)),
                BLUE,
            ),
            None => metric("Top payment mode", "—", "No receipts", BLUE),
        },
        metric(
            "Paying customers",
            customers.to_string(),
            "Distinct customers",
            AMBER,
        ),
    ];

    set_breakdown(state, "Collections by payment mode", modes, total, 6);
    Ok(())
}

fn load_gst(connection: &Connection, state: &mut ReportState) -> Result<(), String> {
    use ColKind::{Money, Number, Text};
    let (from, to) = (state.from_date.clone(), state.to_date.clone());

    state.columns = cols(&[
        ("HSN", Text),
        ("Invoices", Number),
        ("Taxable value", Money),
        ("CGST", Money),
        ("SGST", Money),
        ("IGST", Money),
        ("Total tax", Money),
        ("Effective rate", Number),
    ]);

    // Every column is table-qualified: both sales_invoices and sales_invoice_items
    // carry taxable/cgst/sgst/igst columns, so unqualified names are ambiguous.
    state.rows = query_rows(
        connection,
        "GST report",
        "SELECT COALESCE(NULLIF(TRIM(si.hsn_snap), ''), 'Unspecified') AS hsn,
                COUNT(DISTINCT si.invoice_id),
                COALESCE(SUM(si.taxable_paise), 0),
                COALESCE(SUM(si.cgst_paise), 0),
                COALESCE(SUM(si.sgst_paise), 0),
                COALESCE(SUM(si.igst_paise), 0)
         FROM sales_invoice_items si
         JOIN sales_invoices s ON s.id = si.invoice_id
         WHERE s.status = 'posted'
           AND s.invoice_date BETWEEN ?1 AND ?2
         GROUP BY 1
         ORDER BY 1",
        params![from, to],
        |r| {
            let taxable = int_at(r, 2)?;
            let (cgst, sgst, igst) = (int_at(r, 3)?, int_at(r, 4)?, int_at(r, 5)?);
            let tax = cgst + sgst + igst;
            let rate = percent(tax, taxable);
            Ok(vec![
                Cell::text(text_at(r, 0)?),
                Cell::count(int_at(r, 1)?),
                Cell::money(taxable),
                Cell::money(cgst),
                Cell::money(sgst),
                Cell::money(igst),
                Cell::money(tax),
                Cell::number(format!("{rate:.2}%"), rate),
            ])
        },
    )?;

    // Input tax credit from posted purchases in the same period.
    let (in_cgst, in_sgst, in_igst): (i64, i64, i64) = connection
        .query_row(
            "SELECT COALESCE(SUM(pd.cgst_paise), 0),
                    COALESCE(SUM(pd.sgst_paise), 0),
                    COALESCE(SUM(pd.igst_paise), 0)
             FROM purchase_documents pd
             WHERE pd.status = 'posted'
               AND pd.invoice_date BETWEEN ?1 AND ?2",
            params![from, to],
            |r| Ok((int_at(r, 0)?, int_at(r, 1)?, int_at(r, 2)?)),
        )
        .map_err(|e| format!("GST report: could not read input tax credit: {e}"))?;

    let taxable = sum_col(&state.rows, 2);
    let cgst = sum_col(&state.rows, 3);
    let sgst = sum_col(&state.rows, 4);
    let igst = sum_col(&state.rows, 5);
    let output_tax = cgst + sgst + igst;
    let input_tax = in_cgst + in_sgst + in_igst;
    let net = output_tax - input_tax;

    state.metrics = vec![
        metric(
            "Taxable sales",
            money(taxable),
            format!("{} HSN codes", state.rows.len()),
            BLUE,
        ),
        metric(
            "Output tax",
            money(output_tax),
            format!(
                "CGST {} · SGST {} · IGST {}",
                money(cgst),
                money(sgst),
                money(igst)
            ),
            PURPLE,
        ),
        metric(
            "Input tax credit",
            money(input_tax),
            format!(
                "CGST {} · SGST {} · IGST {}",
                money(in_cgst),
                money(in_sgst),
                money(in_igst)
            ),
            GREEN,
        ),
        if net >= 0 {
            metric(
                "Net GST payable",
                money(net),
                "Output tax − input credit",
                if net > 0 { AMBER } else { GREEN },
            )
        } else {
            metric("Input credit surplus", money(-net), "Carry forward", GREEN)
        },
    ];

    set_breakdown(
        state,
        "Output tax composition",
        vec![
            ("CGST".to_owned(), cgst),
            ("SGST".to_owned(), sgst),
            ("IGST".to_owned(), igst),
        ],
        output_tax,
        3,
    );

    state.footnote = "Computed from posted sales and purchase documents in the selected period. \
        Net payable is an estimate (output tax minus input tax credit); reconcile with GSTR-1 / GSTR-3B before filing."
        .to_owned();
    Ok(())
}

// ───────────────────────────── money & dates ─────────────────────────────

fn money(paise: i64) -> String {
    format_inr(paise as f64 / 100.0)
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn fy_range(fy: i32) -> (String, String) {
    (format!("{fy}-04-01"), format!("{}-03-31", fy + 1))
}

fn month_range(fy: i32, month: u32) -> (String, String) {
    let year = if month >= 4 { fy } else { fy + 1 };
    let last = days_in_month(year, month);
    (
        format!("{year}-{month:02}-01"),
        format!("{year}-{month:02}-{last:02}"),
    )
}

fn quarter_range(fy: i32, quarter: usize) -> (String, String) {
    let (first, last) = match quarter {
        0 => (4, 6),
        1 => (7, 9),
        2 => (10, 12),
        _ => (1, 3),
    };
    (month_range(fy, first).0, month_range(fy, last).1)
}

fn display_date(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 {
        format!("{}-{}-{}", p[2], p[1], p[0])
    } else {
        iso.to_owned()
    }
}

fn valid_date(value: &str) -> bool {
    let parts: Vec<&str> = value.trim().split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return false;
    };
    (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)
}

fn valid_date_range(from: &str, to: &str) -> bool {
    valid_date(from) && valid_date(to) && from <= to
}

// ───────────────────────────── date picker ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerTarget {
    From,
    To,
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

/// Today's date in IST (UTC+5:30) as YYYY-MM-DD.
fn today_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 19_800;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y}-{m:02}-{d:02}")
}

/// 0 = Monday … 6 = Sunday
fn weekday_monday_first(y: i32, m: u32, d: u32) -> usize {
    (days_from_civil(y, m, d) + 3).rem_euclid(7) as usize
}

fn split_iso(iso: &str) -> Option<(i32, u32, u32)> {
    let mut parts = iso.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    Some((y, m, d))
}

fn date_button(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(format!("{text}   ▼")).size(12.5).color(INK))
            .fill(WHITE)
            .stroke(Stroke::new(1.0_f32, if active { PURPLE } else { BORDER }))
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(124.0, 30.0)),
    )
}

fn open_picker(state: &mut ReportState, target: PickerTarget, anchor: egui::Rect) {
    if state.picker == Some(target) {
        state.picker = None;
        return;
    }
    let iso = match target {
        PickerTarget::From => state.from_date.clone(),
        PickerTarget::To => state.to_date.clone(),
    };
    let (y, m, _) = split_iso(&iso).unwrap_or((state.year, 4, 1));
    state.picker = Some(target);
    state.picker_anchor = Some(anchor);
    state.picker_year = y;
    state.picker_month = m.clamp(1, 12);
}

fn draw_date_picker(
    ctx: &egui::Context,
    state: &mut ReportState,
) -> Option<(PickerTarget, String)> {
    let target = state.picker?;
    let anchor = state.picker_anchor?;
    let selected = match target {
        PickerTarget::From => state.from_date.clone(),
        PickerTarget::To => state.to_date.clone(),
    };
    let today = today_iso();
    let (mut year, mut month) = (state.picker_year, state.picker_month.clamp(1, 12));
    let mut picked: Option<String> = None;
    let mut close = false;

    let area = egui::Area::new(Id::new("aster_reports_date_picker"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor.left_bottom() + egui::vec2(0.0, 6.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(WHITE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width(252.0);

                    ui.horizontal(|ui| {
                        if ui.small_button("«").clicked() {
                            year -= 1;
                        }
                        if ui.small_button("‹").clicked() {
                            if month == 1 {
                                month = 12;
                                year -= 1;
                            } else {
                                month -= 1;
                            }
                        }
                        ui.add_sized(
                            [108.0, 22.0],
                            Label::new(
                                RichText::new(format!(
                                    "{} {}",
                                    MONTH_NAMES[(month - 1) as usize],
                                    year
                                ))
                                .strong()
                                .color(INK),
                            ),
                        );
                        if ui.small_button("›").clicked() {
                            if month == 12 {
                                month = 1;
                                year += 1;
                            } else {
                                month += 1;
                            }
                        }
                        if ui.small_button("»").clicked() {
                            year += 1;
                        }
                    });

                    ui.add_space(6.0);

                    let lead = weekday_monday_first(year, month, 1);
                    let dim = days_in_month(year, month) as usize;
                    let rows = (lead + dim).div_ceil(7);

                    egui::Grid::new("aster_reports_date_grid")
                        .spacing([2.0, 2.0])
                        .show(ui, |ui| {
                            for name in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                                ui.add_sized(
                                    [34.0, 20.0],
                                    Label::new(
                                        RichText::new(name).size(10.5).strong().color(MUTED),
                                    ),
                                );
                            }
                            ui.end_row();

                            for cell in 0..rows * 7 {
                                if cell >= lead && cell - lead < dim {
                                    let day = cell - lead + 1;
                                    let iso = format!("{year}-{month:02}-{day:02}");
                                    let is_selected = iso == selected;
                                    let is_today = iso == today;
                                    let button = egui::Button::new(
                                        RichText::new(day.to_string())
                                            .size(12.0)
                                            .color(if is_selected { WHITE } else { INK }),
                                    )
                                    .fill(if is_selected { PURPLE } else { WHITE })
                                    .stroke(if is_today && !is_selected {
                                        Stroke::new(1.0_f32, PURPLE)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(8));

                                    if ui.add_sized([34.0, 28.0], button).clicked() {
                                        picked = Some(iso);
                                    }
                                } else {
                                    ui.allocate_space(egui::vec2(34.0, 28.0));
                                }
                                if cell % 7 == 6 {
                                    ui.end_row();
                                }
                            }
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if chip(ui, "Today") {
                            picked = Some(today.clone());
                        }
                        if chip(ui, "Close") {
                            close = true;
                        }
                    });
                });
        });

    state.picker_year = year.clamp(2000, 2100);
    state.picker_month = month;

    let rect = area.response.rect;
    let clicked_outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.picker = None;
    }

    picked.map(|iso| (target, iso))
}
