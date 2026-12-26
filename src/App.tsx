import { useCallback, useEffect, useState } from "react";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { getAppInfo, listProfiles } from "./lib/ipc";
import type { AppInfo, Profile, ViewId } from "./lib/types";
import { AboutView } from "./views/AboutView";
import { AccountView } from "./views/AccountView";
import { ConsoleView } from "./views/ConsoleView";
import { ModBrowserView } from "./views/ModBrowserView";
import { WorldsView } from "./views/WorldsView";

export default function App() {
  const [view, setView] = useState<ViewId>("worlds");
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);

  const refreshProfiles = useCallback(async () => {
    try {
      setLoadError(null);
      setProfiles(await listProfiles());
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshProfiles();
    getAppInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, [refreshProfiles]);

  return (
    <div className="app-shell">
      <Sidebar active={view} onSelect={setView} version={info?.version} />
      <div className="app-main">
        <main className="app-content" key={view}>
          {view === "worlds" && (
            <WorldsView
              profiles={profiles}
              loading={loading}
              error={loadError}
              info={info}
              onRefresh={refreshProfiles}
            />
          )}
          {view === "mods" && <ModBrowserView />}
          {view === "console" && <ConsoleView />}
          {view === "account" && <AccountView />}
          {view === "about" && <AboutView info={info} />}
        </main>
        <StatusBar version={info?.version ?? "0.1.0"} />
      </div>
    </div>
  );
}
