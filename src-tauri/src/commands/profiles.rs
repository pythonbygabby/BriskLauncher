//! Tauri command shims for World Profiles. No business logic here.

use tauri::State;

use crate::core::profile_manager::{
    self, NewProfileInput, Profile, UpdateProfileInput, WorldCover, WorldSnapshot,
};
use crate::AppState;

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> Result<Vec<Profile>, String> {
    profile_manager::list_profiles(&state.data_root).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_profile(state: State<'_, AppState>, input: NewProfileInput) -> Result<Profile, String> {
    profile_manager::create_profile(&state.data_root, input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_profile(
    state: State<'_, AppState>,
    name: String,
    input: UpdateProfileInput,
) -> Result<Profile, String> {
    profile_manager::update_profile(&state.data_root, &name, input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, name: String) -> Result<(), String> {
    profile_manager::delete_profile(&state.data_root, &name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_world_snapshot(
    state: State<'_, AppState>,
    profile_id: String,
    bytes: Vec<u8>,
) -> Result<Profile, String> {
    profile_manager::add_snapshot(&state.data_root, &profile_id, &bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_world_snapshots(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<Vec<WorldSnapshot>, String> {
    profile_manager::list_snapshots(&state.data_root, &profile_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_world_covers(state: State<'_, AppState>) -> Result<Vec<WorldCover>, String> {
    profile_manager::latest_snapshots(&state.data_root).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_world_snapshot(
    state: State<'_, AppState>,
    profile_id: String,
    file_name: String,
) -> Result<Profile, String> {
    profile_manager::remove_snapshot(&state.data_root, &profile_id, &file_name)
        .map_err(|e| e.to_string())
}
