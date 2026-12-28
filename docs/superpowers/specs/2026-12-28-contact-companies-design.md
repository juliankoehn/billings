# Kontakte bei mehreren Firmen

**Anlass:** Dieselbe Person arbeitet für mehrere Firmen, je mit anderer Position, und muss bei jeder als Ansprechpartner auf Rechnungen stehen können. Löst die Festlegung „ein Kontakt gehört zu höchstens einer Firma“ aus [2026-12-17-firmen-kontakte-design.md](2026-12-17-firmen-kontakte-design.md) ab.

## Ansatz

- **A (gewählt): Hauptfirma plus weitere Firmen.** `customers.company_id` bleibt die Hauptfirma, weitere stehen in `contact_companies`. Bestehende Daten, Snapshots und Adressbuch bleiben unberührt. Abfragen „gehört zu“ laufen über die Sicht `contact_memberships`.
- **B: alle Firmen gleichrangig in einer Tabelle.** Einheitlicher, aber Umbau von Datenmodell, Adressbuch und Protokoll ohne Mehrwert für den Anlass.

## Regeln

- Weitere Firmen gibt es nur neben einer Hauptfirma. Ein Kontakt ohne Hauptfirma bleibt Privatkontakt und Empfänger; seine erste Zuordnung wird die Hauptfirma.
- Jede weitere Zuordnung hat eigene **Position**, **E-Mail** und **Telefon**. Leere E-Mail oder leeres Telefon: Es gilt der Wert vom Kontakt. Leere Position bleibt leer.
- Auf Dokumenten an eine Firma gelten die Angaben dieser Zuordnung: Käufer-E-Mail (damit auch E-Rechnung und Mailversand) und die Platzhalter `ansprechpartner.*`. Gestellte Dokumente ändern sich nie.
- Ansprechpartner (Rechnung, Angebot, Serie) und Projekt-Ansprechpersonen: bei jeder Firma des Kontakts wählbar.
- Firma entfernen löst die Person nur dort: aus Rechnungsentwürfen, Angeboten ohne Snapshot und Projekten. Ist es die Hauptfirma, rückt die älteste weitere nach, mit ihrer Position und, falls gesetzt, E-Mail und Telefon. Führt das Adressbuch den Kontakt, bleiben E-Mail und Telefon am Kontakt; die abweichenden der nachrückenden Firma gelten bei ihr weiter und bleiben bearbeitbar. Übrige Firmen ohne eigene Angabe behalten beim Wechsel der Hauptfirma die bisherige E-Mail und Telefonnummer.
- Firma löschen: dieselben Regeln; ohne weitere Firma wird der Kontakt wie bisher Privatkontakt.
- Aktivitäten und Verlauf eines Kontakts erscheinen bei allen seinen Firmen. Die Umsatz-Kennzahlen zählen frühere Rechnungen an den Kontakt selbst nur bei der Hauptfirma, sonst doppelt.
- Änderungen stehen im Protokoll unter `otherCompanies`.

## Nicht dabei

Rollen über die Position hinaus, Zeiträume, Zusammenführen doppelter Kontakte.
