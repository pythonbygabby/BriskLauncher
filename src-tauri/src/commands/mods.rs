//! Tauri command shims for mod management (Phase 5).
//!
//! Searches Modrinth, lists versions, downloads jars, and routes them to the
//! right per-profile folder (server/mods for server-side mods, client_mods for
//! client-only mods). Never touches shared folders — every world keeps its own
//! mods isolated.

use tauri::State;

use crate::core::modrinth_client::{CrossPlaySafety, ModrinthClient, SearchParams};
use crate::core::profile_manager;
use crate::AppState;

/// A mod search result as returned to the frontend.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSearchResult {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub followers: u64,
    pub categories: Vec<String>,
    pub client_side: Option<bool>,
    pub server_side: Option<bool>,
    pub cross_play_safety: String,
}

/// A mod version as returned to the frontend.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionResult {
    pub id: String,
    pub version_number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<ModVersionFile>,
}

/// One file in a version, as returned to the frontend.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionFile {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub size: u64,
    pub hash: Option<ModVersionFileHash>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionFileHash {
    pub sha1: String,
}

/// An installed mod on disk.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub filename: String,
    pub location: String, // "server" or "client"
    pub size: u64,
}

/// Search Modrinth for Fabric mods matching the query.
#[tauri::command]
pub async fn search_mods(
    state: State<'_, AppState>,
    query: String,
    facets: Option<Vec<String>>,
) -> Result<Vec<ModSearchResult>, String> {
    let client = ModrinthClient::new(state.http_client.clone());
    let params = SearchParams {
        query,
        facets: facets.unwrap_or_default(),
    };
    let results = client.search(&params).await?;

    Ok(results
        .into_iter()
        .map(|m| ModSearchResult {
            id: m.id,
            title: m.title,
            description: m.description,
            icon_url: m.icon_url,
            downloads: m.downloads,
            followers: m.followers,
            categories: m.categories,
            client_side: m.client_side,
            server_side: m.server_side,
            cross_play_safety: match CrossPlaySafety::from_flags(
                m.client_side,
                m.server_side,
            ) {
                CrossPlaySafety::Safe => "safe".to_string(),
                CrossPlaySafety::Unsafe => "unsafe".to_string(),
                CrossPlaySafety::Mixed => "mixed".to_string(),
            },
        })
        .collect())
}

/// List available versions for a mod, filtered by game version and loader.
#[tauri::command]
pub async fn get_mod_versions(
    state: State<'_, AppState>,
    mod_id: String,
    game_version: String,
    loader: String,
) -> Result<Vec<ModVersionResult>, String> {
    let client = ModrinthClient::new(state.http_client.clone());
    let versions = client.get_versions(&mod_id, &game_version, &loader).await?;

    Ok(versions
        .into_iter()
        .map(|v| ModVersionResult {
            id: v.id,
            version_number: v.version_number,
            game_versions: v.game_versions,
            loaders: v.loaders,
            files: v
                .files
                .into_iter()
                .map(|f| ModVersionFile {
                    url: f.url,
                    filename: f.filename,
                    primary: f.primary,
                    size: f.size,
                    hash: f.hash.map(|h| ModVersionFileHash { sha1: h.sha1 }),
                })
                .collect(),
        })
        .collect())
}

/// Install a mod version file into a profile.
///
/// Routes to `server/mods/` for server-side/both mods and `client_mods/` for
/// client-only mods, based on the mod's `server_side` / `client_side` flags.
#[tauri::command]
pub async fn install_mod(
    state: State<'_, AppState>,
    profile: String,
    mod_id: String,
    version_id: String,
    file_index: usize,
    prefer_server: Option<bool>,
) -> Result<InstalledMod, String> {
    let data_root = &state.data_root;

    // Validate the profile exists.
    let _profile = profile_manager::get_profile(data_root, &profile)
        .map_err(|e| format!("Profile not found: {e}"))?;

    // Fetch versions to pick the right file.
    // Use the profile's mc_version as the game version filter.
    let profile_data = profile_manager::get_profile(data_root, &profile)
        .map_err(|e| format!("Could not read profile: {e}"))?;
    let versions = ModrinthClient::new(state.http_client.clone())
        .get_versions(&mod_id, &profile_data.mc_version, "fabric")
        .await?;

    let version = versions
        .into_iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| format!("Version {version_id} not found for mod {mod_id}"))?;

    if file_index >= version.files.len() {
        return Err(format!(
            "File index {file_index} out of range ({} files)",
            version.files.len()
        ));
    }

    let file = &version.files[file_index];

    // Decide destination folder based on user preference.
    // Server-side mods go to server/mods/, client-only mods to client_mods/.
    let prefer_server = prefer_server.unwrap_or(true);
    let (location, dest_dir) = if !prefer_server {
        ("client", data_root.join(profile_manager::CLIENT_MODS_DIR))
    } else {
        ("server", data_root.join(profile_manager::SERVER_MODS_DIR))
    };

    let dest = dest_dir.join(&file.filename);

    if dest.is_file() {
        return Err(format!("{} is already installed.", file.filename));
    }

    let client = ModrinthClient::new(state.http_client.clone());
    client.download_file(&file.url, &dest).await?;

    let size = std::fs::metadata(&dest)
        .map(|m| m.len())
        .unwrap_or(0);

    Ok(InstalledMod {
        filename: file.filename.clone(),
        location: location.to_string(),
        size,
    })
}

/// Remove an installed mod from a profile.
#[tauri::command]
pub async fn remove_mod(
    state: State<'_, AppState>,
    profile: String,
    filename: String,
    location: String,
) -> Result<(), String> {
    let data_root = &state.data_root;

    let _profile = profile_manager::get_profile(data_root, &profile)
        .map_err(|e| format!("Profile not found: {e}"))?;

    let dir = match location.as_str() {
        "server" => data_root.join(profile_manager::SERVER_MODS_DIR),
        "client" => data_root.join(profile_manager::CLIENT_MODS_DIR),
        _ => return Err(format!("Unknown mod location: {location}")),
    };

    let file = dir.join(&filename);
    if file.is_file() {
        std::fs::remove_file(&file).map_err(|e| format!("{e}"))?;
    }

    Ok(())
}

/// List installed mods for a profile.
#[tauri::command]
pub async fn list_installed_mods(
    state: State<'_, AppState>,
    profile: String,
) -> Result<Vec<InstalledMod>, String> {
    let data_root = &state.data_root;

    let _profile = profile_manager::get_profile(data_root, &profile)
        .map_err(|e| format!("Profile not found: {e}"))?;

    let server_dir = data_root.join(profile_manager::SERVER_MODS_DIR);
    let client_dir = data_root.join(profile_manager::CLIENT_MODS_DIR);

    let mut mods = Vec::new();

    if server_dir.is_dir() {
        for entry in std::fs::read_dir(&server_dir).map_err(|e| format!("{e}"))? {
            let entry = entry.map_err(|e| format!("{e}"))?;
            let path = entry.path();
            if path.is_file() && path.extension().map(|e| e == "jar").unwrap_or(false) {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                mods.push(InstalledMod {
                    filename: path.file_name().unwrap().to_string_lossy().to_string(),
                    location: "server".to_string(),
                    size,
                });
            }
        }
    }

    if client_dir.is_dir() {
        for entry in std::fs::read_dir(&client_dir).map_err(|e| format!("{e}"))? {
            let entry = entry.map_err(|e| format!("{e}"))?;
            let path = entry.path();
            if path.is_file() && path.extension().map(|e| e == "jar").unwrap_or(false) {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                mods.push(InstalledMod {
                    filename: path.file_name().unwrap().to_string_lossy().to_string(),
                    location: "client".to_string(),
                    size,
                });
            }
        }
    }

    mods.sort_by(|a, b| a.filename.cmp(&b.filename));
    Ok(mods)
}
