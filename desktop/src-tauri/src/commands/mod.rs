//! Tauri IPC commands that bridge the frontend to the connection layer (DESK-03+).
//!
//! Commands are thin wrappers over the [`crate::connections`] contract:
//! they accept a `tauri::State<'_, AppState>` and never own business logic.

pub mod audit;
pub mod connection;
pub mod crash;
pub mod data;
pub mod embed;
pub mod jobs;
pub mod memory;
pub mod metrics;
pub mod secrets;
pub mod snapshots;
