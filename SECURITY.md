# Security Policy

## Supported versions

Brisk Launcher is pre-release. Only the `main` branch is supported; there are no released versions yet.

## Reporting a vulnerability

**Do not open a public issue for security problems.**

Use GitHub's private vulnerability reporting instead:

1. Open the repository's **Security** tab.
2. Click **Report a vulnerability**.
3. Describe the issue, the steps to reproduce it, and its potential impact.

If private reporting is not enabled, contact the maintainer directly via GitHub ([@pythonbygabby](https://github.com/pythonbygabby)) and ask for a private channel before sharing details.

Please include:

- What the problem is and which module (see `SPEC.md` §3) it affects
- Steps to reproduce or a proof of concept
- Impact (e.g. token disclosure, account takeover, world corruption, arbitrary code execution)

You can expect an acknowledgement as soon as practical. This is a solo-maintained project, so fixes are best-effort; recognized reports will be credited unless you prefer otherwise.

## Security model (what matters to us)

- **Authentication:** official Microsoft OAuth 2.0 only. Brisk Launcher never sees or stores a user's Microsoft password. Offline/cracked account support is permanently out of scope.
- **Tokens:** access tokens stay in memory; refresh tokens are stored encrypted per Windows user through the OS credential store (DPAPI / Credential Manager) and must never appear in logs, console output, `profile.json`, or crash reports.
- **Server enforcement:** profiles always run with `online-mode=true`; Geyser is always patched to `auth-type: floodgate`. Starting a session signed out is never allowed.
- **Downloads:** runtimes and bridge components are fetched from the official sources listed in `SPEC.md` §5. Integrities are checked where the upstream source provides them.
- **Local data:** worlds, permissions, and tokens never leave the host's PC except as required by the active session (Minecraft multiplayer traffic and the playit.gg tunnel).

## Out of scope

- Vulnerabilities in third-party services and projects (Mojang/Microsoft services, playit.gg, Modrinth, GeyserMC, Floodgate, MCXboxBroadcast, Fabric) — report those upstream.
- Issues that require an attacker to already control the host machine or its Windows user account.
- Reports premised on enabling offline mode or cracked accounts — those configurations are unsupported by design.
