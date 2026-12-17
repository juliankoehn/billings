# Mini-CRM – Design

Stand: 2026-12-17. Erweitert „Firmen und Kontakte“ (`2026-12-17-firmen-kontakte-design.md`) auf demselben Branch `feat/companies-contacts`. Vorbilder: HubSpot, Twenty.

## Absicht

Firmen und Kontakte werden ein kleines CRM: Detailseite mit Zeitleiste, konfigurierbarer Status, Tags, Filter und gespeicherte Ansichten, Notizen als eigene Entität, mehrere Ansprechpersonen pro Projekt. Firma und Kontakt sind im Datenmodell zwei getrennte Modelle.

## Ziele

1. **Datenmodell:** „Firma“ und „Kontakt“ als getrennte Modelle in Einstellungen › Datenmodell, dazu „Notiz“. Kein „Gilt für“ mehr.
2. **Status** an Firma und Kontakt, Werte pro Modell konfigurierbar (Name, Farbe, Reihenfolge, Archivieren) wie in Twenty.
3. **Tags**: frei, farbig, gemeinsam für Firmen und Kontakte, mehrere pro Datensatz.
4. **Zeitleiste** auf den Detailseiten: Notizen, Rechnungen, Angebote, Änderungen.
5. **Änderungsprotokoll** für Firmen und Kontakte: Feld, alt, neu, Quelle, Zeitpunkt.
6. **Notizen**: Standard-Entität mit Titel, Text, Datum und eigenen Feldern; hängt an Firmen, Kontakten und/oder Projekten.
7. **Listen**: Filter nach Status, Tags, eigenen Feldern; benannte gespeicherte Ansichten.
8. **Projekte**: mehrere Ansprechpersonen mit Rolle.

## Nicht-Ziele

- Deals/Pipeline, Aufgaben, E-Mail-Postfach, Mehrbenutzer/Besitzer.
- Änderungsprotokoll für andere Modelle als Firma und Kontakt.
- Notizen auf Dokumenten (PDF).

## Anti-Ziele

- Gestellte Dokumente ändern sich.
- Eigene Feldwerte gehen bei der Trennung der Modelle verloren.
- Die Zeitleiste zeigt Dinge, die es nicht (mehr) gibt, oder lässt gestellte Rechnungen weg.

## Ansätze (Zeitleiste)

- **A, zusammengesetzt (gewählt):** Notizen, Rechnungen und Angebote werden beim Anzeigen aus ihren Tabellen gelesen; gespeichert wird nur das Änderungsprotokoll. Reicht sofort in die Vergangenheit, keine Doppeldaten.
- B, eigenes Aktivitätenprotokoll: einfache Abfrage, aber leere Vergangenheit und jede Ereignisart braucht einen Schreiber.

Vom Nutzer bestätigt: A, direkt auf diesem Branch, Status konfigurierbar wie in Twenty.

## Datenmodell

Migration `012_crm.sql` (+ Rust-Schritt):

- `custom_fields`: Modell „customer“ wird in der Oberfläche zu zwei Modellen. Technisch bleibt `CustomModel::Customer` mit `applies_to`, aber nur noch `company` oder `person`. Neuer Modellschlüssel in der API: `CustomModel::Company` und `CustomModel::Person` als Sicht auf `customers`/`customers_x` mit festem `applies_to`. Schlüssel sind pro (Modell, Art) eindeutig.
- **Trennung bestehender „beide“-Felder** im Rust-Schritt: Das Feld wird Firmenfeld. Für Kontakte entsteht ein neues Feld mit gleicher Beschriftung, gleichem Schlüssel, Typ, Optionen, Pflicht, Reihenfolge und neuer Spalte; die Werte der Personenzeilen werden in die neue Spalte kopiert und in der alten geleert. Listenansichten und Revisionen: neue Revision „angelegt (Trennung)“.
- `crm_statuses(id, model TEXT 'company'|'person', label, color, position, archived_at)`; Vorgabe je Modell: Lead, Interessent, Kunde, Inaktiv.
- `settings`: pro Modell `status_after_first_invoice` (Status-ID oder leer; Vorgabe: „Kunde“).
- `customers.status_id TEXT NULL REFERENCES crm_statuses(id)`. Migration: Datensätze mit mindestens einer gestellten Rechnung als Empfänger → „Kunde“, sonst „Lead“. Ansprechpartner (Person mit Firma) → „Lead“.
- `tags(id, label, color, archived_at)`, `customer_tags(customer_id, tag_id, PRIMARY KEY(customer_id, tag_id))`.
- `customer_changes(id, customer_id, field TEXT, old_value TEXT, new_value TEXT, source TEXT, changed_at TEXT)`. `field` ist ein Systemname (`companyName`, `street`, `status`, `tags`, `companyId`, …) oder `custom:<field-id>`. Quelle: `manual`, `addressbook`, `system` (z. B. Statusautomatik, Lösen beim Firmenlöschen), `migration`.
- `notes(id, title, body, noted_at, created_at, updated_at, deleted_at)`, `note_links(note_id, entity TEXT 'customer'|'project', entity_id, PRIMARY KEY(note_id, entity, entity_id))`, `notes_x` und `CustomModel::Note` (Präfix ohne Platzhalter).
- `project_contacts(project_id, person_id, role TEXT, position INTEGER, PRIMARY KEY(project_id, person_id))`.
- `saved_views(id, list, name, columns, sort, filters, position)`; die bisherige `list_views`-Zeile einer Liste bleibt die „Standardansicht“.

## Regeln

- **Status:** Firmen und Kontakte haben genau einen Status (nicht leer nach Migration; neue Datensätze bekommen den ersten nicht archivierten Status des Modells). Archivierte Status bleiben an Datensätzen sichtbar, sind aber nicht mehr wählbar. Löschen eines Status nur, wenn kein Datensatz ihn nutzt.
- **Automatik:** Beim Stellen einer Rechnung: Ist für die Art des Empfängers `status_after_first_invoice` gesetzt und hat der Empfänger einen Status mit kleinerer Position, wird er auf diesen Status gesetzt (Protokoll-Quelle `system`). Nur beim ersten Stellen relevant, aber idempotent formuliert („Position kleiner“).
- **Protokoll:** Jede Änderung über `CustomerService::create/update`, Adressbuch-Übernahme (`resolve`, `link`), Status, Tags, eigene Felder und Lösen beim Firmenlöschen schreibt je geändertem Feld eine Zeile. Anlegen schreibt eine Zeile `field = "created"`. Werte als Anzeige-Text (Optionen: Beschriftung zum Zeitpunkt; Firma: Name).
- **Notizen:** Mindestens eine Verknüpfung oder keine (lose Notizen erlaubt, in der Notizenliste sichtbar). Text ist Markdown-Klartext, Anzeige als Absätze, keine HTML-Ausführung. Weiches Löschen.
- **Projekt-Ansprechpersonen:** Nur Personen der Empfänger-Firma; bei Privatkontakt als Empfänger leer. Rechnungen aus dem Projekt bekommen die erste Person als Ansprechpartner. Wechselt eine Person die Firma, wird sie aus Projekten der alten Firma entfernt.

## Zeitleiste

`TimelineService::for_customer(id, include_contacts: bool, limit, before) -> Vec<TimelineEntry>`, absteigend nach Zeit:

- `Note` (noted_at), `InvoiceIssued` (Datum, Nummer, Betrag), `InvoicePaid`, `InvoiceCancelled`, `OfferCreated`, `OfferAccepted`, `OfferRejected`, `Change` (Feld, alt, neu, Quelle).
- Firma mit `include_contacts = true`: auch Notizen und Änderungen ihrer Kontakte, Dokumente mit ihr als Empfänger. Kontakt: Dokumente, bei denen er Empfänger oder Ansprechpartner ist.
- Seitenweise über `before` (Zeitstempel) und `limit` (Vorgabe 50).

## Oberfläche

- **CRM-Menü:** Firmen, Kontakte, Notizen.
- **Detailseite Firma/Kontakt:** Kopf mit Name, Status-Auswahl (farbiger Punkt), Tags (Chips, „+ Tag“ mit Suche und Neuanlage). Zweispaltig: links Stammdaten und eigene Felder, rechts Zeitleiste mit Notiz-Eingabe oben und Filter (Alles, Notizen, Dokumente, Änderungen). Reiter bleiben für Kontakte (Firma), Rechnungen, Angebote, Projekte.
- **Listen:** Spalten Status und Tags; Filterleiste mit Status (mehrfach), Tags (mehrfach), eigenen Feldern; Ansichten-Auswahl („Standard“, gespeicherte, „Ansicht speichern“, umbenennen, löschen).
- **Notizen:** Liste mit Titel, verknüpften Datensätzen, Datum; Detail/Editor mit Verknüpfungen und eigenen Feldern.
- **Einstellungen › Datenmodell:** Modelle Firma, Kontakt, Projekt, Angebot, Rechnung, Artikel, Notiz. Bei Firma und Kontakt oben „Status“ mit Werteliste (umbenennen, Farbe, ziehen, archivieren, löschen wenn ungenutzt) und „Nach erster Rechnung“.
- **Einstellungen › Tags** im Datenmodell-Reiter unter einem Abschnitt „Tags“ (umbenennen, Farbe, archivieren).
- **Projekt:** Abschnitt „Ansprechpersonen“ mit Hinzufügen aus Kontakten der Firma, Rolle, Reihenfolge.

## Dem Umsetzer überlassen

Komponentenschnitt, Farbpalette (feste Liste von 8 Farben), Darstellung der Zeitleisten-Einträge, Paginierung in der UI („Mehr laden“).
