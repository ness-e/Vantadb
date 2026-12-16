//! Consolidated `tests/memory` run-tier binary (FIND-952).
//!
//! Only files that RUN in the default/audit nextest filter live here.
//! `mmap_hnsw` (required-features = ["cli"]) stays a separate `[[test]]`
//! target: one binary never unions features (the `:8080` incident).

mod backpressure;
mod eviction;
