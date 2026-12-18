-- Aktivitäten ersetzen Notizen. Die Tabellen entstehen hier; der Rust-Teil (`migrate_014`)
-- legt die Vorgabetypen an, kopiert die Notizen samt Verknüpfungen und eigenen Werten,
-- stellt eigene Felder, Revisionen und Ansichten auf das Modell `activity` um und löscht
-- danach `notes`, `note_links` und `notes_x`.

CREATE TABLE activity_types (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  icon        TEXT NOT NULL,
  color       TEXT NOT NULL,
  position    INTEGER NOT NULL,
  archived_at TEXT,
  system_key  TEXT UNIQUE,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);

-- `due_date` YYYY-MM-DD, `due_time` HH:MM (lokale Zeit; NULL = ganztägig, gilt als 09:00).
-- `remind_offset_minutes`: NULL = keine Erinnerung, 0 = zur Fälligkeit, sonst Minuten vorher.
CREATE TABLE activities (
  id                    TEXT PRIMARY KEY,
  type_id               TEXT NOT NULL REFERENCES activity_types(id),
  subject               TEXT NOT NULL,
  description           TEXT NOT NULL DEFAULT '',
  due_date              TEXT NOT NULL,
  due_time              TEXT,
  duration_minutes      INTEGER,
  done_at               TEXT,
  remind_offset_minutes INTEGER,
  reminded_at           TEXT,
  created_at            TEXT NOT NULL,
  updated_at            TEXT NOT NULL,
  deleted_at            TEXT
);
-- Offene (Zähler, Eimer, Fokus) und noch ausstehende Erinnerungen (minütliche Runde).
CREATE INDEX activities_open ON activities(due_date, due_time)
  WHERE deleted_at IS NULL AND done_at IS NULL;
CREATE INDEX activities_remind ON activities(due_date)
  WHERE deleted_at IS NULL AND done_at IS NULL AND remind_offset_minutes IS NOT NULL
    AND reminded_at IS NULL;
CREATE INDEX activities_done ON activities(done_at) WHERE done_at IS NOT NULL;
CREATE INDEX activities_type ON activities(type_id);

-- `entity_id` zeigt je nach `entity` auf `customers` oder `projects` (ohne Fremdschlüssel).
CREATE TABLE activity_links (
  activity_id TEXT NOT NULL REFERENCES activities(id),
  entity      TEXT NOT NULL CHECK (entity IN ('customer', 'project')),
  entity_id   TEXT NOT NULL,
  PRIMARY KEY (activity_id, entity, entity_id)
);
CREATE INDEX activity_links_entity ON activity_links(entity, entity_id);

CREATE TABLE activities_x (activity_id TEXT PRIMARY KEY REFERENCES activities(id));
