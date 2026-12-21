//! Operational telemetry: an opt-in aggregate payload (TEC-09) and a
//! local-only install-loop event log (DEF-08).
//!
//! # Privacy and Governance Guarantees
//! - **Remote is strictly opt-in**: network telemetry is disabled by default. It only
//!   activates when `VANTADB_TELEMETRY=1` or `VANTADB_TELEMETRY=true` is explicitly set.
//! - **Do-Not-Track respect**: If `DO_NOT_TRACK=1` is set in the environment, telemetry
//!   is forcefully disabled, overriding any opt-in flag.
//! - **Zero data payload leakage**: Never inspects, extracts, stores, or transmits
//!   record payloads, vectors, namespaces, metadata keys, or user identifiers.
//! - **Operational aggregates only**: Captures runtime environment metadata (OS, architecture,
//!   engine version, storage backend type, and process uptime).
//!
//! # Local install-loop event log (DEF-08, `DISTRIBUTION.md` §6)
//! - **Local only**: [`crate::telemetry::TelemetryEvent`] lines are appended to
//!   `~/.vantadb/telemetry-events.jsonl`; nothing is transmitted and this
//!   module contains no network client.
//! - **On from install, opt-out**: the local log is written by default (rule 2,
//!   "local first"); `DO_NOT_TRACK` or `VANTADB_TELEMETRY=0` disables it. Remote
//!   transmission keeps its own opt-in above.
//! - **Deletable**: `rm ~/.vantadb/telemetry-events.jsonl` (POSIX) or
//!   `Remove-Item "$HOME\.vantadb\telemetry-events.jsonl"` (PowerShell).
//! - **Capped**: the log stops growing at [`crate::telemetry::MAX_TELEMETRY_EVENTS_BYTES`].
//! - **Not implemented here** (tracked as FINDs): consent/revocation surface and
//!   receiver-side retention (O3), server-side correlation (O2), and the
//!   `first_recall` call site (the recall path lives in `vanta-memory`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Operational telemetry payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryPayload {
    /// Schema version for telemetry records.
    pub schema_version: &'static str,
    /// VantaDB engine crate version.
    pub engine_version: &'static str,
    /// Host operating system (`linux`, `windows`, `macos`, etc.).
    pub os: &'static str,
    /// Host CPU architecture (`x86_64`, `aarch64`, etc.).
    pub arch: &'static str,
    /// Active storage engine backend (`fjall`, `memory`, `rocksdb`).
    pub storage_backend: String,
    /// Total process uptime in seconds.
    pub uptime_seconds: u64,
}

/// Pure evaluation of telemetry opt-in status from explicit environment values.
///
/// Returns `true` ONLY IF:
/// 1. `vantadb_telemetry` is `"1"` or `"true"` (case-insensitive).
/// 2. `do_not_track` is NOT `"1"` or `"true"`.
pub fn is_telemetry_enabled_from(
    do_not_track: Option<&str>,
    vantadb_telemetry: Option<&str>,
) -> bool {
    !is_truthy(do_not_track) && is_truthy(vantadb_telemetry)
}

/// Trimmed, lower-cased copy of an environment value (case-insensitive flags).
fn normalized(value: Option<&str>) -> Option<String> {
    value.map(|v| v.trim().to_lowercase())
}

/// Whether an environment flag is ON (`1` or `true`, case-insensitive).
fn is_truthy(value: Option<&str>) -> bool {
    matches!(normalized(value).as_deref(), Some("1") | Some("true"))
}

/// Whether the **local** JSONL event log is enabled.
///
/// Local logging is on by default — it is local-only, which is what
/// `DISTRIBUTION.md` §6 rule 2 asks from install — and is disabled by
/// `DO_NOT_TRACK` or `VANTADB_TELEMETRY=0`/`false`. This is deliberately
/// separate from [`is_telemetry_enabled_from`], which governs *remote* opt-in
/// (OFF by default) and is what the diagnostics snapshot reports.
pub fn is_local_logging_enabled_from(
    do_not_track: Option<&str>,
    vantadb_telemetry: Option<&str>,
) -> bool {
    !is_truthy(do_not_track)
        && !matches!(
            normalized(vantadb_telemetry).as_deref(),
            Some("0") | Some("false")
        )
}

/// Evaluates whether operational telemetry is active under current process environment.
pub fn is_telemetry_enabled() -> bool {
    let dnt = std::env::var("DO_NOT_TRACK").ok();
    let tel = std::env::var("VANTADB_TELEMETRY").ok();
    is_telemetry_enabled_from(dnt.as_deref(), tel.as_deref())
}

/// Builds an anonymous telemetry report given explicit opt-in inputs.
pub fn build_telemetry_payload_from(
    do_not_track: Option<&str>,
    vantadb_telemetry: Option<&str>,
    backend: &str,
    uptime_seconds: u64,
) -> Option<TelemetryPayload> {
    if !is_telemetry_enabled_from(do_not_track, vantadb_telemetry) {
        return None;
    }

    Some(TelemetryPayload {
        schema_version: "1.0.0",
        engine_version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        storage_backend: backend.to_string(),
        uptime_seconds,
    })
}

/// Builds an anonymous telemetry report if telemetry is enabled in the current environment.
/// Returns `None` if disabled or blocked by Do-Not-Track.
pub fn build_telemetry_payload(backend: &str, uptime_seconds: u64) -> Option<TelemetryPayload> {
    let dnt = std::env::var("DO_NOT_TRACK").ok();
    let tel = std::env::var("VANTADB_TELEMETRY").ok();
    build_telemetry_payload_from(dnt.as_deref(), tel.as_deref(), backend, uptime_seconds)
}

// ── Local install-loop event log (DEF-08) ─────────────────────────────

/// Wire schema of one local event-log line (JSONL).
pub const TELEMETRY_EVENT_SCHEMA_VERSION: &str = "1.0.0";

/// File name of the local event log inside the VantaDB data dir (`~/.vantadb`).
pub const TELEMETRY_EVENTS_FILE: &str = "telemetry-events.jsonl";

/// Hard cap of the local event log. Past it the writer stops appending: the
/// log is a diagnostic trail, not a data store, and must never grow without
/// bound (`memory-budget.md` rule 4). Delete the file to start over.
pub const MAX_TELEMETRY_EVENTS_BYTES: u64 = 1024 * 1024;

/// The closed set of install-loop events (DEF-08, `DISTRIBUTION.md` §6).
///
/// Exactly three variants, each with whitelisted fields only: closed enums,
/// compile-time constants (`&'static str` from `env!`/`std::env::consts`) and
/// numbers. No variant accepts runtime text, so memory content, query text,
/// paths, host names or identifiers have no field to travel in from any call
/// site.
///
/// Deliberately not `#[non_exhaustive]`: the set is closed by the privacy spec
/// and a new variant is a wire-format change that must pass the P2-01 review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum TelemetryEvent {
    /// Install path exited 0.
    InstallCompleted {
        /// VantaDB version installed.
        version: &'static str,
        /// Host operating system.
        os: &'static str,
        /// Host CPU architecture.
        arch: &'static str,
        /// How the user installed.
        channel: InstallChannel,
    },
    /// First successful retrieval in a session.
    FirstRecall {
        /// Rounded retrieval latency in milliseconds.
        latency_ms: u64,
        /// Retrieval strategy that produced the hit.
        mode: RecallMode,
    },
    /// The deterministic dummy embedding fallback activated.
    FallbackUsed {
        /// What degraded.
        reason: FallbackReason,
        /// Where it was observed, when the caller knows its surface.
        #[serde(skip_serializing_if = "Option::is_none")]
        surface: Option<FallbackSurface>,
    },
}

/// Install channel that produced [`TelemetryEvent::InstallCompleted`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallChannel {
    /// Shell / PowerShell one-liner installer.
    #[serde(rename = "one-liner")]
    OneLiner,
    /// `pip install` path.
    Pip,
    /// `npm install` path.
    Npm,
}

/// Retrieval strategy of [`TelemetryEvent::FirstRecall`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallMode {
    /// Dense vector leg.
    Vector,
    /// Lexical/text leg.
    Text,
    /// Fused hybrid result.
    Hybrid,
}

/// What degraded when [`TelemetryEvent::FallbackUsed`] fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackReason {
    /// ONNX Runtime shared library missing, incompatible or unloadable.
    Dylib,
    /// Model weights present but unusable, or the memory budget skipped the session.
    Model,
    /// Runtime API could not be initialized.
    Api,
}

/// User-facing surface that observed the fallback, when it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackSurface {
    /// `vanta-cli`.
    Cli,
    /// `vantadb-mcp`.
    Mcp,
}

/// One JSONL line: the schema tag plus the flattened closed event.
#[derive(Serialize)]
struct EventLine<'a> {
    schema_version: &'static str,
    #[serde(flatten)]
    event: &'a TelemetryEvent,
}

/// Append `event` to the local JSONL log, best effort.
///
/// Never fails the caller and never panics: an unwritable home, a full disk or
/// a capped log are silently skipped. It never opens a socket.
pub fn record_event(event: TelemetryEvent) {
    let _ = try_record_event(&event);
}

fn try_record_event(event: &TelemetryEvent) -> std::io::Result<bool> {
    let dnt = std::env::var("DO_NOT_TRACK").ok();
    let tel = std::env::var("VANTADB_TELEMETRY").ok();
    let Some(base) = home_data_dir() else {
        return Ok(false);
    };
    try_record_event_at(&base, event, dnt.as_deref(), tel.as_deref())
}

/// Gate + append against an explicit base dir (drivable from tests without
/// mutating the process environment). `Ok(false)` = disabled by opt-out.
fn try_record_event_at(
    base_dir: &Path,
    event: &TelemetryEvent,
    do_not_track: Option<&str>,
    vantadb_telemetry: Option<&str>,
) -> std::io::Result<bool> {
    if !is_local_logging_enabled_from(do_not_track, vantadb_telemetry) {
        return Ok(false);
    }
    append_event_to(base_dir, event)?;
    Ok(true)
}

/// Append one JSONL line for `event` under `base_dir`, creating it if needed.
///
/// Skips the write when the log would exceed [`crate::telemetry::MAX_TELEMETRY_EVENTS_BYTES`]
/// (best effort: two concurrent writers can still overshoot by one line
/// between the check and the append). The line goes out in a single
/// `write_all` on an `O_APPEND` handle, so concurrent writers interleave at
/// line granularity where append is atomic. [`record_event`] is the only
/// entry point and discards every error.
///
/// # Errors
///
/// Returns the underlying [`std::io::Error`] when the directory cannot be
/// created or the file cannot be opened/written.
fn append_event_to(base_dir: &Path, event: &TelemetryEvent) -> std::io::Result<()> {
    let path = base_dir.join(TELEMETRY_EVENTS_FILE);
    let mut line = event_line(event)?;
    line.push('\n');
    let current = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if current + line.len() as u64 > MAX_TELEMETRY_EVENTS_BYTES {
        return Ok(());
    }
    std::fs::create_dir_all(base_dir)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    use std::io::Write;
    file.write_all(line.as_bytes())
}

fn event_line(event: &TelemetryEvent) -> std::io::Result<String> {
    serde_json::to_string(&EventLine {
        schema_version: TELEMETRY_EVENT_SCHEMA_VERSION,
        event,
    })
    .map_err(std::io::Error::other)
}

/// `~/.vantadb`, the VantaDB data dir.
///
/// `config.rs` resolves the same base for model discovery, but its helper is
/// private and that module is outside this task's zone: the two `utils` calls
/// are reused here rather than duplicated logic.
fn home_data_dir() -> Option<PathBuf> {
    let home = crate::utils::env_chain(std::env::var_os("HOME"), std::env::var_os("USERPROFILE"));
    crate::utils::env_value(home).map(|h| PathBuf::from(h).join(".vantadb"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_default_disabled() {
        assert!(!is_telemetry_enabled_from(None, None));
        assert!(build_telemetry_payload_from(None, None, "fjall", 100).is_none());
    }

    #[test]
    fn test_telemetry_opt_in_activation() {
        assert!(is_telemetry_enabled_from(None, Some("1")));
        assert!(is_telemetry_enabled_from(None, Some("true")));
        assert!(is_telemetry_enabled_from(None, Some("TRUE")));

        let payload = build_telemetry_payload_from(None, Some("1"), "fjall", 42)
            .expect("should produce payload");
        assert_eq!(payload.schema_version, "1.0.0");
        assert_eq!(payload.storage_backend, "fjall");
        assert_eq!(payload.uptime_seconds, 42);
        assert_eq!(payload.os, std::env::consts::OS);
    }

    #[test]
    fn test_telemetry_honors_do_not_track() {
        // DO_NOT_TRACK takes strict precedence over opt-in
        assert!(!is_telemetry_enabled_from(Some("1"), Some("1")));
        assert!(!is_telemetry_enabled_from(Some("true"), Some("1")));
        assert!(!is_telemetry_enabled_from(Some("1"), Some("true")));
        assert!(build_telemetry_payload_from(Some("1"), Some("1"), "fjall", 100).is_none());
    }

    #[test]
    fn test_telemetry_disabled_explicit_zero() {
        assert!(!is_telemetry_enabled_from(None, Some("0")));
        assert!(!is_telemetry_enabled_from(None, Some("false")));
        assert!(!is_telemetry_enabled_from(None, Some("random_str")));
        assert!(build_telemetry_payload_from(None, Some("0"), "fjall", 100).is_none());
    }

    #[test]
    fn test_telemetry_payload_has_no_sensitive_fields() {
        let payload = TelemetryPayload {
            schema_version: "1.0.0",
            engine_version: "0.9.0",
            os: "linux",
            arch: "x86_64",
            storage_backend: "fjall".to_string(),
            uptime_seconds: 120,
        };
        let json_str = serde_json::to_string(&payload).unwrap();
        assert!(!json_str.contains("payload"));
        assert!(!json_str.contains("vector"));
        assert!(!json_str.contains("namespace"));
        assert!(!json_str.contains("key"));
    }

    // ── FIND-175: local install-loop event log (DEF-08 §6) ─────────────

    fn sample_event() -> TelemetryEvent {
        TelemetryEvent::FirstRecall {
            latency_ms: 3,
            mode: RecallMode::Vector,
        }
    }

    fn line_value(event: &TelemetryEvent) -> serde_json::Value {
        serde_json::from_str(&event_line(event).expect("event line serializes"))
            .expect("event line is valid JSON")
    }

    #[test]
    fn test_local_logging_default_on_but_network_off() {
        // Local JSONL logging is local-first from install (DISTRIBUTION §6 rule 2)…
        assert!(is_local_logging_enabled_from(None, None));
        // …while network send keeps its own explicit opt-in (rule 1): default OFF.
        assert!(!is_telemetry_enabled_from(None, None));
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(try_record_event_at(dir.path(), &sample_event(), None, None).expect("append"));
        assert!(dir.path().join(TELEMETRY_EVENTS_FILE).exists());
    }

    #[test]
    fn test_local_logging_disabled_by_do_not_track() {
        assert!(!is_local_logging_enabled_from(Some("1"), None));
        assert!(!is_local_logging_enabled_from(Some("TRUE"), Some("1")));
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(!try_record_event_at(dir.path(), &sample_event(), Some("1"), None).expect("noop"));
        assert!(!dir.path().join(TELEMETRY_EVENTS_FILE).exists());
    }

    #[test]
    fn test_local_logging_disabled_by_explicit_zero() {
        assert!(!is_local_logging_enabled_from(None, Some("0")));
        assert!(!is_local_logging_enabled_from(None, Some("false")));
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(!try_record_event_at(dir.path(), &sample_event(), None, Some("0")).expect("noop"));
        assert!(!dir.path().join(TELEMETRY_EVENTS_FILE).exists());
    }

    #[test]
    fn test_event_install_completed_fields() {
        let event = TelemetryEvent::InstallCompleted {
            version: "0.9.0",
            os: "windows",
            arch: "x86_64",
            channel: InstallChannel::OneLiner,
        };
        assert_eq!(
            line_value(&event),
            serde_json::json!({
                "schema_version": "1.0.0",
                "event": "install_completed",
                "version": "0.9.0",
                "os": "windows",
                "arch": "x86_64",
                "channel": "one-liner",
            })
        );
    }

    #[test]
    fn test_event_first_recall_fields() {
        let event = TelemetryEvent::FirstRecall {
            latency_ms: 42,
            mode: RecallMode::Hybrid,
        };
        assert_eq!(
            line_value(&event),
            serde_json::json!({
                "schema_version": "1.0.0",
                "event": "first_recall",
                "latency_ms": 42,
                "mode": "hybrid",
            })
        );
    }

    #[test]
    fn test_event_fallback_used_fields() {
        let without_surface = TelemetryEvent::FallbackUsed {
            reason: FallbackReason::Dylib,
            surface: None,
        };
        assert_eq!(
            line_value(&without_surface),
            serde_json::json!({
                "schema_version": "1.0.0",
                "event": "fallback_used",
                "reason": "dylib",
            })
        );
        let with_surface = TelemetryEvent::FallbackUsed {
            reason: FallbackReason::Model,
            surface: Some(FallbackSurface::Mcp),
        };
        assert_eq!(
            line_value(&with_surface),
            serde_json::json!({
                "schema_version": "1.0.0",
                "event": "fallback_used",
                "reason": "model",
                "surface": "mcp",
            })
        );
    }

    #[test]
    fn test_events_never_serialize_free_strings() {
        let events = [
            TelemetryEvent::InstallCompleted {
                version: env!("CARGO_PKG_VERSION"),
                os: std::env::consts::OS,
                arch: std::env::consts::ARCH,
                channel: InstallChannel::Pip,
            },
            TelemetryEvent::FirstRecall {
                latency_ms: 1,
                mode: RecallMode::Text,
            },
            TelemetryEvent::FallbackUsed {
                reason: FallbackReason::Api,
                surface: Some(FallbackSurface::Cli),
            },
        ];
        // DISTRIBUTION §6 rule 4 deny list, as field-name fragments.
        const DENY: [&str; 10] = [
            "payload",
            "content",
            "namespace",
            "query",
            "prompt",
            "path",
            "hostname",
            "env",
            "token",
            "stack",
        ];
        // Every string a value can legally hold: a leaked user string would not
        // be in this set even under an allowed key (e.g. `version`).
        let allowed: [&str; 18] = [
            TELEMETRY_EVENT_SCHEMA_VERSION,
            "install_completed",
            "first_recall",
            "fallback_used",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            "one-liner",
            "pip",
            "npm",
            "vector",
            "text",
            "hybrid",
            "dylib",
            "model",
            "api",
            "cli",
            "mcp",
        ];
        for event in &events {
            let value = line_value(event);
            let object = value.as_object().expect("event line is an object");
            for (key, value) in object {
                assert!(
                    !DENY.iter().any(|denied| key.contains(denied)),
                    "denied field name in {event:?}: {key}"
                );
                assert!(
                    value.is_u64() || value.as_str().is_some(),
                    "only closed-set strings or numbers: {key}={value}"
                );
                if let Some(text) = value.as_str() {
                    assert!(
                        allowed.contains(&text),
                        "free-form string value in {event:?}: {key}={text}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_jsonl_appends_and_parses() {
        let dir = tempfile::tempdir().expect("tempdir");
        append_event_to(dir.path(), &sample_event()).expect("first append");
        append_event_to(
            dir.path(),
            &TelemetryEvent::FallbackUsed {
                reason: FallbackReason::Model,
                surface: None,
            },
        )
        .expect("second append");
        let text =
            std::fs::read_to_string(dir.path().join(TELEMETRY_EVENTS_FILE)).expect("read log");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "one JSON object per line");
        for line in lines {
            let parsed: serde_json::Value =
                serde_json::from_str(line).expect("each line parses as JSON");
            assert!(parsed.get("event").is_some());
        }
    }

    #[test]
    fn test_jsonl_cap_stops_growth() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(TELEMETRY_EVENTS_FILE);
        std::fs::write(&path, vec![b'x'; MAX_TELEMETRY_EVENTS_BYTES as usize])
            .expect("fill to cap");
        append_event_to(dir.path(), &sample_event()).expect("noop at cap");
        assert_eq!(
            std::fs::metadata(&path).expect("metadata").len(),
            MAX_TELEMETRY_EVENTS_BYTES,
            "the log must stop growing at the cap"
        );
    }

    #[test]
    fn test_append_is_best_effort() {
        // A base dir that cannot be created (a file is in the way) is an Err from the
        // writer, never a panic and never an abort of the caller.
        let dir = tempfile::tempdir().expect("tempdir");
        let blocker = dir.path().join("blocked");
        std::fs::write(&blocker, b"x").expect("blocker file");
        let base = blocker.join("nested");
        assert!(append_event_to(&base, &sample_event()).is_err());
        assert!(try_record_event_at(&base, &sample_event(), None, None).is_err());
    }

    #[test]
    fn test_telemetry_module_has_no_network_code() {
        // The pre-mortem's worst failure is a network send slipping in. The module
        // must stay local: no client, no socket, no URL.
        const SOURCE: &str = include_str!("telemetry.rs");
        let production = SOURCE.split("#[cfg(test)]").next().unwrap_or(SOURCE);
        for token in [
            "reqwest",
            "TcpStream",
            "UdpSocket",
            "std::net",
            "http://",
            "https://",
        ] {
            assert!(
                !production.contains(token),
                "telemetry must never grow a network path: found {token}"
            );
        }
    }

    /// Source of an install script, for schema pinning. `None` outside a repo
    /// checkout: the published crate excludes `scripts/` (`Cargo.toml:33`).
    fn install_script(name: &str) -> Option<String> {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("scripts")
                .join(name),
        )
        .ok()
    }

    #[test]
    fn test_install_script_line_matches_rust_schema() {
        // The installers write the JSONL line themselves (shell cannot call the
        // Rust enums), so their exact schema literals are pinned here against
        // the real script sources: drift on either side fails this test.
        let (Some(sh), Some(ps1)) = (install_script("install.sh"), install_script("install.ps1"))
        else {
            eprintln!("install scripts absent (published crate): schema pin skipped");
            return;
        };
        assert!(
            sh.contains(
                r#"'{"schema_version":"1.0.0","event":"install_completed","version":"'"$VER"'","os":"'"$EVENT_OS"'","arch":"'"$ARCH_NORM"'","channel":"one-liner"}'"#
            ),
            "install.sh schema drifted from the Rust event model"
        );
        assert!(
            ps1.contains(
                r#"'{"schema_version":"1.0.0","event":"install_completed","version":"' + $telVersion + '","os":"windows","arch":"' + $telArch + '","channel":"one-liner"}'"#
            ),
            "install.ps1 schema drifted from the Rust event model"
        );
        let rust = line_value(&TelemetryEvent::InstallCompleted {
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            channel: InstallChannel::OneLiner,
        });
        let object = rust.as_object().expect("event line is an object");
        for key in [
            "schema_version",
            "event",
            "version",
            "os",
            "arch",
            "channel",
        ] {
            assert!(object.contains_key(key), "Rust event lacks {key}");
        }
    }
}
