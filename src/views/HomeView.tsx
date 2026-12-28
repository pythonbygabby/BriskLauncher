import { useEffect, useState } from "react";
import type {
  Account,
  AppInfo,
  Profile,
  SessionSnapshot,
  TunnelStatus,
  WorldCover,
} from "../lib/types";
import { WorldCoverImage } from "../components/WorldCoverImage";

interface HomeViewProps {
  profiles: Profile[];
  covers: WorldCover[];
  info: AppInfo | null;
  account: Account | null;
  session: SessionSnapshot;
  /** Tunnel status (Phase 6). */
  tunnelStatus: TunnelStatus;
  activeWorld: string | null;
  onSelectWorld: (profileName: string) => void;
  /** Navigate to Worlds and open the create-world dialog. */
  onCreateWorld: () => void;
  /** Navigate to the Worlds view to manage all profiles. */
  onOpenWorlds: () => void;
  /** Navigate to the Account tab to sign in. */
  onOpenAccount: () => void;
  /** Start a Solo or Online session. Phase 3 wires the engine. */
  onLaunch: (mode: "solo" | "online") => void;
  /** Stop the running session. */
  onStop: () => void;
  /** Start the tunnel (Go Online) mid-session. */
  onGoOnline: () => void;
  /** Stop the tunnel and return to Solo (Go Offline). */
  onGoOffline: () => void;
  /** Copy the public Java tunnel address to the clipboard. */
  onCopyJavaAddress: () => void;
  /** Copy the public Bedrock tunnel address:port to the clipboard. */
  onCopyBedrockAddress: () => void;
  /** Launch controls are enabled only when signed in and idle. */
  canLaunch: boolean;
  /** Persist a new RAM allocation for a world profile. */
  onRamChange: (profileName: string, ramGb: number) => Promise<void>;
  /** Go Online is allowed (session is Solo). */
  canGoOnline: boolean;
  /** Go Offline is allowed (session is Online + tunnel running). */
  canGoOffline: boolean;
  /** A stop is in progress. */
  isStopping: boolean;
}

/**
 * Home — hero + launch bar + compact Your Worlds shelf.
 * Each world card shows the player's own latest snapshot; a world without one
 * shows a plain neutral placeholder instead of shipped artwork.
 */
export function HomeView({
  profiles,
  covers,
  info,
  account,
  session,
  tunnelStatus,
  activeWorld,
  onSelectWorld,
  onCreateWorld,
  onOpenWorlds,
  onOpenAccount,
  onLaunch,
  onStop,
  onGoOnline,
  onGoOffline,
  onCopyJavaAddress,
  onCopyBedrockAddress,
  onRamChange,
  canLaunch,
  canGoOnline,
  canGoOffline,
  isStopping,
}: HomeViewProps) {
  const selectedProfile = profiles.find((p) => p.name === activeWorld) ?? null;
  const ramMin = info?.ramMinGb ?? 2;
  const ramMax = info?.ramMaxGb ?? 16;

  const [ramGb, setRamGb] = useState(
    selectedProfile?.ramGb ?? info?.ramDefaultGb ?? 4,
  );
  const [ramSaving, setRamSaving] = useState(false);
  const [ramError, setRamError] = useState<string | null>(null);

  useEffect(() => {
    setRamError(null);
    setRamGb(selectedProfile?.ramGb ?? info?.ramDefaultGb ?? 4);
  }, [selectedProfile?.name, selectedProfile?.ramGb, info?.ramDefaultGb]);

  const signedIn = account?.signedIn === true && account.ownershipVerified;
  const accountChecking = account === null;

  const coverFor = (profileName: string) =>
    covers.find((c) => c.profile === profileName) ?? null;

  const ramFill = ((ramGb - ramMin) / (ramMax - ramMin)) * 100;

  async function commitRam(nextValue: number) {
    if (!selectedProfile || ramSaving) return;
    if (nextValue === selectedProfile.ramGb) return;
    setRamSaving(true);
    setRamError(null);
    try {
      await onRamChange(selectedProfile.name, nextValue);
    } catch (err) {
      setRamGb(selectedProfile.ramGb);
      setRamError(err instanceof Error ? err.message : String(err));
    } finally {
      setRamSaving(false);
    }
  }

  const sessionActive = session.state !== "idle" && session.state !== "crashed";
  const launchDisabled = !canLaunch || sessionActive || isStopping;

  // Session hosting is gated behind Microsoft auth (Phase 2) and the Phase 3
  // engine. Until the engine fully boots, launch controls stay disabled.
  const launchTitle = !selectedProfile
    ? "Select a world first"
    : accountChecking
      ? "Checking your Microsoft account…"
    : !signedIn
      ? "Sign in with Microsoft in Account to play"
      : session.state === "starting"
        ? "Starting session…"
        : session.state === "solo"
          ? "Running Solo — click to stop"
          : session.state === "online"
            ? "Running Online — click to stop"
            : isStopping
              ? "Stopping session…"
              : "Session hosting arrives in Phase 3";

  return (
    <section className="view active" data-view-panel="home">
      <section className="hero">
        <div className="hero-copy">
          <span className="hero-kicker">
            Local world <span className="mono">·</span> ready to host
          </span>
          <h1>{selectedProfile ? selectedProfile.name : "No world selected"}</h1>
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
            <span className="cover-empty hero-art">
              <b>?</b>
            </span>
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
          <div className="launch-buttons">
            {sessionActive ? (
              <>
                <button
                  className="btn-play"
                  type="button"
                  disabled={isStopping}
                  title={launchTitle}
                  onClick={() => void onStop()}
                >
                  <svg aria-hidden="true">
                    <use href="#i-close" />
                  </svg>
                  Stop Session
                </button>
                {session.state === "solo" && canGoOnline && (
                  <button
                    className="btn-online"
                    type="button"
                    disabled={isStopping}
                    title="Open the playit.gg tunnel so friends can join"
                    onClick={onGoOnline}
                  >
                    <svg aria-hidden="true">
                      <use href="#i-online" />
                    </svg>
                    Go Online
                  </button>
                )}
                {session.state === "online" && canGoOffline && (
                  <button
                    className="btn-online"
                    type="button"
                    disabled={isStopping}
                    title="Close the tunnel and return to Solo"
                    onClick={onGoOffline}
                  >
                    <svg aria-hidden="true">
                      <use href="#i-close" />
                    </svg>
                    Go Offline
                  </button>
                )}
                {tunnelStatus.running && (
                  <>
                    <div className="tunnel-copy">
                      <button
                        className="btn sm"
                        type="button"
                        disabled={!tunnelStatus.javaAddress}
                        onClick={onCopyJavaAddress}
                        title="Copy Java tunnel address to clipboard"
                      >
                        <svg aria-hidden="true"><use href="#i-copy" /></svg>
                        {tunnelStatus.javaAddress ? "Copy Java Address" : "…"}
                      </button>
                      <button
                        className="btn sm"
                        type="button"
                        disabled={!tunnelStatus.bedrockAddress}
                        onClick={onCopyBedrockAddress}
                        title="Copy Bedrock IP:Port to clipboard"
                      >
                        <svg aria-hidden="true"><use href="#i-copy" /></svg>
                        {tunnelStatus.bedrockAddress ? "Copy Bedrock IP:Port" : "…"}
                      </button>
                    </div>
                    {tunnelStatus.claimUrl && (
                      <div className="tunnel-claim">
                        <span className="tunnel-claim-label">First time?</span>
                        <a
                          href={tunnelStatus.claimUrl}
                          rel="noopener noreferrer"
                          target="_blank"
                          onClick={(e) => {
                            e.preventDefault();
                            if (tunnelStatus.claimUrl) {
                              void window.open(tunnelStatus.claimUrl, "_blank");
                            }
                          }}
                        >
                          Claim your tunnel at playit.gg
                        </a>
                      </div>
                    )}
                  </>
                )}
              </>
            ) : (
              <button
                className="btn-play"
                type="button"
                disabled={launchDisabled}
                title={launchTitle}
                onClick={() => selectedProfile && onLaunch("solo")}
              >
                <svg aria-hidden="true">
                  <use href="#i-play" />
                </svg>
                Play Solo
              </button>
            )}
            {!sessionActive && (
              <button
                className="btn-online"
                type="button"
                disabled={launchDisabled}
                title={launchTitle}
                onClick={() => selectedProfile && onLaunch("online")}
              >
                <svg aria-hidden="true">
                  <use href="#i-online" />
                </svg>
                Go Online
              </button>
            )}
          </div>
          {selectedProfile && !signedIn && (
            <button
              className="launch-gate"
              type="button"
              disabled={accountChecking}
              onClick={onOpenAccount}
            >
              {accountChecking
                ? "Checking Microsoft account…"
                : "Sign in with Microsoft to play"}
            </button>
          )}
        </div>

        <div className="ram-box">
          <div className="ram-top">
            <span className="ram-label">
              Memory allocation{ramSaving ? " · Saving…" : ""}
            </span>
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
            value={Math.max(ramMin, Math.min(ramMax, ramGb))}
            disabled={!selectedProfile || ramSaving || sessionActive}
            style={{ ["--fill" as string]: `${Math.max(0, Math.min(100, ramFill))}%` }}
            aria-label="Memory allocation for the selected world"
            onChange={(e) => setRamGb(Number(e.target.value))}
            onPointerUp={() => void commitRam(ramGb)}
            onKeyUp={() => void commitRam(ramGb)}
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
            {sessionActive ? (
              <span className="stat">Session {session.state}</span>
            ) : (
              <span className="stat">Session idle</span>
            )}
          </div>
          {ramError && (
            <span className="stat ram-error" role="alert" title={ramError}>
              Save failed
            </span>
          )}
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
                onClick={onCreateWorld}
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
                  onClick={() => onSelectWorld(profile.name)}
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
