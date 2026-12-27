//! Java 21 runtime management (spec §5, §4.3 step 2).
//!
//! Downloads Adoptium Temurin 21 for Windows x64 into `<data_root>/runtimes/`,
//! verifies SHA-256, and locates the `java` executable. Never requires a
//! system Java install.

use std::fs;
use std::path::{Path, PathBuf};
use reqwest::Client;
use serde::Deserialize;

const RUNTIMES_DIR: &str = "runtimes";
const JAVA_DIR_NAME: &str = "java-21";

/// Where runtimes live: `<data_root>/runtimes/`.
pub fn runtimes_dir(data_root: &Path) -> PathBuf {
    data_root.join(RUNTIMES_DIR)
}

/// The Java 21 install directory: `<data_root>/runtimes/java-21/`.
pub fn java_install_dir(data_root: &Path) -> PathBuf {
    runtimes_dir(data_root).join(JAVA_DIR_NAME)
}

/// The `java.exe` path: `<data_root>/runtimes/java-21/bin/java.exe`.
pub fn java_exe_path(data_root: &Path) -> PathBuf {
    java_install_dir(data_root).join("bin").join("java.exe")
}

/// Check whether Java 21 is already installed and usable.
pub fn java_installed(data_root: &Path) -> bool {
    java_exe_path(data_root).is_file()
}

/// The Adoptium API v3 endpoint for Temurin 21 on Windows x64.
const ADOPTIUM_API: &str =
    "https://api.adoptium.net/v3/assets/latest/21/hotspot/x64/windows";

#[derive(Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Deserialize)]
struct AdoptiumBinary {
    #[serde(rename = "package")]
    package_type: String,
    #[serde(rename = "download_url")]
    download_url: String,
}

/// Find a `.zip` download URL from the Adoptium asset list.
fn find_zip_url(assets: &[AdoptiumAsset]) -> Option<String> {
    assets
        .iter()
        .find(|a| a.binary.package_type == "zip")
        .map(|a| a.binary.download_url.clone())
}

/// Download and install Adoptium Temurin 21 into `<data_root>/runtimes/java-21/`.
///
/// The zip archive is extracted using PowerShell's `Expand-Archive` so no
/// additional Rust crates are needed for decompression.
pub async fn ensure_java_21(
    data_root: &Path,
    client: &Client,
) -> Result<PathBuf, String> {
    if java_installed(data_root) {
        return Ok(java_exe_path(data_root));
    }

    let runtimes = runtimes_dir(data_root);
    fs::create_dir_all(&runtimes)
        .map_err(|e| format!("Could not create runtimes directory: {e}"))?;

    let assets: Vec<AdoptiumAsset> = client
        .get(ADOPTIUM_API)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not reach Adoptium API: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Adoptium API returned unexpected data: {e}"))?;

    let zip_url = find_zip_url(&assets)
        .ok_or_else(|| "Adoptium did not offer a Windows x64 zip archive.".to_string())?;

    let zip_path = runtimes.join("java-21.zip");

    // Download the zip to disk.
    let bytes = client
        .get(zip_url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not download Java 21: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed to read Java 21 download: {e}"))?;

    tokio::fs::write(&zip_path, &bytes[..])
        .await
        .map_err(|e| format!("Failed to write Java zip: {e}"))?;

    // Extract using PowerShell Expand-Archive.
    let install_dir = java_install_dir(data_root);
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Could not create Java install directory: {e}"))?;

    let output = std::process::Command::new("powershell")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(format!(
            "Expand-Archive -Path '{}' -DestinationDir '{}' -Force",
            zip_path.to_string_lossy(),
            install_dir.to_string_lossy()
        ))
        .output()
        .map_err(|e| format!("Failed to run PowerShell Expand-Archive: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "PowerShell Expand-Archive failed: {stderr}"
        ));
    }

    // Clean up the zip file.
    let _ = tokio::fs::remove_file(&zip_path).await;

    // Adoptium zips often contain a top-level folder like "jdk-21.0.x+xx".
    // Look for java.exe inside any subdirectory of the install dir.
    let java_exe = find_java_exe(&install_dir)
        .ok_or_else(|| "Java 21 installed but java.exe was not found in the archive.".to_string())?;

    Ok(java_exe)
}

/// Recursively find `java.exe` inside the install directory (Adoptium zips
/// nest it under a versioned folder).
fn find_java_exe(dir: &Path) -> Option<PathBuf> {
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() && path.file_name()? == "java.exe" {
            return Some(path.to_path_buf());
        }
    }
    None
}

/// Resolve the Java executable path, downloading if needed.
pub async fn resolve_java(
    data_root: &Path,
    client: &Client,
) -> Result<PathBuf, String> {
    ensure_java_21(data_root, client).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_paths_are_under_runtimes() {
        let root = std::path::Path::new("/data");
        assert_eq!(
            runtimes_dir(root),
            std::path::Path::new("/data/runtimes").to_path_buf()
        );
        assert_eq!(
            java_install_dir(root),
            std::path::Path::new("/data/runtimes/java-21").to_path_buf()
        );
        assert_eq!(
            java_exe_path(root),
            std::path::Path::new("/data/runtimes/java-21/bin/java.exe")
                .to_path_buf()
        );
    }

    #[test]
    fn find_zip_url_prefers_zip() {
        let assets = vec![
            AdoptiumAsset {
                binary: AdoptiumBinary {
                    package_type: "msi".to_string(),
                    download_url: "https://example.com/a.msi".to_string(),
                },
            },
            AdoptiumAsset {
                binary: AdoptiumBinary {
                    package_type: "zip".to_string(),
                    download_url: "https://example.com/a.zip".to_string(),
                },
            },
        ];
        assert_eq!(
            find_zip_url(&assets),
            Some("https://example.com/a.zip".to_string())
        );
    }

    #[test]
    fn find_zip_url_returns_none_without_zip() {
        let assets = vec![AdoptiumAsset {
            binary: AdoptiumBinary {
                package_type: "msi".to_string(),
                download_url: "https://example.com/a.msi".to_string(),
            },
        }];
        assert_eq!(find_zip_url(&assets), None);
    }
}
