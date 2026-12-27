use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Margin, Modifiers, Rect, RichText,
    Sense, Stroke, StrokeKind, TextFormat, Vec2, epaint::Shadow, text::LayoutJob,
};

use crate::theme::color as c;
use crate::{
    app::AsterApp,
    database::{CustomerRecord, ProductRecord, SalesInvoiceDraft, SalesLineDraft},
};

// ---------------------------------------------------------------------------
// Design tokens
// ---------------------------------------------------------------------------

// Type scale. egui's `strong()` does not make text bold, so the hierarchy
// comes from size and colour.
const T_PAGE: f32 = 26.0;
const T_BODY: f32 = 13.5;
const T_SMALL: f32 = 12.0;
const T_CAPTION: f32 = 10.5;
const T_TOTAL: f32 = 30.0;

const RAIL_WIDTH: f32 = 320.0;
const TWO_COLUMN_MIN: f32 = 960.0;
const TABLE_MIN: f32 = 650.0;
const MAX_SUGGESTIONS: usize = 8;

fn enter_secs(ctx: &egui::Context) -> f64 {
    crate::theme::motion::enter_secs(ctx) as f64
}
fn exit_secs(ctx: &egui::Context) -> f64 {
    crate::theme::motion::exit_secs(ctx) as f64
}

const PAGE_ID: &str = "aster_sales_invoice_state";

// One list for both the buttons and the saved value, so they cannot drift apart.
const PAYMENT_MODES: [&str; 5] = ["Cash", "UPI", "Card", "Bank transfer", "Credit"];

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

/// Empty text counts as zero. Text that is not a finite number is `None`.
fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0.0);
    }
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn valid_percent(text: &str) -> bool {
    parse_number(text).is_some_and(|v| (0.0..=100.0).contains(&v))
}

fn valid_money(text: &str) -> bool {
    parse_number(text).is_some_and(|v| v >= 0.0 && v <= i64::MAX as f64 / 100.0)
}

#[derive(Clone, Default)]
struct InvoiceLine {
    product_id: i64,
    name: String,
    brand: String,
    unit: String,
    hsn: String,
    gst_percent: f64,
    quantity: String,
    rate: String,
    discount_percent: String,
    free_quantity: String,

    // Animation timestamps.
    added_at: f64,
    removing_at: Option<f64>,
}

impl InvoiceLine {
    fn quantity(&self) -> f64 {
        parse_number(&self.quantity).unwrap_or(0.0)
    }

    fn rate(&self) -> f64 {
        parse_number(&self.rate).unwrap_or(0.0)
    }

    fn discount_percent(&self) -> f64 {
        parse_number(&self.discount_percent)
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
    }

    fn free_quantity(&self) -> f64 {
        parse_number(&self.free_quantity).unwrap_or(0.0)
    }

    fn gross(&self) -> f64 {
        (self.quantity() * self.rate()).max(0.0)
    }

    fn discount(&self) -> f64 {
        self.gross() * self.discount_percent() / 100.0
    }

    fn taxable(&self) -> f64 {
        (self.gross() - self.discount()).max(0.0)
    }

    fn tax(&self) -> f64 {
        self.taxable() * self.gst_percent.max(0.0) / 100.0
    }

    fn total(&self) -> f64 {
        self.taxable() + self.tax()
    }

    fn quantity_ok(&self) -> bool {
        let q = self.quantity();
        q > 0.0 && q <= i64::MAX as f64 / 1000.0
    }

    fn free_ok(&self) -> bool {
        parse_number(&self.free_quantity).is_some_and(|v| v >= 0.0 && v <= i64::MAX as f64 / 1000.0)
    }

    /// A rate must be typed in. "0" is allowed, blank is not.
    fn rate_ok(&self) -> bool {
        !self.rate.trim().is_empty() && valid_money(&self.rate)
    }

    fn problem(&self) -> Option<&'static str> {
        if !self.quantity_ok() {
            Some("Quantity must be greater than zero")
        } else if !self.free_ok() {
            Some("Free quantity must be zero or more")
        } else if !self.rate.trim().is_empty() && !valid_money(&self.rate) {
            Some("Enter a valid selling rate")
        } else if !valid_percent(&self.discount_percent) {
            Some("Discount must be between 0 and 100")
        } else {
            None
        }
    }

    fn valid(&self) -> bool {
        self.product_id > 0 && self.rate_ok() && self.problem().is_none()
    }
}

#[derive(Clone, Default)]
struct Picker {
    query: String,
    loaded_for: Option<String>,
    error: String,
    open: bool,
    opened_at: f64,
    highlight: usize,
}

#[derive(Clone, Default)]
struct SalesState {
    year: i32,
    invoice_date: String,
    date_picker: crate::widgets::DatePickerState,

    customer: Picker,
    product: Picker,
    customer_results: Vec<CustomerRecord>,
    product_results: Vec<ProductRecord>,

    selected_customer: Option<CustomerRecord>,
    lines: Vec<InvoiceLine>,

    payment_mode: usize,
    amount_received: String,
    overall_discount: String,
    notes: String,

    removed: Option<(usize, InvoiceLine)>,
    undo_available_until: Option<f64>,
    last_posted: String,

    focus_product: bool,
    focus_rate: Option<i64>,
    focus_quantity: Option<i64>,
    clear_armed_at: Option<f64>,
    dock_height: f32,
}

impl SalesState {
    fn reset(&mut self, date: &str, year: i32) {
        *self = Self {
            year,
            invoice_date: date.to_owned(),
            dock_height: self.dock_height,
            ..Default::default()
        };
    }

    /// Lines that are part of the invoice (excludes rows animating out).
    fn active_lines(&self) -> impl Iterator<Item = &InvoiceLine> {
        self.lines.iter().filter(|l| l.removing_at.is_none())
    }

    fn item_count(&self) -> usize {
        self.active_lines().count()
    }

    fn subtotal(&self) -> f64 {
        self.active_lines().map(InvoiceLine::gross).sum()
    }

    fn line_discount(&self) -> f64 {
        self.active_lines().map(InvoiceLine::discount).sum()
    }

    fn overall_discount_value(&self) -> f64 {
        let percentage = parse_number(&self.overall_discount)
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);

        (self.subtotal() - self.line_discount()).max(0.0) * percentage / 100.0
    }

    fn taxable(&self) -> f64 {
        (self.subtotal() - self.line_discount() - self.overall_discount_value()).max(0.0)
    }

    fn tax(&self) -> f64 {
        let line_tax: f64 = self.active_lines().map(InvoiceLine::tax).sum();
        let before_global_discount = (self.subtotal() - self.line_discount()).max(0.0);

        if before_global_discount <= 0.0 {
            return 0.0;
        }

        line_tax * (self.taxable() / before_global_discount).clamp(0.0, 1.0)
    }

    fn total(&self) -> f64 {
        self.taxable() + self.tax()
    }

    fn received(&self) -> f64 {
        parse_number(&self.amount_received).unwrap_or(0.0).max(0.0)
    }

    fn balance(&self) -> f64 {
        (self.total() - self.received()).max(0.0)
    }

    fn change(&self) -> f64 {
        (self.received() - self.total()).max(0.0)
    }

    /// Everything that still blocks posting, in the order the screen is filled in.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();

        if self.selected_customer.is_none() {
            out.push("Select a customer".to_owned());
        }
        if indian_date_to_iso(&self.invoice_date).is_err() {
            out.push("Fix the invoice date".to_owned());
        }
        if self.item_count() == 0 {
            out.push("Add at least one item".to_owned());
        }
        if let Some(line) = self.active_lines().find(|l| !l.valid()) {
            let what = line.problem().unwrap_or("Enter a selling rate");
            out.push(format!("{what}: {}", line.name));
        }
        if !valid_percent(&self.overall_discount) {
            out.push("Additional discount must be 0 to 100".to_owned());
        }
        if !valid_money(&self.amount_received) {
            out.push("Enter a valid amount received".to_owned());
        }

        out
    }
}

fn add_product(app: &mut AsterApp, state: &mut SalesState, product: &ProductRecord, now: f64) {
    // If this product is still animating out, drop the old row first.
    state
        .lines
        .retain(|l| !(l.product_id == product.id && l.removing_at.is_some()));

    if let Some(line) = state.lines.iter_mut().find(|l| l.product_id == product.id) {
        line.quantity = (line.quantity() + 1.0).to_string();
        line.added_at = now;
        state.focus_quantity = Some(product.id);
        app.notification_center
            .info_toast(format!("Added another unit of {}.", product.name));
        return;
    }

    state.lines.push(InvoiceLine {
        product_id: product.id,
        name: product.name.clone(),
        brand: product.brand_name.clone(),
        unit: product.unit_name.clone(),
        hsn: product.hsn_code.clone(),
        gst_percent: product.gst_percent.max(0.0),
        quantity: "1".to_owned(),
        rate: String::new(),
        discount_percent: "0".to_owned(),
        free_quantity: "0".to_owned(),
        added_at: now,
        removing_at: None,
    });

    state.focus_rate = Some(product.id);
}

// ---------------------------------------------------------------------------
// Data loading and posting
// ---------------------------------------------------------------------------

fn load_customers(app: &AsterApp, state: &mut SalesState) {
    let search = state.customer.query.trim().to_owned();

    if state.customer.loaded_for.as_deref() == Some(search.as_str()) {
        return;
    }

    state.customer.loaded_for = Some(search.clone());
    state.customer.error.clear();
    state.customer.highlight = 0;

    let result = match app.db.as_ref() {
        Some(db) => db.customers(state.year, &search),
        None => Err("Database is unavailable.".to_owned()),
    };

    match result {
        Ok(rows) => state.customer_results = rows.into_iter().filter(|r| r.active).collect(),
        Err(error) => {
            state.customer_results.clear();
            state.customer.error = error;
        }
    }
}

fn load_products(app: &AsterApp, state: &mut SalesState) {
    let search = state.product.query.trim().to_owned();

    if state.product.loaded_for.as_deref() == Some(search.as_str()) {
        return;
    }

    state.product.loaded_for = Some(search.clone());
    state.product.error.clear();
    state.product.highlight = 0;

    let result = match app.db.as_ref() {
        Some(db) => db.products(state.year, &search),
        None => Err("Database is unavailable.".to_owned()),
    };

    match result {
        Ok(rows) => state.product_results = rows.into_iter().filter(|r| r.active).collect(),
        Err(error) => {
            state.product_results.clear();
            state.product.error = error;
        }
    }
}

fn post_invoice(app: &AsterApp, state: &SalesState) -> Result<(i64, String), String> {
    let (Some(db), Some(customer)) = (app.db.as_ref(), state.selected_customer.as_ref()) else {
        return Err("Database is not available or the customer selection is missing.".to_owned());
    };

    if let Some(problem) = state.problems().into_iter().next() {
        return Err(problem);
    }

    let to_paise = |text: &str| (parse_number(text).unwrap_or(0.0) * 100.0).round() as i64;

    let lines = state
        .active_lines()
        .map(|line| SalesLineDraft {
            product_id: line.product_id,
            quantity_milli: (line.quantity() * 1000.0).round() as i64,
            free_quantity_milli: (line.free_quantity() * 1000.0).round() as i64,
            rate_paise: to_paise(&line.rate),
            discount_basis_points: (line.discount_percent() * 100.0).round() as i64,
        })
        .collect();

    let draft = SalesInvoiceDraft {
        customer_id: customer.id,
        invoice_date: indian_date_to_iso(&state.invoice_date)?,
        overall_discount_basis_points: (parse_number(&state.overall_discount).unwrap_or(0.0)
            * 100.0)
            .round() as i64,
        amount_received_paise: to_paise(&state.amount_received),
        payment_mode: PAYMENT_MODES
            .get(state.payment_mode)
            .copied()
            .unwrap_or("Cash")
            .to_owned(),
        notes: state.notes.clone(),
        lines,
    };

    db.post_sales_invoice(state.year, &draft)
}

// ---------------------------------------------------------------------------
// Formatting and dates
// ---------------------------------------------------------------------------

// AsterApp stores the working session date as DD/MM/YYYY, while invoice
// records require ISO YYYY-MM-DD. Convert at the UI boundary.

fn working_date_indian(date_text: &str) -> String {
    if let Some(date) = crate::date::parse_dmy(date_text) {
        return crate::date::format_dmy(date);
    }

    let (day, month, year) = crate::date::local_date();
    crate::date::format_dmy((day, month, year))
}

fn indian_date_to_iso(date_text: &str) -> Result<String, String> {
    let text = date_text.trim();

    if text.len() != 10
        || text.as_bytes()[2] != b'/'
        || text.as_bytes()[5] != b'/'
        || !text.as_bytes()[..2].iter().all(u8::is_ascii_digit)
        || !text.as_bytes()[3..5].iter().all(u8::is_ascii_digit)
        || !text.as_bytes()[6..].iter().all(u8::is_ascii_digit)
    {
        return Err("Enter the date in DD/MM/YYYY format.".to_string());
    }

    let date =
        crate::date::parse_dmy(text).ok_or_else(|| "Enter a valid calendar date.".to_string())?;
    Ok(crate::date::format_iso(date))
}

// ---------------------------------------------------------------------------
// Animation and drawing helpers
// ---------------------------------------------------------------------------

/// Eased 0..1 progress since `start`; keeps repainting until it finishes.
fn progress(ctx: &egui::Context, start: f64, duration: f64) -> f32 {
    if crate::theme::motion::reduced_motion(ctx) {
        return 1.0;
    }
    let t = ((ctx.input(|i| i.time) - start) / duration).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    crate::theme::lerp_color(a, b, t)
}

/// Single line of text, cut off with an ellipsis if wider than `max_width`.
fn paint_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: Align2,
    text: &str,
    size: f32,
    color: Color32,
    max_width: f32,
) {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: FontId::proportional(size),
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;

    let galley = painter.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
}

#[derive(Clone, Copy, PartialEq)]
enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Chip(bool),
}

/// Button with animated hover, pressed and keyboard-focus states.
/// A `size.x` of zero sizes the button to its label.
fn button(
    ui: &mut egui::Ui,
    label: &str,
    kind: ButtonKind,
    size: Vec2,
    enabled: bool,
) -> egui::Response {
    let font = FontId::proportional(if kind == ButtonKind::Primary {
        14.5
    } else {
        12.5
    });
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), c::ON_SURFACE)
        .size()
        .x;
    let width = if size.x > 0.0 {
        size.x
    } else {
        text_width + 26.0
    };

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, size.y), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));

    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        crate::theme::anim(ui.ctx()),
    );

    let (mut fill, text, stroke) = match kind {
        ButtonKind::Primary if enabled => {
            (mix(c::PRIMARY, c::PRIMARY_DEEP, hover), c::ON_PRIMARY, None)
        }
        ButtonKind::Primary => (c::SURFACE_HIGHEST, c::OUTLINE, None),
        ButtonKind::Secondary => (
            mix(c::SURFACE, c::PRIMARY_CONTAINER, hover),
            c::ON_SURFACE,
            Some(mix(c::OUTLINE, c::PRIMARY_SOFT, hover)),
        ),
        ButtonKind::Ghost => (
            mix(c::SURFACE, c::PRIMARY_CONTAINER, hover),
            c::PRIMARY,
            None,
        ),
        ButtonKind::Danger => (
            mix(c::SURFACE, c::ERROR_CONTAINER, hover),
            mix(c::OUTLINE, c::ERROR, hover),
            None,
        ),
        ButtonKind::Chip(true) => (c::PRIMARY_CONTAINER, c::PRIMARY_DEEP, Some(c::PRIMARY)),
        ButtonKind::Chip(false) => (
            mix(c::SURFACE, c::SURFACE_LOW, hover),
            c::ON_SURFACE_VARIANT,
            Some(mix(c::OUTLINE_VARIANT, c::PRIMARY_SOFT, hover)),
        ),
    };

    if response.is_pointer_button_down_on() && enabled {
        fill = mix(fill, c::ON_SURFACE, 0.08);
    }

    let draw = if response.is_pointer_button_down_on() && enabled {
        rect.shrink(1.0)
    } else {
        rect
    };
    let radius = CornerRadius::same(9);
    ui.painter().rect_filled(draw, radius, fill);

    if let Some(color) = stroke {
        ui.painter().rect_stroke(
            draw,
            radius,
            Stroke::new(1.0_f32, color),
            StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            draw.expand(2.0),
            CornerRadius::same(11),
            Stroke::new(1.5_f32, c::PRIMARY_SOFT),
            StrokeKind::Outside,
        );
    }

    ui.painter()
        .text(draw.center(), Align2::CENTER_CENTER, label, font, text);

    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// White card (no per-card animation: the page-level fade-in handles the entrance).
fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    crate::widgets::card_frame_with_margin(Margin::same(
        crate::theme::density(ui.ctx()).card_padding() as i8,
    ))
    .shadow(Shadow {
        offset: [0, 2],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(10),
    })
    .show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        content(ui);
    });

    ui.add_space(crate::theme::density(ui.ctx()).gap());
}

fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(crate::theme::body(16.0))
            .family(crate::theme::heading_family())
            .color(c::ON_SURFACE),
    );

    if !subtitle.is_empty() {
        ui.add_space(2.0);
        ui.label(
            RichText::new(subtitle)
                .font(crate::theme::body(T_SMALL))
                .color(c::OUTLINE),
        );
    }

    ui.add_space(14.0);
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(crate::theme::body(11.0))
            .family(crate::theme::label_family())
            .color(c::OUTLINE),
    );
    ui.add_space(4.0);
}

fn apply_field_style(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = c::SURFACE;
    v.selection.bg_fill = c::PRIMARY_CONTAINER;
    v.selection.stroke = Stroke::new(1.5_f32, c::PRIMARY);

    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c::OUTLINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c::PRIMARY_SOFT);
}

// ---------------------------------------------------------------------------
// Search with suggestions
// ---------------------------------------------------------------------------

struct Suggestion {
    title: String,
    subtitle: String,
    trailing: String,
}

struct SearchInput {
    response: egui::Response,
    enter: bool,
    moved: bool,
}

/// The text box. Handles opening, closing and keyboard navigation.
fn search_input(
    ui: &mut egui::Ui,
    id: Id,
    picker: &mut Picker,
    hint: &str,
    count: usize,
) -> SearchInput {
    let now = ui.input(|i| i.time);
    let focused = ui.memory(|m| m.has_focus(id));
    let shown = count.min(MAX_SUGGESTIONS);

    let mut enter = false;
    let mut moved = false;

    // Take these keys before the text box sees them.
    if focused {
        if picker.open && shown > 0 {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                picker.highlight = (picker.highlight + 1) % shown;
                moved = true;
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                picker.highlight = (picker.highlight + shown - 1) % shown;
                moved = true;
            }
        }
        if picker.open || !picker.query.is_empty() {
            enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        }
    }

    let response = ui.add(
        egui::TextEdit::singleline(&mut picker.query)
            .id(id)
            .hint_text(hint)
            .font(FontId::proportional(14.0))
            .text_color(c::ON_SURFACE)
            .margin(Margin::symmetric(12, 10))
            .desired_width(f32::INFINITY),
    );

    if response.gained_focus() {
        picker.loaded_for = None; // pick up records added elsewhere
    }

    if response.changed() {
        picker.loaded_for = None;
        picker.highlight = 0;
    }

    if response.gained_focus() || response.clicked() || response.changed() {
        if !picker.open {
            picker.opened_at = now;
        }
        picker.open = true;
    }

    if ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Tab)) {
        picker.open = false;
    }

    SearchInput {
        response,
        enter,
        moved,
    }
}

fn highlighted_title(title: &str, query: &str) -> LayoutJob {
    let normal = TextFormat {
        font_id: FontId::proportional(T_BODY),
        color: c::ON_SURFACE,
        ..Default::default()
    };
    let matched = TextFormat {
        color: c::PRIMARY,
        background: c::PRIMARY_CONTAINER,
        ..normal.clone()
    };

    let mut job = LayoutJob::default();
    let query = query.trim().to_ascii_lowercase();
    // ASCII lowercasing keeps byte positions, so the slices below stay valid.
    let found = if query.is_empty() {
        None
    } else {
        title.to_ascii_lowercase().find(&query)
    };

    match found {
        Some(start) => {
            let end = start + query.len();
            job.append(&title[..start], 0.0, normal.clone());
            job.append(&title[start..end], 0.0, matched);
            job.append(&title[end..], 0.0, normal);
        }
        None => job.append(title, 0.0, normal),
    }

    job
}

/// Floating suggestion list under the text box. Returns the chosen index.
fn suggestions(
    ui: &mut egui::Ui,
    id: Id,
    picker: &mut Picker,
    input: &SearchInput,
    items: &[Suggestion],
    total: usize,
    empty_text: &str,
) -> Option<usize> {
    if !picker.open {
        return None;
    }

    let field = input.response.rect;
    let clip = ui.clip_rect();

    // Close if the field has been scrolled out of view.
    if !clip.intersects(field) {
        picker.open = false;
        return None;
    }

    picker.highlight = picker.highlight.min(items.len().saturating_sub(1));

    let t = progress(ui.ctx(), picker.opened_at, 0.18);
    let max_height = (clip.bottom() - field.bottom() - 48.0).clamp(170.0, 340.0);
    let position = field.left_bottom() + Vec2::new(0.0, 6.0 - (1.0 - t) * 8.0);

    let mut chosen = None;
    if input.enter && !items.is_empty() {
        chosen = Some(picker.highlight);
    }

    let area = egui::Area::new(id.with("popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .show(ui.ctx(), |ui| {
            ui.set_opacity(t);

            egui::Frame::new()
                .fill(c::SURFACE)
                .stroke(Stroke::new(1.0_f32, c::OUTLINE))
                .corner_radius(12.0)
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(32),
                })
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    let width = (field.width() - 14.0).max(240.0);
                    ui.set_width(width);

                    if !picker.error.is_empty() {
                        ui.label(
                            RichText::new(&picker.error)
                                .font(crate::theme::body(T_SMALL))
                                .color(c::ERROR),
                        );
                        return;
                    }

                    if items.is_empty() {
                        ui.add_space(10.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(empty_text)
                                    .font(crate::theme::body(T_SMALL))
                                    .color(c::ON_SURFACE_VARIANT),
                            );
                        });
                        ui.add_space(10.0);
                        return;
                    }

                    egui::ScrollArea::vertical()
                        .id_salt(id.with("scroll"))
                        .max_height(max_height)
                        .min_scrolled_height(max_height)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;

                            for (index, item) in items.iter().enumerate() {
                                let (rect, row) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 48.0),
                                    Sense::click(),
                                );

                                if row.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                    picker.highlight = index;
                                }

                                let active = picker.highlight == index;
                                let glow = ui.ctx().animate_bool_with_time(
                                    id.with(("row", index)),
                                    active,
                                    crate::theme::anim(ui.ctx()),
                                );
                                let painter = ui.painter();

                                painter.rect_filled(
                                    rect,
                                    CornerRadius::same(8),
                                    mix(c::SURFACE, c::SURFACE_LOW, glow),
                                );
                                if active {
                                    painter.rect_filled(
                                        Rect::from_min_size(
                                            rect.min + Vec2::new(0.0, 10.0),
                                            Vec2::new(3.0, rect.height() - 20.0),
                                        ),
                                        CornerRadius::same(2),
                                        c::PRIMARY,
                                    );
                                }

                                let text_width = rect.width() - 150.0;
                                let mut job = highlighted_title(&item.title, &picker.query);
                                job.wrap.max_width = text_width.max(60.0);
                                job.wrap.max_rows = 1;
                                job.wrap.break_anywhere = true;
                                let galley = painter.layout_job(job);
                                painter.galley(
                                    rect.min + Vec2::new(12.0, 7.0),
                                    galley,
                                    c::ON_SURFACE,
                                );

                                paint_text(
                                    painter,
                                    rect.min + Vec2::new(12.0, 28.0),
                                    Align2::LEFT_TOP,
                                    &item.subtitle,
                                    11.0,
                                    c::OUTLINE,
                                    text_width,
                                );
                                paint_text(
                                    painter,
                                    rect.right_center() - Vec2::new(12.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    &item.trailing,
                                    11.0,
                                    if active { c::PRIMARY } else { c::OUTLINE },
                                    130.0,
                                );

                                if active && input.moved {
                                    row.scroll_to_me(None);
                                }
                                if row
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    chosen = Some(index);
                                }
                            }
                        });

                    ui.add_space(4.0);
                    let footer = if total > items.len() {
                        format!(
                            "{} more results. Keep typing to narrow.",
                            total - items.len()
                        )
                    } else {
                        "Arrow keys to move, Enter to select, Esc to close".to_owned()
                    };
                    ui.label(
                        RichText::new(footer)
                            .font(crate::theme::body(T_CAPTION))
                            .color(c::OUTLINE),
                    );
                });
        });

    // Close on a press outside both the field and the list.
    let popup = area.response.rect;
    let pressed_outside = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !field.contains(p) && !popup.contains(p))
    });

    if pressed_outside || chosen.is_some() {
        picker.open = false;
    }

    chosen
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

/// Re-reads the database and updates what is already on the draft.
fn refresh_data(app: &mut AsterApp, state: &mut SalesState, _now: f64) {
    let Some(db) = app.db.as_ref() else {
        app.notification_center
            .error_toast("Database is unavailable.");
        return;
    };

    let (customers, products) = match (db.customers(state.year, ""), db.products(state.year, "")) {
        (Ok(c), Ok(p)) => (c, p),
        (Err(error), _) | (_, Err(error)) => {
            app.notification_center.error_toast(error);
            return;
        }
    };

    let mut missing = Vec::new();

    if let Some(selected) = state.selected_customer.take() {
        match customers.iter().find(|c| c.id == selected.id && c.active) {
            Some(fresh) => state.selected_customer = Some(fresh.clone()),
            None => missing.push(selected.name),
        }
    }

    // Quantities, rates and discounts you typed are kept.
    for line in &mut state.lines {
        match products
            .iter()
            .find(|p| p.id == line.product_id && p.active)
        {
            Some(p) => {
                line.name = p.name.clone();
                line.brand = p.brand_name.clone();
                line.unit = p.unit_name.clone();
                line.hsn = p.hsn_code.clone();
                line.gst_percent = p.gst_percent.max(0.0);
            }
            None => missing.push(line.name.clone()),
        }
    }

    // Makes the search suggestions query the database again.
    state.customer.loaded_for = None;
    state.product.loaded_for = None;

    if missing.is_empty() {
        app.notification_center.success_toast("Data refreshed.");
    } else {
        let names = missing.join(", ");
        app.notification_center
            .error_toast(format!("Refreshed. No longer active or not found: {names}"));
    }
}

fn show_header(ui: &mut egui::Ui, app: &mut AsterApp, state: &mut SalesState) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("TRANSACTIONS  /  SALES")
                    .font(crate::theme::body(11.0))
                    .family(crate::theme::label_family())
                    .color(c::PRIMARY),
            );
            ui.label(
                RichText::new("New sales invoice")
                    .font(crate::theme::body(T_PAGE))
                    .family(crate::theme::display_family())
                    .color(c::ON_SURFACE),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if crate::theme::refresh_button(ui, "sales_refresh", "Refresh").clicked() {
                let now = ui.input(|i| i.time);
                refresh_data(app, state, now);
            }
        });
    });
}

fn show_customer(ui: &mut egui::Ui, app: &AsterApp, state: &mut SalesState) {
    section_title(ui, "Customer and date", "Who is this invoice for?");

    let date_width = 160.0;
    let gap = crate::theme::density(ui.ctx()).gap();
    let customer_width = (ui.available_width() - date_width - gap).max(240.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        ui.allocate_ui_with_layout(
            Vec2::new(customer_width, 0.0),
            egui::Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(customer_width);
                field_label(ui, "CUSTOMER");

                match state.selected_customer.clone() {
                    Some(customer) => selected_customer(ui, state, &customer),
                    None => customer_search(ui, app, state),
                }
            },
        );

        ui.allocate_ui_with_layout(
            Vec2::new(date_width, 0.0),
            egui::Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(date_width);
                field_label(ui, "INVOICE DATE");
                ui.horizontal(|ui| {
                    let input_width = (ui.available_width() - 54.0).max(80.0);
                    ui.add_sized(
                        [input_width, crate::theme::density(ui.ctx()).field_height()],
                        egui::TextEdit::singleline(&mut state.invoice_date)
                            .hint_text("DD/MM/YYYY")
                            .font(crate::theme::type_scale::body_md())
                            .margin(Margin::symmetric(8, 6)),
                    );
                    let picker_button =
                        crate::widgets::date_picker_trigger(ui, state.date_picker.is_open());
                    if picker_button.clicked() {
                        let selected = indian_date_to_iso(&state.invoice_date)
                            .unwrap_or_else(|_| crate::date::format_iso(crate::date::ist_date()));
                        state.date_picker.open_for(&selected);
                    }
                    let selected = indian_date_to_iso(&state.invoice_date)
                        .unwrap_or_else(|_| crate::date::format_iso(crate::date::ist_date()));
                    let (min, max) = crate::date::financial_year_bounds(app.selected_year);
                    if let Some(picked) = state.date_picker.show(
                        ui.ctx(),
                        "sales_invoice_date_picker",
                        picker_button.rect,
                        &selected,
                        Some(&min),
                        Some(&max),
                    ) {
                        state.invoice_date = crate::date::iso_to_dmy(&picked).unwrap_or_default();
                    }
                });
                let date_error = match indian_date_to_iso(&state.invoice_date) {
                    Err(_) => Some("Use DD/MM/YYYY"),
                    Ok(date) if !crate::date::in_financial_year(&date, app.selected_year) => {
                        Some("Outside selected financial year")
                    }
                    _ => None,
                };
                if let Some(message) = date_error {
                    ui.label(
                        RichText::new(message)
                            .font(crate::theme::body(T_CAPTION))
                            .color(c::ERROR),
                    );
                }
            },
        );
    });
}

fn customer_search(ui: &mut egui::Ui, app: &AsterApp, state: &mut SalesState) {
    let id = Id::unique("sales_customer_search");
    let input = search_input(
        ui,
        id,
        &mut state.customer,
        "Search by name, phone, GSTIN or city",
        state.customer_results.len(),
    );

    if !state.customer.open {
        return;
    }

    load_customers(app, state);

    let items: Vec<Suggestion> = state
        .customer_results
        .iter()
        .take(MAX_SUGGESTIONS)
        .map(|c| Suggestion {
            title: c.name.clone(),
            subtitle: [c.phone.as_str(), c.city.as_str(), c.gstin.as_str()]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect::<Vec<_>>()
                .join("  ·  "),
            trailing: "Select".to_owned(),
        })
        .collect();

    let total = state.customer_results.len();
    if let Some(index) = suggestions(
        ui,
        id,
        &mut state.customer,
        &input,
        &items,
        total,
        "No matching active customers",
    ) {
        if let Some(customer) = state.customer_results.get(index) {
            state.selected_customer = Some(customer.clone());
            state.customer.query.clear();
            state.customer.loaded_for = None;
            state.focus_product = true;
        }
    }
}

fn selected_customer(ui: &mut egui::Ui, state: &mut SalesState, customer: &CustomerRecord) {
    egui::Frame::new()
        .fill(c::PRIMARY_CONTAINER)
        .corner_radius(10.0)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.horizontal(|ui| {
                let (avatar, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                ui.painter()
                    .circle_filled(avatar.center(), 19.0, c::PRIMARY);
                let initial: String = customer
                    .name
                    .chars()
                    .take(1)
                    .flat_map(char::to_uppercase)
                    .collect();
                ui.painter().text(
                    avatar.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(16.0),
                    c::ON_PRIMARY,
                );

                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if button(
                        ui,
                        "Change",
                        ButtonKind::Secondary,
                        Vec2::new(0.0, 30.0),
                        true,
                    )
                    .clicked()
                    {
                        state.selected_customer = None;
                        state.customer.loaded_for = None;
                    }

                    ui.with_layout(egui::Layout::top_down(Align::Min), |ui| {
                        ui.label(
                            RichText::new(&customer.name)
                                .font(crate::theme::body(15.0))
                                .color(c::ON_SURFACE),
                        );

                        let contact = [customer.phone.as_str(), customer.gstin.as_str()]
                            .into_iter()
                            .filter(|s| !s.trim().is_empty())
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                        if !contact.is_empty() {
                            ui.label(
                                RichText::new(contact)
                                    .font(crate::theme::body(T_SMALL))
                                    .color(c::ON_SURFACE_VARIANT),
                            );
                        }

                        let address = [
                            customer.address_line1.as_str(),
                            customer.address_line2.as_str(),
                            customer.city.as_str(),
                            customer.pincode.as_str(),
                        ]
                        .into_iter()
                        .filter(|part| !part.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                        if !address.is_empty() {
                            ui.label(
                                RichText::new(address)
                                    .font(crate::theme::body(11.0))
                                    .color(c::OUTLINE),
                            );
                        }
                    });
                });
            });
        });
}

fn product_search(ui: &mut egui::Ui, app: &mut AsterApp, state: &mut SalesState) {
    let id = Id::unique("sales_product_search");
    let input = search_input(
        ui,
        id,
        &mut state.product,
        "Add a product: medicine, brand, generic name or barcode",
        state.product_results.len(),
    );

    if state.focus_product {
        state.focus_product = false;
        input.response.request_focus();
        input.response.scroll_to_me(Some(Align::Center));
    }

    if !state.product.open {
        return;
    }

    load_products(app, state);

    let items: Vec<Suggestion> = state
        .product_results
        .iter()
        .take(MAX_SUGGESTIONS)
        .map(|p| {
            let mut details: Vec<String> = [&p.brand_name, &p.generic_name, &p.unit_name]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .collect();
            details.push(format!("GST {}%", p.gst_percent));

            let added = state.active_lines().any(|l| l.product_id == p.id);

            Suggestion {
                title: p.name.clone(),
                subtitle: details.join("  ·  "),
                trailing: if added { "Added · +1" } else { "+ Add" }.to_owned(),
            }
        })
        .collect();

    let total = state.product_results.len();
    if let Some(index) = suggestions(
        ui,
        id,
        &mut state.product,
        &input,
        &items,
        total,
        "No matching active products",
    ) {
        if let Some(product) = state.product_results.get(index).cloned() {
            let now = ui.input(|i| i.time);
            add_product(app, state, &product, now);
            state.product.query.clear();
            state.product.loaded_for = None;
        }
    }
}

// ---------------------------------------------------------------------------
// Invoice items
// ---------------------------------------------------------------------------

struct Columns {
    index: Rect,
    product: Rect,
    quantity: Rect,
    free: Rect,
    rate: Rect,
    discount: Rect,
    gst: Rect,
    amount: Rect,
    remove: Rect,
}

/// Header and rows both use this, so every column lines up exactly.
fn columns(row: Rect) -> Columns {
    const GUTTER: f32 = 8.0;
    // index, quantity, free, rate, discount, gst, amount, remove
    let fixed = [22.0, 62.0, 54.0, 92.0, 60.0, 46.0, 104.0, 30.0];
    let used: f32 = fixed.iter().sum::<f32>() + GUTTER * 8.0 + 16.0;
    let product_width = (row.width() - used).max(100.0);

    let mut x = row.left() + 8.0;
    let mut next = |width: f32| {
        let rect = Rect::from_min_size(egui::pos2(x, row.top()), Vec2::new(width, row.height()));
        x += width + GUTTER;
        rect
    };

    Columns {
        index: next(fixed[0]),
        product: next(product_width),
        quantity: next(fixed[1]),
        free: next(fixed[2]),
        rate: next(fixed[3]),
        discount: next(fixed[4]),
        gst: next(fixed[5]),
        amount: next(fixed[6]),
        remove: next(fixed[7]),
    }
}

fn number_field(
    ui: &mut egui::Ui,
    rect: Rect,
    id: Id,
    value: &mut String,
    hint: &str,
    outline: Option<Color32>,
) -> egui::Response {
    let rect = Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width(), crate::theme::density(ui.ctx()).field_height()),
    );
    let response = ui.put(
        rect,
        egui::TextEdit::singleline(value)
            .id(id)
            .hint_text(hint)
            .font(crate::theme::mono(T_BODY))
            .text_color(c::ON_SURFACE)
            .align(Align2::RIGHT_CENTER)
            .margin(Margin::symmetric(8, 6))
            .desired_width(rect.width()),
    );

    if let Some(color) = outline {
        if !response.has_focus() {
            ui.painter().rect_stroke(
                response.rect,
                CornerRadius::same(8),
                Stroke::new(1.2_f32, color),
                StrokeKind::Inside,
            );
        }
    }

    response
}

fn show_items(ui: &mut egui::Ui, app: &mut AsterApp, state: &mut SalesState) {
    let count = state.item_count();
    let subtitle = match count {
        0 => "Search below to add the first item.".to_owned(),
        1 => "1 item on this invoice".to_owned(),
        n => format!("{n} items on this invoice"),
    };
    section_title(ui, "Invoice items", &subtitle);

    product_search(ui, app, state);
    ui.add_space(14.0);

    let now = ui.input(|i| i.time);

    // Drop rows whose exit animation has finished.
    state.lines.retain(|l| {
        l.removing_at
            .map_or(true, |at| now - at < exit_secs(ui.ctx()))
    });

    if state.lines.is_empty() {
        egui::Frame::new()
            .fill(c::SURFACE_LOW)
            .corner_radius(10.0)
            .inner_margin(Margin::same(30))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No items added yet")
                            .font(crate::theme::body(15.0))
                            .color(c::ON_SURFACE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Pick a product above, enter its rate, then press Enter.")
                            .font(crate::theme::body(T_SMALL))
                            .color(c::ON_SURFACE_VARIANT),
                    );
                });
            });
        return;
    }

    let width = ui.available_width();
    let wide = width >= TABLE_MIN;

    if wide {
        let (header, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
        ui.painter()
            .rect_filled(header, CornerRadius::same(8), c::SURFACE_LOW);
        let c = columns(header);

        for (rect, text, right) in [
            (c.index, "#", false),
            (c.product, "PRODUCT", false),
            (c.quantity, "QTY", true),
            (c.free, "FREE", true),
            (c.rate, "RATE ₹", true),
            (c.discount, "DISC %", true),
            (c.gst, "GST", true),
            (c.amount, "AMOUNT", true),
        ] {
            let (pos, align) = if right {
                (rect.right_center(), Align2::RIGHT_CENTER)
            } else {
                (rect.left_center(), Align2::LEFT_CENTER)
            };
            paint_text(
                ui.painter(),
                pos,
                align,
                text,
                T_CAPTION,
                c::OUTLINE,
                rect.width(),
            );
        }
    }

    let focus_rate = state.focus_rate.take();
    let focus_quantity = state.focus_quantity.take();
    let mut remove = None;
    let mut back_to_search = false;
    let mut number = 0;

    for (position, line) in state.lines.iter_mut().enumerate() {
        let full_height = if wide {
            crate::theme::density(ui.ctx()).row_height()
        } else {
            112.0
        };

        if let Some(at) = line.removing_at {
            // Collapse and fade out.
            let t = progress(ui.ctx(), at, exit_secs(ui.ctx()));
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(width, full_height * (1.0 - t)), Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(8),
                mix(c::ERROR_CONTAINER, c::SURFACE, t),
            );
            continue;
        }

        number += 1;
        let t = progress(ui.ctx(), line.added_at, enter_secs(ui.ctx()));
        let flash = 1.0 - progress(ui.ctx(), line.added_at, 0.9);
        let problem = line.problem();
        let extra = if problem.is_some() { 18.0 } else { 0.0 };

        let (outer, _) =
            ui.allocate_exact_size(Vec2::new(width, full_height + extra), Sense::hover());
        let row = Rect::from_min_size(
            outer.min + Vec2::new((1.0 - t) * 18.0, 0.0),
            Vec2::new(width, full_height),
        );

        let hovered = ui.rect_contains_pointer(outer);
        let glow = ui.ctx().animate_bool_with_time(
            Id::unique(("sales_row_hover", line.product_id)),
            hovered,
            crate::theme::anim(ui.ctx()),
        );
        let background = mix(
            mix(c::SURFACE, c::SURFACE_LOW, glow),
            c::PRIMARY_CONTAINER,
            flash,
        );
        ui.painter()
            .rect_filled(outer, CornerRadius::same(8), background);
        ui.painter().hline(
            outer.x_range(),
            outer.bottom(),
            Stroke::new(1.0_f32, c::OUTLINE_VARIANT),
        );

        let details = [
            line.brand.clone(),
            line.unit.clone(),
            if line.hsn.is_empty() {
                String::new()
            } else {
                format!("HSN {}", line.hsn)
            },
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");

        let qty_outline = (!line.quantity_ok()).then_some(c::ERROR);
        let free_outline = (!line.free_ok()).then_some(c::ERROR);
        let disc_outline = (!valid_percent(&line.discount_percent)).then_some(c::ERROR);
        let rate_outline = if line.rate.trim().is_empty() {
            Some(c::WARNING)
        } else {
            (!valid_money(&line.rate)).then_some(c::ERROR)
        };

        // Work out where each part goes for the wide or the compact row.
        let (index_rect, name_rect, fields, amount_rect, gst_rect, remove_rect) = if wide {
            let c = columns(row);
            (
                Some(c.index),
                c.product,
                [c.quantity, c.free, c.rate, c.discount],
                c.amount,
                Some(c.gst),
                c.remove,
            )
        } else {
            let inner = row.shrink2(Vec2::new(10.0, 8.0));
            let top = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 42.0));
            let field_width = (inner.width() - 24.0) / 4.0;
            let field = |i: f32| {
                Rect::from_min_size(
                    egui::pos2(inner.left() + i * (field_width + 8.0), inner.top() + 58.0),
                    Vec2::new(field_width, crate::theme::density(ui.ctx()).field_height()),
                )
            };
            let fields = [field(0.0), field(1.0), field(2.0), field(3.0)];

            for (rect, text) in fields.iter().zip(["QTY", "FREE", "RATE ₹", "DISC %"]) {
                paint_text(
                    ui.painter(),
                    rect.left_top() - Vec2::new(0.0, 3.0),
                    Align2::LEFT_BOTTOM,
                    text,
                    T_CAPTION,
                    c::OUTLINE,
                    rect.width(),
                );
            }

            (
                None,
                Rect::from_min_size(top.min, Vec2::new(top.width() - 160.0, top.height())),
                fields,
                Rect::from_min_size(
                    egui::pos2(top.right() - 150.0, top.top()),
                    Vec2::new(110.0, top.height()),
                ),
                None,
                Rect::from_min_size(
                    egui::pos2(top.right() - 30.0, top.top()),
                    Vec2::new(30.0, top.height()),
                ),
            )
        };

        let painter = ui.painter();

        if let Some(rect) = index_rect {
            paint_text(
                painter,
                rect.left_center(),
                Align2::LEFT_CENTER,
                &number.to_string(),
                11.0,
                c::OUTLINE,
                rect.width(),
            );
        }

        paint_text(
            painter,
            name_rect.left_center() - Vec2::new(0.0, 9.0),
            Align2::LEFT_CENTER,
            &line.name,
            14.0,
            c::ON_SURFACE,
            name_rect.width(),
        );
        let secondary = if wide {
            details
        } else {
            format!("GST {:.1}%  ·  {details}", line.gst_percent)
        };
        paint_text(
            painter,
            name_rect.left_center() + Vec2::new(0.0, 10.0),
            Align2::LEFT_CENTER,
            &secondary,
            11.0,
            c::OUTLINE,
            name_rect.width(),
        );

        if let Some(rect) = gst_rect {
            paint_text(
                painter,
                rect.right_center(),
                Align2::RIGHT_CENTER,
                &format!("{}%", line.gst_percent),
                T_SMALL,
                c::ON_SURFACE_VARIANT,
                rect.width(),
            );
        }

        let pid = line.product_id;

        // Widgets go in a child Ui: `put` on the parent would move its layout
        // cursor back up and make the rows overlap.
        let mut cells = ui.new_child(egui::UiBuilder::new().max_rect(outer));

        let quantity = number_field(
            &mut cells,
            fields[0],
            Id::unique(("sales_qty", pid)),
            &mut line.quantity,
            "0",
            qty_outline,
        );
        number_field(
            &mut cells,
            fields[1],
            Id::unique(("sales_free_qty", pid)),
            &mut line.free_quantity,
            "0",
            free_outline,
        );
        let rate = number_field(
            &mut cells,
            fields[2],
            Id::unique(("sales_rate", pid)),
            &mut line.rate,
            "Required",
            rate_outline,
        );
        number_field(
            &mut cells,
            fields[3],
            Id::unique(("sales_disc", pid)),
            &mut line.discount_percent,
            "0",
            disc_outline,
        );

        if focus_quantity == Some(pid) {
            quantity.request_focus();
            quantity.scroll_to_me(Some(Align::Center));
        }
        if focus_rate == Some(pid) {
            rate.request_focus();
            rate.scroll_to_me(Some(Align::Center));
        }
        // Enter on the rate goes back to search for the next item.
        if rate.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            back_to_search = true;
        }

        // Drawn after the fields so it reflects this frame's typing.
        paint_text(
            ui.painter(),
            amount_rect.right_center(),
            Align2::RIGHT_CENTER,
            &crate::utils::currency::format_inr(line.total()),
            14.5,
            c::ON_SURFACE,
            amount_rect.width(),
        );

        let remove_at = Rect::from_center_size(remove_rect.center(), Vec2::splat(28.0));
        let mut child = cells.new_child(egui::UiBuilder::new().max_rect(remove_at));
        if button(&mut child, "×", ButtonKind::Danger, Vec2::splat(28.0), true)
            .on_hover_text("Remove item")
            .clicked()
        {
            remove = Some(position);
        }

        if let Some(problem) = problem {
            paint_text(
                ui.painter(),
                egui::pos2(name_rect.left(), outer.bottom() - 11.0),
                Align2::LEFT_CENTER,
                problem,
                11.0,
                c::ERROR,
                outer.width(),
            );
        }
    }

    if back_to_search {
        state.focus_product = true;
        ui.ctx().request_repaint();
    }

    if let Some(position) = remove {
        let line = &mut state.lines[position];
        line.removing_at = Some(now);
        let mut copy = line.clone();
        copy.removing_at = None;
        let name = copy.name.clone();

        state.removed = Some((position, copy));
        state.undo_available_until = Some(now + 5.0);
        app.notification_center
            .info_toast(format!("{name} removed."));
        ui.ctx().request_repaint();
    }

    // Undo banner for a recently removed line (shown for 5 seconds).
    let undo_expired = state
        .undo_available_until
        .map_or(true, |expires_at| now >= expires_at);
    if undo_expired {
        state.removed = None;
        state.undo_available_until = None;
    } else if let Some((_position, line)) = state.removed.clone() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} removed.", line.name))
                    .font(crate::theme::body(T_SMALL))
                    .color(c::ON_SURFACE_VARIANT),
            );
            if button(ui, "Undo", ButtonKind::Ghost, Vec2::new(0.0, 28.0), true).clicked() {
                if let Some((pos, mut removed_line)) = state.removed.take() {
                    removed_line.added_at = now;
                    let insert_pos = pos.min(state.lines.len());
                    state.lines.insert(insert_pos, removed_line);
                }
                state.undo_available_until = None;
                ui.ctx().request_repaint();
            }
        });
        ui.ctx().request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Summary, payment and actions
// ---------------------------------------------------------------------------

fn amount_row(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(crate::theme::body(T_SMALL))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(crate::theme::body(T_BODY))
                    .color(color),
            );
        });
    });
    ui.add_space(3.0);
}

fn show_summary(ui: &mut egui::Ui, state: &mut SalesState) {
    section_title(ui, "Summary", "");

    amount_row(
        ui,
        "Subtotal",
        crate::utils::currency::format_inr(state.subtotal()),
        c::ON_SURFACE,
    );
    amount_row(
        ui,
        "Item discounts",
        crate::utils::currency::format_inr(state.line_discount()),
        c::ON_SURFACE,
    );

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Additional discount %")
                .font(crate::theme::body(T_SMALL))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.overall_discount)
                    .hint_text("0")
                    .text_color(c::ON_SURFACE)
                    .align(Align2::RIGHT_CENTER)
                    .margin(Margin::symmetric(8, 6))
                    .desired_width(64.0),
            );
        });
    });
    if !valid_percent(&state.overall_discount) {
        ui.label(
            RichText::new("Enter a value from 0 to 100")
                .font(crate::theme::body(T_CAPTION))
                .color(c::ERROR),
        );
    }
    ui.add_space(3.0);

    amount_row(
        ui,
        "Additional discount",
        crate::utils::currency::format_inr(state.overall_discount_value()),
        c::ON_SURFACE,
    );
    ui.separator();
    amount_row(
        ui,
        "Taxable amount",
        crate::utils::currency::format_inr(state.taxable()),
        c::ON_SURFACE,
    );
    amount_row(
        ui,
        "GST",
        crate::utils::currency::format_inr(state.tax()),
        c::ON_SURFACE,
    );
    ui.label(
        RichText::new("Same state: CGST + SGST  ·  Other states: IGST")
            .font(crate::theme::body(T_CAPTION))
            .color(c::OUTLINE),
    );
}

fn show_payment(ui: &mut egui::Ui, state: &mut SalesState) {
    section_title(ui, "Payment", "");

    field_label(ui, "PAYMENT MODE");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for (index, mode) in PAYMENT_MODES.iter().enumerate() {
            let selected = state.payment_mode == index;
            if button(
                ui,
                mode,
                ButtonKind::Chip(selected),
                Vec2::new(0.0, 32.0),
                true,
            )
            .clicked()
            {
                state.payment_mode = index;
            }
        }
    });

    ui.add_space(14.0);
    field_label(ui, "AMOUNT RECEIVED ₹");

    ui.horizontal(|ui| {
        let width = (ui.available_width() - 92.0).max(100.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.amount_received)
                .hint_text("0.00")
                .font(FontId::proportional(16.0))
                .text_color(c::ON_SURFACE)
                .margin(Margin::symmetric(12, 8))
                .desired_width(width - 24.0),
        );

        let total = state.total();
        if button(
            ui,
            "Full amount",
            ButtonKind::Secondary,
            Vec2::new(0.0, 34.0),
            total > 0.0,
        )
        .clicked()
        {
            state.amount_received = format!("{total:.2}");
        }
    });

    if !valid_money(&state.amount_received) {
        ui.label(
            RichText::new("Enter a valid amount")
                .font(crate::theme::body(T_CAPTION))
                .color(c::ERROR),
        );
    }

    ui.add_space(10.0);
    let balance = state.balance();
    amount_row(
        ui,
        "Balance due",
        crate::utils::currency::format_inr(balance),
        if balance > 0.0 {
            c::WARNING
        } else {
            c::SUCCESS_TEXT
        },
    );
    if state.change() > 0.0 {
        amount_row(
            ui,
            "Change to return",
            crate::utils::currency::format_inr(state.change()),
            c::SUCCESS_TEXT,
        );
    }
}

/// Total and actions. Stays on screen in the two-column layout.
fn show_dock(ui: &mut egui::Ui, app: &mut AsterApp, state: &mut SalesState) {
    let now = ui.input(|i| i.time);

    egui::Frame::new()
        .fill(c::PRIMARY_CONTAINER)
        .corner_radius(14.0)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.label(RichText::new("TOTAL PAYABLE").font(crate::theme::body(T_CAPTION)).color(c::PRIMARY));

            // Count smoothly towards the new total.
            let target = state.total();
            let shown =
                ui.ctx()
                    .animate_value_with_time(
                        Id::unique("sales_total_anim"),
                        target as f32,
                        crate::theme::anim(ui.ctx()),
                    );
            let value = if (shown - target as f32).abs() < 0.01 {
                target
            } else {
                shown as f64
            };
            ui.label(RichText::new(crate::utils::currency::format_inr(value)).font(crate::theme::body(T_TOTAL)).color(c::PRIMARY_DEEP));
            ui.add_space(8.0);

            let problems = state.problems();
            let export_running = app.invoice_export.is_running();
            let ready = problems.is_empty() && app.db.is_some() && !app.invoice_export.has_pending();
            let width = ui.available_width();

            if button(
                ui,
                if export_running { "Generating invoice files…" } else { "Post invoice" },
                ButtonKind::Primary,
                Vec2::new(width, 44.0),
                ready,
            )
            .clicked()
            {
                match post_invoice(app, state) {
                    Ok((invoice_id, invoice_no)) => {
                        state.lines.clear();
                        state.removed = None;
                        state.amount_received.clear();
                        state.overall_discount.clear();
                        state.notes.clear();
                        state.product.loaded_for = None;
                        state.last_posted = invoice_no.clone();
                        let export_request = app
                            .db
                            .as_ref()
                            .ok_or_else(|| "Database is unavailable after posting.".to_owned())
                            .and_then(|db| db.sales_invoice_detail(state.year, invoice_id));
                        match export_request {
                            Ok(detail) => {
                                app.invoice_export.start(
                                    crate::invoice_export::InvoiceExportRequest {
                                        year: state.year,
                                        invoice: detail,
                                        recover_missing: false,
                                    },
                                );
                                if let Some(db) = app.db.as_ref() {
                                    let event_key =
                                        format!("sales_invoice_posted:{}:{}", state.year, invoice_id);
                                    if let Err(error) = db.create_notification(
                                        &app.current_user,
                                        "sales_invoice_posted",
                                        "Sales Invoice Posted",
                                        &format!("Sales invoice {invoice_no} posted successfully."),
                                        Some("sales_invoice"),
                                        Some(invoice_id),
                                        Some(state.year),
                                        Some(&event_key),
                                    ) {
                                        crate::logging::log_message(
                                            "ERROR",
                                            &format!(
                                                "Could not create sales invoice notification: {error}"
                                            ),
                                        );
                                    }
                                    app.notification_center
                                        .refresh(app.db.as_ref(), &app.current_user);
                                }
                                app.notification_center.success_toast(format!(
                                    "Invoice {invoice_no} posted. Generating documents…"
                                ));
                            }
                            Err(error) => {
                                app.notification_center.error_toast(format!(
                                    "Invoice {invoice_no} posted, but document generation could not start: {error}"
                                ));
                            }
                        }
                    }
                    Err(error) => app.notification_center.error_toast(error),
                }
            }

            ui.add_space(6.0);
            if export_running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Creating the Excel workbook and PDF in the background…")
                        .font(crate::theme::body(11.0))
                        .color(c::PRIMARY));
                });
            } else if app.invoice_export.can_retry() {
                ui.label(
                    RichText::new("Invoice saved. Retry the export or recover it later from Invoices.")
                        .font(crate::theme::body(11.0))
                        .color(c::ERROR),
                );
                ui.horizontal_wrapped(|ui| {
                if ui.button("Retry document export").clicked() {
                    app.invoice_export.retry();
                    app.notification_center
                        .info_toast("Retrying invoice document generation…");
                }
                if ui.button("Export later").clicked() {
                    app.invoice_export.defer();
                    app.notification_center.info_toast("Invoice saved. Use Invoices > View invoice to create the missing PDF.");
                }
                });
            }

            if app.db.is_none() {
                ui.label(
                    RichText::new("Database is unavailable.")
                        .font(crate::theme::body(11.0))
                        .color(c::ERROR),
                );
            } else if ready {
                ui.label(RichText::new("Ready to post").font(crate::theme::body(11.0)).color(c::SUCCESS_TEXT));
            } else {
                for problem in problems.iter().take(3) {
                    ui.label(
                        RichText::new(format!("•  {problem}"))
                            .font(crate::theme::body(11.0))
                            .color(c::ON_SURFACE_VARIANT),
                    );
                }
            }

            if !state.last_posted.is_empty() {
                ui.label(
                    RichText::new(format!("Last posted: {}", state.last_posted))
                        .font(crate::theme::body(11.0))
                        .color(c::OUTLINE),
                );
            }

            ui.add_space(8.0);

            // Two clicks within three seconds, so a draft is not lost by accident.
            let armed = state.clear_armed_at.is_some_and(|at| now - at < 3.0);
            let label = if armed {
                "Click again to clear"
            } else {
                "Clear draft"
            };
            if button(
                ui,
                label,
                ButtonKind::Secondary,
                Vec2::new(width, 32.0),
                true,
            )
            .clicked()
            {
                if armed {
                    state.reset(&working_date_indian(&app.date_text), app.selected_year);
                } else {
                    state.clear_armed_at = Some(now);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(3));
                }
            }
        });
}

// ---------------------------------------------------------------------------
// Page
// ---------------------------------------------------------------------------

fn main_column(ui: &mut egui::Ui, app: &mut AsterApp, state: &mut SalesState) {
    card(ui, |ui| show_customer(ui, app, state));
    card(ui, |ui| show_items(ui, app, state));
    card(ui, |ui| {
        section_title(ui, "Notes", "Optional. Delivery instructions or remarks.");
        ui.add(
            egui::TextEdit::multiline(&mut state.notes)
                .hint_text("Add a note…")
                .text_color(c::ON_SURFACE)
                .margin(Margin::symmetric(12, 10))
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
    });
}

pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    crate::theme::page_fade_in(ui, "sales_invoice", |ui| {
        let id = Id::unique(PAGE_ID);

        let mut state = ui
            .ctx()
            .data_mut(|data| data.remove_temp::<SalesState>(id))
            .unwrap_or_default();

        if state.year != app.selected_year {
            state.reset(&working_date_indian(&app.date_text), app.selected_year);
        }

        if state.invoice_date.is_empty() {
            state.invoice_date = working_date_indian(&app.date_text);
        }

        ui.scope(|ui| {
            apply_field_style(ui);
            show_header(ui, app, &mut state);
            ui.add_space(crate::theme::density(ui.ctx()).gap());

            let area = ui.available_rect_before_wrap();
            let height = area.height().max(320.0);

            if app.preferences.split_sales && area.width() >= TWO_COLUMN_MIN {
                // Left: the form scrolls. Right: summary scrolls, total stays put.
                let left = Rect::from_min_size(
                    area.min,
                    Vec2::new(
                        area.width() - RAIL_WIDTH - crate::theme::density(ui.ctx()).gap(),
                        height,
                    ),
                );
                let rail = Rect::from_min_size(
                    egui::pos2(
                        left.right() + crate::theme::density(ui.ctx()).gap(),
                        area.top(),
                    ),
                    Vec2::new(RAIL_WIDTH, height),
                );
                let dock_height = if state.dock_height > 0.0 {
                    state.dock_height
                } else {
                    230.0
                };

                let mut left_ui = ui.new_child(egui::UiBuilder::new().max_rect(left));
                egui::ScrollArea::vertical()
                    .id_salt("sales_main_scroll")
                    .auto_shrink([false, false])
                    .show(&mut left_ui, |ui| {
                        ui.set_width(ui.available_width() - 8.0);
                        main_column(ui, app, &mut state);
                    });

                let upper = Rect::from_min_size(
                    rail.min,
                    Vec2::new(rail.width(), (height - dock_height - 12.0).max(80.0)),
                );
                let mut upper_ui = ui.new_child(egui::UiBuilder::new().max_rect(upper));
                egui::ScrollArea::vertical()
                    .id_salt("sales_rail_scroll")
                    .auto_shrink([false, false])
                    .show(&mut upper_ui, |ui| {
                        ui.set_width(ui.available_width() - 8.0);
                        card(ui, |ui| show_summary(ui, &mut state));
                        card(ui, |ui| show_payment(ui, &mut state));
                    });

                let dock = Rect::from_min_max(
                    egui::pos2(rail.left(), upper.bottom() + 12.0),
                    egui::pos2(rail.right() - 8.0, rail.bottom()),
                );
                let mut dock_ui = ui.new_child(egui::UiBuilder::new().max_rect(dock));
                show_dock(&mut dock_ui, app, &mut state);

                let measured = dock_ui.min_rect().height();
                if (measured - state.dock_height).abs() > 0.5 {
                    state.dock_height = measured;
                    ui.ctx().request_repaint();
                }

                ui.allocate_rect(
                    Rect::from_min_size(area.min, Vec2::new(area.width(), height)),
                    Sense::hover(),
                );
            } else {
                // Narrow window: everything in one scrolling column.
                egui::ScrollArea::vertical()
                    .id_salt("sales_single_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 8.0);
                        main_column(ui, app, &mut state);
                        card(ui, |ui| show_summary(ui, &mut state));
                        card(ui, |ui| show_payment(ui, &mut state));
                        show_dock(ui, app, &mut state);
                    });
            }
        });

        ui.ctx().data_mut(|data| {
            data.insert_temp(id, state);
        });
    });
}
