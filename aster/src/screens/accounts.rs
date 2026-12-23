use crate::app::AsterApp;
use crate::theme::color as c;
use crate::utils::currency::format_paise;
use crate::widgets::{card, chip as shared_chip, pill};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Id, Layout, Margin, Pos2, Rect,
    Response, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2,
};
use rusqlite::params;
use std::f32::consts::{PI, TAU};

// ───────────────────────── Palette ─────────────────────────
const MONTHS: [&str; 12] = [
    "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb", "Mar",
];

// ───────────────────────── Types ─────────────────────────
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum AccountType {
    #[default]
    Customers,
    Suppliers,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum InvoiceFilter {
    #[default]
    All,
    Outstanding,
    Paid,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum AccountFilter {
    #[default]
    All,
    Due,
    Settled,
    Credit,
    Inactive,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum SortBy {
    #[default]
    Name,
    Balance,
    Activity,
}

#[derive(Clone, Default)]
struct Account {
    id: i64,
    name: String,
    phone: String,
    email: String,
    gstin: String,
    city: String,
    active: bool,
    opening: i64,
    credit_limit: i64,
    sales: i64,
    received: i64,
    purchases: i64,
    opening_paid: i64,
}

impl Account {
    fn balance(&self, kind: AccountType) -> i64 {
        match kind {
            AccountType::Customers => self.opening + self.sales - self.received,
            AccountType::Suppliers => self.opening + self.purchases - self.received,
        }
    }

    fn activity(&self, kind: AccountType) -> i64 {
        match kind {
            AccountType::Customers => self.sales,
            AccountType::Suppliers => self.purchases,
        }
    }

    fn over_limit(&self, kind: AccountType) -> bool {
        self.credit_limit > 0 && self.balance(kind) > self.credit_limit
    }
}

#[derive(Clone, Default)]
struct Document {
    #[allow(dead_code)] // Preserved for stable document identity in future shared row actions.
    id: i64,
    number: String,
    date: String,
    total: i64,
    received: i64,
    mode: String,
}

impl Document {
    fn due(&self) -> i64 {
        (self.total - self.received).max(0)
    }

    fn is_paid(&self) -> bool {
        self.due() == 0
    }
}

#[derive(Clone, Default)]
struct State {
    year: i32,
    kind: AccountType,
    filter: InvoiceFilter,
    account_filter: AccountFilter,
    sort: SortBy,
    search: String,
    document_search: String,
    accounts: Vec<Account>,
    documents: Vec<Document>,
    selected: Option<i64>,
    loaded: bool,
    loaded_search: String,
    error: String,
    notice: String,
    supplier_payments: Vec<crate::database::SupplierPaymentRecord>,
    supplier_form: Option<SupplierForm>,
    supplier_reversal: Option<(i64, String)>,
    ledger: Vec<crate::database::LedgerRow>,
}

#[derive(Clone, Default)]
struct SupplierForm {
    supplier_id: i64,
    date: String,
    date_picker: crate::widgets::DatePickerState,
    method: usize,
    reference: String,
    notes: String,
    allocations: Vec<(i64, String, i64, String)>,
    error: String,
}

impl SupplierForm {
    fn date_iso(&self) -> Option<String> {
        crate::date::parse_dmy_or_iso(&self.date).map(crate::date::format_iso)
    }

    fn allocation_total(&self) -> Option<i64> {
        self.allocations
            .iter()
            .try_fold(0i64, |sum, (_, _, due, amount)| {
                if amount.trim().is_empty() {
                    Some(sum)
                } else {
                    super::invoices::parse_rupees(amount)
                        .filter(|value| value <= due)
                        .and_then(|value| sum.checked_add(value))
                }
            })
    }

    fn can_post(&self, year: i32, payable: i64) -> bool {
        self.allocation_total()
            .is_some_and(|value| value > 0 && value <= payable)
            && self
                .date_iso()
                .is_some_and(|date| crate::date::in_financial_year(&date, year))
    }
}

fn draw_allocation_rows(ui: &mut Ui, form: &mut SupplierForm) -> Vec<Rect> {
    let width = ui.available_width();
    let amount_width = (width * 0.24).clamp(65.0, 110.0);
    let due_width = (width * 0.25).clamp(80.0, 135.0);
    let label_width = (width - amount_width - due_width - 68.0).max(60.0);
    let mut inputs = Vec::new();
    egui::Grid::new("supplier_allocation_grid")
        .num_columns(4)
        .spacing([8.0, 8.0])
        .min_col_width(0.0)
        .show(ui, |ui| {
            ui.label(caps("DOCUMENT"));
            ui.label(caps("DUE"));
            ui.label(caps("AMOUNT"));
            ui.label("");
            ui.end_row();
            for (id, label, due, amount) in &mut form.allocations {
                ui.add_sized([label_width, 0.0], egui::Label::new(label.as_str()).wrap());
                ui.add_sized(
                    [due_width, 0.0],
                    egui::Label::new(format_paise(*due)).wrap(),
                );
                let edit = ui
                    .push_id(*id, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(amount)
                                .desired_width(amount_width)
                                .hint_text("0.00"),
                        )
                    })
                    .inner;
                inputs.push(edit.rect);
                if ui.small_button("Full").clicked() {
                    *amount = format!("{}.{:02}", *due / 100, *due % 100);
                }
                ui.end_row();
            }
        });
    inputs
}

#[cfg(test)]
mod payment_ui_tests {
    use super::*;

    fn form() -> SupplierForm {
        SupplierForm {
            date: "2026-12-22".into(),
            allocations: vec![
                (0, "Opening balance".into(), 100_000, "500".into()),
                (
                    1,
                    "PUR-2026-000001 · 2026-11-08".into(),
                    200_000,
                    "1000".into(),
                ),
                (
                    2,
                    "PUR-2026-000002 · 2026-11-10".into(),
                    300_000,
                    "1500".into(),
                ),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn supplier_payment_form_rejects_invalid_allocations_and_dates() {
        let mut form = form();
        assert_eq!(form.allocation_total(), Some(300_000));
        assert!(form.can_post(2026, 600_000));
        assert!(!form.can_post(2026, 299_999));
        form.allocations[1].3 = "2000.01".into();
        assert_eq!(form.allocation_total(), None);
        assert!(!form.can_post(2026, 600_000));
        form.allocations[1].3 = "1000".into();
        form.date = "2027-04-01".into();
        assert!(!form.can_post(2026, 600_000));
        form.date = "2026-03-31".into();
        assert!(!form.can_post(2026, 600_000));
    }

    #[test]
    fn supplier_allocation_amount_fields_align_at_two_widths() {
        for width in [440.0, 800.0] {
            let ctx = egui::Context::default();
            crate::theme::set_light_theme(&ctx);
            let mut form = form();
            let mut rects = Vec::new();
            for _ in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 500.0))),
                        ..Default::default()
                    },
                    |ui| {
                        apply_style(ui);
                        rects = draw_allocation_rows(ui, &mut form);
                    },
                );
                output.textures_delta.clear();
            }
            assert_eq!(rects.len(), 3);
            for rect in &rects {
                assert!(
                    (rect.left() - rects[0].left()).abs() < 1.0,
                    "unaligned at width {width}: {rects:?}"
                );
                assert!(
                    rect.left() >= 0.0 && rect.right() <= width,
                    "overflow at width {width}: {rects:?}"
                );
            }
        }
    }
}

// ───────────────────────── Entry point ─────────────────────────
pub(crate) fn show(ui: &mut egui::Ui, app: &mut AsterApp) {
    crate::theme::page_fade_in(ui, "accounts", |ui| {
        let state_id = Id::unique("aster_accounts_workspace_v4");

        let mut state = ui
            .ctx()
            .data_mut(|data| data.get_temp::<State>(state_id).unwrap_or_default());

        let needs_reload =
            !state.loaded || state.year != app.selected_year || state.loaded_search != state.search;

        if needs_reload {
            load_accounts(app, &mut state);
        }

        ScrollArea::vertical()
            .id_salt("aster_accounts_full_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                apply_style(ui);

                ui.add_space(6.0);
                draw_header(ui, app, &mut state);
                ui.add_space(18.0);

                draw_type_selector(ui, &mut state);
                ui.add_space(14.0);

                if !state.error.is_empty() {
                    draw_error(ui, app, &mut state);
                } else {
                    draw_metrics(ui, &state);
                    ui.add_space(18.0);
                    draw_workspace(ui, app, &mut state);
                    ui.add_space(18.0);
                    draw_overview(ui, app, &mut state);
                }

                ui.add_space(22.0);
            });

        ui.ctx().data_mut(|data| data.insert_temp(state_id, state));
    });
}

// ───────────────────────── Page sections ─────────────────────────
fn draw_header(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    crate::widgets::page_header(
        ui,
        "Financial records",
        "Accounts",
        "Customer and supplier balances, limits and transaction activity",
        |ui| {
            if crate::theme::refresh_button(ui, "accounts_refresh", "Refresh").clicked() {
                load_accounts(app, state);
            }
        },
    );
}

fn draw_type_selector(ui: &mut Ui, state: &mut State) {
    egui::Frame::new()
        .fill(c::SURFACE_CONTAINER_LOW)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (label, kind) in [
                    ("Customers", AccountType::Customers),
                    ("Suppliers", AccountType::Suppliers),
                ] {
                    let selected = state.kind == kind;
                    let button = egui::Button::new(
                        RichText::new(label)
                            .font(crate::theme::body(14.5))
                            .strong()
                            .color(if selected {
                                c::PRIMARY
                            } else {
                                c::ON_SURFACE_VARIANT
                            }),
                    )
                    .fill(if selected {
                        c::SURFACE
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected {
                            c::OUTLINE_VARIANT
                        } else {
                            Color32::TRANSPARENT
                        },
                    ))
                    .corner_radius(CornerRadius::same(9))
                    .min_size(Vec2::new(140.0, 36.0));

                    if ui.add(button).clicked() && !selected {
                        state.kind = kind;
                        state.selected = None;
                        state.filter = InvoiceFilter::All;
                        state.account_filter = AccountFilter::All;
                        state.document_search.clear();
                        state.search.clear();
                        state.notice.clear();
                        state.loaded = false;
                    }
                }
            });
        });
}

fn draw_metrics(ui: &mut Ui, state: &State) {
    let kind = state.kind;
    let count = state.accounts.len();
    let active = state.accounts.iter().filter(|a| a.active).count();
    let activity: i64 = state.accounts.iter().map(|a| a.activity(kind)).sum();
    let balance: i64 = state.accounts.iter().map(|a| a.balance(kind).max(0)).sum();
    let over = state.accounts.iter().filter(|a| a.over_limit(kind)).count();
    let with_balance = state
        .accounts
        .iter()
        .filter(|a| a.balance(kind) > 0)
        .count();

    ui.columns(4, |cols| {
        metric(
            &mut cols[0],
            "TOTAL ACCOUNTS",
            &count.to_string(),
            &format!("{active} active · {} inactive", count - active),
            c::PRIMARY,
        );
        metric(
            &mut cols[1],
            if kind == AccountType::Customers {
                "NET SALES"
            } else {
                "NET PURCHASES"
            },
            &format_paise(activity),
            "Current financial year",
            c::INFO,
        );
        metric(
            &mut cols[2],
            if kind == AccountType::Customers {
                "RECEIVABLES"
            } else {
                "PAYABLES"
            },
            &format_paise(if kind == AccountType::Suppliers {
                state.accounts.iter().map(|a| a.balance(kind).max(0)).sum()
            } else {
                balance
            }),
            &format!("{with_balance} accounts with a balance"),
            c::WARNING,
        );
        if kind == AccountType::Customers {
            metric(
                &mut cols[3],
                "OVER CREDIT LIMIT",
                &over.to_string(),
                if over > 0 {
                    "Needs attention"
                } else {
                    "All within limit"
                },
                if over > 0 { c::ERROR } else { c::SUCCESS_TEXT },
            );
        } else {
            metric(
                &mut cols[3],
                "SUPPLIER CREDITS",
                &format_paise(
                    state
                        .accounts
                        .iter()
                        .map(|a| (-a.balance(kind)).max(0))
                        .sum(),
                ),
                "Credit balances available",
                c::SUCCESS_TEXT,
            );
        }
    });
}

fn draw_overview(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    ui.columns(2, |cols| {
        portfolio_card(&mut cols[0], state);
        top_accounts_card(&mut cols[1], app, state);
    });
}

fn portfolio_card(ui: &mut Ui, state: &State) {
    card(ui, |ui| {
        ui.set_min_height(240.0);
        let kind = state.kind;
        section_title(
            ui,
            if kind == AccountType::Customers {
                "Receivables breakdown"
            } else {
                "Payables breakdown"
            },
            "Across all listed accounts",
        );
        ui.add_space(12.0);

        let opening: i64 = state.accounts.iter().map(|a| a.opening.max(0)).sum();
        let sales: i64 = state.accounts.iter().map(|a| a.sales).sum();
        let received: i64 = state.accounts.iter().map(|a| a.received).sum();

        let (segs, top, bottom) = if kind == AccountType::Customers {
            let outstanding = (sales - received).max(0);
            let pct = if sales > 0 {
                received as f64 / sales as f64 * 100.0
            } else {
                0.0
            };
            (
                vec![
                    Seg {
                        label: "Received",
                        amount: received.max(0),
                        color: c::SUCCESS_TEXT,
                    },
                    Seg {
                        label: "Outstanding sales",
                        amount: outstanding,
                        color: c::WARNING,
                    },
                    Seg {
                        label: "Opening balances",
                        amount: opening,
                        color: c::INFO,
                    },
                ],
                format!("{pct:.0}%"),
                "of sales collected".to_owned(),
            )
        } else {
            (
                vec![
                    Seg {
                        label: "Paid",
                        amount: received.max(0),
                        color: c::INFO,
                    },
                    Seg {
                        label: "Outstanding",
                        amount: state.accounts.iter().map(|a| a.balance(kind).max(0)).sum(),
                        color: c::PRIMARY,
                    },
                ],
                compact(state.accounts.iter().map(|a| a.balance(kind).max(0)).sum()),
                "total payable".to_owned(),
            )
        };

        ui.horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(172.0), Sense::hover());
            donut(ui, rect, &resp, &segs, &top, &bottom);

            ui.add_space(10.0);
            ui.vertical(|ui| {
                for seg in &segs {
                    ui.horizontal(|ui| {
                        dot(ui, seg.color);
                        ui.label(
                            RichText::new(seg.label)
                                .font(crate::theme::body(13.5))
                                .color(c::ON_SURFACE),
                        );
                    });
                    ui.label(
                        RichText::new(format_paise(seg.amount))
                            .font(crate::theme::body(15.0))
                            .strong()
                            .color(c::ON_SURFACE),
                    );
                    ui.add_space(4.0);
                }
            });
        });
    });
}

fn top_accounts_card(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    card(ui, |ui| {
        ui.set_min_height(240.0);
        let kind = state.kind;
        section_title(
            ui,
            if kind == AccountType::Customers {
                "Highest receivables"
            } else {
                "Highest payables"
            },
            "Top five balances · click to open the account",
        );
        ui.add_space(12.0);

        let mut rows: Vec<(i64, String, i64)> = state
            .accounts
            .iter()
            .filter(|a| a.balance(kind) > 0)
            .map(|a| (a.id, a.name.clone(), a.balance(kind)))
            .collect();
        rows.sort_by(|a, b| b.2.cmp(&a.2));
        rows.truncate(5);

        if rows.is_empty() {
            ui.add_space(34.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No outstanding balances")
                        .font(crate::theme::body(14.5))
                        .strong()
                        .color(c::SUCCESS_TEXT),
                );
                ui.label(
                    RichText::new("Every account is settled.")
                        .font(crate::theme::body(12.5))
                        .color(c::ON_SURFACE_VARIANT),
                );
            });
            return;
        }

        let max = rows.iter().map(|r| r.2).max().unwrap_or(1).max(1);
        for (id, name, amount) in &rows {
            let selected = state.selected == Some(*id);
            ui.horizontal(|ui| {
                let text = RichText::new(truncate(name, 26))
                    .font(crate::theme::body(14.0))
                    .color(if selected { c::PRIMARY } else { c::ON_SURFACE });
                let text = if selected { text.strong() } else { text };
                let r = ui.add(egui::Button::new(text).frame(false));
                if r.on_hover_text(name.as_str()).clicked() && !selected {
                    state.selected = Some(*id);
                    state.filter = InvoiceFilter::All;
                    state.document_search.clear();
                    state.notice.clear();
                    load_documents(app, state);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format_paise(*amount))
                            .font(crate::theme::body(14.0))
                            .strong()
                            .color(c::WARNING),
                    );
                });
            });
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), c::PRIMARY_CONTAINER);
            let w = rect.width() * (*amount as f32 / max as f32);
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(w, rect.height())),
                CornerRadius::same(4),
                if selected { c::PRIMARY } else { c::WARNING },
            );
            ui.add_space(6.0);
        }
    });
}

fn draw_workspace(ui: &mut Ui, app: &mut AsterApp, state: &mut State) {
    let available = ui.available_width();
    let gap = 18.0;

    if available < 950.0 {
        draw_account_list(ui, app, state);
        ui.add_space(gap);
        draw_account_detail(ui, app, state);
        return;
    }

    let left_width = (available * 0.33).clamp(320.0, 430.0);
    let right_width = available - left_width - gap - 12.0;

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(left_width, 0.0),
            Layout::top_down(Align::Min),
            |ui| draw_account_list(ui, app, state),
        );
        ui.add_space(gap - 12.0);
        ui.allocate_ui_with_layout(
            Vec2::new(right_width, 0.0),
            Layout::top_down(Align::Min),
            |ui| draw_account_detail(ui, app, state),
        );
    });
}

fn draw_account_list(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    card(ui, |ui| {
        let kind = state.kind;
        section_title(
            ui,
            if kind == AccountType::Customers {
                "Customer accounts"
            } else {
                "Supplier accounts"
            },
            "Select an account to see its details and documents",
        );
        ui.add_space(12.0);

        ui.label(caps("SEARCH"));
        let search = ui.add_sized(
            [ui.available_width(), 34.0],
            egui::TextEdit::singleline(&mut state.search)
                .hint_text("Name, phone, email, GSTIN or city"),
        );
        if search.changed() {
            load_accounts(app, state);
        }

        ui.add_space(10.0);
        ui.label(caps("SORT BY"));
        egui::ComboBox::from_id_salt("accounts_sort")
            .width(ui.available_width())
            .selected_text(
                RichText::new(sort_label(state.sort, kind)).font(crate::theme::body(14.0)),
            )
            .show_ui(ui, |ui| {
                for s in [SortBy::Name, SortBy::Balance, SortBy::Activity] {
                    ui.selectable_value(&mut state.sort, s, sort_label(s, kind));
                }
            });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for (label, filter) in [
                ("All", AccountFilter::All),
                ("With balance", AccountFilter::Due),
                ("Settled", AccountFilter::Settled),
                ("Credit", AccountFilter::Credit),
                ("Inactive", AccountFilter::Inactive),
            ] {
                let n = state
                    .accounts
                    .iter()
                    .filter(|a| account_matches(a, filter, kind))
                    .count();
                if chip(ui, &format!("{label}  {n}"), state.account_filter == filter) {
                    state.account_filter = filter;
                }
            }
        });

        // Visible list
        let mut view: Vec<Account> = state
            .accounts
            .iter()
            .filter(|a| account_matches(a, state.account_filter, kind))
            .cloned()
            .collect();
        match state.sort {
            SortBy::Name => view.sort_by_key(|a| a.name.to_lowercase()),
            SortBy::Balance => view.sort_by(|a, b| b.balance(kind).cmp(&a.balance(kind))),
            SortBy::Activity => view.sort_by(|a, b| b.activity(kind).cmp(&a.activity(kind))),
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} of {} accounts",
                    view.len(),
                    state.accounts.len()
                ))
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
            );
            if !state.search.is_empty() || state.account_filter != AccountFilter::All {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Clear filters").clicked() {
                        state.search.clear();
                        state.account_filter = AccountFilter::All;
                        load_accounts(app, state);
                    }
                });
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);

        if view.is_empty() {
            empty(
                ui,
                "No accounts found",
                "Try another search or filter, or add an account in the master screen.",
            );
            return;
        }

        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let down = !typing && ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
        let up = !typing && ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
        let jumped = (down || up) && !view.is_empty();

        if jumped {
            let current = view
                .iter()
                .position(|a| Some(a.id) == state.selected)
                .unwrap_or(0);
            let next = if down {
                (current + 1).min(view.len() - 1)
            } else {
                current.saturating_sub(1)
            };
            state.selected = Some(view[next].id);
            state.filter = InvoiceFilter::All;
            state.document_search.clear();
            state.notice.clear();
            load_documents(app, state);
        }

        let list_h = (ui.ctx().content_rect().height() - 220.0).clamp(460.0, 820.0);

        ScrollArea::vertical()
            .id_salt("accounts_list_scroll")
            .min_scrolled_height(list_h)
            .max_height(list_h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for account in &view {
                    let selected = state.selected == Some(account.id);
                    let response = account_item(ui, account, selected, kind);
                    if jumped && selected {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() && !selected {
                        state.selected = Some(account.id);
                        state.filter = InvoiceFilter::All;
                        state.document_search.clear();
                        state.notice.clear();
                        load_documents(app, state);
                    }
                }
            });
    });
}

fn draw_account_detail(ui: &mut Ui, app: &mut AsterApp, state: &mut State) {
    let Some(account) = state
        .accounts
        .iter()
        .find(|account| Some(account.id) == state.selected)
        .cloned()
    else {
        card(ui, |ui| {
            ui.add_space(50.0);
            empty(
                ui,
                "Select an account",
                "Profile, balance analytics and document history will appear here.",
            );
            ui.add_space(50.0);
        });
        return;
    };

    draw_profile(ui, &account, state.kind);
    ui.add_space(14.0);
    draw_supplier_payments(ui, app, state, &account);
    ui.add_space(14.0);
    draw_ledger(ui, state);
    ui.add_space(14.0);

    let available = ui.available_width();
    let gap = 14.0;
    let donut_w = ((available - gap) * 0.42).max(260.0);
    let chart_w = (available - donut_w - gap).max(260.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(donut_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| draw_balance_chart(ui, &account, state.kind),
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            Vec2::new(chart_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| draw_monthly_chart(ui, state),
        );
    });

    ui.add_space(14.0);
    draw_documents(ui, app, state, &account);
}

fn draw_profile(ui: &mut Ui, account: &Account, kind: AccountType) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 28.0, c::PRIMARY_CONTAINER);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                initials(&account.name),
                crate::theme::body(19.0),
                c::PRIMARY,
            );

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&account.name)
                        .font(crate::theme::body(22.0))
                        .strong()
                        .color(c::ON_SURFACE),
                );
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if account.active {
                        badge(ui, "Active", c::SUCCESS_TEXT, c::SUCCESS_CONTAINER);
                    } else {
                        badge(
                            ui,
                            "Inactive",
                            c::ON_SURFACE_VARIANT,
                            c::SURFACE_CONTAINER_LOW,
                        );
                    }
                    if account.over_limit(kind) {
                        badge(ui, "Over credit limit", c::ERROR, c::ERROR_CONTAINER);
                    }
                    if !account.city.trim().is_empty() {
                        ui.label(
                            RichText::new(&account.city)
                                .font(crate::theme::body(13.0))
                                .color(c::ON_SURFACE_VARIANT),
                        );
                    }
                });
            });

            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let balance = account.balance(kind);
                ui.vertical(|ui| {
                    ui.label(caps(if kind == AccountType::Customers {
                        "RECEIVABLE BALANCE"
                    } else {
                        "PAYABLE BALANCE"
                    }));
                    ui.label(
                        RichText::new(format_paise(balance))
                            .font(crate::theme::body(24.0))
                            .strong()
                            .color(if balance > 0 {
                                c::WARNING
                            } else {
                                c::SUCCESS_TEXT
                            }),
                    );
                });
            });
        });

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(10.0);

        ui.columns(3, |cols| {
            detail(&mut cols[0], "PHONE", fallback(&account.phone));
            detail(&mut cols[1], "EMAIL", fallback(&account.email));
            detail(&mut cols[2], "GSTIN", fallback(&account.gstin));
            detail(
                &mut cols[0],
                "OPENING BALANCE",
                &format_paise(account.opening),
            );
            if kind == AccountType::Customers {
                detail(&mut cols[1], "NET SALES", &format_paise(account.sales));
                detail(&mut cols[2], "RECEIVED", &format_paise(account.received));
            } else {
                detail(
                    &mut cols[1],
                    "POSTED PURCHASES",
                    &format_paise(account.purchases),
                );
                detail(&mut cols[2], "PAYMENTS", &format_paise(account.received));
            }
        });

        // Credit limit utilisation (customers only)
        if kind == AccountType::Customers || kind == AccountType::Suppliers {
            ui.add_space(4.0);
            ui.label(caps("CREDIT LIMIT USAGE"));
            ui.add_space(2.0);

            if account.credit_limit > 0 {
                let used = account.balance(kind).max(0);
                let ratio = used as f32 / account.credit_limit as f32;
                let color = if ratio > 1.0 {
                    c::ERROR
                } else if ratio > 0.7 {
                    c::WARNING
                } else {
                    c::SUCCESS_TEXT
                };
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), c::PRIMARY_CONTAINER);
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        rect.min,
                        Vec2::new(rect.width() * ratio.clamp(0.0, 1.0), rect.height()),
                    ),
                    CornerRadius::same(6),
                    color,
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "{} used of {}  ·  {:.0}%",
                        format_paise(used),
                        format_paise(account.credit_limit),
                        ratio * 100.0
                    ))
                    .font(crate::theme::body(13.0))
                    .strong()
                    .color(color),
                );
            } else {
                ui.label(
                    RichText::new("No credit limit set for this account")
                        .font(crate::theme::body(13.0))
                        .color(c::ON_SURFACE_VARIANT),
                );
            }
        }
    });
}

fn draw_supplier_payments(ui: &mut Ui, app: &mut AsterApp, state: &mut State, account: &Account) {
    let customer = state.kind == AccountType::Customers;
    let working_date = crate::date::parse_dmy_or_iso(&app.date_text)
        .map(crate::date::format_iso)
        .unwrap_or_default();
    let mut reload = false;
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                section_title(
                    ui,
                    if customer {
                        "Customer receipts"
                    } else {
                        "Supplier payments"
                    },
                    if customer {
                        "Settle sales invoices or carried opening balances"
                    } else {
                        "Settle purchases or carried opening balances"
                    },
                );
                ui.label(format!(
                    "Opening balance remaining: {}",
                    format_paise((account.opening - account.opening_paid).max(0))
                ));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled_ui(
                        account.balance(state.kind) > 0 && state.supplier_form.is_none(),
                        |ui| {
                            crate::widgets::button_primary(
                                ui,
                                if customer {
                                    "Record receipt"
                                } else {
                                    "Record payment"
                                },
                            )
                        },
                    )
                    .inner
                    .clicked()
                {
                    let mut allocations = Vec::new();
                    let opening = (account.opening - account.opening_paid).max(0);
                    if opening > 0 {
                        allocations.push((0, "Opening balance".into(), opening, String::new()));
                    }
                    allocations.extend(state.documents.iter().filter(|d| d.due() > 0).map(|d| {
                        (
                            d.id,
                            format!("{} · {}", d.number, d.date),
                            d.due(),
                            String::new(),
                        )
                    }));
                    state.supplier_form = Some(SupplierForm {
                        supplier_id: account.id,
                        date: crate::date::iso_to_dmy(&working_date).unwrap_or_default(),
                        allocations,
                        ..Default::default()
                    });
                }
            });
        });
        if let Some(form) = state.supplier_form.as_mut() {
            ui.separator();
            const MODES: [&str; 4] = ["Cash", "UPI", "Bank transfer", "Cheque"];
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
                    let width = (ui.available_width() - 48.0).max(64.0);
                    ui.add_sized(
                        [width, crate::theme::density(ui.ctx()).field_height()],
                        egui::TextEdit::singleline(&mut form.date).hint_text("DD/MM/YYYY"),
                    );
                    let trigger =
                        crate::widgets::date_picker_trigger(ui, form.date_picker.is_open());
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
            ui.label("Allocate payment (₹)");
            ScrollArea::vertical()
                .id_salt("supplier_payment_allocations")
                .max_height(260.0)
                .show(ui, |ui| {
                    draw_allocation_rows(ui, form);
                });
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
                    let mut draft = crate::database::SupplierPaymentDraft {
                        supplier_id: form.supplier_id,
                        payment_date: form.date_iso().unwrap_or_default(),
                        payment_mode: MODES[form.method].into(),
                        reference_no: form.reference.clone(),
                        notes: form.notes.clone(),
                        ..Default::default()
                    };
                    for (id, _, _, value) in &form.allocations {
                        if let Some(amount) = super::invoices::parse_rupees(value) {
                            if *id == 0 {
                                draft.opening_paise = amount;
                            } else {
                                draft.allocations.push((*id, amount));
                            }
                        }
                    }
                    match app
                        .db
                        .as_ref()
                        .ok_or("Database unavailable.".to_owned())
                        .and_then(|db| {
                            if customer {
                                db.record_customer_receipt(
                                    state.year,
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
                                db.record_supplier_payment(state.year, &draft, &app.current_user)
                            }
                        }) {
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
        ui.add_space(8.0);
        ui.collapsing(if customer {"Receipt history"} else {"Payment history"}, |ui| {
            if state.supplier_payments.is_empty() { ui.label("No payments recorded."); }
            for payment in &state.supplier_payments {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let reference = if customer && payment.id < 0 { format!("Invoice payment #{}", -payment.id) } else { format!("#{}",payment.id) };
                    ui.label(RichText::new(format!("{} · {} · {}",reference,payment.date,format_paise(payment.amount))).strong());
                    ui.label(&payment.mode);
                    if let Some(date)=&payment.reversed_date { ui.colored_label(c::ERROR,format!("Reversed {date}")); }
                    else if customer && payment.id < 0 { ui.label("Invoice receipt"); }
                    else if ui.small_button("Reverse").clicked() {state.supplier_reversal=Some((payment.id,String::new()));}
                });
                if payment.opening>0 {ui.label(format!("Opening balance: {}",format_paise(payment.opening)));}
                if !payment.allocations.is_empty() { ui.label(&payment.allocations); }
                if !payment.created_by.is_empty() {ui.label(format!("Recorded by {}",payment.created_by));}
                if !payment.reference.is_empty(){ ui.label(format!("Reference: {}",payment.reference)); }
                if !payment.notes.is_empty(){ ui.label(&payment.notes); }
                if let Some(reason)=&payment.reversal_reason {ui.label(format!("Reason: {reason}"));}
            }
            if let Some((id,reason))=state.supplier_reversal.as_mut(){
                ui.separator();
                ui.label(format!("Reverse payment #{id} on {working_date}? This restores its outstanding allocations."));
                ui.text_edit_singleline(reason);
                let mut cancel=false;
                ui.horizontal(|ui| {
                    if ui.add_enabled(!reason.trim().is_empty(),crate::widgets::button_secondary(ui,"Confirm reversal")).clicked(){
                        match app.db.as_ref().ok_or("Database unavailable.".to_owned()).and_then(|db|if customer {db.reverse_customer_receipt(state.year,*id,&working_date,&app.current_user,reason)} else {db.reverse_supplier_payment(state.year,*id,&working_date,&app.current_user,reason)}){
                            Ok(())=>{app.notification_center.success_toast(if customer {"Customer receipt reversed."} else {"Supplier payment reversed."});reload=true;},
                            Err(error)=>app.notification_center.error_toast(error),
                        }
                    }
                    cancel=ui.small_button("Cancel").clicked();
                });
                if cancel {state.supplier_reversal=None;}
            }
        });
    });
    if reload {
        load_accounts(app, state);
    }
}

fn draw_ledger(ui: &mut Ui, state: &State) {
    card(ui, |ui| {
        ui.collapsing("Transaction ledger", |ui| {
            let Some(last) = state.ledger.last() else {
                ui.label("Ledger unavailable.");
                return;
            };
            ui.horizontal_wrapped(|ui| {
                ui.label("Closing balance:");
                ui.strong(format_paise(last.balance));
                if let Some(account) = state.accounts.iter().find(|a| Some(a.id) == state.selected)
                {
                    if account.balance(state.kind) != last.balance {
                        ui.colored_label(c::ERROR, "Ledger does not match account balance.");
                    }
                }
            });
            let width = ui.available_width().max(560.0);
            let widths = [
                90.0,
                (width - 90.0 - 3.0 * 105.0 - 44.0).max(110.0),
                105.0,
                105.0,
                105.0,
            ];
            let draw_row = |ui: &mut Ui, values: [String; 5], header: bool| {
                ui.horizontal(|ui| {
                    for (value, w) in values.into_iter().zip(widths) {
                        let text = if header {
                            caps(&value)
                        } else {
                            RichText::new(value)
                        };
                        ui.add_sized([w, 24.0], egui::Label::new(text).truncate());
                    }
                });
            };
            ScrollArea::horizontal()
                .id_salt("ledger_horizontal")
                .show(ui, |ui| {
                    ui.set_min_width(width);
                    draw_row(
                        ui,
                        ["Date", "Document", "Debit", "Credit", "Balance due"].map(str::to_owned),
                        true,
                    );
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt("ledger_rows")
                        .max_height(300.0)
                        .show_rows(ui, 24.0, state.ledger.len(), |ui, range| {
                            for row in &state.ledger[range] {
                                draw_row(
                                    ui,
                                    [
                                        row.date.clone(),
                                        row.document.clone(),
                                        if row.debit == 0 {
                                            "—".into()
                                        } else {
                                            format_paise(row.debit)
                                        },
                                        if row.credit == 0 {
                                            "—".into()
                                        } else {
                                            format_paise(row.credit)
                                        },
                                        format_paise(row.balance),
                                    ],
                                    false,
                                );
                            }
                        });
                });
        });
    });
}

fn draw_balance_chart(ui: &mut Ui, account: &Account, kind: AccountType) {
    card(ui, |ui| {
        ui.set_min_height(290.0);
        section_title(
            ui,
            "Balance distribution",
            "Breakdown for the selected account",
        );
        ui.add_space(10.0);

        let (segs, top, bottom): (Vec<Seg>, String, String) = match kind {
            AccountType::Customers => {
                let outstanding = (account.sales - account.received).max(0);
                let pct = if account.sales > 0 {
                    account.received as f64 / account.sales as f64 * 100.0
                } else {
                    0.0
                };
                (
                    vec![
                        Seg {
                            label: "Received",
                            amount: account.received.max(0),
                            color: c::SUCCESS_TEXT,
                        },
                        Seg {
                            label: "Outstanding",
                            amount: outstanding,
                            color: c::WARNING,
                        },
                        Seg {
                            label: "Opening balance",
                            amount: account.opening.max(0),
                            color: c::INFO,
                        },
                    ],
                    format!("{pct:.0}%"),
                    "collected".to_owned(),
                )
            }
            AccountType::Suppliers => (
                vec![
                    Seg {
                        label: "Paid",
                        amount: account.received.max(0),
                        color: c::INFO,
                    },
                    Seg {
                        label: "Outstanding",
                        amount: account.balance(kind).max(0),
                        color: c::PRIMARY,
                    },
                ],
                compact(account.balance(kind)),
                if account.balance(kind) < 0 {
                    "supplier credit".to_owned()
                } else {
                    "payable".to_owned()
                },
            ),
        };

        ui.vertical_centered(|ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(160.0), Sense::hover());
            donut(ui, rect, &resp, &segs, &top, &bottom);
        });
        ui.add_space(8.0);

        for seg in &segs {
            ui.horizontal(|ui| {
                dot(ui, seg.color);
                ui.label(
                    RichText::new(seg.label)
                        .font(crate::theme::body(13.0))
                        .color(c::ON_SURFACE_VARIANT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format_paise(seg.amount))
                            .font(crate::theme::body(13.5))
                            .strong()
                            .color(c::ON_SURFACE),
                    );
                });
            });
        }
    });
}

fn draw_monthly_chart(ui: &mut Ui, state: &State) {
    card(ui, |ui| {
        ui.set_min_height(290.0);
        let customers = state.kind == AccountType::Customers;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                section_title(
                    ui,
                    if customers {
                        "Monthly sales"
                    } else {
                        "Monthly purchases"
                    },
                    "By document month across the financial year",
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if customers {
                    legend_item(ui, c::SUCCESS_TEXT, "Received");
                    ui.add_space(8.0);
                }
                legend_item(
                    ui,
                    c::PRIMARY,
                    if customers { "Invoiced" } else { "Purchases" },
                );
            });
        });
        ui.add_space(10.0);

        if state.documents.is_empty() {
            ui.add_space(60.0);
            empty(
                ui,
                "No documents yet",
                "Posted documents will be charted here.",
            );
            return;
        }

        let mut totals = [0_i64; 12];
        let mut received = [0_i64; 12];
        for doc in &state.documents {
            if let Some(m) = doc.date.get(5..7).and_then(|m| m.parse::<usize>().ok()) {
                if (1..=12).contains(&m) {
                    let idx = (m + 8) % 12;
                    totals[idx] += doc.total;
                    received[idx] += doc.received;
                }
            }
        }

        let max = totals
            .iter()
            .chain(received.iter())
            .copied()
            .max()
            .unwrap_or(0);
        let top = nice_max(max);

        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 205.0), Sense::hover());
        let painter = ui.painter_at(rect.expand(2.0));
        let plot = Rect::from_min_max(
            Pos2::new(rect.left() + 56.0, rect.top() + 6.0),
            Pos2::new(rect.right() - 2.0, rect.bottom() - 26.0),
        );
        let group_w = plot.width() / 12.0;

        let hovered = resp.hover_pos().and_then(|p| {
            if plot.expand2(Vec2::new(0.0, 10.0)).contains(p) {
                Some((((p.x - plot.left()) / group_w) as usize).min(11))
            } else {
                None
            }
        });

        for i in 0..=4 {
            let y = plot.bottom() - plot.height() * i as f32 / 4.0;
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                Stroke::new(
                    1.0_f32,
                    if i == 0 {
                        c::ON_SURFACE_VARIANT
                    } else {
                        c::OUTLINE_VARIANT
                    },
                ),
            );
            painter.text(
                Pos2::new(plot.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                compact(top / 4 * i),
                crate::theme::body(12.0),
                c::ON_SURFACE_VARIANT,
            );
        }

        let bar_w = (group_w * if customers { 0.28 } else { 0.5 }).clamp(6.0, 22.0);
        for i in 0..12 {
            let cx = plot.left() + group_w * (i as f32 + 0.5);

            if hovered == Some(i) {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(cx - group_w / 2.0 + 1.0, plot.top()),
                        Pos2::new(cx + group_w / 2.0 - 1.0, plot.bottom()),
                    ),
                    CornerRadius::same(6),
                    c::PRIMARY_CONTAINER,
                );
            }

            let bars: Vec<(i64, Color32, f32)> = if customers {
                vec![
                    (totals[i], c::PRIMARY, cx - bar_w - 1.5),
                    (received[i], c::SUCCESS_TEXT, cx + 1.5),
                ]
            } else {
                vec![(totals[i], c::PRIMARY, cx - bar_w / 2.0)]
            };
            for (value, color, x0) in bars {
                if value <= 0 {
                    continue;
                }
                let h = (plot.height() * value as f32 / top as f32).max(2.0);
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(x0, plot.bottom() - h),
                        Pos2::new(x0 + bar_w, plot.bottom()),
                    ),
                    CornerRadius {
                        nw: 4,
                        ne: 4,
                        sw: 0,
                        se: 0,
                    },
                    color,
                );
            }

            painter.text(
                Pos2::new(cx, plot.bottom() + 7.0),
                Align2::CENTER_TOP,
                MONTHS[i],
                crate::theme::body(11.5),
                if hovered == Some(i) {
                    c::ON_SURFACE
                } else {
                    c::ON_SURFACE_VARIANT
                },
            );
        }

        if let Some(i) = hovered {
            let year = if i < 9 { state.year } else { state.year + 1 };
            resp.on_hover_ui_at_pointer(|ui| {
                ui.label(
                    RichText::new(format!("{} {}", MONTHS[i], year))
                        .font(crate::theme::body(14.0))
                        .strong(),
                );
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        if customers { "Invoiced" } else { "Purchases" },
                        format_paise(totals[i])
                    ))
                    .font(crate::theme::body(13.0))
                    .color(c::PRIMARY),
                );
                if customers {
                    ui.label(
                        RichText::new(format!("Received: {}", format_paise(received[i])))
                            .font(crate::theme::body(13.0))
                            .color(c::SUCCESS_TEXT),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Due: {}",
                            format_paise((totals[i] - received[i]).max(0))
                        ))
                        .font(crate::theme::body(13.0))
                        .color(c::WARNING),
                    );
                }
            });
        }
    });
}

fn draw_documents(ui: &mut Ui, app: &AsterApp, state: &mut State, account: &Account) {
    card(ui, |ui| {
        let customers = state.kind == AccountType::Customers;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                section_title(
                    ui,
                    if customers {
                        "Sales invoices"
                    } else {
                        "Purchase documents"
                    },
                    "Posted documents for the selected account",
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new("↻  Reload").min_size(Vec2::new(0.0, 32.0)))
                    .on_hover_text("Reload documents")
                    .clicked()
                {
                    load_documents(app, state);
                }
                if ui
                    .add(egui::Button::new("⎘  Copy statement").min_size(Vec2::new(0.0, 32.0)))
                    .on_hover_text("Copy a text statement to the clipboard")
                    .clicked()
                {
                    let text = statement_text(account, state.kind, &state.documents);
                    ui.ctx().copy_text(text);
                    state.notice = "Statement copied to clipboard".to_owned();
                }
            });
        });

        if !state.notice.is_empty() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("✓  {}", state.notice))
                    .font(crate::theme::body(13.0))
                    .strong()
                    .color(c::SUCCESS_TEXT),
            );
        }

        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(caps("SEARCH"));
                ui.add_sized(
                    [300.0, 34.0],
                    egui::TextEdit::singleline(&mut state.document_search)
                        .hint_text("Document number or date"),
                );
            });

            if customers {
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(caps("STATUS"));
                    ui.horizontal(|ui| {
                        let all = state.documents.len();
                        let out = state.documents.iter().filter(|d| !d.is_paid()).count();
                        let paid = all - out;
                        for (label, n, filter) in [
                            ("All", all, InvoiceFilter::All),
                            ("Outstanding", out, InvoiceFilter::Outstanding),
                            ("Paid", paid, InvoiceFilter::Paid),
                        ] {
                            if chip(ui, &format!("{label}  {n}"), state.filter == filter) {
                                state.filter = filter;
                            }
                        }
                    });
                });
            }
        });

        ui.add_space(14.0);

        let documents = filtered_documents(state);

        if documents.is_empty() {
            empty(
                ui,
                "No matching documents",
                "Try another filter, or confirm the document was posted in this financial year.",
            );
        } else {
            let inner = (ui.available_width() - 24.0).max(560.0);
            let widths: Vec<f32> = if customers {
                [0.17, 0.14, 0.14, 0.13, 0.14, 0.14, 0.14]
                    .iter()
                    .map(|f| inner * f)
                    .collect()
            } else {
                [0.28, 0.24, 0.16, 0.16, 0.16]
                    .iter()
                    .map(|f| inner * f)
                    .collect()
            };

            // Header
            egui::Frame::new()
                .fill(c::SURFACE_CONTAINER_LOW)
                .corner_radius(CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(12, 4))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let heads: Vec<(&str, Align)> = if customers {
                            vec![
                                ("DOCUMENT", Align::Min),
                                ("DATE", Align::Min),
                                ("MODE", Align::Min),
                                ("STATUS", Align::Min),
                                ("TOTAL", Align::Max),
                                ("RECEIVED", Align::Max),
                                ("DUE", Align::Max),
                            ]
                        } else {
                            vec![
                                ("DOCUMENT", Align::Min),
                                ("DATE", Align::Min),
                                ("TOTAL", Align::Max),
                                ("PAID", Align::Max),
                                ("DUE / CREDIT", Align::Max),
                            ]
                        };
                        for (i, (label, align)) in heads.into_iter().enumerate() {
                            cell(ui, widths[i], 30.0, align, |ui| {
                                ui.label(caps(label));
                            });
                        }
                    });
                });

            // Rows
            egui::Frame::new()
                .stroke(Stroke::new(1.0_f32, c::OUTLINE_VARIANT))
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 8,
                    se: 8,
                })
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let rows_h = (ui.ctx().content_rect().height() - 260.0).clamp(420.0, 720.0);

                    ScrollArea::vertical()
                        .id_salt("account_documents_rows")
                        .min_scrolled_height(rows_h)
                        .max_height(rows_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (idx, doc) in documents.iter().enumerate() {
                                let area = Rect::from_min_size(
                                    ui.cursor().min,
                                    Vec2::new(ui.available_width(), 48.0),
                                );
                                let fill = if ui.rect_contains_pointer(area) {
                                    c::PRIMARY_CONTAINER
                                } else if idx % 2 == 0 {
                                    c::SURFACE
                                } else {
                                    c::SURFACE_LOW
                                };

                                egui::Frame::new()
                                    .fill(fill)
                                    .inner_margin(Margin::symmetric(12, 4))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            document_row(ui, doc, customers, &widths);
                                        });
                                    });
                            }
                        });
                });

            // Totals
            let total: i64 = documents.iter().map(|d| d.total).sum();
            let received: i64 = documents.iter().map(|d| d.received).sum();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Showing {} of {} documents",
                        documents.len(),
                        state.documents.len()
                    ))
                    .font(crate::theme::body(12.5))
                    .color(c::ON_SURFACE_VARIANT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    {
                        let net = total - received;
                        let due = net.max(0);
                        ui.label(
                            RichText::new(if !customers && net < 0 {
                                format!("Credit {}", format_paise(-net))
                            } else {
                                format!("Due {}", format_paise(due))
                            })
                            .font(crate::theme::mono(13.0))
                            .strong()
                            .color(if due > 0 {
                                c::WARNING
                            } else {
                                c::SUCCESS_TEXT
                            }),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} {}  ·",
                                if customers { "Received" } else { "Paid" },
                                format_paise(received)
                            ))
                            .font(crate::theme::mono(13.0))
                            .color(c::SUCCESS_TEXT),
                        );
                    }
                    ui.label(
                        RichText::new(format!("Total {}  ·", format_paise(total)))
                            .font(crate::theme::mono(13.0))
                            .strong()
                            .color(c::ON_SURFACE),
                    );
                });
            });
        }

        ui.add_space(8.0);
        ui.label(
            RichText::new("Only posted documents are included. Reversed documents are excluded.")
                .font(crate::theme::body(12.0))
                .color(c::ON_SURFACE_VARIANT),
        );
    });
}

fn document_row(ui: &mut Ui, doc: &Document, customers: bool, w: &[f32]) {
    let row_height = crate::theme::density(ui.ctx()).table_row_height();
    cell(ui, w[0], row_height, Align::Min, |ui| {
        ui.label(
            RichText::new(&doc.number)
                .font(crate::theme::mono(14.0))
                .strong()
                .color(c::ON_SURFACE),
        );
    });
    cell(ui, w[1], row_height, Align::Min, |ui| {
        ui.label(
            RichText::new(&doc.date)
                .font(crate::theme::body(13.5))
                .color(c::ON_SURFACE_VARIANT),
        );
    });

    if customers {
        cell(ui, w[2], row_height, Align::Min, |ui| {
            ui.label(
                RichText::new(&doc.mode)
                    .font(crate::theme::body(13.5))
                    .color(c::ON_SURFACE_VARIANT),
            );
        });
        cell(ui, w[3], row_height, Align::Min, |ui| {
            if doc.received > doc.total {
                badge(ui, "Credit", c::INFO, c::SURFACE_CONTAINER_LOW);
            } else if doc.is_paid() {
                badge(ui, "Paid", c::SUCCESS_TEXT, c::SUCCESS_CONTAINER);
            } else if doc.received > 0 {
                badge(ui, "Partial", c::WARNING, c::WARNING_CONTAINER);
            } else {
                badge(ui, "Unpaid", c::ERROR, c::ERROR_CONTAINER);
            }
        });
        cell(ui, w[4], row_height, Align::Max, |ui| {
            ui.label(
                RichText::new(format_paise(doc.total))
                    .font(crate::theme::mono(14.0))
                    .color(c::ON_SURFACE),
            );
        });
        cell(ui, w[5], row_height, Align::Max, |ui| {
            ui.label(
                RichText::new(format_paise(doc.received))
                    .font(crate::theme::mono(14.0))
                    .color(c::SUCCESS_TEXT),
            );
        });
        cell(ui, w[6], row_height, Align::Max, |ui| {
            let due = doc.due();
            ui.label(
                RichText::new(format_paise(due))
                    .font(crate::theme::mono(14.0))
                    .strong()
                    .color(if due > 0 {
                        c::WARNING
                    } else {
                        c::ON_SURFACE_VARIANT
                    }),
            );
        });
    } else {
        cell(ui, w[2], row_height, Align::Max, |ui| {
            ui.label(
                RichText::new(format_paise(doc.total))
                    .font(crate::theme::body(14.0))
                    .strong()
                    .color(c::ON_SURFACE),
            );
        });
        cell(ui, w[3], row_height, Align::Max, |ui| {
            ui.label(format_paise(doc.received));
        });
        cell(ui, w[4], row_height, Align::Max, |ui| {
            let net = doc.total - doc.received;
            ui.label(format_paise(net)).on_hover_text(if net < 0 {
                "Supplier credit"
            } else {
                "Amount due"
            });
        });
    }
}

fn filtered_documents(state: &State) -> Vec<Document> {
    let query = state.document_search.trim().to_lowercase();

    state
        .documents
        .iter()
        .filter(|document| {
            let matches_query = query.is_empty()
                || document.number.to_lowercase().contains(&query)
                || document.date.to_lowercase().contains(&query);

            let matches_filter = match state.filter {
                InvoiceFilter::All => true,
                InvoiceFilter::Outstanding => !document.is_paid(),
                InvoiceFilter::Paid => document.is_paid(),
            };

            matches_query && matches_filter
        })
        .cloned()
        .collect()
}

fn account_matches(account: &Account, filter: AccountFilter, kind: AccountType) -> bool {
    match filter {
        AccountFilter::All => true,
        AccountFilter::Due => account.balance(kind) > 0,
        AccountFilter::Settled => account.balance(kind) == 0,
        AccountFilter::Credit => account.balance(kind) < 0,
        AccountFilter::Inactive => !account.active,
    }
}

fn sort_label(sort: SortBy, kind: AccountType) -> &'static str {
    match (sort, kind) {
        (SortBy::Name, _) => "Name  (A–Z)",
        (SortBy::Balance, _) => "Balance  (high to low)",
        (SortBy::Activity, AccountType::Customers) => "Sales  (high to low)",
        (SortBy::Activity, AccountType::Suppliers) => "Purchases  (high to low)",
    }
}

fn statement_text(account: &Account, kind: AccountType, documents: &[Document]) -> String {
    let mut out = String::new();
    out.push_str(&format!("Account statement: {}\n", account.name));
    if !account.gstin.trim().is_empty() {
        out.push_str(&format!("GSTIN: {}\n", account.gstin));
    }
    out.push_str(&format!(
        "Opening balance: {}\n",
        format_paise(account.opening)
    ));
    out.push_str(&format!(
        "Closing balance: {}\n\n",
        format_paise(account.balance(kind))
    ));
    for doc in documents {
        if kind == AccountType::Customers {
            out.push_str(&format!(
                "{}  {}  total {}  received {}  due {}\n",
                doc.date,
                doc.number,
                format_paise(doc.total),
                format_paise(doc.received),
                format_paise(doc.due())
            ));
        } else {
            out.push_str(&format!(
                "{}  {}  total {}  paid {}  due {}\n",
                doc.date,
                doc.number,
                format_paise(doc.total),
                format_paise(doc.received),
                format_paise(doc.due())
            ));
        }
    }
    out
}

// ───────────────────────── Data loading ─────────────────────────
fn load_accounts(app: &AsterApp, state: &mut State) {
    state.year = app.selected_year;
    state.loaded_search = state.search.clone();
    state.loaded = true;
    state.error.clear();

    let Some(db) = app.db.as_ref() else {
        state.accounts.clear();
        state.documents.clear();
        state.error = "Database connection is unavailable.".into();
        return;
    };

    let conn = match db.year_connection(state.year) {
        Ok(connection) => connection,
        Err(error) => {
            state.error = error;
            return;
        }
    };

    let pattern = format!("%{}%", state.search.trim());

    let result: Result<Vec<Account>, String> = match state.kind {
        AccountType::Customers => conn
            .prepare(
                "SELECT
                    c.id,
                    c.name,
                    c.phone,
                    c.email,
                    c.gstin,
                    c.city,
                    c.active,
                    c.opening_balance_paise,
                    c.credit_limit_paise,
                    COALESCE(SUM(
                        CASE WHEN s.status = 'posted'
                        THEN s.total_paise ELSE 0 END
                    ), 0),
                    COALESCE(SUM(
                        CASE WHEN s.status = 'posted'
                        THEN s.received_paise ELSE 0 END
                    ), 0) + COALESCE(t.opening_paid_paise,0),
                    0,
                    COALESCE(t.opening_paid_paise,0)
                FROM customers c
                LEFT JOIN customer_opening_receipt_totals t ON t.customer_id=c.id
                LEFT JOIN net_sales_invoices s ON s.customer_id = c.id
                WHERE
                    c.name LIKE ?1 COLLATE NOCASE
                    OR c.phone LIKE ?1 COLLATE NOCASE
                    OR c.email LIKE ?1 COLLATE NOCASE
                    OR c.gstin LIKE ?1 COLLATE NOCASE
                    OR c.city LIKE ?1 COLLATE NOCASE
                GROUP BY c.id
                ORDER BY c.name COLLATE NOCASE
                LIMIT 1000",
            )
            .map_err(|error| error.to_string())
            .and_then(|mut statement| {
                statement
                    .query_map(params![pattern], |row| {
                        Ok(Account {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            phone: row.get(2)?,
                            email: row.get(3)?,
                            gstin: row.get(4)?,
                            city: row.get(5)?,
                            active: row.get::<_, i64>(6)? != 0,
                            opening: row.get(7)?,
                            credit_limit: row.get(8)?,
                            sales: row.get(9)?,
                            received: row.get(10)?,
                            purchases: row.get(11)?,
                            opening_paid: row.get(12)?,
                        })
                    })
                    .map_err(|error| error.to_string())?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| error.to_string())
            }),

        AccountType::Suppliers => conn
            .prepare(
                "SELECT
                    s.id,
                    s.name,
                    s.phone,
                    s.email,
                    s.gstin,
                    s.city,
                    s.active,
                    s.opening_balance_paise,
                    s.credit_limit_paise,
                    0,
                    COALESCE(t.paid_paise,0),
                    COALESCE((SELECT SUM(p.total_paise) FROM purchase_documents p WHERE p.supplier_id=s.id AND p.status='posted'),0)-COALESCE((SELECT total FROM supplier_return_totals WHERE supplier_id=s.id),0),
                    COALESCE(t.opening_paid_paise,0)
                FROM suppliers s
                LEFT JOIN supplier_payment_totals t ON t.supplier_id=s.id
                WHERE
                    s.name LIKE ?1 COLLATE NOCASE
                    OR s.phone LIKE ?1 COLLATE NOCASE
                    OR s.email LIKE ?1 COLLATE NOCASE
                    OR s.gstin LIKE ?1 COLLATE NOCASE
                    OR s.city LIKE ?1 COLLATE NOCASE
                ORDER BY s.name COLLATE NOCASE
                LIMIT 1000",
            )
            .map_err(|error| error.to_string())
            .and_then(|mut statement| {
                statement
                    .query_map(params![pattern], |row| {
                        Ok(Account {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            phone: row.get(2)?,
                            email: row.get(3)?,
                            gstin: row.get(4)?,
                            city: row.get(5)?,
                            active: row.get::<_, i64>(6)? != 0,
                            opening: row.get(7)?,
                            credit_limit: row.get(8)?,
                            sales: row.get(9)?,
                            received: row.get(10)?,
                            purchases: row.get(11)?,
                            opening_paid: row.get(12)?,
                        })
                    })
                    .map_err(|error| error.to_string())?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| error.to_string())
            }),
    };

    match result {
        Ok(accounts) => {
            state.accounts = accounts;

            if !state
                .accounts
                .iter()
                .any(|account| Some(account.id) == state.selected)
            {
                state.selected = state.accounts.first().map(|account| account.id);
            }

            load_documents(app, state);
        }
        Err(error) => {
            state.accounts.clear();
            state.documents.clear();
            state.error = format!("Account query failed: {error}");
        }
    }
}

fn load_documents(app: &AsterApp, state: &mut State) {
    state.documents.clear();
    state.ledger.clear();

    let (Some(db), Some(account_id)) = (app.db.as_ref(), state.selected) else {
        return;
    };

    let conn = match db.year_connection(state.year) {
        Ok(connection) => connection,
        Err(error) => {
            state.error = error;
            return;
        }
    };

    match crate::database::read_party_ledger(
        &conn,
        state.year,
        account_id,
        state.kind == AccountType::Customers,
    ) {
        Ok(ledger) => state.ledger = ledger,
        Err(error) => state.error = format!("Ledger query failed: {error}"),
    }
    let result: Result<Vec<Document>, rusqlite::Error> = match state.kind {
        AccountType::Customers => conn
            .prepare(
                "SELECT
                    id,
                    invoice_no,
                    invoice_date,
                    total_paise,
                    received_paise,
                    payment_mode
                FROM net_sales_invoices
                WHERE customer_id = ?1 AND status = 'posted'
                ORDER BY invoice_date DESC, id DESC
                LIMIT 1000",
            )
            .and_then(|mut statement| {
                statement
                    .query_map(params![account_id], |row| {
                        Ok(Document {
                            id: row.get(0)?,
                            number: row.get(1)?,
                            date: row.get(2)?,
                            total: row.get(3)?,
                            received: row.get(4)?,
                            mode: row.get(5)?,
                        })
                    })?
                    .collect()
            }),

        AccountType::Suppliers => conn
            .prepare(
                "SELECT
                    p.id,
                    p.purchase_no,
                    p.invoice_date,
                    p.total_paise-COALESCE((SELECT total FROM purchase_return_totals WHERE purchase_id=p.id),0),
                    COALESCE(t.paid_paise,0),
                    'Purchase'
                FROM purchase_documents p LEFT JOIN purchase_payment_totals t ON t.purchase_id=p.id
                WHERE p.supplier_id = ?1 AND p.status = 'posted'
                ORDER BY p.invoice_date DESC, p.id DESC
                LIMIT 1000",
            )
            .and_then(|mut statement| {
                statement
                    .query_map(params![account_id], |row| {
                        Ok(Document {
                            id: row.get(0)?,
                            number: row.get(1)?,
                            date: row.get(2)?,
                            total: row.get(3)?,
                            received: row.get(4)?,
                            mode: row.get(5)?,
                        })
                    })?
                    .collect()
            }),
    };

    match result {
        Ok(documents) => state.documents = documents,
        Err(error) => {
            state.error = format!("Document query failed: {error}");
        }
    }
    state.supplier_payments.clear();
    state.supplier_form = None;
    state.supplier_reversal = None;
    let history = if state.kind == AccountType::Suppliers {
        db.supplier_payments(state.year, account_id)
    } else {
        db.customer_receipts(state.year, account_id)
    };
    match history {
        Ok(payments) => state.supplier_payments = payments,
        Err(error) => state.error = error,
    }
}

// ───────────────────────── Charts ─────────────────────────
struct Seg {
    label: &'static str,
    amount: i64,
    color: Color32,
}

fn arc_points(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = (((a1 - a0).abs() * radius) / 3.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

fn donut(
    ui: &mut Ui,
    rect: Rect,
    resp: &Response,
    segs: &[Seg],
    center_top: &str,
    center_bottom: &str,
) {
    let painter = ui.painter_at(rect.expand(6.0));
    let center = rect.center();
    let thickness = 22.0_f32;
    let radius = rect.width() / 2.0 - thickness / 2.0 - 4.0;
    let total: f32 = segs.iter().map(|s| s.amount as f32).sum();

    if total <= 0.0 {
        painter.circle_stroke(center, radius, Stroke::new(thickness, c::PRIMARY_CONTAINER));
    } else {
        let nonzero = segs.iter().filter(|s| s.amount > 0).count();
        let gap = if nonzero > 1 { 0.06 } else { 0.0 };

        let hovered = resp.hover_pos().and_then(|p| {
            let d = p - center;
            if (d.length() - radius).abs() > thickness / 2.0 + 3.0 {
                return None;
            }
            let mut ang = d.y.atan2(d.x) + PI / 2.0;
            if ang < 0.0 {
                ang += TAU;
            }
            let mut acc = 0.0;
            for (i, s) in segs.iter().enumerate() {
                let sweep = s.amount as f32 / total * TAU;
                if s.amount > 0 && ang >= acc && ang < acc + sweep {
                    return Some(i);
                }
                acc += sweep;
            }
            None
        });

        let mut start = -PI / 2.0;
        for (i, seg) in segs.iter().enumerate() {
            if seg.amount <= 0 {
                continue;
            }
            let sweep = seg.amount as f32 / total * TAU;
            let width = if hovered == Some(i) {
                thickness + 5.0
            } else {
                thickness
            };
            if nonzero == 1 {
                painter.circle_stroke(center, radius, Stroke::new(width, seg.color));
            } else {
                let points =
                    arc_points(center, radius, start + gap / 2.0, start + sweep - gap / 2.0);
                painter.add(Shape::line(points, Stroke::new(width, seg.color)));
            }
            start += sweep;
        }

        if let Some(i) = hovered {
            let seg = &segs[i];
            resp.clone().on_hover_text(format!(
                "{}: {} ({:.0}%)",
                seg.label,
                format_paise(seg.amount),
                seg.amount as f32 / total * 100.0
            ));
        }
    }

    painter.text(
        center - Vec2::new(0.0, 9.0),
        Align2::CENTER_CENTER,
        center_top,
        crate::theme::body(26.0),
        c::ON_SURFACE,
    );
    painter.text(
        center + Vec2::new(0.0, 14.0),
        Align2::CENTER_CENTER,
        center_bottom,
        crate::theme::body(12.0),
        c::ON_SURFACE_VARIANT,
    );
}

fn nice_max(max: i64) -> i64 {
    if max <= 0 {
        return 10_000;
    }
    let mag = 10f64.powf((max as f64).log10().floor());
    for m in [1.0, 2.0, 4.0, 5.0, 8.0, 10.0] {
        let v = m * mag;
        if v >= max as f64 {
            return v as i64;
        }
    }
    (10.0 * mag) as i64
}

// ───────────────────────── UI helpers ─────────────────────────
fn apply_style(ui: &mut Ui) {
    let density = crate::theme::density(ui.ctx());
    let style = ui.style_mut();
    style.spacing.item_spacing = Vec2::new(density.gap(), density.small_gap());
    style.spacing.button_padding = Vec2::new(12.0, density.small_gap() * 0.75);
}

fn caps(text: &str) -> RichText {
    RichText::new(text)
        .font(crate::theme::body(11.0))
        .family(crate::theme::label_family())
        .color(c::ON_SURFACE_VARIANT)
}

fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        RichText::new(title)
            .font(crate::theme::body(16.0))
            .family(crate::theme::heading_family())
            .color(c::ON_SURFACE),
    );
    if !subtitle.is_empty() {
        ui.label(
            RichText::new(subtitle)
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
        );
    }
}

fn metric(ui: &mut Ui, label: &str, value: &str, hint: &str, accent: Color32) {
    card(ui, |ui| {
        ui.set_min_height(86.0);
        ui.horizontal(|ui| {
            dot(ui, accent);
            ui.label(caps(label));
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(value)
                .font(crate::theme::body(26.0))
                .family(crate::theme::display_family())
                .color(c::ON_SURFACE),
        );
        ui.label(
            RichText::new(hint)
                .font(crate::theme::body(12.5))
                .color(c::ON_SURFACE_VARIANT),
        );
    });
}

fn detail(ui: &mut Ui, label: &str, value: &str) {
    ui.label(caps(label));
    ui.add(
        egui::Label::new(
            RichText::new(value)
                .font(crate::theme::body(14.5))
                .color(c::ON_SURFACE),
        )
        .truncate(),
    );
    ui.add_space(8.0);
}

fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

fn legend_item(ui: &mut Ui, color: Color32, label: &str) {
    ui.label(
        RichText::new(label)
            .font(crate::theme::body(12.5))
            .color(c::ON_SURFACE_VARIANT),
    );
    dot(ui, color);
}

fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    pill(ui, text, fg, bg);
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    shared_chip(ui, label, selected).clicked()
}

fn cell(ui: &mut Ui, width: f32, height: f32, align: Align, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        Layout::top_down(align).with_main_align(Align::Center),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
}

fn account_item(ui: &mut Ui, account: &Account, selected: bool, kind: AccountType) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(
            ui.available_width(),
            crate::theme::density(ui.ctx()).row_height() + 6.0,
        ),
        Sense::click(),
    );
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let fill = if selected {
        c::PRIMARY_CONTAINER
    } else if resp.hovered() {
        c::SURFACE_LOW
    } else {
        c::SURFACE
    };
    let border = if selected {
        c::PRIMARY
    } else {
        c::OUTLINE_VARIANT
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), border);
    painter.rect_filled(rect.shrink(1.0), CornerRadius::same(9), fill);

    // Avatar
    let avatar = Pos2::new(rect.left() + 32.0, rect.center().y);
    painter.circle_filled(
        avatar,
        19.0,
        if selected {
            c::PRIMARY
        } else {
            c::PRIMARY_CONTAINER
        },
    );
    painter.text(
        avatar,
        Align2::CENTER_CENTER,
        initials(&account.name),
        crate::theme::body(13.0),
        if selected { c::ON_PRIMARY } else { c::PRIMARY },
    );

    // Text
    let balance = account.balance(kind);
    let max_chars = ((rect.width() - 190.0) / 8.0).max(8.0) as usize;
    let text_x = rect.left() + 60.0;

    painter.text(
        Pos2::new(text_x, rect.top() + 21.0),
        Align2::LEFT_CENTER,
        truncate(&account.name, max_chars),
        crate::theme::body(14.5),
        c::ON_SURFACE,
    );

    let sub = {
        let mut parts: Vec<&str> = Vec::new();
        if !account.phone.trim().is_empty() {
            parts.push(account.phone.as_str());
        }
        if !account.city.trim().is_empty() {
            parts.push(account.city.as_str());
        }
        if !account.active {
            parts.push("Inactive");
        }
        if parts.is_empty() {
            "—".to_owned()
        } else {
            parts.join("  ·  ")
        }
    };
    painter.text(
        Pos2::new(text_x, rect.top() + 44.0),
        Align2::LEFT_CENTER,
        truncate(&sub, max_chars + 4),
        crate::theme::body(12.5),
        c::ON_SURFACE_VARIANT,
    );

    painter.text(
        Pos2::new(rect.right() - 14.0, rect.top() + 21.0),
        Align2::RIGHT_CENTER,
        format_paise(balance),
        crate::theme::mono(13.5),
        if balance > 0 {
            c::WARNING
        } else {
            c::SUCCESS_TEXT
        },
    );

    let (status, color) = if account.over_limit(kind) {
        ("Over limit", c::ERROR)
    } else if balance > 0 {
        (
            if kind == AccountType::Customers {
                "Receivable"
            } else {
                "Payable"
            },
            c::WARNING,
        )
    } else {
        (
            if balance < 0 {
                "Credit balance"
            } else {
                "Settled"
            },
            c::SUCCESS_TEXT,
        )
    };
    painter.text(
        Pos2::new(rect.right() - 14.0, rect.top() + 44.0),
        Align2::RIGHT_CENTER,
        status,
        crate::theme::body(12.0),
        color,
    );

    resp
}

fn draw_error(ui: &mut Ui, app: &AsterApp, state: &mut State) {
    card(ui, |ui| {
        ui.label(
            RichText::new("Accounts could not be loaded")
                .font(crate::theme::body(17.0))
                .strong()
                .color(c::ERROR),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(&state.error)
                .font(crate::theme::body(13.0))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.add_space(10.0);
        if ui
            .add(egui::Button::new("Retry").min_size(Vec2::new(90.0, 34.0)))
            .clicked()
        {
            load_accounts(app, state);
        }
    });
}

fn empty(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(14.0);
        ui.label(
            RichText::new(title)
                .font(crate::theme::body(15.0))
                .strong()
                .color(c::ON_SURFACE),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(subtitle)
                .font(crate::theme::body(13.0))
                .color(c::ON_SURFACE_VARIANT),
        );
        ui.add_space(14.0);
    });
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        text.to_owned()
    }
}

// ───────────────────────── Formatting ─────────────────────────
fn trim_num(value: f64) -> String {
    let s = format!("{value:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn compact(paise: i64) -> String {
    let rupees = paise as f64 / 100.0;
    if rupees >= 1e7 {
        format!("₹{}Cr", trim_num(rupees / 1e7))
    } else if rupees >= 1e5 {
        format!("₹{}L", trim_num(rupees / 1e5))
    } else if rupees >= 1e3 {
        format!("₹{}K", trim_num(rupees / 1e3))
    } else {
        format!("₹{}", trim_num(rupees))
    }
}

fn fallback(value: &str) -> &str {
    if value.trim().is_empty() {
        "—"
    } else {
        value
    }
}

fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

pub(crate) fn invalidate_after_return(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        let id = egui::Id::unique("aster_accounts_workspace_v4");
        if let Some(mut s) = d.get_temp::<State>(id) {
            s.loaded = false;
            d.insert_temp(id, s);
        }
    });
}
#[cfg(test)]
pub(super) fn guide_supplier(ctx: &egui::Context) {
    let mut state = State::default();
    state.kind = AccountType::Suppliers;
    ctx.data_mut(|d| d.insert_temp(Id::unique("aster_accounts_workspace_v4"), state));
}
pub(super) fn help_topic(ctx: &egui::Context) -> &'static str {
    if ctx
        .data(|d| d.get_temp::<State>(Id::unique("aster_accounts_workspace_v4")))
        .is_some_and(|s| s.kind == AccountType::Suppliers)
    {
        "suppliers-ledger"
    } else {
        "customers-ledger"
    }
}
