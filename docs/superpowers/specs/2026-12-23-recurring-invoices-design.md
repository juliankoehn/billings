# Wiederkehrende Rechnungen und Zeitraum-Variablen

Status: freigegeben am 23.12.2026.
Schließt juliankoehn/billings#25.

## Ziel
Gleichbleibende Rechnungen (z. B. monatlich) sollen ohne Handarbeit als Entwurf bereitliegen,
mit passendem Leistungszeitraum in den Texten.

## Nicht-Ziele
- Die App stellt und versendet aktuell nicht selbst.
- später soll es einen Daemon geben, der in der Taskbar lebt und wiederkehrende Rechungen überwacht sowie Zeiterfassung und anderes erlaubt. Nicht Teil dieses Subprojektes
- Vorlagen rechnen keine Zeiteinträge ab und haben keine eigenen Felder (der Entwurf bekommt die Vorgaben).
- Keine PDF-Vorschau im Vorlagen-Editor; geprüft wird der erzeugte Entwurf.
- Keine Intervalle unter einem Monat (keine wöchentlichen Rechnungen).

## Ansätze
- **A: Serie aus einer gestellten Rechnung.** Wenig Oberfläche, aber Änderungen nur über eine neue Rechnung.
- **B: Eigene Vorlagen mit Editor (gewählt).** Frei anleg- und änderbar, dafür mehr Aufwand.

## Vorlage
Name, Empfänger, Ansprechpartner, Projekt, Positionen, Einleitungs- und Schlusstext, Zahlungsziel,
Zahlungsarten, Käufer- und Bestellreferenz, Intervall (**alle N Monate** oder Jahre; Vorgabe 1 Monat),
Tag (**Tag im Monat** oder **Monatsletzter**), nächstes Erzeugungsdatum, optionales Enddatum,
aktiv/pausiert, Leistungszeitraum: **vorheriger** (Vorgabe), laufender oder kommender Zeitraum.

Der Zeitraum umfasst so viele volle Monate wie das Intervall: vorheriger = endet vor dem Monat des
Termins, laufender = beginnt mit ihm, kommender = beginnt im Folgemonat.

## Oberfläche
- Rechnungen → „Wiederkehrend“: Liste (Name, Kunde, Intervall, nächstes Datum, Betrag, Status),
  „Neue Vorlage“, Editor, Pausieren, Löschen (erzeugte Rechnungen bleiben).
- In jeder normalen Rechnung „Als Vorlage übernehmen“ *(meine Festlegung)*.
- Rechnungsliste: erzeugte, noch nicht gestellte Entwürfe sind als **„Fällig“** markiert. Stellen,
  PDF (Druck) und Mail laufen wie bei jeder Rechnung.

## Erzeugen
- Beim App-Start und beim Öffnen der Liste: je fälliger Termin ein Entwurf, auch verpasste Termine.
  Rechnungsdatum = heute, Zeitraum = der des Termins. Hinweis „N Entwürfe angelegt“.
- Entwurf und Weiterrücken des Datums in einer Transaktion, damit nichts doppelt entsteht.
  Ein gelöschter Entwurf kommt nicht wieder.
- Ein Tag, den es im Monat nicht gibt, wird zum Monatsletzten; der gewählte Tag bleibt erhalten
  (31.01. → 28.02. → 31.03.).
- Geschlossenes Projekt: Entwurf ohne Projekt. Unbrauchbarer Empfänger: kein Entwurf,
  Datum bleibt, die Liste zeigt den Grund.

## Variablen
| Variable | Beispiel |
|---|---|
| `{Leistungszeitraum}` | 01.01.2027 – 31.01.2027 (bei Leistungsdatum: das Datum) |
| `{Monat}` | Januar 2027 |
| `{Quartal}` | Q1 2027 |
| `{Jahr}` | 2027 |
| `{letzter Monat}` | 1.-31. Dezember 2025 |

- Aus dem Leistungszeitraum (Beginn) der Rechnung, nicht aus dem heutigen Datum.
- Ausnahme `{letzter Monat}`: der volle Monat vor dem **Rechnungsdatum**, ausgeschrieben als
  „1.–31. Dezember 2025“ *(meine Festlegung zum Bezugsdatum)*.
- In Einleitungs-, Schlusstext sowie Titel und Beschreibung der Positionen, in jeder Rechnung.
- Im Entwurf bleiben sie als Platzhalter stehen; Vorschau, PDF, E-Rechnung und Snapshot zeigen den Wert.
- Angebote kennen sie nicht.

## Technik
- Das Erzeugen ist eine Core-Funktion ohne Bezug zur Oberfläche, damit ein späterer Daemon sie
  aufrufen kann.
- Logik in `billings-core` (`services/recurring.rs`, Platzhalter in `custom_text.rs`),
  Migration `018_recurring_invoices.sql` (Vorlagen; `invoices.recurring_id` für die Markierung), Tauri-Commands übersetzen nur.
