import { BrandMark } from "../components/BrandMark";
import { DISCLAIMER, LICENSE_URL, PROJECT_URL } from "../lib/brand";
import { openExternal } from "../lib/ipc";
import type { AppInfo } from "../lib/types";

interface AboutViewProps {
  info: AppInfo | null;
}

const ACKNOWLEDGEMENTS = [
  "Fabric — mod loader and server launcher",
  "GeyserMC — Geyser and Floodgate, the Java ↔ Bedrock bridge",
  "MCXboxBroadcast — Xbox Live presence for console and mobile joining",
  "Modrinth — mod discovery and distribution",
  "playit.gg — tunneling",
  "Tauri, Rust, and React — the app shell and engine",
];

export function AboutView({ info }: AboutViewProps) {
  const projectUrl = info?.projectUrl ?? PROJECT_URL;
  const licenseUrl = info?.licenseUrl ?? LICENSE_URL;
  const version = info?.version ?? "0.1.0";
  const disclaimer = info?.disclaimer ?? DISCLAIMER;

  return (
    <section className="view">
      <header className="view-header">
        <div>
          <h1>About &amp; Legal</h1>
          <p className="view-subtitle">Who Brisk Launcher is, and who it isn&rsquo;t.</p>
        </div>
      </header>

      <div className="about-card">
        <div className="about-brand">
          <BrandMark size={56} />
          <div>
            <h2>Brisk Launcher</h2>
            <p>Version {version} · MIT License · Independent project</p>
          </div>
        </div>

        <blockquote className="disclaimer" aria-label="Non-affiliation notice">
          {disclaimer}
        </blockquote>

        <div className="about-links">
          <button type="button" className="btn btn-outline btn-sm" onClick={() => void openExternal(projectUrl)}>
            GitHub repository
          </button>
          <button type="button" className="btn btn-outline btn-sm" onClick={() => void openExternal(licenseUrl)}>
            MIT License
          </button>
        </div>
      </div>

      <div className="two-col">
        <div className="card">
          <h3>What Brisk Launcher will never do</h3>
          <ul className="check-list check-list-cross">
            <li>Support &ldquo;cracked&rdquo; or offline accounts, custom usernames, or offline-mode servers</li>
            <li>Bundle or redistribute Minecraft game files, assets, or libraries</li>
            <li>Use Mojang or Microsoft logos, artwork, or branding as its own</li>
            <li>Sell your data, show ads, or phone home</li>
          </ul>
        </div>

        <div className="card">
          <h3>Built on the work of</h3>
          <ul className="check-list">
            {ACKNOWLEDGEMENTS.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
          <p className="fine-print">All trademarks belong to their respective owners.</p>
        </div>
      </div>
    </section>
  );
}
