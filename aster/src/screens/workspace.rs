use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Id, Margin, Pos2, Rect, RichText, Sense, Stroke,
    Vec2,
};

use crate::app::{AsterApp, MAIN_MIN_SIZE};
use crate::theme::color as c;

const HEADER_HEIGHT: f32 = 56.0;
const STATUS_HEIGHT: f32 = 30.0;
const SIDEBAR_COLLAPSED: f32 = 64.0;
const SIDEBAR_EXPANDED: f32 = 240.0;
const CONTENT_MAX_WIDTH: f32 = 1400.0;

const TAB_MIN_WIDTH: f32 = 104.0;
const TAB_MAX_WIDTH: f32 = 208.0;
const TAB_GAP: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum WorkspacePage {
    Dashboard,
    Company,
    Customers,
    Suppliers,
    Products,
    Purchase,
    Sales,
    Stock,
    Invoices,
    Accounts,
    Reports,
    Settings,
    UserPreferences,
}

#[derive(Clone, Copy)]
enum NavIcon {
    Dashboard,
    Building,
    Person,
    Truck,
    Box,
    Purchase,
    Sales,
    Stock,
    Invoices,
    Accounts,
    Reports,
    Settings,
    Profile,
}

const NAV: &[(&str, &[(WorkspacePage, &str)])] = &[
    ("WORKSPACE", &[(WorkspacePage::Dashboard, "Overview")]),
    (
        "MASTERS",
        &[
            (WorkspacePage::Company, "Company settings"),
            (WorkspacePage::Customers, "Customers"),
            (WorkspacePage::Suppliers, "Suppliers"),
            (WorkspacePage::Products, "Products and medicines"),
        ],
    ),
    (
        "TRANSACTIONS",
        &[
            (WorkspacePage::Purchase, "Purchase"),
            (WorkspacePage::Sales, "Sales invoice"),
            (WorkspacePage::Stock, "Stock"),
            (WorkspacePage::Invoices, "Invoices"),
        ],
    ),
    (
        "ACCOUNTS & REPORTS",
        &[
            (WorkspacePage::Accounts, "Accounts"),
            (WorkspacePage::Reports, "Reports"),
        ],
    ),
    ("SYSTEM", &[(WorkspacePage::Settings, "Settings")]),
];

impl WorkspacePage {
    fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Company => "Company settings",
            Self::Customers => "Customers",
            Self::Suppliers => "Suppliers",
            Self::Products => "Products and medicines",
            Self::Purchase => "Purchase",
            Self::Sales => "Sales invoice",
            Self::Stock => "Stock",
            Self::Invoices => "Invoices",
            Self::Accounts => "Accounts",
            Self::Reports => "Reports",
            Self::Settings => "System settings",
            Self::UserPreferences => "User preferences",
        }
    }

    fn icon(self) -> NavIcon {
        match self {
            Self::Dashboard => NavIcon::Dashboard,
            Self::Company => NavIcon::Building,
            Self::Customers => NavIcon::Person,
            Self::Suppliers => NavIcon::Truck,
            Self::Products => NavIcon::Box,
            Self::Purchase => NavIcon::Purchase,
            Self::Sales => NavIcon::Sales,
            Self::Stock => NavIcon::Stock,
            Self::Invoices => NavIcon::Invoices,
            Self::Accounts => NavIcon::Accounts,
            Self::Reports => NavIcon::Reports,
            Self::Settings => NavIcon::Settings,
            Self::UserPreferences => NavIcon::Profile,
        }
    }
}

// ------------------------------------------------------------------ helpers

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Global animation duration (0 when the user prefers reduced motion).
fn anim(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(Id::unique("aster_anim_time")))
        .unwrap_or(0.14)
}

fn notification_bell(ui: &mut egui::Ui, unread: i64) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 36.0), Sense::click());

    let background = if response.is_pointer_button_down_on() {
        crate::theme::color::PRIMARY_CONTAINER
    } else if response.hovered() {
        crate::theme::color::BACKGROUND
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(
        rect,
        CornerRadius::same(crate::theme::radius::MD),
        background,
    );

    let icon_color = if response.hovered() {
        crate::theme::color::PRIMARY
    } else {
        crate::theme::color::ON_SURFACE_VARIANT
    };
    ui.put(
        Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
        egui_lucide::Lucide::Bell
            .size(20.0)
            .color(icon_color)
            .stroke_width(2.25)
            .image(),
    );

    if unread > 0 {
        let label = if unread > 9 {
            "9+".to_string()
        } else {
            unread.to_string()
        };

        let width = if unread > 9 { 23.0 } else { 17.0 };
        let badge = Rect::from_center_size(
            Pos2::new(rect.right() - 1.0, rect.top() + 3.0),
            Vec2::new(width, 17.0),
        );

        ui.painter().rect_filled(
            badge,
            CornerRadius::same(crate::theme::radius::LG),
            crate::theme::color::ERROR,
        );

        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.0),
            crate::theme::color::SURFACE,
        );
    }

    response
}

fn notification_accent(event_type: &str) -> Color32 {
    let kind = event_type.to_ascii_lowercase();

    if kind.contains("sale") || kind.contains("invoice") {
        crate::theme::color::SUCCESS
    } else if kind.contains("purchase") {
        crate::theme::color::PRIMARY
    } else if kind.contains("stock") || kind.contains("expir") {
        crate::theme::color::WARNING
    } else if kind.contains("error") {
        crate::theme::color::ERROR
    } else {
        crate::theme::color::ON_SURFACE_VARIANT
    }
}

/// Lucide icon matching `notification_accent`'s event kinds.
fn notification_icon(event_type: &str) -> egui_lucide::Lucide {
    let kind = event_type.to_ascii_lowercase();

    if kind.contains("sale") || kind.contains("invoice") {
        egui_lucide::Lucide::ReceiptText
    } else if kind.contains("purchase") {
        egui_lucide::Lucide::Package
    } else if kind.contains("stock") || kind.contains("expir") {
        egui_lucide::Lucide::TriangleAlert
    } else if kind.contains("error") {
        egui_lucide::Lucide::CircleX
    } else {
        egui_lucide::Lucide::Bell
    }
}

fn show_notification_popover(ctx: &egui::Context, app: &mut AsterApp, anchor: Option<Rect>) {
    let open_id = Id::unique("aster_notification_panel_open");
    let rect_id = Id::unique("aster_notification_panel_rect");
    let animation_id = Id::unique("aster_notification_panel_animation");

    let mut open = ctx.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));

    // Close when clicking outside both the bell and the panel.
    if open && ctx.input(|i| i.pointer.any_click()) {
        if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
            let panel_rect = ctx.data(|d| d.get_temp::<Rect>(rect_id));

            let inside_panel = panel_rect.is_some_and(|r| r.contains(pointer));
            let inside_bell = anchor.is_some_and(|r| r.contains(pointer));

            if !inside_panel && !inside_bell {
                open = false;
            }
        }
    }

    ctx.data_mut(|d| d.insert_temp(open_id, open));

    // Coordinated open/close animation: one eased progress value drives
    // opacity, vertical position, and (through the painter opacity) the
    // border and shadow, so they fade/slide together. 240ms sits inside the
    // 220-260ms closing window; egui's cubic_in_out is flipped internally
    // for the closing direction, giving a smooth ease-in when disappearing.
    // `animate_bool_*` keeps returning a decaying value after `open` flips
    // to false, so the Area below stays alive and keeps rendering while the
    // closing animation runs; it is only dropped once progress reaches 0.
    // Reduced motion (anim == 0) jumps straight to the target, as before.
    let progress = if anim(ctx) == 0.0 {
        if open { 1.0 } else { 0.0 }
    } else {
        ctx.animate_bool_with_time_and_easing(
            animation_id,
            open,
            0.24,
            egui::emath::easing::cubic_in_out,
        )
    };

    if progress <= 0.001 {
        ctx.data_mut(|d| d.remove::<Rect>(rect_id));
        return;
    }

    if progress < 1.0 {
        ctx.request_repaint();
    }

    let Some(anchor) = anchor else {
        return;
    };

    let screen = ctx.content_rect();
    let panel_width = 380.0;
    let gutter_sm = crate::theme::space::GUTTER_SM;

    let x = (anchor.right() - panel_width).clamp(
        screen.left() + gutter_sm,
        screen.right() - panel_width - gutter_sm,
    );

    // Opening settles down from 8px above its resting place; closing drifts
    // up by ~4px. The switch is continuous: the multiplier only changes
    // while progress is at 1.0 (closing starts) or 0.0 (opening starts).
    let travel = if open { 8.0 } else { 4.0 };
    let y = anchor.bottom() + gutter_sm - (1.0 - progress) * travel;

    let area = egui::Area::new(Id::unique("aster_notification_panel_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            ui.set_width(panel_width);
            // Controlled popover opacity: at progress 1.0 the panel is fully
            // opaque (and stays so while open); during the 240ms open/close
            // transitions this eased value fades the whole surface together.
            // Because it is applied to this Area's painter before the Frame
            // is built, the fill, border, shadow, and contents all fade as
            // one coordinated unit.
            ui.set_opacity(progress);

            // ASTER theme surfaces (theme.rs): the panel itself is SURFACE,
            // sitting one step above the lavender-grey workspace canvas
            // (BACKGROUND #F6F5F9), with an OUTLINE_VARIANT border carrying a
            // subtle lavender tint toward PRIMARY. No hardcoded colours.
            let panel_fill = crate::theme::color::SURFACE;
            let border_color = crate::theme::lerp_color(
                crate::theme::color::OUTLINE_VARIANT,
                crate::theme::color::PRIMARY,
                0.25,
            );
            egui::Frame::new()
                .fill(panel_fill)
                .stroke(Stroke::new(1.0_f32, border_color))
                .corner_radius(CornerRadius::same(crate::theme::radius::LG))
                // egui 0.33 native soft shadow (epaint::Shadow, re-exported as
                // egui::Shadow): a rounded-rect shape with feathered/blurred
                // edges, painted by Frame::paint immediately behind the panel
                // fill in the same foreground layer, so it can never cover the
                // panel contents. ~7px drop, minimal spread, and now a much
                // wider blur (26, up from 16) so the penumbra spreads the
                // falloff further and the shadow edge no longer reads as a
                // sharp outline. Warm charcoal via `from_rgba_unmultiplied`
                // (the previous custom shadow misused
                // `from_rgba_premultiplied` with unscaled RGB, which blended
                // brighter than the background as a white halo).
                .shadow(egui::Shadow {
                    offset: [0, 7],
                    blur: 26,
                    spread: 1,
                    color: egui::Color32::from_rgba_unmultiplied(0x32, 0x2C, 0x38, 92),
                })
                .inner_margin(egui::Margin::same(crate::theme::space::GUTTER_MD as i8))
                .show(ui, |ui| {
                    // Header: flat title row with an unread-count pill,
                    // a quiet subtitle, and compact actions on the right
                    // (mark all read + icon close button).
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;

                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Notifications")
                                        .font(crate::theme::type_scale::headline_md())
                                        .color(crate::theme::color::ON_SURFACE),
                                );

                                if app.notification_center.unread_count > 0 {
                                    egui::Frame::new()
                                        .fill(crate::theme::color::PRIMARY)
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(6, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(
                                                    app.notification_center.unread_count.to_string(),
                                                )
                                                .font(crate::theme::type_scale::label_sm())
                                                .strong()
                                                .color(c::SURFACE),
                                            );
                                        });
                                }
                            });

                            ui.label(
                                RichText::new(if app.notification_center.unread_count > 0 {
                                    format!("{} unread", app.notification_center.unread_count)
                                } else {
                                    "All caught up".to_owned()
                                })
                                .font(crate::theme::type_scale::label_sm())
                                .color(crate::theme::color::ON_SURFACE_VARIANT),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            // Close: quiet icon button (rightmost).
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    8.0,
                                    crate::theme::color::PRIMARY_CONTAINER.gamma_multiply(0.55),
                                );
                                ui.ctx()
                                    .set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.put(
                                Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
                                egui_lucide::Lucide::X
                                    .size(15.0)
                                    .color(crate::theme::color::ON_SURFACE_VARIANT)
                                    .stroke_width(2.25)
                                    .image(),
                            );
                            if resp.clicked() {
                                open = false;
                            }

                            if app.notification_center.unread_count > 0 {
                                ui.add_space(4.0);
                                let button = ui.add(
                                    egui::Button::new(
                                        RichText::new("Mark all read")
                                            .font(crate::theme::type_scale::label_sm())
                                            .color(crate::theme::color::PRIMARY),
                                    )
                                    .frame(false),
                                );

                                if button.clicked() {
                                    app.notification_center
                                        .mark_all_read(app.db.as_ref(), &app.current_user);
                                }
                            }
                        });
                    });

                    ui.add_space(crate::theme::space::GUTTER_SM);
                    ui.separator();
                    ui.add_space(crate::theme::space::GUTTER_SM);

                    // Clone the records so read actions can safely refresh
                    // the notification centre while the list is displayed.
                    let items = app.notification_center.items.clone();

                    if items.is_empty() {
                        ui.add_space(crate::theme::space::SECTION);

                        ui.vertical_centered(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                            ui.painter().circle_filled(
                                icon_rect.center(),
                                28.0,
                                crate::theme::lerp_color(
                                    crate::theme::color::SURFACE,
                                    crate::theme::color::SUCCESS,
                                    0.16,
                                ),
                            );
                            ui.put(
                                Rect::from_center_size(icon_rect.center(), Vec2::splat(26.0)),
                                egui_lucide::Lucide::CircleCheck
                                    .size(26.0)
                                    .color(crate::theme::color::SUCCESS)
                                    .stroke_width(2.25)
                                    .image(),
                            );

                            ui.add_space(crate::theme::space::GUTTER_SM);

                            ui.label(
                                RichText::new("You're all caught up")
                                    .font(crate::theme::type_scale::body_md())
                                    .color(crate::theme::color::ON_SURFACE),
                            );

                            ui.add_space(crate::theme::space::GUTTER_XS);

                            ui.label(
                                RichText::new("New activity will appear here.")
                                    .font(crate::theme::type_scale::label_sm())
                                    .color(crate::theme::color::ON_SURFACE_VARIANT),
                            );
                        });

                        ui.add_space(crate::theme::space::SECTION);
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("aster_notification_list")
                            .max_height(380.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for item in items {
                                    let accent = notification_accent(&item.event_type);

                                    // Hover feedback that eases in/out over
                                    // 150ms instead of snapping, keyed per
                                    // notification so each item animates
                                    // independently. Reduced motion snaps.
                                    let item_rect = ui.available_rect_before_wrap();
                                    let is_hovered = ui.rect_contains_pointer(item_rect);
                                    let hover = if anim(ui.ctx()) == 0.0 {
                                        if is_hovered { 1.0 } else { 0.0 }
                                    } else {
                                        ui.ctx().animate_bool_with_time(
                                            Id::unique(("aster_notification_item_hover", item.id)),
                                            is_hovered,
                                            0.15,
                                        )
                                    };

                                    // Flat modern row: read items sit on
                                    // the panel surface and lift to
                                    // SURFACE_LOW on hover; unread items
                                    // carry a soft PRIMARY_CONTAINER tint
                                    // that deepens slightly on hover. No
                                    // per-item border.
                                    let background = if item.is_read {
                                        crate::theme::lerp_color(
                                            crate::theme::color::SURFACE,
                                            crate::theme::color::SURFACE_LOW,
                                            hover,
                                        )
                                    } else {
                                        crate::theme::lerp_color(
                                            crate::theme::color::PRIMARY_CONTAINER,
                                            crate::theme::lerp_color(
                                                crate::theme::color::PRIMARY_CONTAINER,
                                                crate::theme::color::PRIMARY_SOFT,
                                                0.25,
                                            ),
                                            hover,
                                        )
                                    };

                                    egui::Frame::new()
                                        .fill(background)
                                        .corner_radius(CornerRadius::same(crate::theme::radius::MD))
                                        .inner_margin(Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            ui.horizontal_top(|ui| {
                                                let (icon_rect, _) = ui.allocate_exact_size(
                                                    Vec2::splat(32.0),
                                                    Sense::hover(),
                                                );

                                                ui.painter().rect_filled(
                                                    icon_rect,
                                                    9.0,
                                                    crate::theme::lerp_color(
                                                        crate::theme::color::SURFACE,
                                                        accent,
                                                        0.16,
                                                    ),
                                                );
                                                ui.put(
                                                    Rect::from_center_size(
                                                        icon_rect.center(),
                                                        Vec2::splat(17.0),
                                                    ),
                                                    notification_icon(&item.event_type)
                                                        .size(17.0)
                                                        .color(accent)
                                                        .stroke_width(2.25)
                                                        .image(),
                                                );

                                                ui.add_space(10.0);

                                                ui.vertical(|ui| {
                                                    ui.set_width(ui.available_width());

                                                    ui.horizontal(|ui| {
                                                        let title = RichText::new(&item.title)
                                                            .font(
                                                                crate::theme::type_scale::label_lg(),
                                                            )
                                                            .color(
                                                                crate::theme::color::ON_SURFACE,
                                                            );
                                                        let title = if item.is_read {
                                                            title
                                                        } else {
                                                            title.strong()
                                                        };
                                                        ui.label(title);

                                                        if !item.is_read {
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    let (dot, _) = ui.allocate_exact_size(
                                                                        Vec2::splat(7.0),
                                                                        Sense::hover(),
                                                                    );

                                                                    ui.painter().circle_filled(
                                                                        dot.center(),
                                                                        3.5,
                                                                        crate::theme::color::PRIMARY,
                                                                    );
                                                                },
                                                            );
                                                        }
                                                    });

                                                    ui.add_space(crate::theme::space::GUTTER_XS);

                                                    ui.label(
                                                        RichText::new(&item.message)
                                                            .font(
                                                                crate::theme::type_scale::body_sm(),
                                                            )
                                                            .color(
                                                                crate::theme::color::ON_SURFACE_VARIANT,
                                                            ),
                                                    );

                                                    ui.add_space(crate::theme::space::GUTTER_SM);

                                                    ui.horizontal(|ui| {
                                                        let timestamp = item
                                                            .created_at
                                                            .chars()
                                                            .take(16)
                                                            .collect::<String>()
                                                            .replace('T', " · ");

                                                        ui.label(
                                                            RichText::new(timestamp)
                                                                .font(
                                                                    crate::theme::type_scale::label_sm(),
                                                                )
                                                                .color(
                                                                    crate::theme::color::ON_SURFACE_VARIANT,
                                                                ),
                                                        );

                                                        if !item.is_read {
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    let button = ui.add(
                                                                        egui::Button::new(
                                                                            RichText::new(
                                                                                "Mark read",
                                                                            )
                                                                            .font(
                                                                                crate::theme::type_scale::label_sm(),
                                                                            )
                                                                            .color(
                                                                                crate::theme::color::PRIMARY,
                                                                            ),
                                                                        )
                                                                        .frame(false),
                                                                    );

                                                                    if button.clicked() {
                                                                        app.notification_center
                                                                            .mark_read(
                                                                                app.db.as_ref(),
                                                                                &app.current_user,
                                                                                item.id,
                                                                            );
                                                                    }
                                                                },
                                                            );
                                                        }
                                                    });
                                                });
                                            });
                                        });

                                    // Clearer separation between items.
                                    ui.add_space(crate::theme::space::GUTTER_SM);
                                }
                            });
                    }
                });
        });

    // Remember the panel bounds for reliable outside-click detection.
    ctx.data_mut(|d| {
        d.insert_temp(rect_id, area.response.rect);
        d.insert_temp(open_id, open);
    });
}

fn initials_of(app: &AsterApp) -> String {
    let initials = app
        .display_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if initials.is_empty() {
        app.current_user
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "U".to_string())
    } else {
        initials
    }
}

/// Fades and slides content in once when a page is first shown.
fn reveal(ui: &mut egui::Ui, key: &'static str, index: usize, content: impl FnOnce(&mut egui::Ui)) {
    let ctx = ui.ctx().clone();
    let now = ui.input(|i| i.time);
    let start = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique(key), || now));
    let t = if anim(&ctx) == 0.0 {
        1.0
    } else {
        (((now - start) - index as f64 * 0.06) / 0.32).clamp(0.0, 1.0) as f32
    };
    let eased = 1.0 - (1.0 - t).powi(3);
    if t < 1.0 {
        ctx.request_repaint();
    }
    ui.vertical(|ui| {
        ui.set_opacity(eased);
        ui.add_space((1.0 - eased) * 10.0);
        content(ui);
    });
}

impl AsterApp {
    pub(crate) fn show_main(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        // Login -> workspace: set_stage(Stage::Main) sends Maximized(true)
        // but the viewport may take a frame to apply. Rendering the workspace
        // at the old login size causes a squish flash. Guard for up to three
        // frames, painting only the canvas until the viewport reaches the
        // configured minimum size.
        let guard_id = Id::unique("aster_main_resize_guard");
        let remaining = ctx.data(|d| d.get_temp::<u8>(guard_id)).unwrap_or(0);

        let inner_rect = ctx.input(|i| i.viewport().inner_rect);
        let below_workspace_size = inner_rect.map_or(true, |rect| {
            rect.width() < MAIN_MIN_SIZE[0] || rect.height() < MAIN_MIN_SIZE[1]
        });

        if below_workspace_size && remaining > 0 {
            ctx.data_mut(|d| d.insert_temp(guard_id, remaining - 1));
            ui.painter().rect_filled(ui.max_rect(), 0.0, c::BACKGROUND);
            ctx.request_repaint();
            return;
        }

        ctx.data_mut(|d| d.remove::<u8>(guard_id));

        if !self.notification_center.loaded {
            self.refresh_notifications();
        }
        if let Some(result) = self.invoice_export.poll() {
            match result {
                Ok(message) => {
                    self.notification_center
                        .success_toast(format!("Invoice documents saved successfully. {message}"));
                }
                Err(error) => {
                    self.notification_center
                        .error_toast(format!("Invoice document generation failed: {error}"));
                }
            }
        }
        if self.invoice_export.is_running() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }

        ctx.data_mut(|d| {
            d.insert_temp(
                Id::unique("aster_anim_time"),
                if self.reduced_motion {
                    0.0_f32
                } else {
                    0.14_f32
                },
            )
        });

        // Keyboard shortcuts: Ctrl+W closes the tab, Ctrl+Tab cycles tabs.
        let (close_current, next_tab) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::W),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Tab),
            )
        });
        if close_current {
            self.close_page(self.workspace_page);
        }
        if next_tab && !self.open_pages.is_empty() {
            let index = self
                .open_pages
                .iter()
                .position(|p| *p == self.workspace_page)
                .unwrap_or(0);
            self.workspace_page = self.open_pages[(index + 1) % self.open_pages.len()];
        }

        // Restart entrance animations whenever a page is left.
        if self.workspace_page != WorkspacePage::UserPreferences {
            ctx.data_mut(|d| d.remove::<f64>(Id::unique("aster_prefs_enter")));
        }
        if self.workspace_page != WorkspacePage::Dashboard {
            ctx.data_mut(|d| d.remove::<f64>(Id::unique("aster_dash_enter")));
        }

        // ---------------------------------------------------------------- header
        let mut notification_anchor: Option<Rect> = None;
        egui::Panel::top("main_header")
            .exact_size(HEADER_HEIGHT)
            .frame(egui::Frame::new().fill(c::SURFACE))
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().hline(
                    full.x_range(),
                    full.bottom() - 0.5,
                    Stroke::new(1.0_f32, c::OUTLINE_VARIANT),
                );

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(22.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(150.0, HEADER_HEIGHT),
                        egui::Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("ASTER")
                                    .font(crate::theme::brand_font(24.0))
                                    .color(c::PRIMARY),
                            );
                            ui.label(
                                RichText::new("Billing")
                                    .font(crate::theme::body(9.0))
                                    .strong()
                                    .color(c::OUTLINE),
                            );
                        },
                    );

                    ui.add_space(8.0);
                    let (div, _) = ui.allocate_exact_size(Vec2::new(1.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(div, 0.0, c::OUTLINE_VARIANT);
                    ui.add_space(12.0);

                    let tabs_width = (ui.available_width() - 409.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(tabs_width, HEADER_HEIGHT),
                        egui::Layout::left_to_right(Align::Min),
                        |ui| show_open_tabs(ui, self),
                    );

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(16.0);

                        if profile_button(ui, self).clicked() {
                            self.open_page(WorkspacePage::UserPreferences);
                        }

                        ui.add_space(10.0);

                        let bell = notification_bell(ui, self.notification_center.unread_count);

                        if bell.clicked() {
                            let id = Id::unique("aster_notification_panel_open");
                            let currently_open =
                                ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false));

                            ctx.data_mut(|d| d.insert_temp(id, !currently_open));
                        }

                        notification_anchor = Some(bell.rect);

                        ui.add_space(6.0);

                        let menu = ui.menu_button(
                            RichText::new("   ")
                                .font(crate::theme::body(22.0))
                                .color(Color32::TRANSPARENT),
                            |ui| {
                                ui.set_min_width(248.0);
                                ui.spacing_mut().item_spacing.y = 4.0;

                                // Header block, aligned with the row
                                // icon column below.
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.label(
                                            RichText::new("ASTER")
                                                .font(crate::theme::label(11.0))
                                                .strong()
                                                .color(crate::theme::color::PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new("Application")
                                                .font(crate::theme::type_scale::label_sm())
                                                .color(crate::theme::color::ON_SURFACE_VARIANT),
                                        );
                                    });
                                });

                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);

                                let update_clicked = {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 38.0),
                                        Sense::click(),
                                    );
                                    if resp.hovered() {
                                        ui.painter().rect_filled(rect, 8.0, c::PRIMARY_CONTAINER);
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let icon_color = if resp.hovered() {
                                        c::PRIMARY
                                    } else {
                                        c::ON_SURFACE_VARIANT
                                    };
                                    ui.put(
                                        Rect::from_center_size(
                                            rect.left_center() + Vec2::new(20.0, 0.0),
                                            Vec2::splat(17.0),
                                        ),
                                        egui_lucide::Lucide::RefreshCw
                                            .size(17.0)
                                            .color(icon_color)
                                            .stroke_width(2.25)
                                            .image(),
                                    );
                                    ui.painter().text(
                                        rect.left_center() + Vec2::new(46.0, 0.0),
                                        egui::Align2::LEFT_CENTER,
                                        "Check for updates",
                                        crate::theme::label(13.0),
                                        c::ON_SURFACE,
                                    );
                                    resp.clicked()
                                };
                                if update_clicked {
                                    self.notification_center
                                        .info_toast("Update checking is not available yet.");
                                    ui.close();
                                }

                                let help_clicked = {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 38.0),
                                        Sense::click(),
                                    );
                                    if resp.hovered() {
                                        ui.painter().rect_filled(rect, 8.0, c::PRIMARY_CONTAINER);
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let icon_color = if resp.hovered() {
                                        c::PRIMARY
                                    } else {
                                        c::ON_SURFACE_VARIANT
                                    };
                                    ui.put(
                                        Rect::from_center_size(
                                            rect.left_center() + Vec2::new(20.0, 0.0),
                                            Vec2::splat(17.0),
                                        ),
                                        egui_lucide::Lucide::BookOpen
                                            .size(17.0)
                                            .color(icon_color)
                                            .stroke_width(2.25)
                                            .image(),
                                    );
                                    ui.painter().text(
                                        rect.left_center() + Vec2::new(46.0, 0.0),
                                        egui::Align2::LEFT_CENTER,
                                        "Help",
                                        crate::theme::label(13.0),
                                        c::ON_SURFACE,
                                    );
                                    resp.clicked()
                                };
                                if help_clicked {
                                    self.document_viewer
                                        .open("Help", include_str!("../../docs/help.md"));
                                    ui.close();
                                }

                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);

                                // About ASTER: disabled row, same layout.
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 38.0),
                                    Sense::hover(),
                                );
                                ui.put(
                                    Rect::from_center_size(
                                        rect.left_center() + Vec2::new(20.0, 0.0),
                                        Vec2::splat(17.0),
                                    ),
                                    egui_lucide::Lucide::Info
                                        .size(17.0)
                                        .color(c::OUTLINE)
                                        .stroke_width(2.25)
                                        .image(),
                                );
                                ui.painter().text(
                                    rect.left_center() + Vec2::new(46.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    "About ASTER",
                                    crate::theme::label(13.0),
                                    c::OUTLINE,
                                );
                            },
                        );
                        ui.put(
                            Rect::from_center_size(menu.response.rect.center(), Vec2::splat(20.0)),
                            egui_lucide::Lucide::EllipsisVertical
                                .size(20.0)
                                .color(crate::theme::color::ON_SURFACE_VARIANT)
                                .stroke_width(2.25)
                                .image(),
                        );
                    });
                });
            });

        show_notification_popover(&ctx, self, notification_anchor);

        // ------------------------------------------------------------ status bar
        egui::Panel::bottom("status_bar")
            .exact_size(STATUS_HEIGHT)
            .frame(egui::Frame::new().fill(c::SURFACE))
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().hline(
                    full.x_range(),
                    full.top() + 0.5,
                    Stroke::new(1.0_f32, c::OUTLINE_VARIANT),
                );
                let connected = self.db.is_some();
                ui.horizontal_centered(|ui| {
                    ui.add_space(18.0);
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(
                        dot.center(),
                        3.5,
                        if connected { c::SUCCESS } else { c::ERROR },
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if connected {
                            "Database connected"
                        } else {
                            "Database unavailable"
                        })
                        .font(crate::theme::body(12.0))
                        .color(c::ON_SURFACE_VARIANT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new(format!(
                                "FY {}–{}   ·   {}",
                                self.selected_year,
                                self.selected_year + 1,
                                self.date_text
                            ))
                            .font(crate::theme::body(12.0))
                            .color(c::ON_SURFACE_VARIANT),
                        );
                    });
                });
            });

        // --------------------------------------------------------------- sidebar
        let sidebar_target = !self.sidebar_collapsed;
        let sidebar_progress = if self.reduced_motion {
            if sidebar_target { 1.0 } else { 0.0 }
        } else {
            ctx.animate_bool_with_time(
                egui::Id::unique("aster_sidebar_animation"),
                sidebar_target,
                0.2,
            )
        };
        if sidebar_progress > 0.0 && sidebar_progress < 1.0 {
            ctx.request_repaint();
        }
        let sidebar_width =
            SIDEBAR_COLLAPSED + sidebar_progress * (SIDEBAR_EXPANDED - SIDEBAR_COLLAPSED);
        let compact_navigation = sidebar_progress < 0.55;
        let tooltips = self.show_tooltips;

        egui::Panel::left("navigation")
            .resizable(false)
            .exact_size(sidebar_width)
            .frame(
                egui::Frame::new()
                    .fill(c::SURFACE)
                    .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(14.0);

                if compact_navigation {
                    ui.vertical_centered(|ui| {
                        if collapse_button(ui, true).clicked() {
                            self.sidebar_collapsed = false;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.label(
                            RichText::new("NAVIGATION")
                                .font(crate::theme::body(11.0))
                                .strong()
                                .color(c::OUTLINE),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(12.0);
                            if collapse_button(ui, false).clicked() {
                                self.sidebar_collapsed = true;
                            }
                        });
                    });
                }
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (group, items) in NAV {
                            nav_group(ui, group, compact_navigation);
                            for (page, label) in items.iter() {
                                nav_item(
                                    ui,
                                    &mut self.workspace_page,
                                    *page,
                                    label,
                                    compact_navigation,
                                    tooltips,
                                );
                            }
                        }
                        ui.add_space(12.0);
                    });
            });

        if !self.open_pages.contains(&self.workspace_page) {
            self.open_page(self.workspace_page);
            ctx.request_repaint();
        }

        // --------------------------------------------------------------- content
        let d = crate::theme::density(&ctx);
        let margin = if d == crate::theme::Density::Compact {
            Margin::symmetric(16, 12)
        } else {
            Margin::symmetric(24, 20)
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(c::BACKGROUND).inner_margin(margin))
            .show(ui, |ui| {
                let available = ui.available_width();
                let width = available.min(CONTENT_MAX_WIDTH);
                let pad = ((available - width) / 2.0).max(0.0);

                // Pages that manage their own bounded list/editor scrolling.
                let own_scroll = matches!(
                    self.workspace_page,
                    WorkspacePage::Products
                        | WorkspacePage::Customers
                        | WorkspacePage::Suppliers
                        | WorkspacePage::Purchase
                        | WorkspacePage::Sales
                        | WorkspacePage::Stock
                        | WorkspacePage::Accounts
                        | WorkspacePage::Invoices
                );

                if own_scroll {
                    ui.horizontal_top(|ui| {
                        ui.add_space(pad);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, ui.available_height()),
                            egui::Layout::top_down(Align::Min),
                            |ui| show_page(ui, self),
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("aster_workspace_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.add_space(pad);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(width, 0.0),
                                    egui::Layout::top_down(Align::Min),
                                    |ui| {
                                        show_page(ui, self);
                                        ui.add_space(24.0);
                                    },
                                );
                            });
                        });
                }
            });

        self.notification_center.show_toasts(&ctx);
        self.pdf_viewer.show(&ctx);
        self.document_viewer.show(&ctx);
    }
}

fn show_page(ui: &mut egui::Ui, app: &mut AsterApp) {
    match app.workspace_page {
        WorkspacePage::Dashboard => super::dashboard::show(ui, app),
        WorkspacePage::UserPreferences => show_user_preferences(ui, app),
        WorkspacePage::Company => super::company_settings::show(ui, app),
        WorkspacePage::Customers => super::customer_master::show(ui, app),
        WorkspacePage::Suppliers => super::supplier_master::show(ui, app),
        WorkspacePage::Products => super::product_master::show(ui, app),
        WorkspacePage::Purchase => super::purchase_entry::show(ui, app),
        WorkspacePage::Sales => super::sales_invoice::show(ui, app),
        WorkspacePage::Stock => super::stock::show(ui, app),
        WorkspacePage::Invoices => super::invoices::show(ui, app),
        WorkspacePage::Accounts => super::accounts::show(ui, app),
        WorkspacePage::Reports => super::reports::show(ui, app),
        WorkspacePage::Settings => super::settings::show(ui, app),
    }
}

// ---------------------------------------------------------------------- tabs

/// Browser / file-explorer style tab strip: tabs share the available width,
/// shrink down to a minimum as more are opened, then scroll. The active tab
/// is joined to the page below it.
fn show_open_tabs(ui: &mut egui::Ui, app: &mut AsterApp) {
    let ctx = ui.ctx().clone();
    let anim_time = anim(&ctx);
    let open_pages = app.open_pages.clone();
    let count = open_pages.len().max(1) as f32;
    let strip = ui.available_width();
    let ideal = ((strip - (count - 1.0) * TAB_GAP) / count)
        .clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH)
        .floor();

    let last_selected_id = Id::unique("aster_last_selected_tab");
    let last_selected: Option<WorkspacePage> = ui.data(|d| d.get_temp(last_selected_id));
    let selection_changed = last_selected != Some(app.workspace_page);
    ui.data_mut(|d| d.insert_temp(last_selected_id, app.workspace_page));

    let mut close_page = None;
    let mut select_page = None;

    egui::ScrollArea::horizontal()
        .id_salt("aster_open_workspace_tabs")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(TAB_GAP, 0.0);
                for (index, page) in open_pages.iter().copied().enumerate() {
                    let selected = app.workspace_page == page;
                    let closable = page != WorkspacePage::Dashboard;
                    let next_selected = open_pages
                        .get(index + 1)
                        .map(|next| *next == app.workspace_page)
                        .unwrap_or(false);

                    // New tabs grow in from zero width; resizing is smooth.
                    let width_id = Id::unique(("aster_tab_width", page));
                    let born_id = width_id.with("born");
                    let first_frame = !ui.data(|d| d.get_temp::<bool>(born_id).unwrap_or(false));
                    if first_frame {
                        ui.data_mut(|d| d.insert_temp(born_id, true));
                        if anim_time > 0.0 {
                            ctx.animate_value_with_time(width_id, 0.0, 0.0);
                        }
                    }
                    let width = ctx
                        .animate_value_with_time(width_id, ideal, anim_time * 1.6)
                        .max(1.0);

                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, HEADER_HEIGHT), Sense::click());
                    let hover_t = ctx.animate_bool_with_time(
                        width_id.with("hover"),
                        response.hovered(),
                        anim_time,
                    );
                    let sel_t =
                        ctx.animate_bool_with_time(width_id.with("sel"), selected, anim_time * 1.3);

                    let cy = rect.top() + 34.0;
                    let painter = ui.painter();

                    // Hover pill for inactive tabs
                    if hover_t > 0.0 && sel_t < 1.0 {
                        let pill = Rect::from_min_max(
                            Pos2::new(rect.left() + 1.0, rect.top() + 16.0),
                            Pos2::new(rect.right() - 1.0, rect.bottom() - 6.0),
                        );
                        painter.rect_filled(
                            pill,
                            8.0,
                            c::SURFACE_CONTAINER.gamma_multiply(hover_t * (1.0 - sel_t)),
                        );
                    }

                    // Active tab: merges with the page below
                    if sel_t > 0.0 {
                        let top = CornerRadius {
                            nw: 10,
                            ne: 10,
                            sw: 0,
                            se: 0,
                        };
                        let inner_top = CornerRadius {
                            nw: 9,
                            ne: 9,
                            sw: 0,
                            se: 0,
                        };
                        let outer =
                            Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 14.0), rect.max);
                        painter.rect_filled(outer, top, c::OUTLINE_VARIANT.gamma_multiply(sel_t));
                        let inner = Rect::from_min_max(
                            outer.min + Vec2::new(1.0, 1.0),
                            outer.max - Vec2::new(1.0, 0.0),
                        );
                        painter.rect_filled(inner, inner_top, c::BACKGROUND.gamma_multiply(sel_t));
                        let accent = Rect::from_min_max(
                            Pos2::new(inner.left() + 12.0, inner.top()),
                            Pos2::new(inner.right() - 12.0, inner.top() + 2.0),
                        );
                        painter.rect_filled(accent, 1.0, c::PRIMARY.gamma_multiply(sel_t));
                    }

                    // Divider between two idle neighbours
                    if !selected && !next_selected && index + 1 < open_pages.len() {
                        painter.vline(
                            rect.right() + TAB_GAP / 2.0,
                            (cy - 8.0)..=(cy + 8.0),
                            Stroke::new(1.0_f32, c::OUTLINE_VARIANT.gamma_multiply(1.0 - hover_t)),
                        );
                    }

                    // Icon + title
                    let text_color = mix(c::ON_SURFACE_VARIANT, c::PRIMARY, sel_t);
                    let show_icon = width >= 120.0;
                    let text_x = rect.left() + if show_icon { 38.0 } else { 14.0 };
                    if show_icon {
                        draw_icon(
                            ui,
                            Pos2::new(rect.left() + 21.0, cy),
                            page.icon(),
                            text_color,
                        );
                    }
                    let painter = ui.painter();
                    let reserve = if closable { 32.0 } else { 14.0 };
                    let avail = (rect.right() - reserve - text_x).max(0.0);
                    if avail > 18.0 {
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            page.title().to_owned(),
                            crate::theme::label_font(14.0),
                            text_color,
                        );
                        job.wrap.max_width = avail;
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        job.wrap.overflow_character = Some('…');
                        let galley = painter.layout_job(job);
                        painter.galley(
                            Pos2::new(text_x, cy - galley.size().y / 2.0),
                            galley,
                            text_color,
                        );
                    }

                    // Close button fades in on hover / selection
                    let mut close_clicked = false;
                    if closable {
                        let visible = hover_t.max(sel_t);
                        let close_rect = Rect::from_center_size(
                            Pos2::new(rect.right() - 18.0, cy),
                            Vec2::splat(20.0),
                        );
                        let close = ui.interact(close_rect, width_id.with("close"), Sense::click());
                        if visible > 0.05 {
                            let painter = ui.painter();
                            if close.hovered() {
                                painter.circle_filled(
                                    close_rect.center(),
                                    10.0,
                                    c::PRIMARY_CONTAINER,
                                );
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let c = close_rect.center();
                            let x = Stroke::new(
                                1.4_f32,
                                mix(
                                    c::OUTLINE,
                                    c::PRIMARY,
                                    if close.hovered() { 1.0 } else { 0.0 },
                                )
                                .gamma_multiply(visible),
                            );
                            painter.line_segment(
                                [c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)],
                                x,
                            );
                            painter.line_segment(
                                [c + Vec2::new(-3.0, 3.0), c + Vec2::new(3.0, -3.0)],
                                x,
                            );
                            if close.clicked() {
                                close_page = Some(page);
                                close_clicked = true;
                            }
                        }
                    }

                    if closable && response.middle_clicked() {
                        close_page = Some(page);
                        close_clicked = true;
                    }
                    if response.clicked() && !close_clicked {
                        select_page = Some(page);
                    }
                    if response.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if selected && selection_changed {
                        ui.scroll_to_rect(rect, None);
                    }
                    if width < 150.0 {
                        response.on_hover_text(page.title());
                    }
                }
            });
        });

    if let Some(page) = select_page {
        app.workspace_page = page;
    }
    if let Some(page) = close_page {
        ui.data_mut(|d| d.remove::<bool>(Id::unique(("aster_tab_width", page)).with("born")));
        app.close_page(page);
    }
}

fn profile_button(ui: &mut egui::Ui, app: &AsterApp) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(200.0, 44.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), anim(ui.ctx()));
    if hover_t > 0.0 {
        ui.painter()
            .rect_filled(rect, 10.0, c::SURFACE_SUBTLE.gamma_multiply(hover_t));
    }
    let avatar = Pos2::new(rect.left() + 24.0, rect.center().y);
    ui.painter().circle_filled(
        avatar,
        16.0,
        mix(c::PRIMARY_CONTAINER, c::PRIMARY_CONTAINER, hover_t),
    );
    ui.painter().text(
        avatar,
        egui::Align2::CENTER_CENTER,
        initials_of(app),
        FontId::proportional(12.5),
        c::PRIMARY,
    );
    let name = if app.display_name.is_empty() {
        &app.current_user
    } else {
        &app.display_name
    };
    ui.painter().text(
        Pos2::new(rect.left() + 48.0, rect.center().y - 2.0),
        egui::Align2::LEFT_BOTTOM,
        name,
        FontId::proportional(13.5),
        c::ON_SURFACE,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 48.0, rect.center().y + 1.0),
        egui::Align2::LEFT_TOP,
        format!("@{}  ·  Administrator", app.current_user),
        FontId::proportional(10.5),
        c::ON_SURFACE_VARIANT,
    );
    response.on_hover_text("Open user preferences")
}

// ------------------------------------------------------------------ sidebar

fn collapse_button(ui: &mut egui::Ui, collapsed: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), anim(ui.ctx()));
    if t > 0.0 {
        ui.painter()
            .rect_filled(rect, 7.0, c::SURFACE_SUBTLE.gamma_multiply(t));
    }
    let center = rect.center();
    let stroke = Stroke::new(1.6_f32, c::OUTLINE_MEDIUM);
    let dir = if collapsed { 1.0 } else { -1.0 };
    ui.painter().line_segment(
        [
            center + Vec2::new(-2.5 * dir, -5.0),
            center + Vec2::new(2.5 * dir, 0.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            center + Vec2::new(2.5 * dir, 0.0),
            center + Vec2::new(-2.5 * dir, 5.0),
        ],
        stroke,
    );
    response.on_hover_text(if collapsed {
        "Expand navigation"
    } else {
        "Collapse navigation"
    })
}

fn nav_group(ui: &mut egui::Ui, label: &str, collapsed: bool) {
    if collapsed {
        ui.add_space(8.0);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(
            (rect.left() + 18.0)..=(rect.right() - 18.0),
            rect.center().y,
            Stroke::new(1.0_f32, c::OUTLINE_VARIANT),
        );
        ui.add_space(6.0);
    } else {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.label(
                RichText::new(label)
                    .font(crate::theme::body(10.5))
                    .strong()
                    .color(c::OUTLINE),
            );
        });
        ui.add_space(4.0);
    }
}

fn nav_item(
    ui: &mut egui::Ui,
    current: &mut WorkspacePage,
    page: WorkspacePage,
    label: &str,
    collapsed: bool,
    tooltips: bool,
) {
    let ctx = ui.ctx().clone();
    let (full, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
    let rect = full.shrink2(Vec2::new(10.0, 0.0));
    let selected = *current == page;
    let hover_t = ctx.animate_bool_with_time(response.id, response.hovered(), anim(&ctx));
    let sel_t = ctx.animate_bool_with_time(response.id.with("sel"), selected, anim(&ctx) * 1.4);

    if hover_t > 0.0 {
        ui.painter().rect_filled(
            rect,
            8.0,
            c::SURFACE_SUBTLE.gamma_multiply(hover_t * (1.0 - sel_t)),
        );
    }
    if sel_t > 0.0 {
        ui.painter()
            .rect_filled(rect, 8.0, c::PRIMARY_CONTAINER.gamma_multiply(sel_t));
        let bar_h = 20.0 * sel_t;
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(full.left(), rect.center().y - bar_h / 2.0),
                Vec2::new(3.0, bar_h),
            ),
            2.0,
            c::PRIMARY,
        );
    }

    let color = mix(c::ON_SURFACE_VARIANT, c::PRIMARY, sel_t);
    let icon_center = if collapsed {
        rect.center()
    } else {
        Pos2::new(rect.left() + 22.0, rect.center().y)
    };
    draw_icon(ui, icon_center, page.icon(), color);

    if !collapsed {
        ui.painter().text(
            Pos2::new(rect.left() + 44.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.0),
            color,
        );
    }
    if response.clicked() {
        *current = page;
    }
    if collapsed && tooltips {
        response.on_hover_text(label);
    }
}

fn draw_icon(ui: &mut egui::Ui, center: Pos2, icon: NavIcon, color: Color32) {
    use egui_lucide::Lucide;

    let icon = match icon {
        NavIcon::Dashboard => Lucide::LayoutDashboard,
        NavIcon::Building => Lucide::Building,
        NavIcon::Person | NavIcon::Profile => Lucide::UserRound,
        NavIcon::Truck => Lucide::Truck,
        NavIcon::Box => Lucide::Package,
        NavIcon::Purchase => Lucide::ArrowDownToLine,
        NavIcon::Sales => Lucide::ReceiptText,
        NavIcon::Stock => Lucide::Boxes,
        NavIcon::Invoices => Lucide::FileText,
        NavIcon::Accounts => Lucide::Wallet,
        NavIcon::Reports => Lucide::ChartNoAxesColumnIncreasing,
        NavIcon::Settings => Lucide::Settings,
    };

    let rect = Rect::from_center_size(center, Vec2::splat(24.0));
    ui.put(
        rect,
        icon.size(24.0).color(color).stroke_width(2.25).image(),
    );
}

// ------------------------------------------------------------ shared pieces

fn page_header(ui: &mut egui::Ui, eyebrow: &str, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(eyebrow)
            .font(crate::theme::body(11.0))
            .family(crate::theme::label_family())
            .color(c::PRIMARY),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(title)
            .font(crate::theme::body(26.0))
            .family(crate::theme::display_family())
            .color(c::ON_SURFACE),
    );
    if !subtitle.is_empty() {
        ui.add_space(2.0);
        ui.label(
            RichText::new(subtitle)
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
        );
    }
    ui.add_space(12.0);
}

/// A white bordered card with an exact outer width.
fn card(ui: &mut egui::Ui, width: f32, margin: f32, content: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::top_down(Align::Min),
        |ui| {
            crate::widgets::card_frame(margin).show(ui, |ui| {
                ui.set_width((width - margin * 2.0 - 2.0).max(0.0));
                content(ui);
            });
        },
    );
}

fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(20.0)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(crate::theme::body(11.0))
                    .strong()
                    .color(fg),
            );
        });
}

/// Shared button painter with an animated hover colour.
fn button_base(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    enabled: bool,
    primary: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let ctx = ui.ctx().clone();
    let t = ctx.animate_bool_with_time(response.id, enabled && response.hovered(), anim(&ctx));
    let pressed = enabled && response.is_pointer_button_down_on();
    let r = if pressed { rect.shrink(0.75) } else { rect };

    if primary {
        let fill = if enabled {
            mix(c::PRIMARY, c::PRIMARY_DEEP, t)
        } else {
            c::OUTLINE_MEDIUM
        };
        ui.painter().rect_filled(r, 8.0, fill);
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.0),
            c::SURFACE,
        );
    } else {
        let fill = mix(c::SURFACE, c::SURFACE_CONTAINER, t);
        let stroke = mix(c::OUTLINE_VARIANT, c::OUTLINE_MEDIUM, t);
        ui.painter().rect_filled(r, 8.0, fill);
        ui.painter().rect_stroke(
            r,
            8.0,
            Stroke::new(1.0_f32, stroke),
            egui::StrokeKind::Inside,
        );
        let text = if enabled {
            mix(c::ON_SURFACE, c::PRIMARY, t)
        } else {
            c::OUTLINE
        };
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.0),
            text,
        );
    }
    if enabled && response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    button_base(ui, label, 140.0, enabled, true)
}

fn secondary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    button_base(ui, label, 100.0, enabled, false)
}

/// Animated on/off switch.
fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    let ctx = ui.ctx().clone();
    let t = ctx.animate_bool_with_time(response.id, *on, anim(&ctx) * 1.3);
    ui.painter()
        .rect_filled(rect, 11.0, mix(c::OUTLINE_MEDIUM, c::PRIMARY, t));
    let knob_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 8.0, c::SURFACE);
    if response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

// ---------------------------------------------------------------- dashboard

// --------------------------------------------------------- user preferences

fn validate_name(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() {
        Some("Display name is required.".into())
    } else if v.chars().count() < 2 {
        Some("Use at least 2 characters.".into())
    } else {
        None
    }
}

fn is_valid_email(value: &str) -> bool {
    let s = value.trim();
    if s.is_empty() || s.contains(char::is_whitespace) {
        return false;
    }
    let mut parts = s.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && domain.len() >= 3
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn validate_email(value: &str) -> Option<String> {
    if value.trim().is_empty() {
        Some("Email address is required.".into())
    } else if !is_valid_email(value) {
        Some("Enter a valid email address.".into())
    } else {
        None
    }
}

fn password_checks(pw: &str) -> [(&'static str, bool); 4] {
    [
        ("Password entered", !pw.is_empty()),
        (
            "Upper and lower case letters (optional)",
            pw.chars().any(|c| c.is_uppercase()) && pw.chars().any(|c| c.is_lowercase()),
        ),
        (
            "A number (optional)",
            pw.chars().any(|c| c.is_ascii_digit()),
        ),
        (
            "A symbol (recommended)",
            pw.chars()
                .any(|c| !c.is_alphanumeric() && !c.is_whitespace()),
        ),
    ]
}

fn password_score(pw: &str) -> usize {
    let checks = password_checks(pw);
    let mut score = checks.iter().filter(|(_, ok)| *ok).count();
    if pw.chars().count() >= 8 {
        score += 1;
    }
    score.min(5)
}

fn validate_current_password(value: &str) -> Option<String> {
    if value.is_empty() {
        Some("Enter your current password.".into())
    } else {
        None
    }
}

fn validate_new_password(value: &str, current: &str) -> Option<String> {
    if value.is_empty() {
        Some("Enter a new password.".into())
    } else if !current.is_empty() && value == current {
        Some("New password must differ from the current one.".into())
    } else {
        None
    }
}

fn validate_confirm_password(value: &str, new_password: &str) -> Option<String> {
    if value.is_empty() {
        Some("Confirm your new password.".into())
    } else if value != new_password {
        Some("Passwords do not match.".into())
    } else {
        None
    }
}

fn flag(ui: &egui::Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false))
}

fn set_flag(ui: &egui::Ui, id: Id, value: bool) {
    ui.data_mut(|d| d.insert_temp(id, value));
}

struct Field<'a> {
    label: &'a str,
    hint: &'a str,
    required: bool,
    password: bool,
}

fn eye_button(ui: &mut egui::Ui, visible: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), anim(ui.ctx()));
    ui.painter()
        .rect_filled(rect, 8.0, c::SURFACE_CONTAINER.gamma_multiply(t));
    let c = rect.center();
    let color = mix(c::OUTLINE, c::PRIMARY, if visible { 1.0 } else { t });
    let stroke = Stroke::new(1.5_f32, color);
    let pts = vec![
        c + Vec2::new(-7.0, 0.0),
        c + Vec2::new(-3.5, -4.0),
        c + Vec2::new(3.5, -4.0),
        c + Vec2::new(7.0, 0.0),
        c + Vec2::new(3.5, 4.0),
        c + Vec2::new(-3.5, 4.0),
    ];
    ui.painter().add(egui::Shape::closed_line(pts, stroke));
    ui.painter().circle_stroke(c, 2.2, stroke);
    if !visible {
        ui.painter()
            .line_segment([c + Vec2::new(-7.0, 7.0), c + Vec2::new(7.0, -7.0)], stroke);
    }
    ui.ctx().set_cursor_icon(if response.hovered() {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    });
    response.on_hover_text(if visible {
        "Hide passwords"
    } else {
        "Show passwords"
    })
}

/// Labelled text input with required marker, inline validation and animated error.
/// Returns true when the current value is invalid.
fn text_field(
    ui: &mut egui::Ui,
    field: Field,
    value: &mut String,
    submitted: bool,
    validate: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let ctx = ui.ctx().clone();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            RichText::new(field.label)
                .font(crate::theme::body(12.0))
                .strong()
                .color(c::ON_SURFACE_VARIANT),
        );
        if field.required {
            ui.label(
                RichText::new("*")
                    .font(crate::theme::body(12.0))
                    .strong()
                    .color(c::ERROR),
            );
        } else {
            ui.label(
                RichText::new("(optional)")
                    .font(crate::theme::body(11.0))
                    .color(c::OUTLINE),
            );
        }
    });
    ui.add_space(3.0);

    let error = if field.required || !value.is_empty() {
        validate(value)
    } else {
        None
    };
    let touched_id = Id::unique(("aster_touched", field.label));
    let touched = flag(ui, touched_id);
    let show_error = error.is_some() && (submitted || touched);

    let response = if field.password {
        let show_id = Id::unique("aster_show_passwords");
        let visible = flag(ui, show_id);
        let mut inner = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 40.0).max(60.0);
            inner = Some(
                ui.add(
                    egui::TextEdit::singleline(value)
                        .password(!visible)
                        .desired_width(width)
                        .margin(Margin::symmetric(10, 8))
                        .hint_text(field.hint),
                ),
            );
            if eye_button(ui, visible).clicked() {
                set_flag(ui, show_id, !visible);
            }
        });
        inner.expect("text edit response")
    } else {
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(ui.available_width())
                .margin(Margin::symmetric(10, 8))
                .hint_text(field.hint),
        )
    };

    if response.lost_focus() {
        set_flag(ui, touched_id, true);
    }
    if show_error {
        ui.painter().rect_stroke(
            response.rect,
            ui.visuals().widgets.inactive.corner_radius,
            Stroke::new(1.5_f32, c::ERROR),
            egui::StrokeKind::Outside,
        );
    }

    let message_id = Id::unique(("aster_err_msg", field.label));
    if let Some(message) = &error {
        ui.data_mut(|d| d.insert_temp(message_id, message.clone()));
    }
    let t = ctx.animate_bool_with_time(
        Id::unique(("aster_err", field.label)),
        show_error,
        anim(&ctx),
    );
    if t > 0.0 {
        let message: String = error
            .clone()
            .or_else(|| ui.data(|d| d.get_temp::<String>(message_id)))
            .unwrap_or_default();
        ui.vertical(|ui| {
            ui.set_opacity(t);
            ui.add_space(3.0 * t);
            ui.label(
                RichText::new(message)
                    .font(crate::theme::body(12.0))
                    .color(c::ERROR),
            );
        });
    }
    ui.add_space(10.0);
    error.is_some()
}

fn section_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    content: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(c::SURFACE)
        .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
        .corner_radius(8.0)
        .inner_margin(22.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(crate::theme::body(16.5))
                    .strong()
                    .color(c::ON_SURFACE),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(subtitle)
                    .font(crate::theme::body(12.5))
                    .color(c::ON_SURFACE_VARIANT),
            );
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(12.0);
            content(ui);
        });
}

fn readonly_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(crate::theme::body(13.0))
                    .strong()
                    .color(c::ON_SURFACE),
            );
        });
    });
    ui.add_space(8.0);
}

fn strength_meter(ui: &mut egui::Ui, password: &str) {
    let ctx = ui.ctx().clone();
    let score = password_score(password);
    let (label, color) = if password.is_empty() {
        ("Enter a password", c::OUTLINE)
    } else {
        match score {
            0..=2 => ("Weak", c::ERROR),
            3 => ("Fair", c::WARNING_TEXT),
            4 => ("Good", c::SUCCESS_TEXT),
            _ => ("Strong", c::SUCCESS),
        }
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Password strength")
                .font(crate::theme::body(12.0))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(label)
                    .font(crate::theme::body(12.0))
                    .strong()
                    .color(color),
            );
        });
    });
    ui.add_space(4.0);

    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, c::SURFACE_LOW);
    let fraction = if password.is_empty() {
        0.0
    } else {
        score as f32 / 5.0
    };
    let filled = ctx.animate_value_with_time(
        Id::unique("aster_strength_fill"),
        fraction * rect.width(),
        anim(&ctx) * 1.8,
    );
    let color_t = ctx.animate_value_with_time(
        Id::unique("aster_strength_color_t"),
        score as f32,
        anim(&ctx) * 1.8,
    );
    let bar_color = if password.is_empty() {
        c::OUTLINE
    } else if color_t < 2.5 {
        mix(c::ERROR, c::WARNING_TEXT, (color_t / 2.5).clamp(0.0, 1.0))
    } else {
        mix(
            c::WARNING_TEXT,
            c::SUCCESS,
            ((color_t - 2.5) / 2.5).clamp(0.0, 1.0),
        )
    };
    if filled > 0.5 {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(filled, rect.height())),
            3.0,
            bar_color,
        );
    }
    ui.add_space(10.0);

    for (index, (text, ok)) in password_checks(password).iter().enumerate() {
        let t = ctx.animate_bool_with_time(Id::unique(("aster_pw_check", index)), *ok, anim(&ctx));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            let c = r.center();
            ui.painter().circle_stroke(
                c,
                6.5,
                Stroke::new(1.3_f32, mix(c::OUTLINE_MEDIUM, c::SUCCESS, t)),
            );
            if t > 0.0 {
                ui.painter().circle_filled(c, 6.5 * t, c::SUCCESS);
                let check = Stroke::new(1.6_f32, c::SURFACE.gamma_multiply(t));
                ui.painter()
                    .line_segment([c + Vec2::new(-2.6, 0.2), c + Vec2::new(-0.6, 2.2)], check);
                ui.painter()
                    .line_segment([c + Vec2::new(-0.6, 2.2), c + Vec2::new(3.0, -2.0)], check);
            }
            ui.label(
                RichText::new(*text)
                    .font(crate::theme::body(12.5))
                    .color(mix(c::OUTLINE, c::SUCCESS_TEXT, t)),
            );
        });
        ui.add_space(1.0);
    }
}

fn show_user_preferences(ui: &mut egui::Ui, app: &mut AsterApp) {
    page_header(
        ui,
        "ACCOUNT",
        "User preferences",
        "Manage your profile, workspace preferences and sign-in security. Fields marked * are required.",
    );

    let snapshot_id = Id::unique("aster_profile_snapshot");
    let snapshot: (String, String) = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(snapshot_id, || {
            (app.display_name.clone(), app.profile_email.clone())
        })
        .clone()
    });

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        ui.columns(2, |columns| {
            // ------------------------------------------------------ left column
            {
                let left = &mut columns[0];

                reveal(left, "aster_prefs_enter", 0, |ui| {
                    section_card(ui, "Account", "Your signed-in access", |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                            ui.painter()
                                .circle_filled(r.center(), 28.0, c::PRIMARY_CONTAINER);
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                initials_of(app),
                                FontId::proportional(20.0),
                                c::PRIMARY,
                            );
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.add_space(4.0);
                                let name = if app.display_name.trim().is_empty() {
                                    app.current_user.clone()
                                } else {
                                    app.display_name.clone()
                                };
                                ui.label(
                                    RichText::new(name)
                                        .font(crate::theme::body(16.0))
                                        .strong()
                                        .color(c::ON_SURFACE),
                                );
                                ui.label(
                                    RichText::new(format!("@{}", app.current_user))
                                        .font(crate::theme::body(12.5))
                                        .color(c::ON_SURFACE_VARIANT),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    pill(ui, "Administrator", c::PRIMARY, c::PRIMARY_CONTAINER);
                                    pill(ui, "Active", c::SUCCESS_TEXT, c::SUCCESS_CONTAINER);
                                });
                            });
                        });
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(10.0);
                        readonly_row(
                            ui,
                            "Email",
                            if app.profile_email.trim().is_empty() {
                                "Not set"
                            } else {
                                app.profile_email.trim()
                            },
                        );
                        readonly_row(
                            ui,
                            "Financial year",
                            &format!("{}–{}", app.selected_year, app.selected_year + 1),
                        );
                        readonly_row(ui, "Session date", &app.date_text);
                    });
                });
                left.add_space(16.0);

                reveal(left, "aster_prefs_enter", 1, |ui| {
                    section_card(
                        ui,
                        "Profile",
                        "Required details shown across the workspace",
                        |ui| {
                            let submitted_id = Id::unique("aster_profile_submitted");
                            let submitted = flag(ui, submitted_id);

                            text_field(
                                ui,
                                Field {
                                    label: "Display name",
                                    hint: "Your full name",
                                    required: true,
                                    password: false,
                                },
                                &mut app.display_name,
                                submitted,
                                &validate_name,
                            );
                            text_field(
                                ui,
                                Field {
                                    label: "Email address",
                                    hint: "name@company.com",
                                    required: true,
                                    password: false,
                                },
                                &mut app.profile_email,
                                submitted,
                                &validate_email,
                            );

                            let dirty =
                                app.display_name != snapshot.0 || app.profile_email != snapshot.1;
                            let dirty_t = ui.ctx().animate_bool_with_time(
                                Id::unique("aster_dirty_badge"),
                                dirty,
                                anim(ui.ctx()),
                            );
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let save = primary_button(ui, "Save changes", dirty);
                                let discard = secondary_button(ui, "Discard", dirty);
                                if dirty_t > 0.0 {
                                    let (r, _) = ui
                                        .allocate_exact_size(Vec2::new(8.0, 34.0), Sense::hover());
                                    ui.painter().circle_filled(
                                        r.center(),
                                        3.5,
                                        c::WARNING_TEXT.gamma_multiply(dirty_t),
                                    );
                                    ui.label(
                                        RichText::new("Unsaved changes")
                                            .font(crate::theme::body(12.0))
                                            .color(c::WARNING_TEXT.gamma_multiply(dirty_t)),
                                    );
                                }

                                if save.clicked() {
                                    set_flag(ui, submitted_id, true);
                                    if validate_name(&app.display_name).is_some()
                                        || validate_email(&app.profile_email).is_some()
                                    {
                                        app.notification_center
                                            .error_toast("Please correct the highlighted fields.");
                                    } else {
                                        app.display_name = app.display_name.trim().to_string();
                                        app.profile_email = app.profile_email.trim().to_string();
                                        ui.data_mut(|d| {
                                            d.insert_temp(
                                                snapshot_id,
                                                (
                                                    app.display_name.clone(),
                                                    app.profile_email.clone(),
                                                ),
                                            )
                                        });
                                        set_flag(ui, submitted_id, false);
                                        app.notification_center
                                            .success_toast("Profile saved for this session.");
                                    }
                                }
                                if discard.clicked() {
                                    app.display_name = snapshot.0.clone();
                                    app.profile_email = snapshot.1.clone();
                                    set_flag(ui, submitted_id, false);
                                }
                            });
                        },
                    );
                });
            }

            // ----------------------------------------------------- right column
            {
                let right = &mut columns[1];
                reveal(right, "aster_prefs_enter", 2, |ui| {
                    section_card(
                        ui,
                        "Security",
                        "Change the password for this account. All fields are required.",
                        |ui| {
                            let submitted_id = Id::unique("aster_security_submitted");
                            let submitted = flag(ui, submitted_id);
                            let current_copy = app.current_password.clone();

                            text_field(
                                ui,
                                Field {
                                    label: "Current password",
                                    hint: "Enter your current password",
                                    required: true,
                                    password: true,
                                },
                                &mut app.current_password,
                                submitted,
                                &validate_current_password,
                            );
                            text_field(
                                ui,
                                Field {
                                    label: "New password",
                                    hint: "Choose any password",
                                    required: true,
                                    password: true,
                                },
                                &mut app.new_password,
                                submitted,
                                &|v: &str| validate_new_password(v, &current_copy),
                            );
                            let new_copy = app.new_password.clone();
                            strength_meter(ui, &app.new_password);
                            ui.add_space(8.0);
                            text_field(
                                ui,
                                Field {
                                    label: "Confirm password",
                                    hint: "Re-enter the new password",
                                    required: true,
                                    password: true,
                                },
                                &mut app.confirm_new_password,
                                submitted,
                                &|v: &str| validate_confirm_password(v, &new_copy),
                            );

                            ui.add_space(2.0);
                            if primary_button(ui, "Update password", true).clicked() {
                                set_flag(ui, submitted_id, true);
                                let invalid = validate_current_password(&app.current_password)
                                    .is_some()
                                    || validate_new_password(
                                        &app.new_password,
                                        &app.current_password,
                                    )
                                    .is_some()
                                    || validate_confirm_password(
                                        &app.confirm_new_password,
                                        &app.new_password,
                                    )
                                    .is_some();
                                if invalid {
                                    app.notification_center
                                        .error_toast("Please correct the highlighted fields.");
                                } else if let Some(db) = &app.db {
                                    match db.change_password(
                                        &app.current_user,
                                        &app.current_password,
                                        &app.new_password,
                                    ) {
                                        Ok(()) => {
                                            app.current_password.clear();
                                            app.new_password.clear();
                                            app.confirm_new_password.clear();
                                            set_flag(ui, submitted_id, false);
                                            for label in [
                                                "Current password",
                                                "New password",
                                                "Confirm password",
                                            ] {
                                                set_flag(
                                                    ui,
                                                    Id::unique(("aster_touched", label)),
                                                    false,
                                                );
                                            }
                                            app.notification_center
                                                .success_toast("Password updated successfully.");
                                        }
                                        Err(error) => app.notification_center.error_toast(error),
                                    }
                                } else {
                                    app.notification_center
                                        .error_toast("Database is unavailable.");
                                }
                            }
                        },
                    );
                });
            }
        });
    });

    ui.add_space(16.0);
    reveal(ui, "aster_prefs_enter", 3, |ui| {
        section_card(
            ui,
            "Workspace",
            "Personal display choices. They apply instantly while this session is open.",
            |ui| {
                ui.columns(3, |columns| {
                    toggle_row(
                        &mut columns[0],
                        "Compact spacing",
                        "Tighter margins around pages",
                        &mut app.compact_density,
                    );
                    toggle_row(
                        &mut columns[1],
                        "Navigation tooltips",
                        "Names on hover when collapsed",
                        &mut app.show_tooltips,
                    );
                    toggle_row(
                        &mut columns[2],
                        "Reduce motion",
                        "Turn off interface animation",
                        &mut app.reduced_motion,
                    );
                });
            },
        );
    });
}

fn toggle_row(ui: &mut egui::Ui, title: &str, description: &str, value: &mut bool) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .font(crate::theme::body(13.5))
                    .strong()
                    .color(c::ON_SURFACE),
            );
            ui.label(
                RichText::new(description)
                    .font(crate::theme::body(12.0))
                    .color(c::ON_SURFACE_VARIANT),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            toggle_switch(ui, value);
        });
    });
}

// -------------------------------------------------------------- placeholder

#[allow(dead_code)]
fn show_module_intro(ui: &mut egui::Ui, page: WorkspacePage) {
    page_header(ui, "WORKSPACE", page.title(), "");
    let width = ui.available_width();
    card(ui, width, 28.0, |ui| {
        ui.set_min_height(240.0);
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 30.0, c::PRIMARY_CONTAINER);
            draw_icon(ui, rect.center(), page.icon(), c::PRIMARY);
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!("{} workspace", page.title()))
                    .font(crate::theme::body(19.0))
                    .strong()
                    .color(c::ON_SURFACE),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("This screen is being prepared for a later implementation phase.")
                    .font(crate::theme::body(13.5))
                    .color(c::ON_SURFACE_VARIANT),
            );
        });
    });
}
