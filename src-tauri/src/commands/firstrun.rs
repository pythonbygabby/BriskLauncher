//! First-run detection commands (Phase 7).
//!
//! Tracks whether the launcher has been run before using a flag file at
//! `<data_root>/.firstrun_seen`. On the first launch, the UI shows an
//! onboarding screen covering the non-affiliation disclaimer, Windows
//! Firewall warning, and official-auth-only policy.

use std::fs;

use tauri::State;

use crate::AppState;

const FIRST_RUN_FLAG: &str = ".firstrun_seen";

/// Returns `true` if this is the first launch (flag file does not exist).
#[tauri::command]
pub fn check_first_run(state: State<'_, AppState>) -> Result<bool, String> {
    let path = state.data_root.join(FIRST_RUN_FLAG);
    Ok(!path.is_file())
}

/// Creates the flag file so the first-run screen is not shown again.
#[tauri::command]
pub fn mark_first_run_seen(state: State<'_, AppState>) -> Result<(), String> {
    let path = state.data_root.join(FIRST_RUN_FLAG);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
    }
    fs::write(&path, "").map_err(|e| format!("{e}"))
}
