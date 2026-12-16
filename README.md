<p align="center">
  <img src="docs/banner.svg" alt="Billings" width="100%">
</p>

<p align="center">
  <a href="https://github.com/juliankoehn/billings/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/juliankoehn/billings/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/juliankoehn/billings/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/juliankoehn/billings?color=141414&labelColor=FFCC00&label=Release"></a>
  <img alt="Plattformen" src="https://img.shields.io/badge/Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-141414?labelColor=FFCC00&label=Desktop">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-141414?labelColor=FFCC00">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Core-141414?labelColor=FFCC00">
  <img alt="Svelte 5" src="https://img.shields.io/badge/Svelte-5-141414?labelColor=FFCC00">
</p>

<p align="center">
  <b>Kein Abo. Keine Cloud. Keine Ausreden.</b><br>
  Billings schreibt deine Rechnungen lokal, rechnet auf den Cent genau und sperrt jede gestellte Rechnung wie ein Einschreiben.
</p>

---

<p align="center">
  <img src="docs/screenshots/invoices.png" alt="Rechnungsübersicht mit offenen, überfälligen und bezahlten Beträgen" width="100%">
</p>

## Warum Billings?

Weil die alte Rechnungssoftware plötzlich Abo und Cloud wollte. Billings ist der Gegenentwurf: eine schnelle Desktop-App, deren Daten in **einer SQLite-Datei auf deinem Rechner** liegen. Gebaut für deutsche Freiberufler und kleine Firmen, die Rechnungen schreiben wollen, statt Software zu verwalten.

| | |
|---|---|
| 💶 **Geld zuerst** | Offene, überfällige und bezahlte Beträge auf einen Blick. Überfälliges bleibt rot, bis es bezahlt ist. |
| 🔒 **Gestellt ist gestellt** | Mit „Rechnung stellen“ bekommt sie ihre Nummer, wird als PDF/A-3 archiviert und gesperrt. Korrekturen nur per Storno – GoBD-konform. |
| 📁 **Projekte mit Budget** | Rechnungen und Zeit je Auftrag bündeln, auch nachträglich zuordnen. Budget in Euro und Stunden, Laufzeit, Leistungen mit eigenem Stundensatz aus dem Produktkatalog. |
| ⏱️ **Zeit erfassen und abrechnen** | Einträge oder Timer in der Kopfzeile, abrechenbar oder nicht. „Stunden abrechnen“ macht daraus Positionen im gewählten Takt – auf Wunsch mit Stundennachweis als eigener Seite. Keine Stunde wird doppelt abgerechnet. |
| 📝 **Angebote und Auftragsbestätigungen** | Angebote mit eigenem Nummernkreis, Gültigkeit, Überschriften und optionalen Positionen – im selben Design wie die Rechnung. Nach der Zusage eine Auftragsbestätigung mit eigener Nummer, dann mit einem Klick die Rechnung – oder in Teilen nach Positionen und Mengen, mit Abrechnungsstand und markierten Mehrmengen. Alternativ Abschläge nach Zahlungsplan und eine Schlussrechnung, die bezahlte Abschläge samt Umsatzsteuer abzieht (§ 14 Abs. 5 UStG), als gültige E-Rechnung. |
| 📊 **Auswertung** | Umsatz je Zeitraum nach Rechnungsdatum oder Zahlungseingang, gefiltert nach Leistung, Kunde und Projekt. Gruppiert nach Leistung, Kunde oder Monat, mit allen Buchungen – Stornos und Abschläge sauber verrechnet. Export als CSV oder JSON, Druck als PDF. |
| 🔁 **Monatsrechnung in 3 Klicks** | Duplizieren schiebt den Leistungszeitraum automatisch einen Monat weiter. |
| 🧾 **Steuer korrekt** | Steuersatz je Position, Rundung je Satz nach EN 16931. Regelbesteuerung, §19-Kleinunternehmer, Reverse Charge und Drittland mit passenden Hinweisen. |
| 📨 **E-Rechnung inklusive** | Jedes PDF trägt ZUGFeRD (EN 16931) in sich, für Behörden gibt es XRechnung 3.0 – geprüft mit dem offiziellen KoSIT-Validator. |
| 📱 **Zahlen per Scan** | GiroCode (EPC-QR) und PayPal-QR direkt auf der Rechnung – Betrag, IBAN und Verwendungszweck sind vorausgefüllt. |
| 🔄 **Aktualisiert sich selbst** | Signierte Updates über GitHub Releases. In Containern und Kubernetes bleibt der Updater aus. |

## Ein Blick hinein

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/editor.png" alt="Rechnungseditor mit Produkten, Summen und Zahlungswegen"></td>
    <td width="50%"><img src="docs/screenshots/customer.png" alt="Kunden-Dashboard mit Kennzahlen und Rechnungen"></td>
  </tr>
  <tr>
    <td><b>Rechnungseditor</b><br>Produkte per Klick, deutsche Zahleneingabe (<code>1,5</code>, <code>1.234,50</code>), Autosave und Live-Vorschau.</td>
    <td><b>Kunden-Dashboard</b><br>Offen, überfällig, Umsatz im Jahr – und „Letzte duplizieren“ für die Monatsrechnung.</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/invoice-pdf.png" alt="Rechnung als PDF nach DIN 5008 mit GiroCode und PayPal-QR"></td>
    <td><img src="docs/screenshots/products.png" alt="Produkte mit festen Preisen und Steuersätzen"></td>
  </tr>
  <tr>
    <td><b>Das PDF</b><br>DIN 5008 Form B für Fensterumschläge, PDF/A-3b, alle Pflichtangaben nach §14 UStG.</td>
    <td><b>Produkte</b><br>Stundensatz, Beirat, Hosting: einmal anlegen, mit festem Preis und Steuersatz.</td>
  </tr>
</table>

### Dein Briefpapier

<img src="docs/screenshots/invoice-designs.png" alt="Vier Rechnungsvorlagen: Klassisch, Modern, Minimal und Kompakt">

Vier Vorlagen – **Klassisch**, **Modern**, **Minimal**, **Kompakt** – mit Akzentfarbe, fünf eingebetteten Schriften, Logo-Position und -Größe und drei Tabellenstilen. Eigenes Briefpapier (PDF, PNG oder JPG) liegt hinter der Rechnung; Kopf und Fuß lassen sich dann ausblenden. Alles mit Live-Vorschau unter *Einstellungen → Design*. Gestellte Rechnungen behalten ihr Aussehen.

## Funktionen

- **Rechnungen**: Entwurf → gestellt → bezahlt (mit Zahlungsdatum) · Storno mit eigener Nummer, beide Dokumente verknüpft · lückenloser, frei formatierbarer Nummernkreis (`{YYYY}-{NNNN}`, optional jährlicher Neustart)
- **Firmen und Kontakte**: Firmen mit beliebig vielen Kontakten, Privatkontakte als eigene Empfänger · Ansprechpartner („z. Hd.“) je Rechnung und Angebot · automatische Kundennummern (`K-{NNNN}`) · eigenes Zahlungsziel, eigene Zahlungswege, Leitweg-ID für Behörden: [docs/contacts.md](docs/contacts.md)
- **Mini-CRM**: Status (konfigurierbar, Automatik nach erster Rechnung) und Tags für Firmen und Kontakte · Aktivitäten (Anruf, Termin, Aufgabe …) mit Fälligkeit, Erinnerung und eigenen Feldern · Detailseiten im Pipedrive-Aufbau mit Inline-Bearbeitung, Fokus und Verlauf (erledigte Aktivitäten, Rechnungen, Angebote, Änderungen) · Listenfilter und gespeicherte Ansichten · mehrere Ansprechpersonen je Projekt: [docs/crm.md](docs/crm.md)
- **E-Rechnung**: ZUGFeRD/Factur-X im Profil EN 16931, eingebettet in jedes PDF/A-3 (abschaltbar) · XRechnung 3.0 pro Empfänger mit Leitweg-ID, zusätzlich als XML archiviert · jede Pipeline prüft mit KoSIT-Validator und Mustang (`scripts/validate-einvoice.sh`)
- **Design**: vier Vorlagen, Farbe, Schrift, Logo, Tabellenstil · eigenes Briefpapier für Seite 1 und Folgeseiten, PDF wird beim Hochladen PDF/A-tauglich umgewandelt · Design und Briefpapier werden beim Stellen eingefroren
- **Zahlungswege**: beliebig viele Bankkonten und PayPal · pro Weg „standardmäßig auf der Rechnung“ · pro Firma, Kontakt und Rechnung übersteuerbar
- **Sicherheit der Daten**: tägliche Backups der Datenbank (14 Tage) · PDFs werden vor dem Festschreiben auf die Platte synchronisiert · Snapshot jeder Rechnung inkl. Logo – spätere Änderungen an Empfänger oder eigener Firma ändern nichts mehr
- **Bedienung**: eigene Fensterleiste, Tastatur-freundlich, ruhige Übergänge (respektiert „Bewegung reduzieren“)

## Installation

Lade die passende Datei aus dem [neuesten Release](https://github.com/juliankoehn/billings/releases/latest):

| System | Paket |
|---|---|
| Linux | `.AppImage` oder `.deb` |
| macOS (Apple Silicon & Intel) | `.dmg` |
| Windows | `.msi` oder `-setup.exe` |

Danach hält sich Billings selbst aktuell. Wer das nicht möchte: `BILLINGS_NO_UPDATE=1` setzen.

## Entwicklung

```bash
pnpm install
pnpm dev                    # Desktop-App mit Hot Reload
cargo test --workspace      # Fachlogik, PDF, Nummernkreis, Storno …
pnpm --filter ui test       # Oberfläche
```

Unter Linux werden die WebKitGTK-Pakete benötigt (`libwebkit2gtk-4.1-dev`, `librsvg2-dev`, …), siehe [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

```
crates/billings-core   Fachlogik: Berechnung, Nummernkreis, SQLite, PDF (Typst), GiroCode
apps/desktop           Tauri-Hülle: übersetzt nur Befehle in Core-Aufrufe
ui                     Svelte 5 + ui-sdk, eine Oberfläche für Desktop und (später) Web
```

Die Fachlogik kennt weder Tauri noch HTTP. Dieselbe Service-API trägt später auch eine Web-Variante und einen MCP-Server, damit sich Billings von Claude & Co. bedienen lässt.

## Releases

Commits folgen [Conventional Commits](https://www.conventionalcommits.org/). [Release Please](https://github.com/googleapis/release-please) pflegt einen Release-PR; nach dem Merge baut die Pipeline Linux-, macOS- und Windows-Pakete, signiert sie und veröffentlicht `latest.json` für den Updater. Dependabot hält Abhängigkeiten aktuell, Patch- und Minor-Updates werden nach grüner CI automatisch gemergt.

Repository-Secrets: `TAURI_SIGNING_PRIVATE_KEY`, optional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` und `RELEASE_PLEASE_TOKEN` (damit die CI auch auf Release-PRs läuft).

## Fahrplan

- [x] E-Rechnung: ZUGFeRD (EN 16931) im PDF/A-3 und XRechnung 3.0
- [x] Rechnungsdesign: Vorlagen, Branding und eigenes Briefpapier
- [x] Projekte mit Budget, Zeiterfassung und Stundennachweis
- [ ] E-Rechnungen empfangen und lesen
- [x] Angebote und Auftragsbestätigungen
- [x] Teilabrechnung von Angeboten nach Positionen und Mengen
- [x] Abschlags- und Schlussrechnungen aus Angeboten
- [x] Auswertung mit Filtern, CSV/JSON-Export und Druck
- [x] Adressbuch-Anbindung (macOS Kontakte), weitere Adapter dokumentiert: [docs/contacts.md](docs/contacts.md)
- [x] iCloud-/CardDAV-Adressbuch als Kontaktquelle (Einstellungen › Integrationen): [docs/contacts.md](docs/contacts.md#carddav-icloud-und-andere)
- [x] Firmen und Kontakte mit Ansprechpartnern auf Rechnungen und Angeboten: [docs/contacts.md](docs/contacts.md)
- [x] Eigene Felder für Firmen, Kontakte, Artikel, Projekte, Angebote, Rechnungen und Aktivitäten mit Listenspalten, Filtern und Platzhaltern: [docs/custom-fields.md](docs/custom-fields.md)
- [x] Mini-CRM: Status, Tags, Verlauf, Aktivitäten, gespeicherte Ansichten, Projekt-Ansprechpersonen: [docs/crm.md](docs/crm.md)
- [ ] Mahnwesen und Gutschriften als weitere Vorgänge
- [ ] Wiederkehrende Rechnungen als automatische Entwürfe
- [ ] Sync zwischen Rechnern über S3-kompatiblen Speicher
- [ ] Web-Variante und MCP-Server

---

<p align="center"><sub>Gebaut mit Rust, Tauri, Typst und Svelte. Screenshots und PDF zeigen Beispieldaten.</sub></p>
