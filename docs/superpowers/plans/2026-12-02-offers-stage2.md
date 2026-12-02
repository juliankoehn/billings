# Angebote Stufe 2 – Abrechnung nach Positionen/Mengen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ein angenommenes Angebot in mehreren normalen Rechnungen nach Positionen und Mengen abrechnen. Pro Position ist sichtbar, was angeboten, abgerechnet und offen ist; Mehrmengen werden markiert.

**Architecture:**
- Rechnungspositionen merken sich `offer_line_id` (Migration 006).
- Der Abrechnungsstand pro Angebotsposition wird beim Laden des Angebots aus den nicht stornierten Rechnungen mit `offer_id` berechnet, nicht gespeichert. Entwürfe reservieren dabei schon.
- Ein neuer Core-Aufruf `bill_positions` legt einen Rechnungsentwurf mit den gewählten Mengen an. Er nutzt dieselbe Entwurfs-Logik wie „Rechnung erstellen“ (ganz).
- Der Abrechnungsmodus (`full` | `positions`) gilt, solange es nicht stornierte Rechnungen zum Angebot gibt. Die Modi mischen sich nicht.

**Tech Stack:** Rust (rusqlite, rust_decimal, ts-rs), Tauri 2, Svelte 5 + ui-sdk, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-02-offers-design.md`, Abschnitte „Abrechnen aus dem Angebot“ (Einleitung, „Ganz“, „A – nach Positionen/Mengen“), „Oberfläche“ und Stufe 2.

## Global Constraints

- **Schichten:** Fachlogik nur in `crates/billings-core`. Commands übersetzen nur, die UI ruft nur `ui/src/lib/api/` (AGENTS.md). Vor ui-sdk-Arbeit den ui-sdk-Skill und `ui/node_modules/@ui-sdk/svelte/docs/llms.txt` lesen.
- **Abgerechnet:** Summe der Mengen aller Rechnungspositionen mit dieser `offer_line_id` auf Entwürfen und gestellten bzw. bezahlten Rechnungen des Angebots. Stornierte Rechnungen zählen nicht; Stornorechnungen tragen keine `offer_id` (Ruling aus Stufe 1). Das ist gleichwertig zu „Storno zählt negativ“.
- **Mehrmengen:** Mehr als angeboten ist erlaubt, wird aber im Dialog und am Angebot als „Mehrmenge“ markiert.
- **Kein Mischen:** `full` und `positions` schließen sich aus, solange nicht stornierte Rechnungen existieren.
- **Abrechenbar:** nur beauftragte Positionen, also `OfferLine::counts(true)`. Überschriften, Texte und nicht gewählte optionale Positionen sind es nicht.
- **Rechnungs-PDFs byte-gleich:** `default_design_matches_legacy_layout_exactly` bleibt grün. Neue `Line`-Felder bekommen `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- **GoBD:** Gestellte Rechnungen ändern sich nie. Der Abrechnungsstand liest sie nur.
- **Sprache:** Texte und Fehlermeldungen deutsch, Feldfehler über `CoreError::invalid`.
- **Checks je Task:**
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all --check`
  - bei UI-Tasks zusätzlich `pnpm --filter ui check` und `pnpm --filter ui test`

## Review Focus

1. **Entwurf aus Positionen im Rechnungseditor bearbeitet:** Menge geändert, Position gelöscht oder neue ergänzt. Der Abrechnungsstand folgt der tatsächlichen Rechnung, und `offer_line_id` übersteht das Speichern im Core und in der UI. Tests: Task 1 `offer_line_ids_survive_draft_edit`, Task 5 „invoice editor keeps the offer line link“.
2. **Teilrechnung storniert oder Entwurf gelöscht:** Die Mengen sind wieder offen, der Status geht zurück. Tests: Task 2 `cancelled_positions_invoice_frees_quantities`, `draft_reserves_until_deleted`.
3. **Modi gemischt:** Erst ganz und dann Positionen abrechnen wird abgewiesen, ebenso umgekehrt. Auch zwei gleichzeitige Aufrufe ergeben keine gemischten Rechnungen. Tests: Task 3 `modes_do_not_mix`, `concurrent_full_and_positions_make_one_mode`.
4. **Nicht gewählte optionale Position:** Sie steht nicht in der Übersicht und ist nicht abrechenbar. Test: Task 3 `unchosen_optional_line_is_not_billable`.
5. **Dezimalmengen und Mehrmenge:** Bei 0,5 h über Angebot ist „offen“ negativ, die Position ist als Mehrmenge markiert, und das Angebot gilt nach dem Stellen als abgerechnet. Test: Task 2 `over_billing_is_flagged`.

---

## File Structure

**Core** (`crates/billings-core`):
- **Neu:** `src/db/sql/006_offer_billing.sql`.
- **Geändert:**
  - `src/db/mod.rs` (Migration)
  - `src/model/invoice.rs` (`LineInput.offer_line_id`, `Line.offer_line_id`)
  - `src/model/offer.rs` (`OfferLineBilling`, `OfferInvoiceRef`, `BillingMode`, `PositionQuantity`, `OfferState::PartiallyBilled`, neue `Offer`-Felder)
  - `src/services/invoice.rs` (Positionen lesen und schreiben)
  - `src/services/offer.rs` (Abrechnungsstand, gemeinsamer Entwurf, `bill_positions`)
- **Neue Tests:** `tests/offer_positions.rs`.

**Desktop:** `apps/desktop/src-tauri/src/commands.rs`, `src/lib.rs`.

**UI** (`ui/src`):
- **Neu:**
  - `components/offer/BillPositionsDialog.svelte`
  - `components/offer/OfferBilling.svelte` (Abschnitt „Abrechnung“ mit Positionsübersicht und Rechnungsliste)
- **Geändert:**
  - `lib/api/client.ts`, `tauri.ts`, `fake.ts`
  - `lib/lineDraft.ts`, `routes/InvoiceEditor.svelte` (`offerLineId` durchreichen)
  - `routes/OfferEditor.svelte`, `lib/offers.ts`, `routes/Offers.svelte`, `components/offer/OfferTable.svelte`
- **Tests:** `routes/OfferEditor.test.ts`, `routes/InvoiceEditor.test.ts`.

---

### Task 1: `offer_line_id` an Rechnungspositionen

**Files:**
- Create: `006_offer_billing.sql`
- Modify: `db/mod.rs`, `model/invoice.rs`, `services/invoice.rs`, `services/offer.rs` (`create_invoice`)
- Test: `tests/offer_positions.rs`

**Interfaces – Produces:**
- SQL: `ALTER TABLE invoice_lines ADD COLUMN offer_line_id TEXT; CREATE INDEX invoice_lines_offer_line ON invoice_lines(offer_line_id);`
- `LineInput.offer_line_id: Option<Uuid>` mit `#[serde(default)]`, TS-Typ `string | null`.
- `Line.offer_line_id: Option<Uuid>` mit `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- `update_draft` schreibt das Feld, `load_lines` liest es.
- `create_invoice` (ganz) setzt es für jede übernommene Position.
- Stornorechnungen übernehmen es nicht, sie setzen `None`.

- [ ] **Step 1: Failing tests in `tests/offer_positions.rs`**
  - `full_invoice_lines_reference_offer_lines`: Angebot mit Positionen A und B angenommen, `create_invoice` → `inv.lines[i].offer_line_id == Some(offer.lines[i].id)`.
  - `offer_line_ids_survive_draft_edit`: Entwurf aus dem Angebot mit `update_draft` speichern, dabei die Menge von A ändern und eine freie Position C ohne Bezug anhängen → A behält seine ID, C hat `None`.
  - `issued_snapshot_keeps_offer_line_id`: Rechnung stellen → `snapshot.lines[0].offer_line_id` ist gesetzt.
- [ ] **Step 2: Run** `cargo test -p billings-core --test offer_positions`. Expected: Kompilierfehler bzw. FAIL.
- [ ] **Step 3: Implementieren** wie in „Produces“ beschrieben. Alle bestehenden `LineInput`-Literale in Core-Tests und im Desktop bekommen `offer_line_id: None`.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS, der Legacy-Bytetest ist grün.
- [ ] **Step 5: Commit** `feat(core): invoice lines remember their offer line`

### Task 2: Abrechnungsstand und Status

**Files:**
- Modify: `model/offer.rs`, `services/offer.rs` (`load_offer`)
- Test: `tests/offer_positions.rs`

**Interfaces – Produces:**
- `OfferLineBilling { offer_line_id: Uuid, title: String, unit_code: String, offered: Decimal, billed: Decimal, open: Decimal, over: bool }`
  - `open = offered − billed`, kann negativ sein.
  - `over = billed > offered`.
  - Nur für `counts(true)`-Positionen, in Angebotsreihenfolge.
- `OfferInvoiceRef { id: Uuid, number: Option<String>, status: InvoiceStatus, invoice_date: NaiveDate, net_total: Decimal }`
- `BillingMode { Full, Positions }` (serde camelCase).
- Neue Felder an `Offer`:
  - `billing: Vec<OfferLineBilling>`: nur bei `status == Accepted` gefüllt, sonst leer.
  - `invoices: Vec<OfferInvoiceRef>`: alle Rechnungen mit `offer_id`, inklusive stornierter, nach `created_at`.
  - `billing_mode: Option<BillingMode>`: der gespeicherte Modus, aber nur, solange nicht stornierte Rechnungen existieren, sonst `None`.
  - `invoice_ids` bleibt erhalten.
- `OfferState::PartiallyBilled` (TS `partiallyBilled`). Die Statusregel bei angenommenen Angeboten mit nicht stornierten Rechnungen:
  - Modus `full`: wie bisher, also `InBilling` oder `Billed`.
  - Modus `positions`, Fall `Billed`: alle `open ≤ 0` und keine dieser Rechnungen ist ein Entwurf.
  - Modus `positions`, sonst: `PartiallyBilled`.
- „Abgerechnet“ per SQL: `SUM(il.quantity)` über `invoice_lines il JOIN invoices i ON i.id = il.invoice_id WHERE i.offer_id = ?1 AND i.status != 'cancelled' AND il.offer_line_id = ?2`. Mengen sind TEXT, also in Rust als Decimal summieren.

- [ ] **Step 1: Failing tests** (Helfer: `positions_invoice(t, offer, &[(line_index, qty)])`, das Rechnungen direkt über `invoices().create_draft` + `update_draft` mit `offer_line_id` und `UPDATE invoices SET offer_id` und `billing_mode = 'positions'` anlegt, bis Task 3 den echten Aufruf liefert. Danach auf `bill_positions` umstellen.)
  - `billing_shows_offered_billed_open`: A = 10 h, B = 1 Stk. Rechnung über A = 4 → A: offered 10, billed 4, open 6. B: billed 0, open 1. `state == PartiallyBilled`.
  - `draft_reserves_until_deleted`: Entwurf über A = 4 → billed 4. Entwurf löschen → billed 0, `state == Accepted`, `billing_mode == None`.
  - `cancelled_positions_invoice_frees_quantities`: Rechnung über A = 4 stellen und stornieren → billed 0, `invoices` enthält sie mit Status `cancelled`.
  - `over_billing_is_flagged`: A = 10, abgerechnet 10,5 und B = 1, alles gestellt → A `open == -0.5`, `over == true`, `state == Billed`.
  - `fully_billed_with_draft_stays_partial`: alles abgerechnet, aber eine Rechnung ist noch Entwurf → `PartiallyBilled`.
- [ ] **Step 2: Run** `cargo test -p billings-core --test offer_positions`. Expected: FAIL.
- [ ] **Step 3: Implementieren** in `load_offer`. Der Status für `full` bleibt unverändert (Stufe-1-Tests).
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): offer billing progress per position`

### Task 3: `bill_positions`

**Files:**
- Modify: `model/offer.rs`, `services/offer.rs`
- Test: `tests/offer_positions.rs`

**Interfaces – Produces:**
- `PositionQuantity { offer_line_id: Uuid, quantity: Decimal }` (TS: quantity als string).
- `OfferService::bill_positions(&self, id: Uuid, quantities: Vec<PositionQuantity>, today: NaiveDate) -> Result<Invoice>`.
- Privater Helfer `fn draft_from_offer(&self, offer: &Offer, lines: Vec<LineInput>, mode: BillingMode, today: NaiveDate) -> Result<Invoice>`. Er bündelt den bisherigen Ablauf aus `create_invoice` und wird von beiden Aufrufen genutzt:
  - Entwurf anlegen.
  - Zuordnen per Claim.
  - Projekt setzen.
  - Positionen schreiben.
  - Bei einem Fehler den Entwurf wieder löschen.
- **Claim** in einer Anweisung: `UPDATE invoices SET offer_id = ?2 WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM invoices WHERE offer_id = ?2 AND status != 'cancelled' AND ?3 != 'positions') AND NOT EXISTS (SELECT 1 FROM invoices i JOIN offers o ON o.id = ?2 WHERE i.offer_id = ?2 AND i.status != 'cancelled' AND o.billing_mode != ?3)`.
  - Danach im selben Lock `UPDATE offers SET billing_mode = ?3`.
  - Bei 0 Zeilen kommt die Meldung „Zu diesem Angebot gibt es bereits eine Rechnung“ (Modus `full`) bzw. „Das Angebot wird bereits als Ganzes abgerechnet“ (Modus `positions`).
  - Das Bauen darf die Abfrage vereinfachen, das Verhalten der Tests ist bindend.
- **Validierung** (Feld `quantities.{i}` = Index der Eingabe):
  - Status nicht `Accepted` → `status`: „Nur angenommene Angebote können abgerechnet werden“
  - Menge < 0 → „Menge muss größer als 0 sein“
  - Position nicht unter den `counts(true)`-Positionen → „Position gehört nicht zum Angebot“
  - Menge 0 → wird ausgelassen
  - Nichts übrig → `quantities`: „Mindestens eine Position mit Menge angeben“
- Die Positionen erscheinen in Angebotsreihenfolge mit Titel, Beschreibung, Einheit, Preis, Steuersatz und Artikel aus dem Angebot. Die Menge kommt aus der Eingabe, dazu `offer_line_id`.

- [ ] **Step 1: Failing tests**
  - `bill_positions_creates_draft_with_quantities`: A = 4 → Entwurf mit einer Position, Menge 4, `offer_id` gesetzt, Projekt übernommen. `offer.billing_mode == Some(Positions)`.
  - `second_partial_invoice_bills_the_rest`: A = 4, dann A = 6 und B = 1 → alle `open == 0`.
  - `modes_do_not_mix`: Nach `create_invoice` (ganz) weist `bill_positions` ab. In einem neuen Angebot weist nach `bill_positions` auch `create_invoice` ab. Nach einem Storno der ganzen Rechnung ist `bill_positions` wieder möglich.
  - `concurrent_full_and_positions_make_one_mode`: 10 Durchläufe, `create_invoice` und `bill_positions` in zwei Threads → genau einer Ok, genau ein Entwurf.
  - `unchosen_optional_line_is_not_billable`: Eine optionale, nicht gewählte Position ist nicht in `billing`. `bill_positions` mit ihr ergibt `("quantities.0", "Position gehört nicht zum Angebot")`.
  - `bill_positions_validates_input`: Negative Menge → „Menge muss größer als 0 sein“. Nur Nullen → „Mindestens eine Position mit Menge angeben“. Offenes Angebot → Statusfehler.
  - `over_quantity_is_allowed`: A = 12 bei angeboten 10 → Ok, `over == true`.
- [ ] **Step 2: Run** und FAIL sehen.
- [ ] **Step 3: Implementieren.** Den Test-Helfer aus Task 2 auf `bill_positions` umstellen.
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS, inklusive der Stufe-1-Tests `offer_invoice.rs` und `offer_review.rs`.
- [ ] **Step 5: Commit** `feat(core): bill offers by positions`

### Task 4: Command und UI-API

**Files:**
- Modify: `commands.rs`, `lib.rs`, `ui/src/lib/api/client.ts`, `tauri.ts`, `fake.ts`
- Generated: TS-Typen per ts-rs

**Interfaces – Produces:**
- Command `offers_bill_positions(id, quantities)` → `Invoice`.
- API `offersBillPositions(id: string, quantities: PositionQuantity[]): Promise<Invoice>`.
- Der Fake rechnet `billing`, `invoices`, `billingMode` und `partiallyBilled` nach denselben Regeln wie der Core. `offersCreateInvoice` setzt `offerLineId`. Gleiche Fehlermeldungen.

- [ ] **Step 1:** Einen Vitest-Test im bestehenden API-Fake-Test ergänzen, falls vorhanden, sonst in `routes/OfferEditor.test.ts`: `fake bills positions and reports progress`. A = 4 über `api.offersBillPositions` → `offersGet` zeigt `billing[0]` mit billed `"4"` und open `"6"` sowie `state == "partiallyBilled"`. FAIL sehen.
- [ ] **Step 2:** Command, API und Fake implementieren, `cargo build` und `pnpm --filter ui check`.
- [ ] **Step 3:** Run `pnpm --filter ui test`. Expected: PASS.
- [ ] **Step 4: Commit** `feat(desktop): bill offer positions command`

### Task 5: Oberfläche

**Files:**
- Create: `BillPositionsDialog.svelte`, `OfferBilling.svelte`
- Modify: `OfferEditor.svelte`, `lib/offers.ts` (`partiallyBilled: "teilweise abgerechnet"`), `Offers.svelte` (Filter „abgerechnet“ umfasst auch `partiallyBilled`), `OfferTable.svelte` (Farbe wie `inBilling`), `lineDraft.ts` und `InvoiceEditor.svelte` (`offerLineId: string | null` durchreichen wie `timeEntryIds`)
- Test: `OfferEditor.test.ts`, `InvoiceEditor.test.ts`

**Interfaces – Consumes:** `Offer.billing`, `Offer.invoices`, `Offer.billingMode`, `api.offersBillPositions`.

**Festlegungen:**
- **Aktionen bei `status === "accepted"`:**
  - „Rechnung erstellen“ nur, wenn `billingMode === null`.
  - „Positionen abrechnen…“, wenn `billingMode !== "full"`.
  - Beide Buttons mit Busy-Guard.
- **Dialog „Positionen abrechnen“:**
  - Je Zeile: Bezeichnung, angeboten, abgerechnet, offen und Eingabe „Jetzt abrechnen {Bezeichnung}“.
  - Vorbelegung `max(open, 0)` im deutschen Zahlformat, Eingabe über `parseDecimalDe`.
  - Bei billed + jetzt > angeboten erscheint „Mehrmenge +{x} {Einheit}“ (Rolle `status`, Warnfarbe).
  - Button „Rechnungsentwurf erstellen“ → `#/invoices/{id}`. Feldfehler aus `quantities.{i}` zeigt er an der Zeile.
- **Abschnitt „Abrechnung“:**
  - Er ersetzt den bisherigen Abschnitt „Rechnung“.
  - Tabelle „Abrechnungsstand“ mit Position | Angeboten | Abgerechnet | Offen, nur wenn `billingMode === "positions"`. Mehrmengen tragen den Text „Mehrmenge“.
  - Darunter die Liste der Rechnungen als Link „Rechnung {Nummer}“ bzw. „Rechnungsentwurf“, dazu Datum, Netto und Status. Stornierte erscheinen durchgestrichen mit „storniert“.
  - Das erledigt auch die zurückgestellte Kleinigkeit 8 („Rechnung öffnen“ ohne Nummer).

- [ ] **Step 1: Failing tests**
  - `OfferEditor.test.ts`:
    - „bill positions creates a draft with chosen quantities“: Dialog öffnen, „Jetzt abrechnen Konzept“ auf `4` setzen, erstellen → Hash `#/invoices/…`, Entwurf mit Menge 4.
    - „over quantity shows a warning“: `12` bei angeboten 10 → Text „Mehrmenge +2 h“ sichtbar.
    - „billing section shows progress and numbered invoices“: nach Teilrechnung und Stellen ist ein Link „Rechnung {vergebene Nummer}“ sichtbar, offen `6`, Status „teilweise abgerechnet“.
    - „full invoice hides bill positions“: nach „Rechnung erstellen“ gibt es keinen Button „Positionen abrechnen…“.
  - `InvoiceEditor.test.ts`, „invoice editor keeps the offer line link“: Entwurf aus Positionen öffnen, Menge ändern, Autosave abwarten → letzter `invoicesUpdateDraft`-Aufruf enthält `offerLineId`.
- [ ] **Step 2:** Run `pnpm --filter ui test`. Expected: FAIL.
- [ ] **Step 3:** Implementieren. Komponenten aus ui-sdk verwenden (Dialog, Field), keine selbstgebauten Rollen.
- [ ] **Step 4:** Run `pnpm --filter ui check` und `pnpm --filter ui test`. Expected: PASS. Sichtprüfung im Browser-Preview mit den Beispieldaten.
- [ ] **Step 5: Commit** `feat(ui): bill offers by positions`

### Task 6: Beispieldaten und README

**Files:** Modify `ui/src/lib/sample.ts` (ein angenommenes Angebot mit einer gestellten Teilrechnung), `README.md` (Roadmap: Teilabrechnung nach Positionen abhaken; Abschlags- und Schlussrechnungen bleiben offen).

- [ ] **Step 1:** Anpassen und `pnpm --filter ui test` ausführen. Expected: PASS.
- [ ] **Step 2: Commit** `docs: offer billing by positions`

---

## Nicht in dieser Stufe

- Abschläge und Schlussrechnung (Stufe 3).
- Hinweis „weicht vom Angebot ab“ im Rechnungseditor. Die Spec nennt ihn für Schluss- und Gesamtrechnungen, er kommt mit Stufe 3.
- Die übrigen zurückgestellten Kleinigkeiten aus Stufe 1 (9, 10, 12, 13).
