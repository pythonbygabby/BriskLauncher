//! Per-world player allowlist (spec: "only approved players can join").
//!
//! Stored at `<data_root>/profiles/<Name>/allowlist.json` — never credentials.
//! Two kinds of players are supported:
//!
//! * **Java** — verified by the server's `online-mode=true` Mojang session
//!   check. They must own Minecraft: Java Edition on their Microsoft account.
//! * **Bedrock** (mobile / console) — verified by Geyser + Floodgate through
//!   Xbox Live. They only need the Xbox account that owns Minecraft: Bedrock
//!   Edition; no Java account is required.
//!
//! At session start Brisk writes `white-list` / `enforce-whitelist` to
//! `server.properties`, and once the server is ready it replays the allowlist
//! through the server console (`whitelist add` for Java, Floodgate's
//! `fwhitelist add` for Bedrock) and removes stale entries. The host's own
//! Java account is always allowed so Solo/Online auto-join never locks the
//! host out.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::profile_manager;

pub const ALLOWLIST_FILE: &str = "allowlist.json";
/// Floodgate's default `username-prefix` (see `patch_floodgate_config`).
pub const FLOODGATE_PREFIX: &str = ".";
pub const MAX_ALLOWLIST_ENTRIES: usize = 100;
const MAX_NAME_LEN: usize = 16;

/// One approved player. `platform` is `"java"` or `"bedrock"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowEntry {
    pub name: String,
    pub platform: String,
}

/// The allowlist for one world profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Allowlist {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub entries: Vec<AllowEntry>,
}

impl Default for Allowlist {
    fn default() -> Self {
        Self {
            enabled: false,
            entries: Vec::new(),
        }
    }
}

/// Path to a profile's allowlist file.
pub fn allowlist_path(data_root: &Path, profile: &str) -> PathBuf {
    profile_manager::profile_dir(data_root, profile).join(ALLOWLIST_FILE)
}

/// Load the allowlist for a profile. Missing/corrupt files mean "disabled".
pub fn load_allowlist(data_root: &Path, profile: &str) -> Allowlist {
    let path = allowlist_path(data_root, profile);
    let body = match fs::read_to_string(&path) {
        Ok(b) => b,
        Err(_) => return Allowlist::default(),
    };
    serde_json::from_str(&body).unwrap_or_default()
}

/// Normalize and validate one entry. Returns the canonical entry or a
/// user-friendly error.
pub fn normalize_entry(name: &str, platform: &str) -> Result<AllowEntry, String> {
    let platform = platform.trim().to_ascii_lowercase();
    if platform != "java" && platform != "bedrock" {
        return Err("Platform must be 'java' or 'bedrock'.".into());
    }

    let mut name = name.trim().to_string();
    if platform == "bedrock" {
        while let Some(stripped) = name.strip_prefix(FLOODGATE_PREFIX) {
            name = stripped.to_string();
        }
        // Collapse internal whitespace to single spaces (gamertags are shown
        // with spaces, Floodgate swaps them to `_` on the wire).
        name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > MAX_NAME_LEN {
            return Err("Bedrock gamertags must be 1–16 characters.".into());
        }
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-')
        {
            return Err(
                "Bedrock gamertags can only contain letters, numbers, spaces, hyphens, and underscores."
                    .into(),
            );
        }
        if !name.chars().any(|c| c.is_ascii_alphanumeric()) {
            return Err("Enter a valid Xbox gamertag.".into());
        }
    } else {
        if name.is_empty() || name.len() > MAX_NAME_LEN {
            return Err("Java usernames must be 1–16 characters.".into());
        }
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(
                "Java usernames can only contain letters, numbers, and underscores.".into(),
            );
        }
    }

    Ok(AllowEntry { name, platform })
}

/// Validate + de-duplicate a whole allowlist. Returns the cleaned list.
pub fn validate_allowlist(input: &Allowlist) -> Result<Allowlist, String> {
    if input.entries.len() > MAX_ALLOWLIST_ENTRIES {
        return Err(format!(
            "A world can allow up to {MAX_ALLOWLIST_ENTRIES} players."
        ));
    }
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut entries = Vec::with_capacity(input.entries.len());
    for raw in &input.entries {
        let entry = normalize_entry(&raw.name, &raw.platform)?;
        let key = (entry.platform.clone(), entry.name.to_ascii_lowercase());
        if seen.insert(key) {
            entries.push(entry);
        }
    }
    Ok(Allowlist {
        enabled: input.enabled,
        entries,
    })
}

/// Validate and persist the allowlist for an existing profile.
pub fn save_allowlist(
    data_root: &Path,
    profile: &str,
    input: &Allowlist,
) -> Result<Allowlist, String> {
    let dir = profile_manager::profile_dir(data_root, profile);
    if !dir.is_dir() {
        return Err(format!("World \"{profile}\" was not found."));
    }
    let cleaned = validate_allowlist(input)?;
    let body = serde_json::to_string_pretty(&cleaned)
        .map_err(|e| format!("Failed to serialize allowlist: {e}"))?;
    fs::write(dir.join(ALLOWLIST_FILE), body + "\n").map_err(|e| format!("{e}"))?;
    Ok(cleaned)
}

/// Force `white-list` and `enforce-whitelist` in `server.properties` so the
/// server enforces the allowlist from boot (never touches `online-mode`).
pub fn write_whitelist_properties(server_dir: &Path, enabled: bool) -> Result<(), String> {
    let path = server_dir.join("server.properties");
    let existing = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("Could not read server.properties: {err}")),
    };
    let patched = patch_whitelist_properties(&existing, enabled);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
        }
    }
    fs::write(&path, patched).map_err(|e| format!("Could not write server.properties: {e}"))
}

/// Pure line-based patch used by `write_whitelist_properties` (also tested).
pub fn patch_whitelist_properties(contents: &str, enabled: bool) -> String {
    let value = if enabled { "true" } else { "false" };
    let mut out: Vec<String> = Vec::new();
    let mut wrote_white_list = false;
    let mut wrote_enforce = false;

    for line in contents.lines() {
        let key = line
            .trim_start()
            .split_once('=')
            .map(|(key, _)| key.trim())
            .unwrap_or("");
        match key {
            "white-list" | "white_list" => {
                if !wrote_white_list {
                    out.push(format!("white-list={value}"));
                    wrote_white_list = true;
                }
                continue;
            }
            "enforce-whitelist" => {
                if !wrote_enforce {
                    out.push(format!("enforce-whitelist={value}"));
                    wrote_enforce = true;
                }
                continue;
            }
            _ => {}
        }
        out.push(line.to_string());
    }

    if !wrote_white_list {
        out.push(format!("white-list={value}"));
    }
    if !wrote_enforce {
        out.push(format!("enforce-whitelist={value}"));
    }

    let mut result = out.join("\n");
    result.push('\n');
    result
}

/// Escape/quote a gamertag for a server console command when it contains
/// spaces (Brigadier accepts quoted string arguments).
fn console_arg(name: &str) -> String {
    if name.contains(' ') {
        format!("\"{name}\"")
    } else {
        name.to_string()
    }
}

/// The allowlist commands Brisk replays once the server reports ready.
/// Returns an empty list when the allowlist is disabled.
pub fn session_whitelist_commands(
    allowlist: &Allowlist,
    host_username: Option<&str>,
) -> Vec<String> {
    if !allowlist.enabled {
        return Vec::new();
    }
    let mut cmds = Vec::new();
    if let Some(host) = host_username {
        let host = host.trim();
        if !host.is_empty() {
            cmds.push(format!("whitelist add {}", console_arg(host)));
        }
    }
    for entry in &allowlist.entries {
        if entry.platform == "bedrock" {
            cmds.push(format!("fwhitelist add {}", console_arg(&entry.name)));
        } else {
            cmds.push(format!("whitelist add {}", console_arg(&entry.name)));
        }
    }
    cmds
}

/// Parse the `name` fields out of the server's `whitelist.json`.
pub fn parse_whitelist_names(json: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct RawEntry {
        name: String,
    }
    serde_json::from_str::<Vec<RawEntry>>(json)
        .map(|entries| entries.into_iter().map(|e| e.name).collect())
        .unwrap_or_default()
}

/// Compare a whitelist.json name against the allowlist. Floodgate names carry
/// the `.` prefix and use `_` for spaces.
fn whitelist_name_allowed(name: &str, allowlist: &Allowlist, host_username: Option<&str>) -> bool {
    if let Some(stripped) = name.strip_prefix(FLOODGATE_PREFIX) {
        let normalized = stripped.replace('_', " ").to_ascii_lowercase();
        let normalized_underscore = stripped.to_ascii_lowercase();
        return allowlist.entries.iter().any(|entry| {
            if entry.platform != "bedrock" {
                return false;
            }
            let candidate = entry.name.to_ascii_lowercase();
            candidate == normalized || candidate.replace(' ', "_") == normalized_underscore
        });
    }
    if let Some(host) = host_username {
        if name.eq_ignore_ascii_case(host.trim()) {
            return true;
        }
    }
    allowlist.entries.iter().any(|entry| {
        entry.platform == "java" && entry.name.eq_ignore_ascii_case(name)
    })
}

/// Removal commands for entries in `whitelist.json` that are no longer in the
/// allowlist (and are not the host).
pub fn stale_whitelist_commands(
    existing_whitelist_json: &str,
    allowlist: &Allowlist,
    host_username: Option<&str>,
) -> Vec<String> {
    if !allowlist.enabled {
        return Vec::new();
    }
    let mut cmds = Vec::new();
    for name in parse_whitelist_names(existing_whitelist_json) {
        if whitelist_name_allowed(&name, allowlist, host_username) {
            continue;
        }
        if let Some(stripped) = name.strip_prefix(FLOODGATE_PREFIX) {
            cmds.push(format!("fwhitelist remove {}", console_arg(stripped)));
        } else {
            cmds.push(format!("whitelist remove {}", console_arg(&name)));
        }
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_java_and_bedrock_names() {
        assert_eq!(
            normalize_entry("  Notch ", "java").unwrap(),
            AllowEntry {
                name: "Notch".into(),
                platform: "java".into()
            }
        );
        assert!(normalize_entry("Notch!", "java").is_err());
        assert!(normalize_entry("", "java").is_err());
        assert!(normalize_entry("a".repeat(17).as_str(), "java").is_err());

        let bedrock = normalize_entry(".Some Gamer", "bedrock").unwrap();
        assert_eq!(bedrock.name, "Some Gamer");
        assert_eq!(bedrock.platform, "bedrock");
        assert!(normalize_entry("bad@tag", "bedrock").is_err());
        assert!(normalize_entry("x", "switch").is_err());
    }

    #[test]
    fn save_and_load_roundtrip_with_validation() {
        let root = std::env::temp_dir().join(format!(
            "brisk_allowlist_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let profile_dir = profile_manager::profile_dir(&root, "Cabin");
        fs::create_dir_all(&profile_dir).unwrap();

        // Missing file defaults to disabled.
        assert_eq!(load_allowlist(&root, "Cabin"), Allowlist::default());

        let saved = save_allowlist(
            &root,
            "Cabin",
            &Allowlist {
                enabled: true,
                entries: vec![
                    AllowEntry {
                        name: "notch".into(),
                        platform: "java".into(),
                    },
                    // Duplicate (case-insensitive) is collapsed.
                    AllowEntry {
                        name: "Notch".into(),
                        platform: "java".into(),
                    },
                    AllowEntry {
                        name: "BedrockBuddy".into(),
                        platform: "bedrock".into(),
                    },
                ],
            },
        )
        .unwrap();
        assert_eq!(saved.entries.len(), 2);
        assert!(saved.enabled);

        let loaded = load_allowlist(&root, "Cabin");
        assert_eq!(loaded, saved);

        // Invalid entries are rejected without writing.
        assert!(save_allowlist(
            &root,
            "Cabin",
            &Allowlist {
                enabled: true,
                entries: vec![AllowEntry {
                    name: "bad name".into(),
                    platform: "java".into(),
                }],
            }
        )
        .is_err());

        // Unknown profile is rejected.
        assert!(save_allowlist(&root, "Missing", &Allowlist::default()).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn whitelist_commands_cover_host_java_and_bedrock() {
        let allowlist = Allowlist {
            enabled: true,
            entries: vec![
                AllowEntry {
                    name: "Alex".into(),
                    platform: "java".into(),
                },
                AllowEntry {
                    name: "Some Gamer".into(),
                    platform: "bedrock".into(),
                },
            ],
        };
        let cmds = session_whitelist_commands(&allowlist, Some("HostUser"));
        assert_eq!(
            cmds,
            vec![
                "whitelist add HostUser".to_string(),
                "whitelist add Alex".to_string(),
                "fwhitelist add \"Some Gamer\"".to_string(),
            ]
        );

        let disabled = Allowlist {
            enabled: false,
            entries: allowlist.entries.clone(),
        };
        assert!(session_whitelist_commands(&disabled, Some("HostUser")).is_empty());
    }

    #[test]
    fn stale_whitelist_entries_are_removed_but_host_and_approved_kept() {
        let allowlist = Allowlist {
            enabled: true,
            entries: vec![
                AllowEntry {
                    name: "Alex".into(),
                    platform: "java".into(),
                },
                AllowEntry {
                    name: "Some Gamer".into(),
                    platform: "bedrock".into(),
                },
            ],
        };
        let existing = r#"[
            {"uuid":"1","name":"HostUser"},
            {"uuid":"2","name":"Alex"},
            {"uuid":"3","name":"OldFriend"},
            {"uuid":"4","name":".Some_Gamer"},
            {"uuid":"5","name":".RemovedBedrock"}
        ]"#;
        let cmds = stale_whitelist_commands(existing, &allowlist, Some("HostUser"));
        assert_eq!(
            cmds,
            vec![
                "whitelist remove OldFriend".to_string(),
                "fwhitelist remove RemovedBedrock".to_string(),
            ]
        );

        let disabled = Allowlist {
            enabled: false,
            entries: Vec::new(),
        };
        assert!(stale_whitelist_commands(existing, &disabled, None).is_empty());
    }

    #[test]
    fn properties_patch_sets_whitelist_and_preserves_online_mode() {
        let original = "online-mode=true\nwhite-list=false\nmotd=Hello\n";
        let enabled = patch_whitelist_properties(original, true);
        assert!(enabled.contains("online-mode=true"));
        assert!(enabled.contains("white-list=true"));
        assert!(enabled.contains("enforce-whitelist=true"));
        assert!(enabled.contains("motd=Hello"));
        assert_eq!(enabled.matches("white-list=").count(), 1);

        let disabled = patch_whitelist_properties(&enabled, false);
        assert!(disabled.contains("white-list=false"));
        assert!(disabled.contains("enforce-whitelist=false"));
        assert!(disabled.contains("online-mode=true"));

        // Missing keys are appended on an empty file.
        let fresh = patch_whitelist_properties("", true);
        assert!(fresh.contains("white-list=true"));
        assert!(fresh.contains("enforce-whitelist=true"));
    }
}
