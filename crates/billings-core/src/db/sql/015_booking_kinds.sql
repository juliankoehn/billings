-- Buchungsarten: Tage, Mengen und Pauschalen neben Zeit.
-- quantity: Menge der Buchung (Tage, Stück, Pauschalen); NULL bei reiner Zeitbuchung (minutes).
ALTER TABLE time_entries ADD COLUMN quantity TEXT;
-- quantity_locked: beim Abrechnen übersteuerte Menge; Zeiteinträge binden, rechnen sie aber nicht neu.
ALTER TABLE invoice_lines ADD COLUMN quantity_locked INTEGER NOT NULL DEFAULT 0;
