-- Phase 3: a local list of the user's consoles (labels only; no connection or credentials are stored).
CREATE TABLE consoles (
  id         TEXT PRIMARY KEY,
  label      TEXT NOT NULL,
  model      TEXT NOT NULL DEFAULT 'unspecified',
  note       TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);
CREATE TABLE save_consoles (
  save_id    TEXT PRIMARY KEY,
  console_id TEXT NOT NULL REFERENCES consoles(id) ON DELETE CASCADE
);
