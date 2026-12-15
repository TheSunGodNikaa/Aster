use crate::theme::color as c;
use crate::{
    app::AsterApp,
    database::{CustomerRecord, is_valid_state_code, state_name, validate_gstin_state},
};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Id, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};
use std::sync::Arc;

// ───────────────────────────── Palette ─────────────────────────────
/// Soft background / foreground pairs used for customer initials.
const AVATARS: [(Color32, Color32); 6] = [
    (c::PRIMARY_CONTAINER, c::PRIMARY),
    (c::SUCCESS_CONTAINER, c::SUCCESS_TEXT),
    (c::WARNING_CONTAINER, c::WARNING),
    (c::INFO_CONTAINER, c::INFO_TEXT),
    (c::PINK_CONTAINER, c::PINK_TEXT),
    (c::CYAN_CONTAINER, c::CYAN_TEXT),
];

// ───────────────────────────── Data ─────────────────────────────
#[derive(Clone, PartialEq)]
struct Form {
    id: Option<i64>,
    name: String,
    phone: String,
    email: String,
    gstin: String,
    drug_license: String,
    address_line1: String,
    address_line2: String,
    city: String,
    state: String,
    state_code: String,
    pincode: String,
    credit_limit: String,
    opening_balance: String,
    active: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            id: None,
            name: String::new(),
            phone: String::new(),
            email: String::new(),
            gstin: String::new(),
            drug_license: String::new(),
            address_line1: String::new(),
            address_line2: String::new(),
            city: String::new(),
            state: String::new(),
            state_code: String::new(),
            pincode: String::new(),
            credit_limit: String::new(),
            opening_balance: String::new(),
            // A brand-new customer should start out active.
            active: true,
        }
    }
}

impl Form {
    fn from_record(c: &CustomerRecord) -> Self {
        Self {
            id: Some(c.id),
            name: c.name.clone(),
            phone: c.phone.clone(),
            email: c.email.clone(),
            gstin: c.gstin.clone(),
            drug_license: c.drug_license.clone(),
            address_line1: c.address_line1.clone(),
            address_line2: c.address_line2.clone(),
            city: c.city.clone(),
            state: c.state.clone(),
            state_code: c.state_code.clone(),
            pincode: c.pincode.clone(),
            credit_limit: format!("{:.2}", c.credit_limit_paise as f64 / 100.0),
            opening_balance: format!("{:.2}", c.opening_balance_paise as f64 / 100.0),
            active: c.active,
        }
    }

    fn to_record(&self) -> Result<CustomerRecord, String> {
        if self.name.trim().is_empty() {
            return Err("Customer name is required.".into());
        }
        if !is_valid_state_code(&self.state_code) {
            return Err("Select a valid customer state.".into());
        }
        if state_name(&self.state_code) != Some(self.state.trim()) {
            return Err(
                "Customer state name and state code do not match. Select the state again.".into(),
            );
        }
        validate_gstin_state(&self.gstin, &self.state_code, "Customer", false)?;
        let money = |raw: &str, label: &str, nonnegative: bool| -> Result<i64, String> {
            let n = if raw.trim().is_empty() {
                0.0
            } else {
                raw.trim()
                    .replace(',', "")
                    .parse::<f64>()
                    .map_err(|_| format!("Enter a valid {label}."))?
            };
            if !n.is_finite() || n.abs() > (i64::MAX / 100) as f64 {
                return Err(format!("{label} is out of range."));
            }
            if nonnegative && n < 0.0 {
                return Err(format!("{label} cannot be negative."));
            }
            Ok((n * 100.0).round() as i64)
        };
        Ok(CustomerRecord {
            id: self.id.unwrap_or_default(),
            name: self.name.trim().into(),
            phone: self.phone.trim().into(),
            email: self.email.trim().into(),
            gstin: self.gstin.trim().to_uppercase(),
            drug_license: self.drug_license.trim().into(),
            address_line1: self.address_line1.trim().into(),
            address_line2: self.address_line2.trim().into(),
            city: self.city.trim().into(),
            state: self.state.trim().into(),
            state_code: self.state_code.trim().into(),
            pincode: self.pincode.trim().into(),
            credit_limit_paise: money(&self.credit_limit, "credit limit", true)?,
            opening_balance_paise: money(&self.opening_balance, "opening balance", false)?,
            active: self.active,
        })
    }
}

#[derive(Clone, Default)]
struct State {
    search: String,
    rows: Vec<CustomerRecord>,
    form: Form,
    /// The form as last loaded / saved, used to detect unsaved edits.
    baseline: Form,
    selected: Option<i64>,
    loaded: bool,
    show_inactive: bool,
    message: String,
    error: bool,
}

impl State {
    fn open_new(&mut self) {
        self.form = Form::default();
        self.baseline = self.form.clone();
        self.selected = None;
        self.message.clear();
        self.error = false;
    }

    fn open(&mut self, c: &CustomerRecord) {
        self.form = Form::from_record(c);
        self.baseline = self.form.clone();
        self.selected = Some(c.id);
        self.message.clear();
        self.error = false;
    }

    fn dirty(&self) -> bool {
        self.form != self.baseline
    }
}

// ───────────────────────────── Entry point ─────────────────────────────
pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    crate::theme::page_fade_in(ui, "customer_master", |ui| {
        let key = Id::unique(("customer-master", app.selected_year));
        let mut s = ui
            .ctx()
            .data_mut(|d| d.get_temp::<State>(key).unwrap_or_default());
        if !s.loaded {
            reload(&mut s, app);
        }
        ui.scope(|ui| {
            apply_theme(ui);
            page(ui, &mut s, app);
        });
        ui.ctx().data_mut(|d| d.insert_temp(key, s));
    });
}

/// Local style tweaks so every widget on this page shares one look.
fn apply_theme(ui: &mut egui::Ui) {
    let style = ui.style_mut();
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(14.0, 7.0);

    let v = &mut style.visuals;
    v.extreme_bg_color = c::SURFACE; // text-edit background
    v.selection.bg_fill = c::PRIMARY_CONTAINER;
    v.selection.stroke = Stroke::new(1.5_f32, c::PRIMARY);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c::OUTLINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c::PRIMARY_SOFT);
    v.widgets.inactive.corner_radius = 8.0.into();
    v.widgets.hovered.corner_radius = 8.0.into();
    v.widgets.active.corner_radius = 8.0.into();
    v.widgets.inactive.expansion = 0.0;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.expansion = 0.0;
}

fn page(ui: &mut egui::Ui, s: &mut State, app: &AsterApp) {
    let min_h = ui.available_height().max(360.0);
    ui.set_min_height(min_h);

    // ── Page heading ──
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("MASTERS  /  ACCOUNTS RECEIVABLE")
                    .font(crate::theme::body(11.0))
                    .family(crate::theme::label_family())
                    .color(c::PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Customer Master")
                    .font(crate::theme::body(26.0))
                    .family(crate::theme::display_family())
                    .color(c::ON_SURFACE),
            );
            ui.label(
                RichText::new("Maintain customer profiles, tax identity and credit terms.")
                    .font(crate::theme::body(12.5))
                    .color(c::ON_SURFACE_VARIANT),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, "+  New customer", Kind::Primary).clicked() {
                s.open_new();
            }
            if crate::theme::refresh_button(ui, "customer_refresh", "Refresh").clicked() {
                reload(s, app);
            }
        });
    });
    ui.add_space(12.0);

    // ── Summary cards (equal widths, measured once) ──
    let active = s.rows.iter().filter(|c| c.active).count();
    let inactive = s.rows.len().saturating_sub(active);
    let gap = 10.0;
    let card_w = ((ui.available_width() - gap * 2.0) / 3.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        stat_card(
            ui,
            card_w,
            "TOTAL CUSTOMERS",
            s.rows.len().to_string(),
            "Across this financial year",
            c::PRIMARY,
        );
        stat_card(
            ui,
            card_w,
            "ACTIVE ACCOUNTS",
            active.to_string(),
            "Available for transactions",
            c::SUCCESS_TEXT,
        );
        stat_card(
            ui,
            card_w,
            "INACTIVE ACCOUNTS",
            inactive.to_string(),
            "Archived from selection",
            c::WARNING,
        );
    });
    ui.add_space(12.0);

    // ── Work area: directory on the left, editor on the right ──
    let available = ui.available_width();
    let editor_w = (available * 0.42).clamp(370.0, 455.0).min(available * 0.49);
    let col_gap = 14.0;
    let list_w = (available - editor_w - col_gap).max(250.0);
    let mut body_h = ui.available_height() - 4.0;
    if !body_h.is_finite() {
        body_h = 600.0;
    }
    let body_h = body_h.max(260.0);

    ui.allocate_ui_with_layout(
        vec2(available, body_h),
        Layout::left_to_right(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(vec2(list_w, body_h), Layout::top_down(Align::Min), |ui| {
                directory(ui, s, app)
            });
            ui.add_space(col_gap);
            ui.allocate_ui_with_layout(
                vec2(editor_w, body_h),
                Layout::top_down(Align::Min),
                |ui| editor(ui, s, app),
            );
        },
    );
}

// ───────────────────────────── Directory (left) ─────────────────────────────
fn directory(ui: &mut egui::Ui, s: &mut State, app: &AsterApp) {
    card(14.0).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Customer directory")
                    .font(crate::theme::body(16.0))
                    .family(crate::theme::heading_family())
                    .color(c::ON_SURFACE),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                pill(
                    ui,
                    format!("{} shown", visible_count(s)),
                    c::PRIMARY_CONTAINER,
                    c::PRIMARY,
                );
            });
        });
        ui.add_space(4.0);

        // Search box
        let search_id = Id::unique("customer-master-search");
        let focused = ui.memory(|m| m.has_focus(search_id));
        egui::Frame::new()
            .fill(c::BACKGROUND)
            .stroke(Stroke::new(
                1.0_f32,
                if focused { c::PRIMARY } else { c::OUTLINE },
            ))
            .corner_radius(9.0)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_search_icon(ui.painter(), r.center(), c::ON_SURFACE_VARIANT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !s.search.is_empty()
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×")
                                            .font(crate::theme::body(17.0))
                                            .color(c::ON_SURFACE_VARIANT),
                                    )
                                    .frame(false),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                        {
                            s.search.clear();
                            reload(s, app);
                        }
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut s.search)
                                .id(search_id)
                                .frame(egui::Frame::NONE)
                                .hint_text("Search name, phone, GSTIN, city…")
                                .desired_width(f32::INFINITY),
                        );
                        if r.changed() {
                            reload(s, app);
                        }
                    });
                });
            });
        ui.add_space(2.0);

        // Filter chips
        ui.horizontal(|ui| {
            let active_n = s.rows.iter().filter(|c| c.active).count();
            let all_n = s.rows.len();
            egui::Frame::new()
                .fill(c::PRIMARY_CONTAINER)
                .corner_radius(9.0)
                .inner_margin(3.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if chip(ui, &format!("Active  {active_n}"), !s.show_inactive).clicked() {
                        s.show_inactive = false;
                    }
                    if chip(ui, &format!("All  {all_n}"), s.show_inactive).clicked() {
                        s.show_inactive = true;
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Click a row to edit")
                        .font(crate::theme::body(11.0))
                        .color(c::OUTLINE),
                );
            });
        });
        ui.add_space(4.0);

        list_header(ui);
        hairline(ui);

        let idx: Vec<usize> = s
            .rows
            .iter()
            .enumerate()
            .filter(|(_, c)| s.show_inactive || c.active)
            .map(|(i, _)| i)
            .collect();

        if idx.is_empty() {
            empty_state(ui, s);
            return;
        }

        let mut clicked: Option<usize> = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ScrollArea::vertical()
                .id_salt("customer-directory-scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_H, idx.len(), |ui, range| {
                    for i in range {
                        let c = &s.rows[idx[i]];
                        if customer_row(ui, c, s.selected == Some(c.id)).clicked() {
                            clicked = Some(idx[i]);
                        }
                    }
                });
        });
        if let Some(i) = clicked {
            let c = s.rows[i].clone();
            s.open(&c);
        }
    });
}

const ROW_H: f32 = 58.0;
const PAD: f32 = 12.0;
const AVATAR: f32 = 36.0;

/// Column geometry shared by the header and every row so they always line up.
struct Cols {
    text_x: f32,
    name_w: f32,
    city_x: f32,
    city_w: f32,
    show_city: bool,
    status_x: f32,
    status_w: f32,
}

impl Cols {
    fn new(w: f32) -> Self {
        let status_w = 70.0;
        let status_x = w - PAD - status_w;
        let show_city = w >= 470.0;
        let city_w = if show_city {
            (w * 0.24).clamp(90.0, 170.0)
        } else {
            0.0
        };
        let city_x = status_x - 14.0 - city_w;
        let text_x = PAD + AVATAR + 12.0;
        let right = if show_city { city_x } else { status_x };
        Self {
            text_x,
            name_w: (right - 14.0 - text_x).max(40.0),
            city_x,
            city_w,
            show_city,
            status_x,
            status_w,
        }
    }
}

fn list_header(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let c = Cols::new(r.width());
    let p = ui.painter();
    let font = FontId::proportional(10.0);
    p.text(
        pos2(r.left() + c.text_x, r.center().y),
        Align2::LEFT_CENTER,
        "CUSTOMER",
        font.clone(),
        c::ON_SURFACE_VARIANT,
    );
    if c.show_city {
        p.text(
            pos2(r.left() + c.city_x, r.center().y),
            Align2::LEFT_CENTER,
            "CITY",
            font.clone(),
            c::ON_SURFACE_VARIANT,
        );
    }
    p.text(
        pos2(r.left() + c.status_x + c.status_w / 2.0, r.center().y),
        Align2::CENTER_CENTER,
        "STATUS",
        font,
        c::ON_SURFACE_VARIANT,
    );
}

fn customer_row(ui: &mut egui::Ui, c: &CustomerRecord, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let cols = Cols::new(rect.width());
    let p = ui.painter();

    // Background + selection accent
    let inner = rect.shrink2(vec2(0.0, 1.0));
    if selected {
        p.rect_filled(inner, 9.0, c::PRIMARY_CONTAINER);
        p.rect_filled(
            Rect::from_min_size(
                pos2(rect.left(), rect.top() + 12.0),
                vec2(3.0, ROW_H - 24.0),
            ),
            2.0,
            c::PRIMARY,
        );
    } else if resp.hovered() {
        p.rect_filled(inner, 9.0, c::SURFACE_LOW);
    }

    // Avatar
    let av = Rect::from_center_size(
        pos2(rect.left() + PAD + AVATAR / 2.0, rect.center().y),
        Vec2::splat(AVATAR),
    );
    paint_avatar(p, av, &c.name);

    // Name + phone
    let name_col = if c.active {
        c::ON_SURFACE
    } else {
        c::ON_SURFACE_VARIANT
    };
    let g = text_galley(ui, &c.name, 14.0, name_col, cols.name_w);
    p.galley(
        pos2(rect.left() + cols.text_x, rect.top() + 11.0),
        g,
        name_col,
    );
    let (phone, phone_col) = if c.phone.is_empty() {
        ("No phone", c::OUTLINE)
    } else {
        (c.phone.as_str(), c::ON_SURFACE_VARIANT)
    };
    let g = text_galley(ui, phone, 11.5, phone_col, cols.name_w);
    p.galley(
        pos2(rect.left() + cols.text_x, rect.top() + 32.0),
        g,
        phone_col,
    );

    // City + GSTIN
    if cols.show_city {
        let (city, city_col) = if c.city.is_empty() {
            ("—", c::OUTLINE)
        } else {
            (c.city.as_str(), c::ON_SURFACE)
        };
        let g = text_galley(ui, city, 12.5, city_col, cols.city_w);
        p.galley(
            pos2(rect.left() + cols.city_x, rect.top() + 11.0),
            g,
            city_col,
        );
        let (gst, gst_col) = if c.gstin.is_empty() {
            ("No GSTIN", c::OUTLINE)
        } else {
            (c.gstin.as_str(), c::ON_SURFACE_VARIANT)
        };
        let g = text_galley(ui, gst, 10.5, gst_col, cols.city_w);
        p.galley(
            pos2(rect.left() + cols.city_x, rect.top() + 33.0),
            g,
            gst_col,
        );
    }

    // Status pill
    let pr = Rect::from_center_size(
        pos2(
            rect.left() + cols.status_x + cols.status_w / 2.0,
            rect.center().y,
        ),
        vec2(cols.status_w, 22.0),
    );
    let (bg, fg, txt) = if c.active {
        (c::SUCCESS_CONTAINER, c::SUCCESS_TEXT, "ACTIVE")
    } else {
        (c::ERROR_CONTAINER, c::ERROR, "INACTIVE")
    };
    p.rect_filled(pr, 11.0, bg);
    p.text(
        pr.center(),
        Align2::CENTER_CENTER,
        txt,
        FontId::proportional(9.5),
        fg,
    );

    resp
}

fn empty_state(ui: &mut egui::Ui, s: &State) {
    let (title, sub) = if !s.search.trim().is_empty() {
        (
            "No customers match your search",
            "Try a different name, phone, GSTIN or city.",
        )
    } else if !s.rows.is_empty() {
        (
            "No active customers",
            "Switch to “All” to see inactive accounts.",
        )
    } else {
        (
            "No customers yet",
            "Use the form on the right to add your first customer.",
        )
    };
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        ui.painter()
            .circle_filled(r.center(), 24.0, c::PRIMARY_CONTAINER);
        paint_search_icon(ui.painter(), r.center(), c::PRIMARY);
        ui.add_space(6.0);
        ui.label(
            RichText::new(title)
                .font(crate::theme::body(14.0))
                .strong()
                .color(c::ON_SURFACE),
        );
        ui.label(
            RichText::new(sub)
                .font(crate::theme::body(12.0))
                .color(c::ON_SURFACE_VARIANT),
        );
    });
}

// ───────────────────────────── Editor (right) ─────────────────────────────
fn editor(ui: &mut egui::Ui, s: &mut State, app: &AsterApp) {
    card(16.0).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let existing = s.form.id.is_some();
        let dirty = s.dirty();

        // Header: avatar, title, status
        ui.horizontal(|ui| {
            avatar(ui, &s.form.name, 40.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let reserve = if existing && dirty { 190.0 } else { 100.0 };
                ui.set_max_width((ui.available_width() - reserve).max(80.0));
                let name = s.form.name.trim();
                ui.add(
                    egui::Label::new(
                        RichText::new(if name.is_empty() {
                            "New customer"
                        } else {
                            name
                        })
                        .font(crate::theme::body(16.5))
                        .strong()
                        .color(c::ON_SURFACE),
                    )
                    .truncate(),
                );
                let sub = match s.form.id {
                    Some(id) => format!("Customer record  ·  ID {id}"),
                    None => "Fill in the details below".to_owned(),
                };
                ui.label(
                    RichText::new(sub)
                        .font(crate::theme::body(11.5))
                        .color(c::ON_SURFACE_VARIANT),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if existing {
                    let (bg, fg, t) = if s.form.active {
                        (c::SUCCESS_CONTAINER, c::SUCCESS_TEXT, "ACTIVE")
                    } else {
                        (c::ERROR_CONTAINER, c::ERROR, "INACTIVE")
                    };
                    pill(ui, t.into(), bg, fg);
                    if dirty {
                        pill(ui, "UNSAVED".into(), c::WARNING_CONTAINER, c::WARNING);
                    }
                } else {
                    pill(ui, "DRAFT".into(), c::PRIMARY_CONTAINER, c::PRIMARY);
                }
            });
        });
        ui.add_space(8.0);
        hairline(ui);
        ui.add_space(4.0);

        let footer_h = 58.0 + if s.message.is_empty() { 0.0 } else { 44.0 };
        ScrollArea::vertical()
            .id_salt("customer-editor-scroll")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - footer_h).max(150.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let name_invalid = s.error && s.form.name.trim().is_empty();

                section(ui, "BASIC INFORMATION", "Identity and primary contact");
                field_with(
                    ui,
                    "Customer / business name",
                    &mut s.form.name,
                    "e.g. Sri Lakshmi Medicals",
                    Opts {
                        required: true,
                        invalid: name_invalid,
                        ..Opts::default()
                    },
                );
                ui.columns(2, |c| {
                    field(
                        &mut c[0],
                        "Phone number",
                        &mut s.form.phone,
                        "10-digit mobile",
                    );
                    field(
                        &mut c[1],
                        "Email address",
                        &mut s.form.email,
                        "name@example.com",
                    );
                });

                section(ui, "TAX & LICENCE", "For invoicing and compliance");
                let g = s.form.gstin.trim().chars().count();
                let gst_note = format!("GSTIN has {g} of 15 characters");
                field_with(
                    ui,
                    "GSTIN",
                    &mut s.form.gstin,
                    "15-character GST identification number",
                    Opts {
                        note: (g > 0 && g != 15).then_some(gst_note.as_str()),
                        ..Opts::default()
                    },
                );
                field(
                    ui,
                    "Drug licence number",
                    &mut s.form.drug_license,
                    "Optional licence reference",
                );

                section(ui, "BILLING ADDRESS", "Customer location details");
                field(
                    ui,
                    "Address line 1",
                    &mut s.form.address_line1,
                    "Door no., street, area",
                );
                field(
                    ui,
                    "Address line 2",
                    &mut s.form.address_line2,
                    "Landmark / additional address",
                );
                ui.columns(2, |c| {
                    field(&mut c[0], "City / town", &mut s.form.city, "e.g. Cuddalore");
                    state_picker(&mut c[1], &mut s.form);
                });
                ui.columns(2, |c| {
                    state_code_display(&mut c[0], &s.form.state_code);
                    field(&mut c[1], "PIN code", &mut s.form.pincode, "6 digits");
                });

                section(
                    ui,
                    "CREDIT & OPENING BALANCE",
                    "Account setup for this financial year",
                );
                ui.columns(2, |c| {
                    field_with(
                        &mut c[0],
                        "Credit limit (₹)",
                        &mut s.form.credit_limit,
                        "0.00",
                        Opts {
                            right: true,
                            ..Opts::default()
                        },
                    );
                    field_with(
                        &mut c[1],
                        "Opening balance (₹)",
                        &mut s.form.opening_balance,
                        "0.00",
                        Opts {
                            right: true,
                            ..Opts::default()
                        },
                    );
                });
                if existing {
                    ui.add_space(2.0);
                    ui.checkbox(&mut s.form.active, "Customer account is active");
                }
                ui.add_space(6.0);
            });

        // Status banner
        if !s.message.is_empty() {
            ui.add_space(4.0);
            let (bg, fg) = if s.error {
                (c::ERROR_CONTAINER, c::ERROR)
            } else {
                (c::SUCCESS_CONTAINER, c::SUCCESS_TEXT)
            };
            let mut dismiss = false;
            egui::Frame::new()
                .fill(bg)
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").font(crate::theme::body(16.0)).color(fg),
                                )
                                .frame(false),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            dismiss = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0, fg);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&s.message)
                                        .font(crate::theme::body(12.5))
                                        .color(fg),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
            if dismiss {
                s.message.clear();
                s.error = false;
            }
        }

        // Footer actions
        ui.add_space(6.0);
        hairline(ui);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let label = if existing {
                "Save changes"
            } else {
                "Save customer"
            };
            if button(ui, label, Kind::Primary).clicked() {
                save(s, app);
            }
            if button(ui, "Clear", Kind::Secondary).clicked() {
                s.open_new();
            }
            if existing {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (label, kind) = if s.form.active {
                        ("Deactivate", Kind::Danger)
                    } else {
                        ("Activate", Kind::Secondary)
                    };
                    if button(ui, label, kind).clicked() {
                        toggle_active(s, app);
                    }
                });
            }
        });
    });
}

fn save(s: &mut State, app: &AsterApp) {
    let record = match s.form.to_record() {
        Ok(r) => r,
        Err(e) => {
            s.message = e;
            s.error = true;
            return;
        }
    };
    let result = app
        .db
        .as_ref()
        .ok_or_else(|| "Database is not open.".to_owned())
        .and_then(|db| db.save_customer(app.selected_year, s.form.id, &record));
    match result {
        Ok(()) => {
            reload(s, app);
            let found = s
                .rows
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(&record.name) && c.phone == record.phone)
                .cloned();
            match found {
                Some(c) => s.open(&c),
                None => s.baseline = s.form.clone(),
            }
            s.message = "Customer saved successfully.".into();
            s.error = false;
        }
        Err(e) => {
            s.message = e;
            s.error = true;
        }
    }
}

fn toggle_active(s: &mut State, app: &AsterApp) {
    let Some(id) = s.form.id else { return };
    let target = !s.form.active;
    let result = app
        .db
        .as_ref()
        .ok_or_else(|| "Database is not open.".to_owned())
        .and_then(|db| db.set_customer_active(app.selected_year, id, target));
    match result {
        Ok(()) => {
            s.form.active = target;
            s.baseline.active = target;
            reload(s, app);
            s.message = if target {
                "Customer activated."
            } else {
                "Customer deactivated."
            }
            .into();
            s.error = false;
        }
        Err(e) => {
            s.message = e;
            s.error = true;
        }
    }
}

// ───────────────────────────── Form widgets ─────────────────────────────
fn section(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(3.0, 13.0), Sense::hover());
        ui.painter().rect_filled(r, 2.0, c::PRIMARY);
        ui.label(
            RichText::new(title)
                .font(crate::theme::body(10.5))
                .strong()
                .color(c::ON_SURFACE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(subtitle)
                    .font(crate::theme::body(10.5))
                    .color(c::OUTLINE),
            );
        });
    });
    ui.add_space(2.0);
    hairline(ui);
    ui.add_space(4.0);
}

#[derive(Default)]
struct Opts<'a> {
    required: bool,
    invalid: bool,
    right: bool,
    note: Option<&'a str>,
}

fn state_picker(ui: &mut egui::Ui, form: &mut Form) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.label(
            RichText::new("State")
                .font(crate::theme::body(11.5))
                .strong()
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.label(
            RichText::new("*")
                .font(crate::theme::body(11.5))
                .color(c::ERROR),
        );
    });
    if crate::widgets::state_picker(ui, "aster_customer_state", &mut form.state_code) {
        form.state = state_name(&form.state_code).unwrap_or_default().to_owned();
    }
}

fn state_code_display(ui: &mut egui::Ui, code: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.label(
            RichText::new("GST state code")
                .font(crate::theme::body(11.5))
                .strong()
                .color(c::ON_SURFACE_VARIANT),
        );
    });
    let value = if is_valid_state_code(code) {
        code
    } else {
        "--"
    };
    let mut display = value.to_owned();
    ui.add_enabled(
        false,
        egui::TextEdit::singleline(&mut display)
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 7)),
    );
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    field_with(ui, label, value, hint, Opts::default());
}

fn field_with(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, o: Opts) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.label(
            RichText::new(label)
                .font(crate::theme::body(11.5))
                .strong()
                .color(c::ON_SURFACE_VARIANT),
        );
        if o.required {
            ui.label(
                RichText::new("*")
                    .font(crate::theme::body(11.5))
                    .color(c::ERROR),
            );
        }
    });
    ui.scope(|ui| {
        if o.invalid {
            let v = ui.visuals_mut();
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c::ERROR);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c::ERROR);
            v.selection.stroke = Stroke::new(1.5_f32, c::ERROR);
        }
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 7))
                .align(if o.right {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                }),
        );
    });
    if let Some(n) = o.note {
        ui.label(
            RichText::new(n)
                .font(crate::theme::body(11.0))
                .color(c::WARNING),
        );
    }
    ui.add_space(4.0);
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Primary,
    Secondary,
    Danger,
}

fn button(ui: &mut egui::Ui, label: &str, kind: Kind) -> egui::Response {
    ui.scope(|ui| {
        // (fill, hover fill, text, stroke, hover stroke)
        let (fill, hover, fg, stroke, hover_stroke) = match kind {
            Kind::Primary => (
                c::PRIMARY,
                c::PRIMARY_DEEP,
                c::SURFACE,
                Stroke::NONE,
                Stroke::NONE,
            ),
            Kind::Secondary => (
                c::SURFACE,
                c::PRIMARY_CONTAINER,
                c::ON_SURFACE,
                Stroke::new(1.0_f32, c::OUTLINE),
                Stroke::new(1.0_f32, c::PRIMARY_SOFT),
            ),
            Kind::Danger => (
                c::SURFACE,
                c::ERROR_CONTAINER,
                c::ERROR,
                Stroke::new(1.0_f32, c::ERROR_CONTAINER),
                Stroke::new(1.0_f32, c::ERROR),
            ),
        };
        // egui buttons paint with `weak_bg_fill`, not `bg_fill`.
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = fill;
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.active.weak_bg_fill = hover;
        v.widgets.inactive.bg_stroke = stroke;
        v.widgets.hovered.bg_stroke = hover_stroke;
        v.widgets.active.bg_stroke = hover_stroke;
        ui.add(
            egui::Button::new(
                RichText::new(label)
                    .font(crate::theme::body(13.0))
                    .strong()
                    .color(fg),
            )
            .min_size(vec2(0.0, 34.0))
            .corner_radius(8.0),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

fn chip(ui: &mut egui::Ui, text: &str, on: bool) -> egui::Response {
    let (fill, fg) = if on {
        (c::SURFACE, c::PRIMARY)
    } else {
        (Color32::TRANSPARENT, c::ON_SURFACE_VARIANT)
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(crate::theme::body(12.0))
                .strong()
                .color(fg),
        )
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(7.0),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

// ───────────────────────────── Small pieces ─────────────────────────────
fn card(margin: f32) -> egui::Frame {
    crate::widgets::card_frame(margin)
}

fn stat_card(
    ui: &mut egui::Ui,
    w: f32,
    label: &str,
    value: String,
    caption: &str,
    accent: Color32,
) {
    egui::Frame::new()
        .fill(c::SURFACE)
        .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            // outer width = inner + 2×14 margin + 2×1 stroke
            ui.set_width((w - 30.0).max(60.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, accent);
                ui.label(
                    RichText::new(label)
                        .font(crate::theme::body(10.0))
                        .strong()
                        .color(c::ON_SURFACE_VARIANT),
                );
            });
            ui.label(
                RichText::new(value)
                    .font(crate::theme::body(26.0))
                    .family(crate::theme::display_family())
                    .color(c::ON_SURFACE),
            );
            ui.label(
                RichText::new(caption)
                    .font(crate::theme::body(11.0))
                    .color(c::ON_SURFACE_VARIANT),
            );
        });
}

fn pill(ui: &mut egui::Ui, text: String, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(20.0)
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(crate::theme::body(9.5))
                    .strong()
                    .color(fg),
            );
        });
}

fn hairline(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, c::OUTLINE_VARIANT);
}

fn avatar(ui: &mut egui::Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_avatar(ui.painter(), rect, name);
}

fn paint_avatar(p: &egui::Painter, rect: Rect, name: &str) {
    let radius = rect.width() / 2.0;
    if name.trim().is_empty() {
        p.circle_filled(rect.center(), radius, c::PRIMARY_CONTAINER);
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "+",
            FontId::proportional(rect.width() * 0.55),
            c::PRIMARY,
        );
        return;
    }
    let hash = name
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    let (bg, fg) = AVATARS[hash % AVATARS.len()];
    p.circle_filled(rect.center(), radius, bg);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        initials(name),
        FontId::proportional(rect.width() * 0.38),
        fg,
    );
}

fn initials(name: &str) -> String {
    let s: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if s.is_empty() { "?".into() } else { s }
}

/// Magnifier drawn with strokes so it doesn't depend on font glyph coverage.
fn paint_search_icon(p: &egui::Painter, center: egui::Pos2, color: Color32) {
    let c = center + vec2(-1.5, -1.5);
    p.circle_stroke(c, 5.0, Stroke::new(1.6_f32, color));
    p.line_segment(
        [c + Vec2::splat(3.6), c + Vec2::splat(7.4)],
        Stroke::new(1.8_f32, color),
    );
}

/// Single-line text that ends in “…” instead of overflowing its column.
fn text_galley(
    ui: &egui::Ui,
    text: &str,
    size: f32,
    color: Color32,
    max_w: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(size),
        color,
    );
    job.wrap.max_width = max_w.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

// ───────────────────────────── Data helpers ─────────────────────────────
fn visible_count(s: &State) -> usize {
    s.rows
        .iter()
        .filter(|c| s.show_inactive || c.active)
        .count()
}

fn reload(s: &mut State, app: &AsterApp) {
    s.loaded = true;
    if let Some(db) = app.db.as_ref() {
        match db.customers(app.selected_year, &s.search) {
            Ok(rows) => {
                s.rows = rows;
                s.error = false;
            }
            Err(e) => {
                s.message = e;
                s.error = true;
                s.rows.clear();
            }
        }
    } else {
        s.rows.clear();
    }
}
