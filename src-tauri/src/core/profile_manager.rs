//! World Profile persistence (spec §2.1, §4.1).
//!
//! Each profile is a self-contained folder under `<data_root>/profiles/<Name>/`
//! with a `profile.json` file. Profiles never contain credentials or tokens;
//! those live exclusively behind the auth module (Phase 2).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::constants::{MAX_PROFILE_NAME_LEN, RAM_MAX_GB, RAM_MIN_GB};

pub const PROFILES_DIR: &str = "profiles";
pub const PROFILE_FILE: &str = "profile.json";

/// A saved world profile as stored in `profile.json`.
///
/// Field names are serialized as camelCase to match the TypeScript DTO in
/// `src/lib/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub mc_version: String,
    /// Empty string means "let the launcher resolve the latest stable loader".
    #[serde(default)]
    pub fabric_version: String,
    pub ram_gb: u8,
    pub crossplay_enabled: bool,
    /// Unix timestamp in seconds. Plenty for ordering profiles.
    pub created_at: u64,
}

/// Fields accepted when creating a profile. `createdAt` is assigned by us.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProfileInput {
    pub name: String,
    pub mc_version: String,
    #[serde(default)]
    pub fabric_version: String,
    pub ram_gb: u8,
    pub crossplay_enabled: bool,
}

/// Fields accepted when updating a profile. Changing `newName` renames the
/// backing folder; `createdAt` is preserved.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileInput {
    #[serde(default)]
    pub new_name: Option<String>,
    pub mc_version: String,
    #[serde(default)]
    pub fabric_version: String,
    pub ram_gb: u8,
    pub crossplay_enabled: bool,
}

#[derive(Debug)]
pub enum ProfileError {
    InvalidName(String),
    InvalidVersion(String),
    InvalidFabricVersion(String),
    InvalidRam(u8),
    AlreadyExists(String),
    NotFound(String),
    Io(io::Error),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::InvalidName(msg) => write!(f, "{msg}"),
            ProfileError::InvalidVersion(msg) => write!(f, "{msg}"),
            ProfileError::InvalidFabricVersion(msg) => write!(f, "{msg}"),
            ProfileError::InvalidRam(gb) => write!(
                f,
                "RAM must be between {RAM_MIN_GB} GB and {RAM_MAX_GB} GB (got {gb} GB)."
            ),
            ProfileError::AlreadyExists(name) => {
                write!(f, "A world named \"{name}\" already exists.")
            }
            ProfileError::NotFound(name) => write!(f, "World \"{name}\" was not found."),
            ProfileError::Io(err) => write!(f, "File system error: {err}"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<io::Error> for ProfileError {
    fn from(err: io::Error) -> Self {
        ProfileError::Io(err)
    }
}

/// `<data_root>/profiles`
pub fn profiles_root(data_root: &Path) -> PathBuf {
    data_root.join(PROFILES_DIR)
}

/// Folder that backs a profile (call only with a validated/existing name).
pub fn profile_dir(data_root: &Path, name: &str) -> PathBuf {
    profiles_root(data_root).join(name)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn validate_name(raw: &str) -> Result<String, ProfileError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ProfileError::InvalidName(
            "World name cannot be empty.".into(),
        ));
    }
    if name.chars().count() > MAX_PROFILE_NAME_LEN {
        return Err(ProfileError::InvalidName(format!(
            "World name must be {MAX_PROFILE_NAME_LEN} characters or fewer."
        )));
    }
    let invalid_char = |c: char| {
        c.is_control()
            || matches!(
                c,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '.'
            )
    };
    // Dots are rejected outright: it rules out "." / ".." traversal, trailing
    // dots, and Windows short-name quirks in one go.
    if name.chars().any(invalid_char) {
        return Err(ProfileError::InvalidName(
            "World name can't contain / \\ : * ? \" < > | or dots.".into(),
        ));
    }
    if is_windows_reserved(name) {
        return Err(ProfileError::InvalidName(format!(
            "\"{name}\" is a reserved name on Windows. Pick another."
        )));
    }
    Ok(name.to_string())
}

fn is_windows_reserved(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && (b'1'..=b'9').contains(&bytes[3])
}

fn validate_mc_version(raw: &str) -> Result<String, ProfileError> {
    let v = raw.trim();
    if v.is_empty() {
        return Err(ProfileError::InvalidVersion(
            "Minecraft version cannot be empty.".into(),
        ));
    }
    if v.len() > 32
        || !v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(ProfileError::InvalidVersion(
            "Minecraft version contains invalid characters (example: 1.21.4).".into(),
        ));
    }
    Ok(v.to_string())
}

fn validate_fabric_version(raw: &str) -> Result<String, ProfileError> {
    let v = raw.trim();
    if v.is_empty() {
        return Ok(String::new());
    }
    if v.len() > 40
        || !v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    {
        return Err(ProfileError::InvalidFabricVersion(
            "Fabric loader version contains invalid characters.".into(),
        ));
    }
    Ok(v.to_string())
}

fn validate_ram(ram_gb: u8) -> Result<(), ProfileError> {
    if (RAM_MIN_GB..=RAM_MAX_GB).contains(&ram_gb) {
        Ok(())
    } else {
        Err(ProfileError::InvalidRam(ram_gb))
    }
}

fn read_profile(path: &Path) -> Option<Profile> {
    let body = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Profile>(&body).ok()
}

fn write_profile(dir: &Path, profile: &Profile) -> Result<(), ProfileError> {
    let mut body = serde_json::to_string_pretty(profile)
        .map_err(|e| ProfileError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))?;
    body.push('\n');
    fs::write(dir.join(PROFILE_FILE), body)?;
    Ok(())
}

fn names_match(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// List all valid profiles, oldest first. Unreadable/corrupt profile folders
/// are skipped so one bad folder never hides the rest of the user's worlds.
pub fn list_profiles(data_root: &Path) -> Result<Vec<Profile>, ProfileError> {
    let root = profiles_root(data_root);
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut profiles = Vec::new();
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(profile) = read_profile(&entry.path().join(PROFILE_FILE)) {
            profiles.push(profile);
        }
    }
    profiles.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    Ok(profiles)
}

/// Create a new profile folder and its `profile.json`.
pub fn create_profile(data_root: &Path, input: NewProfileInput) -> Result<Profile, ProfileError> {
    let name = validate_name(&input.name)?;
    let mc_version = validate_mc_version(&input.mc_version)?;
    let fabric_version = validate_fabric_version(&input.fabric_version)?;
    validate_ram(input.ram_gb)?;

    if list_profiles(data_root)?
        .iter()
        .any(|p| names_match(&p.name, &name))
    {
        return Err(ProfileError::AlreadyExists(name));
    }

    let dir = profile_dir(data_root, &name);
    if dir.exists() {
        return Err(ProfileError::AlreadyExists(name));
    }

    fs::create_dir_all(dir.join("server"))?;
    fs::create_dir_all(dir.join("client_mods"))?;

    let profile = Profile {
        name,
        mc_version,
        fabric_version,
        ram_gb: input.ram_gb,
        crossplay_enabled: input.crossplay_enabled,
        created_at: now_unix(),
    };

    if let Err(err) = write_profile(&dir, &profile) {
        // Best-effort rollback so a half-created profile never lingers.
        let _ = fs::remove_dir_all(&dir);
        return Err(err);
    }
    Ok(profile)
}

/// Update an existing profile. If `newName` is supplied the profile folder is
/// renamed on disk and `createdAt` is preserved.
pub fn update_profile(
    data_root: &Path,
    current_name: &str,
    input: UpdateProfileInput,
) -> Result<Profile, ProfileError> {
    let current_name = current_name.trim();
    let current = list_profiles(data_root)?
        .into_iter()
        .find(|p| names_match(&p.name, current_name))
        .ok_or_else(|| ProfileError::NotFound(current_name.to_string()))?;

    let mc_version = validate_mc_version(&input.mc_version)?;
    let fabric_version = validate_fabric_version(&input.fabric_version)?;
    validate_ram(input.ram_gb)?;

    let target_name = match input.new_name.as_deref() {
        Some(raw) if raw.trim() != current.name => {
            let candidate = validate_name(raw)?;
            if list_profiles(data_root)?
                .iter()
                .any(|p| names_match(&p.name, &candidate) && !names_match(&p.name, &current.name))
            {
                return Err(ProfileError::AlreadyExists(candidate));
            }
            candidate
        }
        _ => current.name.clone(),
    };

    let src = profile_dir(data_root, &current.name);
    let dst = profile_dir(data_root, &target_name);

    if src != dst {
        // Case-only renames point at the same folder on Windows, so
        // `dst.exists()` is true there and must not be treated as a conflict.
        if !names_match(&current.name, &target_name) && dst.exists() {
            return Err(ProfileError::AlreadyExists(target_name));
        }
        rename_case_safe(&src, &dst, &current.name, &target_name)?;
    }

    let updated = Profile {
        name: target_name,
        mc_version,
        fabric_version,
        ram_gb: input.ram_gb,
        crossplay_enabled: input.crossplay_enabled,
        created_at: current.created_at,
    };
    write_profile(&dst, &updated)?;
    Ok(updated)
}

/// On Windows a rename that only changes letter case can be unreliable, so go
/// through a temporary sibling directory when the normalized names differ.
fn rename_case_safe(
    src: &Path,
    dst: &Path,
    current_name: &str,
    target_name: &str,
) -> Result<(), ProfileError> {
    if names_match(current_name, target_name) {
        let temp = dst
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("__brisk_rename_tmp_{}", now_unix()));
        fs::rename(src, &temp)?;
        fs::rename(&temp, dst)?;
    } else {
        fs::rename(src, dst)?;
    }
    Ok(())
}

/// Delete a profile folder (and all its worlds/mods) permanently.
pub fn delete_profile(data_root: &Path, name: &str) -> Result<(), ProfileError> {
    let name = name.trim();
    let existing = list_profiles(data_root)?
        .into_iter()
        .find(|p| names_match(&p.name, name))
        .ok_or_else(|| ProfileError::NotFound(name.to_string()))?;

    let dir = profile_dir(data_root, &existing.name);
    if !dir.is_dir() {
        return Err(ProfileError::NotFound(name.to_string()));
    }
    fs::remove_dir_all(&dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_input(name: &str) -> NewProfileInput {
        NewProfileInput {
            name: name.to_string(),
            mc_version: "1.21.4".into(),
            fabric_version: String::new(),
            ram_gb: 4,
            crossplay_enabled: true,
        }
    }

    #[test]
    fn create_list_update_delete_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let created = create_profile(root, new_input("Cozy Cabin")).unwrap();
        assert_eq!(created.name, "Cozy Cabin");
        assert_eq!(created.mc_version, "1.21.4");
        assert_eq!(created.ram_gb, 4);
        assert!(created.crossplay_enabled);
        assert!(created.created_at > 0);

        let dir = profile_dir(root, "Cozy Cabin");
        assert!(dir.join("server").is_dir());
        assert!(dir.join("client_mods").is_dir());
        assert!(dir.join("profile.json").is_file());

        let listed = list_profiles(root).unwrap();
        assert_eq!(listed, vec![created.clone()]);

        let updated = update_profile(
            root,
            "Cozy Cabin",
            UpdateProfileInput {
                new_name: Some("Snow Base".into()),
                mc_version: "1.21.4".into(),
                fabric_version: "0.16.9".into(),
                ram_gb: 8,
                crossplay_enabled: false,
            },
        )
        .unwrap();
        assert_eq!(updated.name, "Snow Base");
        assert_eq!(updated.ram_gb, 8);
        assert_eq!(updated.fabric_version, "0.16.9");
        assert!(!updated.crossplay_enabled);
        assert_eq!(updated.created_at, created.created_at);
        assert!(!dir.exists());
        assert!(profile_dir(root, "Snow Base").join("profile.json").is_file());

        delete_profile(root, "Snow Base").unwrap();
        assert!(list_profiles(root).unwrap().is_empty());
        assert!(!profile_dir(root, "Snow Base").exists());
    }

    #[test]
    fn duplicate_names_are_rejected_case_insensitively() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        create_profile(root, new_input("Base")).unwrap();
        let err = create_profile(root, new_input("base")).unwrap_err();
        assert!(matches!(err, ProfileError::AlreadyExists(_)));
    }

    #[test]
    fn rename_conflicts_and_noop_renames_are_handled() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        create_profile(root, new_input("First")).unwrap();
        create_profile(root, new_input("Second")).unwrap();

        let conflict = update_profile(
            root,
            "First",
            UpdateProfileInput {
                new_name: Some("second".into()),
                mc_version: "1.21.4".into(),
                fabric_version: String::new(),
                ram_gb: 4,
                crossplay_enabled: true,
            },
        )
        .unwrap_err();
        assert!(matches!(conflict, ProfileError::AlreadyExists(_)));

        let same = update_profile(
            root,
            "First",
            UpdateProfileInput {
                new_name: Some("First".into()),
                mc_version: "1.21.1".into(),
                fabric_version: String::new(),
                ram_gb: 6,
                crossplay_enabled: true,
            },
        )
        .unwrap();
        assert_eq!(same.name, "First");
        assert_eq!(same.mc_version, "1.21.1");
    }

    #[test]
    fn case_only_rename_works() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        create_profile(root, new_input("my world")).unwrap();
        let renamed = update_profile(
            root,
            "my world",
            UpdateProfileInput {
                new_name: Some("My World".into()),
                mc_version: "1.21.4".into(),
                fabric_version: String::new(),
                ram_gb: 4,
                crossplay_enabled: true,
            },
        )
        .unwrap();
        assert_eq!(renamed.name, "My World");
        let listed = list_profiles(root).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "My World");
    }

    #[test]
    fn invalid_names_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for bad in [
            "",
            "   ",
            "a/b",
            "a\\b",
            "..",
            "../escape",
            "trail.",
            "CON",
            "nul",
            "COM1",
            "lpt9",
            "has:colon",
            "em*ji",
            &"x".repeat(MAX_PROFILE_NAME_LEN + 1),
        ] {
            let err = create_profile(root, new_input(bad)).unwrap_err();
            assert!(
                matches!(err, ProfileError::InvalidName(_)),
                "expected name {bad:?} to be rejected, got {err:?}"
            );
        }
        // Nothing should have been created for rejected names.
        assert!(list_profiles(root).unwrap().is_empty());
    }

    #[test]
    fn ram_and_versions_are_validated() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let mut low = new_input("Low Ram");
        low.ram_gb = RAM_MIN_GB - 1;
        assert!(matches!(
            create_profile(root, low).unwrap_err(),
            ProfileError::InvalidRam(_)
        ));

        let mut high = new_input("High Ram");
        high.ram_gb = RAM_MAX_GB + 1;
        assert!(matches!(
            create_profile(root, high).unwrap_err(),
            ProfileError::InvalidRam(_)
        ));

        let mut bad_version = new_input("Bad Version");
        bad_version.mc_version = "1.21; rm -rf".into();
        assert!(matches!(
            create_profile(root, bad_version).unwrap_err(),
            ProfileError::InvalidVersion(_)
        ));

        let mut bad_fabric = new_input("Bad Fabric");
        bad_fabric.fabric_version = "0.16 / latest".into();
        assert!(matches!(
            create_profile(root, bad_fabric).unwrap_err(),
            ProfileError::InvalidFabricVersion(_)
        ));
    }

    #[test]
    fn persisted_json_never_contains_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        create_profile(root, new_input("Private Check")).unwrap();
        let body = fs::read_to_string(profile_dir(root, "Private Check").join(PROFILE_FILE)).unwrap();
        let lowered = body.to_ascii_lowercase();
        for forbidden in ["token", "refresh", "access", "password", "secret"] {
            assert!(
                !lowered.contains(forbidden),
                "profile.json must not contain {forbidden:?}: {body}"
            );
        }
        // And the JSON round-trips into the typed struct.
        let parsed: Profile = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed.name, "Private Check");
    }

    #[test]
    fn missing_profile_operations_return_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        assert!(matches!(
            delete_profile(root, "Ghost").unwrap_err(),
            ProfileError::NotFound(_)
        ));
        assert!(matches!(
            update_profile(
                root,
                "Ghost",
                UpdateProfileInput {
                    new_name: None,
                    mc_version: "1.21.4".into(),
                    fabric_version: String::new(),
                    ram_gb: 4,
                    crossplay_enabled: true,
                }
            )
            .unwrap_err(),
            ProfileError::NotFound(_)
        ));
    }

    #[test]
    fn corrupt_profile_folders_are_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        create_profile(root, new_input("Good")).unwrap();
        fs::create_dir_all(profiles_root(root).join("Broken")).unwrap();
        fs::write(profiles_root(root).join("Broken").join(PROFILE_FILE), "{not json").unwrap();

        let listed = list_profiles(root).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Good");
    }
}
