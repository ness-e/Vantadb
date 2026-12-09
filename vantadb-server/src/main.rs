#![warn(missing_docs)]

//! VantaDB server binary entrypoint. Selects the global allocator at compile
//! time and dispatches to the MCP stdio server or the HTTP CLI server.

/// Jemalloc global allocator (used on non-Windows when `jemalloc` feature is enabled).
#[cfg(all(feature = "jemalloc", not(target_os = "windows")))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// MiMalloc global allocator (used on Windows or when `custom-allocator` is
/// enabled without `jemalloc`).
#[cfg(all(
    feature = "custom-allocator",
    any(not(feature = "jemalloc"), target_os = "windows")
))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// no direct StorageEngine use — MCP-35 auto fallback via vantadb_mcp::run_stdio_server_auto

/// Application entrypoint. Starts either the MCP stdio server (`--mcp`) or the
/// HTTP CLI server.
/// The server-mode flag (the binary also understands `-h`/`--help` and
/// `-V`/`--version`).
const MCP_FLAG: &str = "--mcp";

#[tokio::main]
// ERR-CORE-02: anyhow con .context() en los dos caminos de servidor (cadena
// humana en stderr, exit code 1 preservado). Rust printea el Debug de anyhow:
// contexto + cadena completa de sources, no solo Display.
async fn main() -> anyhow::Result<()> {
    use anyhow::Context as _;

    // Hand-rolled arg scan (the binary has exactly one boolean flag; clap is
    // only a dev-dependency here and adding it as a runtime dep would be
    // over-engineering). `skip(1)` drops the binary name so flags are matched
    // against real argv values only.
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }

    if args.iter().any(|a| a == "-V" || a == "--version") {
        print_version();
        return Ok(());
    }

    if let Err(unknown) = validate_args(&args) {
        eprintln!("error: unrecognized argument '{unknown}'");
        eprintln!("Run with --help for usage.");
        std::process::exit(2);
    }

    let is_mcp = args.iter().any(|a| a == MCP_FLAG);
    let config = vantadb::config::Config::from_env();

    if is_mcp {
        std::env::set_var("VANTADB_QUIET", "1");
        // Init telemetry first (MCP-35 proxy needs tracing before storage open)
        vantadb::cli_server::init_telemetry(
            vantadb::cli_server::TelemetrySink::Stderr,
            Some(config.log_format),
        );
        let storage_path = config.storage_path.clone();
        // MCP-35: DatabaseBusy → HTTP proxy fallback (N instances over same DB)
        // `run_stdio_server_auto` handles writer discovery (.vanta.server.json),
        // ephemeral HTTP on 127.0.0.1:0, health 500ms + PID alive check,
        // stale cleanup + retry, and proxy dispatch for second instance.
        vantadb_mcp::run_stdio_server_auto(&storage_path, Some(config))
            .await
            .context("failed to start MCP server")
    } else {
        // WIRE-16 (ADR-0054 T3): HTTP mode is the scheduler host — wire the
        // conversation bridge + memory scheduler through the server's
        // deferred `on_storage_ready` hook (single writer: the server owns
        // the DB open; the host receives its `Embedded` handle). Read-only
        // servers skip the wiring (mirrors the TTL sweeper guard). The env/
        // TOML reads happen inside the hook so R-5 warnings are visible —
        // `run_with_hooks` installs telemetry before the hook fires.
        let mut hooks = vantadb::cli_server::ServerHooks::default();
        if !config.read_only {
            // R11: MCP-backed code indexing over HTTP (`POST /api/v2/code/index`).
            // Writes memory records, so it is not mounted on a read-only engine.
            hooks.code_index = Some(vantadb_mcp::index_code_http);
            let storage_path = config.storage_path.clone();
            hooks.on_storage_ready = Some(Box::new(
                move |hooks: &mut vantadb::cli_server::ServerHooks, db: vantadb::sdk::Embedded| {
                    let interval_ms = vantadb_server::scheduler::scheduler_interval_ms_from_env();
                    let ingest = vantadb_server::scheduler::ingest_runner_cfg(&storage_path);
                    vantadb_server::scheduler::wire_memory(
                        hooks,
                        db,
                        interval_ms,
                        vantadb_server::scheduler::ingest_runner_factory(ingest),
                    );
                },
            ));
        }
        vantadb::cli_server::run_with_hooks(config, hooks)
            .await
            .context("server error")
    }
}

/// Returns the first argument that is not a supported flag, if any.
fn validate_args(args: &[String]) -> Result<(), String> {
    match args.iter().find(|a| !is_known_flag(a)) {
        Some(unknown) => Err(unknown.clone()),
        None => Ok(()),
    }
}

/// Whether `arg` is a flag this binary understands.
fn is_known_flag(arg: &str) -> bool {
    matches!(arg, "-h" | "--help" | "-V" | "--version" | "--mcp")
}

/// Prints the usage message and exits (called on `-h`/`--help`).
fn print_help() {
    println!(
        "VantaDB server\n\n\
         USAGE:\n    \
         vantadb-server [OPTIONS]\n\n\
         OPTIONS:\n    \
         {MCP_FLAG}    Run as an MCP stdio server instead of the HTTP CLI server\n    \
         -h, --help    Print help information\n    \
         -V, --version    Print version and source commit"
    );
}

/// Commit this binary was compiled from (`build.rs`; `unknown` when there was
/// no git metadata at build time).
const BUILD_COMMIT: &str = env!("VANTADB_BUILD_COMMIT");

/// Whether the build tree had uncommitted tracked changes: `clean`, `dirty`, or
/// `unknown` (no git metadata).
const BUILD_WORKTREE: &str = env!("VANTADB_BUILD_WORKTREE");

/// One-line version report: crate version plus the commit it was built from
/// (FIND-741).
///
/// A DoD that verifies behaviour against a binary must be able to reject an
/// artifact that does not come from the commit under test, so the line always
/// carries the commit and the worktree state — a binary from a dirty tree does
/// not represent `HEAD` either.
fn version_line(version: &str, commit: &str, worktree: &str) -> String {
    if commit == "unknown" {
        format!("vantadb-server {version} (commit unknown, not a git checkout)")
    } else {
        format!("vantadb-server {version} (commit {commit}, worktree {worktree})")
    }
}

/// Prints the crate version and source commit (called on `-V`/`--version`).
fn print_version() {
    println!(
        "{}",
        version_line(env!("CARGO_PKG_VERSION"), BUILD_COMMIT, BUILD_WORKTREE)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_known_flags() {
        assert_eq!(validate_args(&[]), Ok(()));
        assert_eq!(validate_args(&["--mcp".to_string()]), Ok(()));
        assert_eq!(validate_args(&["-h".to_string()]), Ok(()));
        assert_eq!(validate_args(&["--help".to_string()]), Ok(()));
        assert_eq!(validate_args(&["-V".to_string()]), Ok(()));
        assert_eq!(validate_args(&["--version".to_string()]), Ok(()));
        assert_eq!(
            validate_args(&["--mcp".to_string(), "-h".to_string()]),
            Ok(())
        );
    }

    #[test]
    fn rejects_unknown_args() {
        assert_eq!(
            validate_args(&["--por".to_string()]),
            Err("--por".to_string())
        );
        assert_eq!(
            validate_args(&["--por".to_string(), "8080".to_string()]),
            Err("--por".to_string())
        );
        assert_eq!(
            validate_args(&["8080".to_string()]),
            Err("8080".to_string())
        );
        assert_eq!(
            validate_args(&["--mcp".to_string(), "--bogus".to_string()]),
            Err("--bogus".to_string())
        );
    }

    #[test]
    fn first_unknown_arg_wins() {
        assert_eq!(
            validate_args(&["--mcp".to_string(), "--bogus".to_string(), "x".to_string()]),
            Err("--bogus".to_string())
        );
    }

    /// FIND-741: all three states a stale-binary check must distinguish.
    #[test]
    fn version_line_names_commit_and_worktree() {
        assert_eq!(
            version_line("0.9.0", "7818ecd99", "clean"),
            "vantadb-server 0.9.0 (commit 7818ecd99, worktree clean)"
        );
        assert_eq!(
            version_line("0.9.0", "7818ecd99", "dirty"),
            "vantadb-server 0.9.0 (commit 7818ecd99, worktree dirty)"
        );
        assert_eq!(
            version_line("0.9.0", "unknown", "unknown"),
            "vantadb-server 0.9.0 (commit unknown, not a git checkout)"
        );
    }
}
