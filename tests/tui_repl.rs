#![cfg(feature = "tui")]
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! External tests for the TUI REPL (FIND-403).
//!
//! `ReplState` and `handle_repl_key` are `#[doc(hidden)]` re-exports of the
//! private `repl` module, available only under the **non-default** `tui`
//! feature (`Cargo.toml:202`), so this file only exists with
//! `--features tui`. No terminal is ever initialised: both are driven
//! headless, and no test enters raw mode.

use std::sync::Arc;

use crossterm::event::KeyCode;
use vantadb::config::Config;
use vantadb::executor::Executor;
use vantadb::storage::{BackendKind, StorageEngine};
use vantadb::tui::{handle_repl_key, ReplState};

fn inmemory_engine(read_only: bool) -> Arc<StorageEngine> {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        read_only,
        ..Config::default()
    };
    Arc::new(
        StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory engine"),
    )
}

fn new_state(read_only: bool) -> ReplState {
    ReplState::new(inmemory_engine(read_only))
}

fn type_str(state: &mut ReplState, text: &str) {
    for c in text.chars() {
        assert!(handle_repl_key(state, KeyCode::Char(c)));
    }
}

fn submit(state: &mut ReplState) {
    assert!(handle_repl_key(state, KeyCode::Enter));
}

// ── Cursor arithmetic: character index, not byte offset (FIND-601) ──────────

#[test]
fn editing_multibyte_input_moves_by_character_and_never_panics() {
    let mut state = new_state(false);

    type_str(&mut state, "ña");
    assert_eq!(state.input_line, "ña");
    assert_eq!(state.cursor_pos, 2, "the cursor counts characters");

    assert!(handle_repl_key(&mut state, KeyCode::Left));
    assert_eq!(state.cursor_pos, 1);
    assert!(handle_repl_key(&mut state, KeyCode::Right));
    assert_eq!(state.cursor_pos, 2);

    // Backspace removes the whole 2-byte character, not one byte.
    assert!(handle_repl_key(&mut state, KeyCode::Backspace));
    assert_eq!(state.input_line, "ñ");
    assert_eq!(state.cursor_pos, 1);

    // Insert in the middle: the byte index is recomputed from the char index.
    assert!(handle_repl_key(&mut state, KeyCode::Home));
    type_str(&mut state, "x");
    assert_eq!(state.input_line, "xñ");
    assert_eq!(state.cursor_pos, 1);

    assert!(handle_repl_key(&mut state, KeyCode::End));
    assert_eq!(state.cursor_pos, 2);
    // Delete at the end is a no-op, not a panic.
    assert!(handle_repl_key(&mut state, KeyCode::Delete));
    assert_eq!(state.input_line, "xñ");

    assert!(handle_repl_key(&mut state, KeyCode::Home));
    assert!(handle_repl_key(&mut state, KeyCode::Delete));
    assert_eq!(state.input_line, "ñ");
    assert_eq!(state.cursor_pos, 0);

    // Backspace at 0 is a no-op.
    assert!(handle_repl_key(&mut state, KeyCode::Backspace));
    assert_eq!(state.input_line, "ñ");
}

#[test]
fn unhandled_keys_report_false_and_handled_keys_report_true() {
    let mut state = new_state(false);
    assert!(
        !handle_repl_key(&mut state, KeyCode::Esc),
        "Esc is handled by the event loop, not the REPL"
    );
    assert!(!handle_repl_key(&mut state, KeyCode::F(1)));
    assert!(handle_repl_key(&mut state, KeyCode::Char('a')));
}

// ── Enter / execute ────────────────────────────────────────────────────────

#[test]
fn enter_executes_then_clears_the_input_and_resets_scroll() {
    let mut state = new_state(false);
    state.scroll_offset = 10;
    type_str(&mut state, "FROM Nada");

    submit(&mut state);

    assert_eq!(state.input_line, "");
    assert_eq!(state.cursor_pos, 0);
    assert_eq!(state.scroll_offset, 0);
    assert_eq!(state.history, vec!["FROM Nada".to_string()]);
    assert!(state.output_lines.iter().any(|l| l == ">>> FROM Nada"));
    assert!(
        state
            .output_lines
            .iter()
            .any(|l| l.starts_with("→ 0 result(s)")),
        "the query must run: {:?}",
        state.output_lines
    );
}

#[test]
fn enter_on_empty_input_is_a_noop_for_history_and_output() {
    let mut state = new_state(false);
    let before = state.output_lines.clone();

    submit(&mut state);

    assert!(state.history.is_empty());
    assert_eq!(state.output_lines, before);
}

// ── History navigation ─────────────────────────────────────────────────────

#[test]
fn history_up_down_roundtrips_and_down_past_the_end_clears() {
    let mut state = new_state(false);
    for q in ["FROM Uno", "FROM Dos"] {
        type_str(&mut state, q);
        submit(&mut state);
    }

    assert!(handle_repl_key(&mut state, KeyCode::Up));
    assert_eq!(state.input_line, "FROM Dos");
    assert_eq!(state.cursor_pos, state.input_line.chars().count());

    assert!(handle_repl_key(&mut state, KeyCode::Up));
    assert_eq!(state.input_line, "FROM Uno");
    // Already at the oldest entry: stays there.
    assert!(handle_repl_key(&mut state, KeyCode::Up));
    assert_eq!(state.input_line, "FROM Uno");

    assert!(handle_repl_key(&mut state, KeyCode::Down));
    assert_eq!(state.input_line, "FROM Dos");
    assert!(handle_repl_key(&mut state, KeyCode::Down));
    assert_eq!(state.input_line, "");
    assert_eq!(state.history_pos, None);
}

#[test]
fn history_is_capped_at_two_hundred_entries() {
    let mut state = new_state(false);
    for i in 0..201 {
        type_str(&mut state, &format!("FROM T{i}"));
        submit(&mut state);
    }
    assert_eq!(state.history.len(), 200, "MAX_HISTORY is a hard cap");
    assert_eq!(
        state.history.first().unwrap(),
        "FROM T1",
        "oldest is dropped"
    );
    assert_eq!(state.history.last().unwrap(), "FROM T200");
}

// ── Scrolling ──────────────────────────────────────────────────────────────

#[test]
fn page_keys_saturate_the_scroll_offset() {
    let mut state = new_state(false);
    assert!(handle_repl_key(&mut state, KeyCode::PageUp));
    assert!(handle_repl_key(&mut state, KeyCode::PageUp));
    assert_eq!(state.scroll_offset, 20);
    for _ in 0..3 {
        assert!(handle_repl_key(&mut state, KeyCode::PageDown));
    }
    assert_eq!(state.scroll_offset, 0, "saturating, never negative");
}

// ── Special commands ───────────────────────────────────────────────────────

#[test]
fn dot_commands_clear_help_exit_and_stats() {
    let mut state = new_state(false);

    type_str(&mut state, ".help");
    submit(&mut state);
    assert!(state.output_lines.iter().any(|l| l.contains(".stats")));

    type_str(&mut state, ".stats");
    submit(&mut state);
    let stats = state
        .output_lines
        .iter()
        .find(|l| l.contains("Memory:"))
        .expect("stats line");
    assert!(stats.contains("Nodes: 0"), "{stats}");
    let mem = stats.split("Memory: ").nth(1).expect("memory suffix");
    let unit = mem.split_whitespace().nth(1).expect("unit token");
    assert!(
        ["B", "KB", "MB", "GB"].contains(&unit),
        "fmt_bytes must pick a known unit, got: {mem}"
    );

    type_str(&mut state, ".exit");
    submit(&mut state);
    assert!(state
        .output_lines
        .iter()
        .any(|l| l.contains("Press Esc to return")));

    type_str(&mut state, ".clear");
    submit(&mut state);
    assert!(state.output_lines.is_empty(), ".clear empties the output");
}

// ── Result display cap ─────────────────────────────────────────────────────

#[test]
fn result_display_is_capped_and_reports_the_remainder() {
    let engine = inmemory_engine(false);
    let executor = Executor::new(&engine);
    for i in 0..51 {
        executor
            .execute_hybrid(&format!("INSERT NODE#{} TYPE Usuario {{ n: {i} }}", i + 1))
            .expect("seed insert");
    }

    let mut state = ReplState::new(engine);
    type_str(&mut state, "FROM Usuario");
    submit(&mut state);

    assert!(
        state
            .output_lines
            .iter()
            .any(|l| l.starts_with("→ 51 result(s)")),
        "all 51 are counted: {:?}",
        state.output_lines
    );
    let shown = state
        .output_lines
        .iter()
        .filter(|l| l.starts_with("  id="))
        .count();
    assert_eq!(shown, 50, "MAX_RESULTS_DISPLAY caps the rendered rows");
    assert!(state.output_lines.iter().any(|l| l == "  ... and 1 more"));
}

// ── Engine interaction: read-only limit vs writable path (FIND-117) ────────

#[test]
fn mutating_query_on_readonly_reports_the_documented_limit() {
    let mut state = new_state(true);
    type_str(
        &mut state,
        r#"INSERT NODE#117 TYPE Usuario { nombre: "Eros" }"#,
    );
    submit(&mut state);
    let last = state.output_lines.last().unwrap();
    assert!(last.to_lowercase().contains("read-only"), "{last}");
    assert!(last.contains("vanta-cli query"), "{last}");
}

#[test]
fn insert_then_select_is_visible_on_a_writable_engine() {
    let mut state = new_state(false);
    type_str(
        &mut state,
        r#"INSERT NODE#117 TYPE Usuario { nombre: "Eros" }"#,
    );
    submit(&mut state);
    assert!(
        state.output_lines.iter().any(|l| l.starts_with("✓")),
        "{:?}",
        state.output_lines
    );

    type_str(&mut state, "FROM Usuario");
    submit(&mut state);
    assert!(
        state.output_lines.iter().any(|l| l.contains("1 result")),
        "{:?}",
        state.output_lines
    );
}

// ── Debug impl: a summary, not the whole buffer ────────────────────────────

#[test]
fn debug_impl_reports_counts_instead_of_the_full_output() {
    let mut state = new_state(false);
    type_str(&mut state, ".help");
    submit(&mut state);
    let debug = format!("{state:?}");
    assert!(debug.contains("ReplState"), "{debug}");
    assert!(debug.contains("history_len: 1"), "{debug}");
    assert!(
        !debug.contains("Commands:"),
        "the Debug impl must not dump the output buffer: {debug}"
    );
}
