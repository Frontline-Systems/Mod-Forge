//! The in-game menu as one object: open/closed, where the cursor is, the preferences, a short notice. The runtime feeds it events and draws it.
use crate::input::Event;
use crate::model::*;
use crate::nav::{self, Nav};

pub const LOCKED_NOTICE: &str = "Not available yet: game functions stay off until native access and Story Mode checks are verified.";

pub struct Menu { pub open: bool, pub prefs: Prefs, pub nav: Nav, pub notice: Option<(String, u64)>, pub prefs_dirty: bool }

impl Menu {
    pub fn new(prefs: Prefs) -> Menu { let nav = nav::initial(prefs.layout, &prefs.last_section, &prefs); Menu { open: false, prefs, nav, notice: None, prefs_dirty: false } }

    /// Replace preferences (from the Desktop's file). Keeps the user's place.
    pub fn set_prefs(&mut self, p: Prefs) { self.prefs = p; self.nav = nav::fit(&self.nav, self.prefs.layout, &self.prefs); }

    pub fn handle(&mut self, ev: Event, now_ms: u64) {
        match ev {
            Event::Open => { self.open = true; self.nav = nav::fit(&self.nav, self.prefs.layout, &self.prefs); }
            Event::Close => self.open = false,
            Event::NextLayout => { self.prefs = cycle_pref(&self.prefs, "layout"); self.nav = nav::fit(&self.nav, self.prefs.layout, &self.prefs); self.prefs_dirty = true; }
            Event::Nav(a) => {
                let before = self.nav.clone();
                let r = nav::step(&self.nav, a, self.prefs.layout, &self.prefs);
                self.nav = r.state;
                if self.nav.section != before.section { self.prefs.last_section = self.nav.section.clone(); self.prefs_dirty = true; }
                if let Some(act) = r.activated {
                    match act.item.pref.as_deref() {
                        Some(which) => { self.prefs = cycle_pref(&self.prefs, which); self.nav = nav::fit(&self.nav, self.prefs.layout, &self.prefs); self.prefs_dirty = true; }
                        None => self.notice = Some((LOCKED_NOTICE.to_string(), now_ms + 3000)),
                    }
                } else if a == nav::Action::Back && self.nav == before && self.at_top() { self.open = false; }
            }
        }
    }
    /// Back pressed with nowhere further back to go closes the menu.
    fn at_top(&self) -> bool { match self.prefs.layout { Layout::B => self.nav.zone == nav::Zone::Nav, _ => self.nav.page == nav::Page::Root } }
    pub fn notice_now(&mut self, now_ms: u64) -> Option<&str> { if matches!(&self.notice, Some((_, until)) if *until <= now_ms) { self.notice = None; } self.notice.as_ref().map(|(s, _)| s.as_str()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::Action::*;
    #[test]
    fn game_item_only_shows_a_notice() {
        let mut m = Menu::new(Prefs::default());
        m.handle(Event::Open, 0);
        m.handle(Event::Nav(Select), 10);
        assert!(m.notice_now(11).unwrap().starts_with("Not available yet"));
        assert!(m.notice_now(4000).is_none());
        assert!(!m.prefs_dirty);
    }
    #[test]
    fn settings_items_change_prefs_and_mark_dirty() {
        let mut m = Menu::new(Prefs { last_section: "settings".into(), ..Prefs::default() });
        m.handle(Event::Open, 0);
        m.handle(Event::Nav(Select), 1); // first item: layout
        assert_eq!(m.prefs.layout, Layout::C);
        assert!(m.prefs_dirty);
        assert!(root_sections(m.prefs.layout, &m.prefs).iter().any(|s| s.id == m.nav.section), "state is re-fitted to the new layout");
    }
    #[test]
    fn back_at_the_top_closes_in_every_layout() {
        for l in [Layout::A, Layout::B, Layout::C] {
            let mut m = Menu::new(Prefs { layout: l, ..Prefs::default() });
            m.handle(Event::Open, 0);
            for _ in 0..4 { m.handle(Event::Nav(Back), 1); }
            assert!(!m.open, "{l:?}");
        }
    }
    #[test]
    fn layout_key_cycles_and_keeps_place() {
        let mut m = Menu::new(Prefs::default());
        m.handle(Event::Open, 0);
        for _ in 0..3 { m.handle(Event::NextLayout, 1); }
        assert_eq!(m.prefs.layout, Layout::B);
        assert_eq!(m.nav.section, "vehicles");
    }
    #[test]
    fn section_change_is_remembered() {
        let mut m = Menu::new(Prefs::default());
        m.handle(Event::Open, 0);
        m.handle(Event::Nav(TabNext), 1);
        assert_ne!(m.prefs.last_section, "vehicles");
        assert!(m.prefs_dirty);
    }
}
