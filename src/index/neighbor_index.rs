use crate::index::graph::NeighborVec;
use dashmap::DashMap;
use smallvec::SmallVec;

/// Owners of one target node: `(owner_id, layer)` per neighbor list that
/// contains the target. Inline capacity 4 covers the common degree; larger
/// inbound degrees spill to the heap.
type OwnersVec = SmallVec<[(u128, usize); 4]>;

/// Lock-free neighbor list index using DashMap.
///
/// Separates neighbor storage from `HnswNode` so that neighbor lists can be
/// read/written independently without holding a DashMap shard lock on the
/// node itself. Each (node_id, layer) pair is stored as a separate DashMap
/// entry, enabling concurrent reads/writes across different nodes/layers.
///
/// # Layout
/// `lists` is a `DashMap<(u128, usize), NeighborVec>` mapping each
/// (node_id, layer) pair to its neighbor list.
/// `id_to_meta` maps `node_id` → `num_layers`.
pub(crate) struct HnswNeighborIndex {
    /// DashMap of (node_id, layer) → neighbor list. No per-layer locks needed
    /// — DashMap shards provide concurrent access.
    lists: DashMap<(u128, usize), NeighborVec>,
    /// Maps `node_id` → `num_layers`.
    pub(crate) id_to_meta: DashMap<u128, usize>,
    /// Reverse index (FIND-1040): `target → [(owner, layer)]` for every
    /// neighbor list that contains `target`. Replaces the old `inbound`
    /// counter, which forced `remove_node` to scan every list (O(N·M) per
    /// delete, O(N²·M) on WAL replay); now a delete scrubs only the lists
    /// that actually point at the node — O(inbound degree · M).
    ///
    /// Termination of `shrink_neighbors` reads the count via
    /// `inbound_count` (= `owners[id].len()`), so the counter and the index
    /// can never disagree: this map is the single source of truth.
    ///
    /// Lock order within this index (Regla 8): `lists` shard → `owners`
    /// shard, never the reverse. `remove_node` drops the `owners` guard
    /// (via `remove`) before mutating `lists`. `link`/`unlink` evictions
    /// are atomic per shard (`remove_if`), so parallel rebuild workers
    /// sharing a target cannot wipe each other's entries; the remaining
    /// precondition is that `remove_node(id)` is not raced by a concurrent
    /// `link(id, …)` — the engine serializes deletes under its insert
    /// lock, and rebuild/drop paths remove whole nodes single-threaded.
    owners: DashMap<u128, OwnersVec>,
}

impl HnswNeighborIndex {
    pub fn new() -> Self {
        Self {
            lists: DashMap::new(),
            id_to_meta: DashMap::new(),
            owners: DashMap::new(),
        }
    }

    /// Number of neighbor lists (any layer) that currently contain `id`.
    /// Used by `shrink_neighbors` to preserve the node's last incoming link.
    #[inline]
    pub(crate) fn inbound_count(&self, id: u128) -> u32 {
        match self.owners.get(&id) {
            Some(v) => v.len() as u32,
            None => 0,
        }
    }

    /// Record that `(owner, layer)`'s list now contains `target`.
    fn link(&self, target: u128, owner: u128, layer: usize) {
        let mut v = self.owners.entry(target).or_default();
        if !v.contains(&(owner, layer)) {
            v.push((owner, layer));
        }
    }

    /// Drop the `(owner, layer)` entry from `target`'s owner list; evicts
    /// the target's entry when its last owner leaves so deleted reference
    /// sinks are fully released (ERR-012).
    fn unlink(&self, target: u128, owner: u128, layer: usize) {
        if let Some(mut v) = self.owners.get_mut(&target) {
            if let Some(pos) = v.iter().position(|&(o, l)| o == owner && l == layer) {
                v.swap_remove(pos);
            }
        }
        // Atomic eviction: `remove_if` re-checks the predicate under the
        // shard lock, so a concurrent `link` that landed between the
        // `get_mut` above and this call is not wiped (rebuild workers run
        // in parallel over shared targets; the old counter had the same
        // check-drop-remove window).
        self.owners.remove_if(&target, |_, v| v.is_empty());
    }

    /// Allocate space for a node with `num_layers` layers.
    /// Each layer starts empty. If a list already exists for `(id, layer)`
    /// (re-insert after a trait-level delete, duplicated snapshot id), its
    /// old contents are unlinked first so `owners` never keeps ghost
    /// entries pointing at a list that no longer references the target.
    pub fn allocate(&self, id: u128, num_layers: usize) {
        for layer in 0..num_layers {
            if let Some((_, old)) = self.lists.remove(&(id, layer)) {
                for &n in old.iter() {
                    self.unlink(n, id, layer);
                }
            }
            self.lists.insert((id, layer), NeighborVec::new());
        }
        self.id_to_meta.insert(id, num_layers);
    }

    /// Read a layer's neighbor list (cloned, for search/validation).
    pub fn get_neighbors(&self, id: u128, layer: usize) -> Option<NeighborVec> {
        self.lists.get(&(id, layer)).map(|v| v.clone())
    }

    /// Read a layer's neighbor list into a caller-provided buffer.
    ///
    /// Same data as `get_neighbors`, but without handing out a fresh owned copy:
    /// the caller supplies the buffer, so the O(M) allocation of this fallback
    /// path is paid once per *buffer* instead of once per access (ERR-045).
    /// The search path recycles those buffers through the per-thread pool
    /// (`search::pool`), which is why the pool needs a reader: without one it
    /// only ever accumulated buffers that nobody took.
    ///
    /// Returns `false` when the node has no such layer (the buffer is left
    /// untouched so the caller can return it to the pool).
    pub fn get_neighbors_into(&self, id: u128, layer: usize, out: &mut NeighborVec) -> bool {
        match self.lists.get(&(id, layer)) {
            Some(v) => {
                out.clear();
                out.extend_from_slice(&v);
                true
            }
            None => false,
        }
    }

    /// Read a layer's neighbor list by reference (no clone).
    ///
    /// For read-only consumers (BFS traversal, stats, validation, cache
    /// warmer) this avoids the O(M) allocation per access that
    /// `get_neighbors` pays to hand out an owned copy (ERR-045).
    pub fn get_neighbors_ref(
        &self,
        id: u128,
        layer: usize,
    ) -> Option<dashmap::mapref::one::Ref<'_, (u128, usize), NeighborVec>> {
        self.lists.get(&(id, layer))
    }

    /// Get the number of layers for a node, without cloning the neighbor list.
    pub fn num_layers(&self, id: u128) -> Option<usize> {
        self.id_to_meta.get(&id).map(|r| *r)
    }

    /// Get the length of a layer's neighbor list without cloning.
    #[allow(dead_code)]
    pub fn len_neighbors(&self, id: u128, layer: usize) -> Option<usize> {
        self.lists.get(&(id, layer)).map(|v| v.len())
    }

    /// Push a neighbor into a layer's list. Returns `true` if added (not duplicate).
    /// Returns `false` if the entry doesn't exist or neighbor already present.
    #[allow(dead_code)]
    pub fn add_neighbor(&self, id: u128, layer: usize, neighbor: u128) -> bool {
        match self.lists.get_mut(&(id, layer)) {
            Some(mut v) => {
                if v.contains(&neighbor) {
                    false
                } else {
                    v.push(neighbor);
                    self.link(neighbor, id, layer);
                    true
                }
            }
            None => false,
        }
    }

    /// Combined try-add + check-if-full in ONE DashMap entry access.
    ///
    /// Attempts to add `neighbor` to the layer list for `id`. If the neighbor
    /// was added (not a duplicate) AND the list length now exceeds `max_len`,
    /// returns `(true, Some(cloned_list))`. Otherwise returns `(added, None)`.
    ///
    /// Replaces the 3-access pattern (add_neighbor + len_neighbors + get_neighbors)
    /// used by `connect_layer_neighbors` during HNSW rebuild — reduces DashMap
    /// shard lock acquisitions from 3 to 1 per neighbor connection.
    pub fn try_add_and_get_if_full(
        &self,
        id: u128,
        layer: usize,
        neighbor: u128,
        max_len: usize,
    ) -> (bool, Option<NeighborVec>) {
        let entry = self.lists.entry((id, layer));
        match entry {
            dashmap::mapref::entry::Entry::Occupied(mut occupied) => {
                let list = occupied.get_mut();
                if list.contains(&neighbor) {
                    (false, None)
                } else {
                    list.push(neighbor);
                    self.link(neighbor, id, layer);
                    if list.len() > max_len {
                        (true, Some(list.clone()))
                    } else {
                        (true, None)
                    }
                }
            }
            dashmap::mapref::entry::Entry::Vacant(_) => (false, None),
        }
    }

    /// Replace a layer's neighbor list entirely (used after shrink/prune).
    /// Maintains the reverse index: removed entries unlink this list,
    /// added entries link it.
    pub fn set_neighbors(&self, id: u128, layer: usize, mut neighbors: NeighborVec) {
        // Single duplicate semantics (R2): every mutator stores each target
        // at most once per list, so `inbound_count` counts lists, matching
        // `link`'s dedup. Callers (incl. deserialized snapshots) may pass
        // duplicates; first occurrence wins. O(M²) on an already O(M²)
        // `contains`-based diff below.
        {
            let mut deduped = NeighborVec::new();
            for n in neighbors.drain(..) {
                if !deduped.contains(&n) {
                    deduped.push(n);
                }
            }
            neighbors = deduped;
        }
        let entry = self.lists.entry((id, layer));
        match entry {
            dashmap::mapref::entry::Entry::Occupied(mut oc) => {
                let old = oc.get_mut();
                for &n in old.iter() {
                    if !neighbors.contains(&n) {
                        self.unlink(n, id, layer);
                    }
                }
                for &n in neighbors.iter() {
                    if !old.contains(&n) {
                        self.link(n, id, layer);
                    }
                }
                *old = neighbors;
            }
            dashmap::mapref::entry::Entry::Vacant(v) => {
                for &n in neighbors.iter() {
                    self.link(n, id, layer);
                }
                v.insert(neighbors);
            }
        }
    }

    /// Remove a node and ALL trace of it from the index (ERR-012, FIND-1040):
    ///
    /// 1. Drop the node's own outbound lists, unlinking each target's
    ///    reverse entry (symmetrical with `add_neighbor` / `set_neighbors`).
    /// 2. Strip every remaining reference *to* the node via the reverse
    ///    index — only lists that actually contain `id` are touched,
    ///    O(inbound degree · M) instead of the old full scan O(N·L·M).
    /// 3. The node's own reverse entry is evicted by the `remove` in (2).
    ///
    /// Without this, deletes leak: the node's lists stay in the index and its
    /// neighbors' reverse entries keep counting a dead edge forever.
    pub fn remove_node(&self, id: u128) {
        // Orphan lists (created via `set_neighbors`' vacant path without
        // `allocate`, hence no meta) must also drop: derive their layers
        // from the reverse index. This full `owners` scan runs only on the
        // no-meta error path; the meta path stays O(own degree).
        let layers: Vec<usize> = match self.id_to_meta.remove(&id) {
            Some((_, num_layers)) => (0..num_layers).collect(),
            None => {
                let mut found: Vec<usize> = Vec::new();
                for entry in self.owners.iter() {
                    for &(owner, layer) in entry.value().iter() {
                        if owner == id && !found.contains(&layer) {
                            found.push(layer);
                        }
                    }
                }
                found
            }
        };
        for layer in layers {
            if let Some((_, neighbors)) = self.lists.remove(&(id, layer)) {
                for &n in neighbors.iter() {
                    self.unlink(n, id, layer);
                }
            }
        }
        // `owners.remove` releases the shard guard before we mutate `lists`
        // (lock order is always lists -> owners, never the reverse). Each
        // `remove_neighbor` re-unlinks `id`, which is now a no-op (entry
        // already gone), so scrubbing stays exact without extra bookkeeping.
        if let Some((_, owners)) = self.owners.remove(&id) {
            for (owner, layer) in owners {
                self.remove_neighbor(owner, layer, id);
            }
        }
    }

    /// Remove a specific neighbor from a layer's list (used in repair_orphan_links).
    #[allow(dead_code)]
    pub fn remove_neighbor(&self, id: u128, layer: usize, neighbor_id: u128) -> bool {
        match self.lists.get_mut(&(id, layer)) {
            Some(mut v) => {
                let before = v.len();
                v.retain(|n| *n != neighbor_id);
                if before != v.len() {
                    self.unlink(neighbor_id, id, layer);
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    /// Retain only specific neighbors in a layer (used in repair_orphan_links).
    #[allow(dead_code)]
    pub fn retain_neighbors<F>(&self, id: u128, layer: usize, mut f: F)
    where
        F: FnMut(&mut u128) -> bool,
    {
        if let Some(mut v) = self.lists.get_mut(&(id, layer)) {
            // The closure may rewrite the value; reconcile by ORIGINAL value
            // so a mutated-then-dropped entry never leaves a ghost owner.
            let mut removed: Vec<u128> = Vec::new();
            let mut added: Vec<u128> = Vec::new();
            let mut kept = NeighborVec::new();
            for orig in v.iter().copied() {
                let mut n = orig;
                if f(&mut n) {
                    if n != orig {
                        removed.push(orig);
                        added.push(n);
                    }
                    kept.push(n);
                } else {
                    removed.push(orig);
                }
            }
            *v = kept;
            for n in removed {
                self.unlink(n, id, layer);
            }
            for n in added {
                self.link(n, id, layer);
            }
        }
    }

    /// Collect all neighbor data (for serialization).
    pub fn collect_all(&self) -> Vec<(u128, Vec<NeighborVec>)> {
        let mut result = Vec::new();
        for entry in self.id_to_meta.iter() {
            let id = *entry.key();
            let num_layers = *entry.value();
            let mut layers = Vec::with_capacity(num_layers);
            for layer in 0..num_layers {
                if let Some(v) = self.lists.get(&(id, layer)) {
                    layers.push(v.clone());
                } else {
                    layers.push(NeighborVec::new());
                }
            }
            result.push((id, layers));
        }
        result
    }

    /// Iterate all neighbor data (for stats/validation).
    pub fn for_each<F>(&self, mut f: F)
    where
        F: FnMut(u128, &[NeighborVec]),
    {
        for entry in self.id_to_meta.iter() {
            let id = *entry.key();
            let num_layers = *entry.value();
            let layers = (0..num_layers)
                .map(|layer| {
                    self.lists
                        .get(&(id, layer))
                        .map(|v| v.clone())
                        .unwrap_or_default()
                })
                .collect::<Vec<NeighborVec>>();
            f(id, &layers);
        }
    }

    /// Returns `true` if the neighbor index contains no entries.
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }

    /// Returns the number of (node_id, layer) entries in the index.
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.lists.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// INV-024: verify `inbound_count(id)` equals the real number of neighbor
    /// lists (across all layers) that contain `id`, and that the sum of all
    /// inbound counters equals the total number of edges.
    fn check_inbound_invariant(idx: &HnswNeighborIndex) {
        let mut actual: HashMap<u128, u32> = HashMap::new();
        let mut total_edges: u32 = 0;
        for entry in idx.lists.iter() {
            for &n in entry.value().iter() {
                *actual.entry(n).or_insert(0) += 1;
                total_edges += 1;
            }
        }

        for (id, expected) in &actual {
            assert_eq!(
                idx.inbound_count(*id),
                *expected,
                "inbound mismatch for node {id}"
            );
        }
        // Nodes that exist but have no incoming references must count 0.
        for entry in idx.id_to_meta.iter() {
            let id = *entry.key();
            assert_eq!(
                idx.inbound_count(id),
                actual.get(&id).copied().unwrap_or(0),
                "inbound mismatch for node {id}"
            );
        }

        // FIND-1040: the reverse index (`owners`) must mirror the real edge
        // set exactly — target → (owner, layer) for every list containing it.
        let mut expected_owners: HashMap<u128, Vec<(u128, usize)>> = HashMap::new();
        for entry in idx.lists.iter() {
            let (owner, layer) = *entry.key();
            for &n in entry.value().iter() {
                let v = expected_owners.entry(n).or_default();
                if !v.contains(&(owner, layer)) {
                    v.push((owner, layer));
                }
            }
        }
        let mut owner_sum: usize = 0;
        for entry in idx.owners.iter() {
            owner_sum += entry.value().len();
            let mut got: Vec<(u128, usize)> = entry.value().iter().copied().collect();
            got.sort_unstable();
            let mut exp: Vec<(u128, usize)> = Vec::new();
            if let Some(v) = expected_owners.get(entry.key()) {
                exp = v.clone();
            }
            exp.sort_unstable();
            assert_eq!(got, exp, "owners mismatch for target {}", entry.key());
        }
        for target in expected_owners.keys() {
            assert!(
                idx.owners.contains_key(target),
                "owners missing target {target} with real incoming edges"
            );
        }
        assert_eq!(
            owner_sum, total_edges as usize,
            "sum of owners != total edges"
        );
    }

    /// `get_neighbors_into` must fill the caller's buffer with exactly the same
    /// data `get_neighbors` hands out, must reuse the buffer's capacity (that is
    /// the whole point of the per-thread pool) and must report "absent" without
    /// touching the buffer.
    #[test]
    fn get_neighbors_into_fills_caller_buffer() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(7, 2);
        assert!(idx.add_neighbor(7, 0, 11));
        assert!(idx.add_neighbor(7, 0, 12));

        let mut buf: NeighborVec = NeighborVec::new();
        assert!(idx.get_neighbors_into(7, 0, &mut buf));
        assert_eq!(buf.as_slice(), &[11, 12]);
        assert_eq!(buf, idx.get_neighbors(7, 0).unwrap());

        // Layer 1 exists but has no neighbors yet: "present but empty".
        assert!(idx.get_neighbors_into(7, 1, &mut buf));
        assert!(buf.is_empty());

        // A node that does not exist must report false and leave the buffer as-is.
        buf.clear();
        buf.push(99);
        assert!(!idx.get_neighbors_into(999, 0, &mut buf));
        assert_eq!(
            buf.as_slice(),
            &[99],
            "the buffer must be untouched on absent"
        );
    }

    #[test]
    fn inbound_count_increments_on_insert() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 1);
        idx.allocate(2, 1);

        assert!(idx.add_neighbor(1, 0, 2));
        assert_eq!(idx.inbound_count(2), 1);

        // Duplicate insert must not double-count.
        assert!(!idx.add_neighbor(1, 0, 2));
        assert_eq!(idx.inbound_count(2), 1);
    }

    #[test]
    fn set_neighbors_replace_updates_both_sides() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 1);
        idx.allocate(2, 1);
        idx.allocate(3, 1);
        idx.allocate(4, 1);

        let mut old = NeighborVec::new();
        old.push(2);
        old.push(3);
        idx.set_neighbors(1, 0, old);
        assert_eq!(idx.inbound_count(2), 1);
        assert_eq!(idx.inbound_count(3), 1);

        // Replace [2,3] with [3,4]: 2 loses a reference, 4 gains one, 3 stays.
        let mut next = NeighborVec::new();
        next.push(3);
        next.push(4);
        idx.set_neighbors(1, 0, next);
        assert_eq!(idx.inbound_count(2), 0, "old target must be decremented");
        assert_eq!(idx.inbound_count(3), 1, "kept target unchanged");
        assert_eq!(idx.inbound_count(4), 1, "new target must be incremented");
    }

    #[test]
    fn remove_neighbor_decrements_target() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 1);
        idx.allocate(2, 1);

        let mut v = NeighborVec::new();
        v.push(2);
        idx.set_neighbors(1, 0, v);
        assert_eq!(idx.inbound_count(2), 1);

        assert!(idx.remove_neighbor(1, 0, 2));
        assert_eq!(idx.inbound_count(2), 0);

        // Removing an absent neighbor must not under-decrement.
        assert!(!idx.remove_neighbor(1, 0, 2));
        assert_eq!(idx.inbound_count(2), 0);
    }

    #[test]
    fn remove_node_cleans_all_targets_and_meta() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 2);
        idx.allocate(2, 1);
        idx.allocate(3, 1);

        let mut v = NeighborVec::new();
        v.push(2);
        idx.set_neighbors(1, 0, v);
        let mut v = NeighborVec::new();
        v.push(3);
        idx.set_neighbors(1, 1, v);
        assert_eq!(idx.inbound_count(2), 1);
        assert_eq!(idx.inbound_count(3), 1);

        idx.remove_node(1);
        assert_eq!(idx.inbound_count(2), 0);
        assert_eq!(idx.inbound_count(3), 0);
        assert!(
            idx.num_layers(1).is_none(),
            "removed node meta must be gone"
        );
    }

    #[test]
    fn remove_node_evicts_zero_inbound_node_after_delete() {
        // ERR-012: deleting a middle node in chain A→B→C must:
        // 1. Drop B's own lists and meta.
        // 2. Decrement B's former outbound neighbor inbound (C loses B's
        //    contribution).
        // 3. Scrub every inbound reference to B from other lists (A, C no
        //    longer point at a deleted id).
        // 4. Evict B's inbound counter entirely once nothing references it.
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 1); // A
        idx.allocate(2, 1); // B
        idx.allocate(3, 1); // C

        // A→B, B→C, C→B (bidirectional edges like real HNSW links).
        let mut a = NeighborVec::new();
        a.push(2);
        idx.set_neighbors(1, 0, a);
        let mut b = NeighborVec::new();
        b.push(3);
        idx.set_neighbors(2, 0, b);
        let mut c = NeighborVec::new();
        c.push(2);
        idx.set_neighbors(3, 0, c);

        assert_eq!(idx.inbound_count(2), 2); // referenced by A and C
        assert_eq!(idx.inbound_count(3), 1); // referenced by B
        check_inbound_invariant(&idx);

        idx.remove_node(2); // delete B

        // B's own meta and lists are gone.
        assert!(idx.num_layers(2).is_none(), "B's meta must be removed");
        assert!(
            idx.get_neighbors(2, 0).is_none(),
            "B's outbound lists must be removed"
        );
        // B's contribution to C is gone: C's inbound must drop to 0 and C's
        // list must no longer reference B.
        assert_eq!(idx.inbound_count(3), 0, "C's inbound must lose B's edge");
        assert!(
            !idx.get_neighbors(3, 0).unwrap_or_default().contains(&2),
            "C's list must not reference deleted B"
        );
        // A must also stop referencing B.
        assert!(
            !idx.get_neighbors(1, 0).unwrap_or_default().contains(&2),
            "A's list must not reference deleted B"
        );
        // Eviction: nothing references B anymore, so its counter entry is
        // removed entirely (zero-reference node released, no leak).
        assert!(
            idx.owners.get(&2).is_none(),
            "deleted node's reverse-index entry must be evicted"
        );
        check_inbound_invariant(&idx);
    }

    #[test]
    fn property_inbound_consistent_after_mixed_ops() {
        // INV-024 property test: after a deterministic pseudo-random sequence of
        // insert / replace / remove, inbound counters must match the real edge
        // set. Uses a fixed-seed LCG (no external rand) so the sequence is
        // reproducible.
        const NODES: u128 = 6;
        const LAYERS: usize = 2;

        let idx = HnswNeighborIndex::new();
        for id in 0..NODES {
            idx.allocate(id, LAYERS);
        }

        let mut state: u64 = 0x1234_5678_9abc_def0;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u32
        };

        for step in 0..300u32 {
            let op = next() % 4;
            let src = (next() as u128) % NODES;
            let layer = (next() as usize) % LAYERS;
            match op {
                0 => {
                    let tgt = (next() as u128) % NODES;
                    idx.add_neighbor(src, layer, tgt);
                }
                1 => {
                    // Duplicates on purpose: `set_neighbors` dedups at its
                    // choke point, and the invariant must hold either way.
                    let mut v = NeighborVec::new();
                    for _ in 0..(next() % 4) {
                        v.push((next() as u128) % NODES);
                    }
                    idx.set_neighbors(src, layer, v);
                }
                2 => {
                    let tgt = (next() as u128) % NODES;
                    idx.remove_neighbor(src, layer, tgt);
                }
                // FIND-1040: exercise the reverse-index delete path too —
                // scrubbing inbound references must keep `owners` exact.
                _ => {
                    idx.remove_node(src);
                    // Re-allocate when the node is fully gone (empty orphan
                    // lists without meta may survive `remove_node`; they
                    // carry no edges and `allocate` overwrites them).
                    if idx.num_layers(src).is_none() && idx.get_neighbors(src, 0).is_none() {
                        idx.allocate(src, LAYERS);
                    }
                }
            }
            if step % 25 == 24 {
                check_inbound_invariant(&idx);
            }
        }
        check_inbound_invariant(&idx);
    }
}
