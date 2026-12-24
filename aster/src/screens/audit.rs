use crate::{
    app::AsterApp,
    database::audit::{self, Event, Filter, PAGE},
    date,
    theme::{self, color as c},
    widgets,
};
use eframe::egui::{self, Align, Key, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Default)]
struct State {
    filter: Filter,
    rows: Arc<Vec<Event>>,
    selected: usize,
    error: String,
    last: u64,
    start: widgets::DatePickerState,
    end: widgets::DatePickerState,
    source: Option<Result<Value, String>>,
    details: bool,
}
fn choice<'a>(ui: &mut Ui, label: &str, value: &mut String, items: impl Iterator<Item = &'a str>) {
    egui::ComboBox::from_id_salt(label)
        .width(144.)
        .selected_text(if value.is_empty() {
            label
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), label);
            for name in items {
                ui.selectable_value(value, name.to_owned(), name);
            }
        });
}
fn calendar(
    ui: &mut Ui,
    name: &'static str,
    value: &mut String,
    picker: &mut widgets::DatePickerState,
    bounds: &(String, String),
) {
    let text = date::iso_to_dmy(value).unwrap_or_else(|| name.to_owned());
    let r = ui
        .add_sized([114., 30.], egui::Button::new(text))
        .on_hover_text(name);
    let current = if value.is_empty() {
        if name == "From date" {
            &bounds.0
        } else {
            &bounds.1
        }
    } else {
        &*value
    };
    if r.clicked() {
        picker.open_for(current);
    }
    if let Some(d) = picker.show(
        ui.ctx(),
        name,
        r.rect,
        current,
        Some(&bounds.0),
        Some(&bounds.1),
    ) {
        *value = d;
    }
}
fn tint(action: &str) -> egui::Color32 {
    match action {
        "Posted" => c::SUCCESS_TEXT,
        "Edited" => c::PRIMARY,
        "Reversed" => c::WARNING_TEXT,
        _ => c::ERROR,
    }
}
fn display(field: &str, v: &Value) -> String {
    if let Some(n) = v.as_i64() {
        if field.ends_with("_paise")
            || matches!(
                field,
                "total" | "taxable" | "amount" | "cgst" | "sgst" | "igst"
            )
        {
            return format!("INR {}", super::books::money(n));
        }
        if field.ends_with("_milli") {
            return format!("{:.3}", n as f64 / 1000.);
        }
    }
    match v {
        Value::Null => "—".into(),
        Value::String(s) if field.ends_with("_date") || field == "day" => {
            date::iso_to_dmy(s).unwrap_or_else(|| s.clone())
        }
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}
fn values(ui: &mut Ui, before: &Value, after: &Value) {
    let compare = !before.is_null() && !after.is_null();
    let base = if after.is_null() { before } else { after };
    if let Some(fields) = base.as_object() {
        let width = ui.available_width();
        if compare {
            ui.columns(3, |cols| {
                for (col, name) in cols.iter_mut().zip(["Field", "Before", "After"]) {
                    theme::muted_ui(col, name);
                }
            });
        }
        for (field, v) in fields {
            if compare && before[field] == *v || !compare && (v.is_null() || v == "") {
                continue;
            }
            let mut label = field
                .trim_end_matches("_snap")
                .trim_end_matches("_paise")
                .trim_end_matches("_milli")
                .replace('_', " ");
            if let Some(first) = label.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            ui.separator();
            if compare {
                ui.columns(3, |cols| {
                    theme::muted_ui(&mut cols[0], &label);
                    cols[1].label(display(field, &before[field]));
                    cols[2].label(RichText::new(display(field, v)).strong());
                });
            } else {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui(egui::vec2(width * 0.4, 16.), |ui| {
                        ui.set_min_width(width * 0.4);
                        theme::muted_ui(ui, &label)
                    });
                    ui.add(egui::Label::new(display(field, v)).wrap());
                });
            }
        }
    }
}
fn detail(ui: &mut Ui, app: &AsterApp, e: &Event, source: &mut Option<Result<Value, String>>) {
    ui.label(RichText::new(&e.document).font(theme::heading(18.)));
    ui.label(format!("{}  ·  {}  ·  #{}", e.module, e.action, e.id));
    ui.add_space(6.);
    theme::muted_ui(ui, &format!("Recorded {}  ·  {}", e.stamp, e.actor));
    theme::muted_ui(
        ui,
        &format!(
            "Transaction date  {}",
            date::iso_to_dmy(&e.day).unwrap_or_else(|| e.day.clone())
        ),
    );
    ui.add_space(10.);
    if ui
        .add(widgets::button_secondary(ui, "View source record"))
        .clicked()
    {
        *source = Some(
            app.db
                .as_ref()
                .ok_or_else(|| "Database unavailable".to_string())
                .and_then(|db| db.audit_source(app.selected_year, e)),
        );
    }
    ui.add_space(14.);
    ui.label(
        RichText::new(if !e.prior.is_null() && !e.result.is_null() {
            "Changed fields"
        } else if e.result.is_null() {
            "Before cancellation"
        } else {
            "Recorded values"
        })
        .strong(),
    );
    ui.add_space(6.);
    values(ui, &e.prior, &e.result);
}
fn register(ui: &mut Ui, s: &mut State, n: usize, wide: bool, scroll: bool) {
    let h = (ui.available_height() - 36.).max(70.);
    let roomy = ui.available_width() > 640.;
    let mut table = TableBuilder::new(ui)
        .id_salt(("audit_rows", roomy))
        .striped(true)
        .sense(egui::Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .min_scrolled_height(h)
        .max_scroll_height(h);
    if roomy {
        table = table.column(Column::initial(165.).clip(true));
    }
    table = table
        .column(Column::initial(96.).clip(true))
        .column(Column::initial(135.).clip(true))
        .column(Column::initial(82.).clip(true))
        .column(Column::remainder().clip(true));
    if scroll {
        table = table.scroll_to_row(s.selected, None);
    }
    table
        .header(32., |mut header| {
            for title in [
                "Recorded locally",
                "Txn date",
                "Module",
                "Action",
                "Document",
            ] {
                if !roomy && title == "Recorded locally" {
                    continue;
                }
                header.col(|ui| theme::muted_ui(ui, title));
            }
        })
        .body(|body| {
            body.rows(38., n, |mut row| {
                let i = row.index();
                let e = &s.rows[i];
                row.set_selected(i == s.selected);
                if roomy {
                    row.col(|ui| {
                        ui.label(RichText::new(&e.stamp).font(theme::mono(12.)));
                    });
                }
                row.col(|ui| {
                    ui.label(date::iso_to_dmy(&e.day).unwrap_or_else(|| e.day.clone()));
                });
                row.col(|ui| {
                    ui.label(&e.module);
                });
                row.col(|ui| {
                    ui.label(RichText::new(&e.action).color(tint(&e.action)).strong());
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&e.document).font(theme::mono(13.)))
                            .truncate(),
                    )
                    .on_hover_text(&e.document);
                });
                if row.response().clicked() {
                    s.selected = i;
                    s.details = !wide;
                }
            })
        });
}
pub(crate) fn show(ui: &mut Ui, app: &mut AsterApp) {
    let id = egui::Id::unique(("audit_page", app.selected_year, &app.current_user));
    let mut s = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<State>(id))
        .unwrap_or_default();
    let frame = ui.ctx().cumulative_frame_nr();
    let mut refresh = s.last == 0 || frame > s.last + 1 || ui.input(|i| i.key_pressed(Key::F5));
    if frame > s.last + 1 || ui.input(|i| i.key_pressed(Key::F5)) {
        s.filter.offset = 0;
    }
    s.last = frame;
    theme::page_fade_in(ui, "audit_workspace", |ui| {
        let old = s.filter.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Audit log").font(theme::heading(23.)));
            ui.add_space(8.);
            theme::muted_ui(ui, "Read only  /  Newest activity first");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                refresh |= ui
                    .add(widgets::button_secondary(ui, "Refresh"))
                    .on_hover_text("F5")
                    .clicked();
            });
        });
        ui.add_space(12.);
        let bounds = date::financial_year_bounds(app.selected_year);
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [230., 32.],
                egui::TextEdit::singleline(&mut s.filter.query)
                    .margin(egui::Margin::symmetric(10, 8))
                    .hint_text("Document, name or reason"),
            );
            choice(ui, "All modules", &mut s.filter.module, audit::modules());
            choice(
                ui,
                "All actions",
                &mut s.filter.action,
                ["Posted", "Edited", "Reversed", "Cancelled"].into_iter(),
            );
            calendar(ui, "From date", &mut s.filter.from, &mut s.start, &bounds);
            ui.label("–");
            calendar(ui, "To date", &mut s.filter.to, &mut s.end, &bounds);
            if ui.link("Reset").clicked() {
                s.filter = Filter::default();
            }
        });
        if old != s.filter {
            s.filter.offset = 0;
            refresh = true;
        }
        if refresh {
            s.selected = 0;
            s.details = false;
            s.source = None;
            let result = if !s.filter.to.is_empty() && s.filter.from > s.filter.to {
                Err("Choose an end date on or after the start date.".into())
            } else {
                app.db
                    .as_ref()
                    .ok_or_else(|| "Database unavailable".to_string())
                    .and_then(|db| db.audit_events(app.selected_year, &s.filter))
            };
            match result {
                Ok(rows) => {
                    s.rows = Arc::new(rows);
                    s.error.clear();
                }
                Err(e) => {
                    s.rows = Default::default();
                    s.error = e;
                }
            }
        }
        ui.add_space(8.);
        if !s.error.is_empty() {
            ui.colored_label(c::ERROR, &s.error);
            return;
        }
        let n = s.rows.len().min(PAGE);
        let wide = ui.available_width() >= 965.;
        let mut offset = s.filter.offset;
        ui.horizontal(|ui| {
            theme::muted_ui(
                ui,
                &format!("Page {}   /   {} events", offset / PAGE + 1, n),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(s.rows.len() > PAGE, egui::Button::new("Older"))
                    .clicked()
                {
                    offset += PAGE;
                }
                if ui
                    .add_enabled(offset > 0, egui::Button::new("Newer"))
                    .clicked()
                {
                    offset = offset.saturating_sub(PAGE);
                }
            });
        });
        if offset != s.filter.offset {
            s.filter.offset = offset;
            s.last = 0;
            ui.ctx().request_repaint();
        }
        ui.add_space(8.);
        if n == 0 {
            theme::card_frame().show(ui,|ui|{ui.set_width(ui.available_width());ui.label(RichText::new("No matching activity").strong());theme::muted_ui(ui,"Check the filters and financial year. History begins when transaction logging is enabled.");});
            return;
        }
        let start = s.selected;
        if !ui.ctx().egui_wants_keyboard_input() && !s.details && s.source.is_none() {
            ui.input(|i| {
                if i.key_pressed(Key::ArrowDown) {
                    s.selected = (s.selected + 1).min(n - 1);
                }
                if i.key_pressed(Key::ArrowUp) {
                    s.selected = s.selected.saturating_sub(1);
                }
                if i.key_pressed(Key::Enter) {
                    s.details = !wide;
                }
            });
        }
        let size = ui.available_size();
        let side = (size.x * 0.31).clamp(316., 410.);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(if wide { size.x - side - 14. } else { size.x }, size.y),
                Layout::top_down(Align::Min),
                |ui| {
                    theme::card_frame().show(ui, |ui| {
                        let scroll = start != s.selected || refresh;
                        register(ui, &mut s, n, wide, scroll)
                    });
                },
            );
            if wide {
                s.details = false;
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), size.y),
                    Layout::top_down(Align::Min),
                    |ui| {
                        theme::card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::ScrollArea::vertical()
                                .id_salt(("audit_detail", s.rows[s.selected].id))
                                .show(ui, |ui| detail(ui, app, &s.rows[s.selected], &mut s.source));
                        });
                    },
                );
            }
        });
        let e = &s.rows[s.selected];
        if s.details && s.source.is_none() {
            let m = egui::Modal::new(egui::Id::unique("audit_detail_modal")).show(ui.ctx(), |ui| {
                ui.set_width(size.x.min(480.));
                egui::ScrollArea::vertical()
                    .max_height(size.y.max(200.))
                    .show(ui, |ui| detail(ui, app, e, &mut s.source));
                ui.button("Close").clicked()
            });
            if m.inner || m.should_close() {
                s.details = false;
            }
        } else if let Some(source) = &s.source {
            let m = egui::Modal::new(egui::Id::unique("audit_source_modal")).show(ui.ctx(), |ui| {
                ui.set_width(size.x.min(480.));
                ui.label(RichText::new(&e.document).font(theme::heading(20.)));
                theme::muted_ui(ui, "Current source record · Read only");
                egui::ScrollArea::vertical()
                    .max_height(size.y.max(200.) * 0.8)
                    .show(ui, |ui| match source {
                        Ok(v) => values(ui, &Value::Null, v),
                        Err(msg) => {
                            ui.colored_label(c::ERROR, msg);
                        }
                    });
                ui.button("Close").clicked()
            });
            if m.inner || m.should_close() {
                s.source = None;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, s));
}
