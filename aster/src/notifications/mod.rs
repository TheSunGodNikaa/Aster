use std::time::Duration;

use eframe::egui;
use egui::{Id, Pos2, Rect, Vec2};

use crate::database::{Database, NotificationRecord};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

struct ToastEntry {
    id: Id,
    kind: ToastKind,
    message: String,
    time: f64,
    duration: Duration,
}
pub(crate) struct NotificationCenter {
    pub(crate) items: Vec<NotificationRecord>,
    pub(crate) unread_count: i64,
    pub(crate) loaded: bool,

    toasts: Vec<ToastEntry>,
    next_toast_id: u64,
}

impl Default for NotificationCenter {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            unread_count: 0,
            loaded: false,
            toasts: Vec::new(),
            next_toast_id: 0,
        }
    }
}

impl NotificationCenter {
    pub(crate) fn refresh(&mut self, db: Option<&Database>, recipient: &str) {
        if recipient.is_empty() {
            self.loaded = true;
            return;
        }

        let Some(db) = db else {
            self.loaded = true;
            return;
        };

        let mut loaded = false;

        match db.notifications(recipient, 50) {
            Ok(items) => {
                self.items = items;
                loaded = true;
            }
            Err(error) => {
                crate::logging::log_message(
                    "ERROR",
                    &format!("Could not load notifications: {error}"),
                );
            }
        }

        match db.unread_notification_count(recipient) {
            Ok(count) => {
                self.unread_count = count;
                loaded = true;
            }
            Err(error) => {
                crate::logging::log_message(
                    "ERROR",
                    &format!("Could not count unread notifications: {error}"),
                );
            }
        }

        self.loaded = loaded;
    }

    pub(crate) fn mark_read(
        &mut self,
        db: Option<&Database>,
        recipient: &str,
        notification_id: i64,
    ) -> bool {
        let Some(db) = db else {
            return false;
        };

        match db.mark_notification_read(recipient, notification_id) {
            Ok(changed) => {
                if changed {
                    self.refresh(Some(db), recipient);
                }
                changed
            }
            Err(error) => {
                crate::logging::log_message(
                    "ERROR",
                    &format!("Could not mark notification as read: {error}"),
                );
                false
            }
        }
    }

    pub(crate) fn mark_all_read(&mut self, db: Option<&Database>, recipient: &str) -> usize {
        let Some(db) = db else {
            return 0;
        };

        match db.mark_all_notifications_read(recipient) {
            Ok(count) => {
                if count > 0 {
                    self.refresh(Some(db), recipient);
                }
                count
            }
            Err(error) => {
                crate::logging::log_message(
                    "ERROR",
                    &format!("Could not mark all notifications as read: {error}"),
                );
                0
            }
        }
    }

    pub(crate) fn success_toast(&mut self, message: impl Into<String>) {
        self.success_toast_for(message, Duration::from_secs(4));
    }

    pub(crate) fn success_toast_for(&mut self, message: impl Into<String>, duration: Duration) {
        self.toasts.push(ToastEntry {
            id: Id::new(("toast", self.next_toast_id)),
            kind: ToastKind::Success,
            message: message.into(),
            time: 0.0,
            duration,
        });
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
    }

    pub(crate) fn info_toast(&mut self, message: impl Into<String>) {
        self.info_toast_for(message, Duration::from_secs(4));
    }

    pub(crate) fn info_toast_for(&mut self, message: impl Into<String>, duration: Duration) {
        self.toasts.push(ToastEntry {
            id: Id::new(("toast", self.next_toast_id)),
            kind: ToastKind::Info,
            message: message.into(),
            time: 0.0,
            duration,
        });
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
    }

    pub(crate) fn warning_toast(&mut self, message: impl Into<String>) {
        self.toasts.push(ToastEntry {
            id: Id::new(("toast", self.next_toast_id)),
            kind: ToastKind::Warning,
            message: message.into(),
            time: 0.0,
            duration: Duration::from_secs(5),
        });
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
    }

    pub(crate) fn error_toast(&mut self, message: impl Into<String>) {
        self.error_toast_for(message, Duration::from_secs(6));
    }

    pub(crate) fn error_toast_for(&mut self, message: impl Into<String>, duration: Duration) {
        self.toasts.push(ToastEntry {
            id: Id::new(("toast", self.next_toast_id)),
            kind: ToastKind::Error,
            message: message.into(),
            time: 0.0,
            duration,
        });
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
    }

    /// Render all active toasts at the bottom-right of the screen.
    ///
    /// Each toast is painted with a gradient fill, subtle drop shadow,
    /// fine border, status icon and high-contrast text. Entrance and exit
    /// are animated; reduced motion is respected.
    pub(crate) fn show_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let reduced = crate::theme::motion::reduced_motion(ctx);

        // Mark start times on newly added toasts (first frame they are shown).
        for toast in &mut self.toasts {
            if toast.time == 0.0 {
                toast.time = now;
            }
        }

        // Drop expired toasts.
        self.toasts
            .retain(|t| now - t.time < t.duration.as_secs_f64());

        if self.toasts.is_empty() {
            return;
        }

        let toast_width = 320.0;
        let toast_height = 44.0;
        let gap = 8.0;
        let margin = 16.0;
        let screen = ctx.screen_rect();

        let mut y = screen.bottom() - margin;

        for toast in &self.toasts {
            let elapsed = now - toast.time;
            let duration_secs = toast.duration.as_secs_f64();
            let progress = (elapsed / duration_secs).clamp(0.0, 1.0);

            // Entrance: slide up + fade in over 0.2s (instant when reduced motion).
            let enter_progress = if reduced {
                1.0
            } else {
                (elapsed / 0.2).clamp(0.0, 1.0)
            };
            let enter_eased = 1.0 - (1.0 - enter_progress).powi(3);

            // Exit: fade out over the last 20% of the duration.
            let exit_progress = if progress > 0.8 {
                ((progress - 0.8) / 0.2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let exit_alpha = 1.0 - exit_progress;

            let alpha = enter_eased * exit_alpha;
            if alpha <= 0.001 {
                y -= toast_height + gap;
                continue;
            }

            y -= toast_height;
            let slide_y = if reduced {
                0.0
            } else {
                (1.0 - enter_eased) * 18.0
            };

            let rect = Rect::from_min_size(
                Pos2::new(
                    screen.right() as f32 - margin - toast_width,
                    y as f32 - slide_y as f32,
                ),
                Vec2::new(toast_width, toast_height),
            );

            let (fill_deep, fill_soft, border, icon, icon_color, text_color) = match toast.kind {
                ToastKind::Success => (
                    crate::theme::color::SUCCESS,
                    crate::theme::lerp_color(
                        crate::theme::color::SUCCESS,
                        crate::theme::color::SUCCESS_CONTAINER,
                        0.5,
                    ),
                    crate::theme::color::SUCCESS,
                    "✓",
                    crate::theme::color::ON_SUCCESS_CONTAINER,
                    crate::theme::color::ON_SURFACE,
                ),
                ToastKind::Info => (
                    crate::theme::color::PRIMARY,
                    crate::theme::lerp_color(
                        crate::theme::color::PRIMARY,
                        crate::theme::color::PRIMARY_CONTAINER,
                        0.5,
                    ),
                    crate::theme::color::PRIMARY,
                    "ℹ",
                    crate::theme::color::ON_PRIMARY_CONTAINER,
                    crate::theme::color::ON_SURFACE,
                ),
                ToastKind::Warning => (
                    crate::theme::color::WARNING,
                    crate::theme::lerp_color(
                        crate::theme::color::WARNING,
                        crate::theme::color::WARNING_CONTAINER,
                        0.5,
                    ),
                    crate::theme::color::WARNING,
                    "⚠",
                    crate::theme::color::ON_WARNING_CONTAINER,
                    crate::theme::color::ON_SURFACE,
                ),
                ToastKind::Error => (
                    crate::theme::color::ERROR,
                    crate::theme::lerp_color(
                        crate::theme::color::ERROR,
                        crate::theme::color::ERROR_CONTAINER,
                        0.5,
                    ),
                    crate::theme::color::ERROR,
                    "!",
                    crate::theme::color::ON_ERROR_CONTAINER,
                    crate::theme::color::ON_SURFACE,
                ),
            };

            let alpha_u8 = (alpha * 255.0) as u8;

            // Drop shadow: offset rounded rect behind the toast.
            let shadow_rect = rect.translate(egui::Vec2::new(0.0, 2.0));
            let shadow_color =
                egui::Color32::from_rgba_premultiplied(0, 0, 0, (30.0 * alpha) as u8);
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("shadow"),
            ))
            .rect_filled(shadow_rect, crate::theme::radius::MD as f32, shadow_color);

            // Base fill: solid deep color, rounded.
            let fill_alpha = egui::Color32::from_rgba_premultiplied(
                fill_deep.r(),
                fill_deep.g(),
                fill_deep.b(),
                alpha_u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("fill"),
            ))
            .rect_filled(rect, crate::theme::radius::MD as f32, fill_alpha);

            // Gradient highlight: softer color on the left portion,
            // creating a deeper-to-softer transition effect.
            let highlight_rect = Rect::from_min_size(
                rect.left_top(),
                Vec2::new(rect.width() * 0.55, rect.height()),
            );
            let highlight_alpha = egui::Color32::from_rgba_premultiplied(
                fill_soft.r(),
                fill_soft.g(),
                fill_soft.b(),
                alpha_u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("highlight"),
            ))
            .rect_filled(
                highlight_rect,
                crate::theme::radius::MD as f32,
                highlight_alpha,
            );

            // Border stroke.
            let border_alpha = egui::Color32::from_rgba_premultiplied(
                border.r(),
                border.g(),
                border.b(),
                (alpha * 0.6 * 255.0) as u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("stroke"),
            ))
            .rect_stroke(
                rect,
                crate::theme::radius::MD as f32,
                egui::Stroke::new(1.0, border_alpha),
                egui::StrokeKind::Inside,
            );

            // Icon circle.
            let icon_rect = Rect::from_center_size(
                rect.left_center() + egui::Vec2::new(16.0, 0.0),
                egui::Vec2::splat(20.0),
            );
            let icon_bg_alpha = egui::Color32::from_rgba_premultiplied(
                icon_color.r(),
                icon_color.g(),
                icon_color.b(),
                (alpha * 0.15 * 255.0) as u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("icon_bg"),
            ))
            .circle_filled(icon_rect.center(), 10.0, icon_bg_alpha);

            let icon_color_a = egui::Color32::from_rgba_premultiplied(
                icon_color.r(),
                icon_color.g(),
                icon_color.b(),
                alpha_u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("icon"),
            ))
            .text(
                icon_rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(14.0),
                icon_color_a,
            );

            // Message text.
            let text_color_a = egui::Color32::from_rgba_premultiplied(
                text_color.r(),
                text_color.g(),
                text_color.b(),
                alpha_u8,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                toast.id.with("text"),
            ))
            .text(
                rect.left_center() + egui::Vec2::new(36.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &toast.message,
                egui::FontId::proportional(12.5),
                text_color_a,
            );

            y -= gap;
        }
    }
}
