//! Local desktop <-> runtime protocol. Length-prefixed JSON frames (u32 LE). Transport (named pipe) is separate.
use crate::backend::{Character, GameInfo, ValueId};
use crate::compat::Verdict;
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const PIPE_NAME: &str = r"\\.\pipe\modforge-runtime-v1";
pub const MAX_FRAME: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Request {
    Hello { protocol: u32, #[serde(default)] token: String },
    Status,
    ActiveCharacter,
    Read { value: ValueId },
    /// `expected` is the value the user saw; the write is refused if the game now holds something else.
    Write { value: ValueId, expected: i64, new: i64 },
    SafeMode { on: bool },
    Diagnostics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Response {
    Hello { protocol: u32 },
    /// `identity` is what the loaded runtime says about itself. Runtimes older than 0.4.27 do not send it, which is itself the proof that an old runtime is loaded.
    Status { info: GameInfo, verdict: Verdict, safe_mode: bool, #[serde(default)] identity: Option<Identity> },
    ActiveCharacter { character: Character },
    Value { character: Character, value: i64 },
    Written { character: Character, value: i64 },
    Ok,
    Diagnostics { lines: Vec<String> },
    Error { code: String, message: String },
}

/// The loaded runtime's own identity, so the app can compare what is *running* in GTA V with what is installed and what is bundled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub version: String,
    /// SHA-256 of the `.asi` file this code was loaded from (hashed at start-up). Empty if the file could not be read.
    pub sha256: String,
    pub path: String,
    pub pid: u32,
    /// Unix seconds when the runtime started inside the game.
    pub started_at: u64,
    /// Which overlay renderer this build contains (see `mf-ingame::live::OVERLAY_BUILD`).
    pub overlay_build: String,
}

pub fn encode_frame<T: Serialize>(msg: &T) -> Result<Vec<u8>> {
    let body = serde_json::to_vec(msg).map_err(|e| Error::Other(e.to_string()))?;
    if body.len() > MAX_FRAME { return Err(Error::Invalid("Message too large.".into())); }
    let mut v = (body.len() as u32).to_le_bytes().to_vec();
    v.extend(body);
    Ok(v)
}

/// Returns the message and bytes consumed, or None if the frame is incomplete.
pub fn decode_frame<T: for<'a> Deserialize<'a>>(buf: &[u8]) -> Result<Option<(T, usize)>> {
    if buf.len() < 4 { return Ok(None); }
    let n = u32::from_le_bytes(buf[..4].try_into().unwrap()) as usize;
    if n > MAX_FRAME { return Err(Error::Invalid("Frame exceeds the size limit.".into())); }
    if buf.len() < 4 + n { return Ok(None); }
    let m = serde_json::from_slice(&buf[4..4 + n]).map_err(|e| Error::Invalid(format!("Bad message: {e}")))?;
    Ok(Some((m, 4 + n)))
}

/// Read exactly one framed message from a blocking stream.
pub fn read_message<T: for<'a> Deserialize<'a>, R: std::io::Read>(r: &mut R) -> Result<Option<T>> {
    let mut head = [0u8; 4];
    match r.read_exact(&mut head) { Ok(()) => {}, Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None), Err(e) => return Err(Error::Io { context: "Read failed".into(), source: e }) }
    let n = u32::from_le_bytes(head) as usize;
    if n > MAX_FRAME { return Err(Error::Invalid("Frame exceeds the size limit.".into())); }
    let mut body = vec![0u8; n];
    r.read_exact(&mut body).map_err(|e| Error::Io { context: "Read failed".into(), source: e })?;
    serde_json::from_slice(&body).map(Some).map_err(|e| Error::Invalid(format!("Bad message: {e}")))
}

pub fn write_message<T: Serialize, W: std::io::Write>(w: &mut W, msg: &T) -> Result<()> {
    let f = encode_frame(msg)?;
    w.write_all(&f).and_then(|_| w.flush()).map_err(|e| Error::Io { context: "Write failed".into(), source: e })
}

/// One request/response round trip over any blocking stream (a named pipe in the app; memory in tests).
pub fn call<S: std::io::Read + std::io::Write>(s: &mut S, req: &Request) -> Result<Response> {
    write_message(s, req)?;
    read_message::<Response, _>(s)?.ok_or_else(|| Error::Other("The runtime closed the connection.".into()))
}
