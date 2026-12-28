/**
 * Mod Browser — Phase 5. Real Modrinth catalog with cross-play compatibility
 * checks. Installs server-side mods into the world's `server/mods/` folder and
 * client-only mods into `client_mods/`. Every world keeps its own mods isolated.
 */
import { useCallback, useEffect, useState } from "react";
import {
  getModVersions,
  installMod,
  listInstalledMods,
  removeMod,
  searchMods,
} from "../lib/ipc";
import type {
  InstalledMod,
  ModSearchResult,
  ModVersionResult,
} from "../lib/types";
import { Icon } from "../components/Icons";

interface ModBrowserViewProps {
  /** The active world profile name (undefined when no world selected). */
  profile?: string;
  /** The active world's Minecraft version (for version filtering). */
  mcVersion: string;
  /** Whether install/remove actions are enabled (disabled while a session runs). */
  canModify: boolean;
  /** Refresh profiles/covers after an install/remove. */
  onRefresh: () => Promise<void>;
}

const LOADER = "fabric";

export function ModBrowserView({
  profile,
  mcVersion,
  canModify,
  onRefresh,
}: ModBrowserViewProps) {
  const [query, setQuery] = useState("");
  const [crossPlaySafeOnly, setCrossPlaySafeOnly] = useState(true);
  const [results, setResults] = useState<ModSearchResult[]>([]);
  const [versions, setVersions] = useState<ModVersionResult[]>([]);
  const [selectedMod, setSelectedMod] = useState<ModSearchResult | null>(null);
  const [selectedVersion, setSelectedVersion] = useState<ModVersionResult | null>(
    null,
  );
  const [selectedFileIndex, setSelectedFileIndex] = useState(0);
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [busy, setBusy] = useState<{
    searching: boolean;
    versions: boolean;
    installing: { modId: string; versionId: string } | null;
    removing: { filename: string; location: string } | null;
  }>({
    searching: false,
    versions: false,
    installing: null,
    removing: null,
  });
  const [error, setError] = useState<string | null>(null);

  const hasProfile = !!profile;
  const sessionActive = !canModify;

  const safeResults = useCallback(() => {
    return results.filter((m) => {
      if (!crossPlaySafeOnly) return true;
      return m.crossPlaySafety === "safe";
    });
  }, [results, crossPlaySafeOnly]);

  const searchModsCatalog = useCallback(async () => {
    if (!query.trim()) {
      setResults([]);
      setError(null);
      return;
    }
    setBusy((prev) => ({ ...prev, searching: true }));
    setError(null);
    try {
      const list = await searchMods(query, crossPlaySafeOnly
        ? ["[\"server_side:true\"]"]
        : ["[\"loader:fabric\"]"]);
      setResults(list);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      setBusy((prev) => ({ ...prev, searching: false }));
    }
  }, [query, crossPlaySafeOnly]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    if (!query.trim()) {
      setResults([]);
      setError(null);
      return;
    }
    timer = setTimeout(searchModsCatalog, 250);
    return () => clearTimeout(timer);
  }, [query, crossPlaySafeOnly, searchModsCatalog]);

  const loadVersions = useCallback(
    async (mod: ModSearchResult) => {
      setSelectedMod(mod);
      setSelectedVersion(null);
      setSelectedFileIndex(0);
      setBusy((prev) => ({ ...prev, versions: true }));
      setError(null);
      try {
        const list = await getModVersions(mod.id, mcVersion, LOADER);
        setVersions(list);
      } catch (err) {
        setError(
          err instanceof Error ? err.message : String(err),
        );
      } finally {
        setBusy((prev) => ({ ...prev, versions: false }));
      }
    },
    [mcVersion],
  );

  const loadInstalled = useCallback(async () => {
    if (!profile) {
      setInstalled([]);
      return;
    }
    try {
      const list = await listInstalledMods(profile);
      setInstalled(list);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : String(err),
      );
    }
  }, [profile]);

  useEffect(() => {
    void loadInstalled();
  }, [profile, loadInstalled, onRefresh]);

  const handleInstall = useCallback(async () => {
    if (!selectedMod || !selectedVersion || !profile) return;
    const file = selectedVersion.files[selectedFileIndex];
    if (!file) return;
    setBusy((prev) => ({
      ...prev,
      installing: { modId: selectedMod.id, versionId: selectedVersion.id },
    }));
    setError(null);
    try {
      await installMod(profile, selectedMod.id, selectedVersion.id, selectedFileIndex, true);
      await loadInstalled();
      await onRefresh();
      setSelectedVersion(null);
      setSelectedFileIndex(0);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      setBusy((prev) => ({ ...prev, installing: null }));
    }
  }, [profile, selectedMod, selectedVersion, selectedFileIndex, loadInstalled, onRefresh]);

  const handleRemove = useCallback(async (mod: InstalledMod) => {
    setBusy((prev) => ({
      ...prev,
      removing: { filename: mod.filename, location: mod.location },
    }));
    setError(null);
    try {
      await removeMod(profile!, mod.filename, mod.location);
      await loadInstalled();
      await onRefresh();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      setBusy((prev) => ({ ...prev, removing: null }));
    }
  }, [profile, loadInstalled, onRefresh]);

  const isInstalled = (filename: string) =>
    installed.some((m) => m.filename === filename);

  const installDisabled =
    !hasProfile ||
    sessionActive ||
    !selectedVersion ||
    selectedVersion.files.length === 0 ||
    busy.installing !== null;

  const noProfileNotice = (
    <div className="mods-intro">
      <span className="mods-icon">
        <svg aria-hidden="true"><use href="#i-worlds" /></svg>
      </span>
      <h3 className="mods-title">Select a world first</h3>
      <p className="mods-copy">
        Open a world from Home or Worlds, then browse and install mods for it.
      </p>
    </div>
  );

  const headerActions = (
    <div className="page-actions">
      <label className="toggle-row">
        <span>
          <span className="field-label">Cross-play safe only</span>
          <span className="field-hint">
            Hide mods that Bedrock / console friends can&rsquo;t use.
          </span>
        </span>
        <input
          type="checkbox"
          className="switch-input"
          checked={crossPlaySafeOnly}
          onChange={(e) => setCrossPlaySafeOnly(e.target.checked)}
        />
        <span className="switch" aria-hidden="true" />
      </label>
      {hasProfile ? (
        <span className="phase-tag muted">{mcVersion}</span>
      ) : (
        <span className="phase-tag">No world</span>
      )}
    </div>
  );

  return (
    <section className="view active" data-view-panel="mods">
      <div className="page-head">
        <h2 className="page-title">Mod Browser</h2>
        <span className="page-sub">
          Browse Fabric mods on Modrinth and install them into the selected
          world.
        </span>
        {headerActions}
      </div>

      {error && <div className="alert" role="alert">{error}</div>}

      {!hasProfile ? (
        noProfileNotice
      ) : (
        <>
          <div className="mods-search">
            <input
              className="input"
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search Modrinth for Fabric mods…"
              disabled={busy.searching}
              aria-label="Mod search"
            />
            {busy.searching && (
              <span className="phase-tag muted">Searching…</span>
            )}
          </div>

          <div className="mods-grid">
            {safeResults().length === 0 && query.trim() !== "" ? (
              <div className="mods-intro" style={{ gridColumn: "1 / -1" }}>
                <span className="mods-icon">
                  <svg aria-hidden="true"><use href="#i-search" /></svg>
                </span>
                <h3 className="mods-title">No mods found</h3>
                <p className="mods-copy">
                  Try a different search term or turn off &ldquo;Cross-play safe
                  only&rdquo;.
                </p>
              </div>
            ) : (
              safeResults().map((mod) => (
                <div
                  key={mod.id}
                  className="mod-card"
                  onClick={() => void loadVersions(mod)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      void loadVersions(mod);
                    }
                  }}
                >
                  <div className="mod-card-art">
                    {mod.iconUrl ? (
                      <img
                        src={mod.iconUrl}
                        alt=""
                        loading="lazy"
                        width="64"
                        height="64"
                      />
                    ) : (
                      <span className="mod-card-art-placeholder">?</span>
                    )}
                  </div>
                  <div className="mod-card-body">
                    <div className="mod-card-head">
                      <h4 className="mod-card-title">{mod.title}</h4>
                      <span
                        className={`tag ${
                          mod.crossPlaySafety === "safe" ? "teal" : ""
                        }`}
                      >
                        <i />
                        {mod.crossPlaySafety === "safe"
                          ? "Cross-play safe"
                          : mod.crossPlaySafety === "unsafe"
                            ? "Not cross-play safe"
                            : "Mixed"}
                      </span>
                    </div>
                    <p className="mod-card-desc">
                      {mod.description || "No description."}
                    </p>
                    <div className="mod-card-meta">
                      <span className="mod-card-stat">
                        <b>{mod.downloads.toLocaleString()}</b> downloads
                      </span>
                      <span className="mod-card-stat">
                        <b>{mod.followers.toLocaleString()}</b> followers
                      </span>
                      {mod.categories.length > 0 && (
                        <span className="mod-card-stat muted">
                          {mod.categories.slice(0, 3).join(" · ")}
                        </span>
                      )}
                    </div>
                    <button
                      className="btn sm primary"
                      type="button"
                      disabled={
                        sessionActive ||
                        busy.versions ||
                        selectedMod?.id === mod.id
                      }
                      onClick={() => void loadVersions(mod)}
                    >
                      {busy.versions
                        ? "Loading…"
                        : selectedMod?.id === mod.id
                          ? "Selected"
                          : "View versions"}
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          {selectedMod && (
            <div className="mod-version-panel">
              <div className="panel-header">
                <h3 className="panel-title">
                  Versions for <b>{selectedMod.title}</b>
                </h3>
                <button
                  className="btn sm"
                  type="button"
                  onClick={() => {
                    setSelectedMod(null);
                    setSelectedVersion(null);
                    setSelectedFileIndex(0);
                  }}
                >
                  <Icon id="i-close" size={11} />
                  Back
                </button>
              </div>
              {busy.versions && (
                <div className="mods-intro" style={{ gridColumn: "1 / -1" }}>
                  <span className="phase-tag muted">Loading versions…</span>
                </div>
              )}
              {versions.length === 0 && !busy.versions && (
                <div className="mods-intro" style={{ gridColumn: "1 / -1" }}>
                  <span className="mods-icon">
                    <svg aria-hidden="true"><use href="#i-info" /></svg>
                  </span>
                  <h3 className="mods-title">No Fabric versions</h3>
                  <p className="mods-copy">
                    No Fabric versions available for Minecraft {mcVersion}.
                  </p>
                </div>
              )}
              {versions.map((ver) => (
                <div key={ver.id} className="mod-version-row">
                  <div className="mod-version-info">
                    <h4 className="mod-version-title">{ver.versionNumber}</h4>
                    <span className="mod-version-meta">
                      {ver.gameVersions.join(", ")} · {ver.loaders.join(", ")}
                      · {ver.files.length} file{ver.files.length !== 1 ? "s" : ""}
                    </span>
                  </div>
                  <div className="mod-version-files">
                    {ver.files.map((file, idx) => (
                      <button
                        key={`${ver.id}-${idx}`}
                        className={`mod-version-file ${
                          selectedFileIndex === idx && selectedVersion?.id === ver.id
                            ? "active"
                            : ""
                        }`}
                        type="button"
                        disabled={sessionActive || busy.installing !== null}
                        onClick={() => setSelectedFileIndex(idx)}
                        title={file.filename}
                      >
                        {file.filename}
                        {file.primary && <span className="tag teal"><i />Primary</span>}
                      </button>
                    ))}
                  </div>
                  <div className="mod-version-actions">
                    {selectedVersion?.id === ver.id && selectedFileIndex < ver.files.length ? (
                      <button
                        className="btn primary sm"
                        type="button"
                        disabled={installDisabled}
                        onClick={handleInstall}
                      >
                        {busy.installing?.modId === selectedMod.id &&
                        busy.installing?.versionId === ver.id
                          ? "Installing…"
                          : isInstalled(ver.files[selectedFileIndex].filename)
                            ? "Installed"
                            : "Install"}
                      </button>
                    ) : (
                      <button
                        className="btn sm"
                        type="button"
                        disabled={sessionActive}
                        onClick={() => setSelectedVersion(ver)}
                      >
                        Select version
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}

          <div className="mods-installed">
            <div className="panel-header">
              <h3 className="panel-title">Installed mods</h3>
            </div>
            {installed.length === 0 ? (
              <div className="mods-intro" style={{ gridColumn: "1 / -1" }}>
                <span className="mods-icon">
                  <svg aria-hidden="true"><use href="#i-package" /></svg>
                </span>
                <h3 className="mods-title">No mods installed</h3>
                <p className="mods-copy">
                  Search for mods above and install them into this world.
                </p>
              </div>
            ) : (
              <ul className="installed-list">
                {installed.map((mod) => (
                  <li key={mod.filename} className="installed-item">
                    <span className="installed-name">{mod.filename}</span>
                    <span className="installed-location tag muted">
                      <i />
                      {mod.location === "server" ? "Server mod" : "Client mod"}
                    </span>
                    <span className="installed-size muted">
                      {(mod.size / 1024).toFixed(1)} KB
                    </span>
                    <button
                      className="btn danger sm"
                      type="button"
                      disabled={sessionActive || busy.removing?.filename === mod.filename}
                      onClick={() => void handleRemove(mod)}
                    >
                      {busy.removing?.filename === mod.filename
                        ? "Removing…"
                        : "Remove"}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}
    </section>
  );
}
