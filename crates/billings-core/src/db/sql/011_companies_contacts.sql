-- Firmen und Kontakte: Firmen und Personen sind Zeilen von `customers`, unterschieden durch `kind`.
-- Personen zeigen über `company_id` auf ihre Firma. Die Datenüberführung (Namens-Split,
-- Ansprechpartner, Adressbuch-Verknüpfungen, eigene Felder) läuft im Rust-Schritt `migrate_011`.
ALTER TABLE customers ADD COLUMN kind TEXT NOT NULL DEFAULT 'company';
ALTER TABLE customers ADD COLUMN company_id TEXT REFERENCES customers(id);
ALTER TABLE customers ADD COLUMN first_name TEXT NOT NULL DEFAULT '';
ALTER TABLE customers ADD COLUMN last_name TEXT NOT NULL DEFAULT '';
ALTER TABLE customers ADD COLUMN position TEXT NOT NULL DEFAULT '';
ALTER TABLE customers ADD COLUMN phone TEXT NOT NULL DEFAULT '';
ALTER TABLE customers ADD COLUMN mobile TEXT NOT NULL DEFAULT '';
CREATE INDEX customers_company ON customers(company_id);
CREATE INDEX customers_kind ON customers(kind, deleted_at);

-- Ansprechpartner („z. Hd.“) an Rechnungen und Angeboten.
ALTER TABLE invoices ADD COLUMN attention_id TEXT REFERENCES customers(id);
ALTER TABLE offers ADD COLUMN attention_id TEXT REFERENCES customers(id);

-- Eigene Felder gelten für Firmen, Personen oder beide.
ALTER TABLE custom_fields ADD COLUMN applies_to TEXT NOT NULL DEFAULT 'both';
