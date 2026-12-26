//! Storage lock management with PID liveness probing and auto-recovery.
//!
//! Replaces uninformative empty lock files with structured JSON metadata:
//! - `pid`: Operating system process ID holding the lock.
//! - `timestamp_ms`: Unix timestamp in milliseconds when the lock was acquired.
//! - `process_name`: Name of the executable holding the lock.
//! - `hostname`: Machine hostname.
//!
//! When lock acquisition fails or during diagnostics, `is_process_alive(pid)`
//! determines if the holder is still active in the kernel process table:
//! - Windows: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)`.
//! - Unix: `libc::kill(pid as i32, 0)`.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Structured lock metadata written to `.vanta.lock`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockMetadata {
    /// Process ID of the process holding the lock.
    pub pid: u32,
    /// Unix timestamp in milliseconds when the lock was acquired.
    pub timestamp_ms: u64,
    /// Executable name of the process.
    pub process_name: String,
    /// Hostname where the process was spawned.
    pub hostname: String,
}

impl LockMetadata {
    /// Generate current process lock metadata.
    pub fn current() -> Self {
        let pid = std::process::id();
        let timestamp_ms = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let process_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| "vantadb".to_string());
        let hostname = std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .unwrap_or_else(|_| "localhost".to_string());

        Self {
            pid,
            timestamp_ms,
            process_name,
            hostname,
        }
    }
}

/// Maximum bytes read from `.vanta.lock` metadata before rejecting it.
///
/// Legitimate `LockMetadata` JSON is a few hundred bytes; reading via
/// `take(MAX_LOCK_METADATA_BYTES + 1)` bounds heap allocation against a
/// corrupt or attacker-replaced lock file without truncating valid input.
pub(crate) const MAX_LOCK_METADATA_BYTES: u64 = 64 * 1024;

/// Convert a `u32` PID to a positive `i32` suitable for POSIX `kill(2)`.
///
/// Rejects `0` and values above `i32::MAX`, which would otherwise wrap to a
/// negative value and target a process group (or all processes for `-1`).
#[cfg(any(all(unix, not(target_arch = "wasm32")), test))]
fn checked_posix_pid(pid: u32) -> Option<i32> {
    if pid == 0 {
        return None;
    }
    i32::try_from(pid).ok()
}

/// Check if a process with the given PID is currently alive on the host system.
pub fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }

    #[cfg(target_arch = "wasm32")]
    {
        true
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        // SAFETY: OpenProcess called with limited query permissions.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) };
        if handle.is_null() {
            return false;
        }

        let mut exit_code: u32 = 0;
        // SAFETY: `handle` is the non-null handle opened above with
        // `PROCESS_QUERY_LIMITED_INFORMATION` (the access right this call needs),
        // and `exit_code` is a valid stack `u32` out-parameter.
        let success = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
        // SAFETY: `handle` is owned by this branch, non-null, and closed exactly
        // once on every path.
        unsafe { CloseHandle(handle) };

        if success != 0 {
            // 259 is STILL_ACTIVE
            exit_code == 259
        } else {
            false
        }
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        let Some(raw_pid) = checked_posix_pid(pid) else {
            return false;
        };
        // Signal 0 checks process existence without delivering a signal.
        // SAFETY: `kill(pid, 0)` only probes the process table (signal 0 is never
        // delivered); `raw_pid` is guaranteed positive (`1..=i32::MAX`) so it
        // never targets a process group or all processes; `kill` dereferences no
        // pointer. `EPERM` below means the process exists but belongs to another
        // user.
        let res = unsafe { libc::kill(raw_pid as libc::pid_t, 0) };
        if res == 0 {
            true
        } else {
            let err = std::io::Error::last_os_error();
            // If EPERM, process exists but is owned by another user.
            err.raw_os_error() == Some(libc::EPERM)
        }
    }
}

/// Read and parse `LockMetadata` from a `.vanta.lock` file path.
///
/// Returns `None` if the file exceeds [`MAX_LOCK_METADATA_BYTES`], cannot be
/// read, or does not contain valid `LockMetadata` JSON.
pub fn read_lock_metadata(path: &Path) -> Option<LockMetadata> {
    let file = File::open(path).ok()?;
    read_lock_metadata_from_reader(file)
}

fn read_lock_metadata_from_reader<R: Read>(reader: R) -> Option<LockMetadata> {
    let mut buf = Vec::new();
    reader
        .take(MAX_LOCK_METADATA_BYTES + 1)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() as u64 > MAX_LOCK_METADATA_BYTES {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}

/// Write `LockMetadata` to an open lock file.
pub fn write_lock_metadata(file: &File, meta: &LockMetadata) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(meta)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    file.set_len(0)?;
    let mut writer = file;
    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(json.as_bytes())?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_current_process_is_alive() {
        let current_pid = std::process::id();
        assert!(is_process_alive(current_pid));
    }

    #[test]
    fn test_dead_process_is_not_alive() {
        // PID 0 is never a valid user process.
        assert!(!is_process_alive(0));
        // High unlikely PID (reserved or dead)
        assert!(!is_process_alive(4_194_300));
    }

    #[test]
    fn test_lock_metadata_roundtrip() {
        let temp = tempfile::NamedTempFile::new().expect("temp file");
        let path = temp.path();

        let file = File::options()
            .read(true)
            .write(true)
            .open(path)
            .expect("open temp file");

        let meta = LockMetadata::current();
        write_lock_metadata(&file, &meta).expect("write lock metadata");

        let read_meta = read_lock_metadata(path).expect("read metadata");
        assert_eq!(read_meta.pid, meta.pid);
        assert_eq!(read_meta.process_name, meta.process_name);
    }

    #[test]
    fn test_read_lock_metadata_rejects_oversized_file() {
        let temp = tempfile::NamedTempFile::new().expect("temp file");
        let path = temp.path();

        let base = LockMetadata {
            pid: 1,
            timestamp_ms: 0,
            process_name: String::new(),
            hostname: "localhost".to_string(),
        };
        let empty_len = serde_json::to_vec(&base).expect("serialize base").len() as u64;
        let pad_len = (MAX_LOCK_METADATA_BYTES - empty_len + 1) as usize;
        let oversized = LockMetadata {
            process_name: "a".repeat(pad_len),
            ..base
        };
        let json = serde_json::to_vec(&oversized).expect("serialize oversized");
        assert!(json.len() as u64 > MAX_LOCK_METADATA_BYTES);
        std::fs::write(path, &json).expect("write oversized lock");

        assert!(
            read_lock_metadata(path).is_none(),
            "lock metadata larger than MAX_LOCK_METADATA_BYTES must be rejected"
        );
    }

    #[test]
    fn test_read_lock_metadata_accepts_exact_cap_and_rejects_invalid_json() {
        let temp = tempfile::NamedTempFile::new().expect("temp file");
        let path = temp.path();

        let base = LockMetadata {
            pid: 42,
            timestamp_ms: 100,
            process_name: String::new(),
            hostname: "localhost".to_string(),
        };
        let empty_len = serde_json::to_vec(&base).expect("serialize base").len() as u64;
        let pad_len = (MAX_LOCK_METADATA_BYTES - empty_len) as usize;
        let at_cap = LockMetadata {
            process_name: "b".repeat(pad_len),
            ..base
        };
        let json = serde_json::to_vec(&at_cap).expect("serialize exact cap");
        assert_eq!(json.len() as u64, MAX_LOCK_METADATA_BYTES);
        std::fs::write(path, &json).expect("write cap lock");

        let parsed = read_lock_metadata(path).expect("exact cap must succeed");
        assert_eq!(parsed.pid, 42);

        std::fs::write(path, b"{\"pid\": 42").expect("write truncated json");
        assert!(read_lock_metadata(path).is_none());
    }

    #[test]
    fn test_checked_posix_pid_rejects_zero_and_i32_overflow() {
        assert_eq!(checked_posix_pid(0), None);
        assert_eq!(checked_posix_pid(i32::MAX as u32 + 1), None);
        assert_eq!(checked_posix_pid(u32::MAX), None);
        assert_eq!(checked_posix_pid(1), Some(1));
        assert_eq!(checked_posix_pid(i32::MAX as u32), Some(i32::MAX));
    }
}
