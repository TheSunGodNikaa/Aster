//! Header controls: icon buttons, the application menu and the updates dialog.

use eframe::egui::{
    self, Color32, CornerRadius, Id, Margin, PopupCloseBehavior, Rect, RectAlign, RichText, Sense,
    Shadow, Stroke, Vec2,
};
use egui_lucide::Lucide;

use crate::theme::{self, color as c};

const BUTTON_SIZE: f32 = 36.0;
const MENU_WIDTH: f32 = 272.0;
pub(crate) enum MenuAction {
    None,
    Updates,
    About,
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
            if menu_row(ui, Lucide::Info, "About ASTER", "").clicked() {
                action = MenuAction::About;
            }
            if menu_row(ui, Lucide::Settings, "System settings", "").clicked() {
                action = MenuAction::Settings;
            }
        });
    ui.data_mut(|d| d.insert_temp(open_id, shown.is_some()));
    action
}
