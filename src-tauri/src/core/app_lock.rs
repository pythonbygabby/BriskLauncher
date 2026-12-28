//! Crash recovery: `data/app.lock` records PIDs of processes spawned by
//! Brisk Launcher (server, client, tunnel). On startup, if the lockfile
//! exists and any PIDs are still alive, the launcher offers to terminate
//! those stale processes and clears the lock before a new session can start.
//! (spec §4.5)

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The lockfile, stored at `<data_root>/app.lock`.
pub const APP_LOCK_FILE: &str = "app.lock";

/// Serialized lockfile contents.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct AppLock {
    /// PID of the Fabric server process, if running.
    pub server_pid: Option<u32>,
    /// PID of the Fabric client process, if running.
    pub client_pid: Option<u32>,
    /// PID of the playit tunnel process, if running.
    pub tunnel_pid: Option<u32>,
    /// Unix timestamp when the lock was created.
    pub created_at: u64,
}

impl AppLock {
    pub fn path(data_root: &Path) -> PathBuf {
        data_root.join(APP_LOCK_FILE)
    }

    /// Read the lockfile if it exists and is valid JSON.
    pub fn load(data_root: &Path) -> Option<Self> {
        let path = Self::path(data_root);
        let body = fs::read_to_string(&path).ok()?;
        serde_json::from_str(&body).ok()
    }

    /// Write the lockfile to disk.
    pub fn save(&self, data_root: &Path) -> Result<(), String> {
        let path = Self::path(data_root);
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize app lock: {e}"))?;
        fs::write(&path, body + "\n").map_err(|e| format!("{e}"))
    }

    /// Remove the lockfile.
    pub fn clear(data_root: &Path) -> Result<(), String> {
        let path = Self::path(data_root);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("{e}"))?;
        }
        Ok(())
    }

    /// Check whether a PID is alive on this Windows machine.
    ///
    /// We try `OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION`; if it
    /// succeeds the process is alive.
    #[cfg(target_os = "windows")]
    pub fn is_pid_alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        unsafe {
            let handle = windows_sys::Win32::System::Threading::OpenProcess(
                0x1000, // PROCESS_QUERY_LIMITED_INFORMATION
                0,
                pid,
            );
            if handle.is_null() {
                return false;
            }
            let _ = windows_sys::Win32::Foundation::CloseHandle(handle);
            true
        }
    }

    /// Check whether a PID is alive on non-Windows (stub).
    #[cfg(not(target_os = "windows"))]
    pub fn is_pid_alive(_pid: u32) -> bool {
        false
    }

    /// Return the set of PIDs that are still alive.
    pub fn alive_pids(&self) -> Vec<u32> {
        let mut out = Vec::new();
        for pid in [
            self.server_pid,
            self.client_pid,
            self.tunnel_pid,
        ]
        .into_iter()
        .flatten()
        {
            if Self::is_pid_alive(pid) {
                out.push(pid);
            }
        }
        out
    }
}

/// Record a PID in the lockfile, merging with any existing record.
pub fn record_pid(
    data_root: &Path,
    kind: PidKind,
    pid: u32,
) -> Result<(), String> {
    let mut lock = AppLock::load(data_root).unwrap_or_default();
    match kind {
        PidKind::Server => lock.server_pid = Some(pid),
        PidKind::Client => lock.client_pid = Some(pid),
        PidKind::Tunnel => lock.tunnel_pid = Some(pid),
    }
    lock.created_at = now_unix();
    lock.save(data_root)
}

/// Clear a specific PID from the lockfile when a process exits cleanly.
pub fn clear_pid(data_root: &Path, kind: PidKind) -> Result<(), String> {
    let mut lock = AppLock::load(data_root).unwrap_or_default();
    match kind {
        PidKind::Server => lock.server_pid = None,
        PidKind::Client => lock.client_pid = None,
        PidKind::Tunnel => lock.tunnel_pid = None,
    }
    lock.created_at = now_unix();
    lock.save(data_root)
}

/// Check the lockfile on startup and return the set of stale (alive) PIDs.
pub fn stale_pids(data_root: &Path) -> Vec<u32> {
    match AppLock::load(data_root) {
        Some(lock) => lock.alive_pids(),
        None => Vec::new(),
    }
}

/// Clear the entire lockfile.
pub fn clear_lock(data_root: &Path) -> Result<(), String> {
    AppLock::clear(data_root)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Which process a PID belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PidKind {
    Server,
    Client,
    Tunnel,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let path = AppLock::path(tmp.path());
        assert!(!path.exists());

        let lock = AppLock {
            server_pid: Some(1234),
            client_pid: None,
            tunnel_pid: Some(5678),
            created_at: 1_700_000_000,
        };
        lock.save(tmp.path()).unwrap();
        assert!(path.exists());

        let loaded = AppLock::load(tmp.path()).unwrap();
        assert_eq!(loaded.server_pid, Some(1234));
        assert_eq!(loaded.tunnel_pid, Some(5678));
        assert_eq!(loaded.created_at, 1_700_000_000);

        clear_pid(tmp.path(), PidKind::Server).unwrap();
        let loaded = AppLock::load(tmp.path()).unwrap();
        assert_eq!(loaded.server_pid, None);
        assert_eq!(loaded.tunnel_pid, Some(5678));

        clear_lock(tmp.path()).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn pid_zero_is_not_alive() {
        assert!(!AppLock::is_pid_alive(0));
    }

    /// Crash recovery: stale_pids returns only PIDs that are still alive.
    /// PID 0 is never alive, so a lockfile containing only PID 0 yields no
    /// stale PIDs (safe to proceed).
    #[test]
    fn stale_pids_returns_only_alive_pids() {
        let tmp = tempfile::tempdir().unwrap();
        let lock = AppLock {
            server_pid: Some(0),      // never alive
            client_pid: Some(0),      // never alive
            tunnel_pid: Some(0),      // never alive
            created_at: now_unix(),
        };
        lock.save(tmp.path()).unwrap();

        let stale = stale_pids(tmp.path());
        assert!(stale.is_empty());
    }

    /// Crash recovery: clear_lock removes the lockfile so a new session can
    /// start after a previous crash left a stale lock behind.
    #[test]
    fn clear_lock_removes_lockfile() {
        let tmp = tempfile::tempdir().unwrap();
        let lock = AppLock {
            server_pid: Some(1234),
            client_pid: None,
            tunnel_pid: None,
            created_at: now_unix(),
        };
        lock.save(tmp.path()).unwrap();
        assert!(AppLock::path(tmp.path()).exists());

        clear_lock(tmp.path()).unwrap();
        assert!(!AppLock::path(tmp.path()).exists());
    }

    /// Crash recovery: record_pid then clear_pid round-trips correctly.
    #[test]
    fn record_and_clear_pid_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        record_pid(tmp.path(), PidKind::Server, 4242).unwrap();
        let loaded = AppLock::load(tmp.path()).unwrap();
        assert_eq!(loaded.server_pid, Some(4242));

        clear_pid(tmp.path(), PidKind::Server).unwrap();
        let loaded = AppLock::load(tmp.path()).unwrap();
        assert_eq!(loaded.server_pid, None);
    }
}
