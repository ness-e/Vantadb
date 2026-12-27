//! Vector search and similarity operations on `Embedded`.
//!
//! Owns the K-NN path (`search_vector`) and key-anchored similarity
//! (`similar_to_key`). Namespace-level operations that share the search path
//! (`count`, `delete_by_filter`, `namespace_stats`) live in `namespaces.rs`.
//!
//! Extracted from `sdk::api` (REVIEW-12, 2026-08-30).

use super::super::builder::Embedded;
use super::super::serialization::{
    record_from_node, validate_key, validate_namespace, validate_vector_dimension,
};
use super::super::types::*;
use crate::error::Result;

impl Embedded {
    /// K-NN vector search across all nodes via HNSW index.
    #[tracing::instrument(skip(self, vector), err)]
    pub fn search_vector(&self, vector: &[f32], top_k: usize) -> Result<Vec<SearchHit>> {
        super::memory::validate_dense_vector_finiteness(vector, "search_vector")?;
        if vector.is_empty() || top_k == 0 {
            return Ok(Vec::new());
        }
        let engine = self.engine_handle()?;
        let hnsw = engine.indexes.hnsw.load();
        // ERR-028: mirror the AUDREP-55 up-front guard using the index's own
        // metric (matches `search_nearest` exactly) so the legacy K-NN path
        // also reports InvalidInput instead of a silent empty result.
        if hnsw.distance_metric() == crate::node::DistanceMetric::Cosine
            && crate::index::f32_l2_norm(vector) < f32::EPSILON
        {
            return Err(crate::error::Error::InvalidInput(
                "zero-norm cosine query vector is undefined; use a non-zero vector \
                 or the euclidean distance metric (AUDREP-55, ERR-028)"
                    .into(),
            ));
        }
        // FIND-487: a query vector whose length differs from the index's is a
        // **caller mistake**, not "nothing matched". Without this check the
        // mismatch produced zero candidates (the NaN sentinel drops them), so
        // the caller read an empty result set as a successful search that
        // found nothing. The index holds vectors of ONE dimension
        // (`vector_dimension` is the canonical rule, FIND-411).
        validate_vector_dimension(hnsw.vector_dimension(), vector.len())?;
        // FIND-571 (residual): `vector_store[0]` was a latent panic — a
        // store whose segment registry holds no L0 segment crashed the SDK
        // K-NN path instead of erroring. `.first()` + the same error the
        // storage layer reports (`vstore0`) keeps the failure loud.
        let Some(l0) = engine.persistence.vector_store.first() else {
            return Err(crate::error::Error::generic_error(
                "corrupt storage: vector_store has no segment 0".to_string(),
            ));
        };
        // ponytail: search reads from L0 only. Multi-level search
        // will need a segment-merged view.
        // FIND-1179: acquire L0 read guard per candidate batch via LockedVectorStore.
        let access = crate::storage::engine::LockedVectorStore(l0);
        let results = hnsw.search_nearest_with_access(
            vector,
            None,
            None,
            &crate::node::ALL_BITSET,
            top_k,
            Some(&access),
            hnsw.distance_metric(),
        );
        Ok(results
            .into_iter()
            .map(|(node_id, distance)| SearchHit { node_id, distance })
            .collect())
    }

    /// Find records similar to an existing record identified by `key`.
    ///
    /// Retrieves the vector stored under `key` in `namespace` and performs a
    /// K-NN vector similarity search against the HNSW index. Results are
    /// post-filtered to the same namespace and the source record itself is
    /// excluded from the output.
    ///
    /// # Errors
    /// * [`Error::NotFound`](crate::Error::NotFound) if `key` does not exist in `namespace`.
    /// * [`Error::NoVectorForKey`](crate::Error::NoVectorForKey) if the record exists but carries no vector.
    ///
    /// # Notes
    /// `search_vector()` queries the global HNSW index (all namespaces). Results
    /// are post-filtered to `namespace` to preserve namespace isolation semantics.
    #[tracing::instrument(skip(self), err)]
    pub fn similar_to_key(
        &self,
        namespace: &str,
        key: &str,
        top_k: usize,
    ) -> Result<Vec<MemorySearchHit>> {
        validate_namespace(namespace)?;
        validate_key(key)?;

        let record = self
            .get(namespace, key)?
            .ok_or_else(|| crate::error::Error::NotFound {
                kind: "memory record".into(),
                id: format!("{namespace}/{key}"),
            })?;

        let vector = record
            .vector
            .ok_or_else(|| crate::error::Error::NoVectorForKey(format!("{namespace}/{key}")))?;

        // Search top_k + 1 to account for the source record itself being in results.
        let raw_hits = self.search_vector(&vector, top_k + 1)?;

        let engine = self.engine_handle()?;
        let raw_ids: Vec<u128> = raw_hits.iter().map(|h| h.node_id).collect();
        let nodes = engine.get_many(&raw_ids)?;

        let hits: Vec<MemorySearchHit> = raw_hits
            .into_iter()
            .zip(nodes)
            .filter_map(|(hit, node)| {
                record_from_node(&node).and_then(|r| {
                    if r.namespace == namespace && r.key != key {
                        Some(MemorySearchHit {
                            record: r,
                            score: 1.0 - hit.distance,
                            explanation: None,
                        })
                    } else {
                        None
                    }
                })
            })
            .take(top_k)
            .collect();

        Ok(hits)
    }
}
