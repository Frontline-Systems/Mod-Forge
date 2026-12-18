//! Navigation state machine, a faithful port of src/modules/live/nav.ts (same behaviour, same tests).
use crate::model::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action { Up, Down, Left, Right, Select, Back, TabPrev, TabNext }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page { Root, Section }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone { Nav, Items }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nav { pub section: String, pub page: Page, pub root_cursor: usize, pub item_cursor: usize, pub zone: Zone }

#[derive(Debug, Clone)]
pub struct Activated { pub section: String, pub item: &'static Item }
pub struct StepResult { pub state: Nav, pub activated: Option<Activated> }

fn wrap(i: isize, n: usize) -> usize { if n == 0 { 0 } else { i.rem_euclid(n as isize) as usize } }
fn clamp_i(i: usize, n: usize) -> usize { i.min(n.saturating_sub(1)) }

pub fn fit(state: &Nav, layout: Layout, p: &Prefs) -> Nav {
    let roots = root_sections(layout, p);
    let mut section = state.section.clone();
    let mut idx = roots.iter().position(|s| s.id == section);
    if idx.is_none() {
        section = if section == "teleport" && layout == Layout::C { "world".into() } else { roots[0].id.clone() };
        idx = Some(roots.iter().position(|s| s.id == section).unwrap_or(0));
    }
    let n = items_of(section_by_id(&section), layout).len();
    let page = if state.page == Page::Section && state.section == section { Page::Section } else { Page::Root };
    Nav { section, root_cursor: idx.unwrap_or(0), item_cursor: clamp_i(state.item_cursor, n), zone: state.zone, page }
}
pub fn initial(layout: Layout, section: &str, p: &Prefs) -> Nav {
    fit(&Nav { section: section.into(), page: Page::Root, root_cursor: 0, item_cursor: 0, zone: if layout == Layout::B { Zone::Items } else { Zone::Nav } }, layout, p)
}
fn open(s: &Nav, layout: Layout, id: &str, p: &Prefs) -> Nav {
    let roots = root_sections(layout, p);
    let idx = roots.iter().position(|x| x.id == id);
    Nav { section: id.into(), page: Page::Section, root_cursor: idx.unwrap_or(s.root_cursor), item_cursor: 0, zone: s.zone }
}

pub fn step(state: &Nav, action: Action, layout: Layout, p: &Prefs) -> StepResult {
    let roots = root_sections(layout, p);
    let items = items_of(section_by_id(&state.section), layout);
    let same = |s: Nav| StepResult { state: s, activated: None };
    let activate = |s: Nav| -> StepResult {
        match items.get(s.item_cursor) {
            None => StepResult { state: s, activated: None },
            Some(item) if item.goto.is_some() => StepResult { state: open(&s, layout, item.goto.as_deref().unwrap(), p), activated: None },
            Some(item) => { let sec = s.section.clone(); StepResult { state: s, activated: Some(Activated { section: sec, item }) } }
        }
    };
    let tab = |s: &Nav, dir: isize| { let i = wrap(s.root_cursor as isize + dir, roots.len()); Nav { root_cursor: i, section: roots[i].id.clone(), item_cursor: 0, ..s.clone() } };
    let dir = |a: Action| if a == Action::Down || a == Action::TabNext { 1 } else { -1 };

    if layout == Layout::B {
        if matches!(action, Action::TabPrev | Action::TabNext) { return same(tab(state, dir(action))); }
        if state.zone == Zone::Nav {
            return match action {
                Action::Up | Action::Down => same(tab(state, dir(action))),
                Action::Right | Action::Select => same(Nav { zone: Zone::Items, ..state.clone() }),
                _ => same(state.clone()),
            };
        }
        return match action {
            Action::Up | Action::Down => same(Nav { item_cursor: wrap(state.item_cursor as isize + dir(action), items.len()), ..state.clone() }),
            Action::Left | Action::Back => same(Nav { zone: Zone::Nav, ..state.clone() }),
            Action::Select => activate(state.clone()),
            _ => same(state.clone()),
        };
    }
    if state.page == Page::Root {
        if layout == Layout::A {
            if matches!(action, Action::Up | Action::Down) { return same(Nav { root_cursor: wrap(state.root_cursor as isize + dir(action), roots.len()), ..state.clone() }); }
        } else {
            let d: isize = match action { Action::Up => -2, Action::Down => 2, Action::Left => -1, Action::Right => 1, _ => 0 };
            if d != 0 {
                let next = state.root_cursor as isize + d;
                let blocked = (action == Action::Left && state.root_cursor % 2 == 0) || (action == Action::Right && state.root_cursor % 2 == 1);
                if next >= 0 && (next as usize) < roots.len() && !blocked { return same(Nav { root_cursor: next as usize, ..state.clone() }); }
                return same(state.clone());
            }
        }
        return match action {
            Action::Select => same(open(state, layout, &roots[state.root_cursor].id, p)),
            Action::TabPrev | Action::TabNext => same(Nav { root_cursor: wrap(state.root_cursor as isize + dir(action), roots.len()), ..state.clone() }),
            _ => same(state.clone()),
        };
    }
    match action {
        Action::Up | Action::Down => same(Nav { item_cursor: wrap(state.item_cursor as isize + dir(action), items.len()), ..state.clone() }),
        Action::Back | Action::Left => same(Nav { page: Page::Root, item_cursor: 0, ..state.clone() }),
        Action::Select => activate(state.clone()),
        Action::TabPrev | Action::TabNext => same(tab(state, dir(action))),
        _ => same(state.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    fn run(layout: Layout, section: &str, acts: &[Action]) -> Nav { let p = Prefs::default(); let mut s = initial(layout, section, &p); for a in acts { s = step(&s, *a, layout, &p).state; } s }
    #[test]
    fn b_opens_with_items_focused_and_wraps() {
        let s = run(Layout::B, "vehicles", &[]);
        assert_eq!((s.zone, s.item_cursor), (Zone::Items, 0));
        assert_eq!(run(Layout::B, "vehicles", &[Up]).item_cursor, 4);
        assert_eq!(run(Layout::B, "vehicles", &[Left, Down]).section, "world");
    }
    #[test]
    fn a_drills_in_and_back_out() {
        let s = run(Layout::A, "player", &[Down, Select]);
        assert_eq!((s.page, s.section.as_str()), (Page::Section, "wardrobe"));
        assert_eq!(run(Layout::A, "player", &[Down, Select, Back]).page, Page::Root);
    }
    #[test]
    fn c_grid_moves_by_two_and_does_not_wrap() {
        assert_eq!(run(Layout::C, "player", &[Down]).root_cursor, 2);
        assert_eq!(run(Layout::C, "player", &[Left]).root_cursor, 0);
        assert_eq!(run(Layout::C, "player", &[Right, Right]).root_cursor, 1);
        assert_eq!(run(Layout::C, "player", &[Up]).root_cursor, 0);
    }
    #[test]
    fn c_reaches_teleport_through_world() {
        let p = Prefs::default();
        let mut s = initial(Layout::C, "world", &p);
        s = step(&s, Select, Layout::C, &p).state;
        s.item_cursor = items_of(section_by_id("world"), Layout::C).len() - 1;
        let r = step(&s, Select, Layout::C, &p);
        assert_eq!(r.state.section, "teleport");
        assert!(r.activated.is_none());
    }
    #[test]
    fn game_items_activate_but_nothing_else_happens() {
        let p = Prefs::default();
        let s = initial(Layout::B, "vehicles", &p);
        let r = step(&s, Select, Layout::B, &p);
        assert_eq!(r.activated.unwrap().item.id, "spawn");
    }
    #[test]
    fn fit_keeps_place_across_layout_changes_and_never_panics() {
        let p = Prefs::default();
        let s = initial(Layout::B, "teleport", &p);
        assert_eq!(fit(&s, Layout::C, &p).section, "world");
        let mut q = p.clone(); q.emergency_installed = false;
        assert_eq!(fit(&initial(Layout::B, "emergency", &p), Layout::B, &q).section, "player");
        for l in [Layout::A, Layout::B, Layout::C] { for sec in &data().sections { for cursor in [0usize, 3, 99] {
            let mut st = Nav { section: sec.id.clone(), page: Page::Section, root_cursor: cursor, item_cursor: cursor, zone: Zone::Items };
            for a in [Up, Down, Left, Right, Select, Back, TabPrev, TabNext] { st = step(&fit(&st, l, &p), a, l, &p).state; }
        } } }
    }
}
