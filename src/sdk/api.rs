//! Public SDK surface for `Embedded`.
//!
//! Domain modules split from the original `api.rs` god-file (REVIEW-12,
//! 2026-08-30). Each submodule owns one concern:
//!
//! - [`memory`] — record CRUD (put/get/delete), bulk import, TTL purge, supersession
//! - [`graph`] — direct node/edge operations, IQL execution, segment optimizer
//! - [`namespaces`] — namespace listing, cursor pagination, per-namespace stats
//! - [`search`] — vector similarity (`search_vector`, `similar_to_key`)
//! - [`admin`] — index rebuild, WAL/flush/compact, capability introspection
//!
//! The `BulkImportReport` struct (the only public symbol previously re-exported
//! from this module) is preserved at the same path so the SDK surface is
//! unchanged.

pub mod admin;
pub mod graph;
pub mod memory;
pub mod namespaces;
pub mod search;
pub mod sharing;

// Re-export the only public symbol from the legacy god-file at the same path.
pub use memory::BulkImportReport;

#[cfg(test)]
mod tests {
    use super::super::builder::Embedded;
    use super::super::serialization::now_ms;
    use super::super::types::*;
    use crate::config::Config;
    use crate::error::Error;
    use crate::node::DistanceMetric;

    fn make_embedded(read_only: bool) -> Embedded {
        let config = Config {
            storage_path: ":memory:".into(),
            backend_kind: crate::BackendKind::InMemory,
            read_only,
            ..Default::default()
        };
        Embedded::open_with_config(config).expect("open in-memory Embedded")
    }

    #[test]
    fn test_capabilities_default() {
        let db = make_embedded(false);
        let caps = db.capabilities();
        assert_eq!(caps.runtime_profile, RuntimeProfile::Performance);
        assert!(caps.persistence);
        assert!(caps.vector_search);
        assert!(caps.iql_queries);
        assert!(!caps.read_only);
    }

    #[test]
    fn test_capabilities_read_only() {
        let db = make_embedded(true);
        let caps = db.capabilities();
        assert!(caps.read_only);
    }

    #[test]
    fn test_capabilities_clone() {
        let db = make_embedded(false);
        let caps = db.capabilities();
        let cloned = caps.clone();
        assert_eq!(caps.runtime_profile, cloned.runtime_profile);
        assert_eq!(caps.read_only, cloned.read_only);
    }

    #[test]
    fn test_check_read_only_passes() {
        let db = make_embedded(false);
        assert!(db.check_read_only().is_ok());
    }

    #[test]
    fn test_check_read_only_errors() {
        let db = make_embedded(true);
        let err = db.check_read_only().unwrap_err();
        match err {
            Error::Validation { field, .. } => assert_eq!(field, "read_only"),
            _ => panic!("expected Validation"),
        }
    }

    #[test]
    fn test_put_blocked_when_read_only() {
        let db = make_embedded(true);
        let input = MemoryInput::new("ns", "k", "v");
        let err = db.put(input).unwrap_err();
        match err {
            Error::Validation { field, .. } => assert_eq!(field, "read_only"),
            _ => panic!("expected Validation for read_only"),
        }
    }

    #[test]
    fn test_search_vector_empty_input() {
        let db = make_embedded(false);
        let hits = db.search_vector(&[], 5).unwrap();
        assert!(hits.is_empty());
    }

    #[test]
    fn test_search_vector_zero_topk() {
        let db = make_embedded(false);
        let hits = db.search_vector(&[1.0, 0.0], 0).unwrap();
        assert!(hits.is_empty());
    }

    /// FIND-487: a query vector whose length differs from the index's is a
    /// caller mistake, not "nothing matched" — it used to return an empty
    /// result set (the mismatch candidates are dropped by the NaN sentinel),
    /// so the caller read it as a successful search that found nothing.
    #[test]
    fn test_search_vector_rejects_wrong_dimension() {
        let db = make_embedded(false);
        db.insert_node(NodeInput {
            id: 1,
            content: Some("hello".into()),
            vector: Some(vec![1.0, 0.0, 0.0, 0.0]),
            fields: Fields::new(),
        })
        .expect("insert a 4-dim node");

        let err = db.search_vector(&[1.0, 0.0], 5).unwrap_err();
        match err {
            Error::DimensionMismatch { expected, got } => {
                assert_eq!(expected, 4, "the index holds 4-dim vectors");
                assert_eq!(got, 2, "the query vector has 2 dims");
            }
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    /// FIND-488: inserting a vector of a dimension the index does not hold is
    /// rejected at the entry point. It used to be accepted and then silently
    /// dropped at query time, so the node was invisible to search.
    #[test]
    fn test_insert_node_rejects_wrong_dimension() {
        let db = make_embedded(false);
        db.insert_node(NodeInput {
            id: 1,
            content: Some("first".into()),
            vector: Some(vec![1.0, 0.0, 0.0, 0.0]),
            fields: Fields::new(),
        })
        .expect("insert a 4-dim node");

        let err = db
            .insert_node(NodeInput {
                id: 2,
                content: Some("second".into()),
                vector: Some(vec![1.0, 0.0]),
                fields: Fields::new(),
            })
            .unwrap_err();
        match err {
            Error::DimensionMismatch { expected, got } => {
                assert_eq!(expected, 4, "the index holds 4-dim vectors");
                assert_eq!(got, 2, "the inserted vector has 2 dims");
            }
            other => panic!("expected DimensionMismatch, got {other:?}"),
        }
    }

    #[test]
    fn test_insert_node_no_engine() {
        let db = make_embedded(false);
        let input = NodeInput {
            id: 1,
            content: Some("hello".into()),
            vector: None,
            fields: Fields::new(),
        };
        // Without an open engine this will surface an engine-handle error —
        // valid outcome is `Err`, but in-memory :memory: may succeed depending on
        // the backend. Either is acceptable; we just need no panic.
        let _ = db.insert_node(input);
    }

    #[test]
    fn test_get_node_no_engine() {
        let db = make_embedded(false);
        // :memory: returns Ok(None) for unknown ids, no panic either way.
        let _ = db.get_node(999);
    }

    #[test]
    fn test_delete_node_no_engine() {
        let db = make_embedded(false);
        let _ = db.delete_node(999, "test reason");
    }

    #[test]
    fn test_put_no_engine() {
        let db = make_embedded(false);
        let input = MemoryInput::new("ns", "k", "v");
        // test_empty opens an in-memory engine — put should succeed.
        let r = db.put(input);
        assert!(r.is_ok());
    }

    #[test]
    fn test_put_batch_no_engine() {
        let db = make_embedded(false);
        let inputs = vec![MemoryInput::new("ns", "k1", "v1")];
        let r = db.put_batch(inputs);
        assert!(r.is_ok());
    }

    #[test]
    fn test_put_batch_upfront_validation_writes_nothing() {
        // FIND-221: shape validation runs over the whole batch before any
        // chunk commits — a batch rejected here must leave zero records.
        let db = make_embedded(false);
        let inputs = vec![
            MemoryInput::new("ns", "k1", "v1"),
            MemoryInput::new("bad ns!", "k2", "v2"),
        ];
        let r = db.put_batch(inputs);
        assert!(r.is_err(), "invalid namespace must reject the batch");
        assert!(
            db.get("ns", "k1").expect("get").is_none(),
            "upfront rejection must not commit earlier inputs"
        );
    }

    #[test]
    fn test_put_batch_valid_writes_all() {
        let db = make_embedded(false);
        let inputs = vec![
            MemoryInput::new("ns", "k1", "v1"),
            MemoryInput::new("ns", "k2", "v2"),
        ];
        let records = db.put_batch(inputs).expect("valid batch commits");
        assert_eq!(records.len(), 2);
        assert_eq!(db.get("ns", "k1").expect("get").expect("k1").payload, "v1");
        assert_eq!(db.get("ns", "k2").expect("get").expect("k2").payload, "v2");
    }

    #[test]
    fn test_get_no_engine() {
        let db = make_embedded(false);
        let _ = db.get("ns", "k");
    }

    #[test]
    fn test_delete_memory_no_engine() {
        let db = make_embedded(false);
        let _ = db.delete("ns", "k");
    }

    #[test]
    fn test_list_namespaces_no_engine() {
        let db = make_embedded(false);
        let namespaces = db.list_namespaces().unwrap();
        assert!(namespaces.is_empty());
    }

    #[test]
    fn test_list_no_engine() {
        let db = make_embedded(false);
        let page = db.list("ns", MemoryListOptions::default()).unwrap();
        assert!(page.records.is_empty());
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn test_rebuild_index_no_engine() {
        let db = make_embedded(false);
        let _ = db.rebuild_index();
    }

    #[test]
    fn test_reindex_hnsw_from_text_no_engine() {
        let db = make_embedded(false);
        let _ = db.reindex_hnsw_from_text("ns", None);
    }

    #[test]
    fn test_compact_layout_no_engine() {
        let db = make_embedded(false);
        let _ = db.compact_layout();
    }

    #[test]
    fn test_flush_no_engine() {
        let db = make_embedded(false);
        let _ = db.flush();
    }

    #[test]
    fn test_compact_wal_no_engine() {
        let db = make_embedded(false);
        let _ = db.compact_wal();
    }

    #[test]
    fn test_purge_expired_no_engine() {
        let db = make_embedded(false);
        let _ = db.purge_expired();
    }

    #[test]
    fn test_purge_expired_after_reopen_with_indexed_payload() {
        // ensure purge_expired runs end-to-end on an in-memory store with one
        // record whose TTL has already lapsed.
        let db = make_embedded(false);
        let input = MemoryInput {
            namespace: "ns".into(),
            key: "k".into(),
            payload: "payload".into(),
            metadata: Fields::new(),
            vector: None,
            sparse_vector: None,
            ttl_ms: Some(1),
            ..Default::default()
        };
        let record = db.put(input).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let purged = db.purge_expired().unwrap();
        assert!(purged >= 1);
        assert!(db.get("ns", &record.key).unwrap().is_none());
    }

    // ── WIRE-04: namespace default TTL (Config::memory_default_ttl_ms) ──

    /// Embedded over a temp dir with a namespace→default-TTL map; the caller
    /// keeps the temp dir alive.
    fn make_embedded_with_default_ttl(dir: &std::path::Path, defaults: &[(&str, u64)]) -> Embedded {
        let config = Config {
            storage_path: dir.to_string_lossy().into_owned(),
            memory_default_ttl_ms: defaults
                .iter()
                .map(|(ns, ms)| (ns.to_string(), *ms))
                .collect(),
            ..Default::default()
        };
        Embedded::open_with_config(config).expect("open Embedded with defaults")
    }

    /// Wait (bounded) until `get` hides the record; fails the test if it never does.
    fn expect_read_hidden(db: &Embedded, namespace: &str, key: &str) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if db.get(namespace, key).unwrap().is_none() {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "record {namespace}/{key} must be read-hidden after its TTL lapses"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn default_ttl_applies_when_input_omits_ttl() {
        let dir = tempfile::tempdir().unwrap();
        let db = make_embedded_with_default_ttl(dir.path(), &[("notes", 40)]);
        let before = now_ms();

        let record = db
            .put(MemoryInput::new("notes", "k1", "remember me"))
            .expect("put");

        let expires = record.expires_at_ms.expect("default TTL must be applied");
        assert!(
            expires >= before + 40 && expires <= now_ms() + 40,
            "expires_at_ms must be resolved from the namespace default"
        );
        expect_read_hidden(&db, "notes", "k1");
        assert!(
            db.purge_expired().unwrap() >= 1,
            "defaulted TTL must flow through the purge path"
        );
    }

    #[test]
    fn default_ttl_ignores_namespaces_without_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let db = make_embedded_with_default_ttl(dir.path(), &[("notes", 40)]);

        let record = db
            .put(MemoryInput::new("other", "k1", "no ttl here"))
            .expect("put");

        assert!(
            record.expires_at_ms.is_none(),
            "namespaces without a configured default must never expire"
        );
    }

    #[test]
    fn explicit_ttl_overrides_namespace_default() {
        let dir = tempfile::tempdir().unwrap();
        let db = make_embedded_with_default_ttl(dir.path(), &[("notes", 40)]);

        let mut input = MemoryInput::new("notes", "k1", "explicit wins");
        input.ttl_ms = Some(60_000);
        let record = db.put(input).expect("put");

        let expires = record.expires_at_ms.expect("explicit ttl present");
        assert!(
            expires > now_ms() + 30_000,
            "explicit ttl_ms must override the namespace default, got {expires}"
        );
    }

    #[test]
    fn put_batch_applies_namespace_default_ttl() {
        let dir = tempfile::tempdir().unwrap();
        let db = make_embedded_with_default_ttl(dir.path(), &[("notes", 60_000)]);

        let records = db
            .put_batch(vec![MemoryInput::new("notes", "b1", "batch default")])
            .expect("put_batch");

        assert!(
            records[0].expires_at_ms.is_some(),
            "put_batch must apply the namespace default too"
        );
    }

    #[test]
    fn default_ttl_is_not_backfilled_on_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();

        // Phase 1: no default configured — the record must stay non-expiring.
        {
            let db = Embedded::open(&path).expect("open without defaults");
            let record = db
                .put(MemoryInput::new("notes", "old", "pre-config"))
                .expect("put");
            assert!(record.expires_at_ms.is_none());
        }

        // Phase 2: reopen WITH a default — only new writes inherit it.
        let db = make_embedded_with_default_ttl(&path, &[("notes", 60_000)]);
        let old = db.get("notes", "old").expect("get").expect("still there");
        assert!(
            old.expires_at_ms.is_none(),
            "existing records must never be backfilled with the new default"
        );

        let new = db
            .put(MemoryInput::new("notes", "new", "post-config"))
            .expect("put");
        assert!(
            new.expires_at_ms.is_some(),
            "writes after the config change must inherit the default"
        );
    }

    #[test]
    fn test_add_edge_no_engine() {
        let db = make_embedded(false);
        let _ = db.add_edge(1, 2, "rel", None, None);
    }

    fn make_embedded_real() -> Embedded {
        let config = Config {
            storage_path: ":memory:".into(),
            backend_kind: crate::BackendKind::InMemory,
            ..Default::default()
        };
        Embedded::open_with_config(config).expect("open in-memory Embedded")
    }

    fn insert_node_input(id: u128) -> NodeInput {
        NodeInput {
            id,
            content: Some(format!("node-{id}")),
            vector: None,
            fields: Fields::new(),
        }
    }

    #[test]
    fn test_add_edge_with_timestamp_persists_both_nodes() {
        let db = make_embedded_real();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        db.insert_node(insert_node_input(11)).unwrap();
        db.insert_node(insert_node_input(22)).unwrap();
        db.add_edge(11, 22, "links_to", None, Some(ts)).unwrap();
        let a = db.get_node(11).unwrap().unwrap();
        let b = db.get_node(22).unwrap().unwrap();
        assert_eq!(a.edges.len(), 1);
        assert_eq!(b.edges.len(), 1);
        assert_eq!(a.edges[0].created_at_ms, ts);
        assert_eq!(b.edges[0].created_at_ms, ts);
        assert!(!a.edges[0].reverse);
        assert!(b.edges[0].reverse);
        // Both halves share the whole effective validity window, not just ts.
        assert_eq!(a.edges[0].valid_at_ms, b.edges[0].valid_at_ms);
        assert_eq!(a.edges[0].invalid_at_ms, b.edges[0].invalid_at_ms);
        assert_eq!(
            a.edges[0].valid_at_ms, ts,
            "valid_at defaults to created_at (ADR-0046 §D8)"
        );
    }

    #[test]
    fn test_add_edge_default_timestamp_now() {
        let db = make_embedded_real();
        db.insert_node(insert_node_input(31)).unwrap();
        db.insert_node(insert_node_input(32)).unwrap();
        let before = now_ms();
        db.add_edge(31, 32, "rel", None, None).unwrap();
        let after = now_ms();
        let a = db.get_node(31).unwrap().unwrap();
        let ts = a.edges[0].created_at_ms;
        assert!(
            ts >= before && ts <= after,
            "ts={ts}, before={before}, after={after}"
        );
    }

    #[test]
    fn test_query_no_engine() {
        let db = make_embedded(false);
        let res = db.query("SELECT * FROM Node");
        // :memory: backend may either succeed (empty result) or surface an
        // engine error; both are acceptable, no panic either way.
        let _ = res;
    }

    #[test]
    fn test_core02_collect_restore_graph_roundtrip() {
        // CORE-02: collect_graph_nodes → restore_graph_nodes round-trip on
        // an empty in-memory store. Should be a no-op (0 nodes), confirming
        // the engine handle is wired and no panic on empty input.
        let db = make_embedded_real();
        let collected = db.collect_graph_nodes().unwrap();
        assert!(collected.is_empty());
        let restored = db.restore_graph_nodes(collected).unwrap();
        assert_eq!(restored, 0);
    }

    #[test]
    fn test_core02_collect_restore_preserves_edge_properties_and_window() {
        // CORE-02 roundtrip with the SCH-09 edge metadata: properties and the
        // valid-time window must survive collect_graph_nodes →
        // restore_graph_nodes on both halves of a pair.
        let db = make_embedded_real();
        db.insert_node(insert_node_input(1)).unwrap();
        db.insert_node(insert_node_input(2)).unwrap();
        let engine = db.engine_handle().unwrap();
        for (id, target, reverse) in [(1u128, 2u128, false), (2, 1, true)] {
            let mut node = engine.get(id).unwrap().unwrap();
            let mut edge = crate::node::Edge {
                target,
                label_id: engine.intern_label("rel"),
                weight: 0.5,
                reverse,
                created_at_ms: 1000,
                ..Default::default()
            };
            edge.properties.insert(
                "since".into(),
                crate::node::FieldValue::String("2026".into()),
            );
            edge.valid_at_ms = 900;
            edge.invalid_at_ms = Some(2000);
            node.edges.push(edge);
            engine.insert(&node).unwrap();
        }

        let records = db.collect_graph_nodes().unwrap();
        let restored_db = make_embedded_real();
        assert_eq!(restored_db.restore_graph_nodes(records).unwrap(), 2);

        for (id, target, reverse) in [(1u128, 2u128, false), (2, 1, true)] {
            let node = restored_db.get_node(id).unwrap().unwrap();
            let edge = node
                .edges
                .iter()
                .find(|e| e.target == target)
                .expect("edge restored");
            assert_eq!(edge.reverse, reverse);
            assert_eq!(edge.valid_at_ms, 900);
            assert_eq!(edge.invalid_at_ms, Some(2000));
            assert_eq!(
                edge.properties.get("since"),
                Some(&Value::String("2026".into())),
                "properties survive the SDK roundtrip"
            );
        }
    }

    #[test]
    fn test_core02_iql_insert_relate_collected_by_graph_export() {
        // CORE-02: IQL INSERT + RELATE → collect_graph_nodes must observe
        // both nodes + the edge. Validates that the graph-export path does
        // not accidentally skip nodes created via IQL.
        let db = make_embedded_real();
        // Use IQL via the public SDK surface — double-quoted strings are
        // required by the IQL parser (single quotes produce a parse error
        // that `let _ =` would silently ignore, leaving an empty graph).
        db.query("INSERT NODE#100 TYPE Node { content: \"a\" }")
            .expect("IQL insert 100");
        db.query("INSERT NODE#200 TYPE Node { content: \"b\" }")
            .expect("IQL insert 200");
        db.query("RELATE NODE#100 --\"knows\"--> NODE#200")
            .expect("IQL relate");
        let collected = db.collect_graph_nodes().unwrap();
        let ids: std::collections::HashSet<u128> = collected.iter().map(|n| n.id).collect();
        assert!(ids.contains(&100), "missing 100 in {ids:?}");
        assert!(ids.contains(&200), "missing 200 in {ids:?}");
    }

    #[test]
    fn test_operational_metrics_default() {
        let db = make_embedded(false);
        let metrics = db.operational_metrics();
        // operational_metrics is global — startup_ms may be non-zero if
        // another parallel test already opened an engine. Just ensure the
        // snapshot is well-formed and the call doesn't panic.
        // `startup_ms` is u64, so any value is valid; check that struct is populated.
        let _ = metrics.startup_ms;
        // In-memory empty DB has no durable nodes yet, but global snapshot
        // may have been updated by other parallel tests, so we only assert
        // the call succeeded — no strict numeric invariant.
        let _ = metrics.process_rss_bytes;
    }

    #[test]
    fn test_node_input_default_fields() {
        let input = NodeInput::new(0);
        assert_eq!(input.id, 0);
        assert!(input.content.is_none());
        assert!(input.vector.is_none());
        assert!(input.fields.is_empty());
    }

    #[test]
    fn test_node_input_with_content() {
        let mut fields = Fields::new();
        fields.insert("k".into(), Value::String("v".into()));
        let input = NodeInput {
            id: 7,
            content: Some("hi".into()),
            vector: Some(vec![0.1, 0.2, 0.3]),
            fields,
        };
        assert_eq!(input.id, 7);
        assert_eq!(input.content.as_deref(), Some("hi"));
        assert_eq!(input.vector.as_ref().unwrap().len(), 3);
        assert_eq!(input.fields.len(), 1);
    }

    #[test]
    fn test_list_no_trailing_cursor_when_post_filter_exhausts_page() {
        // Regression: a page that becomes non-full after post-filter must not
        // emit a trailing cursor (the dedup pass can leave unique_ids.len()
        // larger than the visible record count).
        let db = make_embedded_real();
        for i in 0..10 {
            let mut fields = Fields::new();
            fields.insert("tag".into(), Value::String("hit".into()));
            let _ = db.put(MemoryInput {
                namespace: "ns".into(),
                key: format!("k{i}"),
                payload: "payload".into(),
                metadata: fields,
                vector: None,
                sparse_vector: None,
                ttl_ms: None,
                ..Default::default()
            });
        }
        let page = db
            .list(
                "ns",
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "tag".into(),
                        op: FilterOp::Eq,
                        value: Value::String("hit".into()),
                    }]),
                    limit: 100,
                    cursor: None,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                },
            )
            .unwrap();
        assert_eq!(page.records.len(), 10);
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn test_list_zero_limit_returns_no_records() {
        // ERR-033: limit=0 means "return no records", not "return one".
        let db = make_embedded_real();
        let page = db
            .list(
                "ns",
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: None,
                    limit: 0,
                    cursor: None,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                },
            )
            .unwrap();
        assert!(page.records.is_empty());
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn test_list_min_confidence_filters_and_rejects_out_of_range() {
        // SCH-07 (ADR-046 §D2): list carries the same opt-in confidence
        // threshold as search (records: default 1.0 asserted + a declared 0.4).
        let db = make_embedded_real();
        db.put(MemoryInput::new("ns", "high", "trusted"))
            .expect("put high");
        db.put(MemoryInput {
            confidence: Some(0.4),
            ..MemoryInput::new("ns", "low", "shaky")
        })
        .expect("put low");

        let page = db
            .list(
                "ns",
                MemoryListOptions {
                    min_confidence: Some(0.5),
                    ..MemoryListOptions::default()
                },
            )
            .expect("list with threshold");
        let keys: Vec<&str> = page.records.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, vec!["high"], "only hits >= threshold: {keys:?}");

        // Boundary: out-of-range / non-finite thresholds are rejected, never
        // clamped (same predicate as search's `validate_search_options`).
        for bad in [1.5_f32, f32::NAN] {
            let err = db
                .list(
                    "ns",
                    MemoryListOptions {
                        min_confidence: Some(bad),
                        ..MemoryListOptions::default()
                    },
                )
                .unwrap_err();
            assert!(
                matches!(err, Error::InvalidInput(ref msg) if msg.contains("min_confidence")),
                "threshold {bad} must be rejected at the boundary, got {err:?}"
            );
        }
    }

    #[test]
    fn test_list_filters_by_list_metadata() {
        let db = make_embedded_real();
        let mut hit = Fields::new();
        hit.insert("tag".into(), Value::String("hit".into()));
        let mut miss = Fields::new();
        miss.insert("tag".into(), Value::String("miss".into()));
        db.put(MemoryInput {
            namespace: "ns".into(),
            key: "k1".into(),
            payload: "a".into(),
            metadata: hit,
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .unwrap();
        db.put(MemoryInput {
            namespace: "ns".into(),
            key: "k2".into(),
            payload: "b".into(),
            metadata: miss,
            vector: None,
            sparse_vector: None,
            ttl_ms: None,
            ..Default::default()
        })
        .unwrap();
        let page = db
            .list(
                "ns",
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: Some(vec![MemoryFilterItem {
                        field: "tag".into(),
                        op: FilterOp::Eq,
                        value: Value::String("hit".into()),
                    }]),
                    limit: 100,
                    cursor: None,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                },
            )
            .unwrap();
        assert_eq!(page.records.len(), 1);
        assert_eq!(page.records[0].key, "k1");
    }

    #[test]
    fn namespace_stats_empty_db_returns_empty_map() {
        let db = make_embedded_real();
        let stats = db.namespace_stats(None).unwrap();
        assert!(stats.is_empty());
    }

    #[test]
    fn namespace_stats_aggregates_count_and_ttl_states() {
        let db = make_embedded_real();
        let _ = db.put(MemoryInput::new("alpha", "k1", "p"));
        let _ = db.put(MemoryInput::new("alpha", "k2", "p"));
        let _ = db.put(MemoryInput::new("beta", "k1", "p"));
        let stats = db.namespace_stats(None).unwrap();
        assert_eq!(stats["alpha"].count, 2);
        assert_eq!(stats["beta"].count, 1);
    }

    #[test]
    fn namespace_stats_respects_custom_window_boundaries() {
        let db = make_embedded_real();
        let _ = db.put(MemoryInput::new("a", "soon", "p"));
        let stats = db.namespace_stats(Some(60_000)).unwrap();
        assert!(stats["a"].count >= 1);
    }

    #[test]
    fn namespace_stats_count_matches_count_method() {
        let db = make_embedded_real();
        let _ = db.put(MemoryInput::new("a", "k1", "p"));
        let _ = db.put(MemoryInput::new("a", "k2", "p"));
        let stats = db.namespace_stats(None).unwrap();
        let count = db.count("a", None).unwrap();
        assert_eq!(stats["a"].count as u64, count);
    }

    #[test]
    fn test_bulk_import_stream_invalid_magic() {
        let db = make_embedded_real();
        let mut bad: &[u8] = b"NOTGOOD\n";
        let err = db.bulk_import_stream(&mut bad).unwrap_err();
        match err {
            Error::Validation { field, .. } => assert_eq!(field, "header"),
            _ => panic!("expected Validation"),
        }
    }

    #[test]
    fn test_bulk_import_stream_jsonl_export_hints_import_file() {
        // FIND-240: a JSONL export (export_all/export_namespace output) fed to
        // bulk_import must name `import_file` in the reason — the magic error
        // alone leaves the user without the inverse operation.
        let db = make_embedded_real();
        let mut jsonl: &[u8] = b"{\"namespace\":\"a\",\"key\":\"k\",\"payload\":\"p\"}\n";
        let err = db.bulk_import_stream(&mut jsonl).unwrap_err();
        match err {
            Error::Validation { field, reason } => {
                assert_eq!(field, "header");
                assert!(
                    reason.contains("import_file"),
                    "magic error must point at import_file for a JSONL export, got: {reason}"
                );
                assert!(
                    reason.contains("invalid magic bytes"),
                    "the original magic error must stay intact, got: {reason}"
                );
            }
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[test]
    fn test_bulk_import_stream_empty_no_engine() {
        // Empty payload is valid format but no records: should succeed with
        // zero counts.
        let db = make_embedded_real();
        let mut payload: Vec<u8> = Vec::new();
        payload.extend_from_slice(b"VDBJSON\n");
        payload.push(0x01);
        payload.extend_from_slice(&0u64.to_le_bytes());
        payload.extend_from_slice(b"[]");
        let r = db.bulk_import_stream(&mut payload.as_slice()).unwrap();
        assert_eq!(r.total_records, 0);
        assert_eq!(r.batches_committed, 0);
    }

    #[test]
    fn test_bulk_import_stream_count_mismatch() {
        let db = make_embedded_real();
        let mut payload: Vec<u8> = Vec::new();
        payload.extend_from_slice(b"VDBJSON\n");
        payload.push(0x01);
        // declared 1, body has 0 records
        payload.extend_from_slice(&1u64.to_le_bytes());
        payload.extend_from_slice(b"[]");
        let err = db.bulk_import_stream(&mut payload.as_slice()).unwrap_err();
        match err {
            Error::Validation { field, .. } => assert_eq!(field, "count"),
            _ => panic!("expected Validation"),
        }
    }

    #[test]
    fn test_bulk_import_roundtrip_addressable_via_memory_get() {
        // MCP-28: bulk-imported records must be addressable via get/list/delete.
        let db = make_embedded_real();
        let inputs = vec![MemoryInput::new("ns", "k1", "p1")];
        let total = inputs.len() as u64;
        let mut payload: Vec<u8> = Vec::new();
        payload.extend_from_slice(b"VDBJSON\n");
        payload.push(0x01);
        payload.extend_from_slice(&total.to_le_bytes());
        payload.extend_from_slice(serde_json::to_vec(&inputs).unwrap().as_slice());
        let r = db.bulk_import_stream(&mut payload.as_slice()).unwrap();
        assert_eq!(r.total_records, 1);
        let got = db.get("ns", "k1").unwrap();
        assert!(got.is_some());
    }

    // ─── WIRE-09: export/import path sandbox (verify, no reimplement) ───
    // `resolve_export_path` (fix fc069a06f) guards export_namespace,
    // export_all e import_file; estos tests lo verifican E2E contra un
    // Embedded real con `export_base_dir`, más el hueco `bulk_import_file`
    // (Prove-It: pasaba el path de usuario directo a File::open, alcanzable
    // desde HTTP import_v2 con format="bulk").

    fn make_embedded_with_base(base: &std::path::Path) -> Embedded {
        let config = Config {
            storage_path: ":memory:".into(),
            backend_kind: crate::BackendKind::InMemory,
            export_base_dir: Some(base.to_path_buf()),
            ..Default::default()
        };
        Embedded::open_with_config(config).expect("open Embedded with base")
    }

    fn write_bulk_file(path: &std::path::Path, inputs: &[MemoryInput]) {
        let mut payload: Vec<u8> = Vec::new();
        payload.extend_from_slice(b"VDBJSON\n");
        payload.push(0x01);
        payload.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
        payload.extend_from_slice(&serde_json::to_vec(inputs).unwrap());
        std::fs::write(path, payload).unwrap();
    }

    #[test]
    fn export_paths_outside_base_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        std::fs::create_dir_all(&base).unwrap();
        let db = make_embedded_with_base(&base);
        // `..` traversal.
        let err = db.export_all("../evil.jsonl").unwrap_err();
        assert!(matches!(err, Error::Validation { .. }), "got: {err}");
        // Absolute path outside the base.
        let outside = dir.path().join("evil.jsonl");
        let err = db.export_all(&outside).unwrap_err();
        assert!(matches!(err, Error::Validation { .. }), "got: {err}");
        assert!(!outside.exists(), "no file may be written outside the base");
        // import_file: same sandbox.
        let err = db.import_file(&outside, false).unwrap_err();
        assert!(matches!(err, Error::Validation { .. }), "got: {err}");
    }

    #[test]
    fn export_paths_inside_base_ok() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        std::fs::create_dir_all(&base).unwrap();
        let db = make_embedded_with_base(&base);
        let rep = db
            .export_all("out.jsonl")
            .expect("relative export inside base");
        assert!(base.join("out.jsonl").exists());
        // Component-wise compare: canonicalize() adds the `\\?\` verbatim
        // prefix on Windows, so plain string prefix-match would misfire.
        let canonical_base = std::fs::canonicalize(&base).unwrap();
        assert!(
            std::path::Path::new(&rep.path).starts_with(&canonical_base),
            "report path must stay under base, got: {}",
            rep.path
        );
    }

    #[test]
    fn export_paths_bulk_import_outside_base_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        std::fs::create_dir_all(&base).unwrap();
        let outside = dir.path().join("evil.vdbdump");
        write_bulk_file(&outside, &[MemoryInput::new("ns", "k1", "p1")]);
        let db = make_embedded_with_base(&base);
        let err = db.bulk_import_file(outside.to_str().unwrap()).unwrap_err();
        assert!(
            matches!(err, Error::Validation { .. }),
            "WIRE-09: bulk import outside base must be rejected, got: {err}"
        );
        assert!(
            db.get("ns", "k1").unwrap().is_none(),
            "nothing may be imported from outside the base"
        );
        // Legit bulk file inside the base still imports.
        let inside = base.join("good.vdbdump");
        write_bulk_file(&inside, &[MemoryInput::new("ns", "k2", "p2")]);
        let r = db
            .bulk_import_file(inside.to_str().unwrap())
            .expect("inside base");
        assert_eq!(r.total_records, 1);
    }

    fn put_mem(db: &Embedded, ns: &str, key: &str, payload: &str) {
        db.put(MemoryInput::new(ns, key, payload)).unwrap();
    }

    #[test]
    fn test_supersede_marks_old_and_leaves_new_intact() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "old", "old payload");
        put_mem(&db, "ns", "new", "new payload");
        db.supersede("ns", "old", "new").unwrap();
        let old = db.get("ns", "old").unwrap().unwrap();
        assert_eq!(old.superseded_by.as_deref(), Some("new"));
        assert!(old.superseded_at_ms.is_some());
        let new = db.get("ns", "new").unwrap().unwrap();
        assert!(new.superseded_by.is_none());
    }

    #[test]
    fn test_supersede_errors_on_missing_keys() {
        let db = make_embedded_real();
        let err = db.supersede("ns", "missing", "also_missing").unwrap_err();
        match err {
            Error::NotFound { kind, id } => {
                assert_eq!(kind, "memory record");
                assert_eq!(id, "ns/missing");
            }
            _ => panic!("expected NotFound"),
        }
    }

    #[test]
    fn test_supersede_errors_when_old_equals_new() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "k", "p");
        let err = db.supersede("ns", "k", "k").unwrap_err();
        match err {
            Error::InvalidInput(msg) => assert!(msg.contains("must be different")),
            _ => panic!("expected InvalidInput"),
        }
    }

    #[test]
    fn test_supersede_idempotency_second_call_errors() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "old", "p");
        put_mem(&db, "ns", "new", "p");
        db.supersede("ns", "old", "new").unwrap();
        let err = db.supersede("ns", "old", "new").unwrap_err();
        match err {
            Error::InvalidInput(msg) => assert!(msg.contains("already superseded")),
            _ => panic!("expected InvalidInput"),
        }
    }

    #[test]
    fn test_supersede_concurrent_race_exactly_one_wins() {
        // REVIEW-13: serialize the read-modify-write under supersede_lock.
        // Two concurrent supersede calls must not both pass the idempotency
        // guard and double-mark the old record.
        use std::sync::Arc;
        use std::thread;

        let db = Arc::new(make_embedded_real());
        put_mem(&db, "ns", "old", "p");
        put_mem(&db, "ns", "new_a", "p");
        put_mem(&db, "ns", "new_b", "p");

        let handles: Vec<_> = (0..2)
            .map(|i| {
                let db = Arc::clone(&db);
                let new_key = if i == 0 { "new_a" } else { "new_b" };
                thread::spawn(move || db.supersede("ns", "old", new_key))
            })
            .collect();
        let mut ok = 0;
        let mut err = 0;
        for h in handles {
            match h.join().unwrap() {
                Ok(()) => ok += 1,
                Err(_) => err += 1,
            }
        }
        assert_eq!(ok, 1);
        assert_eq!(err, 1);
        let old = db.get("ns", "old").unwrap().unwrap();
        assert!(old.superseded_by.is_some());
    }

    #[test]
    fn test_concurrent_same_key_upserts_do_not_corrupt_text_stats() {
        // CODEX-132 / DUR-03 r3: two concurrent upserts of the same key each
        // resolved the same `previous` generation and both applied its
        // text-index decrement, driving the term df negative (Validation:
        // "text index df would go negative" — seen in CI Windows from same-ms
        // L0 cursor writes). The put read-modify-write must be serialized:
        // the second upsert waits, re-resolves the generation the first one
        // left, and its transition stays consistent.
        use std::sync::{Arc, Barrier};
        use std::thread;

        let db = make_embedded_real();
        put_mem(&db, "ns", "k", "seed payload"); // every write below is an upsert

        const N: usize = 8;
        const ITERS: usize = 100;
        let barrier = Arc::new(Barrier::new(N));
        let handles: Vec<_> = (0..N)
            .map(|t| {
                let db = db.clone();
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    for i in 0..ITERS {
                        let input = MemoryInput::new("ns", "k", format!("payload t{t} i{i}"));
                        if let Err(e) = db.put(input) {
                            return Some(e.to_string());
                        }
                    }
                    None
                })
            })
            .collect();

        let mut errors: Vec<String> = Vec::new();
        for handle in handles {
            if let Some(e) = handle.join().expect("worker thread") {
                errors.push(e);
            }
        }
        assert!(
            errors.is_empty(),
            "concurrent same-key upserts corrupted text-index stats: {errors:?}"
        );
    }

    #[test]
    fn test_list_exclude_superseded_hides_and_default_keeps() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "old", "p");
        put_mem(&db, "ns", "new", "p");
        db.supersede("ns", "old", "new").unwrap();

        let page_keep = db
            .list(
                "ns",
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: None,
                    limit: 100,
                    cursor: None,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                },
            )
            .unwrap();
        assert_eq!(page_keep.records.len(), 2);

        let page_hide = db
            .list(
                "ns",
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: None,
                    limit: 100,
                    cursor: None,
                    exclude_superseded: true,
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                },
            )
            .unwrap();
        assert_eq!(page_hide.records.len(), 1);
        assert_eq!(page_hide.records[0].key, "new");
    }

    #[test]
    fn test_search_exclude_superseded_hides_and_default_keeps() {
        let db = make_embedded_real();
        // Use searchable payloads via lexical search — empty query returns 0,
        // so we need a text_query that matches both records.
        put_mem(&db, "ns", "old", "searchable payload alpha");
        put_mem(&db, "ns", "new", "searchable payload alpha");
        db.supersede("ns", "old", "new").unwrap();

        let hits_keep = db
            .search(MemorySearchRequest {
                namespace: "ns".into(),
                query_vector: Vec::new(),
                query_sparse: None,
                filters: MemoryMetadata::new(),
                text_query: Some("alpha".into()),
                top_k: 10,
                distance_metric: DistanceMetric::Cosine,
                explain: false,
                exclude_superseded: false,
                min_confidence: None,
                as_of_ms: None,
                valid_window: None,
                include_quarantined: false,
                search_profile: None,
                range: None,
                group_by: None,
                mmr: None,
                cursor: None,
            })
            .unwrap();
        assert_eq!(hits_keep.len(), 2);

        let hits_hide = db
            .search(MemorySearchRequest {
                namespace: "ns".into(),
                query_vector: Vec::new(),
                query_sparse: None,
                filters: MemoryMetadata::new(),
                text_query: Some("alpha".into()),
                top_k: 10,
                distance_metric: DistanceMetric::Cosine,
                explain: false,
                exclude_superseded: true,
                min_confidence: None,
                as_of_ms: None,
                valid_window: None,
                include_quarantined: false,
                search_profile: None,
                range: None,
                group_by: None,
                mmr: None,
                cursor: None,
            })
            .unwrap();
        assert_eq!(hits_hide.len(), 1);
    }

    // ─── SCH-03: AS OF / valid-time filters on list ─────────────────

    /// Force an exact validity window on an existing record (deterministic
    /// fixture; no clock in the assertions).
    fn set_list_window(db: &Embedded, ns: &str, key: &str, valid: u64, invalid: Option<u64>) {
        let mut record = db.get(ns, key).unwrap().unwrap();
        record.valid_at_ms = valid;
        record.invalid_at_ms = invalid;
        db.put_record_exact(record).unwrap();
    }

    fn list_keys(db: &Embedded, ns: &str, options: MemoryListOptions) -> Vec<String> {
        let mut keys: Vec<String> = db
            .list(ns, options)
            .unwrap()
            .records
            .into_iter()
            .map(|record| record.key)
            .collect();
        keys.sort();
        keys
    }

    #[test]
    fn test_list_as_of_and_valid_window_filters() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "old", "p");
        put_mem(&db, "ns", "new", "p");
        set_list_window(&db, "ns", "old", 1000, Some(2000));
        set_list_window(&db, "ns", "new", 2000, Some(3000));

        assert_eq!(
            list_keys(
                &db,
                "ns",
                MemoryListOptions {
                    as_of_ms: Some(1500),
                    ..Default::default()
                }
            ),
            vec!["old"]
        );
        assert_eq!(
            list_keys(
                &db,
                "ns",
                MemoryListOptions {
                    as_of_ms: Some(2500),
                    ..Default::default()
                }
            ),
            vec!["new"]
        );
        assert!(list_keys(
            &db,
            "ns",
            MemoryListOptions {
                as_of_ms: Some(999),
                ..Default::default()
            }
        )
        .is_empty());

        let window = |from: u64, to: u64| {
            list_keys(
                &db,
                "ns",
                MemoryListOptions {
                    valid_window: Some(ValidWindow {
                        from_ms: from,
                        to_ms: to,
                    }),
                    ..Default::default()
                },
            )
        };
        assert!(window(0, 1000).is_empty(), "query ends at old.start");
        assert_eq!(window(0, 1001), vec!["old"]);
        assert_eq!(window(1500, 2500), vec!["new", "old"]);
        assert_eq!(window(2000, 4000), vec!["new"]);

        // Default (no temporal params) keeps every record.
        assert_eq!(
            list_keys(&db, "ns", MemoryListOptions::default()),
            vec!["new", "old"]
        );
    }

    #[test]
    fn test_list_rejects_empty_valid_window() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "k", "p");
        let err = db
            .list(
                "ns",
                MemoryListOptions {
                    valid_window: Some(ValidWindow {
                        from_ms: 5,
                        to_ms: 5,
                    }),
                    ..Default::default()
                },
            )
            .unwrap_err();
        assert!(err.to_string().contains("valid_window"));
    }

    #[test]
    fn test_list_exclude_superseded_also_drops_ended_validity_windows() {
        let db = make_embedded_real();
        put_mem(&db, "ns", "ended", "p");
        put_mem(&db, "ns", "open", "p");
        put_mem(&db, "ns", "future_end", "p");
        set_list_window(&db, "ns", "ended", 1, Some(2)); // ended long ago
        set_list_window(&db, "ns", "open", 1, None);
        set_list_window(&db, "ns", "future_end", 1, Some(u64::MAX / 2));

        assert_eq!(
            list_keys(
                &db,
                "ns",
                MemoryListOptions {
                    exclude_superseded: true,
                    ..Default::default()
                }
            ),
            vec!["future_end", "open"],
            "ended validity window is dropped, open/future ones stay"
        );
        assert_eq!(
            list_keys(&db, "ns", MemoryListOptions::default()),
            vec!["ended", "future_end", "open"],
            "default keeps every record"
        );
    }

    #[test]
    fn test_list_cursor_walks_with_temporal_params_without_duplicates() {
        let db = make_embedded_real();
        for key in ["a", "b", "c"] {
            put_mem(&db, "ns", key, "p");
            set_list_window(&db, "ns", key, 1, None); // all valid at T=1000
        }

        let mut seen: Vec<String> = Vec::new();
        let mut cursor: Option<usize> = None;
        loop {
            let page = db
                .list(
                    "ns",
                    MemoryListOptions {
                        limit: 1,
                        cursor,
                        as_of_ms: Some(1000),
                        valid_window: Some(ValidWindow {
                            from_ms: 0,
                            to_ms: 2000,
                        }),
                        ..Default::default()
                    },
                )
                .unwrap();
            assert!(
                page.records.iter().all(|record| record.is_valid_at(1000)),
                "filters travel with every page"
            );
            seen.extend(page.records.into_iter().map(|record| record.key));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen, vec!["a", "b", "c"], "resume walks every match once");
    }

    // ─── ADR-046 §D4: confidence rules V1–V5 ───────────────────────

    fn derived_input(ns: &str, key: &str, parents: &[&str]) -> MemoryInput {
        MemoryInput {
            confidence_class: Some(ConfidenceClass::Derived),
            derived_from: Some(parents.iter().map(|p| p.to_string()).collect()),
            ..MemoryInput::new(ns, key, "derived payload")
        }
    }

    #[test]
    fn v2_derived_score_is_min_parents_times_0_9() {
        let db = make_embedded(false);
        db.put(MemoryInput {
            confidence: Some(0.8),
            ..MemoryInput::new("ns", "p1", "parent one")
        })
        .expect("put parent 1");
        db.put(MemoryInput {
            confidence: Some(0.5),
            ..MemoryInput::new("ns", "p2", "parent two")
        })
        .expect("put parent 2");

        let derived = db
            .put(derived_input("ns", "child", &["p1", "p2"]))
            .expect("put derived");
        assert_eq!(derived.confidence_class, ConfidenceClass::Derived);
        assert_eq!(derived.confidence, 0.45, "0.5 * 0.9");
        assert_eq!(derived.derived_from, vec!["p1", "p2"]);
        // V2 monotonicity: derived ≤ min(parents).
        assert!(derived.confidence <= 0.5);
    }

    #[test]
    fn v2_derived_with_declared_confidence_is_rejected() {
        let db = make_embedded(false);
        db.put(MemoryInput::new("ns", "p", "parent"))
            .expect("put parent");
        let err = db
            .put(MemoryInput {
                confidence: Some(0.9),
                ..derived_input("ns", "child", &["p"])
            })
            .unwrap_err();
        match err {
            Error::Validation { field, reason } => {
                assert_eq!(field, "confidence");
                assert!(reason.contains("derived score is computed from parents"));
            }
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[test]
    fn v1_derived_requires_parents_and_asserted_forbids_them() {
        let db = make_embedded(false);
        let err = db
            .put(MemoryInput {
                confidence_class: Some(ConfidenceClass::Derived),
                ..MemoryInput::new("ns", "orphan", "no parents")
            })
            .unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref field, .. } if field == "derived_from"
        ));

        let err = db
            .put(MemoryInput {
                derived_from: Some(vec!["p".into()]),
                ..MemoryInput::new("ns", "k", "asserted with parents")
            })
            .unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref field, .. } if field == "derived_from"
        ));

        let err = db
            .put(MemoryInput {
                confidence_class: Some(ConfidenceClass::Derived),
                derived_from: Some(vec!["missing".into()]),
                ..MemoryInput::new("ns", "k2", "missing parent")
            })
            .unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref field, .. } if field == "derived_from"
        ));
    }

    #[test]
    fn v3_derivation_cycle_and_depth_are_rejected() {
        let db = make_embedded(false);
        // Self-reference is a cycle.
        let err = db.put(derived_input("ns", "self", &["self"])).unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref reason, .. } if reason.contains("cycle")
        ));

        // A chain longer than MAX_DERIVATION_DEPTH is rejected.
        let base = db
            .put(MemoryInput::new("ns", "d0", "level 0"))
            .expect("base");
        assert_eq!(base.confidence, 1.0);
        let mut previous = "d0".to_string();
        for depth in 1..=MAX_DERIVATION_DEPTH {
            let key = format!("d{depth}");
            db.put(derived_input("ns", &key, &[previous.as_str()]))
                .expect("chain within the cap");
            previous = key;
        }
        let err = db
            .put(derived_input("ns", "too_deep", &[previous.as_str()]))
            .unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref reason, .. } if reason.contains("MAX_DERIVATION_DEPTH")
        ));
    }

    #[test]
    fn v4_derived_score_recomputable_deterministically() {
        let db = make_embedded(false);
        db.put(MemoryInput {
            confidence: Some(0.8),
            ..MemoryInput::new("ns", "p1", "p1")
        })
        .expect("p1");
        db.put(MemoryInput {
            confidence: Some(0.6),
            ..MemoryInput::new("ns", "p2", "p2")
        })
        .expect("p2");

        let first = db
            .put(derived_input("ns", "c1", &["p1", "p2"]))
            .expect("c1");
        let second = db
            .put(derived_input("ns", "c2", &["p2", "p1"]))
            .expect("c2");
        assert_eq!(
            first.confidence, second.confidence,
            "same parents ⇒ same score"
        );
        assert_eq!(first.confidence, 0.6 * DERIVATION_DISCOUNT);

        // Recompute from the stored parents equals the persisted score.
        let p1 = db.get("ns", "p1").unwrap().unwrap();
        let p2 = db.get("ns", "p2").unwrap().unwrap();
        let recomputed = (p1.confidence.min(p2.confidence) * DERIVATION_DISCOUNT).clamp(0.0, 1.0);
        assert_eq!(recomputed, first.confidence);
    }

    #[test]
    fn v5_reput_replaces_class_and_score_no_inheritance() {
        let db = make_embedded(false);
        let asserted = db
            .put(MemoryInput {
                confidence: Some(0.9),
                ..MemoryInput::new("ns", "k", "v1 asserted")
            })
            .expect("asserted put");
        assert_eq!(asserted.confidence_class, ConfidenceClass::Asserted);
        assert_eq!(asserted.confidence, 0.9);

        db.put(MemoryInput {
            confidence: Some(0.7),
            ..MemoryInput::new("ns", "parent", "parent")
        })
        .expect("parent");
        let derived = db
            .put(derived_input("ns", "k", &["parent"]))
            .expect("re-put derived");
        assert_eq!(derived.confidence_class, ConfidenceClass::Derived);
        assert_eq!(
            derived.confidence,
            0.7 * DERIVATION_DISCOUNT,
            "no inheritance"
        );

        let back = db
            .put(MemoryInput::new("ns", "k", "v3 asserted"))
            .expect("re-put asserted");
        assert_eq!(back.confidence_class, ConfidenceClass::Asserted);
        assert_eq!(back.confidence, 1.0, "asserted default returns to D_a");
    }

    #[test]
    fn valid_at_defaults_to_created_at_and_explicit_zero_is_rejected() {
        let db = make_embedded(false);
        let record = db.put(MemoryInput::new("ns", "k", "payload")).expect("put");
        assert_eq!(record.valid_at_ms, record.created_at_ms);
        assert_eq!(record.invalid_at_ms, None);

        let explicit = db
            .put(MemoryInput {
                valid_at_ms: Some(record.created_at_ms.saturating_sub(10)),
                ..MemoryInput::new("ns", "k2", "backdated")
            })
            .expect("backdated put");
        assert_eq!(explicit.valid_at_ms, record.created_at_ms - 10);

        let err = db
            .put(MemoryInput {
                valid_at_ms: Some(0),
                ..MemoryInput::new("ns", "k3", "epoch zero")
            })
            .unwrap_err();
        assert!(matches!(
            err,
            Error::Validation { ref field, .. } if field == "valid_at_ms"
        ));
    }

    #[test]
    fn confidence_range_is_validated_at_the_boundary() {
        let db = make_embedded(false);
        for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let err = db
                .put(MemoryInput {
                    confidence: Some(invalid),
                    ..MemoryInput::new("ns", format!("bad-{invalid}"), "p")
                })
                .unwrap_err();
            assert!(matches!(
                err,
                Error::Validation { ref field, .. } if field == "confidence"
            ));
        }
    }

    #[test]
    fn supersede_aligns_invalid_at_with_superseded_at() {
        let db = make_embedded(false);
        db.put(MemoryInput::new("ns", "old", "old"))
            .expect("put old");
        db.put(MemoryInput::new("ns", "new", "new"))
            .expect("put new");
        db.supersede("ns", "old", "new").expect("supersede");

        let old = db.get("ns", "old").unwrap().unwrap();
        assert_eq!(old.superseded_by.as_deref(), Some("new"));
        assert_eq!(
            old.invalid_at_ms, old.superseded_at_ms,
            "ADR-046 §D3: aligned by supersede()"
        );
        assert!(old.valid_at_ms <= old.invalid_at_ms.unwrap());
    }

    #[test]
    fn quarantine_state_survives_reput_and_roundtrips_through_node() {
        let db = make_embedded(false);
        // Seed a quarantined record through the v2 import path.
        let record = db.put(MemoryInput::new("ns", "k", "v1")).expect("put");
        let line = crate::sdk::serialization::export_line_from_record(record);
        let mut json = serde_json::to_value(line).unwrap();
        json["quarantined_at_ms"] = serde_json::json!(1234);
        json["quarantine_reason"] = serde_json::json!("explicit_write");
        let imported = crate::sdk::serialization::record_from_export_line(
            serde_json::from_value(json).unwrap(),
        )
        .expect("line with quarantine");
        let stored = db.put_record_exact(imported).expect("import exact");
        assert_eq!(stored.quarantined_at_ms, Some(1234));

        // I2 sticky: a re-put preserves the quarantine state.
        let reput = db.put(MemoryInput::new("ns", "k", "v2")).expect("re-put");
        assert_eq!(reput.quarantined_at_ms, Some(1234));
        assert_eq!(reput.quarantine_reason.as_deref(), Some("explicit_write"));
        assert_eq!(reput.version, stored.version + 1);
    }

    // ─── R2: put_record_exact boundary validation (raw import choke point) ───

    #[test]
    fn put_record_exact_rejects_invalid_confidence_and_window() {
        let db = make_embedded(false);
        let base = db.put(MemoryInput::new("ns", "k", "p")).expect("put");

        let mut out_of_range = base.clone();
        out_of_range.confidence = 1e9;
        let err = db.put_record_exact(out_of_range).unwrap_err();
        assert!(matches!(err, Error::Validation { ref field, .. } if field == "confidence"));

        let mut derived_without_parents = base.clone();
        derived_without_parents.confidence_class = ConfidenceClass::Derived;
        derived_without_parents.derived_from = Vec::new();
        let err = db.put_record_exact(derived_without_parents).unwrap_err();
        assert!(matches!(err, Error::Validation { ref field, .. } if field == "derived_from"));

        let mut inverted_window = base.clone();
        inverted_window.valid_at_ms = 2000;
        inverted_window.invalid_at_ms = Some(1000);
        let err = db.put_record_exact(inverted_window).unwrap_err();
        assert!(matches!(err, Error::Validation { ref field, .. } if field == "invalid_at_ms"));

        // Valid record still imports (no regression).
        let mut valid = base.clone();
        valid.key = "valid".into();
        valid.node_id = crate::sdk::serialization::memory_node_id("ns", "valid");
        valid.confidence = 0.4;
        assert!(db.put_record_exact(valid).is_ok());
    }

    #[test]
    fn import_records_counts_invalid_raw_records_as_errors() {
        // HTTP `import` records / WASM `import_records` go through
        // `put_record_exact`: a hostile record must be rejected per-record
        // (ImportReport.errors) and never persisted.
        let db = make_embedded(false);
        let base = db.put(MemoryInput::new("ns", "ok", "p")).expect("put");

        let mut good = base.clone();
        good.key = "good".into();
        good.node_id = crate::sdk::serialization::memory_node_id("ns", "good");
        let mut bad = base.clone();
        bad.key = "bad".into();
        bad.node_id = crate::sdk::serialization::memory_node_id("ns", "bad");
        bad.confidence = 42.0; // out of [0,1]

        let report = db.import_records(vec![good, bad], false).expect("import");
        assert_eq!(report.inserted, 1);
        assert_eq!(report.errors, 1);
        assert!(db.get("ns", "good").expect("get").is_some());
        assert!(
            db.get("ns", "bad").expect("get").is_none(),
            "invalid record must not be persisted"
        );
    }

    // ─── O2: supersede guard for future-valid records ───

    #[test]
    fn supersede_rejects_record_valid_only_in_the_future() {
        let db = make_embedded(false);
        db.put(MemoryInput::new("ns", "new", "new"))
            .expect("put new");
        let future = now_ms().saturating_add(1_000_000);
        db.put(MemoryInput {
            valid_at_ms: Some(future),
            ..MemoryInput::new("ns", "future", "future fact")
        })
        .expect("put future");

        let err = db.supersede("ns", "future", "new").unwrap_err();
        assert!(
            matches!(err, Error::Validation { ref field, .. } if field == "valid_at_ms"),
            "future-valid supersede must be rejected, got {err:?}"
        );
        // The record is untouched (not superseded, window intact).
        let record = db.get("ns", "future").expect("get").expect("record");
        assert!(record.superseded_by.is_none());
        assert!(record.invalid_at_ms.is_none());
        assert_eq!(record.valid_at_ms, future);
    }

    // ── MEMG-02: outcome loop — `Embedded::reinforce` ─────────────────────

    fn put_with_confidence(db: &Embedded, ns: &str, key: &str, payload: &str, confidence: f32) {
        db.put(MemoryInput {
            confidence: Some(confidence),
            ..MemoryInput::new(ns, key, payload)
        })
        .expect("put with declared confidence");
    }

    fn list_min_confidence(db: &Embedded, ns: &str, min: f32) -> Vec<String> {
        db.list(
            ns,
            MemoryListOptions {
                min_confidence: Some(min),
                ..MemoryListOptions::default()
            },
        )
        .expect("list with min_confidence")
        .records
        .iter()
        .map(|r| r.key.clone())
        .collect()
    }

    #[test]
    fn reinforce_used_bumps_confidence_and_stamps_validation() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.5);
        let before = now_ms();
        let record = db
            .reinforce("ns", "k", ReinforceOutcome::Used)
            .expect("reinforce used");
        assert!(
            (record.confidence - 0.55).abs() < 1e-6,
            "Used must bump +0.05 (0.50 -> 0.55), got {}",
            record.confidence
        );
        let stamped = record
            .last_validated_at_ms
            .expect("Used must stamp last_validated_at_ms (successful re-validation)");
        assert!(stamped >= before, "stamp must be a fresh timestamp");
        // Persisted, not just returned.
        let stored = db.get("ns", "k").unwrap().unwrap();
        assert!((stored.confidence - 0.55).abs() < 1e-6);
        assert_eq!(stored.last_validated_at_ms, Some(stamped));
    }

    #[test]
    fn reinforce_used_is_rate_limited_within_window() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.5);
        let first = db.reinforce("ns", "k", ReinforceOutcome::Used).unwrap();
        let second = db.reinforce("ns", "k", ReinforceOutcome::Used).unwrap();
        assert!(
            (second.confidence - first.confidence).abs() < 1e-6,
            "a second Used inside the rate window must not compound the bump"
        );
        assert_eq!(
            second.last_validated_at_ms, first.last_validated_at_ms,
            "a second Used inside the rate window must not re-stamp"
        );
    }

    #[test]
    fn reinforce_rate_limited_is_audited_and_does_not_bump_version() {
        // Review P2-01 #3: the rate-limited no-op must be observable (audit
        // reason `used_rate_limited`, never silent) and must not bump
        // `version`/`updated_at_ms` (state-only change, Spec #7).
        let dir = tempfile::tempdir().expect("tempdir");
        let audit_path = dir.path().join("audit.jsonl");
        let config = Config {
            storage_path: ":memory:".into(),
            backend_kind: crate::BackendKind::InMemory,
            audit_log_path: Some(audit_path.clone()),
            ..Default::default()
        };
        let db = Embedded::open_with_config(config).expect("open with audit log");
        put_with_confidence(&db, "ns", "k", "fact", 0.5);

        let first = db
            .reinforce("ns", "k", ReinforceOutcome::Used)
            .expect("first used");
        let second = db
            .reinforce("ns", "k", ReinforceOutcome::Used)
            .expect("second used (rate-limited)");
        assert_eq!(
            second.version, first.version,
            "reinforce must not bump version (state-only change)"
        );
        assert_eq!(
            second.updated_at_ms, first.updated_at_ms,
            "the rate-limited no-op must not refresh updated_at_ms"
        );

        let log = std::fs::read_to_string(&audit_path).expect("read audit log");
        assert!(
            log.contains("memory_reinforce"),
            "audit event missing: {log}"
        );
        assert!(
            log.contains("used_rate_limited"),
            "the rate-limited no-op must be audited (never silent): {log}"
        );
    }

    #[test]
    fn reinforce_used_after_window_bumps_again() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.5);
        // Simulate a validation older than the rate window via the raw
        // transport choke point (in-crate): anchor the window in the past.
        let mut record = db.get("ns", "k").unwrap().unwrap();
        record.last_validated_at_ms =
            Some(now_ms().saturating_sub(super::memory::REINFORCE_WINDOW_MS + 1));
        db.put_record_exact(record).unwrap();

        let out = db.reinforce("ns", "k", ReinforceOutcome::Used).unwrap();
        assert!(
            (out.confidence - 0.55).abs() < 1e-6,
            "Used after the window must bump again, got {}",
            out.confidence
        );
    }

    #[test]
    fn reinforce_corrected_decays_and_does_not_stamp() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.5);
        let out = db
            .reinforce("ns", "k", ReinforceOutcome::Corrected)
            .expect("reinforce corrected");
        assert!(
            (out.confidence - 0.4).abs() < 1e-6,
            "Corrected must decay -0.10 (0.50 -> 0.40), got {}",
            out.confidence
        );
        assert_eq!(
            out.last_validated_at_ms, None,
            "failures must not stamp last_validated_at_ms (success-only, MGR-12 §3.3)"
        );
        let again = db
            .reinforce("ns", "k", ReinforceOutcome::Corrected)
            .unwrap();
        assert!(
            (again.confidence - 0.3).abs() < 1e-6,
            "corrections are not window-limited, got {}",
            again.confidence
        );
    }

    #[test]
    fn reinforce_corrected_floors_at_zero() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.05);
        let out = db
            .reinforce("ns", "k", ReinforceOutcome::Corrected)
            .unwrap();
        assert_eq!(out.confidence, 0.0, "decay is floored at 0.0");
        let again = db
            .reinforce("ns", "k", ReinforceOutcome::Corrected)
            .unwrap();
        assert_eq!(
            again.confidence, 0.0,
            "no underflow on repeated corrections"
        );
    }

    #[test]
    fn reinforce_used_saturates_at_one() {
        let db = make_embedded_real();
        // Default asserted record: D_a = 1.0. The bump saturates; the value of
        // `Used` here is the freshness stamp.
        db.put(MemoryInput::new("ns", "k", "fact")).unwrap();
        let out = db.reinforce("ns", "k", ReinforceOutcome::Used).unwrap();
        assert_eq!(
            out.confidence, 1.0,
            "bump saturates at 1.0, never overflows"
        );
        assert!(
            out.last_validated_at_ms.is_some(),
            "saturated Used still stamps freshness"
        );
    }

    #[test]
    fn reinforce_unused_is_neutral() {
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "k", "fact", 0.5);
        let out = db.reinforce("ns", "k", ReinforceOutcome::Unused).unwrap();
        assert!(
            (out.confidence - 0.5).abs() < 1e-6,
            "Unused is not evidence of incorrectness: no score change"
        );
        assert_eq!(out.last_validated_at_ms, None, "Unused does not stamp");
    }

    #[test]
    fn reinforce_missing_record_errors_not_found() {
        let db = make_embedded_real();
        let err = db
            .reinforce("ns", "ghost", ReinforceOutcome::Used)
            .unwrap_err();
        assert!(
            matches!(err, Error::NotFound { .. }),
            "reinforcing a missing record must be NotFound, got {err:?}"
        );
    }

    #[test]
    fn reinforce_rejects_derived_record() {
        let db = make_embedded_real();
        db.put(MemoryInput::new("ns", "parent", "base fact"))
            .unwrap();
        db.put(MemoryInput {
            confidence_class: Some(ConfidenceClass::Derived),
            derived_from: Some(vec!["parent".into()]),
            ..MemoryInput::new("ns", "child", "computed fact")
        })
        .unwrap();

        let err = db
            .reinforce("ns", "child", ReinforceOutcome::Used)
            .unwrap_err();
        assert!(
            matches!(err, Error::InvalidInput(ref msg) if msg.contains("derived")),
            "derived scores are computed from parents (V2/V4) — reinforcement must be rejected, got {err:?}"
        );
        // The parent (asserted) stays reinforceable.
        assert!(db.reinforce("ns", "parent", ReinforceOutcome::Used).is_ok());
    }

    #[test]
    fn reinforce_flips_min_confidence_selection_before_after() {
        // Consumer-visible metric: the opt-in `min_confidence` gate (SCH-04/07)
        // — the only retrieval consumer of confidence (weighted ranking is
        // excluded by MGR-12 §8). Before: both records under the gate. After
        // a positive reinforcement of one and corrections of the other, the
        // selection flips.
        let db = make_embedded_real();
        put_with_confidence(&db, "ns", "a", "alpha", 0.9);
        put_with_confidence(&db, "ns", "b", "beta", 0.9);
        assert!(
            list_min_confidence(&db, "ns", 0.92).is_empty(),
            "before: 0.90 < 0.92 → no record selected"
        );

        db.reinforce("ns", "a", ReinforceOutcome::Used).unwrap(); // a = 0.95
        assert_eq!(
            list_min_confidence(&db, "ns", 0.92),
            vec!["a"],
            "after: only the reinforced record crosses the gate"
        );

        db.reinforce("ns", "b", ReinforceOutcome::Corrected)
            .unwrap(); // b = 0.80
        db.reinforce("ns", "b", ReinforceOutcome::Corrected)
            .unwrap(); // b = 0.70
        assert_eq!(
            list_min_confidence(&db, "ns", 0.8),
            vec!["a"],
            "after corrections: the corrected record drops out of the gate"
        );
    }

    #[test]
    fn reinforce_flips_confidence_threshold_abstention_before_after() {
        // Consumer-visible metric: the selective-abstention gate (SCH-05).
        // 0.50 < 0.55 abstains; one Used bump (0.55) clears the threshold.
        let config = Config {
            storage_path: ":memory:".into(),
            backend_kind: crate::BackendKind::InMemory,
            confidence_threshold: Some(0.55),
            ..Default::default()
        };
        let db = Embedded::open_with_config(config).expect("open with threshold");
        put_with_confidence(&db, "ns", "k", "content lorem", 0.5);

        let search = |db: &Embedded| {
            db.search_page(MemorySearchRequest {
                namespace: "ns".into(),
                text_query: Some("lorem".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("search_page")
        };

        let before = search(&db);
        assert!(
            before.abstained,
            "before: best hit 0.50 < threshold 0.55 must abstain"
        );
        assert_eq!(
            before.abstention_reason,
            Some(AbstentionReason::NoCandidatesAboveThreshold)
        );

        db.reinforce("ns", "k", ReinforceOutcome::Used).unwrap(); // 0.55
        let after = search(&db);
        assert!(
            !after.abstained,
            "after: 0.55 >= threshold must clear the abstention"
        );
        assert_eq!(after.hits.len(), 1);
    }
}
