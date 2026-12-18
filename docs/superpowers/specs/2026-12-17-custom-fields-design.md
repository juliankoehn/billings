# Eigene Felder (erweiterbares Datenmodell) – Design

## Absicht

Jeder Nutzer pflegt andere Angaben: Der eine braucht am Kontakt „Branche“ und „Geburtstag“, der andere an der Rechnung „Kostenstelle“. Billings soll das nicht über immer neue feste Felder lösen, sondern Nutzer ihr Datenmodell selbst erweitern lassen – nach dem Vorbild von Salesforce, HubSpot und Twenty.

- Die **mitgelieferten Modelle** (Kontakt, Artikel, Projekt, Angebot, Rechnung) bleiben in ihrem Kern fest: Ihre Systemfelder tragen Rechnung, PDF und E-Rechnung und lassen sich nicht löschen oder umdeuten. Sie können aber um **eigene Felder** erweitert werden.
- **Langfristig** sollen Nutzer auch **eigene Modelle** anlegen (z. B. Fahrzeuge, Verträge). Dieses Design baut Stufe 1 (eigene Felder) so, dass Stufe 2 ohne Umbau darauf aufsetzt; Stufe 2 bekommt ein eigenes Design.
- Eigene Felder sollen auch **auf Dokumente** kommen können (Platzhalter in Texten, Kopfblock) – mit dem Grundsatz der GoBD: Eine gestellte Rechnung ändert sich nie.

## Ziele (Stufe 1)

1. Eigene Felder an Kontakt, Artikel, Projekt, Angebot und Rechnung anlegen, umbenennen, sortieren, ausblenden, löschen – unter **Einstellungen › Datenmodell**.
2. Feldtypen: Text, langer Text, Zahl, Betrag, Datum, Ja/Nein, Auswahl, Mehrfachauswahl, E-Mail, Telefon, Link (URL), Verknüpfung (auf einen Datensatz eines mitgelieferten Modells).
3. Eigene Felder erscheinen im Formular des Datensatzes, als wählbare Spalte in der Liste und als Filter.
4. Eigene Felder auf Dokumenten: Platzhalter in Einleitungs-/Schlusstexten und ein Schalter „Auf Dokumenten zeigen“ für den Kopfblock. Leere Werte erscheinen nicht.
5. Beim Stellen einer Rechnung (und beim Annehmen eines Angebots, bei der Auftragsbestätigung) werden Werte und Beschriftungen eingefroren.
6. Jede Änderung am Datenmodell ist eine **versionierte Revision**; einfache Änderungen lassen sich zurücknehmen, riskante laufen nur nach automatischer Sicherung.
7. Bestehende Daten („Altbestände“) bleiben gültig und unverändert, wenn das Modell wächst.

## Nicht-Ziele

- Eigene Modelle (Stufe 2, eigenes Design).
- Verlauf je Datensatz („Branche am 12.3. von Handel auf IT“). Versioniert wird nur das Modell.
- Berechnete Felder, Formeln, Validierungsregeln über ein Feld hinaus, Rechte/Rollen.
- Systemfelder ändern, umbenennen oder ausblenden.
- Eigene Felder in der E-Rechnung (XRechnung/ZUGFeRD-XML). Sie erscheinen nur im PDF. Was die E-Rechnung braucht (z. B. Bestellnummer, Leitweg-ID), ist und bleibt Systemfeld.
- Eigene Felder mit dem Adressbuch (CardDAV/Kontakte-App) abgleichen.
- Eigene Felder in Positionen/am Artikel auf Dokumenten (Artikel-Felder sind in Stufe 1 nur intern). *(Meine Festlegung.)*

## Anti-Ziele (Fehlschlag, auch wenn es „funktioniert“)

- Eine gestellte Rechnung, eine angenommene Angebotsfassung oder eine Auftragsbestätigung sieht nach einer Modelländerung anders aus.
- Ein App-Update kollidiert mit Feldern des Nutzers oder eine Feldänderung macht die Datenbank unbrauchbar.
- Daten gehen durch Löschen oder Typänderung verloren, ohne dass der Nutzer es ausdrücklich bestätigt hat und eine Sicherung existiert.
- Ein neues Pflichtfeld macht alte Datensätze unbearbeitbar oder blockiert Listen.

## Rahmenbedingungen

- SQLite (rusqlite 0.43, `bundled` → SQLite ≥ 3.45: `ALTER TABLE … ADD/RENAME/DROP COLUMN` verfügbar). App-Migrationen laufen über `user_version` (`db/mod.rs`).
- Fachlogik nur in `crates/billings-core`; Tauri-Commands übersetzen nur; die UI ruft nur `ui/src/lib/api/`.
- Gestellte Rechnungen tragen alles in ihrem Snapshot (`InvoiceSnapshot`); Angebote und Auftragsbestätigungen ebenso.
- Der Datenordner-Sync (eigenes Design, `2026-12-02-data-folder-sync-design.md`) veröffentlicht immer die **ganze Datenbankdatei**, mit genau einem schreibenden Rechner. Schemaänderungen reisen damit in der Datei mit; es gibt keinen zeilenweisen Abgleich.
- Es gibt bereits eine Sicherung per `VACUUM INTO` (`apps/desktop/src-tauri/src/backup.rs`).

## Ansätze

| | Ansatz | Abwägung |
|---|---|---|
| A | JSON-Spalte je Datensatz + Felddefinitionen | Am einfachsten, kein Laufzeit-Schema. Filtern/Sortieren über `json_extract`, schwächere Typen. |
| B | Werte-Tabelle (Datensatz, Feld, Wert) | Sehr flexibel; Listen mit Filtern werden aufwendig, viele Joins. |
| **C** | **Echte Spalten und Tabellen zur Laufzeit** (wie Directus, Twenty) | Echte Typen, schnelles Filtern/Sortieren, saubere Verknüpfungen, für Export und späteres MCP direkt lesbar. Billings ändert zur Laufzeit sein Schema → muss gegen App-Updates und Datenverlust abgesichert werden. |

**Gewählt: C** (Entscheidung des Nutzers). Das größte Risiko von C – zwei Rechner müssten Schemaänderungen abstimmen – entfällt durch das Sync-Design (ganze Datei, ein Schreiber). Die übrigen Risiken fängt der Aufbau unten ab.

## Design

### Begriffe

- **Modell:** Kontakt (`customers`), Artikel (`articles`), Projekt (`projects`), Angebot (`offers`), Rechnung (`invoices`).
- **Systemfeld:** Spalte der Haupttabelle, von der App definiert.
- **Eigenes Feld:** vom Nutzer angelegt, liegt in der Begleittabelle.
- **Schlüssel:** stabiler, lesbarer Name eines eigenen Felds für Platzhalter (z. B. `branche`).
- **Revision:** eine nummerierte Änderung am Datenmodell.

### Speicherung

- **Begleittabelle je Modell:** `customers_x`, `articles_x`, `projects_x`, `offers_x`, `invoices_x`. Primärschlüssel = Fremdschlüssel auf die Haupttabelle (`customer_id` usw.), eine Zeile je Datensatz, angelegt beim ersten Schreiben eines eigenen Werts. Die Haupttabellen fasst die Laufzeit-Schemaänderung **nie** an; App-Migrationen fassen die Spalten der Begleittabellen **nie** an.
- **Spaltenname = feste Kennung**, nie die Beschriftung: `f_` + Kurzform der Feld-UUID (z. B. `f_01jf7k2q`). Umbenennen ändert nur Metadaten.
- **Felddefinitionen** in `custom_fields`: `id`, `model`, `column`, `key`, `label`, `type`, `required`, `options` (JSON), `link_model` (bei Verknüpfung), `show_on_documents`, `position`, `archived_at`, `created_at`, `updated_at`.
- **Typen → Spalte:**

  | Typ | Spalte | Bemerkung |
  |---|---|---|
  | Text, E-Mail, Telefon, Link | `TEXT` | Format geprüft (E-Mail, URL) |
  | Langer Text | `TEXT` | mehrzeilig |
  | Zahl | exakte Dezimalzahl, sortierbar | Speicherform dem Builder überlassen, muss exakt und numerisch sortier-/filterbar sein |
  | Betrag | wie Zahl, 2 Nachkommastellen, Währung des Mandanten | |
  | Datum | `TEXT` ISO-8601 (`YYYY-MM-DD`) | |
  | Ja/Nein | `INTEGER` 0/1 | leer = nicht gesetzt |
  | Auswahl | `TEXT` = Options-ID | Optionen in `options` mit stabiler ID und Beschriftung; Umbenennen einer Option ändert keine Daten |
  | Mehrfachauswahl | `TEXT` = JSON-Array von Options-IDs | Filter über `json_each` |
  | Verknüpfung | `TEXT` = UUID des Zieldatensatzes | Ziel: ein mitgelieferter Modelltyp; kein harter Fremdschlüssel (Soft-Delete); gelöschte Ziele werden als „(gelöscht)“ angezeigt |

- Höchstens **100 eigene Felder je Modell** *(meine Festlegung; SQLite erlaubt deutlich mehr, aber Formulare und Listen werden sonst unbrauchbar)*.
- Eine eigene Zählung `custom_schema_version` (Tabelle `custom_schema`) neben `user_version`. App-Version und Modellstand sind damit unabhängig; eine ältere App-Version ohne dieses Feature ignoriert Begleittabellen.

### Revisionen (Versionierung des Modells)

- Tabelle `custom_schema_revisions`: `nr` (fortlaufend), `at`, `kind` (`field_created`, `field_renamed`, `field_changed`, `field_reordered`, `field_archived`, `field_restored`, `field_deleted`, `field_type_changed`, `options_changed`), `model`, `field_id`, `before` (JSON), `after` (JSON), `backup` (Dateiname der Sicherung, falls angelegt).
- Jede Modelländerung läuft in **einer Transaktion**: DDL + Metadaten + Revision. Scheitert ein Schritt, bleibt nichts zurück.
- **Zurücknehmen** (Einstellungen › Datenmodell › Verlauf) für: Anlegen (→ Feld wird archiviert, nicht gelöscht), Umbenennen, Beschriftung/Schlüssel, Pflicht, Optionen, Reihenfolge, „Auf Dokumenten zeigen“, Archivieren (→ wiederherstellen). Zurücknehmen erzeugt selbst eine neue Revision.
- **Nicht zurücknehmbar** in der App: endgültiges Löschen und Typänderung. Vor beiden legt Billings automatisch eine Sicherung an (bestehende `VACUUM INTO`-Sicherung) und vermerkt sie in der Revision; der Dialog sagt das ausdrücklich.

### Felder ändern

- **Anlegen:** `ALTER TABLE <model>_x ADD COLUMN`. Bestehende Datensätze haben den Wert „leer“.
- **Umbenennen, Schlüssel ändern, Pflicht, Optionen, Reihenfolge:** nur Metadaten.
- **Schlüssel ändern:** Billings ersetzt den Platzhalter in den gespeicherten Vorgabetexten (Einstellungen) und in Entwürfen; gestellte Dokumente bleiben unberührt. *(Meine Festlegung.)*
- **Option entfernen:** nur möglich, wenn kein Datensatz sie nutzt, sonst Hinweis „wird von 12 Kontakten verwendet“ mit Angebot, sie stattdessen auszublenden.
- **Löschen in zwei Stufen:** „Löschen“ archiviert (ausgeblendet aus Formular, Liste, Filter und Platzhalterauswahl; Daten bleiben). „Endgültig löschen“ (nur bei archivierten Feldern) → Sicherung, dann `DROP COLUMN`.
- **Typ ändern:** nur zwischen verträglichen Typen (z. B. Text → Zahl, Auswahl → Text, Zahl → Betrag). Vorher zeigt Billings, wie viele Werte sich nicht umwandeln lassen und welche („3 Werte sind keine Zahl: …“); diese werden leer, wenn der Nutzer bestätigt. Umsetzung: Sicherung, neue Spalte, umwandeln, alte Spalte entfernen, Spaltenname in `custom_fields` umhängen.

### Altbestände

- Ein **neues Feld** ist bei allen bestehenden Datensätzen leer. Ein Vorgabewert gilt nur für neue Datensätze. *(Meine Festlegung: kein rückwirkendes Befüllen in Stufe 1.)*
- **Pflicht** wird nur beim Anlegen und Speichern eines Datensatzes geprüft. Alte Datensätze ohne Wert bleiben lesbar und erscheinen in Listen; im Formular ist das Feld als „fehlt“ markiert, Speichern verlangt dann einen Wert.
- **Rechnungsentwürfe** bekommen neue Rechnungsfelder; ein Pflichtfeld der Rechnung blockiert das **Stellen** mit klarer Meldung, nicht das Speichern des Entwurfs.
- **Gestellte Rechnungen, angenommene Angebote, Auftragsbestätigungen:** ändern sich nie. Neue, umbenannte, archivierte oder gelöschte Felder wirken nicht auf sie (siehe Snapshot). Alte Snapshots ohne eigene Felder lesen sich mit leerer Liste (`#[serde(default)]`).
- Die Werte eigener Rechnungsfelder werden beim Stellen eingefroren und sind danach nicht mehr bearbeitbar. *(Meine Festlegung. Kosten: interne Nachverfolgungsfelder an gestellten Rechnungen sind in Stufe 1 nicht möglich.)*

### Oberfläche

- **Einstellungen › Datenmodell** (neuer Reiter): links die Modelle, rechts die Felder des Modells. Systemfelder stehen grau mit Schloss oben, eigene Felder darunter, per Ziehen sortierbar. „Feld hinzufügen“ öffnet einen Dialog: Beschriftung, Schlüssel (aus der Beschriftung vorgeschlagen, änderbar), Typ, Pflicht, Optionen bzw. Zielmodell, „Auf Dokumenten zeigen“. Darunter „Archivierte Felder“ und der Verlauf mit „Zurücknehmen“.
- **Formulare** (Kontakt-Dialog, Artikel, Projekt, Angebots- und Rechnungseditor): Abschnitt „Weitere Angaben“ unter den Systemfeldern, in der eingestellten Reihenfolge. Bei gestellten Rechnungen nur lesend.
- **Listen** (Kontakte, Artikel, Projekte, Angebote, Rechnungen): eigene Felder als ein- und ausblendbare Spalten (Auswahl je Liste gespeichert), sortierbar; Filter je Typ (Text enthält, Zahl/Betrag/Datum von–bis, Ja/Nein, Auswahl ist eine von).
- Mit dem Adressbuch verknüpfte Kontakte: eigene Felder sind **nicht** gesperrt (sie gehören nur zu Billings).

### Auf Dokumenten

- **Platzhalter** in Einleitungs- und Schlusstexten von Rechnung, Angebot und Auftragsbestätigung sowie in deren Vorgaben in den Einstellungen: `{kunde.<schlüssel>}`, `{projekt.<schlüssel>}`, `{rechnung.<schlüssel>}` (nur in Rechnungstexten), `{angebot.<schlüssel>}` (in Angebots- und AB-Texten). Bestehende Platzhalter (`{Nummer}`, `{Datum}`) bleiben.
- **Leerer Wert:** Die ganze Zeile (bis zum Zeilenumbruch), in der der Platzhalter steht, entfällt. So wird aus „Ihre Kostenstelle: {rechnung.kostenstelle}“ nichts, wenn sie leer ist.
- **Unbekannter Schlüssel** (Tippfehler, archiviertes Feld): Der Editor zeigt einen Hinweis am Text; Stellen ist blockiert, bis er behoben ist. *(Meine Festlegung.)*
- Ein Texteditor-Hilfsmenü „Feld einfügen“ listet die verfügbaren Platzhalter.
- **Kopfblock:** Felder mit „Auf Dokumenten zeigen“ erscheinen im Infoblock neben Nummer und Datum als „Beschriftung: Wert“, in der Reihenfolge des Modells: erst Kontakt-, dann Projekt-, dann Rechnungs- bzw. Angebotsfelder. Leere Felder erscheinen nicht. Gilt für alle Layouts des Rechnungsdesigns.
- Formatierung: Datum `TT.MM.JJJJ`, Betrag mit Währung, Ja/Nein als „Ja“/„Nein“, Auswahl als Beschriftung, Mehrfachauswahl durch Komma getrennt, Verknüpfung als Anzeigename des Ziels.

### Snapshot

- `InvoiceSnapshot` (und die Snapshots von Angebot/AB) bekommen `custom_fields: Vec<SnapshotField>` mit `model`, `key`, `label`, `type`, `value` (formatiert, wie gedruckt) und `show_on_documents`, sowie die **aufgelösten** Einleitungs-/Schlusstexte.
- Vorschau und PDF gestellter Dokumente lesen nur aus dem Snapshot. Entwürfe lesen die aktuellen Definitionen und Werte.

### Abgeleitete Dokumente *(meine Festlegungen)*

- **Storno** übernimmt die eingefrorenen Werte und Beschriftungen der Ursprungsrechnung unverändert in seinen Snapshot.
- **Duplizieren** einer Rechnung oder eines Angebots kopiert die aktuellen Werte der eigenen Felder in den neuen Entwurf (wie heute die Kundendaten: aktueller Stand, nicht der Snapshot).
- Rechnungsentwürfe, die aus einem Angebot, einem Zahlungsplan (Abschlag, Schluss) oder der Zeiterfassung entstehen, starten mit **leeren** Rechnungsfeldern. Angebotsfelder werden nicht auf Rechnungen übertragen; `{angebot.…}` gibt es nur in Angebots- und AB-Texten. *(Kosten: wer einen Angebotswert auf der Rechnung braucht, trägt ihn erneut ein; ein „Felder übernehmen“ ist eine spätere Erweiterung.)*
- Eingefroren wird der Stand **beim Stellen** (bzw. Annehmen, AB erstellen): aktuelle Kontakt-, Projekt- und Dokumentwerte zu diesem Zeitpunkt. Ohne Projekt entfallen Projektfelder und `{projekt.…}`-Zeilen still.
- **E-Rechnung:** Die Notizen der XML bekommen dieselben **aufgelösten** Einleitungs-/Schlusstexte wie das PDF. Das Nicht-Ziel meint nur: keine strukturierte Abbildung eigener Felder auf XRechnung-Elemente.

### Weitere Regeln *(meine Festlegungen)*

- **Zurücknehmen** geht nur für die **jüngste Revision eines Felds** und nur, wenn das Feld noch genau im Zustand nach dieser Revision ist. „Anlegen zurücknehmen“ archiviert das Feld, auch wenn schon Werte erfasst wurden (Hinweis mit Anzahl).
- **Archivieren** zeigt vorher, wo das Feld noch verwendet wird (Vorgabetexte, Entwürfe als Platzhalter, Listen-Spaltenauswahl). Danach gilt ein Platzhalter darauf als unbekannt: Hinweis im Editor, Stellen blockiert.
- **Konsistenzprüfung beim Öffnen der Datenbank:** `custom_fields` wird mit den tatsächlichen Spalten der Begleittabellen verglichen (`PRAGMA table_info`). Fehlt eine Spalte, wird das Feld als „beschädigt“ ausgeblendet und in Einstellungen › Datenmodell gemeldet; unbekannte Spalten werden ignoriert. Nichts wird automatisch gelöscht. (Eine wiederhergestellte Sicherung ist die ganze Datei und damit in sich stimmig; die Prüfung fängt Abstürze und Fremdänderungen ab.)
- **Ältere App-Version:** Ein Feldtyp, den sie nicht kennt, wird nur lesend als Text angezeigt mit Hinweis „Mit neuerer Billings-Version angelegt“. Sie darf das Modell dieses Felds nicht ändern. `custom_schema_version` zählt nur Revisionen und führt allein nicht zum Abbruch.
- **Verknüpfung:** Ziel kann jedes der fünf Modelle sein, auch das eigene (Kontakt → Kontakt, z. B. „Mutterfirma“); es ist ein einzelner Verweis, Zyklen sind daher unproblematisch. Filter: „ist <Datensatz>“ und „leer/nicht leer“.
- **Spalten- und Filterauswahl der Listen** wird in der Datenbank gespeichert (Tabelle `list_views`: Liste, sichtbare Spalten, Reihenfolge, Sortierung). Sie wandert damit per Sync mit; Billings hat einen Nutzer.

### Grenzen zu Stufe 2 (eigene Modelle)

Stufe 1 legt fest, worauf Stufe 2 aufsetzt: Eigene Modelle werden Tabellen `obj_<kennung>` mit derselben Feld-Mechanik (`custom_fields.model` = Modellkennung), denselben Revisionen und dem Typ Verknüpfung in beide Richtungen. Navigation, Listen und Formulare eigener Modelle sind Stufe 2.

## Dem Builder überlassen

- Speicherform von Zahl/Betrag unter den genannten Bedingungen.
- Kurzform der Spaltenkennung, solange sie stabil, eindeutig und ein gültiger SQL-Bezeichner ist.
- Aufbau der Core-API (Feldverwaltung, Werte lesen/schreiben mit Validierung, Listenabfrage mit Filtern) und der Tauri-Commands.
- Wie die Begleittabellen bei Abfragen eingebunden werden (Join oder getrennte Abfrage), solange Listen mit 5.000 Datensätzen flüssig filtern und sortieren.
- Darstellung der Spalten-/Filterauswahl im Rahmen von ui-sdk.
