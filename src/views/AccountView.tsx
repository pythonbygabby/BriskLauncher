import { useEffect, useState } from "react";
import { onDeviceCode, openExternal, signIn, signOut } from "../lib/ipc";
import type { Account, DeviceCodePrompt } from "../lib/types";
import { Icon } from "../components/Icons";

interface AccountViewProps {
  /** `null` while the saved session is being checked on startup. */
  account: Account | null;
  onAccountChange: (account: Account) => void;
}

/**
 * Account — official Microsoft OAuth 2.0 sign-in only (SPEC §0.3, §2.5).
 * No offline/cracked accounts, no custom username entry.
 */
export function AccountView({ account, onAccountChange }: AccountViewProps) {
  const [busy, setBusy] = useState<"signin" | "signout" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [deviceCode, setDeviceCode] = useState<DeviceCodePrompt | null>(null);

  useEffect(() => onDeviceCode((prompt) => setDeviceCode(prompt)), []);

  const checking = account === null;
  const signedIn =
    account?.signedIn === true &&
    account.ownershipVerified &&
    !!account.username;
  const username = account?.username ?? "";
  const initials = username.slice(0, 2).toUpperCase() || "?";

  async function handleSignIn() {
    setBusy("signin");
    setError(null);
    try {
      const next = await signIn();
      onAccountChange(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
      setDeviceCode(null);
    }
  }

  async function handleSignOut() {
    setBusy("signout");
    setError(null);
    try {
      onAccountChange(await signOut());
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

      {deviceCode && (
        <div className="panel device-code" role="status" aria-live="polite">
          <div className="device-code-top">
            <span className="device-kicker">Device code sign-in</span>
            <button
              className="btn sm"
              type="button"
              onClick={() => void openExternal(deviceCode.verificationUri)}
            >
              Open sign-in page
            </button>
          </div>
          <p className="device-copy">{deviceCode.message}</p>
          <div className="device-code-row">
            <span className="device-code-label">Code</span>
            <code className="device-code-value">{deviceCode.userCode}</code>
          </div>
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

        <div className="account-foot">
          Signing in links your Microsoft account to this PC. Your worlds and
          settings stay where they are.
        </div>
      </div>
    </section>
  );
}
