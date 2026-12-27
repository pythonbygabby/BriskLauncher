//! Fabric loader resolution and server jar download (spec §5).
//!
//! Resolves the latest stable Fabric loader for a Minecraft version from
//! meta.fabricmc.net and downloads `fabric-server-launch.jar` into
//! `<profile>/server/`.

use std::fs;
use std::path::{Path, PathBuf};

use reqwest::Client;
use serde::Deserialize;

const FABRIC_META_API: &str = "https://meta.fabricmc.net/v2";

/// Where the Fabric server jar lives: `<profile_dir>/server/fabric-server-launch.jar`.
pub const FABRIC_SERVER_JAR: &str = "fabric-server-launch.jar";

/// The Fabric server jar path for a profile.
pub fn fabric_jar_path(server_dir: &Path) -> PathBuf {
    server_dir.join(FABRIC_SERVER_JAR)
}

#[derive(Deserialize)]
struct FabricLoaderVersion {
    #[serde(rename = "loader")]
    loader_version: String,
    #[serde(rename = "build")]
    build: u32,
}

/// List of loader versions for a MC version.
type FabricLoaderList = Vec<FabricLoaderVersion>;

#[derive(Deserialize)]
struct FabricProfile {
    #[serde(rename = "downloads")]
    downloads: FabricDownloads,
}

#[derive(Deserialize)]
struct FabricDownloads {
    #[serde(rename = "server")]
    server: FabricServerDownload,
}

#[derive(Deserialize)]
struct FabricServerDownload {
    #[serde(rename = "url")]
    url: String,
    #[serde(rename = "size")]
    size: u64,
}

/// Resolve the latest stable Fabric loader version for a Minecraft version.
///
/// Returns `(loader_version, build)`.
pub async fn resolve_latest_loader(
    client: &Client,
    mc_version: &str,
) -> Result<(String, u32), String> {
    let url = format!("{FABRIC_META_API}/versions/loader/{mc_version}");
    let loaders: FabricLoaderList = client
        .get(url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not reach Fabric meta API: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Fabric meta API returned unexpected data: {e}"))?;

    // Fabric loader list is sorted newest first; the first entry is latest stable.
    let Some(latest) = loaders.into_iter().next() else {
        return Err(format!("No Fabric loader found for Minecraft {mc_version}"));
    };

    Ok((latest.loader_version, latest.build))
}

/// Download the Fabric server jar into `<server_dir>/fabric-server-launch.jar`.
/// Returns the path to the downloaded jar.
pub async fn download_fabric_server(
    client: &Client,
    mc_version: &str,
    loader_version: &str,
    server_dir: &Path,
) -> Result<PathBuf, String> {
    let jar_path = fabric_jar_path(server_dir);

    // If it already exists, skip download.
    if jar_path.is_file() {
        return Ok(jar_path);
    }

    // Resolve the profile JSON to get the server download URL.
    let profile_url = format!(
        "{FABRIC_META_API}/versions/loader/{mc_version}/{loader_version}/profile/json"
    );
    let profile: FabricProfile = client
        .get(profile_url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not reach Fabric profile API: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Fabric profile API returned unexpected data: {e}"))?;

    let server_url = &profile.downloads.server.url;
    let expected_size = profile.downloads.server.size;

    fs::create_dir_all(server_dir).map_err(|e| {
        format!("Could not create server directory: {e}")
    })?;

    // Download to bytes in memory, then write to file.
    let bytes = client
        .get(server_url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not download Fabric server jar: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed to read Fabric server jar: {e}"))?;

    if bytes.len() != expected_size as usize {
        return Err(format!(
            "Fabric server jar size mismatch: expected {expected_size}, got {}",
            bytes.len()
        ));
    }

    tokio::fs::write(&jar_path, &bytes[..])
        .await
        .map_err(|e| format!("Failed to write Fabric server jar: {e}"))?;

    Ok(jar_path)
}

/// Ensure the Fabric server jar is present for a profile, downloading if needed.
pub async fn ensure_fabric_server(
    client: &Client,
    mc_version: &str,
    server_dir: &Path,
) -> Result<PathBuf, String> {
    if fabric_jar_path(server_dir).is_file() {
        return Ok(fabric_jar_path(server_dir));
    }

    let (loader_version, _build) = resolve_latest_loader(client, mc_version).await?;
    download_fabric_server(client, mc_version, &loader_version, server_dir).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fabric_jar_path_is_under_server_dir() {
        let dir = std::path::Path::new("/data/profiles/MyWorld/server");
        assert_eq!(
            fabric_jar_path(dir),
            std::path::Path::new("/data/profiles/MyWorld/server/fabric-server-launch.jar")
                .to_path_buf()
        );
    }
}
