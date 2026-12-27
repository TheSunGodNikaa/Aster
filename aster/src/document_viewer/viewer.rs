use crate::theme::{self, color as c};
use eframe::egui::{self, Align, Id, Key, Layout, RichText, Ui, vec2};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_lucide::Lucide;
use std::sync::OnceLock;

struct Topic {
    group: &'static str,
    title: &'static str,
    body: String,
    screen: &'static str,
    caption: &'static str,
    index: String,
}
fn topics() -> &'static [Topic] {
    static GUIDE: OnceLock<Vec<Topic>> = OnceLock::new();
    GUIDE.get_or_init(|| {
        let mut result = Vec::new();
        for section in include_str!("../../docs/help.md").split("\n## ").skip(1) {
            let mut parts = section.split("\n### ");
            let group = parts.next().unwrap().trim();
            for article in parts {
                let (title, rest) = article.split_once('\n').unwrap();
                let (image, body) = rest.split_once('\n').unwrap();
                let (caption, path) = image
                    .trim()
                    .trim_start_matches("![")
                    .split_once("](screens/")
                    .unwrap();
                let screen = path.strip_suffix(".png)").unwrap();
                let aliases = match screen {
                    "cash" => "petty cash expenses voucher opening money drawer",
                    "customers-ledger" => {
                        "collection collect paid receivable customer payment outstanding debtor"
                    }
                    "suppliers-ledger" => "payable outstanding vendor settlement payment creditor",
                    "purchase-return" => "debit note buying goods",
                    "sales-return" => "refund exchange credit note sold sales return",
                    "adjustments" => "damaged expired missing lost correction adjust stock",
                    "settings" => "restore backup recovery database check",
                    "reports" => "excel csv gst hsn ageing aging statement",
                    "start" => "login log in fy date password administrator",
                    "invoices" => "print pdf receipt register",
                    _ => "",
                };
                result.push(Topic {
                    group,
                    title: title.trim(),
                    body: body.trim().replace("\r\n", "\n"),
                    screen,
                    caption,
                    index: format!("{title} {caption} {aliases} {body} {group}").to_lowercase(),
                });
            }
        }
        result
    })
}
fn matches(query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let mut ids: Vec<_> = topics()
        .iter()
        .enumerate()
        .filter(|(_, a)| q.split_whitespace().all(|w| a.index.contains(w)))
        .map(|(i, _)| i)
        .collect();
    if !q.is_empty() {
        ids.sort_by_key(|&i| {
            let t = &topics()[i];
            let title = t.title.to_lowercase();
            (
                !title.contains(&q),
                std::cmp::Reverse(q.split_whitespace().filter(|w| title.contains(w)).count()),
                t.index.find(&q).unwrap_or(usize::MAX),
            )
        });
    }
    ids
}
fn screenshot(key: &str) -> &'static [u8] {
    macro_rules! images{($($id:literal),*)=>{match key{$($id=>include_bytes!(concat!("../../docs/screens/",$id,".png")).as_slice(),)* _=>&[]}}}
    images!(
        "start",
        "dashboard",
        "company",
        "customers",
        "suppliers",
        "products",
        "purchase",
        "purchase-return",
        "sales",
        "sales-return",
        "invoices",
        "stock",
        "movements",
        "adjustments",
        "accounts",
        "transaction-ledger",
        "payment-history",
        "customers-ledger",
        "suppliers-ledger",
        "day",
        "cash",
        "audit",
        "reports",
        "about",
        "settings",
        "preferences"
    )
}
#[derive(Default)]
pub(crate) struct DocumentViewer {
    pub(crate) open: bool,
    query: String,
    selected: usize,
    focus: bool,
    scroll: bool,
    zoom: bool,
    actual: bool,
    browse: bool,
    texture: Option<(&'static str, egui::TextureHandle)>,
    cache: CommonMarkCache,
}
fn tool(ui: &mut Ui, icon: Lucide, label: &str) -> bool {
    ui.add(
        egui::Button::image(icon.size(17.).color(c::ON_SURFACE_VARIANT).image())
            .min_size(vec2(30., 30.)),
    )
    .on_hover_text(label)
    .clicked()
}
impl DocumentViewer {
    pub(crate) fn open(&mut self, screen: &str) {
        self.open = true;
        self.query.clear();
        self.focus = true;
        self.zoom = false;
        self.browse = false;
        self.select(
            topics()
                .iter()
                .position(|t| t.screen == screen)
                .unwrap_or(0),
        );
    }
    fn select(&mut self, i: usize) {
        self.selected = i;
        self.scroll = true;
        self.zoom = false;
        self.actual = false;
    }
    pub(crate) fn focus_search(&mut self) {
        self.zoom = false;
        self.focus = true;
    }
    fn close(&mut self) {
        self.open = false;
        self.texture = None;
    }
    fn image(&mut self, ui: &mut Ui, t: &Topic, max: egui::Vec2) {
        if self.texture.as_ref().map(|a| a.0) != Some(t.screen) {
            self.texture = image::load_from_memory(screenshot(t.screen))
                .ok()
                .map(|im| {
                    let im = im.into_rgba8();
                    let size = [im.width() as usize, im.height() as usize];
                    (
                        t.screen,
                        ui.ctx().load_texture(
                            t.screen,
                            egui::ColorImage::from_rgba_unmultiplied(size, &im),
                            egui::TextureOptions::LINEAR,
                        ),
                    )
                });
        }
        if let Some((_, tex)) = &self.texture {
            let native = tex.size_vec2();
            let size = if self.zoom && self.actual {
                native
            } else {
                native * (max.x / native.x).min(max.y / native.y).min(1.)
            };
            let r = ui.add(
                egui::Image::new(tex)
                    .fit_to_exact_size(size)
                    .sense(egui::Sense::click())
                    .corner_radius(6),
            );
            ui.painter().rect_stroke(
                r.rect,
                6,
                egui::Stroke::new(1., c::OUTLINE_VARIANT),
                egui::StrokeKind::Inside,
            );
            if r.on_hover_cursor(if self.zoom && self.actual {
                egui::CursorIcon::ZoomOut
            } else {
                egui::CursorIcon::ZoomIn
            })
            .clicked()
            {
                if self.zoom {
                    self.actual = !self.actual;
                } else {
                    self.zoom = true;
                    self.actual = false;
                }
            }
        } else {
            ui.label("Screenshot unavailable");
        }
    }
    fn contents(&mut self, ui: &mut Ui, ids: &[usize], compact: bool) {
        let mut last = "";
        let filtering = !self.query.trim().is_empty();
        if filtering {
            ui.label(
                RichText::new(format!("{} results", ids.len()))
                    .font(theme::label(12.))
                    .color(c::ON_SURFACE_VARIANT),
            );
        }
        for &i in ids {
            let a = &topics()[i];
            if !filtering && last != a.group {
                ui.add_space(9.);
                ui.label(
                    RichText::new(a.group)
                        .font(theme::label(13.))
                        .color(c::PRIMARY),
                );
                ui.add_space(3.);
                last = a.group;
            }
            let selected = self.selected == i;
            let active = ui.ctx().animate_bool_with_time(
                Id::unique(("help_item", i)),
                selected,
                theme::anim(ui.ctx()),
            );
            let mut button = egui::Button::new(
                RichText::new(a.title)
                    .font(theme::body(14.))
                    .color(if selected { c::PRIMARY } else { c::ON_SURFACE }),
            )
            .wrap()
            .frame(false)
            .min_size(vec2(ui.available_width(), 32.));
            if active > 0. {
                button = button.fill(theme::lerp_color(
                    c::SURFACE_CONTAINER_LOW,
                    c::PRIMARY_CONTAINER,
                    active,
                ));
            }
            let r = ui.push_id(i, |ui| ui.add(button)).inner;
            if selected && self.scroll {
                r.scroll_to_me(Some(Align::Center));
            }
            if r.clicked() {
                self.select(i);
                if compact {
                    self.browse = false;
                }
            }
        }
    }
    fn article(&mut self, ui: &mut Ui, ids: &[usize]) {
        let t = &topics()[self.selected];
        let pos = ids.iter().position(|&i| i == self.selected).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t.group)
                    .font(theme::label(13.))
                    .color(c::PRIMARY),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled_ui(pos + 1 < ids.len(), |ui| {
                        tool(ui, Lucide::ChevronRight, "Next topic")
                    })
                    .inner
                {
                    self.select(ids[pos + 1]);
                }
                ui.label(format!("{} / {}", pos + 1, ids.len()));
                if ui
                    .add_enabled_ui(pos > 0, |ui| {
                        tool(ui, Lucide::ChevronLeft, "Previous topic")
                    })
                    .inner
                {
                    self.select(ids[pos - 1]);
                }
            });
        });
        let t = &topics()[self.selected];
        let mut area = egui::ScrollArea::vertical()
            .id_salt("help_article")
            .auto_shrink([false, false]);
        if self.scroll {
            area = area.vertical_scroll_offset(0.);
        }
        self.scroll = false;
        area.show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::page_fade_in(ui, t.title, |ui| {
                ui.label(
                    RichText::new(t.title)
                        .font(theme::heading(23.))
                        .color(c::ON_SURFACE),
                );
                ui.add_space(6.);
                let (intro, steps) = t.body.split_once('\n').unwrap_or((t.body.as_str(), ""));
                ui.label(
                    RichText::new(intro.trim().replace("**", ""))
                        .font(theme::body(15.))
                        .color(c::ON_SURFACE_VARIANT),
                );
                ui.add_space(10.);
                egui::Frame::new()
                    .fill(c::SURFACE_CONTAINER_LOW)
                    .corner_radius(8)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            self.image(ui, t, vec2(ui.available_width(), 292.));
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.link("Enlarge screenshot").clicked() {
                                self.zoom = true;
                                self.actual = false;
                            }
                            ui.label(
                                RichText::new(t.caption)
                                    .font(theme::body(12.))
                                    .color(c::ON_SURFACE_VARIANT),
                            );
                        });
                    });
                ui.add_space(10.);
                ui.spacing_mut().item_spacing.y = 7.;
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Body, theme::body(15.));
                let (steps, note) = steps.trim().rsplit_once("\n\n").unwrap_or((steps, ""));
                ui.push_id(t.title, |ui| {
                    for (i, line) in steps.lines().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    RichText::new(format!("{}.", i + 1))
                                        .font(theme::label(15.))
                                        .color(c::PRIMARY),
                                );
                                ui.vertical(|ui| {
                                    ui.set_width(ui.available_width());
                                    CommonMarkViewer::new().show(
                                        ui,
                                        &mut self.cache,
                                        line.split_once(". ").map_or(line, |(_, text)| text),
                                    );
                                });
                            });
                        });
                    }
                });
                if !note.is_empty() {
                    ui.add_space(6.);
                    egui::Frame::new()
                        .fill(c::PRIMARY_CONTAINER)
                        .inner_margin(12)
                        .corner_radius(8)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.push_id(("tip", t.title), |ui| {
                                CommonMarkViewer::new().show(ui, &mut self.cache, note);
                            });
                        });
                }
                ui.add_space(14.);
            });
        });
    }
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if escape {
            if self.zoom {
                self.zoom = false;
            } else if !self.query.is_empty() {
                self.query.clear();
                self.scroll = true;
            } else {
                self.close();
                return;
            }
        }
        let size = (ctx.content_rect().size() - vec2(64., 64.))
            .min(if self.zoom {
                vec2(1480., 1040.)
            } else {
                vec2(1100., 820.)
            })
            .max(vec2(240., 180.));
        let compact = size.x < 700.;
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("aster_help"))
            .backdrop_color(egui::Color32::from_black_alpha(110))
            .frame(
                egui::Frame::new()
                    .fill(c::SURFACE)
                    .stroke(egui::Stroke::new(1., c::OUTLINE_VARIANT))
                    .corner_radius(12)
                    .inner_margin(16),
            )
            .show(ctx, |ui| {
                ui.set_max_size(size);
                ui.set_min_size(size);
                ui.spacing_mut().item_spacing = vec2(8., 5.);
                if self.zoom {
                    let t = &topics()[self.selected];
                    ui.horizontal_wrapped(|ui| {
                        if tool(ui, Lucide::ArrowLeft, "Back to article") {
                            self.zoom = false;
                        }
                        ui.label(RichText::new(t.title).font(theme::heading(17.)));
                        if ui
                            .selectable_label(
                                self.actual,
                                if self.actual {
                                    "Fit to window"
                                } else {
                                    "Actual size"
                                },
                            )
                            .clicked()
                        {
                            self.actual = !self.actual;
                        }
                        if tool(ui, Lucide::X, "Close Help") {
                            close = true;
                        }
                    });
                    ui.separator();
                    theme::page_fade_in(ui, "help_preview", |ui| {
                        let max = ui.available_size() - vec2(12., 12.);
                        egui::ScrollArea::both()
                            .id_salt(("preview", t.title, self.actual))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.image(ui, t, max);
                            });
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    ui.add(Lucide::BookOpen.size(21.).color(c::PRIMARY).image());
                    ui.label(RichText::new("ASTER Help").font(theme::heading(20.)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool(ui, Lucide::X, "Close Help · Esc") {
                            close = true;
                        }
                    });
                });
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    if compact && tool(ui, Lucide::Menu, "Browse topics") {
                        self.browse = !self.browse;
                    }
                    ui.add(
                        Lucide::Search
                            .size(17.)
                            .color(c::ON_SURFACE_VARIANT)
                            .image(),
                    );
                    let search = ui.add_sized(
                        [(ui.available_width() - 40.).max(90.), 34.],
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Search topics, actions or problems…")
                            .id(Id::unique("help_query")),
                    );
                    if self.focus || ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F))
                    {
                        search.request_focus();
                        self.focus = false;
                    }
                    if search.changed() {
                        if let Some(&first) = matches(&self.query).first() {
                            self.select(first);
                        }
                        self.scroll = true;
                        self.browse = compact;
                    }
                    if !self.query.is_empty() && tool(ui, Lucide::X, "Clear search") {
                        self.query.clear();
                        self.focus = true;
                        self.scroll = true;
                    }
                });
                ui.separator();
                let ids = matches(&self.query);
                if ids.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(30.);
                        ui.label(RichText::new("No matching topics").font(theme::heading(18.)));
                        ui.label("Try a shorter phrase such as “receipt”, “stock” or “cash”.");
                        if ui.button("Show all topics").clicked() {
                            self.query.clear();
                            self.focus = true;
                            self.browse = true;
                        }
                    });
                    return;
                }
                if !ids.contains(&self.selected) {
                    self.select(ids[0]);
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.browse = false;
                }
                let h = ui.available_height() - 4.;
                ui.horizontal_top(|ui| {
                    if !compact || self.browse {
                        let w = if compact {
                            ui.available_width()
                        } else {
                            (size.x * 0.29).clamp(220., 300.)
                        };
                        ui.allocate_ui_with_layout(
                            vec2(w, h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                egui::Frame::new()
                                    .fill(c::SURFACE_CONTAINER_LOW)
                                    .corner_radius(8)
                                    .inner_margin(10)
                                    .show(ui, |ui| {
                                        ui.set_width(w - 20.);
                                        egui::ScrollArea::vertical()
                                            .id_salt("help_index")
                                            .auto_shrink([false, false])
                                            .max_height(h - 20.)
                                            .show(ui, |ui| self.contents(ui, &ids, compact));
                                    });
                            },
                        );
                    }
                    if !compact || !self.browse {
                        ui.add_space(if compact { 0. } else { 9. });
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), h),
                            Layout::top_down(Align::Min),
                            |ui| self.article(ui, &ids),
                        );
                    }
                });
            });
        if close || modal.backdrop_response.clicked() {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn help_catalog_and_search() {
        assert_eq!(topics().len(), 30);
        for t in topics() {
            assert!(
                image::load_from_memory(screenshot(t.screen)).is_ok(),
                "{}",
                t.title
            );
        }
        for (q, k) in [
            ("UPI cash", "cash"),
            ("partial payment", "suppliers-ledger"),
            ("missing stock", "adjustments"),
            ("gst report", "reports"),
            ("sales returns", "sales-return"),
            ("cash book", "cash"),
            ("audit log", "audit"),
            ("about updates", "about"),
            ("transaction ledger", "transaction-ledger"),
            ("reverse payment", "payment-history"),
            ("review account", "accounts"),
        ] {
            assert!(matches(q).iter().any(|&i| topics()[i].screen == k), "{q}");
        }
        assert!(matches("absent-abcdef").is_empty());
    }
    #[test]
    fn help_navigation() {
        let ctx = egui::Context::default();
        theme::set_light_theme(&ctx);
        let mut viewer = DocumentViewer::default();
        viewer.open("cash");
        for width in [480., 1050.] {
            for state in 0..5 {
                viewer.browse = state == 1;
                viewer.zoom = state == 2 || state == 3;
                viewer.actual = state == 3;
                viewer.query = if state == 4 {
                    "zzzzzzz".into()
                } else {
                    String::new()
                };
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 670.),
                        )),
                        ..Default::default()
                    },
                    |ui| viewer.show(ui.ctx()),
                );
                out.textures_delta.clear();
                assert!(viewer.open);
            }
        }
    }
}
