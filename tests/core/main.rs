//! Consolidated `tests/core` run-tier binary (FIND-952).
//!
//! Only files that RUN in the default/audit nextest filter live here. Files
//! that are excluded by `.config/nextest.toml` or need `required-features`
//! stay as separate `[[test]]` targets: one binary never unions features
//! (the `:8080` incident), and an aggregate must not silently inherit a
//! filter fate its members did not have.
//!
//! The shared harness is declared once at this crate root and the included
//! files import it as `crate::common`: declaring `mod common;` per file made
//! clippy reject the binary (`duplicate_mod`), and two copies of the harness
//! inside one process would duplicate any global state it owns.

#[path = "../common/mod.rs"]
mod common;

mod graph;
mod hnsw;
mod temporal_edges;
