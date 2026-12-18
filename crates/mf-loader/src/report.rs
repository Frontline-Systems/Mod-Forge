//! `last-run.json`: what the loader did this launch. Hand-written JSON (no serde, no extra dependencies in the game process).
use crate::plan::{Decision, Entry};

#[derive(Debug, Clone, Default)]
pub struct PluginRecord { pub dir: String, pub file: String, pub outcome: String, pub detail: String, pub sha256: String, pub size: u64, pub millis: u64 }

#[derive(Debug, Clone, Default)]
pub struct Report { pub loader_version: String, pub mode: String, pub mode_reason: String, pub battleye: bool, pub forwarded: bool, pub forward_error: String, pub plugins: Vec<PluginRecord> }

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"), c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)), c => o.push(c) } }
    o
}

pub fn skipped(e: &Entry) -> PluginRecord {
    let detail = match &e.decision { Decision::Skip(r) => r.clone(), Decision::Load => String::new() };
    PluginRecord { dir: e.dir.clone(), file: e.file.clone(), outcome: "skipped".into(), detail, ..Default::default() }
}

impl Report {
    pub fn to_json(&self) -> String {
        let plugins: Vec<String> = self.plugins.iter().map(|p| format!(
            "{{\"folder\":\"{}\",\"file\":\"{}\",\"outcome\":\"{}\",\"detail\":\"{}\",\"sha256\":\"{}\",\"size\":{},\"millis\":{}}}",
            esc(&p.dir), esc(&p.file), esc(&p.outcome), esc(&p.detail), esc(&p.sha256), p.size, p.millis)).collect();
        format!("{{\"schema\":1,\"loaderVersion\":\"{}\",\"mode\":\"{}\",\"modeReason\":\"{}\",\"battleye\":{},\"forwarded\":{},\"forwardError\":\"{}\",\"plugins\":[{}]}}\n",
            esc(&self.loader_version), esc(&self.mode), esc(&self.mode_reason), self.battleye, self.forwarded, esc(&self.forward_error), plugins.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_is_escaped_and_valid_shape() {
        let r = Report { loader_version: "1".into(), mode: "normal".into(), plugins: vec![PluginRecord { file: "a\"b\\c\n.asi".into(), outcome: "ok".into(), ..Default::default() }], ..Default::default() };
        let j = r.to_json();
        assert!(j.contains("a\\\"b\\\\c\\n.asi"));
        assert!(j.starts_with("{\"schema\":1") && j.trim_end().ends_with('}'));
    }
}
