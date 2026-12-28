//! Crash-report drain command (P1-1c).
//!
//! Returns every pending crash record written by the panic hook
//! (`crate::logging`) oldest-first and deletes them (take semantics — a
//! report is shown exactly once, on the next start).

use tauri::{AppHandle, Manager};

use crate::error::VantaError;

/// One crash report: the record filename and its full text.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CrashReport {
    pub name: String,
    pub content: String,
}

/// Drain pending crash records. Empty vec = previous session exited cleanly
/// (or the log dir does not exist yet — also clean).
#[tauri::command]
pub fn vanta_crash_take(app: AppHandle) -> Result<Vec<CrashReport>, VantaError> {
    let dir = app
        .path()
        .app_log_dir()
        .map_err(|e| VantaError::Other(format!("crash reports: log dir: {e}")))?;
    Ok(crate::logging::drain_reports_in(&dir)
        .into_iter()
        .map(|(name, content)| CrashReport { name, content })
        .collect())
}
