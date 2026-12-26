export function AccountView() {
  return (
    <section className="view">
      <header className="view-header">
        <div>
          <h1>Account</h1>
          <p className="view-subtitle">Sign in with your Microsoft account to play. That&rsquo;s the only way in.</p>
        </div>
      </header>

      <div className="placeholder-card">
        <div className="placeholder-art" aria-hidden="true">
          <svg viewBox="0 0 64 64">
            <circle cx="32" cy="22" r="11" />
            <path d="M11 56c2-12 10-19 21-19s19 7 21 19" />
          </svg>
        </div>
        <div>
          <span className="pill pill-muted">Phase 2</span>
          <h2>Official Microsoft sign-in</h2>
          <p>
            Sign-in happens on Microsoft&rsquo;s own page using OAuth 2.0. Brisk Launcher never sees or stores your
            password, and your refresh token is kept in Windows Credential Manager.
          </p>
          <p>
            There is no offline or &ldquo;cracked&rdquo; account mode — only real, owned Microsoft accounts can play.
          </p>
          <button type="button" className="btn btn-primary" disabled title="Available in Phase 2">
            Sign in with Microsoft
          </button>
        </div>
      </div>
    </section>
  );
}
