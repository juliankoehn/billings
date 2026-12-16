# iCloud- und CardDAV-Kontakte – Umsetzungsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Kontakte aus iCloud oder einem anderen CardDAV-Server übernehmen, die aktive Kontaktquelle unter Einstellungen › Integrationen wählen, Doppelte beim Übernehmen erkennen und Verknüpfungen beim Quellenwechsel neu zuordnen.

**Architecture:** Neues Crate `crates/billings-carddav` implementiert `billings_core::contact::ContactSource` über einen schlanken blockierenden CardDAV-Client. Der Core speichert Konto und aktive Quelle maschinenlokal und bekommt `matches`, `link_keeping` und `switch_source`. Die Desktop-App hält genau eine aktive Quelle in der `ContactRegistry`, liest Passwörter über eine `SecretStore`-Schnittstelle aus dem Schlüsselbund und führt Quellzugriffe in `spawn_blocking` aus. Die UI bekommt den Reiter „Integrationen“ und einen Dubletten-Schritt im Picker.

**Tech Stack:** Rust 2024 (Workspace), rusqlite, ts-rs, `ureq` 3 (rustls), `quick-xml`, `calcard`, `keyring` 3.6, `tiny_http` (nur Tests); Tauri 2; Svelte 5 mit ui-sdk, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-16-carddav-contacts-design.md` (baut auf `docs/superpowers/specs/2026-12-15-contacts-design.md` und `docs/contacts.md` auf).

## Global Constraints

- Regeln aus `AGENTS.md`: Fachlogik nur in `crates/billings-core`; Tauri-Befehle übersetzen nur; UI ruft nie `invoke` direkt, nur `ui/src/lib/api/` (inkl. `fake.ts`). Vor ui-sdk-Arbeit den ui-sdk-Skill und `ui/node_modules/@ui-sdk/svelte/docs/llms.txt` lesen.
- `billings-core` bekommt kein HTTP und keinen Betriebssystem-Code; `billings-carddav` kein Tauri und keinen Schlüsselbund.
- Passwörter nie in SQLite, Datenordner, Logs, Fehlermeldungen, `Debug`-Ausgaben oder im Frontend-Zustand nach dem Speichern.
- Nur `https://`; Basic-Auth nie über `http://`. Zeitlimit 20 s je Anfrage, User-Agent `Billings/<CARGO_PKG_VERSION>`.
- Kein Netz- und kein Schlüsselbund-Zugriff beim App-Start.
- Schlüsselbund-Eintrag: Dienst `pro.julian.billings.carddav`, Konto `username@host`.
- Konto, aktive Quelle und Verknüpfungen sind maschinenlokal (`machine_id`).
- Quellen-IDs: `mac-contacts` (besteht), `carddav` (neu).
- UI-Texte auf Deutsch, die in der Spec wörtlich genannten Meldungen unverändert übernehmen.
- Vor jedem Commit: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm --filter ui test`. Commits ohne Attribution, Conventional Commits.
- Voraussetzung: `main` ist grün. Der Fix liegt auf `fix/deps-hayro-ui-sdk` (`8fa5dc9`). Erst wenn er auf `main` ist, diesen Branch darauf rebasen; vorher sind 9 UI-Tests und der Rust-Build rot, unabhängig von dieser Arbeit.

## Review Focus

1. **Apple-vCards ohne Land oder mit Ländernamen** („Deutschland“, „Germany“) → Land wird `DE`; fehlt es ganz, zeigt der Picker den Validierungsfehler „Land fehlt“ statt abzustürzen. Test in Task 4 (`maps_country_names`) und Task 9 (`picker_shows_validation_for_contact_without_country`).
2. **Passwort mit Sonderzeichen/Umlauten** → Basic-Auth wird als UTF-8 base64 gesendet und funktioniert. Test in Task 5 (`basic_auth_encodes_utf8_password`).
3. **Multistatus mit 404-Teilantworten** (Karte zwischen PROPFIND und multiget gelöscht) → Karte wird übersprungen, kein Fehler. Test in Task 5 (`multiget_skips_missing_cards`).
4. **Großes Adressbuch** (250 Karten) → multiget in Stapeln à 100 (3 Anfragen), Suche liefert höchstens `limit`. Test in Task 5 (`multiget_batches_by_100`).
5. **Offline beim Abgleich** → `get` liefert `Err`, `check` meldet keinen Kunden als „nicht gefunden“. Test in Task 5 (`network_error_is_not_missing`) und Task 3 (`switch_refused_when_new_source_unavailable`).

---

### Task 1: Core – Konto, aktive Quelle, `can_open`

**Files:**
- Create: `crates/billings-core/src/db/sql/009_contact_accounts.sql`
- Modify: `crates/billings-core/src/db/mod.rs` (Migration eintragen)
- Create: `crates/billings-core/src/services/contact_account.rs`
- Modify: `crates/billings-core/src/services/mod.rs` (`Core::contact_accounts()`)
- Modify: `crates/billings-core/src/services/contact.rs` (aktive Quelle)
- Modify: `crates/billings-core/src/contact/mod.rs` (`ContactSourceInfo.can_open`), `contact/memory.rs`
- Test: `crates/billings-core/tests/contact_accounts.rs`

**Interfaces:**
- Produces:
  - SQL: `contact_accounts (machine_id TEXT, source TEXT, provider TEXT, server_url TEXT, username TEXT, addressbook_url TEXT NULL, created_at TEXT, updated_at TEXT, PRIMARY KEY (machine_id, source))`; `contact_settings (machine_id TEXT PRIMARY KEY, active_source TEXT NULL)`.
  - `pub enum CardDavProvider { ICloud, Generic }` (serde camelCase, TS-Export) mit `ICLOUD_URL = "https://contacts.icloud.com/"`.
  - `pub struct ContactAccount { source: String, provider: CardDavProvider, server_url: String, username: String, addressbook_url: Option<String>, created_at, updated_at }`.
  - `pub struct ContactAccountInput { provider, server_url: String, username: String, addressbook_url: Option<String> }` – bei `ICloud` wird `server_url` ignoriert und auf `ICLOUD_URL` gesetzt.
  - `ContactAccountService`: `get(&self, source: &str) -> Result<Option<ContactAccount>>`, `save(&self, source: &str, input: ContactAccountInput) -> Result<ContactAccount>`, `remove(&self, source: &str) -> Result<()>`.
  - `ContactService::active_source(&self, default: Option<&str>) -> Result<Option<String>>` (gespeichert, sonst `default`), `set_active_source(&self, source: Option<&str>) -> Result<()>` (nur intern und für Task 3; Validierung: `carddav` nur mit Konto).
  - `ContactSourceInfo { id, name, availability, can_open: bool }`; `MemoryContacts` liefert `can_open = true`.

- [ ] **Step 1: Tests schreiben** in `tests/contact_accounts.rs`:
  - `icloud_save_forces_icloud_url`: `save("carddav", {ICloud, server_url: "https://x", username: "a@icloud.com"})` → `server_url == "https://contacts.icloud.com/"`.
  - `generic_requires_https`: `server_url: "http://nc.example"` → `CoreError::Validation` mit Feld `serverUrl`; leerer `username` → Feld `username`.
  - `save_rejects_changing_identity`: nach erstem Speichern führt ein `save` mit anderem `username`, `server_url`, `provider` oder `addressbook_url` zu Validierung „Zum Ändern erst die Verbindung trennen“; identische Eingabe ist erlaubt (aktualisiert `updated_at`).
  - `remove_releases_links`: Kunde über `MemoryContacts::new("carddav", …)` verknüpfen, `remove("carddav")` → `link_of(customer) == None`, Konto `None`, Kunde unverändert vorhanden.
  - `remove_resets_active_source`: aktive Quelle `carddav`, `remove` → `active_source(None) == None`.
  - `active_source_defaults_and_persists`: `active_source(Some("mac-contacts")) == Some("mac-contacts")`; nach `set_active_source(None)` liefert `active_source(Some("mac-contacts")) == None` (gespeicherte Wahl „Keine“ schlägt Vorgabe – Spalte NULL bei vorhandener Zeile bedeutet „Keine“).
  - `carddav_needs_account`: `set_active_source(Some("carddav"))` ohne Konto → Validierung.
  - `migration_009_applies`: frische DB hat beide Tabellen.
- [ ] **Step 2:** `cargo test -p billings-core --test contact_accounts` → FAIL (Typen fehlen).
- [ ] **Step 3:** Migration, Typen und Dienst wie oben implementieren; alles mit `self.core.machine_id()` als Schlüssel. `can_open` in `ContactSourceInfo` ergänzen und in `apps/desktop/src-tauri/src/contacts.rs::infos()` vorerst mit `true` füllen (Task 6 baut das um), TS-Typen neu erzeugen.
- [ ] **Step 4:** Tests grün, gesamte Prüfkette grün.
- [ ] **Step 5:** Commit `feat(core): contact accounts and active contact source`.

### Task 2: Core – Doppelte erkennen, verknüpfen ohne Überschreiben

**Files:**
- Modify: `crates/billings-core/src/services/contact.rs`
- Test: `crates/billings-core/tests/contact_matches.rs`

**Interfaces:**
- Consumes: `Contact::fields(&LinkChoice)`, `store_link`, `ensure_free` (bestehend).
- Produces:
  - `pub enum MatchReason { Email, NameAndPostalCode }` und `pub struct CustomerMatch { customer_id: Uuid, customer_name: String, customer_number: String, reason: MatchReason }` (TS-Export).
  - `ContactService::matches(&self, contact: &Contact, choice: LinkChoice) -> Result<Vec<CustomerMatch>>`.
  - `ContactService::link_keeping(&self, customer_id: Uuid, source: &dyn ContactSource, external_id: &str, choice: LinkChoice) -> Result<Customer>`.

- [ ] **Step 1: Tests schreiben:**
  - `matches_by_any_email_case_insensitive`: Kunde `email = "Info@Max.de "`, Kontakt mit E-Mails `["privat@x.de", "info@max.de"]` → ein Treffer, `reason == Email`.
  - `matches_by_name_and_postal_code`: Kunde „Max  GmbH“, PLZ `50667`; Kontakt Organisation „max gmbh“, gewählte Adresse PLZ `50667` → Treffer `NameAndPostalCode`; andere PLZ → kein Treffer; ohne Firma wird der Ansprechpartner verglichen.
  - `matches_excludes_linked_and_deleted`: verknüpfter und gelöschter Kunde tauchen nicht auf.
  - `matches_orders_email_first_and_caps_at_5`: 7 passende Kunden → 5, E-Mail-Treffer zuerst; ein Kunde, der über beide Gründe passt, erscheint einmal als `Email`.
  - `link_keeping_leaves_customer_untouched`: Kunde Ort „Köln“, Kontakt Ort „Bonn“ → nach `link_keeping` Ort weiter „Köln“; `check(source)` liefert genau eine Änderung mit `FieldChange { field: City, billings: "Köln", contact: "Bonn" }`.
  - `link_keeping_respects_unique_contact`: Kontakt schon mit anderem Kunden verknüpft → Fehler wie bei `link`.
- [ ] **Step 2:** `cargo test -p billings-core --test contact_matches` → FAIL.
- [ ] **Step 3:** Implementieren. Normalisierung: `trim`, `to_lowercase`, Leerraumfolgen zu einem Leerzeichen. `link_keeping` speichert als `base` die `ContactFields` aus dem aktuellen Kunden (nicht aus dem Kontakt) und ändert `customers` nicht.
- [ ] **Step 4:** Tests und Prüfkette grün.
- [ ] **Step 5:** Commit `feat(core): duplicate matches and link without overwriting`.

### Task 3: Core – Quellenwechsel

**Files:**
- Modify: `crates/billings-core/src/services/contact.rs`
- Test: `crates/billings-core/tests/contact_switch.rs`

**Interfaces:**
- Consumes: `active_source`/`set_active_source` (Task 1).
- Produces:
  - `pub struct ReleasedCustomer { customer_id: Uuid, customer_name: String }`, `pub struct SwitchReport { relinked: u32, released: Vec<ReleasedCustomer> }` (TS-Export).
  - `ContactService::switch_source(&self, to: Option<&dyn ContactSource>) -> Result<SwitchReport>` – `None` = „Keine“. Alte Quelle = gespeicherte aktive Quelle; sie wird nicht befragt.

- [ ] **Step 1: Tests schreiben** (alte und neue Quelle jeweils `MemoryContacts`):
  - `relinks_by_uid_prefix`: alter Link `mac-contacts`/`"ABC-1:ABPerson"`, neue Quelle `carddav` enthält `"ABC-1"` → `relinked == 1`, `link_of` zeigt `carddav`/`"ABC-1"`; Kandidaten-IDs in dieser Reihenfolge: alte ID, alte ID ohne `":ABPerson"`, alte ID mit `":ABPerson"`.
  - `relinks_by_email`: keine ID passt, genau ein Kontakt hat die in `base.email` gespeicherte E-Mail → neu verknüpft. Kandidaten über `search(email, 25)` und `search(base-Anzeigename, 25)`, dann exakter E-Mail-Vergleich auf `get`.
  - `ambiguous_or_missing_is_released`: zwei Kontakte mit derselben E-Mail bzw. keiner → Kunde in `released`, nicht mehr verknüpft, Kundendaten unverändert.
  - `relinked_keeps_old_base`: nach Wechsel meldet `check` eine im neuen Kontakt abweichende Stadt als Änderung.
  - `switch_to_none_releases_all`.
  - `switch_refused_when_new_source_unavailable`: neue Quelle meldet `availability() != Available` → `CoreError::Contacts`, nichts geändert.
  - `switch_sets_active_source`.
- [ ] **Step 2:** `cargo test -p billings-core --test contact_switch` → FAIL.
- [ ] **Step 3:** Implementieren, alles in einer Transaktion je Wechsel; `Err` einer `get`/`search`-Abfrage bricht den Wechsel ab (nichts wird gelöst), `Ok(None)` zählt als „nicht gefunden“.
- [ ] **Step 4:** Tests und Prüfkette grün.
- [ ] **Step 5:** Commit `feat(core): switch contact source and relink`.

### Task 4: Crate `billings-carddav` – vCard-Abbildung

**Files:**
- Create: `crates/billings-carddav/Cargo.toml` (Workspace-Mitglied in `Cargo.toml` eintragen; Abhängigkeiten `billings-core`, `calcard`, `thiserror`)
- Create: `crates/billings-carddav/src/lib.rs`, `src/vcard.rs`
- Create: `crates/billings-carddav/tests/fixtures/*.vcf`, `tests/vcard.rs`

**Interfaces:**
- Consumes: `billings_core::contact::{Contact, ContactRef, PostalAddress, LabeledEmail, normalize_country}`.
- Produces: `pub fn map_vcard(source_id: &str, raw: &str, fallback_id: &str) -> Option<Contact>` – `external_id` = `UID`, sonst `fallback_id` (href relativ zum Adressbuch).

- [ ] **Step 1: Fixtures und Tests schreiben:**
  - `icloud_v3_full.vcf` (Apple-Export: `N`, `FN`, `ORG:Max GmbH;Vertrieb`, `item1.ADR;type=WORK;type=pref:;;Hauptstr. 1;Köln;;50667;Deutschland`, `item1.X-ABADR:de`, `EMAIL;type=INTERNET;type=WORK;type=pref:info@max.de`, gefaltete Zeile, maskiertes Komma) → `organization == "Max GmbH"`, Adresse `work`, `country == "DE"`, E-Mail `work` zuerst.
  - `maps_country_names`: „Germany“, „Deutschland“, „DE“ → `DE`; „Österreich“ → `AT`; „Schweiz“ → `CH`; unbekannt bleibt Text.
  - `x_ablabel_used_as_label`: `item2.ADR` mit `item2.X-ABLabel:Büro` → Label `büro`.
  - `group_card_skipped`: `X-ADDRESSBOOKSERVER-KIND:group` → `None`.
  - `no_uid_uses_fallback`.
  - `nextcloud_v4.vcf` (vCard 4.0, `ADR;TYPE=work`) wird gelesen.
  - `missing_country_stays_empty`: `ADR` ohne Land → `country == ""`.
- [ ] **Step 2:** `cargo test -p billings-carddav --test vcard` → FAIL.
- [ ] **Step 3:** Implementieren mit `calcard` (tolerantes Parsen). Postfach/Zusatzfeld werden der Straße vorangestellt, durch Komma getrennt. Ländernamen-Tabelle in `vcard.rs` vor `normalize_country`.
- [ ] **Step 4:** Tests und Prüfkette grün.
- [ ] **Step 5:** Commit `feat(carddav): map vCards to contacts`.

### Task 5: `billings-carddav` – Client, Discovery, `CardDavSource`

**Files:**
- Modify: `crates/billings-carddav/Cargo.toml` (`ureq` 3 mit rustls, `quick-xml`, `base64`; dev: `tiny_http`)
- Create: `src/http.rs` (Anfragen, Auth, Redirects), `src/discovery.rs`, `src/source.rs`
- Test: `tests/mock/mod.rs` (Mock-Server über `tiny_http` mit aufgezeichneten iCloud-Antworten), `tests/discovery.rs`, `tests/source.rs`

**Interfaces:**
- Consumes: `map_vcard` (Task 4); `CardDavProvider` (Task 1).
- Produces:
  - `pub struct Credentials { pub username: String, pub password: String }` mit eigenem `Debug`, das das Passwort als `"***"` ausgibt.
  - `pub struct AddressBookInfo { pub url: String, pub name: String, pub count: u32 }`.
  - `pub enum CardDavError { Auth, Network(String), NotCardDav, NoAddressbook, InsecureUrl }` (`thiserror`, Texte aus der Spec).
  - `pub fn discover(start_url: &str, creds: &Credentials) -> Result<Vec<AddressBookInfo>, CardDavError>`.
  - `pub trait PasswordProvider: Send + Sync { fn password(&self) -> Option<String>; }`
  - `pub struct CardDavSource` mit `pub fn new(provider: CardDavProvider, server_url: String, username: String, addressbook_url: String, password: Box<dyn PasswordProvider>, opener: Option<Box<dyn Fn(&str) + Send + Sync>>) -> Self`; implementiert `ContactSource` mit `id() == "carddav"`, `name()` = „iCloud-Kontakte“ bzw. „CardDAV (host)“.
  - `CardDavSource::can_open(&self) -> bool` (`true` nur bei iCloud mit Öffner).

- [ ] **Step 1: Discovery-Tests schreiben:**
  - `discovers_icloud_via_principal_and_redirect`: Start `/` → `current-user-principal` → Home-Set auf zweitem Mock-Host (simuliert `pNN-contacts`) → ein Adressbuch ohne `displayname` → `name == "Kontakte"`, `count` korrekt; Zugangsdaten am zweiten Host mitgesendet.
  - `falls_back_to_well_known`: Startpunkt antwortet 404 → `/.well-known/carddav` wird versucht.
  - `unauthorized_is_auth_error`: 401 → `CardDavError::Auth`.
  - `http_url_rejected`: `http://…` → `InsecureUrl`, keine Anfrage gesendet.
  - `redirect_to_http_refused`: Redirect auf `http://` → `InsecureUrl`.
  - `basic_auth_encodes_utf8_password`: Passwort `"pä§s wört"` → Mock sieht `Authorization: Basic <base64(utf8("user:pä§s wört"))>`.
  - `sends_user_agent`: Header beginnt mit `Billings/`.
- [ ] **Step 2: Quellen-Tests schreiben:**
  - `contract_holds`: `assert_contact_source_contract(&source, &known)` gegen den Mock.
  - `refresh_uses_etags`: zweiter Abruf nach Ablauf des Caches lädt per multiget nur die Karte mit geänderter ETag (Mock zählt angefragte hrefs).
  - `cache_valid_for_60s`: zwei `get` direkt nacheinander → ein PROPFIND (Uhr injizierbar über `CardDavSource::with_clock`, nur `#[cfg(test)]`/Feature `test-util`).
  - `multiget_batches_by_100`: 250 Karten → 3 multiget-Anfragen; `search("", 25).len() == 25`.
  - `multiget_skips_missing_cards`: Multistatus mit einer 404-`propstat` → übrige Karten da, kein Fehler.
  - `network_error_is_not_missing`: Mock gestoppt → `get` liefert `Err(ContactError::Other(_))`, nicht `Ok(None)`.
  - `auth_failure_sets_denied`: 401 beim Laden → `Err(PermissionDenied)` und danach `availability() == Denied`.
  - `no_password_is_denied`: `PasswordProvider` liefert `None` → `request_access() == Ok(Denied)`.
  - `availability_does_no_io`: frische Quelle → `availability() == Available`, Mock hat keine Anfrage gesehen, `PasswordProvider` wurde nicht gefragt.
  - `search_matches_name_company_email`: Groß-/Kleinschreibung egal.
  - `open_in_app_icloud_opens_web`: Öffner bekommt `https://www.icloud.com/contacts/`; bei `Generic` → `Err(Unavailable)`.
- [ ] **Step 3:** Tests laufen lassen → FAIL.
- [ ] **Step 4:** Implementieren. Anfragen: `PROPFIND` (Depth 0/1), `REPORT addressbook-multiget`; XML mit Namespaces `DAV:` und `urn:ietf:params:xml:ns:carddav` über `quick-xml`. Redirects selbst folgen (max. 5), nur `https`, gleiche Zugangsdaten. Cache `Mutex<Cache { loaded_at, cards: HashMap<String /*external_id*/, (String /*href*/, String /*etag*/, Contact)> }>`, Gültigkeit 60 s. Passwort beim ersten Zugriff über `PasswordProvider` holen und im Speicher halten. Keine Inhalte loggen.
- [ ] **Step 5:** Tests und Prüfkette grün.
- [ ] **Step 6:** Commit `feat(carddav): discovery, sync cache and contact source`.

### Task 6: Desktop – Schlüsselbund, Registry, Befehle

**Files:**
- Modify: `apps/desktop/src-tauri/Cargo.toml` (`billings-carddav`, `keyring = { version = "3.6", features = ["apple-native", "windows-native", "linux-native-sync-persistent"] }`)
- Create: `apps/desktop/src-tauri/src/secrets.rs`
- Modify: `apps/desktop/src-tauri/src/contacts.rs`, `src/lib.rs`
- Create: `apps/desktop/src-tauri/src/integrations.rs`
- Test: Unit-Tests in `contacts.rs`, `integrations.rs`, `secrets.rs`

**Interfaces:**
- Consumes: Tasks 1–3, 5.
- Produces:
  - `pub trait SecretStore: Send + Sync { fn get(&self, account: &str) -> Result<Option<String>, String>; fn set(&self, account: &str, secret: &str) -> Result<(), String>; fn delete(&self, account: &str) -> Result<(), String>; }`, `KeyringStore` (Dienst `pro.julian.billings.carddav`), `MemoryStore` (Tests). Fehlt ein Schlüsselbund, liefert `set` `Err("Kein Schlüsselbund gefunden – Passwort kann nicht sicher gespeichert werden")`.
  - `ContactRegistry { active: RwLock<Option<Arc<dyn ContactSource>>>, can_open: … }` mit `active() -> R<Arc<dyn ContactSource>>`, `set_active(Option<Arc<dyn ContactSource>>)`, `infos() -> Vec<ContactSourceInfo>` (0 oder 1 Eintrag, `can_open` aus der Quelle). `ContactRegistry::get(id)` liefert die aktive Quelle, wenn die ID passt, sonst Fehler.
  - `fn build_source(core: &Core, id: &str, secrets: Arc<dyn SecretStore>, app: &AppHandle) -> Option<Arc<dyn ContactSource>>` – ohne Netz- und Schlüsselbund-Zugriff (Passwort lazy über `PasswordProvider`).
  - Start: `active_source(default)` mit `default = Some("mac-contacts")` nur unter macOS.
  - Befehle (camelCase-Argumente):
    - `integrations_contacts_get() -> ContactsIntegration { active: Option<String>, macAvailable: bool, carddav: Option<ContactAccount>, hasPassword: bool }` – `hasPassword` liest den Schlüsselbund (nur dieser Befehl und nur beim Öffnen des Reiters).
    - `integrations_carddav_test(input: ContactAccountInput, password: Option<String>) -> Vec<AddressBookInfo>`; Fehler als `CoreError::Contacts` mit Präfix `auth:`, `network:`, `notCardDav:`, `noAddressbook:`, `insecure:`.
    - `integrations_carddav_save(input, password: Option<String>) -> ContactAccount` – Passwort nur setzen, wenn übergeben.
    - `integrations_carddav_remove()` – Konto, Verknüpfungen, Schlüsselbund-Eintrag; ist CardDAV aktiv, Registry leeren.
    - `contacts_switch_source(to: Option<String>) -> SwitchReport` – baut neue Quelle, ruft `request_access`, dann `Core::contacts().switch_source`, setzt Registry.
    - `contacts_matches(externalId, choice) -> Vec<CustomerMatch>`, `contacts_link_keeping(customerId, externalId, choice) -> Customer`.
    - `integrations_open_apple_account()` – öffnet fest `https://account.apple.com` über `tauri-plugin-opener` (keine freie URL aus dem Frontend).
  - Alle Befehle, die eine Quelle befragen (`contacts_search`, `contacts_get`, `contacts_check`, `contacts_link*`, `contacts_create_customer`, `contacts_resolve`, `contacts_switch_source`, `integrations_carddav_test`), laufen in `tauri::async_runtime::spawn_blocking` mit `AppHandle`-Klon und `app.state::<Core>()` im Closure.

- [ ] **Step 1: Tests schreiben:**
  - `registry_has_at_most_one_source` und `set_active_replaces_source`.
  - `build_source_does_not_touch_secrets`: `MemoryStore` mit Zähler → nach `build_source("carddav", …)` 0 Zugriffe.
  - `memory_store_roundtrip`.
  - `test_error_prefixes`: `CardDavError::Auth` → Meldung beginnt mit `auth:`.
- [ ] **Step 2:** `cargo test -p billings-desktop` → FAIL.
- [ ] **Step 3:** Implementieren und in `lib.rs` registrieren (Registry nach `Core::open` im `setup` aufbauen statt per `.manage(...)` vorher).
- [ ] **Step 4:** Tests und Prüfkette grün.
- [ ] **Step 5:** Commit `feat(desktop): carddav integration, keychain and active source`.

### Task 7: UI – API-Schicht

**Files:**
- Modify: `ui/src/lib/api/client.ts`, `ui/src/lib/api/tauri.ts`, `ui/src/lib/api/fake.ts`, `ui/src/lib/api/generated/*` (über ts-rs)
- Test: `ui/src/lib/api/fake.contacts.test.ts`

**Interfaces:**
- Produces in `BillingsApi`:
  - `integrationsContactsGet(): Promise<ContactsIntegration>`
  - `integrationsCarddavTest(input: ContactAccountInput, password: string | null): Promise<AddressBookInfo[]>`
  - `integrationsCarddavSave(input: ContactAccountInput, password: string | null): Promise<ContactAccount>`
  - `integrationsCarddavRemove(): Promise<void>`
  - `contactsSwitchSource(to: string | null): Promise<SwitchReport>`
  - `contactsMatches(externalId: string, choice: LinkChoice): Promise<CustomerMatch[]>`
  - `contactsLinkKeeping(customerId: string, externalId: string, choice: LinkChoice): Promise<Customer>`
  - `integrationsOpenAppleAccount(): Promise<void>`
- Fake: Passwort `"richtig"` ist gültig, alles andere wirft `"auth: Anmeldung fehlgeschlagen"`; `macAvailable` per Fake-Option; Wechsel nutzt dieselben Regeln (UID-Präfix, E-Mail).

- [ ] **Step 1:** Fake-Tests: erfolgreicher Test liefert ein Adressbuch „Kontakte“; falsches Passwort wirft mit Präfix `auth:`; `save` ohne Passwort behält das alte; `remove` setzt `active` auf `null`; `contactsMatches` findet per E-Mail.
- [ ] **Step 2:** `pnpm --filter ui test fake.contacts` → FAIL.
- [ ] **Step 3:** Implementieren.
- [ ] **Step 4:** Grün.
- [ ] **Step 5:** Commit `feat(ui): api for contact integrations`.

### Task 8: UI – Reiter „Integrationen“

**Files:**
- Create: `ui/src/components/ContactsIntegration.svelte`
- Modify: `ui/src/routes/Settings.svelte` (Tab `integrations` zwischen „Daten“ und „Info“), `ui/src/lib/router.svelte.ts` (Route `settings/integrations` → `{ name: "settings"; tab?: string }`)
- Test: `ui/src/routes/SettingsIntegrations.test.ts`

**Interfaces:**
- Consumes: Task 7.
- Produces: Route `#/settings/integrations` öffnet den Reiter (für den Hinweis in Task 9).

- [ ] **Step 1: Tests schreiben:**
  - `shows_mac_option_only_when_available`.
  - `icloud_test_success_shows_count`: Apple-ID + „richtig“ → „Verbunden – Adressbuch „Kontakte“, n Kontakte“.
  - `wrong_password_shows_auth_message`: Text „Anmeldung fehlgeschlagen. Erzeuge ein neues App-Passwort – nach einer Änderung des Apple-ID-Passworts werden alle App-Passwörter ungültig.“
  - `save_clears_password_field`: danach leeres Feld und Hinweis „gespeichert im Schlüsselbund“.
  - `identity_fields_readonly_when_saved`.
  - `switch_with_links_asks_and_reports`: bestehende Mac-Verknüpfungen → Rückfrage, danach „12 von 14 Kunden neu verknüpft“ bzw. Liste der nicht gefundenen mit Links.
  - `disconnect_asks_first`.
  - `generic_server_requires_url`.
  - `route_opens_integrations_tab`.
- [ ] **Step 2:** `pnpm --filter ui test SettingsIntegrations` → FAIL.
- [ ] **Step 3:** Implementieren mit vorhandenen ui-sdk-Bausteinen (Radio-Gruppe, `TextField`, Button, Bestätigungsdialog wie in `Customers.svelte`); Link „App-spezifisches Passwort bei account.apple.com erzeugen“ ruft `integrationsOpenAppleAccount()`. Auswahl wird erst nach erfolgreichem Test und Speichern wirksam.
- [ ] **Step 4:** Grün, Prüfkette grün.
- [ ] **Step 5:** Commit `feat(ui): integrations settings tab`.

### Task 9: UI – Dubletten im Picker, Öffnen-Button, abgelaufene Anmeldung

**Files:**
- Modify: `ui/src/components/ContactPickerDialog.svelte`, `ui/src/routes/CustomerDetail.svelte`, `ui/src/routes/Customers.svelte`
- Test: `ui/src/routes/CustomersContacts.test.ts`, `ui/src/routes/CustomerDetailContacts.test.ts`

**Interfaces:**
- Consumes: Task 7 (`contactsMatches`, `contactsLinkKeeping`), `ContactSourceInfo.canOpen`.

- [ ] **Step 1: Tests schreiben:**
  - `picker_offers_existing_customer`: Treffer → Auswahl „Max GmbH · K-0012 · gleiche E-Mail“ / „Neu anlegen“; „Weiter“ mit Treffer ruft `contactsLinkKeeping` und öffnet danach den Änderungsdialog, falls `contactsCheck` Abweichungen für diesen Kunden meldet.
  - `picker_without_matches_goes_to_form`.
  - `picker_shows_validation_for_contact_without_country`: Fehler „Land fehlt“ sichtbar, Dialog bleibt offen.
  - `open_button_hidden_when_cannot_open`.
  - `expired_login_hint_links_to_settings`: `contactsCheck` wirft und `contactsSources` meldet `carddav` mit `denied` → „iCloud-Anmeldung abgelaufen – in den Einstellungen erneuern“ mit Link `#/settings/integrations`.
- [ ] **Step 2:** → FAIL.
- [ ] **Step 3:** Implementieren.
- [ ] **Step 4:** Grün, Prüfkette grün.
- [ ] **Step 5:** Commit `feat(ui): duplicate check in contact picker`.

### Task 10: Dokumentation und manuelle Prüfung

**Files:**
- Modify: `docs/contacts.md` (CardDAV-Abschnitt von „Skizze“ zu beschrieben: Crate, Cache, Kennung = UID, Passwort/Schlüsselbund, aktive Quelle, Dubletten, Quellenwechsel, maschinenlokale Tabellen für den Datenordner-Sync)
- Modify: `README.md` (eine Zeile zur iCloud-/CardDAV-Anbindung)

- [ ] **Step 1:** Doku schreiben; `crates/billings-core/tests/contact_docs.rs` bleibt grün.
- [ ] **Step 2:** Manuelle Prüfliste in `docs/contacts.md` ergänzen und mit einem echten iCloud-Konto durchgehen (Julian gibt Apple-ID und App-Passwort selbst ein): Test, Speichern, Neustart ohne Netz- und Schlüsselbund-Abfrage bis zum ersten Zugriff, Übernehmen mit und ohne Dublette, Ort in iCloud ändern → Abgleich, Wechsel Mac ↔ iCloud (auf einem Mac), App-Passwort widerrufen → Hinweis.
- [ ] **Step 3:** Commit `docs: carddav contacts`.
