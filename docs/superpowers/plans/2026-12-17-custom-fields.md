# Eigene Felder (Stufe 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Nutzer erweitern Kontakt, Artikel, Projekt, Angebot und Rechnung um eigene Felder mit echten Spalten, versionierten Modelländerungen, Listen-Spalten/Filtern und Ausgabe auf Dokumenten.

**Architecture:** Ein neuer Core-Dienst `CustomFieldService` (`core.custom_fields()`) verwaltet Felddefinitionen (`custom_fields`), legt zur Laufzeit Spalten in Begleittabellen (`customers_x` …) an und schreibt jede Modelländerung als Revision. Die bestehenden Dienste schreiben Werte über `custom: Option<CustomValues>` in ihren Inputs in derselben Transaktion. Dokumente bekommen eingefrorene `SnapshotField`s und aufgelöste Platzhaltertexte.

**Tech Stack:** Rust (rusqlite 0.43 bundled, rust_decimal, chrono, ts-rs), Tauri 2, Svelte 5 + ui-sdk, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-17-custom-fields-design.md`

## Global Constraints

- Fachlogik nur in `crates/billings-core`. Tauri-Commands (`apps/desktop/src-tauri`) übersetzen nur. Die UI ruft nie `invoke` direkt, nur `ui/src/lib/api/`.
- Vor ui-sdk-Arbeit: ui-sdk-Skill befolgen und `ui/node_modules/@ui-sdk/svelte/docs/llms.txt` lesen.
- Laufzeit-DDL fasst nur Begleittabellen `<tabelle>_x` an, nie die Haupttabellen. App-Migrationen fassen Spalten der Begleittabellen nie an.
- Spaltenname eigener Felder = `f_` + UUID in Simple-Form (32 Hex-Zeichen), nie die Beschriftung.
- Jede Modelländerung: DDL + Metadaten + Revision in **einer** Transaktion.
- Endgültiges Löschen und Typänderung: vorher Sicherung per `Core::backup_to` nach `<data_dir>/backups/vor-feldaenderung-<YYYYMMDD-HHMMSS>.sqlite3`; Dateiname in der Revision.
- Höchstens 100 eigene Felder je Modell (archivierte zählen mit).
- Gestellte Rechnungen, angenommene Angebote und Auftragsbestätigungen ändern sich nie; ihre Vorschau liest nur den Snapshot.
- Alte Snapshots ohne eigene Felder müssen lesbar bleiben (`#[serde(default)]`).
- Formatierung auf Dokumenten: Datum `TT.MM.JJJJ`, Betrag wie `fmt_money` plus Währung, Ja/Nein als „Ja“/„Nein“, Auswahl als Beschriftung, Mehrfachauswahl mit „, “ getrennt, Verknüpfung als Anzeigename des Ziels, gelöschtes Ziel als „(gelöscht)“.
- Platzhalter: `{kunde.<key>}`, `{projekt.<key>}`, `{rechnung.<key>}` (nur Rechnungstexte), `{angebot.<key>}` (Angebots- und AB-Texte). `{Nummer}`/`{Datum}` bleiben unverändert.
- Commits ohne Attribution. Nicht pushen.

## Review Focus

1. **Bestehende Abläufe, die einen `CustomerInput` aus einem `Customer` neu bauen** (Adressbuch-Abgleich `contact.rs`, `issue.rs::customer_input`, Duplizieren) dürfen eigene Werte nie löschen. Deshalb heißt `custom: None` „unverändert“, nur `Some` ersetzt. Test in Task 2.
2. **Beschriftungen mit Sonderzeichen** (`Größe (cm)`, `"Zitat"`, `a; DROP TABLE x`) ergeben einen gültigen Schlüssel und brechen kein SQL. Test in Task 1.
3. **Deutsche Zahleneingabe** `1,5` bzw. `1.234,50` wird als 1.5 bzw. 1234.50 gespeichert, nicht abgelehnt. Test in Task 2.
4. **Umbenennen, Archivieren oder endgültiges Löschen** eines Felds nach dem Stellen ändert Vorschau und Snapshot der gestellten Rechnung nicht. Test in Task 6.
5. **Gelöschtes Verknüpfungsziel** (Kunde soft-gelöscht): Liste und Dokument zeigen „(gelöscht)“ statt eines Fehlers. Test in Task 2 (Formatierung) und Task 6 (Dokument).

---

### Task 1: Felddefinitionen, Begleittabellen, Revisionen (Core)

**Files:**
- Create: `crates/billings-core/src/db/sql/010_custom_fields.sql`
- Create: `crates/billings-core/src/model/custom.rs`
- Create: `crates/billings-core/src/services/custom_fields.rs`
- Modify: `crates/billings-core/src/db/mod.rs`, `crates/billings-core/src/model/mod.rs`, `crates/billings-core/src/services/mod.rs`
- Test: `crates/billings-core/tests/custom_fields.rs`

**Interfaces:**
- Produces (in `model/custom.rs`, alle `Serialize, Deserialize, TS, #[ts(export)]`, `rename_all = "camelCase"`):
  - `enum CustomModel { Customer, Article, Project, Offer, Invoice }` mit `table()` → `customers|articles|projects|offers|invoices`, `ext_table()` → `<table>_x`, `id_column()` → `customer_id|article_id|project_id|offer_id|invoice_id`, `placeholder_prefix()` → `kunde|artikel|projekt|angebot|rechnung`, `label()` → `Kontakt|Artikel|Projekt|Angebot|Rechnung`.
  - `enum FieldType { Text, LongText, Number, Amount, Date, Boolean, Select, MultiSelect, Email, Phone, Url, Link, #[serde(other)] Unsupported }`
  - `struct FieldOption { id: String, label: String, #[serde(default)] hidden: bool }`
  - `enum FieldStatus { Active, Archived, Damaged, Unsupported }`
  - `struct CustomField { id: Uuid, model: CustomModel, column: String, key: String, label: String, field_type: FieldType, required: bool, options: Vec<FieldOption>, link_model: Option<CustomModel>, show_on_documents: bool, position: u32, status: FieldStatus, created_at, updated_at }`
  - `struct FieldInput { label: String, key: Option<String>, field_type: FieldType, required: bool, options: Vec<FieldOption>, link_model: Option<CustomModel>, show_on_documents: bool }`
  - `struct FieldPatch { label: String, key: String, required: bool, options: Vec<FieldOption>, show_on_documents: bool }`
  - `enum RevisionKind { FieldCreated, FieldRenamed, FieldChanged, FieldReordered, FieldArchived, FieldRestored, FieldDeleted, FieldTypeChanged, OptionsChanged }`
  - `struct Revision { nr: u32, at, kind: RevisionKind, model: CustomModel, field_id: Uuid, before: Option<serde_json::Value>, after: Option<serde_json::Value>, backup: Option<String>, undoable: bool }`
  - `fn derive_key(label: &str) -> String`
- Produces (in `services/custom_fields.rs`, `Core::custom_fields() -> CustomFieldService<'_>`):
  - `fields(&self, model: CustomModel) -> Result<Vec<CustomField>>` (alle Status, nach `position`)
  - `create_field(&self, model: CustomModel, input: FieldInput) -> Result<CustomField>`
  - `update_field(&self, id: Uuid, patch: FieldPatch) -> Result<CustomField>`
  - `reorder(&self, model: CustomModel, ids: Vec<Uuid>) -> Result<()>`
  - `revisions(&self) -> Result<Vec<Revision>>` (neueste zuerst)
  - `schema_version(&self) -> Result<u32>`

- [ ] **Step 1: Migration `010_custom_fields.sql`** mit
  - `custom_fields` (Spalten wie `CustomField`, `options` als JSON-Text, `archived_at TEXT`, `damaged INTEGER NOT NULL DEFAULT 0`, `UNIQUE(model, key)`),
  - `custom_schema (id INTEGER PRIMARY KEY CHECK (id = 1), version INTEGER NOT NULL)` mit einer Startzeile `(1, 0)`,
  - `custom_schema_revisions (nr INTEGER PRIMARY KEY AUTOINCREMENT, at, kind, model, field_id, before, after, backup)`,
  - `list_views (list TEXT PRIMARY KEY, columns TEXT NOT NULL, sort TEXT)`,
  - die fünf Begleittabellen `customers_x (customer_id TEXT PRIMARY KEY REFERENCES customers(id))` usw. ohne weitere Spalten.

  In `MIGRATIONS` eintragen.

- [ ] **Step 2: Failing tests in `tests/custom_fields.rs` schreiben**

```rust
#[test] fn derive_key_handles_umlauts_and_symbols() {
    assert_eq!(derive_key("Größe (cm)"), "groesse_cm");
    assert_eq!(derive_key("a; DROP TABLE x"), "a_drop_table_x");
    assert_eq!(derive_key("\"Zitat\""), "zitat");
    assert_eq!(derive_key("1. Kontakt"), "f_1_kontakt"); // muss mit Buchstaben beginnen
}
#[test] fn create_field_adds_column_and_revision() {
    // create_field(Customer, Text "Branche") → fields() enthält es mit key "branche",
    // column beginnt mit "f_" und hat 34 Zeichen; PRAGMA table_info(customers_x) enthält die Spalte;
    // revisions()[0].kind == FieldCreated; schema_version() == 1
}
#[test] fn duplicate_key_is_rejected() { /* zweites "Branche" → Validation auf "key" */ }
#[test] fn invalid_key_is_rejected() { /* key "Groß" oder "_x" oder 41 Zeichen → Validation */ }
#[test] fn select_needs_options_and_link_needs_model() { /* Select ohne Optionen / Link ohne link_model → Validation */ }
#[test] fn rename_changes_only_metadata() { /* update_field label → column unverändert; Revision FieldRenamed */ }
#[test] fn limit_of_100_fields_per_model() { /* 100 anlegen ok, 101. → Validation "Höchstens 100 eigene Felder" */ }
#[test] fn reorder_sets_positions() { /* reorder([c,a,b]) → fields() in dieser Reihenfolge; Revision FieldReordered */ }
#[test] fn failed_create_leaves_nothing() { /* Validation-Fehler → keine Spalte, keine Revision, schema_version unverändert */ }
```

- [ ] **Step 3: Run** `cargo test -p billings-core --test custom_fields`. Erwartet: Kompilierfehler bzw. FAIL.

- [ ] **Step 4: Implementieren.**
  - `derive_key`:
    1. Kleinbuchstaben.
    2. `ä→ae`, `ö→oe`, `ü→ue`, `ß→ss`.
    3. Jede Folge anderer Zeichen als `[a-z0-9]` → `_`, dann `_` am Rand entfernen.
    4. Beginnt das Ergebnis nicht mit einem Buchstaben, `f_` voranstellen; danach auf 40 Zeichen kürzen.
  - Gültiger Schlüssel: `^[a-z][a-z0-9_]{0,39}$`.
  - SQL-Typ je Feldtyp:

    | Feldtyp | SQL-Typ |
    |---|---|
    | Text, LongText, Email, Phone, Url, Number, Amount, Date, Select, MultiSelect, Link | `TEXT` |
    | Boolean | `INTEGER` |

  - `position` neuer Felder = Maximum + 1.
  - `schema_version` = `custom_schema.version`; jede Revision erhöht ihn.
  - Transaktion über `conn.unchecked_transaction()`.

- [ ] **Step 5: Run** `cargo test -p billings-core --test custom_fields`. Erwartet: PASS.

- [ ] **Step 6: Commit** `feat(core): custom field definitions with runtime columns and revisions`

---

### Task 2: Werte lesen, prüfen und schreiben (Kontakt, Artikel, Projekt)

**Files:**
- Modify: `crates/billings-core/src/model/custom.rs`, `crates/billings-core/src/services/custom_fields.rs`
- Modify: `crates/billings-core/src/model/{customer,article,project}.rs` (Inputs), `crates/billings-core/src/services/{customer,article,project}.rs`
- Test: `crates/billings-core/tests/custom_values.rs`

**Interfaces:**
- Consumes: Task 1.
- Produces:
  - `enum CustomValue { Text(String), Number(Decimal), Date(NaiveDate), Bool(bool), Option(String), Options(Vec<String>), Link(Uuid) }`, serde `#[serde(tag = "type", content = "value", rename_all = "camelCase")]`. Für Number auch die Eingabe als String erlauben (siehe Step 3).
  - `type CustomValues = BTreeMap<String, CustomValue>`, Schlüssel = Feld-ID als String. Fehlender Schlüssel = leer.
  - `CustomerInput`, `ArticleInput`, `ProjectInput` bekommen `#[serde(default)] pub custom: Option<CustomValues>`. `None` = eigene Werte unverändert, `Some(map)` = vollständiger Ersatz.
  - `values(&self, model, record_id: Uuid) -> Result<CustomValues>`
  - `all_values(&self, model) -> Result<BTreeMap<Uuid, CustomValues>>`
  - `pub(crate) fn write_values(conn: &Connection, model, record_id: Uuid, values: &CustomValues, enforce_required: bool) -> Result<()>`
  - `pub(crate) fn format_value(conn: &Connection, field: &CustomField, value: &CustomValue, currency: &str) -> String`

- [ ] **Step 1: Failing tests in `tests/custom_values.rs`**

```rust
#[test] fn create_customer_with_custom_values_roundtrips() { /* Text, Number, Date, Bool, Select, MultiSelect, Link → values() gleich */ }
#[test] fn none_keeps_existing_values() { /* update mit custom: None → Werte bleiben */ }
#[test] fn some_replaces_and_clears() { /* update mit Some({}) → alle eigenen Werte leer */ }
#[test] fn contact_resolve_keeps_custom_values() {
    // Kunde mit Adressbuch verknüpft (MemoryContacts wie in tests/contact_check.rs), eigener Wert gesetzt,
    // contacts().resolve(... Übernehmen ...) → values() unverändert
}
#[test] fn german_number_input_is_accepted() {
    // Number-Feld; Wert als JSON {"type":"number","value":"1,5"} → Decimal 1.5;
    // "1.234,50" → 1234.50; "abc" → Validation auf "custom.<id>"
}
#[test] fn validation_per_type() { /* E-Mail ohne @, URL ohne http(s)://, unbekannte Option, Link auf nicht existierenden Kunden, Wert für archiviertes Feld → Validation */ }
#[test] fn required_only_on_save() {
    // Kunde anlegen, dann Pflichtfeld anlegen → get() und list() klappen weiter;
    // update ohne Wert → Validation "Pflichtfeld „Branche“ fehlt"; mit Wert → ok
}
#[test] fn new_field_is_empty_for_existing_records() { /* values() des alten Kunden enthält das Feld nicht */ }
#[test] fn all_values_for_list() { /* zwei Kunden → Map mit zwei Einträgen; Kunden ohne Werte fehlen in der Map */ }
#[test] fn format_value_examples() {
    // Date 2026-03-12 → "12.03.2026"; Amount 1234.5 + "EUR" → "1.234,50 EUR" (fmt_money + " " + Währung);
    // Bool → "Ja"/"Nein"; Select → Beschriftung; MultiSelect → "A, B";
    // Link auf soft-gelöschten Kunden → "(gelöscht)"
}
#[test] fn article_and_project_accept_custom_values() { /* je ein Feld, create+update */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_values`. Erwartet: FAIL.

- [ ] **Step 3: Implementieren.**
  - **Zahl/Betrag:** gespeichert als kanonischer Dezimal-Text (`Decimal::to_string`, ohne unnötige Nullen; Betrag auf 2 Stellen gerundet).
  - **Deserialisierung von Number:** akzeptiert eine JSON-Zahl oder einen String. Im String ist `,` das Dezimaltrennzeichen, sobald ein Komma vorkommt; Punkte sind dann Tausendertrennzeichen.
  - **Speicherformen:** Mehrfachauswahl als JSON-Array, Bool als 0/1.
  - **Schreiben:** `write_values` ruft `INSERT INTO <ext> (<id_col>, …) VALUES … ON CONFLICT(<id_col>) DO UPDATE` auf. Spalten nicht gesetzter Felder werden auf NULL gesetzt (vollständiger Ersatz). Spaltennamen kommen ausschließlich aus `custom_fields.column`.
  - **Dienste:** `create`, `update` und `create_on` von Kunde, Artikel und Projekt rufen bei `Some` `write_values(conn, …, enforce_required = true)` in derselben Transaktion auf. Der Fehler-Feldname ist `custom.<feld-id>`.
  - **Struct-Literale** von `CustomerInput` (z. B. `issue.rs::customer_input`, `contact.rs::apply_fields`, Testhelfer) setzen `custom: None`.

- [ ] **Step 4: Run** `cargo test --workspace`. Erwartet: alles PASS.

- [ ] **Step 5: Commit** `feat(core): read, validate and write custom values for customers, articles, projects`

---

### Task 3: Archivieren, Löschen, Typ ändern, Optionen, Zurücknehmen

**Files:**
- Modify: `crates/billings-core/src/services/custom_fields.rs`, `crates/billings-core/src/model/custom.rs`
- Test: `crates/billings-core/tests/custom_lifecycle.rs`

**Interfaces:**
- Consumes: Task 1, 2.
- Produces:
  - `archive_field(&self, id) -> Result<CustomField>`, `restore_field(&self, id) -> Result<CustomField>`
  - `usage(&self, id) -> Result<FieldUsage>` mit `struct FieldUsage { records: u32, templates: Vec<String>, drafts: Vec<String>, list_views: u32 }`. `templates` nennt die Einstellungstexte, z. B. „Rechnung: Einleitungstext“. `drafts` nennt Dokumente, z. B. „Rechnungsentwurf für Beispiel GmbH“ bzw. „Angebot AN-2026-0003“.
  - `delete_field(&self, id) -> Result<Revision>`: nur bei `Archived`.
  - `type_change_preview(&self, id, to: FieldType) -> Result<TypeChangePreview>` mit `struct TypeChangePreview { total: u32, failures: Vec<ConversionFailure> }` und `struct ConversionFailure { record_id: Uuid, value: String }`.
  - `change_type(&self, id, to: FieldType) -> Result<CustomField>`
  - `undo(&self, nr: u32) -> Result<Revision>`

- [ ] **Step 1: Failing tests in `tests/custom_lifecycle.rs`**

```rust
#[test] fn archive_hides_but_keeps_data() { /* archive → status Archived, values() ohne das Feld, Spalte existiert; restore → Wert wieder da */ }
#[test] fn delete_requires_archived_and_makes_backup() {
    // delete aktiver Feld → Validation; nach archive: delete → Spalte weg,
    // Revision.backup = Some(name), Datei <data_dir>/backups/<name> existiert
}
#[test] fn type_change_text_to_number_reports_failures() {
    // Werte "12", "1,5", "abc" → preview total 3, failures ["abc"];
    // change_type → "12"→12, "1,5"→1.5, "abc"→leer; Backup angelegt; column neu, alte Spalte weg
}
#[test] fn incompatible_type_change_rejected() { /* Date → Boolean → Validation */ }
#[test] fn removing_used_option_is_rejected() {
    // Option "a" in Verwendung → update_field ohne "a" → Validation mit "wird von 1 Datensätzen verwendet";
    // hidden: true ist erlaubt
}
#[test] fn key_change_rewrites_templates_and_drafts_not_issued() {
    // Settings intro_text "{kunde.branche}", Rechnungsentwurf und gestellte Rechnung mit dem Platzhalter;
    // key branche → sektor: Settings und Entwurf enthalten "{kunde.sektor}", gestellte Rechnung unverändert
}
#[test] fn undo_latest_revision_only() {
    // umbenennen A→B, dann B→C: undo(nr von A→B) → Validation "nur die jüngste Änderung eines Felds";
    // undo(nr von B→C) → Beschriftung B, neue Revision; undo von FieldCreated → Feld archiviert
}
#[test] fn undo_refused_when_state_differs() { /* nach Typänderung ist undo der Umbenennung davor nicht möglich */ }
#[test] fn usage_lists_templates_drafts_and_records() { /* … */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_lifecycle`. Erwartet: FAIL.

- [ ] **Step 3: Implementieren.**
  - **Verträgliche Typwechsel:**

    | Von | Nach |
    |---|---|
    | Text, LongText, Email, Phone, Url | untereinander, nach Number und Amount, Select (Optionen aus den vorhandenen Werten), Date (Formate `TT.MM.JJJJ` oder ISO) |
    | Number | Amount, Text |
    | Amount | Number, Text |
    | Select | Text, MultiSelect |
    | Date, Boolean | Text |

    Alles andere: Validation.
  - **Ablauf `change_type`:** Sicherung, neue Spalte, umwandeln, alte Spalte per `DROP COLUMN` entfernen, `column` umhängen, Revision `FieldTypeChanged` mit Backup-Namen.
  - **`undoable`:** Gilt nur für die jüngste Revision eines Felds, nur wenn ihr `after` dem aktuellen Zustand entspricht, und nur für FieldCreated, FieldRenamed, FieldChanged, FieldReordered, FieldArchived, FieldRestored und OptionsChanged. FieldCreated zurücknehmen archiviert das Feld.
  - **Platzhalter-Ersetzung beim Schlüsselwechsel:** in den Einstellungstexten (Rechnung, Angebot, AB, jeweils Einleitung und Schluss) und in den `intro_text`/`closing_text` von Rechnungs- und Angebotsentwürfen.

- [ ] **Step 4: Run** `cargo test -p billings-core --test custom_lifecycle`. Erwartet: PASS.

- [ ] **Step 5: Commit** `feat(core): archive, delete, type change and undo for custom fields`

---

### Task 4: Konsistenzprüfung, unbekannte Typen, Filter, Listenansichten

**Files:**
- Modify: `crates/billings-core/src/services/custom_fields.rs`, `crates/billings-core/src/services/mod.rs` (`Core::open`), `crates/billings-core/src/model/custom.rs`
- Test: `crates/billings-core/tests/custom_filters.rs`

**Interfaces:**
- Consumes: Task 1–3.
- Produces:
  - `pub(crate) fn verify_schema(conn: &Connection) -> Result<()>`, aufgerufen in `Core::open` nach `migrate`.
  - `struct FieldFilter { field_id: Uuid, op: FilterOp }` mit
    ```
    enum FilterOp {
        Contains(String),
        Range { from: Option<String>, to: Option<String> },
        Is(bool),
        AnyOf(Vec<String>),
        LinkIs(Uuid),
        Empty(bool),
    }
    ```
    (serde tag `op`)
  - `filter_ids(&self, model, filters: Vec<FieldFilter>) -> Result<Vec<Uuid>>`: UND-verknüpft, nur nicht gelöschte Datensätze.
  - `struct ListView { columns: Vec<String>, sort: Option<ListSort> }`, `struct ListSort { column: String, descending: bool }`
  - `list_view(&self, list: &str) -> Result<Option<ListView>>`, `save_list_view(&self, list: &str, view: ListView) -> Result<()>`.
  - Erlaubte Listen: `customers`, `articles`, `projects`, `offers`, `invoices`, sonst Validation.

- [ ] **Step 1: Failing tests**

```rust
#[test] fn missing_column_marks_field_damaged() {
    // Feld anlegen, Core schließen, per rusqlite "ALTER TABLE customers_x DROP COLUMN <col>", neu öffnen
    // → fields() status Damaged, values() ignoriert es, nichts gelöscht
}
#[test] fn unknown_type_reads_as_unsupported() {
    // field_type per SQL auf "formula" setzen, neu öffnen → status Unsupported;
    // update_field / write mit Wert → Validation "Mit neuerer Billings-Version angelegt"
}
#[test] fn filter_contains_range_anyof_link_empty() {
    // Text contains (Groß/Klein egal), Number Range from "10" to "20" (numerisch, nicht lexikografisch: 9 < 10),
    // Date Range, Bool Is, Select AnyOf, MultiSelect AnyOf (json_each), LinkIs, Empty(true)
}
#[test] fn filter_excludes_soft_deleted() { /* … */ }
#[test] fn list_view_roundtrip_and_unknown_list() { /* … */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_filters`. Erwartet: FAIL.

- [ ] **Step 3: Implementieren.**
  - `verify_schema` vergleicht `custom_fields` mit `PRAGMA table_info(<ext>)` und setzt `damaged` neu: 1, wenn die Spalte fehlt, sonst 0. Es löscht nichts.
  - Status-Reihenfolge: Damaged > Unsupported > Archived > Active.
  - Zahlen- und Betragsfilter vergleichen per `CAST(col AS REAL)`.
  - Alle Werte gehen als gebundene Parameter in die Abfrage, Spaltennamen nur aus `custom_fields`.

- [ ] **Step 4: Run** `cargo test --workspace`. Erwartet: PASS.

- [ ] **Step 5: Commit** `feat(core): schema check, filters and list views for custom fields`

---

### Task 5: Platzhalter-Auflösung

**Files:**
- Create: `crates/billings-core/src/custom_text.rs` (in `lib.rs` registrieren)
- Test: `crates/billings-core/tests/custom_text.rs`

**Interfaces:**
- Produces:
  - `pub struct PlaceholderValues(pub BTreeMap<String, Option<String>>)`: Schlüssel `"<prefix>.<key>"`, `None` = bekanntes Feld ohne Wert.
  - `pub fn resolve(text: &str, values: &PlaceholderValues) -> Result<String, Vec<String>>`: `Err` mit den unbekannten Platzhaltern (ohne Klammern, in Reihenfolge, ohne Duplikate).
  - `pub fn placeholders(text: &str) -> Vec<String>`
  - `pub(crate) fn placeholder_values(conn: &Connection, models: &[(CustomModel, Option<Uuid>)], currency: &str) -> Result<PlaceholderValues>`: aktive Felder der genannten Modelle. Bei `None` als Datensatz sind alle Felder des Modells leer, zum Beispiel ohne Projekt.

- [ ] **Step 1: Failing tests**

```rust
#[test] fn replaces_known_placeholders() { /* "Kostenstelle: {rechnung.kostenstelle}" + Some("4711") → "Kostenstelle: 4711" */ }
#[test] fn empty_value_drops_whole_line() {
    // "Hallo\nKostenstelle: {rechnung.kostenstelle}\nGruß" + None → "Hallo\nGruß"
}
#[test] fn unknown_placeholder_is_reported() { /* "{kunde.tippfehler}" → Err(["kunde.tippfehler"]) */ }
#[test] fn legacy_placeholders_untouched() { /* "{Nummer} vom {Datum}" bleibt unverändert, kein Err */ }
#[test] fn only_lowercase_dotted_tokens_are_placeholders() { /* "{a}" und "{Kunde.X}" sind Literaltext */ }
#[test] fn no_project_means_empty_project_fields() { /* placeholder_values mit (Project, None) → alle projekt.* None */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_text`. Erwartet: FAIL.

- [ ] **Step 3: Implementieren.** Als Platzhalter gilt nur das Muster `\{(kunde|artikel|projekt|angebot|rechnung)\.[a-z][a-z0-9_]{0,39}\}`. Zeilen werden an `\n` getrennt.

- [ ] **Step 4: Run** `cargo test -p billings-core --test custom_text`. Erwartet: PASS.

- [ ] **Step 5: Commit** `feat(core): resolve custom field placeholders in document texts`

---

### Task 6: Rechnungen – Werte, Pflicht beim Stellen, Snapshot, PDF, E-Rechnung

**Files:**
- Modify: `crates/billings-core/src/model/invoice.rs`: `DraftInput.custom: Option<CustomValues>` und `InvoiceSnapshot.custom_fields: Vec<SnapshotField>` mit `#[serde(default)]`.
- Modify: `crates/billings-core/src/model/custom.rs`: `SnapshotField`.
- Modify: `crates/billings-core/src/services/{invoice,issue}.rs`, `crates/billings-core/src/pdf/document.rs`
- Test: `crates/billings-core/tests/custom_invoices.rs`

**Interfaces:**
- Consumes: Task 2 (`write_values`, `format_value`), Task 5.
- Produces:
  - `struct SnapshotField { model: CustomModel, key: String, label: String, field_type: FieldType, value: String, show_on_documents: bool }`
  - `pub(crate) fn attach_custom(conn: &Connection, inv: &Invoice, snap: &mut InvoiceSnapshot, strict: bool) -> Result<Vec<String>>`: füllt `custom_fields` für Kontakt, Projekt und Rechnung (nur nicht leere, aktive Felder), löst `intro_text`/`closing_text` auf und gibt unbekannte Platzhalter zurück. Bei `strict = false` (Vorschau) bleibt ein Text mit unbekanntem Platzhalter unaufgelöst stehen.

- [ ] **Step 1: Failing tests**

```rust
#[test] fn draft_saves_invoice_custom_values() { /* update_draft mit custom → values(Invoice, id) */ }
#[test] fn required_invoice_field_blocks_issue_not_save() {
    // Pflichtfeld Rechnung; update_draft ohne Wert ok; issue_check().issues enthält field "custom.<id>"; issue → Validation
}
#[test] fn unknown_placeholder_blocks_issue() { /* intro "{rechnung.gibtsnicht}" → issue_check issue auf "introText" */ }
#[test] fn issue_freezes_values_and_resolved_texts() {
    // Kontaktfeld "Branche"=IT (show_on_documents), Rechnungsfeld "Kostenstelle"=4711, intro "KSt {rechnung.kostenstelle}"
    // nach issue: snapshot.custom_fields enthält beide mit value, intro_text == "KSt 4711"
}
#[test] fn issued_invoice_unchanged_after_rename_archive_delete() {
    // nach issue: Feld umbenennen, archivieren, endgültig löschen, Kunde ändern → preview_svg identisch zu vorher
}
#[test] fn info_block_shows_document_fields_in_order() {
    // render_data(snapshot).info enthält ["Branche","IT"] vor ["Kostenstelle","4711"]; leere Felder fehlen;
    // show_on_documents=false fehlt
}
#[test] fn deleted_link_target_prints_placeholder_text() { /* Link-Feld am Kontakt auf gelöschten Kunden → "(gelöscht)" im Info-Block */ }
#[test] fn einvoice_note_contains_resolved_text() { /* XRechnung-XML enthält "KSt 4711", nicht "{rechnung.kostenstelle}" */ }
#[test] fn cancellation_copies_frozen_fields() { /* cancel → Snapshot des Stornos hat dieselben custom_fields wie das Original */ }
#[test] fn duplicate_copies_current_values() { /* duplicate → values(Invoice, neu) == aktuelle Werte der Quelle */ }
#[test] fn derived_drafts_start_empty() { /* offer.create_invoice, Abschlag (installment), Zeiterfassung → values(Invoice, neu) leer */ }
#[test] fn old_snapshot_without_custom_fields_reads() { /* Snapshot-JSON ohne "customFields" deserialisiert, preview klappt */ }
#[test] fn issued_values_are_read_only() { /* write_values auf gestellte Rechnung → NotDraft */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_invoices`. Erwartet: FAIL.

- [ ] **Step 3: Implementieren.**
  - `attach_custom` wird in `finalize` (strict) und in `preview_svg`/`preview_pdf` für Entwürfe (nicht strict) aufgerufen, jeweils nach `attach_offer`.
  - `check()` ergänzt Pflicht- und Platzhalter-Issues.
  - `render_data` hängt am Ende von `info` für jedes `SnapshotField` mit `show_on_documents` eine Zeile `[label, value]` an, in der Reihenfolge Kontakt, Projekt, Rechnung/Angebot und innerhalb nach `position`.
  - `cancel` kopiert `custom_fields` des Originals.
  - `duplicate` kopiert `values(Invoice, src)` in den neuen Entwurf.

- [ ] **Step 4: Run** `cargo test --workspace`. Erwartet: PASS.

- [ ] **Step 5: Commit** `feat(core): custom fields on invoices, frozen at issue`

---

### Task 7: Angebote und Auftragsbestätigungen

**Files:**
- Modify: `crates/billings-core/src/model/offer.rs`: `OfferInput.custom: Option<CustomValues>` und `OfferSnapshot.custom_fields: Vec<SnapshotField>` mit `#[serde(default)]`.
- Modify: `crates/billings-core/src/services/{offer,offer_pdf,confirmation}.rs`
- Test: `crates/billings-core/tests/custom_offers.rs`

**Interfaces:**
- Consumes: Task 5, 6 (`SnapshotField`, Info-Block in `render_data`).
- Produces: `pub(crate) fn attach_offer_custom(conn, offer: &Offer, snap: &mut InvoiceSnapshot, strict: bool) -> Result<Vec<String>>` (Kontakt, Projekt, Angebot).

- [ ] **Step 1: Failing tests**

```rust
#[test] fn offer_draft_saves_values() { /* … */ }
#[test] fn required_offer_field_blocks_finalize() { /* finalize → Validation "custom.<id>" */ }
#[test] fn accept_freezes_custom_fields() { /* OfferSnapshot.custom_fields gefüllt; spätere Änderung ändert PDF des angenommenen Angebots nicht */ }
#[test] fn confirmation_resolves_offer_and_customer_placeholders() {
    // AB-Text "Zu {Nummer}: {angebot.lieferwoche}" → "Zu AN-…: KW 12"; unbekannter Platzhalter → Validation
}
#[test] fn offer_placeholders_not_available_in_invoice_texts() { /* Rechnungsintro "{angebot.x}" → unbekannt */ }
#[test] fn offer_duplicate_copies_current_values() { /* … */ }
```

- [ ] **Step 2: Run** `cargo test -p billings-core --test custom_offers`. Erwartet: FAIL.
- [ ] **Step 3: Implementieren.** Die Muster sind dieselben wie in Task 6. `confirm()` löst zuerst `{Nummer}`/`{Datum}` auf (bestehendes `fill`), dann eigene Platzhalter.
- [ ] **Step 4: Run** `cargo test --workspace`. Erwartet: PASS.
- [ ] **Step 5: Commit** `feat(core): custom fields on offers and order confirmations`

---

### Task 8: Tauri-Commands

**Files:**
- Create: `apps/desktop/src-tauri/src/custom_fields.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: alle öffentlichen Methoden aus Task 1–4.
- Produces: diese Commands, jeweils 1:1 auf den Core, `async`, mit `State<'_, Core>`:

  | Command | Parameter |
  |---|---|
  | `custom_fields_list` | `model` |
  | `custom_field_create` | `model, input` |
  | `custom_field_update` | `id, patch` |
  | `custom_fields_reorder` | `model, ids` |
  | `custom_field_archive` | `id` |
  | `custom_field_restore` | `id` |
  | `custom_field_usage` | `id` |
  | `custom_field_delete` | `id` |
  | `custom_field_type_preview` | `id, to` |
  | `custom_field_change_type` | `id, to` |
  | `custom_revisions` | – |
  | `custom_revision_undo` | `nr` |
  | `custom_values` | `model, recordId` |
  | `custom_values_all` | `model` |
  | `custom_filter` | `model, filters` |
  | `list_view_get` | `list` |
  | `list_view_save` | `list, view` |

- [ ] **Step 1:** Commands schreiben und in `generate_handler!` eintragen.
- [ ] **Step 2: Run** `cargo clippy --workspace --all-targets -- -D warnings` und `cargo test --workspace`. Erwartet: sauber. Die TS-Typen in `ui/src/lib/api/generated` sind neu erzeugt (`git status` zeigt `CustomField.ts`, `CustomValue.ts` usw.).
- [ ] **Step 3: Commit** `feat(desktop): custom field commands`

---

### Task 9: UI-API und Testersatz

**Files:**
- Modify: `ui/src/lib/api/client.ts`, `ui/src/lib/api/tauri.ts`, `ui/src/lib/api/fake.ts`
- Test: `ui/src/lib/api/fake.custom.test.ts`

**Interfaces:**
- Consumes: Task 8 (Command-Namen), generierte Typen.
- Produces auf `Api`:

  | Methode | Rückgabe |
  |---|---|
  | `customFields(model)` | `Promise<CustomField[]>` |
  | `customFieldCreate(model, input)` | |
  | `customFieldUpdate(id, patch)` | |
  | `customFieldsReorder(model, ids)` | |
  | `customFieldArchive(id)` | |
  | `customFieldRestore(id)` | |
  | `customFieldUsage(id)` | |
  | `customFieldDelete(id)` | |
  | `customFieldTypePreview(id, to)` | |
  | `customFieldChangeType(id, to)` | |
  | `customRevisions()` | |
  | `customRevisionUndo(nr)` | |
  | `customValues(model, recordId)` | |
  | `customValuesAll(model)` | `Promise<Record<string, CustomValues>>` |
  | `customFilter(model, filters)` | `Promise<string[]>` |
  | `listViewGet(list)` | |
  | `listViewSave(list, view)` | |

  Außerdem nehmen die bestehenden `customersCreate/Update`, `articles…`, `projects…`, `invoicesUpdateDraft`, `offersUpdateDraft` `custom` mit, weil es Teil der generierten Inputs ist.
- Der Fake bildet nach: Schlüssel-Ableitung, Pflichtprüfung beim Speichern, `custom: undefined` = unverändert, Archivieren, Löschen nur archiviert, Undo nur jüngste Revision, Filter `contains`/`anyOf`/`empty`, Listenansichten. Fehlermeldungen wie im Core.

- [ ] **Step 1: Failing tests in `fake.custom.test.ts`**: Feld anlegen → Schlüssel abgeleitet, Kunde mit Wert anlegen, Update ohne `custom` behält den Wert, Pflichtfeld blockiert Speichern, Filter `contains`.
- [ ] **Step 2: Run** `cd ui && pnpm exec vitest run src/lib/api/fake.custom.test.ts`. Erwartet: FAIL.
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: Run** `cd ui && pnpm exec vitest run && pnpm exec svelte-check`. Erwartet: PASS, 0 Fehler.
- [ ] **Step 5: Commit** `feat(ui): custom field API and fake`

---

### Task 10: Einstellungen › Datenmodell

**Files:**
- Create: `ui/src/components/custom/DataModelSettings.svelte`, `ui/src/components/custom/FieldDialog.svelte`, `ui/src/components/custom/RevisionList.svelte`
- Modify: `ui/src/routes/Settings.svelte`: Reiter `value="datamodel"`, Beschriftung „Datenmodell“, zwischen „Daten“ und „Integrationen“.
- Test: `ui/src/routes/SettingsDataModel.test.ts`

**Interfaces:**
- Consumes: Task 9.

**Verhalten:**
- Links stehen die Modelle (Kontakt, Artikel, Projekt, Angebot, Rechnung). Rechts stehen zuerst die Systemfelder des Modells, gesperrt mit Schloss; die Liste ist fest in der Komponente. Darunter folgen die eigenen Felder, sortierbar per Ziehen und per Tastatur (Hoch/Runter-Knöpfe).
- **„Feld hinzufügen“** öffnet `FieldDialog`:
  - Beschriftung.
  - Schlüssel: live aus der Beschriftung vorgeschlagen, bis man ihn selbst ändert.
  - Typ, Pflicht, „Auf Dokumenten zeigen“. Den Schalter gibt es nicht bei Artikel.
  - Optionen bei Auswahl- und Mehrfachauswahl, Zielmodell bei Verknüpfung.
- **Bearbeiten** nutzt denselben Dialog. Der Typ ist dort nicht editierbar; stattdessen gibt es den Knopf „Typ ändern…“. Er zeigt die Vorschau „3 Werte lassen sich nicht umwandeln: …“ und den Hinweis „Vorher wird eine Sicherung angelegt.“
- **„Archivieren“** fragt vorher mit `usage`: „Wird in 2 Vorlagen und 1 Entwurf verwendet …“.
- **„Archivierte Felder“** ist ein aufklappbarer Bereich mit „Wiederherstellen“ und „Endgültig löschen…“. Die Rückfrage lautet: „Die Werte werden gelöscht. Vorher wird eine Sicherung angelegt.“
- Felder mit Status Damaged oder Unsupported tragen ein Abzeichen mit Erklärung und sind nur lesend.
- **„Verlauf“** zeigt `RevisionList`: Datum, Modell, Text wie „Feld „Branche“ angelegt“ und einen „Zurücknehmen“-Knopf, wo `undoable` ist.

- [ ] **Step 1: Failing tests** (mit Fake):
  - `adds_field_with_suggested_key`
  - `system_fields_are_locked`
  - `archive_shows_usage`
  - `delete_only_from_archived_with_backup_hint`
  - `type_change_shows_failures`
  - `undo_from_history`
  - `validation_error_shown_in_dialog`
- [ ] **Step 2: Run** `cd ui && pnpm exec vitest run src/routes/SettingsDataModel.test.ts`. Erwartet: FAIL.
- [ ] **Step 3: Implementieren** mit ui-sdk-Komponenten (Dialog, Tabs, Select, Switch).
- [ ] **Step 4: Run** `cd ui && pnpm exec vitest run && pnpm exec svelte-check`. Erwartet: PASS.
- [ ] **Step 5: Commit** `feat(ui): data model settings`

---

### Task 11: Formulare und Platzhalter in Editoren

**Files:**
- Create: `ui/src/components/custom/CustomFieldsSection.svelte`, `ui/src/components/custom/CustomFieldInput.svelte`, `ui/src/components/custom/PlaceholderMenu.svelte`
- Modify: `ui/src/components/CustomerDialog.svelte`, `ui/src/components/ProductDialog.svelte`, `ui/src/components/project/ProjectDialog.svelte`, `ui/src/routes/InvoiceEditor.svelte`, `ui/src/routes/OfferEditor.svelte`, `ui/src/routes/Settings.svelte` (Textvorgaben)
- Test: `ui/src/components/custom/CustomFieldsSection.test.ts`, Ergänzungen in `ui/src/routes/InvoiceEditor.test.ts`

**Interfaces:**
- Produces: `CustomFieldsSection` mit den Props `model: CustomModel`, `fields: CustomField[]`, `values: CustomValues` (bindable), `readonly: boolean`, `errors: Record<string, string>`.

**Verhalten:**
- Abschnitt „Weitere Angaben“ unter den Systemfeldern, nur aktive Felder, in Reihenfolge.
- Pflichtfelder sind markiert. Fehlt bei einem alten Datensatz ein Pflichtwert, steht am Feld „fehlt“.
- Zahl und Betrag akzeptieren `1,5`.
- Verknüpfung ist ein durchsuchbares Auswahlfeld über die Datensätze des Zielmodells.
- Gestellte Rechnungen zeigen den Abschnitt nur lesend.
- Speichern sendet `custom` nur, wenn der Abschnitt geladen ist; sonst bleibt es `undefined`.
- Neben Einleitungs- und Schlusstext (Rechnung, Angebot, AB, Vorgaben in den Einstellungen) gibt es ein Menü „Feld einfügen“. Es fügt `{prefix.key}` an der Cursorposition ein.
- Unbekannte Platzhalter: Hinweis unter dem Text, z. B. „Unbekanntes Feld: {kunde.tippfehler}“.

- [ ] **Step 1: Failing tests**:
  - `renders_fields_in_order_and_marks_required`
  - `german_decimal_input`
  - `readonly_for_issued_invoice`
  - `missing_required_on_old_record_is_marked`
  - `placeholder_menu_inserts_token`
  - `unknown_placeholder_hint`
  - `customer_save_without_section_keeps_values` (`custom` undefined)
- [ ] **Step 2: Run** die neuen Tests. Erwartet: FAIL.
- [ ] **Step 3: Implementieren.**
- [ ] **Step 4: Run** `cd ui && pnpm exec vitest run && pnpm exec svelte-check`. Erwartet: PASS.
- [ ] **Step 5: Commit** `feat(ui): custom fields in forms and placeholder menu`

---

### Task 12: Listen – Spalten und Filter

**Files:**
- Create: `ui/src/components/custom/ColumnPicker.svelte`, `ui/src/components/custom/CustomFilters.svelte`, `ui/src/lib/customColumns.ts`
- Modify: `ui/src/routes/Customers.svelte`, `ui/src/routes/Products.svelte`, `ui/src/routes/Projects.svelte`, `ui/src/components/offer/OfferList.svelte` (bzw. die Angebotsliste), `ui/src/components/InvoiceTable.svelte` / `ui/src/routes/Invoices.svelte`
- Test: `ui/src/components/custom/CustomColumns.test.ts`

**Interfaces:**
- Consumes: `customValuesAll`, `customFilter`, `listViewGet/Save`.
- Produces: `customColumns.ts` mit `formatCell(field: CustomField, value: CustomValue | undefined, lookups): string` und `compareCells(field, a, b): number`. Dieselbe Formatierung wie im Core, aber für die Anzeige: Zahlen mit Komma, Datum `TT.MM.JJJJ`.

**Verhalten:**
- Ein Knopf „Spalten“ öffnet die Auswahl der eigenen Felder als Spalten. Die Auswahl wird mit `listViewSave` gespeichert.
- Ein Klick auf eine eigene Spalte sortiert die Liste.
- „Filter“ bietet pro Feldtyp:
  - Text: enthält
  - Zahl, Betrag, Datum: von–bis
  - Ja/Nein
  - Auswahl, Mehrfachauswahl: ist eine von
  - Verknüpfung: ist
  - alle Typen: leer/nicht leer
- Aktive Filter erscheinen als Chips mit ×. Ausgewertet werden sie über `customFilter`; die Liste zeigt nur die zurückgegebenen IDs.

- [ ] **Step 1: Failing tests**:
  - `pick_column_shows_values_and_persists`
  - `sort_by_number_column_numeric`
  - `filter_chip_filters_and_clears`
  - `archived_field_column_disappears`
- [ ] **Step 2: Run**. Erwartet: FAIL.
- [ ] **Step 3: Implementieren**, zuerst in Kunden. Die anderen vier Listen nutzen dieselben Komponenten.
- [ ] **Step 4: Run** `cd ui && pnpm exec vitest run && pnpm exec svelte-check`. Erwartet: PASS.
- [ ] **Step 5: Commit** `feat(ui): custom field columns and filters in lists`

---

### Task 13: Doku und Gesamtprüfung

**Files:**
- Create: `docs/custom-fields.md`: Nutzersicht mit Felder anlegen, Typen, Platzhalter, Archivieren/Löschen, Verlauf, Altbestände, Grenzen (keine E-Rechnungs-Abbildung, Artikel nicht auf Dokumenten).
- Modify: `README.md`: ein Satz mit Link.

- [ ] **Step 1:** Doku schreiben. Wortlaut von Knöpfen und Meldungen 1:1 aus der UI übernehmen.
- [ ] **Step 2: Run**:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cd ui && pnpm exec vitest run && pnpm exec svelte-check`

  Erwartet: alles grün.
- [ ] **Step 3: Commit** `docs: custom fields guide`
