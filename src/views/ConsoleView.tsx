/**
 * Live Console — Phase 3 target state. Server logs, chat, and commands stream
 * here once a session starts.
 */
export function ConsoleView() {
  return (
    <section className="view active" data-view-panel="console">
      <div className="page-head">
        <h2 className="page-title">Live Console</h2>
        <span className="page-sub">
          Watch your world&rsquo;s server output and send commands while you
          play.
        </span>
        <div className="page-actions">
          <span className="phase-tag">Phase 3</span>
          <button
            className="btn"
            type="button"
            disabled
            title="Available while a session is running"
          >
            Copy log
          </button>
        </div>
      </div>

      <div className="panel console-panel">
        <div className="terminal">
          <div className="term-head">
            <span>Brisk engine · session log</span>
            <span>
              <b>Idle</b> · no server process
            </span>
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[brisk]</span>
            session state <span className="hi">IDLE</span> — waiting for Play
            Solo or Go Online
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[engine]</span>
            runtime probe: <span className="hi">Java 21</span> ·{" "}
            <span className="hi">Fabric 0.16.10</span>
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[engine]</span>
            local worlds indexed: <span className="hi">0</span>
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[engine]</span>
            server port: not bound
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[bridge]</span>
            cross-play tunnel: starts with Go Online
          </div>
          <div className="term-line">
            <span className="t">[--:--:--]</span>
            <span className="tag-x">[chat]</span>
            waiting for a running server
          </div>
          <div className="term-prompt">
            <span>›</span>
            <span className="term-caret" />
          </div>
          <div className="term-idle-note">
            <i />
            No session is running. Start a world from Home and its output
            appears here live.
          </div>
        </div>
      </div>
    </section>
  );
}
