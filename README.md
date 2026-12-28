<div align="center">

# Brisk Launcher

**Your PC. Your world. Everyone plays.**

A standalone Windows launcher that turns your PC into a one-click Minecraft session host
for Java, mobile, and console players — no server rental, no port-forwarding, no mod headaches.

[![Status](https://img.shields.io/badge/status-pre--release-orange)](#project-status)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-blue)](#requirements)
[![Stack](https://img.shields.io/badge/stack-Rust%20%7C%20Tauri%202%20%7C%20React-000000)](#how-it-works)
[![Auth](https://img.shields.io/badge/auth-Microsoft%20OAuth%202.0-0078D4)](#authentication--privacy)
[![License](https://img.shields.io/badge/license-MIT-green)](./LICENSE)

</div>

> **Brisk Launcher is an independent project and is not affiliated with, endorsed by, or associated with Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Synergies AB. Brisk Launcher does not distribute Minecraft game files; it launches the game using the player's own legitimately owned Microsoft account.**

---

## What is Brisk Launcher?

Minecraft is at its best when everyone is in the same world. In practice, that's the hardest part to set up: someone has to rent a server, someone has to port-forward, and someone spends the first hour troubleshooting why the console players can't join.

**Brisk Launcher removes that whole conversation.** You save a world as a Profile, then choose how you want to play:

- **Play Solo** — one click boots your world and drops you in. No tunnel, no invites, nobody else can join. Just you, your mods, and your world.
- **Go Online** — already playing solo and friends want in? One click starts the playit.gg tunnel without restarting the world. Share the copied Java address or Bedrock IP:Port.
- **Go Offline** — close the tunnel and return to Solo while the world keeps running.
- **Copy Java Address / Copy Bedrock IP:Port** — one-click copy buttons on the dashboard when the tunnel is active.
- **Start Online** — the one-click version for when everyone's already waiting.

Behind the scenes, Brisk Launcher spins up an isolated Fabric server for that world on your PC (nothing runs in the cloud), opens a secure internet tunnel when you go online, brings your Java client straight into the world, and lets Xbox, PlayStation, Switch, and mobile friends join through their Friends list or a simple IP:Port.

Click **Stop Session** when you're done. The server saves cleanly, the tunnel closes, and your world sits safely on your own drive until next time.

## Why Brisk Launcher

| The usual way | With Brisk Launcher |
|---|---|
| Rent a server every month, even if you play twice a week | Your own PC hosts the session; nothing to rent |
| Port-forward your router or mess with CGNAT | Built-in tunnel (playit.gg) — works on home Wi-Fi, campus, or apartment networks |
| Console and mobile friends can't join a Java world | Geyser + Floodgate + MCXboxBroadcast bridge built in and configured for you |
| Mods break Bedrock clients with no warning | Cross-Play Safe Mode filters and routes mods automatically |
| Reconfigure everything for a second world | Each world is a self-contained Profile you reopen with one click |
| "Just download this launcher" from sketchy sites | Official Microsoft sign-in only, encrypted token storage, public spec |

## Features

- **Play Solo or Go Online — same world** — every session uses the Profile's own local server, so playing alone tonight and inviting friends tomorrow happens in one save. Go Online mid-session without restarting the world.
- **Isolated World Profiles** — every world keeps its own saves, server config, Minecraft version, Fabric loader, RAM allocation, and mods in `data/profiles/<name>/`. Multiple worlds never collide.
- **One-click cross-play** — automatic setup of Geyser-Fabric and Floodgate-Fabric, plus MCXboxBroadcast so console and mobile friends can join from their Friends lists. Bedrock players authenticate with Xbox Live on their own device and only need Minecraft: Bedrock Edition — no Java account required.
- **Player allowlist** — per-world approved-player list that accepts both Java usernames and Xbox gamertags (mobile/console), enforced through the server whitelist and Floodgate's `fwhitelist`. Only approved players and the host can join; the host is always allowed.
- **Zero port-forwarding** — bundled playit.gg agent with one-click **Copy Java Address** and **Copy Bedrock IP:Port** buttons.
- **In-app Modrinth browser** — search Fabric mods for your exact Minecraft version, install and remove without touching folders.
- **Cross-Play Safe Mode (on by default)** — flags mods that Bedrock/console friends can&rsquo;t use, routes server-side mods to `server/mods/` and client-only mods to `client_mods/`.
- **Graceful saves** — closing Minecraft or stopping a session tells the server to save and shut down cleanly; a crash-recovery check cleans up stale processes on next launch.
- **Official Microsoft sign-in only** — no passwords stored, no offline-mode shortcuts.
- **Smooth and lightweight** — a native Rust backend with a modern Tauri/React interface: instant startup, small footprint, no bundled Python runtime.

Solo sessions never open a tunnel, so when you're chilling alone, nobody can reach your world.

## How it works

```text
        +----------------------------- Your PC -----------------------------+
        |                                                                  |
        |   Brisk Launcher                                                 |
        |     |-- Fabric server (per Profile)  <-- localhost:25565 --> your Minecraft client
        |     |-- Geyser + Floodgate           (Bedrock :19132)
        |     `-- MCXboxBroadcast            (Xbox Live presence)
        |                                                                  |
        +---------------+---------------+------------------+---------------+
                        |                               |
          playit.gg TCP tunnel              playit.gg UDP tunnel
                        |                               |
                        v                               v
                Java friends                   Bedrock / mobile
                paste address                  join via Friends list
                                               or IP:Port
```

| Player | How they connect | What you give them |
|---|---|---|
| You (Java) | Launched automatically into `localhost` | — |
| Java PC friends | Public tunnel address | **Copy Java Address** |
| iOS / Android | IP:Port or Xbox Friends list | **Copy Bedrock IP & Port** |
| Xbox / PlayStation / Switch | Your linked Xbox profile appears in their Friends list | — |

> The playit.gg tunnels only run while you are **Online**. In **Solo** everything stays on your machine — no tunnel, no invites, no public exposure.

See [`SPEC.md`](./SPEC.md) for the full architecture, API references, build phases, and session-mode rules.

## Project status

**Pre-release.** The engineering specification (v3.0, Rust + Tauri revision) is complete; implementation follows the roadmap in [`SPEC.md`](./SPEC.md):

- [x] Specification & architecture
- [x] Phase 0 — Brand & legal baseline + toolchain
- [x] Phase 1 - Tauri scaffold, UI shell & profile manager
- [x] Phase 2 - Official Microsoft account system (Rust)
- [x] Phase 3 — Minecraft engine, server manager & Solo sessions
- [x] Phase 4 — Cross-play bridge (Geyser, Floodgate, MCXboxBroadcast) + player allowlist
- [x] Phase 5 — Modrinth browser & smart mod router
- [x] Phase 6 — Tunneling, Go Online & `.exe` packaging

No public `.exe` is available yet. Watch this repository or the Releases page for the first build.

## Requirements

- Windows 10 or 11 (64-bit)
- A legitimately owned Minecraft: Java Edition account signed in with Microsoft
- Friends joining from mobile or console only need their own Xbox Live account that owns Minecraft: Bedrock Edition — no Java account or account linking is required
- 4 GB RAM or more (allocatable per Profile, 2–16 GB)
- A stable internet connection for online friends (the host's upload speed sets the experience)

Java, Fabric, and the game files are fetched automatically on first run — you do not need Java installed. Windows WebView2, which displays the modern interface, ships with Windows 11 and current Windows 10.

### Java Runtime (automatic)

Brisk Launcher downloads and verifies Adoptium Temurin 21 for Windows x64 into
`data/runtimes/java-21/` on first use:

1. On session start, `ensure_java_21()` checks whether `data/runtimes/java-21/bin/java.exe` already exists.
2. If missing, it queries the [Adoptium API v3](https://api.adoptium.net/) for the latest Temurin 21 HotSpot Windows x64 `.zip` asset.
3. The zip is downloaded and extracted using PowerShell's `Expand-Archive` (no extra decompression crates).
4. SHA-256 verification is applied where available; the `java.exe` path is recorded for both server and client launches.

The runtime is private to each Brisk Launcher installation and never requires a system-wide Java install or changes to `PATH`.

## Getting started

### Players

The first public build will be published under **Releases**. Until then, there is nothing to install.

### Developers

The project layout is documented in [`SPEC.md`](./SPEC.md) §3. Brisk Launcher is built with **Rust + Tauri 2** (backend) and **React + TypeScript + Vite** (interface). To run from source:

```bat
git clone https://github.com/pythonbygabby/BriskLauncher.git
cd BriskLauncher
npm install
npm run tauri dev
```

You will need Rust (stable, MSVC toolchain), Node.js 20+, and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/). Builds use:

```bat
npm run tauri build
```

> Verified on Windows 11 with Rust 1.101, Node 22, and Visual Studio 2022 Build Tools (MSVC v143 + Windows 11 SDK). `npm run build` and the Rust backend tests (`cargo test` inside `src-tauri/`) cover what exists so far; the interface falls back to a browser-preview mock when opened outside Tauri.

### Microsoft sign-in setup (developers)

Brisk Launcher signs in with its own public-client Azure Entra application. Sign-in stays disabled until an Application (client) ID is configured:

1. In the Azure portal, open **Microsoft Entra ID → App registrations → New registration**.
2. Under **Supported account types**, choose **Personal Microsoft accounts only**.
3. Under **Redirect URI**, choose **Public client/native (mobile & desktop)** and enter `http://localhost`.
4. Leave **Allow public client flows** enabled (default for this platform) and do not create a client secret.
5. Copy the **Application (client) ID** into `MS_CLIENT_ID` in `src-tauri/src/constants.rs`.

The client ID is a public identifier, not a secret. Brisk Launcher uses Authorization Code + PKCE in the system browser with a loopback listener on `127.0.0.1`, and falls back to the Microsoft device-code flow when no browser can be opened. Refresh tokens are stored per Windows user in Windows Credential Manager; access tokens stay in memory only.

## Authentication & privacy

- **Microsoft OAuth 2.0 only.** Sign-in happens on Microsoft's own page; Brisk Launcher never sees or stores your password.
- **Tokens are encrypted** per Windows user using the OS credential store. Access tokens stay in memory only.
- **Nothing is logged in plain text.** Tokens never appear in the Live Console view, log files, or crash reports.
- **Nothing leaves your PC except what a session needs.** World saves stay local; Brisk Launcher has no account system, telemetry, or cloud storage.
- **Linking a console bridge account is optional and separate.** If you want console friends to see your session, MCXboxBroadcast asks you to link a secondary Xbox account via Microsoft's device-code page. You can unlink it at any time from the Account tab.

## What Brisk Launcher will never do

- Support "cracked" or offline accounts, custom usernames, or `online-mode=false` servers
- Bundle or redistribute Minecraft game files, assets, or libraries
- Use Mojang or Microsoft logos, artwork, or branding as its own
- Sell your data, show ads, or phone home

These aren't just promises in a README — they're enforced in the spec, the code, and the release checklist.

## FAQ

**Is this allowed? Do I need a Minecraft account?**
Yes, and yes. Brisk Launcher launches the copy of Minecraft that your Microsoft account already owns. It is an independent tool — see the disclaimer at the top.

**Can I just play alone without inviting anyone?**
Yes. Choose **Play Solo** — your world runs locally with no tunnel and no invites, and it's the same world you can open to friends later with **Go Online**.

**Do my friends need to install anything?**
No. Java friends paste the address you send them. Mobile and console friends join from their Friends list (or IP:Port on mobile).

**Does my PC need to stay on?**
Yes — your PC is the server. When you close the session or your PC sleeps, the world goes offline, but the world save stays on your drive.

**How many players can join?**
That depends on your upload speed, RAM allocation, and the mods in your Profile. Small friend groups (2–10) are the sweet spot.

**Will my mods break console/mobile players?**
Cross-Play Safe Mode (default) filters out mods that require Bedrock clients to install custom content. You can turn it off for Java-only worlds, but expect Bedrock friends to fail to join.

**Where are my worlds and settings stored?**
Under `data/profiles/<Profile_Name>/` in the app folder. Back that folder up and you've backed up your worlds.

**Is it open source?**
Yes — Brisk Launcher is released under the [MIT License](./LICENSE). Contributions are welcome under the policy below.

## Contributing

Contributions are welcome — bug reports first, then PRs. Two hard rules:

1. **No offline/cracked account support in any form.** PRs adding `online-mode=false`, offline UUIDs, or custom username login will be closed without review.
2. **Keep Bedrock/console compatibility safe by default.** New features should respect Cross-Play Safe Mode.

By opening a pull request you agree that your contributions are licensed under the [MIT License](./LICENSE).

See [`SPEC.md`](./SPEC.md) for the architecture and roadmap, and open an issue before starting anything large. Full details are in [`CONTRIBUTING.md`](./CONTRIBUTING.md); security reports go through [`SECURITY.md`](./SECURITY.md), and all project spaces follow the [`CODE_OF_CONDUCT.md`](./CODE_OF_CONDUCT.md).

## License

Brisk Launcher is released under the [MIT License](./LICENSE).

## Acknowledgements

Brisk Launcher stands on the work of these projects:

- [Tauri](https://tauri.app/) — native app shell
- [Rust](https://www.rust-lang.org/) and its ecosystem (`tokio`, `reqwest`, `serde`, `keyring`, `zeroize`) - backend engine
- [React](https://react.dev/) + [TypeScript](https://www.typescriptlang.org/) + [Vite](https://vite.dev/) — interface
- [Fabric](https://fabricmc.net/) — mod loader and server launcher
- [GeyserMC](https://geysermc.org/) — Geyser and Floodgate, the Java ↔ Bedrock bridge
- [MCXboxBroadcast](https://github.com/MCXboxBroadcast/Broadcaster) — Xbox Live presence for Bedrock/console joining
- [Modrinth](https://modrinth.com/) — mod discovery and distribution
- [playit.gg](https://playit.gg/) — tunneling

All trademarks belong to their respective owners.

---

**Brisk Launcher** · independent project · not affiliated with or endorsed by Mojang Studios or Microsoft
