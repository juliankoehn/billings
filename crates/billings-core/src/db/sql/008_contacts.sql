CREATE TABLE app_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Verknüpfung Kunde <-> Adressbuch-Kontakt. Maschinenlokal (machine_id im Schlüssel):
-- die Kennung eines Kontakts gilt nur auf dem Rechner, auf dem sie erfasst wurde.
CREATE TABLE contact_links (
  customer_id   TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
  machine_id    TEXT NOT NULL,
  source        TEXT NOT NULL,
  external_id   TEXT NOT NULL,
  address_index INTEGER NOT NULL DEFAULT 0,
  email_index   INTEGER NOT NULL DEFAULT 0,
  base          TEXT NOT NULL,
  linked_at     TEXT NOT NULL,
  checked_at    TEXT NOT NULL,
  PRIMARY KEY (customer_id, machine_id),
  UNIQUE (source, external_id, machine_id)
);
