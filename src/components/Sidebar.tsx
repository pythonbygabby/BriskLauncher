import type { ReactNode } from "react";
import type { ViewId } from "../lib/types";
import { BrandMark } from "./BrandMark";

interface SidebarProps {
  active: ViewId;
  onSelect: (view: ViewId) => void;
  version?: string;
}

interface NavItem {
  id: ViewId;
  label: string;
  hint: string;
  icon: ReactNode;
}

const NAV_ITEMS: NavItem[] = [
  {
    id: "worlds",
    label: "Worlds",
    hint: "World profiles and sessions",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z" />
        <path d="M3.6 9h16.8M3.6 15h16.8M12 3c2.5 2.4 3.9 5.5 3.9 9s-1.4 6.6-3.9 9c-2.5-2.4-3.9-5.5-3.9-9S9.5 5.4 12 3Z" />
      </svg>
    ),
  },
  {
    id: "mods",
    label: "Mod Browser",
    hint: "Modrinth with Cross-Play Safe mode",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 3 4 7.5v9L12 21l8-4.5v-9L12 3Z" />
        <path d="M4 7.5 12 12l8-4.5M12 12v9" />
      </svg>
    ),
  },
  {
    id: "console",
    label: "Live Console",
    hint: "Server output and commands",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="3" y="4" width="18" height="16" rx="3" />
        <path d="m7 9 3 3-3 3M12.5 15H17" />
      </svg>
    ),
  },
  {
    id: "account",
    label: "Account",
    hint: "Official Microsoft sign-in",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="8" r="4" />
        <path d="M4.5 20.5c.8-3.6 3.7-6 7.5-6s6.7 2.4 7.5 6" />
      </svg>
    ),
  },
  {
    id: "about",
    label: "About",
    hint: "Legal and version information",
    icon: (
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <path d="M12 11v6M12 7.5v.01" />
      </svg>
    ),
  },
];

export function Sidebar({ active, onSelect, version = "0.1.0" }: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="sidebar-brand">
        <BrandMark size={34} />
        <div>
          <div className="brand-name">Brisk Launcher</div>
          <div className="brand-tagline">Your world, everyone&rsquo;s game</div>
        </div>
      </div>

      <nav className="sidebar-nav" aria-label="Main navigation">
        {NAV_ITEMS.map((item) => (
          <button
            key={item.id}
            type="button"
            className={`nav-item ${active === item.id ? "is-active" : ""}`}
            aria-current={active === item.id ? "page" : undefined}
            title={item.hint}
            onClick={() => onSelect(item.id)}
          >
            <span className="nav-icon">{item.icon}</span>
            <span>{item.label}</span>
          </button>
        ))}
      </nav>

      <div className="sidebar-footer">
        <span className="pill pill-warn">Pre-release</span>
        <span className="sidebar-version">v{version}</span>
      </div>
    </aside>
  );
}
