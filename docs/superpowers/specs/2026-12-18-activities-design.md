# Aktivitäten statt Notizen, Detailseiten im Pipedrive-Aufbau – Design

Stand: 2026-12-18. Vom Nutzer freigegeben („Ja, so bauen“). Vorbild: Pipedrive.

## Absicht

Das CRM soll nach vorn zeigen: Was steht an, was ist überfällig, was wurde mit wem gemacht. Notizen sind dafür zu passiv. Sie fallen komplett weg und werden zu **Aktivitäten** (Anruf, Termin, Aufgabe, E-Mail, Frist) mit Fälligkeit und Erledigt-Haken. Die Detailseiten von Firma und Kontakt bekommen den Pipedrive-Aufbau: links Karten mit direkt bearbeitbaren Feldern, rechts Planen, Fokus und Verlauf.

## Ziele

- Aktivitäten anlegen, planen, abhaken, verschieben, löschen; verknüpft mit Firmen, Kontakten, Projekten.
- Konfigurierbare Aktivitätstypen.
- Liste „Aktivitäten“ mit Zeitfiltern, Abhaken in der Liste.
- Erinnerung per Desktop-Benachrichtigung, Zähler überfälliger Aktivitäten in der Navigation.
- Notizen restlos entfernt (Tabellen, Service, Befehle, UI, Doku), Daten verlustfrei überführt.
- Detailseiten Firma/Kontakt im Pipedrive-Aufbau mit Inline-Bearbeitung.

## Nicht-Ziele

- Kalenderansicht, Kalender-Sync (CalDAV), wiederkehrende Aktivitäten, Zuständige/Benutzer, E-Mail-Versand aus der Aktivität.
- Erinnerungen, wenn die App geschlossen ist.

## Anti-Ziele

- Notiz-Daten gehen verloren.
- Inline-Bearbeitung überschreibt gleichzeitige Änderungen anderer Felder.

## Ansätze

- **A – Notizen in Aktivitäten umbauen (gewählt):** neue Tabellen, Migration kopiert Notizen als erledigte Aktivitäten vom Typ „Notiz“, Notiz-Tabellen werden entfernt. Eine Entität, ein Verlauf.
- B – Aktivitäten neben Notizen: vom Nutzer verworfen („Notizen komplett raus“).
- C – Notizen-Tabelle umbenennen und Felder ergänzen: spart Migrationsarbeit, hinterlässt aber `notes`-Namen in Schema und Code; verworfen.

## Datenmodell (Migration 014)

- `activity_types(id, name, icon, color, position, archived_at, system_key)` – Vorgaben mit `system_key`: `call` Anruf (phone), `meeting` Termin (calendar), `task` Aufgabe (check-square), `email` E-Mail (mail), `deadline` Frist (flag), `note` Notiz (sticky-note). `note` ist archiviert, wenn keine (nicht gelöschten) Notizen existierten; sonst aktiv und vom Nutzer archivierbar. Archivierte Typen sind nicht neu wählbar, bestehende Aktivitäten behalten ihn.
- `activities(id, type_id, subject, description, due_date TEXT (YYYY-MM-DD), due_time TEXT NULL (HH:MM), duration_minutes INTEGER NULL, done_at TEXT NULL, remind_offset_minutes INTEGER NULL, reminded_at TEXT NULL, created_at, updated_at, deleted_at)`.
  - `remind_offset_minutes`: NULL = keine Erinnerung; 0 = zur Fälligkeit; sonst Minuten vorher. Ohne Uhrzeit gilt 09:00 lokale Zeit als Fälligkeitszeitpunkt.
  - Fälligkeit Pflicht; leerer Betreff → Typname.
- `activity_links(activity_id, entity ('customer'|'project'), entity_id)` wie `note_links`.
- `activities_x(activity_id …)` Begleittabelle für eigene Felder; Custom-Model `activity` ersetzt `note`.
- Migration: jede Notiz → Aktivität Typ `note`, `subject` = Titel (leer → erste Zeile des Texts, max. 80 Zeichen, sonst „Notiz“), `description` = Text, `due_date`/`due_time` aus `noted_at`, `done_at` = `noted_at`, gleiche `id`, Links übernommen. `notes_x` → `activities_x` (Tabelle umbenennen, Spalte `note_id` → `activity_id`); Felddefinitionen, Revisionen, gespeicherte Ansichten und Listeneinstellungen von `note`/`notes` auf `activity`/`activities`. Änderungsprotokoll bleibt. Danach `notes`, `note_links` gelöscht.

## Core

- `ActivityService`: `list(filter)`, `get`, `create`, `update`, `set_done(id, done)`, `reschedule(id, due_date, due_time)`, `delete` (weich), `counts(now) -> { overdue, today }`, `due_reminders(now) -> { reminders, skipped_stale }` (nur Erinnerungszeitpunkte der letzten 24 h; ältere werden in derselben Runde still als erinnert vermerkt und gezählt), `mark_reminded(id)`. Zeitfilter, Typ und Verknüpfung filtert SQL; Verknüpfungen und eigene Werte werden nur für die Treffer geladen.
  - Filter: `bucket` (`overdue` = offen und Fälligkeitszeitpunkt < jetzt; `today`; `week` = heute bis +6 Tage, offen; `planned` = alle offenen; `done`), `type_ids`, `entity` (Firma inkl. ihrer Kontakte, Kontakt, Projekt), `query`. Sortierung: offene aufsteigend nach Fälligkeit, erledigte absteigend nach `done_at`.
  - Änderung von Fälligkeit oder Offset setzt `reminded_at` zurück.
  - „Jetzt“ wird übergeben (testbar).
- `ActivityTypeService`: list, create, update (Name/Icon/Farbe/Reihenfolge), archive/restore; Löschen nur unbenutzt.
- Zeitleiste: Notizen-Teil ersetzt durch erledigte Aktivitäten; `focus(entity)` liefert offene Aktivitäten (überfällige zuerst, dann nach Fälligkeit). Firma umfasst Aktivitäten ihrer Kontakte.
- **Inline-Bearbeitung:** `CustomerService::update_field(id, key, value) -> Customer` für ein System- oder eigenes Feld; validiert wie `update`, schreibt nur dieses Feld (Adresse = Gruppe Straße/PLZ/Ort/Land), protokolliert mit Quelle manual. Adressbuch-gesperrte Felder abgelehnt.
- **Übersicht-Kennzahlen:** `CustomerService::summary(id) -> { revenue_year, open_amount, last_invoice, open_offers }` (Firma inkl. Kontakte als Empfänger).
- Systemfeld-Metadaten für Modell `activity`.

## Desktop (Tauri)

- Befehle für alles oben. `tauri-plugin-notification`, Recht nur `notification:default`.
- Erinnerungen: UI fragt jede Minute `activities_due_reminders`, zeigt je Aktivität eine Benachrichtigung („Anruf: Rückruf Müller – 14:00“), ruft `mark_reminded` – auch wenn die Anzeige scheitert; bei `skipped_stale > 0` eine Sammelmeldung „N verpasste Erinnerungen“.

## UI

- **Menü CRM:** Firmen, Kontakte, Aktivitäten. Zähler-Badge überfälliger Aktivitäten am Menü „CRM“ und am Eintrag (ab 1, aktualisiert bei Änderungen und minütlich).
- **Liste** `#/activities`: Segment Überfällig | Heute | Diese Woche | Geplant | Erledigt (Standard Heute; ist Heute leer und Überfällig nicht, dann Überfällig), Typ-Filter, Suche, Spalten/gespeicherte Ansichten wie andere Listen. Zeile: Haken, Typ-Symbol, Betreff, Fälligkeit (überfällig rot), Firma/Kontakt/Projekt. „+ Aktivität“ öffnet Dialog.
- **Dialog:** Typ als Symbol-Leiste, Betreff, Datum, Uhrzeit, Dauer, Erinnerung (Keine, Zur Fälligkeit, 15 Min., 1 Std., 1 Tag vorher), Beschreibung, Verknüpfungen (aus Kontext vorbelegt), eigene Felder, Erledigt. Nach Abhaken mit Firma/Kontakt: Toast „Folgeaktivität planen?“ mit Knopf.
- **Detailseite Firma/Kontakt (Pipedrive):**
  - Kopf: Zurück, Name, Status-Pill, Tags (+), rechts „Neue Rechnung“, „Neues Angebot“, Menü ⋯ (Bearbeiten-Dialog als Fallback, Im Adressbuch öffnen, Löschen).
  - Links (≈ 22rem, sticky): aufklappbare Karten, Zustand gemerkt: **Details** (Inline-Bearbeitung: Klick → Eingabe, Enter/Blur speichert über `update_field`, Esc verwirft, Fehler am Feld; gesperrte Felder mit Schloss „Aus dem Adressbuch“), **Kontakte** bzw. **Firma** (+), **Projekte**, **Übersicht**.
  - Rechts: „Aktivität planen“ (Kurzform Typ/Betreff/Datum, „Mehr“ öffnet Dialog), **Fokus** (offene, überfällige rot, abhaken), **Verlauf** mit Chips Alle | Aktivitäten | Rechnungen | Angebote | Änderungen.
  - Reiter entfallen.
- **Projekt-Detail:** Aktivität planen und Fokus.
- **Einstellungen › CRM:** „Aktivitätstypen“. Datenmodell: „Aktivität“ statt „Notiz“.
- Notiz-Seiten, -Komponenten, -API und -Doku entfernt; `#/notes…` leitet auf `#/activities` um.

## Dem Umsetzer überlassen

Symbolbibliothek (vorhandene), Abstände, Komponentenschnitt, Abfrageform der Kennzahlen.
