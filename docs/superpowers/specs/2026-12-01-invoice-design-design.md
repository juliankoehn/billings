# Rechnungsdesign: Vorlagen, Branding, eigenes Briefpapier

Stand: 2026-12-01 · Status: Entwurf zur Freigabe

## Absicht

Die Rechnung soll Julians eigenes Briefpapier sein: schön, wiedererkennbar, „brandbar“ – vergleichbar mit den Vorlagen in sevDesk. Heute gibt es genau ein fest verdrahtetes DIN-5008-Layout (Source Sans 3, dunkelblauer Akzent, Logo rechts oben 20 mm). Ziel ist, dass er ohne Programmieren eine Vorlage wählt, sie mit wenigen, wirksamen Reglern an seine Marke anpasst und das Ergebnis sofort in einer Vorschau sieht.

## Ziele

- 4 Grundlayouts zur Auswahl, jedes mit sauberer Typografie.
- Feinregler je Layout: Akzentfarbe, Schrift, Logo (austauschen, Position, Größe), Tabellenstil, Kopf-/Fußzeile ein/aus.
- Eigenes Briefpapier als PDF hochladen (Seite 1 und Folgeseiten getrennt) als Seitenhintergrund.
- Neuer Einstellungsbereich „Design“: links Regler, rechts Live-Vorschau mit Beispielrechnung.
- Gilt für Rechnungen und Stornos gleichermaßen.

## Nicht-Ziele

- Freier Drag-&-Drop-Layout-Editor.
- Bearbeitbarer Typst-Code (ggf. später als Experten-Option).
- Mehrere gespeicherte Designs parallel / Design pro Kunde (später denkbar; Datenmodell soll es nicht verbauen).
- Beliebige Systemschriften.

## Anti-Ziele (wäre ein Fehlschlag, auch wenn es technisch läuft)

- Ein Design, mit dem eine Rechnung nicht mehr DIN-5008-konform ins Fensterkuvert passt oder Pflichtangaben (§14 UStG) verschwinden.
- Bereits gestellte Rechnungen ändern nachträglich ihr Aussehen (GoBD) – weder im archivierten PDF noch in der Vorschau.
- PDF/A-3- oder ZUGFeRD-Validierung bricht (KoSIT/Mustang in CI müssen grün bleiben).
- Bunte Spielerei: Regler, die hässliche Kombinationen leicht machen (frei wählbare Schriftgrößen je Element, beliebige Abstände).

## Rahmenbedingungen

- Fachlogik in `crates/billings-core`; Tauri-Commands übersetzen nur; UI ruft nur `ui/src/lib/api/` (AGENTS.md).
- PDF wird mit Typst (`pdf/invoice.typ`, typst-as-lib) als PDF/A-3b erzeugt; Schriften müssen eingebettet sein → nur mitgelieferte OFL-Schriften.
- Anschriftenfeld DIN 5008 Form B (Position und Größe fix), Falz- und Lochmarken bleiben in allen Layouts.
- Vorschau läuft über SVG (WebKitGTK kann kein PDF anzeigen).
- Issued-Vorschau wird heute aus dem Snapshot neu gerendert (`preview_svg`), nicht aus dem archivierten PDF.

## Ansätze

1. **Vorlagen + Feinregler + Briefpapier-Upload (gewählt).** Wenige kuratierte Layouts, parametrisiert über ein Design-Objekt; eigenes Briefpapier als PDF-Hintergrund. Immer sauber und DIN-konform, überschaubarer Aufwand, Typst kann PDFs als Bild einbetten.
2. Freier Layout-Editor (Drag & Drop): maximale Freiheit, aber hoher Aufwand und leicht kaputte Rechnungen (Anschriftenfeld, Seitenumbrüche, Pflichtangaben). Verworfen.
3. Typst-Code bearbeitbar: maximal flexibel, aber Programmieren statt Gestalten. Verworfen (ggf. später Experten-Option).

Julian hat Ansatz 1 gewählt.

## Design

### Datenmodell (Core)

Neues `InvoiceDesign` in `Settings` (`settings.design`, serde-default = heutiges Aussehen):

```
InvoiceDesign {
  layout: Classic | Modern | Minimal | Compact
  accent: "#RRGGBB"                    // Validierung: gültiges Hex
  font: SourceSans3 | Inter | IbmPlexSans | Barlow | SourceSerif4
  logo_position: Left | Right | Center
  logo_height_mm: u8                   // 10..=35, Default 20
  table_style: Lines | Striped | Plain
  show_header: bool                    // eigener Briefkopf (Firmenname/Logo)
  show_footer: bool                    // Fußzeile mit Pflichtangaben
  letterhead_first: Option<AssetRef>   // eigenes Briefpapier Seite 1
  letterhead_following: Option<AssetRef>
}
AssetRef { sha256: String, format: "pdf" | "png" | "jpg" }
```

- Default = `Classic`, `#1e4078`, Source Sans 3, Logo rechts 20 mm, `Lines`, Kopf und Fuß an → bestehende Rechnungen und Tests sehen exakt aus wie heute.
- Pflichtangaben-Schutz: `show_header = false` und `show_footer = false` sind nur erlaubt, wenn ein Briefpapier für Seite 1 gesetzt ist (Kopf/Angaben stehen dann dort). Validierung in `save_settings`; in der UI sind beide Schalter ohne Briefpapier deaktiviert (mit Hinweis). Wird das Briefpapier entfernt, werden beide automatisch wieder eingeschaltet. Steuernummer/USt-IdNr. müssen auch bei ausgeblendetem Fuß auf der Rechnung stehen: der Builder prüft den Info-Block und nimmt sie dort auf, sobald der Fuß aus ist.
- Logo: bleibt wie heute `settings.logo_file` (Austausch über bestehendes „Logo wählen…“, zieht in den Design-Bereich um) und bekommt „Logo entfernen“.

### Assets (Briefpapier)

- Upload über Datei-Dialog: PDF (erste Seite wird genutzt), PNG oder JPG, A4 erwartet. Größenlimit der Quelldatei 10 MB.
- **PDF/A-Einschränkung:** krilla/typst-pdf verbieten eingebettete PDFs und CMYK-Bilder ohne Profil unter PDF/A-2/3 (`ValidationError::EmbeddedPDF`, `MissingCMYKProfile`). PDF/A-3b bleibt Pflicht. Daher **Konvertierung beim Upload** (Entscheidung des Builders, mit Begründung):
  1. PDF → SVG mit hayro-svg (bereits im Cargo.lock); Ergebnis per Test-Export als PDF/A-3b validieren.
  2. Schlägt das fehl (Schriften/Glyphen, exotische Inhalte): PDF → PNG mit 300 dpi über hayro.
  3. PNG/JPG: CMYK und Graustufen werden nach sRGB-PNG konvertiert; RGB-JPG/PNG bleiben unverändert.
  Gespeichert und verwendet wird **das konvertierte Ergebnis**, damit alte Rechnungen nicht von einer späteren Konverter-Version abhängen.
- Prüfung beim Upload: Test-Render einer Leerseite mit dem Asset als PDF/A-3b; Fehler → verständliche Validierungsmeldung („Briefpapier konnte nicht übernommen werden …“).
- Ablage: Das konvertierte Asset liegt in den Einstellungen als Datei `<app_data>/assets/<sha256>.<ext>` (für Entwürfe/Design-Vorschau).

### GoBD / Snapshot

- `InvoiceSnapshot` bekommt `design: Option<InvoiceDesign>` und `letterheads` (konvertierte Bytes für Seite 1/Folgeseiten, base64 – analog `SnapshotLogo`); beim Stellen (`issue`/Storno) werden Design und Briefpapier **in den Snapshot eingebettet**. Damit trägt jede gestellte Rechnung alles für ihre Vorschau selbst, und das tägliche Backup (`VACUUM INTO`) deckt es ab. Kosten: einige 100 KB bis wenige MB pro gestellter Rechnung mit Briefpapier – akzeptiert. Fehlt `design` (alte Snapshots), gilt der Default → altes Aussehen.
- Vorschau gestellter Rechnungen rendert mit dem Snapshot-Design und den dort referenzierten Assets; Entwürfe mit dem aktuellen Design.
- Archivierte PDFs bleiben unverändert maßgeblich.

### Rendering (Typst)

- `invoice.typ` bekommt `sys.inputs.design` (JSON) und verzweigt nach `layout`; gemeinsame Bausteine (Anschriftenfeld, Positionen, Summen, Zahlungsblöcke, Marken) als Funktionen, Layouts variieren Kopf, Farbflächen, Tabellen- und Summenstil.
- Layout-Skizzen:
  - **Klassisch:** wie heute.
  - **Modern:** farbiger Kopfbalken in Akzentfarbe über die volle Breite mit Firmenname in Weiß; ein Logo (PNG/JPG nicht umfärbbar) steht auf einem weißen Feld im Balken bzw. ohne Logo nur der Name; Summe als Akzentfläche. Kein zweites, helles Logo.
  - **Minimal:** keine Linien außer einer Haarlinie über der Summe, viel Weißraum, Firmenname klein in Versalien.
  - **Kompakt:** kleinere Grundschrift (9 pt), engere Zeilen – für lange Positionslisten.
- Briefpapier: `page(background: …)` mit `image(asset)`; Folgeseiten nutzen `letterhead_following`, sonst `letterhead_first`. Bei Briefpapier blendet `show_header`/`show_footer` den eigenen Kopf/Fuß aus.
- Schriften: OFL-Schriften (Regular, Semibold/SemiBold, Bold, Italic) in `crates/billings-core/assets/fonts/` mit Lizenzdateien; geladen wie Source Sans 3.
- PDF/A-3b und ZUGFeRD-Einbettung unverändert; CI-Validierung (KoSIT/Mustang) deckt mindestens ein Nicht-Default-Design mit konvertiertem PDF-Briefpapier ab.

### Oberfläche

- Neuer Tab **„Design“** in den Einstellungen (zwischen „Rechnung“ und „Daten“); breit, zweispaltig:
  - links: Vorlagen-Kacheln (kleines Thumbnail je Layout), darunter Regler: Akzentfarbe (Farbfeld + Hex + 6 Vorschläge), Schrift (Select mit Schriftprobe), Logo (wählen/entfernen, Position als SegmentedControl, Größe als Slider), Tabellenstil, Schalter Kopf/Fuß, Briefpapier Seite 1/Folgeseiten (hochladen/entfernen).
  - rechts: Live-Vorschau (SVG, alle Seiten) einer Beispielrechnung, aktualisiert entprellt (~250 ms) bei jeder Änderung.
- Speichern: Änderungen werden sofort gespeichert (wie Steuersätze/Zahlungswege), mit Toast „Design gespeichert“; ungültige Werte zeigen Feldfehler.
- Beispielrechnung: Core-Funktion `preview_design(design) -> Vec<svg>` baut einen Snapshot aus echten Firmendaten + festen Beispielpositionen (3 Positionen, inkl. Beschreibung) und dem übergebenen (noch ungespeicherten) Design; so funktioniert die Vorschau vor dem Speichern.
- Hinweis im Tab: „Gilt für neue Rechnungen. Bereits gestellte Rechnungen behalten ihr Aussehen.“

### API

Neue Commands/Client-Funktionen: `designPreview(design)`, `designSetLetterhead(slot, path)`, `designClearLetterhead(slot)`, `pickLetterheadFile()`, `settingsClearLogo()`; Design selbst über `settingsSave`.

## Dem Builder überlassen

- Genaue Typografie, Abstände und Farbflächen der vier Layouts (Qualitätsmaßstab: wirkt wie von einem Designer, DIN 5008 eingehalten).
- Auswahl der konkreten Akzentfarb-Vorschläge.
- Thumbnail-Erzeugung der Vorlagen-Kacheln (statisch gerendert oder live).
- Testaufteilung (Core-Tests für Validierung/Snapshot/Default-Kompatibilität, Render-Smoke-Tests je Layout, UI-Tests für den Tab).
