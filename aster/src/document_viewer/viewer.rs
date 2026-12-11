use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Layout, Margin, RichText, Stroke,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_lucide::Lucide;

use crate::theme;

const INK: Color32 = theme::color::ON_SURFACE;
const MUTED: Color32 = theme::color::ON_SURFACE_VARIANT;
const SURFACE: Color32 = theme::color::SURFACE;
const BORDER: Color32 = theme::color::OUTLINE_VARIANT;
const PRIMARY: Color32 = theme::color::PRIMARY;

#[derive(Default)]
pub(crate) struct DocumentViewer {
    pub(crate) open: bool,
    title: String,
    markdown: String,
    cache: CommonMarkCache,
}

impl DocumentViewer {
    pub(crate) fn open(
        &mut self,
        title: impl Into<String>,
        markdown: impl Into<String>,
    ) {
        self.title = title.into();
        self.markdown = markdown.into();
        self.open = true;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close();
            return;
        }

        let density = theme::motion::density(ctx);
        let gap = density.gap();
        let small_gap = density.small_gap();
        let padding = density.card_padding();

        // Estimate the space needed by the document.
        let line_count = self.markdown.lines().count() as f32;
        let wrapped_lines = self.markdown.chars().count() as f32 / 100.0;
        let estimated_lines = line_count + wrapped_lines;

        let desired_width: f32 = if estimated_lines < 25.0 {
            760.0
        } else if estimated_lines < 55.0 {
            840.0
        } else {
            920.0
        };

        let desired_height =
            (390.0 + estimated_lines * 11.0).clamp(440.0, 680.0);

        let screen = ctx.content_rect();
        let width = desired_width.min((screen.width() - 48.0).max(360.0));
        let height = desired_height.min((screen.height() - 48.0).max(300.0));

        let mut should_close = false;

        egui::Modal::new(Id::new("aster_document_viewer"))
            .backdrop_color(Color32::from_black_alpha(115))
            .frame(
                egui::Frame::new()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(CornerRadius::same(theme::radius::LG))
                    .inner_margin(Margin::same(padding as i8)),
            )
            .show(ctx, |ui| {
                ui.set_min_size(egui::vec2(width, height));
                ui.set_max_size(egui::vec2(width, height));

                // Header
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("ASTER  /  DOCUMENTATION")
                                .font(theme::label(10.0))
                                .strong()
                                .color(PRIMARY),
                        );

                        ui.add_space(small_gap / 2.0);

                        ui.heading(
                            RichText::new(&self.title)
                                .font(theme::heading(23.0))
                                .color(INK),
                        );
                    });

                    ui.with_layout(
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            let close_button = ui
                                .add(
                                    Lucide::X
                                        .size(18.0)
                                        .color(MUTED)
                                        .stroke_width(2.25)
                                        .image(),
                                )
                                .on_hover_text("Close");

                            if close_button.clicked() {
                                should_close = true;
                            }
                        },
                    );
                });

                ui.add_space(gap);
                ui.separator();
                ui.add_space(small_gap);

                // Markdown content
                egui::ScrollArea::vertical()
                    .id_salt(("aster_document_content", self.title.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.style_mut().url_in_tooltip = true;

                        CommonMarkViewer::new().show(
                            ui,
                            &mut self.cache,
                            &self.markdown,
                        );
                    });

                ui.add_space(small_gap);
                ui.separator();
                ui.add_space(small_gap);

                // Footer
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ASTER Billing")
                            .font(theme::label(11.0))
                            .color(MUTED),
                    );

                    ui.with_layout(
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if ui.button("Close").clicked() {
                                should_close = true;
                            }
                        },
                    );
                });
            });

        if should_close {
            self.close();
        }
    }
}
