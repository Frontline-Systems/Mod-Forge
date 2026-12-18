//! Safe-mode state machine. Pure: the caller supplies facts (flag file, markers, key state) and persists the result.
//! Normal → loads the runtime. ModForgeOnly → same in v1 (third-party plugins are never loaded). PassThrough → loads nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Normal, ModForgeOnly, PassThrough }

impl Mode {
    pub fn name(self) -> &'static str { match self { Mode::Normal => "normal", Mode::ModForgeOnly => "modforge-only", Mode::PassThrough => "pass-through" } }
    pub fn parse(s: &str) -> Option<Mode> { match s.trim().to_ascii_lowercase().as_str() { "normal" => Some(Mode::Normal), "modforge-only" => Some(Mode::ModForgeOnly), "pass-through" | "passthrough" => Some(Mode::PassThrough), _ => None } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    /// Contents of `safe.flag` parsed, if the file exists and holds a valid mode.
    pub flag: Option<Mode>,
    /// `safe.flag` exists but is unreadable/invalid → treated as pass-through (fail safe).
    pub flag_invalid: bool,
    /// Number of `launch-in-progress` markers left uncleared by earlier launches.
    pub uncleared_markers: u32,
    pub shift_held: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision { pub mode: Mode, pub reason: String }

pub fn decide(f: Facts) -> Decision {
    if f.flag_invalid { return Decision { mode: Mode::PassThrough, reason: "safe.flag is unreadable; passing through".into() }; }
    if let Some(m) = f.flag { return Decision { mode: m, reason: format!("safe.flag requests {}", m.name()) }; }
    if f.shift_held { return Decision { mode: Mode::ModForgeOnly, reason: "Shift held at startup".into() }; }
    match f.uncleared_markers {
        0 => Decision { mode: Mode::Normal, reason: "no safe-mode trigger".into() },
        1 => Decision { mode: Mode::Normal, reason: "one earlier launch did not finish cleanly; watching".into() },
        2 => Decision { mode: Mode::ModForgeOnly, reason: "two earlier launches did not finish cleanly".into() },
        _ => Decision { mode: Mode::PassThrough, reason: "repeated unclean launches; passing through until reset".into() },
    }
}

/// A marker younger than `grace_secs` when a new launch starts means the previous game is probably still running: ignore it.
pub fn marker_counts(age_secs: u64, grace_secs: u64) -> bool { age_secs >= grace_secs }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_start_is_normal() { assert_eq!(decide(Facts::default()).mode, Mode::Normal); }
    #[test]
    fn crash_loop_escalates() {
        let m = |n| decide(Facts { uncleared_markers: n, ..Default::default() }).mode;
        assert_eq!((m(0), m(1), m(2), m(3), m(9)), (Mode::Normal, Mode::Normal, Mode::ModForgeOnly, Mode::PassThrough, Mode::PassThrough));
    }
    #[test]
    fn flag_beats_shift_beats_markers() {
        assert_eq!(decide(Facts { flag: Some(Mode::PassThrough), shift_held: true, ..Default::default() }).mode, Mode::PassThrough);
        assert_eq!(decide(Facts { shift_held: true, uncleared_markers: 5, ..Default::default() }).mode, Mode::ModForgeOnly);
    }
    #[test]
    fn invalid_flag_fails_safe() { assert_eq!(decide(Facts { flag_invalid: true, ..Default::default() }).mode, Mode::PassThrough); }
    #[test]
    fn mode_names_round_trip() { for m in [Mode::Normal, Mode::ModForgeOnly, Mode::PassThrough] { assert_eq!(Mode::parse(m.name()), Some(m)); } assert_eq!(Mode::parse(" PassThrough\n"), Some(Mode::PassThrough)); assert_eq!(Mode::parse("x"), None); }
    #[test]
    fn young_markers_are_ignored() { assert!(!marker_counts(10, 60)); assert!(marker_counts(60, 60)); }
}
