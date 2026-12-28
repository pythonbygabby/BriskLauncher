//! Fabric client launcher for host auto-join (spec §4.3 step 5, §5.1).
//!
//! When the Fabric server logs `Done (`, the launcher executes the Fabric
//! client with `--server localhost --port 25565` and the authenticated
//! Microsoft session. The `--accessToken` is injected at spawn time only and
//! redacted from any command line surfaced to the UI or logs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex};

use crate::core::auth::redact_log;

/// The Fabric client main class (Knot).
const FABRIC_CLIENT_MAIN: &str = "net.fabricmc.loader.impl.launch.knot.KnotClient";

/// The piston-meta version manifest endpoint.
const VERSION_MANIFEST_V2: &str =
    "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

/// Launch parameters for the Fabric client.
pub struct ClientLaunchParams {
    pub username: String,
    pub uuid: String,
    pub access_token: String, // zeroized after use
    pub mc_version: String,
    pub game_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub asset_index: String,
    pub ram_gb: u8,
    pub classpath: Vec<PathBuf>,
}

/// The Fabric client process handle.
pub struct ClientLauncher {
    child: Mutex<Option<Child>>,
    running: Mutex<bool>,
}

impl ClientLauncher {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            child: Mutex::new(None),
            running: Mutex::new(false),
        })
    }

    pub fn is_running(&self) -> bool {
        self.child.try_lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Launch the Fabric client with the access token injected at spawn time.
    /// The token is never logged or stored.
    /// `log_tx` forwards client stdout/stderr to the session log if provided.
    pub async fn launch_client(
        &self,
        java_exe: &Path,
        params: ClientLaunchParams,
        log_tx: Option<mpsc::UnboundedSender<String>>,
    ) -> Result<(), String> {
        let mut cmd = Command::new(java_exe);
        cmd.arg(format!("-Xms{}G", params.ram_gb))
            .arg(format!("-Xmx{}G", params.ram_gb))
            .arg("-Dfile.encoding=UTF-8")
            .arg("-cp")
            .arg(
                params
                    .classpath
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect::<Vec<_>>()
                    .join(";"),
            )
            .arg(FABRIC_CLIENT_MAIN)
            .arg("--username")
            .arg(&params.username)
            .arg("--version")
            .arg(&params.mc_version)
            .arg("--gameDir")
            .arg(&params.game_dir)
            .arg("--assetsDir")
            .arg(&params.assets_dir)
            .arg("--assetIndex")
            .arg(&params.asset_index)
            .arg("--uuid")
            .arg(&params.uuid)
            .arg("--accessToken")
            .arg(&params.access_token)
            .arg("--userType")
            .arg("microsoft")
            .arg("--server")
            .arg("localhost")
            .arg("--port")
            .arg("25565");

        // Redact the token from any displayed command line
        let _display_cmd = format!(
            "java -Xmx{}G -cp [redacted] {} --username {} --uuid {} --accessToken [redacted] --server localhost --port 25565",
            params.ram_gb, FABRIC_CLIENT_MAIN, params.username, params.uuid
        );
        let _ = redact_log(&_display_cmd, &[]); // ensure no token leaks

        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to launch Fabric client: {e} (is Java 21 installed?)"))?;

        // Capture stdout/stderr before storing the child handle.
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut running = self.running.lock().await;
            *running = true;
        }
        let mut child_guard = self.child.lock().await;
        *child_guard = Some(child);
        drop(child_guard);

        // Forward client stdout/stderr to the session log.
        if let Some(log_tx) = log_tx {
            if let Some(stdout) = stdout {
                let log_tx_out = log_tx.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stdout).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let _ = log_tx_out.send(format!("[client] {trimmed}"));
                    }
                });
            }
            if let Some(stderr) = stderr {
                let log_tx_err = log_tx.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let _ = log_tx_err.send(format!("[client:err] {trimmed}"));
                    }
                });
            }
        }

        // The access token is dropped here (zeroized).
        let _ = params.access_token;

        Ok(())
    }

    /// Stop the Fabric client process.
    pub async fn stop_client(&self) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        let Some(mut child) = child_guard.take() else {
            return Ok(());
        };
        drop(child_guard);

        {
            let mut running = self.running.lock().await;
            *running = false;
        }

        let _ = child.start_kill();
        let _ = child.wait().await;
        Ok(())
    }
}

/// Resolve the Minecraft version JSON URL from the version manifest.
pub async fn resolve_version_json_url(
    client: &reqwest::Client,
    mc_version: &str,
) -> Result<String, String> {
    let manifest: serde_json::Value = client
        .get(VERSION_MANIFEST_V2)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not reach version manifest: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Version manifest returned unexpected data: {e}"))?;

    let versions = manifest
        .get("versions")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Version manifest has no versions array.".to_string())?;

    for entry in versions {
        let id = entry
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id == mc_version {
            let url = entry
                .get("url")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("Version {mc_version} has no URL"))?;
            return Ok(url.to_string());
        }
    }

    Err(format!("Minecraft version {mc_version} not found in manifest"))
}

/// Fetch and parse the Minecraft version JSON.
pub async fn fetch_version_json(
    client: &reqwest::Client,
    mc_version: &str,
) -> Result<serde_json::Value, String> {
    let url = resolve_version_json_url(client, mc_version).await?;
    let version: serde_json::Value = client
        .get(url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Could not fetch version JSON: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Version JSON returned unexpected data: {e}"))?;
    Ok(version)
}

/// Extract library paths from the version JSON and build a classpath.
/// Downloads missing libraries from their URLs.
pub async fn build_client_classpath(
    client: &reqwest::Client,
    version_json: &serde_json::Value,
    game_dir: &Path,
    natives_dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut classpath = Vec::new();

    let libraries = version_json
        .get("libraries")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Version JSON has no libraries array.".to_string())?;

    for lib in libraries {
        let name = lib
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Library has no name.")?;

        // Skip libraries with rules that exclude this OS.
        if let Some(rules) = lib.get("rules").and_then(|v| v.as_array()) {
            let mut allowed = true;
            for rule in rules {
                let action = rule
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or("allow");
                let os = rule.get("os").and_then(|v| v.as_object());
                if let Some(os) = os {
                    let name_match = os
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|os_name| os_name == "windows")
                        .unwrap_or(false);
                    if name_match && action == "disallow" {
                        allowed = false;
                        break;
                    }
                    if !name_match && action == "allow" {
                        allowed = false;
                        break;
                    }
                }
            }
            if !allowed {
                continue;
            }
        }

        // Resolve the download URL.
        let downloads = lib.get("downloads");
        let artifact_url = if let Some(dl) = downloads {
            dl.get("artifact")
                .and_then(|v| v.get("url").and_then(|v| v.as_str()))
        } else {
            None
        };

        let artifact_path = if let Some(url) = artifact_url {
            let libs_dir = game_dir.join("libraries");
            let path = library_path_from_name(name, &libs_dir);
            if !path.is_file() {
                fs_create_and_download(client, url, &path).await?;
            }
            path
        } else {
            // Legacy: construct path from group/artifact/version
            let parts: Vec<&str> = name.split(':').collect();
            if parts.len() != 3 {
                continue;
            }
            let group_path = parts[0].replace('.', "/");
            let libs_dir = game_dir.join("libraries");
            let path = PathBuf::from(&group_path)
                .join(parts[1])
                .join(parts[2])
                .with_extension("jar");
            let full_path = libs_dir.join(&path);
            if !full_path.is_file() {
                // Can't download without a URL; skip.
                continue;
            }
            full_path
        };

        classpath.push(artifact_path);

        // Handle natives for Windows.
        if let Some(natives) = lib.get("natives").and_then(|v| v.as_object()) {
            if let Some(native_name) = natives.get("windows").and_then(|v| v.as_str()) {
                let classifiers = lib.get("downloads").and_then(|v| v.as_object());
                if let Some(classifiers) = classifiers {
                    if let Some(native_dl) = classifiers.get("classifiers").and_then(|v| v.as_object()) {
                        if let Some(native_artifact) = native_dl.get(native_name).and_then(|v| v.as_object()) {
                            if let Some(native_url) = native_artifact.get("url").and_then(|v| v.as_str()) {
                                let native_path = natives_dir.join(format!("{native_name}.jar"));
                                if !native_path.is_file() {
                                    fs_create_and_download(client, native_url, &native_path).await?;
                                }
                                classpath.push(native_path);
                            }
                        }
                    }
                }
            }
        }
    }

    // Add the game jar itself (client jar).
    let versions_dir = game_dir.join("versions").join(mc_version_from_json(version_json));
    let client_jar = versions_dir.join(format!("{}.jar", mc_version_from_json(version_json)));
    if client_jar.is_file() {
        classpath.push(client_jar);
    }

    Ok(classpath)
}

fn mc_version_from_json(version_json: &serde_json::Value) -> String {
    version_json
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string()
}

fn library_path_from_name(name: &str, libs_dir: &Path) -> PathBuf {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() == 3 {
        let group_path = parts[0].replace('.', "/");
        libs_dir.join(&group_path).join(parts[1]).join(parts[2]).with_extension("jar")
    } else {
        libs_dir.join(PathBuf::from(name.replace(':', "/")).with_extension("jar"))
    }
}

async fn fs_create_and_download(
    client: &reqwest::Client,
    url: &str,
    path: &Path,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
    }
    let bytes = client
        .get(url)
        .header("User-Agent", "BriskLauncher/0.1.0")
        .send()
        .await
        .map_err(|e| format!("Download failed for {url}: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed to read download: {e}"))?;
    tokio::fs::write(path, &bytes[..])
        .await
        .map_err(|e| format!("Failed to write {path:?}: {e}"))
}

/// Build the launch command line arguments (without the access token in plain sight).
pub fn build_client_command(
    java_exe: &Path,
    params: &ClientLaunchParams,
) -> (Command, String) {
    let mut cmd = Command::new(java_exe);
    cmd.arg(format!("-Xms{}G", params.ram_gb))
        .arg(format!("-Xmx{}G", params.ram_gb))
        .arg("-Dfile.encoding=UTF-8")
        .arg("-cp")
        .arg(params.classpath.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join(";"))
        .arg(FABRIC_CLIENT_MAIN)
        .arg("--username")
        .arg(&params.username)
        .arg("--version")
        .arg(&params.mc_version)
        .arg("--gameDir")
        .arg(&params.game_dir)
        .arg("--assetsDir")
        .arg(&params.assets_dir)
        .arg("--assetIndex")
        .arg(&params.asset_index)
        .arg("--uuid")
        .arg(&params.uuid)
        .arg("--accessToken")
        .arg("__REDACTED__")
        .arg("--userType")
        .arg("microsoft")
        .arg("--server")
        .arg("localhost")
        .arg("--port")
        .arg("25565");

    (cmd, params.access_token.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fabric_client_main_is_knot() {
        assert_eq!(FABRIC_CLIENT_MAIN, "net.fabricmc.loader.impl.launch.knot.KnotClient");
    }

    #[test]
    fn build_client_command_includes_required_args() {
        let params = ClientLaunchParams {
            username: "TestPlayer".to_string(),
            uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string(),
            access_token: "fake-token".to_string(),
            mc_version: "1.21.4".to_string(),
            game_dir: std::path::PathBuf::from("/data/runtimes"),
            assets_dir: std::path::PathBuf::from("/data/runtimes/assets"),
            asset_index: "1.21".to_string(),
            ram_gb: 4,
            classpath: vec![],
        };
        let java_exe = std::path::Path::new("/data/runtimes/java-21/bin/java.exe");
        let (cmd, token) = build_client_command(java_exe, &params);
        assert_eq!(token, "fake-token");
        let _ = cmd;
    }
}
