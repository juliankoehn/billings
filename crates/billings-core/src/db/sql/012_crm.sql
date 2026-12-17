-- Mini-CRM: Status, Tags und Änderungsprotokoll an Firmen und Kontakten; Firma und Kontakt
-- sind getrennte Modelle für eigene Felder. Der Rust-Schritt `migrate_012` trennt Felder, die für
-- beide Arten galten, legt die Vorgabe-Status an und setzt die Startwerte.

-- Schlüssel eigener Felder sind je (Modell, Art) eindeutig: Firma und Kontakt dürfen denselben
-- Schlüssel haben. SQLite kann eine Eindeutigkeit nicht ändern, daher Neuaufbau der Tabelle.
CREATE TABLE custom_fields_new (
  id                TEXT PRIMARY KEY,
  model             TEXT NOT NULL,
  column_name       TEXT NOT NULL,
  key               TEXT NOT NULL,
  label             TEXT NOT NULL,
  field_type        TEXT NOT NULL,
  required          INTEGER NOT NULL DEFAULT 0,
  options           TEXT NOT NULL DEFAULT '[]',
  link_model        TEXT,
  show_on_documents INTEGER NOT NULL DEFAULT 0,
  position          INTEGER NOT NULL,
  archived_at       TEXT,
  damaged           INTEGER NOT NULL DEFAULT 0,
  created_at        TEXT NOT NULL,
  updated_at        TEXT NOT NULL,
  applies_to        TEXT NOT NULL DEFAULT 'both',
  UNIQUE (model, applies_to, key)
);
INSERT INTO custom_fields_new (id, model, column_name, key, label, field_type, required, options,
  link_model, show_on_documents, position, archived_at, damaged, created_at, updated_at, applies_to)
SELECT id, model, column_name, key, label, field_type, required, options, link_model,
  show_on_documents, position, archived_at, damaged, created_at, updated_at, applies_to
FROM custom_fields;
DROP TABLE custom_fields;
ALTER TABLE custom_fields_new RENAME TO custom_fields;

CREATE TABLE crm_statuses (
  id          TEXT PRIMARY KEY,
  model       TEXT NOT NULL CHECK (model IN ('company', 'person')),
  label       TEXT NOT NULL,
  color       TEXT NOT NULL,
  position    INTEGER NOT NULL,
  archived_at TEXT,
  created_at  TEXT NOT NULL
);
CREATE INDEX crm_statuses_model ON crm_statuses(model, position);

ALTER TABLE customers ADD COLUMN status_id TEXT REFERENCES crm_statuses(id);

CREATE TABLE tags (
  id          TEXT PRIMARY KEY,
  label       TEXT NOT NULL,
  color       TEXT NOT NULL,
  archived_at TEXT,
  created_at  TEXT NOT NULL
);

CREATE TABLE customer_tags (
  customer_id TEXT NOT NULL REFERENCES customers(id),
  tag_id      TEXT NOT NULL REFERENCES tags(id),
  PRIMARY KEY (customer_id, tag_id)
);
CREATE INDEX customer_tags_tag ON customer_tags(tag_id);

CREATE TABLE customer_changes (
  id          TEXT PRIMARY KEY,
  customer_id TEXT NOT NULL REFERENCES customers(id),
  field       TEXT NOT NULL,
  old_value   TEXT NOT NULL DEFAULT '',
  new_value   TEXT NOT NULL DEFAULT '',
  source      TEXT NOT NULL,
  changed_at  TEXT NOT NULL
);
CREATE INDEX customer_changes_customer ON customer_changes(customer_id, changed_at);
