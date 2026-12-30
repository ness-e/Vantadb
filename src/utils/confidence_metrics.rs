//! Confidence metrics for multi-agent coordination.
//!
//! Utilities for tracking collision counts and confidence scores per unique origin.
//! Used in multi-agent scenarios to compute friction metrics and detect problematic agents.

// `OriginCollisionTracker` is deprecated (v0.10.0, removal target v0.11.0) but
// its implementation, derives and tests must keep compiling and exercising it
// for one MINOR: without this, every `self.origins` / `self.slashed` access and
// every derive expansion in the file is a deprecation warning, and
// `cargo clippy -- -D warnings` turns those into errors. Module scope, not
// per-method: the derived impls are not writable by hand. Accepted cost —
// another deprecated API used *inside this module* would go unreported; the
// scope expires with the type (v0.11.0).
#![allow(deprecated)]

use std::collections::{HashMap, HashSet};

/// Tracks collision counts and confidence scores per unique origin (`_owner_role`).
///
/// Used in multi-agent coordination to compute logarithmic friction metrics
/// that help identify agents with high conflict rates.
///
/// # Deprecated
///
/// No in-tree consumer: neither the write path nor the read path touches this
/// type, and the three capabilities it used to advertise (per-agent weighting,
/// source-aware retrieval, session tracking) were never implemented. Kept
/// functional for one MINOR because it is part of the public-api golden;
/// removal target v0.11.0 — see `docs/api/DEPRECATIONS.md`. For a one-off
/// metric, use [`compute_confidence_friction`] on a map you own.
///
/// # Example
/// ```no_run
/// # #![allow(deprecated)]
/// use vantadb::utils::confidence_metrics::OriginCollisionTracker;
///
/// let mut tracker = OriginCollisionTracker::new();
/// tracker.record_collision("agent_alpha", 0.95);
/// tracker.record_collision("agent_beta", 0.80);
///
/// let friction = tracker.compute_friction();
/// println!("Total friction: {}", friction);
/// ```
#[deprecated(
    since = "0.10.0",
    note = "no in-tree consumer; use `compute_confidence_friction` instead. Removal target v0.11.0 — see docs/api/DEPRECATIONS.md"
)]
#[derive(Debug, Clone, Default)]
pub struct OriginCollisionTracker {
    /// Map: owner_role → (collision_count, confidence_score_of_origin)
    origins: HashMap<String, (u64, f32)>,
    /// Permanently slashed origins (UT-01: remain banned until explicit rehabilitation).
    slashed: HashSet<String>,
}

impl OriginCollisionTracker {
    /// Create a new collision tracker.
    pub fn new() -> Self {
        Self {
            origins: HashMap::new(),
            slashed: HashSet::new(),
        }
    }

    /// Record a collision event for a specific origin with its confidence score.
    ///
    /// # Arguments
    /// * `owner_role` - The agent/origin that caused the collision
    /// * `challenger_confidence` - The confidence score of the colliding operation
    pub fn record_collision(&mut self, owner_role: &str, challenger_confidence: f32) {
        let is_slashed = self.is_slashed(owner_role);
        let entry = self.origins.entry(owner_role.to_string()).or_insert((
            0,
            if is_slashed {
                0.0
            } else {
                challenger_confidence
            },
        ));
        entry.0 += 1;
        if is_slashed {
            // UT-01: slashed agent stays at 0.0 confidence permanently
            entry.1 = 0.0;
        } else {
            // Exponential moving average for confidence smoothing
            entry.1 = entry.1 * 0.8 + challenger_confidence * 0.2;
        }
    }

    /// Compute the logarithmic friction metric F_ax.
    ///
    /// The friction metric is calculated as:
    /// `Σ (log2(collision_count + 1) * confidence_score)` for all origins
    ///
    /// This metric helps identify problematic origins with high collision rates
    /// in multi-agent coordination scenarios.
    ///
    /// UT-02 / FIND-607 (R-8): the formula lives in
    /// [`compute_confidence_friction`] — this method delegates to it so the
    /// term is defined exactly once.
    pub fn compute_friction(&self) -> f32 {
        compute_confidence_friction(&self.origins)
    }

    /// Get the number of unique origins tracked.
    pub fn unique_origins(&self) -> usize {
        self.origins.len()
    }

    /// Slash (set to zero) the confidence score for a specific origin.
    ///
    /// This is used to "ban" problematic agents by setting their confidence to 0.
    /// Under UT-01, the agent remains banned permanently until `rehabilitate_origin` is called.
    pub fn slash_origin(&mut self, owner_role: &str) {
        self.slashed.insert(owner_role.to_string());
        if let Some(entry) = self.origins.get_mut(owner_role) {
            entry.1 = 0.0;
        } else {
            self.origins.insert(owner_role.to_string(), (0, 0.0));
        }
    }

    /// Check if an origin has been slashed (confidence score <= 0 or in slashed set).
    pub fn is_slashed(&self, owner_role: &str) -> bool {
        self.slashed.contains(owner_role)
            || self
                .origins
                .get(owner_role)
                .is_some_and(|(_, confidence)| *confidence <= 0.0)
    }

    /// Explicitly rehabilitate a slashed origin, restoring tracking with an initial confidence (UT-01).
    pub fn rehabilitate_origin(&mut self, owner_role: &str, initial_confidence: f32) {
        self.slashed.remove(owner_role);
        let conf = initial_confidence.max(0.0);
        if let Some(entry) = self.origins.get_mut(owner_role) {
            entry.1 = conf;
        } else {
            self.origins.insert(owner_role.to_string(), (0, conf));
        }
    }

    /// Reset all tracking data.
    pub fn reset(&mut self) {
        self.origins.clear();
        self.slashed.clear();
    }
}

/// Compute the friction metric from a collision tracker map.
///
/// This is the single source of the logarithmic friction formula
/// (UT-02 / FIND-607, R-8) and the functional alternative to the
/// method-based approach, useful for one-off calculations without
/// maintaining state.
///
/// # Arguments
/// * `origins` - Map of owner_role → (collision_count, confidence_score)
///
/// # Returns
/// The logarithmic friction metric F_ax
pub fn compute_confidence_friction(origins: &HashMap<String, (u64, f32)>) -> f32 {
    origins
        .iter()
        .map(|(_, (count, confidence))| ((*count as f32 + 1.0).log2()) * confidence)
        .sum()
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    /// Top-level `pub` items of this module that **no other file in the tree
    /// mentions**. Kept as data instead of a comment so the gate below fails
    /// when a new one appears: a `pub` item cannot sneak into this module dead
    /// again (FIND-210). Every entry must carry a reason and a removal date.
    const UNREFERENCED_PUB: &[&str] = &[
        // Deprecated in v0.10.0 (2026-12-04), removal target v0.11.0 — the only
        // top-level `pub` item here that nothing outside this file mentions.
        // Registry: docs/api/DEPRECATIONS.md.
        "OriginCollisionTracker",
    ];

    /// Words that introduce a named item. `const` doubles as a modifier
    /// (`pub const fn`), so the name is the identifier after the **last** one on
    /// the line.
    const DECL_KEYWORDS: [&str; 9] = [
        "fn", "struct", "enum", "trait", "type", "mod", "static", "const", "union",
    ];

    /// Names of the top-level `pub` items a source declares. Modifiers are
    /// skipped by construction: `pub async fn`, `pub unsafe fn`,
    /// `pub const fn`, `pub extern "C" fn` and `pub static mut` all yield the
    /// item's name, never the keyword. The name is the first token after the
    /// **first** declaration keyword that is neither a keyword nor `mut`, so a
    /// keyword appearing later in the type (`pub type Cb = fn(u8)`) or in the
    /// generics (`pub struct Buf<const N: usize>`) cannot win. Indented `pub`
    /// (impl methods) and `pub(crate)` do not match `strip_prefix("pub ")` and
    /// are ignored.
    fn declared_pub_items(source: &str) -> Vec<&str> {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        source
            .lines()
            .filter_map(|line| line.strip_prefix("pub "))
            .filter_map(|rest| {
                let tokens: Vec<&str> = rest
                    .split(|c: char| !is_word(c))
                    .filter(|token| !token.is_empty())
                    .collect();
                let decl = tokens.iter().position(|t| DECL_KEYWORDS.contains(t))?;
                tokens[decl + 1..]
                    .iter()
                    .find(|t| !DECL_KEYWORDS.contains(t) && **t != "mut")
                    .copied()
            })
            .collect()
    }

    /// Gate (FIND-210): every top-level `pub` item declared by this file is
    /// either mentioned outside it or listed in [`UNREFERENCED_PUB`], and every
    /// allowlisted name is registered in `docs/api/DEPRECATIONS.md`.
    ///
    /// A "mention" is deliberately loose: a caller, a `pub use` re-export or a
    /// test all count. A re-export is a deliberate surface decision (the golden
    /// records it), and a test is an exercised symbol; what this gate hunts is
    /// the item that is neither — reachable only by the deep path and touched by
    /// nothing, which is what `OriginCollisionTracker` was. The golden
    /// (`tests/api/public-api.txt`) is **excluded on purpose** (only `.rs` files
    /// are scanned): if it counted, every public item would satisfy itself.
    ///
    /// Why a source scan and not a lint: `dead_code` is structurally silent on
    /// `pub` items of a `pub mod`, and `cargo udeps` counts them as used too.
    ///
    /// ponytail: identifier-bounded substring scan, not an AST — a mention in a
    /// comment also satisfies it. Cheaper than `syn`/nightly rustdoc; generalise
    /// via `DEAD-01` only if the class reappears.
    #[test]
    fn every_top_level_pub_item_is_referenced_or_allowlisted() {
        use std::fs;
        use std::path::{Path, PathBuf};

        /// Every crate that can legitimately name an item of this module.
        /// Missing directories are tolerated (`collect_rs` returns early), so
        /// this list can name packaging-time-absent trees.
        const CORPUS_ROOTS: [&str; 11] = [
            "src",
            "tests",
            "benches",
            "examples",
            "vanta-memory/src",
            "vantadb-mcp/src",
            "vantadb/native/src",
            "vantadb-python/src",
            "vantadb-server/src",
            "vantadb/wasm/src",
            "vanta-proxy/src",
        ];

        fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect_rs(&path, out);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    out.push(path);
                }
            }
        }

        /// `needle` bounded by non-identifier characters on both sides, so
        /// `Foo` does not match `FooBar`.
        fn mentions(haystack: &str, needle: &str) -> bool {
            let is_ident = |c: char| c.is_alphanumeric() || c == '_';
            haystack.match_indices(needle).any(|(start, _)| {
                let before = haystack[..start].chars().next_back();
                let after = haystack[start + needle.len()..].chars().next();
                before.is_none_or(|c| !is_ident(c)) && after.is_none_or(|c| !is_ident(c))
            })
        }

        let declared = declared_pub_items(include_str!("confidence_metrics.rs"));
        assert!(
            !declared.is_empty(),
            "no top-level `pub` item parsed from this file — the gate would be vacuous"
        );
        for name in &declared {
            assert!(
                !DECL_KEYWORDS.contains(name),
                "the parser returned the keyword `{name}` instead of an item name — \
                 a modifier slipped through, and the gate would pass vacuously"
            );
        }

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));

        // "Every entry must carry a reason and a removal date" is enforced, not
        // merely asked for: the registry is where the date lives. Tolerated to
        // be absent (packaged/vendored tree) — the allowlist still gates there.
        if let Ok(registry) = fs::read_to_string(root.join("docs/api/DEPRECATIONS.md")) {
            for name in UNREFERENCED_PUB {
                assert!(
                    registry.contains(name),
                    "`{name}` is allowlisted as unreferenced but has no entry in \
                     docs/api/DEPRECATIONS.md — register the reason and the removal \
                     date (FIND-210)"
                );
            }
        }

        let this_file = root.join("src").join("utils").join("confidence_metrics.rs");
        let mut files = Vec::new();
        for dir in CORPUS_ROOTS {
            collect_rs(&root.join(dir), &mut files);
        }
        let mut corpus = String::new();
        for file in &files {
            if *file == this_file {
                continue;
            }
            if let Ok(text) = fs::read_to_string(file) {
                corpus.push_str(&text);
                corpus.push('\n');
            }
        }

        for name in declared {
            assert!(
                mentions(&corpus, name) || UNREFERENCED_PUB.contains(&name),
                "`{name}` is a top-level `pub` item of `utils::confidence_metrics` that \
                 nothing outside this file mentions. Wire it, or add it to \
                 UNREFERENCED_PUB with the reason and the removal date (FIND-210)."
            );
        }
    }

    #[test]
    fn gate_parser_skips_modifiers_and_never_returns_a_keyword() {
        // The shapes a `pub` item can take. Every one must yield the item name,
        // never the keyword — a parser returning `fn` would make the gate pass
        // vacuously, since `fn` appears in every Rust file.
        //
        // Built from an array, not a raw literal: a literal would put these
        // lines at column 0 of *this* file, and the gate above would scan its
        // own fixture.
        let source = [
            "pub async fn dead_async() {}",
            "pub static DEAD_STATIC: u8 = 0;",
            "pub unsafe fn dead_unsafe() {}",
            "pub const fn dead_const_fn() -> u8 { 0 }",
            "pub extern \"C\" fn dead_extern() {}",
            "pub static mut DEAD_MUT: u8 = 0;",
            "pub struct DeadStruct;",
            "pub enum DeadEnum { A }",
            "pub trait DeadTrait {}",
            "pub type DeadAlias = u8;",
            "pub union DeadUnion { a: u8 }",
            "pub mod dead_mod;",
            "pub type Cb = fn(u8);",
            "pub struct Buf<const N: usize>;",
            "pub const CALLBACK: fn(u8) = handler;",
            "pub static HANDLER: fn() = handler;",
            "pub(crate) fn not_public() {}",
            "    pub fn indented_is_not_top_level() {}",
        ]
        .join("\n");
        assert_eq!(
            declared_pub_items(&source),
            [
                "dead_async",
                "DEAD_STATIC",
                "dead_unsafe",
                "dead_const_fn",
                "dead_extern",
                "DEAD_MUT",
                "DeadStruct",
                "DeadEnum",
                "DeadTrait",
                "DeadAlias",
                "DeadUnion",
                "dead_mod",
                "Cb",
                "Buf",
                "CALLBACK",
                "HANDLER",
            ]
        );
    }

    #[test]
    fn test_collision_tracking() {
        let mut tracker = OriginCollisionTracker::new();
        tracker.record_collision("agent_a", 0.9);
        tracker.record_collision("agent_a", 0.85);

        assert_eq!(tracker.unique_origins(), 1);
    }

    #[test]
    fn test_friction_computation() {
        let mut tracker = OriginCollisionTracker::new();
        tracker.record_collision("agent_a", 1.0);
        tracker.record_collision("agent_b", 0.5);

        let friction = tracker.compute_friction();
        assert!(friction > 0.0);
    }

    #[test]
    fn test_slashing() {
        let mut tracker = OriginCollisionTracker::new();
        tracker.record_collision("bad_agent", 0.9);

        assert!(!tracker.is_slashed("bad_agent"));
        tracker.slash_origin("bad_agent");
        assert!(tracker.is_slashed("bad_agent"));

        // UT-01 regression: subsequent collisions must not restore confidence or un-slash
        tracker.record_collision("bad_agent", 0.95);
        assert!(tracker.is_slashed("bad_agent"));
        assert_eq!(tracker.origins.get("bad_agent").unwrap().1, 0.0);

        // Explicit rehabilitation restores the agent
        tracker.rehabilitate_origin("bad_agent", 0.75);
        assert!(!tracker.is_slashed("bad_agent"));
        assert_eq!(tracker.origins.get("bad_agent").unwrap().1, 0.75);
    }

    #[test]
    fn test_functional_friction() {
        let mut origins = HashMap::new();
        origins.insert("agent_a".to_string(), (2, 0.9));
        origins.insert("agent_b".to_string(), (1, 0.5));

        let friction = compute_confidence_friction(&origins);
        assert!(friction > 0.0);
    }

    #[test]
    fn test_reset() {
        let mut tracker = OriginCollisionTracker::new();
        tracker.record_collision("agent_a", 0.9);
        tracker.reset();

        assert_eq!(tracker.unique_origins(), 0);
        assert_eq!(tracker.compute_friction(), 0.0);
    }
}
