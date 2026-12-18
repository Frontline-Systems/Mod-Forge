-- Transactional profile switching. One row per switch attempt, written BEFORE any file changes, so a crash can be recovered on restart.
-- previous_mods is the exact set of installed mod ids before the switch: recovery puts that set back.
CREATE TABLE profile_transactions (
  id                  TEXT PRIMARY KEY,
  game_id             TEXT NOT NULL,
  profile_id          TEXT NOT NULL,
  profile_name        TEXT NOT NULL,
  previous_profile_id TEXT,
  previous_mods       TEXT NOT NULL,
  target_mods         TEXT NOT NULL,
  state               TEXT NOT NULL CHECK (state IN ('running','committed','rolled_back','rollback_incomplete')),
  steps               TEXT NOT NULL DEFAULT '[]',
  detail              TEXT NOT NULL DEFAULT '',
  started_at          TEXT NOT NULL,
  finished_at         TEXT
);
-- The recorded active profile per game. Changed only when a whole switch has succeeded and been verified.
CREATE TABLE active_profiles (
  game_id    TEXT PRIMARY KEY,
  profile_id TEXT NOT NULL,
  set_at     TEXT NOT NULL
);
