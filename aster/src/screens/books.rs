use crate::{
    app::AsterApp,
    database::books::{Action, Book, Entry},
    date,
    theme::{self, color as c},
    widgets,
};
use eframe::egui::{self, Align, Key, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use egui_lucide::Lucide;
use num_format::{Locale, ToFormattedString};
use std::sync::Arc;

#[derive(Clone, Default)]
struct State {
    day: String,
    working: String,
    cash: bool,
    search: String,
    selected: usize,
    book: Option<Arc<Book>>,
    error: String,
    picker: widgets::DatePickerState,
    last: u64,
    form: Option<Form>,
    details: bool,
}
#[derive(Clone)]
struct Form {
    action: Action,
    amount: String,
    reason: String,
    error: String,
    review: bool,
}
impl Form {
    fn new(action: Action) -> Self {
        Self {
            action,
            amount: String::new(),
            reason: String::new(),
            error: String::new(),
            review: false,
        }
    }
}
pub(super) fn money(v: i64) -> String {
    let a = v.unsigned_abs();
    format!(
        "{}{}.{:02}",
        if v < 0 { "−" } else { "" },
        (a / 100).to_formatted_string(&Locale::en_IN),
        a % 100
    )
}
fn paise(s: &str) -> Result<i64, String> {
    let (a, b) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
    if a.is_empty() || b.len() > 2 || !a.bytes().chain(b.bytes()).all(|x| x.is_ascii_digit()) {
        return Err("Enter rupees with up to two decimal places.".into());
    }
    format!("{a}{b:0<2}")
        .parse()
        .map_err(|_| "Amount too large.".into())
}
fn icon(ui: &mut Ui, i: Lucide, label: &str) -> bool {
    ui.add(
        egui::Button::image(i.size(17.).color(c::PRIMARY).image()).min_size(egui::vec2(32., 32.)),
    )
    .on_hover_text(label)
    .clicked()
}
fn refresh(s: &mut State) {
    s.book = None;
    s.error.clear();
    s.selected = 0;
}
fn shift(day: &str, n: i64) -> String {
    let (y, m, d) = date::parse_iso(day).unwrap();
    date::format_iso(date::civil_from_days(
        date::days_from_civil(y.into(), m.into(), d.into()) + n,
    ))
}
pub(crate) fn show(ui: &mut Ui, app: &mut AsterApp) {
    let id = egui::Id::unique(("books", app.selected_year, &app.current_user));
    let mut s = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<State>(id).unwrap_or_default());
    let frame = ui.ctx().cumulative_frame_nr();
    if s.working != app.date_text || s.day.is_empty() {
        let Some(day) = date::parse_dmy_or_iso(&app.date_text) else {
            ui.colored_label(c::ERROR, "Check the working date.");
            return;
        };
        s = State {
            working: app.date_text.clone(),
            day: date::format_iso(day),
            details: true,
            ..Default::default()
        };
    }
    if frame > s.last + 1 {
        refresh(&mut s);
    }
    s.last = frame;
    theme::page_fade_in(ui, "books_workspace", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Day & cash book").font(theme::heading(23.)));
            ui.add_space(12.);
            let was = s.cash;
            widgets::segmented_value(
                ui,
                &mut s.cash,
                &[(false, "Day book"), (true, "Cash book")],
                112.,
                c::SURFACE_CONTAINER_LOW,
                "book_mode",
            );
            if was != s.cash {
                s.selected = 0;
                s.search.clear();
            }
            if icon(ui, Lucide::RefreshCw, "Refresh · F5") || ui.input(|i| i.key_pressed(Key::F5))
            {
                refresh(&mut s);
            }
        });
        ui.add_space(8.);
        let (lo, hi) = date::financial_year_bounds(app.selected_year);
        ui.horizontal_wrapped(|ui| {
            let old = s.day.clone();
            if icon(ui, Lucide::ChevronLeft, "Previous day") && s.day > lo {
                s.day = shift(&s.day, -1);
            }
            let label = date::iso_to_dmy(&s.day).unwrap_or_default();
            let r = ui.add_sized(
                [132., 32.],
                egui::Button::new(RichText::new(label).font(theme::mono(14.))),
            );
            if r.clicked() {
                s.picker.open_for(&s.day);
            }
            if let Some(d) =
                s.picker
                    .show(ui.ctx(), "book_day", r.rect, &s.day, Some(&lo), Some(&hi))
            {
                s.day = d;
            }
            if icon(ui, Lucide::ChevronRight, "Next day") && s.day < hi {
                s.day = shift(&s.day, 1);
            }
            if ui
                .add(widgets::button_secondary(ui, "Working day"))
                .clicked()
            {
                s.day = date::format_iso(date::parse_dmy_or_iso(&s.working).unwrap());
            }
            if s.day != old {
                refresh(&mut s);
            }
            let search = ui.add_sized(
                [220., 32.],
                egui::TextEdit::singleline(&mut s.search)
                    .hint_text("Find party or reference   Ctrl+F"),
            );
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
                search.request_focus();
            }
            if search.changed() {
                s.selected = 0;
            }
            if !s.search.is_empty() && icon(ui, Lucide::X, "Clear search") {
                s.search.clear();
                s.selected = 0;
            }
            if s.cash && widgets::button_primary(ui, "Other cash entry").clicked() {
                s.form = Some(Form::new(Action::Out));
            }
        });
        theme::muted_ui(
            ui,
            if s.cash {
                "Cash receipts and payments appear here automatically. Use Other cash entry for expenses such as delivery charges."
            } else {
                "Review sales, purchases, returns and payments for this date. Record money received or paid in Payments & ledger."
            },
        );
        if s.book.is_none() && s.error.is_empty() {
            match app
                .db
                .as_ref()
                .ok_or("Database unavailable.".to_string())
                .and_then(|db| db.book(app.selected_year, &s.day))
            {
                Ok(b) => s.book = Some(Arc::new(b)),
                Err(e) => s.error = e,
            }
        }
        if !s.error.is_empty() {
            ui.colored_label(c::ERROR, &s.error);
        }
        if let Some(b) = s.book.clone() {
            ui.add_space(10.);
            register(ui, &mut s, &b);
        }
    });
    if let Some(mut f) = s.form.take() {
        let mut close = false;
        let modal=egui::Modal::new(egui::Id::unique("cash_entry")).show(ui.ctx(),|ui|{
 ui.set_width(380.);
 let title=match f.action{Action::Opening=>"Set financial year opening cash",Action::Reverse(_)=>"Reverse cash entry",_=>"Other cash entry"};
 ui.label(RichText::new(title).font(theme::heading(19.)));
 let day=if f.action==Action::Opening{date::financial_year_bounds(app.selected_year).0}else{s.day.clone()};
 theme::muted_ui(ui,&format!("{}   ·   {}",date::iso_to_dmy(&day).unwrap_or_default(),app.current_user));
 ui.add_space(8.);
 if f.action==Action::Opening{ui.label("Enter the cash held at the start of this financial year. This amount can be set once.");}
 if let Action::Reverse(id)=f.action{ui.label(format!("Reverse CV-{id} with a compensating entry."));}
 if !f.review{
 if matches!(f.action,Action::In|Action::Out){
 widgets::segmented_value(ui,&mut f.action,&[(Action::In,"Cash in"),(Action::Out,"Cash out")],140.,c::SURFACE_CONTAINER_LOW,"voucher_direction");
 theme::muted_ui(ui,"Use this for expenses or other cash movements. Customer receipts and supplier payments appear automatically.");}
 if !matches!(f.action,Action::Reverse(_)){widgets::field(ui,"Amount (INR)",&mut f.amount,Default::default());}
 if f.action!=Action::Opening{widgets::field(ui,"Reason",&mut f.reason,Default::default());}
 }else{
 ui.label(RichText::new(format!("{}  ·  INR {}",match f.action{Action::In=>"Cash in",Action::Out=>"Cash out",Action::Opening=>"Opening cash",Action::Reverse(_)=>"Reverse voucher"},f.amount)).strong());
 ui.label(&f.reason);}
 if !f.error.is_empty(){ui.colored_label(c::ERROR,&f.error);}
 ui.horizontal(|ui|{
 if widgets::button_primary(ui,if f.review{"Confirm entry"}else{"Review"}).clicked(){
 let result=(||->Result<(),String>{
 let amount=if matches!(f.action,Action::Reverse(_)){0}else{paise(&f.amount)?};
 if matches!(f.action,Action::In|Action::Out)&&amount==0{return Err("Enter a positive amount.".into());}
 if f.action!=Action::Opening&&f.reason.trim().is_empty(){return Err("Enter a reason.".into());}
 if !f.review{f.review=true;f.error.clear();return Ok(());}
 app.db.as_ref().ok_or("Database unavailable.")?.cash_entry(app.selected_year,&day,f.action,amount,&f.reason,&app.current_user)?;
 close=true;refresh(&mut s);app.notification_center.success_toast("Cash book updated.");Ok(())})();
 if let Err(e)=result{f.error=e;}
 }
 if ui.add(widgets::button_secondary(ui,if f.review{"Back"}else{"Cancel"})).clicked(){if f.review{f.review=false;}else{close=true;}}
 });
 });
        if !close && !modal.should_close() {
            s.form = Some(f);
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, s));
}
fn surface() -> egui::Frame {
    egui::Frame::new()
        .fill(c::SURFACE)
        .stroke(egui::Stroke::new(1., c::OUTLINE_VARIANT))
        .corner_radius(8)
        .inner_margin(12)
}
fn register(ui: &mut Ui, s: &mut State, b: &Book) {
    let cash = s.cash;
    let fields = if cash {
        [
            ("Opening", b.opening),
            ("Cash in", Some(b.cash_in)),
            ("Cash out", Some(b.cash_out)),
            ("Closing", b.closing),
        ]
    } else {
        [
            ("Money in", Some(b.incoming)),
            ("Money out", Some(b.outgoing)),
            ("Net movement", Some(b.incoming - b.outgoing)),
            ("Cash change", Some(b.cash_in - b.cash_out)),
        ]
    };
    surface().show(ui, |ui| {
        let cols = if ui.available_width() < 650. { 2 } else { 4 };
        for chunk in fields.chunks(cols) {
            ui.columns(cols, |panes| {
                for (i, ((name, value), pane)) in chunk.iter().zip(panes).enumerate() {
                    let color = if value.is_some_and(|v| v < 0) {
                        c::ERROR
                    } else if *name == "Closing" || *name == "Net movement" {
                        c::PRIMARY
                    } else {
                        c::ON_SURFACE
                    };
                    pane.label(
                        RichText::new(*name)
                            .font(theme::label(12.))
                            .color(c::ON_SURFACE_VARIANT),
                    );
                    pane.label(
                        RichText::new(value.map(money).unwrap_or_else(|| "Unset".into()))
                            .font(theme::mono(17.))
                            .color(color)
                            .strong(),
                    );
                    if i > 0 {
                        pane.painter().vline(
                            pane.min_rect().left() - 5.,
                            pane.min_rect().y_range(),
                            egui::Stroke::new(1., c::OUTLINE_VARIANT),
                        );
                    }
                }
            });
        }
    });
    if cash && b.opening.is_none() {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(widgets::button_secondary(ui, "Set opening cash"))
                .clicked()
            {
                s.form = Some(Form::new(Action::Opening));
            }
            theme::muted_ui(ui, "Balances need the financial year opening amount.");
        });
    }
    let q = s.search.trim().to_lowercase();
    let rows: Vec<&Entry> = b
        .entries
        .iter()
        .filter(|e| {
            (!cash || e.mode == "Cash")
                && (q.is_empty()
                    || [
                        &e.party,
                        &e.kind,
                        &e.document,
                        &e.reference,
                        &e.notes,
                        &e.mode,
                    ]
                    .iter()
                    .any(|v| v.to_lowercase().contains(&q)))
        })
        .collect();
    s.selected = s.selected.min(rows.len().saturating_sub(1));
    let old = s.selected;
    if s.form.is_none() && !ui.ctx().egui_wants_keyboard_input() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                s.selected = (s.selected + 1).min(rows.len().saturating_sub(1));
            }
            if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                s.selected = s.selected.saturating_sub(1);
            }
            if i.consume_key(egui::Modifiers::NONE, Key::Enter) {
                s.details = !s.details;
            }
        });
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{} entries", rows.len())).strong());
        theme::muted_ui(
            ui,
            if q.is_empty() {
                "INR   ·   ↑ ↓ Select   ·   Enter Details"
            } else {
                "INR   ·   Totals include the whole day"
            },
        );
        if ui.selectable_label(s.details, "Details").clicked() {
            s.details = !s.details;
        }
    });
    let details = s.details && !rows.is_empty();
    let t = ui.ctx().animate_bool_with_time(
        egui::Id::unique("book_details"),
        details,
        theme::anim(ui.ctx()),
    );
    let height = (ui.available_height() - 18. - 110. * t).max(105.);
    let row_h = theme::density(ui.ctx()).table_row_height().max(32.);
    surface().inner_margin(6).show(ui, |ui| {
        if rows.is_empty() {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(24.);
                ui.label(if !q.is_empty() {
                    "No matching entries"
                } else if cash {
                    "No cash movements on this date"
                } else {
                    "No transactions on this date"
                });
                ui.add_space(24.);
            });
            return;
        }
        let register_width = ui.available_width().max(if cash { 800. } else { 900. });
        egui::ScrollArea::horizontal()
            .id_salt("book_columns")
            .show(ui, |ui| {
                ui.set_width(register_width);
                let mut table = TableBuilder::new(ui)
                    .id_salt(("book_table", cash))
                    .striped(true)
                    .resizable(true)
                    .sense(egui::Sense::click())
                    .max_scroll_height(height - 36.)
                    .min_scrolled_height(height - 36.)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::initial(124.).at_least(85.).clip(true))
                    .column(Column::initial(132.).at_least(70.).clip(true))
                    .column(
                        Column::initial(
                            (register_width - if cash { 685. } else { 790. }).max(130.),
                        )
                        .at_least(130.)
                        .at_most((register_width - if cash { 685. } else { 790. }).max(130.))
                        .clip(true),
                    );
                if !cash {
                    table = table.column(Column::initial(92.).clip(true));
                }
                for _ in 0..3 {
                    table = table.column(Column::initial(112.).at_least(80.).clip(true));
                }
                if old != s.selected {
                    table = table.scroll_to_row(s.selected, None);
                }
                table
                    .header(30., |mut header| {
                        for name in [
                            "Type",
                            "Document",
                            "Party / reason",
                            "Method",
                            "Value",
                            "In",
                            "Out",
                            "Balance",
                        ] {
                            if (cash && matches!(name, "Method" | "Value"))
                                || (!cash && name == "Balance")
                            {
                                continue;
                            }
                            header.col(|ui| {
                                let text = RichText::new(name)
                                    .font(theme::label(12.))
                                    .color(c::ON_SURFACE_VARIANT);
                                if matches!(name, "Value" | "In" | "Out" | "Balance") {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(text);
                                    });
                                } else {
                                    ui.label(text);
                                }
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(row_h, rows.len(), |mut row| {
                            let idx = row.index();
                            let e = rows[idx];
                            row.set_selected(s.selected == idx);
                            let tint = if e.flow > 0 {
                                c::SUCCESS_TEXT
                            } else if e.flow < 0 {
                                c::WARNING
                            } else {
                                c::PRIMARY
                            };
                            row.col(|ui| {
                                let (r, _) = ui
                                    .allocate_exact_size(egui::vec2(4., 16.), egui::Sense::hover());
                                ui.painter().rect_filled(r, 2, tint);
                                ui.label(egui::RichText::new(&e.kind).color(tint));
                            });
                            for v in [&e.document, &e.party] {
                                row.col(|ui| {
                                    ui.add(egui::Label::new(v).truncate()).on_hover_text(v);
                                });
                            }
                            if !cash {
                                row.col(|ui| {
                                    ui.label(&e.mode);
                                });
                            }
                            let amounts = if cash {
                                [
                                    (e.flow > 0).then_some(e.flow),
                                    (e.flow < 0).then_some(-e.flow),
                                    e.balance,
                                ]
                            } else {
                                [
                                    (e.mode.is_empty()).then_some(e.value),
                                    (e.flow > 0).then_some(e.flow),
                                    (e.flow < 0).then_some(-e.flow),
                                ]
                            };
                            for v in amounts {
                                row.col(|ui| {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if let Some(n) = v {
                                            let text = money(n);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&text).font(theme::mono(13.)),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(text);
                                        }
                                    });
                                });
                            }
                            let response = row.response();
                            if response.clicked() {
                                s.selected = idx;
                                s.details = true;
                            }
                        })
                    });
            });
    });
    if let Some(e) = rows.get(s.selected).filter(|_| details) {
        theme::page_fade_in(ui, "book_inspector", |ui| {
            surface().fill(c::SURFACE_CONTAINER_LOW).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&e.document).color(c::PRIMARY).strong());
                    ui.label(&e.kind);
                    ui.label(
                        RichText::new(money(if e.flow == 0 { e.value } else { e.flow }))
                            .font(theme::mono(15.)),
                    );
                    if let Some(id) = e.voucher {
                        if ui
                            .add(widgets::button_secondary(ui, "Reverse entry"))
                            .clicked()
                        {
                            let mut f = Form::new(Action::Reverse(id));
                            f.amount = money(-e.flow);
                            s.form = Some(f);
                        }
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height(52.)
                    .id_salt("voucher_detail")
                    .show(ui, |ui| {
                        ui.label(
                            [&e.party, &e.mode, &e.reference, &e.actor]
                                .iter()
                                .filter(|v| !v.is_empty())
                                .map(|v| v.as_str())
                                .collect::<Vec<_>>()
                                .join("   ·   "),
                        );
                        if e.notes != e.party && !e.notes.is_empty() {
                            theme::muted_ui(ui, &e.notes);
                        }
                    });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn book_layout_and_money() {
        assert_eq!(paise("12.3"), Ok(1230));
        assert_eq!(paise("0.05"), Ok(5));
        assert!(paise("0.005").is_err());
        assert_eq!(money(12345678), "1,23,456.78");
        assert_eq!(shift("2040-03-01", -1), "2040-02-29");
        let b = Book {
            entries: (0..200)
                .map(|i| Entry {
                    party: "Long customer name for layout testing of the transaction register"
                        .into(),
                    mode: "Cash".into(),
                    document: format!("CR-{i}"),
                    kind: "Receipt".into(),
                    flow: 12345678,
                    balance: Some(12345678),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        for width in [480., 980., 1280.] {
            let ctx = egui::Context::default();
            theme::set_light_theme(&ctx);
            let mut s = State {
                details: true,
                ..Default::default()
            };
            for cash in [false, true] {
                s.cash = cash;
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 720.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_max_width(width - 16.);
                        ui.set_max_height(650.);
                        register(ui, &mut s, &b);
                        assert!(
                            ui.min_rect().right() <= width + 1.,
                            "width {width} {:?}",
                            ui.min_rect()
                        );
                    },
                );
                out.textures_delta.clear();
            }
        }
    }
}
#[cfg(test)]
pub(super) fn guide_cash(ctx: &egui::Context, app: &AsterApp) {
    let state = State {
        cash: true,
        day: "2040-04-02".into(),
        working: app.date_text.clone(),
        details: true,
        ..Default::default()
    };
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(("books", app.selected_year, &app.current_user)),
            state,
        )
    });
}
pub(super) fn help_topic(ctx: &egui::Context, app: &AsterApp) -> &'static str {
    if ctx
        .data(|d| {
            d.get_temp::<State>(egui::Id::unique((
                "books",
                app.selected_year,
                &app.current_user,
            )))
        })
        .is_some_and(|s| s.cash)
    {
        "cash"
    } else {
        "day"
    }
}
