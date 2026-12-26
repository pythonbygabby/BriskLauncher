import { useCallback, useEffect, useState } from "react";
import {
  getAccount,
  getAppInfo,
  listProfiles,
  listWorldCovers,
  updateProfile,
} from "./lib/ipc";
import type { Account, AppInfo, Profile, ViewId, WorldCover } from "./lib/types";
import { Titlebar } from "./components/Titlebar";
import { IconSprite } from "./components/Icons";
import { Sidebar } from "./components/Sidebar";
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
  const [activeWorld, setActiveWorld] = useState<string | null>(null);
  const [worldsCreateSignal, setWorldsCreateSignal] = useState(0);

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
      // Silent restore can fail offline; stay signed out so launch controls
      // remain gated until the user signs in again.
      setAccount({
        signedIn: false,
        username: null,
        uuid: null,
        skinUrl: null,
        ownershipVerified: false,
      });
    }
  }, []);

  useEffect(() => {
    void refresh();
    void refreshAccount();
    getAppInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, [refresh, refreshAccount]);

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
    (_mode: "solo" | "online") => {
      // Phase 3 wires the local engine here.
      // Solo + Go Online share one local Fabric server/world.
    },
    [],
  );

  const detailForView = (): string => {
    if (view === "home") return activeWorld ?? "No world selected";
    if (view === "worlds") return `${profiles.length} local profiles`;
    if (view === "mods") return "Planned · Phase 5";
    if (view === "console") return "Session idle";
    if (view === "account") {
      return account?.signedIn && account.username
        ? account.username
        : "Microsoft account";
    }
    return "Version 0.1.0";
  };

  return (
    <div className="app-shell">
      <IconSprite />
      <Titlebar view={view} detail={detailForView()} />
      <Sidebar
        active={view}
        onSelect={setView}
        version={info?.version ?? "0.1.0"}
        worldCount={profiles.length}
        account={account}
      />
      <main className="app-content">
        {view === "home" && (
          <HomeView
            profiles={profiles}
            covers={covers}
            info={info}
            account={account}
            activeWorld={activeWorld}
            onSelectWorld={setActiveWorld}
            onCreateWorld={handleCreateWorld}
            onOpenWorlds={handleOpenWorlds}
            onOpenAccount={handleOpenAccount}
            onLaunch={handleLaunch}
            onRamChange={handleRamChange}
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
        {view === "mods" && <ModBrowserView />}
        {view === "console" && <ConsoleView />}
        {view === "account" && (
          <AccountView account={account} onAccountChange={setAccount} />
        )}
        {view === "about" && <AboutView info={info} />}
      </main>
    </div>
  );
}
