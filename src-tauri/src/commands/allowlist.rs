//! Tauri command shims for the per-world player allowlist.

use tauri::State;

use crate::core::allowlist::{self, Allowlist};
use crate::AppState;

/// Read the allowlist for a world profile.
#[tauri::command]
pub fn get_allowlist(state: State<'_, AppState>, profile: String) -> Result<Allowlist, String> {
    Ok(allowlist::load_allowlist(&state.data_root, &profile))
}

/// Validate and save the allowlist for a world profile.
#[tauri::command]
pub fn set_allowlist(
    state: State<'_, AppState>,
    profile: String,
    allowlist: Allowlist,
) -> Result<Allowlist, String> {
    allowlist::save_allowlist(&state.data_root, &profile, &allowlist)
}
