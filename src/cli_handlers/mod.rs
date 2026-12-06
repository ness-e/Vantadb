//! CLI command handlers — fragmented submodules.

pub mod backup;
pub mod config;
pub mod crud;
pub mod data;
pub mod db;
pub mod diagnostics;
pub mod encryption;
pub mod export_md;
pub mod fmt;
pub mod index;
pub mod mcp_call;
pub mod mcp_init;
pub mod migrate;
pub mod namespace;
pub mod search;
pub mod server;
pub mod snapshot;
pub mod support_bundle;
pub mod util;
pub mod verify;
pub mod wal;

pub use backup::*;
pub use config::*;
pub use crud::*;
pub use data::*;
pub use db::*;
pub use diagnostics::*;
pub use encryption::*;
pub use export_md::*;
pub use fmt::*;
pub use index::*;
pub use mcp_call::*;
pub use mcp_init::*;
pub use migrate::*;
pub use namespace::*;
pub use search::*;
pub use server::*;
pub use snapshot::*;
pub use support_bundle::*;
pub use util::*;
pub use verify::*;
pub use wal::*;

pub use crate::sdk::{
    FIELD_CREATED_AT_MS, FIELD_EXPIRES_AT_MS, FIELD_KEY, FIELD_NAMESPACE, FIELD_PAYLOAD,
    FIELD_UPDATED_AT_MS, FIELD_VERSION,
};
