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
        let screen = ctx.content_rect();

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

            let (fill_deep, fill_soft, icon) = match toast.kind {
                ToastKind::Success => (
                    crate::theme::color::SUCCESS,
                    crate::theme::lerp_color(
                        crate::theme::color::SUCCESS,
                        crate::theme::color::SUCCESS_CONTAINER,
                        0.55,
                    ),
                    egui_lucide::Lucide::CircleCheck,
                ),
                ToastKind::Info => (
                    crate::theme::color::PRIMARY,
                    crate::theme::lerp_color(
                        crate::theme::color::PRIMARY,
                        crate::theme::color::PRIMARY_CONTAINER,
                        0.45,
                    ),
                    egui_lucide::Lucide::Info,
                ),
                ToastKind::Warning => (
                    crate::theme::color::WARNING,
                    crate::theme::lerp_color(
                        crate::theme::color::WARNING,
                        crate::theme::color::WARNING_CONTAINER,
                        0.45,
                    ),
                    egui_lucide::Lucide::TriangleAlert,
                ),
                ToastKind::Error => (
                    crate::theme::color::ERROR,
                    crate::theme::lerp_color(
                        crate::theme::color::ERROR,
                        crate::theme::color::ERROR_CONTAINER,
                        0.45,
                    ),
                    egui_lucide::Lucide::CircleX,
                ),
            };

            let radius = crate::theme::radius::MD;

            egui::Area::new(toast.id)
                .order(egui::Order::Foreground)
                .fixed_pos(rect.min)
                .show(ctx, |ui| {
                    ui.set_opacity(alpha as f32);
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(toast_width, toast_height),
                        egui::Sense::hover(),
                    );

                    // Soft drop shadow behind the toast.
                    ui.painter().rect_filled(
                        rect.translate(egui::Vec2::new(0.0, 2.0)),
                        radius as f32,
                        egui::Color32::from_black_alpha(38),
                    );

                    // Smooth horizontal gradient: the deep kind colour on
                    // the left easing into the softer kind colour on the
                    // right (green gradient for success toasts). The end
                    // strips carry the rounded corners; middle strips are
                    // square so the gradient stays seamless.
                    let strips = 28usize;
                    for i in 0..strips {
                        let t = i as f32 / (strips - 1) as f32;
                        let col = crate::theme::lerp_color(fill_deep, fill_soft, t);
                        let x0 = rect.left() + rect.width() * i as f32 / strips as f32;
                        let x1 = rect.left() + rect.width() * (i + 1) as f32 / strips as f32;
                        let strip = Rect::from_min_max(
                            Pos2::new(x0, rect.top()),
                            Pos2::new(x1, rect.bottom()),
                        );
                        let corner = if i == 0 {
                            egui::CornerRadius {
                                nw: radius,
                                ne: 0,
                                sw: radius,
                                se: 0,
                            }
                        } else if i == strips - 1 {
                            egui::CornerRadius {
                                nw: 0,
                                ne: radius,
                                sw: 0,
                                se: radius,
                            }
                        } else {
                            egui::CornerRadius::ZERO
                        };
                        ui.painter().rect_filled(strip, corner, col);
                    }

                    // Fine light border inside the gradient edge.
                    ui.painter().rect_stroke(
                        rect,
                        radius as f32,
                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(70)),
                        egui::StrokeKind::Inside,
                    );

                    // Status icon (Lucide) in white.
                    let icon_rect = Rect::from_center_size(
                        rect.left_center() + egui::Vec2::new(16.0, 0.0),
                        egui::Vec2::splat(20.0),
                    );
                    ui.put(
                        icon_rect,
                        icon.size(19.0)
                            .color(egui::Color32::WHITE)
                            .stroke_width(2.25)
                            .image(),
                    );

                    // Message text: theme label font in white, vertically
                    // centred beside the icon.
                    let text_rect = Rect::from_min_max(
                        Pos2::new(rect.left() + 44.0, rect.top()),
                        Pos2::new(rect.right() - 12.0, rect.bottom()),
                    );
                    let mut text_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(text_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    text_ui.label(
                        egui::RichText::new(&toast.message)
                            .font(crate::theme::label(13.0))
                            .color(egui::Color32::WHITE),
                    );
                });

            y -= gap;
        }
    }
}
