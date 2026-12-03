//! FIND-932 hydration probe — where the read cost of a search candidate goes.
//!
//! `FIND-929` measured `engine.get_many` (280 µs) + `record_from_node` (220 µs)
//! per lexical leg at 315 keys, but not what is inside either call. This probe
//! moves one piece at a time and **adds up**: cache lookup, backend batch read,
//! payload decode, vector decode, `UnifiedNode` assembly, then inside
//! `record_from_node` the field-map build, the reserved strip, and the rest
//! (field reads, TTL, vector clone); finally the metadata filter itself.
//!
//! Enabled by the same switch as the lexical stage profile (`VANTA_TEXT_PROFILE`),
//! and the numbers are **per leg call** (`take` snapshots and resets), so they can
//! be compared against `hydrate_us` in the same report line.
//!
//! Disabled cost: one `OnceLock` read per instrumented site.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use web_time::Instant;

pub(crate) fn enabled() -> bool {
    static FLAG: OnceLock<bool> = OnceLock::new();
    *FLAG.get_or_init(|| std::env::var_os("VANTA_TEXT_PROFILE").is_some())
}

/// Nanoseconds accumulated per piece.
#[derive(Default)]
pub(crate) struct Counters {
    // ── inside `StorageEngine::get_many` ──
    pub cache_ns: AtomicU64,
    pub backend_ns: AtomicU64,
    pub payload_ns: AtomicU64,
    pub vector_ns: AtomicU64,
    pub assemble_ns: AtomicU64,
    /// Batch bookkeeping after the backend read (key→value map, index handle).
    pub bookkeeping_ns: AtomicU64,
    /// `OLD-20` co-access recording on the batch read path — quadratic in the
    /// batch length.
    ///
    /// `FIND-935`: always **0** now. `get_many_where` stopped writing co-access
    /// (the search legs already record the ids they actually serve, after
    /// `truncate(top_k)`), so this counter has no writer left. It is kept as a
    /// zero so the printed report says "nothing spent here" instead of silently
    /// dropping the column and letting a reader assume it was never measured.
    pub coaccess_ns: AtomicU64,
    /// How many candidates the raw gate rejected before materialization.
    pub gated: AtomicU64,
    // ── inside `memory_record_from_node_inner` ──
    pub fields_ns: AtomicU64,
    pub reserved_ns: AtomicU64,
    // ── at the call sites (lexical leg) ──
    pub fetch_ns: AtomicU64,
    pub record_ns: AtomicU64,
    pub filter_ns: AtomicU64,
    // ── counts: what the work was paid on ──
    pub ids: AtomicU64,
    /// Of `hydrated`, how many a **previous** call already materialized
    /// (`FIND-936`) — the ceiling of a read-through fill, not of a lookup.
    pub repeat_ids: AtomicU64,
    pub cache_hits: AtomicU64,
    pub backend_ids: AtomicU64,
    pub hydrated: AtomicU64,
    pub records: AtomicU64,
    pub kept: AtomicU64,
}

pub(crate) static PROBE: Counters = Counters {
    cache_ns: AtomicU64::new(0),
    backend_ns: AtomicU64::new(0),
    payload_ns: AtomicU64::new(0),
    vector_ns: AtomicU64::new(0),
    assemble_ns: AtomicU64::new(0),
    bookkeeping_ns: AtomicU64::new(0),
    coaccess_ns: AtomicU64::new(0),
    gated: AtomicU64::new(0),
    fields_ns: AtomicU64::new(0),
    reserved_ns: AtomicU64::new(0),
    fetch_ns: AtomicU64::new(0),
    record_ns: AtomicU64::new(0),
    filter_ns: AtomicU64::new(0),
    ids: AtomicU64::new(0),
    repeat_ids: AtomicU64::new(0),
    cache_hits: AtomicU64::new(0),
    backend_ids: AtomicU64::new(0),
    hydrated: AtomicU64::new(0),
    records: AtomicU64::new(0),
    kept: AtomicU64::new(0),
};

/// A snapshot in microseconds, taken once per leg call.
#[derive(Default, Clone, Copy)]
pub(crate) struct Snapshot {
    pub cache_us: u64,
    pub backend_us: u64,
    pub payload_us: u64,
    pub vector_us: u64,
    pub assemble_us: u64,
    pub bookkeeping_us: u64,
    pub coaccess_us: u64,
    pub gated: u64,
    pub fields_us: u64,
    pub reserved_us: u64,
    pub fetch_us: u64,
    pub record_us: u64,
    pub filter_us: u64,
    pub ids: u64,
    pub repeat_ids: u64,
    pub cache_hits: u64,
    pub backend_ids: u64,
    pub hydrated: u64,
    pub records: u64,
    pub kept: u64,
}

fn swap_us(slot: &AtomicU64) -> u64 {
    slot.swap(0, Ordering::Relaxed) / 1_000
}

/// Read every counter and reset it, so the next report is this leg alone.
///
/// `FIND-936`: the reuse line goes to stderr from here, because the ratio is a
/// property of the **probe**, not of the leg that consumes the snapshot — the
/// seen-set that produces it is global and must survive the reset.
pub(crate) fn take() -> Snapshot {
    let snap = Snapshot {
        cache_us: swap_us(&PROBE.cache_ns),
        backend_us: swap_us(&PROBE.backend_ns),
        payload_us: swap_us(&PROBE.payload_ns),
        vector_us: swap_us(&PROBE.vector_ns),
        assemble_us: swap_us(&PROBE.assemble_ns),
        bookkeeping_us: swap_us(&PROBE.bookkeeping_ns),
        coaccess_us: swap_us(&PROBE.coaccess_ns),
        gated: PROBE.gated.swap(0, Ordering::Relaxed),
        fields_us: swap_us(&PROBE.fields_ns),
        reserved_us: swap_us(&PROBE.reserved_ns),
        fetch_us: swap_us(&PROBE.fetch_ns),
        record_us: swap_us(&PROBE.record_ns),
        filter_us: swap_us(&PROBE.filter_ns),
        ids: PROBE.ids.swap(0, Ordering::Relaxed),
        repeat_ids: PROBE.repeat_ids.swap(0, Ordering::Relaxed),
        cache_hits: PROBE.cache_hits.swap(0, Ordering::Relaxed),
        backend_ids: PROBE.backend_ids.swap(0, Ordering::Relaxed),
        hydrated: PROBE.hydrated.swap(0, Ordering::Relaxed),
        records: PROBE.records.swap(0, Ordering::Relaxed),
        kept: PROBE.kept.swap(0, Ordering::Relaxed),
    };
    if enabled() && (snap.ids > 0 || snap.hydrated > 0) {
        let pct = if snap.hydrated == 0 {
            0.0
        } else {
            snap.repeat_ids as f64 / snap.hydrated as f64 * 100.0
        };
        eprintln!(
            "REUSEPROF ids={} hydrated={} reuse={} reuse_pct={pct:.1} cache_hits={}",
            snap.ids, snap.hydrated, snap.repeat_ids, snap.cache_hits
        );
    }
    snap
}

/// Start a piece timer, or nothing when the probe is off.
#[inline]
pub(crate) fn start(on: bool) -> Option<Instant> {
    on.then(Instant::now)
}

/// Accumulate one piece, or nothing when the probe is off.
#[inline]
pub(crate) fn add(slot: &AtomicU64, started: Option<Instant>) {
    if let Some(started) = started {
        slot.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

#[inline]
pub(crate) fn bump(slot: &AtomicU64, by: u64) {
    slot.fetch_add(by, Ordering::Relaxed);
}

/// Ceiling on the ids tracked for [`note_requested`]. Past it the trace stops
/// growing and every later id counts as unseen — the ratio under-reports reuse
/// rather than the probe paying unbounded memory for a diagnostic.
///
/// ponytail: 1 M `u128` = 16 MB, which is already more than any corpus this
/// probe was built for (the canonical one is 315 keys). Raise it only if a
/// profile run says the cap was reached.
const MAX_TRACKED_IDS: usize = 1_000_000;

/// Whether a **previous** `get_many` call already hydrated `id`, recording it
/// either way (`FIND-936`).
///
/// This is the ceiling of any read-through fill: a node can only be served from
/// the volatile cache if an earlier query already materialized it, so
/// `repeat_ids / hydrated` is the best hit rate a read-through cache could reach
/// on the traffic that was actually run — measured, not assumed (Regla 9).
///
/// Counted on the **hydrated** id, never the requested one: the gate discards 60
/// of every 75 lexical candidates before materialization, and a node that was
/// never materialized was never cached.
pub(crate) fn note_hydrated(id: u128) -> bool {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static SEEN: OnceLock<Mutex<HashSet<u128>>> = OnceLock::new();
    let Ok(mut guard) = SEEN.get_or_init(|| Mutex::new(HashSet::new())).lock() else {
        return false;
    };
    if guard.len() >= MAX_TRACKED_IDS && !guard.contains(&id) {
        return false;
    }
    !guard.insert(id)
}
