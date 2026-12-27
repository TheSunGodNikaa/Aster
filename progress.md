# ASTER --- Development Progress

## 27 December 2026 - Scrolling and resizing

- Restored egui's default wheel distance. Stock and Accounts render only visible rows. Stock summaries, account and product order, and report filters and totals are reused until inputs change. Large forms retain their data without copying entire lists on each frame.
- 54 regular tests passed. The opt-in shop_volume test now sends wheel events while resizing the viewport. On this PC the release build measured 0.67 to 0.99 ms for Stock and 1.14 to 1.82 ms for Accounts over five warm frames after opening. Headless CPU layout and tessellation only. Windows presentation, display scaling and trackpad feel still need interactive validation.

## 27 December 2026 - Administrator access and shop volume

- Sign in > Create account adds a full administrator to the same shop. Approval requires an existing administrator, expires after five minutes and permits one successful creation. First-run setup still rejects a second account. Staff roles remain deferred.
- For separate practice records, run `cargo run --locked -- --test-shop` from the Rust project. Confirm the [TEST SHOP] title. The practice shop uses Aster-Test for its own databases, settings, documents and logs, with separate remembered users and credentials. No records are copied. Start normally to return to the live shop.
- Removed the invoice register's 5,000-row cap. Cache summaries and filtered results and draw visible rows. Run `cargo test --offline --locked shop_volume -- --ignored --nocapture` for the temporary 10,000-product, 2,000-customer, 500-supplier, 20,000-purchase, 50,000-invoice and 100,000-movement fixture. It checks full-year totals, lookup of the oldest invoice and customer/status filters. This is a synthetic read benchmark. Real shop reconciliation and interactive testing on the target machine remain open.

## Release readiness review - 26 December 2026

This review supersedes earlier next-step lists. Keep new accounting features, aging, staff accounts and roles deferred. Preserve the existing single-shop workflow. The original workflow and resource/implementation.md are design references. Items listed there are not automatically release requirements.

### Verified in code and automated tests

- Billing and stock tests cover year boundaries, GST splits, invoice rounding, batch quantities, adjustments, returns, receipt and payment allocation, reversal, carry-forward and audit history. The single-invoice receipt test checks balances and cash entries together. These are sample cases. Full report reconciliation against real shop totals is still open.
- Backup publication now uses a flushed temporary archive beside the destination. Missing source files fail without creating empty databases. Snapshots must match the manifest and financial year. Restore checks year schema compatibility, stages complete replacements and rolls back earlier replacements on handled errors, including removal of newly added files. It refuses a target with a remaining SQLite journal or WAL.
- New tests cover a failed overwrite, a missing year, a truncated archive, a late replacement failure, a two-year restore and recovering the previous data from its safety archive. All 40 regular tests passed. The opt-in screenshot generator was skipped.

### Windows updater - 27 December 2026

The private Aster repository holds the project. The client checks TheSunGodNikaa/Aster-Releases anonymously once per workspace session and on request. It compares stable versions, shows notes, offers cancellable downloads and checks the installer size and GitHub SHA-256 digest. Windows Installer starts only on confirmation after ASTER exits, with another hash check and an exclusive data-folder lock. Release publishing remains paused. The GitHub API timed out in the development environment. Verify a live release and installer handoff in a disposable Windows account before production use.

### Restore reliability - 27 December 2026

ASTER holds an operating system lock for each open data folder. Restore stages replacement files and copies of the originals locally before replacing live files. An active recovery folder triggers rollback before startup opens SQLite. A missing or invalid recovery copy blocks startup. Successful restore ends the session and shows the safety archive path. Reopen ASTER and authenticate with the restored credentials. Exports in progress block restore.

47 regular tests passed, including a competing process, a process exiting after replacing the account database, interrupted rollback, missing recovery data, journal protection and restoration of older account schemas. Two optional tests were skipped. Process exit does not simulate sudden hardware power loss or disk write reordering. Older builds and external SQLite tools do not observe the application lock.

### Financial reconciliation - 27 December 2026

A temporary year-end scenario now checks all six report loaders, dashboard totals, both party ledgers, stock movements, Day Book, cash balances and the following year's openings. It covers sales and purchase returns, cash and UPI, reversed receipts and payments, and a batch with only free units remaining. The stock report includes free units at zero cost. Customer collections now follow Day Book dates, with gross receipts by mode and reversals deducted from net collections. All 44 regular tests passed. The Excel and screenshot tests are opt-in.

### Invoice recovery - 27 December 2026

After a failed export, Sales Invoice offers Retry document export and Export later. Invoices > View invoice can recreate a missing PDF from a saved sale. Sample sales with local and interstate GST passed the missing-template retry test with matching workbook totals, stock and invoice counters. Windows denied Excel COM activation (0x80070005) in the sandbox. Run `cargo test --locked excel_invoice_preview -- --ignored` from aster on a desktop with Excel to check both PDF previews. Physical printing remains unverified.

### About ASTER - 27 December 2026

The three-dot menu opens About with build and database details, searchable offline licences and update status. Help includes a screenshot and instructions. Review 20 entries with licence identifiers only before distribution. See the updater entry above for subsequent work.

### Remaining release checks, in order

1. Verify invoice creation, PDF preview and physical printing against saved totals for local and interstate sales. Keep Microsoft Excel for PDF conversion. Test the missing Excel error and confirm a failed export cannot lead to duplicate billing. The amount_words module is empty.
2. Compare sample results with independently reconciled shop totals. Repeat the synthetic volume check on the target PC in release mode. Reports currently offer CSV.
3. Verify power interruption in a disposable Windows VM and walk through the restore completion screen, draft removal and restored sign-in on desktop. Backups include SQLite data only. Preserve exported documents and preferences separately.
4. Walk through high-DPI, keyboard and printing behaviour on Windows. Define the installed data layout, build and test an installer and upgrade without changing business files.
5. Confirm separately whether delivery challans, stock transfers and dedicated printer settings from the original outline are needed. No dedicated workflows were found for them. Do not add them to this release without a business decision.

## Historical implementation --- 2026-12-22 (stock movement history and adjustments)

- [x] Stock has three functional workspace tabs: Overview, Movements, and
  Adjustments. Existing product/batch stock analytics remain intact. Overview
  refreshes on screen re-entry and after stock adjustments rather than retaining
  stale quantities from previous transactions.
- [x] Movements reads the existing purchase/sale/paid/free/opening stock
  register, resolves source document dates and numbers, and supports product,
  batch, reference, reason and date filters, exact batch filtering, movement
  type, pagination and detail inspection. Historical entries whose original
  date is unavailable explicitly show their logged date.
- [x] FY schema migration 13 adds audited adjustment headers and reconciliation
  views without rewriting existing movement rows. New adjustments support
  count corrections, found stock, damage, expiry, missing stock and carried
  opening-stock corrections for existing active batches. Paid and free
  quantities use exact integer milli-units.
- [x] Adjustment review presents before/after quantities and requires a date,
  reason and audit note. Posting atomically changes the selected batch and
  records one movement with operator, source date and before/after snapshots.
  Negative/overflow quantities, stale snapshots, inconsistent stock ledgers,
  invalid reason/direction, out-of-year/backdated adjustments and later-year
  carry-forward conflicts are rejected. Reversal inserts a compensating
  adjustment with a reason; duplicate reversals are blocked.
- [x] Reconciliation compares paid/free batch balances against all recorded
  stock movements and identifies affected batches. It does not silently repair
  discrepancies. Adjustment quantities do not change invoice, GST or party
  balances. Creation of an entirely new opening-stock batch is not yet provided.
- [x] New UI follows shared theme tokens, segmented navigation, card/field
  layouts, semantic quantity colours, animated section reveals and the
  reduced-motion setting. Register has horizontal scrolling for narrower
  canvases, and the review step has a responsive before/after summary.
  Accounts receipt/payment form now uses the FY date picker, labelled shared
  fields and a post-payment balance preview.
- [x] Isolated stock tests exercise purchase document dates, partial paid/free
  removal, stale snapshots, over-removal, dates/reasons, mismatch detection,
  reversal, restart/history, carry-forward and opening correction.
- [ ] Native app visual inspection and end-to-end manual interaction using a
  disposable database; no live business data were changed. Stock adjustment
  entry is restricted to existing active batches. General historical-year
  locking across purchase/sales and automated year creation remain separate
  reliability work.
- [ ] Next dependency milestone: Purchase Returns, then Sales Returns and
  Credit Notes. Other remaining UI pages (cash/day book, supplier reports,
  multi-user and audit logs) remain tracked, not implemented in this slice.

---

## Current implementation --- 2026-12-22 (working-date dashboard, customer receipts and ledgers)

- [x] Dashboard sales/GST daily and rolling-period queries use the selected
  working date; its cache key includes that date. The period control reads
  Working day and the plot labels show the actual selected date. Stock expiry
  and receivables ageing still use the actual calendar date. Current stock
  and balances are live FY balances, not reconstructed historical snapshots.
- [x] Invoice-register receipt entry defaults to the session's working date
  instead of the system date. Its existing single-invoice receipt service now
  rejects dates earlier than the invoice and settlements in years with later
  carried financial years.
- [x] FY schema migration 12 adds audited customer receipt headers and links
  multi-invoice allocations to existing sales_payments rows without rewriting
  historic payments. Accounts > Customers supports allocation to opening
  balances and multiple invoices, validation, history, and reason-required
  reversal of new receipts. Legacy invoice payments remain visible as distinct
  history rows (legacy reversals not implemented).
- [x] Receipt posting/reversal is transactional and updates invoice received
  totals plus effective opening-balance receipt totals. Payment report and
  dashboard payment mix count each active receipt once; reversed receipt
  allocations are excluded from invoice payment history and effective
  collection totals, but retained in the audited customer history/ledger.
  Reports do not yet provide a dated cash-flow reversal report.
- [x] Net customer opening balance carries forward into the next year, and
  historical settlements are blocked after a later year exists. Accounts
  includes opening receipts in balance calculations. Customer and supplier
  transaction ledgers show opening balance, posted documents, payments and
  dated reversals with running debit/credit balances and a reconciliation
  warning if the closing balance differs from Accounts.
- [x] `cargo test --offline --locked`: 19/19 passed after the ledger changes.
  Tests cover the dashboard working-date chart, customer receipt allocation,
  legacy payment preservation, cross-customer/over-allocation rejection,
  duplicate reversal protection, reopen/history, carry-forward, and customer
  and supplier ledger closing balances and debit/credit totals.
- [~] Normal debug build compiled and linked successfully, but Windows
  denied replacement of the existing `target/debug/aster.exe` (OS error 5).
  The newly compiled executable was copied to
  `aster/target/debug/aster-verified.exe`; SHA-256 matches the fresh
  Cargo dependency-directory binary. The old executable was left untouched.
- [ ] Native UI smoke test against a disposable dataset: Dashboard working
  date, customer receipt form, history and transaction ledger. No live
  business records changed during development.
- [ ] Complete payment/payables reports (supplier reports; opening-balance
  ageing and dated reversal reporting), legacy receipt reversal, persistent
  payment notifications, ledger export, fully reconciled historical-year
  closing, and large-document allocation handling. Then stock movement
  history and audited adjustments.

---

## Verification --- 2026-12-22 (supplier payment and date checks)

- [x] User confirmed startup/sign-in, navigation, preference restart,
  supplier selection/payment entry, allocation controls, scrolling/resizing
  and notifications.
- [x] Independently inspected the running Accounts > Suppliers accessibility
  tree. Its existing opening balance/payment and posted purchases reconciled
  to the displayed payable. Purchase Paid and Due column labels and rows were
  present. No live payment or reversal was posted by the assistant.
- [x] Isolated database tests cover invalid financial-year purchase/sale/
  customer receipt dates, partial/multiple purchase and opening allocations,
  overpayment rejection, persisted history after database reopen, reversal
  restoring the exact original balance, and carry-forward settlement.
- [x] Supplier allocation form now uses aligned document/due/amount/action
  columns rather than independently wrapping rows. Added tests for form
  validation and amount-control geometry. Supplier document totals now show
  paid and due as well as total.
- [x] `cargo fmt --check` and `cargo test --offline --locked` completed
  successfully: 17/17 tests, including offscreen allocation geometry at
  440 and 800 points with ASTER fonts and spacing.
- [~] Native visual inspection of the entire changed form and actual UI
  posting/restart/reversal remains unverified; desktop capture did not
  reliably expose the target form. The functional checks use disposable
  databases and the UI component checks render offscreen.

---

## Current implementation --- 2026-12-22 (supplier payments, first accounting slice)

- [x] Financial-year schema migration 11 adds supplier payment headers,
  invoice allocations, active payment totals, and opening-balance edit
  protection. Existing purchase and sales data are not rewritten.
- [x] Accounts > Suppliers now supports posting partial or full payments
  across one or more purchase documents and carried opening balances, with
  payment method, date, reference, notes and recording user. Allocation and
  header writes use a single SQLite transaction.
- [x] Supplier payment history and reason-required reversal preserve the
  original payment/allocations and audit fields; reversed amounts are
  excluded from payable calculations. Accounts includes paid/due amounts,
  supplier credit limits and updated payable breakdowns.
- [x] Manually creating a subsequent year carries the supplier's net payable
  balance (opening + posted purchases - non-reversed payments). New supplier
  payments and reversals are blocked when a later financial year is already
  registered, to avoid silently invalidating carried balances. This is a
  conservative interim rule, not a complete historical-year close system.
- [x] `cargo check --offline --locked` and `cargo test --offline --locked`
  pass; 15 tests total, including the new isolated supplier settlement,
  cross-supplier rejection, over-allocation, reversal and carry-forward test.
- [ ] Run the new payment UI against a disposable/safety-backed-up dataset.
  Schema 11 is applied on application startup/first access; no actual
  business database was opened in this implementation session.
- [ ] Remaining accounting work: customer opening/multi-invoice receipts,
  running debit/credit ledgers, dedicated supplier payment/payables reports,
  persistent payment events, unified reconciliation, supplier credit
  adjustments, full historical-year closing/reconciliation rules (including
  automatic year creation), and large-document-list handling. Do not treat
  this first slice as a complete accounting milestone.

---

## Current status --- 2026-12-22 (baseline audit and stabilisation)

This entry supersedes conflicting status claims in the older dated sections
below. The audited starting point was commit `770cd17`, with a clean tree.

- [x] Latest navigation/settings and sign-in flicker fixes are committed;
  visual regression testing is still pending.
- [x] Six application preferences now persist in `preferences.json` through
  `src/preferences.rs`; restart behaviour still needs a manual smoke test.
- [x] Native Help viewer and Lucide icon migration are present. The updater
  dialog exists but its actual update check is a placeholder. Help is a starter
  guide, not complete operating documentation.
- [x] At the audited baseline, `cargo check --offline --locked` and all 12
  tests passed; `cargo fmt --check` found a module-order difference.
- [x] First stabilisation change: transaction dates for purchase posting,
  sales posting and invoice receipts are validated against the selected
  April-to-March financial year at the database-service boundary. Their date
  pickers are restricted to that period. Batch expiry dates remain independent
  of the accounting year. No migration or historical-data rewrite was made.
- [x] Formatting corrected; `cargo fmt --check` passes. Two regression tests
  added: financial-year boundary/leap-date validation and an isolated SQLite
  purchase/sale/receipt flow (GST, paid/free stock, duplicate purchase,
  overdrawing stock, partial/full/overpayment and transaction rollback).
  `cargo test --offline --locked` passes all 14 tests.
- [ ] Runtime verification of the changed date pickers and other UI fixes.
- [ ] Further reliability work: compiler warnings, historical data checks,
  financial-year carry-forward and deletion, backup/restore edge cases.

### Next implementation priorities (revised after source audit)

1. Accounting foundation and supplier payments: allocation to invoices and
   opening balances, partial/full settlement, reversals and running ledgers.
   The current customer receipt is invoice-only and cannot settle carried
   opening balances. Do not work around this by posting into an old year or
   changing historical balances manually. Decide cross-year settlement and
   historical-year close/reconciliation rules before implementation.
2. Reconcile Accounts, dashboard and receivables reporting (opening balances
   are currently not consistently included). Include supplier credit limits,
   payment terms and payable ageing; avoid joining payments and purchases in
   a way that multiplies balances.
3. Stock movement history and audited adjustments; then purchase returns,
   sales returns and credit/debit notes with transactional stock/tax/account
   effects. Complete purchase register/detail and outstanding reports.
4. Customer and supplier aging, notification integration,
   report/print improvements, Help/About and other agreed business workflows.
5. Release: decide complete backup scope (currently excludes profiles,
   preferences and generated invoice documents), remove or explicitly handle
   Excel PDF dependency, final data layout/migration, installer and updater.

Separate supplier document and posting dates may be required for invoices
received in a later financial year; the present schema has only one invoice
date. The new validation deliberately prevents posting outside the chosen
year until that workflow is agreed. No production database was opened or
modified during this stabilisation work.

---

> **Project:** ASTER Medical Wholesale Billing ERP\
> **Stack:** Rust + `eframe`/`egui` **0.37.0** + SQLite (`rusqlite`)\
> **Last updated:** 2026-12-12 (egui 0.33 → 0.37 compatibility port, Phosphor →
> Lucide icon migration, PDF-pan/dialog-flicker/chart-delay fixes, Purchase
> Entry heading match, toast redesign; supersedes the 2026-12-11 audit
> statements below where they conflict)\
> **Purpose:** Track completed work, current status, planned phases, and
> module responsibilities.
>
> **Status convention:** `[x]` implemented and sufficiently confirmed;
> `[~]` partially implemented or present but not sufficiently verified;
> `[ ]` planned, missing, or not yet confirmed.\
> This document distinguishes (1) confirmed by current source inspection,
> (2) previously reported as working by the user, (3) actually
> runtime-tested where evidence exists, and (4) still requiring
> verification. A checkbox does not claim hidden persistence or business
> logic works unless it has been tested. The 2026-12-11 audit was
> read-only: no `cargo build/check/test/run` was performed for it. The
> 2026-12-12 update (§"Latest Working-Tree Update --- 2026-12-12") records
> a build-verified port (`cargo check` exit 0) whose runtime/visual
> verification is still pending a user run.
>
> **Audit basis:** live working tree at `Aster/` (code in `Aster/aster/`),
> inspected 2026-12-11 and updated 2026-12-12. Git HEAD is `1cf3304`
> (2026-12-08, "OC: looking good") per the 2026-12-11 audit; the working
> tree is **dirty and uncommitted** --- it now also contains the egui 0.37
> port, the Lucide migration, the document viewer, and the fix batch
> recorded below (review before committing). Earlier dated updates at the
> end of this file are retained as history; where they describe a
> then-current status, the December 2026 sections above them supersede it.

------------------------------------------------------------------------

## 1. Project Principles

-   [x] Build a fresh ASTER application rather than importing legacy MDB
    records (`resource/` MDB/docx files remain references only).
-   [x] Use Rust and native `egui`/`eframe` for a lightweight Windows
    desktop application.
-   [x] Use SQLite through `rusqlite` with the `bundled` feature; no
    separate SQLite server is required.
-   [x] Keep the current native OS window decorations.
-   [x] Use Git and branch `main` for source history (see §6 for the
    current uncommitted state).
-   [x] Backup and restore procedures implemented and **user-confirmed
    working very well** (see §4.10 / Phase 9A). Edge cases (corrupt
    archive, interrupted restore, multiple instances) remain `[ ]`
    unverified.
-   [~] Confirm all business calculations and database operations with
    automated tests. Eight unit tests exist (seven in `database.rs`:
    invoice rounding, GST state/split, GSTIN-state match, DB/year
    initialisation, duplicate-year rejection, per-year company-settings
    scoping, invalid-year rejection; one in `pdf_viewer.rs`:
    `parse_range`). No integration/end-to-end tests were found.
-   [x] Record final-release requirement: ASTER business data must live
    inside the chosen ASTER application folder, not permanently depend
    on `%LOCALAPPDATA%`. Implementation is deferred until packaging so
    the current working development database paths are not changed
    prematurely.
-   [ ] Final-release data layout is **not** yet implemented --- current
    paths are split: databases/logs under
    `%LOCALAPPDATA%\Aster\...`, remembered usernames under
    `%APPDATA%\ASTER\users.txt`, and generated invoice files beside the
    executable (see Phase 10).

## 2. Environment and Toolchain

-   [x] Rust toolchain installed.
-   [x] GNU Rust toolchain installed: `stable-x86_64-pc-windows-gnu`.
-   [x] GNU toolchain set as default, according to user report.
-   [x] `eframe`/`egui` dependency compilation check succeeded with the
    GNU toolchain (user report).
-   [x] Native desktop UI launched successfully with the GNU toolchain,
    according to user report.
-   [x] Git repository on branch `main` (see §6).
-   [x] Visual Studio Build Tools avoided due to limited disk space.
-   [x] `cargo fmt` completed successfully after formatting the changed
    Rust files (user report, 2026-10-20).
-   [x] `cargo check` passed on the project state at that time (user
    report, 2026-10-20).
-   [x] `cargo test` passed on the project state at that time (user
    report, 2026-10-20); see Phase 2 for the database tests in
    `database.rs`.
-   [x] **`eframe`/`egui` 0.33 → 0.37.0 compatibility port completed
    2026-12-12** (strictly scoped: no architecture, workflow, schema or
    business-logic changes). `cargo check` passes (exit 0). See
    "Latest Working-Tree Update --- 2026-12-12" below for the full list.
    Runtime/visual verification (`cargo run`) is still pending a user run.
-   [ ] Re-run `cargo fmt`, `cargo test`, and `cargo run` against the
    **current dirty working tree** (`cargo check` now passes as of
    2026-12-12; the port deliberately left the 184 deprecated
    `Id::new` warnings and other pre-existing warnings untouched).
-   [ ] Run `cargo clippy` on the current project state.
-   [ ] Document exact Rust toolchain and build commands in the project
    README/DEVELOPMENT guide (`README.md` still describes the database
    as empty of business records and predates most features below).

## 3. Dependencies Confirmed in `aster/Cargo.toml`

Inspected 2026-12-11, dependency pins updated 2026-12-12
(`aster/Cargo.toml`; package `aster`, version `0.1.0`, edition `2024`).
Usage was checked against `aster/src/`.

-   [x] `eframe = "=0.37.0"` --- native application framework (pinned
    exact 2026-12-12; supersedes the 0.33 line below).
-   [x] `egui = "=0.37.0"` --- immediate-mode UI (pinned exact). Exactly
    one resolved version each of egui/ecolor/emath/epaint (0.37.0),
    verified by `cargo tree -d` after the port.
-   [x] `egui_commonmark = "=0.26.0"` --- Markdown rendering for the
    in-app document viewer / Help (`src/document_viewer/`).
-   [x] `egui_extras = { version = "=0.37.0", features = ["svg"] }` ---
    SVG image loaders for Lucide icons; `install_image_loaders` is
    registered exactly once (`theme.rs::set_light_theme`).
-   [x] `egui-lucide = "=0.2.0"` --- Lucide icons (replaces the former
    Phosphor icon set; every `egui-phosphor` reference was removed in an
    earlier session). **Pinned to exactly 0.2.0**: 0.2.10 pulls
    egui/ecolor 0.38 into this 0.37 application and breaks `Color32`
    type identity. Icons are added via `.image()` widgets; assets are
    embedded/offline (no runtime downloads).
-   [x] `image = "0.25.10"` (PNG only) --- background/logo/icon loading
    (`app.rs`, `main.rs`).
-   [x] `hayro = "0.9.0"` --- PDF rendering in the in-app invoice viewer
    (`invoice_export/pdf_viewer.rs` render workers).
-   [x] `argon2 = "0.5"` + `password-hash = "0.5"` (`getrandom`) ---
    Argon2 password hashing in `database.rs`
    (`create_admin`, `verify_user`, `change_password`).
-   [x] `keyring = "3"` --- Windows Credential Manager integration,
    actually used in `src/screens/login.rs`
    (`credentials::{get,set,delete}` with read-back verification on
    save; service name `"ASTER Billing"`, username normalised to
    lowercase).
-   [x] `rusqlite = "0.38"` with `bundled` and `backup` --- SQLite,
    bundled library, and the online-backup snapshot API used by
    backup/restore.
-   [x] `zip = "6"` (deflate) --- `.asterbackup` archives
    (`database.rs`) and invoice XLSX template rewriting
    (`invoice_export/xlsx_template.rs`).
-   [x] `num-format = "0.4"` --- Indian-grouped INR formatting
    (`src/utils/currency.rs::format_inr`, used by Accounts).
-   [x] `rfd = "0.15"` --- native save/open dialogs for backup/restore
    (`src/screens/settings.rs`).
-   [~] `egui-notify = "=0.21.0"` --- declared (uncommitted change) but
    **no usage found** in `src/`; toasts are implemented natively in
    `src/notifications/mod.rs`. Decide whether to remove the dependency
    or adopt it; do not assume it provides the current toasts.
-   [~] `regex = "1"`, `serde = "1"`, `serde_json = "1"` --- declared
    but no usage found in `src/` during this audit. In particular,
    application preferences are **not** persisted with serde (see
    Phase 9A). Verify/remove, or wire up deliberately.
-   [ ] `self_update` --- **not** present in `Cargo.toml`/`Cargo.lock`
    and no updater code exists. It is the **selected crate for the next
    major milestone** (Windows App Updater, Phase 11); compatibility
    and final integration still need verification. Do not add it as
    part of a documentation update.
-   [ ] Verify each dependency is actually used correctly in runtime
    code (see the three `[~]` items above).
-   [ ] Commit `Cargo.lock` together with the reviewed working-tree
    changes (it is currently modified but uncommitted).

## 4. Application Flow and UI

### 4.1 Date and Financial-Year Selection

Module: `src/screens/year_date.rs`; supporting date module:
`src/date.rs` (Win32 `GetLocalTime` on Windows).

-   [x] A working-period selection screen is visible.
-   [x] Financial years are displayed as selectable options.
-   [x] Working date is displayed in `DD/MM/YYYY` format; a calendar
    picker with month navigation and a "Today" control is implemented.
-   [x] UI states the financial year runs from 1 April to 31 March.
-   [x] Continue action leads to the sign-in screen.
-   [x] Source-verified: date input is validated against the selected
    financial year (`in_fy`, `parse_ymd`, `try_continue` rejects
    out-of-year dates with "This date is outside the financial
    year."); calendar days outside the year are disabled.
-   [x] Source-verified: creating a financial year rejects duplicates
    and out-of-range years (`create_financial_year`,
    `validate_financial_year`), refuses to register over an existing
    unregistered data folder, and **carries forward** company settings,
    manufacturers, units, customers, suppliers, products, supplier
    links and batches from the previous year, folding prior outstanding
    balances into opening balances (`carry_forward_year`).
-   [x] Financial-year deletion implemented (2026-11-02, still in
    source): per-row delete button with confirmation dialog; current
    year and last-remaining-year deletion are prevented in both UI and
    database; a full backup ZIP is created first, the year folder is
    archived under `data/deleted\` (never permanently deleted), the
    registry row is removed, and the folder is restored if registry
    deletion fails (`delete_financial_year`).
-   [ ] Runtime-verify date boundaries, duplicate-year creation,
    carry-forward balances, and deletion/archive behaviour with
    representative data (regression, see §8).

### 4.2 Sign-In Screen

Module: `src/screens/login.rs`; stages in `src/app.rs`
(`SelectYearAndDate` → `FirstRunSetup`/`Login` → `Main`).

-   [x] A sign-in screen is visible, with username field (with
    remembered-username suggestions from `%APPDATA%\ASTER\users.txt`),
    password field with visibility toggle, "remember my password"
    option, and Sign-in/Back controls.
-   [x] The screen displays the selected financial year and working
    date.
-   [x] First-run administrator setup screen exists
    (`Stage::FirstRunSetup`, `create_admin` refuses a second admin);
    passwords are Argon2-hashed; there is no default account/password.
-   [x] Source-verified: "remember password" uses Windows Credential
    Manager via `keyring` (`credentials::set` reads the entry back
    after saving; `get` autofills on Windows; `delete` removes stale
    entries). Non-Windows builds are a no-op stub.
-   [x] Sign-in was tested successfully after replacing
    `src/database.rs` (user report, 2026-10-20).
-   [~] Credential edge cases: incorrect/empty credentials and
    sign-out/session behaviour are handled in code paths, but **no
    account lockout, attempt limiting, or role/permission model was
    found** --- `verify_user` returns a bool, the single admin role is
    hard-coded (`'admin'`), and the profile area hard-codes the label
    "Administrator". Multi-user administration is deferred.

### 4.3 Main Workspace and Dashboard

Modules: `src/screens/workspace.rs`, `src/screens/dashboard.rs`.

-   [x] Main workspace is visible with ASTER branding, collapsible
    sidebar, top tab strip, header profile button, status bar, and a
    header notification bell (see §4.9).
-   [x] Sidebar sections: Workspace, Masters, Transactions,
    Accounts & Reports, System. Entries: Overview (Dashboard), Company
    settings, Customers, Suppliers, Products/Medicines, Purchase,
    Sales invoice, Stock, Invoices, Accounts, Reports, Settings.
-   [x] All entries route to dedicated screen modules, including
    Stock, the invoice/payment register (`src/screens/invoices.rs`),
    Accounts, Reports, and System Settings (`src/screens/settings.rs`).
    ~~The October claim that Stock/Accounts/Reports/Settings were
    missing is obsolete.~~
-   [x] Source-verified tab lifecycle: opened pages are tracked
    (`open_pages`), duplicates are prevented, Dashboard cannot be
    closed, closing the active tab returns to the previous tab,
    `Ctrl+W` closes and `Ctrl+Tab` cycles tabs. Several master screens
    guard unsaved edits (`dirty`/`is_dirty` checks with discard
    confirmation in customer/supplier/product/company screens).
-   [x] Dashboard is database-driven (supersedes the October
    "placeholder values" note): `load_dashboard` queries the selected
    year database directly for today/period sales and GST, invoice
    counts, receivables and aged receivables, stock value, low/out-of-
    stock counts, expiring/expired batches, daily and 6-month sales
    vs purchases charts, payment-mode mix, top products, recent
    activity feed and a stock watch list. Today / 7 days / 30 days
    period switching is implemented. (Note: `Database::dashboard_snapshot`
    in `database.rs` is a second, currently **uncalled** aggregation
    API --- deduplicate or remove deliberately.)
-   [~] The status bar shows "Database connected" based only on
    `self.db.is_some()`, not on a live query --- a successful query is
    not re-verified for display purposes.
-   [ ] Verify window behaviour at minimum size (1100×680), scaling,
    and tab behaviour at runtime on the current working tree.

### 4.9 Notification Centre

Modules: `src/notifications/mod.rs` (in-memory centre + custom egui
toasts), `src/database.rs` (persistence), header bell/popover in
`src/screens/workspace.rs`. Implemented in the current uncommitted
working tree; panel styling was refined and accepted by the user.

-   [x] Persistent notifications are stored in the **global** database
    (`notifications` table, global schema v3), so history is retained
    across financial years. Columns include recipient, event type,
    title, message, optional reference type/id, financial year,
    `event_key`, `created_at`, `is_read`/`read_at`.
-   [x] Deduplication: unique partial index on
    `(recipient, event_key)`; `create_notification` inserts with
    `ON CONFLICT ... DO NOTHING`.
-   [x] Header bell with unread-count badge (`9+` cap); animated
    popover (240 ms eased fade/slide, outside-click and × close,
    reduced-motion aware); per-item "Mark read", header "Mark all
    read", unread highlighting, empty state, accent colour by event
    type, list limited to the latest 50 for the current user.
-   [x] Centralised toasts: success/info/warning/error with custom
    egui rendering (animated in/out, reduced-motion respected; 4 s / 4 s
    / 5 s / 6 s durations). Used across login errors,
    company/product/supplier saves, profile/password changes, invoice
    document generation, backup/restore/database-check results,
    purchase/sales/payment outcomes. (This is **not** the `egui-notify`
    crate --- see §3.)
-   [x] **Toast redesign (2026-12-12):** toasts are now rendered per-toast
    in an `egui::Area` with a smooth horizontal gradient (28 colour
    strips, rounded ends), a fine light border and soft shadow. Success
    toasts use a **green gradient** (theme `SUCCESS` → `SUCCESS_CONTAINER`);
    info/warning/error use the same treatment in purple/amber/red.
    Status icons are real Lucide icons from `egui-lucide`
    (`CircleCheck`/`Info`/`TriangleAlert`/`CircleX`, 19 px, 2.25 stroke,
    white) replacing the former `✓ ℹ ⚠ !` text glyphs, and the message
    uses `theme::label(13.0)` in **white** --- fixing the previous
    near-invisible dark `ON_SURFACE` text on saturated fills.
-   [x] Persistent notification on successful **sales invoice**
    posting (`sales_invoice_posted:{year}:{invoice_id}`) and on
    successful **purchase** posting
    (`purchase_invoice_posted:{year}:{purchase_id}`), each created
    **after** the financial-year transaction commits. A notification
    failure is only logged (`logging::log_message`) and does not
    incorrectly report the business operation as failed.
-   [~] Payment recording: a success **toast** is shown when a payment
    is saved in the invoice register (`invoices.rs`), but **no
    persistent notification is created for payments** in the current
    source (only the two `create_notification` call sites above
    exist). Add one deliberately, or correct the roadmap claim.
-   [~] Sales-posting notification is created inside the same branch
    that loads the invoice detail for document export; if that load
    fails, the user gets an error toast about document generation and
    the persistent notification is skipped (the invoice itself is
    already posted). Verify this ordering intentionally.

## 5. Source Modules in the Live Working Tree

Inspected 2026-12-11. Line counts are approximate, from the working
tree. **Evidence rule:** source presence does not prove runtime
correctness; items still need targeted testing unless a user-reported
test is explicitly noted.

| Module/file | Current status from source inspection | Responsibilities / gaps |
|---|---|---|
| `src/database.rs` (~4,500 lines) | Implemented; global schema v3, year schema v10 | `PRAGMA user_version` + `schema_migrations` migrations. Global: financial years, users, notifications (v3). Year: company settings, manufacturers, units, customers, suppliers, products + supplier links (v2--v3), purchase documents/items, batches, stock movements (v4), sales invoices/items/batches, payments (v5--v6), invoice customer/seller snapshots, free-quantity batches (v7--v10). APIs: year create/delete/carry-forward, company/master CRUD, `post_purchase`, `post_sales_invoice`, `record_sales_payment`, `sales_invoice_detail`, `stock_batches`, `dashboard_snapshot` (uncalled), backup/restore, notifications, 7 unit tests. |
| `src/main.rs`, `src/app.rs` | Implemented | Entry point, embedded icon, stage machine (year/date → setup/login → main/error), window resize/maximise/centre behaviour, tab/sidebar state, notification/invoice-export/PDF-viewer wiring, session preferences fields. |
| `src/screens/mod.rs` | Implemented | Declares all screen modules; startup error panel; wallpaper helpers. |
| `src/screens/year_date.rs` | Implemented | FY/date selection, calendar, Today, in-FY validation, FY creation entry, FY deletion with confirmation. |
| `src/screens/login.rs` | Implemented | Sign-in, first-run admin setup, remembered usernames, Windows Credential Manager via `keyring`, Argon2 verification via `database.rs`. |
| `src/screens/workspace.rs` | Implemented | Header/tabs/sidebar/status bar, page routing for all 12 pages + User Preferences, profile button, notification bell/popover, invoice-export polling, PDF viewer host, keyboard shortcuts. |
| `src/screens/dashboard.rs` | Implemented (rewritten, uncommitted) | DB-driven KPIs/charts/feed/watch-list via its own `load_dashboard` SQL; period selector; `database.rs::dashboard_snapshot` not used. |
| `src/screens/company_settings.rs` | Implemented screen | Year-scoped company/GST/licence/address/bank/invoice-prefix editing with validation, dirty tracking, Ctrl+S save. |
| `src/screens/customer_master.rs` | Implemented screen | Customer list/search/editor, active/inactive, dirty guard, state picker. |
| `src/screens/supplier_master.rs` | Implemented screen | Supplier list/editor, manufacturer and product memberships, active/inactive, dirty/navigation guard. |
| `src/screens/product_master.rs` | Implemented screen | Product list/search/sort/column chooser, manufacturer/unit pickers, HSN/GST/schedule/barcode/reorder validation incl. duplicate-barcode check, dirty guards. |
| `src/screens/purchase_entry.rs` | Implemented entry/posting screen | Supplier/product lines, batch/expiry/qty/free-qty/rate/MRP/sale-rate, inline new-product creation, recent-purchases panel; posting is transactional in `database.rs`. Purchase history detail/returns are not implemented (recent list only). |
| `src/screens/sales_invoice.rs` | Implemented invoice entry/posting screen | Customer/product search, lines with qty/free-qty/rate/discount, overall discount, GST, received/balance/change, DD/MM/YYYY→ISO validation; posts transactionally, then starts background document export and creates the persistent notification. |
| `src/screens/invoices.rs` | Implemented register screen | Invoice list with filters/statistics, recorded-payment dialog (Cash/UPI/Bank transfer/Cheque), payment-history window, "View invoice" opens the in-app PDF viewer, copy-as-CSV to clipboard. |
| `src/screens/stock.rs` | Implemented screen | Product-aggregated batches via `db.stock_batches`; search; filters All/Healthy/Low/Expiring-in-90-days/Expired/Out-of-stock; sorting by name/value/quantity/expiry; batch detail panel; valuation/expiry metrics. No movement-history or adjustment UI. |
| `src/screens/accounts.rs` | Implemented read-only screen | Customer/supplier balances from opening + posted documents (customer received amounts included; **supplier payments are not recorded anywhere**, supplier received is hard-coded 0), credit-limit flags, filters/search/sort, document lists, charts, copy-statement-to-clipboard. Queries run directly on `year_connection`. |
| `src/screens/reports.rs` | Implemented screen | Six report kinds (Sales, Purchases, Stock, Receivables with ageing, Payments, GST summary by HSN with input-tax-credit view); FY/custom/quarter/month date filters with calendar picker, search, column sorting, pagination, metrics/charts, CSV export to a relative `exports/` folder (UTF-8 BOM). No print/PDF for reports. |
| `src/screens/settings.rs` | Implemented screen | System Settings: version/FY/year-count/connection tiles, session preferences (compact spacing, tooltips, reduce motion --- **not persisted**), database info, per-year `PRAGMA quick_check`, and Backup & Restore dialogs (see §4.10). |
| `src/notifications/mod.rs` | Implemented (untracked in git) | `NotificationCenter` (refresh/mark-read over the global DB) plus fully custom animated egui toasts; see §4.9. |
| `src/invoice_export/mod.rs`, `cgst_sgst.rs`, `igst.rs`, `xlsx_template.rs`, `excel_pdf.rs` | Implemented | Fills bundled XLSX templates (`aster/invoice_templates/cgst_sgst_template.xlsx`, `igst_invoice_final.xlsx`) by editing worksheet XML inside the zip; selects CGST/SGST vs IGST by invoice tax mode; converts XLSX→PDF via Microsoft Excel COM (`ExportAsFixedFormat`) in a background thread with staging + retry; writes `<exe>/<YYYY-YY>/invoices/{xlsx,Pdf}/`. IGST template supports max 15 lines. Requires Excel installed. |
| `src/invoice_export/pdf_viewer.rs` (~2,400 lines) | Implemented | In-app PDF viewer: `hayro` rendering workers, thumbnails, zoom/fit modes, keyboard shortcuts, print panel with Win32 GDI printing (printer enumeration, A4/A5/Letter, page ranges; `parse_range` unit-tested). |
| `src/invoice_export/amount_words.rs` | Empty file | Placeholder only; amount-in-words (if needed) is not implemented here. |
| `src/theme.rs` | Implemented design system | Colour/radius/space tokens, bundled fonts (Instrument Sans, Red Hat Text/Mono), motion/density context, reusable frames/buttons/fields (`widgets::*`). `set_dark_theme` is defined but never called --- only the light theme is active. |
| `src/widgets/mod.rs` | Implemented (Phase A) | Shared components adopted screen by screen: primary/secondary/danger/action buttons, icon/button-with-icon, field/field label, search box, number field, state_picker, pill, chip, segmented, stat_card, empty_state, card_frame/dialog_frame, date_field/date_picker/DatePickerState, toggle_switch. Thin local wrappers removed from customer_master, supplier_master, company_settings, product_master, stock, workspace, settings, purchase_entry. |
| `src/date.rs`, `src/logging.rs`, `src/utils/currency.rs` | Implemented | Local date (Win32), append-only log at `%LOCALAPPDATA%\Aster\logs\aster.log` (no timestamps/rotation), Indian-format INR helper. |
| Updater (`self_update`) | **Not implemented** | No dependency, module, release config, or installer artefact exists in the repo. Selected crate recorded for Phase 11. |

### Phase A — UI design-system migration (egui 0.37)

Status: in progress. Shared `widgets::*` components are the single source of truth; screens adopt them incrementally and local duplicates are deleted.

- `[x]` Widgets library complete: buttons (primary/secondary/danger/action/icon/with-icon), field & field label, search box, number field, state_picker (customer/supplier/company), pill, chip, segmented, toggle_switch, stat_card, empty_state, card_frame/dialog_frame, date_field/date_picker/DatePickerState.
- `[x]` Local duplicates deleted: customer_master, supplier_master, company_settings (button), product_master (button/chip/toggle_switch/segmented), stock (empty_state), workspace (page_header), settings (pill), purchase_entry (segmented).
- `[~]` Remaining screens still use custom-drawn controls (sales_invoice button/card/field_label, purchase_entry button, reports action/metric, login field_label, dashboard action_button/empty_state, invoices metric). These are custom renderers, not thin duplicates; migrating them requires runtime visual verification at 1280×720 @125%.
- `[ ]` Date picker: `reports.rs` already uses `widgets::date_picker`/`date_field`. `year_date.rs` keeps its inline working-date calendar (DD/MM/YYYY display, ISO storage, FY bounds, Today button) unchanged; user reports it shows garbage date values at runtime --- needs runtime verification, no source-level formatting bug found (uses `format_dmy`/`parse_dmy_flexible`).
- `[ ]` Density: every screen should read `theme::density(ctx)` for field/row height, gaps, card padding; Compact must visibly change all screens; reduced motion collapses animation to 0. Partially applied; not yet runtime-verified.
- `[ ]` Layout at 1280×720 @125% (MAIN_MIN_SIZE 1100×680): fix clipping in Sales summary rail, Purchase footer, Settings tiles, Stock/Invoices metric rows — scroll instead of clip. Not yet runtime-verified.
- `[ ]` Tokens: remove raw `Color32::from_rgb`, `.size(..)` text and fixed pixel heights in screens (icons excepted); money/invoice no./HSN/GST% use mono. No raw `Color32::from_rgb` remains in screens (dashboard chart gradient kept). `.size()`/fixed-height conversion not yet done.
- `[ ]` Warnings: touched files carry no new warnings; remaining warnings listed below.
- `[ ]` `cargo fmt`, `cargo check`, `cargo test` must pass before commit; `progress.md` updated per slice.

Remaining warnings (pre-existing, not introduced by UI work): deprecated `Id::new` (~184), deprecated `TextEdit::horizontal_align` (~4), dead code (~57), unused imports/vars, never-read fields/structs in `dashboard.rs`/`notifications/mod.rs`/`database.rs`. See `cargo check` output.

### 4.10 Backup and Restore (cross-reference)

Implemented in `database.rs` (`backup_to_path`, `restore_from_path`)
and exposed in System Settings (`settings.rs`); **user-confirmed
working very well**. Backup ZIP (`.asterbackup`) contains a
`ASTER_BACKUP_V1` manifest listing registered years, a global-database
snapshot and one snapshot per year database, taken with the rusqlite
backup API into a temp folder. Restore validates the manifest
(version, duplicate/empty years), extracts and validates the global
database against the manifest years and each year database against its
year, writes a **safety backup beside the chosen archive before
touching live data**, then staged-replaces the databases and refreshes
the year list in the UI. Financial-year deletion reuses the same
backup before archiving the year folder. Remaining: corrupt-archive,
interrupted-restore, multi-instance and clean-machine edge-case tests
`[ ]`.

## 6. Git / Current Working State

Inspected 2026-12-11 (read-only; no Git command was run that modifies
the repository):

-   [x] Branch: `main`; HEAD `1cf3304` (2026-12-08, "OC: looking
    good"). Recent history (Dec 2026) covers the theme/dashboard
    rewrite, the in-app PDF viewer and print dialog, Excel-COM invoice
    generation (CGST/SGST and IGST), and the Nov 2026 Accounts/Reports/
    Stock/UI work.
-   [ ] The working tree is **uncommitted**: 20 modified files
    (including `Cargo.toml`/`Cargo.lock`, `database.rs`, `app.rs`,
    `main.rs`, `theme.rs` and most screens) plus untracked
    `aster/src/notifications/` and `aster/exports/`. The October
    staged-file list previously recorded here is obsolete.
-   [ ] Review the diff, run the verification in §8 item 2, then commit
    the Notification Centre/dashboard milestone with a clear message
    before starting the App Updater work.

Suggested review commands (for the next implementation session, not run
by this audit):

``` powershell
git diff --stat
git diff
```

Do not reset or discard uncommitted changes without reviewing them.

## 7. Development Phases

### Phase 0 --- Environment and Initial Native Window

-   [x] Rust project created.
-   [x] `eframe`/`egui` configured.
-   [x] GNU toolchain build check passed.
-   [x] Native window launched.
-   [x] Git remote push completed, according to user report.

**Phase status:** Complete for the initial scaffold.

### Phase 1 --- Application Shell and Entry Flow

-   [x] Financial-year/date selection UI with in-FY validation.
-   [x] Sign-in UI and first-run administrator setup.
-   [x] Main workspace/dashboard UI, sidebar and navigation categories.
-   [x] Dashboard cards/quick actions now backed by live database
    queries (`load_dashboard`).
-   [x] Native window title bar retained; main window maximises on
    entry, small stages are centred fixed-size windows.
-   [x] Tab lifecycle implemented in source (open/duplicate-prevention/
    close, Ctrl+W, Ctrl+Tab) with dirty guards in master screens.
-   [ ] Confirm UI behaviour on different window sizes/scaling and tab
    behaviour at runtime on the current tree.
-   [~] Authentication edge cases (lockout, roles, session) --- see
    §4.2.

**Phase status:** UI and navigation implemented and source-verified;
runtime regression on the uncommitted tree (`cargo check/run`) still
pending.

### Phase 2 --- SQLite Foundation

-   [x] `rusqlite` dependency declared with `bundled` (and `backup`).
-   [x] Global database at `%LOCALAPPDATA%\Aster\aster.sqlite3`;
    application data root at `%LOCALAPPDATA%\Aster\data\`; separate
    database per financial year at `data\YYYY-YYYY\aster.sqlite3`.
-   [x] Runtime filesystem inspection confirmed the global database,
    year databases, and `logs\aster.log` exist (user report,
    2026-10-20).
-   [x] Versioned migrations via `PRAGMA user_version` +
    `schema_migrations`: global v1 (years/users), v2 (migration
    tracking), **v3 (notifications)**; year v1 (meta), v2 (masters),
    v3 (supplier links), v4 (purchases/batches/stock movements),
    v5 (sales), v6 (payment indexes), v7--v10 (invoice snapshots,
    free-quantity batches, seller/customer identity snapshots --- v10
    is column-existence-safe). Newer-than-app schemas are rejected.
-   [x] Financial-year creation initialises its own database, rejects
    duplicates/invalid ranges, and carries forward masters + batches +
    opening balances from the previous year.
-   [x] Connection config: foreign keys on, 5 s busy timeout, WAL,
    synchronous setting, `quick_check` verification on
    initialisation/carry-forward.
-   [x] Unit tests in `database.rs` for initialisation, separate-year
    creation/duplicate rejection, invalid years, per-year settings
    scoping, GST split/state rules, GSTIN-state matching, and
    whole-rupee invoice rounding (7 tests; 8 with `pdf_viewer`).
-   [x] No old MDB data was imported; legacy files remain references.
-   [ ] Verify persistence/rollback behaviour for every multi-step
    operation (purchase, sales, payment, FY create/delete/carry-forward,
    restore) with targeted tests.
-   [x] Safe backup and restore implemented and user-confirmed (see
    §4.10); receipt of that confirmation is recorded here rather than
    re-tested by this audit.
-   [x] Business tables added to each financial-year database via the
    migrations above.

**Phase status:** Database foundation complete in source; test
coverage is unit-level only and rollback/failure-path testing remains.

### Phase 3 --- Company Setup, Financial Year, and Authentication

-   [x] Financial-year/date UI and sign-in UI exist.
-   [x] Company Settings screen reads/saves year-scoped details with
    validation (GSTIN/state, pincode, phone, email, IFSC).
-   [x] Argon2 hashing for administrator credentials; first-run setup
    refuses a second admin; password change exists in User Preferences
    (`change_password`, with strength/confirmation checks in UI).
-   [x] Windows Credential Manager (`keyring`) remembers passwords
    only via the opt-in checkbox, with read-back verification.
-   [x] Single administrator with sign-in attempt limiting and account
    activity history. Staff accounts and role-based permissions are deferred.
-   [ ] Administrator recovery beyond first-run setup.
-   [ ] Verify company settings survive restart and remain isolated by
    financial year at runtime; verify remembered-credential behaviour
    on a clean Windows account.

**Phase status:** Core setup/auth implemented; administration,
recovery and authorisation remain open.

### Phase 4 --- Master Data

-   [x] Company Settings UI and database save/load methods.
-   [x] Customer Master screen and database create/update/search/status
    methods, with dirty tracking.
-   [x] Supplier Master screen and database save/search/status methods.
-   [x] Supplier--manufacturer and supplier--product relationship
    tables/APIs and editor membership sections.
-   [x] Product/medicine Master screen and database save/search/status
    methods, including manufacturer/unit pickers, column chooser and
    sorting.
-   [x] Manufacturer creation API (`create_manufacturer`) used from
    purchase/supplier flows; unit lookup data seeded per year.
-   [x] Manufacturer/unit lookup data, HSN, GST, schedule, barcode
    (with duplicate-barcode validation in the product editor),
    reorder-level, brand/generic/composition fields.
-   [~] UI-level validation and database constraints are present;
    exhaustive field/duplicate validation testing remains.
-   [ ] Test create/edit/search/deactivate/duplicate/reload for all
    master screens, including restart persistence and year scoping.

**Phase status:** All master screens implemented and routed;
end-to-end acceptance testing remains.

### Phase 5 --- Purchase and Inventory Foundation

-   [x] Purchase Entry screen exists and calls the purchase-posting
    database method (`post_purchase`): supplier validation, GST by
    state pair, integer paise/milli arithmetic, batch/expiry
    validation (expiry may not precede the purchase date), new-product
    creation inside the same transaction, all in one `Immediate`
    transaction updating batches and writing stock movements.
-   [x] Recent-purchases panel (`recent_purchases`, latest 40).
-   [x] Schema includes purchase counters/documents/items, batches,
    stock movements and supplier relationships.
-   [~] Purchase form edge cases (duplicate supplier invoice policy,
    corrections) need runtime testing; there is no purchase
    history/detail screen, correction, or purchase-return workflow.
-   [ ] Verify atomic rollback on invalid line/DB error; define and
    implement purchase history/detail, correction/returns, and the
    supplier-invoice duplicate policy.
-   [x] Stock overview UI using `db.stock_batches(year, search)`;
    product-level aggregation, valuation, selectable rows and batch
    detail (quantity, free quantity, expiry, MRP, sale rate).
-   [x] Filters restored and extended: All, Healthy, Low stock,
    Expiring in 90 days, Expired, Out of stock.
-   [x] **Column sorting implemented**: Name (A--Z), Stock value
    (high→low), Quantity (lowest first), Expiry (soonest first) ---
    supersedes the earlier "restore sorting" action.
-   [ ] Add stock movement history UI and controlled stock adjustments
    with audited movement records (the `stock_movements` table is
    written by postings and carry-forward, but no screen reads it).
-   [ ] Add stock-query/reconciliation tests against batch and
    movement records.

**Phase status:** Purchase posting and stock overview implemented;
movement history, adjustments, returns and inventory reconciliation
remain open.

### Phase 6 --- Sales Invoice and GST

-   [x] Sales Invoice entry screen exists and is routed from the
    workspace, with customer/product search, line discounts, overall
    discount, free quantities, and received/balance/change handling.
-   [x] Invoice date UI uses Indian `DD/MM/YYYY`; conversion to ISO is
    validated in the screen and re-validated in `post_sales_invoice`.
-   [x] Schema includes sales counters, invoices, invoice items,
    batch allocations **and free-batch allocations**, payment records,
    and customer/seller identity snapshots taken at posting time.
-   [x] Centralised GST handling in `database.rs`
    (`gst_type_for_states`, `calculate_gst_split`,
    `validate_gstin_state`, `round_invoice_total_paise`): CGST/SGST
    for intra-state, IGST for inter-state, totals rounded to the
    nearest whole rupee, all money in integer paise and quantities in
    milli-units inside one `Immediate` transaction that allocates and
    deducts batch stock (including free stock) and records movements.
-   [x] Saved invoice register exists (`invoices.rs`): list/statistics,
    payment recording with balance checks, payment-history window,
    view-invoice via the PDF viewer where generated files exist.
-   [x] Posting triggers background XLSX+PDF generation with retry and
    a persistent notification (see §4.9); a failed document start
    does not undo the posted invoice.
-   [ ] Test discounts/rounding edge cases, partial/full receipt,
    insufficient/expired stock allocation, duplicate numbering, and
    rollback at runtime (unit tests cover GST split/rounding only).
-   [ ] Implement sales returns/credit notes and reversal rules as
    required --- none exist in the current source.

**Phase status:** Invoice entry, posting, register, payments and
document generation implemented; returns/reversals and full runtime
reconciliation remain.

### Phase 7 --- Printing and PDF

-   [x] Invoice layout generated from saved company/invoice snapshots
    by filling the bundled Excel templates
    (`invoice_export::{cgst_sgst,igst,xlsx_template}`); template is
    copied before editing and staged output replaces finals only on
    success.
-   [x] PDF export via Microsoft Excel COM
    (`excel_pdf::convert_xlsx_to_pdf`): recalculates in memory and
    `ExportAsFixedFormat`s without rewriting the XLSX. Background
    thread manager with progress polling and retry
    (`InvoiceExportManager`); outputs beside the executable under
    `<YYYY-YY>/invoices/xlsx/` and `.../Pdf/`.
-   [x] In-app PDF viewer (`pdf_viewer.rs`): `hayro` rendering,
    continuous scrolling, thumbnails, zoom/fit, keyboard shortcuts,
    and a print panel using Win32 GDI (printer enumeration, default
    printer, A4/A5/Letter paper, page ranges).
-   [x] Mouse **drag-to-pan** in the PDF viewer stage was broken by the
    egui 0.37 `ScrollArea` default change (drag-to-scroll became
    touch-only) and is **restored (2026-12-12)** via
    `DragScroll::Always` on the stage scroll area; wheel zoom,
    double-click zoom and Grab/Grabbing cursors unchanged.
-   [~] Limitations to verify/handle: PDF generation **requires
    Microsoft Excel installed** (COM PowerShell); IGST template caps
    at 15 lines; templates must sit beside `Aster.exe` (several
    fallback paths are searched in development).
-   [ ] Test long names, multi-page invoices, totals/GST display, and
    printing on a machine without Excel and on a clean Windows account.

**Phase status:** Implemented (supersedes "not confirmed"). Runtime
acceptance on other machines remains.

### Phase 8 --- Accounts and Ledgers

-   [x] Customer/supplier opening-balance and credit-limit fields in
    master-data schema, carried into opening balances on FY
    carry-forward.
-   [x] Accounts screen implemented (`accounts.rs`): customer/supplier
    selector, balances (customer: opening + posted sales − received;
    supplier: opening + posted purchases), over-credit-limit flags,
    account and document filters, search, sorting, document lists,
    balance/activity charts, and copy-statement-to-clipboard.
-   [x] Customer receipts are recorded from the invoice register
    (`record_sales_payment`, transactional, mode/date/balance
    validated) and stored in `sales_payments`.
-   [ ] **Supplier payments are not recorded anywhere** --- there is no
    supplier-payment table/API/UI, so supplier balances never decrease
    within a year except via opening-balance carry-forward rules. Decide
    and implement (or explicitly scope out) supplier payment recording
    and allocation.
-   [ ] Define correction/reversal rules for receipts/payments and add
    reconciliation/rollback tests.

**Phase status:** Accounts browsing and customer receipts implemented;
supplier payments, allocations/settlements and reconciliation remain.

### Phase 9 --- Reports

-   [x] Reports screen implemented and user-confirmed working
    (2026-11-02; still the live implementation inspected 2026-12-11).
-   [x] Categories: Sales, Purchases, Stock (live snapshot), Receivables
    (with ageing buckets), Payments (customer receipts), GST summary
    (output tax by HSN vs input tax credit from purchases; the screen
    itself notes the net-payable figure is an estimate to reconcile
    with GSTR-1/GSTR-3B before filing).
-   [x] Financial-year and custom date filters, quick ranges
    (full FY, quarters, months), calendar date picker, search,
    column sorting, pagination, summary metrics and breakdown charts.
-   [x] CSV export writing `{kind}_{from}_to_{to}.csv` (UTF-8 BOM) to
    a relative `exports/` folder; an untracked `exports/` sample
    exists in the working tree.
-   [ ] Reconciliation of report totals against known fixtures; empty/
    large/invalid-range edge cases; optional report print/PDF.

**Phase status:** Implemented; calculation reconciliation and edge-case
testing remain.

### Phase 9A --- System Settings (distinct from Company Settings)

-   [x] Dedicated System Settings screen implemented
    (`src/screens/settings.rs`) --- supersedes "navigation only".
-   [x] Overview tiles (version from `CARGO_PKG_VERSION`, selected FY,
    registered-year count, connection state), database information
    card, and a "Run database check" maintenance action running
    `PRAGMA quick_check` on every registered year database.
-   [x] Backup & Restore card with native dialogs, safety-backup-on-
    restore, and toasts (see §4.10).
-   [~] Application preferences exist (compact spacing, navigation
    tooltips, reduce motion; also mirrored in User Preferences) but
    **apply only to the current session** --- defaults reset on every
    launch and nothing persists them (`serde`/`serde_json` are
    declared but unused).
-   [ ] Persist preferences across restarts; decide where business
    defaults (invoice numbering, tax behaviour) belong without
    duplicating Company Settings; make data location and logging
    preferences configurable and document migration behaviour.

**Phase status:** Screen, database check and backup/restore implemented;
persistence of preferences and data-location configuration remain.

### Phase 10 --- Reliability and Release

-   [ ] Final-release data layout: store data inside the chosen ASTER
    application folder. Target layout:

    ``` text
    ASTER/
    ├── Aster.exe
    ├── assets/
    ├── invoice_templates/
    ├── data/
    │   ├── aster.sqlite3
    │   ├── 2026-2027/aster.sqlite3
    │   └── 2027-2028/aster.sqlite3
    ├── logs/
    └── backups/
    ```

    Note the current split: databases/logs in
    `%LOCALAPPDATA%\Aster\`, usernames in `%APPDATA%\ASTER\`, invoice
    files beside the executable, report CSVs in the process working
    directory's `exports\`.

-   [ ] Make the data directory configurable or derive it from the
    selected installation/data location; do not hard-code the developer
    machine path. Ensure the selected folder is writable; avoid
    assuming `C:\Program Files` is writable by a standard user.
-   [ ] Add a safe one-time migration/copy plan from
    `%LOCALAPPDATA%\Aster` for an existing installation, preserving
    original files until verification succeeds.
-   [ ] Ensure upgrades never overwrite user databases and run schema
    migrations instead (updater design constraint --- Phase 11).
-   [ ] Test launching from a different folder and on a clean Windows
    account.
-   [x] Tested database backup and restore (user-confirmed working
    very well); edge-case testing remains `[ ]` under §8.
-   [~] Startup recovery exists for database-open failures (error
    stage, "existing database was not replaced" message, text log);
    broader recovery drills remain.
-   [~] Account and business activity have separate logs. Diagnostic
    text log timestamps and rotation still need review.
-   [ ] Performance checks with realistic data volumes (several
    queries use `LIMIT 500/1000` guards --- verify intended limits).
-   [ ] Full regression test suite (currently 8 unit tests only).
-   [ ] Installer/package tested on a clean Windows environment ---
    **no installer configuration exists yet** (no WiX/NSIS/MSIX files,
    no CI/release config in the repo). This is a prerequisite for the
    App Updater's installer hand-off.
-   [ ] Versioning and upgrade/migration strategy (`0.1.0` today).
-   [ ] User documentation and recovery instructions (README/
    DEVELOPMENT.md predate most of the above).
-   [ ] Final acceptance testing with the business owner.

**Phase status:** Backup/restore done; packaging, installer, data-
location finalisation and release testing remain.

### Phase 11 --- Windows App Updater (next major milestone)

Selected crate: **`self_update`** --- recorded December 2026. **Not
implemented and not yet a dependency**: no updater module, no
`self_update` entry in `Cargo.toml`/`Cargo.lock`, no GitHub Release
configuration, and no installer artefact exists in the current tree
(verified by search + manifest inspection, 2026-12-11).

-   [ ] Verify `self_update` compatibility and final integration
    pattern for this stack (Rust edition 2024, GNU toolchain,
    eframe/egui 0.37 --- ported 2026-12-12) in a spike --- including how release checking/
    downloading relates to the required **Windows-installer hand-off**
    below. No silent in-place replacement of application files.
-   [ ] GitHub Releases as the update distribution source; stable
    release/version comparison against the running version (`0.1.0`).
-   [ ] Update-availability indicator beside the user's profile (the
    header `profile_button` in `workspace.rs`, which currently opens
    User Preferences and hard-codes "Administrator").
-   [ ] Profile/User Preferences entry: "Check for Updates" (exact
    placement beside the profile is a UI decision for implementation;
    no such entry exists today).
-   [ ] Release-notes display on update availability.
-   [ ] Download progress with cancellation/failure handling.
-   [ ] SHA-256 verification of downloaded update assets before any
    hand-off; reject mismatches.
-   [ ] Production updates use a **Windows installer**: the updater
    verifies the download and hands the installer to the user;
    installation and restart require explicit user confirmation.
-   [ ] Safety constraints: never modify, delete, or replace SQLite
    databases, invoice files, financial-year data, settings, or
    backups during update. Application files and user business data
    must remain separate --- note today's split (§Phase 10) when the
    installer/layout work is done, and preserve
    `<exe>/<YYYY-YY>/invoices/` and `invoice_templates/` beside the
    executable if that layout is kept.
-   [ ] Safe staging and failure handling: download to a staging/
    temp location, clean up partial downloads, handle "another ASTER
    instance is running", failed verification, and installer launch
    failure without touching the running application.
-   [ ] Prerequisites before updater work: commit the current working
    tree, agree a versioning scheme, create the installer packaging
    (Phase 10), and confirm the GitHub repository/release process.
-   [ ] Do not add `self_update` to `Cargo.toml` as part of
    documentation-only changes; its addition belongs to the Phase 11
    implementation task, after the compatibility spike.

**Phase status:** Planned --- the next major milestone, after the
§8 verification/commit steps.

## 8. Immediate Next Actions

1.  [ ] **Windows App Updater (`self_update`)** --- next major milestone
    (Phase 11), starting with the compatibility/installer-hand-off spike
    and its prerequisites (versioning, installer packaging, GitHub
    Releases process).
2.  [ ] Review the uncommitted working tree (Notification Centre,
    dashboard rewrite, document viewer, egui 0.37 port, Lucide migration
    and the 2026-12-12 fix batch), then run `cargo fmt --check`,
    `cargo test`, and `cargo run` against it (`cargo check` passed
    2026-12-12; 264 pre-existing warnings deliberately left, including
    184 deprecated `Id::new`); commit the milestone(s) with clear
    messages. `aster/docs/help.md` is currently gitignored by the
    `Docs/` rule in `.gitignore` --- add an exception or its clone will
    fail to compile (`include_str!` in `workspace.rs`).
3.  [ ] Decide the declared-but-unused dependencies (`egui-notify`,
    `regex`, `serde`/`serde_json`): remove them or wire them up
    (preferences persistence is the natural `serde` use). Also decide
    the fate of the uncalled `Database::dashboard_snapshot` API and
    the empty `invoice_export/amount_words.rs`.
4.  [ ] Runtime smoke/reconciliation pass: masters CRUD + restart
    persistence; purchase posting vs batches/movements; sales posting
    (GST split, discounts, rounding, free qty, received amount,
    insufficient/expired stock, rollback); invoice-register payments
    and history; stock filters/sorting/valuation; Accounts balances;
    Reports totals against hand-checked fixtures; backup/restore and
    FY delete/carry-forward on **test** databases only.
5.  [ ] Decide and implement persistent notifications for payment
    recording (currently toast-only), or explicitly accept toast-only.
6.  [ ] Decide supplier-payment recording (Phase 8 gap), stock
    movement history + audited adjustments (Phase 5), and
    purchase/sales returns & reversal rules (Phases 5--6).
7.  [ ] Persist System Settings/User Preferences across restarts.
8.  [ ] Packaging: final data-layout decision (Phase 10), Windows
    installer, clean-machine test (including the Excel-COM dependency
    for invoice PDFs), then Phase 11 updater on top of it.
9.  [ ] Update `README.md`/`DEVELOPMENT.md` (both still describe the
    pre-Accounts/Reports state) and this file after each milestone.

## 9. Definition of "Complete"

A screen is not considered complete merely because it renders. Mark a
feature complete only when:

-   It validates user input.
-   It persists data where required.
-   It reloads correctly after restarting the application.
-   It handles invalid input and database errors safely.
-   Its business rules have tests.
-   It has no fake success messages or nonfunctional controls.
-   Changes are reviewed, tested, and committed.
-   (Updater) It never touches user databases/invoices/settings/
    backups, verifies downloads (SHA-256), and installs/restarts only
    with explicit user confirmation.

------------------------------------------------------------------------

## Latest Working-Tree Update --- 2026-12-11 (Full Audit)

This read-only audit supersedes the current-status claims in the
earlier dated updates below (retained as history). Only this file was
modified; no build/test commands were run and no real business data was
touched.

### Confirmed from current source inspection

-   [x] All screens exist and are routed: Dashboard (DB-driven),
    Company Settings, Customers, Suppliers, Products, Purchase, Sales
    Invoice, Stock (filters **and** sorting), Invoices/payment register,
    Accounts, Reports (6 kinds), System Settings.
-   [x] Database: global schema v3 / year schema v10 migrations,
    transactional purchase/sales/payment posting in integer
    paise/milli-units, centralised GST state handling, FY
    create/delete/carry-forward, 7 unit tests (+1 PDF-viewer test).
-   [x] Invoice generation: XLSX template filling for CGST/SGST and
    IGST, Excel-COM PDF conversion on a background thread with
    staging/retry, in-app `hayro` PDF viewer with Win32 printing.
-   [x] Notification Centre: global-DB persistence with event-key
    dedupe, header bell + unread badge, animated popover, mark-read/
    mark-all-read, custom animated toasts; persistent events for sales
    and purchase posting created after commit with failure-isolation.
-   [x] Backup & restore implemented in `database.rs` + Settings
    (manifest-validated ZIP, safety backup before restore) ---
    **user-confirmed working very well**; FY deletion reuses it.
-   [x] Login hardening in source: first-run admin setup, Argon2,
    working `keyring`/Credential Manager remember-password with
    read-back verification.
-   [ ] **App Updater: not implemented.** No `self_update` dependency
    or updater code; recorded as the next major milestone (Phase 11)
    with GitHub Releases + installer hand-off design.

### Corrections to earlier tracker statements

-   Stock, Accounts, Reports and System Settings are **implemented**
    (the October "missing screens" claims are obsolete).
-   Invoice history, preview, print and PDF **exist** (Phases 6--7);
    the invoice register and PDF viewer supersede the old gaps.
-   Dashboard metrics are **database-backed**; tab lifecycle and stock
    sorting are implemented; `dirty` guards exist in master screens.
-   Backup/restore moved from "pending" to implemented +
    user-confirmed; FY deletion/carry-forward documented.
-   Declared-but-unused dependencies identified (`egui-notify`,
    `regex`, `serde`/`serde_json`); preferences are session-only.
-   Payment notifications are **toast-only** today --- no persistent
    payment notification exists in source (see §4.9).

### Genuinely still incomplete / unverified

-   [ ] Updater (Phase 11) and its prerequisites: committed working
    tree, installer packaging, final data layout, versioning scheme.
-   [ ] Build/test verification of the current dirty tree
    (`fmt/check/test/run/clippy` not run by this audit); broader
    runtime reconciliation and rollback testing; restore/FY edge cases.
-   [ ] Supplier payment recording; stock movement history/adjustments;
    purchase/sales returns and reversals; persistent preferences;
    roles/lockout/user administration; report print/PDF.
-   [ ] Clean-machine behaviour without Microsoft Excel (invoice PDFs)
    and with the final installer layout.

**Current overall assessment (2026-12-11):** ASTER is feature-complete
in source for its core scope --- masters, purchase and sales posting
with centralised GST, stock overview, invoice/payment register,
accounts browsing, six reports, system settings with database check
and user-confirmed backup/restore, Excel-template invoice documents
with an in-app PDF viewer/printer, and a persistent notification
centre with custom toasts. The live tree (HEAD `1cf3304`, 2026-12-08,
plus substantial uncommitted Notification Centre/dashboard work) has
**not** been re-verified by a build in this audit, automated coverage
is 8 unit tests, and packaging/installer/data-location finalisation
remain. The **next major milestone is the Windows App Updater using
the selected `self_update` crate** (GitHub Releases, SHA-256-verified
installer hand-off, user-confirmed install/restart, business data
untouched), preceded by committing and verifying the current tree.

------------------------------------------------------------------------

## Latest Working-Tree Update --- 2026-12-12 (egui 0.37 Port, Lucide Icons, Fix Batch)

A strictly scoped compatibility port from eframe/egui 0.33 to
**0.37.0** plus a user-reported fix batch. No architecture, workflow,
database schema, SQL, or business-logic changes were made; the
application was **not run** and no Git commands were run. `cargo check`
passes (exit 0); runtime/visual verification of the items below is
pending a user run (`[~]`).

### Dependency alignment

-   [x] `eframe`/`egui` pinned `=0.37.0`; `egui_commonmark = "=0.26.0"`;
    `egui_extras = "=0.37.0"` (svg); **`egui-lucide = "=0.2.0"` exactly**
    --- 0.2.10 was observed pulling egui/ecolor/emath/epaint 0.38 into
    the tree (duplicate `Color32` types) and was downgraded via
    `cargo update -p egui-lucide --precise 0.2.0`. `cargo tree -d`
    confirms a single 0.37.0 of each egui-ecosystem crate. Unrelated
    dependencies unchanged; `Cargo.lock` retained and updated.

### eframe/egui 0.37 API port (behaviour-preserving)

-   [x] `eframe::App`: old `update` split into `logic` (motion context,
    initial `layout_ready`/`set_stage`, pending-centering countdown,
    `ViewportCommand::center_on_screen`, repaint) and `ui` (unchanged
    stage match receiving the root `Ui`); no wrapper panel added.
-   [x] Screen entry points (`show_login`, `show_first_run_setup`,
    `show_year_and_date`, `show_main`, `show_error`) now take
    `&mut egui::Ui` and clone `ctx` locally for Context-only calls;
    screen `CentralPanel`s render with `.show(ui, …)`.
-   [x] Workspace panels migrated to the 0.37 `Panel` API
    (`Panel::top("main_header")`, `Panel::bottom("status_bar")`,
    `Panel::left("navigation")`, central last, order and properties
    preserved). Compiler-forced equivalent: `exact_height`/
    `exact_width` → `exact_size` (0.37 `Panel` has no exact-height/
    width builders).
-   [x] Exact API replacements: `output.state.offset()` (PDF viewer),
    `ctx.content_rect()` (notifications, workspace popover),
    `ctx.egui_wants_keyboard_input()` and `smooth_scroll_delta`
    (year/date), `TextEdit::frame(egui::Frame::NONE)` (customer/supplier
    search fields --- `Button::frame(false)` sites unchanged as they
    still compile), `ctx.style_of(Theme::Light)` (invoices dialog frame),
    `ctx.style_mut_of(Theme::Light, …)` (`theme.rs`), and
    `id_salt: impl Hash + Debug` (`theme.rs::refresh_button`).
-   [x] Lucide: Phosphor remnants already gone; every `LucideIcon` is
    converted with `.image()` before `ui.add`/`ui.put` (bell, header
    menu trigger/items, sidebar/tab icons via `draw_icon`, document
    viewer close); `Lucide::Building2` → `Lucide::Building` (Building2
    does not exist in egui-lucide 0.2.0; all other mapped variants
    verified present). `draw_icon` helper/callers unified on
    `&mut Ui` (incl. the tab-strip and module-intro call sites that
    previously passed a `Painter`). SVG loader registered exactly once.
-   [x] **Compile-verified:** `cargo check` exit 0. 264 warnings remain,
    all pre-existing and deliberately untouched per the port scope
    (184 deprecated `Id::new`, 4 deprecated
    `TextEdit::horizontal_align`, ~57 dead-code, few unused-var/import).
    One stale comment remains at `theme.rs:411` mentioning a Phosphor
    fallback (comment only; no code reference).
-   [~] Runtime/visual verification of the port (panels, tabs, dialogs,
    icons) pending user run.

### Fix batch (user-reported, 2026-12-12)

-   [x] **PDF viewer drag-pan restored:** egui 0.37 `ScrollArea` defaults
    drag-to-scroll to touch-only, which had removed mouse panning in the
    invoice PDF viewer ("View invoice"). Stage scroll area now sets
    `DragScroll::Always`; zoom/cursors unchanged. (Compile-verified;
    runtime drag check pending.)
-   [x] **Purchase Entry "create new product" dialog flicker fixed:**
    the anchored dialog flashed offset for one frame on open because its
    size was unknown to the anchor alignment. It now declares an accurate
    `default_size(560×520)` and its window frame fades in with the
    existing 0.18 s opacity animation.
-   [x] **Dashboard chart load delay removed:** the line/bar/payment
    chart draw-in animations (0.6--0.9 s, replayed on every dashboard
    reopen via the `data_born` clock reset) now render at full value
    immediately. KPI count-up animation unchanged.
-   [x] **Purchase Entry heading matched to Customer Master:** eyebrow
    11 px `label_family`, subtitle 12.5 px `MUTED`, 2 px vertical item
    spacing, 12 px gap after the heading (was 10.5 px strong eyebrow,
    12 px `FAINT` subtitle, 18 px trailing gap).
-   [x] **Toast redesign:** see §4.9 --- Lucide `CircleCheck`/`Info`/
    `TriangleAlert`/`CircleX` icons, white `theme::label(13.0)` text on a
    smooth gradient (green for success), replacing the low-contrast
    text-glyph design.

**Current overall assessment (2026-12-12):** the application compiles
on eframe/egui 0.37.0 with Lucide icons and a single resolved egui
dependency graph; all user-reported defects are fixed in source
([~] pending runtime confirmation). The working tree is ready to commit
--- including `aster/docs/help.md`, which is still gitignored by the
`Docs/` rule in `.gitignore` and must be excepted before committing
(or a clean clone fails the `include_str!` in `workspace.rs`). Next
milestones: commit, then full verification (`fmt/test/run/clippy`),
packaging (Phase 10), and the Phase 11 `self_update` App Updater.

### Follow-up fix batch --- 2026-12-12 (later same day, user-reported)

-   [x] **New-product dialog first-frame flicker fixed:** dialog uses
    `.title_bar(false)` with a custom title row as the first content
    inside `ui.scope()`: "Create product for this purchase" title plus a
    Lucide `X` icon (15pt, MUTED, 2.25 stroke) in a 28px click hitbox on
    the right via `Layout::right_to_left(Align::Center)`, with
    `PRIMARY_CONTAINER` hover tint and pointing-hand cursor. The X sets
    `cancel_clicked = true`, joining the existing Cancel button and
    Escape key on the existing cancellation path. `.open(&mut open)`
    retained; all form/layout/save/validation/database logic unchanged.
    The first frame renders at opacity ~0 so egui measures the complete
    content at its final size; the dialog then appears centred without a
    size pop. No height is estimated or hardcoded.
-   [x] **Login → Dashboard resize flicker fixed:** `set_stage(Stage::Main)`
    in `app.rs` inserts `aster_main_resize_guard` = 3 into temp egui
    memory (existing viewport commands unchanged). `show_main()` in
    `workspace.rs` reads `ctx.input(|i| i.viewport().inner_rect)` and,
    while the viewport is below `MAIN_MIN_SIZE` and the guard > 0,
    decrements the guard, paints `CANVAS` across `ui.max_rect()`,
    requests repaint, and returns before rendering the workspace. The
    guard is removed once the viewport reaches size or after three
    frames (mandatory fallback so a small display never stays blank).
    `MAIN_MIN_SIZE` made `pub(crate)` in `app.rs` and imported in
    `workspace.rs`.
-   [x] **Notification Centre popover redesigned (modernisation):** flat
    header (title + unread-count pill, quiet subtitle, "Mark all read" +
    Lucide-X icon close button), hairline separator, and flat list rows
    --- read rows lift `SURFACE → SURFACE_LOW` on hover, unread rows keep
    a soft `PRIMARY_CONTAINER` tint, per-item borders removed. Each row
    now has a tinted rounded icon chip with a Lucide icon by event type
    (sale/invoice `ReceiptText`, purchase `Package`, stock/expiry
    `TriangleAlert`, error `CircleX`, else `Bell`) instead of a plain
    dot; unread titles are strong with the dot right-aligned; empty
    state uses a Lucide `CircleCheck` chip instead of a "✓" glyph. All
    behaviours unchanged (240 ms open/close animation, outside-click and
    × close, per-item/all mark-read, hover easing, scroll list).
-   [x] **Header ⋮ app-menu dropdown restyled as a test of the same
    language:** "ASTER / Application" header block, full-width 38 px
    rows with purple-tint hover, icon column turning purple on hover,
    theme label text; About ASTER remains a disabled row. Behaviours
    unchanged (updates info toast, Help opens the document viewer).
-   [x] Toast gradient design **user-reviewed and approved** ("looks
    cool") --- no change.

------------------------------------------------------------------------

## Historical Updates (superseded current-status claims)

The sections below are retained for traceability. Statements that were
current when written (e.g. "Stock/Accounts/Reports not implemented",
"invoice print/PDF not confirmed", "backup/restore pending") are
superseded by the December 2026 audit above.

## Latest Update --- 2026-10-26

### Source reviewed

The uploaded `screens.zip` contains `screens/` modules for Company Settings, Customer Master, Supplier Master, Product Master, Purchase Entry, Sales Invoice, the workspace, sign-in, and year/date selection, plus the current `database.rs` and this progress file.

### Confirmed from source inspection (at the time)

-   [x] Company Settings uses year-scoped database load/save methods.
-   [x] Customer, supplier and product master screens are present and have corresponding database methods for their primary CRUD/status operations.
-   [x] Purchase schema and posting method cover purchase documents/items, batches, stock quantities and stock-movement entries.
-   [x] Sales invoice schema and posting method cover invoice/item snapshots, batch allocation and stock deduction, stock movements, and a received-payment record.
-   [x] Sales invoice screen contains a local Indian-date-to-ISO conversion helper.
-   [x] Workspace sidebar exposes Stock, Accounts, Reports and System Settings.
-   [ ] Dedicated Stock, Accounts, Reports and System Settings screens/APIs were not confirmed in that archive; these were the remaining primary screens (all since implemented).
-   [ ] Invoice history, print preview and PDF export were not confirmed implemented (all since implemented).

**Important:** The archive was reviewed and the progress tracker updated. Runtime compilation/tests were not run against the user's local working tree as part of that documentation update.

## Latest Working-Tree Update --- 2026-10-26 (Stock Screen and Filters)

Completes the stock overview work described in Phase 5: database-wired
product aggregation, batch detail panel, restored filters (All, Low
stock, Expiring in 90 days, Expired, Out of stock), and valuation
metrics. Column sorting, since added (Phase 5), movement history and
adjustments were still open at the time and movement/adjustment UI
remains open today.

## Latest Working-Tree Update --- 2026-11-02 (Accounts, Payment Register and Reports)

Accounts and Reports were implemented and the corrected Reports
implementation was confirmed working by the user, with report
categories Sales, Purchases, Stock, Receivables, Payments and GST/HSN;
FY/custom date filtering, quick ranges, search, sorting, pagination
and CSV export; stock expiry indicators and receivables ageing. Phase
8/9 above carry the current status and remaining reconciliation work.

## Latest Working-Tree Update --- 2026-11-02 (Financial Year Management)

Financial-year deletion with confirmation, current/last-year
protection, pre-deletion safety ZIP, archiving to `data/deleted`, and
registry cleanup were implemented (see §4.1). Backup-integrity and
recovery testing on test databases remains part of regression testing.

## Purchase Returns milestone — 23 December 2026

- [x] Financial-year schema v14: separately numbered purchase returns and immutable source-line links; transactional stock reduction and audited compensating reversal.
- [x] Transactions → Purchase returns: searchable posted invoices, paid/free quantities, current batch limits, date picker, reason/notes, review and explicit confirmation, return history and document detail. Shared theme typography, cards, segmented controls, semantic colors, and reduced-motion-aware page transitions.
- [x] GST credit amounts allocated cumulatively from the original stored taxable/CGST/SGST/IGST values using integer paise, with the final return reconciling exactly to the original amounts.
- [x] Supplier balances, payment allocations, ledger, purchase documents, prior-year carry-forward, purchase/GST reports and stock movement history include returns and reversals. Purchase report and dashboard monthly totals use the actual return/reversal date, rather than rewriting the original invoice.
- [x] Returns against already-paid invoices create supplier credit (negative balance); no fictitious cash refund is recorded. Existing payment allocations remain unchanged. Supplier credit offsets the net payable on later purchases.
- [x] Reversal requires a reason, a valid date and the latest active return per original item (preserves cumulative rounding). Historical carried-forward years are protected. Insufficient stock, stale previews, invalid quantities, out-of-year dates and date-order violations are rejected.
- [x] Fixture tests include partial/full return, exact credit, fully paid supplier credit, stale review, reversal, reconciliation and credit carry-forward. Headless form layout checked at 440 and 800 logical pixels; prior stock-adjustment viewport test also passes.
- [ ] Native Windows smoke test with an isolated test year / test data, review compact and dark-mode visuals and keyboard traversal. No live business transaction was posted during automated testing.
- [ ] Printable/exportable supplier return/debit-note PDF (on-screen immutable document detail exists); supplier cash-refund recovery workflow, cross-year returns against previous-year original invoices, and complete statutory GST filing validation remain future work.
- [ ] Next milestone: Sales Returns & Credit Notes, with analogous original-invoice linkage and explicit refund/credit handling.

## Sales Returns and Credit Notes — 24 December 2026

- Transactions > Sales returns shares the existing returns screen with separate state. The requested UI consistency pass remains deferred.
- FY schema v15 records numbered credit notes against original invoice lines and batches, including separate paid and free quantities. Original invoices and payments are preserved. Posting requires confirmation of resale eligibility in the UI.
- Customer balances, receipts, invoice register, ledger, carry-forward, stock history, dashboard and sales/GST reports account for active credits or dated credit and reversal events as appropriate. Credit notes use discounted line snapshots and proportional invoice rounding.
- Reversals require a reason and sufficient stock. Reverse newer notes for the same invoice first. Credits remain on account. No automatic cash refund.
- 27 tests passed with isolated data, including split batches, rollback, credit and reversal dates, negative dashboard totals, stale previews and compact/wide form layout.
- Pending: Windows visual walkthrough, non-saleable returns/quarantine, cash refund processing, prior-year invoice returns, printable credit-note export and statutory review. History currently shows the latest 200 records.

## Day Book and Cash Book — 24 December 2026

- Accounts & Reports > Day & cash book. The working date is the default. Previous/next day and the calendar stay inside the selected financial year.
- Day book includes posted sales, purchases, returns, linked reversals, customer receipts, supplier payments and cash vouchers. Document value is separate from actual money movement. Split receipt allocations are excluded when the header is counted.
- Cash book uses cash-mode movements only. Opening cash is unset until entered once for the FY. The closing cash balance carries forward when a new year is created. Other cash entries have a reason and actor, with compensating reversal entries. Correct customer and supplier payments at their source.
- Native egui_extras resizable register, Lucide toolbar, search, row selection, animated inspector and reduced-motion support. Ctrl+F searches, F5 reloads, arrows select rows and Enter toggles details. Search preserves full-day balances.
- Schema v16. All 29 automated tests passed including day totals, cash-only reconciliation, split receipt exclusion, reversal dates, carry-forward, and headless register sizing at 480, 980 and 1280 logical pixels.
- Remaining verification includes native Windows visual review, high-DPI and keyboard smoke tests. This register does not implement a bank reconciliation or physical cash-count workflow. The separate returns-screen design pass remains deferred.


## 24 December 2026 — Illustrated offline Help

- The three-dot menu beside notifications and F1 open context-sensitive Help. Stock tabs, party type and cash/day selection choose the relevant article.
- Six sections contain 25 task guides with examples, correction paths, limitations and 21 screenshots rendered from the actual egui screens with sample data. Search checks titles, aliases, captions and instructions. Screenshot preview supports fit and actual size. Compact screens use a topic picker.
- The guide is tracked at aster/docs/help.md. Earlier warnings about this file being ignored are obsolete. Include aster/docs/screens and the capture test source with the changes. See README for regeneration.
- Adjusted the resizable party column in both books so amount columns remain visible at desktop width.
- Headless verification covered article loading, screenshot decoding, sample searches, compact and desktop modal layouts and the full test suite. 31 passed. The opt-in screenshot generator passed separately. Native Windows keyboard, scaling and visual walkthrough remain pending.

## 24 December 2026 - Administrator sign-in and account activity

- Five consecutive failed password checks for the administrator trigger a 60-second lock, including incorrect current passwords during a password change. The lock survives restarts. Replacement passwords require at least 10 characters.
- Settings > Account activity > Load activity shows up to 50 recent account events in local time. Refresh with the same button. The global database stores these events, so restoring a backup also restores its account history.
- Global schema 4 upgrades existing accounts and staged older backups. Back up before upgrading. Older builds reject a newer global schema.
- Removed the unusable second-account link. ASTER will use one administrator for the current release. Staff accounts, user management screens and role-based permissions are deferred. Administrator recovery remains open.
- 33 automated tests passed, including lockout across database reopen and immediate sign-in after restoring a schema 3 archive. The screenshot generator was skipped. Native Windows walkthrough remains pending.

## 24 December 2026 - Business transaction audit log

- Accounts & reports > Audit log shows the selected year's transaction history, with search, inclusive transaction dates, module and action filters, 100 events per page, refresh, keyboard selection, changed fields and a read-only source summary. F1 opens the illustrated guide. Help now contains 26 articles and 22 screenshots.
- Financial-year schema 17 records purchases, sales, direct invoice receipts, customer receipts, supplier payments, both returns, stock adjustments, opening cash and cash vouchers. History begins at migration. SQLite triggers record changes in the source transaction. Existing documents are not backdated.
- Activity time is stored in UTC and shown in local time. Document dates are separate. Where a transaction lacks user information, Administrator is a role label. It does not establish who was at the computer.
- Scope is selected document fields. Master changes and individual line edits are outside this log. Receipt allocations are represented by their parent receipt. Invoice balance edits may also appear. The log is not a financial totals report.
- Back up before opening the new build. Restoring an older backup replaces later history. Database triggers prevent ordinary history updates and deletions but cannot prevent a database owner from replacing a file.
- Native Windows keyboard, display scaling and large-volume performance checks remain pending. Aging is deferred.

## 24 December 2026 - Payments & ledger workspace

- Accounts & Reports now has a dedicated Payments & ledger page. Customers and Suppliers each have history and ledger views. The selected party's balance stays visible above the form. A draft locks the party selector until posted or cancelled.
- Accounts keeps the profile, charts and document list. Open payments & ledger takes the selected party to the new page. The invoice register retains the existing single-invoice payment action. Invoice receipts are visible as read-only rows in the new page.
- The page reuses the existing posting, allocation, reversal and running balance logic. Accounts skips the extra history and ledger queries. The account and document queries no longer silently stop at 1,000 rows. Large-volume performance still needs a native check.
- The offline guide now has 29 articles with updated account, customer receipt, supplier payment, payment history and ledger screenshots. The screenshot generator accepts a comma-separated ASTER_HELP_ONLY selection.
- Headless checks cover draft protection when a customer and supplier have matching IDs, narrow and desktop layouts, allocation field widths and the illustrated guide. Native Windows high-DPI and keyboard walkthrough remains pending.

## 26 December 2026 - One customer receipt workflow

- Invoices > Record receipt opens Payments & ledger with the selected invoice only. A blank amount allows partial collection. Full fills the bill amount. Cancel to start a multi-bill receipt. Existing drafts are protected.
- New collections use the same reversible customer receipt path from both screens. Previously recorded direct invoice payments remain visible and read-only. No database migration was needed.
- Accounts distinguishes To collect, To pay and Credit balance. Day and cash books explain automatic settlement entries and reserve Other cash entry for separate movements. Updated Help and seven screenshots.
- 38 checks passed including screenshot capture and a test with same-name customers, two invoices, opening debt, a partial receipt, reversal, ledger, active invoice payments and cash book. Cargo check and formatting passed. Native Windows walkthrough remains pending.
