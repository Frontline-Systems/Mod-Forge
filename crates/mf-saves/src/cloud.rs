//! Interpreting the Save Cloud's public status endpoint.
//!
//! The desktop never assumes the service is up: "operational" is shown only when a valid status
//! document says so *and* it is fresh. Anything else is reported as what it is.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_STATUS_BYTES: usize = 64 * 1024;
/// A status document older than this is treated as stale.
pub const MAX_AGE_SECS: i64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudState {
    Operational,
    Degraded,
    Offline,
    Maintenance,
    NotConfigured,
    CapabilityUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Incident {
    pub title: String,
    #[serde(default)]
    pub since: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Workers {
    #[serde(default)]
    pub online: Option<u32>,
    #[serde(default)]
    pub total: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDoc {
    /// Seconds since the Unix epoch, as the server computed it.
    pub updated_at_unix: i64,
    pub updated_at: Option<String>,
    pub overall: CloudState,
    #[serde(default)]
    pub components: BTreeMap<String, CloudState>,
    #[serde(default)]
    pub capabilities: BTreeMap<String, CloudState>,
    #[serde(default)]
    pub incidents: Vec<Incident>,
    #[serde(default)]
    pub workers: Option<Workers>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStatus {
    pub state: CloudState,
    pub checked_at: Option<String>,
    pub message: Option<String>,
    pub status: Option<StatusDoc>,
}

pub fn not_configured() -> CloudStatus {
    CloudStatus { state: CloudState::NotConfigured, checked_at: None, message: Some("No Save Cloud address is set. Save Studio works fully offline.".into()), status: None }
}

pub fn offline(why: &str, now_iso: &str) -> CloudStatus {
    CloudStatus { state: CloudState::Offline, checked_at: Some(now_iso.into()), message: Some(why.into()), status: None }
}

/// Turn an HTTP result into a status. `now` is Unix seconds.
pub fn interpret(http_status: u16, body: &[u8], now: i64, now_iso: &str) -> CloudStatus {
    if !(200..300).contains(&http_status) {
        return offline(&format!("The service answered with HTTP {http_status}."), now_iso);
    }
    if body.len() > MAX_STATUS_BYTES {
        return offline("The status response was unexpectedly large and was ignored.", now_iso);
    }
    let doc: StatusDoc = match serde_json::from_slice(body) {
        Ok(d) => d,
        Err(_) => return offline("The service did not return a valid status document.", now_iso),
    };
    let age = now - doc.updated_at_unix;
    if age > MAX_AGE_SECS || age < -MAX_AGE_SECS {
        let mut st = offline("The status information is out of date, so it is not being trusted.", now_iso);
        st.status = Some(doc);
        return st;
    }
    CloudStatus { state: doc.overall, checked_at: Some(now_iso.into()), message: None, status: Some(doc) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(overall: &str, at: i64) -> Vec<u8> {
        format!(r#"{{"updatedAtUnix":{at},"updatedAt":null,"overall":"{overall}","capabilities":{{"ps5_processing":"capability_unavailable"}}}}"#).into_bytes()
    }

    #[test]
    fn fresh_operational_is_operational() {
        let s = interpret(200, &doc("operational", 1000), 1010, "t");
        assert_eq!(s.state, CloudState::Operational);
        assert_eq!(s.status.unwrap().capabilities["ps5_processing"], CloudState::CapabilityUnavailable);
    }
    /// Verbatim output of the real `save-cloud-api` /v1/status (captured during local testing).
    const REAL_SAMPLE: &str = r#"{"capabilities":{"echo":"offline","ps5_save_processing":"capability_unavailable"},"components":{"api":"operational","database":"operational","queue":"operational","workers":"not_configured"},"incidents":[],"overall":"operational","updatedAt":null,"updatedAtUnix":1797529335,"workers":{"online":0,"total":0}}"#;

    #[test]
    fn parses_the_real_server_output() {
        let at = 1797529335;
        let s = interpret(200, REAL_SAMPLE.as_bytes(), at + 3, "t");
        assert_eq!(s.state, CloudState::Operational);
        let d = s.status.unwrap();
        assert_eq!(d.components["workers"], CloudState::NotConfigured);
        assert_eq!(d.capabilities["ps5_save_processing"], CloudState::CapabilityUnavailable);
    }

    #[test]
    fn stale_status_is_never_operational() {
        let s = interpret(200, &doc("operational", 1000), 1000 + 4000, "t");
        assert_eq!(s.state, CloudState::Offline);
    }
    #[test]
    fn future_dated_status_is_not_trusted() {
        assert_eq!(interpret(200, &doc("operational", 99_999), 1000, "t").state, CloudState::Offline);
    }
    #[test]
    fn errors_and_garbage_are_offline() {
        assert_eq!(interpret(503, b"{}", 0, "t").state, CloudState::Offline);
        assert_eq!(interpret(200, b"<html>", 0, "t").state, CloudState::Offline);
        assert_eq!(interpret(200, &vec![b' '; MAX_STATUS_BYTES + 1], 0, "t").state, CloudState::Offline);
    }
    #[test]
    fn degraded_and_maintenance_pass_through() {
        assert_eq!(interpret(200, &doc("degraded", 5), 5, "t").state, CloudState::Degraded);
        assert_eq!(interpret(200, &doc("maintenance", 5), 5, "t").state, CloudState::Maintenance);
    }
    #[test]
    fn unknown_state_value_is_rejected() {
        assert_eq!(interpret(200, &doc("great", 5), 5, "t").state, CloudState::Offline);
    }
}
