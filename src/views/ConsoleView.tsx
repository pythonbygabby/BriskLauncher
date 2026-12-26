export function ConsoleView() {
  return (
    <section className="view">
      <header className="view-header">
        <div>
          <h1>Live Console</h1>
          <p className="view-subtitle">Watch your world&rsquo;s server output and send commands while you play.</p>
        </div>
      </header>

      <div className="terminal-card">
        <div className="terminal-bar">
          <span className="terminal-dots" aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
          <span>server console</span>
          <span className="pill pill-muted">Phase 3</span>
        </div>
        <div className="terminal-body" aria-label="Console preview">
          <p className="term-line term-muted"># Brisk Launcher — Live Console</p>
          <p className="term-line term-muted"># Start a session to stream your Fabric server&rsquo;s output here.</p>
          <p className="term-line term-muted"># Commands like /op or /gamemode will be typed right here.</p>
          <p className="term-line term-accent">
            waiting for a world to start<span className="term-caret" aria-hidden="true" />
          </p>
        </div>
      </div>
    </section>
  );
}
