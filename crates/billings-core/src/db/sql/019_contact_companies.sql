-- Weitere Firmen eines Kontakts neben der Hauptfirma (`customers.company_id`), je mit eigener
-- Position und optional eigener E-Mail und Telefonnummer (leer: Wert vom Kontakt).
CREATE TABLE contact_companies (
  person_id TEXT NOT NULL REFERENCES customers(id),
  company_id TEXT NOT NULL REFERENCES customers(id),
  position TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '',
  phone TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (person_id, company_id)
);
CREATE INDEX contact_companies_company ON contact_companies(company_id);

-- Alle Zugehörigkeiten nicht gelöschter Personen, gleich ob Haupt- oder weitere Firma.
CREATE VIEW contact_memberships AS
  SELECT id AS person_id, company_id FROM customers
    WHERE kind = 'person' AND deleted_at IS NULL AND company_id IS NOT NULL
  UNION
  SELECT l.person_id, l.company_id FROM contact_companies l
    JOIN customers p ON p.id = l.person_id
    WHERE p.kind = 'person' AND p.deleted_at IS NULL;
