//! App-level metadata and safe external-link opening.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::constants::{
    APP_NAME, APP_VERSION, DEFAULT_MC_VERSION, DISCLAIMER, LICENSE_URL, PROJECT_URL, RAM_DEFAULT_GB,
    RAM_MAX_GB, RAM_MIN_GB,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub disclaimer: &'static str,
    pub project_url: &'static str,
    pub license_url: &'static str,
    pub default_mc_version: &'static str,
    pub ram_min_gb: u8,
    pub ram_max_gb: u8,
    pub ram_default_gb: u8,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: APP_NAME,
        version: APP_VERSION,
        disclaimer: DISCLAIMER,
        project_url: PROJECT_URL,
        license_url: LICENSE_URL,
        default_mc_version: DEFAULT_MC_VERSION,
        ram_min_gb: RAM_MIN_GB,
        ram_max_gb: RAM_MAX_GB,
        ram_default_gb: RAM_DEFAULT_GB,
    }
}

/// Open a link in the system browser. Only https URLs are accepted so a
/// compromised webview can never launch arbitrary schemes or commands.
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") || url.chars().any(char::is_whitespace) {
        return Err("Only https links can be opened.".into());
    }
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("Could not open link: {e}"))
}
