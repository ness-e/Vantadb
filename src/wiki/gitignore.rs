//! Minimal `.gitignore` reader for the wiki walker (`FIND-120` item (a)).
//!
//! Chosen over the `ignore` crate (ripgrep's walker): the walker already exists
//! and is shared with the document ingestors, and this crate is linked into the
//! Python/WASM/MCP surfaces — the matcher is ~150 lines with no new dependency,
//! no feature flag and no build surface to re-validate. What that costs is
//! measured, not assumed:
//!
//! **Supported** — comments and blank lines · `!` negation (last match wins;
//! a deeper `.gitignore` overrides a parent one) · trailing `/` (directories
//! only) · a `/` anywhere (anchors the pattern to its `.gitignore` directory,
//! otherwise it matches the basename at any depth) · `**` as a whole segment
//! (zero or more path segments) · `*` and `?` inside a segment.
//!
//! **Not supported** (see `docs/dev/tasks/FIND-120.md`) — character classes
//! `[abc]`/`[!abc]` (matched literally, so a class pattern matches nothing) ·
//! `\` escapes · `**` embedded inside a segment (`a**b`) · `.git/info/exclude`
//! and the global `core.excludesFile` · `.gitignore` files **above** the scan
//! root (scanning `repo/sub` does not see `repo/.gitignore`).
//!
//! Parity that looks like a bug and is not: an ignored directory is pruned, so
//! a negation *inside* it never resurrects a file — git's rule is "it is not
//! possible to re-include a file if a parent directory of that file is
//! excluded". Pinned by `negation_inside_an_ignored_directory_does_not_resurrect`.

use std::path::{Path, PathBuf};

/// One parsed `.gitignore` line.
#[derive(Debug, Clone)]
pub(crate) struct Rule {
    /// Directory the `.gitignore` lives in (canonical, absolute).
    base: PathBuf,
    /// Pattern split on `/`; `**` stays as its own segment.
    segments: Vec<String>,
    /// `!pattern` — undoes an earlier match.
    negated: bool,
    /// `pattern/` — matches directories only.
    dir_only: bool,
    /// Pattern contains `/` (after stripping a leading one): match the whole
    /// relative path instead of the basename at any depth.
    anchored: bool,
}

/// Parse `<dir>/.gitignore`. A missing or unreadable file yields no rules — the
/// walker keeps its hardcoded denylist either way, so nothing is left unguarded.
pub(crate) fn read_rules(dir: &Path) -> Vec<Rule> {
    let Ok(text) = std::fs::read_to_string(dir.join(".gitignore")) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| parse_line(dir, line))
        .collect()
}

/// `None` for comments, blanks and lines that reduce to nothing.
///
/// `ponytail:` `trim()` on both ends — git only trims trailing spaces and gives
/// leading ones meaning through `\` escapes, which are not supported anyway.
fn parse_line(base: &Path, raw: &str) -> Option<Rule> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (negated, pattern) = match line.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let (dir_only, pattern) = match pattern.strip_suffix('/') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let anchored = pattern.contains('/');
    let pattern = pattern.strip_prefix('/').unwrap_or(pattern);
    let segments: Vec<String> = pattern
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if segments.is_empty() {
        return None;
    }
    Some(Rule {
        base: base.to_path_buf(),
        segments,
        negated,
        dir_only,
        anchored,
    })
}

/// True when the last matching rule ignores `path`. Rules arrive parents-first,
/// so scanning backwards implements "last match wins" across the file stack.
pub(crate) fn is_ignored(rules: &[Rule], path: &Path, is_dir: bool) -> bool {
    for rule in rules.iter().rev() {
        if rule.matches(path, is_dir) {
            return !rule.negated;
        }
    }
    false
}

impl Rule {
    fn matches(&self, path: &Path, is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        let Ok(rel) = path.strip_prefix(&self.base) else {
            return false;
        };
        let segments: Vec<&str> = rel.iter().filter_map(|s| s.to_str()).collect();
        match segments.last() {
            None => false, // the base directory itself
            Some(name) if !self.anchored => segment_match(&self.segments[0], name),
            Some(_) => segments_match(&self.segments, &segments),
        }
    }
}

/// Whole-path match: `**` spans zero or more segments, everything else matches
/// path segment against pattern segment (so `*` never crosses a `/`).
fn segments_match(pattern: &[String], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skip| segments_match(rest, &path[skip..]))
        }
        Some((first, rest)) => match path.split_first() {
            Some((name, tail)) => segment_match(first, name) && segments_match(rest, tail),
            None => false,
        },
    }
}

/// Two-pointer `*`/`?` match within one segment. `*` matches a leading `.`
/// (gitignore is not shell globbing); `[` is literal (documented gap).
fn segment_match(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut resume = 0usize;
    while ni < name.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == name[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            resume = ni;
            pi += 1;
        } else if let Some(star_pi) = star {
            pi = star_pi + 1;
            resume += 1;
            ni = resume;
        } else {
            return false;
        }
    }
    pattern[pi..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(pattern: &str) -> Rule {
        parse_line(Path::new("."), pattern).expect("rule parses")
    }

    #[test]
    fn comments_blanks_and_empty_patterns_are_dropped() {
        for raw in ["", "   ", "# a comment", "/", "!", "!  "] {
            assert!(parse_line(Path::new("."), raw).is_none(), "line {raw:?}");
        }
    }

    #[test]
    fn segment_globs_stop_at_separators() {
        assert!(segment_match("*.md", "notes.md"));
        assert!(
            segment_match("*.md", ".hidden.md"),
            "gitignore is not shell globbing"
        );
        assert!(segment_match("a?c", "abc"));
        assert!(!segment_match("a?c", "abbc"));
        assert!(segment_match("*", "anything"));
        assert!(!segment_match("*.md", "notes.txt"));
        assert!(segment_match("a*b*c", "axxbyyc"));
    }

    #[test]
    fn globstar_spans_zero_or_more_segments() {
        let pat = rule("**/logs/**");
        assert!(pat.matches(Path::new("./logs/today.md"), false));
        assert!(pat.matches(Path::new("./sub/logs/today.md"), false));
        assert!(pat.matches(Path::new("./a/b/logs/c/d.md"), false));
        assert!(!pat.matches(Path::new("./logs.md"), false));
    }

    #[test]
    fn anchored_patterns_do_not_match_deeper_basenames() {
        let anchored = rule("/top.md");
        assert!(anchored.matches(Path::new("./top.md"), false));
        assert!(!anchored.matches(Path::new("./sub/top.md"), false));

        let bare = rule("top.md");
        assert!(bare.matches(Path::new("./sub/top.md"), false));
    }

    #[test]
    fn directory_only_rules_skip_files() {
        let dir = rule("generated/");
        assert!(dir.matches(Path::new("./generated"), true));
        assert!(!dir.matches(Path::new("./generated"), false));
    }

    #[test]
    fn rules_are_scoped_to_their_own_directory() {
        let nested = parse_line(Path::new("./sub"), "secret.md").expect("rule");
        assert!(nested.matches(Path::new("./sub/secret.md"), false));
        assert!(!nested.matches(Path::new("./other/secret.md"), false));
    }

    #[test]
    fn last_matching_rule_wins() {
        let rules = vec![rule("*.md"), rule("!keep.md")];
        assert!(is_ignored(&rules, Path::new("./drop.md"), false));
        assert!(!is_ignored(&rules, Path::new("./keep.md"), false));
        let reversed = vec![rule("!keep.md"), rule("*.md")];
        assert!(is_ignored(&reversed, Path::new("./keep.md"), false));
    }
}
