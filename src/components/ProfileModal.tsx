import { useEffect, useMemo, useState, type ChangeEvent, type FormEvent } from "react";
import {
  addWorldSnapshot,
  getAllowlist,
  listWorldSnapshots,
  removeWorldSnapshot,
  setAllowlist,
} from "../lib/ipc";
import type {
  AllowEntry,
  AppInfo,
  NewProfileInput,
  Profile,
  WorldSnapshot,
} from "../lib/types";
import { Icon } from "./Icons";

interface ProfileModalProps {
  mode: "create" | "edit";
  profile?: Profile;
  info: AppInfo | null;
  onClose: () => void;
  onSubmit: (values: NewProfileInput) => Promise<void>;
  /** Ask the parent to refresh profiles and shelf covers after an album change. */
  onAlbumChanged: () => Promise<void>;
  /** Edit mode only: asks the parent to open the delete confirmation. */
  onRequestDelete?: (profile: Profile) => void;
}

const FALLBACK = { defaultMcVersion: "1.21.4", ramMinGb: 2, ramMaxGb: 16, ramDefaultGb: 4 };
const MAX_SNAPSHOTS = 24;
const ACCEPTED = "image/png,image/jpeg,image/webp";

function rangeFill(value: number, min: number, max: number): string {
  if (max <= min) return "0%";
  const pct = ((value - min) / (max - min)) * 100;
  return `${Math.max(0, Math.min(100, pct))}%`;
}

const MC_VERSIONS = ["1.21.4", "1.21.1", "1.20.1", "1.19.4", "1.18.2", "1.16.5"];

// ── Create World UI (visual card-based, like Aternos / Pterodactyl) ──
function CreateWorldCard({
  defaults,
  name,
  setName,
  mcVersion,
  setMcVersion,
  fabricVersion,
  setFabricVersion,
  ramGb,
  setRamGb,
  crossplay,
  setCrossplay,
  error,
}: {
  defaults: typeof FALLBACK;
  name: string;
  setName: (v: string) => void;
  mcVersion: string;
  setMcVersion: (v: string) => void;
  fabricVersion: string;
  setFabricVersion: (v: string) => void;
  ramGb: number;
  setRamGb: (v: number) => void;
  crossplay: boolean;
  setCrossplay: (v: boolean) => void;
  error: string | null;
}) {
  return (
    <section className="create-card">
      <div className="create-section">
        <h3 className="create-section-title">World name</h3>
        <input
          className="input create-name"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Cozy Cabin"
          maxLength={40}
          autoFocus
        />
        <span className="create-hint">
          Letters, numbers, spaces, hyphens, and underscores. Up to 40 chars.
        </span>
        {error && <span className="create-error">{error}</span>}
      </div>

      <div className="create-section">
        <h3 className="create-section-title">Minecraft version</h3>
        <div className="version-picker">
          {MC_VERSIONS.map((v) => (
            <button
              key={v}
              type="button"
              className={`version-chip${mcVersion === v ? " active" : ""}`}
              onClick={() => setMcVersion(v)}
            >
              {v}
            </button>
          ))}
          <button
            type="button"
            className={`version-chip${mcVersion === "custom" ? " active" : ""}`}
            onClick={() => setMcVersion("custom")}
          >
            Custom
          </button>
          {mcVersion === "custom" && (
            <input
              className="input custom-version"
              value={mcVersion === "custom" ? fabricVersion : ""}
              onChange={(e) => setMcVersion(e.target.value)}
              placeholder="e.g. 1.21.4"
              maxLength={32}
            />
          )}
        </div>
        <span className="create-hint">
          Fabric loader is installed automatically for your version.
        </span>
      </div>

      <div className="create-section">
        <h3 className="create-section-title">Memory</h3>
        <div className="ram-control">
          <div className="ram-row">
            <span className="ram-label">RAM</span>
            <span className="ram-value">{ramGb} GB</span>
          </div>
          <input
            id="profile-ram"
            className="ram-slider"
            style={{ ["--fill" as string]: rangeFill(ramGb, defaults.ramMinGb, defaults.ramMaxGb) }}
            type="range"
            min={defaults.ramMinGb}
            max={defaults.ramMaxGb}
            step={1}
            value={ramGb}
            onChange={(e) => setRamGb(Number(e.target.value))}
            aria-label="RAM allocation in gigabytes"
          />
          <div className="ram-scale">
            <span>{defaults.ramMinGb} GB</span>
            <span>{defaults.ramMaxGb} GB</span>
          </div>
          <span className="create-hint">
            More RAM = more mods and players, but uses more of your PC&rsquo;s memory.
          </span>
        </div>
      </div>

      <div className="create-section create-toggle">
        <label className="toggle-row">
          <span>
            <span className="field-label">Cross-play bridge</span>
            <span className="field-hint">
              Install Geyser + Floodgate so mobile and console friends can join.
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
      </div>
    </section>
  );
}

// ── Edit World UI (form-based, dense) ──
function EditWorldCard({
  defaults,
  profile,
  name,
  setName,
  mcVersion,
  setMcVersion,
  fabricVersion,
  setFabricVersion,
  ramGb,
  setRamGb,
  crossplay,
  setCrossplay,
  error,
  allowlist,
  onAllowlistChange,
}: {
  defaults: typeof FALLBACK;
  profile: Profile;
  name: string;
  setName: (v: string) => void;
  mcVersion: string;
  setMcVersion: (v: string) => void;
  fabricVersion: string;
  setFabricVersion: (v: string) => void;
  ramGb: number;
  setRamGb: (v: number) => void;
  crossplay: boolean;
  setCrossplay: (v: boolean) => void;
  error: string | null;
  allowlist: {
    enabled: boolean;
    entries: AllowEntry[];
  };
  onAllowlistChange: (values: { enabled: boolean; entries: AllowEntry[] }) => void;
}) {
  return (
    <section className="create-card">
      <div className="create-section">
        <h3 className="create-section-title">World name</h3>
        <input
          className="input create-name"
          value={name}
          onChange={(e) => setName(e.target.value)}
          maxLength={40}
        />
        {error && <span className="create-error">{error}</span>}
      </div>

      <div className="create-section">
        <h3 className="create-section-title">Minecraft version</h3>
        <div className="create-row">
          <input
            className="input"
            value={mcVersion}
            onChange={(e) => setMcVersion(e.target.value)}
            placeholder="1.21.4"
            maxLength={32}
          />
          <span className="create-hint">Version</span>
        </div>
        <div className="create-row">
          <input
            className="input"
            value={fabricVersion}
            onChange={(e) => setFabricVersion(e.target.value)}
            placeholder="Latest stable"
            maxLength={40}
          />
          <span className="create-hint">Fabric loader (blank = latest)</span>
        </div>
      </div>

      <div className="create-section">
        <h3 className="create-section-title">Memory</h3>
        <div className="ram-control">
          <div className="ram-row">
            <span className="ram-label">RAM</span>
            <span className="ram-value">{ramGb} GB</span>
          </div>
          <input
            id="profile-ram"
            className="ram-slider"
            style={{ ["--fill" as string]: rangeFill(ramGb, defaults.ramMinGb, defaults.ramMaxGb) }}
            type="range"
            min={defaults.ramMinGb}
            max={defaults.ramMaxGb}
            step={1}
            value={ramGb}
            onChange={(e) => setRamGb(Number(e.target.value))}
            aria-label="RAM allocation in gigabytes"
          />
          <div className="ram-scale">
            <span>{defaults.ramMinGb} GB</span>
            <span>{defaults.ramMaxGb} GB</span>
          </div>
        </div>
      </div>

      <div className="create-section create-toggle">
        <label className="toggle-row">
          <span>
            <span className="field-label">Cross-play bridge</span>
            <span className="field-hint">
              Mobile and console friends can join.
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
      </div>

      <div className="create-section">
        <h3 className="create-section-title">Player allowlist</h3>
        <label className="toggle-row">
          <span>
            <span className="field-label">Require allowlist</span>
            <span className="field-hint">
              Only approved players and the host can join.
            </span>
          </span>
          <input
            type="checkbox"
            className="switch-input"
            checked={allowlist.enabled}
            onChange={(e) => onAllowlistChange({ ...allowlist, enabled: e.target.checked })}
          />
          <span className="switch" aria-hidden="true" />
        </label>
        <div className="allow-add-row">
          <input
            className="input"
            value={profile.name} // reuse as temp input
            readOnly
            placeholder={allowlist.entries.length === 0 ? "Add a gamertag…" : ""}
            disabled
          />
          <button
            type="button"
            className="btn sm"
            disabled
            title="Edit allowlist on the Worlds page"
          >
            Manage
          </button>
        </div>
        <span className="create-hint">
          {allowlist.entries.length === 0
            ? "No approved players yet. Manage on the Worlds page."
            : `${allowlist.entries.length} approved player${allowlist.entries.length !== 1 ? "s" : ""}`}
        </span>
      </div>
    </section>
  );
}

export function ProfileModal({
  mode,
  profile,
  info,
  onClose,
  onSubmit,
  onAlbumChanged,
  onRequestDelete,
}: ProfileModalProps) {
  const defaults = info ?? FALLBACK;
  const [name, setName] = useState(profile?.name ?? "");
  const [mcVersion, setMcVersion] = useState(profile?.mcVersion ?? defaults.defaultMcVersion);
  const [fabricVersion, setFabricVersion] = useState(profile?.fabricVersion ?? "");
  const [ramGb, setRamGb] = useState(profile?.ramGb ?? defaults.ramDefaultGb);
  const [crossplay, setCrossplay] = useState(profile?.crossplayEnabled ?? true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [album, setAlbum] = useState<WorldSnapshot[]>([]);
  const [albumLoading, setAlbumLoading] = useState(mode === "edit");
  const [albumBusy, setAlbumBusy] = useState(false);
  const [albumError, setAlbumError] = useState<string | null>(null);

  // Player allowlist (edit mode only — a profile must exist on disk first).
  const [allowEnabled, setAllowEnabled] = useState(false);
  const [allowEntries, setAllowEntries] = useState<AllowEntry[]>([]);
  const [allowLoading, setAllowLoading] = useState(mode === "edit");
  const [allowName, setAllowName] = useState("");
  const [allowPlatform, setAllowPlatform] = useState<"java" | "bedrock">("java");
  const [allowError, setAllowError] = useState<string | null>(null);

  const editProfileName = mode === "edit" ? profile?.name : undefined;

  useEffect(() => {
    if (!editProfileName) return;
    let cancelled = false;
    setAllowLoading(true);
    setAllowError(null);
    getAllowlist(editProfileName)
      .then((list) => {
        if (cancelled) return;
        setAllowEnabled(list.enabled);
        setAllowEntries(list.entries);
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setAllowError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) setAllowLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [editProfileName]);

  function handleAddAllowEntry() {
    setAllowError(null);
    const raw = allowName.trim();
    if (!raw) {
      setAllowError("Enter a player name or Xbox gamertag.");
      return;
    }
    let name = raw;
    if (allowPlatform === "bedrock") {
      name = name.replace(/^\.+/, "").replace(/\s+/g, " ");
      if (!/^[A-Za-z0-9 _-]{1,16}$/.test(name) || !/[A-Za-z0-9]/.test(name)) {
        setAllowError("Bedrock gamertags are 1–16 letters, numbers, spaces, hyphens, or underscores.");
        return;
      }
    } else if (!/^[A-Za-z0-9_]{1,16}$/.test(name)) {
      setAllowError("Java usernames are 1–16 letters, numbers, or underscores.");
      return;
    }
    const duplicate = allowEntries.some(
      (entry) =>
        entry.platform === allowPlatform &&
        entry.name.toLowerCase() === name.toLowerCase(),
    );
    if (duplicate) {
      setAllowError(`"${name}" is already on the allowlist.`);
      return;
    }
    setAllowEntries((prev) => [...prev, { name, platform: allowPlatform }]);
    setAllowName("");
  }

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy && !albumBusy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, albumBusy, onClose]);

  useEffect(() => {
    if (!editProfileName) return;
    let cancelled = false;
    setAlbumLoading(true);
    setAlbumError(null);
    listWorldSnapshots(editProfileName)
      .then((shots) => {
        if (cancelled) setAlbum(shots);
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setAlbumError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) setAlbumLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [editProfileName]);

  const title = useMemo(() => (mode === "create" ? "New World" : `Edit ${profile?.name ?? "World"}`), [mode, profile]);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (busy || albumBusy) return;
    setBusy(true);
    setError(null);
    try {
      // Save the allowlist before the profile update so a rename keeps it.
      if (mode === "edit" && editProfileName) {
        await setAllowlist(editProfileName, {
          enabled: allowEnabled,
          entries: allowEntries,
        });
      }
      await onSubmit({ name, mcVersion, fabricVersion, ramGb, crossplayEnabled: crossplay });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleFiles(event: ChangeEvent<HTMLInputElement>) {
    const input = event.currentTarget;
    const files = Array.from(input.files ?? []);
    input.value = "";
    if (!editProfileName || files.length === 0 || albumBusy) return;

    setAlbumBusy(true);
    setAlbumError(null);
    try {
      const room = MAX_SNAPSHOTS - album.length;
      if (files.length > room) {
        throw new Error(`A world can keep up to ${MAX_SNAPSHOTS} snapshots. Remove one first.`);
      }
      for (const file of files) {
        await addWorldSnapshot(editProfileName, file);
      }
      await onAlbumChanged();
      setAlbum(await listWorldSnapshots(editProfileName));
    } catch (err) {
      setAlbumError(err instanceof Error ? err.message : String(err));
    } finally {
      setAlbumBusy(false);
    }
  }

  async function handleRemoveSnapshot(fileName: string) {
    if (!editProfileName || albumBusy) return;
    setAlbumBusy(true);
    setAlbumError(null);
    try {
      await removeWorldSnapshot(editProfileName, fileName);
      await onAlbumChanged();
      setAlbum(await listWorldSnapshots(editProfileName));
    } catch (err) {
      setAlbumError(err instanceof Error ? err.message : String(err));
    } finally {
      setAlbumBusy(false);
    }
  }

  const locked = busy || albumBusy;

  const isCreate = mode === "create";

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onMouseDown={(e) => e.target === e.currentTarget && !locked && onClose()}
    >
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="profile-modal-title">
        <header className="modal-header">
          <div>
            <h2 id="profile-modal-title">{title}</h2>
            <p className="modal-subtitle">
              {isCreate
                ? "Create a new world profile. Each world keeps its own save, server, mods, and snapshots."
                : "Changes apply the next time this world starts."}
            </p>
          </div>
          <button type="button" className="icon-button" aria-label="Close" onClick={onClose} disabled={locked}>
            <Icon id="i-close" size={11} />
          </button>
        </header>

        <div className="modal-body">
          <form onSubmit={handleSubmit}>
            {isCreate ? (
              <CreateWorldCard
                defaults={defaults}
                name={name}
                setName={setName}
                mcVersion={mcVersion}
                setMcVersion={setMcVersion}
                fabricVersion={fabricVersion}
                setFabricVersion={setFabricVersion}
                ramGb={ramGb}
                setRamGb={setRamGb}
                crossplay={crossplay}
                setCrossplay={setCrossplay}
                error={error}
              />
            ) : (
              <EditWorldCard
                defaults={defaults}
                profile={profile!}
                name={name}
                setName={setName}
                mcVersion={mcVersion}
                setMcVersion={setMcVersion}
                fabricVersion={fabricVersion}
                setFabricVersion={setFabricVersion}
                ramGb={ramGb}
                setRamGb={setRamGb}
                crossplay={crossplay}
                setCrossplay={setCrossplay}
                error={error}
                allowlist={{ enabled: allowEnabled, entries: allowEntries }}
                onAllowlistChange={({ enabled, entries }) => {
                  setAllowEnabled(enabled);
                  setAllowEntries(entries);
                }}
              />
            )}

            {error && (
              <div className="alert" role="alert" style={{ marginTop: 16 }}>
                {error}
              </div>
            )}

            {mode === "edit" && (
              <div className="create-section">
                <h3 className="create-section-title">World snapshots</h3>
                <p className="create-hint">
                  Your own in-game screenshots. The newest one becomes this world&rsquo;s cover.
                  PNG, JPEG, or WebP, up to 12 MB each.
                </p>
                {albumLoading ? (
                  <div className="album-loading" aria-busy="true">
                    Loading snapshots…
                  </div>
                ) : (
                  <>
                    <div className="album-grid">
                      {album.map((shot) => (
                        <div className="album-shot" key={shot.fileName}>
                          <img src={shot.dataUrl} alt="World snapshot" draggable={false} />
                          <button
                            type="button"
                            className="album-remove"
                            aria-label="Remove snapshot"
                            title="Remove snapshot"
                            disabled={albumBusy}
                            onClick={() => void handleRemoveSnapshot(shot.fileName)}
                          >
                            <Icon id="i-close" size={9} />
                          </button>
                        </div>
                      ))}
                      {album.length < MAX_SNAPSHOTS && (
                        <label className={`album-add${albumBusy ? " is-busy" : ""}`}>
                          <input
                            type="file"
                            accept={ACCEPTED}
                            multiple
                            disabled={albumBusy}
                            onChange={(e) => void handleFiles(e)}
                          />
                          <Icon id="i-camera" size={17} />
                          <span>{albumBusy ? "Adding…" : "Add snapshot"}</span>
                        </label>
                      )}
                    </div>

                    {albumError && (
                      <div className="alert" role="alert">
                        {albumError}
                      </div>
                    )}
                  </>
                )}
              </div>
            )}
          </form>
        </div>

        <footer className="modal-footer modal-footer-split">
          {mode === "edit" && profile && onRequestDelete ? (
            <button
              type="button"
              className="btn subtle danger-text"
              onClick={() => onRequestDelete(profile)}
              disabled={locked}
            >
              Delete world
            </button>
          ) : (
            <span />
          )}
          <div className="modal-footer-actions">
            <button type="button" className="btn" onClick={onClose} disabled={locked}>
              Cancel
            </button>
            <button type="submit" className="btn primary" disabled={locked}>
              {busy ? "Saving…" : mode === "create" ? "Create World" : "Save Changes"}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
