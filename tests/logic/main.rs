//! Consolidated `tests/logic` run-tier binary (FIND-952).
//!
//! Only files that RUN in the default/audit nextest filter live here. Files
//! excluded by `.config/nextest.toml` (`integration`) or gated by
//! `required-features` (`columnar`, arrow) stay as separate `[[test]]`
//! targets: one binary never unions features (the `:8080` incident).
//!
//! Each included file imports the shared harness as `crate::common`, declared
//! once at this crate root: declaring `mod common;` per file made clippy
//! reject the binary (`duplicate_mod`), and two copies of the harness inside
//! one process would duplicate any global state it owns.

#[path = "../common/mod.rs"]
mod common;

mod executor;
mod governor;
mod joins;
mod memory_filters;
mod parser;
