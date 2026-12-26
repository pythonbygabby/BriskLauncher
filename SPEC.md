# Brisk Launcher — Master Engineering & Vibecoding Specification

**Cross-Play Session-Hosted Minecraft Launcher**

Complete Feature Specification, System Architecture, Module Blueprints, and Step-by-Step Build Directions for a Public Windows Desktop Launcher Supporting Java, Mobile, and Console Multiplayer.

**Version 2.0 (Brand-Protected Revision)** · Supersedes v1.0 "CrossPlayLauncher"

| | | |
|---|---|---|
| **PRIMARY STACK** | **CORE ENGINE** | **CROSS-PLAY BRIDGE** | **DISTRIBUTION** |
| Python 3.11+ & CustomTkinter | minecraft-launcher-lib + Fabric | Geyser + Floodgate + MCXboxBroadcast | Standalone Windows `.exe` |

---

## 0. Brand, Legal & Authentication Policy (Read First)

### 0.1 Identity

- **Product / brand name:** Brisk Launcher
- **Repository / GitHub organization:** `BriskLauncher` (root project folder `BriskLauncher/`)
- **Domains:** `brisklauncher.gg` (primary) and `brisklauncher.com`
- **Legal entity (future):** a broader studio name such as *Brisk Interactive Ltd* or *Brisk Labs* holds the company; **Brisk Launcher** remains the product/trademark name.
- **Handles:** secure matching Discord, X/Twitter, and YouTube handles before any public announcement.

### 0.2 Non-Affiliation Disclaimer

This notice must appear verbatim in (a) the GitHub README, (b) the website footer, (c) the launcher's first-run screen, and (d) the launcher's About / Legal view:

> Brisk Launcher is an independent project and is not affiliated with, endorsed by, or associated with Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Synergies AB. Brisk Launcher does not distribute Minecraft game files; it launches the game using the player's own legitimately owned Microsoft account.

Branding rules that follow from this:

- Do **not** use the Minecraft logo, wordmark, splash art, Creeper face, or any Mojang/Microsoft artwork as the app icon, logo, or site identity. Use an original Brisk Launcher mark.
- Refer to "Minecraft" only nominatively (e.g., "Brisk Launcher launches Minecraft: Java Edition"). Do not put "Minecraft" first in the product name or claim endorsement.
- Do not bundle or redistribute Minecraft client/server jars, assets, or libraries in the installer; `minecraft-launcher-lib` downloads them at first run directly from official sources on the user's machine.

### 0.3 Authentication Policy — Official Microsoft OAuth 2.0 Only

Brisk Launcher authenticates players **exclusively** through the official Microsoft OAuth 2.0 flow (via `minecraft-launcher-lib`'s Microsoft login module). This is a hard product rule, not a feature toggle.

**Required:**

- Sign-in opens the official Microsoft authorization page (browser or device-code flow). Brisk Launcher never sees or stores the player's Microsoft password.
- Access tokens stay in memory; refresh tokens are persisted per Windows user with OS-level protection (Windows DPAPI / Credential Manager).
- Tokens and device codes are never written to logs, console views, crash reports, or `profile.json`.
- The Fabric server always runs with `online-mode=true` and authenticates Java players against Mojang session servers; Bedrock players are authenticated by Geyser/Floodgate (`auth-type: floodgate`).
- A profile cannot start a session without a valid, ownership-verified Microsoft account.

**Prohibited (must not be implemented, stubbed, planned, or exposed in UI):**

- Offline / "cracked" accounts, custom username entry, deterministic offline UUIDs, `token: "0"` profiles.
- Setting `online-mode=false` in `server.properties`, or any `auth-type` other than `floodgate`.
- Any code path, config option, hidden flag, or extension slot that bypasses Microsoft authentication.

**Why this is non-negotiable:** offline-mode servers and cracked-account launchers violate the Minecraft EULA / Usage Guidelines, invite takedown action against the brand and repository, and expose hosts to impersonation and griefing. Official auth is also the trust signal that makes players and partners comfortable installing the `.exe`.

> **Removed from v1.0:** the "IDE Extension Slot: Custom Account & Cracked / Offline Support Module" (old §2.5 and old Phase 2) has been deleted in full. Any implementation that already contains it must strip it before release.

---

## 1. Product Vision & Executive Summary

The goal of this project is to build a public, standalone Windows desktop application (`.exe`) that eliminates the technical friction of cross-platform Minecraft multiplayer. Instead of forcing players to rent external servers, configure router port-forwarding, or manually troubleshoot incompatible mods, this launcher turns the host's PC into a one-click, persistent multiplayer session host.

When a host clicks **Start Session** on a saved World Profile, the application silently spins up an isolated, locally saved Fabric server in the background, opens a public TCP/UDP internet tunnel, broadcasts the session to Xbox/Bedrock Friends lists, and automatically connects the host's Java Edition client directly into the world.

| Platform / Client | Connection Mechanism | Required Bridge Layer | User Experience |
|---|---|---|---|
| Host PC (Java Edition) | Direct local loop (`localhost:25565`) | Native Fabric Client + Client Mods | Auto-launches straight into the active world upon server boot. |
| Online Friends (Java PC) | Public TCP Tunnel (playit.gg) | Vanilla/Fabric Multiplayer | Pastes one-click copied server address into Multiplayer menu. |
| Online Friends (Mobile iOS/Android) | Public UDP Tunnel + Friends Tab | Geyser-Fabric + Floodgate + MCXboxBroadcast | Joins via external server IP:Port or directly from Xbox Friends tab. |
| Online Friends (Consoles: Xbox, PS, Switch) | Xbox Live Session Presence | MCXboxBroadcast + Geyser + Floodgate | Sees host's linked session account in the in-game Friends list and joins with one tap. |

---

## 2. Comprehensive Feature Specification

### 2.1 Persistent World Profile Management

- **Isolated World Profiles:** Each world created in the launcher lives inside its own self-contained folder (`data/profiles/<Profile_Name>/`) with its own `world/` save data, server configuration, and mod lists.
- **Multi-World Switching:** Hosts can maintain multiple distinct worlds (e.g., a vanilla-plus survival world with console friends and a heavier Fabric world for PC friends) and resume any saved session at any time without worlds colliding.
- **Per-Profile Settings:** Each profile stores its own Minecraft version (e.g., `1.21.4`), Fabric loader version, RAM allocation slider (e.g., `2 GB` to `16 GB`), and cross-play toggle in a clean `profile.json` file. Profiles store **no** tokens or account credentials.
- **Graceful Shutdown & World Integrity:** When the host exits Minecraft or clicks **Stop Session**, the launcher sends a clean `stop` command to the background server's standard input stream (`stdin`), ensuring all chunks, player inventories, and world states save safely before processes terminate.

### 2.2 Automated Cross-Play & Console Bridge

- **Zero-Config Geyser & Floodgate Setup:** Upon creating a new profile, the launcher automatically fetches the latest `Geyser-Fabric.jar` and `Floodgate-Fabric.jar` builds and places them in the profile's server `mods` directory.
- **Automatic Cryptographic Key & YAML Patching:** After an initial silent server initialization generates default configs, the launcher copies Floodgate's `key.pem` into Geyser's config folder and patches `Geyser-Fabric/config.yml` to enforce `auth-type: floodgate` and `clone-remote-port: true`. `server.properties` is kept at `online-mode=true` and verified on every boot.
- **Console & Mobile Friends List Integration (MCXboxBroadcast):** Automatically installs the `MCXboxBroadcast` extension inside `config/Geyser-Fabric/extensions/`. On first setup, the launcher displays a clean Microsoft device-login prompt so the host can link a secondary/host Xbox account, allowing PlayStation, Xbox, Switch, and mobile players to join without needing custom DNS tricks. This device-login prompt is for the bridge's Xbox presence account only and is separate from the player's own Microsoft sign-in; the host may link a secondary account and can unlink it at any time.

### 2.3 Zero-Port-Forward Online Tunneling

- **Bundled Tunnel Agent:** Includes the `playit.gg` CLI binary inside `data/tools/` so hosts behind strict routers, CGNAT, or college/apartment Wi-Fi can host friends over the open internet.
- **Dual TCP + UDP Mapping:** Automatically establishes a TCP tunnel pointing to `127.0.0.1:25565` (for Java friends) and a UDP tunnel pointing to `127.0.0.1:19132` (for Bedrock friends).
- **One-Click Invite Dashboard:** Parses the live tunnel output and displays clear **Copy Java Address** and **Copy Bedrock IP & Port** buttons right on the active session screen.

### 2.4 In-App Modrinth Browser & Cross-Play Safety Engine

- **Native Mod Search & Filtering:** Queries the official Modrinth API v2 directly inside the launcher UI, filtered automatically by the active profile's Minecraft version and the `fabric` mod loader.
- **Cross-Play Safe Mode (Enabled by Default):** Inspects each mod's `client_side` and `server_side` metadata flags. Blocks mods marked `client_side: required` AND `server_side: required` (which add custom Java blocks, items, or entities that Bedrock clients cannot render and will crash on).
- **Smart Dual-Folder Routing:**
  - **Server-Side & Datapack-Style Mods** (`server_side: required/optional`, `client_side: optional/unsupported` — such as Lithium, FerriteCore, Terralith, or custom structures using vanilla blocks) are installed into `<Profile>/server/mods/`.
  - **Host Client-Only Mods** (`client_side: required`, `server_side: unsupported` — such as Sodium, Iris Shaders, Zoomify, or Minimaps) are installed into `<Profile>/client_mods/` so the Java host gets high FPS and shaders without affecting Bedrock players.
- **Optional "PC-Only / Unfiltered" Override:** Allows advanced users to toggle off the Cross-Play Safe filter if they want to run heavy gameplay mods for a Java-only session.

### 2.5 Account & Authentication System (Official Microsoft OAuth 2.0 Only)

- **Standard Microsoft OAuth 2.0 Flow:** `core/auth.py` wraps `minecraft-launcher-lib`'s Microsoft login module. The player signs in on Microsoft's own authorization page (browser or device-code flow), and the launcher receives only the resulting tokens and Xbox/Minecraft profile.
- **Ownership Check:** Before a profile can start a session, the launcher verifies that the signed-in Microsoft account owns Minecraft: Java Edition, and loads the account's skin and username from the official profile endpoint.
- **Secure Token Storage:** Refresh tokens are encrypted per Windows user via the OS credential store (DPAPI / Credential Manager). Tokens are never stored in `profile.json`, world folders, log files, or the Live Console view.
- **Session Refresh & Sign-Out:** Expired tokens are refreshed silently; an explicit **Sign Out** clears all stored tokens for that account from the machine.
- **Server Enforcement:** `server_manager.py` writes `online-mode=true` and rejects any configuration where it is not `true`; Geyser is always patched to `auth-type: floodgate`. There is no offline-mode path anywhere in the codebase.
- **Explicitly Out of Scope:** offline/cracked accounts, custom username entry, offline UUID generation, `online-mode=false`, and any extension slot or hook intended to add them. (This replaces the v1.0 "IDE Extension Slot" in full.)

---

## 3. System Architecture & Project Directory Structure

Keeping shared assets (Java runtimes, vanilla Minecraft client jars, and base libraries) separate from per-profile server instances saves gigabytes of disk space while ensuring every world remains completely isolated.

```text
BriskLauncher/
├── README.md                      # Project overview + non-affiliation disclaimer (verbatim, top of file)
├── LICENSE                        # Project license
├── main.py                        # Entry point: initializes directories, theme, and CustomTkinter root window
├── requirements.txt               # customtkinter, minecraft-launcher-lib, requests, pyyaml, pillow, pyinstaller
├── build_exe.bat                  # One-click PyInstaller build script for public Windows .exe release
├── core/
│   ├── __init__.py
│   ├── constants.py               # Brand name, version, disclaimer strings, official URLs
│   ├── auth.py                    # Account manager: official Microsoft OAuth2 only (token refresh, encrypted storage, sign-out)
│   ├── profile_manager.py         # CRUD operations for World Profiles (create, load, delete, update profile.json)
│   ├── launcher_engine.py         # Wrapper around minecraft-launcher-lib (Java runtime fetch, Fabric install, client boot)
│   ├── server_manager.py          # Subprocess controller for Fabric server (stdin/stdout streaming, EULA, server.properties; enforces online-mode=true)
│   ├── crossplay_setup.py         # Auto-downloader & YAML patcher for Geyser-Fabric, Floodgate-Fabric, MCXboxBroadcast
│   ├── modrinth_client.py         # Modrinth API v2 search, metadata inspection, and server/client mod router
│   └── tunnel_manager.py          # Wrapper around playit.gg CLI binary (TCP/UDP tunnel lifecycle & IP parser)
├── ui/
│   ├── __init__.py
│   ├── app_window.py              # Main sidebar navigation, status bar, and view router
│   ├── profile_view.py            # World selector, "New World" modal, RAM slider, Start/Stop button, Invite Copier
│   ├── mod_browser_view.py        # In-app Modrinth search bar, Cross-Play Safe toggle, installed mods manager
│   ├── console_view.py            # Live color-coded server log output & admin command input bar (/op, /gamemode)
│   ├── account_view.py            # Microsoft sign-in / sign-out, account status, MCXboxBroadcast console-link status card
│   └── about_view.py              # About & Legal: non-affiliation disclaimer, version, third-party license notices
└── data/
    ├── runtimes/                  # Shared Minecraft assets, versions, libraries, and auto-downloaded Java 21
    ├── tools/
    │   └── playit.exe             # Bundled tunneling agent binary
    └── profiles/                  # Persistent user world sessions
        └── <World_Profile_Name>/
            ├── profile.json       # Metadata: mc_version, fabric_version, ram_gb, crossplay_enabled, created_at
            ├── server/            # Isolated Fabric server directory
            │   ├── fabric-server-launch.jar
            │   ├── eula.txt
            │   ├── server.properties   # online-mode=true (enforced)
            │   ├── world/         # Persistent world save folder
            │   ├── mods/          # Geyser-Fabric.jar, Floodgate-Fabric.jar, and server-side Modrinth mods
            │   └── config/
            │       ├── floodgate/ # Contains key.pem
            │       └── Geyser-Fabric/
            │           ├── config.yml
            │           ├── key.pem
            │           └── extensions/
            │               └── MCXboxBroadcast.jar
            └── client_mods/       # Host-only visual/FPS mods (Sodium, Iris, etc.) synced to client on launch
```

> `data/runtimes/` and `data/profiles/` are user data and are never committed to GitHub; `.gitignore` excludes them along with any token caches.

---

## 4. End-to-End Execution Flows

### 4.1 New World Profile Creation Flow

1. **User Input:** Host clicks **+ New World** in the UI, enters a World Name, selects a Minecraft Version (e.g., `1.21.4`), sets RAM (default `4 GB`), and toggles Cross-Play ON.
2. **Directory Scaffolding:** `profile_manager.py` creates `data/profiles/<World_Name>/server/` and `client_mods/`, then writes `profile.json`.
3. **Runtime & Fabric Installation:** `launcher_engine.py` calls `minecraft_launcher_lib.fabric.install_fabric()` into `data/runtimes/` (which automatically downloads the required Java 21 runtime if missing) and downloads the matching `fabric-server-launch.jar` into `server/`.
4. **Cross-Play Stack Download:** `crossplay_setup.py` fetches the latest `Geyser-Fabric.jar`, `Floodgate-Fabric.jar`, and `MCXboxBroadcast.jar`, and presents the Minecraft EULA for the host to accept, writing `eula=true` to `eula.txt`.
5. **First-Boot Config Initialization:** The launcher runs a brief, silent headless server boot until `Done (` appears in stdout, immediately sends `stop`, and then runs `patch_geyser_config()` to copy Floodgate's `key.pem` and set `auth-type: floodgate`. It also verifies `online-mode=true` in `server.properties`.

### 4.2 Account Sign-In Flow (Official Microsoft OAuth 2.0)

1. Host clicks **Sign in with Microsoft** in the Account tab; `auth.py` starts the official OAuth 2.0 flow (browser or device-code prompt from Microsoft).
2. Microsoft returns tokens to the launcher over the official redirect/device-code exchange; the launcher validates Minecraft ownership and loads the player's official username and skin.
3. Access tokens are held in memory; refresh tokens are stored encrypted for the current Windows user. **No password is ever collected or stored.**
4. If the user is not signed in, **Start Session** is disabled and the Account tab is opened instead — a session can never fall back to offline mode.

### 4.3 Active Multiplayer Session Lifecycle

1. **Tunnel Activation:** `tunnel_manager.py` starts `playit.exe --stdout` in the background. If unlinked, it surfaces the claim URL in the UI; once claimed, it captures the active public TCP address (Java) and UDP `address:port` (Bedrock).
2. **Client Mod Sync:** `launcher_engine.py` clears `data/runtimes/mods/` and copies all `.jar` files from the active profile's `client_mods/` folder so the host plays with their profile-specific FPS/shader mods.
3. **Background Server Boot:** `server_manager.py` launches `java -Xmx<RAM>G -Xms<RAM>G -jar fabric-server-launch.jar nogui` inside `server/` and streams stdout lines into the UI's Live Console tab.
4. **Host Auto-Join:** The instant the server logs `Done (`, the launcher executes the Fabric Java client with `--server localhost --port 25565` and the authenticated Microsoft session.
5. **Clean Teardown:** A background watcher thread waits on `client_proc.wait()`. When the host closes Minecraft, the watcher writes `stop` to `server_proc.stdin`, waits for the server to finish saving all chunks, and cleanly terminates the tunnel process.

### 4.4 Crash Recovery

On startup, a safety lockfile records PIDs of any Java server and tunnel process spawned by Brisk Launcher. If a previous session did not exit cleanly, the launcher offers to clean up stale processes (and confirms the world lock is free) before allowing a new session to start.

---

## 5. Core Technical Specifications & API Reference

| Subsystem | Endpoint / Library Call | Implementation Details & Critical Rules |
|---|---|---|
| GeyserMC Downloads API v2 | `https://download.geysermc.org/v2/projects/geyser/versions/latest/builds/latest/downloads/fabric` | Always returns the latest Fabric build of Geyser without needing hardcoded build numbers. |
| Floodgate Downloads API v2 | `https://download.geysermc.org/v2/projects/floodgate/versions/latest/builds/latest/downloads/fabric` | Must be paired with Geyser-Fabric; generates `config/floodgate/key.pem` on first run. |
| MCXboxBroadcast Releases | `https://api.github.com/repos/MCXboxBroadcast/Broadcaster/releases/latest` | Parse `assets[]` for the `.jar` file excluding `"Standalone"` in the filename; save to `config/Geyser-Fabric/extensions/`. |
| Modrinth Search API v2 | `GET https://api.modrinth.com/v2/search` | Must include a descriptive `User-Agent` header. Filter via JSON-encoded `facets` parameter. |
| Fabric Server Jar | `https://meta.fabricmc.net/v2/versions/loader/<mc>/<loader>/1.0.1/server/jar` | Directly downloads the self-contained runnable Fabric server launcher jar for the exact MC version. |
| Microsoft OAuth 2.0 | `minecraft_launcher_lib.microsoft_account` (official Microsoft authorize / token endpoints) | Only supported sign-in path. Store refresh token via Windows Credential Manager/DPAPI; never log tokens; verify game ownership. |

### 5.1 Modrinth Cross-Play Filtering Logic

To prevent hosts from accidentally breaking Bedrock compatibility, every Modrinth search query should enforce the following facet structure when Cross-Play Safe Mode is active:

```python
facets = [
    ["project_type:mod"],
    ["categories:fabric"],
    [f"versions:{mc_version}"],
    # Only allow mods where Bedrock clients are NOT required to have a custom client mod:
    ["client_side:optional", "client_side:unsupported", "server_side:unsupported"],
]
```

When installing a chosen mod via `GET /v2/project/{id}/version`, inspect the project's `server_side` and `client_side` fields to route the downloaded `.jar` automatically:

- **Route to `<Profile>/server/mods/`:** `server_side` is `"required"` or `"optional"` AND `client_side` is NOT `"required"`.
- **Route to `<Profile>/client_mods/`:** `client_side` is `"required"` AND `server_side` is `"unsupported"` (pure client-side performance, HUD, or shader mods).

### 5.2 Geyser YAML Patch Specification

After the initial silent server boot creates `config/Geyser-Fabric/config.yml`, apply these exact YAML updates via PyYAML:

```yaml
bedrock:
  address: 0.0.0.0
  port: 19132
  clone-remote-port: true
remote:
  address: 127.0.0.1
  port: 25565
  auth-type: floodgate
```

Additionally, `server.properties` must contain `online-mode=true`. `server_manager.py` validates this value at boot and raises a visible error (rather than starting an offline server) if it is ever `false` or missing.

---

## 6. Sequential Vibecoding Build Roadmap

Feed these phases one at a time into your AI coding IDE. Verify each phase runs cleanly before moving to the next.

### Phase 0: Brand & Legal Baseline

Register `brisklauncher.gg` / `brisklauncher.com`, create the `BriskLauncher` GitHub organization, and secure Discord, X/Twitter, and YouTube handles. Commit `README.md` with the verbatim non-affiliation disclaimer from §0.2, add an original app icon and logo, and add `core/constants.py` holding the app name, version, and disclaimer strings used by the UI.

### Phase 1: Project Scaffolding, UI Shell & Profile Manager

Create the `BriskLauncher/` directory structure, `requirements.txt`, and a dark-mode CustomTkinter window with a left navigation sidebar (Worlds, Mod Browser, Live Console, Account, About). Implement `core/profile_manager.py` to create, list, edit, and delete World Profiles stored as JSON in `data/profiles/`. Add `ui/about_view.py` showing the non-affiliation disclaimer, version, and third-party license notices.

### Phase 2: Account System (Official Microsoft OAuth 2.0 Only)

Implement Microsoft OAuth 2.0 login in `core/auth.py` using `minecraft-launcher-lib`'s Microsoft module, with token refresh, encrypted refresh-token storage for the current Windows user, ownership verification, and sign-out. Connect it to the Account tab. **Do not** add offline/cracked account support, custom username entry, offline UUID generation, or any `online-mode=false` configuration — see §0.3 and §2.5. Add a unit test asserting `server.properties` is always written with `online-mode=true`.

### Phase 3: Fabric Runtime Installer & Session Lifecycle

Build `core/launcher_engine.py` and `core/server_manager.py`. Wire the **Start Session** button to download the required Java runtime + Fabric client/server, boot the server in a non-blocking background thread, stream stdout logs to the Live Console tab, launch the Java client into `localhost` with the authenticated Microsoft session, and send `stop` when the client closes.

### Phase 4: Automated Cross-Play Bridge (Geyser, Floodgate, Console Support)

Implement `core/crossplay_setup.py` to auto-download `Geyser-Fabric`, `Floodgate-Fabric`, and `MCXboxBroadcast` on profile creation, run the initial silent boot to generate default configs, copy `key.pem`, and patch `config.yml` (`auth-type: floodgate`, `clone-remote-port: true`). Surface the Xbox Live device-login code in the UI when MCXboxBroadcast requests authentication, and show link status plus an unlink option on the Account tab.

### Phase 5: Built-In Modrinth Browser & Smart Mod Router

Implement `core/modrinth_client.py` and `ui/mod_browser_view.py`. Add a search bar, version badge, **Cross-Play Safe Only** switch, and 1-click Install / Remove buttons that automatically route jars to either `server/mods/` or `client_mods/`.

### Phase 6: Online Tunneling (playit.gg) & Public `.exe` Packaging

Build `core/tunnel_manager.py` to manage `data/tools/playit.exe`, display claim links on first run, and populate one-click **Copy Java IP** and **Copy Bedrock IP:Port** buttons on the dashboard. Package the entire project into a standalone Windows executable using PyInstaller:

```bat
pyinstaller --noconfirm --onefile --windowed --collect-all customtkinter --add-data "data/tools;data/tools" main.py
```

---

## 7. Public Distribution & Quality Checklist Before Sharing Your `.exe`

**Brand & Legal**

- [ ] Non-affiliation disclaimer is visible in the README, website footer, launcher first-run screen, and About / Legal view (§0.2).
- [ ] App icon, logo, and screenshots use original Brisk Launcher artwork — no Mojang/Microsoft assets.
- [ ] `brisklauncher.gg` / `brisklauncher.com` resolve to the official site with the disclaimer in the footer; matching Discord, X/Twitter, and YouTube handles are secured.
- [ ] Repository and release notes state the project is independent and not affiliated with or endorsed by Mojang Studios or Microsoft.
- [ ] Installed app and installer contain **no** Minecraft jars/assets and no offline/cracked account code (grep the codebase for `online-mode=false`, `offline`, `cracked` before tagging a release).
- [ ] Third-party licenses (Fabric, Geyser, Floodgate, MCXboxBroadcast, playit.gg, minecraft-launcher-lib, CustomTkinter) are acknowledged in the About view or `NOTICE` file.

**Technical**

- [ ] **Windows Firewall Prompt:** Documentation or first-run screen reminds hosts to click **Allow Access** when Windows Defender Firewall prompts for Java and `playit.exe`.
- [ ] **Java Runtime Bundling:** `minecraft-launcher-lib` successfully downloads Java 21 into `data/runtimes/` on a clean PC that does not have Java pre-installed.
- [ ] **Graceful Crash Recovery:** The safety lockfile / process cleanup check (§4.4) removes stale Java and tunnel processes after a crash before a new session starts.
- [ ] **Auth Enforcement:** Starting a session is impossible while signed out, and a freshly generated server always has `online-mode=true` and Geyser `auth-type: floodgate`.

---

## Appendix A — Changes from v1.0 ("CrossPlayLauncher")

| Area | v1.0 | v2.0 (this document) |
|---|---|---|
| Product / repo name | CrossPlayLauncher | **Brisk Launcher** / `BriskLauncher/` |
| Disclaimer & brand rules | Absent | **Added** (§0.2, About view, README, website, first-run) |
| Offline / cracked accounts | "IDE Extension Slot" in §2.5 and Phase 2, with `online-mode=false` hook and custom username UI | **Deleted in full.** Official Microsoft OAuth 2.0 only (§0.3, §2.5); `online-mode=true` enforced (§5.2, Phase 2) |
| Token handling | Not specified | Encrypted per-user refresh-token storage; tokens never logged (§2.5, §4.2) |
| Sign-in gate | Optional | Session cannot start without a signed-in, ownership-verified Microsoft account (§4.2) |
| Roadmap | Phases 1–6 | **Phase 0: Brand & Legal Baseline** added; Phase 2 rewritten as official-auth-only |
| Release checklist | Firewall, Java bundling, crash recovery | Technical items retained + Brand & Legal checklist added (§7) |
