//! Shared UI components. Screen modules should use these helpers and `theme` tokens.
#![allow(dead_code)] // Components are adopted screen by screen during the UI migration.

use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

pub(crate) fn card<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_frame(crate::theme::density(ui.ctx()).card_padding())
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui)
        })
        .inner
}

pub(crate) fn card_frame(padding: f32) -> Frame {
    card_frame_with_margin(Margin::same(padding as i8))
}

pub(crate) fn card_frame_with_margin(margin: Margin) -> Frame {
    Frame::new()
        .fill(crate::theme::color::SURFACE)
        .stroke(Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
        .inner_margin(margin)
}

pub(crate) fn card_titled<R>(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card(ui, |ui| {
        ui.label(
            RichText::new(title)
                .font(crate::theme::type_scale::title_md())
                .color(crate::theme::color::ON_SURFACE),
        );
        if !subtitle.is_empty() {
            ui.label(
                RichText::new(subtitle)
                    .font(crate::theme::type_scale::body_sm())
                    .color(crate::theme::color::ON_SURFACE_VARIANT),
            );
            ui.add_space(crate::theme::density(ui.ctx()).small_gap());
        }
        content(ui)
    })
}

fn text_button(
    ui: &egui::Ui,
    text: &str,
    fill: Color32,
    foreground: Color32,
    stroke: Stroke,
) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.to_owned())
            .font(crate::theme::type_scale::label_lg())
            .color(foreground),
    )
    .fill(fill)
    .stroke(stroke)
    .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
    .min_size(egui::vec2(
        0.0,
        crate::theme::density(ui.ctx()).field_height(),
    ))
}

pub(crate) fn button_primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(text_button(
        ui,
        text,
        crate::theme::color::PRIMARY,
        crate::theme::color::ON_PRIMARY,
        Stroke::new(1.0, crate::theme::color::PRIMARY),
    ))
}

pub(crate) fn button_warning(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(text_button(
        ui,
        text,
        crate::theme::color::WARNING_CONTAINER,
        crate::theme::color::WARNING_TEXT,
        Stroke::new(1.0, crate::theme::color::WARNING_CONTAINER),
    ))
}

pub(crate) fn button_secondary(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    text_button(
        ui,
        text,
        crate::theme::color::SURFACE,
        crate::theme::color::ON_SURFACE,
        Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT),
    )
}

pub(crate) fn button_danger(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    text_button(
        ui,
        text,
        crate::theme::color::ERROR,
        crate::theme::color::ON_PRIMARY,
        Stroke::new(1.0, crate::theme::color::ERROR),
    )
}

#[derive(Clone, Copy)]
pub(crate) enum ActionButtonKind {
    Primary,
    Secondary,
    Danger,
}

pub(crate) fn button_action(
    ui: &mut egui::Ui,
    text: &str,
    kind: ActionButtonKind,
) -> egui::Response {
    let (fill, hover, foreground, stroke, hover_stroke) = match kind {
        ActionButtonKind::Primary => (
            crate::theme::color::PRIMARY,
            crate::theme::color::PRIMARY_DEEP,
            crate::theme::color::ON_PRIMARY,
            Stroke::NONE,
            Stroke::NONE,
        ),
        ActionButtonKind::Secondary => (
            crate::theme::color::SURFACE,
            crate::theme::color::PRIMARY_CONTAINER,
            crate::theme::color::ON_SURFACE,
            Stroke::new(1.0, crate::theme::color::OUTLINE),
            Stroke::new(1.0, crate::theme::color::OUTLINE_MEDIUM),
        ),
        ActionButtonKind::Danger => (
            crate::theme::color::SURFACE,
            crate::theme::color::ERROR_CONTAINER,
            crate::theme::color::ERROR,
            Stroke::new(1.0, crate::theme::color::ERROR_CONTAINER),
            Stroke::new(1.0, crate::theme::color::ERROR),
        ),
    };
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.weak_bg_fill = fill;
        visuals.widgets.hovered.weak_bg_fill = hover;
        visuals.widgets.active.weak_bg_fill = hover;
        visuals.widgets.inactive.bg_stroke = stroke;
        visuals.widgets.hovered.bg_stroke = hover_stroke;
        visuals.widgets.active.bg_stroke = hover_stroke;
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .font(crate::theme::type_scale::label_lg())
                    .strong()
                    .color(foreground),
            )
            .min_size(egui::vec2(
                0.0,
                crate::theme::density(ui.ctx()).field_height(),
            ))
            .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

pub(crate) fn button_icon(
    ui: &mut egui::Ui,
    icon: egui::Image<'static>,
    tooltip: &str,
) -> egui::Response {
    ui.add(
        egui::Button::image(icon)
            .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
            .stroke(Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT))
            .min_size(egui::vec2(34.0, 34.0)),
    )
    .on_hover_text(tooltip)
}

pub(crate) fn button_with_icon(icon: egui::Image<'static>, text: &str) -> egui::Button<'static> {
    egui::Button::image_and_text(icon, text.to_owned())
        .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
        .min_size(egui::vec2(0.0, 34.0))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct FieldOptions<'a> {
    pub(crate) hint: &'a str,
    pub(crate) error: Option<&'a str>,
    pub(crate) password: bool,
}

pub(crate) fn field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    opts: FieldOptions<'_>,
) -> egui::Response {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(crate::theme::type_scale::label_sm())
                .color(crate::theme::color::ON_SURFACE_VARIANT),
        );
        let mut edit = egui::TextEdit::singleline(value).desired_width(f32::INFINITY);
        if !opts.hint.is_empty() {
            edit = edit.hint_text(opts.hint);
        }
        if opts.password {
            edit = edit.password(true);
        }
        let response = ui.add_sized(
            [
                ui.available_width(),
                crate::theme::density(ui.ctx()).field_height(),
            ],
            edit,
        );
        if let Some(error) = opts.error {
            field_error(ui, error);
        }
        response
    })
    .inner
}

pub(crate) fn field_error(ui: &mut egui::Ui, message: &str) {
    ui.label(
        RichText::new(message)
            .font(crate::theme::type_scale::body_sm())
            .color(crate::theme::color::ERROR),
    );
}

pub(crate) fn search_box(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add_sized(
        [
            ui.available_width(),
            crate::theme::density(ui.ctx()).field_height(),
        ],
        egui::TextEdit::singleline(value).hint_text(hint),
    )
}

pub(crate) fn number_field(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add_sized(
        [
            ui.available_width(),
            crate::theme::density(ui.ctx()).field_height(),
        ],
        egui::TextEdit::singleline(value)
            .font(crate::theme::type_scale::mono_md())
            .align(egui::Align2::RIGHT_CENTER)
            .hint_text(hint),
    )
}

pub(crate) fn pill(ui: &mut egui::Ui, text: &str, foreground: Color32, background: Color32) {
    egui::Frame::new()
        .fill(background)
        .corner_radius(CornerRadius::same(crate::theme::radius::FULL))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(crate::theme::type_scale::label_sm())
                    .color(foreground),
            );
        });
}

pub(crate) fn chip(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let (fill, fg) = if selected {
        (
            crate::theme::color::PRIMARY_CONTAINER,
            crate::theme::color::ON_PRIMARY_CONTAINER,
        )
    } else {
        (
            crate::theme::color::SURFACE,
            crate::theme::color::ON_SURFACE_VARIANT,
        )
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(crate::theme::type_scale::label_sm())
                .color(fg),
        )
        .fill(fill)
        .stroke(Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(crate::theme::radius::SMALL)),
    )
}

pub(crate) fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: &mut usize) {
    egui::Frame::new()
        .fill(crate::theme::color::SURFACE_CONTAINER_LOW)
        .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
        .inner_margin(4.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (index, label) in labels.iter().enumerate() {
                    let response = chip(ui, label, index == *selected);
                    if response.clicked() {
                        *selected = index;
                    }
                }
            });
        });
}

pub(crate) fn segmented_value<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    segment_width: f32,
    background: Color32,
    id_salt: impl std::hash::Hash + std::fmt::Debug + Clone,
) {
    let height = crate::theme::density(ui.ctx()).field_height() + 2.0;
    let segment_height = height - 6.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(segment_width * options.len() as f32 + 6.0, height),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), background);
    let ctx = ui.ctx().clone();
    let selected_index = options
        .iter()
        .position(|option| option.0 == *value)
        .unwrap_or(0);
    let offset = ctx.animate_value_with_time(
        egui::Id::unique(("aster_shared_segment", id_salt.clone())),
        selected_index as f32,
        crate::theme::anim(&ctx) * 1.6,
    );
    let highlight = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 3.0 + offset * segment_width, rect.top() + 3.0),
        egui::vec2(segment_width, segment_height),
    );
    ui.painter().rect_filled(
        highlight,
        CornerRadius::same(8),
        crate::theme::color::SURFACE,
    );
    ui.painter().rect_stroke(
        highlight,
        CornerRadius::same(8),
        Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT),
        egui::StrokeKind::Inside,
    );
    for (index, (option, label)) in options.iter().enumerate() {
        let segment = egui::Rect::from_min_size(
            egui::pos2(
                rect.left() + 3.0 + index as f32 * segment_width,
                rect.top() + 3.0,
            ),
            egui::vec2(segment_width, segment_height),
        );
        let response = ui.interact(
            segment,
            egui::Id::unique(("aster_shared_segment_item", id_salt.clone(), index)),
            egui::Sense::click(),
        );
        ui.painter().text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            label,
            crate::theme::body(if segment_width >= 100.0 { 12.5 } else { 13.0 }),
            if *option == *value {
                crate::theme::color::PRIMARY
            } else {
                crate::theme::color::ON_SURFACE_VARIANT
            },
        );
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            *value = *option;
        }
    }
}

pub(crate) fn state_picker(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected_code: &mut String,
) -> bool {
    let selected_name = crate::database::state_name(selected_code).unwrap_or("Select state");
    let mut changed = false;
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(format!("{}  ·  {}", selected_code, selected_name))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (code, name) in crate::database::GST_STATES {
                if ui
                    .selectable_label(selected_code == code, format!("{code}  ·  {name}"))
                    .clicked()
                {
                    *selected_code = (*code).to_owned();
                    changed = true;
                    ui.close();
                }
            }
        });
    changed
}

pub(crate) struct DatePickerResult {
    pub(crate) year: i32,
    pub(crate) month: u32,
    pub(crate) picked: Option<String>,
    pub(crate) closed: bool,
}

#[derive(Clone, Default)]
pub(crate) struct DatePickerState {
    open: bool,
    year: i32,
    month: u32,
}

impl DatePickerState {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn open_for(&mut self, selected_iso: &str) {
        if let Some((year, month, _)) = crate::date::parse_iso(selected_iso) {
            self.year = year;
            self.month = month;
        } else {
            let (year, month, _) = crate::date::ist_date();
            self.year = year;
            self.month = month;
        }
        self.open = true;
    }

    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        anchor: egui::Rect,
        selected_iso: &str,
        min_iso: Option<&str>,
        max_iso: Option<&str>,
    ) -> Option<String> {
        if !self.open {
            return None;
        }
        let result = date_picker(
            ctx,
            id_salt,
            anchor,
            selected_iso,
            self.year,
            self.month,
            min_iso,
            max_iso,
        );
        self.year = result.year;
        self.month = result.month;
        if result.closed || result.picked.is_some() {
            self.open = false;
        }
        result.picked
    }
}

pub(crate) fn date_field(
    ui: &mut egui::Ui,
    label: &str,
    display_value: &str,
    picker_open: bool,
) -> egui::Response {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(crate::theme::type_scale::label_sm())
                .color(crate::theme::color::ON_SURFACE_VARIANT),
        );
        ui.add(
            egui::Button::new(
                RichText::new(format!("{display_value}  ▾"))
                    .font(crate::theme::type_scale::body_md())
                    .color(crate::theme::color::ON_SURFACE),
            )
            .fill(crate::theme::color::SURFACE)
            .stroke(Stroke::new(
                1.0,
                if picker_open {
                    crate::theme::color::PRIMARY
                } else {
                    crate::theme::color::OUTLINE_VARIANT
                },
            ))
            .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT))
            .min_size(egui::vec2(
                124.0,
                crate::theme::density(ui.ctx()).field_height(),
            )),
        )
    })
    .inner
}

pub(crate) fn date_picker_trigger(ui: &mut egui::Ui, picker_open: bool) -> egui::Response {
    ui.add_sized(
        [40.0, crate::theme::density(ui.ctx()).field_height()],
        egui::Button::new(if picker_open { "▴" } else { "▾" })
            .corner_radius(CornerRadius::same(crate::theme::radius::DEFAULT)),
    )
    .on_hover_text("Choose date")
}

pub(crate) fn date_picker(
    ctx: &egui::Context,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    anchor: egui::Rect,
    selected_iso: &str,
    year: i32,
    month: u32,
    min_iso: Option<&str>,
    max_iso: Option<&str>,
) -> DatePickerResult {
    const MONTHS: [&str; 12] = [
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
    let id = egui::Id::unique(id_salt);
    let selected = crate::date::parse_iso(selected_iso);
    let today_iso = crate::date::format_iso(crate::date::ist_date());
    let mut year = year.clamp(1, 9999);
    let mut month = month.clamp(1, 12);
    let mut picked = None;
    let mut closed = false;

    let area = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(anchor.left_bottom() + egui::vec2(0.0, 6.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(crate::theme::color::SURFACE)
                .stroke(Stroke::new(1.0, crate::theme::color::OUTLINE_VARIANT))
                .corner_radius(CornerRadius::same(crate::theme::radius::MD))
                .inner_margin(crate::theme::space::GUTTER_SM)
                .show(ui, |ui| {
                    ui.set_width(252.0);
                    ui.horizontal(|ui| {
                        if ui.small_button("≪").clicked() {
                            year = (year - 1).max(1);
                        }
                        if ui.small_button("‹").clicked() {
                            if month == 1 {
                                month = 12;
                                year = (year - 1).max(1);
                            } else {
                                month -= 1;
                            }
                        }
                        ui.add_sized(
                            [108.0, 22.0],
                            egui::Label::new(
                                RichText::new(format!("{} {year}", MONTHS[(month - 1) as usize]))
                                    .strong()
                                    .color(crate::theme::color::ON_SURFACE),
                            ),
                        );
                        if ui.small_button("›").clicked() {
                            if month == 12 {
                                month = 1;
                                year = (year + 1).min(9999);
                            } else {
                                month += 1;
                            }
                        }
                        if ui.small_button("≫").clicked() {
                            year = (year + 1).min(9999);
                        }
                    });
                    ui.add_space(crate::theme::space::GUTTER_XS);
                    let lead = crate::date::weekday_monday_first(year, month, 1);
                    let days = crate::date::days_in_month(year, month).unwrap_or(0) as usize;
                    let rows = (lead + days).div_ceil(7);
                    egui::Grid::new(id.with("calendar_grid"))
                        .spacing([2.0, 2.0])
                        .show(ui, |ui| {
                            for weekday in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                                ui.add_sized(
                                    [34.0, 20.0],
                                    egui::Label::new(
                                        RichText::new(weekday)
                                            .font(crate::theme::type_scale::label_sm())
                                            .color(crate::theme::color::ON_SURFACE_VARIANT),
                                    ),
                                );
                            }
                            ui.end_row();
                            for cell in 0..rows * 7 {
                                if cell >= lead && cell - lead < days {
                                    let day = (cell - lead + 1) as u32;
                                    let iso = crate::date::format_iso((year, month, day));
                                    let date = (year, month, day);
                                    let is_selected = selected == Some(date);
                                    let is_today = iso == today_iso;
                                    let in_range = min_iso.is_none_or(|min| iso.as_str() >= min)
                                        && max_iso.is_none_or(|max| iso.as_str() <= max);
                                    let button = egui::Button::new(
                                        RichText::new(day.to_string())
                                            .font(crate::theme::type_scale::body_sm())
                                            .color(if is_selected {
                                                crate::theme::color::ON_PRIMARY
                                            } else {
                                                crate::theme::color::ON_SURFACE
                                            }),
                                    )
                                    .fill(if is_selected {
                                        crate::theme::color::PRIMARY
                                    } else {
                                        crate::theme::color::SURFACE
                                    })
                                    .stroke(if is_today && !is_selected {
                                        Stroke::new(1.0, crate::theme::color::PRIMARY)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(
                                        crate::theme::radius::DEFAULT,
                                    ));
                                    if ui
                                        .add_enabled_ui(in_range, |ui| {
                                            ui.add_sized([34.0, 28.0], button)
                                        })
                                        .inner
                                        .clicked()
                                    {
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
                    ui.add_space(crate::theme::space::GUTTER_SM);
                    ui.horizontal(|ui| {
                        let today_allowed = min_iso.is_none_or(|min| today_iso.as_str() >= min)
                            && max_iso.is_none_or(|max| today_iso.as_str() <= max);
                        if ui
                            .add_enabled(today_allowed, egui::Button::new("Today"))
                            .clicked()
                        {
                            picked = Some(today_iso.clone());
                        }
                        if ui.button("Close").clicked() {
                            closed = true;
                        }
                    });
                });
        });
    let popup_rect = area.response.rect;
    let outside = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !popup_rect.contains(pos) && !anchor.contains(pos))
    });
    if outside || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        closed = true;
    }
    DatePickerResult {
        year,
        month,
        picked,
        closed,
    }
}

pub(crate) fn toggle_switch(ui: &mut egui::Ui, value: &mut bool) -> egui::Response {
    let size = egui::vec2(40.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *value = !*value;
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id, *value, crate::theme::anim(ui.ctx()));
    let off = crate::theme::color::OUTLINE;
    let on = crate::theme::color::PRIMARY;
    let track = crate::theme::lerp_color(off, on, t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(11), track);
    let radius = rect.height() * 0.5 - 3.0;
    let knob_x = rect.left() + radius + 3.0 + (rect.width() - radius * 2.0 - 6.0) * t;
    ui.painter().circle_filled(
        egui::pos2(knob_x, rect.center().y),
        radius,
        crate::theme::color::SURFACE,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn empty_state(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(crate::theme::space::GUTTER_LG);
        ui.label(
            RichText::new(title)
                .font(crate::theme::type_scale::title_md())
                .color(crate::theme::color::ON_SURFACE),
        );
        if !subtitle.is_empty() {
            ui.label(
                RichText::new(subtitle)
                    .font(crate::theme::type_scale::body_sm())
                    .color(crate::theme::color::ON_SURFACE_VARIANT),
            );
        }
        ui.add_space(crate::theme::space::GUTTER_LG);
    });
}

pub(crate) fn stat_card(ui: &mut egui::Ui, label: &str, value: &str, note: &str) {
    card(ui, |ui| {
        ui.label(
            RichText::new(label)
                .font(crate::theme::type_scale::label_sm())
                .color(crate::theme::color::ON_SURFACE_VARIANT),
        );
        ui.label(
            RichText::new(value)
                .font(crate::theme::type_scale::headline_md())
                .color(crate::theme::color::ON_SURFACE),
        );
        ui.label(
            RichText::new(note)
                .font(crate::theme::type_scale::body_sm())
                .color(crate::theme::color::ON_SURFACE_VARIANT),
        );
    });
}

pub(crate) fn page_header(
    ui: &mut egui::Ui,
    breadcrumb: &str,
    title: &str,
    subtitle: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            if !breadcrumb.is_empty() {
                ui.label(
                    RichText::new(breadcrumb)
                        .font(crate::theme::type_scale::label_sm())
                        .color(crate::theme::color::PRIMARY),
                );
            }
            ui.label(
                RichText::new(title)
                    .font(crate::theme::type_scale::headline_lg())
                    .color(crate::theme::color::ON_SURFACE),
            );
            if !subtitle.is_empty() {
                ui.label(
                    RichText::new(subtitle)
                        .font(crate::theme::type_scale::body_sm())
                        .color(crate::theme::color::ON_SURFACE_VARIANT),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), actions);
    });
}

pub(crate) fn dialog<R>(
    ui: &mut egui::Ui,
    title: &str,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let mut result = None;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .frame(dialog_frame(ui.ctx(), 1.0))
        .show(ui.ctx(), |ui| result = Some(content(ui)));
    result
}

pub(crate) fn dialog_frame(ctx: &egui::Context, progress: f32) -> Frame {
    Frame::window(&ctx.style_of(egui::Theme::Light))
        .inner_margin(crate::theme::space::GUTTER_LG)
        .corner_radius(CornerRadius::same(crate::theme::radius::MD))
        .multiply_with_opacity(progress)
}
