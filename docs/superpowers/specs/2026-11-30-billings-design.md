# Billings – Design

Stand: 2026-11-30

## Absicht und Warum

Julian schreibt seine Rechnungen bisher mit „Billing“ (macOS). Die Software ist inzwischen kostenpflichtig und cloudgebunden – das will er nicht mehr. Er braucht einen eigenen, lokalen Ersatz:

- Desktop-App, **hochperformant**, läuft auf **Linux, macOS und Windows**.
- Daten liegen **primär lokal**. Später optional Sync über einen selbst eingebundenen Object Store (S3), damit er z. B. zwischen Linux und Mac wechseln kann.
- **Harte Frist: Am 2026-12-01 soll die erste echte Rechnung damit geschrieben werden.** Alles in Phase 1 dient diesem Ziel.

Typischer Fall: Kunde „Wladimir“ bekommt jeden Monat exakt dieselbe Rechnung, nur für den nächsten Monat → Duplizieren mit fortgeschriebenem Leistungszeitraum ist ein Kernfeature.

Julian ist umsatzsteuerpflichtig (Regelbesteuerung). Die App soll trotzdem alle drei Fälle können: regelbesteuert, Kleinunternehmer (§19 UStG), Reverse Charge / Drittland.

## Ziele

1. Firmenstammdaten mit allen Pflichtangaben einer Rechnung pflegen.
2. Kunden pflegen (GmbH, Freiberufler, Privatperson, …).
3. Rechnungen anlegen, festschreiben, als PDF erzeugen und archivieren.
4. Rechnungen duplizieren (Leistungszeitraum rückt einen Monat weiter).
5. Umsatzsteuer pro Position, korrekt nach Steuersätzen ausgewiesen; §19 und Reverse Charge mit automatischen Hinweistexten.
6. Später: wiederkehrende Rechnungen, E-Rechnung (ZUGFeRD/XRechnung), S3-Sync.

## Nicht-Ziele (vorerst)

Buchhaltung/DATEV-Export, Mahnwesen, Angebote, E-Mail-Versand aus der App, Mehrwährung, Mehrbenutzer, Empfang/Verarbeitung eingehender E-Rechnungen, Import aus Billing (Kunden werden neu angelegt), andere Sprachen als Deutsch. *(Teilweise meine Einordnung, nicht explizit besprochen.)*

## Anti-Ziele (wäre ein Fehlschlag, auch wenn es „funktioniert“)

- Datenverlust oder eine Datenbank, die sich nicht mehr öffnen lässt.
- Eine gestellte Rechnung lässt sich nachträglich still verändern (GoBD).
- Doppelte oder springende Rechnungsnummern durch die App.
- Beträge, die zwischen PDF und (späterer) E-Rechnungs-XML um Cent-Rundungen abweichen.
- Abhängigkeit von einem Cloud-Dienst für den Normalbetrieb.
- Träge Oberfläche (Electron-Gefühl).

## Rahmenbedingungen

- **Rechtliches:** Pflichtangaben nach §14 Abs. 4 UStG; GoBD (Unveränderbarkeit, lückenlose Nummernkreise). E-Rechnungs-Ausstellungspflicht B2B ab 01.01.2027 bei Vorjahresumsatz > 800.000 €, sonst ab 01.01.2028 → Phase 2 muss vor Julians Pflichtdatum fertig sein.
- **Für Julian gilt 2028** (Umsatz deutlich unter 800.000 €). Er will die E-Rechnung trotzdem früh: **ab Tag 1 PDF/A-3 und ein EN-16931-taugliches Datenmodell**, ZUGFeRD direkt nach dem MVP.
- **Nur Dienstleistungen.** Keine Warenlieferungen (§4 Nr. 1b/§6a UStG) und keine EU-Privatkunden-Sonderfälle; der Steuermodus ist trotzdem als erweiterbare Aufzählung angelegt.
- **Plattformen:** Linux und macOS werden aktiv genutzt; Windows muss bauen und laufen.
- **UI-Bibliothek:** [ui-sdk](https://ui-sdk.dev) ist gesetzt (Julians Vorgabe).

## Ansätze

| Ansatz | Pro | Contra |
|---|---|---|
| **A) Tauri 2 (Rust) + SQLite + Web-UI + Typst** ✅ gewählt | ~10 MB, schnell, sparsam; Typst kann PDF/A-3 mit eingebetteter Datei → ZUGFeRD ohne Umbau | Rust anfangs langsamer zu schreiben |
| B) Wails (Go) + SQLite | schlank, Go schnell geschrieben | kaum Bibliotheken für PDF/A-3 + Embed → ZUGFeRD wird Bastelei |
| C) Electron (Node) | am schnellsten gebaut, größtes Ökosystem | ~150 MB, speicherhungrig, widerspricht „hochperformant“ |

Julian hat A gewählt.

## Entschiedenes „Wie“

### Stack

- **Shell/Backend:** Tauri 2, Rust. Alle Fachlogik (Berechnung, Nummernvergabe, Festschreiben, PDF) liegt in Rust; das Frontend ruft Tauri-Commands auf.
- **Datenhaltung:** SQLite (eine Datei im OS-App-Datenordner), Schema-Migrationen versioniert. Festgeschriebene PDFs als Dateien daneben.
- **Geld:** exakte Dezimalarithmetik (`rust_decimal` o. ä.), niemals Float. Im Frontend werden Beträge nur angezeigt/eingegeben, nicht gerechnet – Summen kommen aus Rust.
- **PDF:** Typst, eingebettet als Bibliothek (kein externer Prozess). Schrift(en) werden mit der App ausgeliefert, damit das PDF auf allen Systemen identisch ist.
- **Frontend:** Svelte 5 + TypeScript + Vite (statischer Build), Komponenten aus `@ui-sdk/svelte`, Grundlook `@ui-sdk/core/web.css`.

### Architektur und Repository-Struktur

Ergänzt am 2026-11-30 auf Julians Wunsch: Die App soll später auch **von Claude & Co. steuerbar** sein und eine **Web-Variante** bekommen. Beides wird im MVP nicht gebaut, aber die Struktur wird jetzt so angelegt:

```
billings/
├── Cargo.toml                 # Rust-Workspace
├── package.json               # pnpm-Workspace
├── crates/
│   └── billings-core/         # ALLE Fachlogik: Modelle, Berechnung, Nummernkreis,
│                              # Festschreiben, Duplizieren, SQLite-Store, PDF (Typst)
│                              # – kennt weder Tauri noch HTTP
├── apps/
│   ├── desktop/src-tauri/     # Tauri-Shell: dünne Commands → billings-core
│   ├── server/                # später: HTTP-API (z. B. axum) → billings-core  (Web-Variante)
│   └── mcp/                   # später: MCP-Server (stdio) → billings-core  (Claude & Co.)
└── ui/                        # Svelte-Frontend, EIN Build für Desktop und Web
    └── src/lib/api/           # Transport-Schicht: heute Tauri-invoke, später HTTP
```

Regeln, die das tragen:
- **`billings-core` hat eine Service-API** (z. B. `InvoiceService::issue(id)`), die alle Oberflächen gleich nutzen. Tauri-Commands, spätere HTTP-Routen und spätere MCP-Tools sind nur Übersetzer – keine Logik darin.
- **Das Frontend ruft nie `invoke` direkt**, sondern nur eine typisierte Client-Schnittstelle in `ui/src/lib/api/`. Heute gibt es eine Tauri-Implementierung; eine HTTP-Implementierung kommt mit der Web-Variante dazu.
- **Ein- und Ausgabetypen** der Service-API sind serialisierbar (serde), damit sie 1:1 als JSON über Tauri, HTTP und MCP gehen.
- **SQLite im WAL-Modus mit Busy-Timeout**, damit später ein MCP-Server-Prozess parallel zur offenen Desktop-App auf dieselbe Datenbank zugreifen kann.
- Steuerung durch Claude ist damit lokal **ohne Cloud** möglich: Ein MCP-Server (eigenes Binary) spricht direkt mit derselben Datenbank. Das Festschreiben einer Rechnung über MCP soll später eine ausdrückliche Bestätigung erfordern. *(Meine Festlegung, Detail-Design folgt mit dem MCP-Feature.)*
- Die ui-sdk-Oberfläche wird nach dem „agent-ready“-Leitfaden von ui-sdk gebaut (benannte Controls) – das hilft auch einer späteren Bedienung im Browser durch Agenten.

### Oberfläche

Seitenleiste: **Rechnungen**, **Kunden**, **Leistungen**, (**Wiederkehrend** – Phase 2), **Einstellungen**.

- **Rechnungsliste:** Nummer, Kunde, Datum, Betrag (brutto), Status. Aktionen: Öffnen, Duplizieren, PDF öffnen, als bezahlt markieren, stornieren.
- **Rechnungseditor:** Kunde, Rechnungsdatum, Leistungszeitraum (von–bis) bzw. Leistungsdatum, Positionen, Zahlungsziel (Tage), optionaler Einleitungs-/Schlusstext. Daneben **Live-Vorschau** des PDFs.
- **Kunden:** Stammdaten (s. Datenmodell), Liste mit Suche.
- **Leistungen:** kleine Liste wiederverwendbarer Positionen (Bezeichnung, Einheit, Einzelpreis netto, Steuersatz). Im Editor auswählbar, danach frei überschreibbar; freie Positionen ohne Leistung sind erlaubt. *Darf notfalls einen Tag nach dem ersten Release kommen – Freitext-Positionen müssen am 01.12. gehen.*
- **Einstellungen:** Firmendaten, Steuer, Bank, Logo, Nummernkreis, Standard-Zahlungsziel, §19-Schalter.

### Rechnungs-Lebenszyklus

```
Entwurf ──„Rechnung stellen“──▶ Gestellt ──▶ Bezahlt
                                   │
                                   └──„Stornieren“──▶ Storniert (+ Stornorechnung)
```

- **Entwurf:** frei änderbar, löschbar, **hat noch keine Nummer**.
- **Rechnung stellen (Festschreiben)** – in einer Transaktion:
  1. nächste Nummer aus dem Nummernkreis vergeben,
  2. **Snapshot** aller Daten in die Rechnung kopieren (Absender-Firmendaten, Kundenanschrift, Steuermodus, Positionen, Summen, Hinweistexte) – spätere Änderungen an Kunde/Firma/Leistungen verändern gestellte Rechnungen nie,
  3. PDF erzeugen und als Datei archivieren, SHA-256 der Datei speichern,
  4. Status → *Gestellt*, Rechnung ist ab jetzt **gesperrt**.
  Das archivierte PDF ist danach die maßgebliche Fassung; „PDF öffnen“ zeigt diese Datei, rendert nicht neu.
- **Bezahlt:** Zahlungsdatum setzen (rückgängig machbar, ändert nichts an der Rechnung selbst).
- **Stornieren:** erzeugt eine **Stornorechnung** mit eigener Nummer aus demselben Nummernkreis, negativen Beträgen und Verweis auf die Originalnummer; Original → *Storniert*. Korrektur = Storno + Duplikat.

### Duplizieren

Aus jeder Rechnung (egal welcher Status) entsteht ein **neuer Entwurf** mit denselben Kunden und Positionen; aktuelle Kundendaten (nicht der Snapshot) werden verwendet.
- Rechnungsdatum = heute.
- Leistungszeitraum rückt um einen Monat weiter. Ist der Zeitraum ein voller Kalendermonat (1. bis Monatsletzter), wird er zum nächsten vollen Kalendermonat (z. B. 01.11.–30.11. → 01.12.–31.12.). Sonst werden beide Daten um einen Monat verschoben, mit Klemmung auf den Monatsletzten.
- Ein einzelnes Leistungsdatum rückt ebenfalls einen Monat weiter.
- Zahlungsziel = aktueller Kundenwert (bzw. Standard).

### Nummernkreis

- Format in den Einstellungen mit Platzhaltern, z. B. `{YYYY}-{NNNN}` → `2026-0043`. Unterstützt mindestens: `{YYYY}`, `{YY}`, `{MM}`, `{N…}` (Laufnummer mit führenden Nullen, Breite = Anzahl N); alles andere ist Literaltext (z. B. `RE-{YYYY}-{NNNN}`).
- **Jahr/Monat in der Nummer und der Jahres-Reset richten sich nach dem Rechnungsdatum.** Beim Festschreiben schlägt die App vor, das Rechnungsdatum auf heute zu setzen, wenn es in der Vergangenheit liegt; liegt es vor dem Datum der zuletzt gestellten Rechnung, warnt sie (Nummernfolge ≠ Datumsfolge), blockiert aber nicht. *(Meine Festlegung.)*
- **Nächste Nummer** frei setzbar (damit Julian lückenlos an Billing anschließt). Die App verhindert, dass eine bereits vergebene Nummer erneut entsteht (Unique-Constraint).
- Option „Laufnummer jährlich zurücksetzen“ (Standard: aus). *(Meine Ergänzung.)*
- Nummern werden ausschließlich beim Festschreiben vergeben → keine Lücken durch gelöschte Entwürfe.

### Umsatzsteuer und Berechnung

- **Steuersatz pro Position** (19 %, 7 %, 0 %; Liste der Sätze in den Einstellungen pflegbar).
- **Steuermodus am Kunden:**
  - `Inland` – normal.
  - `EU-Unternehmen (Reverse Charge)` – USt-IdNr. des Kunden **Pflicht**; alle Positionen 0 %; Hinweis „Steuerschuldnerschaft des Leistungsempfängers“; Rechnung zeigt zusätzlich **die eigene USt-IdNr.** (Pflicht – Festschreiben ist blockiert, wenn sie in den Einstellungen fehlt).
  - `Drittland` – 0 %; Hinweis „Nicht im Inland steuerbare Leistung“.
- **Kleinunternehmer §19** – Schalter in den Firmeneinstellungen; überstimmt alles: keine Steuer, Hinweis „Gemäß § 19 UStG wird keine Umsatzsteuer berechnet.“
- Hinweistexte sind Standardtexte, in den Einstellungen anpassbar.
- **Rechnung:** Positionsnetto = Menge × Einzelpreis, auf 2 Stellen gerundet. Je Steuersatz: Summe der Positionsnetti → Steuer = Summe × Satz, **einmal pro Satz** kaufmännisch gerundet (Half-Up). Brutto = Σ Netto + Σ Steuer. Das entspricht EN 16931 (BR-CO-Regeln), damit Phase 2 die Zahlen 1:1 übernehmen kann.
- **Ausweis auf dem PDF:** Nettosumme, je Satz eine Zeile „USt x % auf <Netto>: <Steuer>“, Gesamtbetrag.
- Menge mit bis zu 3 Nachkommastellen (z. B. Stunden 1,5), Einzelpreis mit bis zu 4. *(Meine Festlegung.)*

### Datenmodell (fachlich)

Alle Entitäten: **UUIDv7** als Primärschlüssel, `created_at`, `updated_at`; Löschen von Kunden/Leistungen als Soft-Delete. → Vorbereitung für den späteren Sync, kostet jetzt fast nichts.

- **Firma/Einstellungen** (eine Zeile): Firmenname, Inhaber/Name, Rechtsform, Anschrift, Telefon, E-Mail, Web, Steuernummer, USt-IdNr., Handelsregister (Gericht + Nummer, optional), Geschäftsführer (optional), Bank (Kontoinhaber, IBAN, BIC, Bankname), Logo (Bilddatei), §19-Schalter, Steuersätze, Hinweistexte, Nummernformat, nächste Nummer, Jahres-Reset, Standard-Zahlungsziel, Standard-Einleitungs-/Schlusstext.
- **Kunde:** Kundennummer (optional, frei), Firmenname und/oder Ansprechpartner, Anschrift (Straße, PLZ, Ort, Land – ISO-Code), E-Mail, USt-IdNr., Steuermodus, Zahlungsziel (optional, sonst Standard), Notiz. Feld **Leitweg-ID** (optional) schon jetzt anlegen – braucht XRechnung für Behörden.
- **Leistung:** Bezeichnung, Beschreibung (optional), Einheit, Einzelpreis netto, Steuersatz.
- **Einheiten** werden intern als **UN/ECE-Rec-20-Code** gespeichert und deutsch angezeigt: Stunde `HUR`, Tag `DAY`, Monat `MON`, Stück `H87`, Pauschale `LS`. Die Liste ist in den Einstellungen erweiterbar (Anzeigename ↔ Code).
- **EN-16931-Felder schon im MVP anlegen** (im UI optional, aber im Modell und Snapshot vorhanden): Käuferreferenz / Leitweg-ID (BT-10), Bestellnummer des Kunden (BT-13), Steuerkategorie je Position (`S` Standard, `Z` 0 %, `AE` Reverse Charge, `G`/`O` Drittland bzw. nicht steuerbar, `E` §19) – wird aus Steuersatz und Steuermodus abgeleitet, nicht vom Nutzer gewählt –, Ländercodes nach ISO 3166-1, Zahlungsart (SEPA-Überweisung, Code 58), Währung `EUR`.
- **Rechnung:** Status, Nummer (null bei Entwurf), Typ (Rechnung | Stornorechnung), Verweis auf Original (bei Storno), Kunde, Rechnungsdatum, Leistungszeitraum von/bis oder Leistungsdatum, Zahlungsziel Tage → Fälligkeitsdatum, Texte, Summen, Snapshot (JSON) ab Festschreibung, PDF-Pfad + Hash, bezahlt am.
- **Position:** Reihenfolge, Bezeichnung, Beschreibung, Menge, Einheit, Einzelpreis netto, Steuersatz, Netto (berechnet).

### PDF-Layout

Ausgabe **ab Tag 1 als PDF/A-3b** (Typst-Option), damit in Phase 2 nur noch die ZUGFeRD-XML angehängt und die XMP-Metadaten ergänzt werden müssen. Schlichtes **DIN 5008 Form B** (Fensterumschlag DL/C5/6):
- Kopf: Logo rechts oben, Absenderzeile über dem Anschriftenfeld.
- Anschriftenfeld an DIN-Position; rechts Informationsblock: Rechnungsnummer, Rechnungsdatum, Leistungszeitraum, Kundennummer, ggf. Kunden-USt-IdNr.
- Betreff „Rechnung <Nr>“ (bzw. „Stornorechnung <Nr> zu Rechnung <Orig-Nr>“), Einleitungstext.
- Positionstabelle: Pos., Bezeichnung (+ Beschreibung), Menge, Einheit, Einzelpreis, Gesamt; Steuersatz-Spalte nur, wenn mehr als ein Satz vorkommt.
- Summenblock (s. o.), Steuer-Hinweistext, Zahlungsbedingung („Zahlbar bis <Datum> ohne Abzug“), Schlusstext.
- Fußzeile (dreispaltig): Firma + Anschrift | Kontakt + Steuernummer/USt-IdNr. | Bank; Handelsregister/Geschäftsführer, falls gepflegt. Seitenzahlen „Seite x von y“ bei Mehrseitigkeit; Tabellenkopf wiederholt sich.
- Falzmarken und Lochmarke.

### Phasen

1. **Bis 01.12. (MVP):** Einstellungen, Kunden, Rechnungseditor mit Live-Vorschau, Festschreiben mit Nummernvergabe und PDF-Archiv, Duplizieren, Status bezahlt.
   **Wenn es eng wird, fällt in dieser Reihenfolge weg (kommt dann in den Folgetagen):** Leistungsliste → Storno → Live-Vorschau (ersetzt durch Button „PDF-Vorschau erzeugen“) → Steuermodi Reverse Charge/Drittland/§19 (Inland mit 19/7/0 % bleibt). **Nie gestrichen:** Pflichtangaben, korrekte Berechnung, lückenlose Nummernvergabe, Snapshot + Sperre beim Festschreiben. *(Meine Festlegung.)*
2. **Danach, in dieser Reihenfolge:** (a) was vom MVP weggefallen ist, (b) **ZUGFeRD** (Profil EN 16931, CII-XML eingebettet in das PDF/A-3) und XRechnung-Export (reine XML), Validierung gegen den offiziellen KoSIT-Validator in Tests, (c) wiederkehrende Rechnungen.
   - *Vorschlag wiederkehrend:* Vorlage (Kunde, Positionen, Intervall monatlich/quartalsweise/jährlich, nächstes Datum). Beim App-Start werden fällige Rechnungen als **Entwürfe** angelegt und angezeigt; Julian stellt sie selbst – die App stellt nie ungefragt eine Rechnung.
   - E-Rechnung pro Kunde einschaltbar (Standard aus, bis Julian es global aktiviert).
3. **Zuletzt:** Sync über S3-kompatiblen Object Store. Offene Kernfrage: Nummernvergabe, wenn zwei Rechner offline Rechnungen stellen. Wird in einem eigenen Design gelöst.

## Dem Umsetzer überlassen

- Konkrete Crates (z. B. `rusqlite` vs. `sqlx`, Migrationstool, Typst-Einbindung), Projektstruktur, IPC-Schnitt der Tauri-Commands.
- Schriftwahl fürs PDF (frei lizenziert, gut lesbar, mit Euro-Zeichen).
- Backup-Strategie im Detail (Vorschlag: vor jeder Migration und täglich beim Start eine Kopie der DB im Datenordner, letzte N behalten; Menüpunkt „Datenordner öffnen“).
- Packaging/Signierung pro OS (für den 01.12. reicht ein lokaler Build auf Julians Linux-Rechner).
- Tests: Rust-Unit-Tests für Rechnungsberechnung, Rundung, Nummernformat, Datumsverschiebung beim Duplizieren und Festschreiben; ui-sdk-Tests laut dessen Testing-Leitfaden.
