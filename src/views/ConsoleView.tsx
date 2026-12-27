/**
 * Live Console — Phase 3. Server logs and session state stream here live
 * from the Rust backend over `session://log` and `session://state` events.
 */
export function ConsoleView({
  session,
  logs,
}: {
  session: {
    state: string;
    profile: string | null;
    mode: string | null;
    running: boolean;
  };
  logs: string[];
}) {
  const stateColor =
    session.state === "solo" || session.state === "online"
      ? "teal"
      : session.state === "starting" || session.state === "stopping"
        ? "orange"
        : session.state === "crashed"
          ? "red"
          : "muted";

  return (
    <section className="view active" data-view-panel="console">
      <div className="page-head">
        <h2 className="page-title">Live Console</h2>
        <span className="page-sub">
          Watch your world&rsquo;s server output and send commands while you
          play.
        </span>
        <div className="page-actions">
          <span className={`phase-tag ${stateColor}`}>
            {session.state}
          </span>
          {session.profile && (
            <span className="phase-tag muted">{session.profile}</span>
          )}
          <button
            className="btn sm"
            type="button"
            disabled={!session.running}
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
              <b>{session.state.toUpperCase()}</b>{" "}
              ·{session.running ? "server process active" : "no server process"}
            </span>
          </div>
          {logs.length === 0 ? (
            <div className="term-idle-note">
              <i />
              No session is running. Start a world from Home and its output
              appears here live.
            </div>
          ) : (
            <div className="term-scroll">
              {logs.map((line, index) => (
                <div key={index} className="term-line">
                  <span className="t">[--:--:--]</span>
                  {line.startsWith("[console]") ? (
                    <>
                      <span className="tag-x">[cmd]</span>
                      {line.replace("[console] ", "")}
                    </>
                  ) : line.startsWith("[server:") ? (
                    <>
                      <span className="tag-x">[srv]</span>
                      {line.replace(/^\[server:[^\]]+\]\s*/, "")}
                    </>
                  ) : (
                    <>
                      <span className="tag-x">[brisk]</span>
                      {line}
                    </>
                  )}
                </div>
              ))}
            </div>
          )}
          <div className="term-prompt">
            <span>›</span>
            <span className="term-caret" />
          </div>
        </div>
      </div>
    </section>
  );
}
