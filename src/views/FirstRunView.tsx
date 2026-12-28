/**
 * First-Run Onboarding — Phase 7.
 *
 * Shown once on the very first launch. Covers SPEC §7 release-readiness
 * items: non-affiliation disclaimer, Windows Firewall warning, and an
 * explanation that Brisk uses official Microsoft OAuth 2.0 only — no
 * cracked/offline accounts.
 */
import { useState } from "react";
import { openExternal } from "../lib/ipc";
import type { AppInfo } from "../lib/types";
import { DISCLAIMER, PROJECT_URL } from "../lib/brand";

interface FirstRunViewProps {
  info: AppInfo | null;
  onComplete: () => void;
}

export function FirstRunView({ info, onComplete }: FirstRunViewProps) {
  const projectUrl = info?.projectUrl ?? PROJECT_URL;
  const version = info?.version ?? "0.1.0";

  const [acknowledged, setAcknowledged] = useState(false);

  return (
    <section className="view active" data-view-panel="firstrun">
      <div className="firstrun-panel">
        <div className="firstrun-header">
          <div className="firstrun-mark">
            <svg aria-hidden="true"><use href="#i-mark" /></svg>
          </div>
          <h2 className="firstrun-title">Welcome to Brisk Launcher</h2>
          <span className="firstrun-version">Version {version}</span>
        </div>

        <div className="firstrun-body">
          <div className="firstrun-section">
            <h3 className="firstrun-section-title">What Brisk Launcher is</h3>
            <p className="firstrun-copy">
              Brisk Launcher turns your PC into a one-click Minecraft session
              host for Java, mobile, and console friends — with a Solo mode
              when you just want to play alone. Nothing runs in the cloud;
              your worlds stay on your own drive.
            </p>
          </div>

          <div className="firstrun-section">
            <h3 className="firstrun-section-title">Official Microsoft sign-in only</h3>
            <p className="firstrun-copy">
              Brisk Launcher authenticates exclusively through the official
              Microsoft OAuth 2.0 flow. Your password is never seen or stored
              by Brisk. Access tokens stay in memory; refresh tokens are kept
              in Windows Credential Manager.
            </p>
            <p className="firstrun-copy firstrun-note">
              <strong>Offline / "cracked" accounts are not supported.</strong>{' '}
              Brisk never asks for your Microsoft password, never generates
              offline UUIDs, and always runs the server with
              <code>online-mode=true</code>.
            </p>
          </div>

          <div className="firstrun-section">
            <h3 className="firstrun-section-title">Windows Firewall</h3>
            <p className="firstrun-copy">
              When you host a world, Windows Defender Firewall may prompt you
              to allow access for <strong>Java</strong> and{" "}
              <strong>playit.exe</strong> (the built-in tunnel agent). Click{" "}
              <strong>Allow Access</strong> so friends can join your world over
              the internet. Solo play never opens a tunnel and never triggers
              this prompt.
            </p>
          </div>

          <div className="firstrun-section">
            <h3 className="firstrun-section-title">Tunneling (playit.gg)</h3>
            <p className="firstrun-copy">
              Go Online uses the bundled playit.gg agent to open a public
              tunnel with no port-forwarding. On first use you&rsquo;ll be
              shown a claim link to register the tunnel at playit.gg.
            </p>
            <p className="firstrun-copy">
              Java friends connect via a public TCP address; Bedrock / mobile
              / console friends connect via a public UDP IP:Port.
            </p>
          </div>

          <div className="firstrun-section firstrun-legal">
            <h3 className="firstrun-section-title">Independent project</h3>
            <p className="firstrun-copy firstrun-disclaimer">
              {DISCLAIMER}
            </p>
            <p className="firstrun-copy firstrun-small">
              Source:{" "}
              <a
                href={projectUrl}
                rel="noopener noreferrer"
                target="_blank"
                onClick={(e) => {
                  e.preventDefault();
                  void openExternal(projectUrl);
                }}
              >
                {projectUrl}
              </a>
            </p>
          </div>
        </div>

        <div className="firstrun-footer">
          <label className="toggle-row">
            <span className="field-label">
              I understand Brisk uses official Microsoft sign-in only and
              always runs with online-mode=true
            </span>
            <input
              type="checkbox"
              className="switch-input"
              checked={acknowledged}
              onChange={(e) => setAcknowledged(e.target.checked)}
              disabled={!acknowledged && false}
            />
            <span className="switch" aria-hidden="true" />
          </label>
          <button
            className="btn primary"
            type="button"
            disabled={!acknowledged}
            onClick={onComplete}
          >
            Get Started
          </button>
        </div>
      </div>
    </section>
  );
}
