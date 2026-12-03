# Angebote Stufe 3 – Abschlags- und Schlussrechnungen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ein angenommenes Angebot in Abschlägen abrechnen (nach Zahlungsplan oder frei) und mit einer Schlussrechnung abschließen. Die Schlussrechnung zieht bezahlte Abschläge samt Steuer ab (§ 14 Abs. 5 S. 2 UStG). E-Rechnung, PDF und Kennzahlen stimmen, nichts wird doppelt gezählt.

**Architecture:**
- **Zwei neue Rechnungsarten:** `InvoiceKind::Installment` und `InvoiceKind::Final` in `invoices`, mit dem gemeinsamen Rechnungs-Nummernkreis und denselben GoBD-Regeln.
- **Neuer Abrechnungsmodus** `BillingMode::Installments`. Die Zuordnung zum Angebot läuft über das bestehende `claim_for_offer`.
- **Zahlungsplan:** liegt als JSON am Angebot und wird mit der Annahme eingefroren.
- **Abzüge der Schlussrechnung:**
  - Im Entwurf werden sie beim Laden aus den bezahlten Abschlägen berechnet.
  - Beim Stellen werden sie als `deductions` in den Snapshot eingefroren.
- **Zahlbetrag:** `amount_due = gross_total − Σ Abzüge brutto` steuert Zahlungstext, QR, BT-115 und alle Kennzahlen.

**Tech Stack:** Rust (rusqlite, rust_decimal, ts-rs, Typst), Tauri 2, Svelte 5 + ui-sdk, Vitest, KoSIT/Mustang über `scripts/validate-einvoice.sh`.

**Spec:** `docs/superpowers/specs/2026-12-02-offers-design.md`. Maßgeblich sind die Abschnitte „B – Abschläge mit Schlussrechnung“, „Kennzahlen ohne Doppelzählung“, „Oberfläche“ und Stufe 3.

## Global Constraints

- **Architektur:**
  - Fachlogik nur in `crates/billings-core`.
  - Commands übersetzen nur.
  - Die UI ruft nur `ui/src/lib/api/` (AGENTS.md).
  - Vor ui-sdk-Arbeit den ui-sdk-Skill und `ui/node_modules/@ui-sdk/svelte/docs/llms.txt` lesen.
- **Abschlagsrechnung:**
  - Je Steuersatz der beauftragten Angebotspositionen eine Position „Abschlag {n} gemäß Angebot {Nummer} ({Prozent} %)“.
  - Nettobetrag anteilig nach den Netto-Anteilen der Steuersätze, auf Cent gerundet. Die Rundungsdifferenz geht auf den größten Satz.
  - Hinweis im Einleitungstext: „Abschlag zu Angebot {Nummer}; die Endabrechnung erfolgt mit der Schlussrechnung.“
  - Im PDF steht beim Leistungszeitraum „Leistungszeitraum (geplant)“.
- **Schlussrechnung:**
  - Sie enthält alle beauftragten Positionen mit vollen Beträgen und voller USt.
  - Darunter steht „Abzüglich Abschläge“: jede **bezahlte** Abschlagsrechnung mit Nummer, Datum, Zahlungsdatum, Netto, USt je Satz und Brutto.
  - Zahlbetrag = Brutto gesamt − Summe Brutto der Abschläge. Fälligkeit, Zahlungswege und QR beziehen sich auf den Zahlbetrag.
- **Schlussrechnung erst möglich, wenn:** kein Abschlag mehr Entwurf und keiner mehr offen ist. Sonst Meldung mit Nummern; Abhilfe ist „als bezahlt markieren oder stornieren“. Das wird beim Anlegen **und** beim Stellen geprüft.
- **Gesperrte Vorgänge:**
  - Abschlag stornieren, solange eine nicht stornierte Schlussrechnung existiert: „Erst die Schlussrechnung stornieren“.
  - „Als unbezahlt markieren“ eines Abschlags, der in einer gestellten Schlussrechnung abgezogen ist.
- **Storno der Schlussrechnung:** spiegelt alles, Positionen und Abzüge negativ, Zahlbetrag = −Restbetrag. Danach ist wieder eine neue Schlussrechnung möglich.
- **Kennzahlen:**
  - Bei der Schlussrechnung zählt nur der Restbetrag: Netto gesamt − Netto Abzüge, Brutto = Zahlbetrag. Abschläge zählen mit ihrem eigenen Betrag.
  - `InvoiceSummary.gross_total` der Schlussrechnung = Zahlbetrag.
  - Stunden aus `HUR`-Positionen der Schlussrechnung zählen voll; Abschläge haben keine Stunden.
- **E-Rechnung:**
  - Schlussrechnung: TypeCode 380, `TotalPrepaidAmount` (BT-113) = Summe Brutto der Abzüge, `DuePayableAmount` (BT-115) = Zahlbetrag. Je Abzug ein `InvoiceReferencedDocument` mit Nummer (BT-25) und Datum (BT-26).
  - Abschlag: TypeCode-Kandidat 326, das letzte Wort hat der Validator (Task 5).
  - Alles muss gegen KoSIT (XRechnung) und Mustang (ZUGFeRD) gültig sein.
- **Rechnungs-PDFs byte-gleich:** `default_design_matches_legacy_layout_exactly` bleibt grün. Neue `RenderData`-Felder werden nur serialisiert, wenn gesetzt; neue Typst-Blöcke erzeugen für normale Rechnungen nichts.
- **Snapshot-Kompatibilität:** neue Snapshot- und Modellfelder mit `#[serde(default)]`; `InvoiceKind::parse` kennt die neuen Werte `installment` und `final`.
- **Sprache:** Texte und Fehlermeldungen deutsch, Feldfehler über `CoreError::invalid`.
- **Checks je Task:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all --check`
  - bei UI-Tasks zusätzlich `pnpm --filter ui check` und `pnpm --filter ui test`
  - bei Task 5 zusätzlich `EINVOICE_TOOLS=/home/juliankoehn/workbox/github.com/juliankoehn/billings/.superpowers/validators scripts/validate-einvoice.sh`

## Review Focus

1. **Angebot mit 19 %- und 7 %-Positionen, drei Abschläge (30/30/40 %) und Schlussrechnung:** Summe der Abschläge = Angebotsnetto auf den Cent genau, Restbetrag der Schlussrechnung = 0,00 €, keine Cent-Drift. Test: Task 2 `installment_split_by_tax_rate_rounds_to_largest`, Task 3 `installments_and_final_sum_to_offer_volume`.
2. **Bezahlter Abschlag nach Stellen der Schlussrechnung „unbezahlt“ markiert:** gesperrt, die Schlussrechnung bleibt unverändert. Test: Task 3 `deducted_installment_cannot_be_marked_unpaid`.
3. **Schlussrechnung storniert:** Das Angebot ist wieder offen für eine neue Schlussrechnung, Abschläge lassen sich wieder stornieren, Kennzahlen gehen auf die Abschläge zurück. Test: Task 3 `cancelled_final_reopens_offer`, Task 6 `final_storno_metrics_return_to_installments`.
4. **Kleinunternehmer- und Reverse-Charge-Kunde:** Abschlag und Schlussrechnung mit Steuerkategorie E bzw. AE und 0 € USt, E-Rechnung gültig. Test: Task 5, Samples `installment-reverse-charge-xrechnung.xml` und `final-small-business-xrechnung.xml` im Validator-Lauf.
5. **Alle Abschläge storniert, dann Schlussrechnung:** verhält sich wie eine normale Rechnung, also kein Abzugsblock, BT-113 = 0 bzw. weggelassen, Zahlbetrag = Brutto. Test: Task 3 `final_without_paid_installments_has_no_deductions`.

---

## File Structure

**Core** (`crates/billings-core`):
- Neu:
  - `src/db/sql/007_installments.sql`: `offers.payment_plan TEXT NOT NULL DEFAULT '[]'`
  - `src/services/installment.rs`: Abschläge, Schlussrechnung, Abzüge, Sperren
  - Tests: `tests/installments.rs`, `tests/final_invoice.rs`, `tests/installment_metrics.rs`
- Geändert:
  - `db/mod.rs`
  - `model/invoice.rs`: `InvoiceKind`, `Deduction`, `Invoice.deductions/amount_due`, Snapshot-Felder
  - `model/offer.rs`: `BillingMode::Installments`, `PaymentPlanItem`, `InstallmentInput`, Offer-Felder
  - `services/offer.rs`: Zahlungsplan in Input, Validierung und Snapshot; Status; `claim_for_offer`
  - `services/invoice.rs`: Laden der Abzüge, `list`, `duplicate`
  - `services/issue.rs`: Stellen-Prüfung, Storno-Spiegel und -Sperre, `mark_unpaid`-Sperre
  - `services/project.rs`: Kennzahlen
  - `pdf/mod.rs`: Zahlungen auf Zahlbetrag
  - `pdf/document.rs`, `pdf/invoice.typ`: Titel, Abzugsblock, Zahlbetrag, geplanter Zeitraum, Zahlungsplan im Angebot
  - `einvoice.rs`: TypeCode, BT-113/115, BT-25/26
  - `tests/einvoice.rs`, `tests/zugferd.rs`: Samples

**Desktop:** `commands.rs`, `lib.rs`.

**UI** (`ui/src`):
- Neu:
  - `components/offer/PaymentPlan.svelte`
  - `components/offer/InstallmentDialog.svelte`
- Geändert:
  - `lib/api/client.ts`, `tauri.ts`, `fake.ts`
  - `routes/OfferEditor.svelte`, `components/offer/OfferBilling.svelte`
  - `routes/InvoiceEditor.svelte`, `components/InvoiceTable.svelte`, `routes/Invoices.svelte`, `lib/invoices.ts`
  - `lib/api/sample.ts`, `README.md`
- Tests: `routes/OfferEditor.test.ts`, `routes/InvoiceEditor.test.ts`, `routes/Invoices.test.ts`.

---

### Task 1: Rechnungsarten, Modus, Zahlungsplan

**Files:** Create `007_installments.sql`, `tests/installments.rs`. Modify `db/mod.rs`, `model/invoice.rs`, `model/offer.rs`, `services/offer.rs`, `services/invoice.rs` (`duplicate`).

**Interfaces – Produces:**
- `InvoiceKind { Invoice, Cancellation, Installment, Final }`
  - `as_str`/`parse`: `"installment"`, `"final"`.
  - Unbekannte Werte bleiben `Invoice`.
- `BillingMode::Installments` (`"installments"`).
  - `load_offer` und `link_duplicate_to_offer` lesen den Wert.
  - In `claim_for_offer` bekommt er dieselbe Regel wie `Positions`: weitere Rechnungen nur im selben Modus.
- `PaymentPlanItem { label: String, percent: Decimal }`.
  - `OfferInput.payment_plan: Vec<PaymentPlanItem>` mit `#[serde(default)]` und `#[ts(optional)]`.
  - `Offer.payment_plan: Vec<PaymentPlanItem>`.
  - `OfferSnapshot.payment_plan` mit `#[serde(default)]`; beim Annehmen eingefroren.
- Validierung in `validate` (Feld `paymentPlan.{i}.label` bzw. `paymentPlan.{i}.percent`, Summe `paymentPlan`):
  - Bezeichnung leer → „Bezeichnung fehlt“
  - Prozent ≤ 0 oder > 100 → „Zwischen 0 und 100 %“
  - Summe > 100 → „Zusammen mehr als 100 %“
- `duplicate` lehnt `Installment` und `Final` ab mit `kind`: „Abschlags- und Schlussrechnungen werden aus dem Angebot erstellt“.

- [ ] **Step 1: Failing tests**
  - `payment_plan_is_saved_and_frozen_on_accept`: Plan 30 % „bei Auftrag“ und 70 % „bei Abnahme“ speichern, annehmen → `offer.payment_plan` gleich. Ein späteres `update_draft` ist verboten (bestehende Regel).
  - `payment_plan_validation`: leere Bezeichnung, 0 %, Summe 110 % → die drei Meldungen.
  - `kind_round_trips`: `InvoiceKind::parse("installment") == Installment`, ebenso für `final`; `parse("x") == Invoice`.
  - `installment_and_final_cannot_be_duplicated` folgt in Task 3, sobald sie existieren.
- [ ] **Step 2: Run** `cargo test -p billings-core --test installments`. Expected: FAIL.
- [ ] **Step 3: Implementieren.** Die Migration fügt `offers.payment_plan` hinzu, `COLUMNS` und `INSERT` von `offers` werden ergänzt.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): installment kinds and offer payment plans`

### Task 2: Abschlagsrechnung anlegen

**Files:** Create `services/installment.rs` (`impl OfferService`), Modify `services/mod.rs`, `model/offer.rs`. Test: `tests/installments.rs`.

**Interfaces – Produces:**
- `InstallmentInput { label: String, percent: Option<Decimal>, net: Option<Decimal>, service_time: ServiceTime }`
  - Genau eines von `percent` und `net` ist gesetzt, sonst `percent`: „Prozent oder Betrag angeben“.
  - Für `percent` gilt 0 < p ≤ 100, für `net` gilt > 0.
  - `label` ist frei; die UI füllt ihn aus dem Zahlungsplan vor, Vorgabe „Abschlag“.
- `OfferService::create_installment(&self, id: Uuid, input: InstallmentInput, today: NaiveDate) -> Result<Invoice>`. Der Ablauf:
  1. Prüfen, dass das Angebot angenommen ist.
  2. `n` bestimmen = Anzahl nicht stornierter Abschläge des Angebots + 1.
  3. Netto berechnen: bei Prozent = `round2(angebotsnetto × p / 100)`; bei Betrag gilt `p = round2(net / angebotsnetto × 100)` für den Titel.
  4. Aufteilen je Steuersatz nach `Totals.groups` des Angebots, anteilig nach Gruppennetto. Rundungsrest auf die Gruppe mit dem höchsten Satz, bei Gleichstand die erste.
  5. Je Gruppe eine `LineInput` anlegen: Titel `"{label} {n} gemäß Angebot {Nummer} ({p} %)"` (Prozent im deutschen Format ohne unnötige Nachkommastellen), Menge 1, Einheit `C62`, Preis = Gruppennetto, Satz der Gruppe, `offer_line_id: None`.
  6. Den Entwurf mit `kind = Installment` anlegen, mit Einleitungstext = Hinweis aus den Global Constraints und `service_time` aus der Eingabe.
  7. Zuordnen per `claim_for_offer(…, Installments)`, Projekt wie beim Angebot.
- Abschläge über 100 % sind erlaubt; die Summe ist am Angebot sichtbar (Task 3, `remaining_net`).
- `Invoice`-Entwürfe der Art `Installment` sind im Editor frei bearbeitbar, wie Teilrechnungen.

- [ ] **Step 1: Failing tests**
  - `installment_from_percent`: Angebot 10 h × 100 € (19 %) → 30 % ergibt eine Position „Abschlag 1 gemäß Angebot AN-2026-0001 (30 %)“ mit Netto 300,00 €, `kind == Installment`, `offer.billing_mode == Some(Installments)`.
  - `installment_split_by_tax_rate_rounds_to_largest`: Positionen 100,01 € (19 %) und 100,01 € (7 %), 50 %.
    - Die 7 %-Gruppe ergibt `round2(100,01 × 0,5)`.
    - Die 19 %-Gruppe ergibt `round2(200,02 × 0,5)` minus die 7 %-Gruppe, trägt also den Rundungsrest.
    - Die Summe der Positionen ist gleich `round2(200,02 × 0,5)`.
    - Als Rundung gilt `crate::money::round2`.
  - `installment_from_net_amount`: Netto 250 € bei Angebotsnetto 1000 € → Titel mit „(25 %)“.
  - `installment_numbering_skips_cancelled`: Abschlag 1 stellen und stornieren → der nächste heißt „Abschlag 1“.
  - `installments_do_not_mix_with_full_or_positions`: Nach einem Abschlag scheitern `create_invoice` und `bill_positions` mit den bestehenden Meldungen; umgekehrt scheitert `create_installment` mit „Das Angebot wird bereits als Ganzes abgerechnet“ bzw. „… nach Positionen abgerechnet“.
  - `installment_input_validation`: weder noch, beides, 0 %, 120 %, Betrag ≤ 0 → Meldungen.
- [ ] **Step 2: Run** und FAIL sehen.
- [ ] **Step 3: Implementieren.** `claim_for_offer` bekommt eine Meldung je gespeichertem Modus: „… als Ganzes …“, „… nach Positionen …“, „… in Abschlägen …“.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): installment invoices from offers`

### Task 3: Schlussrechnung, Abzüge und Sperren

**Files:** Modify `services/installment.rs`, `model/invoice.rs`, `services/invoice.rs` (Laden), `services/issue.rs`, `services/offer.rs` (Status), `pdf/mod.rs` (`build_snapshot` übernimmt Abzüge). Test: `tests/final_invoice.rs`.

**Interfaces – Produces:**
- `Deduction { invoice_id: Uuid, number: String, invoice_date: NaiveDate, paid_on: NaiveDate, net: Decimal, groups: Vec<TaxGroup>, gross: Decimal }`
  - Werte aus dem Snapshot des Abschlags.
- Neue Felder an `Invoice` und `InvoiceSnapshot`:
  - `deductions: Vec<Deduction>` mit `#[serde(default)]`.
  - `amount_due: Decimal` = `totals.gross_total − Σ deduction.gross`, für alle anderen Arten = `gross_total`. Im Snapshot wird es eingefroren und mit `#[serde(default)]` versehen. Fehlt es (alte Snapshots), wird es aus `gross_total` gesetzt.
- **Laden eines Final-Entwurfs:** `deductions` = bezahlte, nicht stornierte Abschläge des Angebots nach `invoice_date`. Gestellte Rechnungen lesen aus dem Snapshot.
- `OfferService::create_final_invoice(&self, id: Uuid, today: NaiveDate) -> Result<Invoice>`.
  - Voraussetzungen:
    - Modus Installments.
    - Mindestens ein nicht stornierter Abschlag existiert. Sonst `status`: „Ohne Abschläge bitte „Rechnung erstellen“ verwenden“.
    - Keine nicht stornierte Schlussrechnung existiert. Sonst „Zu diesem Angebot gibt es bereits eine Schlussrechnung“.
    - Kein Abschlag ist Entwurf oder offen. Sonst `status`: „Abschläge {Nummern bzw. „Entwurf“} sind noch offen – als bezahlt markieren oder stornieren“.
  - Ergebnis: alle beauftragten Positionen wie bei `create_invoice`, mit `offer_line_id`, `kind = Final`.
- **`issue` für `Final`:** Die Voraussetzungen (keine offenen oder Entwurfs-Abschläge) gelten erneut. Die Abzüge werden frisch geladen und eingefroren. Zahlungen und QR in `build_snapshot` rechnen mit `amount_due`.
- **`cancel`:**
  - Erlaubt für `Invoice`, `Installment` und `Final`.
  - Ein Abschlag mit nicht stornierter Schlussrechnung zum selben Angebot → „Erst die Schlussrechnung stornieren“.
  - Ein Storno von `Final` spiegelt `deductions` mit negierten Beträgen. `amount_due` = −Restbetrag, `cancels_number` wie bisher.
- **`mark_unpaid`:** Ist der Abschlag in einer gestellten, nicht stornierten Schlussrechnung abgezogen → „Abschlag ist in Schlussrechnung {Nummer} abgezogen“.
- **Angebot:**
  - Status im Modus Installments:
    - nur Entwürfe → `InBilling`
    - mindestens ein gestellter Abschlag, aber keine gestellte Schlussrechnung → `PartiallyBilled`
    - gestellte oder bezahlte Schlussrechnung → `Billed`
  - `Offer.remaining_net: Option<Decimal>` (nur im Modus Installments) = Angebotsnetto − Netto der nicht stornierten Abschläge.
  - `OfferInvoiceRef` bekommt `kind: InvoiceKind`.

- [ ] **Step 1: Failing tests**
  - `final_requires_settled_installments`: Abschlag gestellt, aber offen → Meldung nennt die Nummer. Als bezahlt markieren → Schlussrechnung ok.
  - `final_deducts_paid_installments`: Angebot 1000 € netto (19 %), Abschlag 30 % bezahlt → Entwurf mit `totals.gross_total` 1190,00 €, ein Abzug (Netto 300,00 €, Brutto 357,00 €) und `amount_due` 833,00 €.
  - `issue_freezes_deductions_and_rechecks`: Final-Entwurf anlegen, danach einen neuen Abschlag-Entwurf anlegen → `issue` scheitert mit der Offen-Meldung. Diesen Abschlag löschen, dann stellen → `snapshot.deductions.len() == 1`, `snapshot.amount_due` 833,00 €.
  - `installments_and_final_sum_to_offer_volume`: 19 % und 7 %, Abschläge 30/30/40 % alle bezahlt → `amount_due == 0` und Summe Netto der Abschläge = Angebotsnetto.
  - `deducted_installment_cannot_be_marked_unpaid`: gesperrt nach dem Stellen der Schlussrechnung; vorher erlaubt.
  - `installment_cancel_blocked_by_final`: gesperrt mit Meldung, nach Storno der Schlussrechnung erlaubt.
  - `cancelled_final_reopens_offer`: Storno der Schlussrechnung → Storno-Snapshot mit negierten Abzügen und `amount_due == -833`. Danach ist `create_final_invoice` wieder möglich, und der Angebotsstatus ist `PartiallyBilled`.
  - `final_without_paid_installments_has_no_deductions`: einziger Abschlag storniert → `create_final_invoice` meldet „Ohne Abschläge …“. Mit einem anderen bezahlten Abschlag, der danach storniert wurde, entfällt er in den Abzügen.
  - `installment_and_final_cannot_be_duplicated` (aus Task 1).
- [ ] **Step 2: Run** und FAIL sehen.
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS, inklusive Legacy-Bytetest.
- [ ] **Step 5: Commit** `feat(core): final invoices deduct paid installments`

### Task 4: PDF

**Files:** Modify `pdf/document.rs`, `pdf/invoice.typ`, `services/offer_pdf.rs` (Zahlungsplan). Test: `tests/installment_pdf.rs`, Legacy-Test unverändert.

**Interfaces – Produces:**
- **Titel:** „Abschlagsrechnung {Nummer}“, „Schlussrechnung {Nummer}“. Stornos der beiden Arten bleiben bei „Stornorechnung {n} zu Rechnung {orig}“.
- **Leistungszeitraum:** Bei `Installment` heißt die Info-Zeile „Leistungszeitraum (geplant)“ bzw. „Leistungsdatum (geplant)“.
- **`RenderData.deductions: Vec<RenderDeduction { label, net, tax, gross }>`**
  - Wird nur serialisiert, wenn nicht leer.
  - `label` = „Abschlag {Nummer} vom {Datum}, bezahlt am {Datum}“.
  - `tax` = Steuer aller Gruppen, mehrere Sätze als „19 %: x · 7 %: y“.
- **`RenderData.amount_due: Option<String>`:** nur bei vorhandenen Abzügen. Die Typst-Vorlage zeigt nach „Gesamtbetrag“ den Block „Abzüglich Abschläge“ mit Tabelle Netto/USt/Brutto und dann „Zahlbetrag“, in allen drei Layout-Varianten.
- **Zahlungstext:**
  - Bei `amount_due` > 0 bezieht er sich auf den Zahlbetrag; `payment_text` bleibt unverändert, der Betrag steht im Block.
  - Bei `amount_due` = 0: „Der Rechnungsbetrag ist durch die Abschläge vollständig beglichen.“
  - Bei negativem Betrag wie bisher „Der Betrag wird Ihnen gutgeschrieben.“
- **Angebot und Auftragsbestätigung:** `RenderData.payment_plan: Vec<[String; 2]>` (Bezeichnung, „30 % · 300,00 €“), nur wenn gesetzt. Der Block „Zahlungsplan“ steht unter den Summen.

- [ ] **Step 1: Failing tests** (PDF-Text per `pdf_extract`, wie in `offer_pdf.rs`)
  - `installment_pdf_title_and_planned_period`: „Abschlagsrechnung 2026-0001“ und „Leistungszeitraum (geplant)“.
  - `final_pdf_shows_deductions_and_amount_due`: enthält „Schlussrechnung“, „Abzüglich Abschläge“, „Abschlag 2026-0001 vom“, „Zahlbetrag 833,00“. Der QR-Payload enthält `833.00`; das prüft der bestehende Payments-Helfer oder `snapshot.payments`.
  - `fully_settled_final_says_so`: Text „vollständig beglichen“, kein QR.
  - `offer_pdf_shows_payment_plan`: „Zahlungsplan“, „bei Auftrag“, „30 %“.
- [ ] **Step 2: Run** und FAIL sehen.
- [ ] **Step 3: Implementieren.** Typst-Blöcke stehen hinter `if d.at("deductions", default: ()) != ()` o. ä., damit normale Rechnungen byte-gleich bleiben.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS, `default_design_matches_legacy_layout_exactly` grün.
- [ ] **Step 5: Commit** `feat(pdf): installment and final invoice layout`

### Task 5: E-Rechnung

**Files:** Modify `einvoice.rs`, `tests/einvoice.rs`, `tests/zugferd.rs`.

**Interfaces – Produces:**
- **TypeCode:**
  - `Installment` → 326. Lehnt KoSIT oder Mustang 326 ab, wird 875 probiert, danach 380. Der gültige Code wird im Ledger als Ruling festgehalten.
  - `Final` → 380.
  - Stornos → 381 wie bisher.
- **Schlussrechnung:**
  - Nach `GrandTotalAmount` folgt `TotalPrepaidAmount` = Σ Abzüge brutto, nur wenn > 0.
  - `DuePayableAmount` = `amount_due`; beim Storno mit `sign()` gespiegelt, also wieder positiv.
  - Je Abzug ein `<ram:InvoiceReferencedDocument>` mit `IssuerAssignedID` und `FormattedIssueDateTime` (`udt:DateTimeString format="102"`).
  - Der bestehende Storno-Verweis bleibt der erste.
- **Zahlungsbedingungen:** Bei `amount_due` == 0 entfällt `DueDateDateTime`, Text: „Durch Abschläge beglichen.“
- **Samples** in `write_einvoice_samples`:
  - `installment-xrechnung.xml`
  - `installment-reverse-charge-xrechnung.xml`
  - `final-xrechnung.xml` (19 % + 7 %, zwei Abzüge)
  - `final-small-business-xrechnung.xml`
  - `final-storno-xrechnung.xml`
- **ZUGFeRD:** `zugferd-final.pdf` in `write_zugferd_sample`.

- [ ] **Step 1: Failing tests**
  - `final_xml_has_prepaid_and_references`: XML enthält `<ram:TotalPrepaidAmount>357.00</ram:TotalPrepaidAmount>`, `<ram:DuePayableAmount>833.00</ram:DuePayableAmount>` sowie `IssuerAssignedID` und `FormattedIssueDateTime` des Abschlags.
  - `installment_xml_type_code`: `<ram:TypeCode>326</ram:TypeCode>`. Wird nach dem Validator-Lauf auf den gültigen Code angepasst und als Ruling festgehalten.
  - `final_storno_mirrors_prepaid`: 381, `TotalPrepaidAmount` 357.00, `DuePayableAmount` 833.00.
- [ ] **Step 2: Run** `cargo test -p billings-core --test einvoice`. Expected: FAIL.
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: Validieren:** `EINVOICE_TOOLS=/home/juliankoehn/workbox/github.com/juliankoehn/billings/.superpowers/validators scripts/validate-einvoice.sh`. Expected: alle XML valid bei KoSIT und alle PDFs valid bei Mustang.
  - Bei Ablehnung: zuerst den TypeCode des Abschlags tauschen (326 → 875 → 380).
  - Lehnt der Validator den gespiegelten Storno der Schlussrechnung ab: Storno als 381 über den Restbetrag je Steuersatz (Spec-Fallback). Das ist ein Ruling mit Report-Auszug.
- [ ] **Step 5: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 6: Commit** `feat(einvoice): installment and final invoices`

### Task 6: Kennzahlen ohne Doppelzählung

**Files:** Modify `services/invoice.rs` (`list`), `services/project.rs` (`compute_stats`), `services/offer.rs` (`OfferInvoiceRef.net_total`). Test: `tests/installment_metrics.rs`.

**Interfaces – Produces:**
- **Wirksame Beträge:** `Invoice::effective_net()` = `net_total − Σ deduction.net`, `Invoice::effective_gross()` = `amount_due`. Für andere Arten entsprechen sie den Summen.
- **Rechnungsliste:** `InvoiceSummary.gross_total` = `amount_due`.
- **Projekt-Kennzahlen** (`compute_stats`):
  - `planned_net` und `billed_net` nutzen `effective_net`.
  - `open_gross` zählt `Issued` für alle Arten außer `Cancellation`, mit `amount_due`.
  - Stunden bleiben wie bisher.
- **Angebot:** `OfferInvoiceRef.net_total` = `effective_net`.

- [ ] **Step 1: Failing tests**
  - `project_billed_net_does_not_double_count`: Angebot 1000 € mit Projekt, Abschlag 300 € gestellt und bezahlt, Schlussrechnung gestellt → `billed_net == 1000`, `open_gross == 833` (Schlussrechnung offen).
  - `invoice_list_shows_amount_due_for_final`: `gross_total` der Schlussrechnung = 833,00 €.
  - `final_storno_metrics_return_to_installments`: nach dem Storno der Schlussrechnung ist `billed_net == 300`.
- [ ] **Step 2: Run** und FAIL sehen.
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): metrics count final invoices by their remainder`

### Task 7: Commands und UI-API

**Files:** `commands.rs`, `lib.rs`, `client.ts`, `tauri.ts`, `fake.ts`, generierte Typen.

**Interfaces – Produces:**
- Commands `offers_create_installment(id, input)` und `offers_create_final_invoice(id)`.
- API `offersCreateInstallment(id: string, input: InstallmentInput): Promise<Invoice>` und `offersCreateFinalInvoice(id: string): Promise<Invoice>`.
- **Fake:** Spiegelt die Regeln von Task 2, 3 und 6 vereinfacht mit denselben Meldungen.
  - Aufteilung je Steuersatz, Abzüge, `amountDue`, Status, `remainingNet`.
  - Sperren für `invoicesMarkUnpaid` und `invoicesCancel`.
  - `paymentPlan` in `offersUpdateDraft`.

- [ ] **Step 1: Failing test** in `OfferEditor.test.ts`, „fake installments and final invoice“: Plan 30/70 %, Abschlag 30 % anlegen, stellen, bezahlt markieren, Schlussrechnung → `amountDue` = Brutto × 0,7, Status `partiallyBilled`. Nach dem Stellen der Schlussrechnung ist der Status `billed`.
- [ ] **Step 2:** Implementieren, dann `cargo build`, `pnpm --filter ui check`, `pnpm --filter ui test`. Expected: PASS.
- [ ] **Step 3: Commit** `feat(desktop): installment commands`

### Task 8: Oberfläche

**Files:** Create `PaymentPlan.svelte`, `InstallmentDialog.svelte`. Modify `OfferEditor.svelte`, `OfferBilling.svelte`, `InvoiceEditor.svelte`, `InvoiceTable.svelte`, `Invoices.svelte`, `lib/invoices.ts`, `lib/offers.ts`.

**Festlegungen:**
- **Angebotseditor, Abschnitt „Zahlungsplan“** (unter den Summen, bearbeitbar wie das Angebot):
  - Zeilen mit „Bezeichnung“ und „Prozent“, Buttons „Abschlag hinzufügen“ und „Abschlag {n} entfernen“.
  - Summe in Prozent und in Euro vom Angebotsnetto.
  - Feldfehler aus `paymentPlan.*`.
- **Aktionen am angenommenen Angebot:**
  - „Abschlag erstellen…“, wenn `billingMode` `null` oder `installments` ist.
  - „Schlussrechnung erstellen“, wenn `billingMode === "installments"`.
  - Fehler erscheinen als Toast mit Core-Meldung.
  - Die bestehenden Buttons „Rechnung erstellen“ und „Positionen abrechnen…“ werden bei `installments` ausgeblendet.
- **Dialog „Abschlag erstellen“:**
  - Auswahl aus dem Zahlungsplan (Radio pro Plan-Eintrag, noch nicht abgerechnete zuerst) oder „Frei“.
  - „Prozent“ oder „Nettobetrag“ (Segment), „Leistung von“ und „Leistung bis“ (DateInput). Vorbelegung: Projekt Start/Ende, sonst der laufende Monat.
  - Vorschau „Netto {Betrag}“, Button „Abschlagsrechnung erstellen“ → `#/invoices/{id}`.
- **`OfferBilling` im Modus Installments:**
  - Liste mit Art („Abschlagsrechnung“ / „Schlussrechnung“), Nummer, Datum, Netto und Status.
  - Darunter „Noch nicht in Abschlägen: {remainingNet}“.
- **Rechnungseditor:**
  - Titel „Abschlagsrechnung“ bzw. „Schlussrechnung“ (Entwurf: „Abschlagsrechnungsentwurf – {Kunde}“ usw.).
  - Summenblock bei `deductions`: Zeilen „Abzüglich Abschlag {Nummer}“ (Brutto) und „Zahlbetrag“.
  - Bezahlt, Unbezahlt und Stornieren für alle Arten außer `cancellation`, Duplizieren nur für `invoice`.
  - Core-Sperren erscheinen als Toast.
- **Rechnungsliste:**
  - Die Filter „Offen“, „Bezahlt“ usw. schließen `installment` und `final` ein: `kind !== "cancellation"` statt `kind === "invoice"`, ebenso in `lib/invoices.ts`, `isOverdue` und `InvoiceTable`.
  - Aria-Label und Zusatz „Abschlag“ bzw. „Schluss“.

- [ ] **Step 1: Failing tests**
  - `OfferEditor.test.ts`:
    - „payment plan rows are saved“: Zeile hinzufügen, „bei Auftrag“ und 30 eintragen → Autosave enthält `paymentPlan`.
    - „installment dialog creates an installment from the plan“: Plan-Eintrag wählen, erstellen → Hash `#/invoices/…`, Titel „Abschlagsrechnungsentwurf“.
    - „final invoice button shows open installments“: Abschlag gestellt, aber offen → Klick zeigt einen Toast mit der Nummer.
  - `InvoiceEditor.test.ts`, „final invoice shows deductions and amount due“: Zeilen „Abzüglich Abschlag 2026-…“ und „Zahlbetrag“ sichtbar.
  - `Invoices.test.ts`, „open filter includes installments and final invoices“.
- [ ] **Step 2:** Run `pnpm --filter ui test`. Expected: FAIL.
- [ ] **Step 3:** Implementieren, mit ui-sdk-Komponenten (RadioGroup, SegmentedControl bzw. ToggleGroup, DateInput, Dialog).
- [ ] **Step 4:** Run `pnpm --filter ui check` und `pnpm --filter ui test`. Expected: PASS. Sichtprüfung im Browser-Preview: Plan, Abschlag, Schlussrechnung.
- [ ] **Step 5: Commit** `feat(ui): installments and final invoices`

### Task 9: Beispieldaten und README

**Files:** Modify `ui/src/lib/api/sample.ts` (ein Angebot mit Zahlungsplan 30/70 %, Abschlag 1 bezahlt, Schlussrechnung als Entwurf) und `README.md` (Feature-Zeile; Roadmap „Abschlags- und Schlussrechnungen“ abhaken).

- [ ] **Step 1:** Anpassen, dann `pnpm --filter ui test` und eine kurze Ladeprobe der Beispieldaten. Expected: PASS.
- [ ] **Step 2: Commit** `docs: installments and final invoices`

---

## Nicht in dieser Stufe

- Hinweis „weicht vom Angebot ab“ im Rechnungseditor (Spec „Maßgeblicher Stand“): eigener kleiner Schritt danach.
- Mischen der Modi in einem Angebot (Spec-Nicht-Ziel).
- Die zurückgestellten Kleinigkeiten aus Stufe 1 und 2.
