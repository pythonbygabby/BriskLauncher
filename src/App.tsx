import { useCallback, useEffect, useState } from "react";
import { getAppInfo, listProfiles, listWorldCovers } from "./lib/ipc";
import type { AppInfo, Profile, ViewId, WorldCover } from "./lib/types";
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

  useEffect(() => {
    void refresh();
    getAppInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, [refresh]);

  const activeWorld = profiles.length > 0 ? profiles[0].name : null;

  const handleProfileCreated = useCallback(async () => {
    await refresh();
  }, [refresh]);

  const handleOpenWorlds = useCallback(() => {
    setView("worlds");
  }, []);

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
    if (view === "account") return "Microsoft account";
    return "Version 0.1.0";
  };

  return (
    <div className="app-shell">
      <IconSprite />
      <Titlebar
        view={view}
        detail={detailForView()}
      />
      <Sidebar
        active={view}
        onSelect={setView}
        version={info?.version ?? "0.1.0"}
        worldCount={profiles.length}
      />
      <main className="app-content">
        {view === "home" && (
          <HomeView
            profiles={profiles}
            info={info}
            onProfileCreated={handleProfileCreated}
            onOpenWorlds={handleOpenWorlds}
            onLaunch={handleLaunch}
          />
        )}
        {view === "worlds" && (
          <WorldsView
            profiles={profiles}
            covers={covers}
            loading={loading}
            error={loadError}
            info={info}
            onRefresh={refresh}
          />
        )}
        {view === "mods" && <ModBrowserView />}
        {view === "console" && <ConsoleView />}
        {view === "account" && <AccountView />}
        {view === "about" && <AboutView info={info} />}
      </main>
    </div>
  );
}
