# Firmen, Kontakte und Adressbuch

## Firmen und Kontakte

Billings unterscheidet **Firmen** (Organisationen) und **Kontakte** (Personen), mit eigenen Menüpunkten „Firmen“ (`#/companies`) und „Kontakte“ (`#/contacts`). Technisch sind beide Zeilen der Tabelle `customers` (Typ `Customer`), unterschieden durch `kind` (`company` | `person`); eine Person zeigt über `company_id` auf ihre Hauptfirma, weitere Firmen stehen in `contact_companies`. Alte Links `#/customers` und `#/customers/<id>` leiten auf Firma oder Kontakt weiter.

- **Empfänger** einer Rechnung, eines Angebots oder Projekts ist eine Firma oder ein Kontakt ohne Firma (Privatkontakt). Eine Person mit Firma kann nicht selbst Empfänger sein.
- **Mehrere Firmen:** Ein Kontakt kann neben der Hauptfirma zu weiteren Firmen gehören (`Customer.otherCompanies`), je mit eigener Position und optional eigener E-Mail und Telefonnummer; leer gilt der Wert vom Kontakt. Er ist bei jeder seiner Firmen als Ansprechpartner und Ansprechperson wählbar, auf Dokumenten gelten die Angaben bei der Empfänger-Firma. Gehört er ihr nicht mehr an (z. B. Auftragsbestätigung nach dem Ausscheiden), bleiben Position, E-Mail und Telefon in Platzhaltern leer. Entfernst du die Hauptfirma, rückt die älteste weitere mit ihren Angaben nach; führt das Adressbuch den Kontakt, bleiben E-Mail und Telefon am Kontakt unverändert, und die abweichenden der Firma gelten dort weiter (`Customer.mainCompanyDetails`). Übrige Firmen ohne eigene Angaben behalten beim Wechsel die bisherige E-Mail und Telefonnummer. Abfragen „gehört zur Firma“ laufen über die Sicht `contact_memberships` (Migration 019).
- **Ansprechpartner** („z. Hd.“): Rechnungen und Angebote mit einer Firma als Empfänger können einen Kontakt dieser Firma als Ansprechpartner tragen (`attentionId`). Der Core baut daraus den Käufer des Dokuments (`document_buyer`): Name des Ansprechpartners in der Ansprechpartner-Zeile unter dem Firmennamen (wie früher `contact_name`), seine E-Mail bei dieser Firma statt der Firmen-E-Mail, falls gesetzt; in der E-Rechnung als `DefinedTradeContact/PersonName`. Beim Stellen wird das im Snapshot eingefroren. Wechselt der Empfänger, bleibt der Ansprechpartner nur, wenn er zur neuen Firma gehört. Auftragsbestätigungen und Rechnungen aus Angeboten übernehmen ihn.
- **Empfänger-Auswahl:** Eine Suche über Firmen und Privatkontakte. Kontakte einer Firma erscheinen als „Max Mustermann – ACME“; wer sie wählt, setzt die Firma als Empfänger und die Person als Ansprechpartner (bei Projekten nur die Firma). Im Rechnungs- und Angebotseditor wählt das Feld „Ansprechpartner“ unter den Kontakten der Firma; „Neuer Kontakt…“ legt einen an. Bei Privatkontakten fehlt das Feld.
- **Kundennummern** bekommen Firmen und Privatkontakte. Kontakte einer Firma haben keine; wird ein Kontakt von seiner Firma gelöst, bekommt er beim nächsten Speichern eine.
- **Adresse:** Beim Speichern nie Pflicht, weder für Firmen noch für Kontakte. Beim Empfänger (Firma oder Kontakt ohne Firma) wird sie erst geprüft, wenn ein Dokument das Haus verlässt (Rechnung stellen, auch aus Zahlungsplan und Zeiterfassung, Angebot abschließen oder annehmen, AB erstellen); leere Straße, PLZ, Ort oder Land zählen als fehlend. Die Meldung nennt Firma bzw. Kontakt.
- **Löschen:** Eine Firma löschen löst ihre Kontakte: Die nächste weitere Firma rückt nach, ohne eine solche werden sie Privatkontakte. Einen Kontakt löschen entfernt ihn als Ansprechpartner aus Rechnungsentwürfen und offenen Angeboten. Gestellte Dokumente ändern sich nie.
- `contact_name` wird nur noch abgeleitet geschrieben (Person: „Vorname Nachname“, Firma: leer) und bleibt für ältere Snapshots stehen.
- **CRM:** Firmen und Kontakte haben einen Status, Tags, ein Änderungsprotokoll und einen Verlauf mit erledigten Aktivitäten, Rechnungen, Angeboten und Änderungen; die Listen filtern nach Status, Tags und eigenen Feldern und speichern benannte Ansichten. Projekte haben mehrere Ansprechpersonen aus den Kontakten der Empfänger-Firma. Alles dazu in [crm.md](crm.md).
- **Detailseiten:** Kopf mit Name, Status, Tags, „Neues Angebot“, „Neue Rechnung“ und Menü ⋯ (Bearbeiten, Im Adressbuch öffnen, Löschen); links aufklappbare Karten Details (Stammdaten und eigene Felder, direkt bearbeitbar), Kontakte bzw. Firma, Projekte und Übersicht; rechts „Aktivität planen“, Fokus und Verlauf. Reiter gibt es nicht mehr. Einzelheiten in [crm.md](crm.md#detailseiten-von-firma-und-kontakt).
- **Eigene Felder:** Firma und Kontakt sind seit Migration 012 getrennte Modelle (Einstellungen › Datenmodell › Firma bzw. Kontakt), siehe [custom-fields.md](custom-fields.md#migration-012-getrennte-modelle).

### Migration 011 (bestehende Daten)

Beim ersten Start nach dem Update überführt Migration `011_companies_contacts` in einer Transaktion (SQL für Spalten und Indizes, danach der Rust-Schritt `db/migrate_011.rs`):

1. Kunden mit Firmenname werden Firmen. War ein Ansprechpartner (`contact_name`) eingetragen, entsteht daraus ein eigener Kontakt der Firma: Name gesplittet (letztes Wort Nachname, Rest Vorname), E-Mail der Firma übernommen, ohne Kundennummer und Adresse. Rechnungsentwürfe und Angebote (Entwurf oder offen) dieser Firma bekommen ihn als Ansprechpartner.
2. Kunden ohne Firmenname werden Privatkontakte und bleiben Empfänger ihrer Dokumente.
3. Gestellte Rechnungen, angenommene oder abgelehnte Angebote und ABs bleiben unverändert (Snapshot).
4. Adressbuch-Verknüpfungen: War die verknüpfte Karte eine Person mit Organisation (Abgleichsstand hat einen Ansprechpartner), zieht die Verknüpfung auf den neuen Kontakt um, und die Firma wird frei bearbeitbar. Firmenkarten und Privatkontakte bleiben verknüpft.
5. Eigene Felder der Kontakte gelten danach für Firmen; hat ein Privatkontakt einen Wert, für beide Arten (siehe [custom-fields.md](custom-fields.md)).

Migration 012 trennt die eigenen Felder danach in die Modelle Firma und Kontakt und vergibt Startstatus; Migration 013 legt Projekt-Ansprechpersonen und gespeicherte Ansichten an, Migration 014 überführt die damaligen Notizen in Aktivitäten (siehe [crm.md](crm.md#datenbank-und-migrationen)).

## Adressbuch-Anbindung

Billings kann Firmen und Kontakte aus einem Adressbuch übernehmen, ihre Kontaktdaten dort führen lassen und nachfragen, wenn sich im Adressbuch etwas ändert. Der Core kennt kein Betriebssystem: Er spricht nur mit der Schnittstelle `ContactSource`. Jedes Adressbuch (macOS Kontakte, Linux, CardDAV, vCard-Datei …) ist ein Adapter dahinter.

### Datenfluss

```
Adressbuch ──(ContactSource)──> billings-core ──> SQLite
                                  │  contact_links: Firma/Kontakt ↔ Karte (pro Rechner)
                                  │  base: zuletzt abgeglichener Kontaktstand
                                  └─ check() meldet nur Änderungen seit base
```

- **Übernehmen:** `Core::contacts().create_customer(source, externalId, choice, extras)` legt aus der Karte eine Person oder eine Firma an und verknüpft sie. `link(...)` verknüpft einen bestehenden Datensatz.
  - Eine Karte mit Name (N/FN) wird ein Kontakt. Hat sie eine Organisation, bietet der Dialog „Zu Firma X hinzufügen“ (gleicher Name, Groß-/Kleinschreibung egal, `contactsSuggestCompany`), „Firma X neu anlegen“ (die Adresse der Karte geht an die Firma; ohne Adresse auf der Karte wird die Firma trotzdem angelegt) oder „ohne Firma“.
  - Eine reine Firmenkarte (Apple `X-ABShowAs:COMPANY` oder Name leer und Organisation gesetzt) wird eine Firma.
  - „Aus Adressbuch übernehmen“ gibt es unter Kontakte und in der Karte Kontakte einer Firma (dort ist die Firma vorbelegt).
- **Führung:** Das Adressbuch führt je Art andere Felder. Kontakt: Vorname, Nachname, E-Mail, Telefon und, ohne Firma, die Adresse. Firma: Firmenname, Adresse, E-Mail, Telefon. Diese Felder sind gesperrt (`CustomerService::update` lehnt Änderungen ab); bei einem verknüpften Kontakt mit Firma bleibt die Firmenadresse frei, weil die Firma selbst nicht verknüpft ist. Kundennummer, USt-IdNr., Steuermodus, Leitweg-ID, Zahlungsziel, Zahlungswege, Position und Notiz bleiben in Billings frei.
- **Abgleich:** `check(source)` liest nur und meldet je Firma oder Kontakt die Felder, die sich im Kontakt seit dem letzten Abgleich geändert haben. `resolve(customer, source, decisions)` übernimmt oder behält je Feld und merkt sich den aktuellen Kontaktstand, damit dieselbe Änderung nicht erneut erscheint.
- Gestellte Rechnungen bleiben unberührt; sie tragen die Adresse als Snapshot.
- Nichts wird ins Adressbuch zurückgeschrieben.

### Die Schnittstelle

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

`Contact::fields(&choice)` leitet die Felder ab (Vorname, Nachname, Organisation, gewählte Adresse und E-Mail, Telefon, getrimmt; dazu, ob die Karte eine Firma ist). Ein Adapter muss das nicht selbst tun.

### Ein Adapter in 40 Zeilen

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

### Adapter anlegen und registrieren

1. Adapter in `apps/desktop/src-tauri/src/` anlegen (z. B. `contacts_linux.rs`), nur mit `#[cfg(target_os = "…")]` einbinden und die Abhängigkeiten im passenden `[target.'cfg(…)'.dependencies]`-Block von `apps/desktop/src-tauri/Cargo.toml` eintragen. Betriebssystem-Code gehört nie in `billings-core`.
2. Die reine Abbildung (Rohdaten des Systems → `Contact`) als eigene, testbare Funktion schreiben (siehe `map_contact` in `contacts_mac.rs`).
3. In `default_sources()` (`apps/desktop/src-tauri/src/contacts.rs`) eintragen:

   ```rust
   #[cfg(target_os = "linux")]
   return vec![Box::new(crate::contacts_linux::EvolutionContacts)];
   ```
4. Den Konformitätstest ausführen (nächster Abschnitt).
5. Die Oberfläche braucht keine Änderung: `contactsSources()` meldet die Quelle, Picker, Abgleich und Sperre funktionieren unverändert.

### Testen

`billings_core::contact::contract::assert_contact_source_contract(&source, &bekannter_kontakt)` prüft die Regeln 2 und 3 und dass `get`/`search` den bekannten Kontakt finden. Jeder Adapter bekommt einen Test, der es mit einem Testkontakt aufruft (für Systemadressbücher als `#[ignore]`-Test, der echte Daten braucht). `MemoryContacts` ist der Testersatz für alles, was den Core braucht.

### Berechtigungen

- **macOS:** `NSContactsUsageDescription` in `apps/desktop/src-tauri/Info.plist` und das Entitlement `com.apple.security.personal-information.addressbook` in `entitlements.plist`. Ohne den Text bricht macOS das Programm beim Zugriff ab; deshalb meldet `MacContacts` dann `Unsupported`. Die Abfrage erscheint nur im gebauten `.app`, nicht im Entwicklungsmodus.
- Berechtigungen werden erst bei `request_access` angefragt, ausgelöst durch „Aus Adressbuch übernehmen“.

### Skizzen für weitere Adapter

- **Linux:** Evolution Data Server über D-Bus (`org.gnome.evolution.dataserver.AddressBook`) oder KDE Akonadi; Kennung = UID des Kontakts; `open_in_app` über `xdg-open` mit dem Anwendungs-URI.
- **vCard-Datei:** Eine `.vcf`-Datei einlesen; Kennung = `UID`-Zeile (Fallback Hash über Name+Firma). `open_in_app` öffnet die Datei. Änderungen im Adressbuch zeigen sich beim erneuten Einlesen.

### CardDAV (iCloud und andere)

Der Adapter liegt im Crate `crates/billings-carddav` (`CardDavSource`, Id `carddav`) und implementiert `ContactSource` über ein CardDAV-Adressbuch. Er ist nur lesend.

- **Einrichtung:** Einstellungen › Integrationen. Anbieter iCloud oder allgemeiner CardDAV-Server, Benutzername und (App-)Passwort; „Verbindung testen“ führt die Erkennung (`discover`) aus und listet die Adressbücher, danach wird eines gewählt und gespeichert. Gespeichert wird immer die Adresse des gewählten (oder einzigen) Adressbuchs, nie die Server-Adresse. Fehlt sie bei einem älteren Konto, ermittelt die Quelle das Adressbuch beim ersten echten Zugriff per Erkennung (erstes Adressbuch) und merkt es sich im Speicher – nie beim Start. Für iCloud ist ein app-spezifisches Passwort nötig.
- **Cache:** Der Adressbuchstand liegt 60 s im Speicher. Beim Auffrischen werden die ETags verglichen und nur neue oder geänderte Karten per `multiget` in Paketen zu 100 nachgeladen. Nur ein ausdrückliches 404 lässt eine Karte weg („gelöscht“): auf Ebene der `response` oder in einem `propstat`, das `address-data` enthält – ein 404 auf eine andere Eigenschaft zählt nicht. hrefs aus PROPFIND und REPORT werden prozent-dekodiert verglichen (`a%40b.vcf` = `a@b.vcf`). Jeder andere Fehler lässt den alten Cache unangetastet und liefert `Err`, nie „gelöscht“.
- **Kennung:** `external_id` = `UID` der vCard, fehlt sie, der relative `href` der Karte.
- **Im Adressbuch bearbeiten:** Bei iCloud öffnet `open_in_app` icloud.com/contacts im Browser (`canOpen` ist `true`; ein Sprung zum einzelnen Kontakt ist dort nicht möglich). Bei anderen CardDAV-Servern ist `canOpen` `false`, die Schaltfläche fehlt und `open_in_app` liefert `ContactError::Unavailable`. Die Oberfläche erkennt eine iCloud-Quelle daran (`carddav` mit `canOpen`), etwa für den Hinweis „iCloud-Anmeldung abgelaufen“ statt „Anmeldung am CardDAV-Server abgelaufen“.
- **Sicherheit:** Nur `https://`. Zugangsdaten gehen bei Weiterleitungen nur an denselben Host mit demselben Port (allgemeiner Server) bzw. zusätzlich an `*.icloud.com` (iCloud, z. B. `pNN-contacts.icloud.com`); sonst wird die Anfrage verweigert.
- **Passwort:** Im Schlüsselbund des Systems, Service `pro.julian.billings.carddav`, Konto `benutzername@host`; nie in SQLite. Es wird erst beim ersten Zugriff auf das Adressbuch gelesen, nicht beim Start der App. Fehlt es, gilt die Anmeldung als abgelaufen (`denied`); kann der Schlüsselbund nicht gelesen werden (z. B. gesperrt), ist das ein gewöhnlicher Fehler (`Err`), keine abgelaufene Anmeldung. Bei `denied` bieten Kontaktliste und Kontaktauswahl „Erneut versuchen“ an (`contactsRequestAccess`), damit der Zustand nicht bis zum Neustart bleibt. Unter Linux wird ein Secret Service benötigt (z. B. GNOME Keyring oder KWallet).
- **Aktive Quelle:** Pro Rechner ist genau eine Quelle aktiv, gewählt unter Einstellungen › Integrationen: `mac-contacts`, `carddav` oder keine. Solange ein Konto gespeichert ist, sind Benutzername und Server gesperrt; zum Ändern erst „Verbindung trennen“.
- **Dubletten:** Beim Übernehmen prüft der Core auf vorhandene Einträge: Kontakte über E-Mail oder Name + Firma, Firmen über Name + PLZ. Treffer können verknüpft werden, ohne dass deren Daten überschrieben werden.
- **Quellenwechsel:** Beim Wechsel der aktiven Quelle werden bestehende Verknüpfungen neu zugeordnet: zuerst über die UID (bei macOS die Kennung mit Suffix `:ABPerson`), dann über die E-Mail; was sich nicht zuordnen lässt, wird gelöst (Firma oder Kontakt bleibt, Sperre entfällt). Das Ergebnis unter Einstellungen › Integrationen verlinkt die gelösten Einträge direkt. Da die Quellen Adressen und E-Mails unterschiedlich ordnen, wird die Wahl im neuen Kontakt neu bestimmt: die Adresse mit gleicher Straße und PLZ wie im Abgleichsstand, die E-Mail mit gleicher Adresse (ohne Groß-/Kleinschreibung), sonst die Vorgabe.
- **Maschinenlokal:** `contact_accounts`, `contact_settings` und `contact_links` tragen `machine_id` und gehören nicht in einen Sync des Datenordners (siehe unten).

### Sync zwischen Rechnern (vorbereitet, nicht gebaut)

- Verknüpfungen stehen in `contact_links` mit `machine_id` im Schlüssel (`Core::machine_id()`, einmal pro Datenordner vergeben). Eine Kontakt-Kennung gilt nur auf dem Rechner, auf dem sie erfasst wurde; die Tabelle gehört deshalb **nicht** in einen späteren Sync der Kundendaten. Dasselbe gilt für `contact_accounts` (Konto, Quelle) und `contact_settings` (aktive Quelle): beide sind pro `machine_id` geführt. Das CardDAV-Passwort liegt ohnehin nur im Schlüsselbund des jeweiligen Rechners; auf einem zweiten Rechner muss der Zugang neu eingerichtet werden.
- Auf einem zweiten Rechner erscheinen Firmen und Kontakte zunächst unverknüpft und sind bearbeitbar; dort verknüpfen Sie sie über „Mit Adressbuch verknüpfen“.
- Offene Frage für die Sync-Arbeit: Soll „Kontaktfelder gesperrt“ als synchronisiertes Merkmal am Datensatz mitwandern? Heute ist die Sperre rein lokal.
- IDs bleiben UUIDv7, Zeitstempel Text (wie bisher).

### Manuelle Prüfliste (macOS, gebautes `.app`)

1. Im Adressbuch einen Testkontakt mit Firma, Adresse, E-Mail anlegen.
2. Kontakte → „Aus Adressbuch übernehmen“ → Berechtigungsabfrage erscheint genau einmal.
3. Suche findet den Kontakt; Kontakt (und ggf. Firma) wird mit den richtigen Feldern angelegt.
4. Kontaktdetail: „Mit Adressbuch verknüpft“, Felder im Bearbeiten-Dialog gesperrt.
5. „Im Adressbuch bearbeiten“ öffnet die Kontakte-App beim richtigen Kontakt.
6. Ort im Adressbuch ändern → Kontakte öffnen → „Ich habe neue Kontaktdaten gefunden (1)“ → Übernehmen.
7. Kontakt im Adressbuch löschen → Hinweis „nicht mehr gefunden“ → „Verknüpfung lösen“.

### Manuelle Prüfliste CardDAV (echtes iCloud-Konto)

Apple-ID und app-spezifisches Passwort gibt der Mensch selbst ein.

- [ ] Einstellungen › Integrationen › iCloud: Apple-ID und App-Passwort eingeben, „Verbindung testen“ listet die Adressbücher.
- [ ] Adressbuch wählen und speichern; Passwort liegt im Schlüsselbund, nicht in der Datenbank.
- [ ] App beenden und ohne Netz neu starten: kein Schlüsselbund-Dialog und keine Netzanfrage beim Start, erst beim ersten Zugriff auf Kontakte.
- [ ] „Aus Adressbuch übernehmen“ mit einem Kontakt ohne Dublette: Kontakt wird angelegt und verknüpft.
- [ ] Übernehmen mit einer Dublette (gleiche E-Mail oder Name + PLZ): Hinweis erscheint, Verknüpfen überschreibt keine vorhandenen Daten.
- [ ] Ort des Kontakts in iCloud ändern, nach spätestens 60 s Kontakte öffnen: Abgleich meldet die Änderung.
- [ ] Auf einem Mac zwischen „Kontakte-App dieses Macs“ und iCloud wechseln: Verknüpfungen bleiben bestehen (UID bzw. E-Mail), gewählte Adresse und E-Mail bleiben dieselben, nicht zuordenbare werden gelöst.
- [ ] Bei einem iCloud-verknüpften Kontakt „Im Adressbuch bearbeiten“: icloud.com/contacts öffnet sich im Browser. Bei einem anderen CardDAV-Server fehlt die Schaltfläche.
- [ ] App-Passwort bei Apple widerrufen: verständlicher Hinweis, keine Verknüpfung geht verloren.
