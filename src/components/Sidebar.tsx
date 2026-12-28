import type { Account, SessionSnapshot, TunnelStatus, ViewId } from "../lib/types";
import { Icon } from "./Icons";

interface SidebarProps {
  active: ViewId;
  onSelect: (view: ViewId) => void;
  version: string;
  worldCount: number;
  account: Account | null;
  session: SessionSnapshot | null;
  tunnelStatus: TunnelStatus | null;
}

interface NavItem {
  id: ViewId;
  label: string;
  icon: string;
}

const WORKSPACE_ITEMS: NavItem[] = [
  { id: "home", label: "Home", icon: "i-home" },
  { id: "worlds", label: "Worlds", icon: "i-worlds" },
  { id: "mods", label: "Mod Browser", icon: "i-mods" },
  { id: "console", label: "Live Console", icon: "i-console" },
];

const SYSTEM_ITEMS: NavItem[] = [
  { id: "account", label: "Account", icon: "i-account" },
  { id: "about", label: "About", icon: "i-about" },
];

export function Sidebar({
  active,
  onSelect,
  version,
  worldCount,
  account,
  session,
  tunnelStatus,
}: SidebarProps) {
  const signedIn =
    account?.signedIn === true &&
    account.ownershipVerified &&
    !!account.username;
  const username = signedIn ? account.username ?? "" : "";
  const initials = username.slice(0, 2).toUpperCase() || "?";

  const sessionLabel = session?.state ?? "idle";
  const tunnelLabel = tunnelStatus?.running ? "tunnel on" : "tunnel off";

  const renderItem = (item: NavItem) => {
    const isActive = active === item.id;
    return (
      <button
        key={item.id}
        className={`nav-item${isActive ? " active" : ""}`}
        type="button"
        aria-current={isActive ? "page" : undefined}
        onClick={() => onSelect(item.id)}
      >
        <span className="nav-ico">
          <Icon id={item.icon} />
        </span>
        <span>{item.label}</span>
        {item.id === "worlds" && worldCount > 0 && (
          <span className="nav-badge">{worldCount}</span>
        )}
      </button>
    );
  };

  return (
    <aside className="sidebar">
      <div className="rail-label">Workspace</div>
      <nav className="nav" aria-label="Workspace">
        {WORKSPACE_ITEMS.map(renderItem)}
      </nav>

      <div className="rail-label gap">System</div>
      <nav className="nav" aria-label="System">
        {SYSTEM_ITEMS.map(renderItem)}
      </nav>

      <div className="side-spacer" />

      <button
        className="side-account"
        type="button"
        title="Account settings"
        onClick={() => onSelect("account")}
      >
        <span className={`avatar${signedIn ? "" : " avatar-empty"}`} aria-hidden="true">
          {signedIn ? initials : <Icon id="i-account" size={15} />}
        </span>
        <span className="side-account-text">
          <span className="acc-name">{signedIn ? username : "Not signed in"}</span>
          <span className="acc-sub">
            <span
              className={`acc-dot${signedIn ? "" : " off"}`}
              aria-hidden="true"
            />
            {signedIn ? "Minecraft · Verified" : "Microsoft account"}
          </span>
        </span>
      </button>
      <div className="side-version">
        <span>v{version}</span>
        <span>{sessionLabel}</span>
        <span>{tunnelLabel}</span>
        <span>MIT</span>
      </div>
    </aside>
  );
}
