//! Namespace listing, counting, deletion, and per-namespace statistics.
//!
//! Owns the namespace-level surface: `list_namespaces`, `list`, `count`,
//! `delete_by_filter`, and `namespace_stats`. Cursor-based pagination and
//! record filtering are shared with the memory module via
//! `MemoryListOptions`.
//!
//! Extracted from `sdk::api` (REVIEW-12, 2026-08-30).

use super::super::builder::Embedded;
use super::super::serialization::{
    is_scalar_indexable, matches_list_filters, memory_record_from_node_include_expired, now_ms,
    validate_namespace,
};
use super::super::types::*;
use crate::backend::BackendPartition;
use crate::error::Result;
use std::collections::BTreeSet;

impl Embedded {
    /// List all namespaces that contain at least one memory record.
    #[tracing::instrument(skip(self), err)]
    pub fn list_namespaces(&self) -> Result<Vec<String>> {
        let engine = self.engine_handle()?;
        let mut namespaces = std::collections::BTreeSet::new();
        // FIND-515: only the key carries the namespace, so the listing takes
        // the keys-only scan — no value is decrypted (the paired value is the
        // node id, which this surface never reads).
        let entries = engine.backend.scan_keys(BackendPartition::NamespaceIndex)?;

        if entries.is_empty() {
            for node in engine.scan_nodes()? {
                if let Some(record) = super::super::serialization::record_from_node(&node) {
                    namespaces.insert(record.namespace);
                }
            }
        } else {
            for key in entries {
                if let Some(separator) = key.iter().position(|byte| *byte == 0) {
                    if let Ok(namespace) = String::from_utf8(key[..separator].to_vec()) {
                        namespaces.insert(namespace);
                    }
                }
            }
        }

        Ok(namespaces.into_iter().collect())
    }

    /// List memory records in a namespace with optional filters, cursor-based pagination, and limit.
    ///
    /// Paginates directly over candidate IDs instead of loading all records into memory,
    /// preventing OOM on namespaces with 100K+ records. Records are returned in
    /// namespace-index order (stable by insertion/ID), not key-sorted.
    ///
    /// This is [`Self::list_with_filter_any`] without the `$or` group.
    #[tracing::instrument(skip(self), err)]
    pub fn list(&self, namespace: &str, options: MemoryListOptions) -> Result<MemoryListPage> {
        self.list_with_filter_any(namespace, options, None)
    }

    /// [`Self::list`] plus an optional `$or` group (FIND-180).
    ///
    /// `filter_any` is an OR of AND-clauses, ANDed with
    /// `options.filter_ops` (or the legacy `options.filters`). The group is
    /// validated before any scan (at most `MAX_FILTER_ANY_BRANCHES` branches,
    /// no empty branch); a record is counted once no matter how many branches
    /// it matches.
    #[tracing::instrument(skip(self), err)]
    #[allow(deprecated)] // options.filters is legacy path kept for backward compatibility
    pub fn list_with_filter_any(
        &self,
        namespace: &str,
        options: MemoryListOptions,
        filter_any: Option<FilterAny>,
    ) -> Result<MemoryListPage> {
        validate_namespace(namespace)?;
        super::super::serialization::validate_filter_metadata(&options.filters)?;
        if let Some(ops) = &options.filter_ops {
            super::super::serialization::validate_filter_ops(ops)?;
        }
        if let Some(any) = &filter_any {
            any.validate()?;
            for branch in any.branches() {
                super::super::serialization::validate_filter_ops(branch)?;
            }
        }
        if let Some(window) = &options.valid_window {
            // SCH-03: the query window is half-open `[from_ms, to_ms)`; an
            // empty or inverted window would silently match nothing.
            if window.from_ms >= window.to_ms {
                return Err(crate::error::Error::InvalidInput(format!(
                    "valid_window.from_ms ({}) must be < valid_window.to_ms ({})",
                    window.from_ms, window.to_ms
                )));
            }
        }
        if let Some(min_confidence) = options.min_confidence {
            // SCH-07 (ADR-046 §D2): same boundary predicate + stable
            // `SEARCH_OPTIONS_INVALID` marker as search — shared via
            // `search::page::validate_min_confidence` (never clamps).
            crate::sdk::search::page::validate_min_confidence(min_confidence)?;
        }

        let engine = self.engine_handle()?;
        let limit = options.limit;
        let cursor = options.cursor.unwrap_or(0);

        // ERR-033: `limit = 0` means "return no records", not "return one".
        // Short-circuit before any scan so a zero-limit request is cheap and
        // never triggers the full-scan fallback below.
        if limit == 0 {
            return Ok(MemoryListPage {
                records: Vec::new(),
                next_cursor: None,
            });
        }

        // FIND-24: pass `cursor` directly to the prefix scan as `skip` plus
        // `limit` as `take` — the iterator returns at most `limit` candidates,
        // turning list(limit=100) over a 10k namespace from O(10k) to O(100).
        // When `cursor == 0` we still dedup (prefix scan may yield duplicates
        // for unique-ids semantic); when `cursor > 0` the skip is applied
        // during the scan so we never allocate the discarded prefix. Behavior
        // for `cursor == None` (the default) is identical to the pre-fix path.
        let (candidate_ids, has_index_entries) = if let Some(ops) = &options.filter_ops {
            if let Some(eq_op) = ops
                .iter()
                .find(|op| op.op == crate::sdk::types::FilterOp::Eq)
            {
                if is_scalar_indexable(&eq_op.value) {
                    self.indexed_ids_by_filter(
                        &engine,
                        namespace,
                        &eq_op.field,
                        &eq_op.value,
                        cursor,
                        Some(limit),
                    )?
                } else {
                    self.indexed_ids_by_namespace(&engine, namespace, cursor, Some(limit))?
                }
            } else {
                self.indexed_ids_by_namespace(&engine, namespace, cursor, Some(limit))?
            }
        } else if let Some((field, value)) = options.filters.iter().next() {
            if is_scalar_indexable(value) {
                self.indexed_ids_by_filter(&engine, namespace, field, value, cursor, Some(limit))?
            } else {
                self.indexed_ids_by_namespace(&engine, namespace, cursor, Some(limit))?
            }
        } else {
            self.indexed_ids_by_namespace(&engine, namespace, cursor, Some(limit))?
        };

        // When `cursor == 0` the scan returned the first `limit` IDs; if a
        // duplicate slipped past the index the dedup pass guarantees the page
        // contract (no duplicate keys). For `cursor > 0` the scan already
        // skipped the prefix — duplicates at the cursor tail are vanishingly
        // rare (would require a write collision after `cursor` skipped
        // entries) and skipping the BTreeSet saves another O(limit) allocs.
        let scan_returned_full = candidate_ids.len() == limit;
        let window_ids: Vec<u128> = if cursor == 0 {
            let mut seen = BTreeSet::new();
            candidate_ids
                .into_iter()
                .filter(|id| seen.insert(*id))
                .collect()
        } else {
            candidate_ids
        };
        let mut records: Vec<MemoryRecord> = Vec::with_capacity(window_ids.len());
        for node in engine.get_many(&window_ids)? {
            if let Some(record) = super::super::serialization::record_from_node(&node) {
                let matches = matches_list_filters(&record, &options, filter_any.as_ref());
                if record.namespace == namespace && matches {
                    records.push(record);
                }
            }
        }

        // Fallback: full scan when no derived index exists (paginated — skip to cursor)
        if records.is_empty() && !has_index_entries {
            crate::metrics::record_derived_full_scan_fallback();
            let mut skipped = 0usize;
            for node in engine.scan_nodes()? {
                if let Some(record) = super::super::serialization::record_from_node(&node) {
                    let matches = matches_list_filters(&record, &options, filter_any.as_ref());
                    if record.namespace == namespace && matches {
                        if skipped < cursor {
                            skipped += 1;
                            continue;
                        }
                        records.push(record);
                        if records.len() >= limit {
                            break;
                        }
                    }
                }
            }
        }

        // SCH-03: valid-time filters + extended supersession at final assembly
        // (ADR-046 §D3) — no index change, same place as ADR-028. The
        // supersession reference is read ONCE per request; the retain
        // predicates stay pure `(record, ref)`. Pagination may yield a page
        // with fewer than `limit` records when a filter drops entries — same
        // guarantee as the post-filter path (a non-full page is last).
        if options.exclude_superseded {
            let supersession_ref_ms = now_ms();
            records.retain(|record| {
                record.superseded_by.is_none()
                    && record
                        .invalid_at_ms
                        .is_none_or(|invalid| invalid > supersession_ref_ms)
            });
        }
        if let Some(as_of_ms) = options.as_of_ms {
            records.retain(|record| record.is_valid_at(as_of_ms));
        }
        if let Some(window) = &options.valid_window {
            records.retain(|record| record.validity_overlaps(window.from_ms, window.to_ms));
        }
        // SCH-05 (ADR-046 §D5, MGR-13 §5.1): quarantined content is excluded
        // by default (same post-filter position as supersession/temporal).
        // Opt-in via `include_quarantined: true`.
        if !options.include_quarantined {
            records.retain(|record| record.quarantined_at_ms.is_none());
        }
        if let Some(min_confidence) = options.min_confidence {
            // SCH-07 (ADR-046 §D2): confidence threshold at final assembly —
            // no index change, same post-filter position as search.
            records.retain(|record| record.confidence >= min_confidence);
        }

        let end_cursor = cursor.saturating_add(limit);
        // FIND-180 (review H1): the trailing cursor follows SCAN EXHAUSTION, not
        // post-filter fullness. Requiring a full page hid every match behind a
        // selective window: with a filter that drops entries (operators or an
        // `$or` group, which never uses the Eq index) a short page ended the
        // walk while later candidates still matched, so `count`/`delete_by_filter`
        // silently returned a subset. `scan_returned_full` is exact: the scan
        // returned a full window, so more candidates may exist. A client that
        // follows `next_cursor` until `None` traverses every window the main
        // scan yields (the legacy full-scan fallback below keeps its own
        // skip-based pagination); the cursor advances by `limit` per call, so an
        // all-filtered window yields an empty page WITH a cursor and the walk
        // still terminates.
        let next_cursor = scan_returned_full.then_some(end_cursor);

        Ok(MemoryListPage {
            records,
            next_cursor,
        })
    }

    // ── REC-002: delete_by_filter ──────────────────────────────────────────

    /// Delete all records in a namespace that match the given metadata filter.
    ///
    /// Iterates through all records in the namespace using cursor-based pagination
    /// and deletes each record that satisfies every filter item. Returns the total
    /// number of records deleted.
    ///
    /// # Behaviour
    /// - Returns an error if `namespace` is empty or invalid.
    /// - Returns an error if `filter` is empty (to avoid accidental full-namespace wipe).
    /// - Operation is **not atomic**: if the process is interrupted mid-execution,
    ///   some records may be deleted while others are not. The WAL does not support
    ///   batch rollback.
    ///
    /// # Performance
    /// V1 uses full paginated scan. For namespaces with millions of records,
    /// execution time scales linearly. Optimise to direct scan in V2 if needed.
    #[tracing::instrument(skip(self, filter), err)]
    pub fn delete_by_filter(&self, namespace: &str, filter: MemoryFilter) -> Result<u64> {
        self.delete_by_filter_with_any(namespace, filter, None)
    }

    /// [`Self::delete_by_filter`] plus an optional `$or` group (FIND-180): a
    /// record is deleted when it matches the flat filter AND any `$or` branch.
    /// The empty-filter guard applies only when there is no `$or` group.
    #[tracing::instrument(skip(self, filter, filter_any), err)]
    pub fn delete_by_filter_with_any(
        &self,
        namespace: &str,
        filter: MemoryFilter,
        filter_any: Option<FilterAny>,
    ) -> Result<u64> {
        self.check_read_only()?;
        validate_namespace(namespace)?;
        if filter.is_empty() && filter_any.is_none() {
            return Err(crate::error::Error::InvalidInput(
                "delete_by_filter requires at least one filter item to prevent accidental \
                 full-namespace deletion. Use delete() to remove individual records."
                    .into(),
            ));
        }

        const PAGE_SIZE: usize = 500;
        let mut cursor: Option<usize> = None;
        let mut deleted: u64 = 0;
        let mut keys_to_delete: Vec<String> = Vec::new();

        // Phase 1: collect all matching keys via paginated scan.
        loop {
            let page = self.list_with_filter_any(
                namespace,
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: Some(filter.clone()),
                    limit: PAGE_SIZE,
                    cursor,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    // SCH-05: delete_by_filter must still see (and delete)
                    // quarantined records — the default-exclude is a retrieval
                    // concern, not a deletion gate (T4 stays reachable).
                    include_quarantined: true,
                    min_confidence: None,
                },
                filter_any.clone(),
            )?;
            for record in &page.records {
                keys_to_delete.push(record.key.clone());
            }
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }

        // Phase 2: delete collected keys.
        for key in &keys_to_delete {
            if self.delete(namespace, key)? {
                deleted += 1;
                if deleted % 1000 == 0 {
                    tracing::info!(namespace, deleted, "delete_by_filter: progress checkpoint");
                }
            }
        }
        self.audit(crate::audit::AuditEvent::new(
            "delete_by_filter",
            namespace,
            "N/A",
            "ok",
            Some(format!("{deleted} records")),
        ));
        Ok(deleted)
    }

    // ── REC-003: count ────────────────────────────────────────────────────

    /// Count records in a namespace, optionally filtered by metadata.
    ///
    /// Without a filter, this is an O(n) scan over namespace index entries.
    /// With a filter, records are evaluated in-memory after retrieval.
    ///
    /// # Arguments
    /// * `namespace` — Namespace to count records in.
    /// * `filter` — Optional list of filter items (AND-combined). Pass `None`
    ///   to count all records in the namespace.
    #[tracing::instrument(skip(self, filter), err)]
    pub fn count(&self, namespace: &str, filter: Option<MemoryFilter>) -> Result<u64> {
        self.count_with_filter_any(namespace, filter, None)
    }

    /// [`Self::count`] plus an optional `$or` group (FIND-180): records are
    /// counted once when they match the flat filter AND any `$or` branch.
    #[tracing::instrument(skip(self, filter, filter_any), err)]
    pub fn count_with_filter_any(
        &self,
        namespace: &str,
        filter: Option<MemoryFilter>,
        filter_any: Option<FilterAny>,
    ) -> Result<u64> {
        validate_namespace(namespace)?;

        const PAGE_SIZE: usize = 1000;
        let mut cursor: Option<usize> = None;
        let mut total: u64 = 0;

        loop {
            let page = self.list_with_filter_any(
                namespace,
                MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: filter.clone(),
                    limit: PAGE_SIZE,
                    cursor,
                    exclude_superseded: false,
                    as_of_ms: None,
                    valid_window: None,
                    // SCH-05: count is not a default-exclude retrieval surface —
                    // keep counting quarantined records (visible via
                    // `include_quarantined` list).
                    include_quarantined: true,
                    min_confidence: None,
                },
                filter_any.clone(),
            )?;
            total += page.records.len() as u64;
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        Ok(total)
    }

    /// Compute per-namespace statistics: total record count, records expiring
    /// within the given window, and already-expired records.
    ///
    /// Performs a **single pass** over all memory records (one full scan), so
    /// callers summarizing every namespace never need N paginated `count`/
    /// `list` calls. Expired records are counted only as `expired`, never as
    /// `expiring_soon`.
    ///
    /// Semantics: `count` includes not-yet-purged expired records (records
    /// hidden by lazy TTL eviction in [`record_from_node`](crate::sdk::record_from_node)]); use
    /// [`Self::count`] / [`Self::list`] for the read-visible subset. Records
    /// with no TTL count only toward `count`.
    ///
    /// # Arguments
    /// * `expiring_soon_window_ms` — How far into the future a TTL counts as
    ///   "expiring soon". `None` uses `DEFAULT_EXPIRING_SOON_WINDOW_MS`
    ///   (24 hours).
    ///
    /// # Example
    /// ```
    /// use vantadb::{Embedded, MemoryInput};
    /// # let tmp = tempfile::tempdir().expect("tempdir");
    /// let db = Embedded::open(tmp.path().join("db")).expect("open database");
    /// db.put(MemoryInput::new("agent", "k", "payload")).unwrap();
    ///
    /// let stats = db.namespace_stats(None).unwrap();
    /// assert_eq!(stats["agent"].count, 1);
    /// db.close().expect("close database");
    /// ```
    #[tracing::instrument(skip(self), err)]
    pub fn namespace_stats(
        &self,
        expiring_soon_window_ms: Option<u64>,
    ) -> Result<NamespaceStatsMap> {
        let engine = self.engine_handle()?;
        let now = now_ms();
        let window = expiring_soon_window_ms.unwrap_or(DEFAULT_EXPIRING_SOON_WINDOW_MS);
        let mut stats: NamespaceStatsMap = std::collections::BTreeMap::new();

        for node in engine.scan_nodes()? {
            // Include expired (not-yet-purged) records so `expired` is observable;
            // the read-path variant would hide them via lazy TTL eviction.
            let Some(record) = memory_record_from_node_include_expired(&node) else {
                continue;
            };
            let entry = stats.entry(record.namespace).or_default();
            entry.count += 1;
            let mut record_bytes = record.payload.len() as u64 + record.key.len() as u64 + 64;
            if let Some(ref v) = record.vector {
                entry.live_vector_count += 1;
                record_bytes += (v.len() * std::mem::size_of::<f32>()) as u64;
            }
            for (k, v) in record.metadata.iter() {
                record_bytes += (k.len() + v.estimated_bytes()) as u64;
            }
            entry.estimated_bytes += record_bytes;
            if let Some(expires_at) = record.expires_at_ms {
                if expires_at <= now {
                    entry.expired += 1;
                } else if expires_at <= now.saturating_add(window) {
                    entry.expiring_soon += 1;
                }
            }
        }

        Ok(stats)
    }
}
