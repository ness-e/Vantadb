//! IQL bridge over the core query engine (FIND-285).
//!
//! `vanta-memory` owns no query language: IQL is lexed, parsed and executed by
//! the core (`vantadb::executor::parse_iql` → `Embedded::query`). This module
//! only **delegates** — it adds the memory-side contract the raw core call
//! lacks: namespace scoping (no cross-namespace leak), read-only enforcement,
//! and [`MemoryRecord`] results instead of raw `NodeRecord`s carrying the
//! internal `__vanta_*` fields (`query-dsl.md` R-4: one grammar, the core's).
//!
//! Memories are reachable from IQL without migration: every namespace is a
//! sanitized IQL table (MCP-29, `src/physical_plan/scan.rs`), so
//! `FROM l1_<session>` scans that namespace's records.
//!
//! # Accepted statements
//!
//! Only shapes whose rows still carry a record's addressing fields:
//!
//! - `FROM`/`MATCH <table> [WHERE …] [AS OF …] [LIMIT/OFFSET …]` (no `FETCH`);
//! - `SELECT * FROM <table> …` (a named projection is rejected).
//!
//! A named projection emits the core's `Project` operator, which keeps only the
//! projected fields plus a small system allowlist — neither
//! `__vanta_namespace` nor `__vanta_key` survives, so the row could not be
//! resolved back to a record. Aggregates (`COUNT(*)`, `GROUP BY`) are rejected
//! for the same reason: their rows are synthetic. Both are answered by
//! `Embedded::query` directly.
//!
//! # Measured limits
//!
//! - The returned [`MemoryRecord`] is the **SDK persistence record**
//!   (`vantadb::sdk::MemoryRecord`), not `core::abstractions::MemoryRecord`
//!   (the parsed L1 envelope). Rows are re-read with `Embedded::get`, so the
//!   core's read semantics apply: TTL eviction and live-only filtering.
//! - `AS OF` narrows by validity window, but the payload returned is the
//!   record's **current** content (`get`), not a historical snapshot.
//! - `Embedded::list`'s semantic post-filters (supersession, quarantine) are
//!   **not** applied: a superseded record is still returned. `list` is the
//!   semantic surface, IQL the low-level one.
//! - Rows that are not records of `namespace` are dropped — including graph
//!   nodes reached by a `SIGUE` traversal, and any row from a namespace whose
//!   sanitized table collides with the requested one.
//! - **`JOIN` resolves the addressing fields through the merge's left
//!   priority** (`src/physical_plan/join.rs`): the namespace table must be on
//!   the left, or — if that row already carries another table's
//!   `__vanta_namespace` — the joined row is dropped as foreign.
//! - **The scope filter runs after the core's `LIMIT`.** With a colliding table
//!   name a page can come back short (even empty) while the namespace still has
//!   rows; page with `OFFSET` instead of relying on a full page.
//! - Add `LIMIT`: without it the statement scans the whole namespace and every
//!   hit costs one `get`.

use thiserror::Error;

use vantadb::error::Error;
use vantadb::sdk::{
    Embedded, Fields, MemoryRecord, QueryResult, Value, FIELD_KEY, FIELD_NAMESPACE,
};

/// Errors surfaced by the IQL bridge.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum IqlError {
    /// Parse or execution error from the core (the parser's positioned
    /// `IqlParse`, or an engine error raised while running the statement).
    #[error("vantadb: {0}")]
    Vanta(#[from] Error),
    /// The statement was not a read. Memory writes go through the L1 writer
    /// (dedup, scoring, provenance); an IQL `INSERT`/`UPDATE`/`DELETE` would
    /// bypass every one of those invariants.
    #[error(
        "IQL statement rejected: the memory query bridge is read-only (use SELECT/FROM/MATCH)"
    )]
    NotReadOnly,
    /// The statement is a read whose rows are not whole memory records (named
    /// projection, `FETCH`, aggregation). Those rows lose the addressing
    /// fields the bridge resolves them by; use `Embedded::query` for them.
    #[error(
        "IQL statement rejected: only whole-record row reads are bridged (no SELECT <field>/FETCH, no aggregation)"
    )]
    UnsupportedShape,
}

/// Execute an IQL read over one memory namespace and return its records.
///
/// `statement` is handed to the core verbatim (no rewriting, no second
/// grammar); it is expected to `FROM`/`SELECT *`/`MATCH` the sanitized table of
/// `namespace` (`l1/<session>` → `l1_<session>`), plus any condition the core
/// grammar supports for that shape. Results are then scoped to `namespace` and
/// re-read as [`MemoryRecord`]s, so a statement that reaches other namespaces
/// (or the graph) cannot leak them.
///
/// # Errors
///
/// [`IqlError::NotReadOnly`] for a write statement (checked before execution,
/// so nothing is mutated), [`IqlError::UnsupportedShape`] for a read whose rows
/// are not whole records, and [`IqlError::Vanta`] for core parse/execution
/// failures.
pub fn iql(db: &Embedded, namespace: &str, statement: &str) -> Result<Vec<MemoryRecord>, IqlError> {
    let trimmed = statement.trim_start();

    // Shape guard runs BEFORE execution: an IQL write would land straight in
    // storage, past the L1 writer's dedup/scoring/provenance, and a projected
    // or aggregated row would arrive with nothing to resolve it back to.
    match vantadb::executor::parse_iql(trimmed)? {
        // `FROM`/`MATCH` without `FETCH` keeps the node's addressing fields.
        vantadb::query::Statement::Query(query) if query.fetch.is_none() => {}
        // `SELECT *` parses to empty projections; aggregates build synthetic
        // rows with no namespace and no key.
        vantadb::query::Statement::Select(select)
            if select.projections.is_empty() && select.aggregates.is_empty() => {}
        vantadb::query::Statement::Select(_) | vantadb::query::Statement::Query(_) => {
            return Err(IqlError::UnsupportedShape)
        }
        _ => return Err(IqlError::NotReadOnly),
    }

    let keys = match db.query(trimmed)? {
        QueryResult::Read(nodes) => nodes
            .iter()
            .filter(|node| string_field(&node.fields, FIELD_NAMESPACE) == Some(namespace))
            .filter_map(|node| string_field(&node.fields, FIELD_KEY).map(str::to_owned))
            .collect::<Vec<_>>(),
        // Unreachable behind the guard; kept exhaustive on purpose.
        // TODO(core): `QueryResult` is not `#[non_exhaustive]`, so this match
        // carries no `_` and breaks `vanta-memory` if the core adds a variant
        // (api-contract.md R-6) — deuda declarada en FIND-285.
        QueryResult::Write { .. } => return Err(IqlError::NotReadOnly),
        // The engine declined to materialise a low-confidence context: no rows.
        QueryResult::StaleContext { .. } => Vec::new(),
    };

    // ponytail: one `get` per hit — the `Embedded` SDK surface has no batch
    // read. A statement without LIMIT fans out to the whole namespace; the
    // caller bounds it with LIMIT.
    let mut records = Vec::with_capacity(keys.len());
    for key in keys {
        if let Some(record) = db.get(namespace, &key)? {
            records.push(record);
        }
    }
    Ok(records)
}

/// Read a string-typed field out of a node's relational map.
fn string_field<'a>(fields: &'a Fields, name: &str) -> Option<&'a str> {
    match fields.get(name) {
        Some(Value::String(value)) => Some(value.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vantadb::config::Config;
    use vantadb::sdk::{MemoryInput, MemoryMetadata, NodeInput};
    use vantadb::storage::BackendKind;

    fn db() -> Embedded {
        Embedded::open_with_config(Config {
            backend_kind: BackendKind::InMemory,
            ..Config::default()
        })
        .expect("open in-memory db")
    }

    /// Write one memory record with a single `kind` metadata field.
    fn put(db: &Embedded, namespace: &str, key: &str, payload: &str) {
        db.put(MemoryInput {
            namespace: namespace.to_string(),
            key: key.to_string(),
            payload: payload.to_string(),
            metadata: MemoryMetadata::from([(
                "kind".to_string(),
                Value::String("note".to_string()),
            )]),
            ..Default::default()
        })
        .expect("put memory record");
    }

    fn keys(records: &[MemoryRecord]) -> Vec<&str> {
        records.iter().map(|record| record.key.as_str()).collect()
    }

    #[test]
    fn iql_reads_only_the_requested_namespace() {
        let db = db();
        put(&db, "l1/alpha", "r1", "dark mode preference");
        put(&db, "l1/beta", "r2", "dark mode preference");

        let got = iql(&db, "l1/alpha", r#"FROM l1_alpha WHERE kind = "note""#).expect("iql read");

        assert_eq!(keys(&got), ["r1"], "only the scoped namespace is returned");
        assert_eq!(got[0].payload, "dark mode preference");
        assert_eq!(got[0].namespace, "l1/alpha");
    }

    /// The scope filter is load-bearing: `l1/a` and `l1_a` sanitize to the same
    /// IQL table and the SAME key exists in both, so the scan returns two rows
    /// that `db.get` alone cannot tell apart (the key resolves in either
    /// namespace). Only the filter separates them.
    #[test]
    fn iql_scope_filter_separates_namespaces_that_sanitize_alike() {
        let db = db();
        put(&db, "l1/a", "same", "one");
        put(&db, "l1_a", "same", "two");

        let slash = iql(&db, "l1/a", "FROM l1_a").expect("read l1/a");
        assert_eq!(
            slash.len(),
            1,
            "same key in the colliding namespace is dropped"
        );
        assert_eq!(slash[0].payload, "one");

        let underscore = iql(&db, "l1_a", "FROM l1_a").expect("read l1_a");
        assert_eq!(
            underscore.len(),
            1,
            "same key in the colliding namespace is dropped"
        );
        assert_eq!(underscore[0].payload, "two");
    }

    /// MCP-29 collision policy: a table name is the union of the graph type and
    /// the namespace, so graph nodes come back from the scan without a
    /// namespace and must be dropped.
    #[test]
    fn iql_scope_filter_drops_graph_nodes_sharing_the_table_name() {
        let db = db();
        put(&db, "l1_alpha", "r1", "memory row");

        let mut graph_node = NodeInput::new(7);
        graph_node
            .fields
            .insert("type".to_string(), Value::String("l1_alpha".to_string()));
        db.insert_node(graph_node).expect("insert graph node");

        let got = iql(&db, "l1_alpha", "FROM l1_alpha").expect("read");

        assert_eq!(keys(&got), ["r1"], "graph nodes carry no memory record");
    }

    #[test]
    fn iql_rejects_write_statements_before_executing_them() {
        let db = db();

        let err = iql(
            &db,
            "l1/alpha",
            r#"INSERT NODE#12345678901234567890 TYPE probe { name: "x" }"#,
        )
        .expect_err("writes are rejected");

        assert!(matches!(err, IqlError::NotReadOnly), "got {err:?}");
        // The statement never reached storage: the probe type has no nodes.
        match db.query("FROM probe").expect("core query") {
            QueryResult::Read(nodes) => {
                assert!(nodes.is_empty(), "rejected write must not persist")
            }
            other => panic!("expected Read, got {other:?}"),
        }
    }

    /// A named projection emits `Project`, which drops `__vanta_namespace` and
    /// `__vanta_key`; the bridge must say so instead of returning an empty list.
    #[test]
    fn iql_rejects_named_projection() {
        let db = db();
        put(&db, "l1/alpha", "r1", "dark mode preference");

        let err = iql(&db, "l1/alpha", "SELECT payload FROM l1_alpha")
            .expect_err("projection drops the addressing fields");

        assert!(matches!(err, IqlError::UnsupportedShape), "got {err:?}");
    }

    /// `FETCH` is the `FROM`/`MATCH` spelling of a projection and loses exactly
    /// the same addressing fields.
    #[test]
    fn iql_rejects_fetch_projection() {
        let db = db();
        put(&db, "l1/alpha", "r1", "dark mode preference");

        let err = iql(&db, "l1/alpha", "FROM l1_alpha FETCH payload")
            .expect_err("FETCH drops the addressing fields");

        assert!(matches!(err, IqlError::UnsupportedShape), "got {err:?}");
    }

    /// Aggregates are answerable — by the core, not as memory records.
    #[test]
    fn iql_rejects_aggregates_the_core_can_answer() {
        let db = db();
        put(&db, "l1/alpha", "r1", "dark mode preference");

        match db
            .query("SELECT COUNT(*) FROM l1_alpha")
            .expect("core aggregate")
        {
            QueryResult::Read(rows) => assert_eq!(rows.len(), 1, "one synthetic aggregate row"),
            other => panic!("expected Read, got {other:?}"),
        }

        let err = iql(&db, "l1/alpha", "SELECT COUNT(*) FROM l1_alpha").expect_err("aggregates");
        assert!(matches!(err, IqlError::UnsupportedShape), "got {err:?}");
    }

    #[test]
    fn iql_propagates_core_parse_errors() {
        let db = db();
        let err = iql(&db, "l1/alpha", "FROM").expect_err("invalid IQL");
        assert!(matches!(err, IqlError::Vanta(_)), "got {err:?}");
    }

    /// Declared limit: supersession is a semantic post-filter of `list`, so the
    /// low-level IQL surface still sees the superseded row.
    #[test]
    fn iql_does_not_apply_supersession() {
        let db = db();
        put(&db, "l1/alpha", "old", "dark mode preference");
        put(&db, "l1/alpha", "new", "dark mode preference, revised");
        db.supersede("l1/alpha", "old", "new").expect("supersede");

        let got = iql(&db, "l1/alpha", "FROM l1_alpha").expect("read");

        assert_eq!(keys(&got).len(), 2, "both rows stay visible to IQL");
    }
}
