# Angebote & Auftragsbestätigungen (Stufe 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Angebote mit eigenem Nummernkreis, Status, Gültigkeit und PDF; Auftragsbestätigungen aus angenommenen Angeboten; „Rechnung erstellen“ übernimmt ein Angebot vollständig in einen Rechnungsentwurf.

**Architecture:** Eigene Tabellen `offers`, `offer_lines`, `order_confirmations` (Migration 005) und `invoices.offer_id`; neuer `OfferService` im Core. Das PDF nutzt dieselbe Typst-Pipeline: Angebot und AB werden in einen `InvoiceSnapshot` mit `document: DocumentType` übersetzt, sodass Design, Briefpapier und Vorlage wiederverwendet werden. Die Positionstabelle des Rechnungseditors wird als Komponente herausgelöst und vom Angebotseditor mitbenutzt. Stufen 2 (Teilabrechnung nach Positionen) und 3 (Abschläge/Schlussrechnung) bekommen eigene Pläne.

**Tech Stack:** Rust (rusqlite, rust_decimal, ts-rs, Typst), Tauri 2, Svelte 5 + ui-sdk, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-02-offers-design.md` (Abschnitte „Angebot“, „Auftragsbestätigung“, „Abrechnen → Ganz“, „Oberfläche“; Stufe 1)

## Global Constraints

- Fachlogik nur in `crates/billings-core`; Commands übersetzen nur; UI ruft nur `ui/src/lib/api/` (AGENTS.md). Vor ui-sdk-Arbeit ui-sdk-Skill und `ui/node_modules/@ui-sdk/svelte/docs/llms.txt` lesen.
- Angebote/ABs sind keine Rechnungen: sie erscheinen nie in `invoices().list()`, Umsätzen, offenen Beträgen, Projekt-Kennzahlen oder im Rechnungs-Nummernkreis.
- Keine E-Rechnung und keine Zahlungswege/QR auf Angebot und AB.
- Rechnungs-PDFs bleiben byte-gleich: `default_design_matches_legacy_layout_exactly` muss grün bleiben (neue Render-Felder nur serialisieren, wenn gesetzt).
- Neue Snapshot-/Line-Felder mit `#[serde(default)]`; alte Snapshots bleiben lesbar.
- Nummernkreise: Angebote `AN-{YYYY}-{NNNN}`, Auftragsbestätigungen `AB-{YYYY}-{NNNN}`; Gültigkeit Standard 30 Tage.
- Standardtext AB-Einleitung: „Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.“
- Texte und Fehlermeldungen deutsch; Feldfehler über `CoreError::invalid`.
- Checks je Task: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`; bei UI-Tasks `pnpm --filter ui check` und `pnpm --filter ui test`.

## Review Focus

1. Angebot existiert, Rechnungsliste/Umsatz/Projekt-Kennzahlen bleiben unverändert (Task 5, Test `offers_never_count_as_invoices`).
2. Bearbeiten eines angenommenen Angebots per manipuliertem Aufruf → abgelehnt, Snapshot unverändert (Task 2, Test `accepted_offer_is_frozen`).
3. Angebot nur mit Überschriften/Text/optionalen Positionen abschließen → klare Meldung statt Angebot über 0 € (Task 2, Test `finalize_needs_a_priced_item`).
4. Aus dem Angebot erstellte Rechnung wird storniert → Angebot ist wieder „angenommen“ und erneut abrechenbar (Task 5, Test `cancelled_invoice_reopens_offer`).
5. Kunde des Angebots wird später gelöscht (Soft-Delete) → Angebot und AB öffnen weiter (Task 1, Test `offer_of_deleted_customer_still_loads`).

---

## File Structure

Core (`crates/billings-core`):
- `src/db/sql/005_offers.sql` – Tabellen `offers`, `offer_lines`, `order_confirmations`; `invoices.offer_id`.
- `src/model/offer.rs` – Offer-Typen, `OfferState`, `OrderConfirmation`.
- `src/services/offer.rs` – Entwürfe, Lebenszyklus, Summen, PDF-Übersetzung, AB, „Rechnung erstellen“.
- Änderungen: `model/settings.rs`, `services/settings.rs`, `model/invoice.rs` (`DocumentType`, `valid_until`, `offer_number`, `Line.kind/optional`), `pdf/document.rs`, `pdf/invoice.typ`, `pdf/mod.rs`, `services/invoice.rs`, `services/mod.rs`, `model/mod.rs`, `db/mod.rs`.
- Tests: `tests/offers.rs`, `tests/offer_pdf.rs`, `tests/order_confirmations.rs`, `tests/offer_invoice.rs`.

Desktop: `apps/desktop/src-tauri/src/commands.rs`, `src/lib.rs`.

UI (`ui/src`):
- `components/LineItems.svelte` – herausgelöste Positionstabelle (Rechnung + Angebot).
- `routes/Offers.svelte`, `routes/OfferEditor.svelte`, `components/offer/AcceptDialog.svelte`, `components/offer/ConfirmationDialog.svelte`, `components/offer/OfferList.svelte`.
- Änderungen: `lib/api/client.ts`, `tauri.ts`, `fake.ts`, `lib/router.svelte.ts`, `App.svelte`, `components/TopNav.svelte`, `routes/Invoices.svelte`, `routes/InvoiceEditor.svelte`, `routes/CustomerDetail.svelte`, `routes/ProjectDetail.svelte`, `routes/Settings.svelte`.
- Tests: `routes/Offers.test.ts`, `routes/OfferEditor.test.ts`, Erweiterung `routes/Settings.test.ts`, `agent.test.ts`.

---

### Task 1: Schema, Einstellungen, Angebots-Entwürfe

**Files:** Create `005_offers.sql`, `model/offer.rs`, `services/offer.rs`, `tests/offers.rs`; Modify `db/mod.rs`, `model/mod.rs`, `services/mod.rs` (`Core::offers()`), `model/settings.rs`, `services/settings.rs`.

**Interfaces – Produces:**
- SQL: `offers(id PK, number TEXT UNIQUE, status TEXT NOT NULL, customer_id NOT NULL → customers, project_id → projects, offer_date, valid_until, title, intro_text, closing_text, snapshot TEXT, accepted_at, billing_mode TEXT, created_at, updated_at)`; `offer_lines(id PK, offer_id → offers ON DELETE CASCADE, position, kind TEXT NOT NULL, article_id, title, description, quantity, unit_code, unit_price, tax_rate, optional INTEGER NOT NULL DEFAULT 0, accepted INTEGER NOT NULL DEFAULT 1)`; `order_confirmations(id PK, offer_id NOT NULL → offers, number TEXT UNIQUE NOT NULL, date, intro_text, closing_text, snapshot TEXT NOT NULL, pdf_file, pdf_sha256, created_at)`; `ALTER TABLE invoices ADD COLUMN offer_id TEXT REFERENCES offers(id)`.
- Settings (serde-Defaults): `offer_number_format: String = "AN-{YYYY}-{NNNN}"`, `next_offer_number: u32 = 1`, `confirmation_number_format = "AB-{YYYY}-{NNNN}"`, `next_confirmation_number = 1`, `offer_valid_days: u32 = 30`, `offer_intro_text`, `offer_closing_text`, `confirmation_intro_text` (Standardtext aus Global Constraints). Validierung wie Projektnummern (Format mit `{N…}` Pflicht, Zähler ≥ 1; Feldnamen `offerNumberFormat`, `nextOfferNumber`, `confirmationNumberFormat`, `nextConfirmationNumber`; `offerValidDays` 1–365).
- `enum OfferLineKind { Item, Heading, Text }`; `struct OfferLineInput { kind, article_id: Option<Uuid>, title, description, quantity: Decimal, unit_code, unit_price: Decimal, tax_rate: Decimal, optional: bool }` (bei Heading/Text werden Menge/Preis ignoriert und als 0 gespeichert).
- `enum OfferStatus { Draft, Open, Accepted, Rejected }`; `struct OfferInput { customer_id, project_id: Option<Uuid>, offer_date, valid_until, title, intro_text, closing_text, lines: Vec<OfferLineInput>, expected_updated_at: Option<DateTime<Utc>> }` (`#[ts(optional)]`; abweichender Stand → Feld `updatedAt` „Das Angebot wurde inzwischen geändert – bitte neu laden“, wie bei Rechnungen).
- `struct OfferLine { id, position, + Input-Felder, accepted: bool, net: Decimal }`; `struct Offer { id, number: Option<String>, status, state: OfferState, customer_id, customer_name, project_id, project_name, offer_date, valid_until, title, intro_text, closing_text, lines, totals: Totals, accepted_at, invoice_ids: Vec<Uuid>, confirmations: Vec<OrderConfirmationSummary>, created_at, updated_at }` (`state` und `invoice_ids` in Task 2/5 befüllt; bis dahin `state` = aus `status` abgebildet, Listen leer).
- `OfferService`: `create_draft(customer_id, today) -> Offer` (Datum heute, gültig bis heute + `offer_valid_days`, Texte aus Einstellungen), `update_draft(id, OfferInput) -> Offer`, `get(id)`, `delete_draft(id)`.
- Summen: `compute_totals` über Positionen `kind == Item && !optional` (nach Annahme: `&& (!optional || accepted)`), mit Steuermodus des Kunden und Kleinunternehmer-Einstellung; `net` je Position (optionale Positionen bekommen ihren Netto ausgewiesen, zählen aber nicht).

- [ ] **Step 1: Tests** (`tests/offers.rs`): `create_draft_uses_settings` (gültig bis = Datum + 30, Einleitung aus Einstellungen, keine Nummer, Status Draft), `totals_skip_optional_and_text_lines` (Item 10×100, optional Item 5×100, Heading, Text → `net_total` 1000, Position 2 `net` 500), `update_validates` (unbekannter Steuersatz → Feld `lines.0.taxRate`; gültig bis vor Datum → `validUntil` „Gültig bis liegt vor dem Angebotsdatum“; Projekt eines anderen Kunden → `projectId` „Projekt gehört zu einem anderen Kunden“), `delete_only_drafts`, `stale_offer_save_is_rejected`, `offer_of_deleted_customer_still_loads`, `settings_number_ranges_validated` (Format ohne Laufnummer → `offerNumberFormat`; `offerValidDays` 0 → Fehler), `old_settings_get_offer_defaults`.
- [ ] **Step 2–4:** FAIL → implementieren (Muster: `InvoiceService` für Positionen/Summen, `ProjectService::next_number` für Nummernkreise) → grün.
- [ ] **Step 5: Commit** `feat(core): offer drafts with line kinds and optional items`

### Task 2: Lebenszyklus

**Files:** Modify `services/offer.rs`, `model/offer.rs`, `tests/offers.rs`.

**Interfaces – Produces:**
- `enum OfferState { Draft, Open, Expired, Accepted, Rejected, InBilling, Billed }` (abgeleitet: `Open` + `valid_until < today` → `Expired`; `InBilling`/`Billed` ab Task 5).
- `OfferService`: `finalize(id, today) -> Offer` (Nummer aus Nummernkreis, Status Open; Fehler `lines` „Das Angebot braucht mindestens eine Position mit Preis“, wenn kein nicht-optionales Item), `accept(id, accepted_optional: Vec<Uuid>, today) -> Offer` (setzt `accepted` der optionalen Positionen, friert Snapshot ein – JSON der `Offer` inkl. Kunde/Verkäufer wie `build_snapshot`, `accepted_at`), `reject(id)`, `reopen(id)` (Rejected → Open immer; Accepted → Open nur ohne AB und ohne Rechnung, sonst `status` „Angebot hat bereits eine Auftragsbestätigung oder Rechnung“), `duplicate(id, today) -> Offer` (neuer Entwurf, gleiche Positionen, `accepted` zurückgesetzt), `list(state: Option<OfferState>, customer_id: Option<Uuid>, project_id: Option<Uuid>, today) -> Vec<OfferSummary>` mit `OfferSummary { id, number, state, customer_id, customer_name, project_id, title, offer_date, valid_until, net_total, gross_total }`.
- `update_draft` erlaubt Draft und Open; Accepted/Rejected → `status` „Angenommene oder abgelehnte Angebote können nicht mehr geändert werden“. `get` liefert für Accepted den Inhalt aus dem Snapshot.
- [ ] **Step 1: Tests:** `finalize_assigns_numbers` (AN-JJJJ-0001, -0002; Zähler steigt), `finalize_needs_a_priced_item`, `open_offer_stays_editable_and_keeps_number`, `accept_with_optional_selection` (zwei optionale, eine gewählt → Summe enthält sie), `accepted_offer_is_frozen` (Update → Fehler; späteres Ändern des Katalogpreises/Kundennamens ändert `get` nicht), `expired_is_derived` (gültig bis gestern → Expired, heute → Open), `reject_and_reopen`, `duplicate_starts_fresh_draft`, `list_filters_state_customer_project`.
- [ ] **Step 2–4:** FAIL → implementieren → grün.
- [ ] **Step 5: Commit** `feat(core): offer lifecycle with numbers, acceptance and frozen content`

### Task 3: PDF für Angebot und AB

**Files:** Modify `model/invoice.rs`, `pdf/mod.rs`, `pdf/document.rs`, `pdf/invoice.typ`, `services/offer.rs`; Create `tests/offer_pdf.rs`.

**Interfaces – Produces:**
- `enum DocumentType { Invoice, Offer, OrderConfirmation }` (`#[serde(default)]` = Invoice) als `InvoiceSnapshot.document`; `InvoiceSnapshot.valid_until: Option<NaiveDate>`, `InvoiceSnapshot.offer_number: Option<String>`, `InvoiceSnapshot.offer_date: Option<NaiveDate>`; `Line.kind: OfferLineKind` (Default Item) und `Line.optional: bool` (Default false).
- `pub(crate) fn offer_snapshot(offer: &Offer, customer: &Customer, settings: &Settings, document: DocumentType, number: &str, date: NaiveDate, intro: &str, closing: &str) -> InvoiceSnapshot` in `services/offer.rs` (`e_invoice: None`, `payments: vec![]`, Design/Briefpapier/Logo wie bei Rechnungen via `attach_design`/`load_logo`).
- `OfferService::preview_svg(id) -> Vec<String>`, `preview_pdf(id) -> Vec<u8>` (Entwurf mit Wasserzeichen, sonst ohne).
- Render-Regeln (`document.rs`): Titel „Angebot {Nummer}“ / „Auftragsbestätigung {Nummer}“; Infoblock Angebot: „Angebotsnr.“, „Angebotsdatum“, „Gültig bis“, dann Kundennr./Referenzen/Projekt wie Rechnung (kein „Leistungszeitraum“); AB: „AB-Nr.“, „Datum“, „Zu Angebot {Nummer} vom {Datum}“; keine Zahlungstexte/QR; `RenderLine` erhält `kind` und `optional` (nur serialisiert, wenn ≠ Default). Typst: `heading` = fette Zeile über die ganze Breite ohne Pos.-Nr.; `text` = graue Zeile über die ganze Breite; `optional` = Position mit Zusatz „optional“ unter dem Titel und Gesamt in Klammern; Positionsnummern zählen nur Items.
- [ ] **Step 1: Tests:** `offer_pdf_has_title_and_valid_until` (Text enthält „Angebot AN-“, „Gültig bis“, kein „Leistungszeitraum“, kein „IBAN“), `optional_and_heading_render` („optional“, Überschrift ohne Positionsnummer), `offer_pdf_has_no_einvoice` (kein `factur-x.xml`), Legacy-Test `default_design_matches_legacy_layout_exactly` unverändert grün, `old_snapshot_without_document_loads`.
- [ ] **Step 2–4:** FAIL → implementieren → grün; ein Angebots-PDF besteht die PDF/A-Prüfung (Sample in `tests/zugferd.rs` als `offer.pdf`, Mustang validiert PDF/A).
- [ ] **Step 5: Commit** `feat(core): offer and order confirmation PDFs from the invoice template`

### Task 4: Auftragsbestätigungen

**Files:** Modify `services/offer.rs`, `model/offer.rs`; Create `tests/order_confirmations.rs`.

**Interfaces – Produces:**
- `struct OrderConfirmationInput { date: NaiveDate, intro_text: String, closing_text: String }`; `struct OrderConfirmation { id, offer_id, number, date, intro_text, closing_text, pdf_file, pdf_sha256, created_at }`; `OrderConfirmationSummary { id, number, date }`.
- `OfferService::confirm(offer_id, OrderConfirmationInput) -> OrderConfirmation` (nur Accepted, sonst `status` „Nur angenommene Angebote können bestätigt werden“; Nummer aus AB-Kreis; Platzhalter `{Nummer}`/`{Datum}` im Text ersetzt; Snapshot aus dem eingefrorenen Angebot mit beauftragten Positionen; PDF nach `confirmations/{Jahr}/{Nummer}.pdf` mit `write_durable` wie bei Rechnungen), `confirmations(offer_id) -> Vec<OrderConfirmation>`, `confirmation_pdf_path(id) -> PathBuf`.
- [ ] **Step 1: Tests:** `confirm_accepted_offer` (Nummer AB-JJJJ-0001, Datei existiert, SHA gesetzt, Text enthält Angebotsnummer und Datum), `confirm_requires_accepted`, `confirmation_is_frozen` (später neue AB → zweite Nummer, erste Datei unverändert), `confirmation_contains_only_ordered_lines` (nicht gewählte optionale Position fehlt im Snapshot), `reopen_blocked_after_confirmation`, `confirmation_pdf_title` (Text enthält „Auftragsbestätigung AB-“ und „Zu Angebot“).
- [ ] **Step 2–4:** FAIL → implementieren → grün.
- [ ] **Step 5: Commit** `feat(core): order confirmations with own number range`

### Task 5: Rechnung aus Angebot

**Files:** Modify `services/offer.rs`, `services/invoice.rs` (Spalte `offer_id`, `Invoice.offer_id`, `InvoiceSummary.offer_id`, Snapshot `offer_number`), `pdf/document.rs` (Infozeile „Angebot {Nummer}“ auf Rechnungen); Create `tests/offer_invoice.rs`.

**Interfaces – Produces:**
- `OfferService::create_invoice(offer_id, today) -> Invoice`: nur Accepted ohne laufende/gestellte Rechnung (sonst `status` „Zu diesem Angebot gibt es bereits eine Rechnung“); Rechnungsentwurf mit Kunde, Projekt (auch wenn abgeschlossen, über `assign_project(…, false)`), allen beauftragten Item-Positionen (Überschriften und Texte entfallen; *Ruling aus Plan: einfacher, Spec erlaubt „entfallen“*), `offer_id`; setzt `offers.billing_mode = 'full'`.
- `OfferState` Ableitung: es gibt eine nicht stornierte Rechnung mit `offer_id` im Entwurf → `InBilling`; gestellt/bezahlt → `Billed`; nur stornierte → wieder `Accepted`.
- [ ] **Step 1: Tests:** `create_invoice_copies_ordered_items` (Kunde, Projekt, Positionen, Summen gleich Angebot, `offer_id`), `state_follows_invoice` (Entwurf → InBilling, gestellt → Billed), `cancelled_invoice_reopens_offer`, `second_invoice_blocked`, `offers_never_count_as_invoices` (`invoices().list(None)` enthält nur die Rechnung; Projekt-Stats zählen nur die gestellte Rechnung, nicht das Angebot), `invoice_pdf_shows_offer_number`.
- [ ] **Step 2–4:** FAIL → implementieren → grün.
- [ ] **Step 5: Commit** `feat(core): create an invoice from an accepted offer`

### Task 6: Commands, API, Fake

**Files:** `commands.rs`, `lib.rs`, `ui/src/lib/api/client.ts`, `tauri.ts`, `fake.ts`.

**Interfaces – Produces (API):** `offersList(state?, customerId?, projectId?)`, `offersGet(id)`, `offersCreateDraft(customerId)`, `offersUpdateDraft(id, input)`, `offersDeleteDraft(id)`, `offersFinalize(id)`, `offersAccept(id, acceptedOptional: string[])`, `offersReject(id)`, `offersReopen(id)`, `offersDuplicate(id)`, `offersPreview(id): string[]`, `offersSavePdfAs(id)`, `offersConfirm(id, input)`, `offersConfirmations(id)`, `confirmationsOpenPdf(id)`, `offersCreateInvoice(id): Invoice`. Commands gleichnamig in snake_case; `today()` wie bestehend; PDF speichern/öffnen nach Muster `invoices_save_pdf_as`/`invoices_open_pdf`.
- Fake: Angebote in Map, Nummernvergabe wie Projekte, Zustände wie Core (vereinfacht, Kommentar „Testdouble“).
- [ ] **Step 1:** `cargo build -p billings-desktop`, `pnpm --filter ui check`. **Step 2: Commit** `feat(desktop): offer commands and API`

### Task 7: Positionstabelle herauslösen

**Files:** Create `ui/src/components/LineItems.svelte`; Modify `routes/InvoiceEditor.svelte`.

**Interfaces – Produces:** `LineItems` mit Props `lines: LineDraft[]` (bindable), `settings`, `products`, `readOnly`, `nets: Record<number,string>`, `errors`, `allowKinds?: boolean` (Überschrift/Text/optional nur für Angebote), `lockedLine?: (line) => boolean` (Stunden-Positionen); `LineDraft` bekommt `kind`, `optional`. Verhalten des Rechnungseditors bleibt identisch.
- [ ] **Step 1:** Alle bestehenden Editor-Tests (`Invoices.test.ts`, `EditorProjects.test.ts`, `TimeTracking.test.ts`, `EditorConflict.test.ts`) laufen vor dem Umbau grün – sie sind der Test für diesen Task.
- [ ] **Step 2:** Herauslösen; dieselben Tests grün, `pnpm --filter ui check` 0 Fehler.
- [ ] **Step 3: Commit** `refactor(ui): extract line items table from the invoice editor`

### Task 8: Angebots-Oberfläche

**Files:** Create `routes/Offers.svelte`, `routes/OfferEditor.svelte`, `components/offer/AcceptDialog.svelte`, `ConfirmationDialog.svelte`, `OfferList.svelte`; Modify `router.svelte.ts` (`#/offers`, `#/offers/<id>`), `App.svelte`, `TopNav.svelte` („Vorgänge“ matcht auch Angebote), `routes/Invoices.svelte` (Umschalter „Rechnungen | Angebote“ oben, verlinkt `#/invoices` / `#/offers`), `CustomerDetail.svelte` und `ProjectDetail.svelte` (Abschnitt „Angebote“ mit `OfferList` und „Neues Angebot“).

Inhalt:
- **Liste:** Tabelle „Angebote“ (Nummer, Kunde, Titel, Datum, gültig bis, Betrag netto, Status-Badge inkl. „abgelaufen“), Filter (SegmentedControl: Alle, Entwürfe, Offen, Angenommen, Abgelehnt, Abgerechnet), Button „Neues Angebot“ (Kundenauswahl-Dialog wie `NewInvoiceDialog`). *Ruling aus Plan: die Kopfzeilen-Schaltfläche bleibt „Neue Rechnung“; Angebote starten in Angebotsliste, Kunden- und Projektseite – vermeidet Bruch bestehender Abläufe.*
- **Editor:** wie Rechnungseditor mit `LineItems allowKinds`, Felder Datum, gültig bis, Titel, Projekt, Texte; Live-Vorschau über `offersPreview`; Autosave nacheinander mit Versionsschutz wie im Rechnungseditor (`expectedUpdatedAt` aus Task 1).
- **Aktionen je Zustand:** Entwurf: „Angebot abschließen“; Offen/Abgelaufen: „Angenommen…“ (AcceptDialog mit Checkboxen für optionale Positionen), „Abgelehnt“, Duplizieren, PDF speichern; Abgelehnt: „Wieder öffnen“; Angenommen: „Auftragsbestätigung…“ (ConfirmationDialog: Datum, Texte vorbelegt), „Rechnung erstellen“ (öffnet Rechnungsentwurf), „Zurück auf offen“ (wenn erlaubt); Abschnitt „Auftragsbestätigungen“ mit Nummer, Datum, „PDF öffnen“; Abschnitt „Rechnung“ mit Link.
- [ ] **Step 1: Tests** (`Offers.test.ts`, `OfferEditor.test.ts`): `creates an offer from the list`, `lists offers with expired badge`, `editor saves heading text and optional lines`, `finalize assigns a number`, `accept with optional selection`, `confirmation creates numbered document`, `create invoice opens editor with offer lines`, `customer page lists offers`, `switches between invoices and offers`; Agent-Test für Angebotsliste und -editor in `agent.test.ts`.
- [ ] **Step 2–4:** FAIL → implementieren → grün; Browser-Check (Liste, Editor mit Vorschau, Annahme-Dialog, AB, Rechnung erstellen).
- [ ] **Step 5: Commit** `feat(ui): offers list, editor, acceptance, confirmations`

### Task 9: Einstellungen

**Files:** `routes/Settings.svelte`, `routes/Settings.test.ts`.

- Tab „Nummernkreise“: Abschnitte „Angebote“ und „Auftragsbestätigungen“ (Format, nächste Nummer, Vorschau) nach Muster Projekte.
- Neuer Tab „Angebote“ (nach „Rechnung“): „Angebote gültig (Tage)“, Einleitungs- und Schlusstext Angebot, Einleitungstext Auftragsbestätigung mit Hinweis auf `{Nummer}`/`{Datum}`.
- [ ] **Step 1: Tests:** `offer number ranges are configurable`, `offer validity and texts are saved`.
- [ ] **Step 2–4:** FAIL → implementieren → grün.
- [ ] **Step 5: Commit** `feat(ui): offer settings and number ranges`

### Task 10: Doku und Beispieldaten

- README: Funktionszeile „📝 Angebote und Auftragsbestätigungen“, Fahrplan anpassen (Angebote erledigt; Teil-/Abschlagsrechnungen offen). Beispieldaten (`sample.ts`): zwei Angebote (offen, angenommen mit AB).
- [ ] **Step 1:** Ergänzen; alle Checks aus „Global Constraints“ grün. **Step 2: Commit** `docs: offers in README`
