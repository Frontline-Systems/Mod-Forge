-- Save Studio: when a user actually opens a save (not its file modification date). Append-only.
CREATE TABLE save_access (
  id        INTEGER PRIMARY KEY AUTOINCREMENT,
  save_id   TEXT NOT NULL,
  opened_at TEXT NOT NULL
);
CREATE INDEX idx_save_access_recent ON save_access(opened_at DESC);
CREATE INDEX idx_save_access_save ON save_access(save_id);
