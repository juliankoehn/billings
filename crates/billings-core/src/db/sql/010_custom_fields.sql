-- Eigene Felder: Felddefinitionen, Schemaversion, Revisionen und Listenansichten.
-- Die Spalten der Begleittabellen (<tabelle>_x) legt der CustomFieldService zur Laufzeit an;
-- App-Migrationen fassen sie nie an.
CREATE TABLE custom_fields (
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
  UNIQUE (model, key)
);

CREATE TABLE custom_schema (
  id      INTEGER PRIMARY KEY CHECK (id = 1),
  version INTEGER NOT NULL
);
INSERT INTO custom_schema (id, version) VALUES (1, 0);

CREATE TABLE custom_schema_revisions (
  nr       INTEGER PRIMARY KEY AUTOINCREMENT,
  at       TEXT NOT NULL,
  kind     TEXT NOT NULL,
  model    TEXT NOT NULL,
  field_id TEXT NOT NULL,
  before   TEXT,
  after    TEXT,
  backup   TEXT
);

CREATE TABLE list_views (
  list    TEXT PRIMARY KEY,
  columns TEXT NOT NULL,
  sort    TEXT
);

CREATE TABLE customers_x (customer_id TEXT PRIMARY KEY REFERENCES customers(id));
CREATE TABLE articles_x  (article_id  TEXT PRIMARY KEY REFERENCES articles(id));
CREATE TABLE projects_x  (project_id  TEXT PRIMARY KEY REFERENCES projects(id));
CREATE TABLE offers_x    (offer_id    TEXT PRIMARY KEY REFERENCES offers(id));
CREATE TABLE invoices_x  (invoice_id  TEXT PRIMARY KEY REFERENCES invoices(id));
