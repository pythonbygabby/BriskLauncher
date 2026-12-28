//! playit.gg tunnel management (Phase 6).
//!
//! Starts `playit.exe --stdout` as a child process, parses stdout for:
//! - Claim URL (first run — user claims the tunnel at playit.gg)
//! - Public TCP address -> 127.0.0.1:25565 (Java friends)
//! - Public UDP address -> 127.0.0.1:19132 (Bedrock friends)
//!
//! Go Online starts the tunnel without restarting the server.
//! Go Offline stops the tunnel; the server keeps running.

use std::path::PathBuf;
use std::sync::Arc;

use reqwest::Client;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex};
use tokio::time::{sleep, Duration};

use crate::core::app_lock;

/// Name of the bundled tunnel agent executable.
const PLAYIT_EXE: &str = "playit.exe";
/// Subdirectory under `data_root` where the tunnel agent lives.
const TOOLS_SUBDIR: &str = "tools";
/// GitHub release API for locating the Windows playit binary.
const PLAYIT_RELEASE_API: &str =
    "https://api.github.com/repos/playit-gg/playit/releases/latest";

/// Tunnel status returned to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStatus {
    pub running: bool,
    pub java_address: Option<String>,
    pub bedrock_address: Option<String>,
    pub claim_url: Option<String>,
}

/// Manages the playit.gg tunnel child process.
pub struct TunnelManager {
    data_root: PathBuf,
    http_client: Client,
    child: Mutex<Option<Child>>,
    running: Mutex<bool>,
    /// Last parsed status, updated by the stdout reader.
    status: Mutex<TunnelStatus>,
    /// Log lines are forwarded here for the session log.
    log_tx: mpsc::UnboundedSender<String>,
}

impl TunnelManager {
    pub fn new(
        data_root: PathBuf,
        http_client: Client,
        log_tx: mpsc::UnboundedSender<String>,
    ) -> Arc<Self> {
        Arc::new(Self {
            data_root,
            http_client,
            child: Mutex::new(None),
            running: Mutex::new(false),
            status: Mutex::new(TunnelStatus::default()),
            log_tx,
        })
    }

    /// Is the tunnel process currently running?
    pub async fn is_running(&self) -> bool {
        *self.running.lock().await
    }

    /// Last parsed tunnel status.
    pub async fn status(&self) -> TunnelStatus {
        self.status.lock().await.clone()
    }

    /// Path to the bundled playit.exe: `<data_root>/tools/playit.exe`.
    pub fn playit_path(&self) -> PathBuf {
        self.data_root.join(TOOLS_SUBDIR).join(PLAYIT_EXE)
    }

    /// Ensure playit.exe is present, downloading it from GitHub releases if needed.
    pub async fn ensure_playit_exe(&self) -> Result<PathBuf, String> {
        let path = self.playit_path();
        if path.is_file() {
            return Ok(path);
        }

        // Try to discover the Windows binary URL from the latest GitHub release.
        let exe_url = self.discover_playit_url().await?;

        let tool_dir = self.data_root.join(TOOLS_SUBDIR);
        std::fs::create_dir_all(&tool_dir)
            .map_err(|e| format!("Could not create tools directory: {e}"))?;

        let _ = self
            .log_tx
            .send("[tunnel] Downloading playit.gg agent…".to_string());

        let bytes = self
            .http_client
            .get(&exe_url)
            .header("User-Agent", "BriskLauncher/0.1.0")
            .header("Accept", "application/octet-stream")
            .send()
            .await
            .map_err(|e| format!("Failed to reach playit.gg release API: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Failed to read playit download: {e}"))?;

        std::fs::write(&path, &bytes[..])
            .map_err(|e| format!("Failed to write playit.exe: {e}"))?;

        let _ = self
            .log_tx
            .send("[tunnel] playit.gg agent installed.".to_string());
        Ok(path)
    }

    /// Query the GitHub releases API for a Windows amd64 .exe asset.
    async fn discover_playit_url(&self) -> Result<String, String> {
        #[derive(Deserialize)]
        struct ReleaseAsset {
            name: String,
            browser_download_url: String,
        }

        #[derive(Deserialize)]
        struct Release {
            assets: Vec<ReleaseAsset>,
        }

        let release: Release = self
            .http_client
            .get(PLAYIT_RELEASE_API)
            .header("User-Agent", "BriskLauncher/0.1.0")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("Could not reach GitHub API: {e}"))?
            .json()
            .await
            .map_err(|e| format!("GitHub API returned unexpected data: {e}"))?;

        release
            .assets
            .iter()
            .find(|a| {
                a.name.ends_with(".exe")
                    && (a.name.contains("windows") || a.name.contains("win64"))
            })
            .map(|a| a.browser_download_url.clone())
            .ok_or_else(|| {
                "No Windows playit.exe asset found in the latest release.".to_string()
            })
    }

    /// Start the tunnel process. Parses stdout for claim URL and public addresses.
    pub async fn start(self: Arc<Self>) -> Result<(), String> {
        {
            let running = self.running.lock().await;
            if *running {
                return Ok(()); // already running
            }
        }

        let exe_path = self.ensure_playit_exe().await?;

        let mut cmd = Command::new(&exe_path);
        cmd.arg("--stdout")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start playit.exe: {e}"))?;

        let pid = child.id().unwrap_or(0);
        let _ = app_lock::record_pid(&self.data_root, app_lock::PidKind::Tunnel, pid);

        let stdin = child.stdin.take();
        drop(stdin); // we don't send input to playit

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut running = self.running.lock().await;
            *running = true;
        }
        {
            let mut child_guard = self.child.lock().await;
            *child_guard = Some(child);
        }

        let this = Arc::clone(&self);

        // Forward stdout lines and parse addresses / claim URL.
        if let Some(stdout) = stdout {
            let _reader = tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let _ = this.log_tx.send(format!("[tunnel] {trimmed}"));
                    Self::parse_tunnel_line(trimmed, &this.status).await;
                }
                let _ = this
                    .log_tx
                    .send("[tunnel] playit process exited".to_string());
                *this.running.lock().await = false;
            });
        }

        // Forward stderr lines.
        if let Some(stderr) = stderr {
            let this_err = Arc::clone(&self);
            let _reader = tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let _ = this_err
                        .log_tx
                        .send(format!("[tunnel:err] {trimmed}"));
                }
            });
        }

        // Give playit a moment to print its first addresses.
        sleep(Duration::from_secs(2)).await;

        Ok(())
    }

    /// Stop the tunnel process.
    pub async fn stop(self: Arc<Self>) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        let Some(mut child) = child_guard.take() else {
            // Not running; make sure state is clean.
            *self.running.lock().await = false;
            *self.status.lock().await = TunnelStatus::default();
            let _ = app_lock::clear_pid(&self.data_root, app_lock::PidKind::Tunnel);
            return Ok(());
        };
        drop(child_guard);

        let _ = child.start_kill();
        let _ = child.wait().await;

        *self.running.lock().await = false;
        *self.status.lock().await = TunnelStatus::default();
        let _ = app_lock::clear_pid(&self.data_root, app_lock::PidKind::Tunnel);

        let _ = self
            .log_tx
            .send("[tunnel] playit stopped.".to_string());
        Ok(())
    }

    /// Parse a single stdout line from playit for claim URL and public addresses.
    async fn parse_tunnel_line(line: &str, status: &Mutex<TunnelStatus>) {
        let mut s = status.lock().await;

        // Claim URL: https://playit.gg/claim/xxx
        if let Some(url) = extract_claim_url(line) {
            s.claim_url = Some(url);
        }

        // TCP tunnel address: tcp://host:port
        if let Some(addr) = extract_tcp_address(line) {
            s.java_address = Some(addr);
        }

        // UDP tunnel address: udp://host:port
        if let Some(addr) = extract_udp_address(line) {
            s.bedrock_address = Some(addr);
        }
    }
}

/// Extract a playit claim URL from a log line.
///
/// Looks for `https://playit.gg/claim/<token>` anywhere in the line.
fn extract_claim_url(line: &str) -> Option<String> {
    let marker = "https://playit.gg/claim/";
    let idx = line.find(marker)?;
    let start = idx + marker.len();
    let end = line[start..]
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .map(|e| start + e)
        .unwrap_or(line.len());
    Some(line[idx..end].to_string())
}

/// Extract a TCP public address from a log line.
///
/// Looks for `tcp://<host>:<port>` and returns `<host>:<port>`.
fn extract_tcp_address(line: &str) -> Option<String> {
    extract_scheme_address(line, "tcp://")
}

/// Extract a UDP public address from a log line.
///
/// Looks for `udp://<host>:<port>` and returns `<host>:<port>`.
fn extract_udp_address(line: &str) -> Option<String> {
    extract_scheme_address(line, "udp://")
}

/// Shared helper: find `scheme://<host>:<port>` and return `<host>:<port>`.
fn extract_scheme_address(line: &str, scheme: &str) -> Option<String> {
    let idx = line.find(scheme)?;
    let start = idx + scheme.len();
    // The address ends at whitespace, arrow, or end of line.
    let rest = &line[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '-' || c == '>' || c == '"')
        .unwrap_or(rest.len());
    let addr = &rest[..end];
    // Must contain a colon (host:port) to be a real address.
    if addr.contains(':') && !addr.is_empty() {
        Some(addr.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_claim_url_works() {
        let url = extract_claim_url(
            "Opening claim URL: https://playit.gg/claim/abc123def456",
        );
        assert_eq!(url, Some("https://playit.gg/claim/abc123def456".to_string()));
        assert!(extract_claim_url("no url here").is_none());
    }

    #[test]
    fn extract_tcp_address_works() {
        let addr = extract_tcp_address(
            "Tunnel 0: tcp://mycoolname.playit.gg:49152 -> 127.0.0.1:25565",
        );
        assert_eq!(
            addr,
            Some("mycoolname.playit.gg:49152".to_string())
        );
        assert!(extract_tcp_address("no tcp here").is_none());
    }

    #[test]
    fn extract_udp_address_works() {
        let addr = extract_udp_address(
            "Tunnel 1: udp://mycoolname.playit.gg:49153 -> 127.0.0.1:19132",
        );
        assert_eq!(
            addr,
            Some("mycoolname.playit.gg:49153".to_string())
        );
        assert!(extract_udp_address("no udp here").is_none());
    }
}
