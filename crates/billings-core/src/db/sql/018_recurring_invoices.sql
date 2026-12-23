-- Vorlagen für wiederkehrende Rechnungen. `data` ist die Eingabe als JSON; Empfänger und Projekt
-- stehen zusätzlich als Spalten, damit die Fremdschlüssel greifen.
CREATE TABLE recurring_invoices (
  id          TEXT PRIMARY KEY,
  customer_id TEXT NOT NULL REFERENCES customers(id),
  project_id  TEXT REFERENCES projects(id) ON DELETE SET NULL,
  data        TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);
-- Aus einer Vorlage erzeugte Rechnung (für die Markierung „Fällig“).
ALTER TABLE invoices ADD COLUMN recurring_id TEXT REFERENCES recurring_invoices(id) ON DELETE SET NULL;
CREATE INDEX invoices_recurring ON invoices(recurring_id);
