use super::*;
use crate::{screens::WorkspacePage, theme, widgets};
use egui_extras::{Column, TableBuilder};

const MODES: [&str; 4] = ["Cash", "UPI", "Bank transfer", "Cheque"];

fn post_entry(
    app: &AsterApp,
    year: i32,
    customer: bool,
    form: &SupplierForm,
) -> Result<i64, String> {
    if !form.allocation_total().is_some_and(|total| total > 0) {
        return Err("Check the allocated amounts.".into());
    }
    let mut draft = crate::database::SupplierPaymentDraft {
        supplier_id: form.supplier_id,
        payment_date: form.date_iso().unwrap_or_default(),
        payment_mode: MODES[form.method].into(),
        reference_no: form.reference.clone(),
        notes: form.notes.clone(),
        ..Default::default()
    };
    for (id, _, _, value) in &form.allocations {
        if let Some(amount) = crate::screens::invoices::parse_rupees(value) {
            if *id == 0 {
                draft.opening_paise = amount;
            } else {
                draft.allocations.push((*id, amount));
            }
        }
    }
    app.db
        .as_ref()
        .ok_or("Database unavailable.".to_owned())
        .and_then(|db| {
            if customer {
                db.record_customer_receipt(
                    year,
                    &crate::database::CustomerReceiptDraft {
                        customer_id: draft.supplier_id,
                        payment_date: draft.payment_date,
                        payment_mode: draft.payment_mode,
                        reference_no: draft.reference_no,
                        notes: draft.notes,
                        opening_paise: draft.opening_paise,
                        allocations: draft.allocations,
                    },
                    &app.current_user,
                )
            } else {
                db.record_supplier_payment(year, &draft, &app.current_user)
            }
        })
}

fn entry(ui: &mut Ui, app: &mut AsterApp, state: &mut State, account: &Account) -> bool {
    let mut reload = false;
    let customer = state.kind == AccountType::Customers;
    card(ui, |ui| {
        ui.label(
            RichText::new(if customer {
                "New receipt"
            } else {
                "New payment"
            })
            .font(theme::heading(18.)),
        );
        if let Some(form) = state.supplier_form.as_mut() {
            ui.separator();

            ui.columns(2, |cols| {
                let label = if customer {
                    "Receipt date"
                } else {
                    "Payment date"
                };
                cols[0].label(
                    RichText::new(label)
                        .font(crate::theme::type_scale::label_sm())
                        .color(c::ON_SURFACE_VARIANT),
                );
                cols[0].horizontal(|ui| {
                    let width =
                        (ui.available_width() - ui.spacing().item_spacing.x - 38.).max(64.0);
                    ui.add_sized(
                        [width, crate::theme::density(ui.ctx()).field_height()],
                        egui::TextEdit::singleline(&mut form.date).hint_text("DD/MM/YYYY"),
                    );
                    let trigger = ui
                        .add(
                            egui::Button::image(
                                egui_lucide::Lucide::Calendar
                                    .size(17.)
                                    .color(c::PRIMARY)
                                    .image(),
                            )
                            .min_size(egui::vec2(38., theme::density(ui.ctx()).field_height())),
                        )
                        .on_hover_text("Choose date");
                    let (min, max) = crate::date::financial_year_bounds(state.year);
                    let selected = form.date_iso().unwrap_or_else(|| min.clone());
                    if trigger.clicked() {
                        form.date_picker.open_for(&selected);
                    }
                    if let Some(date) = form.date_picker.show(
                        ui.ctx(),
                        "account_payment_date",
                        trigger.rect,
                        &selected,
                        Some(&min),
                        Some(&max),
                    ) {
                        form.date = crate::date::iso_to_dmy(&date).unwrap_or_default();
                    }
                });
                cols[1].label(
                    RichText::new("Payment method")
                        .font(crate::theme::type_scale::label_sm())
                        .color(c::ON_SURFACE_VARIANT),
                );
                egui::ComboBox::from_id_salt("supplier_payment_mode")
                    .width(cols[1].available_width())
                    .selected_text(MODES[form.method])
                    .show_ui(&mut cols[1], |ui| {
                        for (i, method) in MODES.iter().enumerate() {
                            ui.selectable_value(&mut form.method, i, *method);
                        }
                    });
            });
            crate::widgets::field(
                ui,
                "Reference / transaction ID",
                &mut form.reference,
                crate::widgets::FieldOptions {
                    hint: "Optional bank, UPI or cheque reference",
                    ..Default::default()
                },
            );
            crate::widgets::field(
                ui,
                "Notes",
                &mut form.notes,
                crate::widgets::FieldOptions {
                    hint: "Optional payment notes",
                    ..Default::default()
                },
            );
            ui.add_space(8.0);
            ui.label(if form.invoice_only {
                "Amount received for this invoice (INR)"
            } else if customer {
                "Split the receipt across outstanding bills (INR)"
            } else {
                "Split the payment across outstanding bills (INR)"
            });
            ScrollArea::vertical()
                .id_salt("supplier_payment_allocations")
                .max_height(260.0)
                .show(ui, |ui| {
                    draw_allocation_rows(ui, form);
                });
            ui.add_space(8.);
            let total = form.allocation_total();
            let valid = form.can_post(state.year, account.balance(state.kind));
            egui::Frame::new()
                .fill(c::PRIMARY_CONTAINER)
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        cols[0].label(
                            RichText::new(if customer {
                                "Receipt total"
                            } else {
                                "Payment total"
                            })
                            .font(crate::theme::type_scale::label_sm())
                            .color(c::ON_SURFACE_VARIANT),
                        );
                        cols[0].label(
                            RichText::new(
                                total
                                    .map(format_paise)
                                    .unwrap_or_else(|| "Invalid allocation".into()),
                            )
                            .font(crate::theme::type_scale::headline_md())
                            .color(c::PRIMARY),
                        );
                        cols[1].label(
                            RichText::new("Balance after posting")
                                .font(crate::theme::type_scale::label_sm())
                                .color(c::ON_SURFACE_VARIANT),
                        );
                        cols[1].label(
                            RichText::new(
                                total
                                    .filter(|_| valid)
                                    .map(|value| format_paise(account.balance(state.kind) - value))
                                    .unwrap_or_else(|| "—".into()),
                            )
                            .font(crate::theme::type_scale::headline_md()),
                        );
                    });
                });
            if !valid {
                crate::theme::muted_ui(
                    ui,
                    if total.is_none() {
                        "Check allocation amounts; each must be within the document's due amount."
                    } else if !form
                        .date_iso()
                        .is_some_and(|date| crate::date::in_financial_year(&date, state.year))
                    {
                        "Choose a date inside the selected financial year."
                    } else {
                        "Allocate a positive amount within the outstanding balance."
                    },
                );
            }
            if !form.error.is_empty() {
                ui.colored_label(c::ERROR, &form.error);
            }
            let mut cancel = false;
            ui.horizontal(|ui| {
                if ui
                    .add_enabled_ui(valid, |ui| {
                        crate::widgets::button_primary(
                            ui,
                            if customer {
                                "Post receipt"
                            } else {
                                "Post payment"
                            },
                        )
                    })
                    .inner
                    .clicked()
                {
                    match post_entry(app, state.year, customer, form) {
                        Ok(id) => {
                            app.notification_center.success_toast(format!(
                                "{} #{id} recorded.",
                                if customer {
                                    "Customer receipt"
                                } else {
                                    "Supplier payment"
                                }
                            ));
                            reload = true;
                        }
                        Err(error) => form.error = error,
                    }
                }
                cancel = ui
                    .add(crate::widgets::button_secondary(ui, "Cancel"))
                    .clicked();
            });
            if cancel {
                state.supplier_form = None;
            }
        }
    });
    reload
}

#[derive(Default, Clone)]
struct Desk {
    data: State,
    ledger: bool,
    query: String,
    item: Option<i64>,
    jump: bool,
}
impl Desk {
    fn busy(&self) -> bool {
        self.data.supplier_form.is_some() || self.data.supplier_reversal.is_some()
    }
    fn select(&mut self, app: &AsterApp, kind: AccountType, party: Option<i64>) {
        self.query.clear();
        self.item = None;
        self.jump = true;
        self.data = State {
            kind,
            selected: party,
            payment_screen: true,
            ..Default::default()
        };
        load_accounts(app, &mut self.data);
    }
}

fn key(app: &AsterApp) -> Id {
    Id::unique(("payments_desk", app.selected_year, &app.current_user))
}
pub(super) fn open(ctx: &egui::Context, app: &mut AsterApp, kind: AccountType, id: i64) {
    let k = key(app);
    let mut desk = ctx
        .data_mut(|d| d.remove_temp::<Desk>(k))
        .unwrap_or_default();
    if desk.busy() {
        if desk.data.kind != kind || desk.data.selected != Some(id) {
            app.notification_center
                .error_toast("Finish or cancel the existing entry before changing accounts.");
        }
    } else {
        desk.select(app, kind, Some(id));
        desk.ledger = false;
    }
    ctx.data_mut(|d| d.insert_temp(k, desk));
    app.open_page(WorkspacePage::Payments);
}

/// Open only the requested invoice. Never fall back to the first party or an
/// unrelated open document when the register is stale.
pub(crate) fn open_invoice_receipt(
    ctx: &egui::Context,
    app: &mut AsterApp,
    customer: i64,
    invoice: i64,
    number: &str,
) {
    let k = key(app);
    if ctx
        .data(|d| d.get_temp::<Desk>(k))
        .is_some_and(|d| d.busy())
    {
        app.notification_center.error_toast("Finish or cancel the current entry in Payments & ledger before opening another receipt.");
        app.open_page(WorkspacePage::Payments);
        return;
    }
    let mut desk = Desk::default();
    desk.select(app, AccountType::Customers, Some(customer));
    if !desk.data.error.is_empty() {
        app.notification_center.error_toast(desk.data.error);
        return;
    }
    let account = desk.data.accounts.iter().find(|a| a.id == customer);
    let bill = desk
        .data
        .documents
        .iter()
        .find(|d| d.id == invoice && d.number == number && d.due() > 0);
    let (Some(account), Some(bill)) = (account, bill) else {
        app.notification_center
            .error_toast("This invoice is no longer outstanding. Refresh Invoices.");
        return;
    };
    if account.balance(AccountType::Customers) <= 0 {
        app.notification_center.error_toast(
            "Customer credits cover the balance. Check Accounts before collecting money.",
        );
        return;
    }
    desk.data.supplier_form = Some(SupplierForm {
        supplier_id: customer,
        date: app.date_text.clone(),
        allocations: vec![(
            bill.id,
            format!("{}   /   {}", bill.number, date(&bill.date)),
            bill.due(),
            String::new(),
        )],
        invoice_only: true,
        ..Default::default()
    });
    ctx.data_mut(|d| d.insert_temp(k, desk));
    app.open_page(WorkspacePage::Payments);
}
pub(crate) fn help_topic(ctx: &egui::Context) -> &'static str {
    ctx.data(|d| d.get_temp::<&'static str>(Id::unique("payments_topic")))
        .unwrap_or("customers-ledger")
}
fn date(s: &str) -> String {
    crate::date::iso_to_dmy(s).unwrap_or_else(|| s.to_owned())
}
fn draft(state: &State, account: &Account, day: &str) -> SupplierForm {
    let mut allocations = Vec::new();
    let opening = (account.opening - account.opening_paid).max(0);
    if opening > 0 {
        allocations.push((0, "Opening balance".into(), opening, String::new()));
    }
    allocations.extend(state.documents.iter().filter(|d| d.due() > 0).map(|d| {
        (
            d.id,
            format!("{}   /   {}", d.number, date(&d.date)),
            d.due(),
            String::new(),
        )
    }));
    SupplierForm {
        supplier_id: account.id,
        date: date(day),
        allocations,
        ..Default::default()
    }
}

fn parties(ui: &mut Ui, app: &AsterApp, desk: &mut Desk, height: f32) {
    let busy = desk.busy();
    card(ui, |ui| {
        ui.add_enabled_ui(!busy, |ui| {
            let customer = desk.data.kind == AccountType::Customers;
            let edit = ui.add(
                egui::TextEdit::singleline(&mut desk.query)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 9))
                    .hint_text("Name, city, phone or GSTIN"),
            );
            let q = desk.query.trim().to_lowercase();
            let rows: Vec<_> = desk
                .data
                .accounts
                .iter()
                .filter(|p| {
                    q.is_empty()
                        || [&p.name, &p.city, &p.phone, &p.gstin]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&q))
                })
                .collect();
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.label(caps(if customer { "CUSTOMERS" } else { "SUPPLIERS" }));
                theme::muted_ui(ui, &rows.len().to_string());
                if !q.is_empty() && ui.link("Clear").clicked() {
                    desk.query.clear();
                }
            });
            ui.add_space(4.);
            let mut pick = None;
            if !busy && !rows.iter().any(|p| Some(p.id) == desk.data.selected) {
                if let Some(first) = rows.first() {
                    pick = Some(first.id);
                } else {
                    desk.data.selected = None;
                    desk.item = None;
                }
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                pick = rows.first().map(|a| a.id);
            }
            if rows.is_empty() {
                theme::muted_ui(ui, "No matching accounts.");
            }
            let mut list = ScrollArea::vertical()
                .id_salt(("party_rows", customer))
                .max_height(height)
                .auto_shrink([false, true]);
            let row_h = 58.;
            if desk.jump || edit.changed() {
                let pos = if edit.changed() {
                    0
                } else {
                    rows.iter()
                        .position(|a| Some(a.id) == desk.data.selected)
                        .unwrap_or(0)
                };
                list =
                    list.vertical_scroll_offset(pos as f32 * (row_h + ui.spacing().item_spacing.y));
                desk.jump = false;
            }
            list.show_rows(ui, row_h, rows.len(), |ui, range| {
                for a in &rows[range] {
                    let chosen = Some(a.id) == desk.data.selected;
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), row_h),
                        Sense::click(),
                    );
                    let response = response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("{}  {}", a.name, a.phone));
                    let hovered = ui.ctx().animate_bool_with_time(
                        response.id,
                        response.hovered(),
                        theme::anim(ui.ctx()),
                    );
                    let p = ui.painter();
                    p.rect_filled(
                        rect,
                        9,
                        if chosen {
                            c::PRIMARY_CONTAINER
                        } else {
                            theme::lerp_color(c::SURFACE, c::SURFACE_LOW, hovered)
                        },
                    );
                    if chosen {
                        p.rect_filled(
                            Rect::from_min_size(
                                rect.left_top() + egui::vec2(0., 9.),
                                egui::vec2(3., 40.),
                            ),
                            2,
                            c::PRIMARY,
                        );
                    }
                    let x = rect.left() + 12.;
                    p.text(
                        egui::pos2(x, rect.top() + 17.),
                        Align2::LEFT_CENTER,
                        truncate(&a.name, ((rect.width() - 28.) / 8.) as usize),
                        theme::label(14.),
                        if chosen { c::PRIMARY } else { c::ON_SURFACE },
                    );
                    let balance = a.balance(desk.data.kind);
                    let amount = format_paise(balance);
                    let city = if a.city.is_empty() {
                        format!("#{}", a.id)
                    } else {
                        a.city.clone()
                    };
                    p.text(
                        egui::pos2(x, rect.top() + 40.),
                        Align2::LEFT_CENTER,
                        truncate(
                            &city,
                            ((rect.width() - amount.chars().count() as f32 * 8. - 36.).max(40.)
                                / 7.) as usize,
                        ),
                        theme::body(12.),
                        c::ON_SURFACE_VARIANT,
                    );
                    p.text(
                        egui::pos2(rect.right() - 10., rect.top() + 40.),
                        Align2::RIGHT_CENTER,
                        amount,
                        theme::mono(12.5),
                        if balance > 0 {
                            c::ON_SURFACE
                        } else {
                            c::SUCCESS_TEXT
                        },
                    );
                    if response.clicked() {
                        pick = Some(a.id);
                    }
                }
            });
            if let Some(id) = pick {
                desk.data.selected = Some(id);
                desk.item = None;
                load_documents(app, &mut desk.data);
            }
        });
    });
}

fn cell_text(ui: &mut Ui, text: String, number: bool) {
    let font = if number {
        theme::mono(13.)
    } else {
        theme::body(13.5)
    };
    let layout = if number {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    ui.with_layout(layout, |ui| {
        ui.add(egui::Label::new(RichText::new(&text).font(font)).truncate())
            .on_hover_text(text);
    });
}

fn register(ui: &mut Ui, desk: &mut Desk, account: &Account, height: f32) {
    let ledger = desk.ledger;
    let state = &desk.data;
    let customer = state.kind == AccountType::Customers;
    let len = if ledger {
        state.ledger.len()
    } else {
        state.supplier_payments.len()
    };
    if ledger
        && state
            .ledger
            .last()
            .is_some_and(|r| r.balance != account.balance(state.kind))
    {
        ui.colored_label(c::ERROR, "Ledger does not match the account balance.");
    }
    if len == 0 {
        ui.add_space(22.);
        empty(
            ui,
            if customer {
                "No receipts yet"
            } else {
                "No payments yet"
            },
            "Posted transactions for this account will appear here.",
        );
        ui.add_space(20.);
        return;
    }
    let labels = if ledger {
        ["Date", "Document", "Debit", "Credit", "Balance"]
    } else {
        ["Date", "Reference", "Method", "Amount", "Status"]
    };
    let h = if ledger { height } else { height.min(240.) };
    ScrollArea::horizontal()
        .id_salt("payment_register_x")
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().max(570.));
            TableBuilder::new(ui)
                .id_salt(("settlement_table", ledger, customer, account.id))
                .striped(true)
                .sense(if ledger {
                    Sense::hover()
                } else {
                    Sense::click()
                })
                .cell_layout(Layout::left_to_right(Align::Center))
                .max_scroll_height(h)
                .min_scrolled_height(40.)
                .column(Column::exact(90.))
                .column(Column::remainder().at_least(98.).clip(true))
                .column(Column::exact(100.))
                .column(Column::exact(102.))
                .column(Column::exact(104.))
                .header(32., |mut header| {
                    for (i, label) in labels.iter().enumerate() {
                        header.col(|ui| {
                            let right = if ledger { i >= 2 } else { i == 3 };
                            ui.with_layout(
                                if right {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                },
                                |ui| theme::muted_ui(ui, label),
                            );
                        });
                    }
                })
                .body(|body| {
                    body.rows(39., len, |mut row| {
                        let i = row.index();
                        if ledger {
                            let line = &state.ledger[i];
                            row.col(|ui| cell_text(ui, date(&line.date), false));
                            row.col(|ui| cell_text(ui, line.document.clone(), false));
                            for v in [line.debit, line.credit] {
                                row.col(|ui| {
                                    cell_text(
                                        ui,
                                        if v == 0 { "-".into() } else { format_paise(v) },
                                        true,
                                    )
                                });
                            }
                            row.col(|ui| cell_text(ui, format_paise(line.balance), true));
                        } else {
                            let p = &state.supplier_payments[i];
                            let direct = customer && p.id < 0;
                            let reference = if direct {
                                format!("IP-{}", -p.id)
                            } else if customer {
                                format!("CR-{}", p.id)
                            } else {
                                format!("SP-{}", p.id)
                            };
                            row.set_selected(desk.item == Some(p.id));
                            row.col(|ui| cell_text(ui, date(&p.date), false));
                            row.col(|ui| cell_text(ui, reference, false));
                            row.col(|ui| cell_text(ui, p.mode.clone(), false));
                            row.col(|ui| cell_text(ui, format_paise(p.amount), true));
                            row.col(|ui| {
                                if p.reversed_date.is_some() {
                                    ui.colored_label(c::ERROR, "Reversed");
                                } else if direct {
                                    ui.colored_label(c::PRIMARY, "Invoice");
                                } else {
                                    ui.colored_label(c::SUCCESS_TEXT, "Posted");
                                }
                            });
                            if row.response().clicked() && state.supplier_reversal.is_none() {
                                desk.item = Some(p.id);
                            }
                        }
                    })
                });
        });
    if ledger {
        ui.add_space(10.);
        theme::muted_ui(
            ui,
            if customer {
                "A positive balance is owed by this customer."
            } else {
                "A positive balance is owed to this supplier."
            },
        );
    }
}

fn history_detail(ui: &mut Ui, app: &mut AsterApp, desk: &mut Desk, day: &str) -> bool {
    let state = &mut desk.data;
    let customer = state.kind == AccountType::Customers;
    let Some(p) = state
        .supplier_payments
        .iter()
        .find(|p| Some(p.id) == desk.item)
    else {
        return false;
    };
    let mut posted = false;
    ui.add_space(10.);
    ui.separator();
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(if customer {
                "Receipt details"
            } else {
                "Payment details"
            })
            .font(theme::heading(16.)),
        );
        if let Some(d) = &p.reversed_date {
            ui.colored_label(c::ERROR, format!("Reversed {}", date(d)));
        } else if customer && p.id < 0 {
            theme::muted_ui(ui, "Invoice receipt (read only)");
        } else if state.supplier_reversal.is_none() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(widgets::button_secondary(ui, "Reverse")).clicked() {
                    state.supplier_reversal = Some((p.id, String::new()));
                }
            });
        }
    });
    if p.opening > 0 {
        ui.label(format!("Opening balance   {}", format_paise(p.opening)));
    }
    for (key, v) in [
        ("Allocated to", p.allocations.as_str()),
        ("Reference", p.reference.as_str()),
        ("Notes", p.notes.as_str()),
        ("Recorded by", p.created_by.as_str()),
        (
            "Reversal reason",
            p.reversal_reason.as_deref().unwrap_or(""),
        ),
    ] {
        if !v.is_empty() {
            ui.horizontal_top(|ui| {
                ui.allocate_ui(egui::vec2(116., 18.), |ui| {
                    ui.set_min_width(116.);
                    theme::muted_ui(ui, key);
                });
                ui.add(egui::Label::new(v).wrap());
            });
        }
    }
    if let Some((id, reason)) = state.supplier_reversal.as_mut() {
        ui.add_space(10.);
        ui.colored_label(
            c::WARNING_TEXT,
            format!(
                "Reverse {} on {}? This restores the original allocations.",
                format_paise(p.amount),
                date(day)
            ),
        );
        ui.add(
            egui::TextEdit::singleline(reason)
                .desired_width(f32::INFINITY)
                .hint_text("Reason for reversal"),
        );
        let mut cancel = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !reason.trim().is_empty(),
                    widgets::button_secondary(ui, "Confirm reversal"),
                )
                .clicked()
            {
                match app
                    .db
                    .as_ref()
                    .ok_or("Database unavailable.".to_owned())
                    .and_then(|db| {
                        if customer {
                            db.reverse_customer_receipt(
                                state.year,
                                *id,
                                day,
                                &app.current_user,
                                reason,
                            )
                        } else {
                            db.reverse_supplier_payment(
                                state.year,
                                *id,
                                day,
                                &app.current_user,
                                reason,
                            )
                        }
                    }) {
                    Ok(()) => {
                        app.notification_center.success_toast(if customer {
                            "Customer receipt reversed."
                        } else {
                            "Supplier payment reversed."
                        });
                        posted = true;
                    }
                    Err(e) => app.notification_center.error_toast(e),
                }
            }
            cancel = ui.button("Cancel").clicked();
        });
        if cancel {
            state.supplier_reversal = None;
        }
    }
    posted
}

fn panel(ui: &mut Ui, app: &mut AsterApp, desk: &mut Desk, height: f32) {
    let Some(a) = desk
        .data
        .accounts
        .iter()
        .find(|a| Some(a.id) == desk.data.selected)
        .cloned()
    else {
        card(ui, |ui| {
            empty(
                ui,
                "No account selected",
                "Create a customer or supplier in Masters to get started.",
            )
        });
        return;
    };
    let day = crate::date::parse_dmy_or_iso(&app.date_text)
        .map(crate::date::format_iso)
        .unwrap_or_default();
    let customer = desk.data.kind == AccountType::Customers;
    let balance = a.balance(desk.data.kind);
    let busy = desk.busy();
    let entering = desk.data.supplier_form.is_some();
    card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(w * 0.56, 0.),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.label(caps(if customer { "CUSTOMER" } else { "SUPPLIER" }));
                    ui.label(RichText::new(&a.name).font(theme::heading(21.)));
                    let info = [a.city.as_str(), a.phone.as_str(), a.gstin.as_str()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("  /  ");
                    if !info.is_empty() {
                        theme::muted_ui(ui, &info);
                    }
                },
            );
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.label(caps(if balance < 0 {
                    "CREDIT BALANCE"
                } else if customer {
                    "TO COLLECT"
                } else {
                    "TO PAY"
                }));
                ui.label(
                    RichText::new(format_paise(balance.saturating_abs()))
                        .font(theme::heading(22.))
                        .color(c::PRIMARY),
                );
            });
        });
        ui.add_space(10.);
        ui.separator();
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            if entering {
                theme::muted_ui(
                    ui,
                    if desk
                        .data
                        .supplier_form
                        .as_ref()
                        .is_some_and(|f| f.invoice_only)
                    {
                        "Single invoice selected. Cancel to collect against several bills."
                    } else {
                        "Finish or cancel this entry to change accounts."
                    },
                );
            } else {
                ui.add_enabled_ui(!busy, |ui| {
                    widgets::segmented_value(
                        ui,
                        &mut desk.ledger,
                        &[
                            (false, if customer { "Receipts" } else { "Payments" }),
                            (true, "Ledger"),
                        ],
                        98.,
                        c::SURFACE_CONTAINER_LOW,
                        "settlement_view",
                    )
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled_ui(!busy && balance > 0, |ui| {
                            widgets::button_primary(
                                ui,
                                if customer {
                                    "Record receipt"
                                } else {
                                    "Pay supplier"
                                },
                            )
                        })
                        .inner
                        .clicked()
                    {
                        desk.data.supplier_form = Some(draft(&desk.data, &a, &day));
                    }
                });
            }
        });
    });
    ui.add_space(12.);
    let mut posted = false;
    if desk.data.supplier_form.is_some() {
        theme::page_fade_in(ui, "settlement_entry", |ui| {
            posted = entry(ui, app, &mut desk.data, &a)
        });
        if desk.data.supplier_form.is_none() {
            desk.data.loaded = false;
        }
    } else {
        if desk.item.is_none() {
            desk.item = desk.data.supplier_payments.first().map(|p| p.id);
        }
        theme::page_fade_in(
            ui,
            if desk.ledger {
                "party_ledger"
            } else {
                "settlement_history"
            },
            |ui| {
                card(ui, |ui| {
                    ui.label(
                        RichText::new(if desk.ledger {
                            "Transaction ledger"
                        } else if customer {
                            "Receipt history"
                        } else {
                            "Payment history"
                        })
                        .font(theme::heading(17.)),
                    );
                    ui.add_space(8.);
                    register(ui, desk, &a, (height - 290.).max(160.));
                    if !desk.ledger {
                        posted = history_detail(ui, app, desk, &day);
                    }
                });
            },
        );
    }
    if posted {
        desk.ledger = false;
        desk.item = None;
        invalidate_after_return(ui.ctx());
        load_accounts(app, &mut desk.data);
    }
}

pub(crate) fn show(ui: &mut Ui, app: &mut AsterApp) {
    let k = key(app);
    let mut desk = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<Desk>(k))
        .unwrap_or_default();
    let frame = ui.ctx().cumulative_frame_nr();
    let busy = desk.busy();
    let height = ui.available_height();
    theme::page_fade_in(ui, "payments_desk", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Payments & ledger").font(theme::heading(23.)));
            ui.add_space(12.);
            let mut kind = desk.data.kind;
            ui.add_enabled_ui(!busy, |ui| {
                widgets::segmented_value(
                    ui,
                    &mut kind,
                    &[
                        (AccountType::Customers, "Customers"),
                        (AccountType::Suppliers, "Suppliers"),
                    ],
                    112.,
                    c::SURFACE_CONTAINER_LOW,
                    "payment_parties",
                )
            });
            if kind != desk.data.kind {
                desk.select(app, kind, None);
            }
            let refresh = ui
                .add_enabled_ui(!busy, |ui| {
                    theme::refresh_button(ui, "payments_refresh", "Refresh")
                        .on_hover_text("Refresh (F5)")
                })
                .inner
                .clicked();
            if !busy
                && (!desk.data.loaded
                    || frame > desk.data.last_frame + 1
                    || refresh
                    || ui.input(|i| i.key_pressed(egui::Key::F5)))
            {
                desk.data.payment_screen = true;
                load_accounts(app, &mut desk.data);
                desk.item = None;
            }
        });
        desk.data.last_frame = frame;
        ui.add_space(14.);
        if !desk.data.error.is_empty() {
            draw_error(ui, app, &mut desk.data);
            return;
        }
        let w = ui.available_width();
        let left = (w * 0.28).clamp(282., 365.);
        let body_height = ui.available_height();
        if w >= 940. {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left, body_height),
                    Layout::top_down(Align::Min),
                    |ui| parties(ui, app, &mut desk, (height - 190.).max(160.)),
                );
                let right = ui.available_width();
                ui.allocate_ui_with_layout(
                    egui::vec2(right, body_height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt((
                                "payments_body",
                                desk.data.selected,
                                desk.data.kind == AccountType::Customers,
                                desk.data.supplier_form.is_some(),
                            ))
                            .auto_shrink([false, false])
                            .show(ui, |ui| panel(ui, app, &mut desk, height));
                    },
                );
            });
        } else {
            ScrollArea::vertical()
                .id_salt("payments_compact")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !desk.busy() {
                        parties(ui, app, &mut desk, 136.);
                        ui.add_space(10.);
                    }
                    panel(ui, app, &mut desk, height);
                });
        }
    });
    let topic = if desk.data.supplier_reversal.is_some() {
        "payment-history"
    } else if desk.ledger && desk.data.supplier_form.is_none() {
        "transaction-ledger"
    } else if desk.data.kind == AccountType::Customers {
        "customers-ledger"
    } else {
        "suppliers-ledger"
    };
    ui.ctx().data_mut(|d| {
        d.insert_temp(k, desk);
        d.insert_temp(Id::unique("payments_topic"), topic);
    });
}
#[cfg(test)]
pub(crate) fn guide(ctx: &egui::Context, app: &AsterApp, name: &str) {
    let mut desk = Desk::default();
    desk.select(
        app,
        if matches!(name, "suppliers-ledger" | "payment-history") {
            AccountType::Suppliers
        } else {
            AccountType::Customers
        },
        None,
    );
    desk.ledger = name == "transaction-ledger";
    if !desk.ledger && name != "payment-history" {
        let a = &desk.data.accounts[0];
        let mut form = draft(&desk.data, a, "2040-04-02");
        form.allocations[0].3 = "500.00".into();
        desk.data.supplier_form = Some(form);
    }
    ctx.data_mut(|d| d.insert_temp(key(app), desk));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invoice_shortcut_posts_once_and_reversal_restores_balances() {
        let root = std::env::temp_dir().join(format!(
            "aster-linked-receipt-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = crate::database::Database::open_at(root.clone()).unwrap();
        db.create_financial_year(2040).unwrap();
        let conn = db.year_connection(2040).unwrap();
        conn.execute_batch("INSERT INTO customers(id,name,phone,opening_balance_paise) VALUES(1,'Shop','9000000001',2500),(2,'Shop','9000000002',0);
        INSERT INTO sales_invoices(id,invoice_no,customer_id,customer_name_snap,invoice_date,taxable_paise,cgst_paise,sgst_paise,igst_paise,total_paise,received_paise,payment_mode)
        VALUES(1,'S1',1,'Shop','2040-04-01',10000,0,0,0,10000,0,'Cash'),
              (2,'S2',1,'Shop','2040-04-01',5000,0,0,0,5000,0,'Cash');").unwrap();
        let mut app = crate::screens::stock::movements::tests::fixture_app();
        app.db = Some(db);
        let ctx = egui::Context::default();
        let k = key(&app);
        open_invoice_receipt(&ctx, &mut app, 2, 1, "S1");
        assert!(ctx.data(|d| d.get_temp::<Desk>(k)).is_none());
        open_invoice_receipt(&ctx, &mut app, 1, 1, "S1");
        open_invoice_receipt(&ctx, &mut app, 1, 2, "S2");
        let mut form = ctx
            .data_mut(|d| d.remove_temp::<Desk>(k))
            .unwrap()
            .data
            .supplier_form
            .unwrap();
        assert!(form.invoice_only);
        assert_eq!(form.allocations.len(), 1);
        assert_eq!(form.allocations[0].0, 1);
        assert_eq!(form.date_iso().as_deref(), Some("2040-04-02"));
        form.allocations[0].3 = "30.00".into();
        let id = post_entry(&app, 2040, true, &form).unwrap();
        let db = app.db.as_ref().unwrap();
        let check = |paid: i64| {
            let mut data = State {
                payment_screen: true,
                selected: Some(1),
                ..Default::default()
            };
            load_accounts(&app, &mut data);
            assert_eq!(
                data.documents.iter().find(|d| d.id == 1).unwrap().due(),
                10000 - paid
            );
            assert_eq!(
                data.documents.iter().find(|d| d.id == 2).unwrap().due(),
                5000
            );
            assert_eq!(data.ledger.last().unwrap().balance, 17500 - paid);
            assert_eq!(
                data.accounts
                    .iter()
                    .find(|a| a.id == 1)
                    .unwrap()
                    .balance(AccountType::Customers),
                17500 - paid
            );
            let book = db.book(2040, "2040-04-02").unwrap();
            assert_eq!(book.cash_in, 3000);
            assert_eq!(book.cash_in - book.cash_out, paid);
            let active: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM active_sales_payments WHERE invoice_id=1",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(active, i64::from(paid > 0));
        };
        check(3000);
        db.reverse_customer_receipt(2040, id, "2040-04-02", "tester", "Correction")
            .unwrap();
        check(0);
        drop(conn);
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn party_shortcut_preserves_drafts_and_separates_matching_ids() {
        let root = std::env::temp_dir().join(format!(
            "aster-payment-desk-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = crate::database::Database::open_at(root.clone()).unwrap();
        db.create_financial_year(2040).unwrap();
        db.year_connection(2040)
            .unwrap()
            .execute_batch(
                "INSERT INTO customers(id,name,opening_balance_paise) VALUES(1,'Customer',20000);
       INSERT INTO suppliers(id,name,opening_balance_paise) VALUES(1,'Supplier',50000);",
            )
            .unwrap();
        let mut app = crate::screens::stock::movements::tests::fixture_app();
        app.db = Some(db);
        let ctx = egui::Context::default();
        theme::set_light_theme(&ctx);
        theme::motion::set_context(&ctx, true, false);
        open(&ctx, &mut app, AccountType::Customers, 1);
        let k = key(&app);
        let mut desk = ctx.data_mut(|d| d.remove_temp::<Desk>(k)).unwrap();
        assert_eq!(desk.data.ledger.last().unwrap().balance, 20000);
        let mut form = draft(&desk.data, &desk.data.accounts[0], "2040-04-02");
        form.allocations[0].3 = "20.00".into();
        desk.data.supplier_form = Some(form);
        ctx.data_mut(|d| d.insert_temp(k, desk));
        open(&ctx, &mut app, AccountType::Suppliers, 1);
        let mut desk = ctx.data_mut(|d| d.remove_temp::<Desk>(k)).unwrap();
        assert!(desk.data.kind == AccountType::Customers);
        assert_eq!(
            desk.data.supplier_form.take().unwrap().allocation_total(),
            Some(2000)
        );
        ctx.data_mut(|d| d.insert_temp(k, desk));
        open(&ctx, &mut app, AccountType::Suppliers, 1);
        let desk = ctx.data(|d| d.get_temp::<Desk>(k)).unwrap();
        assert!(desk.data.kind == AccountType::Suppliers);
        assert_eq!(desk.data.ledger.last().unwrap().balance, 50000);
        assert!(desk.data.supplier_form.is_none());
        for width in [560., 1080.] {
            for _ in 0..3 {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 660.))),
                        ..Default::default()
                    },
                    |ui| show(ui, &mut app),
                );
                out.textures_delta.clear();
            }
            assert_eq!(help_topic(&ctx), "suppliers-ledger");
        }
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
}
