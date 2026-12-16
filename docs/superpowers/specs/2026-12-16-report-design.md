# Auswertung: Buchungen nach Zeitraum, Filter, Export und Druck

Status: Entwurf zur Freigabe · 16.12.2026 · Issue juliankoehn/billings#26

## Absicht und Warum

Freelancer wollen eigene Fragen an ihre Zahlen stellen können, etwa: „Was habe ich im 3. Quartal mit Leistung X bei welchen Kunden umgesetzt?“ oder „Was kam im November wirklich rein?“

Billings bekommt dafür eine Seite **„Auswertung“**:
- Zeitraum und Filter wählen
- Summen und Gruppierungen sehen
- die zugrunde liegenden Buchungen als CSV oder JSON exportieren
- die Übersicht als PDF drucken

Der Export ist für **eigene Auswertungen** gedacht, z. B. in Excel oder Numbers, nicht als Buchhaltungs-Schnittstelle (Entscheidung des Nutzers).

## Ziele

1. **Zeitraum:** Monat, Quartal, Jahr oder frei (von–bis).
2. **Zählweise per Umschalter** (Entscheidung des Nutzers: beide):
   - **nach Rechnungsdatum** (Standard): was im Zeitraum berechnet wurde.
   - **nach Zahlungseingang:** was im Zeitraum bezahlt wurde, also die Sicht der Einnahmen-Überschuss-Rechnung.
3. **Filter:** Leistung (Produkt), Kunde, Projekt. Jeweils Mehrfachauswahl, leer heißt „alle“.
4. **Übersicht:**
   - Summen: Netto, USt und Brutto, Stunden, Anzahl Rechnungen.
   - Gruppierungen: nach Leistung, nach Kunde, nach Monat.
5. **Buchungsliste:** eine Zeile je Rechnungsposition, mit allen Spalten aus „Buchung“.
6. **Export** der gefilterten Buchungen als CSV oder JSON über „Speichern unter…“.
7. **Druck** als PDF über die bestehende Typst-Pipeline (Entscheidung des Nutzers: Ansatz A).

## Nicht-Ziele

- DATEV-Export, Buchungssätze mit Konten oder eine GoBD-Verfahrensdokumentation.
- Ausgaben bzw. Belege von Lieferanten (Billings kennt nur Ausgangsrechnungen) und Gutschriften (noch nicht gebaut). Kommen Gutschriften später, sind sie ein eigener Bereich.
- Diagramme. Eine reine Zahlenansicht genügt vorerst; Gruppen als Tabellen.
- Gespeicherte Auswertungen und Vorlagen. Die zuletzt gewählten Filter merkt sich die Seite nur bis zum Neustart.
- Offene Posten bzw. Mahnliste. Dafür gibt es die Rechnungsliste.

## Anti-Ziele

- Stornierte Rechnungen oder Entwürfe zählen als Umsatz.
- Abschläge und Schlussrechnung zählen doppelt.
- Summen auf der Seite, im Export und im PDF weichen voneinander ab.
- Der CSV-Export öffnet in einem deutschen Excel mit zerschossenen Umlauten oder Beträgen.

## Ansätze

1. **Der Core berechnet alles** (Buchungen, Summen, Gruppen) aus den festgeschriebenen Rechnungen; Export und PDF entstehen ebenfalls im Core, die UI zeigt nur an. Gewählt, weil AGENTS.md Fachlogik im Core verlangt und so Seite, Export und PDF dieselben Zahlen haben.
2. **Die UI rechnet aus der Rechnungsliste.** Verworfen: verstößt gegen AGENTS.md, und Storno- bzw. Schlussrechnungsregeln stünden doppelt.
- **Druck:**
  - **Typst-PDF** (gewählt): sieht überall gleich aus und lässt sich ablegen.
  - **Druckdialog der Web-Engine** (verworfen): je nach System unzuverlässig, Seitenumbrüche schwer steuerbar.

## Was zählt

Quelle sind nur festgeschriebene Rechnungen. Positionen, Beträge, Kunde und Projekt kommen aus dem **Snapshot**, also so, wie sie gestellt wurden. Entwürfe zählen nie.

**Nach Rechnungsdatum:**
- **Gestellte und bezahlte Rechnungen** zählen mit ihrem Rechnungsdatum. Das gilt für alle Arten außer Storno: Rechnung, Abschlag und Schlussrechnung.
- **Stornierte Rechnungen** zählen mit ihrem Rechnungsdatum, und ihre **Stornorechnung** zählt negativ mit deren Datum. Liegen beide im Zeitraum, heben sie sich auf. Liegen sie in verschiedenen Zeiträumen, steht der Umsatz dort, wo er buchhalterisch steht.

**Nach Zahlungseingang:**
- Es zählen Rechnungen mit Status **bezahlt** und Zahlungsdatum im Zeitraum.
- Stornierte Rechnungen zählen nicht, auch wenn sie vorher bezahlt waren. Billings kennt keine Erstattungen; ein Storno nach Zahlung gilt als erstattet. *(Meine Festlegung.)*
- Stornorechnungen zählen in dieser Sicht nie.

**Schlussrechnung:**
- Ihre Positionen zählen voll.
- Zusätzlich entsteht je Abzug eine **Abzugsbuchung** mit negativem Netto und der Leistung „Abschläge (verrechnet)“, eine Buchung je Steuersatz des Abzugs.
- Abschlagsrechnungen tragen die Leistung „Abschläge (verrechnet)“.
- Damit gilt nach der Schlussrechnung: Die Gruppe „Abschläge (verrechnet)“ geht auf 0, und die Leistungen stehen mit vollen Beträgen da. Die Gesamtsumme entspricht dem tatsächlich berechneten Volumen, ohne Doppelzählung.

## Buchung (eine Zeile je Position)

**Felder:**
- Datum (nach Zählweise: Rechnungs- bzw. Zahlungsdatum)
- Rechnungsnummer, Rechnungsart, Status
- Kunde (Name, Kundennummer), Projekt (Name, Nummer)
- Leistung: Produktname aus dem Katalog bzw. „Ohne Produkt“; dazu die Positionsbezeichnung
- Menge, Einheit, Einzelpreis
- Netto, USt-Satz, Steuerkategorie

**Regeln:**
- **Leistung:** Positionen mit `article_id` gruppieren nach Produkt, mit dem aktuellen Namen aus dem Katalog. Ist das Produkt gelöscht, gilt der Name aus der Position. Positionen ohne Produkt landen in „Ohne Produkt“.
- **Stunden** = Summe der Mengen mit Einheit `HUR`.
- **Anzahl Rechnungen** (Kachel und Spalte „Anzahl“ in den Gruppen) zählt Belege so, wie sich die Beträge aufheben. *(Meine Festlegung.)*
  - Jede Rechnung außer Storno mit mindestens einer passenden Buchung zählt +1.
  - Jede Stornorechnung mit passenden Buchungen zählt −1.
  - Storno und Original im selben Zeitraum ergeben also 0. Liegen sie in verschiedenen Zeiträumen, zählt +1 bzw. −1, genau wie beim Netto.
  - Mit Leistungsfilter zählen nur Belege, die eine passende Position haben.
  - Abzugsbuchungen erhöhen die Anzahl nicht, sie gehören zur Schlussrechnung.

**Summen:**
- **Netto** ist immer die Summe der Buchungen.
- **USt und Brutto:**
  - Ohne Leistungsfilter kommen sie aus den Rechnungssummen bzw. Steuergruppen der Snapshots, damit sie centgenau zu den Rechnungen passen. Abzüge werden mit ihren eigenen Steuerbeträgen abgezogen.
  - Mit Leistungsfilter zeigt die Seite nur Netto, denn Steuer pro Position wäre nur gerundet. Der Hinweis lautet: „USt und Brutto nur ohne Leistungsfilter“.

## Oberfläche *(Aufbau meine Festlegung)*

- **Navigation:** neuer Hauptpunkt **„Auswertung“** neben „Projekte“. Das Vorgänge-Dropdown bleibt für Belege.
- **Kopfzeile:**
  - Zeitraum: Auswahl aus Monat, Quartal, Jahr oder „Frei“, dazu Pfeile vor und zurück sowie Datumsfelder bei „Frei“. Standard ist das laufende Jahr.
  - Zählweise als Umschalter „Rechnungsdatum | Zahlungseingang“.
  - Filter: Leistung, Kunde, Projekt, jeweils mit Mehrfachauswahl.
- **Kacheln:** Netto, USt, Brutto, Stunden, Rechnungen.
- **Gruppen:** Umschalter „nach Leistung | Kunde | Monat“, Tabelle mit Netto, Stunden, Anteil in % und Anzahl.
- **Buchungen:**
  - Tabelle, sortierbar nach Datum und Netto. Die Rechnungsnummer verlinkt auf die Rechnung.
  - Bei großen Mengen bleibt alles sichtbar, ohne Seitenumbruch. Es geht um einige Tausend Zeilen, kein Paging nötig.
- **Aktionen:** „Exportieren…“ mit CSV oder JSON und „Drucken / als PDF…“.
- **Leerer Zustand:** „Keine Buchungen in diesem Zeitraum“.

## Export

- **CSV:**
  - UTF-8 mit BOM, Trennzeichen Semikolon, Dezimalkomma, Datumsformat `TT.MM.JJJJ`.
  - Kopfzeile mit deutschen Spaltennamen; eine Zeile je Buchung.
  - Keine Summenzeile, damit sich die Datei sauber weiterverarbeiten lässt.
- **JSON:**
  - Objekt mit `period` (`from`, `to`), `basis` (`invoiceDate` | `paymentDate`), `filters`, `totals`, `groups` und `bookings`.
  - Beträge als Strings mit Punkt-Dezimal, wie in der API. Datum im ISO-Format.
- **Dateiname:** `Auswertung {von}–{bis}.csv` bzw. `.json`, über „Speichern unter…“ wie bei den PDFs.

## Druck-PDF

- **Eigene kleine Typst-Vorlage** mit Schrift und Akzentfarbe aus dem Rechnungsdesign, ohne Briefpapier, Format A4 hoch.
- **Inhalt:**
  - Firmenname, Titel „Auswertung {Zeitraum}“, Zählweise, aktive Filter, Erstellungsdatum
  - Summen
  - die gerade gewählte Gruppierung
  - optional die Buchungsliste (Schalter „Buchungen mitdrucken“, Standard aus)
- **Ablauf:** Seitenzahlen; lange Tabellen brechen mit wiederholtem Tabellenkopf um. „Drucken / als PDF…“ speichert über „Speichern unter…“.
- **Rechnungs-PDFs bleiben byte-gleich:** `default_design_matches_legacy_layout_exactly` bleibt grün.

## Gleiche Zahlen überall *(meine Festlegung)*

Die Kachel „Umsatz {Jahr}“ auf der Kundenseite rechnet heute in der UI (`ui/src/lib/invoices.ts`, `billedIn`). Sie lässt stornierte Rechnungen und Stornos ganz weg, das weicht über Jahresgrenzen von der Auswertung ab.

Sie bekommt ihren Wert künftig aus dem neuen Core-Service: Zählweise nach Rechnungsdatum, Kunde als Filter, Jahr als Zeitraum, Brutto. So zeigen Kundenseite und Auswertung für denselben Kunden und dasselbe Jahr dieselbe Zahl. Nebenbei wandert die Rechenlogik aus der UI in den Core, wie AGENTS.md es verlangt.

## Offen für den Bauenden

- Namen von Service, Commands und TS-Typen nach bestehendem Muster.
- Wie die Abzugsbuchungen technisch aus `deductions` entstehen (Stufe 3 ist auf `main`).
- Ob Kunden- und Projektnamen aus dem Snapshot oder aktuell gelesen werden. Vorgabe: Snapshot für Kunde, aktuell für Projekt, wie die Projekt-Kennzahlen.
