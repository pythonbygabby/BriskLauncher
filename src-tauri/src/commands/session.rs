//! Tauri command shims for session management (Phase 3).

use serde::Serialize;
use tauri::{Emitter, State};

use crate::core::auth;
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

/// Start a session for a profile: Solo or Online.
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

    state
        .session
        .set_state(SessionState::Starting {
            profile: profile.clone(),
            mode: mode.clone(),
        })
        .await;

    let server_dir = server_manager::server_dir_for(&state.data_root, &profile);
    // Read RAM from the profile... we don't have profile data here easily.
    // Use default RAM for now; the profile manager has it.
    let ram_gb = crate::constants::RAM_DEFAULT_GB;

    // Refuse to start a second session while one is already running.
    if state.session.is_running().await {
        return Err("A session is already running. Stop it first.".into());
    }

    let (log_tx, mut log_rx) = tokio::sync::mpsc::unbounded_channel();
    let server = state
        .session
        .get_or_create_server(&profile, server_dir, ram_gb, log_tx)
        .await;

    // Forward log lines to Tauri events.
    let app_clone = app.clone();
    tokio::spawn(async move {
        while let Some(line) = log_rx.recv().await {
            let _ = app_clone.emit("session://log", &line);
        }
    });

    match server.start().await {
        Ok(()) => {
            state
                .session
                .set_state(if mode == "solo" {
                    SessionState::Solo { profile }
                } else {
                    SessionState::Online { profile }
                })
                .await;
            let snapshot = SessionSnapshot::from(&state.session.state().await);
            Ok(snapshot)
        }
        Err(e) => {
            state.session.set_state(SessionState::Idle).await;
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
