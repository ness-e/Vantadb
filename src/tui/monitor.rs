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

use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::metrics::{operational_metrics_snapshot, OperationalMetricsSnapshot};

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
            None => "n/a (not probed)".to_string(),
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
            line("text_lexical_query_ms", m.text_lexical_query_ms.to_string()),
            line("text_postings_written", m.text_postings_written.to_string()),
            Line::from(Span::styled(
                " Hybrid",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            line("hybrid_query_ms", m.hybrid_query_ms.to_string()),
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

    /// FIND-806: `refresh` must read the live process counters — the defect was
    /// a `refresh` that read nothing, so any reader of it stayed at zero.
    #[test]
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
