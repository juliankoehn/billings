# Adressbuch-Anbindung für Billings – Design

Stand: 2026-12-15 · Status: zur Freigabe · Repo: Fork von `juliankoehn/billings` (Konto `kikmedia`), Branch `feat/contacts`; die Datei wandert beim Start der Umsetzung nach `docs/superpowers/specs/` im Fork.

## Ziel und Warum

Kundenstammdaten sollen nicht doppelt gepflegt werden. Das Adressbuch (zuerst das Mac-eigene) bleibt die Quelle für Kontaktdaten; Billings übernimmt daraus neue Kunden, hält sie aktuell und fragt bei Änderungen nach. Die Anbindung ist betriebssystemunabhängig gebaut, damit weitere Adressbücher (Linux, CardDAV, vCard) später als Adapter andocken und die geplante Web-Variante und der MCP-Server dieselbe Logik nutzen.

Gewünschtes Verhalten (Nutzerin):
1. Neue Kunden aus dem Adressbuch übernehmen.
2. Änderungen an Kontaktdaten erfolgen im Adressbuch; Billings-Felder verknüpfter Kunden sind gesperrt, ein Button „Im Adressbuch bearbeiten“ öffnet den Kontakt.
3. Unterschiede löst Billings auf Nachfrage („Ich habe neue Kontaktdaten gefunden“), feldweise übernehmen oder behalten.
4. Zusätzlich: Kontaktschnittstelle, Mac-Adapter, Dokumentation für weitere Adapter, Vorbereitung für den späteren Sync zwischen Rechnern.

## Nicht-Ziele

- Nichts wird ins Adressbuch zurückgeschrieben.
- Keine Telefonnummern, Gruppen, Fotos, Geburtstage; keine Kontakte für Angebots- oder Projektfelder.
- Keine Adapter für Linux, Windows, CardDAV oder vCard in dieser Runde (nur dokumentiert und mit Referenz-Fake getestet).
- Kein Hintergrund-Dienst und keine Echtzeit-Benachrichtigung; geprüft wird beim Start und auf Knopfdruck.
- Kein eigener Sync-Mechanismus (nur vorbereitet).

## Anti-Ziele

- Kundendaten werden still überschrieben.
- Eine gestellte Rechnung ändert sich (Snapshots bleiben unberührt).
- Die Berechtigungsabfrage des Betriebssystems erscheint ohne Anlass.
- Betriebssystem-Code landet in `billings-core`.

## Ausgangslage

`billings-core` (Fachlogik, kennt weder Tauri noch HTTP), `apps/desktop/src-tauri` (Tauri-Befehle, übersetzen nur), `ui` (Svelte 5, ruft nur `ui/src/lib/api/` auf). Kunden: `customers` mit `company_name`, `contact_name`, `street`, `postal_code`, `city`, `country`, `email` u. a., IDs UUIDv7, Zeitstempel als Text; Migrationen `001`–`007` in `crates/billings-core/src/db/sql`. TypeScript-Typen entstehen per `ts-rs` in `ui/src/lib/api/generated`. Es gibt keinen Kontakte-Code und keine Plattform-Berechtigungen in der Tauri-Konfiguration.

## Ansätze

- A: nur macOS, fest in die App. Schnell, aber jede weitere Plattform von vorn.
- B: nur vCard/CardDAV. Läuft überall, erreicht aber lokale Mac-Kontakte nicht und kann keinen Kontakt in der Kontakte-App öffnen.
- **C (gewählt): Schnittstelle im Core, Mac-Adapter in der Desktop-App, weitere Adapter später.**

## Entscheidungen

**Core (`billings-core`, ohne Betriebssystem-Code)**
- `model/contact.rs`: `ContactSummary { reference: ContactRef, label: String }`; `Contact { reference, given_name, family_name, organization, addresses: Vec<PostalAddress>, emails: Vec<String> }`; `ContactRef { source: String, external_id: String }`; `ContactFields { company_name, contact_name, street, postal_code, city, country (ISO-2), email }` als die abgeleiteten Kundenfelder. Regel: Firma = Organisation; Ansprechpartner = „Vorname Nachname“; Adresse = Arbeitsadresse, sonst erste; E-Mail = Arbeits-, sonst erste. Gibt es mehrere Adressen/E-Mails, wählt die Nutzerin beim Verknüpfen, die Wahl wird in der Verknüpfung gespeichert.
- Schnittstelle `ContactSource` (`Send + Sync`): `id() -> &'static str`, `name() -> String`, `availability() -> Availability { Available, NeedsPermission, Denied, Unsupported }`, `request_access() -> Result<Availability>`, `search(query, limit) -> Result<Vec<ContactSummary>>`, `get(external_id) -> Result<Option<Contact>>`, `open_in_app(external_id) -> Result<()>`. Der Core hält keine Quelle fest; Dienste bekommen `&dyn ContactSource` übergeben.
- Migration `008_contacts.sql`: Tabelle `contact_links (customer_id, machine_id, source, external_id, address_key, email, base TEXT /* JSON ContactFields des zuletzt gesehenen Kontakts */, linked_at, checked_at, PRIMARY KEY (customer_id, machine_id))` mit `ON DELETE CASCADE`; Tabelle `app_meta (key, value)`; `Core::open` legt `machine_id` (UUIDv7) einmalig an.
- `services/contact.rs` (`Core::contacts()`): `create_customer(source, external_id, extra: CustomerExtras) -> Customer` (Steuermodus, Zahlungsziel usw. wie im Kundenformular), `link(customer_id, source, external_id, address_key, email)`, `unlink(customer_id)`, `link_of(customer_id) -> Option<LinkInfo>`, `check(source) -> Vec<ContactChange>`, `resolve(customer_id, decisions: Vec<FieldDecision { field, take: bool }>)`.
- Abgleich: Verglichen wird der aktuelle Kontakt mit `base`, dem beim letzten Abgleich gesehenen Kontaktstand. Nur wenn sich der Kontakt seit `base` geändert hat, gibt es eine Meldung `ContactChange { customer_id, customer_name, fields: Vec<FieldChange { field, billings, contact }>, status: Changed | ContactMissing }`. `resolve` setzt je Feld „Übernehmen“ (Kundenfeld := Kontaktwert) oder „Behalten“ (nichts) und setzt `base` in beiden Fällen auf den aktuellen Kontakt, damit dieselbe Änderung nicht erneut gemeldet wird. Fehlt der Kontakt, bietet Billings „Verknüpfung lösen“ oder „Behalten“.
- Sperre: `CustomerService::update` lehnt Änderungen an den sechs Kontaktfeldern ab, solange eine Verknüpfung auf dieser Maschine besteht (Validierungsfehler „Wird vom Adressbuch geführt“); Kundennummer, USt-ID, Steuermodus, Leitweg-ID, Zahlungsziel, Zahlungswege, Notiz bleiben frei editierbar. `resolve` und `link` setzen die Felder über einen internen Pfad.
- Gestellte Rechnungen bleiben unberührt (Snapshot).

**Mac-Adapter (`apps/desktop/src-tauri`, nur `cfg(target_os = "macos")`)**
- `contacts_mac.rs`: `MacContacts` über `objc2-contacts` (CNContactStore; Schlüssel Vorname, Nachname, Organisation, Postadressen, E-Mails, Kennung). Zugriff erst beim ersten Verknüpfen oder Abgleich anfragen, nie beim Start ohne vorhandene Verknüpfung. `open_in_app` öffnet `addressbook://<Kennung>`.
- App-Konfiguration: `NSContactsUsageDescription` (deutscher Text) und Entitlement `com.apple.security.personal-information.addressbook` für das gebündelte, signierte Programm. Hinweis: Die Berechtigungsabfrage erscheint zuverlässig nur im gebauten `.app`, nicht in `pnpm dev`.
- Tauri-Befehle (nur übersetzen): `contacts_availability`, `contacts_request_access`, `contacts_search`, `contacts_create_customer`, `contacts_link`, `contacts_unlink`, `contacts_check`, `contacts_resolve`, `contacts_open`. Auf Systemen ohne Adapter liefert `contacts_availability` `Unsupported`, und die Oberfläche blendet die Funktionen aus.

**Oberfläche (`ui`)**
- Kundenliste: Aktion „Aus Adressbuch übernehmen“ (Suche, Auswahl, ggf. Adress-/E-Mail-Wahl, restliche Felder wie im Kundenformular).
- Kundendetail: Kennzeichen „Mit Adressbuch verknüpft“, Kontaktfelder gesperrt, Button „Im Adressbuch bearbeiten“, Aktion „Verknüpfung lösen“ (mit Rückfrage), bei nicht verknüpften Kunden „Mit Adressbuch verknüpfen“.
- Abgleich: beim Start und über „Abgleichen“ in der Kundenliste; Hinweis „Ich habe neue Kontaktdaten gefunden (n)“, Dialog je Kunde mit Alt/Neu je Feld und „Übernehmen“/„Behalten“. Nur über `ui/src/lib/api/` (inkl. `fake.ts`).

**Sync vorbereiten**
- Verknüpfungen sind maschinenlokal (`machine_id` im Schlüssel) und gehören nicht in einen späteren Sync; Kundendaten selbst bleiben normale, synchronisierbare Daten. Auf einer anderen Maschine erscheinen die Kunden daher zunächst unverknüpft (bearbeitbar) mit der Aktion „Auf diesem Rechner verknüpfen“. Alle IDs UUIDv7 und Zeitstempel als Text bleiben die Konvention. Offener Punkt für die Sync-Arbeit (dokumentiert, nicht gelöst): Ob die Sperre als synchronisiertes Merkmal am Kunden mitwandern soll.

**Dokumentation für weitere Adapter**
- `docs/contacts.md`: Zweck und Datenfluss, die Schnittstelle Methode für Methode samt Regeln (Kennung muss stabil sein; `get` liefert `None` bei gelöschtem Kontakt; `search` darf nie die ganze Datenbank liefern; Fehler nie als Datenverlust deuten), Schritt-für-Schritt „Adapter anlegen und registrieren“, Berechtigungen, Testen mit dem Referenz-Fake `FakeContacts` und einem wiederverwendbaren Konformitätstest (`contact_source_contract`), Skizzen für Linux (Evolution Data Server über D-Bus), vCard-Datei und CardDAV, Hinweise zum Sync.

**Fork-Ablauf**
- `gh repo fork juliankoehn/billings --clone=false`, Klon neben `source-billings-mac`, Branch `feat/contacts` von `main`. Conventional Commits; lokal vor jedem Commit `cargo fmt --all --check`, `cargo clippy`, `cargo test --workspace`, `pnpm --filter ui test` (wie in der CI des Upstream). Der Fork bleibt ein GitHub-Fork; das Upstream-Repo hat keine Lizenzdatei (`UNLICENSED`), deshalb keine Weitergabe gebauter Programme ohne Zustimmung des Maintainers. Ein PR an das Upstream-Repo ist nicht Teil dieser Runde und nur auf ausdrücklichen Wunsch.

## Tests

Core: Link/Unlink, Anlage aus Kontakt, Abgleich (keine Änderung, Änderung, mehrere Felder, Kontakt fehlt), `resolve` (Übernehmen, Behalten, `base`-Fortschreibung), Sperre in `CustomerService::update`, Migration und `machine_id`, Konformitätstest gegen `FakeContacts`. UI: Vitest mit Fake-API für Übernahme, Sperre, Abgleichsdialog. Mac-Adapter: reine Abbildung CNContact→`Contact` als Test ohne Berechtigung; ein `#[ignore]`-Test mit echten Kontakten und eine manuelle Prüfliste (Berechtigung, Suche, Verknüpfen, Button „Im Adressbuch bearbeiten“, Änderung abgleichen).

## Dem Bauenden überlassen

Genaue Feldregeln bei Sonderfällen (mehrere Organisationen, fehlendes Land), Textfassungen der Meldungen, Gestaltung der Dialoge, Aufteilung in Dateien, `FakeContacts`-Details.

## Offen

Nichts, was die Nutzerin noch entscheiden müsste. Annahmen (korrigierbar): Prüfung nur beim Start und auf Knopfdruck; Sperre nur lokal, kein Zurückschreiben; kein PR an Upstream.
