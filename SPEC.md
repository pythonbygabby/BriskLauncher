# Brisk Launcher — Master Engineering & Vibecoding Specification

**Cross-Play Session-Hosted Minecraft Launcher**

Complete Feature Specification, System Architecture, Module Blueprints, and Step-by-Step Build Directions for a Public Windows Desktop Launcher Supporting Java, Mobile, and Console Multiplayer — plus Solo play.

**Version 3.0 (Rust + Tauri · Solo & Go Online)** · Supersedes v2.0 and v1.0 "CrossPlayLauncher"

| | | | |
|---|---|---|---|
| **BACKEND** | **FRONTEND** | **CORE ENGINE** | **CROSS-PLAY BRIDGE** |
| Rust (stable) + Tauri 2 | React + TypeScript + Vite (in WebView2) | Custom Rust Minecraft engine (OAuth 2.0, piston-meta, Fabric Meta) | Geyser + Floodgate + MCXboxBroadcast |
| **DISTRIBUTION** | | | |
| Standalone Windows `.exe` / installer via Tauri bundler | | | |

---

## 0. Brand, Legal & Authentication Policy (Read First)

### 0.1 Identity

- **Product / brand name:** Brisk Launcher
- **Repository:** `github.com/pythonbygabby/BriskLauncher` (folder `BriskLauncher/`; a `BriskLauncher` GitHub organization may be created later)
- **Domains:** `brisklauncher.gg` (primary) and `brisklauncher.com`
- **Legal entity (future):** a broader studio name such as *Brisk Interactive Ltd* holds the company; **Brisk Launcher** remains the product/trademark name.
- **Handles:** secure matching Discord, X/Twitter, and YouTube handles before any public announcement.

### 0.2 Non-Affiliation Disclaimer

This notice must appear verbatim in (a) the GitHub README, (b) the website footer, (c) the launcher's first-run screen, and (d) the launcher's About / Legal view:

> Brisk Launcher is an independent project and is not affiliated with, endorsed by, or associated with Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Synergies AB. Brisk Launcher does not distribute Minecraft game files; it launches the game using the player's own legitimately owned Microsoft account.

Branding rules that follow from this:

- Do **not** use the Minecraft logo, wordmark, splash art, Creeper face, or any Mojang/Microsoft artwork as the app icon, logo, or site identity. Use an original Brisk Launcher mark.
- Refer to "Minecraft" only nominatively (e.g., "Brisk Launcher launches Minecraft: Java Edition"). Do not put "Minecraft" first in the product name or claim endorsement.
- Do not bundle or redistribute Minecraft client/server jars, assets, or libraries in the installer. The launcher downloads them at first run directly from official sources on the user's machine.

### 0.3 Authentication Policy — Official Microsoft OAuth 2.0 Only

Brisk Launcher authenticates players **exclusively** through the official Microsoft OAuth 2.0 flow, implemented in Rust. This is a hard product rule, not a feature toggle.

**Required:**

- Sign-in opens the official Microsoft authorization page in the user's system browser using OAuth 2.0 Authorization Code + PKCE (loopback redirect). Brisk Launcher never sees or stores the player's Microsoft password.
- Access tokens stay in memory (zeroized on drop); refresh tokens are persisted per Windows user in the Windows Credential Manager via the `keyring` crate.
- Tokens, authorization codes, and refresh tokens are never written to logs, console views, crash reports, `profile.json`, or frontend state that could leak through a webview devtools/log.
- The Fabric server always runs with `online-mode=true` and authenticates Java players against Mojang session servers; Bedrock players are authenticated by Geyser/Floodgate (`auth-type: floodgate`).
- **Ownership is the only requirement, on every device and platform.** Java players need a Microsoft account that owns Minecraft: Java Edition (verified by `online-mode=true`). Bedrock players (mobile, console) sign in with Xbox Live on their own device and need only the account that owns Minecraft: Bedrock Edition — never a Java account, and no Java/Xbox account linking (`player-link.require-link: false`).
- A profile cannot start a Solo or Online session without a valid, ownership-verified Microsoft account.

**Prohibited (must not be implemented, stubbed, planned, or exposed in UI):**

- Offline / "cracked" accounts, custom username entry, deterministic offline UUIDs, `token: "0"` profiles.
- Setting `online-mode=false` in `server.properties`, or any `auth-type` other than `floodgate`.
- Any code path, config option, hidden flag, or extension hook that bypasses Microsoft authentication.

**Why this is non-negotiable:** offline-mode servers and cracked-account launchers violate the Minecraft EULA / Usage Guidelines, invite takedown action against the brand and repository, and expose hosts to impersonation and griefing. Official auth is also the trust signal that makes players and platforms comfortable installing the `.exe`.

### 0.4 Why Rust + Tauri (and what "smooth" really means)

Rust does **not** make Minecraft itself run faster: the game runs in its own Java process, and the launcher is idle while you play. The real, measurable gains are on the launcher side:

- **Native binary startup** — no interpreter, no bundled Python, no unpack-to-temp (PyInstaller one-file), so the window opens near-instantly.
- **Small footprint** — a Tauri app ships as a few MB instead of a 40–60 MB bundled runtime.
- **Premium, fluid UI** — React/TypeScript in the system WebView2 gives us the visual polish players expect from modern launchers; the Rust backend stays responsive during downloads and process I/O.
- **Solid credential handling** — memory-safe crypto/token code plus Windows Credential Manager storage.
- **Fewer false positives and crashes** — no packed self-extracting archive that antivirus likes to flag.

The trade-off, accepted deliberately: the Python library `minecraft-launcher-lib` is gone, so Brisk Launcher owns its Minecraft engine (auth chain, version/asset installer, Fabric install, Java runtime fetch). That engine is the largest single work item and is specified in §5.

---

## 1. Product Vision & Executive Summary

Brisk Launcher is a standalone Windows desktop application (`.exe`) that eliminates the technical friction of cross-platform Minecraft multiplayer — and also gives you a clean way to play alone.

Every world is a **Profile** running on an isolated, locally saved Fabric server. There are three session states:

- **Play Solo** — one click; the launcher boots your world's local server and drops your Java client into it. No tunnel, no public exposure, no invites. Perfect for chilling on your own, with all your mods and the same world you share with friends.
- **Go Online** — while you're already playing Solo, one click starts the secure tunnel and opens the world to friends; the world keeps running. Share the copied Java address or Bedrock IP:Port, and online console/mobile friends see the session in their Friends list.
- **Start Online** — the same thing in one step for when friends are waiting.

Under the hood, when you start a session the application silently spins up the profile's Fabric server in the background, and automatically connects the host's Java Edition client to it (`localhost`). Online sessions additionally open a public TCP/UDP internet tunnel and broadcast the session through MCXboxBroadcast.

| Platform / Client | Connection Mechanism | Required Bridge Layer | User Experience |
|---|---|---|---|
| Host PC (Java Edition) | Direct local loop (`localhost:25565`) | Native Fabric Client + Client Mods | Auto-launches straight into the active world. Always local-server-backed so Solo and Online share one world. |
| Solo host (you, chilling) | Local loop only | None — no tunnel | Choose **Play Solo**; play your Profile's world with no one else able to join. |
| Online Friends (Java PC) | Public TCP Tunnel (playit.gg) | Vanilla/Fabric Multiplayer | Pastes one-click copied server address into Multiplayer menu. |
| Online Friends (Mobile iOS/Android) | Public UDP Tunnel + Friends Tab | Geyser-Fabric + Floodgate + MCXboxBroadcast | Joins via external server IP:Port or directly from Xbox Friends tab. |
| Online Friends (Consoles: Xbox, PS, Switch) | Xbox Live Session Presence | MCXboxBroadcast + Geyser + Floodgate | Sees host's linked session account in the in-game Friends list and joins with one tap. |

---

## 2. Comprehensive Feature Specification

### 2.1 Persistent World Profile Management

- **Isolated World Profiles:** Each world lives in its own self-contained folder (`data/profiles/<Profile_Name>/`) with its own `world/` save data, server configuration, and mod lists.
- **Multi-World Switching:** Hosts can keep multiple distinct worlds (e.g., a vanilla-plus survival world with console friends and a heavier Fabric world for PC friends) and resume any saved session at any time without worlds colliding.
- **Per-Profile Settings:** Each profile stores its own Minecraft version (e.g., `1.21.4`), Fabric loader version, RAM allocation slider (e.g., `2 GB` to `16 GB`), and cross-play toggle in a clean `profile.json` file. Profiles store **no** tokens or account credentials.
- **One World per Profile (Solo = Online world):** Solo play is served by the profile's own local server rather than a separate vanilla single-player save, so playing alone tonight and inviting friends tomorrow happens in the exact same world.
- **Graceful Shutdown & World Integrity:** When the host exits Minecraft or clicks **Stop Session**, the launcher sends a clean `stop` command to the background server's standard input stream (`stdin`), ensuring all chunks, player inventories, and world states save safely before processes terminate.

### 2.2 Automated Cross-Play & Console Bridge

- **Zero-Config Geyser & Floodgate Setup:** Upon creating a new profile, the launcher automatically fetches the latest `Geyser-Fabric.jar` and `Floodgate-Fabric.jar` builds and places them in the profile's server `mods` directory.
- **Automatic Cryptographic Key & YAML Patching:** After an initial silent server initialization generates default configs, the launcher copies Floodgate's `key.pem` into Geyser's config folder and patches `Geyser-Fabric/config.yml` to enforce `auth-type: floodgate` and `clone-remote-port: true`. `server.properties` is kept at `online-mode=true` and verified on every boot.
- **Console & Mobile Friends List Integration (MCXboxBroadcast):** Automatically installs the `MCXboxBroadcast` extension inside `config/Geyser-Fabric/extensions/`. On first setup, the launcher displays a clean Microsoft device-login prompt so the host can link a secondary/host Xbox account, allowing PlayStation, Xbox, Switch, and mobile players to join without needing custom DNS tricks. This device-login prompt is for the bridge's Xbox presence account only and is separate from the player's own Microsoft sign-in; the host may link a secondary account and can unlink it at any time.
- **Solo safety:** In Solo state the launcher does not start any tunnel or publish any invite, so no remote player can reach the world.

### 2.3 Zero-Port-Forward Online Tunneling

- **Bundled Tunnel Agent:** Ships with the `playit.gg` CLI binary in `data/tools/` so hosts behind strict routers, CGNAT, or college/apartment Wi-Fi can host friends over the open internet.
- **Dual TCP + UDP Mapping:** Automatically establishes a TCP tunnel pointing to `127.0.0.1:25565` (for Java friends) and a UDP tunnel pointing to `127.0.0.1:19132` (for Bedrock friends).
- **Go Online Mid-Session:** If the host started Solo, clicking **Go Online** starts the tunnel processes and swaps the dashboard into invite mode without stopping the server or disconnecting the host. **Go Offline** closes the tunnels and returns the session to Solo while the world keeps running.
- **One-Click Invite Dashboard:** Parses the live tunnel output and displays clear **Copy Java Address** and **Copy Bedrock IP & Port** buttons right on the active session screen.

### 2.4 In-App Modrinth Browser & Cross-Play Safety Engine

- **Native Mod Search & Filtering:** Queries the Modrinth API v2 directly from the Rust backend (via a Tauri command) and renders results in React, filtered automatically by the active profile's Minecraft version and the `fabric` mod loader.
- **Cross-Play Safe Mode (Enabled by Default):** Inspects each mod's `client_side` and `server_side` metadata flags. Blocks mods marked `client_side: required` AND `server_side: required` (which add custom Java blocks, items, or entities that Bedrock clients cannot render and will crash on).
- **Smart Dual-Folder Routing:**
  - **Server-Side & Datapack-Style Mods** (`server_side: required/optional`, `client_side: optional/unsupported` — such as Lithium, FerriteCore, Terralith, or custom structures using vanilla blocks) are installed into `<Profile>/server/mods/`.
  - **Host Client-Only Mods** (`client_side: required`, `server_side: unsupported` — such as Sodium, Iris Shaders, Zoomify, or Minimaps) are installed into `<Profile>/client_mods/` so the Java host gets high FPS and shaders without affecting Bedrock players.
- **Optional "PC-Only / Unfiltered" Override:** Allows advanced users to toggle off the Cross-Play Safe filter if they want to run heavy gameplay mods for a Java-only session.

### 2.5 Account & Authentication System (Official Microsoft OAuth 2.0 Only, in Rust)

- **Authorization Code + PKCE in the system browser:** `core/auth.rs` starts a temporary loopback HTTP listener bound to `127.0.0.1:<ephemeral>`, opens Microsoft's `/consumers/oauth2/v2.0/authorize` page with `XboxLive.signin offline_access`, and validates the returned `state` and PKCE `code_verifier` before exchanging the code. A device-code flow is the fallback when no browser can be opened.
- **Azure app registration:** Brisk Launcher owns a public-client app registration in Microsoft Entra (personal Microsoft accounts enabled, loopback redirect allowed). Its client ID is a public constant in `core/constants.rs`; no client secret exists or is allowed. Registering this app is a Phase 2 task.
- **Xbox Live → XSTS → Minecraft chain:** see §5 for exact endpoints. Distinct XSTS error codes (e.g., no Xbox profile, child account) are surfaced as friendly messages in the UI.
- **Ownership Check:** `entitlements/mcstore` and `minecraft/profile` are checked before any session can start; the official username and skin come from the profile endpoint.
- **Secure Token Storage:** The Microsoft refresh token is stored per Windows user in the Windows Credential Manager via `keyring`. Access tokens live only in memory and are zeroized when dropped. Tokens are never stored in `profile.json`, world folders, log files, or the Live Console view; the launch command's `--accessToken` is redacted before any log line is shown or written.
- **Session Refresh & Sign-Out:** Expired tokens are refreshed silently; an explicit **Sign Out** deletes the stored refresh token from the machine and clears frontend account state.
- **Server Enforcement:** `server_manager.rs` writes `online-mode=true`, refuses to boot the server otherwise, and Geyser is always patched to `auth-type: floodgate`.
- **Explicitly Out of Scope:** offline/cracked accounts, custom username entry, offline UUID generation, `online-mode=false`, and any hook intended to add them.

### 2.6 Session Modes — Solo, Go Online, Online

Every started session consists of: a profile's local Fabric server + the host's Fabric client joined to `localhost:25565`. The session has a **mode** and an **exposure** state:

| Action | Server | Host client | Tunnel (playit.gg) | Invite buttons | Friends can join? |
|---|---|---|---|---|---|
| **Play Solo** | Boots | Auto-joins | Not started | Hidden | No |
| **Go Online** (from Solo) | Keeps running | Stays connected | Started (TCP + UDP) | Shown | Yes |
| **Go Offline** (from Online) | Keeps running | Stays connected | Stopped | Hidden | No (existing remote players are disconnected) |
| **Start Online** | Boots | Auto-joins | Started | Shown | Yes |
| **Stop Session** | Clean `stop` | Client closes / is closed | Stopped | — | — |

Rules:

- Solo never opens a network tunnel. A Solo world is only reachable on the host's own machine/LAN.
- Cross-play mods (Geyser, Floodgate, MCXboxBroadcast) stay installed in the profile server; they are local-only until a tunnel is open, so Go Online never needs a world restart.
- Go Online requires the host to be signed in and the playit.gg agent to be linked (the claim URL is surfaced on first use). If playit is unlinked, the UI walks the host through claiming it without interrupting the session.
- Switching modes never restarts the server or exits Minecraft. The state machine is: `Idle → Starting → Solo ⇄ Online → Stopping → Idle`, plus `Crashed` recovery.
- Entering Online with no linked MCXboxBroadcast account still works for Java and Bedrock IP:Port joining; the Friends-list join only appears once the bridge account is linked.

---

## 3. System Architecture & Project Directory Structure

Brisk Launcher is a Tauri 2 application: a Rust process owns the filesystem, network, credentials, and child processes; a React/TypeScript UI runs in WebView2 and talks to Rust only through typed Tauri commands and events. Shared assets (Java runtimes, Minecraft client libs/assets) are kept separate from per-profile server instances to save gigabytes while keeping worlds isolated.

```text
BriskLauncher/
├── README.md                      # Public landing page + non-affiliation disclaimer (verbatim, top of file)
├── LICENSE                        # MIT
├── CONTRIBUTING.md / SECURITY.md / CODE_OF_CONDUCT.md
├── SPEC.md                        # This document
├── package.json                   # Frontend deps + tauri scripts (dev / build)
├── vite.config.ts / tsconfig.json / index.html
├── src/                           # Frontend — React + TypeScript (WebView2)
│   ├── main.tsx
│   ├── App.tsx                    # Shell: sidebar + status bar + view router
│   ├── styles/theme.css           # Dark theme tokens, typography, animations
│   ├── lib/
│   │   ├── ipc.ts                 # Typed wrappers around invoke()/listen()
│   │   └── types.ts               # Shared DTO types mirroring Rust structs
│   ├── components/                # Sidebar, StatusBar, DisclaimerBanner, ProfileCard, LogLine, ...
│   └── views/
│       ├── WorldsView.tsx         # World selector, New World modal, RAM slider, Play Solo / Start Online / Go Online / Stop, Invite Copier
│       ├── ModBrowserView.tsx     # Modrinth search, Cross-Play Safe toggle, installed mods manager
│       ├── ConsoleView.tsx        # Live color-coded server log output & admin command input bar (/op, /gamemode)
│       ├── AccountView.tsx        # Microsoft sign-in / sign-out, account status, MCXboxBroadcast console-link card
│       └── AboutView.tsx          # About & Legal: disclaimer, version, third-party license notices
└── src-tauri/                     # Backend — Rust
    ├── Cargo.toml
    ├── tauri.conf.json            # App id, window, bundle (NSIS + exe), icons
    ├── build.rs
    ├── capabilities/default.json  # Minimal permissions (opener only)
    ├── icons/                     # Original Brisk Launcher icons
    └── src/
        ├── main.rs                # Thin entry → brisk_app_lib::run()
        ├── lib.rs                 # Tauri builder, managed AppState, command registration
        ├── constants.rs           # Brand name, version, disclaimer strings, OAuth client id, official endpoints
        ├── commands/              # #[tauri::command] shims only (no business logic)
        │   ├── mod.rs
        │   ├── profiles.rs
        │   ├── auth.rs
        │   ├── session.rs
        │   ├── modrinth.rs
        │   └── console.rs
        └── core/                  # Business logic (unit-testable without a window)
            ├── mod.rs
            ├── auth.rs            # Microsoft OAuth2 PKCE + Xbox Live + XSTS + Minecraft services; keyring storage
            ├── profile_manager.rs # CRUD for World Profiles; profile.json read/write
            ├── minecraft/
            │   ├── mod.rs
            │   ├── meta.rs        # piston-meta version manifest, version JSON, library rules, asset index
            │   ├── download.rs    # Async downloads with SHA-1 verification and progress events
            │   ├── java.rs        # Java 21 runtime fetch (Mojang runtime manifest / Adoptium fallback)
            │   ├── fabric.rs      # Fabric loader versions, profile JSON, server launcher jar
            │   └── launch.rs      # Client launch args/classpath; server launch command
            ├── server_manager.rs  # Child-process controller: stdin commands, stdout events, EULA, server.properties enforcement
            ├── crossplay_setup.rs # Downloaders + config.yml/key.pem patcher for Geyser, Floodgate, MCXboxBroadcast
            ├── modrinth_client.rs # Modrinth API v2 search, metadata inspection, server/client mod router
            ├── tunnel_manager.rs  # playit.exe lifecycle, claim URL parsing, TCP/UDP address parsing, Go Online / Go Offline
            └── session.rs         # Session state machine (Solo ⇄ Online), watcher threads, crash recovery
```

At runtime the app is portable: `data/` sits next to the executable (or the configured app data root if the folder is read-only):

```text
data/
├── runtimes/                  # Shared Minecraft assets, libraries, versions, and auto-downloaded Java 21
├── tools/
│   └── playit.exe             # Bundled tunneling agent binary (tracked in git)
├── app.lock                   # Session lockfile with PIDs of spawned Java/tunnel processes (gitignored)
└── profiles/
    └── <World_Profile_Name>/
        ├── profile.json       # Metadata: mc_version, fabric_version, ram_gb, crossplay_enabled, created_at
        ├── server/
        │   ├── fabric-server-launch.jar
        │   ├── eula.txt
        │   ├── server.properties      # online-mode=true (enforced)
        │   ├── world/
        │   ├── mods/                  # Geyser-Fabric.jar, Floodgate-Fabric.jar, server-side Modrinth mods
        │   └── config/
        │       ├── floodgate/key.pem
        │       └── Geyser-Fabric/
        │           ├── config.yml
        │           ├── key.pem
        │           └── extensions/MCXboxBroadcast.jar
        └── client_mods/       # Host-only visual/FPS mods synced to the client's mods dir on launch
```

> `data/runtimes/`, `data/profiles/`, and `data/app.lock` are user data and are never committed; `.gitignore` enforces this.

### 3.1 IPC Contract (Tauri commands → Rust core)

| Command | Purpose |
|---|---|
| `list_profiles` / `create_profile` / `update_profile` / `delete_profile` | World profile CRUD; creation triggers runtime download job |
| `get_account` / `sign_in` / `sign_out` | Official Microsoft account state and flow |
| `start_session(profile, mode)` (`"solo"` \| `"online"`) / `stop_session` | Boot/teardown session |
| `go_online` / `go_offline` | Mid-session exposure switch |
| `get_session_state` / `send_console_command` | State snapshot for UI; forward command to server stdin |
| `search_modrinth` / `install_mod` / `remove_mod` / `list_mods` | Modrinth browser and smart router |
| `get_bridge_status` / `link_bridge` / `unlink_bridge` | MCXboxBroadcast device-code linking |
| `open_external` | Open invite/claim URLs in the system browser via Tauri opener (validated `https://`) |

Events pushed from Rust to the UI: `session://state`, `session://log`, `download://progress`, `bridge://status`.

### 3.2 Rust crate map

| Concern | Crate(s) |
|---|---|
| Async runtime & processes | `tokio` (process, fs, net, sync) |
| HTTP client | `reqwest` with `rustls-tls` (downloads, Xbox/Minecraft/Modrinth APIs, OAuth token exchange) |
| Serialization | `serde`, `serde_json`, `serde_yaml_ng` (config.yml patch) |
| OAuth 2.0 PKCE | `oauth2` crate + `tiny_http`/`axum` loopback listener (or a small `tokio` TCP listener) |
| Token storage | `keyring` (Windows Credential Manager) |
| Secrets hygiene | `zeroize` (access-token buffers), custom redaction in log formatting |
| Hashing / archives | `sha1`, `hex`, `zip` (natives extraction) |
| Process/lock inspection | `sysinfo` (crash-recovery PID check) |
| App shell | `tauri` 2 + `tauri-plugin-opener` |
| Frontend | `react`, `react-dom`, `typescript`, `vite`, `@tauri-apps/api` |

No frontend network access is required: all HTTP goes through the Rust core so tokens never enter the webview.

---

## 4. End-to-End Execution Flows

### 4.1 New World Profile Creation Flow

1. **User Input:** Host clicks **+ New World** in the UI, enters a World Name, selects a Minecraft Version (e.g., `1.21.4`), sets RAM (default `4 GB`), and chooses whether Cross-Play is enabled.
2. **Directory Scaffolding:** `profile_manager.rs` creates `data/profiles/<World_Name>/server/` and `client_mods/`, then writes `profile.json` and emits progress events to the UI.
3. **Runtime & Fabric Installation:** `minecraft::fabric` resolves the latest stable loader for that Minecraft version, records it in `profile.json`, and downloads the matching `fabric-server-launch.jar` into `server/`. Client libraries/assets are installed lazily on first launch (or eagerly here if preferred).
4. **Cross-Play Stack Download:** `crossplay_setup.rs` fetches the latest `Geyser-Fabric.jar`, `Floodgate-Fabric.jar`, and `MCXboxBroadcast.jar`. The launcher presents the Minecraft EULA for the host to accept and then writes `eula=true` to `eula.txt`.
5. **First-Boot Config Initialization:** The launcher runs a brief, silent headless server boot until `Done (` appears in stdout, immediately sends `stop`, and then runs `patch_geyser_config()` to copy Floodgate's `key.pem` and set `auth-type: floodgate`. It also verifies `online-mode=true` in `server.properties`.

### 4.2 Account Sign-In Flow (Official Microsoft OAuth 2.0)

1. Host clicks **Sign in with Microsoft** in the Account tab. The Rust core binds a loopback listener on an ephemeral `127.0.0.1` port, generates `state` + PKCE `code_verifier`/`challenge`, and opens Microsoft's authorization URL in the system browser.
2. Microsoft redirects back to the loopback listener with a one-time authorization code. The core exchanges it (with the PKCE verifier) at the Microsoft token endpoint and receives access + refresh tokens.
3. The core runs the Xbox Live → XSTS → Minecraft services chain (§5), checks ownership (`entitlements/mcstore`), and fetches the player profile (UUID, username, skin).
4. The Microsoft refresh token is stored in Windows Credential Manager; the Minecraft access token + profile are held in memory and shared with the UI only as non-sensitive fields (username, UUID, skin URL, ownership status).
5. If the user is not signed in, **Play Solo** and **Start Online** are disabled and the Account tab is offered instead — a session can never fall back to offline mode.

### 4.3 Solo Session Lifecycle (Chill Mode)

1. Host selects a Profile and clicks **Play Solo** (account must be signed in).
2. **Runtime Check:** `minecraft::meta` ensures client libraries/assets and the Java 21 runtime are present and verified; downloads anything missing.
3. **Client Mod Sync:** `launcher_engine` syncs the profile's `client_mods/` jars into the client mods directory so the host plays with their profile-specific FPS/shader mods.
4. **Server Boot:** `server_manager.rs` launches `java -Xmx<RAM>G -Xms<RAM>G -jar fabric-server-launch.jar nogui` inside `server/` and streams stdout lines to the UI's Live Console tab over `session://log`. `online-mode=true` is asserted first.
5. **Host Auto-Join:** The instant the server logs `Done (`, the launcher executes the Fabric client with `--server localhost --port 25565` and the authenticated Microsoft session. The UI shows **Solo** with no invite controls and no tunnel process.
6. **Teardown:** See §4.5.

### 4.4 Go Online & Active Multiplayer Session Lifecycle

1. **Go Online (from Solo):** `tunnel_manager.rs` starts `playit.exe --stdout` (as a child process, never elevated). If the agent is unlinked, the UI surfaces the claim URL; once claimed, it parses the active public TCP address (Java) and UDP `address:port` (Bedrock), emits `session://state`, and the dashboard shows the **Copy Java Address** / **Copy Bedrock IP & Port** buttons.
2. **Cross-play:** Geyser/Floodgate are already listening inside the profile server; with the UDP tunnel open, Bedrock/mobile/console players can connect (Friends-list join appears once MCXboxBroadcast is linked). Nothing restarts; the host does not disconnect.
3. **Start Online:** performs §4.3 then immediately §4.4 step 1.
4. **Go Offline:** stops the playit processes, clears invite state, returns to Solo; server and client keep running; any remote players are disconnected by the tunnel closing.
5. **Host Auto-Join / Clean Teardown:** as in §4.3; when the host closes Minecraft, a watcher task writes `stop` to the server's stdin, waits for the server to finish saving all chunks, and cleanly terminates any tunnel process.

### 4.5 Clean Teardown & Crash Recovery

- **Normal stop:** host closes Minecraft or clicks **Stop Session** → watcher writes `stop` to stdin → wait for server exit (timeout, then graceful kill) → stop tunnel if running → remove `data/app.lock` → state `Idle`.
- **Crash recovery:** `data/app.lock` records PIDs of the server, client, and tunnel spawned by Brisk Launcher. On startup, if the lockfile exists and the PIDs are alive, the launcher offers to terminate those stale processes and clears the lock before a new session can start.
- **Unexpected server crash:** `session.rs` detects server exit while the client is still running, marks state `Crashed`, shows the tail of the server log, and allows a clean retry.

---

## 5. Core Technical Specifications & API Reference

| Subsystem | Endpoint / Library Call | Implementation Details & Critical Rules |
|---|---|---|
| Microsoft OAuth 2.0 (authorize) | `https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize` | Public client + PKCE (S256), `response_type=code`, scopes `XboxLive.signin offline_access`, loopback redirect. `state` must be validated. |
| Microsoft OAuth 2.0 (token/refresh) | `https://login.microsoftonline.com/consumers/oauth2/v2.0/token` | Exchange code with `code_verifier`; refresh with `refresh_token` grant; rotate and re-store the refresh token in Windows Credential Manager. No client secret. |
| Xbox Live user auth | `POST https://user.auth.xboxlive.com/user/authenticate` | `RpsTicket: "d=<ms_access_token>"`, `SiteName: user.auth.xboxlive.com`, `RelyingParty: http://auth.xboxlive.com`. Returns Xbox `Token` + `uhs`. |
| XSTS authorization | `POST https://xsts.auth.xboxlive.com/xsts/authorize` | `RelyingParty: rp://api.minecraftservices.com/`, `Token: <xbl_token>`. Handle `XErr` codes: 2148916233 (no Xbox profile), 2148916238 (child account needs family approval), 2148916235 (country unavailable). |
| Minecraft login | `POST https://api.minecraftservices.com/authentication/login_with_xbox` | `identityToken: "XBL3.0 x=<uhs>;<xsts_token>"` → Minecraft `access_token` (JWT, short-lived) + expiry. Held in memory only, zeroized on drop. |
| Minecraft ownership & profile | `GET https://api.minecraftservices.com/entitlements/mcstore` and `GET https://api.minecraftservices.com/minecraft/profile` | Ownership check before any launch; profile supplies `id` (UUID), `name`, `skins`. |
| Version manifest | `GET https://launchermeta.mojang.com/mc/game/version_manifest_v2.json` (piston-meta) | Resolve exact MC version, fetch its version JSON; cache manifests under `data/runtimes/`. |
| Java 21 runtime | Mojang runtime manifest (`java-runtime-delta`, `windows-x64`) with Adoptium Temurin 21 as fallback | Downloaded into `data/runtimes/`; verify SHA-256/size before use; never require a system Java install. |
| Fabric loader + server jar | `GET https://meta.fabricmc.net/v2/versions/loader/{mc}` and `/v2/versions/loader/{mc}/{loader}/profile/json`; server jar at `/v2/versions/loader/{mc}/{loader}/1.0.1/server/jar` | Resolve stable loader, merge loader libraries into the classpath, set main class from profile JSON. No hardcoded loader versions. |
| GeyserMC Downloads API v2 | `https://download.geysermc.org/v2/projects/geyser/versions/latest/builds/latest/downloads/fabric` | Always returns the latest Fabric build of Geyser without hardcoded build numbers. |
| Floodgate Downloads API v2 | `https://download.geysermc.org/v2/projects/floodgate/versions/latest/builds/latest/downloads/fabric` | Must be paired with Geyser-Fabric; generates `config/floodgate/key.pem` on first run. |
| MCXboxBroadcast Releases | `GET https://api.github.com/repos/MCXboxBroadcast/Broadcaster/releases/latest` | Parse `assets[]` for the `.jar` excluding `"Standalone"`; save to `config/Geyser-Fabric/extensions/`. |
| Modrinth Search API v2 | `GET https://api.modrinth.com/v2/search` | Descriptive `User-Agent` required. JSON-encoded `facets`; version download via `GET /v2/project/{id}/version`. |
| playit.gg agent | `playit.exe --stdout` | Bundled binary in `data/tools/`; parse stdout for claim URL and public TCP/UDP addresses; terminate on Go Offline / Stop. |

### 5.1 Launch Command Specification

**Server** (working dir `data/profiles/<Name>/server/`):

```text
java -Xms<RAM>G -Xmx<RAM>G -jar fabric-server-launch.jar nogui
```

`server_manager.rs` spawns it with piped stdin/stdout/stderr, forwards each line as a `session://log` event, accepts `send_console_command`, and always writes `online-mode=true` before spawning.

**Client** (Fabric, Java 21, working dir `data/runtimes/`):

```text
java <jvm-args> -cp <classpath> <fabric-knot-main-class> <game-args>
  --username <name> --version <mc> --gameDir data/runtimes
  --assetsDir data/runtimes/assets --assetIndex <id> --uuid <uuid>
  --accessToken <token> --server localhost --port 25565
```

- The classpath is vanilla libraries from the version JSON + Fabric loader libraries, resolved with the OS architecture rules and natives extraction.
- `--accessToken` is injected at spawn time only. The log formatter must redact it from any command line or error surfaced to the UI or files; never persist full argv.
- `client_mods/` jars are synced to the client's `mods/` directory before spawn.

### 5.2 Modrinth Cross-Play Filtering Logic

To prevent hosts from accidentally breaking Bedrock compatibility, every Modrinth search query enforces the following facet structure when Cross-Play Safe Mode is active:

```json
"facets": [
  ["project_type:mod"],
  ["categories:fabric"],
  ["versions:<mc_version>"],
  ["client_side:optional", "client_side:unsupported", "server_side:unsupported"]
]
```

When installing a chosen mod via `GET /v2/project/{id}/version`, inspect the project's `server_side` and `client_side` fields to route the downloaded `.jar` automatically:

- **Route to `<Profile>/server/mods/`:** `server_side` is `"required"` or `"optional"` AND `client_side` is NOT `"required"`.
- **Route to `<Profile>/client_mods/`:** `client_side` is `"required"` AND `server_side` is `"unsupported"` (pure client-side performance, HUD, or shader mods).

### 5.3 Geyser YAML Patch Specification

After the initial silent server boot creates `config/Geyser-Fabric/config.yml`, apply these exact YAML updates via `serde_yaml_ng`:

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

Additionally, `server.properties` must contain `online-mode=true`. `server_manager.rs` validates this value at boot and raises a visible error (rather than starting an offline server) if it is ever `false` or missing.

---

## 6. Sequential Vibecoding Build Roadmap

Feed these phases one at a time into your AI coding IDE. Verify each phase builds, passes its tests, and runs cleanly before moving to the next.

### Phase 0: Brand & Legal Baseline + Toolchain

Register `brisklauncher.gg` / `brisklauncher.com` and secure Discord, X/Twitter, and YouTube handles. On the dev machine install Rust (stable, MSVC toolchain), Node.js 20+, the Tauri prerequisites for Windows, and WebView2—WebView2 is preinstalled on Windows 11 and current Windows 10. Verify `cargo --version`, `node --version`, `npm run tauri --version` (after scaffold). Keep the README disclaimer as the source of truth for `core/constants.rs`.

### Phase 1: Tauri Scaffold, UI Shell & Profile Manager

Scaffold the Tauri 2 + React/TypeScript/Vite app into this repo. Build the dark-mode shell with the left sidebar (Worlds, Mod Browser, Live Console, Account, About), status bar, and view router. Implement `core/profile_manager.rs` with unit tests (temp dirs) to create, list, update, and delete World Profiles as JSON in `data/profiles/`, and expose it through `commands/profiles.rs` with typed DTOs mirrored in `src/lib/types.ts`. Add `AboutView.tsx` with the non-affiliation disclaimer, version, and third-party license notices.

### Phase 2: Official Microsoft Account System (Rust)

Register the Brisk Launcher public-client Entra app (personal accounts, loopback redirect). Implement `core/auth.rs`: authorization code + PKCE loopback flow in the system browser, device-code fallback, `keyring` refresh-token storage, Xbox Live → XSTS → Minecraft login chain, ownership check, profile fetch, silent refresh, and sign-out. Expose it through `commands/auth.rs` and wire `AccountView.tsx`. **Do not** add offline/cracked account support, custom username entry, offline UUID generation, or any `online-mode=false` configuration. Add a test asserting `server.properties` is always written with `online-mode=true` and that log redaction strips token values.

### Phase 3: Minecraft Engine, Server Manager & Solo Sessions

Implement `core/minecraft/` (piston-meta version/asset/library installer with SHA-1 verification, Java 21 runtime fetch, Fabric loader profile + server jar, client/server launch command builders) and `core/server_manager.rs` (non-blocking server process, EULA handling, console streaming, graceful `stop`). Implement `core/session.rs` and wire the **Play Solo** button: profile → server boot → auto-join client → live console → clean teardown → crash recovery lockfile.

### Phase 4: Automated Cross-Play Bridge (Geyser, Floodgate, Console Support)

Implement `core/crossplay_setup.rs` to fetch `Geyser-Fabric`, `Floodgate-Fabric`, and `MCXboxBroadcast` on profile creation, run the initial silent boot to generate default configs, copy `key.pem`, and patch `config.yml` (`auth-type: floodgate`, `clone-remote-port: true`). Patch Floodgate's `config.yml` so `player-link.require-link: false`: Bedrock players authenticate through Xbox Live and only need Minecraft: Bedrock Edition purchased — no Java account or account linking. Add the per-world player allowlist (`core/allowlist.rs`, `allowlist.json`): Java players are added to the server whitelist with `whitelist add`, Bedrock players through Floodgate's `fwhitelist add`; the host is always allowed, stale entries are removed at boot, and `white-list`/`enforce-whitelist` are written to `server.properties` (never `online-mode`). Add the MCXboxBroadcast device-code linking flow (open Microsoft's device-login page, show the code in the UI, store the bridge link status, allow unlink). Ensure Solo sessions do not expose any bridge invites.

### Phase 5: Built-In Modrinth Browser & Smart Mod Router

Implemented `core/modrinth_client.rs` (reqwest, descriptive User-Agent, facets filtering, version download, metadata-based server/client routing) and `src/views/ModBrowserView.tsx`. Search bar, version badge, **Cross-Play Safe Only** switch, and 1-click Install / Remove buttons route jars to either `server/mods/` or `client_mods/`. Cross-play safety is assessed from Modrinth's `server_side`/`client_side` flags: server-side mods are safe for Bedrock/console friends, client-only mods are flagged unsafe. The `ModrinthClient` is also used by `commands/mods.rs` for search, version listing, install, remove, and list-installed operations.

### Phase 6: Online Tunneling (playit.gg), Go Online & Public Packaging

Implemented `core/tunnel_manager.rs` to manage `data/tools/playit.exe`, surface the claim link on first run, parse public TCP and UDP addresses, and implement **Go Online** / **Go Offline** mid-session without restarting the server. One-click **Copy Java Address** and **Copy Bedrock IP:Port** buttons on the dashboard. `playit.exe` is downloaded on first use from the playit.gg GitHub releases. Tunnel process PID is tracked in `data/app.lock` for crash recovery.

```bat
npm install
npm run tauri build
```

This produces the standalone executable and installer under `src-tauri/target/release/`. Sign the executable before broad distribution if budget allows; document the unsigned-build warning until then.

---

## 7. Public Distribution & Quality Checklist Before Sharing Your `.exe`

**Brand & Legal**

- [x] Non-affiliation disclaimer is visible in the README, website footer, launcher first-run screen, and About / Legal view (§0.2).
- [x] App icon, logo, and screenshots use original Brisk Launcher artwork — no Mojang/Microsoft assets. (SVG icon set in `src/components/Icons.tsx` is original hand-drawn geometry; `src-tauri/icons/*.png` / `*.ico` brand assets are original Brisk artwork.)
- [ ] `brisklauncher.gg` / `brisklauncher.com` resolve to the official site with the disclaimer in the footer; matching Discord, X/Twitter, and YouTube handles are secured.
- [x] Repository and release notes state the project is independent and not affiliated with or endorsed by Mojang Studios or Microsoft. (See [`RELEASE_NOTES.md`](./RELEASE_NOTES.md).)
- [x] Installed app and installer contain **no** Minecraft jars/assets and no offline/cracked account code (grep the repository for `online-mode=false`, `offline`, `cracked` before tagging a release; confirm `online-mode=true` is enforced in tests).
- [x] Third-party licenses (Fabric, Geyser, Floodgate, MCXboxBroadcast, playit.gg, Tauri, React, and all Rust crates used) are acknowledged in the About view or `NOTICE` file.

**Technical**

- [x] **Windows Firewall Prompt:** Documentation or first-run screen reminds hosts to click **Allow Access** when Windows Defender Firewall prompts for Java and `playit.exe`.
- [x] **Java Runtime Fetch:** On a clean PC without Java installed, the launcher downloads and verifies Java 21 into `data/runtimes/` and launches the client and server. (Documented in [`README.md`](./README.md) "Java Runtime (automatic)" section.)
- [x] **Graceful Crash Recovery:** The lockfile / process-cleanup check (§4.5) removes stale Java and tunnel processes after a crash before a new session starts.
- [x] **Auth Enforcement:** Starting a session is impossible while signed out; a freshly generated server always has `online-mode=true` and Geyser `auth-type: floodgate`; no token appears in logs or UI.
- [x] **Solo Isolation:** In Solo state no `playit.exe` process is running and no invite address is shown.
- [x] **Go Online:** Moving Solo → Online → Solo keeps the same server process and world; no disconnect of the host occurs.
- [x] **Packaging:** `.exe` + `.msi` build cleanly via `npm run tauri build` (verified 2026-12-28).

---

## Appendix A — Changes from v2.0 to v3.0

| Area | v2.0 | v3.0 (this document) |
|---|---|---|
| Implementation stack | Python 3.11 + CustomTkinter + minecraft-launcher-lib | **Rust (stable) + Tauri 2 + React/TypeScript/Vite**; custom Rust Minecraft engine (§0.4, §3, §5) |
| Launch command & packaging | `python main.py`; PyInstaller one-file `.exe` | `npm run tauri dev`; `npm run tauri build` (native exe + installer) |
| Session modes | Start Session = always online with tunnel | **Play Solo, Go Online, Go Offline, Start Online, Stop Session** with a no-restart state machine (§2.6, §4.3–4.5) |
| Solo play | Not supported | Solo uses the profile's local server so Solo and Online share one world |
| Auth implementation | `minecraft-launcher-lib` Microsoft module | Native Rust OAuth 2.0 PKCE loopback flow + Xbox Live → XSTS → Minecraft chain + `keyring` / `zeroize` (§2.5, §5) |
| Minecraft engine | `minecraft-launcher-lib` + Fabric installer calls | `core/minecraft/`: piston-meta, asset/library rules, SHA-1 verification, Java runtime manifest, Fabric Meta, launch args (§3, §5.1) |
| IPC | Direct Python calls from Tkinter views | Typed Tauri commands + events (§3.1) |
| File tree | `core/*.py`, `ui/*.py` | `src/` React app + `src-tauri/src/core/*.rs` + `commands/*.rs` (§3) |
| Roadmap | 7 phases (0–6) Python-oriented | 7 phases (0–6) rewritten for Tauri/Rust; Phase 6 adds Go Online; Phase 4 adds device-code bridge linking |
| Checklist | Firewall, Java fetch, crash recovery, auth | Adds Solo isolation and Go Online continuity checks; packaging checks now Tauri-based |

### Earlier revision (v1.0 → v2.0), retained in substance

- Renamed product/repo to Brisk Launcher; added disclaimer, brand rules, About view, and release-checklist legal items.
- Deleted the v1.0 "IDE Extension Slot" for offline/cracked accounts; enforced official Microsoft OAuth only, `online-mode=true`, encrypted per-user token storage, and a sign-in gate before sessions.
