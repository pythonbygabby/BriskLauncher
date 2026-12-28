import { useCallback, useEffect, useState } from "react";
import {
  getAccount,
  getAppInfo,
  getBridgeStatus,
  getSessionState,
  getTunnelStatus,
  goOffline,
  goOnline,
  linkBridge,
  listProfiles,
  listWorldCovers,
  markFirstRunSeen,
  checkFirstRun,
  onBridgeStatus,
  onSessionLog,
  onSessionState,
  onTunnelStatus,
  startSession,
  stopSession,
  unlinkBridge,
  updateProfile,
} from "./lib/ipc";
import type {
  Account,
  AppInfo,
  BridgeLinkStatus,
  Profile,
  SessionSnapshot,
  TunnelStatus,
  ViewId,
  WorldCover,
} from "./lib/types";
import { Titlebar } from "./components/Titlebar";
import { IconSprite } from "./components/Icons";
import { Sidebar } from "./components/Sidebar";
import { FirstRunView } from "./views/FirstRunView";
import { HomeView } from "./views/HomeView";
import { WorldsView } from "./views/WorldsView";
import { ModBrowserView } from "./views/ModBrowserView";
import { ConsoleView } from "./views/ConsoleView";
import { AccountView } from "./views/AccountView";
import { AboutView } from "./views/AboutView";

export default function App() {
  const [view, setView] = useState<ViewId>("home");
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [covers, setCovers] = useState<WorldCover[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [account, setAccount] = useState<Account | null>(null);
  const [session, setSession] = useState<SessionSnapshot>({
    state: "idle",
    profile: null,
    mode: null,
    running: false,
    tunnel: null,
  });
  const [activeWorld, setActiveWorld] = useState<string | null>(null);
  const [worldsCreateSignal, setWorldsCreateSignal] = useState(0);
  const [consoleLogs, setConsoleLogs] = useState<string[]>([]);
  const [bridgeStatus, setBridgeStatus] = useState<BridgeLinkStatus>({
    linked: false,
    deviceCode: null,
    userCode: null,
    verificationUri: null,
    expiresAt: null,
  });
  const [tunnelStatus, setTunnelStatus] = useState<TunnelStatus>({
    running: false,
    javaAddress: null,
    bedrockAddress: null,
    claimUrl: null,
  });
  const [showFirstRun, setShowFirstRun] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setLoadError(null);
      const [profilesList, coversList] = await Promise.all([
        listProfiles(),
        listWorldCovers(),
      ]);
      setProfiles(profilesList);
      setCovers(coversList);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  const refreshAccount = useCallback(async () => {
    try {
      setAccount(await getAccount());
    } catch {
      setAccount({
        signedIn: false,
        username: null,
        uuid: null,
        skinUrl: null,
        ownershipVerified: false,
      });
    }
  }, []);

  const refreshSession = useCallback(async () => {
    try {
      setSession(await getSessionState());
    } catch {
      // Session state may not be available yet; stay idle.
    }
  }, []);

  const refreshBridge = useCallback(async () => {
    try {
      setBridgeStatus(await getBridgeStatus());
    } catch {
      // Bridge status may not be available yet; stay unlinked.
    }
  }, []);

  const refreshTunnel = useCallback(async () => {
    try {
      setTunnelStatus(await getTunnelStatus());
    } catch {
      // Tunnel status may not be available yet; stay offline.
    }
  }, []);

  const checkFirstRunStatus = useCallback(async () => {
    try {
      const isFirst = await checkFirstRun();
      setShowFirstRun(isFirst);
    } catch {
      // If we can't check, don't block the app.
      setShowFirstRun(false);
    }
  }, [checkFirstRun]);

  useEffect(() => {
    void refresh();
    void refreshAccount();
    void refreshSession();
    void refreshBridge();
    void refreshTunnel();
    void checkFirstRunStatus();
    getAppInfo()
      .then(setInfo)
      .catch(() => setInfo(null));

    // Subscribe to live session state, log, bridge, and tunnel events.
    const unsubState = onSessionState((snapshot) => {
      setSession(snapshot);
    });
    const unsubLog = onSessionLog((line) => {
      setConsoleLogs((prev) => {
        const next = [...prev, line];
        return next.slice(-500); // keep the last 500 lines
      });
    });
    const unsubBridge = onBridgeStatus((status) => {
      setBridgeStatus(status ?? { linked: false, deviceCode: null, userCode: null, verificationUri: null, expiresAt: null });
    });
    const unsubTunnel = onTunnelStatus((status) => {
      setTunnelStatus(status);
    });
    return () => {
      unsubState();
      unsubLog();
      unsubBridge();
      unsubTunnel();
    };
  }, [refresh, refreshAccount, refreshSession, refreshBridge, refreshTunnel, checkFirstRunStatus]);

  useEffect(() => {
    setActiveWorld((current) => {
      if (current && profiles.some((p) => p.name === current)) return current;
      return profiles.length > 0 ? profiles[0]?.name ?? null : null;
    });
  }, [profiles]);

  const handleOpenWorlds = useCallback(() => {
    setView("worlds");
  }, []);

  const handleOpenAccount = useCallback(() => {
    setView("account");
  }, []);

  const handleCreateWorld = useCallback(() => {
    setWorldsCreateSignal((count) => count + 1);
    setView("worlds");
  }, []);

  const handleRamChange = useCallback(
    async (profileName: string, ramGb: number) => {
      const profile = profiles.find((p) => p.name === profileName);
      if (!profile) throw new Error(`World "${profileName}" was not found.`);
      await updateProfile(profile.name, {
        newName: null,
        mcVersion: profile.mcVersion,
        fabricVersion: profile.fabricVersion,
        ramGb,
        crossplayEnabled: profile.crossplayEnabled,
      });
      await refresh();
    },
    [profiles, refresh],
  );

  const handleLaunch = useCallback(
    async (mode: "solo" | "online") => {
      const selected = profiles.find((p) => p.name === activeWorld);
      if (!selected) return;
      try {
        await startSession(selected.name, mode);
      } catch (err) {
        // Surface the error in the UI via console logs / alert.
        setConsoleLogs((prev) => [
          ...prev,
          `[launch] ${err instanceof Error ? err.message : String(err)}`,
        ]);
      }
    },
    [activeWorld, profiles],
  );

  const handleStop = useCallback(async () => {
    try {
      await stopSession();
    } catch (err) {
      setConsoleLogs((prev) => [
        ...prev,
        `[stop] ${err instanceof Error ? err.message : String(err)}`,
      ]);
    }
  }, []);

  const handleLinkBridge = useCallback(async () => {
    try {
      await linkBridge();
      // Refresh status after a moment to let the flow complete
      setTimeout(() => void refreshBridge(), 1000);
    } catch (err) {
      setConsoleLogs((prev) => [
        ...prev,
        `[bridge] ${err instanceof Error ? err.message : String(err)}`,
      ]);
    }
  }, [linkBridge, refreshBridge]);

  const handleUnlinkBridge = useCallback(async () => {
    try {
      await unlinkBridge();
      setBridgeStatus({
        linked: false,
        deviceCode: null,
        userCode: null,
        verificationUri: null,
        expiresAt: null,
      });
    } catch (err) {
      setConsoleLogs((prev) => [
        ...prev,
        `[bridge] ${err instanceof Error ? err.message : String(err)}`,
      ]);
    }
  }, [unlinkBridge]);

  const handleGoOnline = useCallback(async () => {
    try {
      const snapshot = await goOnline();
      setSession(snapshot);
      setTunnelStatus(snapshot.tunnel ?? {
        running: false,
        javaAddress: null,
        bedrockAddress: null,
        claimUrl: null,
      });
      // Poll tunnel status as playit parses addresses.
      setTimeout(() => void refreshTunnel(), 2000);
    } catch (err) {
      setConsoleLogs((prev) => [
        ...prev,
        `[tunnel] ${err instanceof Error ? err.message : String(err)}`,
      ]);
    }
  }, [goOnline, refreshTunnel]);

  const handleGoOffline = useCallback(async () => {
    try {
      const snapshot = await goOffline();
      setSession(snapshot);
      setTunnelStatus({
        running: false,
        javaAddress: null,
        bedrockAddress: null,
        claimUrl: null,
      });
    } catch (err) {
      setConsoleLogs((prev) => [
        ...prev,
        `[tunnel] ${err instanceof Error ? err.message : String(err)}`,
      ]);
    }
  }, [goOffline]);

  const handleCopyJavaAddress = useCallback(async () => {
    const addr = tunnelStatus.javaAddress;
    if (!addr) return;
    try {
      await navigator.clipboard.writeText(addr);
      setConsoleLogs((prev) => [
        ...prev,
        `[clipboard] Copied Java address: ${addr}`,
      ]);
    } catch {
      // Clipboard may not be available.
    }
  }, [tunnelStatus.javaAddress]);

  const handleCopyBedrockAddress = useCallback(async () => {
    const addr = tunnelStatus.bedrockAddress;
    if (!addr) return;
    try {
      await navigator.clipboard.writeText(addr);
      setConsoleLogs((prev) => [
        ...prev,
        `[clipboard] Copied Bedrock address: ${addr}`,
      ]);
    } catch {
      // Clipboard may not be available.
    }
  }, [tunnelStatus.bedrockAddress]);

  const handleFirstRunComplete = useCallback(async () => {
    try {
      await markFirstRunSeen();
    } catch {
      // Best effort; still dismiss the onboarding.
    }
    setShowFirstRun(false);
  }, [markFirstRunSeen]);

  const detailForView = (): string => {
    if (view === "home") return activeWorld ?? "No world selected";
    if (view === "worlds") return `${profiles.length} local profiles`;
    if (view === "mods") return "Mod Browser · Phase 5";
    if (view === "console") return "Session idle";
    if (view === "account") {
      return account?.signedIn && account.username
        ? account.username
        : "Microsoft account";
    }
    return "Version 0.1.0";
  };

  const signedIn =
    account?.signedIn === true &&
    account.ownershipVerified &&
    !!account.username;

  return (
    <div className="app-shell">
      {showFirstRun ? (
        <FirstRunView info={info} onComplete={handleFirstRunComplete} />
      ) : (
        <>
          <IconSprite />
          <Titlebar view={view} detail={detailForView()} sessionLabel={session.state} />
          <Sidebar
            active={view}
            onSelect={setView}
            version={info?.version ?? "0.1.0"}
            worldCount={profiles.length}
            account={account}
            session={session}
            tunnelStatus={tunnelStatus}
          />
          <main className="app-content">
            {view === "home" && (
              <HomeView
                profiles={profiles}
                covers={covers}
                info={info}
                account={account}
                session={session}
                tunnelStatus={tunnelStatus}
                activeWorld={activeWorld}
                onSelectWorld={setActiveWorld}
                onCreateWorld={handleCreateWorld}
                onOpenWorlds={handleOpenWorlds}
                onOpenAccount={handleOpenAccount}
                onLaunch={handleLaunch}
                onStop={handleStop}
                onGoOnline={handleGoOnline}
                onGoOffline={handleGoOffline}
                onCopyJavaAddress={handleCopyJavaAddress}
                onCopyBedrockAddress={handleCopyBedrockAddress}
                onRamChange={handleRamChange}
                canLaunch={signedIn && session.state === "idle"}
                canGoOnline={session.state === "solo"}
                canGoOffline={session.state === "online" && tunnelStatus.running}
                isStopping={session.state === "stopping"}
              />
            )}
            {view === "worlds" && (
              <WorldsView
                profiles={profiles}
                covers={covers}
                loading={loading}
                error={loadError}
                info={info}
                createSignal={worldsCreateSignal}
                onRefresh={refresh}
              />
            )}
            {view === "mods" && (
              <ModBrowserView
                profile={activeWorld ?? undefined}
                mcVersion={
                  profiles.find((p) => p.name === activeWorld)?.mcVersion ??
                  info?.defaultMcVersion ??
                  "1.21.4"
                }
                canModify={session.state === "idle"}
                onRefresh={refresh}
              />
            )}
            {view === "console" && (
              <ConsoleView session={session} logs={consoleLogs} />
            )}
            {view === "account" && (
              <AccountView
                account={account}
                bridgeStatus={bridgeStatus}
                onAccountRefresh={refreshAccount}
                onLinkBridge={handleLinkBridge}
                onUnlinkBridge={handleUnlinkBridge}
              />
            )}
            {view === "about" && <AboutView info={info} />}
          </main>
        </>
      )}
    </div>
  );
}
