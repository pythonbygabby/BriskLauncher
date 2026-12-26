/**
 * Account — Phase 2 target state. Official Microsoft OAuth 2.0 sign-in only.
 * No offline/cracked accounts, ever.
 */
export function AccountView() {
  return (
    <section className="view active" data-view-panel="account">
      <div className="page-head">
        <h2 className="page-title">Account</h2>
        <span className="page-sub">
          Official Microsoft sign-in only. Entitlement is checked before every
          launch.
        </span>
        <div className="page-actions">
          <button className="btn" type="button">Sign out</button>
        </div>
      </div>

      <div className="panel account-panel">
        <div className="account-head">
          <span className="account-avatar">GE</span>
          <div className="account-head-main">
            <div className="account-kicker">Microsoft account · not connected</div>
            <div className="account-name">Not signed in</div>
          </div>
          <span className="tag">
            <i />
            Phase 2
          </span>
        </div>

        <div className="fact">
          <div className="fact-label">Sign-in method</div>
          <div className="fact-value">
            Microsoft OAuth 2.0 · authorization code with PKCE, opened in your
            system browser
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Xbox Live</div>
          <div className="fact-value">
            Gamertag resolved through Xbox Live and XSTS
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Minecraft: Java Edition</div>
          <div className="fact-value">
            <b>Ownership verified.</b> Checked before a session can start
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Refresh token</div>
          <div className="fact-value">
            Stored in <b>Windows Credential Manager</b>, never in a plain file
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Offline accounts</div>
          <div className="fact-value">
            Not supported. Brisk never asks for your Microsoft password
          </div>
        </div>

        <div className="account-foot">
          Signing in links your Microsoft account to this PC. Your worlds and
          settings stay where they are.
        </div>
      </div>
    </section>
  );
}
