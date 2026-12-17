-- Phase 2: Game File Studio. Operation journal, files ModForge manages, mod library.
CREATE TABLE operations (
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL,
  game_id       TEXT NOT NULL,
  status        TEXT NOT NULL CHECK (status IN ('running','succeeded','failed','interrupted','rolled_back')),
  summary       TEXT NOT NULL,
  files_affected INTEGER NOT NULL DEFAULT 0,
  backup_id     TEXT,
  recovery      TEXT NOT NULL DEFAULT 'not needed',
  started_at    TEXT NOT NULL,
  finished_at   TEXT
);

CREATE TABLE mods (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  version      TEXT,
  game_id      TEXT NOT NULL,
  library_path TEXT NOT NULL,
  file_count   INTEGER NOT NULL,
  total_bytes  INTEGER NOT NULL,
  imported_at  TEXT NOT NULL,
  installed    INTEGER NOT NULL DEFAULT 0,
  install_root TEXT,
  installed_at TEXT
);

-- Every file ModForge has written (or is about to write) into a game folder.
CREATE TABLE managed_files (
  id                 INTEGER PRIMARY KEY AUTOINCREMENT,
  owner_kind         TEXT NOT NULL CHECK (owner_kind IN ('mods_folder','mod')),
  owner_id           TEXT NOT NULL,
  operation_id       TEXT NOT NULL,
  game_id            TEXT NOT NULL,
  path               TEXT NOT NULL,
  rel                TEXT NOT NULL,
  size               INTEGER NOT NULL,
  blake3             TEXT NOT NULL,
  state              TEXT NOT NULL CHECK (state IN ('pending','done','removed')),
  replaced_backup_id TEXT,
  created_at         TEXT NOT NULL
);
CREATE INDEX managed_files_owner ON managed_files(owner_kind, owner_id);
CREATE INDEX managed_files_op ON managed_files(operation_id);
CREATE INDEX managed_files_path ON managed_files(path);
