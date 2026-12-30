use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static AUTO_TUNE: AutoTune = AutoTune::new();

pub struct AutoTune {
    ef_search: AtomicUsize,
    hit_streak: AtomicUsize,
    /// `true` once this instance was explicitly mutated via `set_ef_instance`
    /// or `report_*_instance` (U-30). While `false`, `search_nearest_inner`
    /// falls back to the process-global `static AUTO_TUNE` so `AutoTune::set_ef`
    /// and `src/sdk/search/vector.rs` keep working without regressions.
    active: AtomicBool,
}

impl AutoTune {
    const MIN_EF: usize = 10;
    const MAX_EF: usize = 2000;

    pub(crate) const fn new_instance() -> Self {
        Self::new()
    }

    const fn new() -> Self {
        Self {
            ef_search: AtomicUsize::new(50),
            hit_streak: AtomicUsize::new(0),
            active: AtomicBool::new(false),
        }
    }

    /// Current tuned `ef_search` for this instance (U-30).
    #[inline]
    pub(crate) fn ef(&self) -> usize {
        self.ef_search.load(Ordering::Relaxed)
    }

    /// Returns `Some(ef)` only if this instance has been activated by an
    /// instance-scoped mutation; otherwise `None` so callers fall back to the
    /// legacy process-global `static AUTO_TUNE`.
    #[inline]
    pub(crate) fn ef_if_active(&self) -> Option<usize> {
        self.active
            .load(Ordering::Relaxed)
            .then(|| self.ef_search.load(Ordering::Relaxed))
    }

    /// Reset this instance to default state (50/0, inactive).
    #[allow(dead_code)]
    pub(crate) fn reset_instance(&self) {
        self.ef_search.store(50, Ordering::Relaxed);
        self.hit_streak.store(0, Ordering::Relaxed);
        self.active.store(false, Ordering::Relaxed);
    }

    /// Set `ef_search` for this instance without touching process-global state.
    #[allow(dead_code)]
    pub(crate) fn set_ef_instance(&self, v: usize) {
        self.ef_search.store(v, Ordering::Relaxed);
        self.hit_streak.store(0, Ordering::Relaxed);
        self.active.store(true, Ordering::Relaxed);
    }

    /// Record a brute-force fallback on this instance and raise its `ef_search`.
    #[allow(dead_code)]
    pub(crate) fn report_brute_fallback_instance(&self) {
        let current = self.ef_search.load(Ordering::Relaxed);
        let new = (current + current / 2).min(Self::MAX_EF);
        self.ef_search.store(new, Ordering::Relaxed);
        self.hit_streak.store(0, Ordering::Relaxed);
        self.active.store(true, Ordering::Relaxed);
        crate::metrics::core::record_auto_tune_ef(new);
    }

    /// Record an ANN hit on this instance; halves `ef_search` every 10 hits.
    #[allow(dead_code)]
    pub(crate) fn report_success_instance(&self) {
        self.active.store(true, Ordering::Relaxed);
        let streak = self.hit_streak.fetch_add(1, Ordering::Relaxed);
        if streak > 0 && streak % 10 == 0 {
            let current = self.ef_search.load(Ordering::Relaxed);
            let new = (current / 2).max(Self::MIN_EF);
            self.ef_search.store(new, Ordering::Relaxed);
            crate::metrics::core::record_auto_tune_ef(new);
        }
    }

    pub fn current_ef() -> usize {
        AUTO_TUNE.ef()
    }

    /// Reset to default state (50/0). Useful for benchmarks.
    pub fn reset() {
        AUTO_TUNE.reset_instance();
    }

    /// Set ef_search to any value. Used by benchmarks to bypass auto-tuning.
    pub fn set_ef(v: usize) {
        AUTO_TUNE.set_ef_instance(v);
    }

    pub fn report_brute_fallback() {
        AUTO_TUNE.report_brute_fallback_instance();
    }

    pub fn report_success() {
        AUTO_TUNE.report_success_instance();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    /// Run f with the global state temporarily reset to 50/0, holding a lock
    /// to avoid parallel test execution clobbering the shared static.
    fn with_reset(f: impl FnOnce()) {
        let _guard = TEST_LOCK.lock().unwrap();
        AUTO_TUNE.ef_search.store(50, Ordering::SeqCst);
        AUTO_TUNE.hit_streak.store(0, Ordering::SeqCst);
        f();
    }

    #[test]
    fn brute_fallback_increases_ef() {
        with_reset(|| {
            let before = AutoTune::current_ef();
            AutoTune::report_brute_fallback();
            assert_eq!(AutoTune::current_ef(), before + before / 2); // 50 + 25 = 75
            AutoTune::report_brute_fallback();
            let second = 75 + 75 / 2; // 75 + 37 = 112
            assert_eq!(AutoTune::current_ef(), second);
        });
    }

    #[test]
    fn ten_successes_halves_ef() {
        with_reset(|| {
            AutoTune::report_brute_fallback(); // 50 → 75
            AutoTune::report_brute_fallback(); // 75 → 112
            let doubled = AutoTune::current_ef();
            assert_eq!(doubled, 112);
            // 11 successes: 10th triggers half (112/2=56), 11th does nothing
            for _ in 0..11 {
                AutoTune::report_success();
            }
            assert_eq!(AutoTune::current_ef(), 56);
        });
    }

    #[test]
    fn ef_bounded_by_max() {
        with_reset(|| {
            for _ in 0..20 {
                AutoTune::report_brute_fallback();
            }
            assert_eq!(AutoTune::current_ef(), AutoTune::MAX_EF);
            for _ in 0..100 {
                AutoTune::report_success();
            }
            assert_eq!(AutoTune::current_ef(), AutoTune::MIN_EF);
        });
    }

    /// Integration-style: simulate consecutive fallback→success cycles
    /// as the real code path would trigger them (no engine needed).
    #[test]
    fn repeated_fallbacks_increase_ef() {
        with_reset(|| {
            let initial = AutoTune::current_ef();
            assert_eq!(initial, 50);

            // Simulate 5 consecutive ANN fallbacks
            for _ in 0..5 {
                AutoTune::report_brute_fallback();
            }
            let after_fallbacks = AutoTune::current_ef();
            // 50→75→112→168→252→378
            assert!(
                after_fallbacks > initial * 5,
                "ef should increase significantly after 5 fallbacks, got {after_fallbacks}"
            );

            // Simulate 55 successful queries (triggers 5 halvings)
            for _ in 0..55 {
                AutoTune::report_success();
            }
            let after_successes = AutoTune::current_ef();
            // 378 → 189 → 94 → 47 → 23 → 11
            assert!(
                after_successes < after_fallbacks,
                "ef should decrease after successes, was {after_fallbacks}, now {after_successes}"
            );
            assert!(
                after_successes >= AutoTune::MIN_EF,
                "ef should not drop below MIN_EF, got {after_successes}"
            );
        });
    }

    /// U-30: per-instance AutoTune state must not cross-contaminate sibling
    /// indexes or the process-global static.
    #[test]
    fn per_instance_auto_tune_is_isolated() {
        let a = AutoTune::new_instance();
        let b = AutoTune::new_instance();
        assert_eq!(a.ef(), 50);
        assert_eq!(b.ef(), 50);

        a.report_brute_fallback_instance();
        a.report_brute_fallback_instance();
        assert_eq!(a.ef(), 112);
        assert_eq!(
            b.ef(),
            50,
            "instance B must remain unaffected by instance A"
        );

        b.set_ef_instance(200);
        assert_eq!(b.ef(), 200);
        assert_eq!(a.ef(), 112);

        a.reset_instance();
        assert_eq!(a.ef(), 50);
        assert_eq!(a.ef_if_active(), None);
        assert_eq!(b.ef(), 200);
        assert_eq!(b.ef_if_active(), Some(200));
    }
}
