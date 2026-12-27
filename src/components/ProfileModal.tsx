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
        if (!cancelled) setAlbum(shots);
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
      // Some files may have been added before the failure; show the real album.
      try {
        setAlbum(await listWorldSnapshots(editProfileName));
        await onAlbumChanged();
      } catch {
        // Ignore secondary refresh errors; the first error is already shown.
      }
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
              {mode === "create"
                ? "A world profile keeps its own save, server, mods, and snapshots."
                : "Changes apply the next time this world starts."}
            </p>
          </div>
          <button type="button" className="icon-button" aria-label="Close" onClick={onClose} disabled={locked}>
            <Icon id="i-close" size={11} />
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
              <label className="field-label" htmlFor="profile-ram">
                RAM allocation
              </label>
              <span className="value-badge">{ramGb} GB</span>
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

          <div className="allowlist">
            <div className="field-label-row">
              <span className="field-label">Player allowlist</span>
              <span className="value-badge">{allowEntries.length} approved</span>
            </div>
            <p className="field-hint">
              When enabled, only approved players can join. Java players own
              Minecraft: Java Edition and are verified by the server&rsquo;s
              online-mode check. Bedrock players (mobile / console) sign in with
              Xbox Live on their device and only need Minecraft: Bedrock Edition
              — no Java account is required. You (the host) are always allowed.
            </p>

            {mode === "create" ? (
              <p className="field-hint">
                Create the world first, then edit it to choose approved players.
              </p>
            ) : allowLoading ? (
              <div className="album-loading" aria-busy="true">
                Loading allowlist…
              </div>
            ) : (
              <>
                <label className="toggle-row">
                  <span>
                    <span className="field-label">Require allowlist</span>
                    <span className="field-hint">
                      Reject anyone who is not on the list below (or the host).
                    </span>
                  </span>
                  <input
                    type="checkbox"
                    className="switch-input"
                    checked={allowEnabled}
                    onChange={(e) => setAllowEnabled(e.target.checked)}
                  />
                  <span className="switch" aria-hidden="true" />
                </label>

                <div className="allow-add-row">
                  <input
                    className="input"
                    value={allowName}
                    onChange={(e) => setAllowName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        handleAddAllowEntry();
                      }
                    }}
                    placeholder={
                      allowPlatform === "bedrock"
                        ? "Xbox gamertag"
                        : "Java username"
                    }
                    maxLength={16}
                    aria-label="Player name"
                  />
                  <select
                    className="input allow-platform"
                    value={allowPlatform}
                    onChange={(e) =>
                      setAllowPlatform(
                        e.target.value === "bedrock" ? "bedrock" : "java",
                      )
                    }
                    aria-label="Player platform"
                  >
                    <option value="java">Java Edition</option>
                    <option value="bedrock">Bedrock · mobile / console</option>
                  </select>
                  <button
                    type="button"
                    className="btn sm"
                    disabled={locked}
                    onClick={handleAddAllowEntry}
                  >
                    Add
                  </button>
                </div>

                {allowEntries.length === 0 ? (
                  <p className="field-hint">No approved players yet.</p>
                ) : (
                  <ul className="allow-list">
                    {allowEntries.map((entry) => (
                      <li
                        key={`${entry.platform}:${entry.name}`}
                        className="allow-item"
                      >
                        <span className="allow-name">{entry.name}</span>
                        <span
                          className={`tag${entry.platform === "bedrock" ? " teal" : ""}`}
                        >
                          <i />
                          {entry.platform === "bedrock"
                            ? "Bedrock · Xbox Live"
                            : "Java · Microsoft"}
                        </span>
                        <button
                          type="button"
                          className="icon-button"
                          aria-label={`Remove ${entry.name}`}
                          title="Remove from allowlist"
                          disabled={locked}
                          onClick={() =>
                            setAllowEntries((prev) =>
                              prev.filter(
                                (item) =>
                                  !(
                                    item.platform === entry.platform &&
                                    item.name === entry.name
                                  ),
                              ),
                            )
                          }
                        >
                          <Icon id="i-close" size={9} />
                        </button>
                      </li>
                    ))}
                  </ul>
                )}

                {allowError && (
                  <div className="alert" role="alert">
                    {allowError}
                  </div>
                )}
              </>
            )}
          </div>

          {mode === "edit" && (
            <div className="album">
              <div className="field-label-row">
                <span className="field-label">World snapshots</span>
                <span className="value-badge">
                  {album.length} / {MAX_SNAPSHOTS}
                </span>
              </div>
              <p className="field-hint">
                Your own in-game screenshots. The newest one becomes this world&rsquo;s cover and hero image. PNG,
                JPEG, or WebP, up to 12 MB each.
              </p>

              {albumLoading ? (
                <div className="album-loading" aria-busy="true">
                  Loading snapshots…
                </div>
              ) : (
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
              )}

              {albumError && (
                <div className="alert" role="alert">
                  {albumError}
                </div>
              )}
            </div>
          )}

          {error && (
            <div className="alert" role="alert">
              {error}
            </div>
          )}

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
        </form>
      </div>
    </div>
  );
}
