//! Which runtime is *actually loaded inside GTA V*? The file in the game folder, the bundle in the app and the code running in the
//! game can all differ (the app was updated but the .asi was not copied; the .asi was replaced while the game was running).
//! The runtime reports its own identity (version + SHA-256 of the file it was loaded from); this module compares the three.
use crate::protocol::Identity;
use serde::Serialize;

/// What the app learned from the game this time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    /// Connected and the runtime reported its identity.
    Reported(Identity),
    /// Connected, but the runtime sent no identity: it is older than 0.4.27.
    Unreported,
    /// GTA V is running but nothing answered on the runtime pipe.
    Silent,
    /// GTA V is not running.
    GameClosed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Verdict {
    /// The runtime in the running game is exactly the bundled one.
    LoadedCurrent { version: String },
    /// The running game has an older runtime loaded (version as it reported itself).
    LoadedOlder { version: String },
    /// The running game has a runtime that predates version reporting (0.4.26 or earlier). Treat as outdated.
    LoadedUnreported,
    /// The file in the game folder is current, but the game still runs the code it loaded earlier: restart GTA V.
    LoadedButFileChanged { loaded_version: String },
    /// GTA V runs, the runtime file is installed, yet nothing is listening: the loader did not load it (or it was stopped).
    NotLoaded,
    /// The runtime file is not in the game folder.
    NotInstalled,
    /// The game is closed; this is what the last session loaded (from loaded.json), compared with the bundle.
    LastSession { version: String, current: bool },
    /// The game is closed and no session ever recorded a load.
    NeverLoaded,
}

/// `installed_sha` is the hash of the file in the game folder (None if missing); `bundle_sha` the bundled runtime's; `last` is loaded.json from the last session.
pub fn judge(installed_sha: Option<&str>, bundle_sha: &str, conn: &Connection, last: Option<&Identity>) -> Verdict {
    match conn {
        Connection::Reported(i) => {
            if i.sha256 == bundle_sha { Verdict::LoadedCurrent { version: i.version.clone() } }
            else if installed_sha == Some(bundle_sha) { Verdict::LoadedButFileChanged { loaded_version: i.version.clone() } }
            else { Verdict::LoadedOlder { version: i.version.clone() } }
        }
        Connection::Unreported => Verdict::LoadedUnreported,
        Connection::Silent => if installed_sha.is_none() { Verdict::NotInstalled } else { Verdict::NotLoaded },
        Connection::GameClosed => match (installed_sha, last) {
            (None, _) => Verdict::NotInstalled,
            (_, Some(i)) => Verdict::LastSession { version: i.version.clone(), current: i.sha256 == bundle_sha },
            (_, None) => Verdict::NeverLoaded,
        },
    }
}

impl Verdict {
    /// True when the person needs to do something about the runtime (install/update it, or restart the game).
    pub fn needs_attention(&self) -> bool { !matches!(self, Verdict::LoadedCurrent { .. } | Verdict::LastSession { current: true, .. }) }
    /// One plain sentence for the Runtime Centre.
    pub fn sentence(&self, bundled: &str) -> String {
        match self {
            Verdict::LoadedCurrent { version } => format!("Verified: the runtime running inside GTA V is version {version}, exactly the one bundled with this app."),
            Verdict::LoadedOlder { version } => format!("GTA V is running an older runtime (version {version}). Close the game, use Install or update runtime, then start the game again. This app bundles {bundled}."),
            Verdict::LoadedUnreported => format!("GTA V is running a runtime from before version reporting (0.4.26 or earlier), so it is outdated. Close the game, use Install or update runtime, then start the game again. This app bundles {bundled}."),
            Verdict::LoadedButFileChanged { loaded_version } => format!("The file in the game folder is current, but the running game still has version {loaded_version} loaded. Restart GTA V."),
            Verdict::NotLoaded => "GTA V is running but the runtime did not answer: the ASI loader did not load it, or safe mode is on. Check the loader log in Runtime Centre.".into(),
            Verdict::NotInstalled => "The runtime is not installed.".into(),
            Verdict::LastSession { version, current: true } => format!("The last time GTA V ran, it loaded runtime {version}, which matches this app. Start the game to verify it live."),
            Verdict::LastSession { version, current: false } => format!("The last time GTA V ran, it loaded runtime {version}, which is not the one bundled with this app ({bundled}). Use Install or update runtime."),
            Verdict::NeverLoaded => "No GTA V session has loaded the runtime yet. Start the game to verify it.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(v: &str, h: &str) -> Identity { Identity { version: v.into(), sha256: h.into(), path: "p".into(), pid: 1, started_at: 0, overlay_build: "x".into() } }

    #[test]
    fn matrix() {
        let cur = Verdict::LoadedCurrent { version: "0.4.27".into() };
        assert_eq!(judge(Some("B"), "B", &Connection::Reported(id("0.4.27", "B")), None), cur);
        assert_eq!(judge(Some("A"), "B", &Connection::Reported(id("0.4.26", "A")), None), Verdict::LoadedOlder { version: "0.4.26".into() });
        // replaced on disk while the game ran
        assert_eq!(judge(Some("B"), "B", &Connection::Reported(id("0.4.26", "A")), None), Verdict::LoadedButFileChanged { loaded_version: "0.4.26".into() });
        assert_eq!(judge(Some("A"), "B", &Connection::Unreported, None), Verdict::LoadedUnreported);
        assert_eq!(judge(Some("B"), "B", &Connection::Silent, None), Verdict::NotLoaded);
        assert_eq!(judge(None, "B", &Connection::Silent, None), Verdict::NotInstalled);
        assert_eq!(judge(None, "B", &Connection::GameClosed, Some(&id("x", "B"))), Verdict::NotInstalled);
        assert_eq!(judge(Some("B"), "B", &Connection::GameClosed, Some(&id("0.4.27", "B"))), Verdict::LastSession { version: "0.4.27".into(), current: true });
        assert_eq!(judge(Some("B"), "B", &Connection::GameClosed, Some(&id("0.4.26", "A"))), Verdict::LastSession { version: "0.4.26".into(), current: false });
        assert_eq!(judge(Some("B"), "B", &Connection::GameClosed, None), Verdict::NeverLoaded);
    }

    #[test]
    fn attention_and_wording() {
        assert!(!Verdict::LoadedCurrent { version: "1".into() }.needs_attention());
        for v in [Verdict::LoadedUnreported, Verdict::NotLoaded, Verdict::NeverLoaded, Verdict::LoadedOlder { version: "1".into() }] { assert!(v.needs_attention(), "{v:?}"); }
        assert!(Verdict::LoadedUnreported.sentence("0.4.27").contains("outdated"));
        assert!(Verdict::LoadedCurrent { version: "0.4.27".into() }.sentence("0.4.27").starts_with("Verified"));
    }
}
