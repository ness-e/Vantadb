//! Handler for `vanta-cli mcp init` (GTM-03).
//!
//! Configures VantaDB MCP server for IDEs and AI coding clients in <30s.
//! Supported clients: `claude-code`, `cursor`, `windsurf`, `opencode`.

use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::cli_handlers::fmt::{print_json, print_success, print_warning};
use crate::error::{ChainedError, Error, Result};

/// Minimum `vanta-cli` version that supports the `brain` MCP profile (FIND-626).
const MIN_BRAIN_PROFILE_VERSION: (u64, u64, u64) = (0, 10, 0);

/// Short timeout for probing the resolved `vanta-cli --version` binary.
const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Polling interval while waiting for the version probe subprocess to exit.
const VERSION_PROBE_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Spawn attempts while the resolved binary is still busy (see [`is_binary_busy`]).
const VERSION_PROBE_SPAWN_ATTEMPTS: u32 = 5;

/// Whether a spawn failed because the executable is still being written or scanned.
///
/// `ETXTBSY` ("Text file busy") is transient and reproducible: any process that
/// inherits a writable fd for a freshly written binary makes `exec` fail, which
/// happens under parallel test execs (`fork` storms) and while an antivirus scans
/// a file it has just seen created. Windows reports the same situation as
/// `ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`.
fn is_binary_busy(error: &std::io::Error) -> bool {
    if error.kind() == std::io::ErrorKind::ExecutableFileBusy {
        return true;
    }
    #[cfg(windows)]
    {
        matches!(error.raw_os_error(), Some(32) | Some(33))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Runs `op`, retrying a bounded number of times while it fails with a busy binary.
fn retry_while_binary_busy<T>(mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut attempt = 1;
    loop {
        match op() {
            Err(e) if is_binary_busy(&e) && attempt < VERSION_PROBE_SPAWN_ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(10 * u64::from(attempt)));
                attempt += 1;
            }
            other => return other,
        }
    }
}

/// Result of probing a resolved CLI binary for its semantic version.
#[derive(Debug, Clone, PartialEq, Eq)]
enum BinaryVersionProbe {
    Version((u64, u64, u64)),
    TimedOut,
    Unverifiable(String),
}

/// Extracts the first `major.minor.patch` semantic version triple from `--version` output.
fn parse_semver_triple(output: &str) -> Option<(u64, u64, u64)> {
    for token in output.split_whitespace() {
        let trimmed = token.trim_start_matches(['v', 'V']);
        let core = trimmed.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok();
        let minor = parts.next().and_then(|p| p.parse::<u64>().ok());
        let patch = parts.next().and_then(|p| p.parse::<u64>().ok());
        if let (Some(maj), Some(min), Some(pat), None) = (major, minor, patch, parts.next()) {
            return Some((maj, min, pat));
        }
    }
    None
}

/// Runs `<binary> --version` with a strict timeout so `mcp init` never hangs.
fn probe_binary_version(binary: &Path, timeout: Duration) -> BinaryVersionProbe {
    let mut child = match retry_while_binary_busy(|| {
        Command::new(binary)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }) {
        Ok(child) => child,
        Err(e) => return BinaryVersionProbe::Unverifiable(e.to_string()),
    };

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return BinaryVersionProbe::TimedOut;
                }
                std::thread::sleep(VERSION_PROBE_POLL_INTERVAL);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return BinaryVersionProbe::Unverifiable(e.to_string());
            }
        }
    };

    let mut stdout = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut stdout);
    }
    let mut stderr = String::new();
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut stderr);
    }

    if !status.success() {
        return BinaryVersionProbe::Unverifiable(format!("exited with status {status}"));
    }

    match parse_semver_triple(&stdout).or_else(|| parse_semver_triple(&stderr)) {
        Some(version) => BinaryVersionProbe::Version(version),
        None => BinaryVersionProbe::Unverifiable("unrecognized --version output".to_string()),
    }
}

/// Evaluates whether the probed binary warrants a non-fatal warning for the requested profile.
fn brain_profile_binary_warning(
    profile: &str,
    binary: &Path,
    probe: &BinaryVersionProbe,
) -> Option<String> {
    if !profile.eq_ignore_ascii_case("brain") {
        return None;
    }

    match probe {
        BinaryVersionProbe::Version(ver) if *ver >= MIN_BRAIN_PROFILE_VERSION => None,
        BinaryVersionProbe::Version((maj, min, pat)) => Some(format!(
            "Resolved '{}' binary is v{maj}.{min}.{pat}, which predates the 'brain' MCP profile (requires vanta-cli >= 0.10.0). Older binaries ignore 'brain' or serve the legacy tool surface; upgrade vanta-cli to >= 0.10.0.",
            binary.display()
        )),
        BinaryVersionProbe::TimedOut => Some(format!(
            "Timed out probing '{} --version'; unable to verify support for the 'brain' MCP profile (requires vanta-cli >= 0.10.0).",
            binary.display()
        )),
        BinaryVersionProbe::Unverifiable(reason) => Some(format!(
            "Could not verify '{}' version ({reason}); the 'brain' MCP profile requires vanta-cli >= 0.10.0.",
            binary.display()
        )),
    }
}

/// Supported client names
pub const SUPPORTED_CLIENTS: &[&str] = &["claude-code", "cursor", "windsurf", "opencode"];

/// Resolves the default configuration file path for a supported IDE or coding client.
///
/// Clients whose config lives in the home directory (`claude-code`, `cursor`,
/// `windsurf`, `opencode`) return an error when neither `HOME` nor `USERPROFILE`
/// carries a value, telling the caller to pass `--config` explicitly. A CWD-relative
/// fallback used to be resolved here, and `mcp init` would write the client's
/// config into whatever directory it was launched from and report success
/// (FIND-751). `opencode` had the same defect in project form: it resolved
/// `.opencode/opencode.json` relative to the CWD, but OpenCode reads the user
/// config at `$XDG_CONFIG_HOME/opencode/opencode.json` (or
/// `~/.config/opencode/opencode.json`) — a project file must be an explicit
/// `--config` choice, never the silent default (FIND-944).
pub fn resolve_default_config_path(client: &str) -> Result<PathBuf> {
    resolve_default_config_path_from(
        client,
        home_env(),
        xdg_config_env(),
        Path::new(LOCAL_MCP_CONFIG).exists(),
    )
}

/// Project-scoped Claude Code config; when present it wins over the home one.
const LOCAL_MCP_CONFIG: &str = ".mcp.json";

/// `HOME`, then `USERPROFILE`. `utils::env_chain` filters each value so `HOME=`
/// falls through to `USERPROFILE` instead of stopping the chain (FIND-751).
fn home_env() -> Option<OsString> {
    crate::utils::env_chain(std::env::var_os("HOME"), std::env::var_os("USERPROFILE"))
}

/// `XDG_CONFIG_HOME` (OpenCode's config root on Linux/macOS/Windows alike).
fn xdg_config_env() -> Option<OsString> {
    crate::utils::env_chain(std::env::var_os("XDG_CONFIG_HOME"), None)
}

/// Takes the home value and the local-config probe instead of reading the
/// environment/filesystem so both branches are testable without `set_var` (racy
/// under nextest) or a CWD-dependent test. Filters again on purpose: the test
/// hands over the raw `Some("")`, so the helper must reject it too.
fn resolve_default_config_path_from(
    client: &str,
    home: Option<OsString>,
    xdg_config_home: Option<OsString>,
    local_mcp_exists: bool,
) -> Result<PathBuf> {
    let home = crate::utils::env_value(home).map(PathBuf::from);
    let xdg_config_home = crate::utils::env_value(xdg_config_home).map(PathBuf::from);

    match client {
        "claude-code" => {
            if local_mcp_exists {
                Ok(PathBuf::from(LOCAL_MCP_CONFIG))
            } else {
                Ok(require_home(client, home)?.join(".claude.json"))
            }
        }
        "cursor" => Ok(require_home(client, home)?.join(".cursor").join("mcp.json")),
        "windsurf" => Ok(require_home(client, home)?
            .join(".codeium")
            .join("windsurf")
            .join("mcp_config.json")),
        // FIND-944: the real user config dir, never a CWD-relative project file.
        "opencode" => {
            let config_root = match xdg_config_home {
                Some(xdg) => xdg,
                None => require_home(client, home)?.join(".config"),
            };
            Ok(config_root.join("opencode").join("opencode.json"))
        }
        other => Err(Error::InvalidInput(format!(
            "Unsupported client '{other}'. Supported clients: {}",
            SUPPORTED_CLIENTS.join(", ")
        ))),
    }
}

/// Rejects a missing home instead of yielding a path relative to the CWD.
fn require_home(client: &str, home: Option<PathBuf>) -> Result<PathBuf> {
    home.ok_or_else(|| {
        Error::Cli(ChainedError::msg(format!(
            "Cannot determine the {client} config directory: HOME and USERPROFILE are both \
             unset or empty. Pass --config <path> to choose the config file explicitly."
        )))
    })
}

/// Absolute path for the emitted `--db`.
///
/// The MCP client runs the server from *its own* working directory, so the clap
/// default `./db` would create the database beside the client's config instead of
/// where the user expects it (MCP.md: "always an absolute path"). `absolute` is
/// used instead of `canonicalize` because the database usually does not exist yet
/// at `mcp init` time, and it does not add the Windows `\\?\` verbatim prefix.
fn absolute_db_path(db: &str) -> PathBuf {
    std::path::absolute(db).unwrap_or_else(|_| PathBuf::from(db))
}

/// MCP server entry for `client`.
///
/// The argv must parse with the real CLI: `Commands::Server` declares no
/// `--profile`, so the profile travels only in the environment. OpenCode wants
/// `type: "local"` plus `command` as an array and `environment` (the Cursor shape
/// — command string + `args` + `env` — is silently ignored there).
fn server_entry(client: &str, profile: &str, db: &str) -> Value {
    let argv = ["server", "--mcp", "--db", db];
    if client == "opencode" {
        json!({
            "type": "local",
            "command": ["vanta-cli", argv[0], argv[1], argv[2], argv[3]],
            "environment": {
                "VANTADB_MCP_PROFILE": profile,
                "VANTADB_STORAGE_PATH": db,
            },
            "enabled": true,
        })
    } else {
        json!({
            "command": "vanta-cli",
            "args": argv,
            "env": {
                "VANTADB_MCP_PROFILE": profile,
            },
        })
    }
}

/// Injects or updates the VantaDB MCP server entry in the JSON document,
/// preserving all existing top-level keys and other MCP server configurations.
///
/// `db` must already be absolute — see `absolute_db_path`.
pub fn inject_mcp_config(
    client: &str,
    profile: &str,
    db: &Path,
    existing_json: Option<&str>,
) -> Result<Value> {
    let mut root: Value = match existing_json {
        Some(content) if !content.trim().is_empty() => {
            serde_json::from_str(content).map_err(|e| {
                Error::InvalidInput(format!("Failed to parse existing JSON config: {e}"))
            })?
        }
        _ => Value::Object(Map::new()),
    };

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidInput("Config root must be a JSON object".to_string()))?;

    let container_key = if client == "opencode" {
        "mcp"
    } else {
        "mcpServers"
    };

    if !root_obj.contains_key(container_key) || !root_obj[container_key].is_object() {
        root_obj.insert(container_key.to_string(), Value::Object(Map::new()));
    }

    let servers_obj = root_obj
        .get_mut(container_key)
        .and_then(|v| v.as_object_mut())
        .ok_or_else(|| {
            Error::InvalidInput(format!("'{container_key}' is not a valid JSON object"))
        })?;

    servers_obj.insert(
        "vantadb".to_string(),
        server_entry(client, profile, &db.to_string_lossy()),
    );

    Ok(root)
}

/// Main CLI handler for `vanta-cli mcp init`.
pub fn cmd_mcp_init(
    db: &str,
    client: &str,
    profile: &str,
    config_path: Option<&Path>,
    dry_run: bool,
    json_output: bool,
) -> Result<()> {
    cmd_mcp_init_with_binary(
        db,
        client,
        profile,
        config_path,
        dry_run,
        json_output,
        Path::new("vanta-cli"),
        VERSION_PROBE_TIMEOUT,
    )
    .map(|_| ())
}

fn cmd_mcp_init_with_binary(
    db: &str,
    client: &str,
    profile: &str,
    config_path: Option<&Path>,
    dry_run: bool,
    json_output: bool,
    binary: &Path,
    probe_timeout: Duration,
) -> Result<Option<String>> {
    if !SUPPORTED_CLIENTS.contains(&client) {
        return Err(Error::InvalidInput(format!(
            "Unsupported client '{client}'. Supported clients: {}",
            SUPPORTED_CLIENTS.join(", ")
        )));
    }

    let target_path = match config_path {
        Some(p) => p.to_path_buf(),
        None => resolve_default_config_path(client)?,
    };

    let existing_content = if target_path.exists() {
        Some(std::fs::read_to_string(&target_path).map_err(|e| {
            Error::Cli(ChainedError::msg(format!(
                "Failed to read existing config at '{}': {e}",
                target_path.display()
            )))
        })?)
    } else {
        None
    };

    let db_path = absolute_db_path(db);
    let updated_json = inject_mcp_config(client, profile, &db_path, existing_content.as_deref())?;
    let formatted = serde_json::to_string_pretty(&updated_json).map_err(|e| {
        Error::Cli(ChainedError::msg(format!(
            "Failed to serialize JSON config: {e}"
        )))
    })?;

    let warning = if profile.eq_ignore_ascii_case("brain") {
        let probe = probe_binary_version(binary, probe_timeout);
        brain_profile_binary_warning(profile, binary, &probe)
    } else {
        None
    };
    if let Some(ref msg) = warning {
        print_warning(msg);
    }

    if dry_run {
        if json_output {
            print_json(&json!({
                "dry_run": true,
                "client": client,
                "profile": profile,
                "path": target_path.to_string_lossy(),
                "config": updated_json,
            }))?;
        } else {
            println!("{formatted}");
        }
        return Ok(warning);
    }

    if let Some(parent) = target_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(|e| {
                Error::Cli(ChainedError::msg(format!(
                    "Failed to create config directory '{}': {e}",
                    parent.display()
                )))
            })?;
        }
    }

    std::fs::write(&target_path, formatted).map_err(|e| {
        Error::Cli(ChainedError::msg(format!(
            "Failed to write config to '{}': {e}",
            target_path.display()
        )))
    })?;

    if json_output {
        print_json(&json!({
            "success": true,
            "client": client,
            "profile": profile,
            "path": target_path.to_string_lossy(),
        }))?;
    } else {
        print_success(&format!(
            "VantaDB MCP configuration injected into '{}' (client: {}, profile: {})",
            target_path.display(),
            client,
            profile
        ));
    }

    Ok(warning)
}

/// Container key holding the MCP server entries for `client` (FIND-629:
/// mirrors the key `inject_mcp_config` writes — `opencode` uses `mcp`,
/// every other supported client uses `mcpServers`).
fn mcp_container_key(client: &str) -> &'static str {
    if client == "opencode" {
        "mcp"
    } else {
        "mcpServers"
    }
}

fn unsupported_client_error(client: &str) -> Error {
    Error::InvalidInput(format!(
        "Unsupported client '{client}'. Supported clients: {}",
        SUPPORTED_CLIENTS.join(", ")
    ))
}

/// Resolves the config path a `mcp remove`/`mcp list` handler operates on:
/// the explicit `--config` when given, else the client's default OS path
/// (same resolution `mcp init` uses).
fn resolve_mcp_target(client: &str, config_path: Option<&Path>) -> Result<PathBuf> {
    if !SUPPORTED_CLIENTS.contains(&client) {
        return Err(unsupported_client_error(client));
    }
    match config_path {
        Some(p) => Ok(p.to_path_buf()),
        None => resolve_default_config_path(client),
    }
}

fn read_existing_config(target_path: &Path) -> Result<Option<String>> {
    if target_path.exists() {
        std::fs::read_to_string(target_path).map(Some).map_err(|e| {
            Error::Cli(ChainedError::msg(format!(
                "Failed to read existing config at '{}': {e}",
                target_path.display()
            )))
        })
    } else {
        Ok(None)
    }
}

fn parse_config_document(existing_json: Option<&str>) -> Result<Value> {
    match existing_json {
        Some(content) if !content.trim().is_empty() => serde_json::from_str(content)
            .map_err(|e| Error::InvalidInput(format!("Failed to parse existing JSON config: {e}"))),
        _ => Ok(Value::Object(Map::new())),
    }
}

/// Removes the injected `vantadb` entry from a client config document
/// (FIND-629), preserving every other top-level key and MCP server.
/// Returns the updated document and whether an entry was actually removed.
///
/// ponytail: serde_json without `preserve_order` — the rewritten document
/// gets sorted keys and normalized indentation. Same ceiling as `mcp init`;
/// enable the `preserve_order` feature if key-order fidelity ever matters.
fn remove_mcp_config(client: &str, existing_json: Option<&str>) -> Result<(Value, bool)> {
    let mut root = parse_config_document(existing_json)?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidInput("Config root must be a JSON object".to_string()))?;
    let removed = root_obj
        .get_mut(mcp_container_key(client))
        .and_then(|v| v.as_object_mut())
        .map(|servers| servers.remove("vantadb").is_some())
        .unwrap_or(false);
    Ok((root, removed))
}

/// Returns the injected `vantadb` entry of a client config document, if
/// present (FIND-629) — the read side `mcp list` audits.
fn inspect_mcp_config(client: &str, existing_json: Option<&str>) -> Result<Option<Value>> {
    let root = parse_config_document(existing_json)?;
    let root_obj = root
        .as_object()
        .ok_or_else(|| Error::InvalidInput("Config root must be a JSON object".to_string()))?;
    Ok(root_obj
        .get(mcp_container_key(client))
        .and_then(|v| v.as_object())
        .and_then(|servers| servers.get("vantadb").cloned()))
}

fn serialize_config(updated_json: &Value) -> Result<String> {
    serde_json::to_string_pretty(updated_json).map_err(|e| {
        Error::Cli(ChainedError::msg(format!(
            "Failed to serialize JSON config: {e}"
        )))
    })
}

/// CLI handler for `vanta-cli mcp remove` (FIND-629): detaches the VantaDB
/// MCP entry previously injected by `mcp init`. Idempotent — a missing file
/// or absent entry is reported, never created or reformatted. `--client` is
/// REQUIRED (review FIND-629, Optional 1): a destructive op must not guess
/// a default target the way the additive `init` safely does.
pub fn cmd_mcp_remove(
    client: Option<&str>,
    config_path: Option<&Path>,
    dry_run: bool,
    json_output: bool,
) -> Result<()> {
    let Some(client) = client else {
        return Err(Error::InvalidInput(
            "--client is required for `mcp remove`".to_string(),
        ));
    };
    let target_path = resolve_mcp_target(client, config_path)?;
    let existing_content = read_existing_config(&target_path)?;
    let (updated_json, removed) = remove_mcp_config(client, existing_content.as_deref())?;

    if dry_run {
        if json_output {
            print_json(&json!({
                "dry_run": true,
                "client": client,
                "path": target_path.to_string_lossy(),
                "removed": removed,
                "config": updated_json,
            }))?;
        } else {
            println!("{}", serialize_config(&updated_json)?);
        }
        return Ok(());
    }

    // Only touch the file when something was actually removed: `remove` on
    // an untouched config must not reformat (or create) the user's file.
    if removed {
        std::fs::write(&target_path, serialize_config(&updated_json)?).map_err(|e| {
            Error::Cli(ChainedError::msg(format!(
                "Failed to write config to '{}': {e}",
                target_path.display()
            )))
        })?;
    }

    if json_output {
        print_json(&json!({
            "success": true,
            "client": client,
            "path": target_path.to_string_lossy(),
            "removed": removed,
        }))?;
    } else if removed {
        print_success(&format!(
            "VantaDB MCP configuration removed from '{}' (client: {})",
            target_path.display(),
            client
        ));
    } else {
        println!(
            "No VantaDB MCP configuration found in '{}' (client: {})",
            target_path.display(),
            client
        );
    }
    Ok(())
}

/// CLI handler for `vanta-cli mcp list` (FIND-629): audits every supported
/// client's config (or one `--client`) for an injected `vantadb` entry.
/// A client whose default path cannot be resolved (no HOME) — or whose
/// config cannot be read/parsed — is reported in place instead of failing
/// the whole listing: corrupted configs are exactly what an audit exists
/// to surface (review FIND-629, R2).
pub fn cmd_mcp_list(
    client: Option<&str>,
    config_path: Option<&Path>,
    json_output: bool,
) -> Result<()> {
    if config_path.is_some() && client.is_none() {
        return Err(Error::InvalidInput(
            "--config-path requires --client".to_string(),
        ));
    }
    if let Some(c) = client {
        if !SUPPORTED_CLIENTS.contains(&c) {
            return Err(unsupported_client_error(c));
        }
    }
    let clients: Vec<&str> = match client {
        Some(c) => vec![c],
        None => SUPPORTED_CLIENTS.to_vec(),
    };

    let mut configs = Vec::new();
    for client in clients {
        let target_path = match resolve_mcp_target(client, config_path) {
            Ok(p) => p,
            Err(e) => {
                configs.push(json!({
                    "client": client,
                    "path": null,
                    "present": false,
                    "error": e.to_string(),
                }));
                continue;
            }
        };
        // Read/parse failures degrade to a per-client error row (same
        // pattern as resolution failures above), never abort the audit.
        let entry = match read_existing_config(&target_path)
            .and_then(|existing| inspect_mcp_config(client, existing.as_deref()))
        {
            Ok(entry) => entry,
            Err(e) => {
                configs.push(json!({
                    "client": client,
                    "path": target_path.to_string_lossy(),
                    "present": false,
                    "error": e.to_string(),
                }));
                continue;
            }
        };
        let mut item = json!({
            "client": client,
            "path": target_path.to_string_lossy(),
            "present": entry.is_some(),
        });
        if let Some(entry) = entry {
            item["entry"] = entry;
        }
        configs.push(item);
    }

    if json_output {
        print_json(&json!({ "configs": configs }))?;
    } else {
        for item in &configs {
            println!("{}", list_row(item));
        }
    }
    Ok(())
}

/// Renders one `mcp list` row. Review FIND-629 round 2: an error row must
/// never read as a clean "not injected" in text mode — the error branch is
/// checked first, ahead of the path/present match.
fn list_row(item: &Value) -> String {
    let client = item["client"].as_str().unwrap_or("?");
    if let Some(err) = item["error"].as_str() {
        return match item["path"].as_str() {
            Some(path) => format!("{client}: error ({path}): {err}"),
            None => format!("{client}: unavailable ({err})"),
        };
    }
    match (item["path"].as_str(), item["present"].as_bool()) {
        (Some(path), Some(true)) => format!("{client}: injected ({path})"),
        (Some(path), _) => format!("{client}: not injected ({path})"),
        _ => format!("{client}: unavailable (unknown error)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Commands, McpCommand};
    use clap::Parser;

    /// Absolute, platform-shaped database path: no filesystem access, so the
    /// assertions below never depend on the CWD or on the directory existing.
    fn test_db() -> &'static str {
        if cfg!(windows) {
            r"C:\vantadb-test\db"
        } else {
            "/var/tmp/vantadb-test/db"
        }
    }

    /// The argv a client will actually execute, as emitted into its config.
    fn emitted_argv(client: &str, config: &Value) -> Vec<String> {
        let entry = if client == "opencode" {
            &config["mcp"]["vantadb"]
        } else {
            &config["mcpServers"]["vantadb"]
        };
        let raw = if client == "opencode" {
            // OpenCode spells the argv as `command`, binary first.
            let command = entry["command"]
                .as_array()
                .unwrap_or_else(|| panic!("{client}: 'command' must be an array, got {entry}"));
            assert_eq!(command[0], "vanta-cli", "{client}: argv[0] is the binary");
            &command[1..]
        } else {
            entry["args"]
                .as_array()
                .unwrap_or_else(|| panic!("{client}: 'args' must be an array, got {entry}"))
        };
        raw.iter()
            .map(|v| v.as_str().expect("argv entries are strings").to_string())
            .collect()
    }

    // ASan (required since `3ae7fd37e`) caught this on 2026-11-30:
    // `test_brain_profile_no_warning_when_binary_meets_minimum_version` panicked
    // with "Text file busy (os error 26)" because the fixture writes a binary and
    // execs it immediately — under ASan's fork storm another process inherits a
    // writable fd and `exec` fails. Both branches of the retry are pinned here so
    // the guard cannot silently become "never retry" or "retry forever".
    #[test]
    fn test_busy_binary_is_retried_but_other_errors_are_not() {
        let mut attempts = 0;
        let out: std::io::Result<()> = retry_while_binary_busy(|| {
            attempts += 1;
            if attempts < 3 {
                Err(std::io::Error::from(std::io::ErrorKind::ExecutableFileBusy))
            } else {
                Ok(())
            }
        });
        assert!(out.is_ok(), "a transient busy binary must be retried");
        assert_eq!(attempts, 3, "two busy failures then success = 3 attempts");

        let mut not_found_attempts = 0;
        let err = retry_while_binary_busy(|| {
            not_found_attempts += 1;
            Err::<(), _>(std::io::Error::from(std::io::ErrorKind::NotFound))
        });
        assert!(err.is_err());
        assert_eq!(
            not_found_attempts, 1,
            "a permanently missing binary must not be retried"
        );

        let mut exhausted = 0;
        let err = retry_while_binary_busy(|| {
            exhausted += 1;
            Err::<(), _>(std::io::Error::from(std::io::ErrorKind::ExecutableFileBusy))
        });
        assert!(err.is_err());
        assert_eq!(
            exhausted,
            i32::try_from(VERSION_PROBE_SPAWN_ATTEMPTS).unwrap(),
            "a binary that stays busy must stop after the bounded attempts"
        );
    }

    #[test]
    fn test_unsupported_client_rejected() {
        let err = cmd_mcp_init(test_db(), "unknown-client", "brain", None, true, false);
        assert!(err.is_err());
        let msg = err.err().unwrap().to_string();
        assert!(msg.contains("Unsupported client 'unknown-client'"));
    }

    // FIND-751: `var_os` returns `Some("")` for `HOME=`, and `PathBuf::from("")`
    // joined with a file name is a path relative to the CWD. The resolved path
    // is the first thing the handler computes (`target_path`), and its `?` runs
    // before any read/write, so an error here means no file is written and no
    // success is reported.
    #[test]
    fn test_empty_home_never_resolves_a_cwd_relative_config() {
        for client in ["cursor", "windsurf", "opencode"] {
            let absent = resolve_default_config_path_from(client, None, None, false);
            assert!(
                absent.is_err(),
                "{client}: an unset HOME must not resolve a config path"
            );

            let empty =
                resolve_default_config_path_from(client, Some(OsString::new()), None, false);
            let msg = empty
                .expect_err("an empty HOME must not resolve a CWD-relative config")
                .to_string();
            assert!(
                msg.contains("--config") && msg.contains("USERPROFILE"),
                "{client}: the error must be actionable, got: {msg}"
            );
        }

        // `claude-code` keeps its project-scoped `.mcp.json` branch, so it only
        // needs a home when no local config exists.
        assert!(
            resolve_default_config_path_from("claude-code", None, None, false).is_err(),
            "claude-code: an unset HOME must not resolve a CWD-relative config"
        );
        assert!(
            resolve_default_config_path_from("claude-code", Some(OsString::new()), None, false)
                .is_err(),
            "claude-code: an empty HOME must not resolve a CWD-relative config"
        );
        assert_eq!(
            resolve_default_config_path_from("claude-code", None, None, true).unwrap(),
            PathBuf::from(".mcp.json"),
            "the project-scoped config still wins without a home"
        );
    }

    #[test]
    fn test_home_value_resolves_under_home() {
        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\tester")
        } else {
            PathBuf::from("/home/tester")
        };

        assert_eq!(
            resolve_default_config_path_from(
                "cursor",
                Some(home.clone().into_os_string()),
                None,
                false
            )
            .unwrap(),
            home.join(".cursor").join("mcp.json")
        );
        assert_eq!(
            resolve_default_config_path_from(
                "windsurf",
                Some(home.clone().into_os_string()),
                None,
                false
            )
            .unwrap(),
            home.join(".codeium")
                .join("windsurf")
                .join("mcp_config.json")
        );
        assert_eq!(
            resolve_default_config_path_from(
                "claude-code",
                Some(home.clone().into_os_string()),
                None,
                false
            )
            .unwrap(),
            home.join(".claude.json")
        );
        assert_eq!(
            resolve_default_config_path_from(
                "opencode",
                Some(home.clone().into_os_string()),
                None,
                false
            )
            .unwrap(),
            home.join(".config").join("opencode").join("opencode.json")
        );
    }

    #[test]
    fn test_opencode_config_resolves_the_real_user_config_dir() {
        // FIND-944: the default is the USER config OpenCode actually reads
        // ($XDG_CONFIG_HOME/opencode/opencode.json, else ~/.config/opencode/),
        // never a CWD-relative project file. A project config stays available
        // only as an explicit --config choice.
        let home = if cfg!(windows) {
            PathBuf::from(r"C:\Users\tester")
        } else {
            PathBuf::from("/home/tester")
        };
        assert_eq!(
            resolve_default_config_path_from(
                "opencode",
                Some(home.clone().into_os_string()),
                None,
                false
            )
            .unwrap(),
            home.join(".config").join("opencode").join("opencode.json")
        );

        let xdg = if cfg!(windows) {
            PathBuf::from(r"C:\xdg")
        } else {
            PathBuf::from("/xdg")
        };
        assert_eq!(
            resolve_default_config_path_from(
                "opencode",
                None,
                Some(xdg.clone().into_os_string()),
                false
            )
            .unwrap(),
            xdg.join("opencode").join("opencode.json"),
            "XDG_CONFIG_HOME wins over HOME and needs no home at all"
        );

        assert!(
            resolve_default_config_path_from("opencode", None, None, false).is_err(),
            "no HOME and no XDG_CONFIG_HOME must not resolve a CWD-relative path"
        );
        assert!(
            resolve_default_config_path_from(
                "opencode",
                Some(OsString::new()),
                Some(OsString::new()),
                false
            )
            .is_err(),
            "empty HOME/XDG_CONFIG_HOME must not resolve a CWD-relative path"
        );
    }

    #[test]
    fn test_inject_preserves_existing_mcp_servers_and_keys() {
        let existing = json!({
            "otherKey": "preserved_value",
            "mcpServers": {
                "fetch": {
                    "command": "uvx",
                    "args": ["mcp-server-fetch"]
                }
            }
        });
        let existing_str = serde_json::to_string(&existing).unwrap();

        let updated = inject_mcp_config(
            "claude-code",
            "brain",
            Path::new(test_db()),
            Some(&existing_str),
        )
        .unwrap();

        assert_eq!(updated["otherKey"], "preserved_value");
        assert_eq!(updated["mcpServers"]["fetch"]["command"], "uvx");

        let vanta_entry = &updated["mcpServers"]["vantadb"];
        assert_eq!(vanta_entry["command"], "vanta-cli");
        assert_eq!(
            vanta_entry["args"],
            json!(["server", "--mcp", "--db", test_db()])
        );
        assert_eq!(vanta_entry["env"]["VANTADB_MCP_PROFILE"], "brain");
        assert!(
            vanta_entry["env"].get("VANTADB_STORAGE_PATH").is_none(),
            "the Cursor-family schema carries the path in --db only"
        );
    }

    #[test]
    fn test_opencode_uses_mcp_container_key() {
        let existing = json!({
            "version": "1.0",
            "mcp": {
                "existing_tool": {
                    "command": "node"
                }
            }
        });
        let existing_str = serde_json::to_string(&existing).unwrap();

        let updated = inject_mcp_config(
            "opencode",
            "brain",
            Path::new(test_db()),
            Some(&existing_str),
        )
        .unwrap();

        assert_eq!(updated["version"], "1.0");
        assert_eq!(updated["mcp"]["existing_tool"]["command"], "node");
        assert!(updated.get("mcpServers").is_none());

        // OpenCode schema: `type: local`, `command` as an array, `environment`.
        // A Cursor-shaped entry (command string + `args` + `env`) is ignored by
        // OpenCode without an error, so the keys are pinned explicitly.
        let entry = &updated["mcp"]["vantadb"];
        assert_eq!(entry["type"], "local");
        assert!(
            entry["command"].is_array(),
            "OpenCode requires 'command' to be an array, got {entry}"
        );
        assert_eq!(
            entry["command"],
            json!(["vanta-cli", "server", "--mcp", "--db", test_db()])
        );
        assert_eq!(entry["environment"]["VANTADB_MCP_PROFILE"], "brain");
        assert_eq!(entry["environment"]["VANTADB_STORAGE_PATH"], test_db());
        assert_eq!(entry["enabled"], true);
        assert!(
            entry.get("args").is_none() && entry.get("env").is_none(),
            "the Cursor schema is not read by OpenCode: {entry}"
        );
    }

    #[test]
    fn test_all_4_clients_on_tempdir() {
        let tmp = tempfile::tempdir().unwrap();

        // 1. claude-code
        let claude_path = tmp.path().join("claude_code.json");
        cmd_mcp_init(
            test_db(),
            "claude-code",
            "brain",
            Some(&claude_path),
            false,
            false,
        )
        .unwrap();
        assert!(claude_path.exists());
        let content: Value =
            serde_json::from_str(&std::fs::read_to_string(&claude_path).unwrap()).unwrap();
        assert_eq!(content["mcpServers"]["vantadb"]["command"], "vanta-cli");
        assert_eq!(
            content["mcpServers"]["vantadb"]["args"],
            json!(["server", "--mcp", "--db", test_db()])
        );
        assert_eq!(
            content["mcpServers"]["vantadb"]["env"]["VANTADB_MCP_PROFILE"],
            "brain"
        );

        // 2. cursor
        let cursor_path = tmp.path().join(".cursor").join("mcp.json");
        cmd_mcp_init(
            test_db(),
            "cursor",
            "brain",
            Some(&cursor_path),
            false,
            false,
        )
        .unwrap();
        assert!(cursor_path.exists());
        let content: Value =
            serde_json::from_str(&std::fs::read_to_string(&cursor_path).unwrap()).unwrap();
        assert_eq!(content["mcpServers"]["vantadb"]["command"], "vanta-cli");
        assert_eq!(
            content["mcpServers"]["vantadb"]["args"],
            json!(["server", "--mcp", "--db", test_db()])
        );

        // 3. windsurf
        let windsurf_path = tmp
            .path()
            .join("codeium")
            .join("windsurf")
            .join("mcp_config.json");
        cmd_mcp_init(
            test_db(),
            "windsurf",
            "brain",
            Some(&windsurf_path),
            false,
            false,
        )
        .unwrap();
        assert!(windsurf_path.exists());
        let content: Value =
            serde_json::from_str(&std::fs::read_to_string(&windsurf_path).unwrap()).unwrap();
        assert_eq!(content["mcpServers"]["vantadb"]["command"], "vanta-cli");
        assert_eq!(
            content["mcpServers"]["vantadb"]["args"],
            json!(["server", "--mcp", "--db", test_db()])
        );

        // 4. opencode
        let opencode_path = tmp.path().join(".opencode").join("opencode.json");
        cmd_mcp_init(
            test_db(),
            "opencode",
            "brain",
            Some(&opencode_path),
            false,
            false,
        )
        .unwrap();
        assert!(opencode_path.exists());
        let content: Value =
            serde_json::from_str(&std::fs::read_to_string(&opencode_path).unwrap()).unwrap();
        assert_eq!(
            content["mcp"]["vantadb"]["command"],
            json!(["vanta-cli", "server", "--mcp", "--db", test_db()])
        );
    }

    // The regression this file exists for: `mcp init` emitted
    // `server --mcp --profile brain`, a flag `Commands::Server` does not declare,
    // so clap aborted on every generated config. Nothing in the repo parsed the
    // generated argv back — these two tests are that missing proof.
    #[test]
    fn test_generated_argv_parses_with_the_real_cli() {
        for client in SUPPORTED_CLIENTS {
            let config = inject_mcp_config(client, "brain", Path::new(test_db()), None).unwrap();
            let mut argv = vec!["vanta-cli".to_string()];
            argv.extend(emitted_argv(client, &config));

            assert!(
                !argv.iter().any(|a| a == "--profile"),
                "{client}: the profile must travel in the environment, not the argv: {argv:?}"
            );

            let parsed = Cli::try_parse_from(&argv)
                .unwrap_or_else(|e| panic!("{client}: generated argv {argv:?} must parse: {e}"));
            match parsed.command {
                Commands::Server { mcp, .. } => assert!(mcp, "{client}: --mcp must be set"),
                other => panic!("{client}: expected `server --mcp`, got {other:?}"),
            }
            assert_eq!(
                Path::new(&parsed.db),
                Path::new(test_db()),
                "{client}: the emitted --db must reach clap verbatim"
            );
        }
    }

    #[test]
    fn test_profile_flag_in_argv_is_rejected_by_the_real_cli() {
        let mut argv: Vec<String> = vec![
            "vanta-cli".to_string(),
            "server".to_string(),
            "--mcp".to_string(),
            "--db".to_string(),
            test_db().to_string(),
        ];
        assert!(
            Cli::try_parse_from(&argv).is_ok(),
            "the current argv must parse: {argv:?}"
        );

        // Re-introducing `--profile` is exactly the regression: prove the flag is
        // rejected by clap itself, not merely absent from the emitted array.
        argv.splice(3..3, ["--profile".to_string(), "brain".to_string()]);
        assert!(
            Cli::try_parse_from(&argv).is_err(),
            "`--profile` must not be accepted by `server`: {argv:?}"
        );
    }

    #[test]
    fn test_relative_db_is_emitted_absolute() {
        let absolute = absolute_db_path("./db");
        assert!(
            absolute.is_absolute(),
            "the client runs from its own CWD: {absolute:?} must be absolute"
        );
        assert!(
            absolute.ends_with("db"),
            "the last component must survive: {absolute:?}"
        );

        let already = Path::new(test_db());
        assert_eq!(absolute_db_path(test_db()), already, "idempotent");
    }

    #[test]
    fn test_dry_run_does_not_create_file() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("dry_run_test.json");

        cmd_mcp_init(test_db(), "cursor", "brain", Some(&target), true, false).unwrap();
        assert!(!target.exists(), "Dry run must not create the target file");
    }

    // ── FIND-629: mcp remove / mcp list ──

    #[test]
    fn test_remove_mcp_config_removes_only_the_vantadb_entry() {
        let existing = json!({
            "theme": "dark",
            "mcpServers": {
                "vantadb": { "command": "vanta-cli" },
                "other": { "command": "other-server" },
            },
        })
        .to_string();
        let (updated, removed) = remove_mcp_config("cursor", Some(&existing)).unwrap();
        assert!(removed, "the injected entry must be reported removed");
        assert!(
            updated["mcpServers"].get("vantadb").is_none(),
            "vantadb entry gone: {updated}"
        );
        assert_eq!(
            updated["mcpServers"]["other"]["command"], "other-server",
            "sibling servers survive the removal: {updated}"
        );
        assert_eq!(updated["theme"], "dark", "unrelated top-level keys survive");

        // opencode keeps its entries under `mcp`, not `mcpServers`.
        let (updated, removed) =
            remove_mcp_config("opencode", Some(r#"{"mcp":{"vantadb":{}}}"#)).unwrap();
        assert!(removed);
        assert!(updated["mcp"].as_object().unwrap().is_empty());
    }

    #[test]
    fn test_remove_and_inspect_absent_entry_report_nothing() {
        let existing = r#"{"mcpServers":{"other":{}}}"#;
        let (_updated, removed) = remove_mcp_config("cursor", Some(existing)).unwrap();
        assert!(!removed, "no vantadb entry → nothing removed");
        assert!(
            inspect_mcp_config("cursor", Some(existing))
                .unwrap()
                .is_none(),
            "no vantadb entry → inspect finds none"
        );
        assert!(
            inspect_mcp_config("cursor", None).unwrap().is_none(),
            "missing file content → inspect finds none"
        );
    }

    #[test]
    fn test_inspect_returns_the_injected_entry() {
        let config = inject_mcp_config("cursor", "brain", Path::new(test_db()), None).unwrap();
        let entry = inspect_mcp_config("cursor", Some(&config.to_string()))
            .unwrap()
            .expect("the injected entry must be found");
        assert_eq!(entry["command"], "vanta-cli");
        assert_eq!(entry["env"]["VANTADB_MCP_PROFILE"], "brain");
        assert!(
            inspect_mcp_config("opencode", Some(&config.to_string()))
                .unwrap()
                .is_none(),
            "opencode reads the `mcp` container: a cursor document has no entry there"
        );
    }

    #[test]
    fn test_cmd_remove_detaches_what_init_injected() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mcp.json");
        std::fs::write(
            &target,
            r#"{"mcpServers":{"other":{"command":"other-server"}}}"#,
        )
        .unwrap();

        cmd_mcp_init(test_db(), "cursor", "brain", Some(&target), false, false).unwrap();
        let after_init: Value =
            serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(after_init["mcpServers"]["vantadb"]["command"], "vanta-cli");

        cmd_mcp_remove(Some("cursor"), Some(&target), false, false).unwrap();
        let after_remove: Value =
            serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
        assert!(
            after_remove["mcpServers"].get("vantadb").is_none(),
            "remove must detach the injected entry: {after_remove}"
        );
        assert_eq!(
            after_remove["mcpServers"]["other"]["command"], "other-server",
            "pre-existing servers survive an init+remove round-trip"
        );

        // Idempotent: a second remove reports nothing but still succeeds,
        // and a remove against a missing file must not create one.
        cmd_mcp_remove(Some("cursor"), Some(&target), false, false).unwrap();
        let missing = tmp.path().join("never_existed.json");
        cmd_mcp_remove(Some("cursor"), Some(&missing), false, false).unwrap();
        assert!(
            !missing.exists(),
            "remove against a missing file creates nothing"
        );
    }

    #[test]
    fn test_cmd_list_guards_and_single_client() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mcp.json");
        cmd_mcp_init(test_db(), "cursor", "brain", Some(&target), false, false).unwrap();

        cmd_mcp_list(Some("cursor"), Some(&target), false).unwrap();
        cmd_mcp_list(Some("cursor"), Some(&target), true).unwrap();

        let err = cmd_mcp_list(None, Some(&target), false)
            .expect_err("--config without --client must be rejected");
        assert!(err.to_string().contains("--config-path requires --client"));

        let err = cmd_mcp_list(Some("unknown-client"), None, false)
            .expect_err("an unknown client must be rejected, not silently skipped");
        assert!(err.to_string().contains("Unsupported client"));

        // Review FIND-629 R2: a corrupt config must degrade to a per-client
        // error row, never abort the audit (listing exits Ok).
        let corrupt = tmp.path().join("corrupt.json");
        std::fs::write(&corrupt, "{ truncated").unwrap();
        cmd_mcp_list(Some("cursor"), Some(&corrupt), false)
            .expect("corrupt config must be reported in place, not abort the listing");
        cmd_mcp_list(Some("cursor"), Some(&corrupt), true).expect("same in json mode");

        // Review FIND-629 round 2: the TEXT row for a corrupt config must
        // surface the error, never read as a clean "not injected".
        let corrupt_row = json!({
            "client": "cursor",
            "path": "/tmp/corrupt.json",
            "present": false,
            "error": "Failed to parse existing JSON config",
        });
        assert_eq!(
            list_row(&corrupt_row),
            "cursor: error (/tmp/corrupt.json): Failed to parse existing JSON config"
        );
        let injected_row = json!({"client": "cursor", "path": "/tmp/m.json", "present": true});
        assert_eq!(list_row(&injected_row), "cursor: injected (/tmp/m.json)");
        let absent_row = json!({"client": "cursor", "path": "/tmp/m.json", "present": false});
        assert_eq!(list_row(&absent_row), "cursor: not injected (/tmp/m.json)");

        // Review FIND-629 Optional 1: `remove` never guesses a client.
        let err = cmd_mcp_remove(None, Some(&target), false, false)
            .expect_err("remove without --client must be rejected");
        assert!(err.to_string().contains("--client is required"));
    }

    #[test]
    fn test_remove_and_list_parse_with_the_real_cli() {
        let parsed = Cli::try_parse_from([
            "vanta-cli",
            "mcp",
            "remove",
            "--client",
            "cursor",
            "--config-path",
            "/tmp/m.json",
            "--dry-run",
        ])
        .expect("`mcp remove` must parse with all its flags");
        match parsed.command {
            Commands::Mcp(McpCommand::Remove {
                client,
                config_path,
                dry_run,
            }) => {
                assert_eq!(client.as_deref(), Some("cursor"));
                assert_eq!(
                    config_path.as_deref(),
                    Some(std::path::Path::new("/tmp/m.json"))
                );
                assert!(dry_run);
            }
            other => panic!("expected `mcp remove`, got {other:?}"),
        }

        let parsed = Cli::try_parse_from(["vanta-cli", "mcp", "list"]).expect("`mcp list` parses");
        match parsed.command {
            Commands::Mcp(McpCommand::List { client, .. }) => {
                assert_eq!(client, None, "bare `mcp list` audits every client");
            }
            other => panic!("expected `mcp list`, got {other:?}"),
        }

        let parsed = Cli::try_parse_from([
            "vanta-cli",
            "mcp",
            "list",
            "--client",
            "opencode",
            "--config-path",
            "/tmp/o.json",
        ])
        .expect("`mcp list` with flags must parse");
        match parsed.command {
            Commands::Mcp(McpCommand::List {
                client,
                config_path,
            }) => {
                assert_eq!(client.as_deref(), Some("opencode"));
                assert!(config_path.is_some());
            }
            other => panic!("expected `mcp list`, got {other:?}"),
        }
    }

    #[test]
    fn test_corrupt_json_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("corrupt.json");
        std::fs::write(&target, "{ not valid json").unwrap();

        let err = cmd_mcp_init(test_db(), "cursor", "brain", Some(&target), false, false);
        assert!(err.is_err());
        let msg = err.err().unwrap().to_string();
        assert!(msg.contains("Failed to parse existing JSON config"));
    }

    fn write_fake_version_binary(dir: &Path, name: &str, version_line: &str) -> PathBuf {
        #[cfg(windows)]
        {
            let path = dir.join(format!("{name}.cmd"));
            std::fs::write(&path, format!("@echo off\r\necho {version_line}\r\n")).unwrap();
            path
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join(name);
            std::fs::write(&path, format!("#!/bin/sh\necho \"{version_line}\"\n")).unwrap();
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap();
            path
        }
    }

    fn write_slow_binary(dir: &Path, name: &str) -> PathBuf {
        #[cfg(windows)]
        {
            // Pure in-process cmd loop (no grandchild process) so `child.kill()`
            // releases every handle immediately without triggering nextest leak-fail.
            let path = dir.join(format!("{name}.cmd"));
            std::fs::write(&path, "@echo off\r\n:loop\r\ngoto loop\r\n").unwrap();
            path
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join(name);
            // `exec` replaces the shell process so `child.kill()` kills `sleep` directly.
            std::fs::write(&path, "#!/bin/sh\nexec sleep 2\n").unwrap();
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap();
            path
        }
    }

    #[test]
    fn test_brain_profile_warns_when_binary_predates_0_10_0() {
        let tmp = tempfile::tempdir().unwrap();
        let old_bin = write_fake_version_binary(tmp.path(), "vanta_old", "vanta-cli 0.6.1");
        let target = tmp.path().join("cursor_old.json");

        let warning = cmd_mcp_init_with_binary(
            test_db(),
            "cursor",
            "brain",
            Some(&target),
            false,
            false,
            &old_bin,
            Duration::from_secs(2),
        )
        .expect("old binary must emit a warning without failing mcp init");

        assert!(target.exists(), "config file must still be written");
        let msg = warning.expect("expected warning when binary version < 0.10.0");
        assert!(
            msg.contains("0.6.1"),
            "warning should cite detected version: {msg}"
        );
        assert!(
            msg.contains("0.10.0"),
            "warning should cite minimum version 0.10.0: {msg}"
        );
        assert!(
            msg.contains("brain"),
            "warning should reference the brain profile: {msg}"
        );

        // Boundary check: 0.9.0 also predates 0.10.0
        let v090_bin = write_fake_version_binary(tmp.path(), "vanta_090", "vanta-cli 0.9.0");
        let target_090 = tmp.path().join("cursor_090.json");
        let warn_090 = cmd_mcp_init_with_binary(
            test_db(),
            "cursor",
            "brain",
            Some(&target_090),
            true,
            false,
            &v090_bin,
            Duration::from_secs(2),
        )
        .expect("0.9.0 binary must warn without failing");
        assert!(
            warn_090.as_deref().is_some_and(|w| w.contains("0.9.0")),
            "expected warning for 0.9.0, got: {warn_090:?}"
        );
    }

    #[test]
    fn test_brain_profile_no_warning_when_binary_meets_minimum_version() {
        let tmp = tempfile::tempdir().unwrap();
        let exact_bin = write_fake_version_binary(tmp.path(), "vanta_0100", "vanta-cli 0.10.0");
        let target = tmp.path().join("cursor_0100.json");

        let warning = cmd_mcp_init_with_binary(
            test_db(),
            "cursor",
            "brain",
            Some(&target),
            false,
            false,
            &exact_bin,
            Duration::from_secs(2),
        )
        .expect("valid binary must succeed");
        assert!(target.exists());
        assert!(
            warning.is_none(),
            "0.10.0 binary must not emit a warning, got: {warning:?}"
        );

        let newer_bin = write_fake_version_binary(tmp.path(), "vanta_100", "vanta-cli 1.0.0");
        let warn_newer = cmd_mcp_init_with_binary(
            test_db(),
            "claude-code",
            "brain",
            Some(&target),
            true,
            false,
            &newer_bin,
            Duration::from_secs(2),
        )
        .expect("newer binary must succeed");
        assert!(
            warn_newer.is_none(),
            "1.0.0 binary must not emit a warning, got: {warn_newer:?}"
        );
    }

    #[test]
    fn test_non_brain_profile_skips_version_warning_on_older_binary() {
        let tmp = tempfile::tempdir().unwrap();
        let old_bin = write_fake_version_binary(tmp.path(), "vanta_old_full", "vanta-cli 0.6.1");
        let target = tmp.path().join("cursor_full.json");

        let warning = cmd_mcp_init_with_binary(
            test_db(),
            "cursor",
            "full",
            Some(&target),
            true,
            false,
            &old_bin,
            Duration::from_secs(2),
        )
        .expect("non-brain profile must succeed");
        assert!(
            warning.is_none(),
            "non-brain profile should not emit brain version warning, got: {warning:?}"
        );
    }

    #[test]
    fn test_brain_profile_degraded_warning_on_probe_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let slow_bin = write_slow_binary(tmp.path(), "vanta_slow");
        let target = tmp.path().join("cursor_slow.json");

        let start = std::time::Instant::now();
        let warning = cmd_mcp_init_with_binary(
            test_db(),
            "cursor",
            "brain",
            Some(&target),
            true,
            false,
            &slow_bin,
            Duration::from_millis(120),
        )
        .expect("timed-out probe must degrade to a warning without failing");
        let elapsed = start.elapsed();

        assert!(
            elapsed < Duration::from_secs(2),
            "probe timeout must bound execution time, took {elapsed:?}"
        );
        let msg = warning.expect("expected degraded warning on timeout");
        assert!(
            msg.contains("Timed out") && msg.contains("0.10.0"),
            "unexpected timeout warning: {msg}"
        );
    }
}
