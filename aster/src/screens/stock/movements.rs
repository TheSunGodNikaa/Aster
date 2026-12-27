use crate::app::AsterApp;
use crate::database::{
    ADJUSTMENT_REASONS, AdjustmentDraft, MOVEMENT_PAGE_SIZE, MovementFilter, MovementPage,
    StockBatchRecord, StockMovement, StockReconciliation,
};
use crate::theme::{self, color as c};
use crate::widgets::{self, FieldOptions, card, pill};
use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Overview,
    Movements,
    Adjustments,
}

#[derive(Clone, Default)]
pub(super) struct Control {
    year: i32,
    working_date: String,
    register: Register,
    history: Register,
    form: Form,
    reconciliation: Option<StockReconciliation>,
    reconciliation_error: String,
    reversal: Option<Reversal>,
}

#[derive(Clone, Default)]
struct Register {
    search: String,
    kind: usize,
    from: String,
    to: String,
    batch: Option<(i64, String)>,
    query: MovementFilter,
    data: MovementPage,
    loaded: bool,
    error: String,
    selected: Option<i64>,
}

#[derive(Clone, Default)]
struct Form {
    search: String,
    matches: Vec<StockBatchRecord>,
    searched: bool,
    selected: Option<StockBatchRecord>,
    date: String,
    picker: widgets::DatePickerState,
    inward: bool,
    reason: usize,
    quantity: String,
    free: String,
    notes: String,
    review: Option<AdjustmentDraft>,
    error: String,
}

#[derive(Clone)]
struct Reversal {
    movement: StockMovement,
    batch: StockBatchRecord,
    date: String,
    picker: widgets::DatePickerState,
    notes: String,
    error: String,
}

const KINDS: [&str; 11] = [
    "All movements",
    "Opening stock",
    "Purchase",
    "Sale",
    "Adjustment",
    "Adjustment reversal",
    "Purchase reversal",
    "Purchase return",
    "Purchase return reversal",
    "Sales return",
    "Sales return reversal",
];

impl Control {
    pub(super) fn invalidate(&mut self) {
        self.register.loaded = false;
        self.history.loaded = false;
        self.reconciliation = None;
        self.reconciliation_error.clear();
        self.form.searched = false;
        self.form.selected = None;
        self.form.matches.clear();
        self.form.review = None;
        self.reversal = None;
    }

    pub(super) fn show(&mut self, ui: &mut Ui, app: &mut AsterApp, tab: Tab) -> bool {
        if self.year != app.selected_year || self.working_date != app.date_text {
            *self = Self {
                year: app.selected_year,
                working_date: app.date_text.clone(),
                ..Default::default()
            };
            self.form.date = app.date_text.clone();
        }
        if self.reconciliation.is_none() && self.reconciliation_error.is_empty() {
            match app
                .db
                .as_ref()
                .ok_or("Database unavailable.".to_owned())
                .and_then(|db| db.stock_reconciliation(self.year))
            {
                Ok(data) => self.reconciliation = Some(data),
                Err(error) => self.reconciliation_error = error,
            }
        }
        draw_reconciliation(ui, self.reconciliation.as_ref(), &self.reconciliation_error);
        ui.add_space(theme::density(ui.ctx()).gap());
        let mut changed = false;
        let reversal_request = match tab {
            Tab::Movements => draw_register(ui, app, &mut self.register, false),
            Tab::Adjustments => {
                changed = draw_form(ui, app, &mut self.form);
                if changed {
                    self.invalidate();
                }
                ui.add_space(theme::density(ui.ctx()).gap());
                draw_register(ui, app, &mut self.history, true)
            }
            Tab::Overview => None,
        };
        if let Some(movement) = reversal_request {
            let lookup = app
                .db
                .as_ref()
                .ok_or("Database unavailable.".to_owned())
                .and_then(|db| db.stock_batches(self.year, &movement.product))
                .and_then(|rows| {
                    rows.into_iter()
                        .find(|b| b.batch_id == Some(movement.batch_id))
                        .ok_or("The selected batch is no longer active.".to_owned())
                });
            match lookup {
                Ok(batch) => {
                    self.reversal = Some(Reversal {
                        movement,
                        batch,
                        date: app.date_text.clone(),
                        picker: Default::default(),
                        notes: String::new(),
                        error: String::new(),
                    })
                }
                Err(error) => app.notification_center.error_toast(error),
            }
        }
        if let Some(reversal) = self.reversal.as_mut() {
            ui.add_space(theme::density(ui.ctx()).gap());
            match draw_reversal(ui, app, reversal) {
                ReversalAction::None => {}
                ReversalAction::Cancel => self.reversal = None,
                ReversalAction::Posted => {
                    self.reversal = None;
                    self.invalidate();
                    self.form.selected = None;
                    self.form.review = None;
                    changed = true;
                }
            }
        }
        changed
    }
}

fn heading(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(theme::type_scale::title_md())
            .color(c::ON_SURFACE),
    );
    if !subtitle.is_empty() {
        ui.label(
            RichText::new(subtitle)
                .font(theme::type_scale::body_sm())
                .color(c::ON_SURFACE_VARIANT),
        );
    }
}

fn qty(value: i64) -> String {
    let magnitude = i128::from(value).abs();
    let whole = magnitude / 1000;
    let fraction = magnitude % 1000;
    let sign = if value < 0 { "−" } else { "" };
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{:03}", fraction)
            .trim_end_matches('0')
            .to_string()
    }
}

fn signed(value: i64) -> String {
    if value > 0 {
        format!("+{}", qty(value))
    } else {
        qty(value)
    }
}

fn parse_quantity(value: &str) -> Result<i64, String> {
    let s = value.trim();
    if s.is_empty() {
        return Ok(0);
    }
    let (whole, fraction) = s.split_once('.').unwrap_or((s, ""));
    if (whole.is_empty() && fraction.is_empty())
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 3
    {
        return Err("Enter a positive quantity with at most three decimal places.".into());
    }
    let n = if whole.is_empty() {
        0
    } else {
        whole.parse::<i64>().map_err(|_| "Quantity is too large.")?
    };
    let f = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i64>().map_err(|_| "Invalid quantity.")?
            * 10i64.pow(3 - fraction.len() as u32)
    };
    n.checked_mul(1000)
        .and_then(|v| v.checked_add(f))
        .ok_or("Quantity is too large.".into())
}

fn printable_date(value: &str) -> String {
    crate::date::iso_to_dmy(value).unwrap_or_else(|| value.to_owned())
}

fn iso(value: &str) -> Result<String, String> {
    crate::date::parse_dmy_or_iso(value)
        .map(crate::date::format_iso)
        .ok_or("Use a valid DD/MM/YYYY date.".into())
}

fn text_field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> egui::Response {
    widgets::field(
        ui,
        label,
        value,
        FieldOptions {
            hint,
            ..Default::default()
        },
    )
}

fn date_field(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    picker: &mut widgets::DatePickerState,
    year: i32,
    salt: &str,
) {
    ui.label(
        RichText::new(label)
            .font(theme::type_scale::label_sm())
            .color(c::ON_SURFACE_VARIANT),
    );
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 48.0).max(80.0);
        ui.add_sized(
            [w, theme::density(ui.ctx()).field_height()],
            egui::TextEdit::singleline(value).hint_text("DD/MM/YYYY"),
        );
        let response = widgets::date_picker_trigger(ui, picker.is_open());
        let (min, max) = crate::date::financial_year_bounds(year);
        let selected = iso(value).unwrap_or_else(|_| min.clone());
        if response.clicked() {
            picker.open_for(&selected);
        }
        if let Some(picked) = picker.show(
            ui.ctx(),
            salt,
            response.rect,
            &selected,
            Some(&min),
            Some(&max),
        ) {
            *value = printable_date(&picked);
        }
    });
}

fn draw_reconciliation(ui: &mut Ui, result: Option<&StockReconciliation>, error: &str) {
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Stock reconciliation").font(theme::type_scale::title_md()));
            if let Some(data) = result {
                if data.discrepancies == 0 {
                    pill(ui, "Reconciled", c::SUCCESS_TEXT, c::SUCCESS_CONTAINER);
                } else {
                    pill(ui, "Needs review", c::ERROR, c::ERROR_CONTAINER);
                }
                ui.label(
                    RichText::new(format!("{} batches checked", data.batches))
                        .color(c::ON_SURFACE_VARIANT),
                );
            }
        });
        if !error.is_empty() {
            widgets::field_error(ui, error);
        }
        if let Some(data) = result {
            if data.discrepancies == 0 {
                theme::muted_ui(ui, "Batch quantities match the recorded movements.");
            } else {
                ui.colored_label(c::ERROR,format!("{} batch balances do not reconcile. Adjustments to affected batches are blocked.",data.discrepancies));
                ui.collapsing("Review discrepancies", |ui| {
                    for row in &data.examples {
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · {}",
                                row.product,
                                row.batch,
                                printable_date(&row.expiry)
                            ))
                            .strong(),
                        );
                        ui.label(format!(
                            "Batch #{}: on hand {} / free {} · ledger {} / free {}",
                            row.batch_id,
                            qty(row.actual_quantity),
                            qty(row.actual_free),
                            qty(row.ledger_quantity),
                            qty(row.ledger_free)
                        ));
                    }
                    if data.discrepancies > data.examples.len() as i64 {
                        theme::muted_ui(ui, "Showing the first 50 affected batches.");
                    }
                });
            }
        }
    });
}

fn fetch_register(app: &AsterApp, state: &mut Register) {
    state.loaded = true;
    state.selected = None;
    match app
        .db
        .as_ref()
        .ok_or("Database unavailable.".to_owned())
        .and_then(|db| db.stock_movement_page(app.selected_year, &state.query))
    {
        Ok(data) => {
            state.data = data;
            state.error.clear();
        }
        Err(error) => {
            state.data = Default::default();
            state.error = error;
        }
    }
}

fn apply_filter(state: &mut Register, history: bool) -> Result<(), String> {
    let from = if state.from.trim().is_empty() {
        String::new()
    } else {
        iso(&state.from)?
    };
    let to = if state.to.trim().is_empty() {
        String::new()
    } else {
        iso(&state.to)?
    };
    if !from.is_empty() && !to.is_empty() && from > to {
        return Err("Start date cannot follow end date.".into());
    }
    state.query = MovementFilter {
        search: state.search.clone(),
        kind: if history {
            "Adjustments".into()
        } else if state.kind == 0 {
            String::new()
        } else {
            KINDS[state.kind].into()
        },
        from,
        to,
        batch_id: state.batch.as_ref().map(|v| v.0),
        page: 0,
    };
    state.loaded = false;
    Ok(())
}

fn metric(ui: &mut Ui, label: &str, value: i64, tone: egui::Color32) {
    card(ui, |ui| {
        ui.label(
            RichText::new(label)
                .font(theme::type_scale::body_sm())
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.label(
            RichText::new(value.to_string())
                .font(theme::type_scale::headline_lg())
                .color(tone),
        );
    });
}

fn draw_register(
    ui: &mut Ui,
    app: &AsterApp,
    state: &mut Register,
    history: bool,
) -> Option<StockMovement> {
    if !state.loaded {
        if history && state.query.kind.is_empty() {
            state.query.kind = "Adjustments".into();
        }
        fetch_register(app, state);
    }
    let salt = if history {
        "stock_adjustment_history"
    } else {
        "stock_movement_register"
    };
    ui.push_id(salt, |ui| {
        ui.columns(3, |cols| {
            metric(
                &mut cols[0],
                "Matching entries",
                state.data.total,
                c::PRIMARY,
            );
            metric(
                &mut cols[1],
                "Stock-in entries",
                state.data.inward,
                c::SUCCESS_TEXT,
            );
            metric(
                &mut cols[2],
                "Stock-out entries",
                state.data.outward,
                c::ERROR,
            );
        });
        ui.add_space(theme::density(ui.ctx()).gap());
        let mut apply = false;
        let mut reset = false;
        card(ui, |ui| {
            heading(
                ui,
                if history {
                    "Adjustment register"
                } else {
                    "Movement register"
                },
                "Filter by product, batch, source document or transaction date.",
            );
            ui.add_space(8.0);
            let mut filters = |ui: &mut Ui| {
                let response = text_field(
                    ui,
                    "Search",
                    &mut state.search,
                    "Product, batch, document or reason",
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    apply = true;
                }
                if !history {
                    ui.label(
                        RichText::new("Movement type")
                            .font(theme::type_scale::label_sm())
                            .color(c::ON_SURFACE_VARIANT),
                    );
                    egui::ComboBox::from_id_salt("kind")
                        .width(ui.available_width().max(100.0))
                        .selected_text(KINDS[state.kind])
                        .show_ui(ui, |ui| {
                            for (i, label) in KINDS.iter().enumerate() {
                                ui.selectable_value(&mut state.kind, i, *label);
                            }
                        });
                }
            };
            if ui.available_width() >= 650.0 {
                ui.columns(2, |cols| {
                    filters(&mut cols[0]);
                    text_field(
                        &mut cols[1],
                        "From date (optional)",
                        &mut state.from,
                        "DD/MM/YYYY",
                    );
                    text_field(
                        &mut cols[1],
                        "To date (optional)",
                        &mut state.to,
                        "DD/MM/YYYY",
                    );
                });
            } else {
                filters(ui);
                ui.columns(2, |cols| {
                    text_field(&mut cols[0], "From date", &mut state.from, "DD/MM/YYYY");
                    text_field(&mut cols[1], "To date", &mut state.to, "DD/MM/YYYY");
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                apply |= widgets::button_primary(ui, "Apply filters").clicked();
                reset = ui.add(widgets::button_secondary(ui, "Clear")).clicked();
                if let Some((_, name)) = &state.batch {
                    pill(
                        ui,
                        &format!("Batch: {name}"),
                        c::PRIMARY,
                        c::PRIMARY_CONTAINER,
                    );
                    if ui.small_button("Remove batch filter").clicked() {
                        state.batch = None;
                        apply = true;
                    }
                }
            });
            if !state.error.is_empty() {
                widgets::field_error(ui, &state.error);
            }
        });
        if reset {
            *state = Register::default();
            apply = true;
        }
        if apply {
            match apply_filter(state, history) {
                Ok(()) => fetch_register(app, state),
                Err(error) => state.error = error,
            }
        }
        ui.add_space(theme::density(ui.ctx()).gap());
        let mut selected = state.selected;
        card(ui, |ui| {
            if state.data.rows.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new("No movements found").font(theme::type_scale::title_md()));
                theme::muted_ui(
                    ui,
                    "Try another search or date range. Posted transactions will appear here.",
                );
                ui.add_space(20.0);
                return;
            }
            let widths = [94.0, 184.0, 104.0, 146.0, 84.0, 84.0, 142.0, 58.0];
            let headers = [
                "Date", "Product", "Batch", "Movement", "Paid qty", "Free qty", "Document", "",
            ];
            ScrollArea::horizontal()
                .id_salt("horizontal")
                .show(ui, |ui| {
                    ui.set_width(widths.iter().sum::<f32>() + 8.0 * 7.0);
                    egui::Frame::new()
                        .fill(c::SURFACE_CONTAINER_LOW)
                        .inner_margin(egui::Margin::symmetric(0, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for (header, width) in headers.into_iter().zip(widths) {
                                    ui.add_sized(
                                        [width, 22.0],
                                        egui::Label::new(
                                            RichText::new(header)
                                                .font(theme::type_scale::label_sm())
                                                .color(c::ON_SURFACE_VARIANT),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                        });
                    ScrollArea::vertical()
                        .id_salt("rows")
                        .max_height(360.0)
                        .show(ui, |ui| {
                            for row in &state.data.rows {
                                let fill = if selected == Some(row.id) {
                                    c::PRIMARY_CONTAINER
                                } else {
                                    c::SURFACE
                                };
                                egui::Frame::new()
                                    .fill(fill)
                                    .inner_margin(egui::Margin::symmetric(0, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let values = [
                                                printable_date(&row.date),
                                                row.product.clone(),
                                                row.batch.clone(),
                                                row.kind.clone(),
                                                signed(row.quantity),
                                                signed(row.free),
                                                row.document.clone(),
                                            ];
                                            for (i, (value, width)) in
                                                values.into_iter().zip(widths).enumerate()
                                            {
                                                let tone = match i {
                                                    4 if row.quantity < 0 => c::ERROR,
                                                    4 if row.quantity > 0 => c::SUCCESS_TEXT,
                                                    5 if row.free < 0 => c::ERROR,
                                                    5 if row.free > 0 => c::SUCCESS_TEXT,
                                                    _ => c::ON_SURFACE,
                                                };
                                                let text = RichText::new(value.clone())
                                                    .font(if i == 4 || i == 5 {
                                                        theme::type_scale::mono_md()
                                                    } else {
                                                        theme::type_scale::body_sm()
                                                    })
                                                    .color(tone);
                                                if i == 4 || i == 5 {
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(width, 28.0),
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.add(
                                                                egui::Label::new(text).truncate(),
                                                            )
                                                            .on_hover_text(value);
                                                        },
                                                    );
                                                } else {
                                                    ui.add_sized(
                                                        [width, 28.0],
                                                        egui::Label::new(text).truncate(),
                                                    )
                                                    .on_hover_text(value);
                                                }
                                            }
                                            if ui
                                                .add_sized(
                                                    [58.0, 28.0],
                                                    egui::Button::new(
                                                        if selected == Some(row.id) {
                                                            "Close"
                                                        } else {
                                                            "View"
                                                        },
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                selected = if selected == Some(row.id) {
                                                    None
                                                } else {
                                                    Some(row.id)
                                                };
                                            }
                                        });
                                    });
                                ui.separator();
                            }
                        });
                });
        });
        state.selected = selected;
        ui.horizontal_wrapped(|ui| {
            let first = if state.data.total > 0 {
                state.query.page * MOVEMENT_PAGE_SIZE + 1
            } else {
                0
            };
            let last = (state.query.page * MOVEMENT_PAGE_SIZE + state.data.rows.len() as i64)
                .min(state.data.total);
            ui.label(
                RichText::new(format!("{first}–{last} of {}", state.data.total))
                    .color(c::ON_SURFACE_VARIANT),
            );
            if ui
                .add_enabled(
                    state.query.page > 0,
                    widgets::button_secondary(ui, "Previous"),
                )
                .clicked()
            {
                state.query.page -= 1;
                state.loaded = false;
            }
            if ui
                .add_enabled(
                    last < state.data.total,
                    widgets::button_secondary(ui, "Next"),
                )
                .clicked()
            {
                state.query.page += 1;
                state.loaded = false;
            }
        });
        let mut reverse = None;
        if let Some(row) = state
            .data
            .rows
            .iter()
            .find(|r| Some(r.id) == state.selected)
            .cloned()
        {
            theme::page_fade_in(
                ui,
                if history {
                    "adjustment_details"
                } else {
                    "movement_details"
                },
                |ui| {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            heading(
                                ui,
                                &row.document,
                                &format!("{} · {}", row.product, row.batch),
                            );
                            if row.reversed {
                                pill(ui, "Reversed", c::ERROR, c::ERROR_CONTAINER);
                            }
                            if let Some(id) = row.reversal_of {
                                pill(
                                    ui,
                                    &format!("Reverses ADJ-{id}"),
                                    c::PRIMARY,
                                    c::PRIMARY_CONTAINER,
                                );
                            }
                        });
                        ui.label(format!(
                            "{} · {} · Expiry {} · {}",
                            row.kind,
                            printable_date(&row.date),
                            printable_date(&row.expiry),
                            row.unit
                        ));
                        ui.label(format!(
                            "Paid quantity {}  |  Free quantity {}",
                            signed(row.quantity),
                            signed(row.free)
                        ));
                        if let (Some(b), Some(f), Some(a), Some(af)) = (
                            row.before_quantity,
                            row.before_free,
                            row.after_quantity,
                            row.after_free,
                        ) {
                            ui.label(format!(
                                "Paid: {} → {}  ·  Free: {} → {}",
                                qty(b),
                                qty(a),
                                qty(f),
                                qty(af)
                            ));
                        }
                        if !row.reason.is_empty() {
                            ui.label(format!("Reason: {}", row.reason));
                        }
                        if !row.notes.is_empty() {
                            ui.label(&row.notes);
                        }
                        if !row.actor.is_empty() {
                            theme::muted_ui(ui, &format!("Recorded by {}", row.actor));
                        }
                        theme::muted_ui(
                            ui,
                            &format!(
                                "Logged at {} (UTC){}",
                                row.recorded_at,
                                if row.date_from_log {
                                    " · date from log, source document unavailable"
                                } else {
                                    ""
                                }
                            ),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(widgets::button_secondary(ui, "Filter this batch"))
                                .clicked()
                            {
                                state.batch = Some((row.batch_id, row.batch.clone()));
                                let _ = apply_filter(state, history);
                            }
                            if row.adjustment_id.is_some()
                                && row.reversal_of.is_none()
                                && !row.reversed
                            {
                                if ui
                                    .add(widgets::button_secondary(ui, "Reverse adjustment"))
                                    .clicked()
                                {
                                    reverse = Some(row.clone());
                                }
                            }
                        });
                    });
                },
            );
        }
        reverse
    })
    .inner
}

fn prepare(form: &Form, year: i32) -> Result<AdjustmentDraft, String> {
    let b = form.selected.as_ref().ok_or("Choose a product batch.")?;
    let date = iso(&form.date)?;
    if !crate::date::in_financial_year(&date, year) {
        return Err("Date is outside the selected financial year.".into());
    }
    if form.notes.trim().is_empty() {
        return Err("Enter an audit note explaining the adjustment.".into());
    }
    let reason = ADJUSTMENT_REASONS[form.reason];
    if form.inward && ["Damage", "Expired", "Missing"].contains(&reason) {
        return Err("This reason requires stock removal.".into());
    }
    if !form.inward && reason == "Found stock" {
        return Err("Found stock requires stock addition.".into());
    }
    let quantity = parse_quantity(&form.quantity)?;
    let free = parse_quantity(&form.free)?;
    if quantity == 0 && free == 0 {
        return Err("Enter at least one non-zero quantity.".into());
    }
    let sign = if form.inward { 1 } else { -1 };
    let quantity = quantity * sign;
    let free = free * sign;
    if b.quantity_milli.checked_add(quantity).is_none_or(|v| v < 0)
        || b.free_quantity_milli
            .checked_add(free)
            .is_none_or(|v| v < 0)
    {
        return Err("Adjustment exceeds stock available or quantity limit.".into());
    }
    Ok(AdjustmentDraft {
        batch_id: b.batch_id.ok_or("Choose an existing batch.")?,
        date,
        reason: reason.into(),
        notes: form.notes.trim().into(),
        quantity,
        free,
        expected_quantity: b.quantity_milli,
        expected_free: b.free_quantity_milli,
    })
}

fn preview(ui: &mut Ui, d: &AdjustmentDraft) {
    egui::Frame::new()
        .fill(c::PRIMARY_CONTAINER)
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.label(
                RichText::new("Stock after posting")
                    .font(theme::type_scale::title_md())
                    .color(c::ON_PRIMARY_CONTAINER),
            );
            ui.columns(2, |cols| {
                cols[0].label("Paid quantity");
                cols[0].label(
                    RichText::new(format!(
                        "{} → {}",
                        qty(d.expected_quantity),
                        qty(d.expected_quantity + d.quantity)
                    ))
                    .font(theme::type_scale::headline_md()),
                );
                cols[0].label(RichText::new(signed(d.quantity)).color(if d.quantity < 0 {
                    c::ERROR
                } else {
                    c::SUCCESS_TEXT
                }));
                cols[1].label("Free quantity");
                cols[1].label(
                    RichText::new(format!(
                        "{} → {}",
                        qty(d.expected_free),
                        qty(d.expected_free + d.free)
                    ))
                    .font(theme::type_scale::headline_md()),
                );
                cols[1].label(RichText::new(signed(d.free)).color(if d.free < 0 {
                    c::ERROR
                } else {
                    c::SUCCESS_TEXT
                }));
            });
        });
}

fn draw_form(ui: &mut Ui, app: &mut AsterApp, form: &mut Form) -> bool {
    let mut posted = false;
    card(ui, |ui| {
        heading(
            ui,
            "New stock adjustment",
            "Correct physical stock for an existing batch. Purchases, invoices and GST are not changed.",
        );
        ui.add_space(8.0);
        if let Some(draft) = form.review.clone() {
            theme::page_fade_in(ui, "stock_adjustment_review", |ui| {
                let batch = form
                    .selected
                    .as_ref()
                    .map(|b| format!("{} · Batch {}", b.product_name, b.batch_no))
                    .unwrap_or_default();
                ui.label(RichText::new(batch).font(theme::type_scale::title_md()));
                ui.label(format!(
                    "{} · {}",
                    draft.reason,
                    printable_date(&draft.date)
                ));
                ui.label(&draft.notes);
                preview(ui, &draft);
                ui.add_space(8.0);
                theme::muted_ui(
                    ui,
                    "Confirm only after checking the physical stock. Corrections are permanently recorded.",
                );
                ui.horizontal_wrapped(|ui| {
                    if widgets::button_primary(ui, "Confirm and post adjustment").clicked() {
                        match app
                            .db
                            .as_ref()
                            .ok_or("Database unavailable.".to_owned())
                            .and_then(|db| {
                                db.post_stock_adjustment(
                                    app.selected_year,
                                    &draft,
                                    &app.current_user,
                                )
                            }) {
                            Ok(id) => {
                                app.notification_center
                                    .success_toast(format!("Adjustment ADJ-{id} posted."));
                                posted = true;
                            }
                            Err(error) => form.error = error,
                        }
                    }
                    if ui
                        .add(widgets::button_secondary(ui, "Edit adjustment"))
                        .clicked()
                    {
                        form.review = None;
                    }
                });
            });
        } else {
            let response = text_field(
                ui,
                "Find batch",
                &mut form.search,
                "Search product name, barcode or batch number",
            );
            let search = ui
                .add(widgets::button_secondary(ui, "Find batches"))
                .clicked()
                || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if search {
                form.selected = None;
                form.searched = true;
                form.error.clear();
                match app
                    .db
                    .as_ref()
                    .ok_or("Database unavailable.".to_owned())
                    .and_then(|db| db.stock_batches(app.selected_year, &form.search))
                {
                    Ok(rows) => {
                        form.matches = rows.into_iter().filter(|b| b.batch_id.is_some()).collect()
                    }
                    Err(error) => {
                        form.matches.clear();
                        form.error = error;
                    }
                }
            }
            if form.searched && form.selected.is_none() {
                if form.matches.is_empty() {
                    theme::muted_ui(ui, "No existing active batches found.");
                } else {
                    ui.label(
                        RichText::new(format!("{} matching batches", form.matches.len()))
                            .color(c::ON_SURFACE_VARIANT),
                    );
                    ScrollArea::vertical()
                        .id_salt("adjustment_batch_matches")
                        .max_height(180.0)
                        .show_rows(ui, 44.0, form.matches.len(), |ui, range| {
                            for batch in &form.matches[range] {
                                let text = format!(
                                    "{} · {}\nExpiry {}  |  Paid {}  ·  Free {}",
                                    batch.product_name,
                                    batch.batch_no,
                                    printable_date(&batch.expiry_date),
                                    qty(batch.quantity_milli),
                                    qty(batch.free_quantity_milli)
                                );
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 44.0],
                                        egui::Button::new(text),
                                    )
                                    .clicked()
                                {
                                    form.selected = Some(batch.clone());
                                    form.error.clear();
                                }
                            }
                        });
                }
            }
            if let Some(batch) = form.selected.clone() {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(c::SURFACE_CONTAINER_LOW)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&batch.product_name)
                                    .font(theme::type_scale::title_md()),
                            );
                            if ui
                                .add(widgets::button_secondary(ui, "Change batch"))
                                .clicked()
                            {
                                form.selected = None;
                            }
                        });
                        ui.label(format!(
                            "Batch {} · Expiry {} · {}",
                            batch.batch_no,
                            printable_date(&batch.expiry_date),
                            batch.unit_name
                        ));
                        ui.label(format!(
                            "Current paid stock: {} · Free stock: {}",
                            qty(batch.quantity_milli),
                            qty(batch.free_quantity_milli)
                        ));
                    });
                ui.add_space(8.0);
                widgets::segmented_value(
                    ui,
                    &mut form.inward,
                    &[(false, "Remove stock"), (true, "Add stock")],
                    (ui.available_width() / 2.0 - 8.0).clamp(112.0, 170.0),
                    c::SURFACE_CONTAINER_LOW,
                    "adjustment_direction",
                );
                ui.columns(2, |cols| {
                    date_field(
                        &mut cols[0],
                        "Adjustment date",
                        &mut form.date,
                        &mut form.picker,
                        app.selected_year,
                        "stock_adjustment_picker",
                    );
                    cols[1].label(
                        RichText::new("Reason")
                            .font(theme::type_scale::label_sm())
                            .color(c::ON_SURFACE_VARIANT),
                    );
                    egui::ComboBox::from_id_salt("adjustment_reason")
                        .width(cols[1].available_width())
                        .selected_text(ADJUSTMENT_REASONS[form.reason])
                        .show_ui(&mut cols[1], |ui| {
                            for (i, reason) in ADJUSTMENT_REASONS.iter().enumerate() {
                                let allowed = if form.inward {
                                    !["Damage", "Expired", "Missing"].contains(reason)
                                } else {
                                    *reason != "Found stock"
                                };
                                ui.add_enabled_ui(allowed, |ui| {
                                    ui.selectable_value(&mut form.reason, i, *reason)
                                });
                            }
                        });
                });
                ui.columns(2, |cols| {
                    text_field(&mut cols[0], "Paid quantity", &mut form.quantity, "0.000");
                    text_field(&mut cols[1], "Free quantity", &mut form.free, "0.000");
                });
                ui.label(
                    RichText::new("Audit note (required)")
                        .font(theme::type_scale::label_sm())
                        .color(c::ON_SURFACE_VARIANT),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut form.notes)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2)
                        .hint_text("What happened? Include a stock-count or disposal reference."),
                );
                match prepare(form, app.selected_year) {
                    Ok(draft) => {
                        preview(ui, &draft);
                        if widgets::button_primary(ui, "Review adjustment").clicked() {
                            form.review = Some(draft);
                            form.error.clear();
                        }
                    }
                    Err(message) => {
                        theme::muted_ui(ui, &message);
                        ui.add_enabled_ui(false, |ui| {
                            widgets::button_primary(ui, "Review adjustment")
                        });
                    }
                }
            }
        }
        if !form.error.is_empty() {
            widgets::field_error(ui, &form.error);
        }
    });
    if posted {
        *form = Form {
            date: app.date_text.clone(),
            ..Default::default()
        };
    }
    posted
}

enum ReversalAction {
    None,
    Cancel,
    Posted,
}
fn draw_reversal(ui: &mut Ui, app: &mut AsterApp, state: &mut Reversal) -> ReversalAction {
    let mut action = ReversalAction::None;
    theme::page_fade_in(ui, "stock_reversal", |ui| {
        card(ui, |ui| {
            heading(
                ui,
                "Reverse stock adjustment",
                &format!(
                    "{} · {} · {}",
                    state.movement.document, state.movement.product, state.movement.batch
                ),
            );
            ui.colored_label(c::WARNING,"Reverse only an incorrectly posted adjustment. This creates a new compensating entry.");
            date_field(
                ui,
                "Reversal date",
                &mut state.date,
                &mut state.picker,
                app.selected_year,
                "stock_reversal_picker",
            );
            text_field(
                ui,
                "Reversal reason",
                &mut state.notes,
                "Explain why the original adjustment was incorrect",
            );
            let (Some(qty_delta), Some(free_delta)) = (
                state.movement.quantity.checked_neg(),
                state.movement.free.checked_neg(),
            ) else {
                widgets::field_error(ui, "The original quantity is outside the supported range.");
                if ui.add(widgets::button_secondary(ui, "Cancel")).clicked() {
                    action = ReversalAction::Cancel;
                }
                return;
            };
            let draft = AdjustmentDraft {
                batch_id: state.movement.batch_id,
                date: iso(&state.date).unwrap_or_default(),
                reason: "Reversal".into(),
                notes: state.notes.clone(),
                quantity: qty_delta,
                free: free_delta,
                expected_quantity: state.batch.quantity_milli,
                expected_free: state.batch.free_quantity_milli,
            };
            let fits = draft
                .expected_quantity
                .checked_add(qty_delta)
                .is_some_and(|v| v >= 0)
                && draft
                    .expected_free
                    .checked_add(free_delta)
                    .is_some_and(|v| v >= 0);
            if fits {
                preview(ui, &draft);
            } else {
                widgets::field_error(
                    ui,
                    "There is insufficient current stock to reverse this entry.",
                );
            }
            let valid = fits
                && !state.notes.trim().is_empty()
                && crate::date::in_financial_year(&draft.date, app.selected_year)
                && draft.date >= state.movement.date;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(valid, |ui| widgets::button_warning(ui, "Confirm reversal"))
                    .inner
                    .clicked()
                {
                    match app
                        .db
                        .as_ref()
                        .ok_or("Database unavailable.".to_owned())
                        .and_then(|db| {
                            db.reverse_stock_adjustment(
                                app.selected_year,
                                state.movement.adjustment_id.unwrap_or(0),
                                &draft.date,
                                &draft.notes,
                                &app.current_user,
                                draft.expected_quantity,
                                draft.expected_free,
                            )
                        }) {
                        Ok(id) => {
                            app.notification_center
                                .success_toast(format!("Reversal ADJ-{id} posted."));
                            action = ReversalAction::Posted;
                        }
                        Err(error) => state.error = error,
                    }
                }
                if ui.add(widgets::button_secondary(ui, "Cancel")).clicked() {
                    action = ReversalAction::Cancel;
                }
            });
            if !state.error.is_empty() {
                widgets::field_error(ui, &state.error);
            }
        });
    });
    action
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture_app() -> AsterApp {
        AsterApp {
            db: None,
            notification_center: Default::default(),
            stage: crate::app::Stage::Main,
            background: None,
            background_error: None,
            financial_years: vec![2040],
            selected_year: 2040,
            date_text: "02/04/2040".into(),
            username: String::new(),
            password: String::new(),
            confirm_password: String::new(),
            current_user: "tester".into(),
            message: String::new(),
            workspace_page: crate::screens::WorkspacePage::Stock,
            open_pages: vec![crate::screens::WorkspacePage::Stock],
            sidebar_collapsed: false,
            display_name: String::new(),
            profile_email: String::new(),
            profile_message: String::new(),
            updater: Default::default(),
            invoice_export: Default::default(),
            pdf_viewer: Default::default(),
            document_viewer: Default::default(),
            current_password: String::new(),
            new_password: String::new(),
            confirm_new_password: String::new(),
            preferences: Default::default(),
            pending_center: 0,
            layout_ready: false,
            logo: None,
        }
    }
    fn sample_form() -> Form {
        Form {
            selected: Some(StockBatchRecord {
                product_id: 1,
                product_name: "Test medicine".into(),
                brand_name: "".into(),
                unit_name: "Box".into(),
                reorder_level: 1.0,
                batch_id: Some(1),
                batch_no: "BATCH-ABC-001".into(),
                expiry_date: "2040-12-01".into(),
                quantity_milli: 10000,
                free_quantity_milli: 2000,
                purchase_rate_paise: 10000,
                sale_rate_paise: 15000,
                mrp_paise: 20000,
            }),
            date: "02/04/2040".into(),
            quantity: "3.25".into(),
            free: "0.5".into(),
            notes: "Damaged cartons counted and removed".into(),
            reason: 2,
            ..Default::default()
        }
    }
    #[test]
    fn adjustment_review_validation_and_responsive_layout() {
        let mut form = sample_form();
        let draft = prepare(&form, 2040).unwrap();
        assert_eq!((draft.quantity, draft.free), (-3250, -500));
        form.quantity = "10.001".into();
        assert!(prepare(&form, 2040).is_err());
        form.quantity = "3.25".into();
        form.inward = true;
        assert!(prepare(&form, 2040).is_err());
        form.inward = false;
        form.date = "31/03/2040".into();
        assert!(prepare(&form, 2040).is_err());
        form.date = "02/04/2040".into();
        for width in [440.0, 800.0] {
            let ctx = egui::Context::default();
            theme::set_light_theme(&ctx);
            let mut app = fixture_app();
            let mut form = sample_form();
            for reviewed in [false, true] {
                form.review = if reviewed {
                    Some(prepare(&form, 2040).unwrap())
                } else {
                    None
                };
                for _ in 0..3 {
                    let mut right = 0.0;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 900.0),
                            )),
                            ..Default::default()
                        },
                        |ui| {
                            ui.set_max_width(width - 16.0);
                            draw_form(ui, &mut app, &mut form);
                            right = ui.min_rect().right();
                        },
                    );
                    output.textures_delta.clear();
                    assert!(
                        right <= width + 1.0,
                        "form overflow at width {width}, review={reviewed}: {right}"
                    );
                }
            }
        }
    }
    #[test]
    fn quantity_input_uses_exact_milli_units() {
        assert_eq!(parse_quantity("1.125"), Ok(1125));
        assert_eq!(parse_quantity(".250"), Ok(250));
        assert_eq!(parse_quantity(""), Ok(0));
        for input in ["-1", "1.0001", "1e3", "abc", "999999999999999999999"] {
            assert!(parse_quantity(input).is_err());
        }
        assert_eq!(qty(1125), "1.125");
        assert_eq!(signed(-250), "−0.25");
    }
}
