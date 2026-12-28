# Firmen und Kontakte – Design

Stand: 2026-12-17. Baut auf „Eigene Felder“ (PR #32, `2026-12-17-custom-fields-design.md`) und dem Adressbuch (`2026-12-16-carddav-contacts-design.md`) auf. Umsetzung erst nach dem Merge von PR #32.

## Absicht

Billings bekommt ein CRM-Grundgerüst wie HubSpot oder Twenty: **Firmen** (Organisationen) und **Kontakte** (Personen) als eigene Menüpunkte statt der einen Liste „Kunden“. Eine Firma hat beliebig viele Kontakte. Darauf bauen eigene Felder und später eigene Modelle auf.

Heute ist ein Kunde Firma und Ansprechpartner in einem Datensatz (`company_name` plus ein Freitextfeld `contact_name`). Mehrere Ansprechpartner pro Firma, Telefonnummern oder Rollen gehen nicht, und das Adressbuch (vCards sind Personen mit Firmenangabe) passt nur halb.

## Ziele

- Navbar: „Firmen“ und „Kontakte“ ersetzen „Kunden“.
- Eine Firma hat 0..n Kontakte; ein Kontakt gehört zu höchstens einer Firma. (Seit 2026-12-28 auch zu mehreren, siehe [2026-12-28-contact-companies-design.md](2026-12-28-contact-companies-design.md).)
- Rechnungsempfänger ist **eine Firma oder ein Kontakt ohne Firma** (Privatkunde).
- Bei Firmen als Empfänger wählbarer **Ansprechpartner** pro Rechnung und Angebot („z. Hd.“).
- „Aus Adressbuch übernehmen“ legt Kontakt und Firma an oder ordnet einer bestehenden Firma zu.
- Firmen-Detailseite zeigt Kontakte, Rechnungen, Angebote, Projekte.
- Bestehende Daten werden automatisch überführt; gestellte Dokumente ändern sich nicht.

## Nicht-Ziele

- Firmenhierarchien (Konzern › Tochter), ein Kontakt bei mehreren Firmen.
- Aktivitäten, Notizen-Timeline, Deals/Pipeline.
- „Partner“ aus der Gutschriften-Notiz (kommt dort, kann später `kind` erweitern).
- Zurückschreiben ins Adressbuch.

## Anti-Ziele

- Eine gestellte Rechnung, ein angenommenes Angebot oder eine AB sieht nach der Migration anders aus.
- Rechnungs-, Angebots- oder Projektdaten verlieren ihren Empfänger.
- Eigene Feldwerte gehen bei der Migration verloren.

## Ansätze

1. **Eine Tabelle mit Art (gewählt).** `customers` bleibt die Tabelle für alle Kontakte im weiten Sinn und bekommt `kind` (`company` | `person`) und `company_id` (Person → Firma). Firmen und Personen sind Zeilen derselben Tabelle. Alle bestehenden `customer_id`-Verweise (Rechnungen, Angebote, Projekte, Adressbuch-Links, `customers_x`) bleiben gültig, keine Tabelle muss umgebaut werden. Nachteil: Personen tragen Spalten, die nur Firmen nutzen (USt-IdNr., Leitweg-ID), und umgekehrt.
2. **Eigene Tabelle `persons` und Empfänger als Firma-oder-Person.** Sauberste Trennung, aber `invoices`, `offers` und `projects` brauchen `customer_id` nullable plus `person_id` – in SQLite heißt das Tabellen neu aufbauen, mit allen Fremdschlüsseln darauf. Billingdaten (Zahlungsziel, Steuermodus, Kundennummer) müssten für Privatkunden in beiden Tabellen existieren.
3. **Parteien-Modell** (Partei + Rollen wie Kunde/Lieferant/Ansprechpartner). Am flexibelsten, für den heutigen Bedarf überdimensioniert.

Gewählt: 1 – geringstes Migrationsrisiko für GoBD-relevante Daten, alle Verweise bleiben stabil, und Lexoffice/sevDesk arbeiten genauso („Kontakt“ = Firma oder Person).

Code-Name: Tabelle und Typ bleiben `customers` / `Customer` (Umbenennen träfe 15 Core-Dateien und die generierten Bindings ohne fachlichen Gewinn). In der Oberfläche heißt es nie mehr „Kunde“, sondern „Firma“ oder „Kontakt“; „Empfänger“ für das Feld auf Rechnungen.

## Datenmodell

Migration `011_companies_contacts.sql`, zusätzliche Spalten an `customers`:

| Spalte | Typ | Bedeutung |
|---|---|---|
| `kind` | TEXT NOT NULL DEFAULT 'company' | `company` oder `person` |
| `company_id` | TEXT NULL REFERENCES customers(id) | nur bei `person`: zugehörige Firma |
| `first_name`, `last_name` | TEXT NOT NULL DEFAULT '' | nur Personen |
| `position` | TEXT NOT NULL DEFAULT '' | Rolle, z. B. „Buchhaltung“ |
| `phone`, `mobile` | TEXT NOT NULL DEFAULT '' | beide Arten |

Index auf `(company_id)` und `(kind, deleted_at)`.

Regeln (im Core, `CustomerInput::validate`):

- `company`: `company_name` Pflicht. Adresse beim Speichern optional (Pflicht erst, wenn ein Dokument das Haus verlässt, siehe Rechnungsempfänger). `first_name`/`last_name`/`company_id` leer.
- `person`: `last_name` oder `first_name` Pflicht. `company_name` wird nicht genutzt. Adresse optional.
- `company_id` muss auf eine nicht gelöschte Zeile mit `kind = company` zeigen; eine Person kann nicht Firma einer Person sein.
- Steuer- und Rechnungsfelder (`vat_id`, `leitweg_id`, `tax_mode`, `payment_days`, Zahlungsarten, `e_invoice_format`, `customer_number`) gelten für Firmen und für Personen ohne Firma. Bei Personen mit Firma sind sie ausgeblendet und werden ignoriert.
- `contact_name` wird nach der Migration nicht mehr geschrieben und bleibt nur für alte Datenbankstände und eingefrorene Snapshots stehen. Alle Leser im Core wechseln auf `display_name` bzw. die SQL-Entsprechung (`CASE kind WHEN 'person' THEN trim(first_name || ' ' || last_name) ELSE company_name END`), u. a. `Customer::validate`, `einvoice.rs` (Käufername), `contact.rs`, `custom_fields.rs` und `custom_lifecycle.rs` (Verwendungs- und Anzeigeabfragen). *(Builder-Check, meine Entscheidung.)*
- **Kundennummer:** Firmen und Personen ohne Firma bekommen wie heute eine Nummer aus `next_customer_number`. Personen mit Firma bekommen keine (leer), der Zähler läuft für sie nicht weiter. Bestehende Nummern bleiben unverändert; in der Migration neu angelegte Ansprechpartner bekommen keine. Wird eine Person später von ihrer Firma gelöst, bekommt sie beim nächsten Speichern eine Nummer. *(Meine Entscheidung.)*
- `display_name`: Firma → `company_name`; Person → „Vorname Nachname“.

### Rechnungsempfänger und Ansprechpartner

- Neues Feld `attention_id` (TEXT NULL REFERENCES customers(id)) an `invoices` und `offers` (Spalten hinzufügen, kein Neuaufbau). Auftragsbestätigungen übernehmen es vom Angebot; Rechnungen aus Angebot, Zahlungsplan oder Zeiterfassung ebenfalls vom Angebot bzw. leer.
- Als Empfänger (`customer_id`) erlaubt: Firmen und Personen **ohne** Firma. Eine Person mit Firma kann nicht direkt Empfänger sein; man wählt ihre Firma und sie als Ansprechpartner.
- `attention_id` nur erlaubt, wenn der Empfänger eine Firma ist und die Person zu ihr gehört. Wechselt der Empfänger, wird `attention_id` geleert.
- Die Adresse des Empfängers (Firma oder Privatkunde) ist Pflicht, sobald ein Dokument das Haus verlässt oder eingefroren wird, nicht beim Anlegen – sonst scheitert jeder Adressbuch-Import ohne Anschrift. Vollständig heißt: Straße, PLZ, Ort und Land nicht leer; das Land ist im Dialog mit „DE“ vorbelegt. Geprüft an genau diesen Stellen: Rechnung stellen (`issue`, gilt auch für Rechnungen aus Zahlungsplan und Zeiterfassung), Angebot auf „offen/versendet“ setzen, Angebot annehmen, AB erstellen. Fehlermeldung (Feld `customerId`) nennt Firma bzw. Kontakt und führt zu ihm. *(Meine Entscheidung.)*
- Firmen haben keine Adresspflicht beim Speichern (Entscheidung des Nutzers, ersetzt die frühere Regel). „Firma X neu anlegen“ beim Adressbuch-Import legt Firma und Person auch ohne Anschrift auf der Karte an; ebenso eine Firmenkarte ohne Anschrift. Ein unbekanntes Land auf der Karte bleibt leer und zählt damit als fehlende Anschrift.
- Wechselt der Empfänger eines Entwurfs – von Hand oder geerbt beim Anlegen aus Angebot oder Zahlungsplan –, bleibt `attention_id` nur, wenn die Person zur neuen Firma gehört; sonst wird es geleert. *(Meine Entscheidung.)*
- Projekte: `customer_id` wie Rechnungen (Firma oder Person ohne Firma); kein Ansprechpartner (YAGNI).

### Eingefrorener Stand

- `InvoiceSnapshot.buyer` bleibt ein `Customer`. Zusätzlich `attention: Option<SnapshotPerson>` mit Name, Position, E-Mail, Telefon. Gleiches für `OfferSnapshot`.
- PDF: Unter dem Empfängernamen „z. Hd. Vorname Nachname“, wenn ein Ansprechpartner gesetzt ist. Privatkunde: Name statt Firmenname.
- E-Rechnung: Ansprechpartner → `BuyerTradeParty/DefinedTradeContact` (PersonName, Telefon, E-Mail; BT-56/57/58). Privatkunde: Name als `BuyerTradeParty/Name`. Das ersetzt die heutige Logik über `contact_name` (`einvoice.rs:307`).
- Alte Snapshots ohne `attention` werden unverändert gerendert (serde default `None`, alte `contact_name`-Werte im eingefrorenen `buyer` gelten weiter).

### E-Mail-Versand

Empfängeradresse beim Versand: E-Mail des Ansprechpartners, falls gesetzt und nicht leer, sonst die des Empfängers.

## Migration bestehender Daten

Läuft in Migration 011, eine Transaktion:

1. Jede Zeile mit nicht leerem `company_name` → `kind = company`.
   - Ist `contact_name` gesetzt: neue Zeile `kind = person`, `company_id` = diese Firma, Name gesplittet (letztes Wort → `last_name`, Rest → `first_name`; ein Wort → `last_name`), E-Mail der Firma übernommen, Rest leer, neue UUID, `created_at` = jetzt.
   - `attention_id` = diese neue Person bekommen: Rechnungsentwürfe und Angebote im Status Entwurf oder offen dieser Firma. Diese haben keinen eingefrorenen Stand und werden ohnehin live gerendert; ihr PDF zeigt den Ansprechpartner danach als „z. Hd.“-Zeile statt als zweite Namenszeile. Gestellte Rechnungen, angenommene oder abgelehnte Angebote und ABs bleiben unberührt. Projekte bekommen nichts (kein Ansprechpartnerfeld). *(Meine Entscheidung.)*
2. Zeilen mit leerem `company_name` → `kind = person`, Name aus `contact_name` gesplittet. Sie bleiben Empfänger ihrer Rechnungen (Privatkunden).
3. Gestellte Rechnungen, angenommene Angebote, ABs: unverändert (Snapshot).
4. Adressbuch-Verknüpfungen: Eine vCard mit Person ist künftig an die Person gebunden, nicht an die Firma.
   - Verknüpfte Firma mit `contact_name` (die Karte war eine Person mit ORG): Die Verknüpfung zieht auf den neu angelegten Ansprechpartner um (`contact_links.customer_id` umschreiben). Die Firma ist danach nicht mehr verknüpft und ihre Felder sind frei. Erkennungsmerkmal: der gespeicherte Basisstand (`base`) hat einen nicht leeren Ansprechpartner.
   - Verknüpfte Firma ohne Ansprechpartner im Basisstand: Die Karte war eine Firmenkarte, die Verknüpfung bleibt an der Firma.
   - Verknüpfte Zeile ohne `company_name` (wird Person): bleibt verknüpft.
   - Der Abgleich vergleicht je Art andere Felder: Person → Vorname, Nachname, E-Mail, Telefon, Adresse (nur ohne Firma); Firma → Firmenname, Adresse, E-Mail, Telefon. Damit entstehen nach der Migration keine Dauer-Abweichungen. *(Builder-Check, meine Entscheidung.)*
5. Eigene Felder: siehe unten.

`db::migrate` führt heute nur SQL-Texte aus `MIGRATIONS` aus. Es wird erweitert: Ein Migrationseintrag ist SQL plus optionaler Rust-Schritt (`fn(&Transaction) -> Result<()>`), der in derselben Transaktion nach dem SQL läuft, bevor `user_version` hochgezählt wird. Migration 011 nutzt ihn für Namens-Split, neue Personen, `attention_id` und Umzug der Verknüpfungen; das SQL fügt nur Spalten und Indizes hinzu. Der Rust-Schritt ist einzeln testbar. *(Builder-Check, meine Entscheidung.)*

## Eigene Felder

- `CustomModel::Customer` wird in der Oberfläche zu zwei Modellen: **Firma** und **Kontakt**. Technisch bleibt eine Begleittabelle `customers_x`; Felddefinitionen bekommen `applies_to` (`company` | `person` | `both`).
- Bestehende Kundenfelder → `company`, außer eine migrierte Privatperson (Schritt 2) hat in diesem Feld einen Wert: dann `both`. So geht kein Wert verloren, und neue Ansprechpartner bekommen nicht plötzlich Firmen-Pflichtfelder. *(Meine Entscheidung.)*
- In der Migration neu angelegte Ansprechpartner bekommen keine `customers_x`-Zeile, ihre Werte sind leer. Pflichtfelder greifen wie immer erst beim nächsten Speichern.
- Formulare und Listen zeigen nur Felder, die zur Art passen.
- Platzhalter: `{kunde.x}` bleibt und bedeutet „Empfänger“ (Firma oder Privatkunde). Neu `{ansprechpartner.x}` für eigene Felder und `{ansprechpartner.name}`, `{ansprechpartner.email}`, `{ansprechpartner.telefon}` als feste Werte. Leerer Wert → Zeile entfällt wie bisher.
- Neue Pflichtfelder an Personen werden wie bisher erst beim Speichern geprüft.

## Adressbuch

- „Aus Adressbuch übernehmen“ zieht unter **Kontakte**. Die Firmen-Seite hat denselben Knopf und setzt die Firma vor.
- vCard mit Person (N/FN) → Person. Hat sie `ORG`:
  - Gibt es eine Firma mit gleichem Namen (case-folded, `fold_case`), schlägt der Dialog „Zu Firma X hinzufügen“ vor.
  - Sonst „Firma X neu anlegen“ (Adresse aus der vCard geht an die Firma, nicht an die Person) oder „ohne Firma“.
- vCard, die nur eine Firma ist (Apple `X-ABShowAs:COMPANY`, oder N leer und ORG gesetzt) → Firma.
- Verknüpfung, Sperre und Änderungsdialog funktionieren je Zeile wie heute. Bei einer verknüpften Person mit Firma sind ihre Personenfelder gesperrt; die Firmenadresse nicht (die Firma ist nicht verknüpft).
- Dubletten-Suche (`find_duplicates`) prüft Personen über E-Mail oder Name + Firma, Firmen über Name + PLZ.

## Oberfläche

```
Rechnungen  Angebote ▾  Projekte  Firmen  Kontakte  Produkte  Einstellungen
```

- **Firmen** (`#/companies`): Liste mit Name, Ort, Anzahl Kontakte, offene Summe, eigene Spalten. Detailseite mit Reitern Übersicht, Kontakte, Rechnungen, Angebote, Projekte. Kontakte-Reiter: „Kontakt hinzufügen“, „Aus Adressbuch übernehmen“.
- **Kontakte** (`#/contacts`): Liste mit Name, Firma (Link), Position, E-Mail, Telefon. Filter „ohne Firma“. Detailseite: Daten, Firma, bei Privatkunden Rechnungsdaten und Rechnungen.
- **Empfänger-Auswahl** in Rechnung, Angebot, Projekt: eine Suche über Firmen und Personen ohne Firma, Personen mit Firma erscheinen als „Name – Firma“ und setzen bei Auswahl Firma + Ansprechpartner.
- **Ansprechpartner-Feld** im Rechnungs- und Angebotseditor: Dropdown mit den Kontakten der Firma, „Neuer Kontakt…“ am Ende.
- Alte Routen `#/customers` und `#/customer/<id>` leiten weiter (Firma oder Kontakt je nach `kind`).
- Kein Adressbuch eingerichtet: leere Kontaktliste zeigt „Adressbuch verbinden“ mit Link zu Einstellungen › Integrationen.

## Löschen

- Firma löschen (weich, wie heute): Ihre Kontakte bleiben und werden von der Firma gelöst (`company_id = NULL`) – sie werden damit Privatkontakte. Der Dialog sagt das vorher („3 Kontakte werden von der Firma gelöst“).
- Person löschen: Offene Entwürfe mit ihr als Ansprechpartner verlieren den Ansprechpartner. Gestellte Dokumente unberührt.
- Löschen bleibt blockiert, solange Entwürfe den Datensatz als Empfänger nutzen (heutiges Verhalten).

## Dem Umsetzer überlassen

- Komponentenschnitt der neuen Seiten, Wiederverwendung von `Customers.svelte`/`CustomerDetail.svelte`.
- Reihenfolge und Darstellung der Spalten.
- Ob `customer.rs` in `company.rs`/`person.rs` aufgeteilt wird.
