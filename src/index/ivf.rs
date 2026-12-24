//! IVFFlat index — inverted file with flat (exact) distance computation.
//!
//! Builds a k-means clustering of indexed vectors, then searches only the
//! `nprobe` nearest clusters. Significantly faster than brute-force for
//! large datasets, at a small recall cost.
//!
//! ## ponytail
//! No external k-means dependency — simple manual Lloyd iteration with
//! Forgy initialization. No PQ/quantization — IVFFlat only.

use crate::index::distance::f32_slice_similarity;
use crate::index::graph::total_cmp_sim;
use crate::node::{DistanceMetric, FilterBitset, VectorRepresentations};
use rand::seq::SliceRandom;
use rand::SeedableRng;

/// A single entry in an IVF inverted list.
#[derive(Clone, Debug)]
pub struct IvfEntry {
    pub id: u128,
    pub bitset: FilterBitset,
    pub vector: Vec<f32>,
}

/// Configuration for the IVF index.
#[derive(Clone, Debug, PartialEq)]
pub struct IvfConfig {
    /// Number of centroids / clusters, clamped to `[1, n]` at build time
    /// (`n` = entries that enter the index). `IvfConfig::default()` is 100;
    /// the lazy search path derives `⌊√node_count⌋ + 1`
    /// (`src/index/search/alternate.rs`), not `√n`.
    pub nlist: usize,
    /// Number of nearest clusters to probe during search. Default: 10.
    pub nprobe: usize,
    /// Distance metric used for all similarity computations.
    pub distance_metric: DistanceMetric,
}

impl Default for IvfConfig {
    fn default() -> Self {
        Self {
            nlist: 100,
            nprobe: 10,
            distance_metric: DistanceMetric::Cosine,
        }
    }
}

/// An inverted-file (IVF) index over a set of vectors.
///
/// The index stores vectors partitioned into `nlist` clusters. During search
/// only the `nprobe` clusters whose centroids are nearest to the query are
/// visited, making this much faster than flat scan for large collections.
#[derive(Clone, Debug)]
pub struct IvfIndex {
    /// Centroids of each cluster, length `nlist × dim`.
    pub centroids: Vec<Vec<f32>>,
    /// Per-centroid inverted lists of stored entries.
    pub inverted_lists: Vec<Vec<IvfEntry>>,
    pub config: IvfConfig,
}

/// Internal helper: extract a `Vec<f32>` from a node for k-means.
fn node_to_f32_slice(vector: &VectorRepresentations) -> Option<Vec<f32>> {
    // `as_f32_slice` reinterprets `u8*` → `&[f32]` safely via `align_to`
    // (REVIEW-15), returning `None` when the mmap base is not 4-aligned or the
    // length is invalid — instead of a raw `from_raw_parts` cast (UB).
    vector.as_f32_slice().map(|s| s.to_vec())
}

/// The flattened `(id, bitset, vector)` view the builder clusters.
type IvfEntries = Vec<(u128, FilterBitset, Vec<f32>)>;

/// Collect the non-empty vectors of a node map for k-means, in `id` order.
///
/// `DashMap::iter` yields no stable order (it depends on shard layout and
/// insertion history), and the seeded Forgy shuffle in [`IvfIndex::build_entries`]
/// draws centroids **by position** from this Vec: `seed=42` fixes the RNG
/// stream, not its input. Sorting here is what makes the build reproducible
/// across processes (FIND-671; the recall@10 drift is recorded in
/// `docs/user/operations/BENCHMARKS.md` §14).
fn collect_entries(nodes: &dashmap::DashMap<u128, crate::index::graph::HnswNode>) -> IvfEntries {
    let mut entries: IvfEntries = Vec::new();
    for r in nodes.iter() {
        let node = r.value();
        if let Some(v) = node_to_f32_slice(&node.vec_data) {
            // A vector with no components is not a candidate for any
            // metric — it would also pin the index dimension to 0.
            if v.is_empty() {
                continue;
            }
            entries.push((node.id, node.bitset.clone(), v));
        }
    }
    entries.sort_unstable_by_key(|(id, _, _)| *id);
    entries
}

/// The most frequent dimension among the entries (`None` when there are none).
///
/// Ties are broken by the smallest dimension so the result never depends on
/// the iteration order of the node map (a DashMap order is not stable).
fn most_frequent_dimension(entries: &[(u128, FilterBitset, Vec<f32>)]) -> Option<usize> {
    let mut counts: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (_, _, vector) in entries {
        *counts.entry(vector.len()).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by(|(dim_a, count_a), (dim_b, count_b)| {
            count_a.cmp(count_b).then_with(|| dim_b.cmp(dim_a))
        })
        .map(|(dim, _)| dim)
}

/// The smallest dimension in `entries` that differs from `dimension`.
///
/// Smallest (not first) so the value named by the error never depends on the
/// iteration order of the node map — a DashMap order is not stable.
fn smallest_mismatched_dimension(entries: &IvfEntries, dimension: usize) -> Option<usize> {
    entries
        .iter()
        .map(|(_, _, v)| v.len())
        .filter(|&dim| dim != dimension)
        .min()
}

impl IvfIndex {
    /// Build an IVF index at the index's canonical `dimension`.
    ///
    /// `dimension` is the dimension the index declares — it is never inferred
    /// from the data. Every node in `nodes` must carry it; a batch with any
    /// vector of another dimension is rejected naming both (`expected` =
    /// `dimension`, `got` = the smallest offending dimension — not every
    /// offending one, so the message does not depend on `DashMap` iteration
    /// order). Vectors with no components are skipped, not rejected: they are
    /// not a candidate for any metric.
    ///
    /// The permissive variant — drop the entries of another dimension instead
    /// of failing — is [`Self::build_with_dimension`], used by the lazy search
    /// path, where a failure cannot be propagated.
    ///
    /// # Errors
    /// [`crate::error::Error::DimensionMismatch`] when a node's vector length
    /// is not `dimension`.
    ///
    /// FIND-495: this used to delegate with `None` and take the **most
    /// frequent** dimension of the batch, so a heterogeneous batch — or a
    /// single odd-sized vector — silently built the index at a dimension the
    /// caller never declared, projecting every hit against the wrong centroids.
    pub fn build(
        nodes: &dashmap::DashMap<u128, crate::index::graph::HnswNode>,
        config: &IvfConfig,
        dimension: usize,
    ) -> crate::error::Result<Self> {
        let entries = collect_entries(nodes);
        if let Some(got) = smallest_mismatched_dimension(&entries, dimension) {
            return Err(crate::error::Error::dimension_mismatch(dimension, got));
        }
        Ok(Self::build_entries(entries, config, dimension))
    }

    /// Build an IVF index over the entries whose dimension matches
    /// `dimension` (`None` → the most frequent dimension among the entries).
    ///
    /// Permissive by design: entries of another dimension are dropped instead
    /// of failing, because the caller is the lazy search path and it cannot
    /// propagate an error. Callers that know the index dimension use
    /// [`Self::build`], which refuses a mismatched batch instead of guessing.
    ///
    /// FIND-411 (R3): a mixed-dimension index used to **panic** while
    /// accumulating the centroids (`new_centroids[c][d] += val` with
    /// `d >= dim` → index out of bounds). Entries whose dimension differs
    /// from the index dimension are dropped instead.
    pub fn build_with_dimension(
        nodes: &dashmap::DashMap<u128, crate::index::graph::HnswNode>,
        config: &IvfConfig,
        dimension: Option<usize>,
    ) -> Self {
        let mut entries = collect_entries(nodes);

        // The dimension of the index: the canonical one when the caller
        // knows it (the index is the authority for it), else the most
        // frequent one among the entries.
        let dim = match dimension {
            Some(dim) => dim,
            None => match most_frequent_dimension(&entries) {
                Some(dim) => dim,
                None => return Self::empty(config),
            },
        };
        // Drop the entries of a different dimension: the centroids hold
        // `dim` components and the accumulation below indexes them with the
        // entry's own dimension.
        entries.retain(|(_, _, v)| v.len() == dim);

        Self::build_entries(entries, config, dim)
    }

    /// An index with no centroids and no lists, carrying `config`.
    fn empty(config: &IvfConfig) -> Self {
        Self {
            centroids: Vec::new(),
            inverted_lists: Vec::new(),
            config: config.clone(),
        }
    }

    /// Cluster `entries` into `config.nlist` centroids of `dim` components.
    ///
    /// Precondition (validated by both callers): every vector has exactly
    /// `dim` components — the accumulation below indexes the centroids with
    /// the entry's own dimension.
    fn build_entries(entries: IvfEntries, config: &IvfConfig, dim: usize) -> Self {
        let n = entries.len();
        if n == 0 {
            return Self::empty(config);
        }

        // Clamp nlist to [1, n]
        let nlist = config.nlist.clamp(1, n);

        let distance_metric = config.distance_metric;

        // ── Forgy initialization: pick nlist distinct random centroids ──
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        let mut centroids: Vec<Vec<f32>> = Vec::with_capacity(nlist);
        {
            let mut indices: Vec<usize> = (0..n).collect();
            indices.shuffle(&mut rng);
            for &idx in indices.iter().take(nlist) {
                centroids.push(entries[idx].2.clone());
            }
        }

        // ── Lloyd iteration ──
        let max_iter = 20;
        let convergence_threshold = 1e-4_f32;
        let mut assignments = vec![0usize; n];

        for _iter in 0..max_iter {
            // Assign each entry to nearest centroid
            let mut changed = 0;
            for (i, (_, _, ref vec)) in entries.iter().enumerate() {
                let mut best = 0usize;
                let mut best_sim = f32::NEG_INFINITY;
                for (c, centroid) in centroids.iter().enumerate() {
                    let sim = f32_slice_similarity(vec, None, centroid, distance_metric);
                    if sim > best_sim {
                        best_sim = sim;
                        best = c;
                    }
                }
                if assignments[i] != best {
                    changed += 1;
                    assignments[i] = best;
                }
            }

            // Recompute centroids as means of assigned vectors
            let mut new_centroids = vec![vec![0.0_f32; dim]; nlist];
            let mut counts = vec![0usize; nlist];
            for (i, (_, _, ref vec)) in entries.iter().enumerate() {
                let c = assignments[i];
                counts[c] += 1;
                for (d, &val) in vec.iter().enumerate() {
                    // The entries were filtered to the index dimension, so
                    // `d < dim` holds and the centroid has the slot.
                    new_centroids[c][d] += val;
                }
            }
            for c in 0..nlist {
                if counts[c] > 0 {
                    let inv = 1.0 / counts[c] as f32;
                    new_centroids[c].iter_mut().for_each(|val| *val *= inv);
                } else {
                    // Empty cluster: re-initialize from a random entry
                    let idx = rand::Rng::random_range(&mut rng, 0..n);
                    new_centroids[c] = entries[idx].2.clone();
                }
            }

            // Check convergence (max centroid movement)
            let mut max_movement = 0.0_f32;
            for c in 0..nlist {
                // For Euclidean, similarity is -distance; we track change
                let diff = match distance_metric {
                    DistanceMetric::Euclidean => {
                        // For Euclidean, similarity is -distance; we track change
                        let dist = f32_slice_similarity(
                            &centroids[c],
                            None,
                            &new_centroids[c],
                            DistanceMetric::Euclidean,
                        );
                        (-dist).sqrt() // Euclidean distance
                    }
                    DistanceMetric::Cosine => {
                        // Cosine sim between old and new centroid: 1 - movement for
                        // angular difference. Movement towards similar = small change.
                        // Use squared L2 between centroids for convergence check.
                        let sq_sum: f32 = centroids[c]
                            .iter()
                            .zip(new_centroids[c].iter())
                            .map(|(a, b)| (a - b) * (a - b))
                            .sum();
                        sq_sum.sqrt()
                    }
                    DistanceMetric::SparseDot => 0.0, // k-means is dense-only
                };
                max_movement = max_movement.max(diff);
            }
            centroids = new_centroids;

            if changed == 0 && max_movement < convergence_threshold {
                break;
            }
        }

        // ── Build inverted lists ──
        let mut inverted_lists: Vec<Vec<IvfEntry>> = (0..nlist).map(|_| Vec::new()).collect();
        for (i, (id, bitset, vec)) in entries.into_iter().enumerate() {
            let c = assignments[i];
            inverted_lists[c].push(IvfEntry {
                id,
                bitset,
                vector: vec,
            });
        }

        Self {
            centroids,
            inverted_lists,
            config: config.clone(),
        }
    }

    /// Search the IVF index for the `top_k` nearest neighbors.
    ///
    /// Finds the `nprobe` nearest centroids to `query`, then scores every
    /// entry in those centroid's inverted lists using `calculate_similarity`.
    /// Returns results sorted by descending similarity.
    pub fn search(
        &self,
        query: &[f32],
        top_k: usize,
        query_mask: &FilterBitset,
    ) -> Vec<(u128, f32)> {
        if self.centroids.is_empty() || top_k == 0 {
            return Vec::new();
        }

        let nprobe = self.config.nprobe.min(self.centroids.len());
        let metric = self.config.distance_metric;

        // Score all centroids and pick the nprobe nearest
        let mut centroid_scores: Vec<(usize, f32)> = self
            .centroids
            .iter()
            .enumerate()
            .map(|(i, centroid)| {
                let sim = f32_slice_similarity(query, None, centroid, metric);
                (i, sim)
            })
            .collect();

        // Sort by descending similarity. FIND-411 (R3): the comparison is
        // NaN-aware — a centroid whose dimension differs from the query
        // scores NaN and must not be treated as "equal to everything"
        // (the old `partial_cmp(..).unwrap_or(Equal)` left it in place).
        centroid_scores.sort_unstable_by(|a, b| total_cmp_sim(b.1, a.1));
        centroid_scores.truncate(nprobe);

        // Scan all entries in the selected inverted lists
        let mut results: Vec<(u128, f32)> = Vec::new();

        for &(ci, _) in &centroid_scores {
            for entry in &self.inverted_lists[ci] {
                if !query_mask.is_all_set() && !entry.bitset.matches_mask(query_mask) {
                    continue;
                }
                let sim = f32_slice_similarity(query, None, &entry.vector, metric);
                results.push((entry.id, sim));
            }
        }

        // FIND-411 (R3): a candidate whose dimension differs from the query
        // scores NaN ("not comparable") — drop it instead of letting it
        // survive the truncation, and apply the same distance-scale
        // conversion the flat path applies (`finalize_flat_results`) so the
        // three backends return the same score for the same candidate.
        results.retain(|(_, score)| !score.is_nan());
        if metric == DistanceMetric::Euclidean {
            for entry in results.iter_mut() {
                entry.1 = crate::index::euclidean_score_from_similarity(entry.1);
            }
        }
        // Sort by descending similarity and truncate
        results.sort_unstable_by(|a, b| total_cmp_sim(b.1, a.1));
        results.truncate(top_k);
        results
    }

    /// Serialize the IVF index to a binary buffer.
    ///
    /// Format (all values little-endian):
    /// - nlist (u64)
    /// - nprobe (u64)
    /// - distance_metric (u8: 0=Cosine, 1=Euclidean, 2=SparseDot)
    /// - Number of centroids (u64)
    /// - For each centroid: dim (u64), then dim × f32 values
    /// - Number of inverted lists (u64, = nlist)
    /// - For each list: len (u64), then len × entries
    ///   - Each entry: id (u128), bitset byte count (u64), bitset bytes, dim (u64), dim × f32 values
    pub fn serialize_to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Config
        buf.extend_from_slice(&(self.config.nlist as u64).to_le_bytes());
        buf.extend_from_slice(&(self.config.nprobe as u64).to_le_bytes());
        let metric_byte: u8 = match self.config.distance_metric {
            DistanceMetric::Cosine => 0,
            DistanceMetric::Euclidean => 1,
            DistanceMetric::SparseDot => 2,
        };
        buf.push(metric_byte);

        // Centroids
        buf.extend_from_slice(&(self.centroids.len() as u64).to_le_bytes());
        for centroid in &self.centroids {
            buf.extend_from_slice(&(centroid.len() as u64).to_le_bytes());
            for &val in centroid {
                buf.extend_from_slice(&val.to_le_bytes());
            }
        }

        // Inverted lists
        buf.extend_from_slice(&(self.inverted_lists.len() as u64).to_le_bytes());
        for list in &self.inverted_lists {
            buf.extend_from_slice(&(list.len() as u64).to_le_bytes());
            for entry in list {
                buf.extend_from_slice(&entry.id.to_le_bytes());
                let bs_bytes = entry.bitset.to_bytes();
                buf.extend_from_slice(&(bs_bytes.len() as u64).to_le_bytes());
                buf.extend_from_slice(&bs_bytes);
                buf.extend_from_slice(&(entry.vector.len() as u64).to_le_bytes());
                for &val in &entry.vector {
                    buf.extend_from_slice(&val.to_le_bytes());
                }
            }
        }

        buf
    }

    /// Deserialize an IVF index from a binary buffer.
    ///
    /// Returns `None` if the data is truncated or invalid.
    pub fn deserialize_from_bytes(data: &[u8]) -> Option<Self> {
        use std::io::{Cursor, Read};

        let mut cursor = Cursor::new(data);

        let read_u64 = |cursor: &mut Cursor<&[u8]>| -> Option<u64> {
            let mut buf = [0u8; 8];
            cursor.read_exact(&mut buf).ok()?;
            Some(u64::from_le_bytes(buf))
        };

        let read_u8 = |cursor: &mut Cursor<&[u8]>| -> Option<u8> {
            let mut buf = [0u8; 1];
            cursor.read_exact(&mut buf).ok()?;
            Some(buf[0])
        };

        let read_f32 = |cursor: &mut Cursor<&[u8]>| -> Option<f32> {
            let mut buf = [0u8; 4];
            cursor.read_exact(&mut buf).ok()?;
            Some(f32::from_le_bytes(buf))
        };

        // Read a length field that will drive an allocation, bounding it against
        // the remaining input so a corrupt count can't cause `Vec::with_capacity`
        // capacity overflow / OOM (see fuzz_archive crash).
        let read_count = |cursor: &mut Cursor<&[u8]>, min_bytes: usize| -> Option<usize> {
            let count = read_u64(cursor)? as usize;
            let remaining = cursor
                .get_ref()
                .len()
                .saturating_sub(cursor.position() as usize);
            if count > remaining / min_bytes.max(1) {
                return None;
            }
            Some(count)
        };

        // Config
        let nlist = read_u64(&mut cursor)? as usize;
        let nprobe = read_u64(&mut cursor)? as usize;
        let metric_byte = read_u8(&mut cursor)?;
        // Symmetric with the tags `serialize_to_bytes` writes (0/1/2). An
        // unknown tag is a corrupt image, not a Cosine index: the old
        // `_ => Cosine` silently turned a SparseDot image (tag 2) into a
        // Cosine one, rescoring every search after a reload (FIND-1129).
        let distance_metric = match metric_byte {
            0 => DistanceMetric::Cosine,
            1 => DistanceMetric::Euclidean,
            2 => DistanceMetric::SparseDot,
            _ => return None,
        };

        // Centroids
        let centroid_count = read_count(&mut cursor, 8)?;
        let mut centroids = Vec::with_capacity(centroid_count);
        for _ in 0..centroid_count {
            let dim = read_count(&mut cursor, 4)?;
            let mut centroid = Vec::with_capacity(dim);
            for _ in 0..dim {
                centroid.push(read_f32(&mut cursor)?);
            }
            centroids.push(centroid);
        }

        // Inverted lists
        let list_count = read_count(&mut cursor, 8)?;
        let mut inverted_lists = Vec::with_capacity(list_count);
        for _ in 0..list_count {
            let entry_count = read_count(&mut cursor, 32)?;
            let mut list = Vec::with_capacity(entry_count);
            for _ in 0..entry_count {
                let id = {
                    let mut buf = [0u8; 16];
                    cursor.read_exact(&mut buf).ok()?;
                    u128::from_le_bytes(buf)
                };
                let bs_len = read_count(&mut cursor, 1)?;
                let mut bs_buf = vec![0u8; bs_len];
                cursor.read_exact(&mut bs_buf).ok()?;
                let (bitset, _consumed) = FilterBitset::from_bytes(&bs_buf).ok()?;
                let dim = read_count(&mut cursor, 4)?;
                let mut vector = Vec::with_capacity(dim);
                for _ in 0..dim {
                    vector.push(read_f32(&mut cursor)?);
                }
                list.push(IvfEntry { id, bitset, vector });
            }
            inverted_lists.push(list);
        }

        Some(Self {
            centroids,
            inverted_lists,
            config: IvfConfig {
                nlist,
                nprobe,
                distance_metric,
            },
        })
    }
}

impl crate::index::VecIndex for IvfIndex {
    fn search(
        &self,
        query_vec: &[f32],
        query_mask: &crate::node::FilterBitset,
        top_k: usize,
        _vector_store: Option<&dyn crate::index_port::VectorStoreRef>,
        _distance_metric: crate::node::DistanceMetric,
    ) -> Vec<(u128, f32)> {
        // IvfIndex does its own distance computation from stored vectors;
        // vector_store and distance_metric are unused here.
        self.search(query_vec, top_k, query_mask)
    }

    fn add(
        &self,
        _id: u128,
        _bitset: crate::node::FilterBitset,
        _vec_data: crate::node::VectorRepresentations,
        _storage_offset: u64,
    ) -> crate::error::Result<()> {
        // ponytail: IvfIndex is read-only after build; use IvfIndex::build().
        // ERR-031: return an error instead of panicking so callers can
        // propagate the rejection rather than crash.
        Err(crate::error::Error::Validation {
            field: "index".into(),
            reason: "IvfIndex is read-only after build; rebuild via IvfIndex::build()".into(),
        })
    }

    fn estimate_memory_bytes(&self) -> usize {
        let centroids_bytes: usize = self
            .centroids
            .iter()
            .map(|c| c.len() * std::mem::size_of::<f32>())
            .sum();
        let lists_bytes: usize = self
            .inverted_lists
            .iter()
            .map(|list| {
                list.len()
                    * (std::mem::size_of::<u128>()
                        + std::mem::size_of::<crate::node::FilterBitset>()
                        + std::mem::size_of::<Vec<f32>>())
            })
            .sum();
        let config_size = std::mem::size_of::<crate::index::ivf::IvfConfig>();
        centroids_bytes + lists_bytes + config_size
    }

    fn len(&self) -> usize {
        self.inverted_lists.iter().map(|list| list.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::distance::calculate_similarity;
    use crate::index::graph::{HnswConfig, HnswNode};
    use crate::index::VecIndex;
    use dashmap::DashMap;

    /// Helper: build a CPIndex with `n` distinct 2D vectors placed at
    /// regular angular intervals on the unit circle (so cosine similarity
    /// distinguishes them).
    fn make_nodes(n: usize) -> DashMap<u128, HnswNode> {
        let nodes = DashMap::new();
        for i in 0u128..(n as u128) {
            let angle = (i as f32) * std::f32::consts::TAU / (n as f32);
            let v = vec![angle.cos(), angle.sin()];
            nodes.insert(
                i,
                HnswNode {
                    id: i,
                    bitset: FilterBitset::new(),
                    vec_data: VectorRepresentations::Full(v),
                    storage_offset: 0,
                    inv_cached_norm: 0.0,
                    norm_sq: 0.0,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
        }
        nodes
    }

    /// A single `HnswNode` carrying `vector`.
    fn node_with(id: u128, vector: Vec<f32>) -> HnswNode {
        HnswNode {
            id,
            bitset: FilterBitset::new(),
            vec_data: VectorRepresentations::Full(vector),
            storage_offset: 0,
            inv_cached_norm: 0.0,
            norm_sq: 0.0,
            flags: 0,
            neighbor_lists: Vec::new(),
        }
    }

    /// Build over a homogeneous 2d batch — the dimension every fixture in this
    /// module uses. FIND-495: `build` takes the dimension from the index, so
    /// the fixtures declare it instead of letting the batch decide.
    fn build_2d(nodes: &DashMap<u128, HnswNode>, config: &IvfConfig) -> IvfIndex {
        IvfIndex::build(nodes, config, 2).expect("fixtures are a homogeneous 2d batch")
    }

    // ── build tests ─────────────────────────────────────────────────

    #[test]
    fn test_ivf_build_empty() {
        let nodes = DashMap::new();
        let ivf = build_2d(&nodes, &IvfConfig::default());
        assert!(ivf.centroids.is_empty());
        assert!(ivf.inverted_lists.is_empty());
    }

    #[test]
    fn test_ivf_build_single_node() {
        let nodes = make_nodes(1);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 3,
                nprobe: 1,
                ..Default::default()
            },
        );
        assert_eq!(ivf.centroids.len(), 1, "nlist clamped to 1 for 1 node");
        assert_eq!(ivf.inverted_lists.len(), 1);
        // The single list should contain the one node
        assert_eq!(ivf.inverted_lists[0].len(), 1);
        assert_eq!(ivf.inverted_lists[0][0].id, 0);
    }

    #[test]
    fn test_ivf_build_clusters_assigned() {
        // With 8 points around a circle and nlist=4, each centroid should
        // have at least one entry.
        let nodes = make_nodes(8);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 4,
                nprobe: 2,
                distance_metric: DistanceMetric::Cosine,
            },
        );
        assert_eq!(ivf.centroids.len(), 4);
        assert_eq!(ivf.inverted_lists.len(), 4);
        let total: usize = ivf.inverted_lists.iter().map(|l| l.len()).sum();
        assert_eq!(total, 8);
    }

    /// FIND-671: the same node set inserted in opposite orders must build the
    /// SAME IVF. `DashMap` iteration order is not stable across insertion
    /// orders, and the seeded Forgy shuffle draws centroids by position from
    /// `collect_entries`' output — `seed=42` fixes the RNG stream, not the
    /// input order. Fails without the `sort_unstable_by_key` in `collect_entries`.
    #[test]
    fn ivf_build_is_deterministic_across_insert_orders() {
        let n = 32u128;
        let vectors: Vec<(u128, Vec<f32>)> = (0..n)
            .map(|i| {
                let angle = (i as f32) * std::f32::consts::TAU / (n as f32);
                (i, vec![angle.cos(), angle.sin(), (i % 5) as f32])
            })
            .collect();
        let forward = DashMap::new();
        let reverse = DashMap::new();
        for (id, v) in &vectors {
            forward.insert(*id, node_with(*id, v.clone()));
        }
        for (id, v) in vectors.iter().rev() {
            reverse.insert(*id, node_with(*id, v.clone()));
        }

        // The only input of the k-means must already be in id order for both.
        for nodes in [&forward, &reverse] {
            let ids: Vec<u128> = collect_entries(nodes)
                .iter()
                .map(|(id, _, _)| *id)
                .collect();
            let mut sorted = ids.clone();
            sorted.sort_unstable();
            assert_eq!(
                ids, sorted,
                "collect_entries must yield id-sorted entries (DashMap order is not stable)"
            );
        }

        let config = IvfConfig {
            nlist: 4,
            nprobe: 2,
            distance_metric: DistanceMetric::Cosine,
        };
        let a = IvfIndex::build(&forward, &config, 3).expect("homogeneous 3d batch");
        let b = IvfIndex::build(&reverse, &config, 3).expect("homogeneous 3d batch");

        assert_eq!(
            a.centroids, b.centroids,
            "centroids must not depend on the DashMap insertion order"
        );
        let list_ids = |idx: &IvfIndex| -> Vec<Vec<u128>> {
            idx.inverted_lists
                .iter()
                .map(|list| list.iter().map(|e| e.id).collect())
                .collect()
        };
        assert_eq!(
            list_ids(&a),
            list_ids(&b),
            "cluster assignment must not depend on the DashMap insertion order"
        );
    }

    // ── FIND-495: the dimension comes from the index, never from the batch ──

    /// A batch whose **majority** dimension (3d) is not the declared one (2d)
    /// used to build a 3d index without a word: every hit was projected
    /// against the wrong centroids.
    #[test]
    fn test_ivf_build_rejects_a_batch_of_another_dimension() {
        let nodes = DashMap::new();
        for (id, vector) in [
            (0u128, vec![1.0, 0.0, 0.0]),
            (1u128, vec![0.0, 1.0, 0.0]),
            (2u128, vec![1.0, 0.0]),
        ] {
            nodes.insert(id, node_with(id, vector));
        }

        let err = IvfIndex::build(&nodes, &IvfConfig::default(), 2)
            .expect_err("a 3d majority must not override the declared 2d index");
        assert!(
            matches!(
                err,
                crate::error::Error::DimensionMismatch {
                    expected: 2,
                    got: 3
                }
            ),
            "the error must name both dimensions, got {err:?}"
        );

        // The permissive variant still builds at the majority dimension — that
        // is exactly why `build` must not delegate to it.
        let permissive = IvfIndex::build_with_dimension(&nodes, &IvfConfig::default(), None);
        assert_eq!(permissive.centroids[0].len(), 3);
    }

    /// One odd-sized vector among ten is the case the majority rule hid best.
    #[test]
    fn test_ivf_build_rejects_a_single_vector_of_another_dimension() {
        let nodes = make_nodes(10);
        nodes.insert(99, node_with(99, vec![1.0, 0.0, 0.0, 0.0, 0.0]));

        let err = IvfIndex::build(&nodes, &IvfConfig::default(), 2)
            .expect_err("a single odd-sized vector must not be dropped in silence");
        assert_eq!(
            err.code(),
            "VANTADB_VALIDATION_ERROR",
            "a dimension mismatch is a validation error, not a corrupt index"
        );
        assert!(
            matches!(
                err,
                crate::error::Error::DimensionMismatch {
                    expected: 2,
                    got: 5
                }
            ),
            "unexpected error: {err:?}"
        );
        let text = err.to_string();
        assert!(
            text.contains("expected 2") && text.contains("got 5"),
            "the message must name both dimensions: {text}"
        );
    }

    /// Two different offending dimensions: the error names the **smallest**
    /// one, because the batch order of a `DashMap` is not stable and the
    /// message must not change between runs.
    #[test]
    fn test_ivf_build_error_names_the_smallest_offending_dimension() {
        let nodes = DashMap::new();
        for (id, vector) in [
            (0u128, vec![1.0, 0.0, 0.0, 0.0]), // 4d
            (1u128, vec![1.0, 0.0, 0.0]),      // 3d
            (2u128, vec![1.0, 0.0]),           // 2d, the declared one
        ] {
            nodes.insert(id, node_with(id, vector));
        }

        let err = IvfIndex::build(&nodes, &IvfConfig::default(), 2)
            .expect_err("a 4d/3d batch is not a 2d index");
        assert!(
            matches!(
                err,
                crate::error::Error::DimensionMismatch {
                    expected: 2,
                    got: 3
                }
            ),
            "expected the smallest offending dimension (3), got {err:?}"
        );
    }

    /// The declared dimension wins over the batch: declaring the minority
    /// (2d) yields a 2d index, not the 3d majority's.
    #[test]
    fn test_ivf_build_with_dimension_wins_over_the_majority() {
        let nodes = DashMap::new();
        for (id, vector) in [
            (0u128, vec![1.0, 0.0, 0.0]),
            (1u128, vec![0.0, 1.0, 0.0]),
            (2u128, vec![1.0, 0.0]),
        ] {
            nodes.insert(id, node_with(id, vector));
        }

        let ivf = IvfIndex::build_with_dimension(&nodes, &IvfConfig::default(), Some(2));
        assert_eq!(ivf.len(), 1, "only the 2d entry belongs to a 2d index");
        assert_eq!(
            ivf.centroids[0].len(),
            2,
            "the centroids must have the declared dimension, not the majority's"
        );
    }

    // ── search tests ────────────────────────────────────────────────

    #[test]
    fn test_ivf_search_empty() {
        let ivf = IvfIndex {
            centroids: Vec::new(),
            inverted_lists: Vec::new(),
            config: IvfConfig::default(),
        };
        let results = ivf.search(&[1.0, 0.0], 5, &FilterBitset::all_set());
        assert!(results.is_empty());
    }

    #[test]
    fn test_ivf_search_small_vs_flat() {
        let n = 20;
        let nodes = make_nodes(n);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 4,
                nprobe: 4, // probe all = exact
                distance_metric: DistanceMetric::Cosine,
            },
        );

        let query = vec![1.0, 0.0];
        let ivf_results = ivf.search(&query, 5, &FilterBitset::all_set());
        assert_eq!(ivf_results.len(), 5, "should return top_k=5");

        // Flat brute-force for comparison
        let mut flat: Vec<(u128, f32)> = nodes
            .iter()
            .map(|r| {
                let node = r.value();
                let sim = calculate_similarity(
                    &query,
                    None,
                    None,
                    None,
                    &node.vec_data,
                    DistanceMetric::Cosine,
                );
                (node.id, sim)
            })
            .collect();
        flat.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        flat.truncate(5);

        // With nprobe=4 (all clusters probed), IVF should match flat exactly
        // on this small dataset
        assert_eq!(ivf_results.len(), flat.len());
        for (ivf_res, flat_res) in ivf_results.iter().zip(flat.iter()) {
            assert!(
                (ivf_res.1 - flat_res.1).abs() < 1e-5,
                "IVF score {} differs from flat {} for id={}",
                ivf_res.1,
                flat_res.1,
                ivf_res.0
            );
        }
    }

    #[test]
    fn test_ivf_search_known_top1() {
        // Point at (1,0) and (0,1). Query (0.99, 0.14) should have (1,0) as top-1.
        let nodes = DashMap::new();
        for (id, (x, y)) in [(0u128, (1.0, 0.0)), (1u128, (0.0, 1.0))] {
            nodes.insert(
                id,
                HnswNode {
                    id,
                    bitset: FilterBitset::new(),
                    vec_data: VectorRepresentations::Full(vec![x, y]),
                    storage_offset: 0,
                    inv_cached_norm: 0.0,
                    norm_sq: 0.0,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
        }
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 1,
                nprobe: 1,
                distance_metric: DistanceMetric::Cosine,
            },
        );

        let query = vec![0.99, 0.14]; // close to (1,0)
        let results = ivf.search(&query, 2, &FilterBitset::all_set());
        assert!(!results.is_empty());
        assert_eq!(results[0].0, 0, "top-1 should be id=0 (closest to (1,0))");
    }

    // ── serialization tests ─────────────────────────────────────────

    #[test]
    fn test_ivf_serialize_roundtrip() {
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 3,
                nprobe: 2,
                distance_metric: DistanceMetric::Cosine,
            },
        );

        let bytes = ivf.serialize_to_bytes();
        let deser = IvfIndex::deserialize_from_bytes(&bytes).expect("deserialize");
        assert_eq!(deser.centroids.len(), ivf.centroids.len());
        assert_eq!(deser.inverted_lists.len(), ivf.inverted_lists.len());
        assert_eq!(deser.config.nlist, ivf.config.nlist);
        assert_eq!(deser.config.nprobe, ivf.config.nprobe);
        assert_eq!(deser.config.distance_metric, ivf.config.distance_metric);

        // Same search results after round-trip
        let query = vec![1.0, 0.0];
        let before = ivf.search(&query, 5, &FilterBitset::all_set());
        let after = deser.search(&query, 5, &FilterBitset::all_set());
        assert_eq!(before, after);
    }

    #[test]
    fn test_ivf_serialize_empty() {
        let ivf = IvfIndex {
            centroids: Vec::new(),
            inverted_lists: Vec::new(),
            config: IvfConfig::default(),
        };
        let bytes = ivf.serialize_to_bytes();
        let deser = IvfIndex::deserialize_from_bytes(&bytes).expect("deserialize");
        assert!(deser.centroids.is_empty());
        assert!(deser.inverted_lists.is_empty());
    }

    // ── corrupt-count resilience (fuzz_archive crash) ─────────────────

    #[test]
    fn test_ivf_deserialize_rejects_corrupt_counts() {
        // centroid_count = u64::MAX with nothing left -> must return None, not panic
        let mut buf = Vec::new();
        buf.extend_from_slice(&0u64.to_le_bytes()); // nlist
        buf.extend_from_slice(&0u64.to_le_bytes()); // nprobe
        buf.push(0); // metric
        buf.extend_from_slice(&u64::MAX.to_le_bytes()); // centroid_count
        assert!(IvfIndex::deserialize_from_bytes(&buf).is_none());

        // centroid dim = u64::MAX with no room for a single f32 -> None
        let mut buf = Vec::new();
        buf.extend_from_slice(&0u64.to_le_bytes()); // nlist
        buf.extend_from_slice(&0u64.to_le_bytes()); // nprobe
        buf.push(0); // metric
        buf.extend_from_slice(&1u64.to_le_bytes()); // centroid_count
        buf.extend_from_slice(&u64::MAX.to_le_bytes()); // dim
        assert!(IvfIndex::deserialize_from_bytes(&buf).is_none());

        // entry_count huge with no room for one entry (16 id + 8 bs_len + 8 dim) -> None
        let mut buf = Vec::new();
        buf.extend_from_slice(&0u64.to_le_bytes()); // nlist
        buf.extend_from_slice(&0u64.to_le_bytes()); // nprobe
        buf.push(0); // metric
        buf.extend_from_slice(&0u64.to_le_bytes()); // centroid_count
        buf.extend_from_slice(&1u64.to_le_bytes()); // list_count
        buf.extend_from_slice(&u64::MAX.to_le_bytes()); // entry_count
        assert!(IvfIndex::deserialize_from_bytes(&buf).is_none());
    }

    #[test]
    fn test_ivf_serialize_euclidean() {
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 2,
                nprobe: 2,
                distance_metric: DistanceMetric::Euclidean,
            },
        );
        let bytes = ivf.serialize_to_bytes();
        let deser = IvfIndex::deserialize_from_bytes(&bytes).expect("deserialize");
        assert_eq!(deser.config.distance_metric, DistanceMetric::Euclidean);
    }

    /// FIND-1129: every tag `serialize_to_bytes` can write must come back as
    /// the same metric. The old mapping (`_ => Cosine`) turned a SparseDot
    /// image into a Cosine index on load, silently rescoring every search.
    #[test]
    fn test_ivf_serialize_roundtrips_every_metric() {
        for metric in [
            DistanceMetric::Cosine,
            DistanceMetric::Euclidean,
            DistanceMetric::SparseDot,
        ] {
            let ivf = IvfIndex {
                centroids: Vec::new(),
                inverted_lists: Vec::new(),
                config: IvfConfig {
                    nlist: 1,
                    nprobe: 1,
                    distance_metric: metric,
                },
            };
            let bytes = ivf.serialize_to_bytes();
            // Pin the WIRE tag, not just serialize↔deserialize self-consistency:
            // a coordinated change of both mappings would still roundtrip while
            // breaking the on-disk format. nlist (8) + nprobe (8) precede it.
            let expected_tag = match metric {
                DistanceMetric::Cosine => 0,
                DistanceMetric::Euclidean => 1,
                DistanceMetric::SparseDot => 2,
            };
            assert_eq!(bytes[16], expected_tag, "wire tag for {metric:?} changed");
            let deser = IvfIndex::deserialize_from_bytes(&bytes).expect("roundtrip");
            assert_eq!(
                deser.config.distance_metric, metric,
                "the metric tag must survive the roundtrip"
            );
        }
    }

    /// FIND-1129: an unknown metric tag means the image is invalid — it is
    /// not a Cosine index in disguise.
    #[test]
    fn test_ivf_deserialize_rejects_unknown_metric_tag() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&0u64.to_le_bytes()); // nlist
        buf.extend_from_slice(&0u64.to_le_bytes()); // nprobe
        buf.push(3); // no writer emits this tag
        buf.extend_from_slice(&0u64.to_le_bytes()); // centroid count
        buf.extend_from_slice(&0u64.to_le_bytes()); // inverted list count
        assert!(IvfIndex::deserialize_from_bytes(&buf).is_none());
    }

    // ── bitset filter tests ─────────────────────────────────────────

    #[test]
    fn test_ivf_search_with_bitset_filter() {
        let nodes = DashMap::new();
        for i in 0u128..4 {
            let mut bs = FilterBitset::new();
            if i == 0 || i == 2 {
                bs.set_bit(0);
            }
            nodes.insert(
                i,
                HnswNode {
                    id: i,
                    bitset: bs,
                    vec_data: VectorRepresentations::Full(vec![i as f32, 0.0]),
                    storage_offset: 0,
                    inv_cached_norm: 0.0,
                    norm_sq: 0.0,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
        }
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 2,
                nprobe: 2,
                distance_metric: DistanceMetric::Cosine,
            },
        );

        let mut mask = FilterBitset::new();
        mask.set_bit(0);
        let query = vec![1.0, 0.0];
        let results = ivf.search(&query, 10, &mask);
        // Only nodes 0 and 2 have bit 0 set
        for &(id, _) in &results {
            assert!(
                id == 0 || id == 2,
                "filtered results should only contain matching ids"
            );
        }
    }

    // ── nprobe clamping ─────────────────────────────────────────────

    #[test]
    fn test_ivf_nprobe_clamped() {
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 3,
                nprobe: 100, // larger than nlist
                distance_metric: DistanceMetric::Cosine,
            },
        );
        let query = vec![1.0, 0.0];
        // Should not panic — nprobe gets clamped to nlist (3)
        let results = ivf.search(&query, 5, &FilterBitset::all_set());
        assert!(!results.is_empty());
    }

    // ── integration with CPIndex ────────────────────────────────────

    #[test]
    fn test_ivf_via_cpindex_search() {
        use crate::index::graph::CPIndex;
        use crate::index::IndexType;

        let config = HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 50,
            ef_search: 50,
            ml: 1.0 / (8_f64).ln(),
            distance_metric: DistanceMetric::Cosine,
            flat_threshold: None,
            index_type: IndexType::Ivf,
            auto_tune: false,
        };
        let index = CPIndex::new_with_config(config);

        for i in 0u128..20 {
            let v = vec![(i as f32 * 0.1).sin(), (i as f32 * 0.1).cos()];
            index
                .add(i, FilterBitset::new(), VectorRepresentations::Full(v), 0)
                .expect("test vectors are non-zero-norm");
        }

        let query = vec![0.0, 1.0];
        let results = index.search_nearest(&query, None, None, &FilterBitset::all_set(), 5, None);
        assert_eq!(results.len(), 5, "IVF should return 5 results");
        for &(_, score) in &results {
            assert!(score.is_finite(), "IVF score must be finite");
        }
    }

    #[test]
    fn test_ivf_hnsw_compare_results() {
        use crate::index::graph::CPIndex;
        use crate::index::IndexType;

        // Build HNSW index
        let hnsw_config = HnswConfig {
            m: 8,
            m_max0: 16,
            ef_construction: 200,
            ef_search: 200,
            ml: 1.0 / (8_f64).ln(),
            distance_metric: DistanceMetric::Cosine,
            flat_threshold: None,
            index_type: IndexType::Hnsw,
            auto_tune: false,
        };
        let hnsw_idx = CPIndex::new_with_config(hnsw_config);

        // Build IVF index with same data
        let ivf_config = HnswConfig {
            ef_search: 200,
            distance_metric: DistanceMetric::Cosine,
            flat_threshold: None,
            index_type: IndexType::Ivf,
            ..HnswConfig::default()
        };
        let ivf_idx = CPIndex::new_with_config(ivf_config);

        // Insert same 20 vectors into both
        for i in 0u128..20 {
            let angle = (i as f32) * std::f32::consts::TAU / 20.0;
            let v = vec![angle.cos(), angle.sin()];
            hnsw_idx
                .add(
                    i,
                    FilterBitset::new(),
                    VectorRepresentations::Full(v.clone()),
                    0,
                )
                .expect("test vectors are non-zero-norm");
            ivf_idx
                .add(i, FilterBitset::new(), VectorRepresentations::Full(v), 0)
                .expect("test vectors are non-zero-norm");
        }

        let query = vec![1.0, 0.0];
        let hnsw_results =
            hnsw_idx.search_nearest(&query, None, None, &FilterBitset::all_set(), 5, None);
        let ivf_results =
            ivf_idx.search_nearest(&query, None, None, &FilterBitset::all_set(), 5, None);

        // Both should find 5 results; top-1 should be the same (id=0 → (1,0))
        assert_eq!(hnsw_results.len(), 5);
        assert_eq!(ivf_results.len(), 5);
        assert_eq!(
            hnsw_results[0].0, ivf_results[0].0,
            "top-1 should match between HNSW and IVF: HNSW got id={}, IVF got id={}",
            hnsw_results[0].0, ivf_results[0].0
        );
    }

    #[test]
    fn test_ivf_euclidean_negative_scores() {
        use crate::index::graph::CPIndex;
        use crate::index::IndexType;

        let config = HnswConfig {
            distance_metric: DistanceMetric::Euclidean,
            flat_threshold: None,
            index_type: IndexType::Ivf,
            ..HnswConfig::default()
        };
        let index = CPIndex::new_with_config(config);

        for i in 0u128..10 {
            let v = vec![(i as f32) * 2.0, (i as f32) * 2.0];
            index
                .add(i, FilterBitset::new(), VectorRepresentations::Full(v), 0)
                .expect("test vectors are non-zero-norm");
        }

        let query = vec![0.0, 0.0];
        let results = index.search_nearest(&query, None, None, &FilterBitset::all_set(), 3, None);
        for &(_, score) in &results {
            assert!(
                score <= 0.0,
                "Euclidean IVF score must be <= 0, got {}",
                score
            );
        }
    }

    #[test]
    fn test_ivf_topk_zero() {
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 2,
                nprobe: 1,
                distance_metric: DistanceMetric::Cosine,
            },
        );
        let results = ivf.search(&[1.0, 0.0], 0, &FilterBitset::all_set());
        assert!(results.is_empty());
    }

    #[test]
    fn test_ivf_many_nodes() {
        // 100 nodes, nlist = sqrt(100) = 10
        let nodes = make_nodes(100);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 10,
                nprobe: 10, // probe all
                distance_metric: DistanceMetric::Cosine,
            },
        );
        assert_eq!(ivf.centroids.len(), 10);

        let query = vec![1.0, 0.0];
        let results = ivf.search(&query, 10, &FilterBitset::all_set());
        assert_eq!(results.len(), 10);
        // Top-1 should be near (1,0) which is id=0
        assert_eq!(results[0].0, 0, "closest node to (1,0) should be id=0");
    }

    // ── FIND-411 (R3): dimension mismatch + score scale ─────────────

    /// An index holding a 3d node (id 1) and a 5d node (id 2).
    fn mixed_dimension_nodes() -> DashMap<u128, HnswNode> {
        let nodes = DashMap::new();
        for (id, vector) in [
            (1u128, vec![0.0, 1.0, 0.0]),
            (2u128, vec![1.0, 0.0, 0.0, 0.0, 0.0]),
        ] {
            nodes.insert(
                id,
                HnswNode {
                    id,
                    bitset: FilterBitset::new(),
                    vec_data: VectorRepresentations::Full(vector),
                    storage_offset: 0,
                    inv_cached_norm: 0.0,
                    norm_sq: 0.0,
                    flags: 0,
                    neighbor_lists: Vec::new(),
                },
            );
        }
        nodes
    }

    /// FIND-411 (R3.2): a mixed-dimension index used to **panic** while
    /// accumulating the centroids (`new_centroids[c][d] += val` with
    /// `d >= dim` → index out of bounds). On the permissive variant the
    /// entries of another dimension are dropped instead (FIND-495: `build`
    /// would now reject the batch — see
    /// `test_ivf_build_rejects_a_batch_of_another_dimension`).
    #[test]
    fn test_ivf_build_drops_the_entries_of_another_dimension() {
        let nodes = mixed_dimension_nodes();
        let ivf = IvfIndex::build_with_dimension(
            &nodes,
            &IvfConfig {
                nlist: 2,
                nprobe: 2,
                distance_metric: DistanceMetric::Cosine,
            },
            Some(3),
        );

        let total: usize = ivf.inverted_lists.iter().map(|l| l.len()).sum();
        assert_eq!(total, 1, "only the entries of the index dimension are kept");
        for list in &ivf.inverted_lists {
            for entry in list {
                assert_eq!(
                    entry.vector.len(),
                    3,
                    "every entry of the IVF must share the index dimension"
                );
            }
        }
    }

    /// FIND-411 (R3.1): a candidate whose dimension differs from the query
    /// scores `NaN` — the IVF must drop it instead of letting it survive the
    /// truncation and reach the caller with a `NaN` score.
    #[test]
    fn test_ivf_search_drops_the_dimension_mismatched_candidate() {
        let nodes = mixed_dimension_nodes();
        let ivf = IvfIndex::build_with_dimension(
            &nodes,
            &IvfConfig {
                nlist: 1,
                nprobe: 1,
                distance_metric: DistanceMetric::Euclidean,
            },
            Some(3),
        );

        let results = ivf.search(&[1.0, 0.0, 0.0], 5, &FilterBitset::all_set());
        for &(_, score) in &results {
            assert!(
                !score.is_nan(),
                "the IVF must never return a NaN score to the caller"
            );
        }
        assert!(
            results.iter().all(|&(id, _)| id == 1),
            "the 5d node is not a candidate for a 3d query"
        );
    }

    /// FIND-411 (R3.3): the IVF must return the same **score scale** as the
    /// flat scan and the HNSW traversal — a negative distance, not a negative
    /// squared distance.
    #[test]
    fn test_ivf_euclidean_score_uses_the_distance_scale() {
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 2,
                nprobe: 2,
                distance_metric: DistanceMetric::Euclidean,
            },
        );

        let query = vec![1.0, 0.0];
        let results = ivf.search(&query, 5, &FilterBitset::all_set());
        assert!(!results.is_empty());

        // The flat scan over the same corpus, same metric.
        let mut flat: Vec<(u128, f32)> = nodes
            .iter()
            .map(|r| {
                let node = r.value();
                let sim = crate::index::distance::f32_slice_similarity(
                    &query,
                    None,
                    node.vec_data.as_f32_slice().expect("full vector"),
                    DistanceMetric::Euclidean,
                );
                (node.id, sim)
            })
            .collect();
        flat.retain(|(_, score)| !score.is_nan());
        for entry in flat.iter_mut() {
            entry.1 = crate::index::euclidean_score_from_similarity(entry.1);
        }
        flat.sort_unstable_by(|a, b| total_cmp_sim(b.1, a.1));
        flat.truncate(5);

        assert_eq!(results.len(), flat.len());
        for (ivf_res, flat_res) in results.iter().zip(flat.iter()) {
            assert!(
                (ivf_res.1 - flat_res.1).abs() < 1e-5,
                "the IVF score {} differs from the flat score {} for id={}",
                ivf_res.1,
                flat_res.1,
                ivf_res.0
            );
        }
    }

    #[test]
    fn test_ivf_add_after_build_rejected() {
        // ERR-031: IVF is read-only after build; add must surface as Err
        // (replaced the old panic) so callers can propagate the rejection.
        let nodes = make_nodes(10);
        let ivf = build_2d(
            &nodes,
            &IvfConfig {
                nlist: 3,
                nprobe: 1,
                distance_metric: DistanceMetric::Cosine,
            },
        );
        let result = ivf.add(
            999,
            FilterBitset::new(),
            VectorRepresentations::Full(vec![1.0, 0.0]),
            0,
        );
        assert!(result.is_err(), "read-only IVF add must be rejected");
        assert_eq!(ivf.len(), 10, "rejected insert must not be stored");
    }
}
