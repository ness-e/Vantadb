//! Repo-map document (MGR-22 §3.7 v3): a budgeted projection of the code index.
//!
//! The document answers "what is this repo and where do I look" for an agent
//! that has no context yet: structure (top directories and files by PageRank),
//! stack (detected languages), commands (what `justfile`/`package.json`/
//! `Cargo.toml` declare) and owners (`CODEOWNERS`). It is a PROJECTION of the
//! index (PROJECTMEM pattern), regenerable at will, never a source of truth.
//!
//! Budget: the Aider repo-map class (MGR-22 §3.5), estimated as
//! `ceil(chars / 4)` and sized dynamically by [`budget_for`]: an empty chat
//! (the map is the only context) gets the whole envelope, and every file
//! already in the chat shrinks it, inside declared caps. Sections are filled
//! in signal order (structure, stack, commands, owners, then the unbounded
//! file list) and the cut is DECLARED: a `… truncated` marker in the document
//! plus the `truncated` flag written in the record metadata. Truncation is
//! never silent.
//!
//! The document is stored as a plain memory record (`repo-map:summary` under
//! `{namespace}/repo-map`), not as an L2 scene: the scene layer lives in
//! `vanta-memory` and this crate depends only on `vantadb` by design. Pulling
//! the memory product into a leaf indexer to write one scene would invert the
//! layering; the MCP (which already depends on both) can project the record
//! into a scene without the indexer knowing about scenes.

use std::collections::BTreeMap;
use std::path::Path;

/// Default token budget of the repo-map document (Aider repo-map class) for
/// the static path; [`budget_for`] adjusts it to the chat state.
pub(crate) const REPO_MAP_MAX_TOKENS: usize = 1000;
/// Floor of the dynamic budget: below it the map is not worth injecting, so a
/// chat full of files never starves it.
pub(crate) const REPO_MAP_MIN_TOKENS: usize = 256;
/// Ceiling of the dynamic budget: the Aider-class envelope of the spec
/// (MGR-22 §3.5), used whole when the chat is empty.
pub(crate) const REPO_MAP_MAX_CHAT_TOKENS: usize = 4096;
/// Tokens the map yields per file already present in the chat.
const REPO_MAP_CHAT_FILE_TOKENS: usize = 128;
/// Key of the repo-map record inside its dedicated namespace.
pub(crate) const REPO_MAP_KEY: &str = "repo-map:summary";
/// Config files larger than this are ignored (a repo-map must not read a
/// runaway generated file).
const MAX_CONFIG_BYTES: u64 = 256 * 1024;
/// Chars reserved for the final truncation marker so it always fits.
const TRUNCATION_RESERVE: usize = 24;
/// Cap of directory lines in the structure section.
const MAX_DIRECTORY_LINES: usize = 10;
/// Cap of entries kept from each config file.
const MAX_CONFIG_ENTRIES: usize = 15;

/// Dedicated namespace of the repo-map record of an index namespace.
pub(crate) fn repo_map_namespace(namespace: &str) -> String {
    format!("{namespace}/repo-map")
}

/// One indexed file as the repo-map sees it (rank = PageRank score).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RepoMapFile {
    /// Repo-relative path with `/` separators.
    pub path: String,
    /// PageRank score over the `imports` graph (0 when unranked).
    pub rank: f64,
    /// Detected language id.
    pub language: String,
    /// Number of symbol records of the file.
    pub symbol_count: i64,
}

/// Rendered repo-map document and its declared size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RenderedRepoMap {
    /// The document text (Markdown-ish plain text).
    pub document: String,
    /// Estimated tokens (`ceil(chars / 4)`), never above the budget.
    pub token_estimate: usize,
    /// At least one line or section was cut to fit the budget.
    pub truncated: bool,
}

/// Token budget of the repo-map document for a chat carrying `chat_files` files.
///
/// Approximation of Aider's dynamic map budget (MGR-22 §3.5): an empty chat
/// leaves the map as the only context, so it may use the whole envelope; every
/// file in the chat already contributes context of its own, so the map shrinks
/// linearly from the default budget, never below the floor. Pure on purpose:
/// the caller passes the result to [`render_repo_map`], so a given chat size
/// always renders the same document.
pub(crate) const fn budget_for(chat_files: usize) -> usize {
    if chat_files == 0 {
        return REPO_MAP_MAX_CHAT_TOKENS;
    }
    let shrunk =
        REPO_MAP_MAX_TOKENS.saturating_sub(chat_files.saturating_mul(REPO_MAP_CHAT_FILE_TOKENS));
    if shrunk < REPO_MAP_MIN_TOKENS {
        REPO_MAP_MIN_TOKENS
    } else {
        shrunk
    }
}

// Compile-time invariants of the dynamic budget: an empty chat always gets
// more room than a chat with files, and the floor holds for any chat size.
// The rendered-document side is covered by the runtime tests.
const _: () = assert!(budget_for(0) > budget_for(1));
const _: () = assert!(budget_for(usize::MAX) == REPO_MAP_MIN_TOKENS);

/// Render the repo-map document of `root` from the indexed `files`.
pub(crate) fn render_repo_map(
    root: &Path,
    files: &[RepoMapFile],
    max_tokens: usize,
) -> RenderedRepoMap {
    let mut budget = Budget::new(max_tokens);
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    budget.push(&format!("repo-map: {root_name}"));

    push_section(&mut budget, "structure", &directory_lines(files));
    if let Some(stack) = stack_line(files) {
        budget.push(&stack);
    }
    let commands = commands_section(root);
    if !commands.is_empty() {
        push_section(&mut budget, "commands", &commands);
    }
    let owners = owners_section(root);
    if !owners.is_empty() {
        push_section(&mut budget, "owners", &owners);
    }
    push_section(&mut budget, "files by rank", &file_lines(files));

    if budget.truncated {
        // Guaranteed to fit: the budget reserved this marker's room.
        budget.push_always("… truncated");
    }
    let document = budget.lines.join("\n");
    RenderedRepoMap {
        token_estimate: estimate_tokens(document.chars().count()),
        document,
        truncated: budget.truncated,
    }
}

/// Estimated tokens of `chars` characters: `ceil(chars / 4)` (the
/// documented ≈4 chars/token of the spec budget).
pub(crate) fn estimate_tokens(chars: usize) -> usize {
    chars.div_ceil(4)
}

/// Line accumulator with a hard character budget.
struct Budget {
    max_chars: usize,
    used: usize,
    lines: Vec<String>,
    truncated: bool,
}

impl Budget {
    fn new(max_tokens: usize) -> Self {
        Self {
            max_chars: max_tokens * 4,
            used: 0,
            lines: Vec::new(),
            truncated: false,
        }
    }

    /// Character room available before the truncation reserve.
    fn room(&self) -> usize {
        self.max_chars.saturating_sub(TRUNCATION_RESERVE)
    }

    /// Append `line` if it fits; otherwise declare truncation and drop it.
    fn push(&mut self, line: &str) -> bool {
        let cost = line.chars().count() + 1;
        if self.used + cost > self.room() {
            self.truncated = true;
            return false;
        }
        self.lines.push(line.to_string());
        self.used += cost;
        true
    }

    /// Append `line` unconditionally (only for the reserved final marker).
    fn push_always(&mut self, line: &str) {
        self.lines.push(line.to_string());
        self.used += line.chars().count() + 1;
    }
}

/// Push a titled section, keeping entries until the budget runs out and
/// declaring the cut with a marker when it does.
fn push_section(budget: &mut Budget, title: &str, entries: &[String]) {
    if !budget.push(&format!("{title}:")) {
        return;
    }
    if entries.is_empty() {
        budget.push("  (none)");
        return;
    }
    let mut kept = 0usize;
    for entry in entries {
        if !budget.push(entry) {
            break;
        }
        kept += 1;
    }
    if kept < entries.len() {
        budget.push(&format!("  … truncated ({} more)", entries.len() - kept));
    }
}

/// `dir (count files, rank sum)` per top-level directory, highest rank first.
fn directory_lines(files: &[RepoMapFile]) -> Vec<String> {
    let mut dirs: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    for file in files {
        let dir = if file.path.contains('/') {
            file.path.split('/').next().unwrap_or(".")
        } else {
            "."
        };
        let entry = dirs.entry(dir).or_default();
        entry.0 += 1;
        entry.1 += file.rank;
    }
    let mut entries: Vec<(&str, (usize, f64))> = dirs.into_iter().collect();
    entries.sort_by(|a, b| {
        b.1 .1
            .partial_cmp(&a.1 .1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    entries
        .into_iter()
        .take(MAX_DIRECTORY_LINES)
        .map(|(dir, (count, rank))| format!("  {dir}/ ({count} files, rank {rank:.2})"))
        .collect()
}

/// `stack: rust 12 · python 3` (languages by file count, descending).
fn stack_line(files: &[RepoMapFile]) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for file in files {
        *counts.entry(file.language.as_str()).or_default() += 1;
    }
    let mut entries: Vec<(&str, usize)> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    Some(format!(
        "stack: {}",
        entries
            .iter()
            .map(|(language, count)| format!("{language} {count}"))
            .collect::<Vec<_>>()
            .join(" · ")
    ))
}

/// One line per file, highest rank first (ties by path for determinism).
fn file_lines(files: &[RepoMapFile]) -> Vec<String> {
    let mut sorted: Vec<&RepoMapFile> = files.iter().collect();
    sorted.sort_by(|a, b| {
        b.rank
            .partial_cmp(&a.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });
    sorted
        .into_iter()
        .map(|file| {
            format!(
                "  {} (rank {:.3}, {} sym)",
                file.path, file.rank, file.symbol_count
            )
        })
        .collect()
}

/// Commands declared by the repo's build files, one line per ecosystem.
fn commands_section(root: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(text) =
        read_config(&root.join("justfile")).or_else(|| read_config(&root.join("Justfile")))
    {
        let recipes = just_recipes(&text);
        if !recipes.is_empty() {
            lines.push(format!("  just: {}", recipes.join(", ")));
        }
    }
    if let Some(text) = read_config(&root.join("package.json")) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(scripts) = value.get("scripts").and_then(|scripts| scripts.as_object()) {
                let mut names: Vec<&String> = scripts.keys().collect();
                names.sort();
                if !names.is_empty() {
                    lines.push(format!(
                        "  npm: {}",
                        names
                            .iter()
                            .take(MAX_CONFIG_ENTRIES)
                            .map(|name| name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
        }
    }
    if let Some(text) = read_config(&root.join("Cargo.toml")) {
        let (package, bins) = cargo_targets(&text);
        let mut line = String::from("  cargo:");
        if let Some(package) = package {
            line.push_str(&format!(" package {package}"));
        }
        if !bins.is_empty() {
            line.push_str(&format!(" · bins {}", bins.join(", ")));
        }
        if line != "  cargo:" {
            lines.push(line);
        }
    }
    lines
}

/// Recipe names of a `justfile` (lines whose first `:` starts a recipe, not an
/// assignment `:=` or a setting).
fn just_recipes(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with(char::is_whitespace) || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((head, _)) = line.split_once(':') else {
            continue;
        };
        if line[head.len()..].starts_with(":=") {
            continue;
        }
        let name = head.split_whitespace().next().unwrap_or("");
        let valid = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
        if valid && !names.iter().any(|seen| seen == name) {
            names.push(name.to_string());
        }
        if names.len() >= MAX_CONFIG_ENTRIES {
            break;
        }
    }
    names
}

/// `(package name, [[bin]] names)` of a Cargo manifest (line scan: the crate
/// does not carry a TOML parser and only needs these two fields).
fn cargo_targets(text: &str) -> (Option<String>, Vec<String>) {
    let mut package = None;
    let mut bins = Vec::new();
    let mut section = "";
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
            continue;
        }
        let Some(rest) = line.strip_prefix("name") else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        if value.is_empty() {
            continue;
        }
        if section == "[[bin]]" && !bins.iter().any(|bin| bin == value) {
            bins.push(value.to_string());
        } else if section == "[package]" && package.is_none() {
            package = Some(value.to_string());
        }
    }
    (package, bins)
}

/// Owner rules of the first `CODEOWNERS` found (root, `.github/`, `docs/`).
fn owners_section(root: &Path) -> Vec<String> {
    for candidate in ["CODEOWNERS", ".github/CODEOWNERS", "docs/CODEOWNERS"] {
        let Some(text) = read_config(&root.join(candidate)) else {
            continue;
        };
        let mut lines = Vec::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(pattern) = parts.next() else {
                continue;
            };
            let owners: Vec<&str> = parts.collect();
            if owners.is_empty() {
                continue;
            }
            lines.push(format!("  {pattern} {}", owners.join(" ")));
            if lines.len() >= MAX_CONFIG_ENTRIES {
                break;
            }
        }
        return lines;
    }
    Vec::new()
}

/// Read a config file under the size cap, or `None` when absent/oversized.
fn read_config(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_CONFIG_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, rank: f64, language: &str) -> RepoMapFile {
        RepoMapFile {
            path: path.to_string(),
            rank,
            language: language.to_string(),
            symbol_count: 1,
        }
    }

    #[test]
    fn repo_map_keeps_small_sections_and_declares_structure_truncation() {
        let files: Vec<RepoMapFile> = (0..500)
            .map(|i| {
                file(
                    &format!("src/deeply/nested/module_{i:04}.rs"),
                    i as f64 / 500.0,
                    "rust",
                )
            })
            .collect();
        let root = std::env::temp_dir();
        let rendered = render_repo_map(&root, &files, 1000);

        assert!(rendered.truncated, "500 files cannot fit in 1k tokens");
        assert!(
            rendered.document.contains("… truncated"),
            "the cut must be declared: {}",
            rendered.document
        );
        assert!(
            rendered.document.contains("stack: rust 500"),
            "small sections survive the cut: {}",
            rendered.document
        );
        assert!(
            rendered.token_estimate <= 1000,
            "document must respect the budget: {} tokens",
            rendered.token_estimate
        );
        assert_eq!(
            rendered.token_estimate,
            estimate_tokens(rendered.document.chars().count())
        );
    }

    #[test]
    fn repo_map_reads_commands_and_owners_from_the_repo_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::write(
            root.join("justfile"),
            "test:\n    cargo test\n\nverify: test\n",
        )
        .unwrap();
        std::fs::write(
            root.join("package.json"),
            r#"{"scripts": {"build": "vite build", "dev": "vite"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"demo\"\n\n[[bin]]\nname = \"demo-cli\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".github")).unwrap();
        std::fs::write(
            root.join(".github/CODEOWNERS"),
            "# comment\nsrc/** @core-team\n",
        )
        .unwrap();

        let rendered = render_repo_map(root, &[file("src/lib.rs", 1.0, "rust")], 1000);
        let doc = &rendered.document;
        assert!(doc.contains("just: test, verify"), "{doc}");
        assert!(doc.contains("npm: build, dev"), "{doc}");
        assert!(doc.contains("cargo: package demo · bins demo-cli"), "{doc}");
        assert!(doc.contains("src/** @core-team"), "{doc}");
        assert!(!rendered.truncated, "{doc}");
    }

    #[test]
    fn repo_map_without_config_files_omits_commands_and_owners() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let rendered = render_repo_map(tmp.path(), &[file("a.rs", 0.5, "rust")], 1000);
        assert!(!rendered.document.contains("commands:"));
        assert!(!rendered.document.contains("owners:"));
        assert!(rendered.document.contains("files by rank:"));
    }

    #[test]
    fn budget_for_empty_chat_exceeds_any_chat_with_files() {
        assert_eq!(
            budget_for(0),
            REPO_MAP_MAX_CHAT_TOKENS,
            "an empty chat gets the whole envelope"
        );
        for chat_files in [1usize, 2, 5, 10, 100, 1000] {
            assert!(
                budget_for(0) > budget_for(chat_files),
                "empty chat ({}) must exceed {chat_files} files ({})",
                budget_for(0),
                budget_for(chat_files)
            );
        }
        assert!(
            budget_for(1) >= budget_for(2),
            "the budget never grows with the chat"
        );
        assert_eq!(
            budget_for(1000),
            REPO_MAP_MIN_TOKENS,
            "the floor holds for a huge chat"
        );
    }

    #[test]
    fn repo_map_respects_the_dynamic_budget() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let files: Vec<RepoMapFile> = (0..500)
            .map(|i| {
                file(
                    &format!("src/deeply/nested/module_{i:04}.rs"),
                    i as f64 / 500.0,
                    "rust",
                )
            })
            .collect();

        let empty_chat = render_repo_map(tmp.path(), &files, budget_for(0));
        let busy_chat = render_repo_map(tmp.path(), &files, budget_for(5));

        assert!(
            empty_chat.token_estimate <= budget_for(0),
            "document must respect the empty-chat budget: {} > {}",
            empty_chat.token_estimate,
            budget_for(0)
        );
        assert!(
            busy_chat.token_estimate <= budget_for(5),
            "document must respect the busy-chat budget: {} > {}",
            busy_chat.token_estimate,
            budget_for(5)
        );
        assert!(
            empty_chat.document.chars().count() > busy_chat.document.chars().count(),
            "a larger budget must keep more of the map"
        );
        assert!(
            empty_chat.truncated && busy_chat.truncated,
            "500 files fill either budget"
        );
        assert_eq!(
            empty_chat,
            render_repo_map(tmp.path(), &files, budget_for(0)),
            "the same (root, files, budget) always renders the same document"
        );
    }

    #[test]
    fn repo_map_small_input_fits_the_empty_chat_budget() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let rendered = render_repo_map(
            tmp.path(),
            &[file("src/lib.rs", 1.0, "rust")],
            budget_for(0),
        );
        assert!(!rendered.truncated);
        assert!(rendered.token_estimate <= budget_for(0));
    }

    #[test]
    fn repo_map_record_contract_is_pinned_for_consumers() {
        // Cross-crate contract: `vantadb-mcp/src/scenes.rs` mirrors these two
        // values to project the record into the L2 scene `repo-map`
        // (FIND-1078). Changing either silently orphans that consumer, so the
        // change must be deliberate and the mirror updated.
        assert_eq!(REPO_MAP_KEY, "repo-map:summary");
        assert_eq!(repo_map_namespace("code"), "code/repo-map");
    }
}
