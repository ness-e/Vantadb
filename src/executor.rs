//! Query execution engine that translates logical plans into results.
//!
//! Evaluates [`LogicalOperator`] trees against the [`StorageEngine`],
//! returning materialized [`ExecutionResult`] variants.

use crate::error::{ChainedError, Error, Result};
use crate::node::{UnifiedNode, VectorRepresentations};
use crate::parser::parse_statement;
use crate::query::{
    DeleteStatement, InsertMessageStatement, InsertStatement, LogicalOperator, LogicalPlan,
    MemoryFilters, Query, RelateStatement, SelectStatement, Statement, UpdateStatement,
};
use crate::storage::StorageEngine;
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(feature = "remote-inference")]
use crate::node::memory_schema::{EMBED_STATUS_FAILED, EMBED_STATUS_SYNTHETIC, FIELD_EMBED_STATUS};
#[cfg(not(feature = "remote-inference"))]
use crate::node::memory_schema::{EMBED_STATUS_UNAVAILABLE, FIELD_EMBED_STATUS};

const GIB: usize = 1024 * 1024 * 1024;

/// Running byte budget for the result rows of one query (FIND-561).
///
/// The ceiling is [`crate::physical_plan::MATERIALIZATION_CAP_BYTES`] — the
/// same declared number Sort/Join/RRF use (single authority). `memory-budget.md`
/// R-3/R-4: the result `Vec` is the structure that holds user data, so it must
/// fail with `ResourceLimit` before the governor (or the OS) has to intervene.
pub(crate) struct ResultBudget {
    limit: usize,
    used: usize,
}

impl ResultBudget {
    /// Budget with an explicit ceiling (tests use small values).
    pub(crate) fn new(limit: usize) -> Self {
        Self { limit, used: 0 }
    }

    /// Charge one materialized row; fails when the ceiling is crossed.
    pub(crate) fn add(&mut self, node_bytes: usize) -> Result<()> {
        self.used = self.used.saturating_add(node_bytes);
        if self.used > self.limit {
            // Format MiB only when the cap is >= 1 MiB: a test cap of 1 byte
            // used to print "0 MiB" (P2-01 R2).
            let cap = if self.limit >= 1024 * 1024 {
                format!("{} MiB", self.limit / (1024 * 1024))
            } else if self.limit == 1 {
                "1 byte".to_string()
            } else {
                format!("{} bytes", self.limit)
            };
            return Err(Error::ResourceLimit(format!(
                "query result exceeded the {cap} materialization cap \
                 ({} bytes held): add a WHERE or LIMIT",
                self.used
            )));
        }
        Ok(())
    }
}

/// Result of executing a statement against the storage engine.
#[derive(Debug)]
pub enum ExecutionResult {
    /// Nodes returned from a read query.
    Read(Vec<UnifiedNode>),
    /// Result of a write operation.
    Write {
        /// Number of affected nodes.
        affected_nodes: usize,
        /// Human-readable status message.
        message: String,
        /// Optional primary node ID involved.
        node_id: Option<u128>,
        /// FIND-712: `true` when the write succeeded but the automatic
        /// embedding degraded, so the record was stored without a semantic
        /// vector (the record itself carries `__vanta_embed_status` saying
        /// why). `false` for explicit `VECTOR`, no `text`, or a real embed.
        degraded: bool,
    },
    /// Signal that a context requires rehydration (low confidence score).
    StaleContext(u128),
}

/// Search path mode for query execution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SearchPathMode {
    /// Standard path execution.
    Standard,
    /// Uncertain path execution (lower confidence).
    Uncertain,
}

/// Certitude Mode governs query fidelity vs latency tradeoff.
/// Asymmetric I/O quota: STRICT consumes 3x, BALANCED 1.5x, FAST 1x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CertitudeMode {
    /// L1 only (Hamming). Lowest latency, lowest fidelity.
    Fast,
    /// L1 + L2 re-ranking (PolarQuant). Balanced.
    Balanced,
    /// L1 + L2 + L3 FP32 verification. Highest fidelity, highest I/O cost.
    Strict,
}

impl CertitudeMode {
    /// Returns the I/O quota multiplier for asymmetric penalization.
    /// Prevents inefficient agents from saturating disk bandwidth.
    pub fn io_quota_multiplier(&self) -> f32 {
        match self {
            CertitudeMode::Fast => 1.0,
            CertitudeMode::Balanced => 1.5,
            CertitudeMode::Strict => 3.0,
        }
    }
}

/// Extract the 1-based line/column of the first character the parser did not
/// accept, by measuring how much input it consumed.
///
/// Both values are **1-based** (FIND-722): `line` 1 is the first line, `col` 1
/// the first character of a line, and for a failure on a token `col` points at
/// that token's first character — the parser stops *before* it, not at the
/// whitespace it already consumed. `col` counts **characters**, never bytes, so
/// an accented identifier or a non-ASCII string literal before the rejected
/// token does not shift the column. (Before FIND-722 `col` was the 0-based byte
/// index of the rejected token while `line` was 1-based; every offset moved by
/// +1 except position 0, which was already clamped.)
fn iql_error_position(input: &str, err: &nom::Err<nom::error::Error<&str>>) -> (usize, usize) {
    let consumed = match err {
        nom::Err::Incomplete(_) => input.len(),
        // `e.input` is a suffix of `input` (borrowck guarantees it); `saturating_sub`
        // makes that explicit instead of relying on it silently.
        nom::Err::Error(e) | nom::Err::Failure(e) => input.len().saturating_sub(e.input.len()),
    };
    let consumed_text = &input[..consumed];
    let line = consumed_text.matches('\n').count() + 1;
    let line_start = consumed_text.rfind('\n').map(|pos| pos + 1).unwrap_or(0);
    let col = input[line_start..consumed].chars().count() + 1;
    (line, col)
}

/// Human-readable message for an IQL parse failure.
///
/// The grammar reports a duplicated `AS OF` clause (SCH-03 review Optional-2)
/// as `Failure(Verify)` whose input slice starts at the second `AS OF`; that
/// is the only failure emitted at an `AS OF` position. This maps it to a
/// stable message and leaves every other failure with nom's default rendering.
/// WIRE-12 adds the same treatment for malformed `LIMIT`/`OFFSET` clauses
/// (missing count or reversed/duplicated order).
///
/// WIRE-13 aggregation restrictions use `ErrorKind::Fail` (distinct from the
/// structural `Verify`) so each unsupported combination maps to a stable
/// message keyed by the failure input prefix: `GROUP BY` without aggregate or
/// with a colliding field, `AS OF`/`LIMIT`/`OFFSET` with aggregation,
/// `GROUP BY` on the FROM surface, multi-field `GROUP BY` (`,`), and mixed
/// plain fields + aggregates (statement start, `SELECT`). Any other `Fail`
/// falls back to a generic message — never a misleading specific one.
fn iql_parse_error_message(err: &nom::Err<nom::error::Error<&str>>) -> String {
    if let nom::Err::Failure(inner) = err {
        // FIND-518/FIND-519: leftover input after a parsed statement is
        // rejected by the parser (nom's "there is leftover input" kind).
        if inner.code == nom::error::ErrorKind::Eof {
            let trailing: String = inner.input.trim().chars().take(80).collect();
            return format!("unexpected trailing input after the statement: `{trailing}`");
        }
        if inner.code == nom::error::ErrorKind::Verify {
            let head = inner.input.trim_start();
            if head.starts_with("AS OF") {
                return "AS OF specified more than once".to_string();
            }
            if head.starts_with("LIMIT") || head.starts_with("OFFSET") {
                return "malformed LIMIT/OFFSET clause: expected `LIMIT <n> [OFFSET <m>]`"
                    .to_string();
            }
            // FIND-518: the `WHERE` keyword was consumed but the clause does
            // not parse — the filter is never silently dropped.
            if head.starts_with("WHERE") {
                return "malformed WHERE clause: expected at least one condition (`WHERE <cond> [AND <cond>...]`)".to_string();
            }
            // FIND-525: a present `SIGUE` keyword commits — an out-of-range
            // or malformed traversal is reported, never silently dropped.
            if head.starts_with("SIGUE") {
                return "malformed SIGUE traversal clause: expected `SIGUE <min>..<max> \"<label>\"` with min <= max and both depths in range".to_string();
            }
            // FIND-1133: a present memory-filter keyword commits — a malformed
            // window/confidence/polarity is reported, never silently dropped.
            if head.starts_with("VALID") {
                return "invalid valid-time window: expected `VALID FROM <from_ms> TO <to_ms>` with from_ms < to_ms".to_string();
            }
            if head.starts_with("MIN CONFIDENCE") {
                return "invalid min confidence: expected `MIN CONFIDENCE <score>` with score in [0.0, 1.0]".to_string();
            }
            if head.starts_with("KEEP") || head.starts_with("HIDE") {
                return "malformed or duplicated memory filter: expected `KEEP|HIDE QUARANTINED` or `KEEP|HIDE SUPERSEDED`".to_string();
            }
            // FIND-522: `min` is a cosine-similarity threshold — outside
            // [0, 1] it can never (or always) match, silently.
            if head.starts_with("min") {
                return "invalid min score: expected `min = <score>` with score in [0.0, 1.0]"
                    .to_string();
            }
        }
        // FIND-522: a non-finite float literal (`nan`/`inf`/`infinity` or an
        // overflowing literal like `1e400`) is a committed Failure.
        if inner.code == nom::error::ErrorKind::Float {
            return "invalid numeric literal: NaN and infinity are not allowed".to_string();
        }
        // FIND-523: `(SELECT ...)` nesting exceeded MAX_SUBQUERY_DEPTH.
        if inner.code == nom::error::ErrorKind::TooLarge {
            return "query exceeds the maximum subquery nesting depth".to_string();
        }
        if inner.code == nom::error::ErrorKind::Fail {
            let head = inner.input.trim_start();
            if head.starts_with("GROUP BY") {
                return "invalid GROUP BY clause: requires at least one aggregate function (COUNT/SUM/AVG/MIN/MAX), distinct fields, and no field colliding with an aggregate output name".to_string();
            }
            if head.starts_with("HAVING") {
                return "invalid HAVING clause: requires at least one aggregate function and a field that is an aggregate output name or a group field".to_string();
            }
            if head.starts_with("AS OF") {
                return "AS OF is not supported with aggregation queries".to_string();
            }
            if head.starts_with("FROM") || head.starts_with("MATCH") {
                return "aggregation (COUNT/SUM/AVG/MIN/MAX/GROUP BY/HAVING) is only supported in SELECT queries"
                    .to_string();
            }
            if head.starts_with("SELECT") {
                return "cannot mix plain fields and aggregate functions in SELECT; group keys come from GROUP BY".to_string();
            }
            // FIND-1133: the memory-record view filters run post-plan, over
            // synthetic aggregate rows → loud rejection (same rule as AS OF).
            if head.starts_with("VALID")
                || head.starts_with("MIN CONFIDENCE")
                || head.starts_with("KEEP")
                || head.starts_with("HIDE")
            {
                return "memory filters are not supported with aggregation queries".to_string();
            }
            return "invalid aggregation syntax".to_string();
        }
    }
    // FIND-528: never embed the raw remaining input — the nom `Display`
    // rendered the whole rest of the query, so a 1 MiB query produced a
    // ~1 MiB error payload to the HTTP/MCP client. Report the kind plus a
    // bounded snippet; the truncation walks `chars`, never byte offsets, so
    // multi-byte UTF-8 can't panic (pre-mortem of the FIND-522 task plan).
    match err {
        nom::Err::Incomplete(_) => "incomplete input".to_string(),
        nom::Err::Error(inner) | nom::Err::Failure(inner) => {
            let snippet: String = inner.input.trim_start().chars().take(120).collect();
            if snippet.is_empty() {
                format!("parse error ({:?})", inner.code)
            } else {
                format!("parse error ({:?}) near `{snippet}`", inner.code)
            }
        }
    }
}

/// Parse an IQL statement, reporting failures as the canonical positioned error.
///
/// This is the **single** formatter for IQL parse failures (api-contract R-8):
/// [`Executor::execute_hybrid`] and every binding's pure `parse()` method route
/// through it, so a syntax error reads the same everywhere — the parser's own
/// message plus the position of the token it rejected. Bindings must not
/// re-derive `line`/`col` from the `nom` error themselves.
///
/// `line` and `col` in the returned [`Error::IqlParse`] are **1-based** and
/// measured on `input` after its leading whitespace; callers trim exactly like
/// [`Executor::execute_hybrid`] does, so `parse()` and `query()` report the
/// same position for the same string.
pub fn parse_iql(input: &str) -> Result<Statement> {
    parse_statement(input)
        .map(|(_, statement)| statement)
        .map_err(|err| iql_parse_error(input, &err))
}

/// Positioned [`Error::IqlParse`] for a `nom` failure — the one formatter
/// behind [`parse_iql`], shared by the execution path and the bindings.
fn iql_parse_error(input: &str, err: &nom::Err<nom::error::Error<&str>>) -> Error {
    let (line, col) = iql_error_position(input, err);
    Error::IqlParse {
        msg: iql_parse_error_message(err),
        line,
        col,
    }
}

/// RAII guard that returns the governor's admission reservation on **every**
/// exit path (FIND-555).
///
/// The reservation lives in a **global** counter (`governor::ALLOCATED_BYTES`),
/// so an early `?` used to leak it: every failed query left its reservation
/// charged forever. After ~20 failures the counter passed the 2 GiB soft limit
/// and `check_memory_pressure` rejected **every** subsequent query with
/// `Error::ResourceLimit` — including writes — leaving the engine unusable
/// until it was restarted. The old code only freed the budget on the happy
/// path (and on one explicit early return), which is why the leak survived a
/// test that only exercised that single early return.
struct AllocationGuard<'a> {
    governor: &'a crate::governor::ResourceGovernor,
    bytes: usize,
}

impl Drop for AllocationGuard<'_> {
    fn drop(&mut self) {
        self.governor.free_allocation(self.bytes);
    }
}

/// The diagnostic the `ROLE` prune emits when it prunes **every** record the
/// plan produced (FIND-559).
///
/// `None` when the prune was partial, and `None` when the plan produced
/// nothing at all: a partial prune is ordinary filtering, and an empty plan
/// says nothing about the prune — that is a **different** case (the `AS OF`
/// filter, which runs *after* the plan, emptying the result).
///
/// Informative only: the caller logs it. It never becomes an `Error` and it
/// never changes the result set.
fn role_prune_notice(
    required_role: &str,
    scanned: usize,
    pruned: usize,
    untagged: usize,
) -> Option<String> {
    if scanned == 0 || pruned < scanned {
        return None;
    }
    let cause = if untagged == pruned {
        "none of them carries the '_owner_role' field".to_string()
    } else {
        format!("none of them carries the role '{required_role}'")
    };
    Some(format!(
        "ROLE '{required_role}' pruned {pruned} of {scanned} scanned records: {cause}. \
         Tag the records with '_owner_role' in their metadata or drop the clause."
    ))
}

/// Query executor that evaluates logical plans against the storage engine.
pub struct Executor<'a> {
    /// Reference to the storage engine.
    storage: &'a StorageEngine,
    /// Current certitude mode.
    certitude: CertitudeMode,
    /// Search path mode.
    path_mode: SearchPathMode,
    /// Tracks cumulative I/O cost of this executor session.
    /// Hardware backpressure uses this to throttle expensive agents.
    io_budget_consumed: AtomicU32,
}

impl<'a> Executor<'a> {
    /// Create a new executor with default settings (Balanced, Standard).
    pub fn new(storage: &'a StorageEngine) -> Self {
        Self {
            storage,
            certitude: CertitudeMode::Balanced,
            path_mode: SearchPathMode::Standard,
            io_budget_consumed: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    /// Create an executor with a specific certitude mode.
    pub fn with_certitude(storage: &'a StorageEngine, mode: CertitudeMode) -> Self {
        Self {
            storage,
            certitude: mode,
            path_mode: SearchPathMode::Standard,
            io_budget_consumed: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    /// Set the search path mode.
    pub fn with_path_mode(mut self, path: SearchPathMode) -> Self {
        self.path_mode = path;
        self
    }

    /// Track I/O cost with asymmetric penalization based on CertitudeMode.
    fn consume_io(&self, base_cost: f32) {
        let penalty = base_cost * self.certitude.io_quota_multiplier();
        let mut current_bits = self.io_budget_consumed.load(Ordering::Acquire);
        loop {
            let current = f32::from_bits(current_bits);
            let next = current + penalty;
            match self.io_budget_consumed.compare_exchange_weak(
                current_bits,
                next.to_bits(),
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(b) => current_bits = b,
            }
        }
    }

    /// Returns the cumulative I/O budget consumed by this executor.
    pub fn io_consumed(&self) -> f32 {
        f32::from_bits(self.io_budget_consumed.load(Ordering::Acquire))
    }

    /// Inserts a pre-built UnifiedNode directly into storage.
    pub fn insert_node(&self, node: &crate::node::UnifiedNode) -> crate::error::Result<()> {
        self.storage.insert(node)
    }

    /// Parse and execute a hybrid (IQL) query string.
    ///
    /// FIND-1047: this is the single query funnel — HTTP handler, MCP tools,
    /// Python/CLI bindings and the embedded SDK all route here — so the
    /// canonical `QUERY_LATENCY` sample is recorded here, once per call
    /// (success or error), instead of only in the HTTP handler. The handler
    /// used to record it; embedded/MCP deployments were blind.
    #[tracing::instrument(skip(self), err)]
    pub fn execute_hybrid(&self, query_string: &str) -> Result<ExecutionResult> {
        // `web_time` (not `std::time`) because this funnel is shared with the
        // wasm32 build, where `std::time::Instant::now()` panics (unsupported).
        let started = web_time::Instant::now();
        let trimmed = query_string.trim_start();
        let result = if trimmed.starts_with('(') {
            Err(Error::Iql(ChainedError::msg(
                "LISP query execution is not supported (archived 2024-06). Use IQL syntax instead - see docs/api/IQL.md.",
            )))
        } else {
            // FIND-722: one formatter for both paths — this used to build the
            // `IqlParse` inline, so a binding's `parse()` had no way to reuse it.
            // (`and_then`, not `?`: a parse error must still publish its latency
            // sample below, exactly as the HTTP handler did.)
            parse_iql(trimmed).and_then(|statement| self.execute_statement(statement))
        };
        crate::metrics::record_query_latency(started.elapsed().as_millis() as u64);
        result
    }

    /// Execute a pre-parsed statement against the storage engine.
    #[tracing::instrument(skip(self), err)]
    pub fn execute_statement(&self, statement: Statement) -> Result<ExecutionResult> {
        self.check_memory_pressure()?;

        match statement {
            Statement::Select(select) => self.execute_select(select),
            Statement::Query(query) => self.execute_query(query),
            Statement::Insert(insert) => self.execute_insert(insert),
            Statement::Update(update) => self.execute_update(update),
            Statement::Delete(delete) => self.execute_delete(delete),
            Statement::Relate(relate) => self.execute_relate(relate),
            Statement::InsertMessage(msg) => self.execute_insert_message(msg),
        }
    }

    /// Admission probe: rejects the statement when the **process** is under
    /// memory pressure.
    ///
    /// Delegates to [`StorageEngine::check_pressure`], the engine's single
    /// memory guard, which measures the live process RSS (`_get_rss_virt`) and
    /// compares it against `memory_limit * rss_threshold` (FND-01-F1,
    /// `.opencode/rules/memory-budget.md` §2).
    ///
    /// FIND-566: this probe used to build a throwaway `ResourceGovernor` with a
    /// hard-coded 2 GiB and call `request_allocation(0)`. With `bytes = 0` the
    /// only way to trip was `ALLOCATED_BYTES > 2 GiB`, and that counter is
    /// returned to 0 by every finished query (the `AllocationGuard` at
    /// `execute_plan`) — so the probe never measured memory at all and let
    /// every statement through. Reads are the paths that only had this probe:
    /// writes already went through `check_pressure` on the engine.
    fn check_memory_pressure(&self) -> Result<()> {
        self.storage.check_pressure()
    }

    /// SELECT path: logical plan → Volcano execution → shared read
    /// post-processing.
    fn execute_select(&self, select: SelectStatement) -> Result<ExecutionResult> {
        let as_of_ms = select.as_of_ms;
        let memory_filters = select.memory_filters;
        let plan = select.into_logical_plan();
        let nodes = self.execute_plan(plan)?;
        Ok(Self::finish_read(nodes, as_of_ms, memory_filters))
    }

    /// QUERY path: logical plan → Volcano execution → shared read
    /// post-processing.
    fn execute_query(&self, query: Query) -> Result<ExecutionResult> {
        let as_of_ms = query.as_of_ms;
        let memory_filters = query.memory_filters;
        let plan = query.into_logical_plan();
        let nodes = self.execute_plan(plan)?;
        Ok(Self::finish_read(nodes, as_of_ms, memory_filters))
    }

    /// The one post-plan pipeline every read spelling shares (FIND-1134:
    /// `SELECT` used to skip the archaeological interception that `QUERY`
    /// applied, so the same stored summary was hidden or returned depending
    /// on the spelling of the query).
    ///
    /// Order is part of the contract: interception (confidence) runs BEFORE
    /// the valid-time filter, exactly as `QUERY` always did. A summary that is
    /// both low-confidence and outside its `AS OF` window is reported by the
    /// interception warning instead of being dropped silently by time.
    fn finish_read(
        nodes: Vec<UnifiedNode>,
        as_of_ms: Option<u64>,
        memory_filters: MemoryFilters,
    ) -> ExecutionResult {
        let nodes = Self::filter_low_confidence_summaries(nodes);
        let nodes = Self::filter_valid_at(nodes, as_of_ms);
        let nodes = Self::filter_memory_view(nodes, memory_filters);
        ExecutionResult::Read(nodes)
    }

    /// Phase 30: Archaeological Interception (non-blocking).
    ///
    /// Drops low-confidence `SemanticSummary` nodes from read results.
    /// Synthetic aggregate rows ([`crate::physical_plan::SYNTHETIC_ROW_ID`])
    /// are never intercepted: they are query output, not stored summaries,
    /// and a `GROUP BY type` row can legitimately carry
    /// `type = "SemanticSummary"`.
    fn filter_low_confidence_summaries(nodes: Vec<UnifiedNode>) -> Vec<UnifiedNode> {
        use crate::node::AccessStats;
        // Confidence below which a summary is not trusted enough to return
        // (Phase 30 supervised mode).
        const LOW_CONFIDENCE: f32 = 0.4;
        // Node-type marker of an LLM-produced summary record.
        const SUMMARY_TYPE: &str = "SemanticSummary";

        let mut filtered_nodes = Vec::with_capacity(nodes.len());
        for node in nodes {
            let is_low_confidence_summary = node.id != crate::physical_plan::SYNTHETIC_ROW_ID
                && matches!(
                    node.relational.get(crate::physical_plan::FIELD_TYPE),
                    Some(crate::node::FieldValue::String(node_type))
                        if node_type == SUMMARY_TYPE
                            && node.confidence_score() < LOW_CONFIDENCE
                );

            if is_low_confidence_summary {
                // Deliberately per intercepted node, not per returned row:
                // only summaries under the bar warn, so this is the one place
                // that explains a row the user asked for and did not get.
                tracing::warn!(
                    "[Executor] Supervised mode: Low-confidence summary detected (ID {}). Skipping.",
                    node.id
                );
            } else {
                filtered_nodes.push(node);
            }
        }
        filtered_nodes
    }

    /// Valid-time filter for IQL `AS OF T` (SCH-03, ADR-046 §D3).
    ///
    /// Memory nodes carry `__vanta_valid_at_ms` (v2; always written) with a v1
    /// fallback to `__vanta_created_at_ms` (ADR-046 §D7 normalization; `0` is
    /// the v1 "unset" sentinel). Nodes without any validity metadata (plain
    /// graph nodes) are not time-scoped and always pass — `AS OF` only narrows
    /// records that declare a validity window. `None` = no filter (default).
    fn filter_valid_at(nodes: Vec<UnifiedNode>, as_of_ms: Option<u64>) -> Vec<UnifiedNode> {
        let Some(t_ms) = as_of_ms else {
            return nodes;
        };
        nodes
            .into_iter()
            .filter(|node| Self::node_is_valid_at(node, t_ms))
            .collect()
    }

    /// ADR-046 §D3 predicate for a raw node: `valid_at <= t < invalid_at`.
    fn node_is_valid_at(node: &UnifiedNode, t_ms: u64) -> bool {
        fn u64_field(node: &UnifiedNode, field: &str) -> Option<u64> {
            match node.relational.get(field) {
                Some(crate::node::FieldValue::Int(value)) if *value >= 0 => Some(*value as u64),
                _ => None,
            }
        }
        let valid_at = u64_field(node, crate::node::memory_schema::FIELD_VALID_AT_MS)
            .filter(|value| *value > 0)
            .or_else(|| u64_field(node, crate::node::memory_schema::FIELD_CREATED_AT_MS));
        let Some(valid_at) = valid_at else {
            return true;
        };
        let invalid_at = u64_field(node, crate::node::memory_schema::FIELD_INVALID_AT_MS);
        valid_at <= t_ms && invalid_at.is_none_or(|invalid| invalid > t_ms)
    }

    /// Memory-record view filters for IQL (FIND-1133): the exact predicates of
    /// the SDK search/list surface (`src/sdk/search/page.rs:443-489`,
    /// `src/sdk/api/namespaces.rs:203-234`). `MemoryFilters::default()` = no
    /// filter (early return, zero cost on the default path).
    fn filter_memory_view(nodes: Vec<UnifiedNode>, filters: MemoryFilters) -> Vec<UnifiedNode> {
        if filters.is_empty() {
            return nodes;
        }
        // The supersession predicate compares the record's window end against
        // "now": read ONCE per query, exactly like the SDK assembly does.
        let supersession_ref_ms =
            (filters.exclude_superseded == Some(true)).then(crate::node::memory_schema::now_ms);
        nodes
            .into_iter()
            .filter(|node| Self::memory_view_keeps(node, &filters, supersession_ref_ms))
            .collect()
    }

    /// One node against the four SDK filters, reading the same stored fields as
    /// the SDK reader (`record_from_node`) with the same ADR-046 §D7
    /// normalization:
    ///
    /// - the record marker is `__vanta_namespace` (every memory record has it,
    ///   a plain graph node does not) → a plain node passes: it carries no
    ///   memory lifecycle state, the same rule `AS OF` documents;
    /// - `valid_at` = `__vanta_valid_at_ms` when set (non-zero), else
    ///   `__vanta_created_at_ms` (`0` is the v1 "unset" sentinel);
    /// - `confidence` = the node header value for a v2 record (it carries
    ///   `__vanta_valid_at_ms`), else `D_a` = 1.0 (v1 records ignore the legacy
    ///   header value).
    ///
    /// A field-level predicate instead of a `MemoryRecord`: the projection
    /// (`PhysicalProject`) keeps only `SYSTEM_METADATA_FIELDS` after the plan,
    /// so the fields read here are exactly the ones added there
    /// (`src/physical_plan/project.rs`) — materializing the full record would
    /// force `payload`/`key`/`version` through every projection for no gain.
    fn memory_view_keeps(
        node: &UnifiedNode,
        filters: &MemoryFilters,
        supersession_ref_ms: Option<u64>,
    ) -> bool {
        use crate::node::memory_schema as ser;
        use crate::node::AccessStats;

        let u64_field = |field: &str| match node.relational.get(field) {
            Some(crate::node::FieldValue::Int(value)) if *value >= 0 => Some(*value as u64),
            _ => None,
        };
        let string_field = |field: &str| {
            matches!(
                node.relational.get(field),
                Some(crate::node::FieldValue::String(_))
            )
        };
        if !string_field(ser::FIELD_NAMESPACE) {
            return true;
        }
        let valid_at = u64_field(ser::FIELD_VALID_AT_MS)
            .filter(|value| *value > 0)
            .or_else(|| u64_field(ser::FIELD_CREATED_AT_MS))
            .unwrap_or(0);
        let invalid_at = u64_field(ser::FIELD_INVALID_AT_MS);

        if let Some(window) = filters.valid_window {
            // Same half-open overlap as `MemoryRecord::validity_overlaps`.
            let overlaps = valid_at < window.to_ms
                && invalid_at.is_none_or(|invalid| invalid > window.from_ms);
            if !overlaps {
                return false;
            }
        }
        if filters.include_quarantined == Some(false)
            && u64_field(ser::FIELD_QUARANTINED_AT_MS).is_some()
        {
            return false;
        }
        if let Some(ref_ms) = supersession_ref_ms {
            // Same predicate as the SDK assembly: superseded, or window ended.
            if string_field(ser::FIELD_SUPERSEDED_BY)
                || invalid_at.is_some_and(|invalid| invalid <= ref_ms)
            {
                return false;
            }
        }
        if let Some(min_confidence) = filters.min_confidence {
            let confidence = if node.relational.contains_key(ser::FIELD_VALID_AT_MS) {
                node.confidence_score()
            } else {
                1.0
            };
            if confidence < min_confidence {
                return false;
            }
        }
        true
    }

    /// INSERT path: builds a Hot node from fields + vector/embed logic, then stores it.
    fn execute_insert(&self, insert: InsertStatement) -> Result<ExecutionResult> {
        StorageEngine::guard_write_allowed(&self.storage.config)?;
        let InsertStatement {
            node_id,
            node_type,
            fields,
            vector,
        } = insert;
        // FIND-570: `u128::MAX` is reserved for synthetic aggregate rows; a
        // real node carrying it would be indistinguishable from an aggregate
        // row on the read surface.
        if node_id == crate::physical_plan::SYNTHETIC_ROW_ID {
            return Err(Error::Validation {
                field: "id".to_string(),
                reason: "u128::MAX is reserved for synthetic aggregate rows".to_string(),
            });
        }
        let mut node = UnifiedNode::new(node_id);
        // Newly inserted nodes are immediately Hot: they just arrived and are
        // the highest-priority candidates for volatile_cache residence.
        node.tier = crate::node::NodeTier::Hot;
        node.set_field("type", crate::node::FieldValue::String(node_type));

        // Copy all provided fields. `__vanta_embed_status` is executor-owned:
        // a caller that supplies it (an export→re-INSERT replay, say) must not
        // be able to manufacture — or erase — a degradation (FIND-710 M-06).
        for (k, v) in fields.clone() {
            if k == FIELD_EMBED_STATUS {
                continue;
            }
            node.set_field(&k, v);
        }

        self.auto_embed_insert(&mut node, &vector, &fields, node_id);
        Self::apply_explicit_vector(&mut node, vector);
        // FIND-1132: the vector that will be persisted (explicit or
        // auto-embedded) is validated before the write, like every SDK entry
        // point does.
        if let Some(stored) = node.vector.as_f32_slice() {
            Self::validate_write_vector(
                self.storage.vec_index().vector_dimension(),
                stored,
                "IQL INSERT VECTOR",
            )?;
        }
        // FIND-712: the mark is the single source of truth for "this write
        // degraded" — absent means a vector was produced (or never attempted).
        let degraded = node.get_field(FIELD_EMBED_STATUS).is_some();

        self.storage.insert(&node)?;
        Ok(ExecutionResult::Write {
            affected_nodes: 1,
            message: format!("Node {node_id} inserted."),
            node_id: Some(node_id),
            degraded,
        })
    }

    /// Auto-Embedding Logic: if VECTOR is not provided in IQL but a "text" field exists,
    /// embed it via the remote provider (graceful degradation on failure).
    #[cfg(feature = "remote-inference")]
    fn auto_embed_insert(
        &self,
        node: &mut UnifiedNode,
        vector: &Option<Vec<f32>>,
        fields: &std::collections::BTreeMap<String, crate::node::FieldValue>,
        node_id: u128,
    ) {
        if vector.is_none() {
            if let Some(crate::node::FieldValue::String(text)) = fields.get("text") {
                if !text.trim().is_empty() {
                    let provider = crate::llm::get_embedding_provider();
                    let provider_is_synthetic = provider.is_synthetic();
                    match provider.embed(text) {
                        Ok(vec) => {
                            // FIND-703: ask the provider, don't re-derive the
                            // answer from a second config read. `is_synthetic()`
                            // is exactly `!is_real()` (session + tokenizer), so
                            // the old `is_synthetic_local_fallback` OR-branch was
                            // both redundant and wrong when the provider was
                            // built with an explicit dir the env does not reflect.
                            if provider_is_synthetic {
                                // Fallback avisado, nunca silencioso (FIND-485 / FIND-681):
                                // un vector sintético persistido ensucia el índice
                                // con vecinos falsos — peor que un nodo sin vector.
                                tracing::warn!(
                                    "Auto-embedding for INSERT node {node_id} produced a synthetic \
                                     vector (local ONNX session unavailable): the node is stored \
                                     WITHOUT a vector — a synthetic vector would pollute the index \
                                     with false neighbours"
                                );
                                Self::mark_embed_status(node, EMBED_STATUS_SYNTHETIC);
                            } else {
                                node.vector = VectorRepresentations::Full(vec);
                                node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
                            }
                        }
                        Err(e) => {
                            tracing::warn!(
                                "Auto-embedding failed for INSERT node {node_id}: {e} — the node is \
                                 stored WITHOUT a vector ({FIELD_EMBED_STATUS} is set)"
                            );
                            Self::mark_embed_status(node, EMBED_STATUS_FAILED);
                        }
                    }
                }
            }
        }
    }

    /// Without `remote-inference` there is no provider: warn once, insert without a vector.
    #[cfg(not(feature = "remote-inference"))]
    fn auto_embed_insert(
        &self,
        node: &mut UnifiedNode,
        vector: &Option<Vec<f32>>,
        fields: &std::collections::BTreeMap<String, crate::node::FieldValue>,
        _node_id: u128,
    ) {
        if vector.is_none() {
            // Same "is there text at all" predicate as the provider variant: an
            // empty/blank `text` never triggers auto-embedding, so it must not be
            // marked either (FIND-485 review #2).
            if let Some(crate::node::FieldValue::String(text)) = fields.get("text") {
                if !text.trim().is_empty() {
                    tracing::warn!(
                        "LLM feature disabled: skipping automatic embedding generation \
                         ({FIELD_EMBED_STATUS}={EMBED_STATUS_UNAVAILABLE} is set)"
                    );
                    Self::mark_embed_status(node, EMBED_STATUS_UNAVAILABLE);
                }
            }
        }
    }

    /// FIND-485: record on the node itself why it was stored **without** a
    /// vector. The `warn!` alone is invisible from the data: the caller cannot
    /// tell "explicit vector", "no text" and "provider failed" apart. Absent
    /// field = auto-embedding never ran or succeeded.
    fn mark_embed_status(node: &mut UnifiedNode, status: &str) {
        node.set_field(
            crate::node::memory_schema::FIELD_EMBED_STATUS,
            crate::node::FieldValue::String(status.to_string()),
        );
    }

    /// Applies an explicit VECTOR when present (shared by INSERT/UPDATE paths).
    fn apply_explicit_vector(node: &mut UnifiedNode, vector: Option<Vec<f32>>) {
        if let Some(vec) = vector {
            node.vector = VectorRepresentations::Full(vec);
            node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
            // FIND-711: a valid explicit vector supersedes an earlier
            // degradation. Keeping `failed`/`synthetic` on a node that now has
            // a vector makes the diagnosis lie about the data.
            node.relational.remove(FIELD_EMBED_STATUS);
        }
    }

    /// Validate the vector an IQL write is about to persist (FIND-1132).
    ///
    /// The SDK rejects a non-finite or wrongly-dimensioned vector at its entry
    /// points; IQL passed it straight to storage, where the index keeps the
    /// first dimension (`index/graph/core.rs::note_vector_dimension`) and a
    /// mismatch is silently scored as garbage. Same rule and wording as
    /// `sdk/api/memory.rs::validate_dense_vector_finiteness` (private to
    /// `sdk`) plus `sdk::serialization::validate_vector_dimension`.
    /// `expected_dimension = None` means the index holds no vector yet, so the
    /// write establishes the dimension (FIND-411).
    fn validate_write_vector(
        expected_dimension: Option<usize>,
        vector: &[f32],
        context: &str,
    ) -> Result<()> {
        if let Some((index, value)) = vector.iter().enumerate().find(|(_, x)| !x.is_finite()) {
            return Err(Error::InvalidInput(format!(
                "{context}: dense vector contains non-finite component at index {index} ({value})"
            )));
        }
        crate::node::memory_schema::validate_vector_dimension(expected_dimension, vector.len())
    }

    /// UPDATE path: merges fields (+ optional vector) into the stored node.
    fn execute_update(&self, update: UpdateStatement) -> Result<ExecutionResult> {
        StorageEngine::guard_write_allowed(&self.storage.config)?;
        let mut node = match self.storage.get(update.node_id)? {
            Some(n) => n,
            None => {
                return Err(Error::NotFound {
                    kind: "node".into(),
                    id: update.node_id.to_string(),
                })
            }
        };
        for (k, v) in update.fields {
            // Same ownership rule as INSERT: the degradation mark describes
            // what the executor did, never what the caller claims.
            if k == FIELD_EMBED_STATUS {
                continue;
            }
            // FIND-937: this node was read back from storage and is re-inserted
            // with its old Bloom projection. A field merged here must set its
            // bit, or a query mask over the new value rejects the node before
            // its payload is read (lost hit on the cold path).
            crate::node::memory_schema::project_relational_field(&mut node, &k, &v);
            node.set_field(k, v);
        }
        if let Some(vector) = update.vector {
            // FIND-1132: only the vector this statement supplies is validated;
            // the node's existing vector is accepted exactly as it was stored.
            Self::validate_write_vector(
                self.storage.vec_index().vector_dimension(),
                &vector,
                "IQL UPDATE VECTOR",
            )?;
            Self::apply_explicit_vector(&mut node, Some(vector));
        }

        self.storage.insert(&node)?;
        Ok(ExecutionResult::Write {
            affected_nodes: 1,
            message: format!("Node {} updated.", node.id),
            node_id: Some(node.id),
            degraded: false,
        })
    }

    /// DELETE path: tombstones the node with an audit reason.
    fn execute_delete(&self, delete: DeleteStatement) -> Result<ExecutionResult> {
        StorageEngine::guard_write_allowed(&self.storage.config)?;
        self.storage.delete(delete.node_id, "IQL Manual Deletion")?;
        Ok(ExecutionResult::Write {
            affected_nodes: 1,
            message: format!("Node {} deleted.", delete.node_id),
            node_id: Some(delete.node_id),
            degraded: false,
        })
    }

    /// RELATE path: attaches a (weighted) edge after topological-consistency checks.
    fn execute_relate(&self, relate: RelateStatement) -> Result<ExecutionResult> {
        StorageEngine::guard_write_allowed(&self.storage.config)?;
        let mut node = match self.storage.get(relate.source_id)? {
            Some(n) => n,
            None => {
                return Err(Error::NotFound {
                    kind: "source_node".into(),
                    id: relate.source_id.to_string(),
                })
            }
        };

        // Axiom: Topological Consistency
        if self.storage.get(relate.target_id)?.is_none() {
            if self.storage.is_deleted(relate.target_id).unwrap_or(false) {
                return Err(Error::NotFound {
                    kind: "tombstone_node".into(),
                    id: relate.target_id.to_string(),
                });
            } else {
                return Err(Error::NotFound {
                    kind: "target_node".into(),
                    id: relate.target_id.to_string(),
                });
            }
        }

        let label_id = self.storage.intern_label(&relate.label);
        if let Some(w) = relate.weight {
            node.add_weighted_edge(relate.target_id, label_id, w);
        } else {
            node.add_edge(relate.target_id, label_id);
        }
        self.storage.insert(&node)?;
        Ok(ExecutionResult::Write {
            affected_nodes: 1,
            message: format!(
                "Edge related from {} to {}.",
                relate.source_id, relate.target_id
            ),
            node_id: Some(relate.source_id),
            degraded: false,
        })
    }

    /// INSERT-MESSAGE path: syntactic sugar for chat threads (message node + belongs_to edge).
    fn execute_insert_message(&self, msg: InsertMessageStatement) -> Result<ExecutionResult> {
        self.execute_insert_message_with_vec(msg, None)
    }

    /// Core implementation of [`Self::execute_insert_message`], accepting an
    /// optional pre-computed vector override so tests can exercise
    /// `validate_write_vector` deterministically without `remote-inference`
    /// or external providers (FIND-1181).
    fn execute_insert_message_with_vec(
        &self,
        msg: InsertMessageStatement,
        vector_override: Option<Vec<f32>>,
    ) -> Result<ExecutionResult> {
        StorageEngine::guard_write_allowed(&self.storage.config)?;
        // Normally we'd use a UUID generator, but for MVP we use a timestamp-based ID or random
        let msg_id = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros();
        let mut node = UnifiedNode::new(msg_id);
        node.set_field(
            "type",
            crate::node::FieldValue::String("Message".to_string()),
        );
        node.set_field(
            "role",
            crate::node::FieldValue::String(msg.msg_role.clone()),
        );
        node.set_field(
            "content",
            crate::node::FieldValue::String(msg.content.clone()),
        );

        match vector_override {
            Some(vec) => {
                node.vector = VectorRepresentations::Full(vec);
                node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
            }
            None => self.auto_embed_message(&mut node, &msg.content, msg_id),
        }

        // FIND-1181: validate the auto-embedded vector before persisting,
        // matching INSERT/UPDATE (FIND-1132) so a broken provider cannot
        // silently corrupt the index.
        if let Some(stored) = node.vector.as_f32_slice() {
            Self::validate_write_vector(
                self.storage.vec_index().vector_dimension(),
                stored,
                "IQL INSERT MESSAGE VECTOR",
            )?;
        }

        // Now create relationship: MESSAGE -> belongs_to -> THREAD
        let belongs_to_id = self.storage.intern_label("belongs_to_thread");
        node.add_edge(msg.thread_id, belongs_to_id);

        // Node is saved (Atomic write for State + Edge)
        self.storage.insert(&node)?;

        Ok(ExecutionResult::Write {
            affected_nodes: 2,
            message: format!(
                "Message {msg_id} inserted and linked to Thread {}.",
                msg.thread_id
            ),
            node_id: Some(msg_id),
            degraded: node.get_field(FIELD_EMBED_STATUS).is_some(),
        })
    }

    /// Embeds a chat message directly via the LLM (graceful degradation on failure).
    #[cfg(feature = "remote-inference")]
    fn auto_embed_message(&self, node: &mut UnifiedNode, content: &str, node_id: u128) {
        if !content.trim().is_empty() {
            let provider = crate::llm::get_embedding_provider();
            let provider_is_synthetic = provider.is_synthetic();
            match provider.embed(content) {
                Ok(vec) => {
                    if provider_is_synthetic {
                        // FIND-710: one policy for both write paths — a synthetic
                        // vector would pollute the index with false neighbours, so
                        // it is DROPPED (as `auto_embed_insert` does) and the record
                        // says why. The previous divergence (keep + mark) gave the
                        // same event two different answers depending on the syntax.
                        tracing::warn!(
                            "Auto-embedding for InsertMessage {node_id} produced a synthetic \
                             vector (local ONNX session unavailable): the message is stored \
                             WITHOUT a vector ({FIELD_EMBED_STATUS}={EMBED_STATUS_SYNTHETIC}) — \
                             a synthetic vector would pollute the index with false neighbours"
                        );
                        Self::mark_embed_status(node, EMBED_STATUS_SYNTHETIC);
                    } else {
                        node.vector = VectorRepresentations::Full(vec);
                        node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        "Auto-embedding failed for InsertMessage {node_id}: {e} — the message is \
                         stored WITHOUT a vector ({FIELD_EMBED_STATUS} is set)"
                    );
                    Self::mark_embed_status(node, EMBED_STATUS_FAILED);
                }
            }
        }
    }

    /// Without `remote-inference` there is no provider: insert the message without a vector.
    #[cfg(not(feature = "remote-inference"))]
    fn auto_embed_message(&self, node: &mut UnifiedNode, content: &str, _node_id: u128) {
        if !content.trim().is_empty() {
            Self::mark_embed_status(node, EMBED_STATUS_UNAVAILABLE);
        }
    }

    /// Evaluates the Logical Plan over the underlying storage engine.
    ///
    /// FIND-561: the result set is capped by measurement (see
    /// `crate::physical_plan::MATERIALIZATION_CAP_BYTES`); the injectable
    /// form is `execute_plan_with_cap` (tests prove the wiring).
    #[tracing::instrument(skip(self), err)]
    pub fn execute_plan(&self, plan: LogicalPlan) -> Result<Vec<UnifiedNode>> {
        self.execute_plan_with_cap(plan, crate::physical_plan::MATERIALIZATION_CAP_BYTES)
    }

    /// [`Self::execute_plan`] with an explicit result ceiling.
    fn execute_plan_with_cap(
        &self,
        mut plan: LogicalPlan,
        result_cap: usize,
    ) -> Result<Vec<UnifiedNode>> {
        use crate::governor::ResourceGovernor;

        let governor = ResourceGovernor::new(2 * GIB, 50); // 2GB Soft Limit, 50ms timeout
                                                           // FIND-569: `WITH TEMPERATURE` only ever caps `Traverse.max_depth`, and
                                                           // `Traverse` has no physical operator — so for every plan this executor
                                                           // can run the clause is a no-op. Say it (at debug level: it is not an
                                                           // error) instead of letting the user believe the query was narrowed.
                                                           // Keyed on the PLAN, not on `applied`: a `SIGUE` clause makes `applied`
                                                           // true while the compiled plan still ignores the cap.
        let temperature_applied = governor.apply_temperature_limits(&mut plan);
        if plan.temperature > 0.0 {
            tracing::debug!(
                op = "iql_temperature",
                temperature = plan.temperature,
                temperature_applied,
                "WITH TEMPERATURE has no effect on this plan: no physical Traverse operator consumes it (FIND-569)"
            );
        }

        // OLD-21: derive the admission budget from the semantic cost estimator
        // instead of a fixed 1MB heuristic. The plan is estimated AFTER
        // temperature limits are applied so hot systems are accounted correctly.
        let estimated_mem_cost = governor
            .estimate_plan_cost(self.storage, &plan)
            .estimated_bytes;
        governor.request_allocation(estimated_mem_cost)?;
        // FIND-555: the reservation is global, so it must be returned on
        // EVERY exit path — the guard does it on drop, including the `?`
        // early returns below.
        let _reservation = AllocationGuard {
            governor: &governor,
            bytes: estimated_mem_cost,
        };

        // Intercept Conflict# entity scans (governance framework was archived 2024-06)
        for op in &plan.operators {
            if let LogicalOperator::Scan { entity } = op {
                if entity.starts_with("Conflict#") {
                    return Err(Error::Iql(ChainedError::msg(
                        "Conflict# entity scans are not supported (governance framework archived 2024-06).",
                    )));
                }
            }
        }

        // Compile logical plan into dynamic physical Volcano plan using Cost-Based Optimizer
        let mut physical_op = crate::planner::optimize_and_compile(&plan, self.storage)?;

        let mut results = Vec::new();
        // FIND-561: the result set is bounded by measurement, not by hope.
        let mut result_budget = ResultBudget::new(result_cap);
        // FIND-559: bookkeeping of the `ROLE` prune. The prune keeps its
        // fail-closed semantics (a record without `_owner_role` is discarded);
        // these counters only exist so the executor can explain an empty
        // result. Zero cost when the plan carries no `ROLE`.
        let (mut role_scanned, mut role_pruned, mut role_untagged) = (0usize, 0usize, 0usize);
        physical_op.open()?;

        while let Some(node) = physical_op.next()? {
            self.consume_io(1.0); // Track I/O units for Volcano step execution

            // Agented RBAC (Role-Based Access Control) Graph pruning
            if let Some(required_role) = &plan.enforce_role {
                role_scanned += 1;
                let owner_role = node.relational.get(crate::physical_plan::FIELD_OWNER_ROLE);
                let role_match = matches!(
                    owner_role,
                    Some(crate::node::FieldValue::String(node_role)) if node_role == required_role
                );
                if !role_match && required_role != "admin" {
                    // FIND-559: count what the prune discards (once per
                    // query, never once per record).
                    role_pruned += 1;
                    if owner_role.is_none() {
                        role_untagged += 1;
                    }
                    continue; // Prune branch (Sub-graph isolation enforced)
                }
            }

            result_budget.add(crate::physical_plan::resident_bytes(&node))?;
            results.push(node);
        }

        physical_op.close()?;

        // FIND-559: **one** notice per query, and only when the `ROLE` prune
        // ate every record the plan produced — the case that used to return
        // zero rows with no hint of why. Informative: it is not an `Error`
        // and it does not change the result. A plan that produced nothing
        // says nothing about the prune (that is the `AS OF` case, which runs
        // after the plan).
        if let Some(required_role) = &plan.enforce_role {
            if let Some(notice) =
                role_prune_notice(required_role, role_scanned, role_pruned, role_untagged)
            {
                tracing::warn!("{notice}");
            }
        }

        Ok(results)
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::BackendKind;
    use crate::config::Config;
    use crate::node::FieldValue;
    #[cfg(feature = "remote-inference")]
    use crate::query::InsertMessageStatement;
    use crate::query::{DeleteStatement, InsertStatement, RelateStatement, UpdateStatement};
    use std::collections::BTreeMap;
    use tempfile::tempdir;

    fn setup_storage() -> (StorageEngine, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("Failed to open StorageEngine");
        (storage, dir)
    }

    // ── Construction ──

    /// FIND-570: the synthetic aggregate-row id is reserved — the IQL write
    /// path must refuse to persist a real node carrying it, otherwise the read
    /// surface could not tell an aggregate row from a stored node.
    #[test]
    fn find570_insert_rejects_the_reserved_synthetic_id() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let query = format!(
            "INSERT NODE#{} TYPE Note {{ a: 1 }}",
            crate::physical_plan::SYNTHETIC_ROW_ID
        );
        match ex.execute_hybrid(&query).unwrap_err() {
            Error::Validation { field, reason } => {
                assert_eq!(field, "id");
                assert!(reason.contains("reserved"), "reason names the contract");
            }
            other => panic!("expected Validation for the reserved id, got {other:?}"),
        }
    }

    #[test]
    fn test_new_executor_defaults() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        assert_eq!(ex.certitude, CertitudeMode::Balanced);
        assert_eq!(ex.path_mode, SearchPathMode::Standard);
        assert_eq!(ex.io_consumed(), 0.0);
    }

    #[test]
    fn test_with_certitude() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Strict);
        assert_eq!(ex.certitude, CertitudeMode::Strict);
    }

    #[test]
    fn test_with_path_mode_changes_mode() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage).with_path_mode(SearchPathMode::Uncertain);
        assert_eq!(ex.path_mode, SearchPathMode::Uncertain);
    }

    // ── CertitudeMode ──

    #[test]
    fn test_certitude_io_multiplier() {
        assert_eq!(CertitudeMode::Fast.io_quota_multiplier(), 1.0);
        assert_eq!(CertitudeMode::Balanced.io_quota_multiplier(), 1.5);
        assert_eq!(CertitudeMode::Strict.io_quota_multiplier(), 3.0);
    }

    // ── I/O tracking ──

    #[test]
    fn test_io_consumed_starts_zero() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Fast);
        assert_eq!(ex.io_consumed(), 0.0);
    }

    #[test]
    fn test_consume_io_increases_budget() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Fast);
        ex.consume_io(5.0);
        assert_eq!(ex.io_consumed(), 5.0);
    }

    #[test]
    fn test_consume_io_accumulates() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Fast);
        ex.consume_io(1.0);
        ex.consume_io(2.0);
        assert_eq!(ex.io_consumed(), 3.0);
    }

    #[test]
    fn test_consume_io_applies_multiplier() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Strict);
        ex.consume_io(10.0);
        assert_eq!(ex.io_consumed(), 30.0); // 10 * 3.0
    }

    #[test]
    fn test_consume_io_fast_mode() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::with_certitude(&storage, CertitudeMode::Fast);
        ex.consume_io(7.0);
        assert_eq!(ex.io_consumed(), 7.0); // 7 * 1.0
    }

    // ── insert_node ──

    #[test]
    fn test_insert_node_stores_in_storage() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let node = UnifiedNode::new(42);
        ex.insert_node(&node).unwrap();
        let fetched = storage.get(42).unwrap().unwrap();
        assert_eq!(fetched.id, 42);
    }

    // ── execute_hybrid ──

    // FIND-1047 review: these two call `execute_hybrid` too — serialize them
    // with the count test below so their samples cannot leak into its
    // snapshot under libtest parallelism (nextest is process-per-test).
    #[test]
    #[serial_test::serial(metrics)]
    fn test_execute_hybrid_rejects_lisp() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("(match ...)").unwrap_err();
        assert!(matches!(err, Error::Iql(_)));
        assert!(err.to_string().contains("LISP"));
    }

    #[test]
    #[serial_test::serial(metrics)]
    fn test_execute_hybrid_parse_error() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("NOT_VALID_IQL").unwrap_err();
        assert!(matches!(err, Error::IqlParse { .. }));
    }

    /// FIND-1047: `execute_hybrid` is the single funnel (HTTP, MCP, embedded
    /// SDK) — each call publishes exactly one `QUERY_LATENCY` sample, on
    /// success and on parse error alike; the HTTP handler no longer
    /// double-records.
    #[cfg(feature = "prometheus")]
    #[test]
    #[serial_test::serial(metrics)]
    fn test_execute_hybrid_records_query_latency_once_per_call() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let hist = crate::metrics::QUERY_LATENCY
            .as_ref()
            .expect("histogram must be registered under the prometheus feature");
        let before = hist.get_sample_count();

        ex.execute_hybrid("FROM Doc")
            .expect("empty select executes");
        assert_eq!(
            hist.get_sample_count(),
            before + 1,
            "exactly one sample per successful call"
        );

        let _ = ex.execute_hybrid("NOT_VALID_IQL").unwrap_err();
        assert_eq!(
            hist.get_sample_count(),
            before + 2,
            "parse errors publish a sample too (the handler recorded them)"
        );
    }

    /// FIND-722: `parse_iql` is the single formatter — it returns exactly the
    /// positioned error `execute_hybrid` returns, so a binding's `parse()` and
    /// the execution path cannot diverge in message or position.
    ///
    /// A *soft* (`Err::Error`) failure collapses to the statement start: `alt`
    /// in `parse_statement` only propagates the last alternative's error, which
    /// starts at offset 0 — so `INSERT INTO` (known keyword, incomplete
    /// statement) reports (1, 1). Committed failures (`Failure`: `Verify`,
    /// `Fail`, `Eof`) keep their real position.
    #[test]
    fn parse_iql_matches_execute_hybrid_iql_error() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let query = "INSERT INTO";
        let from_parse = parse_iql(query).unwrap_err();
        let from_exec = ex.execute_hybrid(query).unwrap_err();
        match (from_parse, from_exec) {
            (
                Error::IqlParse {
                    msg: a,
                    line: la,
                    col: ca,
                },
                Error::IqlParse {
                    msg: b,
                    line: lb,
                    col: cb,
                },
            ) => {
                assert_eq!(a, b, "one formatter: same message on both paths");
                assert_eq!((la, ca), (lb, cb), "one formatter: same position");
                assert_eq!((la, ca), (1, 1), "1-based: statement start, never 0");
            }
            other => panic!("expected IqlParse on both paths, got {other:?}"),
        }
    }

    /// FIND-722: `line` counts real lines (1-based) and `col` is 1-based — a
    /// malformed clause on the second line is reported at line 2, column 1.
    #[test]
    fn parse_iql_reports_line_and_col_for_multiline_parse_error() {
        match parse_iql("FROM Doc\nLIMIT abc") {
            Err(Error::IqlParse { msg, line, col }) => {
                assert_eq!(
                    msg,
                    "malformed LIMIT/OFFSET clause: expected `LIMIT <n> [OFFSET <m>]`"
                );
                assert_eq!((line, col), (2, 1), "second line, first column");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    /// FIND-722: the position of a *structured* failure points at the rejected
    /// clause, 1-based (it used to be the 0-based index of that clause), and
    /// `col` counts characters — a multi-byte prefix must not shift it.
    #[test]
    fn iql_error_col_is_one_based_for_a_structured_failure() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        // Trailing input: `extra_stuff` starts at 1-based column 15.
        match ex.execute_hybrid("FROM Person p extra_stuff").unwrap_err() {
            Error::IqlParse { line, col, .. } => assert_eq!((line, col), (1, 15)),
            other => panic!("expected IqlParse, got {other:?}"),
        }
        // Multi-byte prefix (`José` is 5 bytes): characters say 35, bytes say 36.
        // This is the assert that keeps the column unit honest.
        match ex
            .execute_hybrid("FROM Doc p WHERE nombre == \"José\" extra_stuff")
            .unwrap_err()
        {
            Error::IqlParse { line, col, .. } => assert_eq!((line, col), (1, 35)),
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    /// FIND-528: el fallback del mensaje de parseo embebía el input crudo —
    /// una query de 1 MiB devolvía un error de ~1 MiB (amplificación de
    /// payload en la ruta de error). El mensaje queda acotado.
    #[test]
    fn test_parse_error_message_is_bounded_for_huge_input() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let huge = "x".repeat(1 << 20);
        let err = ex.execute_hybrid(&huge).unwrap_err();
        match err {
            Error::IqlParse { msg, .. } => assert!(
                msg.len() <= 256,
                "error message must be bounded, got {} bytes",
                msg.len()
            ),
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    /// FIND-528 (pre-mortem del plan): el truncado es char-boundary safe —
    /// input multi-byte (tildes/emoji) cerca del punto de error no panics.
    #[test]
    fn test_parse_error_message_truncation_is_utf8_safe() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let unicode = format!("SELECT * FROM {}", "é🚀".repeat(500));
        let err = ex.execute_hybrid(&unicode).unwrap_err();
        match err {
            Error::IqlParse { msg, .. } => assert!(
                msg.len() <= 1024,
                "error message must be bounded, got {} bytes",
                msg.len()
            ),
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    // ── execute_hybrid: AS OF / valid-time (SCH-03) ──

    /// Node shaped like a time-scoped record: `type` + optional validity
    /// window fields (the exact reserved names the record write path uses).
    fn insert_validity_node(
        storage: &StorageEngine,
        id: u128,
        node_type: &str,
        valid_at_ms: Option<u64>,
        invalid_at_ms: Option<u64>,
    ) {
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String(node_type.to_string()));
        if let Some(valid) = valid_at_ms {
            node.set_field(
                crate::node::memory_schema::FIELD_VALID_AT_MS,
                FieldValue::Int(valid as i64),
            );
        }
        if let Some(invalid) = invalid_at_ms {
            node.set_field(
                crate::node::memory_schema::FIELD_INVALID_AT_MS,
                FieldValue::Int(invalid as i64),
            );
        }
        storage.insert(&node).expect("insert validity node");
    }

    fn read_ids(ex: &Executor<'_>, query: &str) -> Vec<u128> {
        match ex.execute_hybrid(query).expect("execute") {
            ExecutionResult::Read(nodes) => {
                let mut ids: Vec<u128> = nodes.iter().map(|n| n.id).collect();
                ids.sort_unstable();
                ids
            }
            other => panic!("expected Read, got {other:?}"),
        }
    }

    #[test]
    fn as_of_filters_nodes_by_valid_window_with_known_t() {
        let (storage, _dir) = setup_storage();
        insert_validity_node(&storage, 1, "Doc", Some(1000), Some(2000)); // [1000, 2000)
        insert_validity_node(&storage, 2, "Doc", Some(3000), None); // [3000, ∞)
        let ex = Executor::new(&storage);

        // Default (no AS OF) returns everything — zero breaking change.
        assert_eq!(read_ids(&ex, "FROM Doc"), vec![1, 2]);
        // Closed-open window: T < start excluded, T == start included,
        // T == end excluded, open end included.
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 999"), Vec::<u128>::new());
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 1000"), vec![1]);
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 1999"), vec![1]);
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 2000"), Vec::<u128>::new());
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 3000"), vec![2]);
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 999999"), vec![2]);
    }

    #[test]
    fn as_of_after_where_also_applies_and_includes_unscoped_nodes() {
        let (storage, _dir) = setup_storage();
        insert_validity_node(&storage, 1, "Doc", Some(1000), Some(2000));
        // Plain graph node: no validity metadata → not time-scoped, always passes.
        let mut plain = UnifiedNode::new(9);
        plain.set_field("type", FieldValue::String("Doc".to_string()));
        storage.insert(&plain).expect("insert plain node");
        let ex = Executor::new(&storage);

        assert_eq!(read_ids(&ex, "FROM Doc AS OF 1500"), vec![1, 9]);
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 2500"), vec![9]);
        // Late position (after WHERE) parses too.
        assert_eq!(
            read_ids(&ex, r#"FROM Doc WHERE type = "Doc" AS OF 1500"#),
            vec![1, 9]
        );
    }

    #[test]
    fn select_as_of_filters_namespace_scan_records() {
        let (storage, _dir) = setup_storage();
        // v1 memory-shaped node: no `__vanta_valid_at_ms`, created_at fallback.
        let mut v1 = UnifiedNode::new(7);
        v1.set_field(
            crate::node::memory_schema::FIELD_NAMESPACE,
            FieldValue::String("Ns".to_string()),
        );
        v1.set_field(
            crate::node::memory_schema::FIELD_CREATED_AT_MS,
            FieldValue::Int(500),
        );
        storage.insert(&v1).expect("insert v1 node");
        insert_validity_node(&storage, 8, "Other", Some(100), Some(200));
        let ex = Executor::new(&storage);

        // v1 normalization: valid := created_at (ADR §D7) — AS OF 499 excludes,
        // AS OF 500 includes (inclusive start).
        assert_eq!(
            read_ids(&ex, "SELECT * FROM Ns AS OF 499"),
            Vec::<u128>::new()
        );
        assert_eq!(read_ids(&ex, "SELECT * FROM Ns AS OF 500"), vec![7]);
        assert_eq!(read_ids(&ex, "SELECT * FROM Ns"), vec![7]);
    }

    // ── FIND-1133: memory-record view filters ───────────────────────────

    /// Node shaped like a memory record (`record_from_node` requires the
    /// namespace/key/payload/created/updated/version fields). `v2` writes
    /// `FIELD_VALID_AT_MS`; a v1 record omits it (on read, confidence
    /// normalizes to `D_a` and valid_at falls back to created_at).
    #[allow(clippy::too_many_arguments)] // one flat fixture, documented per field
    fn insert_memory_node(
        storage: &StorageEngine,
        id: u128,
        node_type: &str,
        v2: bool,
        valid_at_ms: u64,
        invalid_at_ms: Option<u64>,
        confidence: f32,
        quarantined: bool,
        superseded_by: Option<&str>,
    ) {
        use crate::node::memory_schema as ser;
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String(node_type.to_string()));
        node.set_field(ser::FIELD_NAMESPACE, FieldValue::String("Ns".into()));
        node.set_field(ser::FIELD_KEY, FieldValue::String(format!("k{id}")));
        node.set_field(ser::FIELD_PAYLOAD, FieldValue::String("payload".into()));
        node.set_field(ser::FIELD_CREATED_AT_MS, FieldValue::Int(1000));
        node.set_field(ser::FIELD_UPDATED_AT_MS, FieldValue::Int(1000));
        node.set_field(ser::FIELD_VERSION, FieldValue::Int(1));
        if v2 {
            node.set_field(ser::FIELD_VALID_AT_MS, FieldValue::Int(valid_at_ms as i64));
        }
        if let Some(invalid) = invalid_at_ms {
            node.set_field(ser::FIELD_INVALID_AT_MS, FieldValue::Int(invalid as i64));
        }
        if quarantined {
            node.set_field(ser::FIELD_QUARANTINED_AT_MS, FieldValue::Int(1));
        }
        if let Some(by) = superseded_by {
            node.set_field(ser::FIELD_SUPERSEDED_BY, FieldValue::String(by.to_string()));
        }
        node.confidence_score = confidence;
        storage.insert(&node).expect("insert memory node");
    }

    /// `MIN CONFIDENCE` is a per-request floor: it never replaces the fixed
    /// `0.4` `SemanticSummary` interception, which runs first and warns.
    #[test]
    fn memory_filters_min_confidence_does_not_replace_the_summary_interception() {
        let (storage, _dir) = setup_storage();
        insert_memory_node(
            &storage,
            1,
            "SemanticSummary",
            true,
            1000,
            None,
            0.1,
            false,
            None,
        );
        insert_memory_node(&storage, 2, "Doc", true, 1000, None, 0.1, false, None);
        let ex = Executor::new(&storage);

        // 0.1 >= 0.05, so the floor alone would keep both …
        assert_eq!(
            read_ids(&ex, "FROM SemanticSummary MIN CONFIDENCE 0.05"),
            Vec::<u128>::new(),
            "the summary interception keeps its own policy"
        );
        assert_eq!(read_ids(&ex, "FROM Doc MIN CONFIDENCE 0.05"), vec![2]);
        // … and the floor does narrow real records.
        assert_eq!(
            read_ids(&ex, "FROM Doc MIN CONFIDENCE 0.5"),
            Vec::<u128>::new()
        );
    }

    /// The filter reads the SDK's own normalization: a v1 record has no
    /// `FIELD_VALID_AT_MS`, so its confidence is `D_a` = 1.0 (the legacy
    /// header value is ignored). A field-level re-implementation would read
    /// `confidence_score` and wrongly drop it.
    #[test]
    fn memory_filters_read_v1_confidence_like_the_sdk() {
        let (storage, _dir) = setup_storage();
        insert_memory_node(&storage, 1, "Ns", false, 1000, None, 0.1, false, None);
        let ex = Executor::new(&storage);
        assert_eq!(read_ids(&ex, "FROM Ns MIN CONFIDENCE 0.9"), vec![1]);
    }

    /// `VALID FROM a TO b` is the half-open **overlap** (never containment),
    /// and a v1 record falls back to `created_at` as its validity start.
    #[test]
    fn memory_filters_valid_window_is_overlap_and_uses_created_at_for_v1() {
        let (storage, _dir) = setup_storage();
        insert_memory_node(&storage, 1, "Ns", true, 1000, Some(2000), 1.0, false, None);
        insert_memory_node(&storage, 2, "Ns", false, 1000, None, 1.0, false, None);
        let ex = Executor::new(&storage);

        // A window inside the record matches (overlap, not containment).
        assert_eq!(read_ids(&ex, "FROM Ns VALID FROM 1500 TO 1600"), vec![1, 2]);
        // A window that only touches the end still overlaps (half-open).
        assert_eq!(read_ids(&ex, "FROM Ns VALID FROM 1999 TO 2000"), vec![1, 2]);
        // Past the end: node 1 is out, node 2 (open-ended) stays.
        assert_eq!(read_ids(&ex, "FROM Ns VALID FROM 2001 TO 3000"), vec![2]);
        // v1 valid_at is created_at (1000), not epoch.
        assert_eq!(
            read_ids(&ex, "FROM Ns VALID FROM 500 TO 900"),
            Vec::<u128>::new()
        );
    }

    /// The two boolean views: `HIDE`/`KEEP` map to the SDK values, including
    /// the `invalid_at <= now` arm of `exclude_superseded` (pinned separately
    /// from the supersession link) .
    #[test]
    fn memory_filters_quarantine_and_supersession_views() {
        let (storage, _dir) = setup_storage();
        insert_memory_node(&storage, 1, "Ns", true, 1000, None, 1.0, false, None);
        insert_memory_node(&storage, 2, "Ns", true, 1000, None, 1.0, true, None);
        insert_memory_node(
            &storage,
            3,
            "Ns",
            true,
            1000,
            Some(1500),
            1.0,
            false,
            Some("k1"),
        );
        // Ended window WITHOUT a supersession link (soft forget) …
        insert_memory_node(&storage, 4, "Ns", true, 1000, Some(1500), 1.0, false, None);
        // … and an open-ended future window (must not be dropped).
        insert_memory_node(
            &storage,
            5,
            "Ns",
            true,
            1000,
            Some(4_000_000_000_000),
            1.0,
            false,
            None,
        );
        let ex = Executor::new(&storage);

        // Default: no filter (the IQL default is unchanged).
        assert_eq!(read_ids(&ex, "FROM Ns"), vec![1, 2, 3, 4, 5]);
        // HIDE QUARANTINED = the SDK default (`include_quarantined: false`).
        assert_eq!(read_ids(&ex, "FROM Ns HIDE QUARANTINED"), vec![1, 3, 4, 5]);
        // HIDE SUPERSEDED: 3 is superseded AND ended, 4 is only ended, 5 is
        // neither (its window end is in the future).
        assert_eq!(read_ids(&ex, "FROM Ns HIDE SUPERSEDED"), vec![1, 2, 5]);
        // KEEP SUPERSEDED = the SDK default (`exclude_superseded: false`).
        assert_eq!(
            read_ids(&ex, "FROM Ns KEEP SUPERSEDED"),
            vec![1, 2, 3, 4, 5]
        );
    }

    /// A node that is not a memory record carries no memory lifecycle state:
    /// every filter passes it (the same rule `AS OF` documents).
    #[test]
    fn memory_filters_pass_plain_graph_nodes() {
        let (storage, _dir) = setup_storage();
        let mut plain = UnifiedNode::new(9);
        plain.set_field("type", FieldValue::String("Ns".into()));
        storage.insert(&plain).expect("insert plain node");
        let ex = Executor::new(&storage);
        assert_eq!(
            read_ids(
                &ex,
                "FROM Ns VALID FROM 1 TO 2 MIN CONFIDENCE 1 HIDE QUARANTINED HIDE SUPERSEDED"
            ),
            vec![9]
        );
    }

    /// The projection must not silently disable the filters (FIND-552 class):
    /// the fields they read survive `PhysicalProject`.
    #[test]
    fn memory_filters_still_apply_when_the_query_projects_fields() {
        let (storage, _dir) = setup_storage();
        insert_memory_node(&storage, 1, "Ns", true, 1000, None, 0.9, false, None);
        insert_memory_node(&storage, 2, "Ns", true, 1000, None, 0.9, true, None);
        insert_memory_node(&storage, 3, "Ns", true, 1000, None, 0.1, false, None);
        insert_memory_node(&storage, 4, "Ns", true, 5000, None, 0.9, false, None);
        let ex = Executor::new(&storage);

        assert_eq!(
            read_ids(&ex, "FROM Ns FETCH text HIDE QUARANTINED"),
            vec![1, 3, 4],
            "the record marker + quarantine stamp must survive the projection"
        );
        assert_eq!(
            read_ids(&ex, "FROM Ns FETCH text MIN CONFIDENCE 0.5"),
            vec![1, 2, 4],
            "the confidence normalization must survive the projection"
        );
        assert_eq!(
            read_ids(&ex, "FROM Ns FETCH text VALID FROM 999 TO 1001"),
            vec![1, 2, 3],
            "the validity window must survive the projection"
        );
    }

    // ── execute_hybrid: FIND-552 — la proyeccion no puede anular los
    // post-filtros (valid-time, confianza, ROLE) ─────────────────────────

    /// FIND-552: `AS OF` debe filtrar aunque la query proyecte campos
    /// (`FETCH`). La proyeccion borraba `__vanta_valid_at_ms` /
    /// `__vanta_created_at_ms` y el predicado temporal se degradaba a
    /// "siempre valido" para todas las filas.
    #[test]
    fn as_of_still_filters_when_the_query_projects_fields() {
        let (storage, _dir) = setup_storage();
        insert_validity_node(&storage, 1, "Doc", Some(1000), Some(2000));
        insert_validity_node(&storage, 2, "Doc", Some(3000), None);
        // Nodo sin metadatos de validez: no esta acotado en el tiempo ⇒
        // siempre pasa (no se inventa la semantica de un nodo legacy).
        let mut unscoped = UnifiedNode::new(9);
        unscoped.set_field("type", FieldValue::String("Doc".to_string()));
        unscoped.set_field("name", FieldValue::String("legacy".to_string()));
        storage.insert(&unscoped).expect("insert unscoped node");
        let ex = Executor::new(&storage);

        // Control: sin proyeccion el filtro temporal ya funciona.
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 1000"), vec![1, 9]);
        // Con proyeccion: el filtro temporal debe seguir aplicando.
        assert_eq!(read_ids(&ex, "FROM Doc AS OF 1000 FETCH name"), vec![1, 9]);
    }

    /// FIND-552: el filtro arqueologico de confianza (`SemanticSummary` con
    /// `confidence_score < 0.4`) debe seguir aplicando con proyeccion: la
    /// proyeccion borraba `type` y el filtro dejasaba de detectar nada.
    #[test]
    fn low_confidence_summaries_are_filtered_when_the_query_projects_fields() {
        let (storage, _dir) = setup_storage();
        let mut summary = UnifiedNode::new(1);
        summary.set_field("type", FieldValue::String("SemanticSummary".to_string()));
        summary.set_field("name", FieldValue::String("resumen".to_string()));
        summary.confidence_score = 0.1;
        storage
            .insert(&summary)
            .expect("insert low-confidence summary");

        let mut healthy = UnifiedNode::new(2);
        healthy.set_field("type", FieldValue::String("Doc".to_string()));
        healthy.set_field("name", FieldValue::String("doc".to_string()));
        storage.insert(&healthy).expect("insert healthy doc");

        let ex = Executor::new(&storage);

        // Control: sin proyeccion el resumen de baja confianza ya se descarta.
        assert_eq!(read_ids(&ex, "FROM SemanticSummary"), Vec::<u128>::new());
        // Con proyeccion: debe seguir descartandose.
        assert_eq!(
            read_ids(&ex, "FROM SemanticSummary FETCH name"),
            Vec::<u128>::new()
        );
        // Y el nodo sano no se ve afectado por la proyeccion.
        assert_eq!(read_ids(&ex, "FROM Doc FETCH name"), vec![2]);
    }

    // ── FIND-1134: SELECT y QUERY comparten UN pipeline post-plan ────────

    /// FIND-1134: `SELECT` y `QUERY` comparten un pipeline post-plan. Antes,
    /// `SELECT` se saltaba la intercepción arqueológica que `FROM`/`MATCH` sí
    /// aplicaban: el mismo summary almacenado se ocultaba o se devolvía según
    /// el spelling de la query.
    #[test]
    fn select_and_query_apply_the_same_low_confidence_summary_filter() {
        let (storage, _dir) = setup_storage();
        for (id, confidence) in [(1u128, 0.1f32), (2, 0.9)] {
            let mut summary = UnifiedNode::new(id);
            summary.set_field("type", FieldValue::String("SemanticSummary".to_string()));
            summary.confidence_score = confidence;
            storage.insert(&summary).expect("insert summary");
        }
        let ex = Executor::new(&storage);

        assert_eq!(
            read_ids(&ex, "FROM SemanticSummary"),
            vec![2],
            "control: QUERY ya intercepta el summary de baja confianza"
        );
        assert_eq!(
            read_ids(&ex, "SELECT * FROM SemanticSummary"),
            vec![2],
            "SELECT aplica el mismo pipeline que QUERY"
        );
        // La proyección conserva la metadata de sistema que el filtro lee
        // (FIND-552), así que el path nuevo también filtra con proyección.
        assert_eq!(
            read_ids(&ex, "SELECT name FROM SemanticSummary"),
            vec![2],
            "the projection must not hide `type` from the shared filter"
        );
    }

    /// FIND-1134: la intercepción por confianza corre ANTES del filtro de
    /// valid-time (el orden que `QUERY` siempre tuvo). Único observable del
    /// orden: el warning de intercepción. Un summary que además está fuera de
    /// su ventana `AS OF` se reporta, no se descarta en silencio.
    #[test]
    fn confidence_interception_runs_before_the_valid_time_filter() {
        let (storage, _dir) = setup_storage();
        let mut summary = UnifiedNode::new(1);
        summary.set_field("type", FieldValue::String("SemanticSummary".to_string()));
        summary.set_field(
            crate::node::memory_schema::FIELD_VALID_AT_MS,
            FieldValue::Int(1000),
        );
        summary.set_field(
            crate::node::memory_schema::FIELD_INVALID_AT_MS,
            FieldValue::Int(2000),
        );
        summary.confidence_score = 0.1;
        storage.insert(&summary).expect("insert summary");

        let ex = Executor::new(&storage);
        let warnings = capture_warnings(|| {
            // Fuera de ventana Y de baja confianza: ambos filtros lo
            // descartan, pero solo el de confianza explica por qué.
            assert_eq!(
                read_ids(&ex, "SELECT * FROM SemanticSummary AS OF 500"),
                Vec::<u128>::new()
            );
        });
        assert!(
            warnings.contains("Low-confidence summary"),
            "confidence must run first, or AS OF drops the row silently: {warnings}"
        );
    }

    /// FIND-1134: los agregados se calculan sobre lo escaneado y su fila
    /// sintética NUNCA la intercepta el filtro de confianza: es output de
    /// query, no un summary almacenado (un `GROUP BY type` puede producir
    /// `type = "SemanticSummary"`).
    #[test]
    fn aggregate_output_is_not_intercepted_by_the_confidence_filter() {
        let (storage, _dir) = setup_storage();
        for (id, confidence) in [(1u128, 0.1f32), (2, 0.9)] {
            let mut summary = UnifiedNode::new(id);
            summary.set_field("type", FieldValue::String("SemanticSummary".to_string()));
            summary.confidence_score = confidence;
            storage.insert(&summary).expect("insert summary");
        }
        let ex = Executor::new(&storage);

        // COUNT(*) cuenta lo escaneado, no lo que la intercepción esconde.
        let rows = read_rows(&ex, "SELECT COUNT(*) FROM SemanticSummary");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));

        // La fila del grupo "SemanticSummary" es output, no un summary.
        let rows = read_rows(&ex, "SELECT COUNT(*) FROM SemanticSummary GROUP BY type");
        assert_eq!(rows.len(), 1, "aggregate group row must survive");
        assert_eq!(
            rows[0].relational.get("type"),
            Some(&FieldValue::String("SemanticSummary".into()))
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));

        // Guard directo: ni con confianza bajo el umbral se intercepta.
        let mut synthetic = UnifiedNode::new(crate::physical_plan::SYNTHETIC_ROW_ID);
        synthetic.set_field("type", FieldValue::String("SemanticSummary".to_string()));
        synthetic.confidence_score = 0.1;
        assert_eq!(
            Executor::filter_low_confidence_summaries(vec![synthetic]).len(),
            1,
            "a synthetic aggregate row is never a stored summary"
        );
    }

    /// FIND-552 / FIND-559: la poda por `ROLE` lee `_owner_role`, que la
    /// proyeccion tambien borraba ⇒ con proyeccion `ROLE` devolvia 0 filas.
    #[test]
    fn role_prune_still_applies_when_the_query_projects_fields() {
        let (storage, _dir) = setup_storage();
        let mut editor = UnifiedNode::new(1);
        editor.set_field("type", FieldValue::String("Doc".to_string()));
        editor.set_field("name", FieldValue::String("a".to_string()));
        editor.set_field("_owner_role", FieldValue::String("editor".to_string()));
        storage.insert(&editor).expect("insert editor node");

        let mut viewer = UnifiedNode::new(2);
        viewer.set_field("type", FieldValue::String("Doc".to_string()));
        viewer.set_field("name", FieldValue::String("b".to_string()));
        viewer.set_field("_owner_role", FieldValue::String("viewer".to_string()));
        storage.insert(&viewer).expect("insert viewer node");

        let ex = Executor::new(&storage);

        // Control: sin proyeccion la poda por rol deja solo al editor.
        assert_eq!(read_ids(&ex, r#"FROM Doc ROLE "editor""#), vec![1]);
        // Con proyeccion: la poda debe seguir aplicando.
        assert_eq!(
            read_ids(&ex, r#"FROM Doc FETCH name ROLE "editor""#),
            vec![1]
        );
    }

    // ── FIND-559: la poda de `ROLE` es fail-closed, pero avisa ──

    /// Captures the WARN-level tracing output produced by `f`.
    ///
    /// The `ROLE` prune reports through `tracing::warn!` (informative: never
    /// an `Error`, never a change of the result), so the notice is only
    /// observable in the log.
    fn capture_warnings<F: FnOnce()>(f: F) -> String {
        use std::io::Write;
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

        impl Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0
                    .lock()
                    .expect("capture buffer")
                    .extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CaptureWriter {
            type Writer = CaptureWriter;
            fn make_writer(&'a self) -> Self::Writer {
                self.clone()
            }
        }

        let sink = CaptureWriter::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(sink.clone())
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let bytes = sink.0.lock().expect("capture buffer").clone();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// FIND-559: a record without `_owner_role` is **pruned** (fail-closed) —
    /// the owner's decision of 2026-10-21 keeps that semantics. What changes
    /// is only the silence around it, never the rows.
    #[test]
    fn role_prune_keeps_the_fail_closed_result() {
        let (storage, _dir) = setup_storage();
        let mut tagged = UnifiedNode::new(1);
        tagged.set_field("type", FieldValue::String("Doc".to_string()));
        tagged.set_field("_owner_role", FieldValue::String("user".to_string()));
        storage.insert(&tagged).expect("insert tagged node");

        let mut untagged = UnifiedNode::new(2);
        untagged.set_field("type", FieldValue::String("Doc".to_string()));
        storage.insert(&untagged).expect("insert untagged node");

        let ex = Executor::new(&storage);

        // The tagged record is visible; the untagged one is pruned.
        assert_eq!(read_ids(&ex, r#"FROM Doc ROLE "user""#), vec![1]);
    }

    /// FIND-559: when the `ROLE` prune eats **every** scanned record the
    /// executor says so — once per query, with the counts and the field that
    /// is missing. Without the notice, `ROLE "user"` over an untagged
    /// database returned zero rows with no hint of why.
    #[test]
    fn role_prune_warns_once_when_it_prunes_every_scanned_record() {
        let (storage, _dir) = setup_storage();
        for id in 1..=3u128 {
            let mut node = UnifiedNode::new(id);
            node.set_field("type", FieldValue::String("Doc".to_string()));
            storage.insert(&node).expect("insert untagged node");
        }

        let ex = Executor::new(&storage);
        let warnings = capture_warnings(|| {
            let ids = read_ids(&ex, r#"FROM Doc ROLE "user""#);
            assert!(ids.is_empty(), "the fail-closed prune still holds");
        });

        assert!(
            warnings.contains("_owner_role"),
            "the notice must name the missing field: {warnings}"
        );
        assert!(
            warnings.contains("pruned 3 of 3"),
            "the notice must carry the counts: {warnings}"
        );
        assert_eq!(
            warnings.matches("pruned").count(),
            1,
            "the notice is emitted once per query, not once per record: {warnings}"
        );
    }

    /// FIND-559: a **partial** prune is ordinary filtering, not a diagnostic —
    /// no notice.
    #[test]
    fn role_prune_does_not_warn_when_it_prunes_only_part_of_the_records() {
        let (storage, _dir) = setup_storage();
        let mut tagged = UnifiedNode::new(1);
        tagged.set_field("type", FieldValue::String("Doc".to_string()));
        tagged.set_field("_owner_role", FieldValue::String("user".to_string()));
        storage.insert(&tagged).expect("insert tagged node");

        let mut untagged = UnifiedNode::new(2);
        untagged.set_field("type", FieldValue::String("Doc".to_string()));
        storage.insert(&untagged).expect("insert untagged node");

        let ex = Executor::new(&storage);
        let warnings = capture_warnings(|| {
            let ids = read_ids(&ex, r#"FROM Doc ROLE "user""#);
            assert_eq!(ids, vec![1]);
        });

        assert!(
            !warnings.contains("_owner_role"),
            "a partial prune is not a diagnostic: {warnings}"
        );
    }

    /// FIND-559: a query **without** `ROLE` never prunes ⇒ no notice (and no
    /// overhead on that path).
    #[test]
    fn role_prune_does_not_warn_without_a_role_clause() {
        let (storage, _dir) = setup_storage();
        let mut node = UnifiedNode::new(1);
        node.set_field("type", FieldValue::String("Doc".to_string()));
        storage.insert(&node).expect("insert untagged node");

        let ex = Executor::new(&storage);
        let warnings = capture_warnings(|| {
            let ids = read_ids(&ex, "FROM Doc");
            assert_eq!(ids, vec![1]);
        });

        assert!(
            !warnings.contains("_owner_role"),
            "no ROLE clause ⇒ no prune ⇒ no notice: {warnings}"
        );
    }

    /// FIND-559: the notice policy itself — the notice exists **only** when
    /// the prune ate 100 % of the records the plan produced.
    ///
    /// `scanned == 0` is the case where the plan produced nothing (an empty
    /// scan, a `WHERE` that matched nothing): there is nothing to say about
    /// the `ROLE` prune, and it is a different case from the `AS OF` filter
    /// emptying the result (that one runs *after* the plan).
    #[test]
    fn role_prune_notice_policy() {
        // 100 % pruned ⇒ notice.
        let notice = super::role_prune_notice("user", 3, 3, 3)
            .expect("a prune that ate everything must be reported");
        assert!(notice.contains("_owner_role"), "notice: {notice}");
        // Partial prune ⇒ no notice.
        assert!(
            super::role_prune_notice("user", 3, 1, 1).is_none(),
            "a partial prune is not a diagnostic"
        );
        // Nothing scanned ⇒ no notice.
        assert!(
            super::role_prune_notice("user", 0, 0, 0).is_none(),
            "an empty plan says nothing about the prune"
        );
    }

    /// FIND-552 invariant: a query **without** projection is untouched by the
    /// allowlist — it returns every field, exactly as before the fix.
    #[test]
    fn query_without_projection_still_returns_every_field() {
        let (storage, _dir) = setup_storage();
        let mut node = UnifiedNode::new(1);
        node.set_field("type", FieldValue::String("Doc".to_string()));
        node.set_field("name", FieldValue::String("n".to_string()));
        node.set_field("secret", FieldValue::String("s".to_string()));
        storage.insert(&node).expect("insert node");
        let ex = Executor::new(&storage);

        let rows = match ex.execute_hybrid("FROM Doc").expect("execute") {
            ExecutionResult::Read(rows) => rows,
            other => panic!("expected Read, got {other:?}"),
        };
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0].relational.contains_key("secret"),
            "no projection ⇒ no field is dropped"
        );
        assert!(rows[0].relational.contains_key("name"));
    }

    /// SCH-03 review Optional-2: a duplicated `AS OF` is rejected at parse
    /// time with a stable message and a position pointing at the duplicate.
    #[test]
    fn test_duplicate_as_of_reports_clear_message() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("FROM Doc AS OF 1 AS OF 2").unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(msg, "AS OF specified more than once");
                assert_eq!(line, 1);
                assert_eq!(col, 18, "1-based: points at the duplicate clause");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    /// WIRE-12: malformed pagination clauses get a stable message and the
    /// reported position points at the offending clause.
    #[test]
    fn test_malformed_pagination_reports_clear_message() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("FROM Doc LIMIT abc").unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(
                    msg,
                    "malformed LIMIT/OFFSET clause: expected `LIMIT <n> [OFFSET <m>]`"
                );
                assert_eq!(line, 1);
                assert_eq!(col, 10, "1-based: points at the malformed clause");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
        // Reversed order is rejected with the same stable message.
        let err = ex.execute_hybrid("FROM Doc OFFSET 2 LIMIT 5").unwrap_err();
        assert!(matches!(err, Error::IqlParse { .. }));
    }

    /// WIRE-12: a clause after the pagination keywords is rejected at parse
    /// time instead of silently returning a page without it (FIND-312 class).
    #[test]
    fn pagination_rejects_trailing_clause_instead_of_silently_dropping_it() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        let err = ex
            .execute_hybrid("FROM Doc LIMIT 5 WHERE n > 1")
            .unwrap_err();
        assert!(matches!(err, Error::IqlParse { .. }));
    }

    // ── execute_hybrid: LIMIT / OFFSET pagination (WIRE-12) ──

    /// Node shaped like a rankable graph record: `type` + integer field `n`.
    fn insert_ranked_node(storage: &StorageEngine, id: u128, n: i64) {
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String("Doc".to_string()));
        node.set_field("n", FieldValue::Int(n));
        storage.insert(&node).expect("insert ranked node");
    }

    fn insert_five_ranked_nodes(storage: &StorageEngine) {
        for id in 1..=5u128 {
            insert_ranked_node(storage, id, id as i64);
        }
    }

    #[test]
    fn limit_caps_scan_results() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        // Scan order is backend-defined; the cap is what LIMIT guarantees.
        assert_eq!(read_ids(&ex, "FROM Doc LIMIT 2").len(), 2);
        assert_eq!(read_ids(&ex, "FROM Doc").len(), 5, "control: no cap");
    }

    #[test]
    fn offset_skips_leading_rows() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        assert_eq!(read_ids(&ex, "FROM Doc OFFSET 2").len(), 3);
        assert_eq!(read_ids(&ex, "FROM Doc OFFSET 10"), Vec::<u128>::new());
    }

    #[test]
    fn limit_offset_composes_skip_then_take() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        // RANK BY makes the order deterministic: [1,2,3,4,5] by n; skip 1, take 2.
        assert_eq!(
            read_ids(&ex, "FROM Doc RANK BY n LIMIT 2 OFFSET 1"),
            vec![2, 3]
        );
        // Skip 3, take 10 → the tail.
        assert_eq!(
            read_ids(&ex, "FROM Doc RANK BY n LIMIT 10 OFFSET 3"),
            vec![4, 5]
        );
    }

    #[test]
    fn rank_by_applies_before_limit() {
        let (storage, _dir) = setup_storage();
        insert_ranked_node(&storage, 1, 3);
        insert_ranked_node(&storage, 2, 1);
        insert_ranked_node(&storage, 3, 2);
        let ex = Executor::new(&storage);
        // Ascending by n: ids [2(n=1), 3(n=2), 1(n=3)] → top 2 = {2,3}.
        assert_eq!(read_ids(&ex, "FROM Doc RANK BY n LIMIT 2"), vec![2, 3]);
        // Descending by n: ids [1(n=3), 3(n=2), 2(n=1)] → top 2 = {1,3}.
        assert_eq!(read_ids(&ex, "FROM Doc RANK BY n DESC LIMIT 2"), vec![1, 3]);
    }

    #[test]
    fn limit_zero_returns_empty() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        assert_eq!(read_ids(&ex, "FROM Doc LIMIT 0"), Vec::<u128>::new());
    }

    #[test]
    fn limit_applies_after_where_filters() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        // Filter first (n > 1 → ids 2..5), then cap.
        assert_eq!(read_ids(&ex, "FROM Doc WHERE n > 1 LIMIT 2").len(), 2);
        assert_eq!(
            read_ids(&ex, "FROM Doc WHERE n > 4 LIMIT 2"),
            vec![5],
            "filter leaves one row — cap must not invent rows"
        );
    }

    #[test]
    fn select_path_honors_limit_offset() {
        let (storage, _dir) = setup_storage();
        insert_five_ranked_nodes(&storage);
        let ex = Executor::new(&storage);
        assert_eq!(read_ids(&ex, "SELECT * FROM Doc LIMIT 2").len(), 2);
        // SELECT path has no RANK BY; OFFSET alone skips without a cap.
        assert_eq!(read_ids(&ex, "SELECT * FROM Doc OFFSET 4").len(), 1);
    }

    /// Documented interaction: the valid-time filter runs AFTER the plan
    /// (executor.rs `filter_valid_at`), so a LIMIT page can shrink below N
    /// when `AS OF` drops rows — the short page is the end of the walk
    /// (same convention as IQL.md §Page-completeness).
    #[test]
    fn as_of_filter_runs_after_limit_short_page_is_documented() {
        let (storage, _dir) = setup_storage();
        insert_ranked_node(&storage, 1, 1);
        insert_ranked_node(&storage, 2, 2);
        insert_ranked_node(&storage, 3, 3);
        // Node 2 is not valid at t=1500; nodes 1 and 3 are.
        {
            let mut n2 = UnifiedNode::new(2);
            n2.set_field("type", FieldValue::String("Doc".to_string()));
            n2.set_field("n", FieldValue::Int(2));
            n2.set_field(
                crate::node::memory_schema::FIELD_VALID_AT_MS,
                FieldValue::Int(1000),
            );
            n2.set_field(
                crate::node::memory_schema::FIELD_INVALID_AT_MS,
                FieldValue::Int(1200),
            );
            storage.insert(&n2).expect("re-insert node 2 with window");
        }
        let ex = Executor::new(&storage);
        // Limit takes raw rows 1,2 first; AS OF then drops 2 → short page [1].
        assert_eq!(
            read_ids(&ex, "FROM Doc RANK BY n LIMIT 2 AS OF 1500"),
            vec![1]
        );
        // With a wider window both valid rows come back.
        assert_eq!(
            read_ids(&ex, "FROM Doc RANK BY n LIMIT 3 AS OF 1500"),
            vec![1, 3]
        );
    }

    // ── execute_statement: Insert ──

    #[test]
    fn test_execute_insert_statement() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("name".into(), FieldValue::String("alice".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 10,
            node_type: "Person".into(),
            fields,
            vector: Some(vec![0.1, 0.2, 0.3]),
        });

        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                node_id,
                ..
            } => {
                assert_eq!(affected_nodes, 1);
                assert_eq!(node_id, Some(10));
                assert!(message.contains("inserted"));
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(10).unwrap().unwrap();
        assert_eq!(
            node.get_field("name"),
            Some(&FieldValue::String("alice".into()))
        );
    }

    // FIND-1132 (Prove-It): IQL wrote the vector straight to storage. The SDK
    // rejects a vector of another dimension at every entry point (FIND-411),
    // but `INSERT ... VECTOR` and `UPDATE ... SET VECTOR` bypassed the rule and
    // the index kept vectors of mixed dimensions (`note_vector_dimension`
    // keeps the first one).

    fn insert_vector_stmt(node_id: u128, vector: Vec<f32>) -> Statement {
        Statement::Insert(InsertStatement {
            node_id,
            node_type: "Doc".into(),
            fields: BTreeMap::new(),
            vector: Some(vector),
        })
    }

    #[test]
    fn iql_insert_vector_establishes_the_dimension_and_rejects_another() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        ex.execute_statement(insert_vector_stmt(1, vec![1.0, 0.0]))
            .expect("the first vector establishes the index dimension");

        let err = ex
            .execute_statement(insert_vector_stmt(2, vec![1.0, 0.0, 0.0]))
            .expect_err("a 3d vector must be rejected by a 2d index");
        match err {
            Error::DimensionMismatch { expected, got } => assert_eq!((expected, got), (2, 3)),
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
        assert!(
            storage.get(2).unwrap().is_none(),
            "a rejected INSERT must not persist the node"
        );
    }

    #[test]
    fn iql_insert_vector_rejects_non_finite_components() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        for bad in [f32::NAN, f32::INFINITY] {
            let err = ex
                .execute_statement(insert_vector_stmt(3, vec![bad, 0.0]))
                .expect_err("a non-finite vector must be rejected");
            match err {
                Error::InvalidInput(msg) => {
                    assert!(msg.contains("non-finite"), "{bad}: {msg}");
                    assert!(msg.contains("INSERT"), "the message names the path: {msg}");
                }
                other => panic!("expected InvalidInput, got {other:?}"),
            }
        }
        assert!(storage.get(3).unwrap().is_none());
    }

    #[test]
    fn iql_update_vector_rejects_dimension_mismatch() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        ex.execute_statement(insert_vector_stmt(1, vec![1.0, 0.0]))
            .expect("seed the 2d dimension");

        let err = ex
            .execute_statement(Statement::Update(UpdateStatement {
                node_id: 1,
                fields: BTreeMap::new(),
                vector: Some(vec![1.0, 0.0, 0.0]),
            }))
            .expect_err("a 3d vector must be rejected by a 2d index");
        assert!(matches!(
            err,
            Error::DimensionMismatch {
                expected: 2,
                got: 3
            }
        ));
        assert_eq!(
            storage.get(1).unwrap().unwrap().vector.dimensions(),
            2,
            "the stored vector must be untouched"
        );
    }

    #[test]
    fn iql_update_vector_rejects_non_finite_components() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);
        ex.execute_statement(insert_vector_stmt(1, vec![1.0, 0.0]))
            .expect("seed the node");

        let err = ex
            .execute_statement(Statement::Update(UpdateStatement {
                node_id: 1,
                fields: BTreeMap::new(),
                vector: Some(vec![0.0, f32::NEG_INFINITY]),
            }))
            .expect_err("a non-finite vector must be rejected");
        match err {
            Error::InvalidInput(msg) => {
                assert!(msg.contains("non-finite"), "{msg}");
                assert!(msg.contains("UPDATE"), "the message names the path: {msg}");
            }
            other => panic!("expected InvalidInput, got {other:?}"),
        }
        assert_eq!(storage.get(1).unwrap().unwrap().vector.dimensions(), 2);
    }

    #[test]
    fn test_execute_insert_without_vector_emits_warning() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hello".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 20,
            node_type: "Message".into(),
            fields,
            vector: None,
        });

        // Without remote-inference feature, it inserts with a warning but no vector
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write { affected_nodes, .. } => {
                assert_eq!(affected_nodes, 1);
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(20).unwrap().unwrap();
        assert!(node.vector.is_none());
    }

    // ── FIND-485: la degradación del auto-embedding deja una marca consultable ──

    /// FIND-485: guarda/restaura env vars del provider (el entorno es global;
    /// mismo patrón que `src/llm.rs:1689`).
    #[cfg(feature = "remote-inference")]
    struct ProviderEnvGuard {
        key: &'static str,
        saved: Option<String>,
    }

    #[cfg(feature = "remote-inference")]
    impl ProviderEnvGuard {
        fn set(key: &'static str, value: &str) -> Self {
            let saved = std::env::var(key).ok();
            std::env::set_var(key, value);
            Self { key, saved }
        }
    }

    #[cfg(feature = "remote-inference")]
    impl Drop for ProviderEnvGuard {
        fn drop(&mut self) {
            match &self.saved {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }

    /// FIND-485: un INSERT con `text` cuyo provider falla persiste el nodo SIN
    /// vector, pero **nunca en silencio**: queda
    /// `__vanta_embed_status = "failed"` y sobrevive el round-trip por storage.
    #[test]
    #[cfg(feature = "remote-inference")]
    #[serial_test::serial]
    fn auto_embed_insert_marks_node_when_provider_fails() {
        // Arrange: provider que falla por construcción, sin red y sin depender
        // de que Ollama esté (o no) escuchando en localhost.
        let dir = tempdir().unwrap();
        let no_model = dir.path().join("no-such-model");
        let no_model = no_model.to_str().expect("temp dir path is utf-8");
        let _p = ProviderEnvGuard::set("VANTADB_EMBEDDING_PROVIDER", "bogus-find485");
        let _m = ProviderEnvGuard::set("VANTADB_LOCAL_MODEL", no_model);
        let _o = ProviderEnvGuard::set("ORT_DYLIB_PATH", no_model);
        let _s = ProviderEnvGuard::set("VANTADB_STRICT_EMBEDDINGS", "1");

        // Backend de disco (default): el round-trip pasa por serialización.
        let storage =
            StorageEngine::open(dir.path().join("db").to_str().unwrap()).expect("open storage");
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        let stmt = Statement::Insert(InsertStatement {
            node_id: 485,
            node_type: "Note".into(),
            fields,
            vector: None,
        });

        // Act: el INSERT degrada, no falla (FIND-485: disponibilidad > vector).
        ex.execute_statement(stmt)
            .expect("INSERT must degrade, not fail, when the provider is down");

        // Assert: sin vector + con marca, ambos leídos de storage.
        let node = storage.get(485).unwrap().expect("node persisted");
        assert!(
            !node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR),
            "no vector was produced, so HAS_VECTOR must stay clear"
        );
        assert!(node.vector.is_none(), "a failed provider invents no vector");
        assert_eq!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS),
            Some(&FieldValue::String("failed".into())),
            "the degraded write must be marked, not just logged"
        );
    }

    /// FIND-485: sin `remote-inference` no hay provider — el INSERT también
    /// deja marca (`unavailable`), no solo un log.
    #[test]
    #[cfg(not(feature = "remote-inference"))]
    fn auto_embed_insert_marks_unavailable_without_provider() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 486,
            node_type: "Note".into(),
            fields,
            vector: None,
        }))
        .expect("INSERT must not fail when no provider is compiled in");

        let node = storage.get(486).unwrap().expect("node persisted");
        assert!(!node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR));
        assert_eq!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS),
            Some(&FieldValue::String("unavailable".into())),
            "a build without a provider must still say so on the record"
        );
    }

    /// FIND-485 (review #4): the `INSERT MESSAGE` failure arm must mark the
    /// message node too — same silence, same owner.
    #[test]
    #[cfg(feature = "remote-inference")]
    #[serial_test::serial]
    fn auto_embed_message_marks_failed_when_provider_fails() {
        let dir = tempdir().unwrap();
        let no_model = dir.path().join("no-such-model");
        let no_model = no_model.to_str().expect("temp dir path is utf-8");
        let _p = ProviderEnvGuard::set("VANTADB_EMBEDDING_PROVIDER", "bogus-find485");
        let _m = ProviderEnvGuard::set("VANTADB_LOCAL_MODEL", no_model);
        let _o = ProviderEnvGuard::set("ORT_DYLIB_PATH", no_model);
        let _s = ProviderEnvGuard::set("VANTADB_STRICT_EMBEDDINGS", "1");

        let storage =
            StorageEngine::open(dir.path().join("db").to_str().unwrap()).expect("open storage");
        let ex = Executor::new(&storage);

        let result = ex
            .execute_statement(Statement::InsertMessage(InsertMessageStatement {
                thread_id: 485,
                msg_role: "user".into(),
                content: "hola mundo".into(),
            }))
            .expect("INSERT MESSAGE must degrade, not fail, when the provider is down");
        // `INSERT MESSAGE` assigns the id itself (timestamp-based), so read it
        // back from the result rather than assuming the thread id.
        let ExecutionResult::Write {
            node_id: Some(msg_id),
            ..
        } = result
        else {
            panic!("expected a Write result with the message id");
        };

        let node = storage.get(msg_id).unwrap().expect("message persisted");
        assert!(!node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR));
        assert_eq!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS),
            Some(&FieldValue::String("failed".into())),
            "the message must say it was stored without a vector"
        );
    }

    /// FIND-710: **one** policy for both write paths. Under the same synthetic
    /// provider, `INSERT` and `INSERT MESSAGE` must agree on both halves of the
    /// event: no vector (`HAS_VECTOR` clear) and the same mark (`synthetic`).
    /// The previous split (INSERT drops / INSERT MESSAGE keeps) answered the
    /// same question two ways depending on the syntax, and the kept vector sat
    /// in the index as a false neighbour.
    #[test]
    #[cfg(all(feature = "remote-inference", feature = "embed-local"))]
    #[serial_test::serial]
    fn synthetic_vector_policy_is_uniform_across_write_paths() {
        let dir = tempdir().unwrap();
        let no_model = dir.path().join("no-such-model");
        let no_model = no_model.to_str().expect("temp dir path is utf-8");
        let _p = ProviderEnvGuard::set("VANTADB_EMBEDDING_PROVIDER", "local");
        let _m = ProviderEnvGuard::set("VANTADB_LOCAL_MODEL", no_model);
        let _o = ProviderEnvGuard::set("ORT_DYLIB_PATH", no_model);
        // strict OFF: the fallback provider may answer with the deterministic
        // (non-semantic) vector - the case under test.
        let _s = ProviderEnvGuard::set("VANTADB_STRICT_EMBEDDINGS", "0");

        let storage =
            StorageEngine::open(dir.path().join("db").to_str().unwrap()).expect("open storage");
        let ex = Executor::new(&storage);

        // Act 1: INSERT with `text` and no VECTOR.
        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        let insert = ex
            .execute_statement(Statement::Insert(InsertStatement {
                node_id: 710,
                node_type: "Note".into(),
                fields,
                vector: None,
            }))
            .expect("INSERT must not fail when a synthetic provider answers");

        // Act 2: INSERT MESSAGE, same provider, same sentence.
        let message = ex
            .execute_statement(Statement::InsertMessage(InsertMessageStatement {
                thread_id: 710,
                msg_role: "user".into(),
                content: "hola mundo".into(),
            }))
            .expect("INSERT MESSAGE must not fail when a synthetic provider answers");

        let ExecutionResult::Write {
            degraded: insert_degraded,
            ..
        } = insert
        else {
            panic!("expected a Write result from INSERT");
        };
        let ExecutionResult::Write {
            node_id: Some(msg_id),
            degraded: message_degraded,
            ..
        } = message
        else {
            panic!("expected a Write result with the message id");
        };

        let inserted = storage.get(710).unwrap().expect("insert persisted");
        let msg_node = storage.get(msg_id).unwrap().expect("message persisted");

        for (label, node, degraded) in [
            ("INSERT", &inserted, insert_degraded),
            ("INSERT MESSAGE", &msg_node, message_degraded),
        ] {
            assert!(
                !node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR),
                "{label}: a synthetic vector must not enter the index"
            );
            assert!(
                node.vector.is_none(),
                "{label}: no vector may be stored for a synthetic embed"
            );
            assert_eq!(
                node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS),
                Some(&FieldValue::String("synthetic".into())),
                "{label}: the record must say why it has no vector"
            );
            assert!(degraded, "{label}: the write must report degraded");
        }
    }

    /// FIND-711: a node stored with `__vanta_embed_status = "failed"` that later
    /// receives an explicit vector must lose the mark. Keeping it would make the
    /// record claim "no vector" while a valid one is stored.
    #[test]
    #[cfg(feature = "remote-inference")]
    #[serial_test::serial]
    fn explicit_vector_clears_stale_embed_status() {
        // Arrange: a provider that fails by construction, so the first write
        // degrades and gets marked `failed`.
        let dir = tempdir().unwrap();
        let no_model = dir.path().join("no-such-model");
        let no_model = no_model.to_str().expect("temp dir path is utf-8");
        let _p = ProviderEnvGuard::set("VANTADB_EMBEDDING_PROVIDER", "bogus-find485");
        let _m = ProviderEnvGuard::set("VANTADB_LOCAL_MODEL", no_model);
        let _o = ProviderEnvGuard::set("ORT_DYLIB_PATH", no_model);
        let _s = ProviderEnvGuard::set("VANTADB_STRICT_EMBEDDINGS", "1");

        let storage =
            StorageEngine::open(dir.path().join("db").to_str().unwrap()).expect("open storage");
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 711,
            node_type: "Note".into(),
            fields,
            vector: None,
        }))
        .expect("INSERT must degrade, not fail");
        assert_eq!(
            storage
                .get(711)
                .unwrap()
                .expect("node persisted")
                .get_field(crate::node::memory_schema::FIELD_EMBED_STATUS),
            Some(&FieldValue::String("failed".into())),
            "precondition: the degraded write is marked"
        );

        // Act: give it a real vector.
        ex.execute_statement(Statement::Update(UpdateStatement {
            node_id: 711,
            fields: BTreeMap::new(),
            vector: Some(vec![0.5, 0.25, 0.125]),
        }))
        .expect("UPDATE SET VECTOR must succeed");

        // Assert: vector present, mark gone.
        let node = storage.get(711).unwrap().expect("node persisted");
        assert!(node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR));
        assert_eq!(node.vector.dimensions(), 3);
        assert!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS)
                .is_none(),
            "a valid vector invalidates a stale degradation mark"
        );
    }

    /// FIND-712: `Write.degraded` is the machine-readable surface of the same
    /// fact the field records - `true` when auto-embedding degraded, `false`
    /// when a vector was produced (here: provided explicitly).
    #[test]
    #[cfg(feature = "remote-inference")]
    #[serial_test::serial]
    fn write_result_reports_degraded() {
        let dir = tempdir().unwrap();
        let no_model = dir.path().join("no-such-model");
        let no_model = no_model.to_str().expect("temp dir path is utf-8");
        let _p = ProviderEnvGuard::set("VANTADB_EMBEDDING_PROVIDER", "bogus-find485");
        let _m = ProviderEnvGuard::set("VANTADB_LOCAL_MODEL", no_model);
        let _o = ProviderEnvGuard::set("ORT_DYLIB_PATH", no_model);
        let _s = ProviderEnvGuard::set("VANTADB_STRICT_EMBEDDINGS", "1");

        let storage =
            StorageEngine::open(dir.path().join("db").to_str().unwrap()).expect("open storage");
        let ex = Executor::new(&storage);

        // Degraded: `text`, no vector, provider down.
        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        let degraded = ex
            .execute_statement(Statement::Insert(InsertStatement {
                node_id: 712,
                node_type: "Note".into(),
                fields,
                vector: None,
            }))
            .expect("INSERT must degrade, not fail");
        let ExecutionResult::Write { degraded: d, .. } = degraded else {
            panic!("expected Write");
        };
        assert!(d, "a degraded embed must be reported as degraded");

        // Not degraded: explicit vector, provider never consulted.
        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hola mundo".into()));
        let explicit = ex
            .execute_statement(Statement::Insert(InsertStatement {
                node_id: 713,
                node_type: "Note".into(),
                fields,
                vector: Some(vec![0.1, 0.2]),
            }))
            .expect("explicit-vector INSERT");
        let ExecutionResult::Write { degraded: d, .. } = explicit else {
            panic!("expected Write");
        };
        assert!(!d, "an explicit vector is not a degradation");
    }

    /// FIND-710 (review M-06): the reserved key is executor-owned. A caller
    /// that replays an exported record (`__vanta_embed_status: "failed"`) must
    /// not be able to manufacture a degradation the executor never hit.
    #[test]
    fn caller_supplied_embed_status_is_ignored() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert(
            crate::node::memory_schema::FIELD_EMBED_STATUS.into(),
            FieldValue::String("failed".into()),
        );
        let result = ex
            .execute_statement(Statement::Insert(InsertStatement {
                node_id: 714,
                node_type: "Note".into(),
                fields,
                vector: None,
            }))
            .expect("INSERT");
        let ExecutionResult::Write { degraded, .. } = result else {
            panic!("expected Write");
        };
        assert!(!degraded, "a caller-supplied mark is not a degradation");

        let node = storage.get(714).unwrap().expect("node persisted");
        assert!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS)
                .is_none(),
            "the reserved mark must never come from caller fields"
        );
    }

    // ── execute_statement: Update ──

    #[test]
    fn test_execute_update_statement() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        // Insert first
        let insert = Statement::Insert(InsertStatement {
            node_id: 30,
            node_type: "Person".into(),
            fields: BTreeMap::new(),
            vector: None,
        });
        ex.execute_statement(insert).unwrap();

        // Update
        let mut fields = BTreeMap::new();
        fields.insert("age".into(), FieldValue::Int(25));
        let update = Statement::Update(UpdateStatement {
            node_id: 30,
            fields,
            vector: None,
        });
        let result = ex.execute_statement(update).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                ..
            } => {
                assert_eq!(affected_nodes, 1);
                assert!(message.contains("updated"));
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(30).unwrap().unwrap();
        assert_eq!(node.get_field("age"), Some(&FieldValue::Int(25)));
    }

    #[test]
    fn test_execute_update_nonexistent_errors() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let update = Statement::Update(UpdateStatement {
            node_id: 999,
            fields: BTreeMap::new(),
            vector: None,
        });
        let err = ex.execute_statement(update).unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    // ── execute_statement: Delete ──

    #[test]
    fn test_execute_delete_statement() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let insert = Statement::Insert(InsertStatement {
            node_id: 40,
            node_type: "Temp".into(),
            fields: BTreeMap::new(),
            vector: None,
        });
        ex.execute_statement(insert).unwrap();

        let delete = Statement::Delete(DeleteStatement { node_id: 40 });
        let result = ex.execute_statement(delete).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                ..
            } => {
                assert_eq!(affected_nodes, 1);
                assert!(message.contains("deleted"));
            }
            _ => panic!("expected Write result"),
        }

        assert!(storage.get(40).unwrap().is_none());
    }

    // ── execute_statement: Relate ──

    #[test]
    fn test_execute_relate_statement() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        // Insert two nodes
        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 50,
            node_type: "A".into(),
            fields: BTreeMap::new(),
            vector: None,
        }))
        .unwrap();
        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 51,
            node_type: "B".into(),
            fields: BTreeMap::new(),
            vector: None,
        }))
        .unwrap();

        // Relate them
        let relate = Statement::Relate(RelateStatement {
            source_id: 50,
            target_id: 51,
            label: "knows".into(),
            weight: Some(0.9),
        });
        let result = ex.execute_statement(relate).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                ..
            } => {
                assert_eq!(affected_nodes, 1);
                assert!(message.contains("related"));
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(50).unwrap().unwrap();
        assert_eq!(node.edges.len(), 1);
        assert_eq!(node.edges[0].target, 51);
        let knows_id = storage.intern_label("knows");
        assert_eq!(node.edges[0].label_id, knows_id);
        assert_eq!(node.edges[0].weight, 0.9);
    }

    #[test]
    fn test_execute_relate_missing_source_errors() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let relate = Statement::Relate(RelateStatement {
            source_id: 999,
            target_id: 1,
            label: "x".into(),
            weight: None,
        });
        let err = ex.execute_statement(relate).unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn test_execute_relate_missing_target_errors() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 60,
            node_type: "A".into(),
            fields: BTreeMap::new(),
            vector: None,
        }))
        .unwrap();

        let relate = Statement::Relate(RelateStatement {
            source_id: 60,
            target_id: 999,
            label: "x".into(),
            weight: None,
        });
        let err = ex.execute_statement(relate).unwrap_err();
        assert!(err.to_string().contains("not found") || err.to_string().contains("Tombstone"));
    }

    // ── Auto-embedding (remote-inference feature) ──

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_graceful_degradation_on_insert() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hello world".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 100,
            node_type: "Message".into(),
            fields,
            vector: None,
        });

        // No Ollama running — auto-embedding fails gracefully. Node still inserted.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write { affected_nodes, .. } => {
                assert_eq!(affected_nodes, 1);
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(100).unwrap().unwrap();
        // Auto-embedding failed (no Ollama), so no vector was set
        assert!(node.vector.is_none());
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_graceful_degradation_on_insert_message() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let stmt = Statement::InsertMessage(InsertMessageStatement {
            thread_id: 200,
            msg_role: "user".into(),
            content: "hello world".into(),
        });

        // No Ollama running — auto-embedding fails gracefully. Node + edge still inserted.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                ..
            } => {
                assert_eq!(affected_nodes, 2);
                assert!(message.contains("inserted"));
            }
            _ => panic!("expected Write result"),
        }
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_skipped_when_vector_provided() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("hello world".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 101,
            node_type: "Message".into(),
            fields,
            vector: Some(vec![0.1, 0.2, 0.3]),
        });

        // Vector is explicitly provided — auto-embedding is skipped.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write { .. } => {}
            _ => panic!("expected Write result"),
        }

        let node = storage.get(101).unwrap().unwrap();
        assert!(!node.vector.is_none());
        assert!(node.flags.is_set(crate::node::NodeFlags::HAS_VECTOR));
        // FIND-485 (review #5): an explicit VECTOR must never carry the
        // degraded-write mark — absence is the documented "auto-embed skipped".
        assert!(
            node.get_field(crate::node::memory_schema::FIELD_EMBED_STATUS)
                .is_none(),
            "explicit-VECTOR inserts must not be marked"
        );
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_skipped_on_empty_text() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("text".into(), FieldValue::String("".into()));
        fields.insert("name".into(), FieldValue::String("no-text".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 110,
            node_type: "Message".into(),
            fields,
            vector: None,
        });

        // Empty text — auto-embedding is skipped without calling the LLM.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write { affected_nodes, .. } => {
                assert_eq!(affected_nodes, 1);
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(110).unwrap().unwrap();
        assert!(
            node.vector.is_none(),
            "empty text should not trigger LLM call"
        );
        assert_eq!(
            node.get_field("name"),
            Some(&FieldValue::String("no-text".into()))
        );
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_skipped_on_no_text_field() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let mut fields = BTreeMap::new();
        fields.insert("title".into(), FieldValue::String("hello".into()));

        let stmt = Statement::Insert(InsertStatement {
            node_id: 111,
            node_type: "Note".into(),
            fields,
            vector: None,
        });

        // No "text" field — auto-embedding is skipped entirely.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write { affected_nodes, .. } => {
                assert_eq!(affected_nodes, 1);
            }
            _ => panic!("expected Write result"),
        }

        let node = storage.get(111).unwrap().unwrap();
        assert!(node.vector.is_none());
    }

    #[cfg(feature = "remote-inference")]
    #[test]
    fn test_auto_embedding_skipped_on_empty_message_content() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let stmt = Statement::InsertMessage(InsertMessageStatement {
            thread_id: 300,
            msg_role: "user".into(),
            content: "".into(),
        });

        // Empty message content — auto-embedding is skipped without LLM call.
        let result = ex.execute_statement(stmt).unwrap();
        match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                ..
            } => {
                assert_eq!(affected_nodes, 2);
                assert!(message.contains("inserted"));
            }
            _ => panic!("expected Write result"),
        }
    }

    // ── execute_statement: dispatcher por variante (C2S5, sin cambio semántico) ──

    #[test]
    fn test_execute_select_statement_reads() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 70,
            node_type: "Person".into(),
            fields: BTreeMap::new(),
            vector: None,
        }))
        .unwrap();

        let select = Statement::Select(crate::query::SelectStatement {
            projections: vec![],
            from: crate::query::FromClause::Single {
                entity: "*".into(),
                alias: "n".into(),
            },
            where_clause: None,
            subquery_conditions: vec![],
            temperature: None,
            as_of_ms: None,
            limit: None,
            offset: None,
            aggregates: vec![],
            group_by: None,
            group_by_fields: vec![],
            having: vec![],
            memory_filters: crate::query::MemoryFilters::default(),
        });
        let result = ex.execute_statement(select).unwrap();
        match result {
            ExecutionResult::Read(nodes) => {
                assert!(nodes.iter().any(|n| n.id == 70));
            }
            _ => panic!("expected Read result"),
        }
    }

    #[test]
    fn test_execute_query_statement_reads() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        ex.execute_statement(Statement::Insert(InsertStatement {
            node_id: 71,
            node_type: "Person".into(),
            fields: BTreeMap::new(),
            vector: None,
        }))
        .unwrap();

        let query = Statement::Query(crate::query::Query {
            from_entity: "*".into(),
            traversal: None,
            target_alias: "n".into(),
            where_clause: None,
            fetch: None,
            rank_by: None,
            temperature: None,
            owner_role: None,
            search_profile: None,
            as_of_ms: None,
            limit: None,
            offset: None,
            memory_filters: crate::query::MemoryFilters::default(),
        });
        let result = ex.execute_statement(query).unwrap();
        match result {
            ExecutionResult::Read(nodes) => {
                assert!(nodes.iter().any(|n| n.id == 71));
            }
            _ => panic!("expected Read result"),
        }
    }

    #[test]
    fn test_execute_insert_message_links_thread() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let stmt = Statement::InsertMessage(crate::query::InsertMessageStatement {
            thread_id: 400,
            msg_role: "user".into(),
            content: "hola".into(),
        });
        let result = ex.execute_statement(stmt).unwrap();
        let msg_id = match result {
            ExecutionResult::Write {
                affected_nodes,
                message,
                node_id,
                ..
            } => {
                assert_eq!(affected_nodes, 2);
                assert!(message.contains("inserted"));
                node_id.expect("message node id")
            }
            _ => panic!("expected Write result"),
        };

        let node = storage.get(msg_id).unwrap().unwrap();
        assert_eq!(
            node.get_field("type"),
            Some(&FieldValue::String("Message".into()))
        );
        assert_eq!(node.edges.len(), 1);
        assert_eq!(node.edges[0].target, 400);
        assert_eq!(
            node.edges[0].label_id,
            storage.intern_label("belongs_to_thread")
        );
    }

    #[test]
    fn test_execute_insert_message_validates_provider_vector() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        // Non-finite components (NaN / Inf) must be rejected before insert.
        for bad in [f32::NAN, f32::INFINITY] {
            let err = ex
                .execute_insert_message_with_vec(
                    InsertMessageStatement {
                        thread_id: 401,
                        msg_role: "user".into(),
                        content: "bad vec".into(),
                    },
                    Some(vec![bad, 0.0]),
                )
                .expect_err("non-finite provider vector must be rejected");
            match err {
                Error::InvalidInput(msg) => {
                    assert!(msg.contains("non-finite"), "{bad}: {msg}");
                    assert!(msg.contains("INSERT MESSAGE"), "{msg}");
                }
                other => panic!("expected InvalidInput, got {other:?}"),
            }
        }

        // Valid 2D vector establishes the index dimension and persists.
        let ok = ex
            .execute_insert_message_with_vec(
                InsertMessageStatement {
                    thread_id: 401,
                    msg_role: "user".into(),
                    content: "valid 2d".into(),
                },
                Some(vec![1.0, 0.0]),
            )
            .expect("valid 2d provider vector must succeed");
        let msg_id = match ok {
            ExecutionResult::Write { node_id, .. } => node_id.expect("node_id"),
            other => panic!("expected Write, got {other:?}"),
        };
        assert_eq!(
            storage.get(msg_id).unwrap().unwrap().vector.as_f32_slice(),
            Some(&[1.0_f32, 0.0][..])
        );

        // Mismatched 3D vector must be rejected against the 2D index.
        let err = ex
            .execute_insert_message_with_vec(
                InsertMessageStatement {
                    thread_id: 401,
                    msg_role: "user".into(),
                    content: "wrong dim".into(),
                },
                Some(vec![1.0, 0.0, 0.0]),
            )
            .expect_err("mismatched provider vector must be rejected");
        match err {
            Error::DimensionMismatch { expected, got } => assert_eq!((expected, got), (2, 3)),
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    // ── Admission guard (OLD-21): cost-aware budget must be returned on error ──

    #[test]
    #[serial_test::serial]
    fn test_execute_plan_frees_admission_on_error() {
        use crate::governor::ALLOCATED_BYTES;
        use std::sync::atomic::Ordering;

        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        // The Conflict# scan hits the experimental-governance early-return AFTER
        // `request_allocation`; the guard MUST `free_allocation` the same bytes
        // or the in-flight counter leaks and eventually OOMs real queries.
        let plan = LogicalPlan {
            operators: vec![LogicalOperator::Scan {
                entity: "Conflict#missing-extension".to_string(),
            }],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };

        ALLOCATED_BYTES.store(0, Ordering::SeqCst);
        let result = ex.execute_plan(plan);
        assert!(result.is_err(), "Conflict scan must be rejected");
        assert_eq!(
            ALLOCATED_BYTES.load(Ordering::SeqCst),
            0,
            "admission budget must be freed on the error path"
        );
        ALLOCATED_BYTES.store(0, Ordering::SeqCst);
    }

    // ── Admission probe (FIND-566): measures the process RSS, not the drained counter ──

    /// The old probe compared `ALLOCATED_BYTES` — which the previous query's
    /// `AllocationGuard` returns to 0 — against a hard-coded 2 GiB, so it never
    /// fired. Seam: `memory_limit = 1` + `rss_threshold = 1.0` puts every live
    /// process over the limit; the engine's own guard already rejects writes on
    /// that condition (`test_check_pressure_triggers_on_low_threshold`).
    #[test]
    fn test_execute_statement_rejects_when_rss_over_limit() {
        let dir = tempdir().unwrap();
        let config = Config {
            backend_kind: BackendKind::InMemory,
            rss_threshold: 1.0,
            memory_limit: Some(1),
            ..Default::default()
        };
        let storage = StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config))
            .expect("open engine");
        let ex = Executor::new(&storage);

        let statement = parse_iql("SELECT * FROM people").expect("parse");
        let err = ex
            .execute_statement(statement)
            .expect_err("RSS above the configured limit must reject the statement");

        assert!(
            matches!(err, Error::ResourceLimit(_)),
            "expected ResourceLimit, got {err:?}"
        );
        assert!(err.to_string().contains("Memory pressure"), "got: {err}");
    }

    /// Control positivo del test anterior: con la configuración por defecto
    /// (`memory_limit: None` → RAM del host, `rss_threshold: 0.80`) el probe
    /// **no** rechaza. Sin esto, un `Err` incondicional pasaría el test de
    /// arriba igual.
    #[test]
    fn test_execute_statement_allows_statement_under_rss_limit() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        let statement = parse_iql("SELECT * FROM people").expect("parse");
        let result = ex
            .execute_statement(statement)
            .expect("default memory policy must not reject");
        assert!(matches!(result, ExecutionResult::Read(_)));
    }

    // ── Admission guard (FIND-555): the budget must be returned on EVERY path ──

    /// The reservation lives in a **global** counter, so a failing query that
    /// does not return it grows the counter until the engine rejects every
    /// subsequent query — including writes — with `Error::ResourceLimit`.
    /// The RAII guard is what makes that impossible; this pins its contract.
    #[test]
    #[serial_test::serial]
    fn test_allocation_guard_frees_on_every_exit() {
        use crate::governor::{ResourceGovernor, ALLOCATED_BYTES};
        use std::sync::atomic::Ordering as AtomicOrdering;

        let gov = ResourceGovernor::new(2 * GIB, 50);
        ALLOCATED_BYTES.store(0, AtomicOrdering::SeqCst);
        gov.request_allocation(4096)
            .expect("the reservation must be granted");

        {
            let _reservation = AllocationGuard {
                governor: &gov,
                bytes: 4096,
            };
            assert!(
                ALLOCATED_BYTES.load(AtomicOrdering::SeqCst) >= 4096,
                "the guard must hold the reservation while it is alive"
            );
        }
        assert_eq!(
            ALLOCATED_BYTES.load(AtomicOrdering::SeqCst),
            0,
            "the reservation must be freed when the guard is dropped"
        );

        // FIND-572: freeing more than was reserved must not wrap the counter
        // (a wrapped counter rejects every later query with ResourceLimit).
        gov.free_allocation(4096);
        assert_eq!(
            ALLOCATED_BYTES.load(AtomicOrdering::SeqCst),
            0,
            "an over-free must saturate at zero, never wrap"
        );
        ALLOCATED_BYTES.store(0, AtomicOrdering::SeqCst);
    }

    // ── execute_hybrid: aggregations (WIRE-13) ──

    /// Node shaped like an ERP invoice: `type` + `category` + integer `amount`.
    fn insert_invoice(storage: &StorageEngine, id: u128, category: &str, amount: i64) {
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String("Invoice".to_string()));
        node.set_field("category", FieldValue::String(category.to_string()));
        node.set_field("amount", FieldValue::Int(amount));
        storage.insert(&node).expect("insert invoice");
    }

    fn read_rows(ex: &Executor<'_>, query: &str) -> Vec<UnifiedNode> {
        match ex.execute_hybrid(query).expect("execute") {
            ExecutionResult::Read(nodes) => nodes,
            other => panic!("expected Read, got {other:?}"),
        }
    }

    #[test]
    fn execute_hybrid_select_count_star_aggregates_all_rows() {
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        insert_invoice(&storage, 2, "b", 20);
        insert_invoice(&storage, 3, "a", 30);
        let ex = Executor::new(&storage);

        let rows = read_rows(&ex, "SELECT COUNT(*) FROM Invoice");
        assert_eq!(rows.len(), 1, "global aggregate yields one row");
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(3)));
    }

    #[test]
    fn execute_hybrid_select_group_by_category_with_sum() {
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        insert_invoice(&storage, 2, "b", 20);
        insert_invoice(&storage, 3, "a", 30);
        let ex = Executor::new(&storage);

        let rows = read_rows(
            &ex,
            "SELECT COUNT(*), SUM(amount) FROM Invoice GROUP BY category",
        );
        assert_eq!(rows.len(), 2, "one row per category");
        // First-seen order: "a" appears first.
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("a".into()))
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Int(40))
        );
        assert_eq!(
            rows[1].relational.get("category"),
            Some(&FieldValue::String("b".into()))
        );
        assert_eq!(
            rows[1].relational.get("sum_amount"),
            Some(&FieldValue::Int(20))
        );
    }

    #[test]
    fn execute_hybrid_select_avg_min_max_grouped() {
        // FIND-316: AVG/MIN/MAX compute per group; AVG is Float, MIN/MAX
        // keep the extreme comparable value.
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        insert_invoice(&storage, 2, "a", 20);
        insert_invoice(&storage, 3, "b", 7);
        let ex = Executor::new(&storage);

        let rows = read_rows(
            &ex,
            "SELECT AVG(amount), MIN(amount), MAX(amount) FROM Invoice GROUP BY category",
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].relational.get("avg_amount"),
            Some(&FieldValue::Float(15.0))
        );
        assert_eq!(
            rows[0].relational.get("min_amount"),
            Some(&FieldValue::Int(10))
        );
        assert_eq!(
            rows[0].relational.get("max_amount"),
            Some(&FieldValue::Int(20))
        );
        assert_eq!(
            rows[1].relational.get("avg_amount"),
            Some(&FieldValue::Float(7.0))
        );
    }

    #[test]
    fn execute_hybrid_having_filters_groups_and_excludes_null() {
        // FIND-316: HAVING filters post-aggregation; a Null aggregate output
        // (group "c" has no numeric amount) never matches, not even `!=`.
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        insert_invoice(&storage, 2, "a", 20);
        insert_invoice(&storage, 3, "b", 5);
        let mut bare = UnifiedNode::new(4);
        bare.set_field("type", FieldValue::String("Invoice".to_string()));
        bare.set_field("category", FieldValue::String("c".to_string()));
        storage.insert(&bare).expect("insert bare");
        let ex = Executor::new(&storage);

        let rows = read_rows(
            &ex,
            "SELECT SUM(amount) FROM Invoice GROUP BY category HAVING sum_amount > 10",
        );
        assert_eq!(rows.len(), 1, "only group a (sum 30) passes");
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("a".into()))
        );

        let rows = read_rows(
            &ex,
            "SELECT SUM(amount) FROM Invoice GROUP BY category HAVING sum_amount != 30",
        );
        assert_eq!(
            rows.len(),
            1,
            "only group b (sum 5); Null group c excluded (UNKNOWN)"
        );
        assert_eq!(
            rows[0].relational.get("category"),
            Some(&FieldValue::String("b".into()))
        );
    }

    #[test]
    fn execute_hybrid_multi_group_by_and_pagination_over_groups() {
        // FIND-316: composite GROUP BY key + LIMIT/OFFSET over the output
        // groups in first-seen order, applied after HAVING.
        let (storage, _dir) = setup_storage();
        for (id, cat, region) in [
            (1u128, "a", "x"),
            (2, "a", "y"),
            (3, "a", "x"),
            (4, "b", "x"),
        ] {
            let mut n = UnifiedNode::new(id);
            n.set_field("type", FieldValue::String("Invoice".to_string()));
            n.set_field("category", FieldValue::String(cat.to_string()));
            n.set_field("region", FieldValue::String(region.to_string()));
            n.set_field("amount", FieldValue::Int(10));
            storage.insert(&n).expect("insert invoice");
        }
        let ex = Executor::new(&storage);

        let rows = read_rows(
            &ex,
            "SELECT COUNT(*), SUM(amount) FROM Invoice GROUP BY category, region",
        );
        assert_eq!(rows.len(), 3, "a/x, a/y, b/x in first-seen order");
        assert_eq!(
            rows[0].relational.get("region"),
            Some(&FieldValue::String("x".into()))
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[1].relational.get("region"),
            Some(&FieldValue::String("y".into()))
        );

        // Pagination slices the group stream (post-HAVING): skip a/x, take a/y.
        let rows = read_rows(
            &ex,
            "SELECT COUNT(*) FROM Invoice GROUP BY category, region HAVING count >= 1 LIMIT 1 OFFSET 1",
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].relational.get("region"),
            Some(&FieldValue::String("y".into())),
            "first-seen pagination: offset skips the a/x group"
        );

        // Discriminating HAVING-on-group-field + post-HAVING pagination:
        // HAVING keeps only a/y. If LIMIT ran BEFORE HAVING, LIMIT 1 would
        // take a/x first and HAVING would then drop it -> 0 rows. Getting
        // a/y proves pagination applies after the HAVING filter.
        let rows = read_rows(
            &ex,
            "SELECT COUNT(*) FROM Invoice GROUP BY category, region HAVING region == \"y\"",
        );
        assert_eq!(rows.len(), 1, "HAVING over a group field filters groups");
        let rows = read_rows(
            &ex,
            "SELECT COUNT(*) FROM Invoice GROUP BY category, region HAVING region == \"y\" LIMIT 1 OFFSET 0",
        );
        assert_eq!(rows.len(), 1, "HAVING over a group field filters groups");
        assert_eq!(
            rows[0].relational.get("region"),
            Some(&FieldValue::String("y".into()))
        );

        // Global HAVING without GROUP BY: 0 or 1 rows (Spec FIND-316 #4).
        let rows = read_rows(&ex, "SELECT COUNT(*) FROM Invoice HAVING count > 100");
        assert!(rows.is_empty(), "global row filtered out by HAVING");
        let rows = read_rows(&ex, "SELECT COUNT(*) FROM Invoice HAVING count >= 1");
        assert_eq!(rows.len(), 1, "global row passes HAVING");
    }

    #[test]
    fn execute_hybrid_where_then_aggregate_filters_before_grouping() {
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        insert_invoice(&storage, 2, "a", 30);
        let ex = Executor::new(&storage);

        let rows = read_rows(&ex, "SELECT SUM(amount) FROM Invoice WHERE amount > 10");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].relational.get("sum_amount"),
            Some(&FieldValue::Int(30)),
            "WHERE applies before aggregation"
        );
    }

    #[test]
    fn execute_hybrid_count_field_ignores_missing_and_null() {
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10); // has `amount`
                                              // Node without `amount` and node with explicit null: neither counts.
        let mut bare = UnifiedNode::new(2);
        bare.set_field("type", FieldValue::String("Invoice".to_string()));
        storage.insert(&bare).expect("insert bare");
        let mut null_amount = UnifiedNode::new(3);
        null_amount.set_field("type", FieldValue::String("Invoice".to_string()));
        null_amount.set_field("amount", FieldValue::Null);
        storage.insert(&null_amount).expect("insert null");
        let ex = Executor::new(&storage);

        let rows = read_rows(&ex, "SELECT COUNT(amount) FROM Invoice");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].relational.get("count_amount"),
            Some(&FieldValue::Int(1)),
            "only the row with a present, non-null amount counts"
        );
    }

    #[test]
    fn execute_hybrid_join_then_group_by_aggregates_merged_rows() {
        // Aggregation wraps the full chain (JOIN included): group by a merged
        // field across the joined rows.
        let (storage, _dir) = setup_storage();
        for (id, addr) in [(1u128, 10i64), (2, 10), (3, 20)] {
            let mut n = UnifiedNode::new(id);
            n.set_field("type", FieldValue::String("Person".to_string()));
            n.set_field("addr_id", FieldValue::Int(addr));
            storage.insert(&n).expect("insert person");
        }
        for (id, city) in [(10u128, "ccs"), (20, "mcy")] {
            let mut n = UnifiedNode::new(id);
            n.set_field("type", FieldValue::String("Address".to_string()));
            n.set_field("city", FieldValue::String(city.to_string()));
            // The join condition `p.addr_id = a.id` resolves the relational
            // field `id` (not the node id).
            n.set_field("id", FieldValue::Int(id as i64));
            storage.insert(&n).expect("insert address");
        }
        let ex = Executor::new(&storage);

        let rows = read_rows(
            &ex,
            "SELECT COUNT(*) FROM Person p JOIN Address a ON p.addr_id = a.id GROUP BY city",
        );
        assert_eq!(rows.len(), 2, "one row per joined city");
        assert_eq!(
            rows[0].relational.get("city"),
            Some(&FieldValue::String("ccs".into()))
        );
        assert_eq!(rows[0].relational.get("count"), Some(&FieldValue::Int(2)));
        assert_eq!(
            rows[1].relational.get("city"),
            Some(&FieldValue::String("mcy".into()))
        );
        assert_eq!(rows[1].relational.get("count"), Some(&FieldValue::Int(1)));
    }

    #[test]
    fn aggregation_rejects_trailing_clause_instead_of_silently_dropping_it() {
        // WIRE-13 (review C-1): `GROUP BY c WHERE ...` would otherwise run the
        // WHERE-less aggregate (wrong values) — reject loud at parse time
        // instead of silently returning a result without the clause.
        let (storage, _dir) = setup_storage();
        insert_invoice(&storage, 1, "a", 10);
        let ex = Executor::new(&storage);
        let err = ex
            .execute_hybrid("SELECT COUNT(*) FROM Invoice GROUP BY category WHERE amount > 15")
            .unwrap_err();
        assert!(matches!(err, Error::IqlParse { .. }));
    }

    /// WIRE-13: aggregation restrictions fail loud with stable messages and
    /// positions pointing at the offending clause (never silent wrong results).
    #[test]
    fn execute_hybrid_aggregation_restrictions_report_clear_messages() {
        let (storage, _dir) = setup_storage();
        let ex = Executor::new(&storage);

        // FIND-316: LIMIT/OFFSET with aggregation now paginate the output
        // groups (covered by `execute_hybrid_aggregation_paginates_groups`);
        // an unknown HAVING field still fails loud at the HAVING clause.
        let err = ex
            .execute_hybrid("SELECT COUNT(*) FROM Invoice HAVING nope > 1")
            .unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(
                    msg,
                    "invalid HAVING clause: requires at least one aggregate function and a field that is an aggregate output name or a group field"
                );
                assert_eq!(line, 1);
                assert_eq!(col, 30, "1-based: points at the HAVING clause");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }

        // AS OF with aggregation: position points at the AS OF clause.
        let err = ex
            .execute_hybrid("SELECT COUNT(*) FROM Invoice AS OF 5")
            .unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(msg, "AS OF is not supported with aggregation queries");
                assert_eq!(line, 1);
                assert_eq!(col, 30, "1-based: points at the AS OF clause");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }

        // Mixed plain fields + aggregates: position points at the statement.
        let err = ex
            .execute_hybrid("SELECT name, COUNT(*) FROM Invoice")
            .unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(
                    msg,
                    "cannot mix plain fields and aggregate functions in SELECT; group keys come from GROUP BY"
                );
                assert_eq!((line, col), (1, 1));
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }

        // GROUP BY without an aggregate.
        let err = ex
            .execute_hybrid("SELECT * FROM Invoice GROUP BY category")
            .unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert_eq!(
                    msg,
                    "invalid GROUP BY clause: requires at least one aggregate function (COUNT/SUM/AVG/MIN/MAX), distinct fields, and no field colliding with an aggregate output name"
                );
                assert_eq!((line, col), (1, 23));
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }

        // GROUP BY on the FROM/MATCH surface (aggregation is a SELECT surface).
        let err = ex
            .execute_hybrid("FROM Invoice GROUP BY category")
            .unwrap_err();
        match err {
            Error::IqlParse { msg, .. } => {
                assert_eq!(
                    msg,
                    "aggregation (COUNT/SUM/AVG/MIN/MAX/GROUP BY/HAVING) is only supported in SELECT queries"
                );
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    // ── execute_hybrid: FIND-518 / FIND-519 strictness ─────────────

    /// FIND-518: un `WHERE` mal formado es un error de parseo — la query NO
    /// puede ejecutarse como un escaneo sin filtro (que materializaba todos
    /// los nodos en RAM antes de filtrar).
    #[test]
    fn malformed_where_is_a_parse_error_not_an_unfiltered_scan() {
        let (storage, _dir) = setup_storage();
        insert_ranked_node(&storage, 1, 1);
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("FROM Doc WHERE n =").unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert!(msg.contains("WHERE"), "message must mention WHERE: {msg}");
                assert_eq!((line, col), (1, 10), "1-based: points at the WHERE clause");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    /// FIND-519: el trailing input es un error de parseo, no un descarte
    /// silencioso.
    #[test]
    fn trailing_input_is_a_parse_error() {
        let (storage, _dir) = setup_storage();
        insert_ranked_node(&storage, 1, 1);
        let ex = Executor::new(&storage);
        let err = ex.execute_hybrid("FROM Doc p garbage").unwrap_err();
        match err {
            Error::IqlParse { msg, line, col } => {
                assert!(
                    msg.contains("trailing"),
                    "message must mention the trailing input: {msg}"
                );
                assert_eq!((line, col), (1, 12), "1-based: points at the trailing text");
            }
            other => panic!("expected IqlParse, got {other:?}"),
        }
    }

    #[test]
    fn read_only_write_statements_fail_before_in_memory_mutations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        {
            let writable = StorageEngine::open_with_config(
                path,
                Some(Config {
                    backend_kind: BackendKind::InMemory,
                    ..Default::default()
                }),
            )
            .expect("open writable");
            let mut n1 = UnifiedNode::new(1);
            n1.set_field("type", FieldValue::String("Doc".into()));
            let mut n2 = UnifiedNode::new(2);
            n2.set_field("type", FieldValue::String("Doc".into()));
            writable.insert(&n1).unwrap();
            writable.insert(&n2).unwrap();
        }

        let ro_storage = StorageEngine::open_with_config(
            path,
            Some(Config {
                backend_kind: BackendKind::InMemory,
                read_only: true,
                ..Default::default()
            }),
        )
        .expect("open read-only");
        let ex = Executor::new(&ro_storage);

        let before_labels = ro_storage.indexes.label_intern.lock().len();

        let err_insert = ex
            .execute_statement(Statement::Insert(InsertStatement {
                node_id: 3,
                node_type: "Doc".into(),
                fields: BTreeMap::new(),
                vector: None,
            }))
            .expect_err("INSERT must fail in read-only mode");
        assert!(
            matches!(err_insert, Error::Validation { .. }),
            "{err_insert:?}"
        );

        let err_relate = ex
            .execute_statement(Statement::Relate(RelateStatement {
                source_id: 1,
                target_id: 2,
                label: "SHOULD_NOT_INTERN".into(),
                weight: None,
            }))
            .expect_err("RELATE must fail before interning labels");
        assert!(
            matches!(err_relate, Error::Validation { .. }),
            "{err_relate:?}"
        );

        assert_eq!(
            ro_storage.indexes.label_intern.lock().len(),
            before_labels,
            "read-only RELATE must not mutate label_intern in memory"
        );
    }

    /// FIND-561: the result ceiling is enforced by **measurement** (the bytes of
    /// the rows actually materialized), not by the plan estimate — a `LIMIT`
    /// after a big scan must not be rejected by a pessimistic estimate.
    #[test]
    fn f561_result_budget_trips_above_the_ceiling() {
        let mut budget = ResultBudget::new(100);
        budget.add(60).expect("60 of 100 fits");
        let err = budget
            .add(60)
            .expect_err("120 > 100 must fail (back-pressure)");
        assert!(
            matches!(err, Error::ResourceLimit(_)),
            "the ceiling must be a ResourceLimit, got {err:?}"
        );
        assert!(err.to_string().contains("materialization cap"), "{err}");
    }

    /// FIND-561 (P2-01 Required): proving the struct is not proving the wiring —
    /// a change that drops `result_budget.add` from `execute_plan` must fail.
    #[test]
    fn f561_execute_plan_rejects_a_result_above_the_injected_cap() {
        use crate::query::{LogicalOperator, LogicalPlan};

        let (storage, _dir) = setup_storage();
        let mut node = UnifiedNode::new(1);
        node.relational
            .insert("type".into(), FieldValue::String("Doc".into()));
        storage.insert(&node).expect("insert");

        let ex = Executor::new(&storage);
        let plan = LogicalPlan {
            operators: vec![LogicalOperator::Scan {
                entity: "Doc".into(),
            }],
            temperature: 0.0,
            enforce_role: None,
            search_profile: None,
        };
        let err = ex
            .execute_plan_with_cap(plan, 1)
            .expect_err("a 1-byte cap must reject one materialized row");
        assert!(
            matches!(err, Error::ResourceLimit(_)),
            "the real execute path must charge the budget, got {err:?}"
        );
    }
}
