//! Crash reporting (P1-1c): a process-wide panic hook that writes a crash
//! record into the app log dir, drained exactly once by the frontend on the
//! next start (`vanta_crash_take`, take semantics like `vanta_deep_link_take`).
//!
//! No network, no telemetry. The record holds the app version, the panic
//! message and the source location — engine invariant: panic messages never
//! contain record contents, so the file is safe to paste into a bug report.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// App version baked at compile time — the record always says which build died.
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Crash-record filename prefix. `drain_reports_in` only touches
/// `CRASH_PREFIX*.log` — a foreign file in the log dir is never read or deleted.
const CRASH_PREFIX: &str = "vantadb-crash-";

/// Human-readable crash record. Pure — unit-tested.
pub fn format_crash_report(message: &str, location: &str) -> String {
    format!("VantaDB Studio v{APP_VERSION} — crash report\nmessage: {message}\nlocation: {location}\n")
}

/// Filename for a crash record. Epoch seconds keep records sortable; two
/// panics in the same second share a process (the second aborts it), so one
/// file per second is enough.
pub fn crash_filename(now_secs: u64) -> String {
    format!("{CRASH_PREFIX}{now_secs}.log")
}

/// Install the process-wide panic hook for `log_dir`. The previous hook still
/// runs first (stderr keeps working); the record write is best-effort — a
/// hook must never panic itself, so every fallible step is `let _ =`.
pub fn install_panic_hook(log_dir: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        prev(info);
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| {
                info.payload()
                    .downcast_ref::<String>()
                    .map(|s| s.as_str())
            })
            .unwrap_or("<non-string panic payload>");
        let loc = info
            .location()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "<unknown location>".to_string());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = std::fs::create_dir_all(&log_dir);
        let _ = std::fs::write(log_dir.join(crash_filename(now)), format_crash_report(msg, &loc));
    }));
}

/// Drain crash records in `dir`: returns `(name, content)` oldest-first and
/// DELETES them. Only `CRASH_PREFIX*.log` files are touched.
pub fn drain_reports_in(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return out, // missing log dir = clean start, not an error
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(CRASH_PREFIX) && n.ends_with(".log"))
        .collect();
    names.sort();
    for name in names {
        let path = dir.join(&name);
        if let Ok(content) = std::fs::read_to_string(&path) {
            let _ = std::fs::remove_file(&path);
            out.push((name, content));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_contains_version_message_and_location() {
        let r = format_crash_report("index out of bounds", "src/graph.rs:12");
        assert!(r.contains(env!("CARGO_PKG_VERSION")), "{r}");
        assert!(r.contains("index out of bounds"), "{r}");
        assert!(r.contains("src/graph.rs:12"), "{r}");
    }

    #[test]
    fn filename_is_prefixed_log() {
        assert_eq!(crash_filename(1_700_000_000), "vantadb-crash-1700000000.log");
    }

    #[test]
    fn drain_returns_sorted_and_deletes_only_crash_files() {
        let dir = std::env::temp_dir().join(format!(
            "vantadb-crash-test-{}-drain",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("vantadb-crash-200.log"), "second").expect("write");
        std::fs::write(dir.join("vantadb-crash-100.log"), "first").expect("write");
        std::fs::write(dir.join("unrelated.txt"), "keep me").expect("write");

        let drained = drain_reports_in(&dir);
        assert_eq!(
            drained,
            vec![
                ("vantadb-crash-100.log".to_string(), "first".to_string()),
                ("vantadb-crash-200.log".to_string(), "second".to_string()),
            ]
        );
        // Crash files gone, foreign file untouched.
        assert!(!dir.join("vantadb-crash-100.log").exists());
        assert!(!dir.join("vantadb-crash-200.log").exists());
        assert!(dir.join("unrelated.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drain_missing_dir_is_empty() {
        let dir = std::env::temp_dir().join(format!(
            "vantadb-crash-test-{}-missing",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(drain_reports_in(&dir).is_empty());
    }
}
