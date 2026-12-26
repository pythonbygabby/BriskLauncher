//! Brand strings, policy text, and shared constants.
//! This file is the single source of truth for the non-affiliation disclaimer
//! shown in the README, the launcher UI, and the website.

pub const APP_NAME: &str = "Brisk Launcher";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Must stay character-for-character identical to the blockquote in README.md
/// (spec §0.2).
pub const DISCLAIMER: &str = "Brisk Launcher is an independent project and is not affiliated with, endorsed by, or associated with Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Synergies AB. Brisk Launcher does not distribute Minecraft game files; it launches the game using the player's own legitimately owned Microsoft account.";

pub const PROJECT_URL: &str = "https://github.com/pythonbygabby/BriskLauncher";
pub const LICENSE_URL: &str = "https://github.com/pythonbygabby/BriskLauncher/blob/main/LICENSE";

/// Default Minecraft version offered when creating a new profile.
/// Phase 3 replaces this with the live version manifest from piston-meta.
pub const DEFAULT_MC_VERSION: &str = "1.21.4";

/// RAM allocation bounds for a profile (gigabytes).
pub const RAM_MIN_GB: u8 = 2;
pub const RAM_MAX_GB: u8 = 16;
pub const RAM_DEFAULT_GB: u8 = 4;

pub const MAX_PROFILE_NAME_LEN: usize = 40;

/// Limits for player-supplied world snapshots (PNG / JPEG / WebP).
pub const MAX_SNAPSHOT_BYTES: usize = 12 * 1024 * 1024;
pub const MAX_SNAPSHOTS_PER_WORLD: usize = 24;
