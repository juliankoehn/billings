# Projekte: Ordner, Budget, Zeiterfassung, Dashboards

Status: Entwurf zur Freigabe · 02.12.2026

## Absicht und Warum

Feedback von Nutzern: Projekte wären „sehr geil“. Heute hängen Rechnungen direkt am Kunden; wer für einen Kunden mehrere Aufträge parallel hat, sieht nicht, was pro Auftrag schon abgerechnet ist, wie viel vom vereinbarten Budget übrig ist und wie viele Stunden noch nicht abgerechnet sind.

Ein **Projekt** ist ein Ordner für einen Auftrag eines Kunden. Es bündelt Rechnungen und erfasste Zeit, misst beides gegen ein Budget und liefert die Zahlen für übersichtliche Dashboards („alles was relevant ist“ – Inhalt der Dashboards ist meine Auswahl, s. u.).

## Ziele

1. Projekte anlegen, bearbeiten, abschließen; jedes Projekt gehört genau einem Kunden.
2. Rechnungen optional einem Projekt zuordnen, auch nachträglich; bei Zuordnung vor dem Stellen stehen Projektname und -nummer auf der Rechnung und in der E-Rechnung.
3. Budget in Euro (netto) und/oder Stunden; Fortschritt aus den gestellten Rechnungen.
4. Zeiterfassung pro Projekt (Einträge + Timer) und „Stunden abrechnen“ als Rechnungspositionen.
5. Dashboards: Projektseite, Projektliste, Projekte auf der Kundenseite.

## Nicht-Ziele

- Andere Währungen als Euro (ausdrücklich verworfen; Billings bleibt EUR-only).
- Mehrere Benutzer/Accounts. Das Datenmodell lässt es zu (Feld `user` an Zeiteinträgen), gebaut wird es nicht.
- Aufgaben/Tickets, Meilensteine, Gantt, Kosten/Ausgaben, Teilprojekte, Retainer (monatliches Budget), Tags, Kunden-Freigabelinks, Budget je Leistung.
- Projekte ohne Kunden.
- Budget-Benachrichtigungen per Popup, Mail oder System-Notification.

## Anti-Ziele (Fehlschlag, auch wenn es „funktioniert“)

- Eine gestellte Rechnung ändert sich, weil das Projekt umbenannt oder gelöscht wurde (GoBD).
- Stunden werden doppelt abgerechnet oder gehen beim Abrechnen verloren.
- Projektzahlen widersprechen den Zahlen der Rechnungsliste (z. B. Storno doppelt gezählt).
- Der Timer verliert laufende Zeit, wenn die App geschlossen oder abgestürzt ist.
- Die Rechnungsseite wird für Leute ohne Projekte komplizierter.

## Rahmen

- Fachlogik ausschließlich in `crates/billings-core`; Tauri-Commands übersetzen nur; UI nur über `ui/src/lib/api/` (AGENTS.md).
- Daten in derselben SQLite-Datei, neue Migration `004_projects.sql`; bestehende Daten bleiben unverändert gültig (alle Rechnungen ohne Projekt).
- Gestellte Rechnungen sind über `InvoiceSnapshot` eingefroren; neue Felder kommen als `Option` mit serde-Default in den Snapshot, alte Snapshots bleiben lesbar.
- Beträge mit `Decimal`, Rundung wie bisher (`calc.rs`). Stunden als `Decimal` mit zwei Nachkommastellen.
- UI mit ui-sdk-Komponenten, Stil wie bestehende Seiten (`MoneyStrip`, gelbe Akzente, `--frame`).

## Ansätze

1. **Projekt als eigene Entität** (gewählt): Tabellen `projects` und `time_entries`, `invoices.project_id` optional. Trägt Budget, Status, Zeit und Dashboards; Snapshot friert Name/Nummer ein.
2. **Projekt nur als Etikett an der Rechnung** (Freitext wie Bestellnummer): billig, aber kein Ort für Budget, Status, Zeit – Sackgasse. Verworfen.
3. **Zeiterfassung pro Kunde statt pro Projekt**: Stunden und Budget passen dann nicht zusammen. Verworfen.

Der Nutzer hat Ansatz 1 bestätigt (Projekt gehört einem Kunden, Budget + Zeit, Ordner).

## Datenmodell

`projects`
- `id`, `customer_id` (Pflicht, FK), `name` (Pflicht), `number` (optional, frei, z. B. „P-2026-07“), `status` (`active` | `closed`), `notes`.
- `budget_amount` (optional, Euro netto), `budget_hours` (optional).
- `billing_increment_minutes` (1 | 5 | 15 | 30, Standard 1).
- `billable` (Standard ja). Nein = z. B. Festpreis: erfasste Zeit ist nie abrechenbar, zählt aber als Aufwand.
- `start_date`, `end_date` (optional), `color` (Hex aus fester Palette, Standard aus Projekt-ID abgeleitet).
- `include_time_report` (Standard ja): Vorgabe, ob „Stunden abrechnen“ einen Stundennachweis an die Rechnung hängt.

`project_services` (Leistungen je Projekt, Reihenfolge = Position, erste = Standard)
- `project_id`, `article_id` (FK auf `articles` = zentraler Produktkatalog, Einheit muss `HUR` sein), `hourly_rate` (optional; überschreibt den Katalogpreis nur für dieses Projekt), `position`.
- Titel und Steuersatz kommen immer aus dem Katalog. Hat ein Projekt keine Leistungen, fragt „Stunden abrechnen“ nach Satz und Bezeichnung.
- **Katalog (Entscheidung Nutzer):** Im Projektdialog Leistungen aus dem Produktkatalog übernehmen (Auswahl der Stunden-Produkte) oder direkt eine neue Leistung anlegen (Bezeichnung, Stundensatz, Steuersatz) – die landet zugleich als Produkt mit Einheit Stunde im zentralen Katalog und ist danach überall verfügbar. Ein Produkt, das von Projekten genutzt wird, lässt sich im Katalog nicht löschen (Hinweis nennt die Projekte).
- `created_at`, `updated_at`.

`time_entries`
- `id`, `project_id` (FK), `date`, `minutes` (Ganzzahl), `note`, `user` (Text, vorerst leer – Platz für spätere Accounts).
- `running_since` (optional, Zeitstempel): gesetzt, solange der Timer läuft. Höchstens ein laufender Eintrag in der ganzen App.
- `invoice_id` (optional): gesetzt, sobald der Eintrag in einer Rechnung (Entwurf oder gestellt) steckt.
- `article_id` (optional): die Leistung des Eintrags; Pflicht, sobald das Projekt Leistungen hat, und muss eine davon sein (Standard: erste).
- `billable` (Standard ja; in nicht abrechenbaren Projekten immer nein).
- `created_at`, `updated_at`.

`invoices.project_id` (optional, FK). `invoices.time_report` (bool): Stundennachweis anhängen. Ein Kunde-Wechsel im Entwurf entfernt ein nicht passendes Projekt.

Snapshot: `InvoiceSnapshot.project: Option<SnapshotProject { name, number }>`, `InvoiceSnapshot.time_report: Option<Vec<SnapshotTimeEntry { date, service, note, minutes }>>` (beim Stellen eingefroren).

## Verhalten

### Projekte
- Anlegen aus der Projektliste oder von der Kundenseite (Kunde vorausgewählt).
- Abschließen: Projekt verschwindet aus der Projektauswahl neuer Rechnungen und aus „läuft“-Listen, bleibt aber sichtbar und wieder öffnenbar. Zeit erfassen in abgeschlossenen Projekten nicht möglich.
- Löschen nur, wenn keine Rechnung (auch kein Entwurf) und keine Zeit daran hängt; sonst nur abschließen.
- Projekt bearbeiten ändert nie gestellte Rechnungen (Snapshot).

### Rechnung ↔ Projekt
- Im Rechnungseditor neues optionales Feld „Projekt“ (Auswahl der laufenden Projekte des gewählten Kunden). Ohne Projekte beim Kunden ist das Feld unauffällig/leer – keine zusätzliche Hürde.
- „Neue Rechnung“ auf der Projektseite setzt Kunde und Projekt.
- Duplizieren übernimmt das Projekt.
- **Nachträgliche Zuordnung (Entscheidung Nutzer):** Auch gestellte Rechnungen lassen sich einem Projekt zuordnen oder davon lösen – auf der Projektseite über „Rechnungen zuordnen“ (Auswahl aus den Rechnungen des Kunden) und in der Rechnungsansicht. Das ändert nur die interne Verknüpfung `invoices.project_id`; PDF, XML und Snapshot einer gestellten Rechnung bleiben unverändert (GoBD). Bei nachträglich zugeordneten Rechnungen steht das Projekt daher nicht auf dem PDF.
- Alle Projektzahlen und Listen lesen die Zuordnung aus `invoices.project_id`, nicht aus dem Snapshot. Eine Stornorechnung übernimmt das Projekt der stornierten Rechnung; ändert man die Zuordnung einer Rechnung, wandert ihre Stornorechnung mit.
- PDF: Zeile „Projekt: <Nummer> <Name>“ im Infoblock, nur wenn gesetzt.
- E-Rechnung (CII): `ram:SpecifiedProcuringProject` mit `ram:ID` (Nummer, sonst Name) und `ram:Name` (BT-11 Projektreferenz). XRechnung entsprechend. Validierung gegen KoSIT/Mustang wie bisher in CI.

### Budget-Rechnung
- **Abgerechnet** = Summe netto aller gestellten Rechnungen des Projekts, inkl. Stornorechnungen (die negativ zählen) – eine stornierte Rechnung zählt damit effektiv nicht. Gleiche Regel wie in der Rechnungsliste.
- **Geplant** = Summe netto der Entwürfe des Projekts, separat und heller dargestellt.
- **Stunden abgerechnet** = Summe der Menge aller Positionen mit Einheit `HUR` (Stunde) auf gestellten Rechnungen des Projekts (Storno negativ). Andere Einheiten zählen nicht zu Stunden. *(Meine Festlegung; Tage o. ä. umzurechnen ist offen.)*
- **Stunden erfasst, offen** = Summe der abrechenbaren Zeiteinträge ohne `invoice_id`.
- **Nicht abrechenbar** = Summe der nicht abrechenbaren Einträge; zählt als Aufwand im Stundenbalken (dritter, gestreifter Ton), nie als „offen“.
- **Stundenbudget-Balken** = abgerechnete Stunden + erfasste offene Stunden, in zwei Tönen (abgerechnet kräftig, offen heller); Auslastung und Sortierung nach dieser Summe. *(Meine Festlegung.)*
- Projekt-Leistungen müssen die Einheit `HUR` haben; die Auswahl bietet nur solche an. Ohne Leistungen fragt „Stunden abrechnen“ nach Satz/Bezeichnung und erzeugt ebenfalls `HUR`-Positionen. *(Meine Festlegung.)*
- Wert offener Stunden = je Eintrag Stunden × Satz seiner Leistung (Projekt-Satz, sonst Katalogpreis).
- **Offen** = Bruttobetrag offener/überfälliger Rechnungen des Projekts.
- Fortschritt je Budget: unter 80 % neutral, ab 80 % Warnfarbe, ab 100 % Alarmfarbe (rot wie überfällig). Keine Popups. *(Meine Festlegung.)*

### Ideen aus MOCO (Entscheidung Nutzer: alle vier übernehmen)
- **Leistungen je Projekt** mit eigenem Stundensatz aus dem zentralen Katalog (s. `project_services`); jeder Zeiteintrag wählt eine Leistung; beim Abrechnen wird zuerst nach Leistung gruppiert, darin nach gewählter Gruppierung.
- **Nicht abrechenbar** auf Projekt- und Eintragsebene (s. Datenmodell). Nicht abrechenbare Einträge sind in „Stunden abrechnen“ nicht auswählbar.
- **Laufzeit und Farbe**: Start/Ende am Projekt; in der Projektliste Spalte „Ende“, überschritten (Ende < heute, Projekt aktiv) in Alarmfarbe; Farbe als Punkt in Liste, Karten, Timer-Anzeige und Wochen-Diagramm.
- **Stundennachweis**: optional (Vorgabe aus Projekt, umschaltbar im Abrechnen-Dialog und im Editor) wird an die Rechnung eine Seite „Stundennachweis“ angehängt: Tabelle Datum · Leistung · Notiz · Dauer (erfasste Minuten als h:mm), Summe je Leistung und gesamt, Hinweis „abgerechnet im Takt von N Minuten“ wenn Takt > 1. Inhalt beim Stellen im Snapshot eingefroren; die E-Rechnung bleibt unverändert.

### Zeiterfassung
- Projektseite: Liste der Einträge (Datum, Dauer, Notiz, Status offen/abgerechnet), Eintrag hinzufügen/bearbeiten/löschen. Abgerechnete Einträge sind gesperrt (Ansicht verlinkt auf die Rechnung).
- Dauer-Eingabe akzeptiert `1:30`, `1,5`, `90m`.
- **Abrechnungstakt (Entscheidung Nutzer: konfigurierbar):** je Projekt einstellbar 1, 5, 15 oder 30 Minuten, Standard 1 Minute (minutengenau). Beim Abrechnen wird jeder Eintrag einzeln auf den Takt **aufgerundet**, dann summiert (je Eintrag, Tag oder Sammelposition) und erst die Summe in Stunden mit zwei Nachkommastellen umgerechnet. Erfasste Minuten bleiben unverändert gespeichert; die Projektseite zeigt erfasste und abgerechnete Zeit getrennt.
- Timer: Start/Stopp auf der Projektseite und als kleine Anzeige in der Kopfzeile, solange er läuft (Projektname + laufende Zeit, Klick führt zum Projekt). Start eines zweiten Timers stoppt den ersten. Der Startzeitpunkt liegt in der DB, daher überlebt der Timer Neustarts und Abstürze; beim Stopp wird auf volle Minuten gerundet.
- **Stunden abrechnen**: Auswahl offener Einträge (Standard: alle) → neuer Entwurf für den Kunden mit Projekt, oder Hinzufügen zu einem bestehenden Entwurf des Projekts. Gruppierung wählbar: eine Position je Eintrag, je Tag, oder eine Sammelposition; Positionsbeschreibung aus Datum und Notizen. Die Einträge werden mit der Position verknüpft und gelten als abgerechnet.
- **Verknüpfung Position ↔ Einträge** *(meine Festlegung)*: Heute erzeugt jedes Speichern eines Entwurfs alle Positionen neu (neue IDs). Deshalb hängt die Verknüpfung nicht an der Positions-ID, sondern die Position trägt die IDs ihrer Zeiteinträge (`LineInput.time_entry_ids`, im Editor unsichtbar mitgeschickt und beim Speichern erhalten). Der Zeiteintrag speichert nur `invoice_id`; welche Einträge abgerechnet sind, ergibt sich beim Speichern des Entwurfs aus den Positionen.
- Solche Stunden-Positionen sind in der **Menge gesperrt** (sie folgt den Einträgen); Titel, Beschreibung und Preis bleiben änderbar. Andere Positionen sind wie bisher frei.
- Wird die Position aus dem Entwurf entfernt oder der Entwurf gelöscht, werden die Einträge wieder offen.
- Kundenwechsel eines Entwurfs mit Stunden-Positionen ist gesperrt (Hinweis: erst Stunden-Positionen entfernen). Projektwechsel ebenso. Wird die Rechnung gestellt, bleiben sie dauerhaft abgerechnet; ein Storno macht sie **nicht** automatisch wieder offen (bewusst: Storno heißt meist Neuabrechnung per Duplikat). *(Meine Festlegung.)*

### Dashboards *(Inhalt meine Auswahl nach „alles was relevant ist“)*
- **Projektseite**: Kopf mit Name, Kunde, Nummer, Status; Kennzahlen-Leiste (MoneyStrip-Stil): Abgerechnet / Budget mit Balken, Stunden mit Balken, Offen, Stunden nicht abgerechnet; darunter Tabs oder Abschnitte „Rechnungen“ und „Zeit“. Zusätzlich Stunden je Woche der letzten 12 Wochen als kleines Balkendiagramm.
- **Projektliste** (neuer Punkt „Projekte“ in der Hauptnavigation zwischen „Vorgänge“ und „Kunden“): laufende Projekte, sortiert nach Budgetauslastung absteigend; je Zeile Kunde, Budgetbalken, Stundenbalken, offene Stunden, offener Betrag. Filter „abgeschlossene zeigen“. Kopf mit Kennzahlen: Projekte aktiv, Stunden nicht abgerechnet (Summe + Wert zum jeweiligen Stundensatz), Projekte über 80 %.
- **Kundenseite**: Abschnitt „Projekte“ mit Karten (Name, Budgetbalken, offen) und Button „Neues Projekt“.

## Offen für den Bauenden

- Exakte Komponentenwahl (Tabs vs. Abschnitte), Diagramm-Bibliothek oder eigenes SVG (bevorzugt eigenes SVG, keine neue Abhängigkeit).
- Indizes, Command-Namen, TS-Typgenerierung nach bestehendem Muster.
- Fake-API (`fake.ts`) für UI-Tests um Projekte/Zeit erweitern.
- Reihenfolge: erst Projekte + Zuordnung + Budget + Dashboards (für sich nutzbar), dann Zeiterfassung + Timer + Abrechnen.
