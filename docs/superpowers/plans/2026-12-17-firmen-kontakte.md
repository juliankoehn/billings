# Firmen und Kontakte Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** „Kunden“ wird zu „Firmen“ und „Kontakte“: Personen gehören optional zu einer Firma, Rechnungen gehen an eine Firma (mit Ansprechpartner) oder an eine Person ohne Firma.

**Architecture:** Firmen und Personen sind Zeilen der bestehenden Tabelle `customers`, unterschieden durch `kind`; Personen zeigen über `company_id` auf ihre Firma. `contact_name` bleibt als abgeleitete Spalte (Person: voller Name, Firma: leer), damit alle Leser und eingefrorenen Stände unverändert funktionieren. Dokumente bekommen `attention_id`; eine Funktion `document_buyer` baut daraus den eingefrorenen `buyer` im alten Format.

**Tech Stack:** Rust (rusqlite, ts-rs), Tauri 2, Svelte 5 + ui-sdk, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-17-firmen-kontakte-design.md`

## Global Constraints

- Fachlogik nur in `crates/billings-core`; Tauri-Commands übersetzen nur; UI ruft nur `ui/src/lib/api/`.
- Cargo immer `CARGO_BUILD_JOBS=4`, `cargo test -j 4 -- --test-threads=4`; vitest `--maxWorkers=4`. Keine parallelen Builds.
- Tabelle und Typ heißen weiter `customers` / `Customer`. In der Oberfläche nie „Kunde“, sondern „Firma“, „Kontakt“, „Empfänger“.
- `contact_name` wird nur noch abgeleitet geschrieben: Person → `trim(first_name + " " + last_name)`, Firma → `""`.
- Gestellte Rechnungen, angenommene/abgelehnte Angebote und ABs ändern sich durch nichts in diesem Plan.
- UI-Texte Deutsch; Commits ohne Attribution.

## Review Focus

1. Bestehende Datenbank mit gestellten Rechnungen und Entwürfen → nach Migration rendern gestellte Rechnungen identisch, Entwürfe zeigen den Ansprechpartner in derselben Zeile wie vorher.
2. Verknüpfte Firma mit `contact_name` → nach Migration hängt die Verknüpfung am neuen Ansprechpartner und der Abgleich meldet keine Abweichung.
3. Namen splitten: „Dr. Max von Müller“, „Müller“, „“, „  Max   Mustermann “ → kein Absturz, `contact_name` danach gleich dem bereinigten Original.
4. Firma löschen, deren Kontakt Ansprechpartner eines Entwurfs ist → Kontakte gelöst, Entwurf behält Empfänger, Ansprechpartner bleibt (Person existiert weiter).
5. API wählt eine Person mit Firma als Empfänger oder eine fremde Person als Ansprechpartner → Validierungsfehler, nichts gespeichert.

---

### Task 1: Datenmodell, Migration 011, Kontakt-Service

**Files:**
- Modify: `crates/billings-core/src/db/mod.rs` (Migration mit Rust-Schritt)
- Create: `crates/billings-core/src/db/sql/011_companies_contacts.sql`
- Create: `crates/billings-core/src/db/migrate_011.rs`
- Modify: `crates/billings-core/src/model/customer.rs`, `crates/billings-core/src/services/customer.rs`
- Test: `crates/billings-core/tests/companies_contacts.rs`, `crates/billings-core/tests/migration_011.rs`

**Interfaces:**
- Produces:
  - `struct Migration { sql: &'static str, step: Option<fn(&rusqlite::Transaction) -> Result<()>> }`; `MIGRATIONS: &[Migration]`; Schritt läuft nach dem SQL, vor `user_version`.
  - `enum CustomerKind { Company, Person }` (serde/ts: `"company" | "person"`, Default `Company`).
  - `Customer` und `CustomerInput` zusätzlich: `kind: CustomerKind`, `company_id: Option<Uuid>`, `first_name`, `last_name`, `position`, `phone`, `mobile: String`.
  - `Customer::is_billable(&self) -> bool` (Firma, oder Person ohne `company_id`).
  - `Customer::has_address(&self) -> bool`.
  - `CustomerService::list_filtered(&self, filter: CustomerFilter) -> Result<Vec<Customer>>` mit `CustomerFilter { query: Option<String>, kind: Option<CustomerKind>, company_id: Option<Uuid>, billable_only: bool }` (ts-exportiert).
  - `CustomerService::contacts_of(&self, company_id: Uuid) -> Result<Vec<Customer>>`.
  - `pub(crate) fn split_name(full: &str) -> (String, String)` (Vorname, Nachname).

- [ ] **Step 1: Tests schreiben** (`migration_011.rs`): Datenbank auf Version 10 erzeugen (Migrationen 1–10 anwenden), Kunden einfügen, dann `migrate`:
  - Firma „ACME“ mit `contact_name` „Max Mustermann“ → Firma `kind=company`, `contact_name=""`; neue Person `first_name="Max"`, `last_name="Mustermann"`, `company_id`=Firma, E-Mail der Firma, `customer_number=""`.
  - Kunde ohne Firmenname „Erika Muster“ → `kind=person`, `company_id=None`, Nummer unverändert.
  - Rechnungsentwurf und offenes Angebot von ACME → `attention_id` = neue Person; gestellte Rechnung → `attention_id` NULL, Snapshot-JSON byte-gleich.
  - `contact_links` von ACME mit `base.contactName` nicht leer → `customer_id` = neue Person; mit leerem `contactName` → bleibt an ACME.
  - `custom_fields` des Modells Kunde: `applies_to='company'`, außer eine migrierte Person hat einen Wert → `'both'`.
  - `split_name`: „Dr. Max von Müller“ → („Dr. Max von“, „Müller“); „Müller“ → („“, „Müller“); „  Max   Mustermann “ → („Max“, „Mustermann“); „“ → („“, „“).
- [ ] **Step 2: Tests schreiben** (`companies_contacts.rs`):
  - Person ohne Vor- und Nachname → Validierungsfehler `lastName`.
  - Firma ohne Adresse → Fehler wie heute; Person ohne Adresse → ok.
  - Person mit `company_id` auf Person oder gelöschte Firma → Fehler `companyId`.
  - `contact_name` einer gespeicherten Person = voller Name; Firma → „“.
  - Nummernvergabe: Person mit Firma bekommt keine Nummer und der Zähler bleibt; Person ohne Firma bekommt die nächste.
  - Firma löschen → ihre Personen haben `company_id=None` und bekommen eine Nummer.
  - `list_filtered` nach `kind`, `company_id`, `billable_only`.
- [ ] **Step 3: Rot laufen lassen:** `CARGO_BUILD_JOBS=4 cargo test -j 4 -p billings-core --test migration_011 --test companies_contacts -- --test-threads=4` → kompiliert nicht/FAIL.
- [ ] **Step 4: Umsetzen.**
  - SQL: Spalten an `customers` (siehe Spec, Tabelle), `attention_id TEXT REFERENCES customers(id)` an `invoices` und `offers`, `applies_to TEXT NOT NULL DEFAULT 'both'` an `custom_fields`, Indizes `(company_id)`, `(kind, deleted_at)`.
  - `migrate_011.rs`: die Schritte aus Spec „Migration bestehender Daten“.
  - Service: `create`/`update` validieren nach Art, leiten `contact_name` ab, vergeben Nummer nur bei `is_billable` und leerer Nummer; `delete` einer Firma löst Personen.
- [ ] **Step 5: Grün laufen lassen**, dazu die ganze Rust-Suite einmal.
- [ ] **Step 6: Commit** `feat(core): companies and contacts data model`

### Task 2: Empfänger, Ansprechpartner und Dokumente

**Files:**
- Modify: `crates/billings-core/src/model/invoice.rs`, `model/offer.rs`, `services/invoice.rs`, `services/offer.rs`, `services/offer_pdf.rs`, `services/issue.rs`, `services/confirmation.rs`, `services/project.rs`, `services/customer.rs`, `services/custom_text.rs`, `services/custom_fields.rs`, `model/custom.rs`
- Test: `crates/billings-core/tests/attention.rs`

**Interfaces:**
- Consumes: Task 1 (`CustomerKind`, `is_billable`, `has_address`).
- Produces:
  - `attention_id: Option<Uuid>` an `Invoice`, `DraftInput`, `Offer`, `OfferInput` (serde default, ts optional nullable).
  - `pub(crate) fn document_buyer(conn: &Connection, recipient: Uuid, attention: Option<Uuid>) -> Result<Customer>`: Empfänger; ist er Firma und `attention` gesetzt, `contact_name` = Anzeigename der Person und `email` = E-Mail der Person, falls nicht leer.
  - `pub(crate) fn check_recipient(conn, recipient: Uuid, attention: Option<Uuid>) -> Result<()>`.
  - `CustomField.applies_to: AppliesTo` (`"company" | "person" | "both"`), auch in Anlege-/Änderungs-Input.

- [ ] **Step 1: Tests schreiben** (`attention.rs`):
  - Entwurf mit Person-mit-Firma als Empfänger → Fehler `customerId`; mit fremder Person als `attention_id` → Fehler `attentionId`.
  - Empfänger wechseln auf andere Firma → `attention_id` geleert; Angebot → Rechnung übernimmt `attention_id`.
  - Rechnung an ACME mit Ansprechpartner stellen → Snapshot `buyer.company_name="ACME"`, `buyer.contact_name="Max Mustermann"`, `buyer.email` = Personen-E-Mail; E-Rechnungs-XML enthält `<ram:PersonName>Max Mustermann</ram:PersonName>`.
  - Rechnung an Person ohne Adresse stellen → Fehler mit Feld `customerId` und Text enthält „Adresse“; mit Adresse → ok. Gleiches für Angebot auf offen setzen, annehmen, AB erstellen.
  - Platzhalter `{ansprechpartner.name}` / `{ansprechpartner.email}` aufgelöst; ohne Ansprechpartner → Zeile entfällt.
  - Eigenes Feld `applies_to=company` wird bei Person ignoriert (kein Pflichtfehler, nicht in `custom`-Ausgabe).
  - Person löschen, die Ansprechpartner eines Entwurfs ist → Entwurf hat `attention_id=None`.
- [ ] **Step 2: Rot laufen lassen.**
- [ ] **Step 3: Umsetzen.** Alle Stellen, die `build_snapshot` mit `load_customer` füttern (`invoice.rs` Vorschau, `issue.rs`, `offer_pdf::offer_customer` für nicht eingefrorene Angebote), nutzen `document_buyer`. `check_recipient` in Entwurf/Angebot/Projekt anlegen und ändern. Adressprüfung über `has_address` an den Stellen aus der Spec. Platzhalter-Präfix `ansprechpartner` mit festen Schlüsseln `name`, `email`, `telefon`, `position` plus eigene Felder (Modell Kunde, Datensatz `attention_id`). `applies_to` filtert Felder beim Validieren, Ausgeben und in Listen nach `kind`.
- [ ] **Step 4: Grün**, ganze Rust-Suite.
- [ ] **Step 5: Commit** `feat(core): recipients and contact persons on documents`

### Task 3: Adressbuch für Personen und Firmen

**Files:**
- Modify: `crates/billings-core/src/contact/mod.rs`, `services/contact.rs`, `services/customer.rs` (`apply_contact_fields`), `crates/billings-carddav/src/vcard.rs` (bzw. Mapping-Datei), `apps/desktop/src-tauri/src/contacts_mac.rs`
- Test: `crates/billings-core/tests/contacts_kinds.rs`, Tests in `billings-carddav`

**Interfaces:**
- Produces:
  - `ContactFields` zusätzlich `first_name`, `last_name`, `phone`, `is_company: bool`; `ContactField` um `FirstName`, `LastName`, `Phone`.
  - `LinkChoice` zusätzlich `company: CompanyChoice` mit `None | Existing(Uuid) | Create` (serde tag `kind`).
  - `ContactService::suggest_company(&self, organization: &str) -> Result<Option<Customer>>` (fold_case-Vergleich).

- [ ] **Step 1: Tests**: vCard mit `N:Mustermann;Max`, `ORG:ACME`, `TEL` → `ContactFields` korrekt; `X-ABShowAs:COMPANY` → `is_company`. Übernehmen mit `Create` legt Firma (mit Adresse der Karte) und Person (ohne Adresse) an und verknüpft die Person; mit `Existing` hängt Person an bestehende Firma; Firmenkarte → `kind=company`. Abgleich einer verknüpften Person vergleicht Vorname, Nachname, E-Mail, Telefon (Adresse nur ohne Firma) → keine Abweichung direkt nach dem Übernehmen. `find_duplicates`: Person über E-Mail oder Name+Firma, Firma über Name+PLZ.
- [ ] **Step 2: Rot.**
- [ ] **Step 3: Umsetzen.** Mac-Adapter liest `givenName`, `familyName`, `organizationName`, `phoneNumbers`, `contactType` (nur mit `#[cfg(target_os = "macos")]`; unter Linux nicht kompilierbar – Code eng am vorhandenen Stil halten).
- [ ] **Step 4: Grün**, ganze Rust-Suite.
- [ ] **Step 5: Commit** `feat(contacts): map address book cards to people and companies`

### Task 4: Tauri und UI-API

**Files:**
- Modify: `apps/desktop/src-tauri/src/lib.rs` und Customer-Commands, `ui/src/lib/api/client.ts`, `ui/src/lib/api/tauri.ts` (bzw. Implementierung), `ui/src/lib/api/fake.ts`, generierte Bindings
- Test: `ui/src/lib/api/fake.test.ts` (falls vorhanden, sonst in Task-5-Tests)

**Interfaces:**
- Produces (UI): `customersListFiltered(filter: CustomerFilter): Promise<Customer[]>`, `customersContactsOf(companyId: string): Promise<Customer[]>`, `contactsSuggestCompany(organization: string): Promise<Customer | null>`; bestehende Aufrufe bleiben.

- [ ] **Step 1:** Commands `customers_list_filtered`, `customers_contacts_of`, `contacts_suggest_company`; Bindings neu erzeugen (`cargo test -p billings-core export_bindings` bzw. vorhandener Weg).
- [ ] **Step 2:** Fake nachziehen (Art, Firma, Nummern, Ansprechpartner, Lösen beim Löschen).
- [ ] **Step 3:** `pnpm --filter ui exec svelte-check` 0 Fehler.
- [ ] **Step 4: Commit** `feat(desktop): companies and contacts commands`

### Task 5: Oberfläche Firmen und Kontakte

**Files:**
- Create: `ui/src/routes/Companies.svelte`, `ui/src/routes/CompanyDetail.svelte`, `ui/src/routes/Contacts.svelte`, `ui/src/routes/ContactDetail.svelte`, `ui/src/components/PersonDialog.svelte`
- Modify: `ui/src/components/TopNav.svelte`, `ui/src/lib/router.svelte.ts`, `ui/src/App.svelte`, `ui/src/components/CustomerDialog.svelte` (wird Firmen-Dialog), `ui/src/components/ContactPickerDialog.svelte`
- Remove/redirect: `Customers.svelte`, `CustomerDetail.svelte` (Inhalte wiederverwenden)
- Test: `ui/src/routes/Companies.test.ts`, `Contacts.test.ts`, bestehende Customer-Tests anpassen

- [ ] **Step 1: Tests**: Navbar zeigt „Firmen“ und „Kontakte“, nicht „Kunden“. Firmenliste zeigt Anzahl Kontakte. Firmen-Detail listet Kontakte, „Kontakt hinzufügen“ legt Person mit `companyId` an. Kontaktliste zeigt Firma als Link, Filter „ohne Firma“. Ohne Adressbuch-Quelle: Hinweis „Adressbuch verbinden“ mit Link `#/settings/integrations` (bzw. vorhandener Settings-Tab-Route). `#/customers` leitet auf `#/companies`, `#/customers/<id>` je nach Art auf Firma oder Kontakt. Adressbuch-Picker zeigt bei Karte mit Organisation „Zu Firma ACME hinzufügen“ / „Firma neu anlegen“ / „ohne Firma“.
- [ ] **Step 2: Rot** (`pnpm --filter ui exec vitest run --maxWorkers=4 <dateien>`).
- [ ] **Step 3: Umsetzen.** Firmen-Detail mit Reitern Übersicht, Kontakte, Rechnungen, Angebote, Projekte (vorhandene Abschnitte aus `CustomerDetail` übernehmen). Kontakt-Detail mit Firma, bei Privatkontakt Rechnungsdaten und Rechnungen. Eigene Felder je Art (`appliesTo`).
- [ ] **Step 4: Grün**, ganze UI-Suite, svelte-check.
- [ ] **Step 5: Commit** `feat(ui): companies and contacts pages`

### Task 6: Empfänger-Auswahl, Ansprechpartner, Datenmodell-Einstellungen

**Files:**
- Modify: `ui/src/components/NewInvoiceDialog.svelte`, `ui/src/routes/InvoiceEditor.svelte`, `ui/src/routes/OfferEditor.svelte`, Projekt-Dialog, `ui/src/routes/Offers.svelte`, Datenmodell-Einstellungen (Feld „Gilt für“), `ui/src/components/PlaceholderMenu.svelte`
- Test: `InvoiceEditor.test.ts`, `OfferEditor.test.ts`, `SettingsDataModel.test.ts`

- [ ] **Step 1: Tests**: Empfänger-Suche listet Firmen und Personen ohne Firma; Person mit Firma erscheint als „Max Mustermann – ACME“ und setzt Empfänger ACME + Ansprechpartner Max. Ansprechpartner-Dropdown zeigt nur Kontakte der Firma, bei Privatkontakt ausgeblendet. Empfängerwechsel leert Ansprechpartner. Datenmodell: Kontakt-Felder haben „Gilt für: Firmen / Kontakte / beide“. Platzhaltermenü bietet „Ansprechpartner“.
- [ ] **Step 2: Rot. Step 3: Umsetzen. Step 4: Grün**, ganze UI-Suite, svelte-check.
- [ ] **Step 5: Commit** `feat(ui): recipient picker and contact person on documents`

### Task 7: Doku und Gesamtprüfung

- [ ] `docs/contacts.md` und `docs/custom-fields.md` um Firmen/Kontakte, Ansprechpartner-Platzhalter und Migration ergänzen; README-Zeile.
- [ ] fmt, clippy `-D warnings`, ganze Rust-Suite, ganze UI-Suite, svelte-check.
- [ ] Commit `docs: companies and contacts`
