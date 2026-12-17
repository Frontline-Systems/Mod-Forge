-- Phase 4: Smart Mod Installer and Repair Centre.
-- Metadata is whatever the package DECLARED; it is stored for display and for restrictive checks only.
CREATE TABLE mod_packages (
  mod_id            TEXT PRIMARY KEY REFERENCES mods(id) ON DELETE CASCADE,
  source_kind       TEXT NOT NULL CHECK (source_kind IN ('zip','folder','file','store')),
  source_path       TEXT NOT NULL DEFAULT '',
  package_blake3    TEXT NOT NULL DEFAULT '',
  author            TEXT NOT NULL DEFAULT '',
  description       TEXT NOT NULL DEFAULT '',
  instructions      TEXT NOT NULL DEFAULT '',
  source_url        TEXT NOT NULL DEFAULT '',
  editions          TEXT NOT NULL DEFAULT '[]',   -- JSON array of game ids the package declares
  manifest_declared INTEGER NOT NULL DEFAULT 0,
  warnings          TEXT NOT NULL DEFAULT '[]',   -- JSON array of validation warnings
  layout_note       TEXT NOT NULL DEFAULT '',
  created_at        TEXT NOT NULL
);

CREATE TABLE mod_dependencies (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  mod_id      TEXT NOT NULL REFERENCES mods(id) ON DELETE CASCADE,
  dep_name    TEXT NOT NULL,
  min_version TEXT,
  optional    INTEGER NOT NULL DEFAULT 0,
  note        TEXT NOT NULL DEFAULT ''
);
CREATE INDEX mod_deps_mod ON mod_dependencies(mod_id);

-- One row per version switch (update, or restoring a previous version).
CREATE TABLE mod_updates (
  id            TEXT PRIMARY KEY,
  game_id       TEXT NOT NULL,
  name          TEXT NOT NULL,
  from_mod_id   TEXT NOT NULL,
  to_mod_id     TEXT NOT NULL,
  from_version  TEXT,
  to_version    TEXT,
  kind          TEXT NOT NULL CHECK (kind IN ('update','restore_previous')),
  state         TEXT NOT NULL CHECK (state IN ('completed','rolled_back','failed')),
  detail        TEXT NOT NULL DEFAULT '',
  at            TEXT NOT NULL
);

CREATE TABLE repair_log (
  id           TEXT PRIMARY KEY,
  kind         TEXT NOT NULL,
  mod_id       TEXT,
  operation_id TEXT,
  outcome      TEXT NOT NULL CHECK (outcome IN ('succeeded','failed','rolled_back')),
  detail       TEXT NOT NULL DEFAULT '',
  at           TEXT NOT NULL
);
