use std::collections::{HashMap, HashSet};

use crate::error::Result;
use crate::node::{FieldValue, UnifiedNode};
use crate::storage::StorageEngine;

use super::expand::ExpandedNodes;
use super::pipeline::{GraphRagEdge, GraphRagNode};

/// Personalized PageRank parameters (RES-16). Standard PPR values: damping
/// 0.85 (PageRank), 30 iterations is far past convergence on the ≤
/// `max_expansion_nodes` induced subgraph, and the L1 tolerance matches the
/// analytic `page_rank` in `src/gds.rs` (1e-6).
const PPR_DAMPING: f64 = 0.85;
const PPR_MAX_ITERATIONS: usize = 30;
const PPR_TOLERANCE: f64 = 1e-6;

fn extract_content(node: &crate::node::UnifiedNode) -> String {
    // GR-03: fallback to FIELD_PAYLOAD ("__vanta_payload") when content/text are absent
    let content_keys = [
        "content",
        "text",
        "payload",
        "description",
        crate::sdk::FIELD_PAYLOAD,
    ];
    for key in &content_keys {
        if let Some(FieldValue::String(s)) = node.relational.get(*key) {
            return s.clone();
        }
    }
    String::new()
}

/// Personalized PageRank (RES-16) over the induced subgraph of the already
/// loaded candidates.
///
/// HippoRAG-style query-aware personalization: the teleport distribution is
/// the seed score mass (the query's own matches), so rank flows from the
/// seeds through the graph instead of uniformly. `π` solves
///
/// ```text
/// π = (1 − d)·p + d·(Σ_{u→v} π(u)/outdeg(u) + dangling·p)
/// ```
///
/// with `d = PPR_DAMPING`, `p` = normalized seed weights and dangling mass
/// returned to `p`. Edges leaving the candidate set are dangling here (their
/// mass is not tracked): the subgraph is what BFS actually visited.
///
/// Returns a probability distribution (sums to 1) aligned with `nodes`, in
/// `f32`. Deterministic: neighbor lists are index-sorted, sums run in index
/// order, and no `HashMap` iteration order participates in an accumulator.
/// O(PPR_MAX_ITERATIONS · (V + E)) with V ≤ `max_expansion_nodes`.
fn personalized_page_rank(nodes: &[UnifiedNode], seed_scores: &[(u128, f32)]) -> Vec<f32> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }

    let index: HashMap<u128, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id, i))
        .collect();

    // Teleport distribution: seed score mass over the candidates. A seed is
    // always visited, so the fallback only guards a caller that ranks without
    // seeds (uniform keeps the distribution valid).
    let mut teleport = vec![0.0_f64; n];
    for &(id, score) in seed_scores {
        if let Some(&i) = index.get(&id) {
            teleport[i] += f64::from(score.max(0.0));
        }
    }
    let total: f64 = teleport.iter().sum();
    if total <= f64::EPSILON {
        teleport.fill(1.0 / n as f64);
    } else {
        for t in &mut teleport {
            *t /= total;
        }
    }

    // Induced adjacency: only targets that are candidates. Deduplicated and
    // index-sorted so a multi-edge cannot double a transition and the float
    // accumulation order is fixed.
    let mut out: Vec<Vec<usize>> = Vec::with_capacity(n);
    for node in nodes {
        let mut targets: Vec<usize> = node
            .edges
            .iter()
            .filter_map(|edge| index.get(&edge.target).copied())
            .collect();
        targets.sort_unstable();
        targets.dedup();
        out.push(targets);
    }

    let mut rank = teleport.clone();
    let mut next = vec![0.0_f64; n];
    for _ in 0..PPR_MAX_ITERATIONS {
        let dangling: f64 = (0..n).filter(|&i| out[i].is_empty()).map(|i| rank[i]).sum();
        let teleport_mass = (1.0 - PPR_DAMPING) + PPR_DAMPING * dangling;
        for i in 0..n {
            next[i] = teleport_mass * teleport[i];
        }
        for i in 0..n {
            if out[i].is_empty() {
                continue;
            }
            let share = PPR_DAMPING * rank[i] / out[i].len() as f64;
            for &target in &out[i] {
                next[target] += share;
            }
        }
        let delta: f64 = (0..n).map(|i| (next[i] - rank[i]).abs()).sum();
        std::mem::swap(&mut rank, &mut next);
        if delta < PPR_TOLERANCE {
            break;
        }
    }

    rank.iter().map(|r| *r as f32).collect()
}

/// Ranking score of one GraphRAG candidate (RES-16):
/// `0.6·seed + 0.3·ppr + 0.1·degree`.
///
/// The weights are a contract, not a tuning knob (MEM0-02):
/// - `seed` (0.6) is the only content-dependent term; [`retrieve_and_rank`]
///   min-max calibrates it so raw RRF scores (~0.016) are not crushed by the
///   topology terms.
/// - `ppr` (0.3) is the query-aware topology term: personalized PageRank with
///   the seed scores as teleport, so a node reachable from the query's own
///   seeds through short/multiple paths outranks one that is merely close to a
///   peripheral seed. It replaces the hop heuristic `1/(1+hop)`, which was
///   blind to path multiplicity; `hop_distance` is still reported on the wire.
/// - `degree` (0.1) saturates as `deg/(deg+10)`: a hub can reorder its
///   neighbors but can never outrank a matching seed (≤ 0.1 vs 0.6).
///
/// The degree term is below 0.1 for any real graph (it rounds to exactly 1.0
/// only at extreme `f32` degrees), so the score lies in `[0, 1]`.
fn combined_score(norm_seed: f32, ppr: f32, degree: usize) -> f32 {
    let degree = degree as f32;
    let degree_factor = degree / (degree + 10.0);
    0.6 * norm_seed + 0.3 * ppr + 0.1 * degree_factor
}

pub fn retrieve_and_rank(
    engine: &StorageEngine,
    seed_scores: &[(u128, f32)],
    expanded: &ExpandedNodes,
    top_k: usize,
) -> Result<Vec<GraphRagNode>> {
    let seed_score_map: HashMap<u128, f32> = seed_scores.iter().copied().collect();

    // MEM0-02 / FIND-608: Min-Max calibration of seed scores so small RRF values
    // (~0.016) are scaled to [0.0, 1.0] and not crushed by hop_boost [0.33, 1.0].
    let (min_s, max_s) = if seed_scores.is_empty() {
        (0.0_f32, 0.0_f32)
    } else {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for &(_, s) in seed_scores {
            if s < min {
                min = s;
            }
            if s > max {
                max = s;
            }
        }
        (min, max)
    };

    let all_ids: Vec<u128> = expanded.visited.clone();
    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    let nodes = engine.get_many(&all_ids)?;

    // RES-16: query-aware topology. Personalized PageRank over the visited
    // subgraph with the seed mass as teleport; normalized by its maximum so
    // the best-connected candidate is 1.0 (same [0, 1] range as the seed term).
    let ppr = personalized_page_rank(&nodes, seed_scores);
    let ppr_max = ppr.iter().copied().fold(0.0_f32, f32::max);

    let mut candidates: Vec<GraphRagNode> = Vec::with_capacity(nodes.len());

    for (idx, node) in nodes.iter().enumerate() {
        let content = extract_content(node);
        let norm_seed = if let Some(&seed_score) = seed_score_map.get(&node.id) {
            if (max_s - min_s) > 1e-6 {
                (seed_score - min_s) / (max_s - min_s)
            } else {
                1.0
            }
        } else {
            0.0
        };
        let hop_dist = expanded
            .hop_distances
            .get(&node.id)
            .copied()
            .unwrap_or(u32::MAX);
        let ppr_norm = if ppr_max > 0.0 {
            ppr[idx] / ppr_max
        } else {
            0.0
        };
        // GR-01: node is already loaded via get_many, read edge count directly to eliminate N+1 engine.get calls.
        let combined = combined_score(norm_seed, ppr_norm, node.edges.len());

        candidates.push(GraphRagNode {
            id: node.id,
            content,
            score: combined,
            hop_distance: hop_dist,
        });
    }

    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates.truncate(top_k);

    Ok(candidates)
}

pub fn collect_edges(
    engine: &StorageEngine,
    top_ids: &HashSet<u128>,
    expanded_set: &HashSet<u128>,
) -> Result<Vec<GraphRagEdge>> {
    let mut all: Vec<u128> = top_ids.iter().copied().collect();
    if all.is_empty() {
        return Ok(Vec::new());
    }
    // DIST-15: deterministic node iteration. `HashSet` is seeded per instance,
    // so iterating it directly produced differently ordered edges on two runs
    // over the same graph — a non-deterministic `context_text` that broke
    // cross-binding parity. Sort by id before fetching.
    all.sort_unstable();

    let nodes = engine.get_many(&all)?;

    // GR-02 / FIND-607: resolve labels in ONE `label_intern` acquisition
    // instead of one lock per edge (N lock round-trips on the search
    // path). The snapshot is taken after `get_many` returned — no
    // storage/index guard is held while `label_intern` is locked
    // (Regla 8; `label_intern` is outside the `insert_lock` order).
    let label_ids: HashSet<u32> = nodes
        .iter()
        .flat_map(|n| n.edges.iter().map(|e| e.label_id))
        .collect();
    let labels = engine.resolve_labels(&label_ids);
    let mut unresolved = 0usize;

    let mut edges = Vec::new();
    for node in &nodes {
        for edge in &node.edges {
            if expanded_set.contains(&edge.target) || top_ids.contains(&edge.target) {
                let label = match labels.get(&edge.label_id) {
                    Some(label) => label.clone(),
                    None => {
                        // Degraded, not fatal: pre-NOT-01 databases stored
                        // edges before the interner was persisted, so their
                        // label ids legitimately do not resolve.
                        unresolved += 1;
                        String::new()
                    }
                };
                edges.push(GraphRagEdge {
                    source: node.id,
                    target: edge.target,
                    label,
                });
            }
        }
    }
    if unresolved > 0 {
        tracing::warn!(
            unresolved,
            "graphrag: edge label ids missing from the label interner \
             (legacy pre-NOT-01 data or corruption) — emitted as empty labels"
        );
    }

    // Final order is pinned: (source, target, label). Cross-binding parity
    // requires the same `context_text` for the same graph on every surface.
    edges.sort_by(|a, b| {
        (a.source, a.target, a.label.as_str()).cmp(&(b.source, b.target, b.label.as_str()))
    });

    Ok(edges)
}

#[cfg(test)]
mod tests {
    use super::{combined_score, personalized_page_rank};
    use crate::node::UnifiedNode;
    use crate::Edge;

    /// Deterministic chain `0 → 1 → … → len-1`, one out-edge per node.
    fn chain(len: usize) -> Vec<UnifiedNode> {
        (0..len)
            .map(|i| {
                let mut node = UnifiedNode::new(i as u128);
                if i + 1 < len {
                    node.edges.push(Edge {
                        target: (i + 1) as u128,
                        weight: 1.0,
                        label_id: 0,
                        reverse: false,
                        created_at_ms: 1,
                        ..Default::default()
                    });
                }
                node
            })
            .collect()
    }

    /// RES-16: the ranking contract after the query-aware change. Each weight
    /// is pinned by its own assertion, so a future change must re-pin it
    /// consciously instead of silently inverting seed dominance or the PPR
    /// contribution.
    #[test]
    fn combined_score_pins_seed_dominance_ppr_contribution_and_degree_saturation() {
        // Exact decomposition at the corners.
        assert!((combined_score(0.0, 0.0, 0) - 0.0).abs() < 1e-6);
        assert!((combined_score(1.0, 0.0, 0) - 0.6).abs() < 1e-6);
        assert!((combined_score(0.0, 1.0, 0) - 0.3).abs() < 1e-6);
        assert!((combined_score(1.0, 1.0, 0) - 0.9).abs() < 1e-6);

        // The PPR term is monotone: better query-aware connectivity never hurts.
        let ppr: Vec<f32> = [0.0_f32, 0.25, 0.5, 1.0]
            .into_iter()
            .map(|p| combined_score(0.5, p, 0))
            .collect();
        assert!(ppr.windows(2).all(|w| w[0] < w[1]), "{ppr:?}");

        // Degree saturates: 10 edges buys half the degree budget, 1000 barely more.
        let degree_contribution =
            |degree: usize| combined_score(0.0, 0.0, degree) - combined_score(0.0, 0.0, 0);
        let deg10 = degree_contribution(10);
        let deg1000 = degree_contribution(1000);
        assert!((deg10 - 0.05).abs() < 1e-6, "{deg10}");
        assert!(deg1000 > deg10 && deg1000 < 0.1);

        // Seed dominance is the guarantee min-max calibration exists for: a
        // matching seed with zero PPR still beats a PPR-max hub of 1M edges.
        assert!(combined_score(1.0, 0.0, 0) > combined_score(0.0, 1.0, 1_000_000));

        // Bounded: the three disjoint weights sum to at most 1.0 (the degree
        // term rounds to 1.0 only at extreme f32 degrees).
        for seed in [0.0, 0.5, 1.0] {
            for ppr in [0.0, 0.5, 1.0] {
                let s = combined_score(seed, ppr, usize::MAX);
                assert!((0.0..=1.0).contains(&s), "{s}");
            }
        }
    }

    #[test]
    fn personalized_page_rank_is_empty_without_candidates() {
        assert!(personalized_page_rank(&[], &[(0, 1.0)]).is_empty());
    }

    /// The mass is a distribution, decays along a chain from the seed, and
    /// gives nothing to a node the seed cannot reach.
    #[test]
    fn personalized_page_rank_is_a_seeded_distribution() {
        let nodes = chain(4);
        let ppr = personalized_page_rank(&nodes, &[(0, 1.0)]);

        let sum: f32 = ppr.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5, "must sum to 1, got {sum}");
        assert!(
            ppr.windows(2).all(|w| w[0] > w[1]),
            "chain from the seed must decay monotonically: {ppr:?}"
        );

        // An isolated candidate has no teleport and no in-links: exactly 0.
        let mut with_isolated = chain(3);
        with_isolated.push(UnifiedNode::new(99));
        let ppr = personalized_page_rank(&with_isolated, &[(0, 1.0)]);
        assert_eq!(ppr[3], 0.0, "unreachable node gets no mass");
    }

    /// Same input → same floats. No HashMap iteration order participates in an
    /// accumulator (the ranking is part of the cross-binding parity contract).
    #[test]
    fn personalized_page_rank_is_deterministic() {
        let nodes = chain(6);
        let seeds = [(0u128, 1.0_f32), (3, 0.5), (5, 0.25)];
        let a = personalized_page_rank(&nodes, &seeds);
        let b = personalized_page_rank(&nodes, &seeds);
        assert_eq!(a, b);
    }

    #[test]
    fn personalized_page_rank_without_seeds_is_uniform() {
        // No teleport mass and no edges → the only fixed point is uniform.
        let nodes: Vec<UnifiedNode> = (0..4u128).map(UnifiedNode::new).collect();
        let ppr = personalized_page_rank(&nodes, &[]);
        for value in &ppr {
            assert!((value - 0.25).abs() < 1e-6, "{ppr:?}");
        }
    }
}
