//! Header controls: icon buttons, the application menu and the updates dialog.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Margin, Order, PopupCloseBehavior, Rect, RectAlign,
    RichText, Sense, Shadow, Stroke, Vec2,
};
use egui_lucide::Lucide;

use crate::theme::{self, color as c};
use crate::widgets;

const BUTTON_SIZE: f32 = 36.0;
const MENU_WIDTH: f32 = 272.0;
const DIALOG_WIDTH: f32 = 440.0;
/// The checking state shows for at least this long so the click visibly registers.
const CHECK_MIN_SECONDS: f64 = 0.6;

pub(crate) enum MenuAction {
    None,
    Updates,
    Help,
    Settings,
}

/// 36px rounded header icon button. `active` keeps the pressed look while its
/// panel is open; `badge` > 0 draws an unread count.
pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    icon: Lucide,
    active: bool,
    badge: i64,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON_SIZE), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        theme::anim(ui.ctx()),
    );
    let background = if active || response.is_pointer_button_down_on() {
        c::PRIMARY_CONTAINER
    } else {
        c::SURFACE_CONTAINER.gamma_multiply(hover)
    };
    let radius = CornerRadius::same(theme::radius::DEFAULT + 2);
    ui.painter().rect_filled(rect, radius, background);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5_f32, c::PRIMARY),
            egui::StrokeKind::Inside,
        );
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tint = if active || response.hovered() {
        c::PRIMARY
    } else {
        c::ON_SURFACE_VARIANT
    };
    ui.put(
        Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
        icon.size(20.0).color(tint).stroke_width(2.25).image(),
    );

    if badge > 0 {
        let label = if badge > 9 {
            "9+".to_owned()
        } else {
            badge.to_string()
        };
        let width = if badge > 9 { 22.0 } else { 16.0 };
        let pill = Rect::from_center_size(
            egui::pos2(rect.right() - 6.0, rect.top() + 7.0),
            Vec2::new(width, 16.0),
        );
        // A surface-coloured ring separates the badge from the icon.
        ui.painter()
            .rect_filled(pill.expand(2.0), CornerRadius::same(255), c::SURFACE);
        ui.painter()
            .rect_filled(pill, CornerRadius::same(255), c::ERROR);
        ui.painter().text(
            pill.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::label(9.5),
            c::SURFACE,
        );
    }
    response
}

fn menu_row(ui: &mut egui::Ui, icon: Lucide, label: &str, hint: &str) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        theme::anim(ui.ctx()),
    );
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(theme::radius::DEFAULT),
        c::PRIMARY_CONTAINER.gamma_multiply(hover),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tint = theme::lerp_color(c::ON_SURFACE_VARIANT, c::PRIMARY, hover);
    ui.put(
        Rect::from_center_size(rect.left_center() + Vec2::new(22.0, 0.0), Vec2::splat(18.0)),
        icon.size(18.0).color(tint).stroke_width(2.25).image(),
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(46.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        theme::label(13.0),
        c::ON_SURFACE,
    );
    if !hint.is_empty() {
        ui.painter().text(
            rect.right_center() - Vec2::new(12.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            hint,
            theme::type_scale::label_sm(),
            c::OUTLINE,
        );
    }
    response
}

/// The ⋮ button and its dropdown. Returns what the user picked this frame.
pub(crate) fn app_menu(
    ui: &mut egui::Ui,
    year_label: &str,
    logo: Option<&egui::TextureHandle>,
) -> MenuAction {
    let open_id = Id::unique("aster_app_menu_open");
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let button = icon_button(ui, Lucide::EllipsisVertical, open, 0).on_hover_text("More");
    let mut action = MenuAction::None;

    let shown = egui::Popup::menu(&button)
        .align(RectAlign::BOTTOM_END)
        .gap(8.0)
        .width(MENU_WIDTH)
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .frame(
            egui::Frame::new()
                .fill(c::SURFACE)
                .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
                .corner_radius(CornerRadius::same(theme::radius::MD))
                .inner_margin(Margin::same(8))
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(28),
                }),
        )
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;

            // Identity block.
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                if let Some(logo) = logo {
                    ui.add(
                        egui::Image::new(logo)
                            .fit_to_exact_size(Vec2::splat(36.0))
                            .corner_radius(CornerRadius::same(theme::radius::DEFAULT + 2)),
                    );
                } else {
                    let (chip, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    ui.painter().rect_filled(
                        chip,
                        CornerRadius::same(theme::radius::DEFAULT + 2),
                        c::PRIMARY,
                    );
                    ui.painter().text(
                        chip.center(),
                        egui::Align2::CENTER_CENTER,
                        "A",
                        theme::brand_font(18.0),
                        c::SURFACE,
                    );
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new("ASTER Billing")
                            .font(theme::label(14.0))
                            .color(c::ON_SURFACE),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Version {} · {year_label}",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .font(theme::type_scale::label_sm())
                        .color(c::ON_SURFACE_VARIANT),
                    );
                });
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);

            if menu_row(ui, Lucide::RefreshCw, "Check for updates", "").clicked() {
                action = MenuAction::Updates;
            }
            if menu_row(ui, Lucide::BookOpen, "Help", "F1").clicked() {
                action = MenuAction::Help;
            }
            if menu_row(ui, Lucide::Settings, "System settings", "").clicked() {
                action = MenuAction::Settings;
            }
        });
    ui.data_mut(|d| d.insert_temp(open_id, shown.is_some()));
    action
}

// ------------------------------------------------------------------ updates dialog

#[derive(Clone, Default)]
struct UpdateUi {
    open: bool,
    /// Time the current check started; the button shows "Checking…" until it ends.
    checking_since: Option<f64>,
    /// Set after a check. Phase 11 replaces `check_for_updates` and adds the
    /// available / up-to-date results here.
    last_check: Option<(String, &'static str)>,
}

fn state_id() -> Id {
    Id::unique("aster_updates_dialog")
}

pub(crate) fn open_updates(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        let mut state: UpdateUi = d.get_temp(state_id()).unwrap_or_default();
        state.open = true;
        d.insert_temp(state_id(), state);
    });
}

/// Placeholder for the Phase 11 updater. Must stay honest: no fake results.
fn check_for_updates() -> Result<(), &'static str> {
    Err("Update checking is not available yet.")
}

/// Draws the dialog. Returns a message to show as a toast when a check finished.
pub(crate) fn show_updates_dialog(ctx: &egui::Context) -> Option<&'static str> {
    let mut state: UpdateUi = ctx.data(|d| d.get_temp(state_id())).unwrap_or_default();
    let progress =
        ctx.animate_bool_with_time(state_id().with("fade"), state.open, theme::anim(ctx));
    if progress <= 0.0 && !state.open {
        return None;
    }
    let now = ctx.input(|i| i.time);
    let mut toast = None;
    if state
        .checking_since
        .is_some_and(|since| now - since >= CHECK_MIN_SECONDS)
    {
        state.checking_since = None;
        if let Err(message) = check_for_updates() {
            state.last_check = Some((crate::date::format_dmy(crate::date::local_date()), message));
            toast = Some(message);
        }
    }
    if state.checking_since.is_some() {
        ctx.request_repaint();
    }
    let screen = ctx.content_rect();
    let mut close = false;

    // Scrim: dims the app and closes the dialog when clicked.
    egui::Area::new(state_id().with("scrim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                Color32::from_rgba_unmultiplied(43, 39, 52, (70.0 * progress) as u8),
            );
            close |= response.clicked();
        });

    egui::Window::new("aster_updates_window")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        // Above the scrim; same-order layers swap places when clicked, which
        // used to push the dialog behind the scrim on the next open.
        .order(Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, -(1.0 - progress) * 10.0])
        .fixed_size([DIALOG_WIDTH, 0.0])
        .frame(widgets::dialog_frame(ctx, progress))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            ui.horizontal(|ui| {
                let (chip, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter()
                    .rect_filled(chip, CornerRadius::same(theme::radius::MD), c::PRIMARY_CONTAINER);
                ui.put(
                    Rect::from_center_size(chip.center(), Vec2::splat(22.0)),
                    Lucide::RefreshCw.size(22.0).color(c::PRIMARY).stroke_width(2.25).image(),
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("Software updates")
                            .font(theme::type_scale::headline_md())
                            .color(c::ON_SURFACE),
                    );
                    ui.label(
                        RichText::new(format!("ASTER Billing {}", env!("CARGO_PKG_VERSION")))
                            .font(theme::type_scale::body_sm())
                            .color(c::ON_SURFACE_VARIANT),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 8.0, c::SURFACE_CONTAINER);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.put(
                        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                        Lucide::X.size(16.0).color(c::ON_SURFACE_VARIANT).stroke_width(2.25).image(),
                    );
                    close |= response.clicked();
                });
            });

            ui.add_space(16.0);

            // Status panel.
            let (icon, tint, tint_bg, title, body) = match &state.last_check {
                None => (
                    Lucide::Download,
                    c::PRIMARY,
                    c::PRIMARY_CONTAINER,
                    "Check for a newer version",
                    "ASTER looks for updates only when you ask it to.".to_owned(),
                ),
                Some((_, message)) => (
                    Lucide::CloudOff,
                    c::WARNING,
                    c::WARNING_CONTAINER,
                    "Updates aren't available yet",
                    format!("{message} You can keep working normally."),
                ),
            };
            egui::Frame::new()
                .fill(c::SURFACE_LOW)
                .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
                .corner_radius(CornerRadius::same(theme::radius::MD))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let (chip, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                        ui.painter()
                            .rect_filled(chip, CornerRadius::same(theme::radius::DEFAULT + 1), tint_bg);
                        ui.put(
                            Rect::from_center_size(chip.center(), Vec2::splat(17.0)),
                            icon.size(17.0).color(tint).stroke_width(2.25).image(),
                        );
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(title)
                                    .font(theme::label(14.0))
                                    .color(c::ON_SURFACE),
                            );
                            ui.label(
                                RichText::new(body)
                                    .font(theme::type_scale::body_sm())
                                    .color(c::ON_SURFACE_VARIANT),
                            );
                        });
                    });
                });

            ui.add_space(12.0);
            for (label, value) in [
                ("Installed version", env!("CARGO_PKG_VERSION").to_owned()),
                (
                    "Last checked",
                    state
                        .last_check
                        .as_ref()
                        .map_or_else(|| "Not checked yet".to_owned(), |(when, _)| when.clone()),
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(label)
                            .font(theme::type_scale::body_sm())
                            .color(c::ON_SURFACE_VARIANT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(value).font(theme::mono(12.0)).color(c::ON_SURFACE));
                    });
                });
                ui.add_space(6.0);
            }

            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.add(
                    Lucide::ShieldCheck
                        .size(16.0)
                        .color(c::SUCCESS)
                        .stroke_width(2.25)
                        .image(),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Updates never touch your databases, invoices or backups, and install only after you confirm.",
                        )
                        .font(theme::type_scale::body_sm())
                        .color(c::ON_SURFACE_VARIANT),
                    )
                    .wrap(),
                );
            });

            ui.add_space(20.0);
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let busy = state.checking_since.is_some();
                let label = if busy {
                    "Checking…"
                } else if state.last_check.is_some() {
                    "Check again"
                } else {
                    "Check for updates"
                };
                if check_button(ui, label, busy).clicked() && !busy {
                    state.checking_since = Some(now);
                }
                ui.add_space(8.0);
                if ui.add(widgets::button_secondary(ui, "Close")).clicked() {
                    close = true;
                }
            });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        state.open = false;
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
    if progress > 0.0 && progress < 1.0 {
        ctx.request_repaint();
    }
    toast
}

/// Primary button with hover, press and busy states.
fn check_button(ui: &mut egui::Ui, label: &str, busy: bool) -> egui::Response {
    let font = theme::label(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), c::ON_PRIMARY);
    let spinner = if busy { 22.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + 36.0 + spinner, 36.0);
    let sense = if busy { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered() && !busy,
        theme::anim(ui.ctx()),
    );
    let pressed = response.is_pointer_button_down_on() && !busy;
    let mut fill = theme::lerp_color(c::PRIMARY, c::PRIMARY_DEEP, hover);
    if busy {
        fill = theme::lerp_color(c::PRIMARY, c::SURFACE, 0.25);
    }
    // Pressing sinks the button slightly.
    let body = if pressed { rect.shrink(1.5) } else { rect };
    ui.painter()
        .rect_filled(body, CornerRadius::same(theme::radius::DEFAULT + 2), fill);
    if response.hovered() && !busy {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let text_pos = body.center() + Vec2::new(spinner / 2.0, 0.0) - galley.size() / 2.0;
    ui.painter().galley(text_pos, galley, c::ON_PRIMARY);
    if busy {
        let spinner_rect = Rect::from_center_size(
            egui::pos2(text_pos.x - 12.0, body.center().y),
            Vec2::splat(14.0),
        );
        ui.put(
            spinner_rect,
            egui::Spinner::new().size(14.0).color(c::ON_PRIMARY),
        );
    }
    response
}
