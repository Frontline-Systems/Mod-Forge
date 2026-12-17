-- Games Library V2 and per-game dashboard (Phase 4 addendum). Append-only.
CREATE TABLE launch_settings (
  installation_id INTEGER PRIMARY KEY REFERENCES game_installations(id) ON DELETE CASCADE,
  exe             TEXT NOT NULL DEFAULT '',
  args            TEXT NOT NULL DEFAULT '[]',
  block_on_failed INTEGER NOT NULL DEFAULT 0,
  updated_at      TEXT NOT NULL
);

-- History is kept even if the game entry is later removed, so there is no foreign key.
CREATE TABLE launch_log (
  id              TEXT PRIMARY KEY,
  installation_id INTEGER NOT NULL,
  game_id         TEXT NOT NULL,
  exe             TEXT NOT NULL,
  args            TEXT NOT NULL,
  outcome         TEXT NOT NULL CHECK (outcome IN ('started','failed')),
  pid             INTEGER,
  detail          TEXT NOT NULL,
  at              TEXT NOT NULL
);

CREATE TABLE settings_changes (
  id              TEXT PRIMARY KEY,
  installation_id INTEGER NOT NULL,
  game_id         TEXT NOT NULL,
  file_path       TEXT NOT NULL,
  backup_id       TEXT,
  kind            TEXT NOT NULL CHECK (kind IN ('apply','restore')),
  changes         TEXT NOT NULL,
  outcome         TEXT NOT NULL CHECK (outcome IN ('succeeded','failed')),
  detail          TEXT NOT NULL,
  restored        INTEGER NOT NULL DEFAULT 0,
  at              TEXT NOT NULL
);
CREATE INDEX idx_launch_log_inst ON launch_log(installation_id, at);
CREATE INDEX idx_settings_changes_inst ON settings_changes(installation_id, at);
