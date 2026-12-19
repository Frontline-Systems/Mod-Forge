//! Ties backend, compatibility decision, plugins, events and diagnostics together.
use crate::backend::{GameBackend, ValueId};
use crate::compat::{decide, BuildRegistry};
use crate::events::EventBus;
use crate::plugin::PluginHost;
use crate::protocol::{Request, Response, PROTOCOL_VERSION};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const LOG_CAP: usize = 200;
/// A reconnect within this long of the previous client leaving is treated as the same client session (the desktop app polls every few seconds) and is not logged again.
const QUIET_GAP: Duration = Duration::from_secs(60);

pub struct Runtime<B: GameBackend> {
    pub backend: B,
    pub registry: BuildRegistry,
    pub plugins: PluginHost,
    pub events: EventBus,
    /// Set by the host once at start-up; reported in every Status reply.
    pub identity: Option<crate::protocol::Identity>,
    log: VecDeque<String>,
    noted: u64,
    persisted: u64,
    connections: u64,
    last_client_end: Option<Instant>,
    quiet_gap: Duration,
}

fn err(code: &str, m: impl Into<String>) -> Response { Response::Error { code: code.into(), message: m.into() } }

impl<B: GameBackend> Runtime<B> {
    pub fn new(backend: B, registry: BuildRegistry) -> Self {
        Self { backend, registry, plugins: PluginHost::default(), events: EventBus::default(), identity: None, log: VecDeque::new(), noted: 0, persisted: 0, connections: 0, last_client_end: None, quiet_gap: QUIET_GAP }
    }
    fn note(&mut self, s: impl Into<String>) { if self.log.len() == LOG_CAP { self.log.pop_front(); } self.log.push_back(s.into()); self.noted += 1; }

    /// Lines noted since the last call, oldest first, each returned exactly once (for writing to the log file).
    /// If more than the ring holds arrived in between, the oldest are gone and only what remains is returned.
    pub fn take_unpersisted(&mut self) -> Vec<String> {
        let first_held = self.noted - self.log.len() as u64;
        let from = self.persisted.max(first_held);
        let skip = (from - first_held) as usize;
        let out: Vec<String> = self.log.iter().skip(skip).cloned().collect();
        self.persisted = self.noted;
        out
    }

    #[cfg(test)]
    fn set_quiet_gap(&mut self, d: Duration) { self.quiet_gap = d; }

    pub fn handle(&mut self, req: Request) -> Response {
        match req {
            Request::Hello { protocol, .. } => if protocol == PROTOCOL_VERSION { Response::Hello { protocol } } else { err("protocol", format!("Runtime speaks protocol {PROTOCOL_VERSION}, app sent {protocol}.")) },
            Request::Diagnostics => Response::Diagnostics { lines: self.log.iter().cloned().collect() },
            Request::SafeMode { on } => { self.plugins.set_safe_mode(on); self.note(format!("safe mode {}", if on { "on" } else { "off" })); Response::Ok }
            Request::Status => match self.backend.info() {
                Ok(info) => { let verdict = decide(&self.registry, &info); Response::Status { info, verdict, safe_mode: self.plugins.safe_mode, identity: self.identity.clone() } }
                Err(e) => err("backend", e.to_string()),
            },
            Request::ActiveCharacter => self.gated(false, |s| s.backend.active_character().map(|c| Response::ActiveCharacter { character: c })),
            Request::Read { value } => self.gated(false, |s| { let c = s.backend.active_character()?; let v = s.backend.read(c, value)?; Ok(Response::Value { character: c, value: v }) }),
            Request::Write { value, expected, new } => self.gated(true, |s| s.write(value, expected, new)),
        }
    }

    fn gated(&mut self, write: bool, f: impl FnOnce(&mut Self) -> mf_core::Result<Response>) -> Response {
        let info = match self.backend.info() { Ok(i) => i, Err(e) => return err("backend", e.to_string()) };
        let verdict = decide(&self.registry, &info);
        if !verdict.allows_read() { self.note("refused: blocked"); return err("blocked", format!("{verdict:?}")); }
        if write {
            if self.plugins.safe_mode { self.note("write refused: safe mode"); return err("safe_mode", "Safe mode is on."); }
            if !verdict.allows_write() { self.note("write refused: unverified build"); return err("unverified", "Writes are disabled until this game build is verified."); }
        }
        match f(self) { Ok(r) => r, Err(e) => { self.note(format!("error: {e}")); err("failed", e.to_string()) } }
    }

    fn write(&mut self, value: ValueId, expected: i64, new: i64) -> mf_core::Result<Response> {
        if new < 0 || new > i32::MAX as i64 { return Err(mf_core::Error::Invalid("Value is outside the range the game accepts.".into())); }
        let who = self.backend.active_character()?;
        let current = self.backend.read(who, value)?;
        if current != expected { return Err(mf_core::Error::Invalid(format!("The game now holds {current}, not {expected}. Nothing was changed."))); }
        self.backend.write(who, value, new)?;
        let after = self.backend.read(who, value)?;
        if after != new { return Err(mf_core::Error::Other(format!("Write did not stick: game reports {after}."))); }
        self.note(format!("wrote {value:?} {current} -> {after}"));
        let _ = self.events.publish("value.changed", &format!("{value:?}"));
        Ok(Response::Written { character: who, value: after })
    }
}

impl<B: GameBackend> Runtime<B> {
    pub fn log_line(&mut self, s: impl Into<String>) { self.note(s); }

    /// Serve one connection until it closes. The first message must be a Hello with the right token.
    /// Any other first message, a wrong token or a protocol mismatch ends the connection.
    pub fn serve<S: std::io::Read + std::io::Write>(&mut self, s: &mut S, token: &str) -> mf_core::Result<()> {
        use crate::protocol::{read_message, write_message};
        let logged = match read_message::<Request, _>(s)? {
            Some(Request::Hello { protocol, token: t }) if t == token && protocol == PROTOCOL_VERSION => {
                write_message(s, &Response::Hello { protocol })?;
                self.connections += 1;
                let logged = self.last_client_end.map(|t| t.elapsed() >= self.quiet_gap).unwrap_or(true);
                if logged { self.note(format!("client connected (connection {} since the game started)", self.connections)); }
                logged
            }
            Some(_) => { self.note("connection refused: bad hello or token"); write_message(s, &err("auth", "Hello with the correct token is required first."))?; return Ok(()); }
            None => return Ok(()),
        };
        while let Some(req) = read_message::<Request, _>(s)? {
            let resp = self.handle(req);
            write_message(s, &resp)?;
        }
        self.last_client_end = Some(Instant::now());
        if logged { self.note("client disconnected"); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{Character, MockBackend};
    use crate::compat::{BuildRegistry, KnownBuild, Verdict};
    use crate::plugin::{Manifest, State, MAX_FAULTS};
    use crate::protocol::{decode_frame, encode_frame};

    fn verified() -> BuildRegistry { BuildRegistry { builds: vec![KnownBuild { game: "gta5".into(), edition: "legacy".into(), build_hash: "mock".into(), label: "test".into() }] } }
    fn rt() -> Runtime<MockBackend> { Runtime::new(MockBackend::new(), verified()) }
    fn man(id: &str) -> Manifest { Manifest { id: id.into(), name: id.into(), version: "1".into(), api_version: 1, permissions: vec!["read.cash".into()] } }

    #[test]
    fn money_milestone_flow_on_synthetic_backend() {
        let mut r = rt();
        assert!(matches!(r.handle(Request::Hello { protocol: 1, token: String::new() }), Response::Hello { .. }));
        match r.handle(Request::Status) { Response::Status { info, verdict, .. } => { assert!(info.synthetic); assert_eq!(verdict, Verdict::Supported); } x => panic!("{x:?}") }
        assert!(matches!(r.handle(Request::ActiveCharacter), Response::ActiveCharacter { character: Character::Franklin }));
        assert!(matches!(r.handle(Request::Read { value: ValueId::Cash }), Response::Value { value: 2_000, .. }));
        assert!(matches!(r.handle(Request::Write { value: ValueId::Cash, expected: 2_000, new: 50_000 }), Response::Written { value: 50_000, .. }));
        assert!(matches!(r.handle(Request::Read { value: ValueId::Cash }), Response::Value { value: 50_000, .. }));
    }

    #[test]
    fn stale_expectation_and_bad_range_are_refused() {
        let mut r = rt();
        assert!(matches!(r.handle(Request::Write { value: ValueId::Cash, expected: 1, new: 5 }), Response::Error { .. }));
        assert!(matches!(r.handle(Request::Write { value: ValueId::Cash, expected: 2_000, new: -1 }), Response::Error { .. }));
        assert_eq!(r.backend.cash[1], 2_000);
    }

    #[test]
    fn unknown_build_is_read_only_and_online_or_anticheat_blocks_everything() {
        let mut r = Runtime::new(MockBackend::new(), BuildRegistry::default());
        assert!(matches!(r.handle(Request::Read { value: ValueId::Cash }), Response::Value { .. }));
        assert!(matches!(r.handle(Request::Write { value: ValueId::Cash, expected: 2_000, new: 9 }), Response::Error { ref code, .. } if code == "unverified"));
        let mut r = rt(); r.backend.info.online = true;
        assert!(matches!(r.handle(Request::Read { value: ValueId::Cash }), Response::Error { ref code, .. } if code == "blocked"));
        let mut r = rt(); r.backend.info.battleye_active = true;
        assert!(matches!(r.handle(Request::ActiveCharacter), Response::Error { ref code, .. } if code == "blocked"));
        let mut r = rt(); r.backend.info.edition = "enhanced".into();
        assert!(matches!(r.handle(Request::ActiveCharacter), Response::Error { ref code, .. } if code == "blocked"));
    }

    #[test]
    fn safe_mode_refuses_writes_and_disables_plugins() {
        let mut r = rt();
        r.plugins.install(man("a")).unwrap(); r.plugins.enable("a").unwrap();
        r.handle(Request::SafeMode { on: true });
        assert_eq!(r.plugins.list()[0].state, State::Disabled);
        assert!(r.plugins.enable("a").is_err());
        assert!(matches!(r.handle(Request::Write { value: ValueId::Cash, expected: 2_000, new: 9 }), Response::Error { ref code, .. } if code == "safe_mode"));
    }

    #[test]
    fn plugin_faults_isolate_one_plugin_and_reload_recovers() {
        let mut h = PluginHost::default();
        h.install(man("a")).unwrap(); h.install(man("b")).unwrap(); h.enable("a").unwrap(); h.enable("b").unwrap();
        for _ in 0..MAX_FAULTS { h.report_fault("a").unwrap(); }
        assert_eq!(h.list()[0].state, State::Faulted);
        assert_eq!(h.list()[1].state, State::Enabled);
        assert!(h.enable("a").is_err());
        h.reload("a").unwrap();
        assert_eq!(h.list()[0].state, State::Enabled);
        assert!(h.has_permission("a", "read.cash") && !h.has_permission("a", "write.cash"));
        assert!(h.install(Manifest { api_version: 9, ..man("c") }).is_err());
        assert!(h.install(Manifest { permissions: vec!["root".into()], ..man("d") }).is_err());
        assert!(h.install(man("a")).is_err());
    }

    #[test]
    fn event_handler_panic_is_contained() {
        let mut r = rt();
        r.events.subscribe("value.changed", "bad", Box::new(|_| panic!("boom")));
        let faulted = r.events.publish("value.changed", "x");
        assert_eq!(faulted, vec!["bad".to_string()]);
    }

    #[test]
    fn frames_round_trip_partial_and_oversize() {
        let f = encode_frame(&Request::Write { value: ValueId::Cash, expected: 1, new: 2 }).unwrap();
        assert!(decode_frame::<Request>(&f[..f.len() - 1]).unwrap().is_none());
        let (m, used): (Request, usize) = decode_frame(&f).unwrap().unwrap();
        assert_eq!(used, f.len());
        assert_eq!(m, Request::Write { value: ValueId::Cash, expected: 1, new: 2 });
        let mut big = ((1u32 << 20) + 1).to_le_bytes().to_vec(); big.extend([0u8; 8]);
        assert!(decode_frame::<Request>(&big).is_err());
        assert!(decode_frame::<Request>(&[4, 0, 0, 0, b'n', b'o', b'p', b'e']).is_err());
    }
}

#[cfg(test)]
mod serve_tests {
    use super::*;
    use crate::backend::MockBackend;
    use crate::protocol::{call, encode_frame};
    use std::io::{Cursor, Read, Write};

    /// In-memory duplex: reads from a prepared input, collects output.
    struct Duplex { input: Cursor<Vec<u8>>, output: Vec<u8> }
    impl Read for Duplex { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.input.read(b) } }
    impl Write for Duplex { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.output.extend_from_slice(b); Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }

    fn script(reqs: &[Request]) -> Duplex {
        let mut v = vec![]; for r in reqs { v.extend(encode_frame(r).unwrap()); }
        Duplex { input: Cursor::new(v), output: vec![] }
    }
    fn replies(d: &Duplex) -> Vec<Response> {
        let mut c = Cursor::new(d.output.clone()); let mut out = vec![];
        while let Some(r) = crate::protocol::read_message::<Response, _>(&mut c).unwrap() { out.push(r); } out
    }

    #[test]
    fn wrong_token_is_refused_and_nothing_else_is_answered() {
        let mut rt = Runtime::new(MockBackend::new(), BuildRegistry::default());
        let mut d = script(&[Request::Hello { protocol: 1, token: "nope".into() }, Request::Read { value: ValueId::Cash }]);
        rt.serve(&mut d, "secret").unwrap();
        let r = replies(&d);
        assert_eq!(r.len(), 1);
        assert!(matches!(r[0], Response::Error { ref code, .. } if code == "auth"));
        let _ = call::<Duplex>; // client helper exists
    }

    #[test]
    fn correct_token_then_requests_are_answered_in_order() {
        let mut rt = Runtime::new(MockBackend::new(), BuildRegistry::default());
        let mut d = script(&[Request::Hello { protocol: 1, token: "secret".into() }, Request::Status, Request::Diagnostics]);
        rt.serve(&mut d, "secret").unwrap();
        let r = replies(&d);
        assert_eq!(r.len(), 3);
        assert!(matches!(r[0], Response::Hello { .. }) && matches!(r[1], Response::Status { .. }) && matches!(r[2], Response::Diagnostics { .. }));
    }

    #[test]
    fn frequent_short_connections_are_logged_once_not_every_time() {
        let mut rt = Runtime::new(MockBackend::new(), BuildRegistry::default());
        for _ in 0..20 { let mut d = script(&[Request::Hello { protocol: 1, token: "t".into() }, Request::Status]); rt.serve(&mut d, "t").unwrap(); }
        let lines = rt.take_unpersisted();
        assert_eq!(lines.iter().filter(|l| l.starts_with("client connected")).count(), 1, "{lines:?}");
        assert_eq!(lines.iter().filter(|l| *l == "client disconnected").count(), 1, "{lines:?}");
        assert!(rt.take_unpersisted().is_empty(), "lines must be returned only once");
    }

    #[test]
    fn a_client_returning_after_the_quiet_gap_is_logged_again() {
        let mut rt = Runtime::new(MockBackend::new(), BuildRegistry::default());
        rt.set_quiet_gap(Duration::ZERO);
        for _ in 0..3 { let mut d = script(&[Request::Hello { protocol: 1, token: "t".into() }]); rt.serve(&mut d, "t").unwrap(); }
        assert_eq!(rt.take_unpersisted().iter().filter(|l| l.starts_with("client connected")).count(), 3);
    }

    #[test]
    fn unpersisted_lines_come_out_in_order_once_and_survive_ring_overflow() {
        let mut rt = Runtime::new(MockBackend::new(), BuildRegistry::default());
        rt.log_line("a"); rt.log_line("b");
        assert_eq!(rt.take_unpersisted(), vec!["a", "b"]);
        rt.log_line("c");
        assert_eq!(rt.take_unpersisted(), vec!["c"]);
        for i in 0..(LOG_CAP + 10) { rt.log_line(format!("n{i}")); }
        let out = rt.take_unpersisted();
        assert_eq!(out.len(), LOG_CAP);
        assert_eq!(out.first().unwrap(), "n10");
        assert_eq!(out.last().unwrap(), &format!("n{}", LOG_CAP + 9));
    }

    #[test]
    fn status_reports_the_runtime_identity_and_old_replies_without_it_still_parse() {
        use crate::protocol::Identity;
        let mut r = Runtime::new(crate::backend::MockBackend::default(), BuildRegistry::default());
        r.identity = Some(Identity { version: "0.4.27".into(), sha256: "ab".into(), path: "x.asi".into(), pid: 7, started_at: 1, overlay_build: "o".into() });
        match r.handle(Request::Status) { Response::Status { identity: Some(i), .. } => assert_eq!(i.version, "0.4.27"), x => panic!("{x:?}") }
        // a reply from an older runtime has no identity field
        let mut v = serde_json::to_value(r.handle(Request::Status)).unwrap();
        v.as_object_mut().unwrap().remove("identity");
        match serde_json::from_value::<Response>(v) { Ok(Response::Status { identity, .. }) => assert!(identity.is_none()), x => panic!("{x:?}") }
    }
}
