// B2b: zero `unwrap`/`expect` remain in prod code below (poison recovery via
// `into_inner`); the file-level allow was removed so E1 stays enforced.
// Unit tests keep the crate-level `cfg_attr(test, allow(...))` from lib.rs.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Monotonic count of poisoned lock recoveries observed in this process
/// (FIND-1151). Always enabled regardless of the `prometheus` feature.
static POISON_RECOVERY_COUNT: AtomicU64 = AtomicU64::new(0);

/// Latch ensuring the poison recovery warning is emitted at most once per
/// process so a poisoned hot-path lock does not flood logs.
static POISON_WARNED: AtomicBool = AtomicBool::new(false);

/// Optional Prometheus counter registered lazily on the first poison recovery
/// so unpoisoned processes incur zero startup cost and no extra registry is
/// introduced.
#[cfg(feature = "prometheus")]
static POISON_RECOVERIES_PROM: std::sync::LazyLock<Option<prometheus::IntCounter>> =
    std::sync::LazyLock::new(|| {
        let counter = match prometheus::IntCounter::new(
            "vanta_lock_poison_recoveries_total",
            "Total poisoned Mutex/RwLock recoveries via into_inner",
        ) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Failed to create POISON_RECOVERIES_PROM counter: {e}");
                return None;
            }
        };
        match crate::metrics::METRICS_REGISTRY.register(Box::new(counter.clone())) {
            Ok(()) => Some(counter),
            Err(e) => {
                tracing::warn!("Failed to register POISON_RECOVERIES_PROM: {e}");
                None
            }
        }
    });

/// Record a single poisoned-lock recovery.
///
/// Marked `#[cold]` so the unpoisoned happy path stays free of atomic ops and
/// logging overhead.
#[cold]
fn record_poison_recovery(lock_kind: &'static str) {
    let count = POISON_RECOVERY_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    #[cfg(feature = "prometheus")]
    if let Some(counter) = POISON_RECOVERIES_PROM.as_ref() {
        counter.inc();
    }
    if !POISON_WARNED.swap(true, Ordering::Relaxed) {
        tracing::warn!(
            lock_kind,
            recovery_count = count,
            "recovered from poisoned lock via into_inner (B2b); further recoveries are counted silently"
        );
    }
}

#[cfg(test)]
fn poison_recovery_count() -> u64 {
    POISON_RECOVERY_COUNT.load(Ordering::Relaxed)
}

#[cfg(test)]
fn reset_poison_recovery_state_for_test() {
    POISON_RECOVERY_COUNT.store(0, Ordering::Relaxed);
    POISON_WARNED.store(false, Ordering::Relaxed);
}

pub trait RwLockExt<T> {
    fn lock_rwlock(&self) -> RwLockReadGuard<'_, T>;
    fn lock_rwlock_mut(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T> RwLockExt<T> for RwLock<T> {
    fn lock_rwlock(&self) -> RwLockReadGuard<'_, T> {
        // INVARIANT (B2b): a poisoned lock means another thread panicked while
        // holding it. VantaDB recovers the guard via `into_inner` instead of
        // panicking: these locks guard plain data (`Vec`, index entries) whose
        // container stays memory-safe under unwind, and every caller here is
        // synchronous — propagating `Result` would force `?` through the hot
        // read path for no gain. Any logic-level inconsistency surfaces as a
        // validation error downstream, never as silent corruption. Revisit if
        // `vanta-chaos` stress ever observes poisoning in practice.
        self.read().unwrap_or_else(|e| {
            record_poison_recovery("rwlock_read");
            e.into_inner()
        })
    }
    fn lock_rwlock_mut(&self) -> RwLockWriteGuard<'_, T> {
        // INVARIANT (B2b): same as `lock_rwlock` — recover, don't panic.
        self.write().unwrap_or_else(|e| {
            record_poison_recovery("rwlock_write");
            e.into_inner()
        })
    }
}

pub trait MutexExt<T> {
    fn lock_mutex(&self) -> MutexGuard<'_, T>;
}

impl<T> MutexExt<T> for Mutex<T> {
    fn lock_mutex(&self) -> MutexGuard<'_, T> {
        // INVARIANT (B2b): same as `lock_rwlock` — recover, don't panic.
        self.lock().unwrap_or_else(|e| {
            record_poison_recovery("mutex");
            e.into_inner()
        })
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    fn capture_warnings<F: FnOnce()>(f: F) -> String {
        use std::io::Write;
        use std::sync::Arc;

        #[derive(Clone, Default)]
        struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

        impl Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0
                    .lock()
                    .expect("capture buffer")
                    .extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CaptureWriter {
            type Writer = CaptureWriter;
            fn make_writer(&'a self) -> Self::Writer {
                self.clone()
            }
        }

        let sink = CaptureWriter::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(sink.clone())
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let bytes = sink.0.lock().expect("capture buffer").clone();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn poison_mutex<T>(m: &Mutex<T>) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = m.lock().unwrap();
            panic!("poison the mutex");
        }));
        assert!(m.is_poisoned());
    }

    fn poison_rwlock<T>(rw: &RwLock<T>, value: T) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut guard = rw.write().unwrap();
            *guard = value;
            panic!("poison the rwlock");
        }));
        assert!(rw.is_poisoned());
    }

    #[test]
    fn test_mutex_ext_lock() {
        let m = std::sync::Mutex::new(42u32);
        assert_eq!(*m.lock_mutex(), 42);
    }

    #[test]
    fn test_mutex_ext_mutate() {
        let m = std::sync::Mutex::new(0u32);
        *m.lock_mutex() = 7;
        assert_eq!(*m.lock_mutex(), 7);
    }

    #[test]
    fn test_rwlock_ext_read() {
        let rw = std::sync::RwLock::new(42u32);
        assert_eq!(*rw.lock_rwlock(), 42);
    }

    #[test]
    fn test_rwlock_ext_write() {
        let rw = std::sync::RwLock::new(0u32);
        *rw.lock_rwlock_mut() = 7;
        assert_eq!(*rw.lock_rwlock(), 7);
    }

    #[test]
    fn test_rwlock_ext_mutate_and_read() {
        let rw = std::sync::RwLock::new(String::from("hello"));
        {
            let mut guard = rw.lock_rwlock_mut();
            guard.push_str(" world");
        }
        assert_eq!(*rw.lock_rwlock(), "hello world");
    }

    // B2b RED: poisoned locks must NOT panic — helpers recover the guard.
    #[test]
    #[serial_test::serial(sync_ext_poison)]
    fn lock_mutex_recovers_from_poison() {
        reset_poison_recovery_state_for_test();
        let m = std::sync::Mutex::new(42u32);
        poison_mutex(&m);
        assert_eq!(*m.lock_mutex(), 42);
        assert_eq!(poison_recovery_count(), 1);
    }

    #[test]
    #[serial_test::serial(sync_ext_poison)]
    fn lock_rwlock_recovers_from_poison() {
        // NOTE: std poisons an RwLock only when a *writer* panics (readers
        // can't leave data inconsistent). Poison via a write guard, then
        // prove the read helper still recovers the guard.
        reset_poison_recovery_state_for_test();
        let rw = std::sync::RwLock::new(42u32);
        poison_rwlock(&rw, 99);
        assert_eq!(*rw.lock_rwlock(), 99);
        assert_eq!(poison_recovery_count(), 1);
    }

    #[test]
    #[serial_test::serial(sync_ext_poison)]
    fn lock_rwlock_mut_recovers_from_poison() {
        reset_poison_recovery_state_for_test();
        let rw = std::sync::RwLock::new(0u32);
        poison_rwlock(&rw, 0);
        *rw.lock_rwlock_mut() = 7;
        assert_eq!(*rw.lock_rwlock(), 7);
        assert_eq!(poison_recovery_count(), 2);
    }

    #[test]
    #[serial_test::serial(sync_ext_poison)]
    fn poison_recovery_warns_once_and_counts_every_recovery() {
        reset_poison_recovery_state_for_test();
        let healthy = Mutex::new(1u32);
        let m = Mutex::new(42u32);
        let rw = RwLock::new(0u32);
        poison_mutex(&m);
        poison_rwlock(&rw, 99);

        let logs = capture_warnings(|| {
            assert_eq!(*healthy.lock_mutex(), 1);
            assert_eq!(*m.lock_mutex(), 42);
            assert_eq!(*m.lock_mutex(), 42);
            assert_eq!(*rw.lock_rwlock(), 99);
            *rw.lock_rwlock_mut() = 7;
        });

        assert_eq!(poison_recovery_count(), 4);
        assert_eq!(
            logs.matches("recovered from poisoned lock").count(),
            1,
            "expected exactly one warn across 4 recoveries, got:\n{logs}"
        );
    }

    #[cfg(feature = "prometheus")]
    #[test]
    #[serial_test::serial(sync_ext_poison)]
    fn poison_recovery_increments_prometheus_counter() {
        reset_poison_recovery_state_for_test();
        let counter = POISON_RECOVERIES_PROM
            .as_ref()
            .expect("prometheus counter must register");
        let before = counter.get();

        let m = Mutex::new(42u32);
        let rw = RwLock::new(0u32);
        poison_mutex(&m);
        poison_rwlock(&rw, 99);

        assert_eq!(*m.lock_mutex(), 42);
        assert_eq!(*rw.lock_rwlock(), 99);
        *rw.lock_rwlock_mut() = 7;

        assert_eq!(counter.get() - before, 3);
        assert!(
            crate::metrics::export_metrics_text().contains("vanta_lock_poison_recoveries_total")
        );
    }
}
