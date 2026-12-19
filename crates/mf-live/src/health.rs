//! Overlay health: what to watch while the menu is open, when to give up, and what to record. Pure logic, so it is tested here;
//! the Windows side only collects `Sample`s. The overlay never touches the game's rendering; this is how we notice if it still hurt.
use serde::{Deserialize, Serialize};

/// What was observed about the game window at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sample {
    pub game_visible: bool,
    pub game_minimised: bool,
    /// `IsHungAppWindow`: the game stopped answering messages.
    pub game_hung: bool,
    pub game_rect: (i32, i32, i32, i32),
    /// Share (0..1) of sampled screen points, outside the menu, that are pure black. `None`: could not sample.
    pub black_fraction: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Trip {
    /// The game window got minimised after the menu opened (typical when a true fullscreen game is disturbed).
    GameMinimised,
    GameNotResponding,
    /// The game window changed size or position after the menu opened (a display-mode change).
    GameWindowChanged,
    /// The screen behind the menu turned black after it had not been black before the menu opened.
    ScreenWentBlack,
    /// Updating the overlay window failed repeatedly.
    DrawFailures { count: u32 },
    /// The overlay thread hit internal errors repeatedly.
    InternalErrors { count: u32 },
}

impl Trip {
    pub fn code(&self) -> &'static str {
        match self { Trip::GameMinimised => "gameMinimised", Trip::GameNotResponding => "gameNotResponding", Trip::GameWindowChanged => "gameWindowChanged", Trip::ScreenWentBlack => "screenWentBlack", Trip::DrawFailures { .. } => "drawFailures", Trip::InternalErrors { .. } => "internalErrors" }
    }
    pub fn explain(&self) -> String {
        match self {
            Trip::GameMinimised => "The game window was minimised right after the menu opened. This usually means the game is in true (exclusive) fullscreen, where Windows does not allow another window on top. Switch GTA V to Borderless in its graphics settings.".into(),
            Trip::GameNotResponding => "GTA V stopped responding while the menu was open.".into(),
            Trip::GameWindowChanged => "The game window changed size or position when the menu opened (a display-mode change). This usually means the game is in true (exclusive) fullscreen. Switch GTA V to Borderless.".into(),
            Trip::ScreenWentBlack => "The screen behind the menu turned black when the menu opened.".into(),
            Trip::DrawFailures { count } => format!("Windows refused to update the overlay window {count} times in a row."),
            Trip::InternalErrors { count } => format!("The overlay hit {count} internal errors in a row."),
        }
    }
}

/// Samples needed in a row, at least `BLACK_GAP_MS` apart, before a black screen counts.
const BLACK_NEEDED: u32 = 3;
const BLACK_GAP_MS: u64 = 250;
/// Ignore the first moments after opening, when windows legitimately settle.
const SETTLE_MS: u64 = 200;
const BLACK_LEVEL: f32 = 0.98;
const DRAW_FAILS: u32 = 3;
const HUNG_NEEDED: u32 = 2;

#[derive(Debug, Default)]
pub struct Watchdog {
    baseline: Option<Sample>,
    opened_at: u64,
    black_streak: u32,
    last_black_at: u64,
    hung_streak: u32,
    draw_fails: u32,
    internal: u32,
}

impl Watchdog {
    pub fn new() -> Watchdog { Watchdog::default() }
    /// Call just before the menu is first shown, with what the game looks like now.
    pub fn on_open(&mut self, now_ms: u64, s: Sample) { *self = Watchdog { baseline: Some(s), opened_at: now_ms, ..Watchdog::default() }; }
    pub fn on_close(&mut self) { self.baseline = None; self.black_streak = 0; self.hung_streak = 0; self.draw_fails = 0; }
    pub fn is_watching(&self) -> bool { self.baseline.is_some() }

    pub fn on_draw(&mut self, ok: bool) -> Option<Trip> {
        if ok { self.draw_fails = 0; return None; }
        self.draw_fails += 1;
        (self.draw_fails >= DRAW_FAILS).then_some(Trip::DrawFailures { count: self.draw_fails })
    }
    pub fn on_internal_error(&mut self, ok: bool) -> Option<Trip> {
        if ok { self.internal = 0; return None; }
        self.internal += 1;
        (self.internal >= 5).then_some(Trip::InternalErrors { count: self.internal })
    }

    /// Look at the game again while the menu is open. Returns why to give up, if so.
    pub fn observe(&mut self, now_ms: u64, s: &Sample) -> Option<Trip> {
        let base = self.baseline.as_ref()?;
        if now_ms.saturating_sub(self.opened_at) < SETTLE_MS { return None; }
        if s.game_minimised && !base.game_minimised { return Some(Trip::GameMinimised); }
        if s.game_hung && !base.game_hung { self.hung_streak += 1; if self.hung_streak >= HUNG_NEEDED { return Some(Trip::GameNotResponding); } } else { self.hung_streak = 0; }
        let (b, n) = (base.game_rect, s.game_rect);
        if b != (0, 0, 0, 0) && n != b && (n.2 - n.0 != b.2 - b.0 || n.3 - n.1 != b.3 - b.1) { return Some(Trip::GameWindowChanged); }
        // black only counts when it was not already black (a loading screen or fade-out is not our doing)
        let was_dark = base.black_fraction.map(|f| f >= 0.5).unwrap_or(true);
        match (s.black_fraction, was_dark) {
            (Some(f), false) if f >= BLACK_LEVEL => {
                if now_ms.saturating_sub(self.last_black_at) >= BLACK_GAP_MS || self.black_streak == 0 { self.black_streak += 1; self.last_black_at = now_ms; }
                if self.black_streak >= BLACK_NEEDED { return Some(Trip::ScreenWentBlack); }
            }
            _ => self.black_streak = 0,
        }
        None
    }
}

// ------------------------------------------------------------------------------------------ the game's display mode (settings.xml)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DisplayMode { Fullscreen, Windowed, Borderless, Unknown }

/// Reads `<Windowed value="N"/>` from GTA V's settings.xml. The mapping 0 = fullscreen, 1 = windowed, 2 = borderless comes from community
/// documentation; the raw number is always reported too so a wrong mapping is visible.
pub fn display_mode_from_settings(xml: &str) -> Option<(DisplayMode, i32)> {
    let v = tag_value(xml, "Windowed")?;
    Some((match v { 0 => DisplayMode::Fullscreen, 1 => DisplayMode::Windowed, 2 => DisplayMode::Borderless, _ => DisplayMode::Unknown }, v))
}
/// `<PauseOnFocusLoss value="N"/>` if the file has it.
pub fn pause_on_focus_loss(xml: &str) -> Option<bool> { tag_value(xml, "PauseOnFocusLoss").map(|v| v != 0) }

fn tag_value(xml: &str, tag: &str) -> Option<i32> {
    let open = format!("<{tag}");
    let at = xml.find(&open)?;
    let rest = &xml[at + open.len()..];
    let end = rest.find('>')?;
    let attrs = &rest[..end];
    let v = attrs.find("value=")? + 6;
    let q = attrs[v..].chars().next()?;
    if q != '"' && q != '\'' { return None; }
    let body = &attrs[v + 1..];
    body[..body.find(q)?].trim().parse().ok()
}

pub fn display_advice(m: DisplayMode) -> &'static str {
    match m {
        DisplayMode::Borderless => "Borderless: the menu can be drawn over the game.",
        DisplayMode::Windowed => "Windowed: the menu can be drawn over the game.",
        DisplayMode::Fullscreen => "Fullscreen (exclusive): Windows does not draw other windows over it, and trying can minimise or blank the game. Switch to Borderless in GTA V's graphics settings.",
        DisplayMode::Unknown => "The display mode could not be read from GTA V's settings.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RECT: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
    fn ok() -> Sample { Sample { game_visible: true, game_rect: RECT, black_fraction: Some(0.0), ..Sample::default() } }
    fn opened() -> Watchdog { let mut w = Watchdog::new(); w.on_open(1000, ok()); w }

    #[test]
    fn a_healthy_game_never_trips() {
        let mut w = opened();
        for t in (1000..9000).step_by(100) { assert_eq!(w.observe(t, &ok()), None); }
    }
    #[test]
    fn nothing_is_judged_before_opening_or_in_the_settling_moments() {
        let mut w = Watchdog::new();
        assert_eq!(w.observe(5000, &Sample { game_minimised: true, ..ok() }), None, "not open: nothing to judge");
        let mut w = opened();
        assert_eq!(w.observe(1100, &Sample { game_minimised: true, ..ok() }), None);
        assert_eq!(w.observe(1300, &Sample { game_minimised: true, ..ok() }), Some(Trip::GameMinimised));
    }
    #[test]
    fn minimise_resize_and_hang_trip() {
        assert_eq!(opened().observe(2000, &Sample { game_rect: (0, 0, 1280, 720), ..ok() }), Some(Trip::GameWindowChanged));
        // a move without a resize (the person dragged the window) is not a trip
        assert_eq!(opened().observe(2000, &Sample { game_rect: (50, 50, 1970, 1130), ..ok() }), None);
        let mut w = opened();
        assert_eq!(w.observe(2000, &Sample { game_hung: true, ..ok() }), None, "one slow answer is not a hang");
        assert_eq!(w.observe(2100, &Sample { game_hung: true, ..ok() }), Some(Trip::GameNotResponding));
        let mut w = opened();
        assert_eq!(w.observe(2000, &Sample { game_hung: true, ..ok() }), None);
        assert_eq!(w.observe(2100, &ok()), None);
        assert_eq!(w.observe(2200, &Sample { game_hung: true, ..ok() }), None, "the streak resets");
    }
    #[test]
    fn a_black_screen_needs_to_persist_and_must_be_new() {
        let black = Sample { black_fraction: Some(1.0), ..ok() };
        let mut w = opened();
        assert_eq!(w.observe(1300, &black), None);
        assert_eq!(w.observe(1600, &black), None);
        assert_eq!(w.observe(1900, &black), Some(Trip::ScreenWentBlack));
        // a blip clears the streak
        let mut w = opened();
        w.observe(1300, &black); w.observe(1600, &black); w.observe(1900, &ok());
        assert_eq!(w.observe(2200, &black), None);
        // already black before opening (loading screen): never blamed on us
        let mut w = Watchdog::new(); w.on_open(1000, Sample { black_fraction: Some(1.0), ..ok() });
        for t in (1300..5000).step_by(300) { assert_eq!(w.observe(t, &black), None); }
        // could not sample: never blamed
        let mut w = Watchdog::new(); w.on_open(1000, Sample { black_fraction: None, ..ok() });
        for t in (1300..5000).step_by(300) { assert_eq!(w.observe(t, &black), None); }
        // samples closer together than the gap do not count as separate looks
        let mut w = opened();
        for t in [1300, 1310, 1320, 1330, 1340] { assert_eq!(w.observe(t, &black), None); }
    }
    #[test]
    fn repeated_draw_failures_and_internal_errors_trip() {
        let mut w = opened();
        assert_eq!(w.on_draw(false), None); assert_eq!(w.on_draw(false), None);
        assert_eq!(w.on_draw(true), None);
        assert_eq!(w.on_draw(false), None); assert_eq!(w.on_draw(false), None);
        assert_eq!(w.on_draw(false), Some(Trip::DrawFailures { count: 3 }));
        let mut w = Watchdog::new();
        for _ in 0..4 { assert_eq!(w.on_internal_error(false), None); }
        assert_eq!(w.on_internal_error(false), Some(Trip::InternalErrors { count: 5 }));
    }
    #[test]
    fn closing_stops_watching() {
        let mut w = opened(); assert!(w.is_watching());
        w.on_close(); assert!(!w.is_watching());
        assert_eq!(w.observe(9000, &Sample { game_minimised: true, ..ok() }), None);
    }
    #[test]
    fn every_trip_has_a_code_and_a_plain_explanation() {
        for t in [Trip::GameMinimised, Trip::GameNotResponding, Trip::GameWindowChanged, Trip::ScreenWentBlack, Trip::DrawFailures { count: 3 }, Trip::InternalErrors { count: 5 }] {
            assert!(!t.code().is_empty() && t.explain().len() > 20);
            let j = serde_json::to_string(&t).unwrap();
            assert_eq!(serde_json::from_str::<Trip>(&j).unwrap(), t);
        }
    }

    #[test]
    fn settings_xml_display_mode() {
        let xml = r#"<?xml version="1.0"?><Settings><video><Windowed value="2" /><ScreenWidth value="1920"/></video><system><PauseOnFocusLoss value="0"/></system></Settings>"#;
        assert_eq!(display_mode_from_settings(xml), Some((DisplayMode::Borderless, 2)));
        assert_eq!(pause_on_focus_loss(xml), Some(false));
        assert_eq!(display_mode_from_settings(r#"<Windowed value="0"/>"#), Some((DisplayMode::Fullscreen, 0)));
        assert_eq!(display_mode_from_settings(r#"<Windowed value='1' />"#), Some((DisplayMode::Windowed, 1)));
        assert_eq!(display_mode_from_settings(r#"<Windowed value="9"/>"#), Some((DisplayMode::Unknown, 9)));
        for bad in ["", "<Windowed/>", "<Windowed value=2/>", "<Windowed value=\"x\"/>", "garbage"] { assert_eq!(display_mode_from_settings(bad), None, "{bad}"); }
        assert_eq!(pause_on_focus_loss("<a/>"), None);
        assert!(display_advice(DisplayMode::Fullscreen).contains("Borderless"));
    }
}
