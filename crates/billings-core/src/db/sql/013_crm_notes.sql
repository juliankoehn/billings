-- Mini-CRM, Teil 2: Notizen mit Verknüpfungen und eigenen Feldern, Ansprechpersonen an
-- Projekten und benannte gespeicherte Listenansichten. Die bisherige `list_views`-Zeile einer
-- Liste bleibt deren Standardansicht.

CREATE TABLE notes (
  id         TEXT PRIMARY KEY,
  title      TEXT NOT NULL DEFAULT '',
  body       TEXT NOT NULL DEFAULT '',
  noted_at   TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX notes_noted ON notes(noted_at);

-- `entity_id` zeigt je nach `entity` auf `customers` oder `projects` (ohne Fremdschlüssel).
CREATE TABLE note_links (
  note_id   TEXT NOT NULL REFERENCES notes(id),
  entity    TEXT NOT NULL CHECK (entity IN ('customer', 'project')),
  entity_id TEXT NOT NULL,
  PRIMARY KEY (note_id, entity, entity_id)
);
CREATE INDEX note_links_entity ON note_links(entity, entity_id);

CREATE TABLE notes_x (note_id TEXT PRIMARY KEY REFERENCES notes(id));

CREATE TABLE project_contacts (
  project_id TEXT NOT NULL REFERENCES projects(id),
  person_id  TEXT NOT NULL REFERENCES customers(id),
  role       TEXT NOT NULL DEFAULT '',
  position   INTEGER NOT NULL,
  PRIMARY KEY (project_id, person_id)
);
CREATE INDEX project_contacts_person ON project_contacts(person_id);

CREATE TABLE saved_views (
  id         TEXT PRIMARY KEY,
  list       TEXT NOT NULL,
  name       TEXT NOT NULL,
  columns    TEXT NOT NULL DEFAULT '[]',
  sort       TEXT,
  filters    TEXT NOT NULL DEFAULT '[]',
  position   INTEGER NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX saved_views_list ON saved_views(list, position);
