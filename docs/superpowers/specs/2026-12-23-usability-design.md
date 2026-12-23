# Usability: Mailkonten, Projektansicht, Projekt aus Angebot

Status: freigegeben am 23.12.2026.

## 1. Eigenes Mailkonto für Angebote
- `MailSettings.offerAccount` (je Rechner). Leer = „wie Rechnungen“; `account` gilt für Rechnungen.
- Migration `017_mail_offer_account.sql`. Ohne Mailprogramm werden beide Konten verworfen.
- Einstellungen: zweite Auswahl „Konto für Angebote“, nur bei Programmen mit Kontenwahl.

## 2. Projekte filtern und sortieren
- Filter Kunde („Alle Kunden“) und Status (Aktiv = Vorgabe, Abgeschlossen, Alle); ersetzt den Schalter.
- „Sortieren nach“: Budgetauslastung (Vorgabe, absteigend), Name, Kunde, Enddatum (ohne Ende zuletzt), offener Betrag (absteigend).
- Reine Ansicht: Funktionen in `ui/src/lib/projects.ts`. Die Kennzahlen oben bleiben ungefiltert.

## 3. Neues Projekt aus dem Angebot
- Knopf „Neues Projekt“ im Angebotseditor (nur bearbeitbare Angebote mit Kunde).
- Vorhandener `ProjectDialog`, Kunde vorbelegt; das neue Projekt wird ausgewählt und mit dem Angebot gespeichert.

## Ansätze
Verworfen: Filtern und Sortieren im Core (keine Fachregel, die Liste liegt vollständig im Frontend);
Projekt anlegen aus der Angebotsliste (dort fehlt das Angebot, dem es zugeordnet würde).
