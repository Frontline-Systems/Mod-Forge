//! Structured logging: JSON lines in a daily-rotated file, with the user's
//! profile path redacted before anything is written or shown.

use mf_core::{Error, Result};
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::{fmt::MakeWriter, prelude::*, EnvFilter};

const FILE_PREFIX: &str = "modforge.log";

/// Keep this alive for the life of the app; dropping it flushes the log file.
pub struct LogGuard(#[allow(dead_code)] WorkerGuard);

/// Replacement rules: (text to find, replacement). Both the raw path and its
/// JSON-escaped form (backslashes doubled) are covered.
fn rules() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.trim_end_matches(['\\', '/']).to_string();
            if v.len() > 3 {
                out.push((v.replace('\\', "\\\\"), "%USERPROFILE%".to_string()));
                out.push((v, "%USERPROFILE%".to_string()));
            }
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
    out.dedup();
    out
}

/// Replace the user's profile folder with `%USERPROFILE%`.
pub fn redact(text: &str) -> String {
    redact_with(text, &rules())
}

fn redact_with(text: &str, rules: &[(String, String)]) -> String {
    let mut s = text.to_string();
    for (from, to) in rules {
        s = s.replace(from.as_str(), to);
    }
    s
}

#[derive(Clone)]
struct RedactMaker {
    inner: NonBlocking,
    rules: Arc<Vec<(String, String)>>,
}

struct RedactWriter {
    inner: NonBlocking,
    rules: Arc<Vec<(String, String)>>,
}

impl Write for RedactWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let redacted = redact_with(&String::from_utf8_lossy(buf), &self.rules);
        self.inner.write_all(redacted.as_bytes())?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl<'a> MakeWriter<'a> for RedactMaker {
    type Writer = RedactWriter;
    fn make_writer(&'a self) -> Self::Writer {
        RedactWriter { inner: self.inner.clone(), rules: self.rules.clone() }
    }
}

/// Start logging to `<log_dir>/modforge.log.<date>`. `level` is one of
/// error, warn, info, debug. Returns the guard that must be kept alive.
pub fn init(log_dir: &Path, level: &str) -> Result<LogGuard> {
    std::fs::create_dir_all(log_dir)
        .map_err(|e| Error::Io { context: "Could not create the log folder".into(), source: e })?;
    let appender = tracing_appender::rolling::daily(log_dir, FILE_PREFIX);
    let (nb, guard) = tracing_appender::non_blocking(appender);
    let maker = RedactMaker { inner: nb, rules: Arc::new(rules()) };
    let filter = EnvFilter::try_new(format!("{level},tao=warn,wry=warn")).unwrap_or_else(|_| EnvFilter::new("info"));
    let layer = tracing_subscriber::fmt::layer().json().with_ansi(false).with_writer(maker);
    // try_init: a second call (tests) must not panic.
    let _ = tracing_subscriber::registry().with(filter).with(layer).try_init();
    install_panic_hook();
    Ok(LogGuard(guard))
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(target: "panic", "panic: {info}");
        prev(info);
    }));
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    pub name: String,
    pub bytes: u64,
}

/// Log files, newest first.
pub fn list_logs(log_dir: &Path) -> Vec<LogFile> {
    let mut v: Vec<LogFile> = std::fs::read_dir(log_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(FILE_PREFIX).then(|| LogFile { name, bytes: e.metadata().map(|m| m.len()).unwrap_or(0) })
        })
        .collect();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

/// The last `max_lines` lines of the newest log file, redacted.
pub fn tail(log_dir: &Path, max_lines: usize) -> Vec<String> {
    let Some(newest) = list_logs(log_dir).into_iter().next() else { return vec![] };
    let Ok(text) = std::fs::read_to_string(log_dir.join(newest.name)) else { return vec![] };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|l| redact(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_raw_and_json_escaped_paths() {
        let rules = vec![
            (r"C:\\Users\\Joe".to_string(), "%USERPROFILE%".to_string()),
            (r"C:\Users\Joe".to_string(), "%USERPROFILE%".to_string()),
        ];
        let out = redact_with(r#"{"p":"C:\\Users\\Joe\\x"} and C:\Users\Joe\y"#, &rules);
        assert!(!out.contains("Joe"));
        assert_eq!(out.matches("%USERPROFILE%").count(), 2);
    }

    #[test]
    fn writes_structured_lines_to_file() {
        let d = tempfile::tempdir().unwrap();
        let guard = init(d.path(), "info").unwrap();
        tracing::info!(target: "test", "hello structured log");
        drop(guard); // flushes
        let lines = tail(d.path(), 10);
        assert!(lines.iter().any(|l| l.contains("hello structured log") && l.starts_with('{')));
        assert_eq!(list_logs(d.path()).len(), 1);
    }
}
