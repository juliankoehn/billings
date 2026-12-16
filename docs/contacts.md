# Adressbuch-Anbindung

Billings kann Kunden aus einem Adressbuch übernehmen, ihre Kontaktdaten dort führen lassen und nachfragen, wenn sich im Adressbuch etwas ändert. Der Core kennt kein Betriebssystem: Er spricht nur mit der Schnittstelle `ContactSource`. Jedes Adressbuch (macOS Kontakte, Linux, CardDAV, vCard-Datei …) ist ein Adapter dahinter.

## Datenfluss

```
Adressbuch ──(ContactSource)──> billings-core ──> SQLite
                                  │  contact_links: Kunde ↔ Kontakt (pro Rechner)
                                  │  base: zuletzt abgeglichener Kontaktstand
                                  └─ check() meldet nur Änderungen seit base
```

- **Übernehmen:** `Core::contacts().create_customer(source, externalId, choice, extras)` legt einen Kunden aus dem Kontakt an und verknüpft ihn. `link(...)` verknüpft einen bestehenden Kunden.
- **Führung:** Bei verknüpften Kunden sind Firma, Ansprechpartner, Straße, PLZ, Ort, Land und E-Mail gesperrt (`CustomerService::update` lehnt Änderungen ab). Kundennummer, USt-IdNr., Steuermodus, Leitweg-ID, Zahlungsziel, Zahlungswege und Notiz bleiben in Billings frei.
- **Abgleich:** `check(source)` liest nur und meldet je Kunde die Felder, die sich im Kontakt seit dem letzten Abgleich geändert haben. `resolve(customer, source, decisions)` übernimmt oder behält je Feld und merkt sich den aktuellen Kontaktstand, damit dieselbe Änderung nicht erneut erscheint.
- Gestellte Rechnungen bleiben unberührt; sie tragen die Adresse als Snapshot.
- Nichts wird ins Adressbuch zurückgeschrieben.

## Die Schnittstelle

```rust
pub trait ContactSource: Send + Sync {
    fn id(&self) -> &'static str;                       // stabil, z. B. "mac-contacts"
    fn name(&self) -> String;                           // Anzeigename
    fn availability(&self) -> Availability;             // Available | NeedsPermission | Denied | Unsupported
    fn request_access(&self) -> Result<Availability, ContactError>;
    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError>;
    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError>;
    fn open_in_app(&self, external_id: &str) -> Result<(), ContactError>;
}
```

Regeln, auf die sich der Core verlässt:

1. **`external_id` ist stabil.** Dieselbe Person liefert über Neustarts hinweg dieselbe Kennung. Sie gilt nur für diese Quelle auf diesem Rechner.
2. **`get` liefert `Ok(None)`, wenn der Kontakt gelöscht wurde** – nie einen Fehler. Ein Fehler (`Err`) bedeutet „konnte nicht lesen“ und wird nie als „gelöscht“ gedeutet.
3. **`search` beachtet `limit`** und liefert nie das ganze Adressbuch. Leere Anfrage = die ersten `limit` Kontakte.
4. **`availability` fragt nie nach Berechtigung.** Nur `request_access` darf den Dialog des Systems auslösen. Kann die Quelle sicher nicht arbeiten (z. B. fehlender Text für die Berechtigungsabfrage), meldet sie `Unsupported`; die Oberfläche blendet sie dann aus.
5. **Labels** von Adressen und E-Mails werden klein geschrieben und von Systemzusätzen befreit (`work`, `home`). Billings bevorzugt `work`, sonst den ersten Eintrag.
6. **Land** als ISO-Code (`DE`), sonst als Text; die Prüfung der Pflichtfelder macht der Core.

`Contact::fields(&choice)` leitet die Kundenfelder ab (Firma = Organisation, Ansprechpartner = „Vorname Nachname“, getrimmt). Ein Adapter muss das nicht selbst tun.

## Ein Adapter in 40 Zeilen

Der Referenzadapter `MemoryContacts` (`crates/billings-core/src/contact/memory.rs`) ist die Vorlage. Das Minimum, hier als `SingleContact` mit genau einem Kontakt (derselbe Code läuft als Test in `crates/billings-core/tests/contact_docs.rs`):

```rust
struct SingleContact(Contact);

impl ContactSource for SingleContact {
    fn id(&self) -> &'static str { "single" }
    fn name(&self) -> String { "Einzelner Kontakt".into() }
    fn availability(&self) -> Availability { Availability::Available }
    fn request_access(&self) -> Result<Availability, ContactError> { Ok(Availability::Available) }
    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError> {
        let hay = format!("{} {}", self.0.organization, self.0.family_name).to_lowercase();
        if limit == 0 || !hay.contains(&query.trim().to_lowercase()) { return Ok(vec![]); }
        Ok(vec![ContactSummary {
            reference: self.0.reference.clone(),
            label: self.0.organization.clone(),
            subtitle: String::new(),
        }])
    }
    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError> {
        Ok((external_id == self.0.reference.external_id).then(|| self.0.clone()))
    }
    fn open_in_app(&self, _external_id: &str) -> Result<(), ContactError> { Ok(()) }
}
```

## Adapter anlegen und registrieren

1. Adapter in `apps/desktop/src-tauri/src/` anlegen (z. B. `contacts_linux.rs`), nur mit `#[cfg(target_os = "…")]` einbinden und die Abhängigkeiten im passenden `[target.'cfg(…)'.dependencies]`-Block von `apps/desktop/src-tauri/Cargo.toml` eintragen. Betriebssystem-Code gehört nie in `billings-core`.
2. Die reine Abbildung (Rohdaten des Systems → `Contact`) als eigene, testbare Funktion schreiben (siehe `map_contact` in `contacts_mac.rs`).
3. In `default_sources()` (`apps/desktop/src-tauri/src/contacts.rs`) eintragen:

   ```rust
   #[cfg(target_os = "linux")]
   return vec![Box::new(crate::contacts_linux::EvolutionContacts)];
   ```
4. Den Konformitätstest ausführen (nächster Abschnitt).
5. Die Oberfläche braucht keine Änderung: `contactsSources()` meldet die Quelle, Picker, Abgleich und Sperre funktionieren unverändert.

## Testen

`billings_core::contact::contract::assert_contact_source_contract(&source, &bekannter_kontakt)` prüft die Regeln 2 und 3 und dass `get`/`search` den bekannten Kontakt finden. Jeder Adapter bekommt einen Test, der es mit einem Testkontakt aufruft (für Systemadressbücher als `#[ignore]`-Test, der echte Daten braucht). `MemoryContacts` ist der Testersatz für alles, was den Core braucht.

## Berechtigungen

- **macOS:** `NSContactsUsageDescription` in `apps/desktop/src-tauri/Info.plist` und das Entitlement `com.apple.security.personal-information.addressbook` in `entitlements.plist`. Ohne den Text bricht macOS das Programm beim Zugriff ab; deshalb meldet `MacContacts` dann `Unsupported`. Die Abfrage erscheint nur im gebauten `.app`, nicht im Entwicklungsmodus.
- Berechtigungen werden erst bei `request_access` angefragt, ausgelöst durch „Aus Adressbuch übernehmen“.

## Skizzen für weitere Adapter

- **Linux:** Evolution Data Server über D-Bus (`org.gnome.evolution.dataserver.AddressBook`) oder KDE Akonadi; Kennung = UID des Kontakts; `open_in_app` über `xdg-open` mit dem Anwendungs-URI.
- **vCard-Datei:** Eine `.vcf`-Datei einlesen; Kennung = `UID`-Zeile (Fallback Hash über Name+Firma). `open_in_app` öffnet die Datei. Änderungen im Adressbuch zeigen sich beim erneuten Einlesen.

## CardDAV (iCloud und andere)

Der Adapter liegt im Crate `crates/billings-carddav` (`CardDavSource`, Id `carddav`) und implementiert `ContactSource` über ein CardDAV-Adressbuch. Er ist nur lesend.

- **Einrichtung:** Einstellungen › Integrationen. Anbieter iCloud oder allgemeiner CardDAV-Server, Benutzername und (App-)Passwort; „Verbindung testen“ führt die Erkennung (`discover`) aus und listet die Adressbücher, danach wird eines gewählt und gespeichert. Gespeichert wird immer die Adresse des gewählten (oder einzigen) Adressbuchs, nie die Server-Adresse. Fehlt sie bei einem älteren Konto, ermittelt die Quelle das Adressbuch beim ersten echten Zugriff per Erkennung (erstes Adressbuch) und merkt es sich im Speicher – nie beim Start. Für iCloud ist ein app-spezifisches Passwort nötig.
- **Cache:** Der Adressbuchstand liegt 60 s im Speicher. Beim Auffrischen werden die ETags verglichen und nur neue oder geänderte Karten per `multiget` in Paketen zu 100 nachgeladen. Nur ein ausdrückliches 404 lässt eine Karte weg („gelöscht“): auf Ebene der `response` oder in einem `propstat`, das `address-data` enthält – ein 404 auf eine andere Eigenschaft zählt nicht. hrefs aus PROPFIND und REPORT werden prozent-dekodiert verglichen (`a%40b.vcf` = `a@b.vcf`). Jeder andere Fehler lässt den alten Cache unangetastet und liefert `Err`, nie „gelöscht“.
- **Kennung:** `external_id` = `UID` der vCard, fehlt sie, der relative `href` der Karte.
- **Im Adressbuch bearbeiten:** Bei iCloud öffnet `open_in_app` icloud.com/contacts im Browser (`canOpen` ist `true`; ein Sprung zum einzelnen Kontakt ist dort nicht möglich). Bei anderen CardDAV-Servern ist `canOpen` `false`, die Schaltfläche fehlt und `open_in_app` liefert `ContactError::Unavailable`. Die Oberfläche erkennt eine iCloud-Quelle daran (`carddav` mit `canOpen`), etwa für den Hinweis „iCloud-Anmeldung abgelaufen“ statt „Anmeldung am CardDAV-Server abgelaufen“.
- **Sicherheit:** Nur `https://`. Zugangsdaten gehen bei Weiterleitungen nur an denselben Host mit demselben Port (allgemeiner Server) bzw. zusätzlich an `*.icloud.com` (iCloud, z. B. `pNN-contacts.icloud.com`); sonst wird die Anfrage verweigert.
- **Passwort:** Im Schlüsselbund des Systems, Service `pro.julian.billings.carddav`, Konto `benutzername@host`; nie in SQLite. Es wird erst beim ersten Zugriff auf das Adressbuch gelesen, nicht beim Start der App. Fehlt es, gilt die Anmeldung als abgelaufen (`denied`); kann der Schlüsselbund nicht gelesen werden (z. B. gesperrt), ist das ein gewöhnlicher Fehler (`Err`), keine abgelaufene Anmeldung. Bei `denied` bieten Kundenliste und Kontaktauswahl „Erneut versuchen“ an (`contactsRequestAccess`), damit der Zustand nicht bis zum Neustart bleibt. Unter Linux wird ein Secret Service benötigt (z. B. GNOME Keyring oder KWallet).
- **Aktive Quelle:** Pro Rechner ist genau eine Quelle aktiv, gewählt unter Einstellungen › Integrationen: `mac-contacts`, `carddav` oder keine. Solange ein Konto gespeichert ist, sind Benutzername und Server gesperrt; zum Ändern erst „Verbindung trennen“.
- **Dubletten:** Beim Übernehmen prüft der Core auf vorhandene Kunden (gleiche E-Mail, oder Name + PLZ). Treffer können verknüpft werden, ohne dass deren Daten überschrieben werden.
- **Quellenwechsel:** Beim Wechsel der aktiven Quelle werden bestehende Verknüpfungen neu zugeordnet: zuerst über die UID (bei macOS die Kennung mit Suffix `:ABPerson`), dann über die E-Mail; was sich nicht zuordnen lässt, wird gelöst (Kunde bleibt, Sperre entfällt). Da die Quellen Adressen und E-Mails unterschiedlich ordnen, wird die Wahl im neuen Kontakt neu bestimmt: die Adresse mit gleicher Straße und PLZ wie im Abgleichsstand, die E-Mail mit gleicher Adresse (ohne Groß-/Kleinschreibung), sonst die Vorgabe.
- **Maschinenlokal:** `contact_accounts`, `contact_settings` und `contact_links` tragen `machine_id` und gehören nicht in einen Sync des Datenordners (siehe unten).

## Sync zwischen Rechnern (vorbereitet, nicht gebaut)

- Verknüpfungen stehen in `contact_links` mit `machine_id` im Schlüssel (`Core::machine_id()`, einmal pro Datenordner vergeben). Eine Kontakt-Kennung gilt nur auf dem Rechner, auf dem sie erfasst wurde; die Tabelle gehört deshalb **nicht** in einen späteren Sync der Kundendaten. Dasselbe gilt für `contact_accounts` (Konto, Quelle) und `contact_settings` (aktive Quelle): beide sind pro `machine_id` geführt. Das CardDAV-Passwort liegt ohnehin nur im Schlüsselbund des jeweiligen Rechners; auf einem zweiten Rechner muss der Zugang neu eingerichtet werden.
- Auf einem zweiten Rechner erscheinen Kunden zunächst unverknüpft und sind bearbeitbar; dort verknüpfen Sie sie über „Mit Adressbuch verknüpfen“.
- Offene Frage für die Sync-Arbeit: Soll „Kontaktfelder gesperrt“ als synchronisiertes Merkmal am Kunden mitwandern? Heute ist die Sperre rein lokal.
- IDs bleiben UUIDv7, Zeitstempel Text (wie bisher).

## Manuelle Prüfliste (macOS, gebautes `.app`)

1. Im Adressbuch einen Testkontakt mit Firma, Adresse, E-Mail anlegen.
2. Kundenliste → „Aus Adressbuch übernehmen“ → Berechtigungsabfrage erscheint genau einmal.
3. Suche findet den Kontakt; Kunde wird mit den richtigen Feldern angelegt.
4. Kundendetail: „Mit Adressbuch verknüpft“, Felder im Bearbeiten-Dialog gesperrt.
5. „Im Adressbuch bearbeiten“ öffnet die Kontakte-App beim richtigen Kontakt.
6. Ort im Adressbuch ändern → Kundenliste öffnen → „Ich habe neue Kontaktdaten gefunden (1)“ → Übernehmen.
7. Kontakt im Adressbuch löschen → Hinweis „nicht mehr gefunden“ → „Verknüpfung lösen“.

## Manuelle Prüfliste CardDAV (echtes iCloud-Konto)

Apple-ID und app-spezifisches Passwort gibt der Mensch selbst ein.

- [ ] Einstellungen › Integrationen › iCloud: Apple-ID und App-Passwort eingeben, „Verbindung testen“ listet die Adressbücher.
- [ ] Adressbuch wählen und speichern; Passwort liegt im Schlüsselbund, nicht in der Datenbank.
- [ ] App beenden und ohne Netz neu starten: kein Schlüsselbund-Dialog und keine Netzanfrage beim Start, erst beim ersten Zugriff auf Kontakte.
- [ ] „Aus Adressbuch übernehmen“ mit einem Kontakt ohne Dublette: Kunde wird angelegt und verknüpft.
- [ ] Übernehmen mit einer Dublette (gleiche E-Mail oder Name + PLZ): Hinweis erscheint, Verknüpfen überschreibt keine Kundendaten.
- [ ] Ort des Kontakts in iCloud ändern, nach spätestens 60 s Kundenliste öffnen: Abgleich meldet die Änderung.
- [ ] Auf einem Mac zwischen „Kontakte-App dieses Macs“ und iCloud wechseln: Verknüpfungen bleiben bestehen (UID bzw. E-Mail), gewählte Adresse und E-Mail bleiben dieselben, nicht zuordenbare werden gelöst.
- [ ] Bei einem iCloud-verknüpften Kunden „Im Adressbuch bearbeiten“: icloud.com/contacts öffnet sich im Browser. Bei einem anderen CardDAV-Server fehlt die Schaltfläche.
- [ ] App-Passwort bei Apple widerrufen: verständlicher Hinweis, keine Verknüpfung geht verloren.
