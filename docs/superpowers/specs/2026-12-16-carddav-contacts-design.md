# iCloud- und CardDAV-Kontakte – Design

Stand: 2026-12-16 · Status: zur Freigabe · baut auf PR #24 (Adressbuch-Anbindung, `docs/superpowers/specs/2026-12-15-contacts-design.md`) auf

## Ziel und Warum

Ein Nutzer wünscht sich: „verdammt cool, wenn wir mit iCloud Kontakte synchronisieren könnten“. PR #24 bringt die Adressbuch-Anbindung (Kunden aus dem Adressbuch übernehmen, Kontaktfelder gesperrt, Änderungen feldweise übernehmen) mit einer Quelle für die Mac-Kontakte-App. Damit sind iCloud-Kontakte auf dem Mac über das Betriebssystem erreichbar – aber nur dort und nur bei lokalem Betrieb. **CardDAV** spricht iCloud direkt an: Es funktioniert unter Linux, Windows und macOS und später auch in einer Web- oder Cloud-Variante, wo es kein Systemadressbuch gibt.

Diese Arbeit ergänzt eine **CardDAV-Quelle** (iCloud vorbelegt, andere CardDAV-Server wie Nextcloud, Fastmail, mailbox.org möglich). Im neuen Einstellungsreiter **„Integrationen“** **entscheidet der Anwender**, aus welcher Quelle Kontakte kommen (Kontakte-App des Macs, iCloud, anderer CardDAV-Server oder keine), richtet CardDAV ein und prüft die Verbindung. Damit dabei keine doppelten Kunden entstehen, erkennt Billings beim Übernehmen bestehende Kunden und ordnet beim Quellenwechsel Verknüpfungen neu zu. Picker, Sperre und Abgleichsdialog kommen aus PR #24.

## Ziele

1. In Einstellungen › Integrationen ein CardDAV-Konto einrichten: Anbieter (iCloud / Anderer CardDAV-Server), Benutzername bzw. Apple-ID, App-Passwort, „Verbindung testen“ mit verständlichem Ergebnis.
2. Unter Integrationen die **aktive Kontaktquelle** wählen; es ist immer genau eine (oder keine) aktiv. Danach arbeiten „Aus Adressbuch übernehmen“, Abgleich, Sperre und Änderungsdialog ohne Neustart mit dieser Quelle.
3. **Keine Doppelten beim Übernehmen:** Gibt es zum gewählten Kontakt schon einen passenden Kunden, bietet Billings „mit bestehendem Kunden verknüpfen“ statt „neu anlegen“ an.
4. **Quellenwechsel ohne Verlust:** Beim Wechsel ordnet Billings bestehende Verknüpfungen automatisch der neuen Quelle zu, soweit eindeutig; der Rest wird angezeigt und entsperrt.
5. Das Passwort liegt ausschließlich im Schlüsselbund des Systems (macOS Keychain, Windows Credential Manager, Linux Secret Service).
6. Läuft auf Linux, Windows und macOS.

## Nicht-Ziele

- Google Kontakte (CardDAV nur mit OAuth und bei Google registrierter App – eigenes Projekt).
- Zurückschreiben ins Adressbuch (wie PR #24).
- Mehrere CardDAV-Konten gleichzeitig. *(Meine Festlegung: ein Konto pro Rechner reicht für den Wunsch; das Schema lässt mehr zu.)*
- Mehrere gleichzeitig aktive Quellen (z. B. Mac-Kontakte und iCloud parallel).
- Bestehende doppelte Kunden in Billings zusammenlegen (würde Rechnungen umhängen – eigenes Thema).
- Hintergrund-Abgleich; geprüft wird wie in PR #24 beim Start und auf Knopfdruck.
- Telefonnummern, Fotos, Gruppen.

## Anti-Ziele

- Das Passwort landet in der SQLite-Datei, im Datenordner, in Logs, Fehlermeldungen oder im Frontend-Zustand nach dem Speichern.
- Billings meldet sich beim Start bei einem Server, obwohl kein Konto eingerichtet ist.
- Ein Netzwerkfehler wird als „Kontakt gelöscht“ gedeutet (Regel 2 aus `docs/contacts.md`).
- Die Oberfläche friert während HTTP-Abfragen ein.
- Kundendaten werden still überschrieben.

## Ausgangslage (nach Merge von PR #24)

- `billings-core/src/contact/`: Schnittstelle `ContactSource` (synchron: `id`, `name`, `availability`, `request_access`, `search`, `get`, `open_in_app`), Typen `Contact`, `ContactSummary`, `Availability`, `ContactError`, Konformitätstest `contract::assert_contact_source_contract`, Referenz `MemoryContacts`.
- `billings-core/src/services/contact.rs`: Verknüpfen, Abgleich (`check` ruft `get` je verknüpftem Kunden), `resolve`, Sperre in `CustomerService::update`. Verknüpfungen in `contact_links`, maschinenlokal über `machine_id` (`app_meta`).
- `apps/desktop/src-tauri/src/contacts.rs`: `ContactRegistry` mit fester Quellenliste aus `default_sources()` beim Start; Tauri-Befehle `contacts_*`.
- UI: `ui/src/lib/contacts.ts` nimmt die erste nicht-`unsupported` Quelle; `Customers.svelte` prüft nur diese. Mit genau einer aktiven Quelle bleibt das so.
- `link(customer, source, external_id, choice)` überschreibt die Kontaktfelder des Kunden mit den Kontaktwerten (lehnt ab, wenn dabei Werte verloren gingen) und setzt `base` auf den Kontakt.
- UI: Picker, Änderungsdialog, gesperrte Felder; Einstellungen haben die Reiter Firma … Daten, Info.
- Kein HTTP-Client und keine Schlüsselbund-Anbindung im Projekt.

## Ansätze

**Wo die Arbeit landet:** (a) eigener Branch auf `feat/contacts`, (b) direkt auf den PR-Branch, (c) PR #24 erst mergen, dann von `main`. **Gewählt: (c)** – Julian hat PR #24 zum Mergen freigegeben.

**Wie die CardDAV-Quelle gebaut wird:**
- **A (gewählt): schlanker eigener Client** – blockierendes HTTP (`ureq` mit rustls), nur die Abfragen, die gebraucht werden, vCard-Parser `calcard`. Passt zur synchronen Schnittstelle, wenige Abhängigkeiten, iCloud-Eigenheiten in eigener Hand.
- B: `libdav` (vdirsyncer-Umfeld) – ausgereifter, aber asynchron mit hyper/tokio, braucht `block_on` gegen die synchrone Schnittstelle, mehr fremder Code.
- Verworfen: Linux-Systemadressbuch (Evolution) – erreicht iCloud nicht ohne Weiteres und hilft Windows nicht.

**Mehrere Quellen auf dem Mac:**
- CardDAV nur unter Linux/Windows anbieten – klein, aber nimmt dem Anwender die Wahl und passt nicht zu einer späteren Cloud-Variante.
- Mehrere Quellen gleichzeitig aktiv – Picker mit Quellenwahl, Abgleich über alle Quellen; deutlicher Umbau der UI aus PR #24, und derselbe Mensch kann doppelt verknüpft werden.
- **Gewählt: der Anwender wählt unter Integrationen genau eine aktive Quelle**, dazu Dubletten-Erkennung beim Übernehmen und Neuzuordnung beim Wechsel (Julian).

## Entscheidungen

### Neues Crate `crates/billings-carddav`

Kennt `billings-core` (Schnittstelle und Typen), aber kein Tauri und keinen Schlüsselbund. *(Meine Festlegung: eigenes Crate statt Desktop-App, damit es ohne Tauri testbar ist und Web/MCP es später nutzen können; der Core bleibt ohne HTTP.)*

- **`CardDavSource`** implementiert `ContactSource`. Erzeugt aus `CardDavAccount { provider: ICloud | Generic, server_url, username, addressbook_url: Option<String> }` und einem Passwort (als Wert übergeben, nie gespeichert oder geloggt; `Debug` maskiert).
- `id()` = `"carddav"`, `name()` = „iCloud-Kontakte“ bzw. „CardDAV (host)“.
- **Discovery** (`discover`):
  1. Startpunkt: iCloud `https://contacts.icloud.com/`, sonst die eingegebene URL.
  2. `PROPFIND` `current-user-principal` direkt am Startpunkt; bei 404/kein Ergebnis `/.well-known/carddav` (Redirects folgen). *(Für iCloud direkt am Startpunkt, weil Berichte von 401 an `.well-known` existieren.)*
  3. `PROPFIND` `addressbook-home-set` am Principal, dann `Depth: 1` auf das Home-Set → Adressbücher (Ressourcentyp `addressbook`), Anzeigename mit Rückfall auf „Kontakte“.
  4. Redirects auf andere Hosts (iCloud: `pNN-contacts.icloud.com`) nur innerhalb von HTTPS und desselben Anbieters folgen; Zugangsdaten werden dort weiterverwendet. Basic-Auth nur über HTTPS – `http://` wird abgelehnt.
  5. Gibt es mehrere Adressbücher, wählt die Nutzerin beim Einrichten eines aus; die URL wird in `addressbook_url` gespeichert.
- **Laden und Cache:** `PROPFIND Depth: 1` mit `getetag` auf das Adressbuch, danach `REPORT addressbook-multiget` für neue oder geänderte Karten (Stapel à 100). Die Karten liegen nur im Speicher als `HashMap<external_id, (href, etag, Contact)>`. Aktualisiert wird, wenn der Cache älter als 60 s ist *(meine Festlegung)*, also höchstens einmal je Picker-Öffnung bzw. je `check`-Lauf statt einer Abfrage pro Kunde. Kein Cache auf der Festplatte.
- **`search`** filtert lokal (Name, Firma, E-Mail, Groß-/Kleinschreibung egal), beachtet `limit`; leere Anfrage = erste `limit` nach Anzeigename. *(Serverseitige Suche unterstützt iCloud nur lückenhaft.)*
- **`get`**: aus dem aktualisierten Cache; nicht vorhanden → `Ok(None)`; konnte nicht laden → `Err(Other)`.
- **`external_id`** = vCard-`UID`; fehlt sie, die href relativ zum Adressbuch.
- **`availability`**: keine Netzabfrage. `Available`, wenn Konto und Passwort vorhanden; `Denied`, wenn die letzte Abfrage 401/403 lieferte („Anmeldung erneuern“). `request_access` macht eine Discovery und liefert `Available` oder `Denied`.
- **`open_in_app`**: iCloud → öffnet `https://www.icloud.com/contacts/` über einen von der Desktop-App übergebenen Öffner; andere Server → `Err(Unavailable)`. Dazu bekommt `ContactSourceInfo` das Feld `can_open: bool`, und die UI blendet „Im Adressbuch bearbeiten“ aus, wenn es `false` ist (kleine Änderung an PR-#24-Code, Mac-Quelle liefert `true`).
- **vCard → `Contact`** als reine Funktion `map_vcard(&str) -> Option<Contact>` (getestet mit Fixtures):
  - `N` → Vor-/Nachname, Fallback `FN`; `ORG` erster Bestandteil → Organisation.
  - `ADR` → `PostalAddress` (Straße = Straßenfeld, ggf. Postfach/Zusatz voran), Label aus `TYPE` (`work`/`home`) bzw. Apples `itemN.X-ABLabel`; Land: Ländername oder Code → ISO-2 über eine kleine Tabelle der gängigen Länder (DE, AT, CH, …), sonst Text unverändert (der Core prüft).
  - `EMAIL` mit Label wie oben, `pref` zuerst.
  - Karten ohne Person und ohne Firma (z. B. Gruppen mit `X-ADDRESSBOOKSERVER-KIND:group`) werden übersprungen.
- **HTTP:** Zeitlimit 20 s je Anfrage, User-Agent `Billings/<version>`, keine Inhalte in Logs.

### Konto speichern (Core)

- Migration `009_contact_accounts.sql`: `contact_accounts (machine_id, source, provider, server_url, username, addressbook_url, created_at, updated_at, PRIMARY KEY (machine_id, source))`. Maschinenlokal wie `contact_links`, gehört nicht in den Datenordner-Sync. Kein Passwortfeld.
- `Core::contact_accounts()`: `get(source)`, `save(input)` mit Validierung (Benutzername nicht leer; bei „Anderer Server“ eine `https://`-URL), `remove(source)`. `remove` löst auch alle Verknüpfungen dieser Quelle auf diesem Rechner (Kunden werden wieder bearbeitbar).
- **Konto ändern:** Solange ein Konto gespeichert ist, lehnt `save` Änderungen an Anbieter, Server-URL, Benutzername und Adressbuch ab (Validierungsfehler „Zum Ändern erst die Verbindung trennen“); nur das Passwort lässt sich ersetzen. Die UI zeigt diese Felder dann schreibgeschützt. So meldet ein Kontowechsel nie alle Kunden als „nicht mehr gefunden“, und Verknüpfungen gehen nie still verloren. *(Meine Festlegung.)*

### Schlüsselbund (Desktop-App)

- Crate `keyring` (3.x, Features `apple-native`, `windows-native`, `linux-native-sync-persistent`) nur in `apps/desktop/src-tauri`.
- Eintrag: Dienst `pro.julian.billings.carddav`, Konto `username@host`.
- Hinter einer kleinen Schnittstelle `SecretStore { get, set, delete }`, damit Tests einen Speicher im Arbeitsspeicher nutzen. Gibt es keinen Schlüsselbund (z. B. Linux ohne Secret Service), meldet „Speichern“ das klar („Kein Schlüsselbund gefunden – Passwort kann nicht sicher gespeichert werden“) und speichert nichts.

### Quellenliste zur Laufzeit

- `ContactRegistry` hält **die aktive Quelle** (oder keine) hinter einem `RwLock<Option<Arc<dyn ContactSource>>>`; `contacts_sources` liefert damit höchstens einen Eintrag, und die UI aus PR #24 braucht keinen Umbau auf mehrere Quellen. Beim Start wird die gespeicherte Wahl gebaut: Mac-Quelle (nur macOS) oder CardDAV-Quelle, wenn ein Konto gespeichert ist – ohne Netzabfrage und **ohne Zugriff auf den Schlüsselbund** (sonst könnte beim Start ein Entsperr-Dialog erscheinen). Das Passwort liest die Quelle erst beim ersten echten Zugriff (`request_access`, `search`, `get`) über den übergebenen `SecretStore` und hält es danach im Speicher; fehlt es, meldet sie `Denied`. `availability` meldet bis dahin `Available`. *(Meine Festlegung.)*
- Befehle, die eine Quelle nutzen (`contacts_search`, `contacts_check` …), führen den Zugriff in `tauri::async_runtime::spawn_blocking` aus, damit HTTP die Oberfläche nicht blockiert.

### Aktive Quelle (Core)

- Gespeichert maschinenlokal: `contact_settings (machine_id PRIMARY KEY, active_source TEXT NULL)` – Werte `mac-contacts`, `carddav` oder leer. Mit in Migration `009`.
- Vorgabe ohne gespeicherte Wahl: auf macOS `mac-contacts` (so verhält sich eine bestehende Installation wie mit PR #24), sonst keine. Das Feststellen „macOS“ macht die Desktop-App und übergibt die Vorgabe; der Core kennt kein Betriebssystem.
- `Core::contacts().active_source()` und `switch_source(from, to)` (siehe Quellenwechsel). Wählbar ist `carddav` nur, wenn ein Konto gespeichert ist.

### Doppelte beim Übernehmen erkennen (Core)

- `Core::contacts().matches(contact: &Contact, choice) -> Vec<CustomerMatch { customer_id, customer_name, customer_number, reason: Email | NameAndPostalCode }>`: sucht unter allen nicht gelöschten, auf diesem Rechner **nicht verknüpften** Kunden.
  - **E-Mail:** gleiche Adresse (getrimmt, Groß-/Kleinschreibung egal) wie eine beliebige E-Mail des Kontakts.
  - **Name und PLZ:** gleicher normalisierter Anzeigename (Firma, sonst Ansprechpartner; getrimmt, Groß-/Kleinschreibung und Mehrfach-Leerzeichen egal, Rechtsformzusätze wie „GmbH“ bleiben Teil des Namens) **und** gleiche PLZ der gewählten Adresse.
  - Treffer nach Grund sortiert (E-Mail zuerst), höchstens 5.
- **Mit bestehendem Kunden verknüpfen** verwendet eine neue Funktion `link_keeping(customer_id, source, external_id, choice)`: legt die Verknüpfung an, **ohne Kundenfelder zu ändern**, und setzt `base` auf die aktuellen Kontaktfelder **des Kunden**. Der nächste `check` meldet dann genau die Felder, in denen Kontakt und Kunde abweichen, im bekannten Dialog „Ich habe neue Kontaktdaten gefunden“ zum feldweisen Übernehmen oder Behalten. So wird nichts still überschrieben. Die Oberfläche ruft nach dem Verknüpfen direkt `check` und öffnet den Dialog für diesen Kunden, falls es Abweichungen gibt. *(Meine Festlegung.)*

### Quellenwechsel (Core)

- `switch_source(to)` wechselt die aktive Quelle und ordnet bestehende Verknüpfungen der alten Quelle neu zu. Die alte Quelle muss dafür nicht mehr erreichbar sein: verglichen werden die in `contact_links.base` gespeicherten Felder und die alte Kennung.
  1. **Kennung:** Die vCard-`UID` eines iCloud-Kontakts entspricht in der Regel dem vorderen Teil der Mac-Kennung (`<UID>:ABPerson`). Passt genau ein Kontakt der neuen Quelle, wird er übernommen.
  2. **E-Mail:** sonst genau ein Kontakt mit der gespeicherten E-Mail.
  3. Kein oder mehrdeutiger Treffer → Verknüpfung wird gelöst (Kunde entsperrt, Daten bleiben).
  - Neu zugeordnete Verknüpfungen bekommen `base` = gespeicherte `base` der alten Verknüpfung, damit echte Abweichungen beim nächsten Abgleich erscheinen.
- Ergebnis `SwitchReport { relinked: n, released: Vec<{customer_id, customer_name}> }`.
- Die Neuzuordnung braucht die Kontakte der neuen Quelle: der Wechsel läuft daher erst, wenn die neue Quelle `Available` ist (bei CardDAV nach erfolgreichem Test).
- Wechsel auf „Keine“ löst nach Rückfrage alle Verknüpfungen.

### Tauri-Befehle (übersetzen nur)

- `integrations_carddav_get` → Konto ohne Passwort, plus `hasPassword`.
- `integrations_carddav_test(input, password?)` → Discovery, Ergebnis `{ addressbooks: [{ url, name, count }] }` oder Fehler mit Art (`auth`, `network`, `notCardDav`, `noAddressbook`). Speichert nichts. Fehlt das Passwort im Aufruf, wird das gespeicherte genommen.
- `integrations_carddav_save(input, password?)` → Konto im Core, Passwort im Schlüsselbund (nur wenn übergeben), Quelle neu registrieren.
- `integrations_carddav_remove` → Rückfrage in der UI; löscht Konto, Verknüpfungen, Schlüsselbund-Eintrag, Quelle; ist CardDAV aktiv, wird die aktive Quelle „Keine“.
- `contacts_active_source_get`, `contacts_switch_source(to)` → `SwitchReport`.
- `contacts_matches(external_id, choice)` und `contacts_link_keeping(customer_id, external_id, choice)` – nutzen die aktive Quelle.

### Oberfläche

Neuer Reiter **„Integrationen“** in den Einstellungen (zwischen „Daten“ und „Info“), Abschnitt „Kontakte“:

```
Kontakte übernehmen aus
 ( ) Kontakte-App dieses Macs      (nur auf macOS sichtbar)
 (•) iCloud
 ( ) Anderer CardDAV-Server
 ( ) Keine
```

- Bei „iCloud“ oder „Anderer CardDAV-Server“ erscheint darunter die Kontokarte. Die Wahl wird erst nach erfolgreichem „Verbindung testen“ und „Speichern“ wirksam.
- Hat die alte Quelle Verknüpfungen, fragt Billings vor dem Wechsel: „14 Kunden sind mit der Kontakte-App verknüpft. Billings ordnet sie iCloud zu; nicht eindeutig zuordenbare werden entsperrt.“ Danach: „12 von 14 Kunden neu verknüpft. 2 nicht gefunden: …“ mit Link zum jeweiligen Kunden (dort „Mit Adressbuch verknüpfen“).

Kontokarte:

```
Anbieter         (•) iCloud   ( ) Anderer CardDAV-Server
Server-URL       [https://…            ]   (nur bei „Anderer“)
Apple-ID         [max@icloud.com       ]
App-Passwort     [•••• •••• •••• ••••  ]   „App-spezifisches Passwort bei account.apple.com erzeugen“ (Link)
[Verbindung testen]   ✓ Verbunden – Adressbuch „Kontakte“, 214 Kontakte
Adressbuch       [Kontakte ▾]              (nur bei mehreren)
[Speichern]                    [Verbindung trennen]
```

- Fehlertexte: falsches/widerrufenes Passwort → „Anmeldung fehlgeschlagen. Erzeuge ein neues App-Passwort – nach einer Änderung des Apple-ID-Passworts werden alle App-Passwörter ungültig.“; Netzwerk → „Server nicht erreichbar“; kein CardDAV → „Unter dieser Adresse wurde kein Adressbuch gefunden“.
- Nach dem Speichern ist das Passwortfeld leer mit Hinweis „gespeichert im Schlüsselbund“; neues Passwort eingeben ersetzt es.
- Meldet die Quelle beim Abgleich `Denied`, zeigt die Kundenliste „iCloud-Anmeldung abgelaufen – in den Einstellungen erneuern“ mit Link zum Reiter.
- **Picker „Aus Adressbuch übernehmen“:** Nach Wahl eines Kontakts fragt die UI `contacts_matches`. Gibt es Treffer, kommt vor dem Formular:

  ```
  Diesen Kontakt gibt es vielleicht schon:
   (•) Max GmbH · K-0012 · gleiche E-Mail
   ( ) Max GmbH · K-0031 · gleicher Name und PLZ
   ( ) Neu anlegen
  [Weiter]
  ```
  „Verknüpfen“ ruft `contacts_link_keeping` und zeigt danach ggf. den Änderungsdialog; „Neu anlegen“ geht ins bisherige Formular.
- Nur über `ui/src/lib/api/` inkl. `fake.ts`.

### Zusammenspiel mit dem Datenordner-Sync

Konto (`contact_accounts`), aktive Quelle (`contact_settings`) und Verknüpfungen sind maschinenlokal, das Passwort liegt pro Rechner im Schlüsselbund. Ein Datenordner-Sync darf beide Tabellen nicht übertragen (wird in der Sync-Planung vermerkt, hier nicht gelöst). Da die vCard-UID anders als die Mac-Kennung rechnerübergreifend gilt, wäre automatisches Verknüpfen auf einem zweiten Rechner später möglich – nicht Teil dieser Arbeit.

## Tests

- `billings-carddav`: `map_vcard` mit Fixtures (iCloud vCard 3.0 mit `itemN.ADR`/`X-ABLabel`, maskierte Kommas/Semikolons, gefaltete Zeilen, Gruppenkarte, Karte ohne UID, vCard 4.0 von Nextcloud); Discovery, Laden, ETag-Aktualisierung, Redirect auf anderen Host, 401 → `Denied`, Netzfehler → `Err` gegen einen lokalen Test-Server (kleiner `TcpListener`-Mock mit aufgezeichneten Antworten); Konformitätstest `assert_contact_source_contract` gegen den Mock.
- Core: `contact_accounts` speichern/validieren/entfernen inkl. Auflösen der Verknüpfungen und Sperre gegen Kontoänderung; Migration; `matches` (E-Mail, Name+PLZ, verknüpfte und gelöschte Kunden ausgeschlossen, Reihenfolge, Grenze 5); `link_keeping` (Kundenfelder unverändert, `check` meldet danach genau die Abweichungen); `switch_source` mit `MemoryContacts` als alter und neuer Quelle (UID-Präfix, E-Mail, mehrdeutig, kein Treffer, Wechsel auf „Keine“).
- Desktop: Registry-Austausch zur Laufzeit; `SecretStore`-Fake.
- UI (Vitest, Fake-API): Quellenwahl inkl. Wechselbericht; Picker mit Treffern (verknüpfen / neu anlegen); Reiter Integrationen – Test erfolgreich/fehlgeschlagen, Speichern leert Passwortfeld, Trennen mit Rückfrage; „Im Adressbuch bearbeiten“ ausgeblendet bei `canOpen = false`.
- Manuelle Prüfliste mit echtem iCloud-Konto (Julian gibt Apple-ID und App-Passwort selbst ein): Test, Speichern, Neustart ohne Netzabfrage vor dem ersten Zugriff, Übernehmen, Ort in iCloud ändern → Abgleich, App-Passwort widerrufen → Hinweis.

## Dem Bauenden überlassen

Genaue XML-Anfragen und deren Parser (z. B. `quick-xml`), Aufteilung in Dateien, Ländertabelle, exakte Meldungstexte außer den oben genannten, Gestaltung der Karte im Rahmen der vorhandenen ui-sdk-Komponenten.

## Offen

Nichts, was Julian noch entscheiden müsste. Annahmen (korrigierbar): ein Konto pro Rechner; genau eine aktive Quelle; Vorgabe auf dem Mac „Kontakte-App“; Treffer nur über E-Mail oder Name+PLZ; Cache nur im Speicher, 60 s; Reiter heißt „Integrationen“.
