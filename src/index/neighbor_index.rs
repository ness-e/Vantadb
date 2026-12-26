use crate::index::graph::NeighborVec;
use dashmap::DashMap;
use parking_lot::RwLock;
use smallvec::SmallVec;
use std::collections::HashSet;

/// Internal compact neighbor list using `u32` slot IDs (U-29).
///
/// Inline size is `32 * 4 = 128B` (+ SmallVec tag/len) vs `32 * 16 = 512B`
/// for `SmallVec<[u128; 32]>` — ~3.67× smaller per `(node, layer)` entry
/// while keeping `CPIndex::nodes` and `HnswNode::neighbor_lists` 100%
/// API-compatible (`tests/api/public-api.txt`).
type CompactNeighborVec = SmallVec<[u32; 32]>;

/// Owners of one target slot: `(owner_slot, layer)` per neighbor list that
/// contains the target. Inline capacity 4 covers the common degree; larger
/// inbound degrees spill to the heap.
type OwnersVec = SmallVec<[(u32, u16); 4]>;

const UNALLOCATED_LAYERS: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct NodeSlotMeta {
    slot: u32,
    num_layers: u32,
}

/// Bidirectional slot table mapping external `u128` node IDs to compact `u32`
/// internal slots. Always a **leaf** lock: never acquires any DashMap lock
/// while held (Regla 8).
struct SlotTable {
    id_by_slot: Vec<u128>,
    free: Vec<u32>,
}

impl SlotTable {
    fn new() -> Self {
        Self {
            id_by_slot: Vec::new(),
            free: Vec::new(),
        }
    }

    fn alloc_slot(&mut self, id: u128) -> u32 {
        if let Some(slot) = self.free.pop() {
            self.id_by_slot[slot as usize] = id;
            slot
        } else {
            let len = self.id_by_slot.len();
            assert!(
                len < u32::MAX as usize,
                "HnswNeighborIndex slot table exceeded u32::MAX nodes"
            );
            let slot = len as u32;
            self.id_by_slot.push(id);
            slot
        }
    }

    #[inline]
    fn resolve(&self, slot: u32) -> u128 {
        self.id_by_slot[slot as usize]
    }
}

/// Lock-free neighbor list index using DashMap with compact `u32` slot IDs.
///
/// Separates neighbor storage from `HnswNode` so that neighbor lists can be
/// read/written independently without holding a DashMap shard lock on the
/// node itself. Each `(owner_slot, layer)` pair is stored as a separate
/// DashMap entry, enabling concurrent reads/writes across different
/// nodes/layers while shrinking inline list storage ~3.67× (U-29).
///
/// Lock order within this index (Regla 8 — strict DAG, never reversed):
///   `meta` (briefly) → dropped; then `lists` → `owners`;
///   `slot_table` is strictly a **leaf** lock (never acquires another lock).
pub(crate) struct HnswNeighborIndex {
    /// Maps external `node_id: u128` → `(slot: u32, num_layers: u32)`.
    meta: DashMap<u128, NodeSlotMeta>,
    /// Compact `slot → external u128` table (leaf lock).
    slot_table: RwLock<SlotTable>,
    /// DashMap of `(owner_slot, layer)` → compact `u32` neighbor list.
    lists: DashMap<(u32, usize), CompactNeighborVec>,
    /// Reverse index (FIND-1040): `target_slot → [(owner_slot, layer)]` for
    /// every neighbor list that contains `target_slot`.
    ///
    /// Single source of truth for both `inbound_count` and
    /// `repair_orphan_links_using_owners` (U-32).
    owners: DashMap<u32, OwnersVec>,
}

impl HnswNeighborIndex {
    pub fn new() -> Self {
        Self {
            meta: DashMap::new(),
            slot_table: RwLock::new(SlotTable::new()),
            lists: DashMap::new(),
            owners: DashMap::new(),
        }
    }

    /// Rough memory estimate in bytes for `CPIndex::estimate_memory_bytes`.
    pub(crate) fn estimated_bytes(&self) -> usize {
        let node_meta_bytes = self.meta.len()
            * (std::mem::size_of::<(u128, NodeSlotMeta)>() + std::mem::size_of::<u128>());
        let list_bytes = self.lists.len()
            * (std::mem::size_of::<(u32, usize)>() + std::mem::size_of::<CompactNeighborVec>());
        let owner_bytes =
            self.owners.len() * (std::mem::size_of::<u32>() + std::mem::size_of::<OwnersVec>());
        node_meta_bytes + list_bytes + owner_bytes
    }

    #[inline]
    fn slot_of(&self, id: u128) -> Option<u32> {
        self.meta.get(&id).map(|m| m.slot)
    }

    #[inline]
    fn intern_slot(&self, id: u128) -> u32 {
        if let Some(m) = self.meta.get(&id) {
            return m.slot;
        }
        let entry = self.meta.entry(id);
        match entry {
            dashmap::mapref::entry::Entry::Occupied(oc) => oc.get().slot,
            dashmap::mapref::entry::Entry::Vacant(v) => {
                let slot = self.slot_table.write().alloc_slot(id);
                v.insert(NodeSlotMeta {
                    slot,
                    num_layers: UNALLOCATED_LAYERS,
                });
                slot
            }
        }
    }

    #[inline]
    fn resolve_slot(&self, slot: u32) -> u128 {
        self.slot_table.read().resolve(slot)
    }

    #[inline]
    fn resolve_slots_into(&self, compact: &[u32], out: &mut NeighborVec) {
        let table = self.slot_table.read();
        out.clear();
        out.reserve(compact.len());
        for &slot in compact {
            out.push(table.resolve(slot));
        }
    }

    /// Number of neighbor lists (any layer) that currently contain `id`.
    /// Used by `shrink_neighbors` to preserve the node's last incoming link.
    #[inline]
    pub(crate) fn inbound_count(&self, id: u128) -> u32 {
        let Some(slot) = self.slot_of(id) else {
            return 0;
        };
        match self.owners.get(&slot) {
            Some(v) => v.len() as u32,
            None => 0,
        }
    }

    /// Record that `(owner_slot, layer)`'s list now contains `target_slot`.
    fn link(&self, target_slot: u32, owner_slot: u32, layer: usize) {
        let layer_u16 = u16::try_from(layer).unwrap_or(u16::MAX);
        let mut v = self.owners.entry(target_slot).or_default();
        if !v.contains(&(owner_slot, layer_u16)) {
            v.push((owner_slot, layer_u16));
        }
    }

    /// Drop `(owner_slot, layer)` from `target_slot`'s owner list; evicts
    /// the entry atomically when its last owner leaves (ERR-012).
    fn unlink(&self, target_slot: u32, owner_slot: u32, layer: usize) {
        let layer_u16 = u16::try_from(layer).unwrap_or(u16::MAX);
        if let Some(mut v) = self.owners.get_mut(&target_slot) {
            if let Some(pos) = v
                .iter()
                .position(|&(o, l)| o == owner_slot && l == layer_u16)
            {
                v.swap_remove(pos);
            }
        }
        self.owners.remove_if(&target_slot, |_, v| v.is_empty());
    }

    /// Allocate space for a node with `num_layers` layers.
    /// Each layer starts empty. Existing lists for `(slot, layer)` are
    /// unlinked first so `owners` never retains ghost entries.
    pub fn allocate(&self, id: u128, num_layers: usize) {
        let layers_u32 = u32::try_from(num_layers).unwrap_or(UNALLOCATED_LAYERS - 1);
        let slot = match self.meta.entry(id) {
            dashmap::mapref::entry::Entry::Occupied(mut oc) => {
                oc.get_mut().num_layers = layers_u32;
                oc.get().slot
            }
            dashmap::mapref::entry::Entry::Vacant(v) => {
                let slot = self.slot_table.write().alloc_slot(id);
                v.insert(NodeSlotMeta {
                    slot,
                    num_layers: layers_u32,
                });
                slot
            }
        };
        for layer in 0..num_layers {
            if let Some((_, old)) = self.lists.remove(&(slot, layer)) {
                for &n_slot in old.iter() {
                    self.unlink(n_slot, slot, layer);
                }
            }
            self.lists.insert((slot, layer), CompactNeighborVec::new());
        }
    }

    /// Read a layer's neighbor list (cloned & expanded to `u128`).
    pub fn get_neighbors(&self, id: u128, layer: usize) -> Option<NeighborVec> {
        let slot = self.slot_of(id)?;
        let compact: CompactNeighborVec = self.lists.get(&(slot, layer))?.clone();
        let mut out = NeighborVec::new();
        self.resolve_slots_into(&compact, &mut out);
        Some(out)
    }

    /// Read a layer's neighbor list into a caller-provided buffer (ERR-045).
    /// Returns `false` when the node has no such layer (leaving `out` untouched).
    pub fn get_neighbors_into(&self, id: u128, layer: usize, out: &mut NeighborVec) -> bool {
        let Some(slot) = self.slot_of(id) else {
            return false;
        };
        let compact: Option<CompactNeighborVec> = self.lists.get(&(slot, layer)).map(|v| v.clone());
        match compact {
            Some(c) => {
                self.resolve_slots_into(&c, out);
                true
            }
            None => false,
        }
    }

    /// Visit each neighbor `u128` ID of `(id, layer)` without holding
    /// `slot_table` across the user callback (Regla 8: `slot_table` stays a
    /// strict leaf lock).
    pub fn for_each_neighbor<F>(&self, id: u128, layer: usize, mut f: F)
    where
        F: FnMut(u128),
    {
        let Some(slot) = self.slot_of(id) else {
            return;
        };
        let Some(compact) = self.lists.get(&(slot, layer)).map(|v| v.clone()) else {
            return;
        };
        let resolved: SmallVec<[u128; 32]> = {
            let table = self.slot_table.read();
            compact
                .iter()
                .map(|&n_slot| table.resolve(n_slot))
                .collect()
        };
        for neighbor_id in resolved {
            f(neighbor_id);
        }
    }

    /// Get the number of layers for an allocated node.
    pub fn num_layers(&self, id: u128) -> Option<usize> {
        let m = self.meta.get(&id)?;
        (m.num_layers != UNALLOCATED_LAYERS).then_some(m.num_layers as usize)
    }

    /// Get the length of a layer's neighbor list without cloning.
    pub fn len_neighbors(&self, id: u128, layer: usize) -> Option<usize> {
        let slot = self.slot_of(id)?;
        self.lists.get(&(slot, layer)).map(|v| v.len())
    }

    /// Push a neighbor into a layer's list. Returns `true` if added (not duplicate).
    #[allow(dead_code)]
    pub fn add_neighbor(&self, id: u128, layer: usize, neighbor: u128) -> bool {
        let Some(owner_slot) = self.slot_of(id) else {
            return false;
        };
        let nbr_slot = self.intern_slot(neighbor);
        match self.lists.get_mut(&(owner_slot, layer)) {
            Some(mut v) => {
                if v.contains(&nbr_slot) {
                    false
                } else {
                    v.push(nbr_slot);
                    self.link(nbr_slot, owner_slot, layer);
                    true
                }
            }
            None => false,
        }
    }

    /// Combined try-add + check-if-full in ONE DashMap entry access on `lists`.
    pub fn try_add_and_get_if_full(
        &self,
        id: u128,
        layer: usize,
        neighbor: u128,
        max_len: usize,
    ) -> (bool, Option<NeighborVec>) {
        let Some(owner_slot) = self.slot_of(id) else {
            return (false, None);
        };
        let nbr_slot = self.intern_slot(neighbor);
        let full_compact = {
            let entry = self.lists.entry((owner_slot, layer));
            match entry {
                dashmap::mapref::entry::Entry::Occupied(mut occupied) => {
                    let list = occupied.get_mut();
                    if list.contains(&nbr_slot) {
                        return (false, None);
                    }
                    list.push(nbr_slot);
                    self.link(nbr_slot, owner_slot, layer);
                    if list.len() > max_len {
                        Some(list.clone())
                    } else {
                        None
                    }
                }
                dashmap::mapref::entry::Entry::Vacant(_) => return (false, None),
            }
        };
        match full_compact {
            Some(c) => {
                let mut out = NeighborVec::new();
                self.resolve_slots_into(&c, &mut out);
                (true, Some(out))
            }
            None => (true, None),
        }
    }

    /// Replace a layer's neighbor list entirely (used after shrink/prune).
    /// Maintains the reverse index: removed entries unlink this list,
    /// added entries link it.
    pub fn set_neighbors(&self, id: u128, layer: usize, neighbors: NeighborVec) {
        let owner_slot = self.intern_slot(id);
        let mut deduped = CompactNeighborVec::new();
        for n in neighbors {
            let n_slot = self.intern_slot(n);
            if !deduped.contains(&n_slot) {
                deduped.push(n_slot);
            }
        }
        let entry = self.lists.entry((owner_slot, layer));
        match entry {
            dashmap::mapref::entry::Entry::Occupied(mut oc) => {
                let old = oc.get_mut();
                for &n_slot in old.iter() {
                    if !deduped.contains(&n_slot) {
                        self.unlink(n_slot, owner_slot, layer);
                    }
                }
                for &n_slot in deduped.iter() {
                    if !old.contains(&n_slot) {
                        self.link(n_slot, owner_slot, layer);
                    }
                }
                *old = deduped;
            }
            dashmap::mapref::entry::Entry::Vacant(v) => {
                for &n_slot in deduped.iter() {
                    self.link(n_slot, owner_slot, layer);
                }
                v.insert(deduped);
            }
        }
    }

    /// Remove a node and ALL trace of it from the index (ERR-012, FIND-1040).
    pub fn remove_node(&self, id: u128) {
        let Some((_, meta)) = self.meta.remove(&id) else {
            return;
        };
        let slot = meta.slot;
        let layers: Vec<usize> = if meta.num_layers != UNALLOCATED_LAYERS {
            (0..meta.num_layers as usize).collect()
        } else {
            let mut found: Vec<usize> = Vec::new();
            for entry in self.owners.iter() {
                for &(owner_slot, layer_u16) in entry.value().iter() {
                    if owner_slot == slot && !found.contains(&(layer_u16 as usize)) {
                        found.push(layer_u16 as usize);
                    }
                }
            }
            found
        };
        for layer in layers {
            if let Some((_, neighbors)) = self.lists.remove(&(slot, layer)) {
                for &n_slot in neighbors.iter() {
                    self.unlink(n_slot, slot, layer);
                }
            }
        }
        // `owners.remove` releases the shard guard before mutating `lists`.
        if let Some((_, owners)) = self.owners.remove(&slot) {
            for (owner_slot, layer_u16) in owners {
                let layer = layer_u16 as usize;
                if let Some(mut v) = self.lists.get_mut(&(owner_slot, layer)) {
                    v.retain(|n| *n != slot);
                }
            }
        }
        // Recycle `slot` only once no owner references it (prevents ABA on
        // dangling links created by raw `nodes.remove`).
        //
        // Precondition (Regla 8): `remove_node(id)` must not race a concurrent
        // `link(id, …)` — the storage engine serializes deletes under its
        // `insert_lock`, and rebuild/drop paths remove whole nodes
        // single-threaded. Note: if a layer `>= num_layers` was inserted via
        // `set_neighbors` on an unallocated node, its residual `meta` entry
        // is already dropped above and its outbound lists are found by the
        // `owners` fallback scan.
        if !self.owners.contains_key(&slot) {
            self.slot_table.write().free.push(slot);
        }
    }

    /// Remove a specific neighbor from a layer's list.
    #[allow(dead_code)]
    pub fn remove_neighbor(&self, id: u128, layer: usize, neighbor_id: u128) -> bool {
        let (Some(owner_slot), Some(nbr_slot)) = (self.slot_of(id), self.slot_of(neighbor_id))
        else {
            return false;
        };
        match self.lists.get_mut(&(owner_slot, layer)) {
            Some(mut v) => {
                let before = v.len();
                v.retain(|n| *n != nbr_slot);
                if before != v.len() {
                    self.unlink(nbr_slot, owner_slot, layer);
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    /// Retain only specific neighbors in a layer.
    #[allow(dead_code)]
    pub fn retain_neighbors<F>(&self, id: u128, layer: usize, mut f: F)
    where
        F: FnMut(&mut u128) -> bool,
    {
        let Some(owner_slot) = self.slot_of(id) else {
            return;
        };
        let Some(current) = self.lists.get(&(owner_slot, layer)).map(|v| v.clone()) else {
            return;
        };
        let mut removed: Vec<u32> = Vec::new();
        let mut added: Vec<u32> = Vec::new();
        let mut kept = CompactNeighborVec::new();
        for orig_slot in current.iter().copied() {
            let orig_id = self.resolve_slot(orig_slot);
            let mut n_id = orig_id;
            if f(&mut n_id) {
                if n_id != orig_id {
                    let new_slot = self.intern_slot(n_id);
                    removed.push(orig_slot);
                    added.push(new_slot);
                    kept.push(new_slot);
                } else {
                    kept.push(orig_slot);
                }
            } else {
                removed.push(orig_slot);
            }
        }
        if let Some(mut v) = self.lists.get_mut(&(owner_slot, layer)) {
            *v = kept;
        }
        for n_slot in removed {
            self.unlink(n_slot, owner_slot, layer);
        }
        for n_slot in added {
            self.link(n_slot, owner_slot, layer);
        }
    }

    /// Reverse-index-driven orphan link repair (U-32, FIND-1040).
    ///
    /// Steady state (0 orphans): zero `NeighborVec` clones, zero `lists`
    /// lookups, zero write locks — checks only `owners` target keys against
    /// `active_nodes`. When dead targets exist, scrubs only the affected
    /// `(owner_slot, layer)` lists and returns:
    /// `(scanned_nodes, total_layers, repaired_links, repaired_owner_layers)`.
    pub(crate) fn repair_orphan_links_using_owners(
        &self,
        active_nodes: &HashSet<u128>,
    ) -> (u64, u64, u64, Vec<(u128, usize)>) {
        let scanned_nodes = self
            .meta
            .iter()
            .filter(|e| e.value().num_layers != UNALLOCATED_LAYERS)
            .count() as u64;
        let total_layers = self.lists.len() as u64;

        // Phase 2: snapshot `owners` first, then resolve target slots via
        // `slot_table` so `slot_table` is never held while iterating DashMap
        // shards (Regla 8: strict leaf lock).
        let owners_snapshot: Vec<(u32, OwnersVec)> = self
            .owners
            .iter()
            .map(|entry| (*entry.key(), entry.value().clone()))
            .collect();
        let mut dead_targets: Vec<u32> = Vec::new();
        let mut affected: HashSet<(u32, usize)> = HashSet::new();
        {
            let table = self.slot_table.read();
            for (target_slot, owners_vec) in owners_snapshot {
                let target_id = table.resolve(target_slot);
                if !active_nodes.contains(&target_id) {
                    dead_targets.push(target_slot);
                    for &(owner_slot, layer_u16) in owners_vec.iter() {
                        affected.insert((owner_slot, layer_u16 as usize));
                    }
                }
            }
        }

        if affected.is_empty() {
            return (scanned_nodes, total_layers, 0, Vec::new());
        }

        let dead_set: HashSet<u32> = dead_targets.into_iter().collect();
        let mut repaired_links: u64 = 0;
        let mut repaired_pairs: Vec<(u128, usize)> = Vec::with_capacity(affected.len());

        // Phase 3: scrub only the affected `(owner_slot, layer)` lists.
        for (owner_slot, layer) in affected {
            let mut removed_slots: SmallVec<[u32; 8]> = SmallVec::new();
            if let Some(mut list) = self.lists.get_mut(&(owner_slot, layer)) {
                let mut kept = CompactNeighborVec::new();
                for &n_slot in list.iter() {
                    if dead_set.contains(&n_slot) {
                        removed_slots.push(n_slot);
                    } else {
                        kept.push(n_slot);
                    }
                }
                if !removed_slots.is_empty() {
                    repaired_links += removed_slots.len() as u64;
                    *list = kept;
                }
            }
            if !removed_slots.is_empty() {
                for n_slot in removed_slots {
                    self.unlink(n_slot, owner_slot, layer);
                }
                let owner_id = self.resolve_slot(owner_slot);
                repaired_pairs.push((owner_id, layer));
            }
        }

        (scanned_nodes, total_layers, repaired_links, repaired_pairs)
    }

    /// Collect all neighbor data (for serialization).
    pub fn collect_all(&self) -> Vec<(u128, Vec<NeighborVec>)> {
        let mut entries: Vec<(u128, u32, usize)> = Vec::with_capacity(self.meta.len());
        for entry in self.meta.iter() {
            let m = *entry.value();
            if m.num_layers != UNALLOCATED_LAYERS {
                entries.push((*entry.key(), m.slot, m.num_layers as usize));
            }
        }
        let mut result = Vec::with_capacity(entries.len());
        for (id, slot, num_layers) in entries {
            let mut layers = Vec::with_capacity(num_layers);
            for layer in 0..num_layers {
                if let Some(compact) = self.lists.get(&(slot, layer)).map(|v| v.clone()) {
                    let mut expanded = NeighborVec::new();
                    self.resolve_slots_into(&compact, &mut expanded);
                    layers.push(expanded);
                } else {
                    layers.push(NeighborVec::new());
                }
            }
            result.push((id, layers));
        }
        result
    }

    /// Iterate all neighbor data (for tests).
    #[cfg(test)]
    pub fn for_each<F>(&self, mut f: F)
    where
        F: FnMut(u128, &[NeighborVec]),
    {
        for (id, layers) in self.collect_all() {
            f(id, &layers);
        }
    }

    /// Returns `true` if the neighbor index contains no entries.
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }

    /// Returns the number of `(owner_slot, layer)` entries in the index.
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
        let snapshot: Vec<(u32, usize, CompactNeighborVec)> = idx
            .lists
            .iter()
            .map(|e| (e.key().0, e.key().1, e.value().clone()))
            .collect();
        for (_, _, compact) in &snapshot {
            for &n_slot in compact.iter() {
                let n = idx.resolve_slot(n_slot);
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
        for entry in idx.meta.iter() {
            let id = *entry.key();
            if entry.value().num_layers != UNALLOCATED_LAYERS {
                assert_eq!(
                    idx.inbound_count(id),
                    actual.get(&id).copied().unwrap_or(0),
                    "inbound mismatch for node {id}"
                );
            }
        }

        // FIND-1040: verify reverse index `owners` mirrors the exact edge set.
        let mut expected_owners: HashMap<u128, Vec<(u128, usize)>> = HashMap::new();
        for (owner_slot, layer, compact) in &snapshot {
            let owner = idx.resolve_slot(*owner_slot);
            for &n_slot in compact.iter() {
                let n = idx.resolve_slot(n_slot);
                let v = expected_owners.entry(n).or_default();
                if !v.contains(&(owner, *layer)) {
                    v.push((owner, *layer));
                }
            }
        }
        let mut owner_sum: usize = 0;
        for entry in idx.owners.iter() {
            let target = idx.resolve_slot(*entry.key());
            owner_sum += entry.value().len();
            let mut got: Vec<(u128, usize)> = entry
                .value()
                .iter()
                .map(|&(o_slot, l)| (idx.resolve_slot(o_slot), l as usize))
                .collect();
            got.sort_unstable();
            let mut exp = expected_owners.get(&target).cloned().unwrap_or_default();
            exp.sort_unstable();
            assert_eq!(got, exp, "owners mismatch for target {target}");
        }
        for target in expected_owners.keys() {
            let slot = idx.slot_of(*target).expect("target slot exists");
            assert!(
                idx.owners.contains_key(&slot),
                "owners missing target {target} with real incoming edges"
            );
        }
        assert_eq!(
            owner_sum, total_edges as usize,
            "sum of owners != total edges"
        );
    }

    #[test]
    fn compact_neighbor_vec_is_smaller_than_u128_neighbor_vec() {
        assert!(
            std::mem::size_of::<CompactNeighborVec>() * 3 < std::mem::size_of::<NeighborVec>(),
            "CompactNeighborVec ({}B) should be >3x smaller than NeighborVec ({}B)",
            std::mem::size_of::<CompactNeighborVec>(),
            std::mem::size_of::<NeighborVec>()
        );
    }

    #[test]
    fn repair_orphan_links_using_owners_cleans_only_dead_targets() {
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 2);
        idx.allocate(2, 1);
        idx.allocate(3, 1);
        idx.allocate(999, 1); // will become dead

        idx.set_neighbors(1, 0, smallvec::smallvec![2, 999]);
        idx.set_neighbors(1, 1, smallvec::smallvec![3, 999]);
        idx.set_neighbors(2, 0, smallvec::smallvec![1, 3]);

        let active: HashSet<u128> = [1, 2, 3].into_iter().collect();
        let (scanned, total_layers, repaired, mut pairs) =
            idx.repair_orphan_links_using_owners(&active);
        pairs.sort_unstable();

        assert_eq!(scanned, 4);
        assert_eq!(total_layers, 5);
        assert_eq!(repaired, 2);
        assert_eq!(pairs, vec![(1, 0), (1, 1)]);
        assert_eq!(idx.get_neighbors(1, 0).unwrap().as_slice(), &[2]);
        assert_eq!(idx.get_neighbors(1, 1).unwrap().as_slice(), &[3]);
        assert_eq!(idx.get_neighbors(2, 0).unwrap().as_slice(), &[1, 3]);
        assert_eq!(idx.inbound_count(999), 0);

        // Second pass with no orphans repairs 0 edges and returns no pairs.
        let (_, _, repaired2, pairs2) = idx.repair_orphan_links_using_owners(&active);
        assert_eq!(repaired2, 0);
        assert!(pairs2.is_empty());
        check_inbound_invariant(&idx);
    }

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

        assert!(idx.get_neighbors_into(7, 1, &mut buf));
        assert!(buf.is_empty());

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
        let idx = HnswNeighborIndex::new();
        idx.allocate(1, 1);
        idx.allocate(2, 1);
        idx.allocate(3, 1);

        let mut a = NeighborVec::new();
        a.push(2);
        idx.set_neighbors(1, 0, a);
        let mut b = NeighborVec::new();
        b.push(3);
        idx.set_neighbors(2, 0, b);
        let mut c = NeighborVec::new();
        c.push(2);
        idx.set_neighbors(3, 0, c);

        assert_eq!(idx.inbound_count(2), 2);
        assert_eq!(idx.inbound_count(3), 1);
        check_inbound_invariant(&idx);

        idx.remove_node(2);

        assert!(idx.num_layers(2).is_none(), "B's meta must be removed");
        assert!(
            idx.get_neighbors(2, 0).is_none(),
            "B's outbound lists must be removed"
        );
        assert_eq!(idx.inbound_count(3), 0, "C's inbound must lose B's edge");
        assert!(
            !idx.get_neighbors(3, 0).unwrap_or_default().contains(&2),
            "C's list must not reference deleted B"
        );
        assert!(
            !idx.get_neighbors(1, 0).unwrap_or_default().contains(&2),
            "A's list must not reference deleted B"
        );
        assert_eq!(idx.inbound_count(2), 0);
        check_inbound_invariant(&idx);
    }

    #[test]
    fn property_inbound_consistent_after_mixed_ops() {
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
                _ => {
                    idx.remove_node(src);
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
