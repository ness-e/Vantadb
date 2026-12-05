//! Monitor mode — live operational counters (text index, hybrid, postings cache).
//!
//! FIND-806: this panel used to render a "Recent Queries" list that nothing
//! ever filled. The engine has no query-tracing hook, and neither the REPL nor
//! the API pushed into that vector — so the panel promised visibility it did
//! not have, which is worse than not having the panel: the operator believes
//! they are watching something.
//!
//! It now renders the counters the engine *does* publish
//! ([`OperationalMetricsSnapshot`]) under their exact field names, so every
//! number on screen has a reader behind it and nothing is derived or guessed.
//!
//! A field whose `0` is a sentinel rather than a reading (`FIND-209`) — the two
//! `*_ms` high-water marks, and the cache hit rate before any probe — says
//! [`NO_DATA`] instead of a number. A counter's `0` **is** a reading (nothing
//! happened yet) and stays a number.

use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::metrics::{operational_metrics_snapshot, OperationalMetricsSnapshot};

/// What a row shows when the engine has no reading to show — including the `0`
/// a field holds before anything writes it, which this snapshot cannot tell
/// apart from a real zero (`FIND-209`).
const NO_DATA: &str = "no data";

/// Monitor state: the last operational-metrics snapshot.
#[derive(Debug, Clone, Default)]
pub struct MonitorData {
    /// Counters the panel renders. Written only by [`Self::refresh`].
    pub metrics: OperationalMetricsSnapshot,
}

impl MonitorData {
    /// Seed from the live counters so the first frame is not a screen of zeros.
    pub fn new() -> Self {
        Self {
            metrics: operational_metrics_snapshot(),
        }
    }

    /// Poll the process counters. Called once per TUI tick.
    pub fn refresh(&mut self) {
        self.apply_snapshot(&operational_metrics_snapshot());
    }

    /// Core of [`Self::refresh`], injectable so the panel can be asserted
    /// against a snapshot the test built, not the process-global counters.
    fn apply_snapshot(&mut self, snapshot: &OperationalMetricsSnapshot) {
        self.metrics = *snapshot;
    }

    /// Scored-postings cache hit rate (`FIND-121`), `None` until it is probed.
    pub fn postings_cache_hit_rate(&self) -> Option<f64> {
        let m = &self.metrics;
        let probes = m.text_postings_cache_hits + m.text_postings_cache_misses;
        (probes > 0).then(|| m.text_postings_cache_hits as f64 / probes as f64)
    }

    /// Render the monitor into the given frame.
    pub fn render(&self, frame: &mut Frame) {
        let area = frame.area();

        let chunks = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .constraints([
                ratatui::layout::Constraint::Length(3),
                ratatui::layout::Constraint::Min(5),
                ratatui::layout::Constraint::Length(3),
            ])
            .split(area);

        // ── Title ──
        let title = Paragraph::new(
            " VantaDB TUI — Monitor [1] Dashboard  [2] Monitor  [3] REPL  |  q: quit ",
        )
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(Alignment::Center);
        frame.render_widget(title, chunks[0]);

        // ── Counters ──
        let m = &self.metrics;
        let hit_rate = match self.postings_cache_hit_rate() {
            Some(rate) => format!("{:.1}%", rate * 100.0),
            None => format!("{NO_DATA} (not probed)"),
        };
        // Both duration fields are written with `fetch_max` (see
        // `record_text_lexical_query` / `record_hybrid_query`), so `0` is the
        // value they hold until a query is timed — and it is also what a real
        // sub-millisecond query leaves behind. The two are indistinguishable
        // from this snapshot, so only a positive value is a reading; printing
        // "0 ms" would invent one (FIND-209).
        let measured = |ms: u64| {
            if ms > 0 {
                ms.to_string()
            } else {
                NO_DATA.to_string()
            }
        };
        let line = |label: &'static str, value: String| {
            Line::from(vec![
                Span::raw(format!("  {label:<26}")),
                Span::styled(value, Style::default().fg(Color::Yellow)),
            ])
        };
        let counters = Text::from(vec![
            Line::from(Span::styled(
                " Text index (BM25)",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line("text_lexical_queries", m.text_lexical_queries.to_string()),
            line(
                "text_candidates_scored",
                m.text_candidates_scored.to_string(),
            ),
            line("text_lexical_query_ms", measured(m.text_lexical_query_ms)),
            line("text_postings_written", m.text_postings_written.to_string()),
            Line::from(Span::styled(
                " Hybrid",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line("hybrid_query_ms", measured(m.hybrid_query_ms)),
            line(
                "hybrid_candidates_fused",
                m.hybrid_candidates_fused.to_string(),
            ),
            Line::from(Span::styled(
                " Postings cache (FIND-121)",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line(
                "text_postings_cache_hits",
                m.text_postings_cache_hits.to_string(),
            ),
            line(
                "text_postings_cache_misses",
                m.text_postings_cache_misses.to_string(),
            ),
            line(
                "text_postings_cache_invalidations",
                m.text_postings_cache_invalidations.to_string(),
            ),
            line("hit rate (hits/probes)", hit_rate.clone()),
            Line::from(Span::styled(
                " Planner",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line(
                "planner_hybrid_queries",
                m.planner_hybrid_queries.to_string(),
            ),
            line(
                "planner_text_only_queries",
                m.planner_text_only_queries.to_string(),
            ),
            line(
                "planner_vector_only_queries",
                m.planner_vector_only_queries.to_string(),
            ),
            Line::from(Span::styled(
                " Index routing (OLD-21)",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line("index_routing_flat", m.index_routing_flat.to_string()),
            line("index_routing_ivf", m.index_routing_ivf.to_string()),
            line("index_routing_hnsw", m.index_routing_hnsw.to_string()),
        ]);

        let counters_block = Block::default()
            .title(" Operational counters (process lifetime) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Blue));
        frame.render_widget(Paragraph::new(counters).block(counters_block), chunks[1]);

        // ── Status bar ──
        let status = Paragraph::new(format!(
            " lexical {} | hybrid {} | postings hit rate {} | 1/2/3 switch mode",
            m.text_lexical_queries, m.planner_hybrid_queries, hit_rate,
        ))
        .style(Style::default().fg(Color::Black).bg(Color::Gray));
        frame.render_widget(status, chunks[2]);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    /// FIND-806: the panel must render the snapshot it was given — every field
    /// it claims to show, plus the derived hit rate. Emptied `apply_snapshot`
    /// (the "placeholder for now" state) leaves this buffer blank.
    #[test]
    fn panel_renders_the_counters_it_was_given() {
        let mut data = MonitorData::new();
        data.apply_snapshot(&OperationalMetricsSnapshot {
            text_lexical_queries: 7,
            text_candidates_scored: 91,
            text_postings_cache_hits: 3,
            text_postings_cache_misses: 1,
            planner_hybrid_queries: 5,
            ..Default::default()
        });

        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("test terminal");
        terminal
            .draw(|frame| data.render(frame))
            .expect("draw monitor");
        let screen: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();

        assert!(
            screen.contains("text_lexical_queries"),
            "the panel must label the counters it shows: {screen}"
        );
        assert!(
            screen.contains('7'),
            "the lexical query count must be on screen: {screen}"
        );
        assert!(
            screen.contains("91"),
            "the candidates-scored count must be on screen: {screen}"
        );
        assert!(
            screen.contains("75.0%"),
            "3 hits / 4 probes must read as 75.0%: {screen}"
        );
    }

    /// Render the panel and return the screen, one `String` per row.
    fn rendered_lines(data: &MonitorData) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("test terminal");
        terminal
            .draw(|frame| data.render(frame))
            .expect("draw monitor");
        let buffer = terminal.backend().buffer();
        let width = buffer.area.width as usize;
        buffer
            .content
            .chunks(width)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect()
    }

    /// The rendered row that carries `label`.
    fn line_with<'a>(lines: &'a [String], label: &str) -> &'a str {
        lines
            .iter()
            .find(|line| line.contains(label))
            .unwrap_or_else(|| panic!("{label} must be rendered: {lines:?}"))
    }

    /// FIND-209: a duration the engine never measured must not read as `0`.
    ///
    /// `text_lexical_query_ms` / `hybrid_query_ms` are high-water marks — both
    /// `record_*` functions store with `fetch_max` — so `0` means "no query was
    /// ever timed", not "a query took 0 ms". The panel's promise (FIND-806) is
    /// that no number on screen is guessed; a bare zero here reads as a reading.
    /// A *count* of zero is a real reading and must stay a number.
    #[test]
    fn unmeasured_durations_render_as_no_data() {
        let mut data = MonitorData::new();
        data.apply_snapshot(&OperationalMetricsSnapshot::default());

        let lines = rendered_lines(&data);

        for label in ["text_lexical_query_ms", "hybrid_query_ms"] {
            assert!(
                line_with(&lines, label).contains("no data"),
                "{label} was never measured and must say so instead of printing 0: {:?}",
                line_with(&lines, label)
            );
        }
        assert!(
            line_with(&lines, "text_lexical_queries").contains('0'),
            "a counter nobody probed is still a real count of zero: {:?}",
            line_with(&lines, "text_lexical_queries")
        );
    }

    /// FIND-209, other half: once a duration *was* measured, its number is shown.
    #[test]
    fn measured_durations_render_their_value() {
        let mut data = MonitorData::new();
        data.apply_snapshot(&OperationalMetricsSnapshot {
            text_lexical_queries: 3,
            text_lexical_query_ms: 12,
            hybrid_query_ms: 40,
            hybrid_candidates_fused: 2,
            ..Default::default()
        });

        let lines = rendered_lines(&data);

        assert!(
            !line_with(&lines, "text_lexical_query_ms").contains("no data"),
            "a timed lexical query has a duration to show: {:?}",
            line_with(&lines, "text_lexical_query_ms")
        );
        assert!(
            line_with(&lines, "text_lexical_query_ms").contains("12"),
            "the measured lexical duration must be on screen: {:?}",
            line_with(&lines, "text_lexical_query_ms")
        );
        assert!(
            line_with(&lines, "hybrid_query_ms").contains("40"),
            "the measured hybrid duration must be on screen: {:?}",
            line_with(&lines, "hybrid_query_ms")
        );
    }

    /// FIND-209, the state the "was a query timed" predicate missed: the
    /// recorder *was* called, with `duration_ms = 0` and no timing
    /// (`src/sdk/search/lexical.rs:133`, `:139` come in on an empty/`top_k == 0`
    /// query). A counted-but-untimed query still has no duration to show, and a
    /// sub-millisecond hybrid query is indistinguishable from the sentinel.
    #[test]
    fn counted_but_untimed_queries_stay_no_data() {
        let mut data = MonitorData::new();
        data.apply_snapshot(&OperationalMetricsSnapshot {
            text_lexical_queries: 1,
            text_lexical_query_ms: 0,
            hybrid_candidates_fused: 5,
            hybrid_query_ms: 0,
            ..Default::default()
        });

        let lines = rendered_lines(&data);

        for label in ["text_lexical_query_ms", "hybrid_query_ms"] {
            assert!(
                line_with(&lines, label).contains("no data"),
                "{label} has no measured duration and must say so: {:?}",
                line_with(&lines, label)
            );
        }
        assert!(
            line_with(&lines, "text_lexical_queries").contains('1'),
            "the counter is still a real reading: {:?}",
            line_with(&lines, "text_lexical_queries")
        );
    }

    /// FIND-806: `refresh` must read the live process counters — the defect was
    /// a `refresh` that read nothing, so any reader of it stayed at zero.
    ///
    /// `serial(metrics)`: `record_text_lexical_query(1, 1)` observes a synthetic
    /// 1 ms sample in the global `vanta_text_lexical_query_latency_ms`
    /// histogram. Serialized against the other tests that assert on histogram
    /// deltas so this fixture cannot land inside their window.
    #[test]
    #[serial_test::serial(metrics)]
    fn refresh_reads_the_live_process_counters() {
        let before = operational_metrics_snapshot().text_lexical_queries;
        crate::metrics::record_text_lexical_query(1, 1);

        let mut data = MonitorData::new();
        data.refresh();

        assert!(
            data.metrics.text_lexical_queries > before,
            "refresh must pick up the counter the engine just bumped \
             (before={before}, panel={})",
            data.metrics.text_lexical_queries
        );
    }
}
