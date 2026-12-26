interface StatusBarProps {
  version: string;
}

export function StatusBar({ version }: StatusBarProps) {
  return (
    <footer className="statusbar">
      <div className="status-left">
        <span className="status-dot" aria-hidden="true" />
        <span>Local profiles · stored on this PC</span>
      </div>
      <div className="status-right">
        <span className="status-chip">Not signed in</span>
        <span className="status-version">Brisk Launcher {version}</span>
      </div>
    </footer>
  );
}
