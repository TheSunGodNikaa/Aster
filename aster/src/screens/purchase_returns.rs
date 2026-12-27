use crate::utils::currency::format_paise;
use crate::{
    app::AsterApp,
    database::{PurchaseReturnDraft, ReturnLine, ReturnPreview, ReturnPurchase, ReturnRecord},
    theme::{self, color as c},
    widgets::{self, FieldOptions, card},
};
use eframe::egui::{self, RichText, Ui};

#[derive(Clone, Default)]
struct State {
    sales: bool,
    saleable: bool,
    year: i32,
    working_date: String,
    search: String,
    purchases: Vec<ReturnPurchase>,
    loaded: bool,
    selected: Option<ReturnPurchase>,
    lines: Vec<ReturnLine>,
    quantities: Vec<(String, String)>,
    date: String,
    picker: widgets::DatePickerState,
    reason: String,
    notes: String,
    review: Option<(PurchaseReturnDraft, ReturnPreview)>,
    history: Vec<ReturnRecord>,
    history_tab: bool,
    reverse: Option<ReturnRecord>,
    detail: Option<(ReturnRecord, Vec<(String, String, i64, i64, i64)>)>,
    reverse_reason: String,
    error: String,
}
fn qty(v: i64) -> String {
    if v % 1000 == 0 {
        format!("{}", v / 1000)
    } else {
        format!("{}.{:03}", v / 1000, v % 1000)
            .trim_end_matches('0')
            .to_owned()
    }
}
fn parse_qty(s: &str) -> Result<i64, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(0);
    }
    let (a, b) = s.split_once('.').unwrap_or((s, ""));
    if (a.is_empty() && b.is_empty())
        || !a.bytes().all(|x| x.is_ascii_digit())
        || !b.bytes().all(|x| x.is_ascii_digit())
        || b.len() > 3
    {
        return Err("Enter quantities with up to three decimal places.".into());
    }
    let a = if a.is_empty() {
        0
    } else {
        a.parse::<i64>().map_err(|_| "Quantity too large.")?
    };
    let b = if b.is_empty() {
        0
    } else {
        b.parse::<i64>().map_err(|_| "Invalid quantity.")? * 10i64.pow(3 - b.len() as u32)
    };
    a.checked_mul(1000)
        .and_then(|a| a.checked_add(b))
        .ok_or("Quantity too large.".into())
}
fn iso(s: &str) -> Result<String, String> {
    crate::date::parse_dmy_or_iso(s)
        .map(crate::date::format_iso)
        .ok_or("Enter a valid DD/MM/YYYY date.".into())
}
fn date_label(s: &str) -> String {
    crate::date::iso_to_dmy(s).unwrap_or_else(|| s.to_owned())
}
fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> egui::Response {
    widgets::field(
        ui,
        label,
        value,
        FieldOptions {
            hint,
            ..Default::default()
        },
    )
}
fn date_field(ui: &mut Ui, s: &mut State) {
    ui.label(
        RichText::new("Transaction date")
            .font(theme::type_scale::label_sm())
            .color(c::ON_SURFACE_VARIANT),
    );
    ui.horizontal(|ui| {
        ui.add_sized(
            [
                (ui.available_width() - 52.0).max(80.0),
                theme::density(ui.ctx()).field_height(),
            ],
            egui::TextEdit::singleline(&mut s.date).hint_text("DD/MM/YYYY"),
        );
        let r = widgets::date_picker_trigger(ui, s.picker.is_open());
        let (min, max) = crate::date::financial_year_bounds(s.year);
        let selected = iso(&s.date).unwrap_or_else(|_| min.clone());
        if r.clicked() {
            s.picker.open_for(&selected);
        }
        if let Some(v) = s.picker.show(
            ui.ctx(),
            "purchase_return_date",
            r.rect,
            &selected,
            Some(&min),
            Some(&max),
        ) {
            s.date = date_label(&v);
        }
    });
}
fn reload(app: &AsterApp, s: &mut State) {
    let result = app
        .db
        .as_ref()
        .ok_or("Database unavailable.".to_owned())
        .and_then(|db| {
            Ok((
                if s.sales {
                    db.return_sales(s.year, &s.search)
                } else {
                    db.return_purchases(s.year, &s.search)
                }?,
                if s.sales {
                    db.sales_return_history(s.year)
                } else {
                    db.purchase_return_history(s.year)
                }?,
            ))
        });
    match result {
        Ok((p, h)) => {
            s.purchases = p;
            s.history = h;
            s.error.clear();
            s.loaded = true;
        }
        Err(e) => {
            s.error = e;
            s.loaded = true;
        }
    }
}
fn draft(s: &State) -> Result<PurchaseReturnDraft, String> {
    let purchase = s.selected.as_ref().ok_or("Select a purchase.")?;
    let mut lines = Vec::new();
    for (l, (q, f)) in s.lines.iter().zip(&s.quantities) {
        let q = parse_qty(q)?;
        let f = parse_qty(f)?;
        if q > 0 || f > 0 {
            lines.push((l.id, q, f));
        }
    }
    Ok(PurchaseReturnDraft {
        purchase_id: purchase.id,
        date: iso(&s.date)?,
        reason: s.reason.clone(),
        notes: s.notes.clone(),
        lines,
    })
}
fn heading(ui: &mut Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).font(theme::type_scale::title_md()));
    theme::muted_ui(ui, sub);
}
pub(crate) fn show(ui: &mut Ui, app: &mut AsterApp) {
    let sales = app.workspace_page == super::WorkspacePage::SalesReturns;
    let id = egui::Id::unique(("return_state", sales, app.current_user.clone()));
    let mut s = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<State>(id).unwrap_or_default());
    if s.year != app.selected_year || s.working_date != app.date_text {
        s = State {
            sales,
            year: app.selected_year,
            working_date: app.date_text.clone(),
            date: app.date_text.clone(),
            ..Default::default()
        };
    }
    if !s.loaded {
        reload(app, &mut s);
    }
    widgets::page_header(
        ui,
        "Transactions",
        if s.sales {
            "Sales returns"
        } else {
            "Purchase returns"
        },
        if s.sales {
            "Issue credit notes against original sales invoices"
        } else {
            "Return purchased batches and record supplier credits"
        },
        |ui| {
            if theme::refresh_button(ui, "purchase_return_refresh", "Refresh").clicked() {
                reload(app, &mut s);
            }
        },
    );
    ui.add_space(8.0);
    widgets::segmented_value(
        ui,
        &mut s.history_tab,
        &[
            (false, "New return"),
            (
                true,
                if s.sales {
                    "Credit notes"
                } else {
                    "Return history"
                },
            ),
        ],
        136.0,
        c::SURFACE_CONTAINER_LOW,
        "purchase_return_tabs",
    );
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .id_salt((
            "return_content",
            sales,
            s.history_tab,
            s.review.is_some(),
            s.detail.is_some(),
            s.reverse.is_some(),
        ))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if s.history_tab {
                draw_history(ui, app, &mut s);
            } else if s.review.is_some() {
                draw_review(ui, app, &mut s);
            } else {
                draw_form(ui, app, &mut s);
            }
            if !s.error.is_empty() {
                ui.add_space(8.0);
                ui.colored_label(c::ERROR, &s.error);
            }
        });
    ui.ctx().data_mut(|d| d.insert_temp(id, s));
}
fn draw_form(ui: &mut Ui, app: &mut AsterApp, s: &mut State) {
    card(ui, |ui| {
        heading(
            ui,
            if s.sales {
                "Original invoice"
            } else {
                "Original purchase"
            },
            if s.sales {
                "Search by customer or invoice number."
            } else {
                "Search by supplier, purchase number or supplier invoice number."
            },
        );
        if let Some(p) = s.selected.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&p.number).font(theme::type_scale::title_md()));
                if ui
                    .add(widgets::button_secondary(
                        ui,
                        if s.sales {
                            "Change invoice"
                        } else {
                            "Change purchase"
                        },
                    ))
                    .clicked()
                {
                    s.selected = None;
                    s.lines.clear();
                    s.quantities.clear();
                    s.error.clear();
                }
            });
            ui.label(format!("{}  ·  {}", p.supplier, date_label(&p.date)));
            theme::muted_ui(
                ui,
                &format!(
                    "Original {}   ·   Previously returned {}",
                    format_paise(p.total),
                    format_paise(p.returned)
                ),
            );
        } else {
            let r = field(
                ui,
                if s.sales {
                    "Find invoice"
                } else {
                    "Find purchase"
                },
                &mut s.search,
                if s.sales {
                    "Customer or invoice number"
                } else {
                    "Supplier or document number"
                },
            );
            if ui.add(widgets::button_secondary(ui, "Search")).clicked()
                || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                reload(app, s);
            }
            if s.purchases.is_empty() {
                theme::muted_ui(
                    ui,
                    if s.sales {
                        "No posted invoices match this search."
                    } else {
                        "No posted purchases match this search."
                    },
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("purchase_return_matches")
                .max_height(240.0)
                .show(ui, |ui| {
                    for p in &s.purchases {
                        if ui
                            .add_sized(
                                [ui.available_width(), 48.0],
                                egui::Button::new(format!(
                                    "{}  ·  {}\n{}  ·  {}",
                                    p.number,
                                    p.supplier,
                                    date_label(&p.date),
                                    format_paise(p.total)
                                )),
                            )
                            .clicked()
                        {
                            match app
                                .db
                                .as_ref()
                                .ok_or("Database unavailable.".to_owned())
                                .and_then(|db| {
                                    if s.sales {
                                        db.sales_return_lines(s.year, p.id)
                                    } else {
                                        db.purchase_return_lines(s.year, p.id)
                                    }
                                }) {
                                Ok(lines) => {
                                    s.quantities =
                                        vec![(String::new(), String::new()); lines.len()];
                                    s.lines = lines;
                                    s.selected = Some(p.clone());
                                    s.error.clear();
                                }
                                Err(e) => s.error = e,
                            }
                        }
                    }
                });
        }
    });
    if s.selected.is_none() {
        return;
    }
    ui.add_space(12.0);
    theme::page_fade_in(ui, "purchase_return_details", |ui| {
        card(ui, |ui| {
            heading(
                ui,
                "Return details",
                if s.sales {
                    "Enter only goods cleared for resale. Both paid and free units return to available stock."
                } else {
                    "Enter paid and free quantities separately. The original purchase and current batch stock both limit returns."
                },
            );
            date_field(ui, s);
            field(
                ui,
                "Reason",
                &mut s.reason,
                if s.sales {
                    "e.g. Excess order"
                } else {
                    "e.g. Damaged goods, wrong item"
                },
            );
            field(
                ui,
                "Notes (optional)",
                &mut s.notes,
                if s.sales {
                    "Customer reference or additional details"
                } else {
                    "Supplier reference or additional details"
                },
            );
            ui.add_space(12.0);
            for (l, (q, f)) in s.lines.iter().zip(&mut s.quantities) {
                ui.push_id(l.id, |ui| {
                    ui.label(RichText::new(&l.name).font(theme::type_scale::title_md()));
                    theme::muted_ui(
                        ui,
                        &format!(
                            "Batch {}  ·  Remaining original: {} paid / {} free",
                            l.batch,
                            qty(l.remaining),
                            qty(l.free)
                        ),
                    );
                    theme::muted_ui(
                        ui,
                        &format!(
                            "On hand: {} paid / {} free",
                            qty(l.stock),
                            qty(l.free_stock)
                        ),
                    );
                    ui.columns(2, |cols| {
                        field(&mut cols[0], "Paid quantity", q, "0");
                        field(&mut cols[1], "Free quantity", f, "0");
                    });
                    ui.separator();
                });
            }
            if widgets::button_primary(ui, "Review return").clicked() {
                let r = draft(s).and_then(|d| {
                    app.db
                        .as_ref()
                        .ok_or("Database unavailable.".to_owned())
                        .and_then(|db| {
                            if s.sales {
                                db.preview_sales_return(s.year, &d)
                            } else {
                                db.preview_purchase_return(s.year, &d)
                            }
                        })
                        .map(|p| (d, p))
                });
                match r {
                    Ok(v) => {
                        s.saleable = false;
                        s.review = Some(v);
                        s.error.clear();
                    }
                    Err(e) => s.error = e,
                }
            }
        });
    });
}
fn draw_review(ui: &mut Ui, app: &mut AsterApp, s: &mut State) {
    let Some((d, p)) = s.review.clone() else {
        return;
    };
    theme::page_fade_in(ui, "purchase_return_review", |ui| {
        card(ui, |ui| {
            heading(
                ui,
                if s.sales {
                    "Review credit note"
                } else {
                    "Review purchase return"
                },
                if s.sales {
                    "Posting restores saleable stock and reduces the customer balance. Any excess remains as credit. No cash refund is recorded."
                } else {
                    "Posting removes stock and reduces supplier payable. The original invoice remains unchanged."
                },
            );
            if let Some(source) = &s.selected {
                ui.label(
                    RichText::new(format!("{} · {}", source.number, source.supplier)).strong(),
                );
            }
            ui.label(format!("{}  ·  {}", date_label(&d.date), d.reason));
            for &(id, q, f, _) in &p.lines {
                if let Some(l) = s.lines.iter().find(|l| l.id == id) {
                    ui.label(format!(
                        "{} · {} — {} paid / {} free",
                        l.name,
                        l.batch,
                        qty(q),
                        qty(f)
                    ));
                }
            }
            ui.separator();
            for (name, value) in ["Taxable value", "CGST", "SGST", "IGST"]
                .into_iter()
                .zip(p.amounts)
            {
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format_paise(value));
                    });
                });
            }
            if p.round_off != 0 {
                ui.label(format!("Invoice rounding  {}", format_paise(p.round_off)));
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(if s.sales {
                        "Customer credit"
                    } else {
                        "Supplier credit"
                    })
                    .font(theme::type_scale::title_md()),
                );
                ui.label(
                    RichText::new(format_paise(p.total()))
                        .font(theme::type_scale::title_md())
                        .color(c::PRIMARY),
                );
            });
            ui.add_space(8.0);
            if s.sales {
                ui.checkbox(
                    &mut s.saleable,
                    "I checked the returned units and cleared them for resale.",
                );
            }
            ui.add_enabled_ui(!s.sales || s.saleable, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if widgets::button_primary(
                        ui,
                        if s.sales {
                            "Issue credit note"
                        } else {
                            "Confirm and post return"
                        },
                    )
                    .clicked()
                    {
                        match app
                            .db
                            .as_ref()
                            .ok_or("Database unavailable.".to_owned())
                            .and_then(|db| {
                                if s.sales {
                                    db.post_sales_return(s.year, &d, &p, &app.current_user)
                                } else {
                                    db.post_purchase_return(s.year, &d, &p, &app.current_user)
                                }
                            }) {
                            Ok(id) => {
                                app.notification_center.success_toast(if s.sales {
                                    format!("Credit note CN-{id:06} issued.")
                                } else {
                                    format!("Purchase return PR-{id:06} posted.")
                                });
                                s.review = None;
                                s.selected = None;
                                s.lines.clear();
                                s.quantities.clear();
                                s.reason.clear();
                                s.notes.clear();
                                s.history_tab = true;
                                invalidate_dependents(ui.ctx());
                                reload(app, s);
                            }
                            Err(e) => s.error = e,
                        }
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(widgets::button_secondary(ui, "Edit return"))
                    .clicked()
                {
                    s.review = None;
                    s.error.clear();
                }
            });
        });
    });
}
fn draw_history(ui: &mut Ui, app: &mut AsterApp, s: &mut State) {
    if let Some((r, lines)) = s.detail.clone() {
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&r.number).font(theme::type_scale::title_md()));
                if ui
                    .add(widgets::button_secondary(ui, "Close document"))
                    .clicked()
                {
                    s.detail = None;
                }
            });
            theme::muted_ui(
                ui,
                &format!(
                    "Source document {} · {} · {}",
                    r.purchase,
                    r.supplier,
                    date_label(&r.date)
                ),
            );
            ui.label(format!("Reason: {}", r.reason));
            if !r.notes.is_empty() {
                ui.label(&r.notes);
            }
            ui.separator();
            for (name, batch, q, f, total) in &lines {
                ui.label(RichText::new(name).strong());
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Batch {batch} · {} paid / {} free",
                        qty(*q),
                        qty(*f)
                    ));
                    ui.label(format_paise(*total));
                });
            }
            ui.separator();
            let rounding = r.total - r.amounts.iter().sum::<i64>();
            if rounding != 0 {
                ui.label(format!("Invoice rounding  {}", format_paise(rounding)));
            }
            for (name, value) in ["Taxable value", "CGST", "SGST", "IGST", "Total credit"]
                .into_iter()
                .zip(r.amounts.into_iter().chain([r.total]))
            {
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format_paise(value));
                    });
                });
            }
            theme::muted_ui(ui, &format!("Recorded by {}", r.actor));
            if let Some(date) = &r.reversed {
                ui.colored_label(
                    c::WARNING,
                    format!(
                        "Reversed {} by {} — {}",
                        date_label(date),
                        r.reversal_actor.as_deref().unwrap_or(""),
                        r.reversal_reason.as_deref().unwrap_or("")
                    ),
                );
            }
        });
        ui.add_space(12.0);
    }

    if let Some(r) = s.reverse.clone() {
        card(ui, |ui| {
            heading(
                ui,
                if s.sales {
                    "Reverse credit note"
                } else {
                    "Reverse purchase return"
                },
                if s.sales {
                    "This removes the restored stock and reinstates the customer balance."
                } else {
                    "This restores the returned stock and supplier liability. The original return stays in history."
                },
            );
            ui.label(format!(
                "{}  ·  {}  ·  {}",
                r.number,
                r.supplier,
                format_paise(r.total)
            ));
            date_field(ui, s);
            field(ui, "Reversal reason", &mut s.reverse_reason, "Required");
            ui.horizontal_wrapped(|ui| {
                if widgets::button_primary(ui, "Confirm reversal").clicked() {
                    let result = iso(&s.date).and_then(|date| {
                        app.db
                            .as_ref()
                            .ok_or("Database unavailable.".to_owned())
                            .and_then(|db| {
                                if s.sales {
                                    db.reverse_sales_return(
                                        s.year,
                                        r.id,
                                        &date,
                                        &s.reverse_reason,
                                        &app.current_user,
                                    )
                                } else {
                                    db.reverse_purchase_return(
                                        s.year,
                                        r.id,
                                        &date,
                                        &s.reverse_reason,
                                        &app.current_user,
                                    )
                                }
                            })
                    });
                    match result {
                        Ok(()) => {
                            app.notification_center.success_toast(if s.sales {
                                "Credit note reversed."
                            } else {
                                "Purchase return reversed."
                            });
                            s.reverse = None;
                            s.detail = None;
                            invalidate_dependents(ui.ctx());
                            reload(app, s);
                        }
                        Err(e) => s.error = e,
                    }
                }
                if ui.add(widgets::button_secondary(ui, "Cancel")).clicked() {
                    s.reverse = None;
                    s.error.clear();
                }
            });
        });
        ui.add_space(12.0);
    }
    card(ui, |ui| {
        heading(
            ui,
            if s.sales {
                "Credit note register"
            } else {
                "Return register"
            },
            "Most recent 200 returns in the selected financial year.",
        );
        if s.history.is_empty() {
            theme::muted_ui(
                ui,
                if s.sales {
                    "No credit notes recorded yet."
                } else {
                    "No purchase returns recorded yet."
                },
            );
        }
        for r in &s.history {
            ui.push_id(r.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&r.number).font(theme::type_scale::title_md()));
                    ui.label(format_paise(r.total));
                    ui.label(
                        RichText::new(if r.reversed.is_some() {
                            "Reversed"
                        } else {
                            "Posted"
                        })
                        .color(if r.reversed.is_some() {
                            c::ON_SURFACE_VARIANT
                        } else {
                            c::SUCCESS
                        }),
                    );
                });
                theme::muted_ui(
                    ui,
                    &format!("{} · {} · {}", r.purchase, r.supplier, date_label(&r.date)),
                );
                ui.label(&r.reason);
                if ui
                    .add(widgets::button_secondary(ui, "View document"))
                    .clicked()
                {
                    match app
                        .db
                        .as_ref()
                        .ok_or("Database unavailable.".to_owned())
                        .and_then(|db| {
                            if s.sales {
                                db.sales_return_document_lines(s.year, r.id)
                            } else {
                                db.purchase_return_document_lines(s.year, r.id)
                            }
                        }) {
                        Ok(lines) => {
                            s.detail = Some((r.clone(), lines));
                            s.error.clear();
                        }
                        Err(e) => s.error = e,
                    }
                }
                if let Some(date) = &r.reversed {
                    theme::muted_ui(ui, &format!("Reversed {}", date_label(date)));
                } else if ui
                    .add(widgets::button_secondary(ui, "Reverse return"))
                    .clicked()
                {
                    s.reverse = Some(r.clone());
                    s.reverse_reason.clear();
                    s.date = s.working_date.clone();
                    s.error.clear();
                }
                ui.separator();
            });
        }
    });
}

fn invalidate_dependents(ctx: &egui::Context) {
    super::accounts::invalidate_after_return(ctx);
    super::stock::invalidate_after_return(ctx);
    super::reports::invalidate_after_return(ctx);
    super::dashboard::invalidate_after_return(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precise_quantity_and_return_form_fits_desktop_widths() {
        assert_eq!(parse_qty("1.125"), Ok(1125));
        assert!(parse_qty("1.0001").is_err());
        assert!(parse_qty("-1").is_err());
        let mut app = super::super::stock::movements::tests::fixture_app();
        let mut s = State {
            year: 2040,
            date: "02/04/2040".into(),
            selected: Some(ReturnPurchase {
                id: 1,
                number: "PUR-000001".into(),
                supplier: "Example pharmaceutical supplier".into(),
                date: "2040-04-01".into(),
                total: 11800,
                returned: 0,
            }),
            lines: vec![ReturnLine::sample()],
            quantities: vec![("1.125".into(), "0.5".into())],
            reason: "Damaged goods".into(),
            ..Default::default()
        };
        assert_eq!(draft(&s).unwrap().lines, vec![(1, 1125, 500)]);
        for (sales, width) in [(false, 440.0), (false, 800.0), (true, 440.0), (true, 800.0)] {
            s.sales = sales;
            let ctx = egui::Context::default();
            theme::set_light_theme(&ctx);
            let mut right = 0.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 900.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    ui.set_max_width(width - 16.0);
                    draw_form(ui, &mut app, &mut s);
                    right = ui.min_rect().right();
                },
            );
            out.textures_delta.clear();
            assert!(
                right <= width + 1.0,
                "Return form overflow at {width}: {right}"
            );
        }
    }
}
#[cfg(test)]
pub(super) fn guide_form(ctx: &egui::Context, app: &AsterApp, sales: bool) {
    let mut s = State {
        sales,
        year: app.selected_year,
        working_date: app.date_text.clone(),
        date: app.date_text.clone(),
        ..Default::default()
    };
    reload(app, &mut s);
    let p = s.purchases.first().unwrap().clone();
    let db = app.db.as_ref().unwrap();
    s.lines = if sales {
        db.sales_return_lines(s.year, p.id)
    } else {
        db.purchase_return_lines(s.year, p.id)
    }
    .unwrap();
    s.quantities = vec![("1".into(), String::new()); s.lines.len()];
    s.selected = Some(p);
    s.reason = "Excess order".into();
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(("return_state", sales, app.current_user.clone())),
            s,
        )
    });
}
