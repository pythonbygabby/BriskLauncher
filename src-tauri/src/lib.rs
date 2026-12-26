//! Brisk Launcher library crate: Tauri wiring, managed state, and command
//! registration. Business logic lives in `core::*` so it can be tested
//! without a window (`cargo test`).

pub mod commands;
pub mod constants;
pub mod core;

use std::path::PathBuf;

/// State shared across Tauri commands.
pub struct AppState {
    /// Root folder holding `profiles/`, `runtimes/`, `tools/` (spec §3).
    pub data_root: PathBuf,
    /// In-memory account session + Windows Credential Manager refresh token.
    pub auth: core::auth::AuthState,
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

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            data_root,
            auth: core::auth::AuthState::new(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::open_external,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Brisk Launcher");
}
