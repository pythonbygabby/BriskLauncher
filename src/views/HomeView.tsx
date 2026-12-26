import { useEffect, useState } from "react";
import { listWorldCovers } from "../lib/ipc";
import type { AppInfo, Profile, WorldCover } from "../lib/types";
import { WorldCoverImage } from "../components/WorldCoverImage";

interface HomeViewProps {
  profiles: Profile[];
  info: AppInfo | null;
  onProfileCreated: () => Promise<void>;
  /** Navigate to the Worlds view to manage all profiles. */
  onOpenWorlds: () => void;
  /** Transition into a session: Solo or Online. Phase 3 wires the engine. */
  onLaunch: (mode: "solo" | "online") => void;
}

/**
 * Home — hero + launch bar + compact Your Worlds shelf.
 * Each world card shows the player's own latest snapshot; a world without one
 * shows a plain neutral placeholder instead of shipped artwork.
 */
export function HomeView({
  profiles,
  info,
  onProfileCreated,
  onOpenWorlds,
  onLaunch,
}: HomeViewProps) {
  const [covers, setCovers] = useState<WorldCover[]>([]);
  const [activeWorld, setActiveWorld] = useState<string | null>(null);
  const [ramGb, setRamGb] = useState(info?.ramDefaultGb ?? 4);

  const ramMin = info?.ramMinGb ?? 2;
  const ramMax = info?.ramMaxGb ?? 16;

  const coverFor = (profileName: string) =>
    covers.find((c) => c.profile === profileName) ?? null;

  const selectedProfile = profiles.find((p) => p.name === activeWorld) ?? null;

  useEffect(() => {
    const next =
      activeWorld && profiles.some((p) => p.name === activeWorld)
        ? activeWorld
        : profiles.length > 0
          ? profiles[0]?.name ?? null
          : null;
    setActiveWorld(next);
  }, [profiles, activeWorld]);

  useEffect(() => {
    let cancelled = false;
    listWorldCovers()
      .then((list) => {
        if (!cancelled) setCovers(list);
      })
      .catch(() => {
        if (!cancelled) setCovers([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const ramFill = ((ramGb - ramMin) / (ramMax - ramMin)) * 100;

  return (
    <section className="view active" data-view-panel="home">
      <section className="hero">
        <div className="hero-copy">
          <span className="hero-kicker">
            Local world <span className="mono">·</span> ready to host
          </span>
          <h1>
            {selectedProfile ? selectedProfile.name : "No world selected"}
          </h1>
          <div className="hero-meta">
            <b>{selectedProfile?.mcVersion ?? "Java 1.21.4"}</b>
            <span className="sep"></span>
            <span>
              {selectedProfile?.fabricVersion
                ? `Fabric ${selectedProfile.fabricVersion}`
                : "Fabric 0.16.10"}
            </span>
            <span className="sep"></span>
            <span>
              {selectedProfile?.crossplayEnabled ? "Cross-play on" : "Java only"}
            </span>
          </div>
          <p className="hero-note">
            <b>Runs on your PC.</b> Friends join from Java, mobile, or console
            while you keep playing.
          </p>
        </div>
        <div className="hero-art-slot">
          {selectedProfile ? (
            <WorldCoverImage
              cover={coverFor(selectedProfile.name)}
              name={selectedProfile.name}
              className="hero-art"
              caption={false}
            />
          ) : (
            <span className="cover-empty hero-art"><b>?</b></span>
          )}
        </div>
      </section>

      <section className="launch" aria-label="Launch controls">
        <div className="launch-left">
          <button
            className="world-pick"
            type="button"
            aria-label="Change world. Opens Worlds."
            onClick={onOpenWorlds}
          >
            {selectedProfile ? (
              <WorldCoverImage
                cover={coverFor(selectedProfile.name)}
                name={selectedProfile.name}
                className="pick-thumb"
                caption={false}
              />
            ) : (
              <span className="cover-empty pick-thumb">
                <b>
                  {profiles.length > 0
                    ? profiles[0].name.charAt(0).toUpperCase()
                    : "?"}
                </b>
              </span>
            )}
            <span className="pick-text">
              <span className="pick-name">
                {selectedProfile ? selectedProfile.name : "Select a world"}
              </span>
              <span className="pick-sub">
                {selectedProfile
                  ? `${selectedProfile.mcVersion} · ${
                      selectedProfile.fabricVersion || "Latest"
                    } · ${ramGb} GB`
                  : "Pick a world to begin"}
              </span>
            </span>
            <svg className="pick-chevron" aria-hidden="true">
              <use href="#i-chev" />
            </svg>
          </button>
        </div>

        <div className="launch-actions">
          <button
            className="btn-play"
            type="button"
            disabled={!selectedProfile}
            title={!selectedProfile ? "Select a world first" : "Phase 3 wires the local engine"}
            onClick={() => selectedProfile && onLaunch("solo")}
          >
            <svg aria-hidden="true">
              <use href="#i-play" />
            </svg>
            Play Solo
          </button>
          <button
            className="btn-online"
            type="button"
            disabled={!selectedProfile}
            title={!selectedProfile ? "Select a world first" : "Phase 3 enables cross-play hosting"}
            onClick={() => selectedProfile && onLaunch("online")}
          >
            <svg aria-hidden="true">
              <use href="#i-online" />
            </svg>
            Go Online
          </button>
        </div>

        <div className="ram-box">
          <div className="ram-top">
            <span className="ram-label">Memory allocation</span>
            <span className="ram-value">
              <b id="ramValue">{ramGb} GB</b>
              <span> / {ramMax} GB</span>
            </span>
          </div>
          <input
            className="ram-slider"
            type="range"
            min={ramMin}
            max={ramMax}
            step={1}
            value={ramGb}
            style={{ ["--fill" as string]: `${ramFill}%` }}
            aria-label="Memory allocation for the selected world"
            onChange={(e) => setRamGb(Number(e.target.value))}
          />
          <div className="ram-status">
            <span className="stat">
              <span className="stat-sq" />
              Runtime ready
            </span>
            <span className="stat teal">
              <span className="stat-sq teal" />
              <span id="ramAlloc">{ramGb} GB</span> allocated
            </span>
            <span className="stat">Session idle</span>
          </div>
        </div>
      </section>

      <section className="shelf" aria-label="Your Worlds">
        <div className="shelf-head">
          <span className="shelf-title">Your Worlds</span>
          <span className="shelf-count">{profiles.length} local</span>
          <button
            className="shelf-link"
            type="button"
            data-goto="worlds"
            onClick={onOpenWorlds}
          >
            Manage all
            <svg aria-hidden="true">
              <use href="#i-arrow" />
            </svg>
          </button>
        </div>

        <div className="shelf-grid">
          {profiles.length === 0 ? (
            <div className="empty" style={{ gridColumn: "1 / -1" }}>
              <div className="empty-ico">
                <svg aria-hidden="true">
                  <use href="#i-worlds" />
                </svg>
              </div>
              <div className="empty-title">No worlds yet</div>
              <p className="empty-copy">
                Create your first world profile. Nothing downloads until you start
                a session — just a name, a Minecraft version, and your settings.
              </p>
              <button
                className="btn primary sm"
                type="button"
                onClick={onProfileCreated}
              >
                <svg width="11" height="11" aria-hidden="true">
                  <use href="#i-plus" />
                </svg>
                Create your first world
              </button>
            </div>
          ) : (
            profiles.map((profile) => {
              const isActive = profile.name === activeWorld;
              const cover = coverFor(profile.name);
              return (
                <button
                  key={profile.name}
                  className={`world-card${isActive ? " active" : ""}`}
                  type="button"
                  aria-pressed={isActive}
                  aria-label={`Select ${profile.name}`}
                  onClick={() => setActiveWorld(profile.name)}
                >
                  <WorldCoverImage
                    cover={cover}
                    name={profile.name}
                    className="card-cover"
                    caption={false}
                  />
                  <span className="card-shade" />
                  <span
                    className={`card-tag${profile.crossplayEnabled ? " teal" : ""}`}
                  >
                    <i />
                    {profile.crossplayEnabled ? "Cross-play on" : "Java only"}
                  </span>
                  {isActive && <span className="card-picked">Active</span>}
                  <span className="card-info">
                    <span className="card-name">{profile.name}</span>
                    <span className="card-meta">
                      {profile.mcVersion} · Fabric · {profile.ramGb} GB
                    </span>
                  </span>
                  <span className="card-play" aria-hidden="true">
                    <svg>
                      <use href="#i-play" />
                    </svg>
                  </span>
                </button>
              );
            })
          )}
        </div>
      </section>
    </section>
  );
}
