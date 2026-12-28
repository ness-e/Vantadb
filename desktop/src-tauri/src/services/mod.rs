//! Job services (P2-4): registry + progress plumbing for long operations.
//!
//! Every `expensive`/`destructive` IPC command returns a [`JobId`]
//! immediately and does its work on a spawned task; the frontend polls
//! `vanta_job_get` (and listens to `job://progress` once the P3 shell
//! subscribes). Nothing here touches Tauri — the registry is pure
//! multi-threaded state, unit-tested without an app handle.

pub mod jobs;
