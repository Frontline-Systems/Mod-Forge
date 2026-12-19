use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct Item { pub id: String, pub label: String, #[serde(default)] pub icon: Option<String>, #[serde(default)] pub goto: Option<String>, #[serde(default)] pub pref: Option<String>, #[serde(default, rename = "onlyC")] pub only_c: bool }
#[derive(Debug, Clone, Deserialize)]
pub struct Section { pub id: String, pub label: String, pub title: String, pub tile: String, pub icon: String, #[serde(default)] pub optional: bool, pub items: Vec<Item> }
#[derive(Debug, Clone, Deserialize)]
pub struct Theme { pub id: String, pub name: String, pub accent: String, pub hot: String, pub bg: String }
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BindPair { pub keyboard: String, pub controller: String }
#[derive(Debug, Clone, Deserialize)]
pub struct MenuData { pub sections: Vec<Section>, pub themes: Vec<Theme>, pub binds: BTreeMap<String, BindPair> }

pub fn data() -> &'static MenuData {
    static D: OnceLock<MenuData> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../data/menu.json")).expect("data/menu.json is valid (checked by tests)"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout { A, B, C }
impl Layout { pub fn name(self) -> &'static str { match self { Layout::A => "A", Layout::B => "B", Layout::C => "C" } } pub fn next(self) -> Layout { match self { Layout::A => Layout::B, Layout::B => Layout::C, Layout::C => Layout::A } } }

pub const ACTIONS: [&str; 10] = ["open", "up", "down", "left", "right", "select", "back", "layout", "tabPrev", "tabNext"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    pub layout: Layout, pub theme: String, pub accent: Option<String>, pub background: Option<String>,
    pub transparency: u8, pub size: u8, pub pos_x: String, pub pos_y: String, pub offset_x: i32, pub offset_y: i32, pub font_scale: u8,
    pub animations: bool, pub open_hold: bool, pub ingame_enabled: bool, pub input_focus: bool, pub nav_speed: u8,
    pub high_contrast: bool, pub reduce_motion: bool, pub emergency_installed: bool, pub last_section: String,
    pub binds: BTreeMap<String, BindPair>,
}

fn is_hex(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }
fn num(v: &Value, k: &str, lo: i64, hi: i64, d: i64) -> i64 { v.get(k).and_then(|x| x.as_f64()).filter(|f| f.is_finite()).map(|f| (f.round() as i64).clamp(lo, hi)).unwrap_or(d) }
fn boolean(v: &Value, k: &str, d: bool) -> bool { v.get(k).and_then(|x| x.as_bool()).unwrap_or(d) }
fn one_of(v: &Value, k: &str, allowed: &[&str], d: &str) -> String { v.get(k).and_then(|x| x.as_str()).filter(|s| allowed.contains(s)).unwrap_or(d).to_string() }
fn bind(v: Option<&Value>, d: &str) -> String { v.and_then(|x| x.as_str()).filter(|s| s.len() <= 24 && !s.chars().any(|c| (c as u32) < 0x20)).unwrap_or(d).to_string() }

impl Default for Prefs { fn default() -> Self { Prefs::sanitise(&Value::Null) } }

impl Prefs {
    /// Same rules as `sanitise` in model.ts: anything invalid falls back to the default, so stored data can never break the menu.
    pub fn sanitise(v: &Value) -> Prefs {
        let d = data();
        let mut binds = BTreeMap::new();
        for a in ACTIONS {
            let def = &d.binds[a];
            let b = v.get("binds").and_then(|b| b.get(a));
            binds.insert(a.to_string(), BindPair { keyboard: bind(b.and_then(|b| b.get("keyboard")), &def.keyboard), controller: bind(b.and_then(|b| b.get("controller")), &def.controller) });
        }
        let theme = v.get("theme").and_then(|t| t.as_str()).filter(|t| d.themes.iter().any(|x| x.id == *t)).unwrap_or("red").to_string();
        let sections: Vec<&str> = d.sections.iter().map(|s| s.id.as_str()).collect();
        Prefs {
            layout: match one_of(v, "layout", &["A", "B", "C"], "B").as_str() { "A" => Layout::A, "C" => Layout::C, _ => Layout::B },
            theme,
            accent: v.get("accent").and_then(|x| x.as_str()).filter(|s| is_hex(s)).map(String::from),
            background: v.get("background").and_then(|x| x.as_str()).filter(|s| is_hex(s)).map(String::from),
            transparency: num(v, "transparency", 40, 100, 92) as u8, size: num(v, "size", 70, 130, 100) as u8,
            pos_x: one_of(v, "posX", &["left", "center", "right"], "left"), pos_y: one_of(v, "posY", &["top", "middle", "bottom"], "top"),
            offset_x: num(v, "offsetX", -600, 600, 0) as i32, offset_y: num(v, "offsetY", -400, 400, 0) as i32,
            font_scale: num(v, "fontScale", 85, 140, 100) as u8, animations: boolean(v, "animations", true),
            open_hold: one_of(v, "openMode", &["toggle", "hold"], "toggle") == "hold", ingame_enabled: boolean(v, "ingameEnabled", true),
            input_focus: boolean(v, "focusChosen", false) && one_of(v, "inputMode", &["focus", "poll"], "poll") == "focus", nav_speed: num(v, "navSpeed", 1, 5, 3) as u8,
            high_contrast: boolean(v, "highContrast", false), reduce_motion: boolean(v, "reduceMotion", false), emergency_installed: boolean(v, "emergencyInstalled", true),
            last_section: v.get("lastSection").and_then(|x| x.as_str()).filter(|s| sections.contains(s)).unwrap_or("vehicles").to_string(), binds,
        }
    }
    pub fn parse(text: &str) -> Prefs { serde_json::from_str::<Value>(text).map(|v| Prefs::sanitise(&v)).unwrap_or_default() }

    /// JSON in the Desktop's own shape (so the Desktop's `sanitise` accepts it). Fields the game does not use keep their defaults.
    pub fn to_value(&self) -> Value {
        let mut binds = serde_json::Map::new();
        for (k, b) in &self.binds { binds.insert(k.clone(), serde_json::json!({"keyboard": b.keyboard, "controller": b.controller})); }
        serde_json::json!({
            "v": 1, "gameId": "gta5-legacy", "layout": self.layout.name(), "theme": self.theme, "accent": self.accent, "background": self.background,
            "transparency": self.transparency, "size": self.size, "posX": self.pos_x, "posY": self.pos_y, "offsetX": self.offset_x, "offsetY": self.offset_y, "fontScale": self.font_scale, "animations": self.animations,
            "sounds": false, "notifyPos": "top-right", "openMode": if self.open_hold { "hold" } else { "toggle" }, "ingameEnabled": self.ingame_enabled,
            "inputMode": if self.input_focus { "focus" } else { "poll" }, "focusChosen": self.input_focus, "navSpeed": self.nav_speed, "highContrast": self.high_contrast, "reduceMotion": self.reduce_motion,
            "emergencyInstalled": self.emergency_installed, "lastSection": self.last_section, "binds": binds,
        })
    }

    pub fn theme(&self) -> &'static Theme { let d = data(); d.themes.iter().find(|t| t.id == self.theme).unwrap_or(&d.themes[0]) }
    pub fn accent_hex(&self) -> String { self.accent.clone().unwrap_or_else(|| self.theme().accent.clone()) }
    pub fn bg_hex(&self) -> String { self.background.clone().unwrap_or_else(|| self.theme().bg.clone()) }
}

pub fn visible_sections(p: &Prefs) -> Vec<&'static Section> { data().sections.iter().filter(|s| !s.optional || p.emergency_installed).collect() }
pub fn root_sections(l: Layout, p: &Prefs) -> Vec<&'static Section> { visible_sections(p).into_iter().filter(|s| !(l == Layout::C && s.id == "teleport")).collect() }
pub fn items_of(s: &'static Section, l: Layout) -> Vec<&'static Item> { s.items.iter().filter(|i| !i.only_c || l == Layout::C).collect() }
pub fn section_by_id(id: &str) -> &'static Section { let d = data(); d.sections.iter().find(|s| s.id == id).unwrap_or(&d.sections[0]) }

pub fn cycle_pref(p: &Prefs, which: &str) -> Prefs {
    let mut n = p.clone();
    match which {
        "layout" => n.layout = p.layout.next(),
        "theme" => { let d = data(); let i = d.themes.iter().position(|t| t.id == p.theme).unwrap_or(0); n.theme = d.themes[(i + 1) % d.themes.len()].id.clone(); n.accent = None; }
        "transparency" => n.transparency = if p.transparency <= 50 { 100 } else { p.transparency - 10 },
        "size" => n.size = if p.size >= 130 { 70 } else { p.size + 10 },
        "animations" => n.animations = !p.animations,
        _ => {}
    }
    n
}
pub fn pref_value(p: &Prefs, which: &str) -> String {
    match which {
        "layout" => format!("{} · {}", p.layout.name(), match p.layout { Layout::A => "Compact", Layout::B => "Control panel", Layout::C => "Controller" }),
        "theme" => p.theme().name.clone(),
        "transparency" => format!("{}%", p.transparency),
        "size" => format!("{}%", p.size),
        "animations" => if p.animations && !p.reduce_motion { "On".into() } else { "Off".into() },
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_loads_and_matches_expected_shape() {
        let d = data();
        assert_eq!(d.sections.len(), 9);
        assert_eq!(d.themes.len(), 8);
        for a in ACTIONS { assert!(d.binds.contains_key(a), "{a}"); }
        assert!(d.sections.iter().all(|s| !s.items.is_empty()));
    }
    #[test]
    fn a_saved_focus_mode_from_older_builds_is_treated_as_poll_unless_chosen_by_the_person() {
        // v0.4.25 stored "inputMode":"focus" as a silent default; that must not keep stealing focus from the game.
        assert!(!Prefs::parse(r#"{"inputMode":"focus"}"#).input_focus);
        assert!(!Prefs::parse(r#"{"inputMode":"focus","focusChosen":false}"#).input_focus);
        assert!(Prefs::parse(r#"{"inputMode":"focus","focusChosen":true}"#).input_focus);
        assert!(!Prefs::parse(r#"{"inputMode":"poll","focusChosen":true}"#).input_focus);
        let round = Prefs::parse(&Prefs::parse(r#"{"inputMode":"focus","focusChosen":true}"#).to_value().to_string());
        assert!(round.input_focus, "a deliberate choice survives the round trip");
    }

    #[test]
    fn defaults_are_layout_b_top_left_and_never_steal_focus() {
        let p = Prefs::default();
        assert_eq!(p.layout, Layout::B);
        assert_eq!((p.pos_x.as_str(), p.pos_y.as_str(), p.offset_x, p.offset_y, p.input_focus), ("left", "top", 0, 0, false));
        assert_eq!(p.binds["back"].keyboard, "Backspace", "Escape opens the game's pause menu");
        assert_eq!(Prefs::sanitise(&p.to_value()), p, "round trip through the Desktop JSON shape");
    }
    #[test]
    fn sanitise_clamps_and_rejects() {
        let p = Prefs::parse(r##"{"layout":"Z","theme":"nope","transparency":5,"size":999,"accent":"red","navSpeed":99,"openMode":"?","inputMode":"x","ingameEnabled":"yes"}"##);
        assert_eq!((p.layout, p.theme.as_str(), p.transparency, p.size, p.nav_speed), (Layout::B, "red", 40, 130, 5));
        assert!(p.accent.is_none() && !p.open_hold && !p.input_focus && p.ingame_enabled);
        for j in ["", "{not json", "null", "5", "[]", r#"{"binds":3}"#] { assert_eq!(Prefs::parse(j).layout, Layout::B); }
    }
    #[test]
    fn roots_hide_teleport_in_c_and_emergency_when_absent() {
        let mut p = Prefs::default();
        assert!(root_sections(Layout::B, &p).iter().any(|s| s.id == "teleport"));
        assert!(!root_sections(Layout::C, &p).iter().any(|s| s.id == "teleport"));
        p.emergency_installed = false;
        assert!(!root_sections(Layout::A, &p).iter().any(|s| s.id == "emergency"));
        assert!(items_of(section_by_id("world"), Layout::C).iter().any(|i| i.goto.as_deref() == Some("teleport")));
        assert!(!items_of(section_by_id("world"), Layout::B).iter().any(|i| i.goto.is_some()));
    }
    #[test]
    fn cycling() {
        let p = Prefs::default();
        assert_eq!(cycle_pref(&p, "layout").layout, Layout::C);
        assert_eq!(cycle_pref(&Prefs { transparency: 50, ..p.clone() }, "transparency").transparency, 100);
        assert_eq!(cycle_pref(&Prefs { size: 130, ..p.clone() }, "size").size, 70);
        assert_eq!(pref_value(&p, "layout"), "B · Control panel");
    }
}
