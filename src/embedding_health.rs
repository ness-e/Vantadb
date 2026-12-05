//! DEF-08 code-follow-up — visible fallback for local embeddings.
//!
//! Contract: `docs/dev/strategy/DISTRIBUTION.md` §7 and `docs/specs/SPEC.md` L74 —
//! "fallback avisado (`fallback: true`), nunca silencioso". This module is the
//! single probe behind every *status* surface (CLI `status`, MCP
//! `capabilities`, the `scripts/setup-embeddings.ps1` live test) so the notice text is
//! never duplicated per binding.
//!
//! Both documented triggers are covered:
//!
//! - **(a) ONNX Runtime unusable** — `ort::init_from` loads the dylib and
//!   checks its version, returning `Err` instead of panicking: the exact
//!   pre-check `src/llm.rs:341-419` runs before building a session (FIND-100).
//! - **(b) model files missing** (`model.onnx` + `tokenizer.json`) — the
//!   provider has no real session: strict mode fails closed
//!   (`Error::Embedding`) and non-strict inserts are stored WITHOUT a vector
//!   (`src/executor.rs` FIND-485) — synthetic vectors are never persisted.
//!
//! Approximation (deliberate, documented): files present ⇒ assumed real. A
//! present-but-corrupt model still degrades silently inside the provider;
//! detecting that needs a real inference run, which a status probe must not do.
//!
//! FIND-179 narrows that gap on two fronts, and each is explicit about what it
//! can prove:
//!
//! - **Cheap, always** — file-level sanity: a weights file too small to be a
//!   model, an HTML/JSON/ZIP page where the ONNX protobuf should be, a missing
//!   `tokenizer.json` (partial install). That is `ModelUnusable`, not `Ready`.
//! - **After a failed inference in this process** — the provider records the
//!   failure (`crate::llm::last_embedding_failure`) and it is reported here. A
//!   fresh process still cannot see it without running inference (which a
//!   status probe must not pay, FIND-706) — but the call that discovers it now
//!   fails loudly instead of serving a synthetic vector, so nothing degrades
//!   silently: `run_onnx` distinguishes "no model" from "model failed".
//!
//! What is left unverified is only the middle: a same-size, plausible ONNX with
//! a corrupted body, in a process that has not embedded yet. Closing that needs
//! a real forward pass in the probe (`ponytail:` ceiling, see `sniff_onnx`).
//!
//! Invariant: this module never mutates `src/llm.rs` state — it calls the same
//! public `ort` API the provider calls and mirrors the provider's dylib
//! resolution (`src/llm.rs:306-339`). `ort::init_from` only fills the same
//! cached dylib handle a real provider run would fill, and its failure mode
//! (plain `Err`, no global poisoning) is idempotent.

use serde::{Deserialize, Serialize};

use crate::config::Config;

/// Remedy printed with every degraded notice (DISTRIBUTION §7).
pub const REMEDY: &str =
    "pwsh scripts/setup-embeddings.ps1, then verify: python embeddings/verify.py --check";

/// Snapshot of the local-embedding setup, shaped for status surfaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddingHealth {
    /// Effective provider (`VANTADB_EMBEDDING_PROVIDER`; default `ollama`).
    pub provider: String,
    /// `true` = local embedding setup degraded (model files missing or ONNX
    /// Runtime unusable): embedding calls fail closed in strict mode and
    /// non-strict inserts are stored without a vector — no synthetic
    /// embeddings are ever served or persisted (FIND-484); `false` = local
    /// setup verified; `null` = not applicable (remote provider, or this build
    /// has no `embed-local` feature) — remote degradation is reported per call
    /// (EMB-13).
    pub fallback: Option<bool>,
    /// Degradation trigger, from the DISTRIBUTION §6 vocabulary: `"model"` or
    /// `"dylib"`. `null` when not degraded / not applicable.
    pub reason: Option<String>,
    /// Evidence: missing files or the `ort` load error.
    pub detail: Option<String>,
    /// Model directory probed (local provider only).
    pub model_dir: Option<String>,
    /// Whether a model was found under `model_dir` (weights file present). A
    /// partial install (weights without `tokenizer.json`) is `true` here and
    /// `Unusable` in `status` — the `detail` names what is missing.
    pub model_present: Option<bool>,
    /// User-facing notice — present only when `fallback == true`.
    pub notice: Option<String>,
    /// Diagnostic status: "Ready" (model files verified), "StrictUnavailable"
    /// (model missing in strict mode), "DegradedDummy" (model missing,
    /// non-strict — historical wire name kept for compatibility; the engine
    /// still serves no synthetic embeddings: nodes are stored without a
    /// vector), "ModelUnusable" (model present but not executable — corrupt or
    /// truncated file, partial install, or a failed inference in this process;
    /// FIND-179), "NotApplicable" (no embed-local feature or remote provider).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

impl EmbeddingHealth {
    /// Returns true if the embedding provider is fully loaded and ready for inference.
    pub fn is_ready(&self) -> bool {
        self.status.as_deref() == Some("Ready")
    }

    /// Returns true if this build lacks local ONNX embedding capabilities or is using a remote provider.
    pub fn is_not_applicable(&self) -> bool {
        self.status.as_deref() == Some("NotApplicable")
    }

    /// Returns true if local embeddings are missing and strict mode is active (fail-closed).
    pub fn is_strict_unavailable(&self) -> bool {
        self.status.as_deref() == Some("StrictUnavailable")
    }
}

/// Probe the effective embedding setup (env-aware, cheap, never panics).
pub fn embedding_health() -> EmbeddingHealth {
    let cfg = Config::default().llm_cfg();
    #[cfg(feature = "embed-local")]
    {
        // FIND-697: same resolution the provider uses, so `capabilities`
        // reports the model the session would actually load.
        let model_dir = crate::config::resolve_local_model_path(&cfg.local_model_path);
        health_for(
            &cfg.embedding_provider,
            &model_dir.to_string_lossy(),
            cfg.strict_embeddings,
        )
    }
    #[cfg(not(feature = "embed-local"))]
    {
        // Local ONNX is not compiled in: nothing to probe (no dummy provider to
        // route to), so the status is "not applicable" rather than a guess.
        not_applicable(
            &cfg.embedding_provider,
            "this build has no `embed-local` feature: local ONNX is not compiled",
        )
    }
}

/// Build the health snapshot for a given provider/model dir (pure routing).
#[cfg(feature = "embed-local")]
fn health_for(provider: &str, model_dir: &str, strict_embeddings: bool) -> EmbeddingHealth {
    // Mirrors `get_embedding_provider()` feature routing: with `remote-inference`
    // only `openai`/`ollama` are remote; without it, everything routes local.
    if routes_to_local(provider) {
        return local_health_with_strict(
            provider,
            model_dir,
            model_presence(model_dir),
            ort_load_error(),
            crate::llm::last_embedding_failure(model_dir),
            strict_embeddings,
        );
    }
    not_applicable(
        provider,
        &format!(
            "provider '{provider}' is remote: a failed call degrades per call (EMB-13), \
             not to a local dummy provider"
        ),
    )
}

/// What a cheap file probe can prove about the installed model (FIND-179).
///
/// Not "is it executable": that costs a session load (~2.4 s with the weights
/// resident, FIND-706), which a status probe must not pay. The split that
/// matters is "nothing installed" (the documented dummy path) vs "installed but
/// not usable" (must be reported — never silent).
#[cfg(feature = "embed-local")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum ModelFiles {
    /// No weights at all: nothing installed here.
    Absent,
    /// Weights + tokenizer present and structurally plausible.
    Present,
    /// Weights present but not loadable: corrupt/truncated files, an HTML error
    /// page saved as `model.onnx`, or a partial install with no tokenizer.
    Unusable(String),
}

/// Routing mirror of `get_embedding_provider()` (src/llm.rs:57-111).
///
/// `pub(crate)`: the INSERT path (`src/executor.rs`) routes the same way to
/// decide whether a provider vector is real or synthetic (FIND-485).
#[cfg(feature = "embed-local")]
pub(crate) fn routes_to_local(provider: &str) -> bool {
    #[cfg(feature = "remote-inference")]
    {
        !matches!(provider, "openai" | "ollama")
    }
    #[cfg(not(feature = "remote-inference"))]
    {
        let _ = provider;
        true
    }
}

/// Verdict for the local ONNX path from already-probed facts (pure — testable
/// without touching the environment).
#[cfg(all(test, feature = "embed-local"))]
fn local_health(
    provider: &str,
    model_dir: &str,
    model_present: bool,
    ort_err: Option<String>,
) -> EmbeddingHealth {
    let files = if model_present {
        ModelFiles::Present
    } else {
        ModelFiles::Absent
    };
    local_health_with_strict(provider, model_dir, files, ort_err, None, false)
}

#[cfg(feature = "embed-local")]
fn local_health_with_strict(
    provider: &str,
    model_dir: &str,
    files: ModelFiles,
    ort_err: Option<String>,
    runtime_err: Option<String>,
    strict_embeddings: bool,
) -> EmbeddingHealth {
    let mut problems = Vec::new();
    if matches!(files, ModelFiles::Absent) {
        problems.push(format!(
            "model files missing under '{model_dir}' (model.onnx + tokenizer.json)"
        ));
    }
    if let ModelFiles::Unusable(why) = &files {
        problems.push(format!("model files present but not usable: {why}"));
    }
    if let Some(err) = ort_err.as_deref() {
        problems.push(format!("ONNX Runtime unusable: {err}"));
    }
    if let Some(err) = runtime_err.as_deref() {
        problems.push(format!("in-process inference failed: {err}"));
    }
    let degraded = !problems.is_empty();
    // FIND-179: "present but broken" is its own verdict — it is NOT the
    // "nothing installed" state, so it must not wear the same status.
    let unusable = matches!(files, ModelFiles::Unusable(_)) || runtime_err.is_some();
    let status = if !degraded {
        Some("Ready".to_string())
    } else if unusable {
        Some("ModelUnusable".to_string())
    } else if strict_embeddings {
        Some("StrictUnavailable".to_string())
    } else {
        Some("DegradedDummy".to_string())
    };
    let reason = if !degraded {
        None
    } else if matches!(files, ModelFiles::Present) && runtime_err.is_none() {
        // Files look fine and the files were never the problem: the runtime is.
        Some("dylib".to_string())
    } else {
        Some("model".to_string())
    };
    let detail = if degraded {
        let base = problems.join("; ");
        if strict_embeddings {
            Some(format!(
                "{base}; strict mode active (operations fail closed)"
            ))
        } else {
            Some(base)
        }
    } else {
        None
    };
    EmbeddingHealth {
        provider: provider.to_string(),
        fallback: Some(degraded),
        reason,
        detail: detail.clone(),
        model_dir: Some(model_dir.to_string()),
        model_present: Some(!matches!(files, ModelFiles::Absent)),
        notice: detail.as_ref().map(|d| build_notice(d)),
        status,
    }
}

/// The notice contract (DISTRIBUTION §7): machine-readable flag + consequence
/// + remedy, in one line.
///
/// FIND-484: the text must describe the fail-closed reality — the engine
/// never serves or persists synthetic embeddings (strict mode returns
/// `Error::Embedding`; non-strict inserts are stored without a vector), so
/// the old "serves deterministic dummy embeddings" claim was simply false.
#[cfg(feature = "embed-local")]
fn build_notice(detail: &str) -> String {
    format!(
        "[vantadb] Local embeddings degraded (fallback: true): {detail}. \
         Recall is NOT semantic until restored — the engine fails closed \
         (strict mode) or stores nodes without a vector; it never serves \
         synthetic embeddings. Fix: {REMEDY}"
    )
}

/// "Not applicable" snapshot (remote provider / no `embed-local` build).
fn not_applicable(provider: &str, detail: &str) -> EmbeddingHealth {
    EmbeddingHealth {
        provider: provider.to_string(),
        fallback: None,
        reason: None,
        detail: Some(detail.to_string()),
        model_dir: None,
        model_present: None,
        notice: None,
        status: Some("NotApplicable".to_string()),
    }
}

/// The weights file the loader would commit (FIND-179).
///
/// Delegates to the provider's own resolution (FIND-703: a probe that disagrees
/// with the loader is worse than no probe) instead of keeping a second copy of
/// the candidate order.
#[cfg(feature = "embed-local")]
fn onnx_file(dir: &str) -> Option<std::path::PathBuf> {
    crate::llm::LocalOnnxProvider::resolve_model_path(dir)
}

/// First tokenizer file present under `dir` — same candidates + one-level scan
/// as the loader.
#[cfg(feature = "embed-local")]
fn tokenizer_file(dir: &str) -> Option<std::path::PathBuf> {
    crate::llm::LocalOnnxProvider::tokenizer_candidates(dir)
        .into_iter()
        .find(|p| p.exists())
        .or_else(|| {
            entries_one_level(dir)
                .into_iter()
                .map(|e| e.join("tokenizer.json"))
                .find(|p| p.exists())
        })
}

/// Classify the installed model from cheap file facts (FIND-179).
#[cfg(feature = "embed-local")]
fn model_presence(dir: &str) -> ModelFiles {
    let Some(onnx) = onnx_file(dir) else {
        return ModelFiles::Absent;
    };
    let Some(tokenizer) = tokenizer_file(dir) else {
        return ModelFiles::Unusable(format!(
            "model weights found ('{}') but tokenizer.json is missing (partial install)",
            onnx.display()
        ));
    };
    if let Some(problem) = sniff_onnx(&onnx) {
        return ModelFiles::Unusable(problem);
    }
    if let Some(problem) = sniff_tokenizer(&tokenizer) {
        return ModelFiles::Unusable(problem);
    }
    ModelFiles::Present
}

/// Real embedding models are tens of MB; this floor only catches a file
/// truncated to nothing or to a stub. A minimal-but-valid `ModelProto` can be
/// smaller, so the floor is a heuristic for shipped models, not a schema rule.
#[cfg(feature = "embed-local")]
const MIN_ONNX_BYTES: u64 = 512;

/// `Some(problem)` only on *positive* evidence that a JSON tokenizer can't be.
///
/// `tokenizer.json` is normally hundreds of KB; the floor only catches a file
/// truncated to nothing. The real signal is the leading `{` — a size floor high
/// enough to prove "this is a tokenizer" would also reject hand-made fixtures.
#[cfg(feature = "embed-local")]
const MIN_TOKENIZER_BYTES: u64 = 8;

/// The first bytes of `path`, or a problem describing why they can't be read.
#[cfg(feature = "embed-local")]
fn head_bytes(path: &std::path::Path) -> Result<[u8; 8], String> {
    use std::io::Read;
    let mut buf = [0u8; 8];
    let read = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .map_err(|e| format!("'{}' cannot be read: {e}", path.display()))?;
    if read == 0 {
        return Err(format!("'{}' is empty", path.display()));
    }
    Ok(buf)
}

/// `Some(problem)` when the weights file cannot be an ONNX model (FIND-179).
///
/// Only unambiguous signals are reported (wrong size, an HTML/JSON/ZIP body,
/// unreadable file) and everything else is treated as usable: a false "corrupt"
/// on a healthy install is worse than a missed detection, which the provider's
/// loud load failure still covers.
///
/// ponytail: header sniff, not a protobuf parse — a plausible-size ONNX with a
/// corrupted *body* is caught at session load (loud since FIND-179), not here.
/// Upgrade path: parse the graph with an `onnx` crate if `status` ever gets a
/// time budget (a full session is ~2.4 s, FIND-706).
#[cfg(feature = "embed-local")]
fn sniff_onnx(path: &std::path::Path) -> Option<String> {
    let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if len < MIN_ONNX_BYTES {
        return Some(format!(
            "'{}' is {len} bytes — too small to be an ONNX model (truncated or failed download)",
            path.display()
        ));
    }
    let head = match head_bytes(path) {
        Ok(head) => head,
        Err(problem) => return Some(problem),
    };
    if head.starts_with(b"<") {
        return Some(format!(
            "'{}' starts with `<` — an HTML page saved as the model, not an ONNX file",
            path.display()
        ));
    }
    if head.starts_with(b"{") || head.starts_with(b"[") {
        return Some(format!(
            "'{}' starts with JSON — not an ONNX protobuf",
            path.display()
        ));
    }
    if head.starts_with(b"PK") {
        return Some(format!(
            "'{}' is a ZIP archive — not an ONNX protobuf",
            path.display()
        ));
    }
    None
}

/// `Some(problem)` when `tokenizer.json` can't be a tokenizer (FIND-179).
#[cfg(feature = "embed-local")]
fn sniff_tokenizer(path: &std::path::Path) -> Option<String> {
    let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if len < MIN_TOKENIZER_BYTES {
        return Some(format!(
            "'{}' is {len} bytes — too small to be a tokenizer.json (truncated or failed download)",
            path.display()
        ));
    }
    let head = match head_bytes(path) {
        Ok(head) => head,
        Err(problem) => return Some(problem),
    };
    // A tokenizer.json is a JSON *object*: the first non-whitespace byte is `{`.
    let first = head.iter().find(|b| !b.is_ascii_whitespace());
    if !matches!(first, Some(b'{')) {
        return Some(format!(
            "'{}' does not start with `{{` — not a tokenizer.json",
            path.display()
        ));
    }
    None
}

#[cfg(feature = "embed-local")]
fn entries_one_level(dir: &str) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// Resolve which dylib `ort` would load — mirror of
/// `LocalOnnxProvider::resolve_ort_dylib_path` (`src/llm.rs:306-339`).
#[cfg(feature = "embed-local")]
fn resolve_ort_dylib_path() -> std::path::PathBuf {
    match std::env::var("ORT_DYLIB_PATH") {
        Ok(s) if !s.is_empty() => std::path::PathBuf::from(s),
        _ => {
            #[cfg(target_os = "windows")]
            {
                let candidates = [
                    std::path::Path::new(
                        ".venv/Lib/site-packages/onnxruntime/capi/onnxruntime.dll",
                    ),
                    std::path::Path::new(
                        "vantadb-python/.venv/Lib/site-packages/onnxruntime/capi/onnxruntime.dll",
                    ),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                std::path::PathBuf::from("onnxruntime.dll")
            }
            #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
            {
                let candidates = [
                    std::path::Path::new(
                        ".venv/lib/site-packages/onnxruntime/capi/libonnxruntime.so",
                    ),
                    std::path::Path::new(
                        "vantadb-python/.venv/lib/site-packages/onnxruntime/capi/libonnxruntime.so",
                    ),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                std::path::PathBuf::from("libonnxruntime.so")
            }
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            {
                let candidates = [
                    std::path::Path::new(".venv/lib/site-packages/onnxruntime/capi/libonnxruntime.dylib"),
                    std::path::Path::new("vantadb-python/.venv/lib/site-packages/onnxruntime/capi/libonnxruntime.dylib"),
                ];
                for c in candidates {
                    if c.exists() {
                        return c.to_path_buf();
                    }
                }
                std::path::PathBuf::from("libonnxruntime.dylib")
            }
            #[cfg(not(any(
                target_os = "windows",
                target_os = "linux",
                target_os = "android",
                target_os = "freebsd",
                target_os = "macos",
                target_os = "ios"
            )))]
            {
                std::path::PathBuf::from("onnxruntime")
            }
        }
    }
}

/// `Some(error)` when `ort` cannot load a usable runtime from `path`.
///
/// Uses `ort::init_from` (public API): it loads + version-checks the dylib and
/// returns `Err` for `Dlopen` / `MissingApi` / `BadVersion` instead of the
/// panic `ort::api()` would raise (FIND-100).
#[cfg(feature = "embed-local")]
fn ort_load_error_at(path: &std::path::Path) -> Option<String> {
    // FIND-643: on a CPU below the ISA the official dylib needs, `init_from`
    // cannot return an `Err` — the process dies on SIGILL before that. Gate on
    // CPU features first and surface a typed reason through the same
    // "dylib unusable" health path.
    if let Err(missing) = crate::llm::ort_cpu_gate() {
        return Some(format!(
            "CPU does not satisfy the ONNX Runtime ISA requirement (missing `{missing}`); \
             the official binary would terminate the process with SIGILL"
        ));
    }
    ort::init_from(path).err().map(|e| e.to_string())
}

#[cfg(feature = "embed-local")]
fn ort_load_error() -> Option<String> {
    ort_load_error_at(&resolve_ort_dylib_path())
}

#[cfg(all(test, feature = "embed-local"))]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn no_such_dir() -> String {
        std::env::temp_dir()
            .join("vantadb-def08-no-such-model-dir")
            .to_string_lossy()
            .to_string()
    }

    // DEF-08 (b): modelo ausente → aviso presente (flag + consecuencia + remedio).
    #[test]
    fn def08_missing_model_reports_fallback_notice() {
        let health = local_health("local", &no_such_dir(), false, None);
        assert_eq!(health.fallback, Some(true));
        assert_eq!(health.reason.as_deref(), Some("model"));
        assert_eq!(health.model_present, Some(false));
        let notice = health.notice.expect("degraded status must carry a notice");
        assert!(notice.contains("fallback: true"), "notice: {notice}");
        // FIND-484: fail-closed guidance — the engine no longer claims to
        // serve dummy embeddings; the notice must say what actually happens.
        assert!(notice.contains("fails closed"), "notice: {notice}");
        assert!(
            notice.contains("stores nodes without a vector"),
            "notice: {notice}"
        );
        assert!(
            notice.contains("never serves synthetic embeddings"),
            "notice: {notice}"
        );
        assert!(notice.contains("NOT semantic"), "notice: {notice}");
        assert!(
            notice.contains("scripts/setup-embeddings.ps1"),
            "notice: {notice}"
        );
        assert!(
            notice.contains("embeddings/verify.py --check"),
            "notice: {notice}"
        );
    }

    // DEF-08 (a): ORT no usable → reason dylib + aviso (nunca silencio).
    #[test]
    fn def08_unusable_ort_reports_fallback_notice() {
        let health = local_health(
            "local",
            "embeddings/models/multilingual-e5-small/onnx",
            true,
            Some("failed to load `x`: Dlopen".to_string()),
        );
        assert_eq!(health.fallback, Some(true));
        assert_eq!(health.reason.as_deref(), Some("dylib"));
        let notice = health.notice.expect("degraded status must carry a notice");
        assert!(notice.contains("fallback: true"), "notice: {notice}");
        assert!(notice.contains("ONNX Runtime unusable"), "notice: {notice}");
        assert!(
            notice.contains("scripts/setup-embeddings.ps1"),
            "notice: {notice}"
        );
    }

    // Setup sano → sin aviso (no false alarms).
    #[test]
    fn def08_healthy_setup_is_not_degraded() {
        let health = local_health("local", "anywhere", true, None);
        assert_eq!(health.fallback, Some(false));
        assert!(health.reason.is_none());
        assert!(health.notice.is_none());
    }

    // Prove-It (patrón f100): dylib inexistente → Err tipado, sin pánico.
    #[test]
    fn def08_ort_probe_never_panics_and_reports_error() {
        let bad = std::path::PathBuf::from("C:/nonexistent-def08/onnxruntime.dll");
        let probed = std::panic::catch_unwind(|| ort_load_error_at(&bad));
        let err = probed.expect("ort probe must not panic on a bad dylib path");
        assert!(err.is_some(), "missing dylib must report an error");
        // Y el veredicto completo sigue siendo un aviso, nunca un pánico.
        let health = local_health("local", &no_such_dir(), false, err);
        assert_eq!(health.fallback, Some(true));
        assert!(health.notice.is_some());
    }

    // Remoto → no aplicable (no se inventa un veredicto local).
    #[test]
    fn def08_remote_provider_is_not_applicable() {
        let health = not_applicable("ollama", "remote provider");
        assert_eq!(health.fallback, None);
        assert!(health.notice.is_none());
        assert_eq!(health.status.as_deref(), Some("NotApplicable"));
        assert!(health.is_not_applicable());
    }

    #[test]
    fn def08_diagnostic_status_distinguishes_modes() {
        // 1. Ready
        let ready =
            local_health_with_strict("local", "anywhere", ModelFiles::Present, None, None, true);
        assert_eq!(ready.status.as_deref(), Some("Ready"));
        assert!(ready.is_ready());

        // 2. StrictUnavailable (model missing + strict mode active)
        let strict = local_health_with_strict(
            "local",
            &no_such_dir(),
            ModelFiles::Absent,
            None,
            None,
            true,
        );
        assert_eq!(strict.status.as_deref(), Some("StrictUnavailable"));
        assert!(strict.is_strict_unavailable());
        assert!(strict
            .detail
            .as_ref()
            .unwrap()
            .contains("strict mode active"));

        // 3. DegradedDummy (model missing + non-strict dummy allowed)
        let dummy = local_health_with_strict(
            "local",
            &no_such_dir(),
            ModelFiles::Absent,
            None,
            None,
            false,
        );
        assert_eq!(dummy.status.as_deref(), Some("DegradedDummy"));
        assert_eq!(dummy.fallback, Some(true));

        // 4. NotApplicable
        let na = not_applicable("openai", "remote");
        assert_eq!(na.status.as_deref(), Some("NotApplicable"));
        assert!(na.is_not_applicable());
    }

    // ── FIND-179: modelo presente-pero-inutilizable ──────────────────────

    /// Dir con un `model.onnx` que en realidad es una página de error HTML y un
    /// `tokenizer.json` que no es JSON: el resultado típico de una descarga
    /// interrumpida. Existen ambos ficheros, así que la comprobación de mera
    /// presencia decía "Ready".
    fn corrupt_dir(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("vantadb-find179-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create corrupt model dir");
        std::fs::write(
            dir.join("model.onnx"),
            b"<html><body>404 Not Found</body></html>",
        )
        .expect("write bogus onnx");
        std::fs::write(dir.join("tokenizer.json"), b"<html>error</html>")
            .expect("write bogus tokenizer");
        dir.to_string_lossy().to_string()
    }

    // Prove-It (FIND-179): antes del fix `model_files_present` devolvía `true`
    // para este dir, así que el probe reportaba `fallback: false` / `Ready`
    // mientras el provider servía un vector determinista en silencio.
    #[test]
    fn find179_corrupt_model_file_is_reported_not_ready() {
        let dir = corrupt_dir("probe-corrupt");
        let presence = model_presence(&dir);
        assert!(
            matches!(presence, ModelFiles::Unusable(_)),
            "a present-but-broken model must not be classified as usable: {presence:?}"
        );

        let health = local_health_with_strict("local", &dir, presence, None, None, false);
        assert_eq!(health.fallback, Some(true), "must stop claiming health");
        assert_eq!(health.status.as_deref(), Some("ModelUnusable"));
        assert_eq!(health.model_present, Some(true), "the model IS present");
        assert_eq!(health.reason.as_deref(), Some("model"));
        let notice = health.notice.expect("degraded status must carry a notice");
        assert!(
            notice.contains("model files present but not usable"),
            "notice: {notice}"
        );
        assert!(
            notice.contains("NOT semantic"),
            "notice must state the consequence: {notice}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    // La composición que llaman `vanta status`/`vanta server` y el MCP
    // (`health_for`) debe transportar el veredicto del modelo, no sólo el de la
    // función de veredicto aislada.
    #[test]
    #[serial_test::serial]
    fn find179_health_for_wires_presence_and_runtime_facts() {
        let dir = corrupt_dir("probe-wiring");
        let health = health_for("local", &dir, false);
        assert_eq!(health.fallback, Some(true));
        assert_eq!(health.status.as_deref(), Some("ModelUnusable"));
        assert_eq!(health.reason.as_deref(), Some("model"));
        assert_eq!(health.model_present, Some(true));
        assert!(
            health
                .detail
                .as_deref()
                .unwrap_or_default()
                .contains("model files present but not usable"),
            "detail: {:?}",
            health.detail
        );
        assert!(health.notice.is_some(), "degraded must carry a notice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // La otra mitad de la fila: el modelo existe, los ficheros parecen sanos y
    // la inferencia falló en este proceso (el provider lo registra). El probe
    // debe reportarlo en vez de decir `Ready`.
    #[test]
    fn find179_in_process_inference_failure_is_reported() {
        let health = local_health_with_strict(
            "local",
            "embeddings/models/e5",
            ModelFiles::Present,
            None,
            Some("local ONNX inference failed: session run: shape mismatch".to_string()),
            false,
        );
        assert_eq!(health.fallback, Some(true));
        assert_eq!(health.status.as_deref(), Some("ModelUnusable"));
        assert_eq!(health.reason.as_deref(), Some("model"));
        let notice = health.notice.expect("degraded status must carry a notice");
        assert!(notice.contains("inference failed"), "notice: {notice}");
    }

    // Guarda contra el falso positivo: un ONNX de tamaño plausible (aunque el
    // cuerpo no se parsee) NO se declara corrupto — el sniff solo reporta
    // evidencia inequívoca, y el load del provider cubre el resto fallando.
    #[test]
    fn find179_sniff_does_not_flag_plausible_weights() {
        let dir = std::env::temp_dir().join("vantadb-find179-plausible");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        let weights = dir.join("model.onnx");
        // Protobuf plausible: `0x08` (field 1 varint) + relleno de tamaño de modelo.
        let mut body = vec![0x08u8, 0x08];
        body.resize(4096, 0);
        std::fs::write(&weights, &body).expect("write weights");
        assert_eq!(sniff_onnx(&weights), None, "must not guess corruption");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
