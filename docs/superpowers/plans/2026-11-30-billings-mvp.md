# Billings MVP – Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eine lokale Desktop-App, mit der Julian am 2026-12-01 seine erste echte, GoBD-konforme Rechnung als PDF/A-3 stellt – inkl. Kunden, Firmeneinstellungen, Duplizieren und Bezahlt-Status.

**Architecture:** Alle Fachlogik (Berechnung, Nummernkreis, Festschreiben, SQLite, Typst-PDF) liegt in der Rust-Bibliothek `crates/billings-core` mit einer serialisierbaren Service-API. `apps/desktop/src-tauri` ist eine dünne Tauri-2-Hülle, die Commands 1:1 auf Services abbildet. Das Svelte-Frontend in `ui/` spricht nur über eine typisierte Client-Schnittstelle (`ui/src/lib/api/`), deren heutige Implementierung Tauri-`invoke` nutzt.

**Tech Stack:** Rust 1.100 · Tauri 2.13 · rusqlite 0.43 (bundled) · rust_decimal 1.43 · chrono · uuid (v7) · serde · ts-rs · typst 0.15 + typst-pdf 0.15 + typst-as-lib 0.18 · sha2 · Svelte 5 + TypeScript + Vite · `@ui-sdk/svelte` + `@ui-sdk/core` 0.1.0-beta.23 · Vitest + @testing-library/svelte · pnpm 10

**Spec:** `docs/superpowers/specs/2026-11-30-billings-design.md` – lies sie vor jedem Task; der Plan begründet sich aus ihr.

## Global Constraints

- Geldbeträge **nie** als Float, weder in Rust noch im Frontend. Rust: `rust_decimal::Decimal`; über die Leitung als String (`serde-with-str`); das Frontend rechnet nicht, es zeigt Summen aus Rust an.
- Rundung: `RoundingStrategy::MidpointAwayFromZero` auf 2 Stellen. Positionsnetto pro Zeile runden, Steuer **einmal pro Steuersatz** auf die Summe der Positionsnetti.
- Menge max. 3 Nachkommastellen, Einzelpreis max. 4 – Eingaben mit mehr Stellen werden abgelehnt (nicht gerundet).
- Primärschlüssel: UUIDv7 (`uuid::Uuid::now_v7()`), als TEXT gespeichert. Jede Tabelle hat `created_at`, `updated_at` (RFC 3339 UTC); Kunden/Leistungen zusätzlich `deleted_at` (Soft-Delete).
- Datum: `chrono::NaiveDate`, JSON-Format `YYYY-MM-DD`.
- Rechnungsnummern werden **nur** in `InvoiceService::issue` vergeben. Gestellte Rechnungen sind unveränderbar; jede Änderungs-API liefert für Nicht-Entwürfe `CoreError::NotDraft`.
- SQLite: `PRAGMA journal_mode=WAL`, `busy_timeout=5000`, `foreign_keys=ON`.
- `billings-core` hängt **nicht** von Tauri ab. Tauri-Commands enthalten keine Logik außer Argument-Mapping und Fehler→String.
- Das Frontend importiert `@tauri-apps/api` **nur** in `ui/src/lib/api/tauri.ts`.
- JSON-Feldnamen camelCase (`#[serde(rename_all = "camelCase")]`); TS-Typen werden mit ts-rs nach `ui/src/lib/api/generated/` exportiert, nicht von Hand geschrieben.
- PDF: PDF/A-3b, DIN 5008 Form B, Schrift **Source Sans 3** (OFL) eingebettet via `include_bytes!`.
- UI-Sprache Deutsch; Beträge `de-DE` mit `€`, Datum `TT.MM.JJJJ`.
- ui-sdk: Komponenten aus ihren Einzel-Entries importieren (`@ui-sdk/svelte/field`), `@layer ui-sdk;` oben im globalen Stylesheet, `@ui-sdk/core/web.css` als Grundlook, jedes Control benannt. Kein handgeschriebenes `role=` für Dinge, die ui-sdk liefert.
- Steuer-Hinweistexte (Standard, in Einstellungen änderbar):
  - §19: `Gemäß § 19 UStG wird keine Umsatzsteuer berechnet.`
  - Reverse Charge: `Steuerschuldnerschaft des Leistungsempfängers (Reverse Charge).`
  - Drittland: `Nicht im Inland steuerbare Leistung.`
- Einheiten (Standard): Stunde `HUR`, Tag `DAY`, Monat `MON`, Stück `H87`, Pauschale `LS`.
- Standard-Steuersätze: `19`, `7`, `0`. Standard-Nummernformat `{YYYY}-{NNNN}`, Jahres-Reset aus, Standard-Zahlungsziel 14 Tage.

## Review Focus

1. **Deutsche Zahleneingabe** (`1,5`, `1.234,50`, `95 €`) muss korrekt als Dezimal ankommen; `1.5` ebenfalls akzeptieren. → Test in Task 9 (`parseDecimalDe`).
2. **Doppelklick auf „Rechnung stellen“** darf nicht zwei Nummern verbrauchen. → Test in Task 7 (`issue_twice_fails_and_consumes_one_number`).
3. **PDF-Schreiben schlägt fehl** (Platte voll, keine Rechte) → keine Nummer verbraucht, Entwurf bleibt Entwurf. → Test in Task 7 (`issue_rolls_back_when_pdf_write_fails`).
4. **Kunde/Firma nach dem Stellen geändert** → gestellte Rechnung und Archiv-PDF bleiben unverändert. → Test in Task 7 (`snapshot_survives_customer_edit`).
5. **Lange Rechnungen und Sonderzeichen** (60 Positionen, „Müller & Söhne – Größe €“) → mehrseitiges PDF, keine fehlenden Glyphen. → Test in Task 6 (`renders_multipage_with_umlauts`).

---

## File Structure

```
Cargo.toml                                  # workspace: crates/billings-core, apps/desktop/src-tauri
package.json, pnpm-workspace.yaml           # workspace: ui, apps/desktop
crates/billings-core/
  Cargo.toml
  assets/fonts/SourceSans3-{Regular,Semibold,It}.otf
  src/lib.rs                                # pub mod …; pub use services
  src/error.rs                              # CoreError
  src/money.rs                              # Decimal-Helfer, Validierung Nachkommastellen
  src/tax.rs                                # TaxMode, TaxCategory, effective rate
  src/calc.rs                               # compute_totals
  src/numbering.rs                          # format_number, validate_pattern
  src/period.rs                             # shift_period, shift_date
  src/model/{mod,settings,customer,article,invoice}.rs
  src/db/{mod,migrations}.rs + src/db/sql/001_init.sql
  src/repo/{settings,customer,article,invoice}.rs
  src/services/{mod,settings,customer,article,invoice}.rs
  src/pdf/{mod,document}.rs + src/pdf/invoice.typ
  tests/*.rs                                # Integrationstests je Service
apps/desktop/
  package.json                              # @tauri-apps/cli
  src-tauri/{Cargo.toml,tauri.conf.json,build.rs,capabilities/default.json}
  src-tauri/src/{main.rs,state.rs,commands.rs,backup.rs}
ui/
  package.json, vite.config.ts, tsconfig.json, index.html
  src/main.ts, src/app.css, src/App.svelte
  src/lib/api/{client.ts,tauri.ts,fake.ts,generated/*.ts}
  src/lib/router.svelte.ts
  src/lib/format.ts                         # formatMoney, formatDate, parseDecimalDe
  src/routes/{Invoices,InvoiceEditor,Customers,CustomerForm,Articles,Settings}.svelte
  src/components/{Sidebar,PdfPreview,LineItemsTable,StatusBadge}.svelte
  src/**/*.test.ts
```

---

### Task 0: Systemvoraussetzungen (Julian, einmalig)

Tauri braucht unter Ubuntu 26.04 die WebKitGTK-Entwicklerpakete; sie fehlen aktuell (`webkit2gtk-4.1` nicht gefunden). Das braucht `sudo` – **Julian führt das aus**, der Agent nicht.

- [ ] **Step 1:** `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
- [ ] **Step 2:** Prüfen: `pkg-config --modversion webkit2gtk-4.1` → gibt eine Version aus.

---

### Task 1: Workspace-Gerüst

**Files:** alle Manifeste aus der File Structure; `crates/billings-core/src/lib.rs`, `apps/desktop/src-tauri/src/main.rs`, `ui/src/{main.ts,App.svelte,app.css}`, `.gitignore` (`target/`, `node_modules/`, `dist/`).

**Interfaces:**
- Produces: `billings_core::version() -> &'static str` (Smoke-Test); Tauri-Command `app_version`; `pnpm dev` startet die App mit Vite auf Port 1420.

- [ ] **Step 1:** Rust-Workspace mit `crates/billings-core` (lib, Deps aus dem Tech Stack; `rusqlite` mit Feature `bundled`, `rust_decimal` mit `serde-with-str`, `uuid` mit `v7,serde`, `chrono` mit `serde`, `ts-rs` mit `chrono-impl,uuid-impl,serde-compat`) und `apps/desktop/src-tauri` (Tauri 2, `tauri-plugin-opener`, `tauri-plugin-dialog`, Dep auf `billings-core`). `identifier`: `pro.julian.billings`, `productName`: `Billings`, `frontendDist`: `../../../ui/dist`, `devUrl`: `http://localhost:1420`, `beforeDevCommand`: `pnpm --filter ui dev`, `beforeBuildCommand`: `pnpm --filter ui build`.
- [ ] **Step 2:** pnpm-Paketnamen: `ui` (für `ui/`) und `desktop` (für `apps/desktop/`, enthält `@tauri-apps/cli` und Script `"tauri": "tauri"`). `ui/`: Vite + Svelte 5 + TS (kein SvelteKit), `@ui-sdk/svelte` + `@ui-sdk/core`, `@lucide/svelte` für Icons, Vitest + jsdom + `@testing-library/svelte`, `svelte-check`. `app.css` beginnt mit `@layer ui-sdk;`; `main.ts` importiert `@ui-sdk/core/web.css`. `AGENTS.md` im Repo-Root mit dem Hinweis aus dem ui-sdk-Quick-Start (Docs unter `node_modules/@ui-sdk/svelte/docs/llms.txt` lesen).
- [ ] **Step 3:** Smoke-Test `crates/billings-core/tests/smoke.rs`: `assert!(!billings_core::version().is_empty())`.
- [ ] **Step 4:** Verifizieren: `cargo test -p billings-core` PASS; `cargo build -p billings-desktop` OK; `pnpm --filter ui check` 0 errors; `pnpm --filter ui test` PASS (ein Platzhaltertest rendert `App`).
- [ ] **Step 5:** Commit `chore: scaffold workspace (core, tauri shell, svelte ui)`.

---

### Task 2: Geld, Steuer, Berechnung

**Files:** Create `src/{error,money,tax,calc}.rs`; Test `tests/calc.rs`.

**Interfaces:**
- Produces:
  - `enum CoreError` (thiserror, Serialize als `{ code, message }`): `NotFound`, `NotDraft`, `Validation(Vec<ValidationIssue>)`, `Db(String)`, `Pdf(String)`, `Io(String)`. `struct ValidationIssue { field: String, message: String }`.
  - `fn validate_scale(value: Decimal, max_scale: u32, field: &str) -> Result<(), CoreError>`
  - `enum TaxMode { Domestic, EuReverseCharge, ThirdCountry }` (serde camelCase)
  - `enum TaxCategory { S, Z, AE, O, E }` (EN 16931 Codes)
  - `fn tax_category(rate: Decimal, mode: TaxMode, small_business: bool) -> TaxCategory` – `small_business`→`E`; `EuReverseCharge`→`AE`; `ThirdCountry`→`O`; sonst `rate > 0`→`S`, `0`→`Z`.
  - `fn effective_rate(rate: Decimal, mode: TaxMode, small_business: bool) -> Decimal` – 0 außer bei `Domestic && !small_business`.
  - `struct LineCalcInput { quantity: Decimal, unit_price: Decimal, tax_rate: Decimal }`
  - `struct TaxGroup { category: TaxCategory, rate: Decimal, net: Decimal, tax: Decimal }`
  - `struct Totals { line_nets: Vec<Decimal>, groups: Vec<TaxGroup>, net_total: Decimal, tax_total: Decimal, gross_total: Decimal }`
  - `fn compute_totals(lines: &[LineCalcInput], mode: TaxMode, small_business: bool) -> Totals` – Gruppen nach (Kategorie, effektiver Satz), sortiert nach Satz absteigend.

- [ ] **Step 1: Failing tests** in `tests/calc.rs`:
  - `line_net_rounds_half_up`: qty `1.5` × `95.00` → line_net `142.50`; qty `0.333` × `10.0050` → `3.33`.
  - `tax_rounded_once_per_rate`: zwei Zeilen je `1` × `10.03` @19 → groups `[{S, 19, 20.06, 3.81}]` (nicht 3.82), gross `23.87`.
  - `mixed_rates_two_groups`: `1×100@19`, `1×50@7` → groups `[{S,19,100.00,19.00},{S,7,50.00,3.50}]`, gross `172.50`.
  - `reverse_charge_zero_tax`: `1×100@19`, mode `EuReverseCharge` → groups `[{AE,0,100.00,0.00}]`, gross `100.00`.
  - `third_country_category_o` und `small_business_category_e` analog.
  - `validate_scale_rejects`: `validate_scale(dec!(1.2345), 3, "quantity")` → `Err(Validation)` mit field `quantity`.
- [ ] **Step 2:** `cargo test -p billings-core --test calc` → FAIL (nicht kompiliert).
- [ ] **Step 3:** Implementieren wie in Interfaces.
- [ ] **Step 4:** `cargo test -p billings-core --test calc` → PASS.
- [ ] **Step 5:** Commit `feat(core): decimal totals with per-rate tax rounding and EN16931 categories`.

---

### Task 3: Nummernformat und Zeitraum-Verschiebung

**Files:** Create `src/numbering.rs`, `src/period.rs`; Test `tests/numbering.rs`, `tests/period.rs`.

**Interfaces:**
- Produces:
  - `fn validate_pattern(pattern: &str) -> Result<(), CoreError>` – genau ein `{N…}`-Token Pflicht; unbekannte `{…}`-Tokens → Fehler; alles andere ist Literal.
  - `fn format_number(pattern: &str, seq: u32, date: NaiveDate) -> Result<String, CoreError>` – Tokens `{YYYY}`, `{YY}`, `{MM}`, `{N+}` (Breite = Anzahl N, längere Zahlen werden nicht abgeschnitten).
  - `struct Period { from: NaiveDate, to: NaiveDate }`
  - `fn shift_period(p: Period) -> Period`, `fn shift_date(d: NaiveDate) -> NaiveDate`

- [ ] **Step 1: Failing tests:**
  - `format_number("{YYYY}-{NNNN}", 43, 2026-12-01)` = `"2026-0043"`; `("RE-{YY}{MM}-{NNN}", 7, 2027-01-05)` = `"RE-2701-007"`; `("{NN}", 123, …)` = `"123"`.
  - `validate_pattern("{YYYY}")` Err; `("{YYYY}-{NNNN}-{NN}")` Err; `("{FOO}-{NN}")` Err.
  - `shift_period(2026-11-01..2026-11-30)` = `2026-12-01..2026-12-31`; `(2026-02-01..2026-02-28)` = `2026-03-01..2026-03-31`; `(2026-01-15..2026-02-14)` = `2026-02-15..2026-03-14`; `(2026-01-31..2026-02-27)` = `2026-02-28..2026-03-27`.
  - `shift_date(2027-01-31)` = `2027-02-28`; `shift_date(2028-01-31)` = `2028-02-29`.
- [ ] **Step 2:** Tests laufen → FAIL.
- [ ] **Step 3:** Implementieren. Voller Kalendermonat = `from.day()==1 && to == letzter Tag von from.month` → nächster voller Monat; sonst beide mit `checked_add_months(Months::new(1))` (klemmt auf Monatsende).
- [ ] **Step 4:** Tests → PASS.
- [ ] **Step 5:** Commit `feat(core): invoice number patterns and monthly period shifting`.

---

### Task 4: Modelle, SQLite, Einstellungen und Kunden

**Files:** Create `src/model/*`, `src/db/*`, `src/db/sql/001_init.sql`, `src/repo/{settings,customer}.rs`, `src/services/{mod,settings,customer}.rs`; Test `tests/customers.rs`, `tests/settings.rs`.

**Interfaces:**
- Produces:
  - `struct Core { conn: Mutex<rusqlite::Connection>, data_dir: PathBuf }` mit `Core::open(data_dir: &Path) -> Result<Core, CoreError>` (legt `data_dir/billings.sqlite3`, `data_dir/invoices/` an, migriert über `PRAGMA user_version`) und `Core::open_in_memory(data_dir: &Path)` für Tests. Services als Methoden-Gruppen: `core.settings()`, `core.customers()`, `core.articles()`, `core.invoices()` – jeweils kurzlebige Structs, die `&Core` halten.
  - `struct Settings { company: Company, bank: BankAccount, small_business: bool, tax_rates: Vec<Decimal>, units: Vec<Unit>, notes: TaxNotes, number_format: String, yearly_reset: bool, default_payment_days: u32, intro_text: String, closing_text: String, logo_file: Option<String> }`
    - `Company { name, owner_name, legal_form, street, postal_code, city, country, phone, email, website, tax_number, vat_id, register_court, register_number, managing_directors }` (alle `String`, leer = nicht gesetzt; `country` ISO-3166-1 alpha-2, Standard `DE`)
    - `BankAccount { account_holder, iban, bic, bank_name }`; `Unit { code, label }`; `TaxNotes { small_business, reverse_charge, third_country }`
  - `SettingsService::get() -> Settings` (Standardwerte aus Global Constraints, wenn leer), `::save(Settings) -> Result<Settings>` (validiert `number_format` mit `validate_pattern`), `::set_logo(source: &Path) -> Result<Settings>` (kopiert nach `data_dir/logo.<ext>`, nur png/jpg/svg), `::sequence() -> NumberSequence`, `::set_next_number(n: u32)`.
  - `struct NumberSequence { next_number: u32, year: Option<i32> }` – eigene Tabelle `number_sequence` (eine Zeile).
  - `struct Customer { id: Uuid, customer_number, company_name, contact_name, street, postal_code, city, country, email, vat_id, leitweg_id, note: String; tax_mode: TaxMode, payment_days: Option<u32>, created_at, updated_at: DateTime<Utc> }` und `CustomerInput` (ohne id/Zeitstempel).
  - `CustomerService::list(query: Option<String>) -> Vec<Customer>` (ohne gelöschte, sortiert nach Anzeigename, Suche in Firmenname/Kontakt/Kundennummer, case-insensitive), `::get(id)`, `::create(CustomerInput)`, `::update(id, CustomerInput)`, `::delete(id)` (Soft-Delete).
  - Validierung `CustomerInput`: `company_name` oder `contact_name` nicht leer; `street`, `postal_code`, `city`, `country` Pflicht; `tax_mode == EuReverseCharge` ⇒ `vat_id` Pflicht.
  - Settings werden als eine JSON-Zeile gespeichert (`settings(id=1, data TEXT)`), Kunden als normale Tabelle.
  - Alle Modell-Structs: `#[derive(Serialize, Deserialize, TS)] #[ts(export, export_to = "../../ui/src/lib/api/generated/")]`.

- [ ] **Step 1: Failing tests:**
  - `settings_defaults`: frischer Core → `tax_rates == [19,7,0]`, `number_format == "{YYYY}-{NNNN}"`, `units.len()==5`, `default_payment_days==14`.
  - `settings_rejects_bad_pattern`: `save` mit `"{YYYY}"` → `Validation`.
  - `customer_crud_and_search`: create „ACME GmbH“ und „Wladimir Petrov“ → `list(Some("wlad"))` liefert nur Wladimir; update ändert `city`; delete → `list(None)` ohne ihn, `get` liefert weiterhin (für Snapshots/Duplikate).
  - `customer_reverse_charge_requires_vat_id` → `Validation` mit field `vatId`.
  - `open_sets_wal`: `Core::open(tmpdir)` → `PRAGMA journal_mode` == `wal`.
- [ ] **Step 2:** → FAIL.
- [ ] **Step 3:** Implementieren. Schema in `001_init.sql` legt **alle** MVP-Tabellen an (`settings`, `number_sequence`, `customers`, `articles`, `invoices`, `invoice_lines`), damit Tasks 5–7 und 10 keine Migration brauchen. `invoices.number` mit `UNIQUE`. `invoice_lines.invoice_id` `ON DELETE CASCADE`.
- [ ] **Step 4:** `cargo test -p billings-core` → PASS; `cargo test -p billings-core export_bindings` erzeugt TS-Dateien in `ui/src/lib/api/generated/`.
- [ ] **Step 5:** Commit `feat(core): sqlite store, settings and customers`.

---

### Task 5: Rechnungsentwürfe und Duplizieren

**Files:** Create `src/model/invoice.rs`, `src/repo/invoice.rs`, `src/services/invoice.rs`; Test `tests/invoice_drafts.rs`.

**Interfaces:**
- Consumes: `compute_totals`, `shift_period`, `shift_date`, `CustomerService::get`, `SettingsService::get`.
- Produces:
  - `enum InvoiceStatus { Draft, Issued, Paid, Cancelled }`; `enum InvoiceKind { Invoice, Cancellation }`
  - `enum ServiceTime { Period { from: NaiveDate, to: NaiveDate }, Date { date: NaiveDate } }` (serde tag `"type"`)
  - `struct LineInput { article_id: Option<Uuid>, title: String, description: String, quantity: Decimal, unit_code: String, unit_price: Decimal, tax_rate: Decimal }`
  - `struct DraftInput { customer_id: Uuid, invoice_date: NaiveDate, service_time: ServiceTime, payment_days: u32, buyer_reference: String, order_reference: String, intro_text: String, closing_text: String, lines: Vec<LineInput> }`
  - `struct Line { id: Uuid, position: u32, …LineInput-Felder, net: Decimal }`
  - `struct Invoice { id, status, kind, number: Option<String>, cancels_id: Option<Uuid>, cancelled_by_id: Option<Uuid>, customer_id, invoice_date, service_time, payment_days, due_date: NaiveDate, buyer_reference, order_reference, intro_text, closing_text, lines: Vec<Line>, totals: Totals, customer_name: String, snapshot: Option<InvoiceSnapshot>, pdf_file: Option<String>, pdf_sha256: Option<String>, issued_at: Option<DateTime<Utc>>, paid_on: Option<NaiveDate>, created_at, updated_at }` – `totals` für Entwürfe live aus Kunde+Einstellungen berechnet, für gestellte aus dem Snapshot.
  - `struct InvoiceSummary { id, status, kind, number, customer_name, invoice_date, gross_total: Decimal, due_date, paid_on }`
  - `InvoiceService::list(status: Option<InvoiceStatus>) -> Vec<InvoiceSummary>` (Entwürfe zuerst, dann nach Nummer absteigend), `::get(id)`, `::create_draft(customer_id: Uuid, today: NaiveDate) -> Invoice` (Leistungszeitraum = voller Vormonat von `today`, Zahlungsziel = Kunde oder Standard, Texte aus Einstellungen, keine Zeilen), `::update_draft(id, DraftInput) -> Invoice` (validiert Skalen per `validate_scale`; `NotDraft` sonst), `::delete_draft(id)`, `::duplicate(id, today) -> Invoice`.
  - `duplicate`: neue ID, Status Draft, `invoice_date = today`, `service_time` per `shift_period`/`shift_date`, Zeilen kopiert (neue IDs), `payment_days` = aktueller Kundenwert bzw. Standard; Texte/Referenzen kopiert. Erlaubt für jeden Status; nur Stornorechnungen (`kind=Cancellation`) lassen sich nicht duplizieren (→ `Validation`).

- [ ] **Step 1: Failing tests:**
  - `create_draft_defaults`: `today=2026-12-01` → `service_time == Period{2026-11-01, 2026-11-30}`, `number == None`, `payment_days == 14`.
  - `update_draft_computes_totals`: Zeile `1 × 1000.00 @19` bei Inlandskunde → `totals.gross_total == 1190.00`.
  - `update_draft_rejects_too_many_decimals`: qty `1.2345` → `Validation`.
  - `duplicate_shifts_month`: Entwurf mit Period `2026-11-01..2026-11-30` → Duplikat `2026-12-01..2026-12-31`, gleiche Zeilen, `invoice_date == today`, andere ID.
  - `customer_tax_mode_changes_draft_totals`: Kunde auf `EuReverseCharge` umstellen → Entwurf zeigt `tax_total == 0`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** → PASS (+ TS-Export erneuern).
- [ ] **Step 5:** Commit `feat(core): invoice drafts and duplication`.

---

### Task 6: PDF mit Typst (PDF/A-3b, DIN 5008)

**Files:** Create `src/pdf/{mod,document}.rs`, `src/pdf/invoice.typ`, `assets/fonts/*`; Test `tests/pdf.rs`.

**Interfaces:**
- Produces:
  - `struct InvoiceSnapshot { seller: Company, bank: BankAccount, small_business: bool, buyer: Customer, number: String, kind: InvoiceKind, cancels_number: Option<String>, invoice_date, service_time, due_date, buyer_reference, order_reference, intro_text, closing_text, lines: Vec<Line>, unit_labels: BTreeMap<String,String>, totals: Totals, tax_note: Option<String>, currency: String }` – das ist **die** maßgebliche Datenbasis für PDF und (Phase 2) ZUGFeRD.
  - `fn build_snapshot(inv: &Invoice, customer: &Customer, settings: &Settings, number: &str, cancels_number: Option<&str>) -> InvoiceSnapshot` – setzt `tax_note` aus `settings.notes` je nach small_business/Steuermodus.
  - `fn render_pdf(snap: &InvoiceSnapshot, logo: Option<(&[u8], &str)>, draft: bool) -> Result<Vec<u8>, CoreError>` – `draft=true` druckt Wasserzeichen „ENTWURF“ und als Nummer „—“; Ausgabe immer PDF/A-3b (`typst_pdf::PdfOptions` mit `PdfStandards::new(&[PdfStandard::A_3b])`).
  - `InvoiceService::preview_pdf(id) -> Vec<u8>` – für Entwürfe mit Snapshot aus aktuellen Daten und `draft=true`; für gestellte Rechnungen die archivierte Datei.
- Template: `invoice.typ` liest die Daten als JSON aus einer virtuellen Datei `data.json` (über typst-as-lib eingespeist, Beträge als Strings – Formatierung `de-DE` passiert in Rust vor der Übergabe, das Template rechnet nicht). Layout laut Spec-Abschnitt „PDF-Layout“: A4, Anschriftenfeld DIN 5008 Form B (links 25 mm, oben 45 mm, 85×45 mm, Rücksendezeile 5 mm über dem Feld), Infoblock rechts, Falzmarken bei 105 mm und 210 mm, Lochmarke bei 148,5 mm, Positionstabelle mit wiederholtem Kopf, Steuersatz-Spalte nur bei >1 Satz, Fußzeile dreispaltig, „Seite x von y“ nur bei >1 Seite.
- Fonts: Source Sans 3 Regular/Semibold/Italic aus dem offiziellen Release von github.com/adobe-fonts/source-sans (OFL-Lizenzdatei mit ablegen).

- [ ] **Step 1: Failing tests** (Text-Extraktion mit dev-dependency `pdf-extract`):
  - `renders_pdfa3_with_core_fields`: Snapshot mit Nummer `2026-0043`, Kunde „ACME GmbH“, 1 Zeile → Bytes beginnen mit `%PDF`, XMP enthält `pdfaid:part>3` (bzw. `pdfaid:part="3"`), extrahierter Text enthält `2026-0043`, `ACME GmbH`, `1.190,00`, `USt 19 % auf 1.000,00`.
  - `reverse_charge_note_and_vat_ids`: Snapshot Reverse Charge → Text enthält den Hinweistext, Verkäufer- **und** Käufer-USt-IdNr.
  - `renders_multipage_with_umlauts` (Review Focus 5): 60 Zeilen, Kunde „Müller & Söhne – Größe €“ → Text enthält den Namen unverändert und `Seite 2 von`.
  - `draft_has_watermark`: `draft=true` → Text enthält `ENTWURF`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** → PASS.
- [ ] **Step 5:** Manuell: Beispiel-PDF nach `target/sample-invoice.pdf` schreiben (Test mit `#[ignore]`, `cargo test -- --ignored write_sample`) und ansehen; falls `verapdf` installiert ist, `verapdf --flavour 3b target/sample-invoice.pdf` → compliant. Nicht blockierend, wenn nicht installiert – im Report erwähnen.
- [ ] **Step 6:** Commit `feat(core): DIN 5008 invoice PDF/A-3b via typst`.

---

### Task 7: Festschreiben, Bezahlt, Storno

**Files:** Modify `src/services/invoice.rs`, `src/repo/invoice.rs`; Test `tests/invoice_issue.rs`.

**Interfaces:**
- Consumes: `build_snapshot`, `render_pdf`, `format_number`, `NumberSequence`.
- Produces:
  - `struct IssueCheck { issues: Vec<ValidationIssue>, invoice_date_in_past: bool, earlier_than_last_issued: Option<NaiveDate> }`
  - `InvoiceService::issue_check(id, today) -> IssueCheck` – Pflichtangaben: Firmenname, Anschrift, `tax_number` oder `vat_id`, IBAN; mind. eine Zeile, jede mit Titel und Menge ≠ 0; Kundenanschrift vollständig; bei Reverse Charge eigene **und** Kunden-USt-IdNr.
  - `InvoiceService::issue(id, today) -> Invoice` – in **einer** SQLite-Transaktion: Status prüfen (`NotDraft`), `issue_check` ohne Issues (sonst `Validation`), Nummer aus Sequenz (bei `yearly_reset` und anderem Jahr als `sequence.year` → Laufnummer 1), Snapshot bauen, PDF rendern, PDF nach `data_dir/invoices/<YYYY>/<nummer>.pdf` schreiben (erst `.tmp`, dann `rename`), SHA-256 speichern, Status `Issued`, `issued_at`, Sequenz erhöhen, **dann** commit. Schlägt irgendwas fehl → Rollback und vorher geschriebene Datei löschen.
  - `::mark_paid(id, paid_on: NaiveDate)` (nur `Issued` → `Paid`), `::mark_unpaid(id)` (`Paid` → `Issued`).
  - `::cancel(id, today) -> Invoice` – nur `Issued`/`Paid`; erzeugt `kind=Cancellation` mit negierten Mengen, `cancels_id`, Betreff „Stornorechnung … zu Rechnung …“, wird sofort per gleicher Logik festgeschrieben (eigene Nummer); Original → `Cancelled`, `cancelled_by_id` gesetzt. Alles eine Transaktion.
  - Pfad-Konvention: `Invoice.pdf_file` ist relativ zu `data_dir`.

- [ ] **Step 1: Failing tests:**
  - `issue_assigns_number_and_locks`: Sequenz `next=43`, Datum `2026-12-01` → Nummer `2026-0043`, Datei existiert, `pdf_sha256` == SHA-256 der Datei, Sequenz `44`; `update_draft` danach → `NotDraft`.
  - `issue_twice_fails_and_consumes_one_number` (Review Focus 2): zweites `issue` → `NotDraft`, Sequenz bleibt `44`.
  - `issue_rolls_back_when_pdf_write_fails` (Review Focus 3): `data_dir/invoices` read-only machen (`#[cfg(unix)]`) → `Err(Io)`, Rechnung noch `Draft`, `number == None`, Sequenz unverändert.
  - `snapshot_survives_customer_edit` (Review Focus 4): nach `issue` Kundenadresse und Firmennamen ändern → `get(id).snapshot.buyer.city` alt, PDF-Hash unverändert, `preview_pdf` liefert die Archivdatei byte-gleich.
  - `issue_blocks_missing_mandatory_fields`: ohne Steuernummer und USt-IdNr. → `Validation` mit field `company.taxNumber`.
  - `yearly_reset`: `yearly_reset=true`, Sequenz `{next: 57, year: 2026}`, Rechnung `2027-01-02` → `2027-0001`.
  - `issue_check_warns_earlier_date`: letzte gestellte `2026-12-05`, Entwurf `2026-12-03` → `earlier_than_last_issued == Some(2026-12-05)`, `issue` trotzdem erlaubt.
  - `cancel_creates_negative_cancellation`: Storno von 1.190,00 → neue Rechnung `kind=Cancellation`, `gross_total == -1190.00`, eigene Nummer, Original `Cancelled`.
  - `paid_roundtrip`: `mark_paid` → `Paid`, `mark_unpaid` → `Issued`; `mark_paid` auf Draft → `Validation`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** → PASS.
- [ ] **Step 5:** Commit `feat(core): issue invoices atomically, paid status and cancellations`.

---

### Task 8: Tauri-Hülle

**Files:** Create `apps/desktop/src-tauri/src/{state,commands,backup}.rs`, Modify `main.rs`, `capabilities/default.json`.

**Interfaces:**
- Consumes: alle Services aus Tasks 4–7.
- Produces (Tauri-Commands, Argumente camelCase, Fehler als serialisierter `CoreError`): `settings_get`, `settings_save(settings)`, `settings_set_logo(path)`, `sequence_get`, `sequence_set_next(next)`, `customers_list(query?)`, `customers_get(id)`, `customers_create(input)`, `customers_update(id, input)`, `customers_delete(id)`, `invoices_list(status?)`, `invoices_get(id)`, `invoices_create_draft(customerId)`, `invoices_update_draft(id, input)`, `invoices_delete_draft(id)`, `invoices_duplicate(id)`, `invoices_preview_pdf(id) -> base64 String`, `invoices_issue_check(id)`, `invoices_issue(id)`, `invoices_mark_paid(id, paidOn)`, `invoices_mark_unpaid(id)`, `invoices_cancel(id)`, `invoices_open_pdf(id)` (öffnet Archivdatei mit System-Viewer via opener-Plugin), `app_open_data_dir`. `today` ist immer `chrono::Local::now().date_naive()` – nur hier, nie im Frontend.
  - `backup::rotate(data_dir)`: beim Start `billings.sqlite3` per SQLite-`VACUUM INTO` nach `data_dir/backups/billings-<YYYY-MM-DD>.sqlite3` (wenn für heute noch keins existiert), die neuesten 14 behalten.
  - Datenordner: `app.path().app_data_dir()`.

- [ ] **Step 1: Failing test** `backup::tests::keeps_14_newest`: 16 Dateien mit Daten anlegen → nach `rotate` 14 übrig, die zwei ältesten weg.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren (Backup + Commands + State `Core` als `tauri::State`). **Step 4:** `cargo test -p billings-desktop` PASS; `cargo build -p billings-desktop` OK.
- [ ] **Step 5:** Commit `feat(desktop): tauri commands and daily backups`.

---

### Task 9: UI-Fundament – API-Client, Router, Layout, Formatierung

**Files:** Create `ui/src/lib/api/{client,tauri,fake}.ts`, `ui/src/lib/router.svelte.ts`, `ui/src/lib/format.ts`, `ui/src/components/{Sidebar,StatusBadge}.svelte`, Modify `App.svelte`; Tests `ui/src/lib/format.test.ts`, `ui/src/App.test.ts`.

**Interfaces:**
- Consumes: generierte Typen aus `ui/src/lib/api/generated/`.
- Produces:
  - `interface BillingsApi` in `client.ts` mit je einer Methode pro Tauri-Command aus Task 8 (gleiche Namen in camelCase, z. B. `invoicesIssue(id: string): Promise<Invoice>`); `class ApiError { code: string; message: string; issues: ValidationIssue[] }`.
  - `createTauriApi(): BillingsApi` (`tauri.ts`, einzige Stelle mit `@tauri-apps/api`), `createFakeApi(seed?): BillingsApi` (`fake.ts`, In-Memory für UI-Tests).
  - `setApi(api)` / `useApi()` über Svelte-Context; `main.ts` setzt die Tauri-Variante.
  - Router: Hash-Routen `#/invoices`, `#/invoices/:id`, `#/customers`, `#/customers/:id`, `#/customers/new`, `#/articles`, `#/settings`; `route` als `$state`, `navigate(path)`.
  - `formatMoney(s: string): string` → `"1.190,00 €"`; `formatDate(s: string): string` → `"01.12.2026"`; `parseDecimalDe(input: string): string | null`.
  - Sidebar mit Einträgen Rechnungen, Kunden, Leistungen, Einstellungen (Links, aktive Seite `aria-current="page"`).
- [ ] **Step 1: Failing tests** (`format.test.ts`, Review Focus 1): `parseDecimalDe("1,5")==="1.5"`, `("1.234,50")==="1234.50"`, `("95 €")==="95"`, `("1.5")==="1.5"`, `("-0,5")==="-0.5"`, `("abc")===null`, `("")===null`; `formatMoney("-1190.00")==="-1.190,00 €"` (Leerzeichen als NBSP erlaubt). `App.test.ts`: mit Fake-API rendern, Klick auf „Kunden“ zeigt Überschrift „Kunden“.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** `pnpm --filter ui test` PASS, `pnpm --filter ui check` 0 errors.
- [ ] **Step 5:** Commit `feat(ui): api client, router, layout and german formatting`.

---

### Task 10: Einstellungen-Seite

**Files:** Create `ui/src/routes/Settings.svelte`; Test `Settings.test.ts`.

- Abschnitte (ui-sdk `Tabs`): **Firma** (alle `Company`-Felder), **Bank**, **Steuer** (Schalter §19 via `Switch`, Steuersätze, Hinweistexte via `Textarea`), **Rechnung** (Nummernformat mit Live-Beispiel „Nächste Nummer: 2026-0043“, nächste Nummer via `NumberInput`, Jahres-Reset `Switch`, Zahlungsziel, Einleitungs-/Schlusstext, Logo über `tauri-plugin-dialog`-Dateiauswahl → `settingsSetLogo`), **Daten** (Button „Datenordner öffnen“). Felder mit `Field`/`FieldLabel`/`FieldError`; Fehler aus `ApiError.issues` am passenden Feld. Speichern-Button pro Seite; Erfolg als ui-sdk `Toast`.
- [ ] **Step 1: Failing tests:** Fake-API; Feld „Steuernummer“ ausfüllen + „Speichern“ → `settingsSave` mit `company.taxNumber` aufgerufen; Nummernformat `{YYYY}` → Fehler am Feld „Nummernformat“ sichtbar; Beispielnummer zeigt `2026-0043` bei Sequenz 43.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** → PASS.
- [ ] **Step 5:** Commit `feat(ui): settings page`.

---

### Task 11: Kunden-Seiten

**Files:** Create `ui/src/routes/{Customers,CustomerForm}.svelte`; Tests.

- Liste mit Suchfeld (`Input`, `aria-label="Kunden suchen"`) und Tabelle (Name, Ort, Steuermodus); „Neuer Kunde“. Formular: alle `CustomerInput`-Felder; Steuermodus als ui-sdk `Select` mit Labels „Inland“, „EU-Unternehmen (Reverse Charge)“, „Drittland“; Land als `Select` (mind. DE, AT, CH, alle EU-Länder, GB, US; Anzeigename deutsch); Löschen mit `AlertDialog` („Kunde löschen? Bestehende Rechnungen bleiben unverändert.“).
- [ ] **Step 1: Failing tests:** neuen Kunden anlegen → erscheint in Liste; Steuermodus „EU-Unternehmen“ ohne USt-IdNr. speichern → Fehler am Feld „USt-IdNr.“; Suche „wlad“ filtert.
- [ ] **Step 2–4:** FAIL → implementieren → PASS.
- [ ] **Step 5:** Commit `feat(ui): customers`.

---

### Task 12: Rechnungen – Liste, Editor, Vorschau, Stellen

**Files:** Create `ui/src/routes/{Invoices,InvoiceEditor}.svelte`, `ui/src/components/{LineItemsTable,PdfPreview}.svelte`; Tests.

- **Liste:** Spalten Nr. (Entwurf: „Entwurf“), Kunde, Datum, Betrag brutto, Status (`StatusBadge`: Entwurf/Gestellt/Bezahlt/Storniert/überfällig, wenn `Issued` und `due_date < heute`). Filter per `SegmentedControl` (Alle, Entwürfe, Offen, Bezahlt). Zeilenaktionen per ui-sdk `Menu`: Öffnen, Duplizieren, PDF öffnen, Als bezahlt markieren (Datum via `DatePicker`, Standard heute), Stornieren (`AlertDialog`). „Neue Rechnung“ → `Dialog` mit Kunden-`Combobox` → `invoicesCreateDraft` → Editor.
- **Editor** (zweispaltig): links Formular – Kunde (`Combobox`), Rechnungsdatum (`DatePicker`), Leistung als Zeitraum oder Einzeldatum (`SegmentedControl` + `DatePicker`), Zahlungsziel Tage, Käuferreferenz, Bestellnummer, Einleitungs-/Schlusstext, `LineItemsTable` (Zeilen hinzufügen/entfernen/verschieben; Titel, Beschreibung, Menge, Einheit-`Select`, Einzelpreis, Steuersatz-`Select`; Zahlen via `parseDecimalDe`); Summenblock aus `invoice.totals`. Rechts `PdfPreview` (PDF aus `invoicesPreviewPdf` als Blob-URL in `<iframe title="Rechnungsvorschau">`).
- **Speichern:** Autosave 600 ms nach letzter Änderung → `invoicesUpdateDraft`; danach Vorschau neu laden. Status „Gespeichert“/„Speichert…“ sichtbar.
- **Rechnung stellen:** Button → `invoicesIssueCheck`; bei `issues` Liste im `AlertDialog` mit Links zu Einstellungen/Kunde; bei `invoiceDateInPast` Angebot „Datum auf heute setzen“; bei `earlierThanLastIssued` Warnung; Bestätigen → `invoicesIssue` → Editor wird schreibgeschützt (alle Felder `disabled`), Buttons „PDF öffnen“, „Duplizieren“, „Als bezahlt markieren“, „Stornieren“.
- Fallback laut Spec, falls die Zeit drängt: Vorschau nur per Button „Vorschau erzeugen“ statt nach jedem Autosave.
- [ ] **Step 1: Failing tests** (Fake-API): Zeile `1,5` × `95,00` eingeben → nach Autosave zeigt Summe `169,58 €` (142,50 + 27,08); „Rechnung stellen“ mit fehlender Steuernummer → Dialog nennt „Steuernummer oder USt-IdNr.“; erfolgreich stellen → Eingabefeld „Menge“ ist disabled; „Duplizieren“ in der Liste navigiert zu neuem Entwurf.
- [ ] **Step 2–4:** FAIL → implementieren → PASS.
- [ ] **Step 5:** Commit `feat(ui): invoice list, editor with live preview and issuing`.

---

### Task 13: Leistungsliste (darf laut Spec einen Tag später kommen)

**Files:** Create `src/model/article.rs`, `src/repo/article.rs`, `src/services/article.rs`, Commands `articles_*`, `ui/src/routes/Articles.svelte`; Tests `tests/articles.rs`, `Articles.test.ts`.

**Interfaces:**
- Produces: `struct Article { id, title, description, unit_code, unit_price: Decimal, tax_rate: Decimal, created_at, updated_at }`, `ArticleInput`; `ArticleService::{list, get, create, update, delete}` (Soft-Delete); API `articlesList/Get/Create/Update/Delete`.
- In `LineItemsTable`: „Aus Leistungen hinzufügen“ (`Combobox`) übernimmt Titel, Beschreibung, Einheit, Preis, Satz und setzt `article_id`; Werte bleiben in der Zeile editierbar.
- [ ] **Step 1: Failing tests:** Rust CRUD + Soft-Delete; UI: Leistung „Entwicklung, Stunde, 95, 19“ anlegen → im Editor auswählen → Zeile mit `95,00` und 19 % erscheint.
- [ ] **Step 2–4:** FAIL → implementieren → PASS.
- [ ] **Step 5:** Commit `feat: articles catalog`.

---

### Task 14: Agent-Bedienbarkeit und Abnahme

**Files:** Create `ui/src/agent.test.ts`.

- [ ] **Step 1:** Nach `node_modules/@ui-sdk/svelte/docs/agents.md` und dem ui-sdk-Skill-Leitfaden „agent-ready“ den Agent-Test schreiben: alle Controls der Seiten Einstellungen, Kunde, Rechnungseditor haben einen zugänglichen Namen; der Flow „Kunde anlegen → Rechnung anlegen → Zeile → stellen“ ist nur über Rollen/Namen bedienbar.
- [ ] **Step 2:** `pnpm --filter ui test` PASS; `pnpm --filter ui check` 0 errors; `cargo test --workspace` PASS; `cargo clippy --workspace -- -D warnings` sauber.
- [ ] **Step 3:** Kontrast im echten Fenster prüfen (`pnpm --filter desktop tauri dev`): Text ≥ 4.5:1, Ränder/Fokus ≥ 3:1.
- [ ] **Step 4:** Release-Build Linux: `pnpm --filter desktop tauri build --bundles deb,appimage` → Artefakte unter `target/release/bundle/`.
- [ ] **Step 5: Abnahme mit Julian (Ziel 01.12.):** Einstellungen ausfüllen, nächste Nummer an Billing anschließen, Kunde Wladimir anlegen, Rechnung Dezember schreiben, stellen, PDF prüfen; dann duplizieren → Leistungszeitraum Januar 2027.
- [ ] **Step 6:** Commit `test(ui): agent-ready checks` und Tag `v0.1.0`.
