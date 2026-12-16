//! Consolidated `tests/storage` run-tier binary (FIND-952).
//!
//! Only files that RUN in the default/audit nextest filter live here. The 11
//! binaries excluded by `.config/nextest.toml` (including `chaos_integrity`,
//! required-features = ["failpoints"]) stay as separate `[[test]]` targets:
//! one binary never unions features (the `:8080` incident), and an aggregate
//! must not silently inherit a filter fate its members did not have.

mod cache_warming;
mod core_invariants;
