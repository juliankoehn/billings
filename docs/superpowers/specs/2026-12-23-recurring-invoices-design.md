# Wiederkehrende Rechnungen und Zeitraum-Variablen

Status: Entwurf, wartet auf Freigabe.

## Ziel
Gleichbleibende Rechnungen (z. B. monatlich) sollen ohne Handarbeit als Entwurf bereitliegen,
mit passendem Leistungszeitraum in den Texten.

## Nicht-Ziele
- Die App stellt und versendet nie selbst.
- Vorlagen rechnen keine Zeiteinträge ab und haben keine eigenen Felder (der Entwurf bekommt die Vorgaben).
- Keine PDF-Vorschau im Vorlagen-Editor; geprüft wird der erzeugte Entwurf.
- Keine Intervalle außer monatlich, quartalsweise, halbjährlich, jährlich.

## Ansätze
- **A: Serie aus einer gestellten Rechnung.** Wenig Oberfläche, aber Änderungen nur über eine neue Rechnung.
- **B: Eigene Vorlagen mit Editor (gewählt).** Frei anleg- und änderbar, dafür mehr Aufwand.

## Vorlage
Name, Empfänger, Ansprechpartner, Projekt, Positionen, Einleitungs- und Schlusstext, Zahlungsziel,
Zahlungsarten, Käufer- und Bestellreferenz, Intervall, nächstes Erzeugungsdatum, optionales Enddatum,
aktiv/pausiert, Leistungszeitraum: **vorheriger** (Vorgabe), laufender oder kommender Zeitraum.

Der Zeitraum ist der volle Kalendermonat / das Quartal / Halbjahr / Jahr relativ zum Erzeugungsdatum.

## Oberfläche
- Rechnungen → „Wiederkehrend“: Liste (Name, Kunde, Intervall, nächstes Datum, Betrag, Status),
  „Neue Vorlage“, Editor, Pausieren, Löschen (erzeugte Rechnungen bleiben).
- In jeder normalen Rechnung „Als Vorlage übernehmen“ *(meine Festlegung)*.

## Erzeugen
- Beim App-Start und beim Öffnen der Liste: je fälliger Termin ein Entwurf, auch verpasste Termine.
  Rechnungsdatum = heute, Zeitraum = der des Termins. Hinweis „N Entwürfe angelegt“.
- Entwurf und Weiterrücken des Datums in einer Transaktion, damit nichts doppelt entsteht.
  Ein gelöschter Entwurf kommt nicht wieder.
- Termin am Monatsletzten bleibt erhalten (31.01. → 28.02. → 31.03.).
- Geschlossenes Projekt: Entwurf ohne Projekt. Unbrauchbarer Empfänger: kein Entwurf,
  Datum bleibt, die Liste zeigt den Grund.

## Variablen
| Variable | Beispiel |
|---|---|
| `{Leistungszeitraum}` | 01.01.2027 – 31.01.2027 (bei Leistungsdatum: das Datum) |
| `{Monat}` | Januar 2027 |
| `{Quartal}` | Q1 2027 |
| `{Jahr}` | 2027 |

- Aus dem Leistungszeitraum (Beginn) der Rechnung, nicht aus dem heutigen Datum.
- In Einleitungs-, Schlusstext sowie Titel und Beschreibung der Positionen, in jeder Rechnung.
- Im Entwurf bleiben sie als Platzhalter stehen; Vorschau, PDF, E-Rechnung und Snapshot zeigen den Wert.
- Angebote kennen sie nicht.

## Technik
- Logik in `billings-core` (`services/recurring.rs`, Platzhalter in `custom_text.rs`),
  Migration `018_recurring_invoices.sql`, Tauri-Commands übersetzen nur.
