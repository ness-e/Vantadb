use super::super::builder::Embedded;
use super::super::types::*;
use crate::error::Result;
use web_time::Instant;

impl Embedded {
    /// Hybrid (lexical + dense + optional sparse) memory search fused with RRF.
    ///
    /// `boost` opts into the deterministic entity-cluster boost (WIRE-05); the
    /// returned [`EntityBoostReport`] carries per-hit provenance and is empty
    /// when `boost` is `None` or no cluster has co-occurring candidates.
    #[allow(dead_code)]
    pub(super) fn hybrid_search(
        &self,
        namespace: &str,
        query_vector: &[f32],
        text_query: &str,
        filters: &MemoryMetadata,
        top_k: usize,
        distance_metric: crate::node::DistanceMetric,
        query_sparse: Option<&crate::node::SparseVector>,
        method: Option<crate::index::IndexType>,
        rrf_k: f32,
        candidate_k: Option<usize>,
        boost: Option<&EntityBoost>,
    ) -> Result<(Vec<MemorySearchHit>, EntityBoostReport)> {
        let started = Instant::now();
        if top_k == 0 {
            // FIND-1007: nothing is fused, so no latency sample is published.
            // This used to publish a literal `0` ms — a sample that looks
            // exactly like a real query in the percentile.
            return Ok((Vec::new(), EntityBoostReport::default()));
        }

        let budget = super::fusion::hybrid_candidate_budget(top_k, candidate_k);
        let lexical_hits = self.lexical_search(namespace, text_query, filters, budget)?;
        let vector_hits = self.vector_memory_search(
            namespace,
            query_vector,
            filters,
            budget,
            distance_metric,
            method,
        )?;
        let (mut hits, boost_report) = match query_sparse {
            Some(query_sparse) => {
                let sparse_hits =
                    self.sparse_memory_search(namespace, query_sparse, filters, budget)?;
                super::fusion::fuse_rrf_many_with_entity_boost(
                    vec![lexical_hits, vector_hits, sparse_hits],
                    rrf_k,
                    boost,
                )
            }
            None => {
                super::fusion::fuse_rrf_with_entity_boost(lexical_hits, vector_hits, rrf_k, boost)
            }
        };
        let candidates_fused = hits.len() as u64;
        hits.truncate(top_k);
        crate::metrics::record_hybrid_query_measured(started.elapsed(), candidates_fused);
        Ok((hits, boost_report))
    }
}

#[cfg(all(test, feature = "prometheus"))]
mod tests {
    use super::*;

    /// `FIND-1007`: `top_k == 0` fuses nothing, so it publishes no latency
    /// sample. It used to publish a literal `0` ms — a reading that never
    /// happened, indistinguishable from a real query in the percentile.
    ///
    /// **Regression trap, not the live path.** `hybrid_search` is `pub(super)`
    /// with zero callers (`#[allow(dead_code)]`), so this proves nothing about
    /// what `/metrics` serves today. The assertion that guards the histogram
    /// the engine actually writes lives on the live route:
    /// `src/sdk/search/tests.rs::test_live_hybrid_search_observes_measured_latency`
    /// (`src/sdk/search/mod.rs` `(Some(text), true, _)` arm). This test stays so
    /// the dead twin cannot re-acquire the trap if it is ever wired up.
    #[test]
    #[serial_test::serial(metrics)]
    fn hybrid_top_k_zero_observes_no_latency_sample() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Embedded::open_with_config(crate::config::Config {
            storage_path: dir.path().join("db").to_string_lossy().to_string(),
            ..Default::default()
        })
        .expect("open db");
        let hist = crate::metrics::HYBRID_QUERY_LATENCY_MS
            .as_ref()
            .expect("histogram must be registered under the prometheus feature");
        let samples = hist.get_sample_count();

        let (hits, _report) = db
            .hybrid_search(
                "ns1",
                &[],
                "alpha",
                &MemoryMetadata::default(),
                0,
                crate::node::DistanceMetric::Cosine,
                None,
                None,
                60.0,
                None,
                None,
            )
            .expect("top_k 0 hybrid");

        assert!(hits.is_empty(), "no window, no hits");
        assert_eq!(
            hist.get_sample_count(),
            samples,
            "no fusion ran → no latency sample, and certainly not a 0 ms one"
        );
    }
}
