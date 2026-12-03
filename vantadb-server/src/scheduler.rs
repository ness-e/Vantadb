//! WIRE-16: wires the `vanta-memory` scheduler into the HTTP server
//! (ADR-0054 T3).
//!
//! `vantadb-server` is the host of the memory scheduler: the conversation
//! bridge (`HttpCaptureBridge`) is injected as the server's
//! [`ConversationTrigger`](vantadb::cli_server::ConversationTrigger) and the
//! loop helper (`vanta_memory::services::scheduler`) runs as a
//! [`BackgroundService`](vantadb::cli_server::BackgroundService), joined by
//! the server after its HTTP loop returns.
//!
//! # Single writer
//!
//! The scheduler runs in the process that owns the DB (this server, in HTTP
//! mode). The host cannot open the DB itself — a second
//! `StorageEngine::open_with_config` on the same path fails with
//! `DatabaseBusy` — so the wiring is attached through
//! [`ServerHooks::on_storage_ready`](vantadb::cli_server::ServerHooks::on_storage_ready), which hands the host a clone of the
//! server's `Embedded` handle once storage is open.
//!
//! # Configuration (env, R-5)
//!
//! - `VANTADB_SCHEDULER_INTERVAL_MS`: scheduler pass interval in ms, resolved
//!   by its owner (`vanta_memory::services::scheduler`, re-exported below).
//!   Default `60000` (mirrors `VANTADB_TTL_SWEEP_INTERVAL_MS`); `0` disables
//!   the loop (the conversation bridge stays wired — captures are never
//!   lost).
//! - Runner: the FIND-112 surface (`VANTADB_INGEST_*`, inherited
//!   `VANTADB_LLM_*`/`VANTADB_OPENAI_*`, and `VANTADB_INGEST_CONFIG` or
//!   `<storage>/data/vanta-ingest.toml`). Secrets are env-only — the TOML
//!   never carries a key. No real engine configured → the pass skips
//!   observably (P4: nothing lost, nothing burns).

use std::sync::Arc;
use std::time::Duration;

use vanta_memory::core::abstractions::LlmRunner;
use vanta_memory::ingest::runner_config::{ConcreteRunner, IngestRunnerCfg};
use vanta_memory::services::conversation_hook::HttpCaptureBridge;
use vanta_memory::services::scheduler::spawn_memory_scheduler;
use vanta_memory::utils::{LocalStateBackend, SystemClock};
use vantadb::cli_server::ServerHooks;
use vantadb::sdk::Embedded;

/// Interval resolution moved to its owner crate (ADR-0063 D1): the parser, the
/// default and the single `VANTADB_SCHEDULER_INTERVAL_MS` read site live in
/// `vanta_memory::services::scheduler`.
///
/// WIRE-20: re-exported so `vantadb-pro` and this crate's own callers keep the
/// `vantadb_server::scheduler::<name>` paths they import. Do not rebuild the
/// rule here.
pub use vanta_memory::services::scheduler::{
    parse_interval_ms, scheduler_interval_ms_from_env, scheduler_interval_ms_from_env_opt,
    DEFAULT_INTERVAL_MS,
};

/// Pure path resolution (testable, no env): an explicit non-empty override
/// wins; else `<storage_path>/data/vanta-ingest.toml`.
///
/// FIND-783: the rule and its test moved to
/// `vanta_memory::ingest::runner_config` (ADR-0063 — the host wiring lives in
/// `vanta-memory`); this module re-exports it so `vantadb-pro` keeps the names
/// it consumes. Do not rebuild the path here.
pub use vanta_memory::ingest::runner_config::ingest_toml_path;

/// Load the runner config from env + TOML (FIND-112 surface).
pub fn ingest_runner_cfg(storage_path: &str) -> IngestRunnerCfg {
    IngestRunnerCfg::from_storage_path(storage_path)
}

/// Production runner factory (built once, called once per pass — FIND-112):
/// delegates to [`IngestRunnerCfg::runner_factory`], the single owner of the
/// P4 degradation (no real engine → `None`, so the pass skips observably
/// instead of burning tasks through retry/dead-letter; WIRE-15 contract).
///
/// WIRE-19/WIRE-21: this is a shim, not a second rule — it keeps the
/// `vantadb_server::scheduler::ingest_runner_factory` path `vantadb-pro`
/// imports.
pub fn ingest_runner_factory(
    cfg: IngestRunnerCfg,
) -> impl Fn() -> Option<ConcreteRunner> + Send + Sync + 'static {
    cfg.runner_factory()
}

/// Wire the conversation bridge + scheduler into `hooks` using the server's
/// `Embedded` handle (called from [`ServerHooks::on_storage_ready`]).
///
/// The bridge is always wired (L0 capture + L1 enqueue; LLM-free, best-effort
/// — data is never lost). The loop is spawned only when `interval_ms > 0`;
/// it is joined by the server through the WIRE-14 `BackgroundService` seam.
/// Returns the shared queue so hosts/tests can observe its depth.
pub fn wire_memory<F, R>(
    hooks: &mut ServerHooks,
    db: Embedded,
    interval_ms: u64,
    runner_factory: F,
) -> Arc<LocalStateBackend<SystemClock>>
where
    F: Fn() -> Option<R> + Send + Sync + 'static,
    R: LlmRunner + Send + 'static,
{
    let queue = Arc::new(LocalStateBackend::new(SystemClock));
    hooks.conversation_trigger = Some(Arc::new(HttpCaptureBridge::new(db.clone(), queue.clone())));
    if interval_ms > 0 {
        let scheduler = spawn_memory_scheduler(
            queue.clone(),
            db,
            Duration::from_millis(interval_ms),
            runner_factory,
        );
        hooks.background_services.push(Box::new(scheduler));
    }
    queue
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parse_interval_ms_defaults_and_validates() {
        assert_eq!(parse_interval_ms(None), DEFAULT_INTERVAL_MS);
        assert_eq!(parse_interval_ms(Some("0")), 0, "0 disables the loop");
        assert_eq!(parse_interval_ms(Some("1500")), 1500);
        assert_eq!(parse_interval_ms(Some(" abc ")), DEFAULT_INTERVAL_MS);
        assert_eq!(parse_interval_ms(Some("-5")), DEFAULT_INTERVAL_MS);
    }

    #[test]
    fn ingest_runner_factory_degrades_to_none_without_engine() {
        let factory = ingest_runner_factory(IngestRunnerCfg::defaults());
        assert!(
            factory().is_none(),
            "local default has no chat engine → skip (P4), never burn tasks"
        );
    }

    #[test]
    fn ingest_runner_factory_builds_real_runner_for_configured_provider() {
        let cfg = IngestRunnerCfg::from_toml_str("[ingest]\nprovider = \"ollama\"\n");
        let factory = ingest_runner_factory(cfg);
        assert!(
            factory().is_some(),
            "a configured provider must build a real runner"
        );
    }

    /// FIND-783 / ADR-0063 D3: the six FIND-112 names survive the move of the
    /// TOML rule to `vanta-memory`. This is a **surface** check, not a value
    /// check — it reads no env, and deleting a re-export stops it compiling
    /// (`WIRE-19-impl` §4.1).
    #[test]
    fn find112_surface_survives_the_toml_rule_move() {
        let _toml_path: fn(&str) -> PathBuf = ingest_toml_path;
        let _cfg: fn(&str) -> IngestRunnerCfg = ingest_runner_cfg;
        let _ = (
            DEFAULT_INTERVAL_MS,
            parse_interval_ms(None),
            scheduler_interval_ms_from_env(),
            ingest_runner_factory(IngestRunnerCfg::defaults()),
        );
    }
}
