//! Tauri command shims for session management (Phase 3).
//!
//! Flow: auth gate → Java 21 runtime → Fabric server jar → online-mode=true
//! → start server → wait for "Done (" → launch Fabric client → Solo/Online.
//! Also manages MCXboxBroadcast bridge linking (Phase 4)
//! and playit.gg tunnel Go Online / Go Offline (Phase 6).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::core::allowlist;
use crate::core::app_lock;
use crate::core::auth;
use crate::core::client_launcher;
use crate::core::crossplay_setup;
use crate::core::fabric;
use crate::core::java_runtime;
use crate::core::profile_manager;
use crate::core::server_manager::{self, SessionState};
use crate::core::tunnel_manager::TunnelStatus;
use crate::AppState;

/// Snapshot of session state sent to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub state: String,
    pub profile: Option<String>,
    pub mode: Option<String>,
    pub running: bool,
    /// Tunnel info (Phase 6).
    pub tunnel: Option<TunnelStatus>,
}

impl From<&SessionState> for SessionSnapshot {
    fn from(state: &SessionState) -> Self {
        match state {
            SessionState::Idle => Self {
                state: "idle".into(),
                profile: None,
                mode: None,
                running: false,
                tunnel: None,
            },
            SessionState::Starting { profile, mode } => Self {
                state: "starting".into(),
                profile: Some(profile.clone()),
                mode: Some(mode.clone()),
                running: false,
                tunnel: None,
            },
            SessionState::Solo { profile } => Self {
                state: "solo".into(),
                profile: Some(profile.clone()),
                mode: Some("solo".into()),
                running: true,
                tunnel: None,
            },
            SessionState::Online { profile } => Self {
                state: "online".into(),
                profile: Some(profile.clone()),
                mode: Some("online".into()),
                running: true,
                tunnel: None,
            },
            SessionState::Stopping => Self {
                state: "stopping".into(),
                profile: None,
                mode: None,
                running: true,
                tunnel: None,
            },
            SessionState::Crashed { profile, tail: _ } => Self {
                state: "crashed".into(),
                profile: Some(profile.clone()),
                mode: None,
                running: false,
                tunnel: None,
            },
        }
    }
}

/// Get the current session state snapshot, including tunnel status.
#[tauri::command]
pub async fn get_session_state(state: State<'_, AppState>) -> Result<SessionSnapshot, String> {
    let session_state = state.session.state().await;
    let running = state.session.is_running().await;
    let mut snapshot = SessionSnapshot::from(&session_state);
    snapshot.running = running;
    snapshot.tunnel = Some(state.tunnel.status().await);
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

    // Enforce the world's allowlist before boot: `white-list`/`enforce-whitelist`
    // live in server.properties, while `online-mode=true` stays untouched.
    let profile_allowlist = allowlist::load_allowlist(&state.data_root, &profile);
    if let Err(e) = allowlist::write_whitelist_properties(&server_dir, profile_allowlist.enabled) {
        let _ = state.session.set_state(SessionState::Idle).await;
        return Err(format!("Could not apply the player allowlist: {e}"));
    }

    // Re-apply cross-play config patches before every boot (idempotent; a
    // no-op until the first boot has generated Geyser/Floodgate configs).
    // Floodgate is pinned to require-link: false so Bedrock players only need
    // Xbox Live + a purchased copy of Minecraft: Bedrock Edition — no Java
    // account.
    let _ = crossplay_setup::prepare_crossplay_configs(&server_dir);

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
    // Use the profile's own RAM allocation (not the default).
    let profile_data = profile_manager::get_profile(&state.data_root, &profile)
        .map_err(|e| e.to_string())?;
    let ram_gb = profile_data.ram_gb;

    let (log_tx, mut log_rx) = tokio::sync::mpsc::unbounded_channel();
    let server_dir_for_task = server_dir.clone();
    let server = state
        .session
        .get_or_create_server(&profile, server_dir, ram_gb, log_tx.clone())
        .await;
    let server_for_task = server.clone();

    // Record the real server PID in the app lock for crash recovery.
    let server_pid = match server.start().await {
        Ok(pid) => pid,
        Err(e) => {
            let _ = state.session.set_state(SessionState::Idle).await;
            return Err(e);
        }
    };
    let _ = app_lock::record_pid(&state.data_root, app_lock::PidKind::Server, server_pid);

    // Clone what the monitoring task needs.
    let app_clone = app.clone();
    let profile_clone = profile.clone();
    let mode_clone = mode.clone();
    let client_launcher = state.client_launcher.clone();
    let session_clone = state.session.clone();
    let tunnel_clone = state.tunnel.clone();
    let data_root = state.data_root.clone();
    let http_client = state.http_client.clone();
    let mc_info = mc_info;
    let profile_allowlist = profile_allowlist;
    let ram_gb_for_client = ram_gb;

    // Spawn monitoring task: forward logs, detect server ready, launch client.
    tokio::spawn(async move {
        while let Some(line) = log_rx.recv().await {
            let _ = app_clone.emit("session://log", &line);

            if line.contains("ready — host can join") {
                // Replay the allowlist before the host client connects: remove
                // entries that were taken off the list, then add approved Java
                // players (`whitelist add`) and Bedrock players through
                // Floodgate (`fwhitelist add`, Xbox Live auth). The host is
                // always allowed.
                let host_username = mc_info.as_ref().map(|(_, username, _)| username.clone());
                if profile_allowlist.enabled {
                    let existing = std::fs::read_to_string(
                        server_dir_for_task.join("whitelist.json"),
                    )
                    .unwrap_or_default();
                    for cmd in allowlist::stale_whitelist_commands(
                        &existing,
                        &profile_allowlist,
                        host_username.as_deref(),
                    ) {
                        let _ = server_for_task.send_command(&cmd).await;
                    }
                    for cmd in allowlist::session_whitelist_commands(
                        &profile_allowlist,
                        host_username.as_deref(),
                    ) {
                        let _ = server_for_task.send_command(&cmd).await;
                    }
                }

                // Server is ready: launch the Fabric client.
                if let Some((access_token, username, uuid)) = mc_info.as_ref() {
                    // Build the real client classpath (downloads any missing
                    // libraries) before launching the host client.
                    let version_json = client_launcher::fetch_version_json(
                        &http_client,
                        crate::constants::DEFAULT_MC_VERSION,
                    )
                    .await;
                    let natives_dir = data_root.join("runtimes").join("natives");
                    let classpath = match version_json {
                        Ok(vj) => client_launcher::build_client_classpath(
                            &http_client,
                            &vj,
                            &data_root.join("runtimes"),
                            &natives_dir,
                        )
                        .await,
                        Err(e) => Err(e),
                    };
                    let classpath = match classpath {
                        Ok(c) => c,
                        Err(e) => {
                            let _ = app_clone.emit(
                                "session://log",
                                &format!("[brisk] client classpath build failed: {e}"),
                            );
                            vec![]
                        }
                    };

                    use crate::core::client_launcher::ClientLaunchParams;
                    let params = ClientLaunchParams {
                        username: username.clone(),
                        uuid: uuid.clone(),
                        access_token: access_token.to_string(),
                        mc_version: crate::constants::DEFAULT_MC_VERSION.to_string(),
                        game_dir: data_root.join("runtimes"),
                        assets_dir: data_root.join("runtimes").join("assets"),
                        asset_index: crate::constants::DEFAULT_MC_VERSION.to_string(),
                        ram_gb: ram_gb_for_client,
                        classpath,
                    };
                    let java_exe_path = java_runtime::java_exe_path(&data_root);
                    let _ = client_launcher
                        .launch_client(java_exe_path.as_path(), params, Some(log_tx.clone()))
                        .await;
                }

                // Phase 6: start the tunnel for Online mode after the server
                // is ready (it forwards to localhost:25565 / localhost:19132).
                if mode_clone == "online" {
                    if let Err(e) = tunnel_clone.clone().start().await {
                        let _ = app_clone.emit(
                            "session://log",
                            &format!("[tunnel] failed to start: {e}"),
                        );
                    } else {
                        let _ = app_clone.emit(
                            "session://log",
                            "[tunnel] playit.gg tunnel started — parsing public addresses…",
                        );
                    }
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

    let mut snapshot = SessionSnapshot::from(&state.session.state().await);
    snapshot.tunnel = Some(state.tunnel.status().await);
    Ok(snapshot)
}

/// Stop the running session and any active tunnel.
#[tauri::command]
pub async fn stop_session(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionSnapshot, String> {
    state.session.set_state(SessionState::Stopping).await;

    // Stop the tunnel if it's running (Go Offline on session stop).
    let _ = state.tunnel.clone().stop().await;
    emit_tunnel_status(&app, &state).await;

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

    emit_tunnel_status(&app, &state).await;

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

/// Emit a `tunnel://status` event with the current tunnel status.
async fn emit_tunnel_status(app: &tauri::AppHandle, state: &AppState) {
    let _ = app.emit("tunnel://status", &state.tunnel.status().await);
}

/// Start the playit.gg tunnel for an already-running session (Go Online).
/// Requires a signed-in, ownership-verified account and a running session.
#[tauri::command]
pub async fn go_online(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionSnapshot, String> {
    // Auth gate: Go Online requires a signed-in, ownership-verified account.
    let account = auth::get_account(&state.auth)
        .await
        .map_err(|e| e.to_string())?;
    if !account.signed_in || !account.ownership_verified {
        return Err(
            "Sign in with Microsoft and verify ownership before going online.".into(),
        );
    }

    let state_ = state.session.state().await;
    if !matches!(state_, SessionState::Solo { .. } | SessionState::Online { .. }) {
        return Err("No session is running. Start a world first.".into());
    }

    state.tunnel.clone().start().await?;

    // Switch to Online mode now that the tunnel is active.
    let profile = match &state_ {
        SessionState::Solo { profile } => profile.clone(),
        SessionState::Online { profile } => profile.clone(),
        _ => return Err("Unexpected session state.".into()),
    };
    state
        .session
        .set_state(SessionState::Online { profile })
        .await;

    emit_tunnel_status(&app, &state).await;

    let mut snapshot = SessionSnapshot::from(&state.session.state().await);
    snapshot.tunnel = Some(state.tunnel.status().await);
    Ok(snapshot)
}

/// Stop the playit.gg tunnel and return to Solo mode (Go Offline).
/// The server and host client keep running.
#[tauri::command]
pub async fn go_offline(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionSnapshot, String> {
    let state_ = state.session.state().await;
    if !matches!(state_, SessionState::Online { .. }) {
        return Err("No online session to go offline from.".into());
    }

    state.tunnel.clone().stop().await?;

    let profile = match &state_ {
        SessionState::Online { profile } => profile.clone(),
        _ => return Err("Unexpected session state.".into()),
    };
    state
        .session
        .set_state(SessionState::Solo { profile })
        .await;

    emit_tunnel_status(&app, &state).await;

    let mut snapshot = SessionSnapshot::from(&state.session.state().await);
    snapshot.tunnel = Some(state.tunnel.status().await);
    Ok(snapshot)
}

/// Get the current playit.gg tunnel status.
#[tauri::command]
pub async fn get_tunnel_status(state: State<'_, AppState>) -> Result<TunnelStatus, String> {
    Ok(state.tunnel.status().await)
}

/// Get the MCXboxBroadcast bridge link status.
#[tauri::command]
pub async fn get_bridge_status(state: State<'_, AppState>) -> Result<crate::core::crossplay_setup::BridgeLinkStatus, String> {
    Ok(crate::core::crossplay_setup::load_bridge_status(&state.data_root))
}

/// Start MCXboxBroadcast device-code linking flow.
/// Opens Microsoft's device-login page and returns the user code to display.
#[tauri::command]
pub async fn link_bridge(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::core::crossplay_setup::BridgeLinkStatus, String> {
    // Check if already linked
    let existing = crate::core::crossplay_setup::load_bridge_status(&state.data_root);
    if existing.linked {
        return Ok(existing);
    }

    let client_id = crate::constants::MS_CLIENT_ID.trim();
    if client_id == "REPLACE_WITH_BRISK_ENTRA_CLIENT_ID" || client_id.is_empty() {
        return Err("Microsoft sign-in is not configured. Set MS_CLIENT_ID in src-tauri/src/constants.rs.".into());
    }

    // Start device-code flow with Microsoft
    let response = state.http_client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!("client_id={}&scope=XboxLive.signin%20offline_access", client_id))
        .send()
        .await
        .map_err(|e| format!("Could not start device-code flow: {e}"))?;

    if !response.status().is_success() {
        return Err("Microsoft rejected the device-code request. Please try again.".into());
    }

    #[derive(Deserialize)]
    struct DeviceCodeResponse {
        user_code: String,
        device_code: String,
        verification_uri: String,
        expires_in: u64,
        interval: u64,
    }

    let device: DeviceCodeResponse = response.json().await.map_err(|e| format!("{e}"))?;

    let expires_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() + device.expires_in)
        .unwrap_or(0);

    let status = crate::core::crossplay_setup::BridgeLinkStatus {
        linked: false,
        device_code: Some(device.device_code.clone()),
        user_code: Some(device.user_code.clone()),
        verification_uri: Some(device.verification_uri.clone()),
        expires_at: Some(expires_at),
    };

    // Save pending status
    crate::core::crossplay_setup::save_bridge_status(&state.data_root, &status)?;

    // Open the verification page in the system browser
    let _ = app.opener().open_url(device.verification_uri.as_str(), None::<&str>);

    // Poll for token completion in background
    let app_clone = app.clone();
    let data_root = state.data_root.clone();
    let http_client = state.http_client.clone();
    let device_code = device.device_code;
    let expires_in = device.expires_in;
    let interval = device.interval;

    tokio::spawn(async move {
        let start = SystemTime::now();
        let deadline = start + Duration::from_secs(expires_in);
        let mut wait_interval = Duration::from_secs(interval);

        loop {
            if SystemTime::now() > deadline {
                let _ = app_clone.emit("bridge://status", &serde_json::json!({ "linked": false, "error": "expired" }));
                break;
            }

            tokio::time::sleep(wait_interval).await;

            let token_response = http_client
                .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body(format!(
                    "client_id={}&grant_type=urn:ietf:params:oauth:grant-type:device_code&device_code={}",
                    client_id,
                    device_code
                ))
                .send()
                .await;

            match token_response {
                Ok(resp) if resp.status().is_success() => {
                    // Token received - bridge is linked
                    let linked_status = crate::core::crossplay_setup::BridgeLinkStatus {
                        linked: true,
                        device_code: None,
                        user_code: None,
                        verification_uri: None,
                        expires_at: None,
                    };
                    let _ = crate::core::crossplay_setup::save_bridge_status(&data_root, &linked_status);
                    let _ = app_clone.emit("bridge://status", &serde_json::json!({ "linked": true }));
                    break;
                }
                Ok(resp) => {
                    // Check for authorization_pending
                    let body: serde_json::Value = resp.json().await.unwrap_or_default();
                    let error = body.get("error").and_then(|v| v.as_str()).unwrap_or("");
                    if error == "authorization_pending" {
                        continue; // User hasn't completed yet
                    } else if error == "slow_down" {
                        wait_interval = Duration::from_secs(wait_interval.as_secs() + 5);
                        continue;
                    } else {
                        // User declined or error
                        let _ = crate::core::crossplay_setup::clear_bridge_status(&data_root);
                        let _ = app_clone.emit("bridge://status", &serde_json::json!({ "linked": false }));
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    Ok(status)
}

/// Unlink MCXboxBroadcast bridge (clear stored link status).
#[tauri::command]
pub async fn unlink_bridge(state: State<'_, AppState>) -> Result<(), String> {
    crate::core::crossplay_setup::clear_bridge_status(&state.data_root)
}
