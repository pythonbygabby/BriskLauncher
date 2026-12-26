import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauriRuntime } from "../lib/ipc";
import type { ViewId } from "../lib/types";
import { BrandMark } from "./BrandMark";
import { Icon } from "./Icons";

export const VIEW_LABEL: Record<ViewId, string> = {
  home: "Home",
  worlds: "Worlds",
  mods: "Mod Browser",
  console: "Live Console",
  account: "Account",
  about: "About",
};

interface TitlebarProps {
  view: ViewId;
  /** Second half of the breadcrumb, e.g. the selected world's name. */
  detail: string;
  /** Session state shown in the titlebar chip. Phase 1 is always idle. */
  sessionLabel?: string;
}

export function Titlebar({ view, detail, sessionLabel = "Session idle" }: TitlebarProps) {
  const appWindow = isTauriRuntime() ? getCurrentWindow() : null;

  const minimize = () => void appWindow?.minimize();
  const toggleMaximize = () => void appWindow?.toggleMaximize();
  const close = () => void appWindow?.close();

  return (
    <header className="titlebar" data-tauri-drag-region onDoubleClick={toggleMaximize}>
      <div className="tb-brand" data-tauri-drag-region>
        <BrandMark className="tb-mark" size={21} />
        <div className="tb-word" data-tauri-drag-region>
          <b>Brisk</b>
          <span>LAUNCHER</span>
        </div>
      </div>

      <div className="tb-context" data-tauri-drag-region>
        <span className="tb-path" data-tauri-drag-region>
          <b>{VIEW_LABEL[view]}</b>
          <i>/</i>
          <span>{detail}</span>
        </span>
        <span className="tb-state">
          <span className="tb-state-dot" aria-hidden="true" />
          {sessionLabel}
        </span>
      </div>

      <div className="tb-controls">
        <button className="win-btn" type="button" aria-label="Minimize" title="Minimize" onClick={minimize}>
          <Icon id="i-win-min" />
        </button>
        <button className="win-btn" type="button" aria-label="Maximize" title="Maximize" onClick={toggleMaximize}>
          <Icon id="i-win-max" />
        </button>
        <button className="win-btn close" type="button" aria-label="Close" title="Close" onClick={close}>
          <Icon id="i-win-close" />
        </button>
      </div>
    </header>
  );
}
