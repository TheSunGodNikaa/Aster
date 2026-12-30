mod art;
use super::*;
use crate::{
    app::Stage,
    preferences::Preferences,
    screens::WorkspacePage,
    theme::{self, motion},
    widgets,
};
use egui::{Layout, Ui, pos2, vec2};

const STEPS: [(&str, &str, &str); 8] = [
    (
        "Welcome",
        "Welcome to ASTER",
        "Set up your business and choose how you work.",
    ),
    (
        "Business",
        "Your business",
        "Match your registration certificate so GST is calculated correctly.",
    ),
    (
        "Licences & contact",
        "Licences and contact",
        "Add your wholesale licence and a number customers can reach.",
    ),
    (
        "Address",
        "Registered address",
        "Use the address associated with your GST registration.",
    ),
    (
        "Invoicing & bank",
        "Invoice details",
        "Choose an invoice prefix. Leave all bank fields blank to skip them.",
    ),
    (
        "Preferences",
        "Make ASTER yours",
        "Preview your preferences now. Change them later in Settings.",
    ),
    (
        "Review",
        "Check your details",
        "Review these details before saving to the selected financial year.",
    ),
    (
        "Done",
        "Your workspace is ready",
        "Add customers, products and stock before posting your first sale.",
    ),
];
#[derive(Clone, serde::Serialize, serde::Deserialize, PartialEq)]
struct Draft {
    step: usize,
    company: CompanySettings,
    prefs: Preferences,
}
#[derive(Clone)]
struct Wizard {
    d: Draft,
    only_prefs: bool,
    preview: bool,
    submitted: bool,
    focus: bool,
    editing: bool,
    error: String,
    target: Option<usize>,
    start: f64,
    direction: f32,
    previous: usize,
    dirty: Option<f64>,
}
fn key() -> Id {
    Id::unique("aster_setup_wizard")
}
impl Wizard {
    fn new(company: CompanySettings, prefs: Preferences, now: f64) -> Self {
        let only_prefs = all_errors(&company).is_empty();
        Self {
            d: Draft {
                step: if only_prefs { 5 } else { 0 },
                company,
                prefs,
            },
            only_prefs,
            preview: false,
            submitted: false,
            focus: true,
            editing: false,
            error: String::new(),
            target: None,
            start: now,
            direction: 1.,
            previous: 0,
            dirty: None,
        }
    }
    fn transition(&mut self, now: f64) -> (f32, f32) {
        let reduced = self.d.prefs.reduced_motion;
        let elapsed = (now - self.start) as f32;
        if let Some(to) = self.target {
            let t = if reduced {
                1.
            } else {
                (elapsed / motion::SURFACE_EXIT_SECS).clamp(0., 1.)
            };
            if t < 1. {
                return (1. - t * t, -self.direction * 24. * t * t);
            }
            self.d.step = to;
            self.start = now;
            self.target = None;
            self.focus = true;
            self.submitted = false;
        }
        let t = if reduced {
            1.
        } else {
            ((now - self.start) as f32 / motion::SURFACE_ENTER_SECS).clamp(0., 1.)
        };
        let rest = (1. - t).powi(3);
        (1. - rest, self.direction * 24. * rest)
    }
}
pub(crate) fn start(app: &mut AsterApp, ctx: &egui::Context) -> Result<(), String> {
    let db = app.db.as_ref().ok_or("Database unavailable.")?;
    // Replay only for the named, authenticated test-shop user. Leave real drafts intact.
    let preview = crate::storage::test_shop()
        && std::env::args_os()
            .filter_map(|arg| arg.into_string().ok())
            .any(|arg| {
                arg.strip_prefix("--replay-setup=")
                    .is_some_and(|name| name.eq_ignore_ascii_case(&app.current_user))
            });
    if !preview && !db.setup_pending(&app.current_user)? {
        app.set_stage(Stage::Main, ctx);
        return Ok(());
    }
    let mut w = Wizard::new(
        db.company_settings(app.selected_year)?,
        app.preferences,
        ctx.input(|i| i.time),
    );
    if preview {
        w.preview = true;
        w.only_prefs = false;
        w.d.step = 0;
    } else if let Some(raw) = db.setup_draft(app.selected_year)? {
        let d: Draft =
            serde_json::from_str(&raw).map_err(|_| "Could not read the saved setup draft.")?;
        if !w.only_prefs && d.step <= 6 {
            w.d = d
        } else {
            w.d.prefs = d.prefs
        }
    }
    app.preferences = w.d.prefs;
    ctx.data_mut(|m| m.insert_temp(key(), w));
    app.set_stage(Stage::Setup, ctx);
    Ok(())
}

fn problem(step: usize, s: &CompanySettings) -> Option<String> {
    match step {
        1 => required(&s.legal_name, "Legal name")
            .or_else(|| required(&s.trade_name, "Trade name"))
            .or_else(|| validate_gstin(&s.gstin))
            .or_else(|| {
                (!is_valid_state_code(&s.state_code)
                    || state_name(&s.state_code) != Some(s.state.trim())
                    || !s.gstin.trim().starts_with(&s.state_code))
                .then(|| "Select the state matching your GSTIN.".into())
            }),
        2 => required(&s.drug_license_1, "Drug licence 1")
            .or_else(|| validate_phone(&s.phone))
            .or_else(|| validate_email(&s.email)),
        3 => required(&s.address_line1, "Address line 1")
            .or_else(|| required(&s.city, "City"))
            .or_else(|| validate_pincode(&s.pincode)),
        4 => validate_prefix(&s.invoice_prefix).or_else(|| {
            if bank_started(s) {
                required(&s.bank_name, "Bank name")
                    .or_else(|| required(&s.bank_account_name, "Account name"))
                    .or_else(|| required(&s.bank_account_number, "Account number"))
                    .or_else(|| validate_account_number(&s.bank_account_number))
                    .or_else(|| required(&s.bank_ifsc, "IFSC"))
                    .or_else(|| validate_ifsc(&s.bank_ifsc))
            } else {
                None
            }
        }),
        _ => None,
    }
}

fn fields(ui: &mut Ui, w: &mut Wizard) {
    let s = &mut w.d.company;
    let submitted = w.submitted;
    let bank = bank_started(s);
    let first = match w.d.step {
        1 => {
            let r = text_field(
                ui,
                "Legal name",
                true,
                "Registered business name",
                &mut s.legal_name,
                submitted,
                &|v| required(v, "Legal name"),
            );
            text_field(
                ui,
                "Trade name",
                true,
                "Name used on invoices",
                &mut s.trade_name,
                submitted,
                &|v| required(v, "Trade name"),
            );
            ui.columns(2, |cols| {
                if text_field(
                    &mut cols[0],
                    "GSTIN",
                    true,
                    "33ABCDE1234F1Z5",
                    &mut s.gstin,
                    submitted,
                    &validate_gstin,
                )
                .changed()
                {
                    s.gstin.make_ascii_uppercase();
                    if let Some(code) = s.gstin.trim().get(..2)
                        && let Some(name) = state_name(code)
                    {
                        s.state = name.into();
                        s.state_code = code.into();
                    }
                }
                state_picker(&mut cols[1], s, submitted);
            });
            r
        }
        2 => {
            let r = ui.columns(2, |cols| {
                let r = text_field(
                    &mut cols[0],
                    "Drug licence 1",
                    true,
                    "Licence number",
                    &mut s.drug_license_1,
                    submitted,
                    &|v| required(v, "Drug licence 1"),
                );
                text_field(
                    &mut cols[1],
                    "Drug licence 2",
                    false,
                    "Optional",
                    &mut s.drug_license_2,
                    submitted,
                    &|_| None,
                );
                r
            });
            text_field(
                ui,
                "Phone",
                true,
                "10 to 13 digits",
                &mut s.phone,
                submitted,
                &validate_phone,
            );
            text_field(
                ui,
                "Email",
                false,
                "Optional",
                &mut s.email,
                submitted,
                &validate_email,
            );
            r
        }
        3 => {
            let r = text_field(
                ui,
                "Address line 1",
                true,
                "Building and street",
                &mut s.address_line1,
                submitted,
                &|v| required(v, "Address line 1"),
            );
            text_field(
                ui,
                "Address line 2",
                false,
                "Area or landmark",
                &mut s.address_line2,
                submitted,
                &|_| None,
            );
            ui.columns(2, |cols| {
                text_field(
                    &mut cols[0],
                    "City",
                    true,
                    "Town or city",
                    &mut s.city,
                    submitted,
                    &|v| required(v, "City"),
                );
                text_field(
                    &mut cols[1],
                    "PIN code",
                    true,
                    "6 digits",
                    &mut s.pincode,
                    submitted,
                    &validate_pincode,
                );
            });
            ui.label(format!("State from GSTIN    {}", s.state));
            r
        }
        _ => {
            let r = text_field(
                ui,
                "Invoice prefix",
                true,
                "INV",
                &mut s.invoice_prefix,
                submitted,
                &validate_prefix,
            );
            ui.columns(2, |cols| {
                text_field(
                    &mut cols[0],
                    "Bank name",
                    bank,
                    "Bank",
                    &mut s.bank_name,
                    submitted,
                    &|v| if bank { required(v, "Bank name") } else { None },
                );
                text_field(
                    &mut cols[1],
                    "Account name",
                    bank,
                    "Account holder",
                    &mut s.bank_account_name,
                    submitted,
                    &|v| {
                        if bank {
                            required(v, "Account name")
                        } else {
                            None
                        }
                    },
                );
            });
            ui.columns(2, |cols| {
                text_field(
                    &mut cols[0],
                    "Account number",
                    bank,
                    "9 to 18 digits",
                    &mut s.bank_account_number,
                    submitted,
                    &|v| {
                        validate_account_number(v).or_else(|| {
                            if bank {
                                required(v, "Account number")
                            } else {
                                None
                            }
                        })
                    },
                );
                if text_field(
                    &mut cols[1],
                    "IFSC",
                    bank,
                    "SBIN0001234",
                    &mut s.bank_ifsc,
                    submitted,
                    &|v| validate_ifsc(v).or_else(|| if bank { required(v, "IFSC") } else { None }),
                )
                .changed()
                {
                    s.bank_ifsc.make_ascii_uppercase();
                }
            });
            r
        }
    };
    if w.focus {
        first.request_focus();
        w.focus = false;
    }
}

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(c::SURFACE)
        .stroke(Stroke::new(1., c::OUTLINE_VARIANT))
        .corner_radius(14.)
        .inner_margin(16.)
}
fn muted(ui: &mut Ui, t: impl Into<String>) {
    ui.label(
        RichText::new(t.into())
            .font(theme::body(13.))
            .color(c::ON_SURFACE_VARIANT),
    );
}
fn options(p: &mut Preferences) -> [(&'static str, &mut bool); 6] {
    [
        ("Compact layout", &mut p.compact_density),
        ("Show navigation tooltips", &mut p.show_tooltips),
        ("Reduce motion", &mut p.reduced_motion),
        ("Show status bar", &mut p.status_bar),
        ("Split sales view", &mut p.split_sales),
        ("Split purchase view", &mut p.split_purchases),
    ]
}
fn content(ui: &mut Ui, w: &mut Wizard, app: &AsterApp, next: &mut Option<usize>) {
    let step = w.d.step;
    let (_, title, reason) = STEPS[step];
    let reason = if w.preview {
        "Setup preview. Changes won’t be saved."
    } else {
        reason
    };
    ui.add_space(28.);
    ui.label(
        RichText::new(format!(
            "{}    /    FY {}–{}",
            app.current_user,
            app.selected_year,
            app.selected_year + 1
        ))
        .font(theme::body(13.))
        .color(c::PRIMARY)
        .strong(),
    );
    ui.add_space(10.);
    if matches!(step, 0 | 7) {
        art::hero(ui, w);
    }
    ui.label(
        RichText::new(title)
            .font(theme::heading(if matches!(step, 0 | 7) {
                33.
            } else {
                29.
            }))
            .color(c::ON_SURFACE),
    );
    muted(ui, reason);
    ui.add_space(19.);
    match step {
        0 => {
            ui.label(RichText::new("Have your GSTIN, drug licence and registered address ready. You can add bank details later.").font(theme::body(15.)).color(c::ON_SURFACE));
            ui.add_space(14.);
            if !w.preview {
                muted(ui, "Close anytime and resume in the same financial year.");
            }
        }
        1..=4 => fields(ui, w),
        5 => {
            let compact = w.d.prefs.compact_density;
            card().show(ui, |ui| {
                for (i, (name, value)) in options(&mut w.d.prefs).into_iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), if compact { 32. } else { 42. }),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(name);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                widgets::toggle_switch(ui, value);
                            });
                        },
                    );
                }
            });
        }
        6 => {
            let s = &w.d.company;
            let mut invoice = s.invoice_prefix.clone();
            if bank_started(s) {
                invoice.push_str(&format!(
                    " · {} · ending {}",
                    s.bank_name,
                    s.bank_account_number
                        .trim()
                        .chars()
                        .rev()
                        .take(4)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<String>()
                ));
            }
            let active = options(&mut w.d.prefs)
                .into_iter()
                .filter_map(|(n, v)| (*v).then_some(n))
                .collect::<Vec<_>>()
                .join(", ");
            for (i, details) in [
                format!(
                    "{} · {}\n{} · {}",
                    s.legal_name, s.trade_name, s.gstin, s.state
                ),
                format!(
                    "{} {} · {} {}",
                    s.drug_license_1, s.drug_license_2, s.phone, s.email
                ),
                format!(
                    "{} {} · {} {}",
                    s.address_line1, s.address_line2, s.city, s.pincode
                ),
                invoice,
                if active.is_empty() {
                    "All options off".into()
                } else {
                    active
                },
            ]
            .into_iter()
            .enumerate()
            {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(STEPS[i + 1].0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.link("Edit").clicked() {
                                *next = Some(i + 1);
                                w.editing = true;
                            }
                        });
                    });
                    muted(ui, details);
                    ui.separator();
                });
            }
        }
        _ => {
            ui.strong(&w.d.company.trade_name);
            muted(ui, &w.d.company.gstin);
        }
    }
    ui.add_space(18.);
}

fn rail(ui: &mut Ui, w: &Wizard, r: Rect, narrow: bool, progress: f32) {
    let step = w.d.step;
    let p = ui.painter();
    p.rect_filled(r, 0., c::PRIMARY_CONTAINER);
    let x = r.left() + 28.;
    let y = r.top() + 34.;
    art::mark(p, pos2(x + 14., y), progress);
    p.text(
        pos2(x + 39., y),
        egui::Align2::LEFT_CENTER,
        "ASTER",
        theme::heading(21.),
        c::PRIMARY_DEEP,
    );
    if narrow {
        p.text(
            pos2(r.right() - 25., y),
            egui::Align2::RIGHT_CENTER,
            STEPS[step].0,
            theme::body(14.),
            c::PRIMARY,
        );
        let mut bar = Rect::from_min_size(pos2(x, y + 24.), vec2(r.width() - 56., 4.));
        p.rect_filled(bar, 2., c::OUTLINE_VARIANT);
        bar.max.x = bar.left() + bar.width() * progress;
        p.rect_filled(bar, 2., c::PRIMARY);
        return;
    }
    p.text(
        pos2(x, y + 29.),
        egui::Align2::LEFT_CENTER,
        "WORKSPACE SETUP",
        theme::body(11.),
        c::ON_SURFACE_VARIANT,
    );
    let gap = ((r.height() - 155.) / 7.).clamp(38., 57.);
    let first = pos2(x + 14., y + 92.);
    let travel = if w.only_prefs {
        0.
    } else {
        (progress * 8. - 1.).clamp(0., 7.) * gap
    };
    let marker = first + vec2(0., travel);
    if !w.only_prefs {
        p.line_segment(
            [first, first + vec2(0., gap * 7.)],
            Stroke::new(1.3, c::OUTLINE_MEDIUM),
        );
        p.line_segment([first, marker], Stroke::new(2., c::PRIMARY));
    }
    let bottom = if w.only_prefs {
        first.y + 32.
    } else {
        first.y + gap * 7. + 28.
    };
    art::contours(
        p,
        Rect::from_min_max(pos2(r.left(), bottom), r.right_bottom()),
        progress,
        c::PRIMARY_SOFT,
    );
    p.rect_filled(
        Rect::from_min_size(marker - vec2(26., 21.), vec2(208., 42.)),
        12.,
        c::SURFACE,
    );
    for (i, (name, _, _)) in STEPS.iter().enumerate() {
        if w.only_prefs && i != 5 {
            continue;
        }
        let center = pos2(
            x + 14.,
            y + 92. + if w.only_prefs { 0. } else { i as f32 * gap },
        );
        let active = i == step;
        let color = if i <= step {
            c::PRIMARY
        } else {
            c::ON_SURFACE_VARIANT
        };
        p.circle_filled(center, 13., if active { c::PRIMARY } else { c::SURFACE });
        if i < step {
            p.line_segment(
                [center + vec2(-5., 0.), center + vec2(-1., 4.)],
                Stroke::new(2., color),
            );
            p.line_segment(
                [center + vec2(-1., 4.), center + vec2(6., -4.)],
                Stroke::new(2., color),
            );
        } else {
            p.text(
                center,
                egui::Align2::CENTER_CENTER,
                if w.only_prefs { 1 } else { i + 1 },
                theme::body(12.),
                if active { c::ON_PRIMARY } else { color },
            );
        }
        p.text(
            center + vec2(25., 0.),
            egui::Align2::LEFT_CENTER,
            name,
            theme::body(14.),
            color,
        );
    }
}

fn persist(app: &AsterApp, w: &Wizard, step: usize) -> Result<(), String> {
    if w.preview {
        return Ok(());
    }
    let mut draft = w.d.clone();
    draft.step = step;
    let payload = serde_json::to_string(&draft).map_err(|_| "Unable to save the setup draft.")?;
    app.db
        .as_ref()
        .ok_or("Database unavailable.")?
        .save_setup_draft(app.selected_year, &payload)
}
fn finish(app: &AsterApp, w: &Wizard) -> Result<(), String> {
    let db = app.db.as_ref().ok_or("Database unavailable.")?;
    if !w.only_prefs {
        if let Some(e) = all_errors(&w.d.company).into_iter().next() {
            return Err(e);
        }
        if w.preview {
            return Ok(());
        }
        db.save_company_settings(app.selected_year, &w.d.company)
            .map_err(|_| "Company settings could not be saved. Check the details and retry.")?;
    }
    w.d.prefs
        .save()
        .map_err(|_| "Preferences could not be saved. Check folder permissions and retry.")?;
    db.complete_setup(&app.current_user)
}

pub(crate) fn show(ui: &mut Ui, app: &mut AsterApp) {
    let ctx = ui.ctx().clone();
    let Some(mut w) = ctx.data(|m| m.get_temp::<Wizard>(key())) else {
        if let Err(e) = start(app, &ctx) {
            app.set_stage(Stage::Error(e), &ctx);
        }
        return;
    };
    let now = ctx.input(|i| i.time);
    let (alpha, offset) = w.transition(now);
    if alpha < 1. {
        ctx.request_repaint();
    }
    let step = w.d.step;
    let before = w.d.clone();
    let mut next = None;
    let mut forward = false;
    let busy = w.target.is_some();
    let enter = !busy
        && !egui::Popup::is_any_open(&ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(c::SURFACE_SUBTLE))
        .show(ui, |ui| {
            let r = ui.max_rect();
            let narrow = r.width() < 880. || r.height() < 590.;
            let mut body = r;
            let mut side = r;
            if narrow {
                side.max.y = r.top() + 76.;
                body.min.y = side.bottom();
            } else {
                side.max.x = r.left() + 240.;
                body.min.x = side.right();
            }
            let value = if w.only_prefs {
                1.
            } else {
                (step + 1) as f32 / 8.
            };
            let progress = if busy || w.only_prefs {
                value
            } else {
                let from = (w.previous + 1) as f32 / 8.;
                from + (value - from) * alpha
            };
            rail(ui, &w, side, narrow, progress);
            let gutter = (body.width() - 560.) * 0.5 - 24.;
            if gutter > 60. {
                let r = Rect::from_min_max(
                    pos2(body.right() - gutter, body.top()),
                    pos2(body.right(), body.bottom() - 94.),
                );
                art::contours(ui.painter(), r, progress, c::SURFACE_HIGHEST);
            }
            let mut footer = body;
            footer.min.y = body.bottom() - 94.;
            body.max.y = footer.top();
            let width = (body.width() - 52.).min(560.);
            let left = body.center().x - width / 2.;
            ui.painter().rect_filled(footer, 0., c::SURFACE);
            ui.painter().hline(
                footer.x_range(),
                footer.top(),
                Stroke::new(1., c::OUTLINE_VARIANT),
            );
            let mut area = ui.new_child(egui::UiBuilder::new().max_rect(body));
            area.set_clip_rect(body);
            if busy {
                area.disable();
            }
            egui::ScrollArea::vertical()
                .id_salt(("setup_page", step))
                .auto_shrink([false, false])
                .show(&mut area, |ui| {
                    let mut rect = ui.available_rect_before_wrap();
                    rect.min.x = left + offset;
                    rect.max.x = rect.min.x + width;
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    child.set_opacity(alpha);
                    child.push_id(step, |ui| content(ui, &mut w, app, &mut next));
                    ui.allocate_space(vec2(1., child.min_rect().height()));
                });
            let mut actions = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        pos2(left, footer.top() + 34.),
                        vec2(width, 46.),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if busy {
                actions.disable();
            }
            if step > 0
                && step < 7
                && !w.only_prefs
                && actions
                    .add(widgets::button_secondary(&actions, "Back"))
                    .clicked()
            {
                next = Some(if w.editing { 6 } else { step - 1 });
                w.editing = false;
            }
            actions.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = match step {
                    0 => "Get started",
                    7 => "Create your first invoice",
                    6 if w.preview => "Finish preview",
                    6 => "Save workspace",
                    _ if w.only_prefs => "Save preferences",
                    _ if w.editing => "Return to review",
                    _ => "Continue",
                };
                let id = ui.next_auto_id();
                let hover = ui
                    .ctx()
                    .read_response(id)
                    .is_some_and(|r| r.hovered() || r.has_focus());
                let t = ui
                    .ctx()
                    .animate_bool_with_time(id, hover, theme::anim(ui.ctx()));
                let button = egui::Button::new(
                    RichText::new(label)
                        .font(theme::body(14.))
                        .strong()
                        .color(c::ON_PRIMARY),
                )
                .fill(theme::lerp_color(c::PRIMARY, c::PRIMARY_DEEP, t))
                .corner_radius(10.)
                .min_size(vec2(if step == 7 { 210. } else { 154. }, 42.));
                forward = ui.add(button).clicked() || enter;
                if step == 7 && ui.link("Dashboard").clicked() {
                    next = Some(8);
                }
            });
            if !w.error.is_empty() {
                ui.painter().text(
                    pos2(left, footer.top() + 18.),
                    egui::Align2::LEFT_CENTER,
                    &w.error,
                    theme::body(12.),
                    c::ERROR,
                );
            }
        });
    app.preferences = w.d.prefs;
    if before != w.d {
        w.dirty = Some(now);
        w.error.clear();
    }
    if !busy && forward {
        if step == 7 {
            app.open_page(WorkspacePage::Sales);
            next = Some(8);
        } else if let Some(e) = problem(step, &w.d.company) {
            w.submitted = true;
            w.error = e;
        } else if step == 6 || w.only_prefs {
            match finish(app, &w) {
                Ok(()) => next = Some(if w.only_prefs { 8 } else { 7 }),
                Err(e) => w.error = e,
            }
        } else {
            next = Some(if w.editing { 6 } else { step + 1 });
            w.editing = false;
        }
    }
    if let Some(to) = next {
        if to == 8 {
            if w.preview {
                app.preferences = Preferences::load();
            }
            ctx.data_mut(|d| d.remove::<Wizard>(key()));
            app.set_stage(Stage::Main, &ctx);
            return;
        }
        if to < 7
            && let Err(e) = persist(app, &w, to)
        {
            w.error = e;
        } else {
            w.dirty = None;
            w.error.clear();
            w.previous = step;
            w.direction = if to > step { 1. } else { -1. };
            w.target = Some(to);
            w.start = now;
        }
    } else if let Some(at) = w.dirty {
        if now - at >= 0.35 || ctx.input(|i| i.viewport().close_requested()) {
            if let Err(e) = persist(app, &w, step) {
                w.error = e;
            }
            w.dirty = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(350));
        }
    }
    if forward || next.is_some() || before != w.d {
        ctx.request_repaint();
    }
    ctx.data_mut(|m| m.insert_temp(key(), w));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validation_and_motion() {
        let mut s = CompanySettings {
            legal_name: "Sample".into(),
            trade_name: "Sample".into(),
            gstin: "33ABCDE1234F1Z5".into(),
            state_code: "33".into(),
            state: state_name("33").unwrap().into(),
            drug_license_1: "Sample".into(),
            phone: "9876543210".into(),
            address_line1: "Sample street".into(),
            city: "Chennai".into(),
            pincode: "600001".into(),
            invoice_prefix: "INV".into(),
            ..Default::default()
        };
        for step in 1..=4 {
            assert!(problem(step, &s).is_none());
        }
        assert!(Wizard::new(s.clone(), Preferences::default(), 0.).only_prefs);
        s.bank_name = "Sample".into();
        assert!(problem(4, &s).is_some());
        let mut w = Wizard::new(s, Preferences::default(), 0.);
        w.target = Some(1);
        assert!(w.transition(0.1).1 < 0.);
        assert!(w.transition(0.21).1 > 0.);
        assert_eq!(w.transition(0.6), (1., 0.));
        w.d.prefs.reduced_motion = true;
        w.target = Some(0);
        assert_eq!(w.transition(0.6), (1., 0.));
        assert_eq!(w.d.step, 0);
    }
    #[test]
    fn all_steps_at_windows_scales() {
        for scale in [1., 1.25, 1.5] {
            let ctx = egui::Context::default();
            theme::set_light_theme(&ctx);
            let mut app = crate::screens::stock::movements::tests::fixture_app();
            // Resolve the theme zoom change before applying the simulated window size.
            ctx.run_ui(Default::default(), |_| {})
                .textures_delta
                .clear();
            let size = vec2(1100., 680.) / (scale * ctx.zoom_factor());
            for step in 0..8 {
                let mut w = Wizard::new(Default::default(), Preferences::default(), -1.);
                w.d.step = step;
                ctx.data_mut(|m| m.insert_temp(key(), w));
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let mut out = ctx.run_ui(input, |ui| show(ui, &mut app));
                out.textures_delta.clear();
                let visible = |label: &str| {
                    out.shapes.iter().any(|shape| {
                        if let egui::Shape::Text(t) = &shape.shape {
                            let bounds = Rect::from_min_size(t.pos, t.galley.size());
                            t.galley.text() == label
                                && Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(bounds)
                                && shape.clip_rect.intersects(bounds)
                        } else {
                            false
                        }
                    })
                };
                assert!(visible(STEPS[step].1), "Heading at {scale} step {step}");
                assert!(
                    visible(match step {
                        0 => "Get started",
                        6 => "Save workspace",
                        7 => "Create your first invoice",
                        _ => "Continue",
                    }),
                    "Footer at {scale} step {step}"
                );
                assert!(!out.shapes.is_empty());
                assert_eq!(
                    ctx.data(|m| m.get_temp::<Wizard>(key())).unwrap().d.step,
                    step
                );
            }
        }
    }
}
