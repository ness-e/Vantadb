use crate::error::Result;
use crate::sdk::{Embedded, GroupByConfig, MemorySearchRequest};

pub fn find_seeds(
    embedded: &Embedded,
    namespace: &str,
    query: Option<&str>,
    query_vector: Option<&[f32]>,
    k: usize,
) -> Result<Vec<(u128, f32)>> {
    find_seeds_with_group_by(embedded, namespace, query, query_vector, k, None)
}

/// Same seed search as [`find_seeds`], with an optional WIRE-08 `group_by`
/// selection applied by the core search pipeline (at most `group_size` seeds
/// per value of `field`). `None` is byte-identical to [`find_seeds`].
pub(crate) fn find_seeds_with_group_by(
    embedded: &Embedded,
    namespace: &str,
    query: Option<&str>,
    query_vector: Option<&[f32]>,
    k: usize,
    group_by: Option<&GroupByConfig>,
) -> Result<Vec<(u128, f32)>> {
    if k == 0 {
        return Ok(Vec::new());
    }

    // GR-04 / FIND-608: score seeds with the index's own distance metric.
    // A hardcoded `Cosine` made seed scores non-comparable (and the exact
    // scan fallback plain wrong) when the index was built with another
    // metric, e.g. Euclidean.
    let engine = embedded.engine_handle()?;
    let distance_metric = engine.vec_index().distance_metric();

    let request = MemorySearchRequest {
        namespace: namespace.to_string(),
        query_vector: query_vector.map(|v| v.to_vec()).unwrap_or_default(),
        text_query: query.map(|q| q.to_string()),
        top_k: k,
        distance_metric,
        group_by: group_by.cloned(),
        ..Default::default()
    };

    let hits = embedded.search(request)?;
    let seeds: Vec<(u128, f32)> = hits
        .into_iter()
        .map(|hit| (hit.record.node_id, hit.score))
        .collect();

    Ok(seeds)
}
