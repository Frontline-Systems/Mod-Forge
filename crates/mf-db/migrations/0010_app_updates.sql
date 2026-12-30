-- ModForge 2.0: history of the application's own updates. Append-only.
-- A row left at 'installing' is settled on the next start by comparing to_version with the version that is running.
CREATE TABLE app_updates (
  id           INTEGER PRIMARY KEY,
  from_version TEXT NOT NULL,
  to_version   TEXT NOT NULL,
  channel      TEXT NOT NULL CHECK (channel IN ('stable','development')),
  state        TEXT NOT NULL CHECK (state IN ('downloading','installing','installed','failed')),
  detail       TEXT NOT NULL DEFAULT '',
  started_at   TEXT NOT NULL,
  finished_at  TEXT
);
