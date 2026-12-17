-- Phase 3: Save Studio. One row per managed save, links to backups, and a small event log.
CREATE TABLE saves (
  id            TEXT PRIMARY KEY,
  platform      TEXT NOT NULL CHECK (platform IN ('pc','ps5')),
  game_id       TEXT NOT NULL,
  adapter_id    TEXT NOT NULL,
  name          TEXT NOT NULL,
  path          TEXT NOT NULL,
  origin        TEXT NOT NULL CHECK (origin IN ('scan','import')),
  imported_from TEXT,
  size          INTEGER NOT NULL,
  blake3        TEXT NOT NULL,
  modified      INTEGER,
  identified    TEXT NOT NULL CHECK (identified IN ('matches','unverified','no_match')),
  note          TEXT NOT NULL DEFAULT '',
  missing       INTEGER NOT NULL DEFAULT 0,
  first_seen_at TEXT NOT NULL,
  last_seen_at  TEXT NOT NULL
);
CREATE UNIQUE INDEX saves_path ON saves(path COLLATE NOCASE);
CREATE INDEX saves_game ON saves(game_id);

CREATE TABLE save_backups (
  save_id    TEXT NOT NULL,
  backup_id  TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (save_id, backup_id)
);

CREATE TABLE save_events (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  save_id TEXT,
  kind    TEXT NOT NULL CHECK (kind IN ('scan','import','export','backup','restore','remove')),
  detail  TEXT NOT NULL,
  at      TEXT NOT NULL
);
CREATE INDEX save_events_at ON save_events(at);
