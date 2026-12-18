# Buchungsarten

Billings kennt vier Arten, Leistungen zu erfassen und abzurechnen. Die Art ergibt sich aus der
**Einheit des Produkts**, das als Leistung im Projekt hinterlegt ist (Produkte → Einheit):

| Einheit im Produkt | Buchungsart | Erfassung | Rechnungsposition |
| ------------------ | ----------- | --------- | ----------------- |
| Stunde (`HUR`)     | Zeit        | Dauer (`1:30`, `1,5`, `90m`) | Stunden, auf den Takt des Projekts aufgerundet |
| Tag (`DAY`)        | Tage        | Menge (`1`, `0,5`)  | Tage |
| Stück (`H87`) oder eine andere Einheit | Menge | Menge | Menge in der Einheit des Produkts |
| Pauschale (`LS`)   | Pauschal    | Menge (meist `1`)   | Pauschale(n) zum Produktpreis |

Die Art hängt an der Leistung, nicht am Projekt: Ein Projekt kann Stunden, Tage und Pauschalen
mischen. Wer die Einheit eines Produkts ändert, ändert die Art für neue Buchungen.

## Übersteuern beim Abrechnen

Im Dialog „Buchungen abrechnen“ lässt sich unter „Positionen anpassen“ je Leistung festlegen:

- **Einheit** – z. B. aus Stunden eine Pauschale machen,
- **Menge** – feste Menge statt der aus den Buchungen berechneten; nur mit „Eine Position“,
- **Preis netto** – abweichend vom Katalog-/Projektpreis.

Eine übersteuerte Menge ist an der Position als „fest beim Abrechnen“ markiert (`quantityLocked`);
die Buchungen bleiben verknüpft, die Menge wird beim Speichern nicht neu berechnet.

## Technik

- Migration `015_booking_kinds.sql`: `time_entries.quantity` (Menge; `NULL` bei Zeit),
  `invoice_lines.quantity_locked`.
- `TimeEntryInput.quantity` ist Pflicht (> 0) bei Leistungen ohne Stundeneinheit, `minutes` ist dann 0.
- `BillHoursInput.overrides` (`BillOverride { articleId, unitCode, quantity, unitPrice }`).
- Zeit und Mengen derselben Leistung landen nie in einer gemeinsamen Position.
- Der Stundennachweis enthält nur Zeitbuchungen.
