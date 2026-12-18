-- Dateinummer 016: 015 gehört feat/position-types; die Zweige werden beim Merge in diese Reihenfolge gebracht.
-- Mailprogramm und bevorzugtes Konto je Rechner (machine_id): Mailprogramme gibt es nicht überall.
-- Eine Zeile ohne Programm heißt „keins“. Die Vorlage des Textes liegt in den Einstellungen.
CREATE TABLE mail_settings (
  machine_id TEXT PRIMARY KEY,
  client     TEXT,
  account    TEXT
);
