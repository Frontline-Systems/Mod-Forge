-- ModForge schema v1. Application data only; never game files.
CREATE TABLE settings (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

-- Supported game targets (kept in sync with the game adapters at startup).
CREATE TABLE games (
  id   TEXT PRIMARY KEY,
  name TEXT NOT NULL
);

-- Where a game was found, automatically or by the user.
CREATE TABLE game_installations (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  game_id      TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
  path         TEXT NOT NULL,
  source       TEXT NOT NULL CHECK (source IN ('auto','manual')),
  origin       TEXT NOT NULL,
  validated    INTEGER NOT NULL DEFAULT 0,
  detected_at  TEXT NOT NULL,
  last_seen_at TEXT NOT NULL,
  UNIQUE (game_id, path)
);

CREATE TABLE profiles (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL UNIQUE COLLATE NOCASE,
  game_id    TEXT REFERENCES games(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE backups (
  id               TEXT PRIMARY KEY,
  label            TEXT NOT NULL,
  kind             TEXT NOT NULL CHECK (kind IN ('backup','safety')),
  dest_path        TEXT NOT NULL,
  sources_json     TEXT NOT NULL,
  file_count       INTEGER NOT NULL,
  total_bytes      INTEGER NOT NULL,
  verified         INTEGER NOT NULL,
  created_at       TEXT NOT NULL,
  last_verified_at TEXT
);

-- Every restore is recorded, including the safety backup taken before it.
CREATE TABLE restores (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  backup_id        TEXT NOT NULL,
  target_mode      TEXT NOT NULL CHECK (target_mode IN ('original','alternate')),
  target_root      TEXT,
  files_restored   INTEGER NOT NULL,
  safety_backup_id TEXT,
  created_at       TEXT NOT NULL
);

CREATE TABLE activity_log (
  id        INTEGER PRIMARY KEY AUTOINCREMENT,
  ts        TEXT NOT NULL,
  level     TEXT NOT NULL CHECK (level IN ('info','warn','error')),
  category  TEXT NOT NULL,
  message   TEXT NOT NULL,
  meta_json TEXT
);

-- Per-module key/value configuration for future modules.
CREATE TABLE module_config (
  module_id TEXT NOT NULL,
  key       TEXT NOT NULL,
  value     TEXT NOT NULL,
  PRIMARY KEY (module_id, key)
);
