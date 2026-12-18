# Einstellungen: Navigation links und Datenmodell wie Twenty – Design

Stand: 2026-12-18. Reiner Umbau der Oberfläche; Fachlogik bleibt, bis auf eine kleine Core-Liste der Systemfelder.

## Absicht

Die Einstellungen sind mit elf Reitern unübersichtlich, und im Datenmodell hängen Status, Tags und Verlauf unter der Feldliste. Vorbild: Twenty, HubSpot, Linear.

## Entscheidungen (vom Nutzer bestätigt)

### Navigation links

Zweispaltig: links eine gruppierte Button-Navigation, rechts der Inhalt.

| Gruppe | Einträge (Route `#/settings/<id>`) |
|---|---|
| Allgemein | Unternehmen (`company`), Zahlung (`payment`), Steuer (`tax`) |
| Dokumente | Rechnungen (`invoice`), Angebote (`offers`), Nummernkreise (`numbers`), Design (`design`) |
| CRM | Datenmodell (`datamodel`), Tags (`tags`) |
| System | Daten (`data`), Integrationen (`integrations`), Info (`info`) |

- `#/settings` ohne Teil → `company`. Bestehende Tab-IDs bleiben als Routen gültig.
- Aktiver Eintrag mit `aria-current="page"`; Navigation als `<nav aria-label="Einstellungen">`.
- Schmale Fenster (< 760 px): Navigation wird zu einer Auswahlliste über dem Inhalt.
- Ungespeicherte Änderungen: Verhalten wie heute beim Reiterwechsel (das bestehende Speichern-Muster der Seiten beibehalten).

### Datenmodell

- **Übersicht** `#/settings/datamodel`: Tabelle der Modelle Firma, Kontakt, Notiz, Projekt, Angebot, Rechnung, Artikel mit Spalten Name, Felder (Anzahl eigene aktive), Art („Standard“). Zeile ist Link.
- **Modellseite** `#/settings/datamodel/<model>`: Kopf mit Zurück-Link „Datenmodell“, Name, rechts Buttons **„+ Feld hinzufügen“** (primär) und „Verlauf“.
  - Feldtabelle: Name, Typ, Pflicht, Auf Dokumenten, Herkunft (System/Eigen). Systemfelder aus dem Core (`custom_system_fields(model)`) gesperrt (Schloss-Symbol, nicht klickbar) – außer **Status** bei Firma/Kontakt: Typ „Auswahl“, Herkunft System, klickbar.
  - Archivierte eigene Felder: eingeklappter Abschnitt „Archiviert (n)“ am Ende, mit Wiederherstellen/Endgültig löschen wie heute.
  - Reihenfolge eigener Felder: wie heute (hoch/runter), in der Tabelle.
- **Feldseite** `#/settings/datamodel/<model>/<fieldId>` bzw. `…/new`: alle heutigen Feld-Einstellungen (Name, Schlüssel, Typ, Optionen, Pflicht, auf Dokumenten, Typänderung mit Vorschau, Archivieren). Speichern/Abbrechen kehren zur Modellseite zurück.
- **Statusseite** `#/settings/datamodel/<company|person>/status`: der heutige Status-Editor (Werte, Farbe, Reihenfolge, Archivieren, Löschen, „Nach erster Rechnung“).
- **Verlauf**: Seitenleiste (Sheet/Drawer) rechts auf der Modellseite, Inhalt wie heute, gefiltert auf das Modell.
- **Tags** `#/settings/tags`: der heutige Tag-Editor als eigene Seite.

### Core

- `CustomFieldService::system_fields(model) -> Vec<SystemField { key, label, field_type, required }>` mit den festen Feldern je Modell (Firma: Name, Kundennummer, Straße, PLZ, Ort, Land, E-Mail, Telefon, USt-IdNr., Leitweg-ID, Steuermodus, Zahlungsziel, E-Rechnungsformat, Status; Kontakt: Vorname, Nachname, Firma, Position, E-Mail, Telefon, Mobil, Adresse…, Status; Notiz: Titel, Text, Datum; Projekt, Angebot, Rechnung, Artikel: ihre festen Eingabefelder). Nur Anzeige-Metadaten.

## Nicht-Ziele

- Keine Änderung an Feldlogik, Status- oder Tag-Regeln.
- Keine Suche in den Einstellungen.

## Dem Umsetzer überlassen

Komponentenschnitt, Icons, genaue Abstände; vorhandene ui-sdk-Bausteine nutzen (Tabelle, Sheet, Select).
