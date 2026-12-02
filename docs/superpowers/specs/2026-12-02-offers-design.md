# Angebote, Auftragsbestätigungen, Teil- und Abschlagsrechnungen

Status: Entwurf zur Freigabe · 02.12.2026

## Absicht und Warum

Billings soll den Weg vom Angebot bis zur Rechnung abdecken: ein Angebot schreiben, nach Zusage eine Auftragsbestätigung schicken und dann abrechnen – auf einmal, in Teilen nach Positionen oder in Abschlägen mit Schlussrechnung. Vorbild ist das alte „Billings“ des Nutzers; als Ideenquelle dienten die MOCO-Angebote. Eine Online-Zusage durch den Kunden ist ausdrücklich **später** dran.

## Ziele

1. Angebote mit eigenem Nummernkreis, Gültigkeitsdatum, Status und PDF im Rechnungsdesign.
2. Auftragsbestätigung (AB) aus einem angenommenen Angebot, eigener Nummernkreis, eingefroren mit PDF.
3. Aus einem Angebot abrechnen:
   - **ganz** (eine Rechnung),
   - **A: nach Positionen/Mengen** (mehrere normale Rechnungen, Rest sichtbar),
   - **B: Abschläge mit Schlussrechnung** (Abschlagsrechnungen mit Steuer, Schlussrechnung zieht sie ab).
4. Angebote auf Kunden- und Projektseite sichtbar; Projekt-Kennzahlen zählen nichts doppelt.

## Nicht-Ziele (vorerst)

- Online-Zusage/Signatur durch den Kunden, Kundenportal, E-Mail-Versand.
- Gutschriften, Mahnwesen.
- Mischen von A und B im selben Angebot.
- Versionen/Revisionen eines Angebots (neue Fassung = Angebot duplizieren).
- Mehrwährung, Bilder in Positionen.

## Anti-Ziele

- Ein Angebot oder eine AB taucht in Umsatz, offenen Beträgen, Umsatzsteuer oder in der lückenlosen Rechnungsnummer auf.
- Projektbudget oder Umsatz zählen Abschlag und Schlussrechnung doppelt.
- Die Schlussrechnung weist falsche Umsatzsteuer aus oder vergisst einen Abschlag; die E-Rechnung ist ungültig.
- Eine gestellte Rechnung ändert sich, weil das Angebot später bearbeitet wird (GoBD).
- Mehr abgerechnet als angeboten, ohne dass Billings es zeigt.

## Rahmen

- Fachlogik in `crates/billings-core`; Tauri-Commands übersetzen nur; UI nur über `ui/src/lib/api/` (AGENTS.md).
- Angebote und ABs sind **keine** Rechnungen: eigene Tabellen, eigener Service. Abschlags- und Schlussrechnungen **sind** Rechnungen und liegen in `invoices` (Steuerbelege, GoBD, Nummernkreis der Rechnungen).
- Positionen, Summenberechnung (`calc.rs`), Design/Briefpapier, Typst-Vorlage und Nummernformat-Logik werden wiederverwendet, nicht kopiert.
- E-Rechnung (ZUGFeRD/XRechnung) muss für alle neuen Rechnungsarten gegen KoSIT/Mustang gültig bleiben.

## Ansätze

1. Angebote als weitere Art in der Rechnungstabelle – verworfen: jede Rechnungsauswertung müsste Angebote ausfiltern, Fehlerrisiko bei Umsatz/Steuer.
2. **Eigene Tabellen für Angebote und ABs, gemeinsame Bausteine** – gewählt (Entscheidung Nutzer).
3. Allgemeines „Dokument“-Modell für alle Arten – verworfen: großer Umbau der heute GoBD-sicheren Rechnungslogik.

## Angebot

- **Felder:** Kunde (Pflicht), Projekt (optional, gleicher Kunde), Angebotsdatum, gültig bis (Standard: Datum + Einstellung „Angebote gültig (Tage)“, Vorgabe 30), Titel/Betreff (optional), Einleitungs- und Schlusstext (Vorgaben in den Einstellungen, getrennt von Rechnungstexten), Positionen, Zahlungsplan (nur B, s. u.).
- **Positionen:** wie Rechnungspositionen (Leistung aus Katalog, Menge, Einheit, Preis, Steuersatz), zusätzlich:
  - Art `item` | `heading` (Zwischenüberschrift, ohne Beträge) | `text` (freier Textblock, ohne Beträge). *(Meine Festlegung, MOCO-Idee.)*
  - `optional`: optionale Position, im PDF als „optional“ gekennzeichnet, zählt nicht in die Summe. Bei „Angenommen“ wählt man, welche optionalen Positionen beauftragt sind; diese zählen ab dann mit. *(Meine Festlegung.)*
- **Nummer:** beim „Angebot abschließen“ aus dem Nummernkreis Angebote (Standard `AN-{YYYY}-{NNNN}`). Entwürfe haben keine Nummer. Nicht lückenlos gefordert; verworfene Nummern sind unkritisch.
- **Status:** `draft` → (abschließen) `open` → `accepted` | `rejected`; `expired` wird angezeigt, wenn `open` und gültig-bis überschritten (abgeleitet, kein gespeicherter Status); nach Abrechnung `partially_billed` / `billed` (abgeleitet aus den Rechnungen). Zurück von `rejected` auf `open` möglich; `accepted` zurücknehmen nur, solange keine AB und keine Rechnung existiert.
- **Maßgeblicher Stand** *(meine Festlegung)*: Ab „angenommen“ ist der Angebots-Snapshot die Grundlage für AB und Abrechnung. Eine weitere AB („Korrektur“) ändert nur Datum und Texte. Nachträge sind ein neues Angebot zum selben Kunden/Projekt. Aus dem Angebot erzeugte Rechnungsentwürfe bleiben frei bearbeitbar (z. B. Aufmaß); Positionen behalten ihre `offer_line_id`. Weicht eine Schluss- oder Gesamtrechnung in Menge/Betrag vom Angebot ab, zeigt der Editor das als Hinweis „weicht vom Angebot ab: +/− …“.
- **Bearbeiten:** Entwurf und `open` sind bearbeitbar (das PDF zeigt immer den aktuellen Stand, die Nummer bleibt). Mit `accepted` wird der Inhalt eingefroren (Snapshot wie bei Rechnungen), weil AB und Abrechnung sich darauf beziehen. *(Meine Festlegung.)*
- **PDF:** gleiche Vorlage/Design wie Rechnung, Titel „Angebot AN-…“, Infoblock mit Angebotsnummer, Datum, „Gültig bis“, Kundennr., Projekt; keine Zahlungswege/QR, keine E-Rechnung, kein PDF/A-Archivzwang (PDF/A trotzdem, weil dieselbe Pipeline). Entwurf mit Wasserzeichen wie bei Rechnungen.
- **Duplizieren** (neue Fassung oder ähnliches Angebot): Entwurf mit gleichen Positionen, neues Datum.
- **Löschen:** nur Entwürfe; abgeschlossene Angebote werden abgelehnt/archiviert, nicht gelöscht.

## Auftragsbestätigung

- Aus einem `accepted` Angebot: „Auftragsbestätigung erstellen“ → Datum (heute), Einleitungstext (Vorgabe: „Vielen Dank für Ihren Auftrag. Hiermit bestätigen wir Ihren Auftrag zu unserem Angebot {Nummer} vom {Datum}.“), Schlusstext.
- Nummer aus Nummernkreis AB (Standard `AB-{YYYY}-{NNNN}`), sofort vergeben.
- Inhalt = beauftragte Positionen des Angebots (ohne nicht gewählte optionale), Summen. Eingefroren (Snapshot) und als PDF archiviert wie eine Rechnung.
- Mehrere ABs zu einem Angebot sind erlaubt (z. B. Korrektur), die neueste ist die gültige. Kein Löschen.

## Abrechnen aus dem Angebot

Der Abrechnungsmodus wird bei der ersten Abrechnung festgelegt und gilt dann für das Angebot: `full`, `positions` (A) oder `installments` (B). *(Meine Festlegung: kein Mischen.)*

### Ganz
- „Rechnung erstellen“ → Rechnungsentwurf mit Kunde, Projekt und allen beauftragten Positionen (Überschriften/Text als Positionen ohne Betrag werden zu Beschreibungen der folgenden Position bzw. entfallen – Rechnungen kennen nur `item`). Rechnung bekommt `offer_id`; Infozeile im PDF „Angebot AN-…“.
- Angebot gilt als `billed`, sobald die Rechnung gestellt ist; Entwurf = „in Abrechnung“.

### A – nach Positionen/Mengen
- Dialog „Positionen abrechnen“: Tabelle je beauftragter Position mit angeboten / abgerechnet / offen und Eingabe „jetzt abrechnen“ (Standard: offen). Erzeugt Rechnungsentwurf mit diesen Mengen; jede Rechnungsposition merkt sich `offer_line_id`.
- **Abgerechnet** = Summe der Mengen aller Rechnungspositionen mit dieser `offer_line_id` auf Entwürfen und gestellten Rechnungen; Stornorechnungen zählen negativ. Entwürfe reservieren also.
- Mehr als angeboten ist erlaubt, wird aber im Dialog und am Angebot rot markiert („Mehrmenge“). *(Meine Festlegung – Nachträge passieren.)*
- Status `partially_billed`, bis alle Positionen offen = 0; dann `billed`.

### B – Abschläge mit Schlussrechnung
- **Zahlungsplan** (optional, im Angebot pflegbar): Abschläge mit Bezeichnung und Prozent vom Angebotsnetto (z. B. 30 % „bei Auftrag“, 40 % „Rohbau/Halbzeit“). Ohne Plan kann man Abschläge frei anlegen (Prozent oder Nettobetrag).
- **Abschlagsrechnung:** neue Rechnungsart `InvoiceKind::Installment` in `invoices`, Nummer aus dem Rechnungs-Nummernkreis, festgeschrieben wie jede Rechnung.
  - Inhalt: je Steuersatz des Angebots eine Position „Abschlag {n} gemäß Angebot {Nummer} ({Prozent} %)“, Nettobetrag anteilig nach den Netto-Anteilen der Steuersätze im Angebot, gerundet auf Cent; Rundungsdifferenz auf den größten Satz.
  - Titel im PDF „Abschlagsrechnung {Nummer}“, Hinweis „Abschlag zu Angebot {Nummer}; die Endabrechnung erfolgt mit der Schlussrechnung.“
  - E-Rechnung: Rechnungsart für Teil-/Abschlagsrechnung (Kandidat TypeCode 875 bzw. 326; der Bauende prüft gegen KoSIT/XRechnung 3.0, welcher Code gültig ist), sonst wie normale Rechnung.
- **Schlussrechnung:** Rechnungsart `InvoiceKind::Final`.
  - Enthält **alle beauftragten Positionen** des Angebots mit vollen Beträgen und voller Umsatzsteuer.
  - Darunter Abschnitt „Abzüglich Abschläge“: jede **bezahlte** Abschlagsrechnung mit Nummer, Datum, Zahlungsdatum, Netto, USt je Satz, Brutto (§ 14 Abs. 5 Satz 2 UStG: vereinnahmte Teilentgelte samt Steuer).
  - Zahlbetrag = Brutto gesamt − Summe Brutto der Abschläge. Fälligkeit/Zahlungswege/QR beziehen sich auf den Zahlbetrag.
  - E-Rechnung: TypeCode 380, Gesamtbeträge voll, vorausbezahlter Betrag (BT-113) = Summe Brutto der Abschläge, fälliger Betrag (BT-115) = Zahlbetrag; Verweis auf die Abschlagsrechnungen als vorausgegangene Rechnungen (BT-25/BT-26), sofern KoSIT es zulässt.
  - Erst möglich, wenn keine Abschlagsrechnung mehr im Entwurf **und keine mehr offen** ist (Entscheidung Nutzer: „was in Deutschland üblich ist“ = gesetzliche Regel). Offene Abschläge zeigt Billings beim Versuch an: als bezahlt markieren oder stornieren. Stornierte Abschläge sind dann Teil der Schlussrechnung, nichts wird doppelt gefordert oder doppelt Steuer ausgewiesen.
  - Der Zahlbetrag wird beim Stellen eingefroren (Snapshot); spätere Zahlungsänderungen an Abschlägen ändern die Schlussrechnung nicht. „Als unbezahlt markieren“ eines abgezogenen Abschlags ist danach gesperrt.
- **Storno** *(meine Festlegung)*:
  - Eine Abschlagsrechnung kann nur storniert werden, solange zum Angebot keine Schlussrechnung existiert (Entwurf oder gestellt); sonst Meldung „Erst die Schlussrechnung stornieren“. Eine stornierte Abschlagsrechnung wird nicht abgezogen.
  - Das Storno einer Schlussrechnung spiegelt sie vollständig: alle Positionen negativ, der Abzugsblock der Abschläge ebenfalls gespiegelt (Zahlbetrag = −Restbetrag). E-Rechnung 381 mit gespiegeltem BT-113; Gültigkeit gegen KoSIT prüfen, sonst Storno als Gutschrift über den Restbetrag je Steuersatz (Bauende entscheidet nach Validator).
  - Danach gilt das Angebot wieder als offen für eine neue Schlussrechnung.
- **Leistungszeitraum der Abschlagsrechnung** *(meine Festlegung)*: wird beim Anlegen abgefragt, vorbelegt mit Start/Ende des Projekts, sonst dem laufenden Monat; im PDF als „Leistungszeitraum (geplant)“.

### Kennzahlen ohne Doppelzählung
- Für Umsatz, offene Beträge, Überfälligkeit und Projektbudget zählt bei der Schlussrechnung nur der **Restbetrag** (Netto gesamt − Netto Abschläge; Brutto entsprechend), Abschlagsrechnungen zählen mit ihrem eigenen Betrag. Die Summe über Abschläge + Schlussrechnung entspricht damit genau dem Angebotsvolumen.
- `InvoiceSummary.gross_total` der Schlussrechnung = Zahlbetrag. Bezahlt-Status bezieht sich auf den Zahlbetrag.
- Stunden aus `HUR`-Positionen der Schlussrechnung zählen voll, Abschläge haben keine Stunden.

## Oberfläche *(Aufbau meine Festlegung)*

- **Vorgänge**: Filter/Reiter „Rechnungen“ | „Angebote“; Angebotsliste mit Nummer, Kunde, Titel, Datum, gültig bis, Betrag, Status (inkl. „abgelaufen“, „teilweise abgerechnet“).
- **„Neu“** in der Kopfzeile: Auswahl „Rechnung“ oder „Angebot“.
- **Angebotseditor:** wie Rechnungseditor (Live-Vorschau), plus gültig bis, Positionstypen (Überschrift/Text/optional), Zahlungsplan-Abschnitt; Aktionen: Abschließen, Als angenommen/abgelehnt markieren, Auftragsbestätigung, Abrechnen (ganz / Positionen / Abschlag / Schlussrechnung), Duplizieren, PDF.
- Am Angebot: Abschnitt „Abrechnung“ mit zugehörigen Rechnungen und (A) Positionsübersicht bzw. (B) Abschläge und Rest.
- Kunden- und Projektseite: Liste der Angebote mit Status.
- **Einstellungen:** Nummernkreise-Tab um Angebote und Auftragsbestätigungen ergänzt; „Rechnung“-Tab um Angebots-Gültigkeit und Angebots-/AB-Texte (oder eigener Tab „Angebote“, Bauende entscheidet).

## Stufen

1. Angebote + AB + „Rechnung erstellen“ (ganz).
2. A – Positionen/Mengen.
3. B – Abschläge + Schlussrechnung (inkl. E-Rechnung, Kennzahlen).

Jede Stufe ist für sich nutzbar und wird einzeln gemergt.

## Offen für den Bauenden

- Tabellen-/Spaltennamen, Commands, TS-Typen nach bestehendem Muster.
- Konkreter TypeCode der Abschlagsrechnung und BT-25/26-Verweise: per KoSIT/Mustang klären, Samples in `tests/zugferd.rs`.
- Wie Überschriften/Textpositionen in die Rechnung übertragen werden (Vorschlag oben).
- Gemeinsame Editor-Bausteine aus `InvoiceEditor.svelte` herauslösen, ohne dessen Verhalten zu ändern.
