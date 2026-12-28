//! Fabric server process management (spec §5.1).
//!
//! Spawns `java -Xms<RAM>G -Xmx<RAM>G -jar fabric-server-launch.jar nogui`
//! inside `<profile>/server/`, forwards every stdout/stderr line as a
//! `session://log` event, accepts `send_console_command` to write to stdin,
//! and always forces `online-mode=true` before boot (spec §0.3, §5.3).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, ChildStderr};
use std::sync::Mutex as StdMutex;
use tokio::sync::{mpsc, Mutex};

use crate::core::auth::{self, redact_log};

/* -------------------------------------------------------------------------- */
/*  Server process                                                            */
/* -------------------------------------------------------------------------- */

/// A running Fabric server process plus its stdin handle for console commands.
/// All fields are behind `Mutex` so the struct can be shared via `Arc`.
pub struct ServerManager {
    profile_name: String,
    server_dir: PathBuf,
    ram_gb: u8,
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    running: Mutex<bool>,
    /// Log lines are pushed here for the session task / UI to consume.
    log_tx: mpsc::UnboundedSender<String>,
}

impl ServerManager {
    pub fn new(
        profile_name: String,
        server_dir: PathBuf,
        ram_gb: u8,
        log_tx: mpsc::UnboundedSender<String>,
    ) -> Arc<Self> {
        Arc::new(Self {
            profile_name,
            server_dir,
            ram_gb,
            child: Mutex::new(None),
            stdin: Mutex::new(None),
            running: Mutex::new(false),
            log_tx,
        })
    }

    /// Force `online-mode=true` in `server.properties` before every boot.
    fn enforce_server_properties(&self) -> Result<(), String> {
        let properties_path = self.server_dir.join("server.properties");
        auth::write_online_mode(&properties_path)
            .map_err(|e| format!("Could not enforce online-mode=true: {e}"))
    }

    /// Start the Fabric server process. Returns the child PID on success.
    pub async fn start(&self) -> Result<u32, String> {
        self.enforce_server_properties()?;

        let mut child_guard = self.child.lock().await;
        if child_guard.is_some() {
            return Err("A server process is already running for this profile.".into());
        }

        let jar = self.server_dir.join("fabric-server-launch.jar");
        if !jar.is_file() {
            return Err(
                "fabric-server-launch.jar not found. Install Fabric for this profile first."
                    .into(),
            );
        }

        let mut cmd = tokio::process::Command::new("java");
        cmd.current_dir(&self.server_dir)
            .arg(format!("-Xms{}G", self.ram_gb))
            .arg(format!("-Xmx{}G", self.ram_gb))
            .arg("-jar")
            .arg("fabric-server-launch.jar")
            .arg("nogui")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "Failed to start Fabric server: {e} (is Java 21 installed?)"
            )
        })?;

        let pid = child.id().unwrap_or(0);

        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        // Store stdin so console commands can be written later.
        *self.stdin.lock().await = stdin;

        {
            let mut running = self.running.lock().await;
            *running = true;
        }
        *child_guard = Some(child);

        let profile = self.profile_name.clone();
        let log_tx = self.log_tx.clone();
        Self::spawn_stdout_reader(stdout, log_tx.clone(), profile.clone());
        Self::spawn_stderr_reader(stderr, log_tx.clone(), profile);

        let _ = self
            .log_tx
            .send(format!("[server] Fabric server booting for \"{}\"", self.profile_name));
        Ok(pid)
    }

    fn spawn_stdout_reader(
        stdout: Option<ChildStdout>,
        log_tx: mpsc::UnboundedSender<String>,
        profile: String,
    ) {
        let Some(stdout) = stdout else {
            let _ = log_tx.send(format!("[server:{profile}] no stdout pipe"));
            return;
        };
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let safe = redact_log(trimmed, &[]);
                let _ = log_tx.send(format!("[server:{profile}] {safe}"));
                if safe.contains("Done (") {
                    let _ = log_tx.send(format!(
                        "[server:{profile}] ready — host can join"
                    ));
                }
            }
            let _ = log_tx.send(format!(
                "[server:{profile}] process exited"
            ));
        });
    }

    fn spawn_stderr_reader(
        stderr: Option<ChildStderr>,
        log_tx: mpsc::UnboundedSender<String>,
        profile: String,
    ) {
        let Some(stderr) = stderr else {
            return;
        };
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let safe = redact_log(trimmed, &[]);
                let _ = log_tx.send(format!("[server:{profile}] ERR {safe}"));
            }
        });
    }

    /// Send a command to the server's stdin (e.g. `stop`, `say hello`).
    pub async fn send_command(&self, command: &str) -> Result<(), String> {
        let mut stdin = self.stdin.lock().await;
        let Some(mut stdin) = stdin.take() else {
            return Err("Server stdin is not available.".into());
        };
        stdin
            .write_all(format!("{command}\n").as_bytes())
            .await
            .map_err(|e| format!("Failed to send command to server: {e}"))?;
        stdin.flush().await.map_err(|e| format!("{e}"))?;
        // Put stdin back
        *self.stdin.lock().await = Some(stdin);
        let _ = self
            .log_tx
            .send(format!("[console] > {command}"));
        Ok(())
    }

    /// Stop the server by sending `stop` to stdin, then waiting for exit.
    pub async fn stop(&self) -> Result<(), String> {
        let _ = self.send_command("stop").await;

        let mut child_guard = self.child.lock().await;
        let Some(mut child) = child_guard.take() else {
            return Ok(());
        };
        drop(child_guard);

        {
            let mut running = self.running.lock().await;
            *running = false;
        }

        let wait_result = tokio::time::timeout(Duration::from_secs(30), child.wait()).await;

        match wait_result {
            Ok(Ok(status)) => {
                let _ = self.log_tx.send(format!(
                    "[server:{}] stopped with status {}",
                    self.profile_name, status
                ));
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = self.log_tx.send(format!(
                    "[server:{}] error waiting for exit: {e}",
                    self.profile_name
                ));
                Err(format!("Server exit error: {e}"))
            }
            Err(_) => {
                let _ = child.start_kill();
                let _ = self.log_tx.send(format!(
                    "[server:{}] killed after stop timeout",
                    self.profile_name
                ));
                Err("Server did not stop in time and was terminated.".into())
            }
        }
    }

    /// Kill the process immediately (crash recovery / teardown).
    pub async fn kill(&self) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        let Some(mut child) = child_guard.take() else {
            return Ok(());
        };
        drop(child_guard);

        {
            let mut running = self.running.lock().await;
            *running = false;
        }

        let _ = child.start_kill();
        let _ = child.wait().await;
        let _ = self.log_tx.send(format!(
            "[server:{}] terminated",
            self.profile_name
        ));
        Ok(())
    }

    /// Is a server process currently running?
    pub async fn is_running(&self) -> bool {
        self.child.lock().await.is_some()
    }
}

/* -------------------------------------------------------------------------- */
/*  Session state machine                                                     */
/* -------------------------------------------------------------------------- */

/// Session lifecycle states (spec §4.3, §4.4).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SessionState {
    #[default]
    Idle,
    Starting { profile: String, mode: String },
    Solo { profile: String },
    Online { profile: String },
    Stopping,
    Crashed { profile: String, tail: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    StateChanged(SessionState),
    LogLine(String),
}

/// Managed session state shared between Tauri commands and the session task.
pub struct SessionManager {
    state: Mutex<SessionState>,
    server: Mutex<Option<Arc<ServerManager>>>,
    event_tx: mpsc::UnboundedSender<SessionEvent>,
    /// `std::sync::Mutex` because the receiver is taken once at startup,
    /// never across an `.await` point.
    _event_rx: StdMutex<Option<mpsc::UnboundedReceiver<SessionEvent>>>,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    pub fn new() -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        Self {
            state: Mutex::new(SessionState::Idle),
            server: Mutex::new(None),
            event_tx,
            _event_rx: StdMutex::new(Some(event_rx)),
        }
    }

    /// Take the event receiver for the session task loop.
    pub fn take_event_rx(&self) -> mpsc::UnboundedReceiver<SessionEvent> {
        self._event_rx
            .lock()
            .unwrap()
            .take()
            .expect("event receiver already taken")
    }

    pub fn emit(&self, event: SessionEvent) {
        let _ = self.event_tx.send(event);
    }

    pub async fn state(&self) -> SessionState {
        self.state.lock().await.clone()
    }

    pub async fn set_state(&self, state: SessionState) {
        let mut guard = self.state.lock().await;
        *guard = state.clone();
        drop(guard);
        self.emit(SessionEvent::StateChanged(state));
    }

    /// Get or create the server manager for a profile.
    pub async fn get_or_create_server(
        &self,
        profile_name: &str,
        server_dir: PathBuf,
        ram_gb: u8,
        log_tx: mpsc::UnboundedSender<String>,
    ) -> Arc<ServerManager> {
        // If an existing server handle exists, reuse it (caller is responsible
        // for not starting a second session while one is running).
        if let Some(existing) = self.server.lock().await.as_ref() {
            return Arc::clone(existing);
        }
        let new_server = ServerManager::new(
            profile_name.to_string(),
            server_dir,
            ram_gb,
            log_tx,
        );
        *self.server.lock().await = Some(Arc::clone(&new_server));
        new_server
    }

    /// Get a clone of the current server manager Arc (non-destructive).
    pub async fn get_server(&self) -> Option<Arc<ServerManager>> {
        self.server.lock().await.clone()
    }

    /// Take the current server manager (for stop / teardown).
    pub async fn take_server(&self) -> Option<Arc<ServerManager>> {
        self.server.lock().await.take()
    }

    /// Is a server process currently running?
    pub async fn is_running(&self) -> bool {
        match self.server.lock().await.as_ref() {
            Some(srv) => srv.is_running().await,
            None => false,
        }
    }
}

/* -------------------------------------------------------------------------- */
/*  Profile directory resolution                                              */
/* -------------------------------------------------------------------------- */

/// Resolve `<data_root>/profiles/<name>/server`.
pub fn server_dir_for(data_root: &Path, profile_name: &str) -> PathBuf {
    data_root.join("profiles").join(profile_name).join("server")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn session_state_defaults_to_idle() {
        let state = SessionState::default();
        assert!(matches!(state, SessionState::Idle));
    }

    #[test]
    fn server_dir_for_uses_profiles_subfolder() {
        let dir = server_dir_for(Path::new("/data"), "My World");
        assert_eq!(
            dir,
            PathBuf::from("/data/profiles/My World/server")
        );
    }

    #[test]
    fn redact_log_strips_server_tokens() {
        let line = "java -Xmx4G -Xms4G -jar fabric-server-launch.jar nogui --accessToken eyJhbGci";
        let cleaned = redact_log(line, &[]);
        assert!(!cleaned.contains("eyJhbGci"));
        assert!(cleaned.contains("--accessToken [redacted]"));
    }

    #[tokio::test]
    async fn session_manager_starts_idle() {
        let mgr = SessionManager::new();
        let state = mgr.state().await;
        assert!(matches!(state, SessionState::Idle));
        assert!(!mgr.is_running().await);
    }
}
