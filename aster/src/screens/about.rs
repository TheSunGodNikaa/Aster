use crate::{
    app::AsterApp,
    theme::{self, color as c},
    widgets,
};
use eframe::egui::{self, Align, Id, Layout, RichText, Ui};

use std::{
    io::{Cursor, Read},
    sync::{Arc, OnceLock},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR: &str = env!("CARGO_PKG_AUTHORS");
const ARCHIVE: &[u8] = include_bytes!("../../docs/third-party.zip");

fn notice(key: &str) -> Option<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(ARCHIVE)).ok()?;
    let mut text = String::new();
    archive.by_name(key).ok()?.read_to_string(&mut text).ok()?;
    Some(text)
}
fn catalogue() -> &'static [(String, String)] {
    static LIST: OnceLock<Vec<(String, String)>> = OnceLock::new();
    LIST.get_or_init(|| {
        notice("index.json")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    })
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Overview,
    Licences,
    Updates,
}
#[derive(Clone, Default)]
struct About {
    tab: Tab,
    query: String,
    selected: Option<(usize, Arc<str>)>,
    info: Vec<(&'static str, String)>,
    copied: bool,
}
fn id() -> Id {
    Id::unique("about_aster")
}
pub(super) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<About>(id()).is_some())
}
pub(super) fn open(ctx: &egui::Context, app: &AsterApp, updates: bool) {
    let year = app.selected_year;
    let versions = app
        .db
        .as_ref()
        .map(|db| db.schema_versions(year))
        .unwrap_or_default();
    let schema =
        |n: Option<i64>| n.map_or_else(|| "Unavailable".to_string(), |v| format!("Schema {v}"));
    let build = if cfg!(debug_assertions) {
        "Debug"
    } else {
        "Release"
    };
    let system = if cfg!(windows) {
        "Windows"
    } else {
        std::env::consts::OS
    };
    let info = vec![
        ("Developer", AUTHOR.into()),
        (
            "Build",
            format!("{build}  ·  {system}  ·  {}", std::env::consts::ARCH),
        ),
        ("Database engine", format!("SQLite {}", rusqlite::version())),
        ("Accounts database", schema(versions[0])),
        (
            "Financial year",
            format!("{year}–{}  ·  {}", year + 1, schema(versions[1])),
        ),
        ("Invoice PDFs", "Requires Microsoft Excel".into()),
    ];
    let state = About {
        tab: if updates { Tab::Updates } else { Tab::Overview },
        info,
        ..Default::default()
    };
    ctx.data_mut(|d| d.insert_temp(id(), state));
}

fn overview(ui: &mut Ui, s: &mut About) {
    for (i, (label, value)) in s.info.iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        ui.horizontal(|ui| {
            theme::muted_ui(ui, label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(value).font(theme::label(14.)));
            });
        });
    }
    ui.add_space(12.);
    if ui
        .add(widgets::button_secondary(
            ui,
            if s.copied {
                "Details copied"
            } else {
                "Copy system details"
            },
        ))
        .on_hover_text(
            "Includes the version and details shown above. No account names or file paths.",
        )
        .clicked()
    {
        let mut text = format!("ASTER Billing {VERSION}");
        for (label, value) in &s.info {
            text.push_str(&format!("\n{label}: {value}"));
        }
        ui.ctx().copy_text(text);
        s.copied = true;
    }
}
fn licences(ui: &mut Ui, s: &mut About) {
    let list = catalogue();
    if let Some((i, body)) = &s.selected {
        let (name, licence) = &list[*i];
        let back = ui.link("Back to all components").clicked();
        ui.label(RichText::new(name).font(theme::heading(17.)));
        theme::muted_ui(ui, licence);
        ui.separator();
        egui::ScrollArea::vertical().id_salt(("licence_text",i)).max_height(204.).show(ui,|ui|{
        ui.add(egui::Label::new(if body.is_empty(){"This package declares the licence above. Its archive did not include a separate top-level notice."}else{body.as_ref()}).wrap().selectable(true));
    });
        if back {
            s.selected = None;
        }
        return;
    }
    if list.is_empty() {
        ui.colored_label(c::ERROR, "The licence catalogue could not be read.");
        return;
    }
    let changed = ui
        .add(
            egui::TextEdit::singleline(&mut s.query)
                .hint_text("Search components or licences")
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(10, 8)),
        )
        .changed();
    let q = s.query.trim().to_lowercase();
    let rows: Vec<_> = list
        .iter()
        .enumerate()
        .filter(|(_, (name, licence))| {
            q.is_empty() || name.to_lowercase().contains(&q) || licence.to_lowercase().contains(&q)
        })
        .collect();
    theme::muted_ui(
        ui,
        &format!(
            "{} of {} components   ·   Select a row for notices",
            rows.len(),
            list.len()
        ),
    );
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("licences_list")
        .max_height(218.)
        .auto_shrink([false, false]);
    if changed {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show_rows(ui, 36., rows.len(), |ui, range| {
        for &(index, (name, licence)) in &rows[range] {
            let width = ui.available_width();
            let response = ui
                .horizontal(|ui| {
                    ui.add_sized(
                        [width * 0.5, 36.],
                        egui::Label::new(RichText::new(name).color(c::PRIMARY)).truncate(),
                    );
                    ui.add(egui::Label::new(licence).truncate());
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{name} · {licence}"));
            if response.hovered() {
                ui.painter()
                    .rect_filled(response.rect, 5, c::PRIMARY.gamma_multiply(0.08));
            }
            if response.clicked() {
                s.selected = Some((
                    index,
                    Arc::from(
                        notice(&format!("{name}.txt"))
                            .unwrap_or_else(|| "Notice unavailable.".into()),
                    ),
                ));
            }
        }
    });
}

pub(super) fn show(ctx: &egui::Context, app: &mut AsterApp) {
    let Some(mut state) = ctx.data_mut(|d| d.remove_temp::<About>(id())) else {
        return;
    };
    let screen = ctx.content_rect();
    let mut close = false;
    let modal = egui::Modal::new(id())
        .frame(widgets::dialog_frame(ctx, 1.))
        .show(ctx, |ui| {
            ui.set_width((screen.width() - 80.).clamp(310., 520.));
            theme::page_fade_in(ui, "about_window", |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &app.logo {
                        ui.add(
                            egui::Image::new(logo)
                                .fit_to_exact_size(egui::Vec2::splat(58.))
                                .corner_radius(12),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ASTER Billing").font(theme::heading(24.)));
                        theme::muted_ui(ui, "Medical wholesale billing and inventory");
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::pill(ui, &format!("v{VERSION}"), c::PRIMARY, c::PRIMARY_CONTAINER);
                    });
                });
                ui.add_space(16.);
                widgets::segmented_value(
                    ui,
                    &mut state.tab,
                    &[
                        (Tab::Overview, "Overview"),
                        (Tab::Licences, "Licences"),
                        (Tab::Updates, "Updates"),
                    ],
                    (ui.available_width() - 6.) / 3.,
                    c::SURFACE_CONTAINER_LOW,
                    "about_tabs",
                );
                ui.add_space(12.);
                let height = (screen.height() - 265.).clamp(175., 300.);
                egui::ScrollArea::vertical()
                    .id_salt(("about_body", state.tab as usize))
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.;
                        match state.tab {
                            Tab::Overview => theme::page_fade_in(ui, "about_details", |ui| {
                                overview(ui, &mut state)
                            }),
                            Tab::Licences => theme::page_fade_in(ui, "about_licences", |ui| {
                                licences(ui, &mut state)
                            }),
                            Tab::Updates => theme::page_fade_in(ui, "about_updates", |ui| {
                                app.updater.ui(ui, app.invoice_export.has_pending());
                            }),
                        }
                    });
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = widgets::button_primary(ui, "Close").clicked();
                    if state.tab == Tab::Overview && ui.link("Check for updates").clicked() {
                        app.updater.check();
                        state.tab = Tab::Updates;
                    }
                });
            });
        });
    if state.tab != Tab::Updates || close || modal.should_close() {
        app.updater.dismiss();
    }
    if !close && !modal.should_close() {
        ctx.data_mut(|d| d.insert_temp(id(), state));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogue_and_about_dialog() {
        let entries = catalogue();
        assert!(entries.iter().any(|(name, _)| name.starts_with("egui v")));
        for (name, licence) in entries {
            assert!(!licence.is_empty());
            assert!(notice(&format!("{name}.txt")).is_some());
        }
        let mut app = crate::screens::stock::movements::tests::fixture_app();
        let ctx = egui::Context::default();
        theme::set_light_theme(&ctx);
        open(&ctx, &app, false);
        for tab in [Tab::Overview, Tab::Licences, Tab::Updates] {
            let mut state = ctx.data_mut(|d| d.remove_temp::<About>(id())).unwrap();
            state.tab = tab;
            ctx.data_mut(|d| d.insert_temp(id(), state));
            for width in [520., 1100.] {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 680.),
                        )),
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app),
                );
                out.textures_delta.clear();
                assert!(is_open(&ctx));
            }
        }
    }
}
