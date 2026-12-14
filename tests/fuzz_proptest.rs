#![allow(clippy::expect_used, clippy::unwrap_used)]
//! 🔍 Fuzzing basado en propiedades (Property-Based Testing) para validación cross-platform.
//!
//! Ejecuta: `cargo test fuzz_proptest`
//!
//! Este módulo valida que el código de deserialización de VantaDB maneja inputs
//! aleatorios/corruptos de forma segura, sin entrar en pánico.

use proptest::prelude::*;
use std::collections::HashSet;
use vantadb::config::Config;
use vantadb::node::UnifiedNode;
use vantadb::parser::{parse_statement, MAX_SUBQUERY_DEPTH};
use vantadb::storage::StorageEngine;
use vantadb::wal::WalRecord;
use vantadb::BackendKind;
use vantadb::{Embedded, FieldValue, MemoryInput, MemoryMetadata};

proptest! {
    /// Test 1: WalRecord debe manejar bytes aleatorios sin panic
    #[test]
    fn test_wal_record_deserialize_random_bytes(data: Vec<u8>) {
        let _: Result<WalRecord, _> = postcard::from_bytes(&data);
    }

    /// Test 2: UnifiedNode debe manejar bytes aleatorios sin panic
    #[test]
    fn test_unified_node_deserialize_random_bytes(data: Vec<u8>) {
        let _: Result<UnifiedNode, _> = postcard::from_bytes(&data);
    }

    /// Test 3: Roundtrip con IDs generados aleatoriamente
    #[test]
    fn test_unified_node_roundtrip_with_random_id(id: u64) {
        let node = UnifiedNode::new(id.into());
        let serialized = postcard::to_allocvec(&node).unwrap();
        let deserialized: UnifiedNode = postcard::from_bytes(&serialized).unwrap();
        prop_assert_eq!(node.id, deserialized.id);
    }

    /// Test 4: Node ID uniqueness — no duplicate IDs collide
    #[test]
    fn test_node_id_uniqueness(ids in proptest::collection::vec(0u64..10000, 1..20)) {
        let engine =
            StorageEngine::open_with_config(":memory:", Some(Config::in_memory())).unwrap();
        let mut seen = HashSet::new();
        for id in ids {
            let node = UnifiedNode::new(id.into());
            let result = engine.insert(&node);
            prop_assert!(result.is_ok(), "Insert of id {} should succeed", id);
            seen.insert(id);
        }
        let nodes = engine.scan_nodes().unwrap();
        prop_assert_eq!(nodes.len(), seen.len(), "Distinct node count should match seen IDs");
    }

    /// Test 5: Vector roundtrip — insert with random vector, retrieve, verify match
    #[test]
    fn test_vector_roundtrip(vec in proptest::collection::vec(-1.0f32..1.0, 1..=64)) {
        let engine =
            StorageEngine::open_with_config(":memory:", Some(Config::in_memory())).unwrap();
        let id = 42u64;
        let node = UnifiedNode::with_vector(id.into(), vec.clone());
        engine.insert(&node).unwrap();
        let retrieved = engine.get(id.into()).unwrap().unwrap();
        prop_assert_eq!(retrieved.vector.to_f32(), Some(vec));
    }

    /// Test 6: Metadata roundtrip — insert with random metadata, retrieve, verify match
    #[test]
    fn test_metadata_roundtrip(
        key in "[a-zA-Z_][a-zA-Z0-9_]{0,15}",
        value in ".{0,50}",
    ) {
        let engine =
            StorageEngine::open_with_config(":memory:", Some(Config::in_memory())).unwrap();
        let id = 99u64;
        let mut node = UnifiedNode::new(id.into());
        node.set_field(&key, FieldValue::String(value.clone()));
        engine.insert(&node).unwrap();
        let retrieved = engine.get(id.into()).unwrap().unwrap();
        let expected = Some(&FieldValue::String(value));
        prop_assert_eq!(retrieved.get_field(&key), expected);
    }

    /// Test 7: Delete idempotency — second delete succeeds and node remains absent
    #[test]
    fn test_delete_idempotency(id: u64) {
        let engine =
            StorageEngine::open_with_config(":memory:", Some(Config::in_memory())).unwrap();
        prop_assert!(engine.insert(&UnifiedNode::new(id.into())).is_ok());
        prop_assert!(engine.delete(id.into(), "test").is_ok());
        prop_assert!(engine.get(id.into()).unwrap().is_none());

        let result = engine.delete(id.into(), "test");
        prop_assert!(result.is_ok(), "Second delete should not error or panic");
        prop_assert!(engine.get(id.into()).unwrap().is_none());
    }
}

proptest! {
    /// FIND-529: input arbitrario → el parser nunca panic (proptest captura el
    /// unwind y falla con el input shrunk; por eso el cuerpo no necesita assert).
    #[test]
    fn test_iql_parse_arbitrary_input_never_panics(input in ".{0,120}") {
        let _ = parse_statement(&input);
    }

    /// FIND-529: prefijo válido + sufijo arbitrario → si el parseo es Ok, el
    /// resto es vacío o solo `;` (pina `reject_trailing_input`). El prefijo
    /// garantiza que la rama Ok se ejerza: un string random casi nunca parsea.
    #[test]
    fn test_iql_parse_valid_prefix_with_random_suffix_is_fully_consumed((prefix, suffix) in (
        prop_oneof![
            Just("FROM Doc"),
            Just("MATCH Node"),
            Just("SELECT * FROM t"),
            Just("SELECT * FROM t WHERE a = 1"),
            Just("INSERT NODE#1 TYPE N { a: 1 }"),
        ],
        ".{0,40}",
    )) {
        let input = format!("{prefix}{suffix}");
        if let Ok((rest, _)) = parse_statement(&input) {
            prop_assert!(
                rest.trim().trim_end_matches(';').trim().is_empty(),
                "Ok must mean fully consumed (or `;` only): input={input:?} rest={rest:?}"
            );
        }
    }

    /// FIND-529: la profundidad de subqueries está acotada (`MAX_SUBQUERY_DEPTH`):
    /// dentro del tope parsea, por encima es un `Err` limpio (nunca stack overflow).
    #[test]
    fn test_iql_subquery_depth_is_bounded(depth in 0usize..=(MAX_SUBQUERY_DEPTH + 3)) {
        let mut q = String::new();
        for _ in 0..depth {
            q.push_str("SELECT * FROM t WHERE x > (");
        }
        q.push_str("SELECT * FROM t");
        for _ in 0..depth {
            q.push(')');
        }
        prop_assert_eq!(
            parse_statement(&q).is_ok(),
            depth <= MAX_SUBQUERY_DEPTH,
            "depth {} vs MAX_SUBQUERY_DEPTH {}: {}",
            depth,
            MAX_SUBQUERY_DEPTH,
            q
        );
    }
}

/// Test 8: TTL boundary — node with expires_at_ms = now+1ms is purged after waiting.
/// This test is outside the proptest! macro because it involves time and I/O.
#[test]
fn test_ttl_boundary_purge_expired() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        storage_path: dir.path().to_string_lossy().to_string(),
        backend_kind: BackendKind::InMemory,
        ..Default::default()
    };
    let db = Embedded::open_with_config(config).unwrap();

    let input = MemoryInput {
        namespace: "test_ns".into(),
        key: "ttl_key".into(),
        payload: "ephemeral data".into(),
        metadata: MemoryMetadata::new(),
        vector: None,
        sparse_vector: None,
        ttl_ms: Some(1),
        ..Default::default()
    };

    let record = db.put(input).unwrap();
    assert!(record.expires_at_ms.is_some());

    std::thread::sleep(std::time::Duration::from_millis(2));

    let purged = db.purge_expired().unwrap();
    assert_eq!(
        purged, 1,
        "purge_expired should remove exactly one expired record"
    );

    let retrieved = db.get("test_ns", "ttl_key").unwrap();
    assert!(
        retrieved.is_none(),
        "Expired record should be gone after purge"
    );
}
