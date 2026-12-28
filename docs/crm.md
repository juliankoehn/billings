# CRM: Status, Tags, Verlauf, Aktivitäten, Ansichten

Firmen und Kontakte (siehe [contacts.md](contacts.md)) bilden ein kleines CRM: Jeder Datensatz hat einen Status, beliebige Tags, ein Änderungsprotokoll und einen Verlauf. Aktivitäten (Anruf, Termin, Aufgabe, E-Mail, Frist …) mit Fälligkeit und Erledigt-Haken hängen an Firmen, Kontakten und Projekten. Listen lassen sich nach Status, Tags und eigenen Feldern filtern und als benannte Ansichten speichern. Projekte haben mehrere Ansprechpersonen.

Alle Regeln stehen im Core (`crates/billings-core`, Dienste `crm`, `activity`, `customer_field`, `timeline`, `custom_fields`); die Oberfläche zeigt nur an.

## Status

- Firmen und Kontakte haben genau einen Status. Die Werte sind je Modell getrennt (Firma, Kontakt) und unter **Einstellungen › Datenmodell** bei Firma bzw. Kontakt im Abschnitt „Status“ einstellbar: Name, Farbe, Reihenfolge, archivieren, löschen.
- Vorgabe je Modell: **Lead**, **Interessent**, **Kunde**, **Inaktiv** (grau, blau, grün, rot). Farben stammen aus einer festen Palette: grau, rot, orange, gelb, grün, türkis, blau, lila.
- Neue Datensätze bekommen den ersten nicht archivierten Status ihres Modells. Wechselt ein Datensatz die Art (Firma ↔ Kontakt), bekommt er die Vorgabe des neuen Modells.
- **Archivieren:** Ein archivierter Status bleibt an Datensätzen sichtbar, ist aber nicht mehr wählbar. Der letzte wählbare Status eines Modells lässt sich nicht archivieren.
- **Löschen:** Nur, wenn kein (nicht gelöschter) Datensatz den Status nutzt; sonst lehnt der Core mit Meldung ab. Gelöschte Datensätze werden dabei auf die Vorgabe umgehängt.
- Den Status wählst du auf der Detailseite im Kopf (farbiger Punkt mit Namen).

### Automatik „Nach erster Rechnung“

Je Modell lässt sich ein Status „Nach erster Rechnung“ wählen (Vorgabe: **Kunde**; „nicht ändern“ schaltet die Automatik aus). Beim Stellen einer Rechnung setzt der Core den Empfänger auf diesen Status, wenn sein aktueller Status in der Reihenfolge **vor** dem Zielstatus steht (oder er keinen hat). Ein Empfänger mit „Inaktiv“ (hinter „Kunde“) bleibt also „Inaktiv“. Die Regel ist idempotent; Stornos lösen sie nicht aus. Die Änderung erscheint im Protokoll mit Quelle „System“.

## Tags

Tags sind freie, farbige Schlagworte, gemeinsam für Firmen und Kontakte, mehrere je Datensatz. Auf der Detailseite fügst du sie mit **+ Tag** hinzu (Suche, „„X“ anlegen“ legt einen neuen an) und entfernst sie am Chip. Unter **Einstellungen › CRM › Tags** lassen sie sich umbenennen, umfärben und archivieren; archivierte Tags bleiben an Datensätzen stehen, lassen sich aber nicht neu zuweisen. Namen sind eindeutig (ohne Groß-/Kleinschreibung).

## Änderungsprotokoll

Jede Änderung an einer Firma oder einem Kontakt schreibt je geändertem Feld eine Zeile in `customer_changes`: Feld, alter Wert, neuer Wert, Quelle, Zeitpunkt. Anlegen schreibt eine Zeile `created`. Werte stehen als Anzeigetext (Optionen mit ihrer Beschriftung zum Zeitpunkt, Firma mit ihrem Namen, Tags kommagetrennt).

| Quelle | Auslöser |
|---|---|
| manuell (`manual`) | Bearbeiten in Billings: Stammdaten (auch einzeln per Inline-Bearbeitung), Status, Tags, eigene Felder |
| Adressbuch (`addressbook`) | Übernehmen, Verknüpfen und Abgleich aus dem Adressbuch |
| System (`system`) | Statusautomatik beim Stellen einer Rechnung; Lösen von Kontakten beim Löschen ihrer Firma |
| Migration (`migration`) | Startstatus aus Migration 012 |

Feldnamen sind Systemnamen (`companyName`, `street`, `status`, `tags`, `companyId`, …) oder `custom:<Feld-ID>` für eigene Felder; der Verlauf zeigt sie mit deutscher Beschriftung.

## Detailseiten von Firma und Kontakt

Aufbau nach dem Vorbild Pipedrive, ohne Reiter:

- **Kopf:** Zurück-Pfad, Name, Status-Pill und Tags (**+ Tag**). Rechts „Neues Angebot“, „Neue Rechnung“ (bei Firmen und Kontakten ohne Firma, dazu „Letzte duplizieren“) und das Menü **⋯** mit „Bearbeiten“ (der bisherige Dialog mit allen Feldern), „Im Adressbuch öffnen“ (nur verknüpft und wenn die Quelle das kann) und „Löschen“ (mit Rückfrage; bei Firmen steht dort, wie viele Kontakte gelöst werden).
- **Links** (≈ 22rem, bleibt beim Scrollen stehen) aufklappbare Karten; welche zu sind, merkt sich die App für alle Detailseiten (`localStorage`, Schlüssel `billings.detailCards`):
  - **Details:** Stammdaten und eigene Felder zum direkten Bearbeiten. Klick auf den Wert öffnet die Eingabe; Enter oder Verlassen des Felds speichert genau dieses Feld (`customersUpdateField`), Esc verwirft. Fehler stehen am Feld, die Eingabe bleibt offen. Die Adresse ist eine Gruppe (Straße, PLZ, Ort, Land). Umsatzsteuer, E-Rechnung und Auswahlfelder speichern beim Wählen. Vom Adressbuch geführte Felder zeigen ein Schloss mit dem Hinweis „Aus dem Adressbuch“ und sind nicht bearbeitbar. Eigene Felder vom Typ Datum, Ja/Nein, Mehrfachauswahl und Verknüpfung bearbeitest du über „⋯ › Bearbeiten“. Unten Verknüpfen bzw. Lösen der Adressbuch-Verknüpfung.
  - **Kontakte** (bei Firmen, **+** legt einen an, „Aus Adressbuch übernehmen“) bzw. **Firma** (bei Kontakten, mit Auswahl zum Umhängen).
  - **Projekte** des Empfängers (**+** legt eins an).
  - **Übersicht:** Umsatz dieses Jahr (netto; Schlussrechnungen nur mit dem Rest nach Abzug der Abschläge, stornierte Rechnungen zählen nicht), offener Betrag, letzte Rechnung, offene Angebote (`customersSummary`).
- **Rechts:** „Aktivität planen“ (Typ, Betreff, Datum; „Mehr“ öffnet den vollen Dialog mit den Eingaben), **Fokus** (offene Aktivitäten, überfällige rot, abhaken mit dem Kästchen) und **Verlauf**.
- Unter 900px Breite stehen die Karten über Planen, Fokus und Verlauf.

Die Projektseite hat ebenfalls „Aktivität planen“ und „Fokus“ (Aktivitäten, die mit dem Projekt verknüpft sind).

## Verlauf

Die Detailseiten von Firma und Kontakt zeigen rechts den Verlauf, neueste Einträge zuerst. Sie wird beim Anzeigen zusammengesetzt (`TimelineService::for_customer`), gespeichert wird nur das Protokoll:

- **Erledigte Aktivitäten** (Zeitpunkt des Abhakens). Offene und gelöschte erscheinen nicht; offene zeigt der Fokus.
- **Rechnungen:** gestellt, bezahlt, storniert (am Original, mit Link auf die Stornorechnung). Entwürfe erscheinen nicht.
- **Angebote:** erstellt, angenommen, abgelehnt (ohne Entwürfe).
- **Änderungen** aus dem Protokoll.

Eine Firma zeigt zusätzlich Aktivitäten und Änderungen ihrer Kontakte (mit dem Namen des Kontakts) und Dokumente, deren Empfänger sie ist. Ein Kontakt zeigt Dokumente, bei denen er Empfänger oder Ansprechpartner ist. Darüber filterst du mit den Chips Alle, Aktivitäten, Rechnungen, Angebote, Änderungen. Ein Klick auf eine Aktivität öffnet sie im Dialog. „Mehr laden“ holt ältere Einträge (seitenweise über den Zeitpunkt des letzten Eintrags).

## Aktivitäten

Aktivitäten ersetzen die früheren Notizen (Menü **CRM › Aktivitäten**). Jede hat einen Typ, Betreff (leer = Name des Typs), Beschreibung (Klartext, HTML wird nie ausgeführt), Fälligkeit (Datum Pflicht, Uhrzeit optional; ohne Uhrzeit gilt 09:00), Dauer, Erinnerung, Erledigt-Haken und eigene Felder (Modell „Aktivität“ unter Einstellungen › Datenmodell; ohne Platzhalter und nicht auf Dokumenten). Sie kann mit beliebig vielen Firmen, Kontakten und Projekten verknüpft sein oder mit keinem.

- **Typen:** Vorgaben Anruf, Termin, Aufgabe, E-Mail, Frist, Notiz; eigene Typen mit Name, Symbol und Farbe. Archivierte Typen sind nicht neu wählbar, bestehende Aktivitäten behalten sie; mindestens ein Typ bleibt wählbar. Löschen nur, wenn keine Aktivität (auch keine gelöschte) den Typ nutzt.
- **Zeitfilter** (`ActivityService::list`, „jetzt“ übergibt der Aufrufer): Überfällig (offen, Fälligkeitszeitpunkt vor jetzt), Heute (offen, heute fällig), Diese Woche (offen, heute bis +6 Tage), Geplant (alle offenen), Erledigt. Dazu Typen, Verknüpfung (eine Firma umfasst ihre Kontakte) und Suche in Betreff und Beschreibung. Offene stehen aufsteigend nach Fälligkeit, erledigte absteigend nach Erledigt-Zeitpunkt.
- **Erinnerung:** keine, zur Fälligkeit oder Minuten vorher. Die App fragt jede Minute die fälligen Erinnerungen ab, zeigt je Aktivität eine Desktop-Benachrichtigung und vermerkt sie als erinnert. Angezeigt werden nur Erinnerungen, deren Zeitpunkt höchstens 24 Stunden zurückliegt; ältere (etwa nach Tagen mit geschlossener App) vermerkt der Core still als erinnert und meldet nur ihre Anzahl. Ändern sich Fälligkeit oder Vorlauf, wird erneut erinnert.
- **Fokus** einer Firma, eines Kontakts oder Projekts: die offenen Aktivitäten, überfällige zuerst.
- Löschen ist weich: Die Aktivität verschwindet aus Listen und Verlauf.

### Oberfläche

- **Liste** `#/activities` (alte Links `#/notes…` führen hierher): Zeitraum Überfällig | Heute | Diese Woche | Geplant | Erledigt. Sie öffnet mit „Heute“; ist heute nichts fällig, aber etwas überfällig, mit „Überfällig“. Dazu Typ-Filter, Suche, eigene Spalten und Filter und gespeicherte Ansichten wie bei Firmen und Kontakten. Je Zeile: Erledigt-Kästchen, Typ-Symbol, Betreff (öffnet den Dialog), Fälligkeit (überfällig rot), verknüpfte Firmen, Kontakte und Projekte. „+ Aktivität“ öffnet den Dialog.
- **Dialog:** Typ als Symbolleiste (archivierte Typen nur, wenn die Aktivität ihn schon hat), Betreff, Datum, Uhrzeit, Dauer, Erinnerung (Keine, Zur Fälligkeit, 15 Min., 1 Std., 1 Tag vorher), Beschreibung, Verknüpfungen (aus der aufrufenden Seite vorbelegt, Suche über Firmen, Kontakte und Projekte), eigene Felder, Erledigt, Löschen mit Rückfrage.
- **Folgeaktivität:** Wird eine Aktivität mit Firma oder Kontakt abgehakt (Liste, Fokus oder Dialog), fragt ein Hinweis „Folgeaktivität planen?“; der Knopf öffnet den Dialog mit denselben Verknüpfungen.
- **Zähler:** Am Menü „CRM“ und am Eintrag „Aktivitäten“ steht die Zahl der überfälligen Aktivitäten (ab 1). Er wird nach jeder Änderung und jede Minute neu gelesen.
- **Erinnerungen:** Dieselbe Minutenrunde holt die fälligen Erinnerungen (`activitiesDueReminders`), zeigt je Aktivität eine Benachrichtigung „Aktivität fällig“ mit „Typ: Betreff – Uhrzeit“ (ohne Uhrzeit das Datum) und vermerkt sie danach als erinnert. Veraltete (älter als 24 Stunden) fasst eine Benachrichtigung „N verpasste Erinnerungen“ zusammen. Jede Aktivität wird einzeln behandelt: Schlägt die Benachrichtigung fehl, wird trotzdem als erinnert vermerkt (einmal je Sitzung eine Warnung in der Konsole), damit sie nicht jede Minute wiederkommt; schlägt das Vermerken fehl, merkt sich die Sitzung die Anzeige und zeigt sie nicht erneut. Im Browser-Vorschaumodus (Testdaten) wird nichts angezeigt.
- **Aktualisierung:** Liste und Fokus laden im selben Minutentakt wie der Zähler neu; nur die jüngste Anfrage (Zeitraum, Typen, Suche) setzt die Liste.
- **Einstellungen › CRM › Aktivitätstypen:** Name, Symbol aus einer festen Auswahl (Lucide), Farbe, Reihenfolge, archivieren und wiederherstellen; eigene, unbenutzte Typen lassen sich löschen.

## Inline-Bearbeitung und Übersicht

`CustomerService::update_field(id, key, value)` ändert genau ein Feld: ein Systemfeld (`companyName`, `email`, `paymentDays`, `taxMode`, `status`, `companyId` …), die Adresse als Gruppe (`address` mit Straße, PLZ, Ort, Land) oder ein eigenes Feld (`custom.<Feld-ID>`). Geprüft wird wie beim Speichern des ganzen Datensatzes, geschrieben wird nur dieses Feld; gleichzeitige Änderungen anderer Felder bleiben erhalten. Vom Adressbuch geführte Felder lehnt der Core ab. Fehler stehen am Schlüssel des Felds.

`CustomerService::summary(id, today)` liefert die Kennzahlen der Detailseite: Umsatz (netto) im laufenden Jahr, offener Betrag, letzte Rechnung und offene Angebote. Eine Firma umfasst Dokumente, deren Empfänger Kontakte mit dieser Hauptfirma sind.

## Listen: Status, Tags und gespeicherte Ansichten

Die Listen **Firmen** und **Kontakte** zeigen die Spalten Status (farbiger Punkt und Name) und Tags (Chips). In der Filterleiste:

- **Status** und **Tags**: Mehrfachauswahl; ein Datensatz passt, wenn er einen der gewählten Status bzw. mindestens einen der gewählten Tags hat.
- **Filter**: eigene Felder wie in [custom-fields.md](custom-fields.md#listen-spalten-und-filter).
- Alle Filter gelten zusammen (UND) und stehen als Chips unter „Aktive Filter“. Gefiltert wird im Core (`customListFilter`).

**Ansichten** (Menü „Ansicht: …“):

- **Standard** ist die bisherige Listenansicht (`list_views`): Spalten und Sortierung werden gemerkt, Filter gelten nur, solange die Liste offen ist.
- **Ansicht speichern…** legt eine benannte Ansicht mit den aktuellen Spalten, der Sortierung und allen Filtern an (`saved_views`). Namen sind je Liste eindeutig.
- In einer gespeicherten Ansicht wandern Spalten- und Sortieränderungen direkt in die Ansicht. Geänderte Filter zeigt der Auslöser als „(geändert)“; **Änderungen in „X“ speichern** übernimmt sie.
- **Umbenennen…** und **Löschen…** gelten für die aktive gespeicherte Ansicht; nach dem Löschen gilt wieder „Standard“.
- Gespeicherte Ansichten zählen bei „Wo wird das Feld verwendet“ (Archivieren eines Felds) mit, wenn sie das Feld als Spalte oder Filter nutzen. Filter auf ein später archiviertes Feld lassen sich nicht mehr anwenden; Billings meldet das beim Wechsel in die Ansicht.

## Projekt-Ansprechpersonen

Auf der Projektseite steht der Abschnitt **Ansprechpersonen**:

- Hinzufügen nur aus den Kontakten der Empfänger-Firma (Suche), jede Person einmal. Je Person eine freie **Rolle** (z. B. „Technik“), Reihenfolge mit „nach oben“/„nach unten“, Entfernen.
- Die erste Person wird Ansprechpartner neuer Rechnungen aus dem Projekt (z. B. „Stunden abrechnen“ oder Rechnung einem Projekt zuordnen), solange der Entwurf noch keinen hat und sie noch zur Firma gehört.
- Ist der Empfänger ein Privatkontakt, gibt es keine Ansprechpersonen; der Abschnitt zeigt einen Hinweis.
- Wechselt das Projekt den Empfänger, wird die Liste geleert. Wechselt eine Person die Firma oder wird gelöscht, verschwindet sie aus den Projekten der alten Firma.

## Datenbank und Migrationen

### Migration 012 (`012_crm.sql` + `db/migrate_012.rs`)

- Neue Tabellen `crm_statuses`, `tags`, `customer_tags`, `customer_changes`; Spalte `customers.status_id`; Einstellungen `status_after_first_invoice` je Modell (Vorgabe „Kunde“).
- **Startstatus:** Firmen und Privatkontakte mit mindestens einer gestellten Rechnung als Empfänger bekommen „Kunde“, alle anderen „Lead“; Kontakte einer Firma immer „Lead“. Je Datensatz entsteht eine Protokollzeile mit Quelle „Migration“ (sichtbar im Verlauf).
- **Trennung der Datenmodelle:** Firma und Kontakt sind getrennte Modelle für eigene Felder. Felder, die bisher für „Firmen und Kontakte“ galten, werden Firmenfelder; für Kontakte entsteht ein neues Feld mit gleicher Beschriftung, gleichem Schlüssel, Typ, Optionen, Pflicht und Reihenfolge, aber eigener Spalte. Die Werte der Kontakte ziehen in die neue Spalte um. Details in [custom-fields.md](custom-fields.md#migration-012-getrennte-modelle).

### Migration 013 (`013_crm_notes.sql`)

Neue Tabellen `notes`, `note_links`, `notes_x` (seit Migration 014 entfernt), `project_contacts` (Projekt, Person, Rolle, Position) und `saved_views` (Liste, Name, Spalten, Sortierung, Filter als JSON, Position). Die Zeile einer Liste in `list_views` bleibt deren Standardansicht.

### Migration 014 (`014_activities.sql` + `db/migrate_014.rs`)

- Neue Tabellen `activity_types` (mit den Vorgabetypen), `activities`, `activity_links`, `activities_x`.
- Jede Notiz wird eine erledigte Aktivität vom Typ „Notiz“ mit gleicher ID: Betreff = Titel (leer: erste Textzeile, höchstens 80 Zeichen, sonst „Notiz“), Beschreibung = Text, Fälligkeit (lokal) und Erledigt-Zeitpunkt aus dem Notizdatum. Verknüpfungen und eigene Werte ziehen mit um (`notes_x` → `activities_x`, Spalte `activity_id`).
- Felddefinitionen, Verweisfelder, Revisionen, Listen- und gespeicherte Ansichten wechseln von `note`/`notes` auf `activity`/`activities`. Das Änderungsprotokoll bleibt unberührt.
- Gab es keine Notizen, ist der Typ „Notiz“ archiviert. Danach werden `notes`, `note_links` und `notes_x` gelöscht.

## Grenzen

- Keine Deals/Pipeline, Kalenderansicht oder -abgleich, wiederkehrende Aktivitäten, E-Mail-Anbindung oder Besitzer. Erinnerungen nur, solange die App läuft.
- Das Protokoll gibt es nur für Firmen und Kontakte.
- Abgelehnte Angebote haben keinen eigenen Zeitstempel; der Verlauf nimmt den Zeitpunkt der letzten Änderung des Angebots. „Bezahlt“ steht am Zahlungsdatum (Tagesbeginn).
- Die Filter des Verlaufs (Aktivitäten, Rechnungen, Angebote, Änderungen) wirken auf die bereits geladenen Einträge.
- Rechnungs- und Angebotsentwürfe erscheinen nicht auf der Detailseite (der Verlauf zeigt nur gestellte bzw. abgeschlossene Dokumente); sie stehen in den Listen Rechnungen und Angebote.
