import { useState } from "react";
import { openExternal, signIn, signOut } from "../lib/ipc";
import type {
  Account,
  BridgeLinkStatus,
} from "../lib/types";
import { Icon } from "../components/Icons";

interface AccountViewProps {
  /** `null` while the saved session is being checked on startup. */
  account: Account | null;
  /** Current MCXboxBroadcast bridge link status. */
  bridgeStatus: BridgeLinkStatus;
  /** Refresh account state after sign-in/sign-out completes. */
  onAccountRefresh: () => void;
  onLinkBridge: () => void;
  onUnlinkBridge: () => void;
}

/**
 * Account — official Microsoft OAuth 2.0 sign-in only (SPEC §0.3, §2.5).
 * No offline/cracked accounts, no custom username entry.
 * Phase 4 adds MCXboxBroadcast cross-play bridge linking for console/mobile
 * Friends-list presence.
 */
export function AccountView({
  account,
  bridgeStatus,
  onAccountRefresh,
  onLinkBridge,
  onUnlinkBridge,
}: AccountViewProps) {
  const [busy, setBusy] = useState<"signin" | "signout" | "link" | "unlink" | null>(null);
  const [error, setError] = useState<string | null>(null);

  const checking = account === null;
  const signedIn =
    account?.signedIn === true &&
    account.ownershipVerified &&
    !!account.username;
  const username = account?.username ?? "";
  const initials = username.slice(0, 2).toUpperCase() || "?";

  const bridgeLinked = bridgeStatus.linked === true;
  const bridgePending = !bridgeLinked && !!bridgeStatus.userCode;

  async function handleSignIn() {
    setBusy("signin");
    setError(null);
    try {
      // signIn is called via Tauri command; the parent App subscribes to
      // account state changes and updates accordingly.
      // We call it here and let the parent's refreshAccount pick up the result.
      await signIn();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
      onAccountRefresh();
    }
  }

  async function handleSignOut() {
    setBusy("signout");
    setError(null);
    try {
      await signOut();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
      onAccountRefresh();
    }
  }

  async function handleLinkBridge() {
    setBusy("link");
    setError(null);
    try {
      await onLinkBridge();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
    }
  }

  async function handleUnlinkBridge() {
    setBusy("unlink");
    setError(null);
    try {
      await onUnlinkBridge();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
    }
  }

  return (
    <section className="view active" data-view-panel="account">
      <div className="page-head">
        <h2 className="page-title">Account</h2>
        <span className="page-sub">
          Official Microsoft sign-in only. Entitlement is checked before every
          launch.
        </span>
        <div className="page-actions">
          {signedIn ? (
            <button
              className="btn sm"
              type="button"
              disabled={busy !== null}
              onClick={() => void handleSignOut()}
            >
              {busy === "signout" ? "Signing out…" : "Sign out"}
            </button>
          ) : (
            <button
              className="btn sm primary"
              type="button"
              disabled={busy !== null || checking}
              onClick={() => void handleSignIn()}
            >
              {busy === "signin"
                ? "Waiting for Microsoft…"
                : checking
                  ? "Checking saved session…"
                  : "Sign in with Microsoft"}
            </button>
          )}
        </div>
      </div>

      {error && (
        <div className="alert" role="alert">
          {error}
        </div>
      )}

      {bridgePending && bridgeStatus.userCode && bridgeStatus.verificationUri && (
        <div className="panel device-code" role="status" aria-live="polite">
          <div className="device-code-top">
            <span className="device-kicker">Cross-play bridge linking</span>
            <button
              className="btn sm"
              type="button"
              onClick={() => {
                if (bridgeStatus.verificationUri) {
                  void openExternal(bridgeStatus.verificationUri);
                }
              }}
              disabled={busy === "link" || !bridgeStatus.verificationUri}
            >
              Open sign-in page
            </button>
          </div>
          <p className="device-copy">
            To let Xbox, PlayStation, Switch, and mobile friends see your
            session in their Friends list, link your Xbox account:
          </p>
          <div className="device-code-row">
            <span className="device-code-label">Code</span>
            <code className="device-code-value">{bridgeStatus.userCode}</code>
          </div>
          <p className="device-copy" style={{ marginTop: 8, fontSize: 11 }}>
            Open <code>{bridgeStatus.verificationUri}</code> and enter the code
            above. Brisk Launcher will detect when linking completes.
          </p>
        </div>
      )}

      <div className="panel account-panel">
        <div className="account-head">
          <span className="account-avatar">
            {signedIn ? initials : <Icon id="i-account" size={20} />}
          </span>
          <div className="account-head-main">
            <div className="account-kicker">
              Microsoft account ·{" "}
              {signedIn
                ? "connected"
                : checking
                  ? "checking saved session"
                  : "not connected"}
            </div>
            <div className="account-name">
              {signedIn ? username : "Not signed in"}
            </div>
          </div>
          <span className={`tag${signedIn ? " teal" : ""}`}>
            <i />
            {signedIn ? "Verified" : checking ? "Checking" : "Not connected"}
          </span>
        </div>

        <div className="fact">
          <div className="fact-label">Sign-in method</div>
          <div className="fact-value">
            Microsoft OAuth 2.0 · authorization code with PKCE, opened in your
            system browser · device-code fallback
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Xbox Live</div>
          <div className="fact-value">
            {signedIn
              ? "Signed in through Xbox Live and XSTS"
              : "Gamertag resolved through Xbox Live and XSTS"}
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Minecraft: Java Edition</div>
          <div className="fact-value">
            {signedIn ? (
              <>
                <b>Ownership verified.</b> Checked before every session can start
              </>
            ) : (
              <>
                <b>Ownership not verified yet.</b> Checked after Microsoft
                sign-in and before every launch
              </>
            )}
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Minecraft profile</div>
          <div className="fact-value">
            {signedIn ? (
              <>
                <b>{username}</b> · UUID{" "}
                <span className="mono-inline">{account.uuid ?? "—"}</span>
              </>
            ) : (
              "Available after sign-in"
            )}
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
        <div className="fact">
          <div className="fact-label">Cross-play bridge</div>
          <div className="fact-value">
            {bridgeLinked ? (
              <>
                <b>Linked.</b> Xbox, PlayStation, Switch, and mobile friends
                can see your session in their Friends list.
              </>
            ) : bridgePending ? (
              <span>Waiting for you to complete device-code linking…</span>
            ) : (
              <>
                Not linked. Console and mobile friends can still join via
                IP:Port, but won&rsquo;t see your session in Friends list.
              </>
            )}
          </div>
        </div>
        <div className="fact">
          <div className="fact-label">Solo sessions</div>
          <div className="fact-value">
            No bridge invites. Solo play is always local-only with no public
            exposure.
          </div>
        </div>

        <div className="account-actions">
          {signedIn && !bridgeLinked && !bridgePending && (
            <button
              className="btn sm"
              type="button"
              disabled={busy !== null}
              onClick={() => void handleLinkBridge()}
            >
              {busy === "link" ? "Linking bridge…" : "Link cross-play bridge"}
            </button>
          )}
          {bridgeLinked && (
            <button
              className="btn sm"
              type="button"
              disabled={busy !== null}
              onClick={() => void handleUnlinkBridge()}
            >
              {busy === "unlink" ? "Unlinking…" : "Unlink bridge"}
            </button>
          )}
        </div>

        <div className="account-foot">
          Signing in links your Microsoft account to this PC. Your worlds and
          settings stay where they are.
        </div>
      </div>
    </section>
  );
}
