//! Process-environment isolation for tests (FIND-491).
//!
//! The process environment is global mutable state and `cargo nextest` runs
//! each test binary's tests **in parallel threads**: a test that sets
//! `VANTADB_STRICT_EMBEDDINGS` is not only racing the other tests that set
//! env vars (those are `#[serial]`), it is racing every test that *reads*
//! them — and `Config::default()` reads ~40 of them (`src/config.rs:1445`).
//! That made the suite green by scheduling luck, not by design.
//!
//! Two pieces close it:
//!
//! * [`EnvScope`] — the only way a test may mutate the environment. It takes
//!   a process-wide **write** lock, puts every embedding/provider key into a
//!   known-pristine state (a machine that exports these vars no longer breaks
//!   the tests), and restores the exact previous values on drop.
//! * [`read_guard`] — what an environment *reader* takes. `Config::default`
//!   and `LlmCfg::for_local_model` call it under `#[cfg(test)]`, so a reader
//!   waits for the mutator to finish instead of observing a half-applied
//!   environment. In a release build it does not exist: zero cost.
//!
//! Reentrancy: a mutating test reads the env it just set (that is the point of
//! the test), so the owning thread bypasses the read lock. Ownership is a
//! thread-local flag, set by [`EnvScope`] for its lifetime.

use std::cell::Cell;
use std::sync::{RwLock, RwLockReadGuard};

/// Every process-env key that steers provider/embedding selection.
///
/// A test that mutates *any* of them mutates *all* of them: [`EnvScope`]
/// snapshots the whole set and clears it, so a value exported by the machine
/// (or left behind by a previous test) can never leak into a test that did not
/// ask for it.
pub(crate) const PROVIDER_ENV_KEYS: &[&str] = &[
    "VANTADB_EMBEDDING_PROVIDER",
    "VANTADB_LOCAL_MODEL",
    "VANTADB_STRICT_EMBEDDINGS",
    "VANTADB_ALLOW_DUMMY_EMBEDDINGS",
    "VANTADB_EMBED_ON_PUT",
    "VANTADB_OPENAI_API_KEY",
    "VANTADB_OPENAI_MODEL",
    "VANTADB_LLM_URL",
    "VANTADB_LLM_MODEL",
    "VANTADB_MEMORY_LIMIT",
    "ORT_DYLIB_PATH",
];

/// The process-wide environment lock: writers (`EnvScope`) are exclusive,
/// readers (`read_guard`) wait for them.
static ENV_LOCK: RwLock<()> = RwLock::new(());

thread_local! {
    /// Whether the current thread holds an [`EnvScope`] — its own reads must
    /// see its own writes, so they bypass the read lock.
    static OWNS_SCOPE: Cell<bool> = const { Cell::new(false) };
}

fn owns_scope() -> bool {
    OWNS_SCOPE.with(|o| o.get())
}

/// A guard a test holds while it reads the process environment.
///
/// Blocks while another test's [`EnvScope`] has the environment mutated, so a
/// reader can never observe a value that belongs to somebody else's test.
/// Returns `None` on the owning thread (reentrancy) — the lock is not
/// reentrant and the owner must not block on itself.
pub(crate) fn read_guard() -> Option<RwLockReadGuard<'static, ()>> {
    if owns_scope() {
        return None;
    }
    // Poisoning is a panicking *writer*, i.e. a failing test: a poisoned lock
    // must not turn every later reader into a second failure.
    Some(ENV_LOCK.read().unwrap_or_else(|e| e.into_inner()))
}

/// A pristine, restored process environment for the duration of one test.
///
/// ```ignore
/// let env = EnvScope::new();
/// env.set("VANTADB_EMBEDDING_PROVIDER", "local");
/// // … the code under test …
/// // drop restores every key in PROVIDER_ENV_KEYS
/// ```
pub(crate) struct EnvScope {
    saved: Vec<(&'static str, Option<String>)>,
    /// Held for the lifetime of the scope; `None` only if the lock was
    /// poisoned (still owned through the thread-local flag).
    _write: Option<std::sync::RwLockWriteGuard<'static, ()>>,
}

impl EnvScope {
    /// Take the exclusive environment lock and reset every provider key.
    ///
    /// The whole set is cleared, not just the key the test is about: a test
    /// that sets `VANTADB_ALLOW_DUMMY_EMBEDDINGS` and inherits
    /// `VANTADB_STRICT_EMBEDDINGS` from the machine was the second half of
    /// FIND-491.
    pub(crate) fn new() -> Self {
        debug_assert!(
            !owns_scope(),
            "EnvScope is not reentrant: a test must hold at most one"
        );
        let write = Some(ENV_LOCK.write().unwrap_or_else(|e| e.into_inner()));
        OWNS_SCOPE.with(|o| o.set(true));
        let saved: Vec<(&'static str, Option<String>)> = PROVIDER_ENV_KEYS
            .iter()
            .map(|key| (*key, std::env::var(key).ok()))
            .collect();
        for key in PROVIDER_ENV_KEYS {
            std::env::remove_var(key);
        }
        Self {
            saved,
            _write: write,
        }
    }

    /// Set `key` for the duration of the scope.
    ///
    /// The key must be one the scope snapshots: a value it does not know about
    /// would be left behind after the test — the exact leak this module exists
    /// to prevent.
    pub(crate) fn set(&self, key: &str, value: &str) {
        debug_assert!(
            PROVIDER_ENV_KEYS.contains(&key),
            "{key} is not in PROVIDER_ENV_KEYS: the scope would not restore it"
        );
        std::env::set_var(key, value);
    }

    /// Clear `key` for the duration of the scope. Same key contract as [`set`](EnvScope::set).
    pub(crate) fn unset(&self, key: &str) {
        debug_assert!(
            PROVIDER_ENV_KEYS.contains(&key),
            "{key} is not in PROVIDER_ENV_KEYS: the scope would not restore it"
        );
        std::env::remove_var(key);
    }
}

impl Drop for EnvScope {
    fn drop(&mut self) {
        for (key, saved) in &self.saved {
            match saved {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
        OWNS_SCOPE.with(|o| o.set(false));
        // `_write` is released after the restore above (drop order).
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// FIND-491: the failure the row describes — a reader that is **not**
    /// marked `serial` observing the environment a marked test just mutated.
    ///
    /// The reader thread announces itself and then builds a `Config` (which
    /// reads the whole environment). While the scope holds the write lock the
    /// read must not complete; once the scope drops, the reader sees the
    /// pristine value, never the mutator's.
    #[test]
    #[serial_test::serial]
    fn find491_reader_never_observes_another_tests_environment() {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let env = EnvScope::new();
        env.set("VANTADB_EMBEDDING_PROVIDER", "bogus-find491");

        let reader = std::thread::spawn(move || {
            ready_tx.send(()).expect("announce");
            let seen = crate::Config::default().embedding_provider;
            let _ = done_tx.send(());
            seen
        });

        ready_rx.recv().expect("reader thread started");
        assert!(
            done_rx.recv_timeout(Duration::from_millis(250)).is_err(),
            "a reader must not read the environment while another test has it mutated"
        );

        drop(env);
        let seen = reader.join().expect("reader thread must finish");
        assert_ne!(
            seen, "bogus-find491",
            "the reader observed the mutator's value: the environment is not isolated"
        );
    }
}
