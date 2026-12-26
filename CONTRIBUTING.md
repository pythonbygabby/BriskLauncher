# Contributing to Brisk Launcher

Thanks for wanting to help. Brisk Launcher is at the pre-release stage — the specification is complete and implementation follows the phases in [`SPEC.md`](./SPEC.md).

## Non-negotiable rules

Every contribution must respect the project's legal and authentication policy:

1. **Official Microsoft authentication only.** No offline, "cracked", or custom-username accounts; no offline UUID generation; no `online-mode=false` anywhere. Pull requests that add or expose any of these will be closed without review.
2. **Bedrock/console compatibility stays safe by default.** New features must not bypass or weaken Cross-Play Safe Mode.
3. **No Minecraft game files, assets, or Mojang/Microsoft artwork** may be committed, bundled, or redistributed.
4. **No brand impersonation.** Do not present Brisk Launcher as affiliated with or endorsed by Mojang Studios or Microsoft, and do not use their logos.
5. **No secrets in commits.** Never commit tokens, `.env` files, certificates, or world saves. `data/runtimes/`, `data/profiles/`, and `*.pem` are already ignored.

## Reporting bugs and proposing features

- Open a GitHub issue using the templates when available. For anything large (a new subsystem or roadmap change), open an issue **before** writing code so the approach can be agreed first.
- Check `SPEC.md` first — the behaviour you are reporting may already be specified there.

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Keep the change focused; one feature or fix per PR.
3. Follow the structure and module boundaries in `SPEC.md` §3. If you must deviate, explain why in the PR description.
4. Include a short explanation of how you tested the change.
5. Make sure you have the right to submit the code. By opening a pull request you agree that your contributions are licensed under the project's [MIT License](./LICENSE).

## Development environment

The project targets Windows 10/11 and is built with **Rust (stable, MSVC toolchain) + Tauri 2**, with a **React + TypeScript + Vite** interface. Prerequisites are listed in the [Tauri Windows guide](https://tauri.app/start/prerequisites/) (Rust via rustup, Visual Studio 2022 Build Tools with "Desktop development with C++", WebView2); you also need Node.js 20+.

Setup:

```bat
npm install
npm run tauri dev
```

Production builds use `npm run tauri build`. Rust code lives in `src-tauri/src/`, frontend code in `src/` (see `SPEC.md` §3). Business logic in `src-tauri/src/core/` should stay free of Tauri types so it can be unit-tested with `cargo test`.

## Questions

Open a GitHub issue with the `question` label, or reach the maintainer through the repository's Discussions/Issues tab. Security problems must never be reported in a public issue — see [`SECURITY.md`](./SECURITY.md).
