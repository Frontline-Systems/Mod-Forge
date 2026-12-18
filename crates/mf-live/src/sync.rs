//! The preferences file shared by ModForge Desktop and the in-game menu: `%LOCALAPPDATA%\ModForge\live\prefs.json`.
//! It holds the Desktop's own preference JSON plus two fields saying who wrote it last (`_by`: "desktop" | "game") and when (`_at`, Unix seconds).
//! Each side applies only what the *other* side wrote, so neither re-applies its own changes. Last writer wins.
use crate::model::Prefs;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writer { Desktop, Game }
impl Writer { fn name(self) -> &'static str { match self { Writer::Desktop => "desktop", Writer::Game => "game" } } }

pub struct Loaded { pub prefs: Prefs, pub by: Option<String>, pub at: u64 }

pub fn read(text: &str) -> Loaded {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    Loaded { prefs: Prefs::sanitise(&v), by: v.get("_by").and_then(|x| x.as_str()).map(String::from), at: v.get("_at").and_then(|x| x.as_u64()).unwrap_or(0) }
}

/// The file's text for `prefs`, written by `who` at `now_secs`.
pub fn write(prefs: &Prefs, who: Writer, now_secs: u64) -> String {
    let mut v = prefs.to_value();
    v["_by"] = Value::from(who.name());
    v["_at"] = Value::from(now_secs);
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Desktop → file: take the Desktop's stored JSON (already its own shape), validate it, and stamp it.
pub fn desktop_text(desktop_json: &str, now_secs: u64) -> String { write(&Prefs::parse(desktop_json), Writer::Desktop, now_secs) }

/// Game → Desktop: the prefs JSON the Desktop should adopt, if the game changed them after `last_seen_at`.
pub fn game_change_for_desktop(file_text: &str, last_seen_at: u64) -> Option<(String, u64)> {
    let l = read(file_text);
    if l.by.as_deref() == Some("game") && l.at > last_seen_at { Some((l.prefs.to_value().to_string(), l.at)) } else { None }
}

/// Should the game adopt the file's contents? Only when the Desktop wrote it.
pub fn game_should_apply(file_text: &str) -> Option<Prefs> { let l = read(file_text); (l.by.as_deref() == Some("desktop")).then_some(l.prefs) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Layout;
    #[test]
    fn desktop_to_game_and_back() {
        let t = desktop_text(r#"{"layout":"C","theme":"emerald","transparency":70}"#, 100);
        let p = game_should_apply(&t).unwrap();
        assert_eq!((p.layout, p.theme.as_str(), p.transparency), (Layout::C, "emerald", 70));
        assert!(game_change_for_desktop(&t, 0).is_none(), "the Desktop's own write is not a game change");
        let mut g = p.clone(); g.layout = Layout::A;
        let t2 = write(&g, Writer::Game, 200);
        assert!(game_should_apply(&t2).is_none(), "the game does not re-apply its own write");
        let (json, at) = game_change_for_desktop(&t2, 100).unwrap();
        assert_eq!(at, 200);
        assert_eq!(Prefs::parse(&json).layout, Layout::A);
        assert!(game_change_for_desktop(&t2, 200).is_none(), "already seen");
    }
    #[test]
    fn junk_files_are_harmless() { for j in ["", "{", "[]", "null", "\u{0}"] { assert!(game_should_apply(j).is_none()); assert!(game_change_for_desktop(j, 0).is_none()); } }
    #[test]
    fn file_is_valid_desktop_json() {
        let v: Value = serde_json::from_str(&write(&Prefs::default(), Writer::Game, 1)).unwrap();
        assert_eq!(v["layout"], "B"); assert_eq!(v["v"], 1);
    }
}
