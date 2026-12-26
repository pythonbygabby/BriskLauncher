import { useEffect, useMemo, useState, type FormEvent } from "react";
import type { AppInfo, NewProfileInput, Profile } from "../lib/types";

interface ProfileModalProps {
  mode: "create" | "edit";
  profile?: Profile;
  info: AppInfo | null;
  onClose: () => void;
  onSubmit: (values: NewProfileInput) => Promise<void>;
}

const FALLBACK = { defaultMcVersion: "1.21.4", ramMinGb: 2, ramMaxGb: 16, ramDefaultGb: 4 };

export function ProfileModal({ mode, profile, info, onClose, onSubmit }: ProfileModalProps) {
  const defaults = info ?? FALLBACK;
  const [name, setName] = useState(profile?.name ?? "");
  const [mcVersion, setMcVersion] = useState(profile?.mcVersion ?? defaults.defaultMcVersion);
  const [fabricVersion, setFabricVersion] = useState(profile?.fabricVersion ?? "");
  const [ramGb, setRamGb] = useState(profile?.ramGb ?? defaults.ramDefaultGb);
  const [crossplay, setCrossplay] = useState(profile?.crossplayEnabled ?? true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  const title = useMemo(() => (mode === "create" ? "New World" : `Edit ${profile?.name ?? "World"}`), [mode, profile]);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await onSubmit({ name, mcVersion, fabricVersion, ramGb, crossplayEnabled: crossplay });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" role="presentation" onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}>
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="profile-modal-title">
        <header className="modal-header">
          <div>
            <h2 id="profile-modal-title">{title}</h2>
            <p className="modal-subtitle">
              {mode === "create"
                ? "A world profile keeps its own save, server, and mods."
                : "Changes apply the next time this world starts."}
            </p>
          </div>
          <button type="button" className="icon-button" aria-label="Close" onClick={onClose} disabled={busy}>
            ✕
          </button>
        </header>

        <form className="modal-body" onSubmit={handleSubmit}>
          <label className="field">
            <span className="field-label">World name</span>
            <input
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Cozy Cabin"
              maxLength={40}
              autoFocus
              required
            />
            <span className="field-hint">Letters, numbers, spaces, hyphens, and underscores. Up to 40 characters.</span>
          </label>

          <div className="field-row">
            <label className="field">
              <span className="field-label">Minecraft version</span>
              <input
                className="input"
                value={mcVersion}
                onChange={(e) => setMcVersion(e.target.value)}
                placeholder="1.21.4"
                maxLength={32}
                required
              />
            </label>
            <label className="field">
              <span className="field-label">Fabric loader</span>
              <input
                className="input"
                value={fabricVersion}
                onChange={(e) => setFabricVersion(e.target.value)}
                placeholder="Latest stable"
                maxLength={40}
              />
              <span className="field-hint">Leave blank for the latest stable loader.</span>
            </label>
          </div>

          <div className="field">
            <div className="field-label-row">
              <span className="field-label">RAM allocation</span>
              <span className="value-badge">{ramGb} GB</span>
            </div>
            <input
              className="range"
              type="range"
              min={defaults.ramMinGb}
              max={defaults.ramMaxGb}
              step={1}
              value={ramGb}
              onChange={(e) => setRamGb(Number(e.target.value))}
              aria-label="RAM allocation in gigabytes"
            />
            <div className="range-scale">
              <span>{defaults.ramMinGb} GB</span>
              <span>{defaults.ramMaxGb} GB</span>
            </div>
          </div>

          <label className="toggle-row">
            <span>
              <span className="field-label">Cross-play bridge</span>
              <span className="field-hint">
                Install Geyser + Floodgate + MCXboxBroadcast so mobile and console friends can join when you go online.
              </span>
            </span>
            <input
              type="checkbox"
              className="switch-input"
              checked={crossplay}
              onChange={(e) => setCrossplay(e.target.checked)}
            />
            <span className="switch" aria-hidden="true" />
          </label>

          {error && (
            <div className="alert alert-error" role="alert">
              {error}
            </div>
          )}

          <footer className="modal-footer">
            <button type="button" className="btn btn-ghost" onClick={onClose} disabled={busy}>
              Cancel
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              {busy ? "Saving…" : mode === "create" ? "Create World" : "Save Changes"}
            </button>
          </footer>
        </form>
      </div>
    </div>
  );
}
