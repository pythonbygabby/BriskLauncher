//! Automated Cross-Play Bridge setup (spec §4.27-429, §5.3).
//!
//! Downloads Geyser-Fabric, Floodgate-Fabric, and MCXboxBroadcast jars into
//! a profile's server mods folder, runs the initial silent boot to generate
//! default configs, copies Floodgate's `key.pem`, and patches
//! `config/Geyser-Fabric/config.yml` with `auth-type: floodgate`,
//! `clone-remote-port: true`.
//!
//! Also manages MCXboxBroadcast device-code linking for console/mobile
//! Friends-list presence.

use std::fs;
use std::path::{Path, PathBuf};

use reqwest::Client;
use serde::{Deserialize, Serialize};

const GECKER_FABRIC_URL: &str =
    "https://download.geysermc.org/v2/projects/geyser/versions/latest/builds/latest/downloads/fabric";
const FLOODGATE_FABRIC_URL: &str =
    "https://download.geysermc.org/v2/projects/floodgate/versions/latest/builds/latest/downloads/fabric";
const MCXBOXBROADCAST_API: &str =
    "https://api.github.com/repos/MCXboxBroadcast/Broadcaster/releases/latest";

/// Result of downloading cross-play jars into a profile.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossPlaySetupResult {
    pub geyser_downloaded: bool,
    pub floodgate_downloaded: bool,
    pub mcxboxbroadcast_downloaded: bool,
    pub config_patched: bool,
}

/// Download Geyser-Fabric, Floodgate-Fabric, and MCXboxBroadcast jars into
/// `<profile_dir>/server/mods/`.
pub async fn download_crossplay_jars(
    client: &Client,
    server_dir: &Path,
) -> Result<CrossPlaySetupResult, String> {
    let mods_dir = server_dir.join("mods");
    fs::create_dir_all(&mods_dir).map_err(|e| format!("{e}"))?;

    // Download Geyser-Fabric
    let geyser_path = mods_dir.join("Geyser-Fabric.jar");
    let geyser_downloaded = if !geyser_path.is_file() {
        let bytes = download_bytes(client, GECKER_FABRIC_URL).await?;
        fs::write(&geyser_path, &bytes).map_err(|e| format!("{e}"))?;
        true
    } else {
        false
    };

    // Download Floodgate-Fabric
    let floodgate_path = mods_dir.join("Floodgate-Fabric.jar");
    let floodgate_downloaded = if !floodgate_path.is_file() {
        let bytes = download_bytes(client, FLOODGATE_FABRIC_URL).await?;
        fs::write(&floodgate_path, &bytes).map_err(|e| format!("{e}"))?;
        true
    } else {
        false
    };

    // Download MCXboxBroadcast (latest .jar excluding "Standalone")
    let mcxbox_path = mods_dir.join("MCXboxBroadcast.jar");
    let mcxbox_downloaded = if !mcxbox_path.is_file() {
        let jar_url = find_mcxboxbroadcast_jar(client).await?;
        let bytes = download_bytes(client, &jar_url).await?;
        fs::write(&mcxbox_path, &bytes).map_err(|e| format!("{e}"))?;
        true
    } else {
        false
    };

    Ok(CrossPlaySetupResult {
        geyser_downloaded,
        floodgate_downloaded,
        mcxboxbroadcast_downloaded: mcxbox_downloaded,
        config_patched: false, // patched after silent boot
    })
}

/// Patch Geyser-Fabric config after silent boot: copy key.pem, set
/// auth-type: floodgate, clone-remote-port: true (spec §5.3).
///
/// Uses simple text manipulation since the config file has a known, stable
/// format (no external YAML library needed).
pub fn patch_geyser_config(server_dir: &Path) -> Result<(), String> {
    let geyser_config_dir = server_dir.join("config").join("Geyser-Fabric");
    let floodgate_config_dir = server_dir.join("config").join("floodgate");

    // Copy Floodgate's key.pem into Geyser's config folder
    let src_key = floodgate_config_dir.join("key.pem");
    let dst_key = geyser_config_dir.join("key.pem");
    if src_key.is_file() {
        // Always refresh: if Floodgate regenerated its key the copy must match.
        fs::create_dir_all(&geyser_config_dir).map_err(|e| format!("{e}"))?;
        fs::copy(&src_key, &dst_key).map_err(|e| format!("{e}"))?;
    }

    // Patch config.yml using simple text replacement
    let config_path = geyser_config_dir.join("config.yml");
    if config_path.is_file() {
        // Line-based patching for precise section control
        let mut lines: Vec<String> = Vec::new();
        let mut in_bedrock = false;
        let mut in_remote = false;
        let mut clone_remote_port_added = false;
        let mut bedrock_port_line_added = false;

        for line in fs::read_to_string(&config_path)
            .map_err(|e| format!("{e}"))?
            .lines()
        {
            let trimmed = line.trim();

            if trimmed.starts_with("bedrock:") {
                in_bedrock = true;
                in_remote = false;
                lines.push(line.to_string());
                continue;
            }
            if trimmed.starts_with("remote:") {
                in_bedrock = false;
                in_remote = true;
                lines.push(line.to_string());
                continue;
            }
            // Top-level key (not indented) means we left both sections
            if !line.starts_with(' ') && !line.starts_with('\t') && trimmed.ends_with(':') {
                in_bedrock = false;
                in_remote = false;
            }

            if in_bedrock {
                if trimmed.starts_with("address:") {
                    lines.push("  address: 0.0.0.0".to_string());
                    continue;
                }
                if trimmed.starts_with("port:") {
                    lines.push("  port: 19132".to_string());
                    bedrock_port_line_added = true;
                    // Add clone-remote-port right after bedrock port if not present
                    if !clone_remote_port_added {
                        lines.push("  clone-remote-port: true".to_string());
                        clone_remote_port_added = true;
                    }
                    continue;
                }
                if trimmed.starts_with("clone-remote-port:") {
                    lines.push("  clone-remote-port: true".to_string());
                    clone_remote_port_added = true;
                    continue;
                }
            }

            if in_remote {
                if trimmed.starts_with("address:") {
                    lines.push("  address: 127.0.0.1".to_string());
                    continue;
                }
                if trimmed.starts_with("port:") {
                    lines.push("  port: 25565".to_string());
                    continue;
                }
                if trimmed.starts_with("auth-type:") {
                    lines.push("  auth-type: floodgate".to_string());
                    continue;
                }
            }

            lines.push(line.to_string());
        }

        // If bedrock port was never found, add the whole bedrock block
        if !bedrock_port_line_added {
            lines.push("bedrock:".to_string());
            lines.push("  address: 0.0.0.0".to_string());
            lines.push("  port: 19132".to_string());
            lines.push("  clone-remote-port: true".to_string());
        }

        let patched = lines.join("\n") + "\n";
        fs::write(&config_path, patched).map_err(|e| format!("{e}"))?;
    }

    Ok(())
}

/// Patch Floodgate's `config/floodgate/config.yml` so Bedrock players are
/// authenticated purely through Xbox Live:
///
/// * `player-link.require-link: false` — a Bedrock player does **not** need a
///   linked Java/Microsoft account to join; they only need the Xbox account
///   that owns Minecraft: Bedrock Edition.
/// * `username-prefix: "."` and `replace-spaces: true` — keeps the Floodgate
///   names predictable for the Brisk allowlist (`fwhitelist`).
///
/// No-op when the config does not exist yet (it is generated on the first
/// server boot). Safe to call before every boot.
pub fn patch_floodgate_config(server_dir: &Path) -> Result<(), String> {
    let config_path = server_dir
        .join("config")
        .join("floodgate")
        .join("config.yml");
    if !config_path.is_file() {
        return Ok(());
    }

    let original = fs::read_to_string(&config_path).map_err(|e| format!("{e}"))?;
    let mut lines: Vec<String> = Vec::new();
    let mut in_player_link = false;
    let mut player_link_header: Option<usize> = None;
    let mut require_link_seen = false;

    for line in original.lines() {
        let trimmed = line.trim();
        let is_top_level = !line.starts_with(' ') && !line.starts_with('\t');

        if is_top_level && !trimmed.is_empty() && !trimmed.starts_with('#') {
            in_player_link = trimmed.starts_with("player-link:");
            if in_player_link {
                player_link_header = Some(lines.len());
            }
            if trimmed.starts_with("username-prefix:") {
                lines.push("username-prefix: \".\"".to_string());
            } else if trimmed.starts_with("replace-spaces:") {
                lines.push("replace-spaces: true".to_string());
            } else {
                lines.push(line.to_string());
            }
            continue;
        }

        if in_player_link && trimmed.starts_with("require-link:") {
            lines.push("  require-link: false".to_string());
            require_link_seen = true;
            continue;
        }

        lines.push(line.to_string());
    }

    if !require_link_seen {
        if let Some(idx) = player_link_header {
            lines.insert(idx + 1, "  require-link: false".to_string());
        } else {
            if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            lines.push("player-link:".to_string());
            lines.push("  enabled: true".to_string());
            lines.push("  require-link: false".to_string());
        }
    }

    let patched = lines.join("\n") + "\n";
    fs::write(&config_path, patched).map_err(|e| format!("{e}"))
}

/// Apply every cross-play config patch before a server boot.
pub fn prepare_crossplay_configs(server_dir: &Path) -> Result<(), String> {
    patch_floodgate_config(server_dir)?;
    patch_geyser_config(server_dir)
}

/// Fetch bytes from a URL.
async fn download_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let bytes = client
        .get(url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Download failed for {url}: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed to read download: {e}"))?;
    Ok(bytes.to_vec())
}

/// Find the MCXboxBroadcast .jar asset URL from GitHub releases (excluding "Standalone").
async fn find_mcxboxbroadcast_jar(client: &Client) -> Result<String, String> {
    #[derive(Deserialize)]
    struct ReleaseAsset {
        name: String,
        browser_download_url: String,
    }

    #[derive(Deserialize)]
    struct Release {
        assets: Vec<ReleaseAsset>,
    }

    let release: Release = client
        .get(MCXBOXBROADCAST_API)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub API: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GitHub API returned unexpected data: {e}"))?;

    release
        .assets
        .iter()
        .find(|a| {
            a.name.ends_with(".jar") && !a.name.contains("Standalone")
        })
        .map(|a| a.browser_download_url.clone())
        .ok_or_else(|| "No MCXboxBroadcast .jar asset found in latest release.".to_string())
}

/// MCXboxBroadcast device-code linking status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeLinkStatus {
    pub linked: bool,
    pub device_code: Option<String>,
    pub user_code: Option<String>,
    pub verification_uri: Option<String>,
    pub expires_at: Option<u64>,
}

impl Default for BridgeLinkStatus {
    fn default() -> Self {
        Self {
            linked: false,
            device_code: None,
            user_code: None,
            verification_uri: None,
            expires_at: None,
        }
    }
}

/// Path to the bridge link status file: `<data_root>/bridge_link.json`.
pub fn bridge_status_path(data_root: &Path) -> PathBuf {
    data_root.join("bridge_link.json")
}

/// Load the bridge link status from disk.
pub fn load_bridge_status(data_root: &Path) -> BridgeLinkStatus {
    let path = bridge_status_path(data_root);
    let body = match fs::read_to_string(&path) {
        Ok(b) => b,
        Err(_) => return BridgeLinkStatus::default(),
    };
    serde_json::from_str(&body).unwrap_or_default()
}

/// Save the bridge link status to disk.
pub fn save_bridge_status(data_root: &Path, status: &BridgeLinkStatus) -> Result<(), String> {
    let path = bridge_status_path(data_root);
    let body = serde_json::to_string_pretty(status)
        .map_err(|e| format!("Failed to serialize bridge status: {e}"))?;
    fs::write(&path, body + "\n").map_err(|e| format!("{e}"))
}

/// Clear the bridge link status (unlink).
pub fn clear_bridge_status(data_root: &Path) -> Result<(), String> {
    let path = bridge_status_path(data_root);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("{e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_status_default_is_unlinked() {
        let status = BridgeLinkStatus::default();
        assert!(!status.linked);
        assert!(status.device_code.is_none());
        assert!(status.user_code.is_none());
        assert!(status.verification_uri.is_none());
        assert!(status.expires_at.is_none());
    }

    #[test]
    fn bridge_status_save_and_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let path = bridge_status_path(tmp.path());
        assert!(!path.exists());

        let status = BridgeLinkStatus {
            linked: true,
            device_code: Some("DC-ABCD1234".into()),
            user_code: Some("ABCD-1234".into()),
            verification_uri: Some("https://microsoft.com/devicelogin".into()),
            expires_at: Some(9999999999),
        };
        save_bridge_status(tmp.path(), &status).unwrap();
        assert!(path.exists());

        let loaded = load_bridge_status(tmp.path());
        assert_eq!(loaded.linked, true);
        assert_eq!(loaded.device_code, Some("DC-ABCD1234".into()));
        assert_eq!(loaded.user_code, Some("ABCD-1234".into()));
        assert_eq!(loaded.expires_at, Some(9999999999));

        clear_bridge_status(tmp.path()).unwrap();
        assert!(!path.exists());
        assert!(!load_bridge_status(tmp.path()).linked);
    }

    #[test]
    fn patch_geyser_config_sets_floodgate_auth_type() {
        let tmp = tempfile::tempdir().unwrap();
        let server_dir = tmp.path().join("server");
        fs::create_dir_all(server_dir.join("config").join("Geyser-Fabric")).unwrap();
        fs::create_dir_all(server_dir.join("config").join("floodgate")).unwrap();

        // Write a floodgate key.pem
        fs::write(
            server_dir.join("config").join("floodgate").join("key.pem"),
            "fake-key",
        )
        .unwrap();

        // Write a default Geyser config.yml
        fs::write(
            server_dir.join("config").join("Geyser-Fabric").join("config.yml"),
            "bedrock:\n  address: 0.0.0.0\n  port: 19132\nremote:\n  address: 127.0.0.1\n  port: 25565\n  auth-type: legacy\n",
        )
        .unwrap();

        patch_geyser_config(&server_dir).unwrap();

        // key.pem should be copied
        assert!(server_dir
            .join("config")
            .join("Geyser-Fabric")
            .join("key.pem")
            .is_file());

        // config.yml should have auth-type: floodgate
        let contents = fs::read_to_string(
            server_dir
                .join("config")
                .join("Geyser-Fabric")
                .join("config.yml"),
        )
        .unwrap();
        assert!(contents.contains("auth-type: floodgate"));
        assert!(contents.contains("clone-remote-port: true"));
        assert!(!contents.contains("auth-type: legacy"));
    }

    #[test]
    fn patch_floodgate_config_requires_no_java_link() {
        let tmp = tempfile::tempdir().unwrap();
        let server_dir = tmp.path().join("server");
        let floodgate_dir = server_dir.join("config").join("floodgate");
        fs::create_dir_all(&floodgate_dir).unwrap();

        let original = "key-file-name: key.pem\nusername-prefix: \".\"\nreplace-spaces: true\nplayer-link:\n  enabled: true\n  require-link: true\n\ndisconnect:\n  invalid-key: nope\n";
        fs::write(floodgate_dir.join("config.yml"), original).unwrap();

        patch_floodgate_config(&server_dir).unwrap();

        let patched = fs::read_to_string(floodgate_dir.join("config.yml")).unwrap();
        assert!(patched.contains("require-link: false"));
        assert!(!patched.contains("require-link: true"));
        assert!(patched.contains("username-prefix: \".\""));
        assert!(patched.contains("replace-spaces: true"));
        // Unrelated sections stay intact.
        assert!(patched.contains("invalid-key: nope"));

        // Idempotent: running again produces the same file.
        patch_floodgate_config(&server_dir).unwrap();
        let again = fs::read_to_string(floodgate_dir.join("config.yml")).unwrap();
        assert_eq!(patched, again);

        // Missing section gets a safe default appended.
        fs::write(floodgate_dir.join("config.yml"), "key-file-name: key.pem\n").unwrap();
        patch_floodgate_config(&server_dir).unwrap();
        let appended = fs::read_to_string(floodgate_dir.join("config.yml")).unwrap();
        assert!(appended.contains("player-link:"));
        assert!(appended.contains("require-link: false"));

        // Missing config file is a no-op.
        fs::remove_file(floodgate_dir.join("config.yml")).unwrap();
        assert!(patch_floodgate_config(&server_dir).is_ok());
    }
}
