//! Modrinth API client (Phase 5).
//!
//! Searches the Modrinth catalog for Fabric mods, lists available versions,
//! and downloads jar files. All requests use a descriptive User-Agent as
//! required by Modrinth's API policy.
//!
//! Cross-play safety: a mod is "safe" for Bedrock/console friends when it runs
//! on the server (server_side == true). Client-only mods (client_side == true,
//! server_side == false) require the player to install them locally, which
//! Bedrock players connecting via Geyser cannot do — they are flagged unsafe.

use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::Path;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const USER_AGENT: &str =
    "BriskLauncher/0.1.0 (https://github.com/pythonbygabby/BriskLauncher)";

/// Result of a Modrinth search.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModResult {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub followers: u64,
    pub categories: Vec<String>,
    pub client_side: Option<bool>,
    pub server_side: Option<bool>,
}

/// One file in a version.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub size: u64,
    pub hash: Option<VersionFileHash>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionFileHash {
    pub sha1: String,
}

/// One version of a mod.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionResult {
    pub id: String,
    pub version_number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<VersionFile>,
}

/// Search query parameters for the Modrinth search endpoint.
pub struct SearchParams {
    pub query: String,
    pub facets: Vec<String>,
}

/// Cross-play safety assessment for a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossPlaySafety {
    /// Runs on the server; Bedrock/console friends can join without installing
    /// anything. Safe by default.
    Safe,
    /// Client-only mod; Bedrock friends cannot install it. Unsafe for
    /// cross-play.
    Unsafe,
    /// Runs on both sides; server portion is safe but clients may need it too.
    Mixed,
}

impl CrossPlaySafety {
    /// Assess from the Modrinth search hit's client_side / server_side flags.
    pub fn from_flags(client_side: Option<bool>, server_side: Option<bool>) -> Self {
        match (client_side, server_side) {
            (Some(false), Some(true)) => Self::Safe,
            (Some(true), Some(false)) => Self::Unsafe,
            (Some(true), Some(true)) => Self::Mixed,
            _ => Self::Mixed, // unknown → conservative default
        }
    }
}

/// The Modrinth API client.
pub struct ModrinthClient {
    client: Client,
}

impl ModrinthClient {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Search Modrinth for mods matching the query and facets.
    pub async fn search(&self, params: &SearchParams) -> Result<Vec<ModResult>, String> {
        let facets_json = serde_json::to_string(&params.facets)
            .map_err(|e| format!("Failed to serialize facets: {e}"))?;

        let mut url = reqwest::Url::parse(MODRINTH_API)
            .map_err(|e| format!("Invalid Modrinth API base URL: {e}"))?;
        url.set_path("/v2/search");
        url.query_pairs_mut()
            .append_pair("query", &params.query)
            .append_pair("facets", &facets_json)
            .append_pair("limit", "25");

        let resp: serde_json::Value = self
            .client
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| format!("Modrinth search failed: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Modrinth search returned invalid data: {e}"))?;

        let hits = resp
            .get("hits")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Modrinth search has no hits array".to_string())?;

        let mut results = Vec::new();
        for hit in hits {
            results.push(ModResult {
                id: hit
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                title: hit
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: hit
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                icon_url: hit
                    .get("icon_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                downloads: hit.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
                followers: hit.get("followers").and_then(|v| v.as_u64()).unwrap_or(0),
                categories: hit
                    .get("categories")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                client_side: hit.get("client_side").and_then(|v| v.as_bool()),
                server_side: hit.get("server_side").and_then(|v| v.as_bool()),
            });
        }

        Ok(results)
    }

    /// List available versions for a mod, filtered by game version and loader.
    pub async fn get_versions(
        &self,
        mod_id: &str,
        game_version: &str,
        loader: &str,
    ) -> Result<Vec<VersionResult>, String> {
        let mut url = reqwest::Url::parse(MODRINTH_API)
            .map_err(|e| format!("Invalid Modrinth API base URL: {e}"))?;
        url.set_path(&format!("/v2/project/{mod_id}/versions"));
        url.query_pairs_mut()
            .append_pair("game_versions", &format!("[\"{game_version}\"]"))
            .append_pair("loaders", &format!("[\"{loader}\"]"));

        let resp: serde_json::Value = self
            .client
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| format!("Modrinth versions fetch failed: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Modrinth versions returned invalid data: {e}"))?;

        let versions = resp
            .as_array()
            .ok_or_else(|| "Modrinth versions response is not an array".to_string())?;

        let mut results = Vec::new();
        for v in versions {
            results.push(VersionResult {
                id: v.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                version_number: v
                    .get("version_number")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                game_versions: v
                    .get("game_versions")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|vv| vv.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                loaders: v
                    .get("loaders")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|vv| vv.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                files: v
                    .get("files")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|vv| {
                                let url = vv.get("url").and_then(|v| v.as_str())?;
                                let filename = vv
                                    .get("filename")
                                    .and_then(|v| v.as_str())?;
                                Some(VersionFile {
                                    url: url.to_string(),
                                    filename: filename.to_string(),
                                    primary: vv
                                        .get("primary")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(false),
                                    size: vv
                                        .get("size")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or(0),
                                    hash: vv
                                        .get("hashes")
                                        .and_then(|h| h.get("sha1").and_then(|v| v.as_str()))
                                        .map(|s| VersionFileHash {
                                            sha1: s.to_string(),
                                        }),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }

        Ok(results)
    }

    /// Download a file from a URL to a destination path.
    pub async fn download_file(&self, url: &str, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
        }

        let bytes = self
            .client
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| format!("Download failed for {url}: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Failed to read download: {e}"))?;

        std::fs::write(dest, &bytes[..]).map_err(|e| format!("Failed to write {dest:?}: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_play_safe_flags_server_only() {
        assert_eq!(
            CrossPlaySafety::from_flags(Some(false), Some(true)),
            CrossPlaySafety::Safe
        );
    }

    #[test]
    fn cross_play_unsafe_flags_client_only() {
        assert_eq!(
            CrossPlaySafety::from_flags(Some(true), Some(false)),
            CrossPlaySafety::Unsafe
        );
    }

    #[test]
    fn cross_play_mixed_flags_both() {
        assert_eq!(
            CrossPlaySafety::from_flags(Some(true), Some(true)),
            CrossPlaySafety::Mixed
        );
    }

    #[test]
    fn cross_play_unknown_defaults_mixed() {
        assert_eq!(
            CrossPlaySafety::from_flags(None, None),
            CrossPlaySafety::Mixed
        );
    }
}
