//! Binds → inputs. Pure: the runtime tells us which inputs are down (by name) and what time it is; we say what happened.
//! Keyboard inputs use the Desktop's key names ("F5", "ArrowUp", "KeyQ"); controller inputs use button names ("A", "LB", "DPadUp").
use crate::model::{Prefs, ACTIONS};
use crate::nav::Action;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event { Open, Close, Nav(Action), NextLayout }

/// Windows virtual-key code for a Desktop key name. `None` = a name we do not map (the bind is then simply inactive).
pub fn vk_of(code: &str) -> Option<u16> {
    if let Some(n) = code.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) { if (1..=12).contains(&n) { return Some(0x70 + n - 1); } }
    if let Some(l) = code.strip_prefix("Key") { let c = l.chars().next()?; if l.len() == 1 && c.is_ascii_uppercase() { return Some(c as u16); } }
    if let Some(d) = code.strip_prefix("Digit") { let c = d.chars().next()?; if d.len() == 1 && c.is_ascii_digit() { return Some(c as u16); } }
    Some(match code {
        "ArrowUp" => 0x26, "ArrowDown" => 0x28, "ArrowLeft" => 0x25, "ArrowRight" => 0x27, "Enter" => 0x0D, "Escape" => 0x1B, "Space" => 0x20,
        "Tab" => 0x09, "Backspace" => 0x08, "Backquote" => 0xC0, "Minus" => 0xBD, "Equal" => 0xBB, "BracketLeft" => 0xDB, "BracketRight" => 0xDD,
        "Insert" => 0x2D, "Delete" => 0x2E, "Home" => 0x24, "End" => 0x23, "PageUp" => 0x21, "PageDown" => 0x22, _ => return None,
    })
}

/// XInput button mask for a controller button name (XINPUT_GAMEPAD_* values from Microsoft's documentation). The triggers are not
/// in the mask; the runtime reports them as the pseudo-bits below when they pass a threshold.
pub const LT_BIT: u32 = 0x1_0000;
pub const RT_BIT: u32 = 0x2_0000;
pub fn pad_bit(name: &str) -> Option<u32> {
    Some(match name { "DPadUp" => 0x1, "DPadDown" => 0x2, "DPadLeft" => 0x4, "DPadRight" => 0x8, "Menu" => 0x10, "View" => 0x20, "L3" => 0x40, "R3" => 0x80,
        "LB" => 0x100, "RB" => 0x200, "A" => 0x1000, "B" => 0x2000, "X" => 0x4000, "Y" => 0x8000, "LT" => LT_BIT, "RT" => RT_BIT, _ => return None })
}
pub const PAD_NAMES: [&str; 16] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "L3", "R3", "DPadUp", "DPadDown", "DPadLeft", "DPadRight"];
pub fn pad_names_down(mask: u32) -> Vec<&'static str> { PAD_NAMES.iter().copied().filter(|n| pad_bit(n).map(|b| mask & b != 0).unwrap_or(false)).collect() }

pub const REPEAT_MS: [u64; 5] = [420, 280, 180, 110, 70];
const FIRST_REPEAT_MS: u64 = 380;

fn action_of(name: &str) -> Option<Option<Action>> {
    Some(match name { "up" => Some(Action::Up), "down" => Some(Action::Down), "left" => Some(Action::Left), "right" => Some(Action::Right), "select" => Some(Action::Select),
        "back" => Some(Action::Back), "tabPrev" => Some(Action::TabPrev), "tabNext" => Some(Action::TabNext), "open" | "layout" => None, _ => return None })
}

#[derive(Default)]
pub struct Tracker { held: HashMap<String, (u64, u64)>, open_was_on: bool }

impl Tracker {
    pub fn new() -> Self { Self::default() }
    pub fn reset(&mut self) { self.held.clear(); }

    /// `down` = names of everything currently pressed on either device. `open` = whether the menu is showing.
    pub fn update(&mut self, now_ms: u64, down: &HashSet<String>, p: &Prefs, open: bool) -> Vec<Event> {
        let on = |bind: &str| !bind.is_empty() && bind.split('+').all(|t| down.contains(t));
        let mut ev = vec![];
        let open_on = p.binds["open"].keyboard.as_str() != "" && on(&p.binds["open"].keyboard) || on(&p.binds["open"].controller);
        if p.open_hold { if open_on && !open { ev.push(Event::Open); } if !open_on && open && self.open_was_on { ev.push(Event::Close); } }
        else if open_on && !self.open_was_on { ev.push(if open { Event::Close } else { Event::Open }); }
        self.open_was_on = open_on;
        if !open || open_on { self.held.clear(); return ev; }

        let interval = REPEAT_MS[(p.nav_speed.clamp(1, 5) - 1) as usize];
        for name in ACTIONS {
            if name == "open" { continue; }
            let b = &p.binds[name];
            let active = on(&b.keyboard) || on(&b.controller);
            if !active { self.held.remove(name); continue; }
            let fire = |ev: &mut Vec<Event>| match action_of(name) { Some(Some(a)) => ev.push(Event::Nav(a)), _ => if name == "layout" { ev.push(Event::NextLayout) } };
            match self.held.get_mut(name) {
                None => { self.held.insert(name.to_string(), (now_ms, now_ms)); fire(&mut ev); }
                Some((since, fired)) => {
                    let repeats = matches!(name, "up" | "down" | "left" | "right");
                    if repeats && now_ms - *since > FIRST_REPEAT_MS && now_ms - *fired > interval { *fired = now_ms; fire(&mut ev); }
                }
            }
        }
        ev
    }
}

/// Every input name a prefs set uses, split into keyboard virtual keys and pad names; the runtime polls only these.
pub fn watched(p: &Prefs) -> (Vec<(String, u16)>, Vec<&'static str>) {
    let (mut keys, mut pads) = (vec![], vec![]);
    for b in p.binds.values() {
        for t in b.keyboard.split('+').filter(|t| !t.is_empty()) { if let Some(vk) = vk_of(t) { if !keys.iter().any(|(n, _)| n == t) { keys.push((t.to_string(), vk)); } } }
        for t in b.controller.split('+').filter(|t| !t.is_empty()) { if let Some(n) = PAD_NAMES.iter().find(|n| **n == t) { if !pads.contains(n) { pads.push(*n); } } }
    }
    (keys, pads)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn down(v: &[&str]) -> HashSet<String> { v.iter().map(|s| s.to_string()).collect() }
    #[test]
    fn vk_mapping() {
        assert_eq!((vk_of("F5"), vk_of("F12"), vk_of("F13")), (Some(0x74), Some(0x7B), None));
        assert_eq!((vk_of("KeyQ"), vk_of("Digit7"), vk_of("Enter"), vk_of("ArrowLeft")), (Some(0x51), Some(0x37), Some(0x0D), Some(0x25)));
        assert_eq!(vk_of("Bogus"), None);
        assert_eq!(vk_of("Keyqq"), None);
    }
    #[test]
    fn pad_masks() { assert_eq!(pad_bit("A"), Some(0x1000)); assert_eq!(pad_names_down(0x0300), ["LB", "RB"]); assert_eq!(pad_bit("Z"), None); }
    #[test]
    fn toggle_opens_and_closes_on_each_press_not_while_held() {
        let (p, mut t) = (Prefs::default(), Tracker::new());
        assert_eq!(t.update(0, &down(&["F5"]), &p, false), [Event::Open]);
        assert!(t.update(10, &down(&["F5"]), &p, true).is_empty(), "held key must not re-toggle");
        assert!(t.update(20, &down(&[]), &p, true).is_empty());
        assert_eq!(t.update(30, &down(&["F5"]), &p, true), [Event::Close]);
    }
    #[test]
    fn controller_chord_opens() {
        let (p, mut t) = (Prefs::default(), Tracker::new());
        assert!(t.update(0, &down(&["LB"]), &p, false).is_empty());
        assert_eq!(t.update(5, &down(&["LB", "RB"]), &p, false), [Event::Open]);
    }
    #[test]
    fn hold_mode_closes_on_release() {
        let mut p = Prefs::default(); p.open_hold = true;
        let mut t = Tracker::new();
        assert_eq!(t.update(0, &down(&["F5"]), &p, false), [Event::Open]);
        assert!(t.update(10, &down(&["F5"]), &p, true).is_empty());
        assert_eq!(t.update(20, &down(&[]), &p, true), [Event::Close]);
    }
    #[test]
    fn nothing_fires_while_closed_and_direction_repeats_after_delay() {
        let (p, mut t) = (Prefs::default(), Tracker::new());
        assert!(t.update(0, &down(&["ArrowDown"]), &p, false).is_empty());
        let mut count = 0;
        assert_eq!(t.update(100, &down(&["ArrowDown"]), &p, true), [Event::Nav(Action::Down)]);
        for ms in (110..1000).step_by(10) { count += t.update(ms, &down(&["ArrowDown"]), &p, true).len(); }
        assert!((3..=8).contains(&count), "repeats: {count}");
    }
    #[test]
    fn select_does_not_repeat_and_layout_key_works() {
        let (p, mut t) = (Prefs::default(), Tracker::new());
        assert_eq!(t.update(0, &down(&["Enter"]), &p, true), [Event::Nav(Action::Select)]);
        for ms in (10..2000).step_by(10) { assert!(t.update(ms, &down(&["Enter"]), &p, true).is_empty()); }
        t.update(2010, &down(&[]), &p, true);
        assert_eq!(t.update(2020, &down(&["F7"]), &p, true), [Event::NextLayout]);
    }
    #[test]
    fn watched_set_covers_defaults() {
        let (k, pads) = watched(&Prefs::default());
        assert!(k.iter().any(|(n, v)| n == "F5" && *v == 0x74));
        for n in ["LB", "RB", "A", "B", "DPadUp"] { assert!(pads.contains(&n)); }
    }
}
