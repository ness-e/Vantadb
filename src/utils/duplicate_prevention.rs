//! Duplicate prevention utilities for multi-writer scenarios.
//!
//! Bloom filter-based duplicate detection to prevent redundant inserts
//! in concurrent multi-writer environments.

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use twox_hash::XxHash64;

const DEFAULT_BLOOM_BITS: usize = 100_000;

/// Maximum Bloom filter size in bits (64 MB = 512 Mbits) to prevent unbounded memory allocation.
pub const MAX_BLOOM_BITS: usize = 64 * 1024 * 1024 * 8;

const K_SALTS: [u64; 3] = [0x5A5A5A5A5A5A5A5A, 0x3C3C3C3C3C3C3C3C, 0x1E1E1E1E1E1E1E1E];

/// Aggregate occupancy of a [`DuplicatePreventionFilter`] (FIND-805).
///
/// A Bloom filter has no "full" error: as bits fill, *every* query starts
/// answering "seen", and the only observable is the false-positive rate. These
/// three numbers are that observable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSaturation {
    /// How many admissions were asked for ([`DuplicatePreventionFilter::check_and_mark`]).
    pub checks: u64,
    /// How many of them answered "already seen" — true duplicates **plus**
    /// false positives; a Bloom filter cannot tell them apart.
    pub duplicate_hits: u64,
    /// Fraction of the allocatable bit array that is set, in `[0, 1]`.
    ///
    /// With `k = 3` hashes the false-positive rate is `fill_ratio³`: at
    /// `fill_ratio = 0.79` it is ≈50 %, at `0.5` it is ≈12 %. A caller that
    /// needs a bound on false positives picks the threshold from that curve,
    /// it is not a "half full = half wrong" signal.
    pub fill_ratio: f32,
    /// The bit count the hint actually produced (after the clamp).
    pub bits: usize,
}

/// Bloom filter for preventing duplicate record ingestion.
///
/// Useful in multi-writer concurrent scenarios where multiple agents
/// may attempt to insert the same record simultaneously.
///
/// # Two disjoint hash domains
///
/// One bit array, two position derivations that never overlap:
///
/// | Domain | Entry points | Hashed as |
/// |---|---|---|
/// | **bytes** | [`Self::check_and_mark`] | the content bytes (`calculate_dual_hashes_bytes`) |
/// | **key** | [`Self::is_duplicate`], [`Self::mark_processed`], [`Self::is_role_blocked`], [`Self::block_role`] | `u128` ids and `&str` roles (`calculate_hashes`) |
///
/// A bit set through one domain is **not** visible through the other: marking
/// record `42u128` does not make `b"42"` a duplicate, and admitting content
/// does not block any id. Pick one domain per key and stay in it — mixing them
/// silently loses the duplicate protection.
///
/// # Atomic admission
///
/// [`Self::check_and_mark`] tests and sets under **one** write-lock
/// acquisition: of N threads offering the same content, exactly one gets
/// `false` (fresh, it owns the insert) and the rest get `true`.
///
/// The `is_duplicate` + `mark_processed` pair is **not** atomic — two
/// acquisitions of the same lock, so two threads can both read "fresh" and
/// both proceed. It has no atomic form for `u128` ids: there is no
/// `check_and_mark(u128)`. Do not compose that pair to decide admission; it is
/// for single-writer inspection only. A concurrent caller holding an id can
/// hash the id's bytes and use [`Self::check_and_mark`] instead.
///
/// # Example
/// ```
/// use vantadb::utils::duplicate_prevention::DuplicatePreventionFilter;
///
/// let filter = DuplicatePreventionFilter::new(100_000);
/// let record = br#"{"user":"a","fact":"prefers dark mode"}"#;
///
/// // One lock acquisition: fresh means this writer owns the insert.
/// if !filter.check_and_mark(record) {
///     // Proceed with insert
/// }
/// ```
pub struct DuplicatePreventionFilter {
    bit_array: RwLock<Vec<u8>>,
    bits_count: usize,
    exact_registry: RwLock<std::collections::HashMap<(String, u64), String>>,
    /// Admissions asked for (FIND-805). Relaxed: a counter for diagnostics, it
    /// never orders anything.
    checks: AtomicU64,
    /// Admissions that answered "already seen" (FIND-805).
    duplicate_hits: AtomicU64,
}

impl DuplicatePreventionFilter {
    /// Create a new bloom filter with capacity hint for expected number of records.
    ///
    /// # What the hint does — and does not do (FIND-805)
    ///
    /// `capacity_hint` only **sizes** the bit array: `9.585` bits per record
    /// (≈ 1 % false positives at 3 hashes). It does **not** cap how many records
    /// you insert, and it is not enforced afterwards — passing a bigger hint
    /// buys a bigger array and nothing else.
    ///
    /// The size is clamped on **both** sides:
    /// * below `DEFAULT_BLOOM_BITS` (100 000 bits, ~12 KB) — a tiny hint does
    ///   not buy a tiny (saturated) filter;
    /// * above [`MAX_BLOOM_BITS`] (64 MiB) — no hint can make the allocation
    ///   unbounded (the `usize::MAX/2` abort that motivated this clamp is gone).
    ///
    /// Because the hint is advisory, saturation is reported instead of
    /// prevented: [`Self::saturation`] returns the fill ratio and the
    /// duplicate-hit count, and a caller that sees the filter saturate picks
    /// its fallback threshold from the `fill_ratio³` curve (≈50 % false
    /// positives at `0.79`, ≈12 % at `0.5`).
    ///
    /// # Arguments
    /// * `capacity_hint` - Expected number of unique records
    pub fn new(capacity_hint: usize) -> Self {
        let optimal_bits = ((capacity_hint as f64) * 9.585).ceil() as usize;
        let bits_count = optimal_bits.max(DEFAULT_BLOOM_BITS).min(MAX_BLOOM_BITS);
        let size_bytes = bits_count.div_ceil(8);

        Self {
            bit_array: RwLock::new(vec![0; size_bytes]),
            bits_count,
            exact_registry: RwLock::new(std::collections::HashMap::new()),
            checks: AtomicU64::new(0),
            duplicate_hits: AtomicU64::new(0),
        }
    }

    /// Create a Bloom filter with an explicit number of bits (useful for testing collisions).
    pub fn new_with_bits(bits_count: usize) -> Self {
        let bits_count = bits_count.max(8).min(MAX_BLOOM_BITS);
        let size_bytes = bits_count.div_ceil(8);
        Self {
            bit_array: RwLock::new(vec![0; size_bytes]),
            bits_count,
            exact_registry: RwLock::new(std::collections::HashMap::new()),
            checks: AtomicU64::new(0),
            duplicate_hits: AtomicU64::new(0),
        }
    }

    /// Occupancy of the filter: how many admissions were asked for, how many
    /// answered "already seen", and how full the bit array is (FIND-805).
    ///
    /// The fill ratio costs one pass over the array (`bits_count / 8` bytes) —
    /// call it from diagnostics, not from the ingest hot path.
    pub fn saturation(&self) -> BloomSaturation {
        // Denominator is the **allocated** capacity (`len * 8`), not
        // `bits_count`: the array is `bits_count.div_ceil(8)` bytes, so
        // `bits_count` is not a power-of-two-aligned quantity and dividing by
        // it would describe a fraction of a quantity the array does not have.
        // (The padding bits are unreachable — every position is `% bits_count`
        // — so the ratio could not exceed 1 either way; the denominator is
        // chosen so that the bound is structural, not a property of the hash.)
        let bit_array = self.bit_array.read();
        let allocated_bits = bit_array.len() * 8;
        let filled: u32 = bit_array.iter().map(|b| b.count_ones()).sum();
        // Read `duplicate_hits` first: it is always ≤ `checks`, so a concurrent
        // reader can never observe the impossible `hits > checks`.
        let duplicate_hits = self.duplicate_hits.load(Ordering::Relaxed);
        let checks = self.checks.load(Ordering::Relaxed);
        BloomSaturation {
            checks,
            duplicate_hits,
            fill_ratio: filled as f32 / allocated_bits.max(1) as f32,
            bits: self.bits_count,
        }
    }

    /// Register exact content hash mapping to confirmed record key.
    pub fn register_exact(&self, namespace: &str, content_hash: u64, key: &str) {
        let mut map = self.exact_registry.write();
        map.insert((namespace.to_string(), content_hash), key.to_string());
    }

    /// Look up confirmed record key by content hash in namespace.
    pub fn lookup_exact(&self, namespace: &str, content_hash: u64) -> Option<String> {
        let map = self.exact_registry.read();
        map.get(&(namespace.to_string(), content_hash)).cloned()
    }

    /// Salted XxHash64 positions for a key (UT-02 / FIND-607, R-8: single
    /// source — `u128` and `str` callers shared two identical copies).
    fn calculate_hashes<K: Hash + ?Sized>(&self, key: &K) -> [usize; 3] {
        let mut idxs = [0; 3];
        for (i, &salt) in K_SALTS.iter().enumerate() {
            let mut hasher = XxHash64::with_seed(0);
            key.hash(&mut hasher);
            salt.hash(&mut hasher);
            idxs[i] = (hasher.finish() as usize) % self.bits_count;
        }
        idxs
    }

    fn calculate_dual_hashes_bytes(&self, bytes: &[u8]) -> [usize; 3] {
        let mut h1 = XxHash64::with_seed(0);
        bytes.hash(&mut h1);
        let hash1 = h1.finish();

        let mut h2 = XxHash64::with_seed(K_SALTS[0]);
        bytes.hash(&mut h2);
        let hash2 = h2.finish();

        let mut idxs = [0; 3];
        for (i, item) in idxs.iter_mut().enumerate() {
            let combined = hash1.wrapping_add((i as u64).wrapping_mul(hash2));
            *item = (combined as usize) % self.bits_count;
        }
        idxs
    }

    fn set_bits(&self, idxs: &[usize; 3]) {
        let mut bit_array = self.bit_array.write();
        for &idx in idxs {
            let byte_idx = idx / 8;
            let bit_pos = idx % 8;
            bit_array[byte_idx] |= 1 << bit_pos;
        }
    }

    fn check_bits(&self, idxs: &[usize; 3]) -> bool {
        let bit_array = self.bit_array.read();
        for &idx in idxs {
            let byte_idx = idx / 8;
            let bit_pos = idx % 8;
            if (bit_array[byte_idx] & (1 << bit_pos)) == 0 {
                return false;
            }
        }
        true
    }

    /// Mark a record ID as processed to prevent future duplicates.
    ///
    /// **Key domain** — invisible to [`Self::check_and_mark`]. Pairing this
    /// with [`Self::is_duplicate`] is *not* an atomic admission test: two
    /// threads can both observe "fresh". Single-writer use only.
    pub fn mark_processed(&self, record_id: u128) {
        let idxs = self.calculate_hashes(&record_id);
        self.set_bits(&idxs);
    }

    /// Check if a record ID has already been processed.
    ///
    /// Returns `true` if the record is likely a duplicate (false positives possible).
    ///
    /// **Key domain** — blind to anything [`Self::check_and_mark`] marked. See
    /// the type-level note before composing it with
    /// [`Self::mark_processed`].
    pub fn is_duplicate(&self, record_id: u128) -> bool {
        let idxs = self.calculate_hashes(&record_id);
        self.check_bits(&idxs)
    }

    /// Check if content has already been seen using dual XxHash64, and mark it
    /// atomically in a single write lock acquisition.
    ///
    /// Returns `true` if it was already marked (duplicate), `false` if it was fresh and is now marked.
    ///
    /// **Bytes domain** — positions come from `calculate_dual_hashes_bytes`, so
    /// nothing marked through the key domain ([`Self::mark_processed`],
    /// [`Self::block_role`]) is visible here, and vice versa. This is the only
    /// atomic admission primitive on the type.
    pub fn check_and_mark(&self, content: &[u8]) -> bool {
        let idxs = self.calculate_dual_hashes_bytes(content);
        let mut bit_array = self.bit_array.write();
        self.checks.fetch_add(1, Ordering::Relaxed);
        let mut is_dup = true;
        for &idx in &idxs {
            let byte_idx = idx / 8;
            let bit_pos = idx % 8;
            if (bit_array[byte_idx] & (1 << bit_pos)) == 0 {
                is_dup = false;
                break;
            }
        }
        if is_dup {
            self.duplicate_hits.fetch_add(1, Ordering::Relaxed);
            return true;
        }
        for &idx in &idxs {
            let byte_idx = idx / 8;
            let bit_pos = idx % 8;
            bit_array[byte_idx] |= 1 << bit_pos;
        }
        false
    }

    /// Mark an agent role as blocked to prevent future operations from that role.
    pub fn block_role(&self, owner_role: &str) {
        let idxs = self.calculate_hashes(owner_role);
        self.set_bits(&idxs);
    }

    /// Check if an agent role is blocked.
    pub fn is_role_blocked(&self, owner_role: &str) -> bool {
        let idxs = self.calculate_hashes(owner_role);
        self.check_bits(&idxs)
    }
}

impl Default for DuplicatePreventionFilter {
    fn default() -> Self {
        Self::new(DEFAULT_BLOOM_BITS)
    }
}

/// Fast token Jaccard similarity over normalized tokens.
/// Splits on non-alphanumeric/non-underscore characters and lowercases.
pub fn token_jaccard_similarity(a: &str, b: &str) -> f32 {
    let extract = |s: &str| -> HashSet<String> {
        s.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|t| !t.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let a_tokens = extract(a);
    let b_tokens = extract(b);
    if a_tokens.is_empty() && b_tokens.is_empty() {
        return 1.0;
    }
    if a_tokens.is_empty() || b_tokens.is_empty() {
        return 0.0;
    }
    let intersection = a_tokens.intersection(&b_tokens).count();
    let union = a_tokens.union(&b_tokens).count();
    if union == 0 {
        1.0
    } else {
        intersection as f32 / union as f32
    }
}

/// Fast-gate pre-LLM decision band based on semantic (cosine) and lexical (Jaccard) similarities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FastGateDecision {
    /// Highly similar: no-op / reinforce existing memory without calling LLM.
    /// (cosine >= 0.92 or jaccard >= 0.85)
    NoopReinforce,
    /// Moderately similar: supersedes existing memory.
    /// (0.78 <= cosine < 0.92)
    Supersede,
    /// Dissimilar / new memory: add as new entry.
    /// (< 0.78)
    Add,
}

impl FastGateDecision {
    /// Classify candidate similarities according to the Q17 approved thresholds:
    /// - `exact_dup` or `cosine >= 0.92` or `jaccard >= 0.85` -> `FastGateDecision::NoopReinforce`
    /// - `0.78 <= cosine < 0.92` -> `FastGateDecision::Supersede`
    /// - `< 0.78` -> `FastGateDecision::Add`
    pub fn classify_with_exact(exact_dup: bool, cosine: f32, jaccard: f32) -> Self {
        if exact_dup || cosine >= 0.92 || jaccard >= 0.85 {
            FastGateDecision::NoopReinforce
        } else if cosine >= 0.78 {
            FastGateDecision::Supersede
        } else {
            FastGateDecision::Add
        }
    }

    /// Classify candidate similarities according to the Q17 approved thresholds:
    /// - `cosine >= 0.92` or `jaccard >= 0.85` -> `FastGateDecision::NoopReinforce`
    /// - `0.78 <= cosine < 0.92` -> `FastGateDecision::Supersede`
    /// - `< 0.78` -> `FastGateDecision::Add`
    pub fn classify(cosine: f32, jaccard: f32) -> Self {
        Self::classify_with_exact(false, cosine, jaccard)
    }
}

/// Convenience function for `FastGateDecision::classify`.
pub fn fast_gate_classify(cosine: f32, jaccard: f32) -> FastGateDecision {
    FastGateDecision::classify(cosine, jaccard)
}

/// Normalize content for deduplication (trim and lowercase).
pub fn normalize_content(content: &str) -> String {
    content.trim().to_lowercase()
}

/// Compute 64-bit content hash of normalized content.
pub fn hash_content(content: &str) -> u64 {
    let mut hasher = XxHash64::with_seed(0);
    content.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    #[test]
    fn test_duplicate_detection() {
        let filter = DuplicatePreventionFilter::new(1000);
        let record_id = 42u128;

        assert!(!filter.is_duplicate(record_id));
        filter.mark_processed(record_id);
        assert!(filter.is_duplicate(record_id));
    }

    #[test]
    fn test_check_and_mark_atomic() {
        let filter = DuplicatePreventionFilter::new(1000);
        let content = b"user likes dark mode";

        assert!(!filter.check_and_mark(content));
        assert!(filter.check_and_mark(content));
    }

    /// FIND-804: the primitive the docstring now publishes is atomic — of N
    /// threads offering the same content at the same instant, exactly one is
    /// admitted (`false`). The racy `is_duplicate` + `mark_processed`
    /// composition this replaces admits two or more.
    #[test]
    fn check_and_mark_admits_exactly_one_of_n_racing_threads() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Barrier;

        const THREADS: usize = 8;
        for round in 0..100 {
            let filter = DuplicatePreventionFilter::new_with_bits(1 << 16);
            let barrier = Barrier::new(THREADS);
            let winners = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..THREADS {
                    scope.spawn(|| {
                        barrier.wait();
                        if !filter.check_and_mark(b"same content") {
                            winners.fetch_add(1, Ordering::Relaxed);
                        }
                    });
                }
            });
            assert_eq!(
                winners.load(Ordering::Relaxed),
                1,
                "round {round}: exactly one thread may be admitted"
            );
        }
    }

    /// FIND-804 (RED): the composition the docstring used to publish —
    /// `is_duplicate` then `mark_processed` — is **not** atomic. The barrier
    /// forces both threads to have read before either writes, which is exactly
    /// the interleaving a real multi-writer gets by luck: both are admitted.
    /// This is the defect the doc used to teach, kept as a guard — if someone
    /// rewrites `check_and_mark` as this pair, the atomicity test above fails
    /// and this one says why.
    #[test]
    fn the_racy_composition_the_doc_used_to_publish_admits_both_threads() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Barrier;

        let filter = DuplicatePreventionFilter::new_with_bits(1 << 20);
        let key = 12_345u128;
        let barrier = Barrier::new(2);
        let winners = AtomicUsize::new(0);

        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    let fresh = !filter.is_duplicate(key);
                    barrier.wait(); // both have read: the window is open
                    if fresh {
                        filter.mark_processed(key);
                        winners.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });

        assert_eq!(
            winners.load(Ordering::Relaxed),
            2,
            "the two-acquisition pair admits both writers — that is why the \
             docstring now publishes `check_and_mark`"
        );
    }

    /// FIND-804: the two hash domains are disjoint, as the type doc declares.
    /// A key-domain mark is invisible to the bytes domain and vice versa — so
    /// mixing them silently loses the protection instead of sharing it.
    #[test]
    fn key_and_byte_domains_do_not_see_each_other() {
        // 2^20 bits keeps accidental bit overlap negligible (3 positions each).
        let filter = DuplicatePreventionFilter::new_with_bits(1 << 20);
        filter.mark_processed(42u128);
        assert!(
            !filter.check_and_mark(b"42"),
            "the bytes domain must be blind to a key-domain mark"
        );

        let filter = DuplicatePreventionFilter::new_with_bits(1 << 20);
        assert!(!filter.check_and_mark(b"42"), "first sighting is fresh");
        assert!(
            !filter.is_duplicate(42u128),
            "the key domain must be blind to a bytes-domain mark"
        );
    }

    #[test]
    fn test_max_bloom_bits_bound() {
        let filter = DuplicatePreventionFilter::new(usize::MAX / 2);
        assert!(filter.bits_count <= MAX_BLOOM_BITS);
    }

    /// FIND-805: the hint is advisory and the clamp is on both sides — and
    /// saturation is now an aggregate figure instead of an invisible state.
    #[test]
    fn find805_saturation_is_reportable_and_the_hint_is_bounded() {
        // A tiny hint does not buy a tiny (saturated) filter…
        let tiny = DuplicatePreventionFilter::new(1);
        assert_eq!(tiny.saturation().bits, DEFAULT_BLOOM_BITS);
        // …and no hint can grow the allocation past the ceiling.
        let huge = DuplicatePreventionFilter::new(usize::MAX / 2);
        assert_eq!(huge.saturation().bits, MAX_BLOOM_BITS);

        // A fresh filter reports zero, and a small one fills measurably.
        let filter = DuplicatePreventionFilter::new_with_bits(1 << 12);
        let start = filter.saturation();
        assert_eq!((start.checks, start.duplicate_hits), (0, 0));
        assert_eq!(start.fill_ratio, 0.0);

        for i in 0..100u32 {
            assert!(
                !filter.check_and_mark(&i.to_le_bytes()),
                "record {i} is fresh"
            );
        }
        let filled = filter.saturation();
        assert_eq!(filled.checks, 100);
        assert_eq!(filled.duplicate_hits, 0);
        assert!(
            filled.fill_ratio > 0.0,
            "the bit array must report occupancy: {filled:?}"
        );

        // The second sighting of the same content is counted as a hit.
        assert!(filter.check_and_mark(&7u32.to_le_bytes()), "already seen");
        let saturated = filter.saturation();
        assert_eq!(saturated.checks, 101);
        assert_eq!(saturated.duplicate_hits, 1);
        assert!(
            saturated.duplicate_hits <= saturated.checks,
            "hits can never exceed checks: {saturated:?}"
        );

        // The ratio is over the **allocated** array (`len * 8`), so the bound is
        // structural: 9 requested bits live in 2 bytes, and a fully saturated
        // filter still reports ≤ 1.0 (the padding bits are unreachable, every
        // position is `% bits_count`; the denominator just stops describing a
        // fraction of a quantity the array does not have).
        let padded = DuplicatePreventionFilter::new_with_bits(9);
        for i in 0..200u32 {
            let _ = padded.check_and_mark(&i.to_le_bytes());
        }
        let padded_saturation = padded.saturation();
        assert!(
            padded_saturation.bits == 9 && padded_saturation.fill_ratio <= 1.0,
            "the ratio is a fraction of the allocated array: {padded_saturation:?}"
        );
    }

    #[test]
    fn test_token_jaccard_similarity() {
        assert_eq!(token_jaccard_similarity("", ""), 1.0);
        assert_eq!(token_jaccard_similarity("hello world", ""), 0.0);
        assert_eq!(
            token_jaccard_similarity("user prefers dark mode", "user prefers dark mode"),
            1.0
        );
        let sim = token_jaccard_similarity("user prefers dark mode", "user prefers light theme");
        assert!(sim > 0.3 && sim < 0.6, "sim was {sim}");
    }

    #[test]
    fn test_fast_gate_decision_thresholds() {
        // cosine >= 0.92 -> NoopReinforce
        assert_eq!(
            FastGateDecision::classify(0.95, 0.2),
            FastGateDecision::NoopReinforce
        );
        // jaccard >= 0.85 -> NoopReinforce
        assert_eq!(
            FastGateDecision::classify(0.5, 0.9),
            FastGateDecision::NoopReinforce
        );
        // 0.78 <= cosine < 0.92 -> Supersede
        assert_eq!(
            FastGateDecision::classify(0.85, 0.4),
            FastGateDecision::Supersede
        );
        assert_eq!(
            FastGateDecision::classify(0.78, 0.1),
            FastGateDecision::Supersede
        );
        // < 0.78 -> Add
        assert_eq!(FastGateDecision::classify(0.77, 0.6), FastGateDecision::Add);
        assert_eq!(FastGateDecision::classify(0.1, 0.1), FastGateDecision::Add);
    }

    #[test]
    fn test_role_blocking() {
        let filter = DuplicatePreventionFilter::new(1000);
        let role = "test_agent";

        assert!(!filter.is_role_blocked(role));
        filter.block_role(role);
        assert!(filter.is_role_blocked(role));
    }

    #[test]
    fn test_default_capacity() {
        let filter = DuplicatePreventionFilter::default();
        assert!(!filter.is_duplicate(123u128));
        filter.mark_processed(123u128);
        assert!(filter.is_duplicate(123u128));
    }
}
