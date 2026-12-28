# Brisk Launcher — Release Notes v0.1.0

## Independent Project Disclaimer

Brisk Launcher is an independent project and is not affiliated with, endorsed by, or associated with Mojang Studios or Microsoft. Minecraft is a trademark of Mojang Synergies AB. Brisk Launcher does not distribute Minecraft game files; it launches the game using the player's own legitimately owned Microsoft account.

## What's New in v0.1.0

### Play Solo or Go Online
- **Play Solo** — boot your world's local Fabric server and drop your Java client into it. No tunnel, no public exposure, no invites.
- **Go Online** — already playing Solo and friends want in? One click starts the playit.gg tunnel without restarting the world. Share the copied Java address or Bedrock IP:Port.
- **Go Offline** — close the tunnel and return to Solo while the world keeps running.

### Official Microsoft Sign-In Only
- OAuth 2.0 Authorization Code + PKCE through the official Microsoft authorization page in your system browser.
- Device-code fallback for environments where a browser redirect isn't available.
- Access tokens stay in memory (zeroized on drop); refresh tokens are persisted per Windows user in Windows Credential Manager.
- Minecraft: Java Edition ownership is verified through the `entitlements/mcstore` chain before every session.
- **No offline / "cracked" accounts, no custom username entry, no `online-mode=false`.** `server.properties` is always written with `online-mode=true`.

### Cross-Play (Java + Mobile + Console)
- Automatic Geyser-Fabric + Floodgate-Fabric setup when creating a world with cross-play enabled.
- Bedrock players authenticate through Xbox Live on their own device and need only Minecraft: Bedrock Edition — no Java account required.
- MCXboxBroadcast device-code linking so Xbox, PlayStation, Switch, and mobile friends can see your session in their Friends list.

### Player Allowlist
- Per-world approved-player list supporting Java usernames and Xbox gamertags (mobile/console).
- Enforced through the server whitelist and Floodgate's `fwhitelist`.
- Only approved players and the host can join; the host is always allowed.

### Mod Browser (Fabric)
- Search Modrinth for Fabric mods matched to your world's Minecraft version.
- Cross-Play Safe Only switch hides mods that Bedrock/console friends can't use.
- Server-side mods route to `server/mods/`; client-only mods route to `client_mods/`.
- One-click install / remove.

### Zero Port-Forwarding
- Bundled playit.gg agent opens a public TCP tunnel (Java friends) and UDP tunnel (Bedrock friends) with no router configuration.
- One-click **Copy Java Address** and **Copy Bedrock IP:Port** buttons on the dashboard.

### System Requirements
- Windows 10 or 11 (64-bit)
- A legitimately owned Minecraft: Java Edition account signed in with Microsoft
- Friends joining from mobile or console need their own Xbox Live account that owns Minecraft: Bedrock Edition
- 4 GB RAM or more (allocatable per world, 2–16 GB)
- A stable internet connection for online friends

### Third-Party Notices
See [`NOTICE`](./NOTICE) for the full list of third-party software licenses (Fabric, Geyser, Floodgate, MCXboxBroadcast, playit.gg, Tauri, React, Vite, Rust crates, and fonts).

## What's Not Included
- Brisk Launcher does not distribute Minecraft game files. You must own a legitimate copy of Minecraft on each platform you play.
- Brisk Launcher does not support offline / "cracked" accounts, custom username entry, or `online-mode=false`.
