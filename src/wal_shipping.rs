//! Async WAL shipping to a remote replica.
//!
//! Feature-gated behind `"wal-shipping"`, which activates `reqwest` (blocking).
//! Ships committed WAL segments via HTTP POST in batches with retry logic.

use crate::error::{Error, Result};
use crate::wal::{compute_crc32c, WalReader, WalRecord};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

/// Cap for exponential backoff between shipping cycles after persistent failures.
const MAX_BACKOFF: Duration = Duration::from_secs(60);
/// Base duration for exponential backoff on consecutive failures.
const BACKOFF_BASE: Duration = Duration::from_secs(2);

/// Exponential backoff duration for `failures` consecutive failures, capped at `MAX_BACKOFF`.
///
/// Doubles from `BACKOFF_BASE` per failure (4s, 8s, ...) until the 60s cap.
fn failure_backoff(failures: u32) -> Duration {
    let secs = BACKOFF_BASE.as_secs() << failures.min(5); // 2 * 2^failures, capped by shift clamp
    MAX_BACKOFF.min(Duration::from_secs(secs))
}

/// Refuse a shipping cycle when any discovered segment is **encrypted**
/// (FIND-496).
///
/// The shipper reads records and posts them as JSON, so a replica of an
/// encrypted database would only work if the destination shared the DEK — i.e.
/// master-key material over the network, which is explicitly out of scope. The
/// check runs on the whole discovered set, **before any POST**, so a cycle is
/// either fully supported or refuses up front.
///
/// The marker lives in the cleartext WAL header, so the check needs no key.
fn refuse_encrypted_segments(segments: &[PathBuf]) -> Result<()> {
    for path in segments {
        let version = crate::wal::segment_version(path);
        if crate::wal::is_encrypted(version) {
            return Err(Error::wal_error(format!(
                "WAL shipping does not support an encrypted database: segment '{}' is \
                 encrypted (WAL format v{version}). The replica would need the master key and \
                 sending key material over the network is not supported, so NOTHING was \
                 shipped. Disable `wal-shipping` for this database, or keep its WAL \
                 plaintext.",
                path.display(),
            )));
        }
    }
    Ok(())
}

/// Configuration for shipping WAL segments to a remote replica.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalShipConfig {
    /// URL of the remote replica endpoint (e.g. `http://replica:8080/wal`).
    pub replica_url: String,
    /// Interval in milliseconds between shipping batches (default: 1000).
    #[serde(default = "default_batch_interval")]
    pub batch_interval_ms: u64,
    /// Maximum number of records per batch (default: 100).
    #[serde(default = "default_max_batch_size")]
    pub max_batch_size: usize,
}

fn default_batch_interval() -> u64 {
    1000
}

fn default_max_batch_size() -> usize {
    100
}

impl Default for WalShipConfig {
    fn default() -> Self {
        Self {
            replica_url: String::new(),
            batch_interval_ms: 1000,
            max_batch_size: 100,
        }
    }
}

/// Persistent marker tracking the last successfully shipped WAL position
/// (plus per-shard rotation timestamps for safe multi-shard purge, FIND-1176).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ShipMarker {
    last_segment: String,
    shipped_at: u64,
    #[serde(default)]
    shipped_by_shard: std::collections::BTreeMap<String, u128>,
}

/// Split `<shard>.wal.<digits>` into `("<shard>.wal", timestamp)`.
fn parse_segment_shard_and_ts(file_name: &str) -> Option<(&str, u128)> {
    let (prefix, suffix) = file_name.rsplit_once('.')?;
    if !prefix.ends_with(".wal") || suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let ts = suffix.parse::<u128>().ok()?;
    Some((prefix, ts))
}

/// Ships committed WAL segments to a remote replica via HTTP POST.
///
/// Scans the WAL directory for rotated (archived) segments, reads their
/// records, batches them, and ships each batch with retry logic (3 attempts,
/// exponential backoff). Tracks progress in a `.wal_ship_marker` file to
/// avoid re-shipping already-delivered segments.
pub struct WalShipper {
    config: WalShipConfig,
    wal_dir: PathBuf,
    archive_dir: PathBuf,
    marker_path: PathBuf,
    client: reqwest::blocking::Client,
    /// Set to `true` to stop the shipping loop on its next sleep-detection.
    shutdown: Arc<AtomicBool>,
}

impl WalShipper {
    /// Create a new `WalShipper`.
    pub fn new(
        config: WalShipConfig,
        wal_dir: impl AsRef<Path>,
        archive_dir: impl AsRef<Path>,
    ) -> std::result::Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let marker_path = wal_dir.as_ref().join(".wal_ship_marker");
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            client,
            config,
            wal_dir: wal_dir.as_ref().to_path_buf(),
            archive_dir: archive_dir.as_ref().to_path_buf(),
            marker_path,
            shutdown: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Return a handle whose [`AtomicBool::load`] signals shutdown to the running loop.
    ///
    /// Setting it to `true` (via [`AtomicBool::store`]) stops `run_loop` on its next
    /// detection (within ~100ms of a cycle).
    pub fn shutdown_handle(&self) -> Arc<AtomicBool> {
        self.shutdown.clone()
    }

    /// Run one shipping cycle: discover unsent segments and ship all their records.
    ///
    /// Returns the number of records shipped in this cycle.
    ///
    /// # Errors
    ///
    /// A database whose WAL is **encrypted** is refused **before** anything is
    /// shipped (FIND-496): the replica would need the master key, and sending
    /// key material over the network is out of scope by design. Failing at the
    /// start of the cycle is the difference between "this is not supported" and
    /// "half of the records were replicated and then it broke".
    pub fn ship_once(&self) -> Result<u64> {
        let mut marker = self.load_marker().unwrap_or_default();
        let segments = self.discover_segments(
            &Some(marker.clone())
                .filter(|m| !m.last_segment.is_empty() || !m.shipped_by_shard.is_empty()),
        )?;
        refuse_encrypted_segments(&segments)?;
        let mut total_shipped = 0u64;

        for segment_path in &segments {
            let segment_name = segment_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            let mut reader = WalReader::open(segment_path)?;
            let mut batch = Vec::with_capacity(self.config.max_batch_size);

            while let Some(record) = reader.next_record()? {
                batch.push(record);
                if batch.len() >= self.config.max_batch_size {
                    self.ship_batch(&batch)?;
                    total_shipped += batch.len() as u64;
                    batch.clear();
                }
            }

            if !batch.is_empty() {
                self.ship_batch(&batch)?;
                total_shipped += batch.len() as u64;
            }

            if let Some((shard_prefix, ts)) = parse_segment_shard_and_ts(&segment_name) {
                marker
                    .shipped_by_shard
                    .entry(shard_prefix.to_string())
                    .and_modify(|prev| *prev = (*prev).max(ts))
                    .or_insert(ts);
            }
            marker.last_segment = segment_name;
            marker.shipped_at = web_time::SystemTime::now()
                .duration_since(web_time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            self.save_marker(&marker)?;
        }

        Ok(total_shipped)
    }

    /// Run the shipping loop continuously (blocking).
    ///
    /// Returns when the shutdown flag (from [`Self::shutdown_handle`]) is set.
    /// Uses exponential backoff (capped at `MAX_BACKOFF`) on persistent failures;
    /// when no `replica_url` is configured it logs a warning and never POSTs.
    pub fn run_loop(&self) {
        let mut consecutive_failures = 0u32;
        let mut warned_empty = false;

        while !self.shutdown.load(Ordering::Relaxed) {
            // No replica configured: shipping is effectively disabled. Log once and
            // sleep a long interval instead of firing failing POSTs in a tight loop.
            if self.config.replica_url.is_empty() {
                if !warned_empty {
                    warn!("No replica_url configured; WAL shipping disabled");
                    warned_empty = true;
                }
                if self.sleep_or_shutdown(MAX_BACKOFF) {
                    break;
                }
                continue;
            }

            match self.ship_once() {
                Ok(n) => {
                    consecutive_failures = 0;
                    if n > 0 {
                        info!(records = n, "Shipped WAL records to replica");
                    }
                    if self.sleep_or_shutdown(Duration::from_millis(self.config.batch_interval_ms))
                    {
                        break;
                    }
                }
                Err(e) => {
                    consecutive_failures += 1;
                    error!(error = %e, "WAL shipping cycle failed");
                    if self.sleep_or_shutdown(failure_backoff(consecutive_failures)) {
                        break;
                    }
                }
            }
        }
    }

    /// Sleep for `dur`, checking the shutdown flag every 100ms.
    ///
    /// Returns `true` if shutdown was requested during the sleep (the loop should exit).
    fn sleep_or_shutdown(&self, dur: Duration) -> bool {
        const SLICE: Duration = Duration::from_millis(100);
        let mut remaining = dur;
        while remaining > SLICE {
            if self.shutdown.load(Ordering::Relaxed) {
                return true;
            }
            std::thread::sleep(SLICE);
            remaining -= SLICE;
        }
        std::thread::sleep(remaining);
        self.shutdown.load(Ordering::Relaxed)
    }

    /// Ship a single batch of records with 3 retries and exponential backoff.
    fn ship_batch(&self, records: &[WalRecord]) -> Result<()> {
        let payload = serde_json::to_vec(records)
            .map_err(|e| Error::wal_error(format!("Failed to serialize batch: {}", e)))?;

        let checksum = compute_crc32c(&payload);
        let mut last_err = None;

        for attempt in 0..3u32 {
            let backoff_ms = 100u64 * 2u64.pow(attempt);
            match self
                .client
                .post(&self.config.replica_url)
                .header("Content-Type", "application/json")
                .header("X-WAL-Checksum", format!("{:x}", checksum))
                .body(payload.clone())
                .send()
            {
                Ok(resp) => {
                    if resp.status().is_success() {
                        return Ok(());
                    }
                    let status = resp.status();
                    let body = resp.text().unwrap_or_default();
                    last_err = Some(Error::wal_error(format!(
                        "Replica returned status {}: {}",
                        status, body
                    )));
                }
                Err(e) => {
                    last_err = Some(Error::wal_error(format!("Request failed: {}", e)));
                }
            }
            warn!(
                attempt = attempt + 1,
                backoff_ms = backoff_ms,
                "Retrying WAL batch shipment"
            );
            std::thread::sleep(Duration::from_millis(backoff_ms));
        }

        Err(last_err.unwrap_or_else(|| Error::wal_error("WAL shipment failed after 3 retries")))
    }

    /// Discover rotated WAL segments that haven't been shipped yet.
    fn discover_segments(&self, marker: &Option<ShipMarker>) -> Result<Vec<PathBuf>> {
        let mut segments = Vec::new();

        for dir in [&self.wal_dir, &self.archive_dir] {
            if !dir.exists() {
                continue;
            }
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    // Only match true rotated segments (`<shard>.wal.<digits>`);
                    // never capture sidecars (`.shards`, `.purged`, `.tmp`, `.corrupt`).
                    if parse_segment_shard_and_ts(name).is_some() {
                        segments.push(path);
                    }
                }
            }
        }

        // Sort by rotation timestamp (numeric) so older segments ship before
        // newer ones regardless of filesystem mtime granularity.
        segments.sort_by_key(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ts = parse_segment_shard_and_ts(name)
                .map(|(_, ts)| ts)
                .unwrap_or(u128::MAX);
            (ts, p.clone())
        });

        // Skip segments already shipped: compare numerically within the SAME
        // shard prefix only (never lexicographically across shards or
        // variable-width timestamps).
        if let Some(m) = marker {
            let legacy_parsed = parse_segment_shard_and_ts(m.last_segment.as_str());
            segments.retain(|p| {
                let Some(n) = p.file_name().and_then(|n| n.to_str()) else {
                    return true;
                };
                let Some((shard_prefix, ts)) = parse_segment_shard_and_ts(n) else {
                    return false;
                };
                if let Some(&shipped_ts) = m.shipped_by_shard.get(shard_prefix) {
                    return ts > shipped_ts;
                }
                if let Some((legacy_prefix, legacy_ts)) = legacy_parsed {
                    if legacy_prefix == shard_prefix {
                        return ts > legacy_ts;
                    }
                }
                true
            });
        }

        Ok(segments)
    }

    fn load_marker(&self) -> Option<ShipMarker> {
        if !self.marker_path.exists() {
            return None;
        }
        let data = std::fs::read_to_string(&self.marker_path).ok()?;
        if data.len() > 1024 * 1024 {
            tracing::warn!("WAL shipping marker file exceeds 1MB, ignoring");
            return None;
        }
        serde_json::from_str(&data).ok()
    }

    fn save_marker(&self, marker: &ShipMarker) -> Result<()> {
        use std::io::Write;
        let data = serde_json::to_string_pretty(marker)
            .map_err(|e| Error::wal_error(format!("Failed to serialize marker: {}", e)))?;
        let mut tmp = self.marker_path.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(data.as_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.marker_path)?;
        crate::utils::fs::sync_parent_dir(&self.marker_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SyncMode;
    use crate::wal::WalWriter;
    use tempfile::tempdir;

    #[test]
    fn test_wal_ship_config_defaults() {
        let cfg = WalShipConfig::default();
        assert_eq!(cfg.batch_interval_ms, 1000);
        assert_eq!(cfg.max_batch_size, 100);
        assert!(cfg.replica_url.is_empty());
    }

    #[test]
    fn test_discover_segments_empty() {
        let dir = tempdir().unwrap();
        let cfg = WalShipConfig::default();
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();
        let segments = shipper.discover_segments(&None).unwrap();
        assert!(segments.is_empty());
    }

    #[test]
    fn test_discover_segments_with_rotated_file() {
        let dir = tempdir().unwrap();
        let wal_path = dir.path().join("vanta.wal");

        // Write some records, then rotate to create a timestamped segment
        let w = WalWriter::open(&wal_path, SyncMode::Periodic).unwrap();
        let _rotated = w.rotate(SyncMode::Periodic).unwrap();

        let cfg = WalShipConfig::default();
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();
        let segments = shipper.discover_segments(&None).unwrap();
        assert_eq!(segments.len(), 1);
    }

    /// FIND-496: an encrypted WAL must be refused **at the start** of the
    /// cycle, not in the middle of the replication. The marker file is the
    /// witness: it is only written after a segment has been shipped.
    #[cfg(feature = "encryption")]
    #[test]
    fn shipper_refuses_an_encrypted_wal_before_shipping_anything() {
        use crate::wal::{WalCrypto, WalRecord};

        let dir = tempdir().unwrap();
        let wal_path = dir.path().join("vanta.wal");
        let crypto = WalCrypto::open(dir.path(), &[0x33u8; 32]).unwrap();
        let mut writer = WalWriter::open_encrypted(&wal_path, SyncMode::Periodic, crypto).unwrap();
        writer.append(&WalRecord::Delete { id: 7 }).unwrap();
        writer.sync().unwrap();
        // Rotation is what makes the segment visible to the shipper.
        let rotated = writer.rotate(SyncMode::Periodic).unwrap();
        drop(rotated);

        let cfg = WalShipConfig {
            replica_url: "http://127.0.0.1:9/wal".to_string(),
            ..WalShipConfig::default()
        };
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();
        let segments = shipper.discover_segments(&None).unwrap();
        assert_eq!(segments.len(), 1, "the rotated segment must be discovered");

        let err = shipper.ship_once().unwrap_err();
        let message = err.to_string();
        assert!(
            message.contains("does not support an encrypted database"),
            "the refusal must name the encryption limit, got: {message}"
        );
        assert!(
            message.contains("NOTHING was shipped"),
            "the refusal must say that nothing was shipped, got: {message}"
        );
        assert!(
            !dir.path().join(".wal_ship_marker").exists(),
            "no marker may be written: nothing was shipped"
        );
    }

    #[test]
    fn test_failure_backoff_expands_and_caps() {
        assert_eq!(failure_backoff(0), Duration::from_secs(2));
        assert_eq!(failure_backoff(1), Duration::from_secs(4));
        assert_eq!(failure_backoff(2), Duration::from_secs(8));
        // Cap at MAX_BACKOFF, never grows past it on many failures.
        assert!(failure_backoff(10) <= MAX_BACKOFF);
        assert_eq!(failure_backoff(u32::MAX), MAX_BACKOFF);
    }

    #[test]
    fn test_run_loop_stops_on_shutdown() {
        let dir = tempdir().unwrap();
        let cfg = WalShipConfig {
            batch_interval_ms: 500,
            ..WalShipConfig::default()
        };
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();
        let handle = shipper.shutdown_handle();

        let joiner = std::thread::spawn(move || shipper.run_loop());
        // Let it run at least one cycle, then signal shutdown.
        std::thread::sleep(Duration::from_millis(50));
        handle.store(true, Ordering::Relaxed);
        // Should exit within a couple of 100ms sleep slices.
        assert!(
            joiner.join().is_ok(),
            "run_loop did not exit after shutdown signal"
        );
    }

    #[test]
    fn test_run_loop_empty_url_idles_without_failing() {
        // Default config has an empty replica_url: the loop must not attempt POSTs
        // (no server, no error spam) and still be stoppable.
        let dir = tempdir().unwrap();
        let cfg = WalShipConfig::default();
        assert!(cfg.replica_url.is_empty());
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();
        let handle = shipper.shutdown_handle();

        let joiner = std::thread::spawn(move || shipper.run_loop());
        std::thread::sleep(Duration::from_millis(30));
        handle.store(true, Ordering::Relaxed);
        assert!(
            joiner.join().is_ok(),
            "run_loop with empty replica_url did not stop cleanly"
        );
    }

    #[test]
    fn test_wal_ship_atomic_marker_and_multishard_discovery() {
        let dir = tempdir().unwrap();
        let cfg = WalShipConfig::default();
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();

        std::fs::write(dir.path().join("vanta.shard0.wal.100"), b"a").unwrap();
        std::fs::write(dir.path().join("vanta.shard0.wal.200"), b"b").unwrap();
        std::fs::write(dir.path().join("vanta.shard1.wal.150"), b"c").unwrap();
        std::fs::write(dir.path().join("vanta.shard1.wal.250"), b"d").unwrap();

        let mut shipped_by_shard = std::collections::BTreeMap::new();
        shipped_by_shard.insert("vanta.shard0.wal".to_string(), 100);
        shipped_by_shard.insert("vanta.shard1.wal".to_string(), 150);
        shipper
            .save_marker(&ShipMarker {
                last_segment: "vanta.shard1.wal.150".to_string(),
                shipped_at: 1000,
                shipped_by_shard,
            })
            .unwrap();
        assert!(!dir.path().join(".wal_ship_marker.tmp").exists());

        let loaded = shipper.load_marker().expect("marker must reload");
        let pending = shipper.discover_segments(&Some(loaded)).unwrap();
        let mut names: Vec<String> = pending
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["vanta.shard0.wal.200", "vanta.shard1.wal.250"]);
    }

    #[test]
    fn test_wal_ship_ignores_sidecars_and_avoids_cross_shard_lexicographic_skip() {
        let dir = tempdir().unwrap();
        let cfg = WalShipConfig::default();
        let shipper = WalShipper::new(cfg, dir.path(), dir.path().join("archive")).unwrap();

        // Sidecars / temp files MUST never be discovered.
        for noise in [
            "vanta.wal.shards",
            "vanta.wal.purged",
            "vanta.wal.purged.tmp",
            "vanta.shard0.wal.corrupt",
            "vanta.shard0.wal.salvage",
        ] {
            std::fs::write(dir.path().join(noise), b"{}").unwrap();
        }
        // Shard 0 has ts=200 (unshipped), shard 1 has ts=150 (shipped) and ts=1000 (unshipped, > 200 numerically).
        std::fs::write(dir.path().join("vanta.shard0.wal.200"), b"s0").unwrap();
        std::fs::write(dir.path().join("vanta.shard1.wal.150"), b"s1a").unwrap();
        std::fs::write(dir.path().join("vanta.shard1.wal.1000"), b"s1b").unwrap();

        // Legacy marker with only shard1.wal.150 must NOT skip shard0.wal.200
        // and must NOT skip shard1.wal.1000 (numeric ts comparison).
        let marker = ShipMarker {
            last_segment: "vanta.shard1.wal.150".to_string(),
            shipped_at: 1,
            shipped_by_shard: std::collections::BTreeMap::new(),
        };
        let pending = shipper.discover_segments(&Some(marker)).unwrap();
        let names: Vec<String> = pending
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        // Ordered numerically by ts: 200 before 1000.
        assert_eq!(names, vec!["vanta.shard0.wal.200", "vanta.shard1.wal.1000"]);
    }
}
