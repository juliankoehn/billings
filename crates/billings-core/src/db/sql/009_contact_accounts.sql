-- CardDAV-Konto je Quelle. Maschinenlokal (machine_id im Schlüssel); das Passwort liegt nie hier,
-- sondern im Schlüsselbund des Betriebssystems.
CREATE TABLE contact_accounts (
  machine_id      TEXT NOT NULL,
  source          TEXT NOT NULL,
  provider        TEXT NOT NULL,
  server_url      TEXT NOT NULL,
  username        TEXT NOT NULL,
  addressbook_url TEXT,
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  PRIMARY KEY (machine_id, source)
);

-- Aktive Kontaktquelle. Zeile mit NULL bedeutet ausdrücklich „Keine“; ohne Zeile gilt die Vorgabe.
CREATE TABLE contact_settings (
  machine_id    TEXT PRIMARY KEY,
  active_source TEXT
);
