//! Brisk Launcher library crate: Tauri wiring, managed state, and command
//! registration. Business logic lives in `core::*` so it can be tested
//! without a window (`cargo test`).

pub mod commands;
pub mod constants;
pub mod core;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Emitter, Manager};

/// State shared across Tauri commands.
pub struct AppState {
    /// Root folder holding `profiles/`, `runtimes/`, `tools/` (spec §3).
    pub data_root: PathBuf,
    /// In-memory account session + Windows Credential Manager refresh token.
    pub auth: core::auth::AuthState,
    /// Session state machine + server process handle (Phase 3).
    pub session: Arc<core::server_manager::SessionManager>,
    /// Fabric client launcher for host auto-join (Phase 3).
    pub client_launcher: Arc<core::client_launcher::ClientLauncher>,
    /// playit.gg tunnel process manager (Phase 6).
    pub tunnel: Arc<core::tunnel_manager::TunnelManager>,
    /// HTTP client for downloads (Java runtime, Fabric server jar, version JSON).
    pub http_client: reqwest::Client,
}

/// Decide where the portable `data/` folder lives.
///
/// 1. `BRISK_DATA_DIR` env var if set (handy for tests/CI).
/// 2. In debug builds, the repository's own `data/` folder so `tauri dev`
///    matches the documented layout and `.gitignore`.
/// 3. Release builds: `data/` next to the executable (portable app).
pub fn resolve_data_root() -> PathBuf {
    if let Ok(dir) = std::env::var("BRISK_DATA_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(debug_assertions)]
    {
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors() {
                if ancestor.join("src-tauri").is_dir() && ancestor.join("package.json").is_file() {
                    return ancestor.join("data");
                }
            }
        }
    }

    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("data")))
        .unwrap_or_else(|| PathBuf::from("data"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_root = resolve_data_root();
    let _ = std::fs::create_dir_all(data_root.join(core::profile_manager::PROFILES_DIR));

    let http_client = reqwest::Client::builder()
        .user_agent("BriskLauncher/0.1.0")
        .timeout(std::time::Duration::from_secs(60))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .expect("Failed to create HTTP client");

    // Log channel for tunnel output, forwarded to session://log events.
    let (tunnel_log_tx, tunnel_log_rx) =
        tokio::sync::mpsc::unbounded_channel::<String>();

    let tunnel = core::tunnel_manager::TunnelManager::new(
        data_root.clone(),
        http_client.clone(),
        tunnel_log_tx,
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            data_root,
            auth: core::auth::AuthState::new(),
            session: Arc::new(core::server_manager::SessionManager::new()),
            client_launcher: core::client_launcher::ClientLauncher::new(),
            tunnel: Arc::clone(&tunnel),
            http_client,
        })
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let mut event_rx = app.state::<AppState>().session.take_event_rx();
            let mut tunnel_log_rx = tunnel_log_rx;

            // Forward session state and log events on a dedicated thread with
            // its own Tokio runtime, since .setup() runs before Tauri's async
            // reactor is active on the main thread.
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
                rt.block_on(async move {
                    loop {
                        tokio::select! {
                            Some(event) = event_rx.recv() => {
                                match event {
                                    crate::core::server_manager::SessionEvent::StateChanged(state) => {
                                        let snapshot =
                                            crate::commands::session::SessionSnapshot::from(&state);
                                        let _ = app_handle.emit("session://state", &snapshot);
                                    }
                                    crate::core::server_manager::SessionEvent::LogLine(line) => {
                                        let _ = app_handle.emit("session://log", line);
                                    }
                                }
                            }
                            Some(line) = tunnel_log_rx.recv() => {
                                let _ = app_handle.emit("session://log", line);
                            }
                            else => break,
                        }
                    }
                });
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::open_external,
            commands::allowlist::get_allowlist,
            commands::allowlist::set_allowlist,
            commands::mods::search_mods,
            commands::mods::get_mod_versions,
            commands::mods::install_mod,
            commands::mods::remove_mod,
            commands::mods::list_installed_mods,
            commands::auth::get_account,
            commands::auth::sign_in,
            commands::auth::sign_out,
            commands::profiles::list_profiles,
            commands::profiles::create_profile,
            commands::profiles::update_profile,
            commands::profiles::delete_profile,
            commands::profiles::add_world_snapshot,
            commands::profiles::list_world_snapshots,
            commands::profiles::list_world_covers,
            commands::profiles::remove_world_snapshot,
            commands::session::get_session_state,
            commands::session::start_session,
            commands::session::send_console_command,
            commands::session::get_bridge_status,
            commands::session::link_bridge,
            commands::session::unlink_bridge,
            commands::session::go_online,
            commands::session::go_offline,
            commands::session::get_tunnel_status,
            commands::session::stop_session,
            commands::firstrun::check_first_run,
            commands::firstrun::mark_first_run_seen,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Brisk Launcher");
}
