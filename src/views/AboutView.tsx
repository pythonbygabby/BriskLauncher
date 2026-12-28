import { BrandMark } from "../components/BrandMark";
import { DISCLAIMER, LICENSE_URL, PROJECT_URL } from "../lib/brand";
import { openExternal } from "../lib/ipc";
import type { AppInfo } from "../lib/types";

export function AboutView({ info }: { info: AppInfo | null }) {
  const projectUrl = info?.projectUrl ?? PROJECT_URL;
  const licenseUrl = info?.licenseUrl ?? LICENSE_URL;
  const version = info?.version ?? "0.1.0";
  const disclaimer = info?.disclaimer ?? DISCLAIMER;

  return (
    <section className="view active" data-view-panel="about">
      <div className="about-panel">
        <BrandMark className="about-mark" size={38} />
        <h2 className="about-name">Brisk Launcher</h2>
        <div className="about-version">
          Version {version} · Phase 1 · Built with Tauri 2, Rust, and React
        </div>
        <div className="about-rule" />
        <p className="about-disclaimer">{disclaimer}</p>
        <div className="about-links">
          <button
            type="button"
            className="btn"
            onClick={() => void openExternal(projectUrl)}
          >
            <svg aria-hidden="true"><use href="#i-ext" /></svg>
            GitHub repository
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => void openExternal(licenseUrl)}
          >
            <svg aria-hidden="true"><use href="#i-ext" /></svg>
            MIT License
          </button>
        </div>
        <div className="about-rule" />
        <div className="about-notices">
          <h4 className="about-notices-title">Third-party notices</h4>
          <p className="about-notice">
            <strong>playit.gg</strong> — tunneling agent (playit.gg, MIT).
            Used for zero-port-forward online sessions.{" "}
            <a href="https://playit.gg/" rel="noopener noreferrer" target="_blank">
              playit.gg
            </a>
          </p>
          <p className="about-notice">
            <strong>Geyser + Floodgate</strong> — Java↔Bedrock cross-play
            (GeyserMC, LGPL/GPL). Used for console and mobile friends.
          </p>
          <p className="about-notice">
            <strong>MCXboxBroadcast</strong> — Xbox Live Friends presence
            (MCXboxBroadcast, MIT).
          </p>
          <p className="about-notice">
            <strong>Fabric</strong> — Minecraft mod loader (Fabric, MIT).
          </p>
          <p className="about-notice">
            <strong>Tauri · React · Vite · Modrinth</strong> — app framework,
            UI library, build tool, and mod catalog.
          </p>
          <p className="about-notice">
            Brisk Launcher does not distribute Minecraft game files. You must
            own a legitimate copy of Minecraft on each platform you play.
          </p>
        </div>
        <div className="about-fine">
          © 2026 Gabriel E. Etok · Open source under the MIT License
        </div>
      </div>
    </section>
  );
}
