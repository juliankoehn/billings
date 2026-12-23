# Wiederkehrende Rechnungen — Implementation Plan

> Ausführung: direkt in dieser Session (superpowers:executing-plans), TDD, ein Commit je Task.

**Goal:** Vorlagen erzeugen fällige Rechnungsentwürfe; Zeitraum-Variablen werden in Rechnungen ersetzt.

**Architecture:** Alles Fachliche in `billings-core`; Tauri-Commands übersetzen nur; UI über `ui/src/lib/api/`.

**Spec:** `docs/superpowers/specs/2026-12-23-recurring-invoices-design.md`

## Global Constraints
- Die App stellt und versendet nie selbst. Migration nur anhängen: `018_recurring_invoices.sql`.
- Deutsche UI-Texte, Conventional Commits, keine Claude-Nennung; letzter Feature-Commit: `Closes juliankoehn/billings#25`.

## Review Focus
- Gestellte Rechnung duplizieren: Positionen behalten die Platzhalter (nicht den alten Wert).
- Termin am 31.: Februar geklemmt, März wieder 31.
- Mehrfaches Erzeugen am selben Tag: keine Doppelten.
- Gelöschter Empfänger: kein Entwurf, Termin bleibt, Grund sichtbar.
- Jahreswechsel: `{letzter Monat}` im Januar ergibt Dezember des Vorjahres.

## Task 1: Zeitraum-Variablen
Files: `period_text.rs` (neu), `services/invoice.rs`, `PlaceholderMenu.svelte`; Test `tests/period_variables.rs`.
Produces: `period_text::fill(text: &str, service: &ServiceTime, invoice_date: NaiveDate) -> String`.
- Ersetzt `{Leistungszeitraum}`, `{Monat}`, `{Quartal}`, `{Jahr}`, `{letzter Monat}` in Snapshot-Texten und Positionen.
- `duplicate` kopiert die rohen Positionszeilen.
- Commit `feat(invoices): period placeholders in texts and line items`

## Task 2: Vorlagen im Core
Files: `model/recurring.rs`, `services/recurring.rs`, `db/sql/018_recurring_invoices.sql`; Test `tests/recurring.rs`.
Produces: `RecurringInput{name,customerId,attentionId,projectId,lines,introText,closingText,paymentDays,paymentMethodIds,buyerReference,orderReference,intervalMonths,day: Option<u32> (None=Monatsletzter),nextDate,endDate,active,periodMode: previous|current|next}`,
`Recurring{id, ..input, customerName, netTotal, problem}`;
`core.recurring()`: `list()`, `get(id)`, `create(input)`, `update(id,input)`, `delete(id)`, `from_invoice(invoice_id, today) -> RecurringInput`, `generate(today) -> u32`.
`InvoiceSummary.dueRecurring: bool`.
- Commit `feat(recurring): invoice templates that create due drafts`

## Task 3: Commands und API
Files: `src-tauri/src/recurring.rs`, `lib.rs`, `client.ts`, `tauri.ts`, `fake.ts` + `fake.recurring.ts`.
Produces: `recurringList/Get/Create/Update/Delete/FromInvoice/Generate`.

## Task 4: Oberfläche
Files: `routes/Recurring.svelte`, `routes/RecurringEditor.svelte`, `lib/recurring.ts`, Router, App, TopNav, Invoices, InvoiceTable, InvoiceEditor; Tests `routes/Recurring.test.ts`.
- Routen `#/recurring`, `#/recurring/new[/<invoiceId>]`, `#/recurring/<id>`.
- „Wiederkehrend“ in Rechnungen, „Als Vorlage übernehmen“, Markierung „Fällig“, Hinweis „N Entwürfe angelegt“.
- Commit `feat(recurring): manage templates and flag due drafts`
