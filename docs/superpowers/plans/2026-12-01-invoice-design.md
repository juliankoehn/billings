# Rechnungsdesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Vier Rechnungsvorlagen mit Feinreglern (Farbe, Schrift, Logo, Tabelle, Kopf/Fuß), eigenem Briefpapier und Live-Vorschau im neuen Einstellungs-Tab „Design“.

**Architecture:** `InvoiceDesign` lebt in `Settings` und wird beim Stellen samt Briefpapier-Bytes in den `InvoiceSnapshot` eingefroren. `invoice.typ` bekommt das Design als JSON-Input und verzweigt nach Layout; Briefpapier wird beim Upload in PDF/A-taugliches SVG oder PNG konvertiert. Die UI ruft eine Core-Vorschau mit einer Beispielrechnung und dem ungespeicherten Design.

**Tech Stack:** Rust (billings-core, typst 0.15 / typst-as-lib 0.18, hayro 0.7 + hayro-svg 0.7, image 0.25), Tauri 2, Svelte 5 + ui-sdk, vitest.

**Spec:** `docs/superpowers/specs/2026-12-01-invoice-design-design.md`

## Global Constraints

- Fachlogik nur in `crates/billings-core`; Tauri-Commands übersetzen nur; UI ruft nur `ui/src/lib/api/` (AGENTS.md). ui-sdk-Skill/Docs vor neuen UI-Bausteinen lesen.
- PDF-Export bleibt `PdfStandard::A_3b`; ZUGFeRD-/XRechnung-Einbettung unverändert; `scripts/validate-einvoice.sh` muss grün bleiben.
- Default-Design = heutiges Aussehen: `Classic`, Akzent `#1e4078`, Source Sans 3, Logo rechts 20 mm, Tabellenstil `Lines`, Kopf und Fuß an.
- Anschriftenfeld DIN 5008 Form B (dx −5 mm, dy 25 mm, 85 × 45 mm relativ zum Satzspiegel wie heute) und Falz-/Lochmarken in allen Layouts unverändert.
- Logo-Höhe 10..=35 mm. Briefpapier-Quelldatei ≤ 10 MB; PDF (erste Seite), PNG, JPG.
- `show_header=false`/`show_footer=false` nur mit Briefpapier Seite 1; Steuernummer/USt-IdNr. stehen immer auf der Rechnung.
- Schriften: nur statische OFL-TTF/OTF mit Lizenzdatei in `crates/billings-core/assets/fonts/`. Abweichung von der Spec (nach Prüfung): Inter und Source Serif 4 gibt es bei Google Fonts nur als Variable Fonts → ersetzt durch **Lato** und **Libre Baskerville**. Auswahl: Source Sans 3, IBM Plex Sans, Barlow, Lato, Libre Baskerville. Download aus `github.com/google/fonts` (ofl/…) nur nach Julians OK.
- Texte in der UI auf Deutsch; Hinweis im Tab exakt: „Gilt für neue Rechnungen. Bereits gestellte Rechnungen behalten ihr Aussehen.“

## Review Focus

1. Alte `settings`-JSON ohne `design` und alte Snapshots ohne `design`/`letterheads` laden ohne Fehler und rendern im alten Aussehen → Task 1 und Task 4.
2. Kaputtes, passwortgeschütztes oder leeres PDF als Briefpapier → klare Fehlermeldung, Einstellungen bleiben unverändert → Task 3.
3. Mehrseitige Rechnung mit zwei Briefpapieren: Seite 1 nutzt „erste Seite“, ab Seite 2 „Folgeseiten“; nur „erste Seite“ gesetzt → auch Folgeseiten nutzen sie → Task 4.
4. Briefpapier entfernen, während Kopf/Fuß ausgeblendet sind → beide wieder an, Speichern bleibt möglich → Task 3.
5. Ungültige Akzentfarbe (z. B. „#12“, „blau“) aus der UI → Feldfehler, keine Panik/kein Render-Fehler → Task 1 und Task 7.

---

## File Structure

- Create `crates/billings-core/src/model/design.rs` – `InvoiceDesign` und Enums.
- Create `crates/billings-core/src/letterhead.rs` – Konvertierung Upload → PDF/A-taugliches Asset.
- Create `crates/billings-core/src/services/design.rs` – `DesignService` (Briefpapier setzen/entfernen, Logo entfernen, Vorschau).
- Modify `model/settings.rs`, `model/invoice.rs`, `model/mod.rs`, `lib.rs`, `services/mod.rs`, `services/settings.rs`, `services/invoice.rs`, `services/issue.rs`, `pdf/mod.rs`, `pdf/document.rs`, `pdf/invoice.typ`, `Cargo.toml`.
- Tests: `crates/billings-core/tests/design.rs`, `tests/letterhead.rs`, `tests/pdf_design.rs`, Fixtures in `tests/fixtures/`.
- Tauri: `apps/desktop/src-tauri/src/commands.rs`, `lib.rs`.
- UI: `ui/src/lib/api/{client,tauri,fake}.ts`, `ui/src/components/design/DesignPanel.svelte`, `DesignControls.svelte`, `TemplatePicker.svelte`, `ui/src/routes/Settings.svelte`, Test `ui/src/routes/Design.test.ts`.

---

### Task 1: Design-Modell und Validierung

**Files:**
- Create: `crates/billings-core/src/model/design.rs`
- Modify: `crates/billings-core/src/model/mod.rs`, `model/settings.rs` (Feld `design`), `services/settings.rs` (Validierung in `save_settings`)
- Test: `crates/billings-core/tests/design.rs`

**Interfaces:**
- Produces (alle `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)] #[ts(export)]`, serde camelCase, Enums lowercase):
  - `pub enum Layout { Classic, Modern, Minimal, Compact }`
  - `pub enum FontChoice { SourceSans3, IbmPlexSans, Barlow, Lato, LibreBaskerville }` mit `pub fn family(&self) -> &'static str` → `"Source Sans 3" | "IBM Plex Sans" | "Barlow" | "Lato" | "Libre Baskerville"`
  - `pub enum LogoPosition { Left, Right, Center }`
  - `pub enum TableStyle { Lines, Striped, Plain }`
  - `pub enum LetterheadSlot { First, Following }`
  - `pub struct AssetRef { pub sha256: String, pub format: String }` (format `"svg"` oder `"png"`)
  - `pub struct InvoiceDesign { layout, accent: String, font, logo_position, logo_height_mm: u8, table_style, show_header: bool, show_footer: bool, letterhead_first: Option<AssetRef>, letterhead_following: Option<AssetRef> }`, `impl Default` laut Global Constraints, `#[serde(default)]`.
  - `Settings.design: InvoiceDesign` (`#[serde(default)]`).

- [ ] **Step 1: Failing tests** in `tests/design.rs`:
  - `default_design_matches_todays_look`: `InvoiceDesign::default()` == Classic, `"#1e4078"`, SourceSans3, Right, 20, Lines, true, true, None, None.
  - `settings_without_design_field_load_default`: Settings-JSON ohne `design` (via `serde_json::from_str` eines `Settings::default()` mit entferntem Key) → `design == InvoiceDesign::default()`.
  - `rejects_invalid_accent`: `save` mit accent `"#12"`, `"blau"`, `"#gggggg"` → `CoreError` Validation mit Feld `"design.accent"`; `"#A1b2C3"` ok.
  - `rejects_logo_height_out_of_range`: 9 und 36 → Feld `"design.logoHeightMm"`; 10 und 35 ok.
  - `header_footer_off_requires_letterhead`: `show_footer=false` ohne `letterhead_first` → Feld `"design.showFooter"`, Meldung „Fußzeile kann nur mit eigenem Briefpapier ausgeblendet werden“; analog `"design.showHeader"` / „Kopfbereich kann nur mit eigenem Briefpapier ausgeblendet werden“. Mit `letterhead_first: Some(..)` ok.
- [ ] **Step 2:** `cargo test -p billings-core --test design` → FAIL (Typen fehlen).
- [ ] **Step 3:** Modell + Validierung implementieren (Hex-Regel: `^#[0-9a-fA-F]{6}$`, ohne Regex-Crate).
- [ ] **Step 4:** Tests grün; `cargo test -p billings-core` gesamt grün; generierte TS-Typen unter `ui/src/lib/api/generated/` vorhanden.
- [ ] **Step 5:** Commit `feat(core): invoice design model and validation`.

### Task 2: Schriften und Layout-Rendering

**Files:**
- Add: `crates/billings-core/assets/fonts/` – IBM Plex Sans (Regular, Italic, SemiBold, Bold), Barlow (Regular, Italic, SemiBold, Bold), Lato (Regular, Italic, Bold), Libre Baskerville (Regular, Italic, Bold) + jeweilige `OFL.txt`
- Modify: `pdf/mod.rs` (`FONTS`, `compile`-Input `design`), `pdf/document.rs` (`RenderData` um `seller_tax_ids: Vec<[String;2]>` falls Fuß aus), `pdf/invoice.typ`
- Test: `crates/billings-core/tests/pdf_design.rs`

**Interfaces:**
- Consumes: `InvoiceDesign`, `FontChoice::family()` (Task 1); `InvoiceSnapshot.design` kommt erst in Task 4 – hier liest `compile` `snap.design.clone().unwrap_or_default()`; das Feld `design: Option<InvoiceDesign>` (serde default) wird deshalb **in diesem Task** in `InvoiceSnapshot` angelegt.
- Produces: Typst-Inputs `design` (JSON-String von `InvoiceDesign`), unverändert `data`, `logo`, `logo_format`, `qrs`, `xml`. Gemeinsame Typst-Funktionen `address-field`, `info-block`, `positions(style)`, `totals(style)`, `payment-blocks`, `marks`, Layout-Kopf je `layout`.

- [ ] **Step 1: Failing tests** in `tests/pdf_design.rs` (Snapshot wie in `tests/pdf.rs` bauen, `snap.design = Some(d)`):
  - `every_layout_and_font_renders_pdfa`: für alle 4 Layouts × 5 Schriften × 3 Tabellenstile × 3 Logo-Positionen (mit Test-PNG-Logo) liefert `render_pdf(.., false)` `Ok`, PDF beginnt mit `%PDF`, enthält `pdfaid:part>3`.
  - `font_is_embedded`: Layout Classic + Lato → PDF-Bytes enthalten `Lato`.
  - `default_design_text_unchanged`: `pdf-extract`-Text von `design: None` == Text von `Some(InvoiceDesign::default())`.
  - `tax_ids_move_into_info_block_when_footer_off`: `show_footer=false` (Validierung hier nicht beteiligt) → extrahierter Text enthält Steuernummer und USt-IdNr. genau einmal.
  - `modern_with_and_without_logo_renders`: Modern mit/ohne Logo `Ok`.
- [ ] **Step 2:** Tests → FAIL.
- [ ] **Step 3:** Fonts herunterladen (nach OK), registrieren; `invoice.typ` in Bausteine + 4 Layouts zerlegen (Spec-Skizzen: Modern = Akzentbalken volle Breite, Name weiß, Logo auf weißem Feld im Balken, Summe als Akzentfläche; Minimal = nur Haarlinie über Summe, Firmenname klein in Versalien; Kompakt = 9 pt, engere Zeilen). `Striped` = jede 2. Zeile Akzent 8 % Deckkraft; `Plain` = keine Linien.
- [ ] **Step 4:** Tests grün; zusätzlich `cargo test -p billings-core` grün und ein Sichtcheck: je Layout ein PNG/SVG unter `target/design-samples/` (ignored Test `write_design_samples`) erzeugen und ansehen.
- [ ] **Step 5:** Commit `feat(pdf): four invoice layouts with fonts, colors and table styles`.

### Task 3: Briefpapier-Konvertierung und Ablage

**Files:**
- Create: `crates/billings-core/src/letterhead.rs`, `crates/billings-core/src/services/design.rs`
- Modify: `Cargo.toml` (`hayro = "0.7"`, `hayro-svg = "0.7"`, `image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }`), `lib.rs`, `services/mod.rs` (`Core::design()`), `services/settings.rs` (`set_logo` bleibt; neu `clear_logo`)
- Test: `crates/billings-core/tests/letterhead.rs`, Fixtures `tests/fixtures/letterhead.pdf`, `letterhead-rgb.jpg`, `letterhead-cmyk.jpg`, `broken.pdf` (einmalig mit Python/PIL bzw. lopdf erzeugen und committen; Erzeugungsskript `tests/fixtures/make_fixtures.py` mit ablegen)

**Interfaces:**
- Produces:
  - `pub struct ConvertedAsset { pub bytes: Vec<u8>, pub format: &'static str }` und `pub fn convert_letterhead(source: &[u8], ext: &str) -> Result<ConvertedAsset>` in `letterhead.rs`: PDF → `hayro_svg::convert` der ersten Seite; anschließend Test-Render (Leerseite mit `image(svg)` als PDF/A-3b); scheitert das → PDF → PNG über `hayro::render` mit Skalierung 300/72; PNG/JPG → per `image` dekodieren, als RGB(A)-PNG neu kodieren.
  - `DesignService` (über `core.design()`): `set_letterhead(&self, slot: LetterheadSlot, source: &Path) -> Result<Settings>` (Limit 10 MB, Ablage `<data_dir>/assets/<sha256>.<format>`, setzt `AssetRef`, speichert), `clear_letterhead(&self, slot) -> Result<Settings>` (bei `First`: `show_header` und `show_footer` wieder `true`; Datei bleibt liegen), `pub(crate) fn load_asset(&self, r: &AssetRef) -> Option<Vec<u8>>`.
  - `SettingsService::clear_logo(&self) -> Result<Settings>` (setzt `logo_file = None`).
- [ ] **Step 1: Failing tests**:
  - `pdf_letterhead_converts_and_renders_pdfa`, `rgb_jpg_becomes_png`, `cmyk_jpg_becomes_rgb_png` (dekodiertes Ergebnis `ColorType::Rgb8|Rgba8`).
  - `broken_pdf_is_rejected_and_settings_unchanged`: Fehler Feld `"design.letterheadFirst"`, Meldung beginnt „Briefpapier konnte nicht übernommen werden“; `settings().get()` unverändert.
  - `too_large_file_is_rejected` (11 MB Zufallsdatei mit `.png`).
  - `same_file_twice_same_asset`: zweimal setzen → gleiche `sha256`, eine Datei.
  - `clearing_first_letterhead_restores_header_footer`.
  - `clear_logo_removes_logo`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** grün + Gesamtsuite.
- [ ] **Step 5:** Commit `feat(core): letterhead upload with PDF/A-safe conversion`.

### Task 4: Snapshot einfrieren und Briefpapier rendern

**Files:**
- Modify: `model/invoice.rs` (`InvoiceSnapshot.letterheads: Option<SnapshotLetterheads>`; `pub struct SnapshotLetterheads { pub first: Option<SnapshotLogo>, pub following: Option<SnapshotLogo> }`, serde default), `services/invoice.rs`, `services/issue.rs`, `pdf/mod.rs`, `pdf/invoice.typ`
- Test: `crates/billings-core/tests/pdf_design.rs`, `tests/invoice_issue.rs`

**Interfaces:**
- Consumes: `DesignService::load_asset` (Task 3), `InvoiceSnapshot.design` (Task 2).
- Produces: `pub(crate) fn attach_design(core: &Core, settings: &Settings, snap: &mut InvoiceSnapshot)` in `services/invoice.rs` – setzt `design` und `letterheads` aus den aktuellen Settings. Aufruf in `issue`/`finalize` (Stellen und Storno), in den Entwurfs-Zweigen von `preview_svg` und `preview_pdf`. Typst-Inputs `letterhead_first`, `letterhead_first_format`, `letterhead_following`, `letterhead_following_format` (aus `snap.letterheads`), Seitenhintergrund via `page(background: context …)` je Seitennummer.
- [ ] **Step 1: Failing tests**:
  - `issued_invoice_keeps_design_after_settings_change` (invoice_issue.rs): stellen mit Modern/Lato, danach Settings auf Minimal → `invoice.snapshot.design.layout == Modern`; `preview_svg(id)` enthält weiterhin Lato-Glyphen bzw. gleiches SVG wie direkt nach dem Stellen.
  - `old_snapshot_without_design_renders`: Snapshot-JSON ohne `design`/`letterheads` deserialisiert und rendert `Ok`.
  - `letterhead_pages`: 40 Positionen (≥ 2 Seiten), beide Briefpapiere mit unterschiedlicher Farbfläche → SVG Seite 1 enthält Bild 1, Seite 2 Bild 2; nur `first` gesetzt → beide Seiten Bild 1.
  - `issued_pdf_with_letterhead_is_pdfa_and_zugferd`: Stellen mit PDF-Briefpapier + ZUGFeRD → `Ok`, PDF enthält `factur-x.xml`.
  - `cancellation_freezes_current_design`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren. **Step 4:** grün + Gesamtsuite.
- [ ] **Step 5:** Erweitern: ignored Sample-Writer in `tests/zugferd.rs` schreibt zusätzlich `zugferd-designed.pdf` (Modern + PDF-Briefpapier-Fixture); `./scripts/validate-einvoice.sh` lokal ausführen → alle „gültig“.
- [ ] **Step 6:** Commit `feat(core): freeze design and letterhead in issued invoices`.

### Task 5: Design-Vorschau mit Beispielrechnung

**Files:**
- Modify: `services/design.rs`
- Test: `crates/billings-core/tests/design.rs`

**Interfaces:**
- Produces: `DesignService::preview(&self, design: &InvoiceDesign) -> Result<Vec<String>>` – SVG-Seiten einer Beispielrechnung: echte `settings.company`, Logo, Zahlungswege; fester Beispielkunde „Muster GmbH, Musterstraße 1, 50667 Köln“; Nummer „2026-0001“, Datum heute; 3 Positionen: „Beratung Softwarearchitektur“ 8 h × 180,00 € 19 % (mit Beschreibung „Workshop und Konzeptpapier“), „Entwicklung Schnittstelle“ 12 h × 180,00 € 19 %, „Beirat“ 1 Monat × 1.500,00 € 19 %; kein Entwurfs-Wasserzeichen; nutzt das übergebene (ungespeicherte) Design inkl. Briefpapier-Assets.
- [ ] **Step 1: Failing tests**: `preview_uses_unsaved_design` (Modern-Preview unterscheidet sich von Classic-Preview, Settings unverändert), `preview_has_no_draft_watermark` (SVG enthält kein „ENTWURF“), `preview_shows_company_name`.
- [ ] **Step 2–4:** FAIL → implementieren → grün.
- [ ] **Step 5:** Commit `feat(core): design preview with sample invoice`.

### Task 6: Tauri-Commands und API-Client

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands.rs`, `lib.rs`; `ui/src/lib/api/client.ts`, `tauri.ts`, `fake.ts`

**Interfaces:**
- Commands: `design_preview(design) -> Vec<String>`, `design_set_letterhead(slot, path) -> Settings`, `design_clear_letterhead(slot) -> Settings`, `settings_clear_logo() -> Settings`.
- Client (`BillingsApi`): `designPreview(design: InvoiceDesign): Promise<string[]>`, `designSetLetterhead(slot: LetterheadSlot, path: string): Promise<Settings>`, `designClearLetterhead(slot: LetterheadSlot): Promise<Settings>`, `settingsClearLogo(): Promise<Settings>`, `pickLetterheadFile(): Promise<string | null>` (Dialog-Filter pdf/png/jpg/jpeg).
- Fake: Vorschau liefert ein SVG mit `data-layout`/`data-accent`-Attributen aus dem Design (für UI-Tests); Letterhead setzt `AssetRef { sha256: "fake", format: "png" }`; `settingsSave` validiert Akzent wie Core.
- [ ] **Step 1:** Implementieren; `cargo build -p billings-desktop`, `pnpm --filter ui exec svelte-check` → 0 Fehler.
- [ ] **Step 2:** Commit `feat: expose design commands`.

### Task 7: Tab „Design“ in den Einstellungen

**Files:**
- Create: `ui/src/components/design/DesignPanel.svelte` (Layout zweispaltig, lädt/speichert, entprellte Vorschau 250 ms), `TemplatePicker.svelte` (4 Kacheln als RadioGroup, Thumbnail = kleine Vorschau-Seite 1 je Layout, einmal beim Öffnen geladen), `DesignControls.svelte` (Regler)
- Modify: `ui/src/routes/Settings.svelte` (Tab `design` „Design“ zwischen „Rechnung“ und „Daten“; Logo-Zeile aus „Rechnung“ entfernen; Speichern-Button auf dem Tab ausblenden)
- Test: `ui/src/routes/Design.test.ts`

**Interfaces:**
- Consumes: Client-Funktionen aus Task 6, generierte Typen aus Task 1.
- Regler: Akzentfarbe (Input type=color + Hex-Textfeld + 6 Vorschläge `#1e4078 #141414 #0f766e #b45309 #7c3aed #be123c`), Schrift (Select, Optionen in der jeweiligen Schrift beschriftet nicht nötig), Logo (wählen/entfernen, Position SegmentedControl Links/Mitte/Rechts, Höhe Slider 10–35 mm), Tabellenstil (SegmentedControl Linien/Gestreift/Schlicht), Schalter „Kopfbereich anzeigen“/„Fußzeile anzeigen“ (disabled + Beschreibung „Nur mit eigenem Briefpapier abschaltbar“), Briefpapier „Erste Seite“/„Folgeseiten“ (hochladen/entfernen). Hinweistext laut Global Constraints.
- Speichern: jede Änderung → `settingsSave` (entprellt 400 ms), Toast „Design gespeichert“; Fehler → Feldfehler am Regler.
- [ ] **Step 1: Failing tests** (`createFakeApi`, `#/settings`, Tab „Design“):
  - `choosing_modern_updates_preview_and_saves`: Kachel „Modern“ wählen → Vorschau-SVG `data-layout="modern"`, `settingsSave` mit `design.layout === "modern"`.
  - `accent_suggestion_applies`: Vorschlag `#0f766e` klicken → Vorschau `data-accent="#0f766e"`.
  - `invalid_hex_shows_field_error`: „#12“ tippen → Fehler sichtbar, kein Absturz.
  - `footer_switch_disabled_without_letterhead` und nach `designSetLetterhead("first", …)` aktiv.
  - `hint_text_visible`.
- [ ] **Step 2:** → FAIL. **Step 3:** implementieren (ui-sdk-Docs zu RadioGroup, SegmentedControl, Slider, Switch lesen). **Step 4:** `pnpm --filter ui test` + `svelte-check` grün.
- [ ] **Step 5:** Sichtprüfung im Browser-Pane mit Sample-API (`pnpm --filter ui dev`), Screenshot je Layout an Julian.
- [ ] **Step 6:** Commit `feat(ui): design tab with templates, controls and live preview`.

### Task 8: Abschluss

- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm --filter ui test`, `svelte-check`, `./scripts/validate-einvoice.sh` → alles grün.
- [ ] README: Abschnitt „Design & Briefpapier“ mit einem Screenshot des Design-Tabs; Roadmap-Eintrag abhaken.
- [ ] Commit `docs: invoice design in README`.
