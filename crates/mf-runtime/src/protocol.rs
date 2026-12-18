//! Local desktop <-> runtime protocol. Length-prefixed JSON frames (u32 LE). Transport (named pipe) is separate.
use crate::backend::{Character, GameInfo, ValueId};
use crate::compat::Verdict;
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Request {
    Hello { protocol: u32 },
    Status,
    ActiveCharacter,
    Read { value: ValueId },
    /// `expected` is the value the user saw; the write is refused if the game now holds something else.
    Write { value: ValueId, expected: i64, new: i64 },
    SafeMode { on: bool },
    Diagnostics,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Response {
    Hello { protocol: u32 },
    Status { info: GameInfo, verdict: Verdict, safe_mode: bool },
    ActiveCharacter { character: Character },
    Value { character: Character, value: i64 },
    Written { character: Character, value: i64 },
    Ok,
    Diagnostics { lines: Vec<String> },
    Error { code: String, message: String },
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
