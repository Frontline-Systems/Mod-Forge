-- Mod profiles: a named set of library mods for one game, switched on and off by the installer's own install/uninstall engine.
-- Items keep the mod's name so a profile can still say what is missing if a library entry was removed, so no foreign key.
CREATE TABLE mod_profiles (
  id              TEXT PRIMARY KEY,
  game_id         TEXT NOT NULL,
  name            TEXT NOT NULL,
  note            TEXT NOT NULL DEFAULT '',
  automatic       INTEGER NOT NULL DEFAULT 0,
  created_at      TEXT NOT NULL,
  last_applied_at TEXT,
  UNIQUE (game_id, name)
);
CREATE TABLE mod_profile_items (
  profile_id  TEXT NOT NULL REFERENCES mod_profiles(id) ON DELETE CASCADE,
  mod_id      TEXT NOT NULL,
  mod_name    TEXT NOT NULL,
  mod_version TEXT,
  ord         INTEGER NOT NULL,
  PRIMARY KEY (profile_id, mod_id)
);
