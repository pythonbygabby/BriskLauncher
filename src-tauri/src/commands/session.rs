//! Tauri command shims for session management (Phase 3).
//!
//! Flow: auth gate → Java 21 runtime → Fabric server jar → online-mode=true
//! → start server → wait for "Done (" → launch Fabric client → Solo/Online.

use serde::Serialize;
use tauri::{Emitter, State};

use crate::core::app_lock;
use crate::core::auth;
use crate::core::fabric;
use crate::core::java_runtime;
use crate::core::server_manager::{self, SessionState};
use crate::AppState;

/// Snapshot of session state sent to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub state: String,
    pub profile: Option<String>,
    pub mode: Option<String>,
    pub running: bool,
}

impl From<&SessionState> for SessionSnapshot {
    fn from(state: &SessionState) -> Self {
        match state {
            SessionState::Idle => Self {
                state: "idle".into(),
                profile: None,
                mode: None,
                running: false,
            },
            SessionState::Starting { profile, mode } => Self {
                state: "starting".into(),
                profile: Some(profile.clone()),
                mode: Some(mode.clone()),
                running: false,
            },
            SessionState::Solo { profile } => Self {
                state: "solo".into(),
                profile: Some(profile.clone()),
                mode: Some("solo".into()),
                running: true,
            },
            SessionState::Online { profile } => Self {
                state: "online".into(),
                profile: Some(profile.clone()),
                mode: Some("online".into()),
                running: true,
            },
            SessionState::Stopping => Self {
                state: "stopping".into(),
                profile: None,
                mode: None,
                running: true,
            },
            SessionState::Crashed { profile, tail: _ } => Self {
                state: "crashed".into(),
                profile: Some(profile.clone()),
                mode: None,
                running: false,
            },
        }
    }
}

/// Get the current session state snapshot.
#[tauri::command]
pub async fn get_session_state(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    let session_state = state.session.state().await;
    let running = state.session.is_running().await;
    let mut snapshot = SessionSnapshot::from(&session_state);
    snapshot.running = running;
    Ok(snapshot)
}

/// Start a session for a profile: "solo" or "online".
/// Requires an ownership-verified Microsoft account (spec §0.3).
#[tauri::command]
pub async fn start_session(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile: String,
    mode: String,
) -> Result<SessionSnapshot, String> {
    // Auth gate: session requires a signed-in, ownership-verified account.
    let account = auth::get_account(&state.auth)
        .await
        .map_err(|e| e.to_string())?;
    if !account.signed_in || !account.ownership_verified {
        return Err(
            "Sign in with Microsoft and verify ownership before starting a session.".into(),
        );
    }

    let mode = match mode.as_str() {
        "solo" | "online" => mode,
        _ => return Err("Session mode must be 'solo' or 'online'.".into()),
    };

    // Refuse to start a second session while one is already running.
    if state.session.is_running().await {
        return Err("A session is already running. Stop it first.".into());
    }

    // Crash recovery: check for stale PIDs from a previous run.
    let stale = app_lock::stale_pids(&state.data_root);
    if !stale.is_empty() {
        return Err(format!(
            "A previous session did not shut down cleanly (PIDs {:?}). Please terminate those processes and try again.",
            stale
        ));
    }

    state
        .session
        .set_state(SessionState::Starting {
            profile: profile.clone(),
            mode: mode.clone(),
        })
        .await;

    let server_dir = server_manager::server_dir_for(&state.data_root, &profile);

    // Step 1: Ensure Java 21 runtime is installed.
    let _java_exe = match java_runtime::ensure_java_21(&state.data_root, &state.http_client).await
    {
        Ok(j) => j,
        Err(e) => {
            let _ = state.session.set_state(SessionState::Idle).await;
            return Err(format!("Java 21 runtime setup failed: {e}"));
        }
    };

    // Step 2: Ensure Fabric server jar is downloaded.
    let _jar_path = match fabric::ensure_fabric_server(
        &state.http_client,
        crate::constants::DEFAULT_MC_VERSION,
        &server_dir,
    )
    .await
    {
        Ok(j) => j,
        Err(e) => {
            let _ = state.session.set_state(SessionState::Idle).await;
            return Err(format!("Fabric server download failed: {e}"));
        }
    };

    // Step 3: Get Minecraft session info for client launch (token, username, UUID).
    let mc_info = auth::minecraft_session_info(&state.auth);

    // Step 4: Create log channel and server manager.
    let (log_tx, mut log_rx) = tokio::sync::mpsc::unbounded_channel();
    let server = state
        .session
        .get_or_create_server(&profile, server_dir, crate::constants::RAM_DEFAULT_GB, log_tx)
        .await;

    // Record server PID placeholder in app lock.
    let _ = app_lock::record_pid(&state.data_root, app_lock::PidKind::Server, 0);

    // Clone what the monitoring task needs.
    let app_clone = app.clone();
    let profile_clone = profile.clone();
    let mode_clone = mode.clone();
    let client_launcher = state.client_launcher.clone();
    let session_clone = state.session.clone();
    let data_root = state.data_root.clone();
    let mc_info = mc_info;

    // Spawn monitoring task: forward logs, detect server ready, launch client.
    tokio::spawn(async move {
        while let Some(line) = log_rx.recv().await {
            let _ = app_clone.emit("session://log", &line);

            if line.contains("ready — host can join") {
                // Server is ready: launch the Fabric client.
                if let Some((access_token, username, uuid)) = mc_info.as_ref() {
                    use crate::core::client_launcher::ClientLaunchParams;
                    let params = ClientLaunchParams {
                        username: username.clone(),
                        uuid: uuid.clone(),
                        access_token: access_token.to_string(),
                        mc_version: crate::constants::DEFAULT_MC_VERSION.to_string(),
                        game_dir: data_root.join("runtimes"),
                        assets_dir: data_root.join("runtimes").join("assets"),
                        asset_index: crate::constants::DEFAULT_MC_VERSION.to_string(),
                        ram_gb: crate::constants::RAM_DEFAULT_GB,
                        classpath: vec![],
                    };
                    let java_exe_path = java_runtime::java_exe_path(&data_root);
                    let _ = client_launcher
                        .launch_client(java_exe_path.as_path(), params)
                        .await;
                }

                let _ = session_clone
                    .set_state(if mode_clone == "solo" {
                        SessionState::Solo {
                            profile: profile_clone.clone(),
                        }
                    } else {
                        SessionState::Online {
                            profile: profile_clone.clone(),
                        }
                    })
                    .await;
            }
        }
    });

    match server.start().await {
        Ok(()) => {
            let snapshot = SessionSnapshot::from(&state.session.state().await);
            Ok(snapshot)
        }
        Err(e) => {
            let _ = state.session.set_state(SessionState::Idle).await;
            Err(e)
        }
    }
}

/// Stop the running session.
#[tauri::command]
pub async fn stop_session(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    state.session.set_state(SessionState::Stopping).await;

    if let Some(server) = state.session.take_server().await {
        match server.stop().await {
            Ok(()) => {
                let _ = app_lock::clear_pid(&state.data_root, app_lock::PidKind::Server);
                state.session.set_state(SessionState::Idle).await;
            }
            Err(e) => {
                state.session.set_state(SessionState::Crashed {
                    profile: "unknown".into(),
                    tail: e.clone(),
                }).await;
                return Err(e);
            }
        }
    } else {
        state.session.set_state(SessionState::Idle).await;
    }

    let snapshot = SessionSnapshot::from(&state.session.state().await);
    Ok(snapshot)
}

/// Send a console command to the running server.
#[tauri::command]
pub async fn send_console_command(
    state: State<'_, AppState>,
    command: String,
) -> Result<(), String> {
    if let Some(server) = state.session.get_server().await {
        server.send_command(&command).await
    } else {
        Err("No server process is running.".into())
    }
}
