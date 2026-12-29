//! Official Microsoft OAuth 2.0 + Xbox Live + Minecraft authentication.
//!
//! Policy (SPEC §0.3): this is the **only** way Brisk Launcher signs players
//! in. There is no offline/cracked account path, no custom username entry, and
//! no offline UUID generation anywhere in this module.
//!
//! Security rules:
//! - Authorization Code + PKCE (S256) through the system browser with a
//!   loopback listener on `127.0.0.1:<ephemeral>` and mandatory `state`
//!   validation. Device-code flow is the fallback when no browser opens.
//! - Microsoft access/refresh tokens, Xbox/XSTS tokens, and the Minecraft
//!   access token stay in memory inside `Zeroizing` wrappers and are zeroized
//!   on drop. The Microsoft refresh token is persisted per Windows user in
//!   Windows Credential Manager via `keyring` (never in a plain file).
//! - Tokens, authorization codes, and refresh tokens are never logged; use
//!   [`redact_log`] on anything that could contain a command line or token.
//! - `server.properties` is always forced to `online-mode=true`.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use zeroize::Zeroizing;

use crate::constants::{
    APP_VERSION, MC_ENTITLEMENTS_URL, MC_LOGIN_URL, MC_PROFILE_URL, MS_AUTHORIZE_URL,
    MS_CLIENT_ID, MS_DEVICE_CODE_URL, MS_OAUTH_SCOPES, MS_TOKEN_URL, XBOX_USER_AUTH_URL,
    XSTS_AUTHORIZE_URL,
};

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(300);
const TOKEN_EXPIRY_SKEW_SECS: u64 = 120;
const KEYRING_SERVICE: &str = "Brisk Launcher";
const KEYRING_USER: &str = "microsoft-refresh-token";

/// Replacement text used whenever a secret is stripped from a log line.
pub const REDACTED: &str = "[redacted]";

/* -------------------------------------------------------------------------- */
/*  Errors                                                                    */
/* -------------------------------------------------------------------------- */

/// User-facing auth failures. Messages are deliberately token-free.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    NotConfigured,
    Timeout,
    Cancelled,
    StateMismatch,
    InvalidGrant,
    Protocol(&'static str),
    Network(&'static str),
    NoXboxProfile,
    ChildAccountNeedsApproval,
    CountryUnavailable,
    NotOwned,
    NoMinecraftProfile,
    Store(&'static str),
    File(&'static str),
    Internal(&'static str),
    NotSignedIn,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => write!(
                f,
                "Microsoft sign-in is not configured yet. Set MS_CLIENT_ID in src-tauri/src/constants.rs to the Brisk Launcher Entra application (client) ID."
            ),
            Self::Timeout => write!(f, "Microsoft sign-in timed out. Please try again."),
            Self::Cancelled => write!(
                f,
                "Microsoft sign-in was cancelled. Brisk Launcher needs permission to sign you in with Xbox Live and Minecraft."
            ),
            Self::StateMismatch => write!(
                f,
                "Microsoft sign-in could not be verified. Close the browser tab and try again."
            ),
            Self::InvalidGrant => write!(
                f,
                "Your Microsoft session has expired. Sign in with Microsoft again."
            ),
            Self::Protocol(msg) => write!(f, "{msg}"),
            Self::Network(msg) => write!(f, "{msg}"),
            Self::NoXboxProfile => write!(
                f,
                "This Microsoft account does not have an Xbox profile yet. Create one at xbox.com, then try again."
            ),
            Self::ChildAccountNeedsApproval => write!(
                f,
                "This is a child Microsoft account. A parent or guardian must approve Xbox Live sign-in before Brisk Launcher can use it."
            ),
            Self::CountryUnavailable => write!(
                f,
                "Xbox Live is not available in this account's country or region, so Minecraft sign-in cannot continue."
            ),
            Self::NotOwned => write!(
                f,
                "This Microsoft account does not own Minecraft: Java Edition. Brisk Launcher only launches the game through a legitimate, ownership-verified account."
            ),
            Self::NoMinecraftProfile => write!(
                f,
                "This Microsoft account does not have a Minecraft: Java Edition profile."
            ),
            Self::Store(msg) => write!(f, "{msg}"),
            Self::File(msg) => write!(f, "{msg}"),
            Self::Internal(msg) => write!(f, "{msg}"),
            Self::NotSignedIn => write!(
                f,
                "Sign in with Microsoft before starting a session."
            ),
        }
    }
}

impl std::error::Error for AuthError {}

/* -------------------------------------------------------------------------- */
/*  Public account DTO (non-sensitive fields only)                            */
/* -------------------------------------------------------------------------- */

/// The only account data ever sent to the UI. No tokens, ever.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub signed_in: bool,
    pub username: Option<String>,
    pub uuid: Option<String>,
    pub skin_url: Option<String>,
    pub ownership_verified: bool,
}

impl Account {
    pub fn signed_out() -> Self {
        Self {
            signed_in: false,
            username: None,
            uuid: None,
            skin_url: None,
            ownership_verified: false,
        }
    }
}

/* -------------------------------------------------------------------------- */
/*  Client ID validation                                                      */
/* -------------------------------------------------------------------------- */

fn valid_client_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

/// Return the configured Azure public client ID, or a clear configuration
/// error while the placeholder is still in place.
pub fn microsoft_client_id() -> Result<&'static str, AuthError> {
    let id = MS_CLIENT_ID.trim();
    if valid_client_id(id) {
        Ok(id)
    } else {
        Err(AuthError::NotConfigured)
    }
}

/* -------------------------------------------------------------------------- */
/*  Refresh-token storage (Windows Credential Manager via keyring)            */
/* -------------------------------------------------------------------------- */

/// Persistence boundary for the Microsoft refresh token.
pub trait RefreshTokenStore: Send + Sync {
    fn load(&self) -> Result<Option<Zeroizing<String>>, AuthError>;
    fn save(&self, token: &str) -> Result<(), AuthError>;
    fn clear(&self) -> Result<(), AuthError>;
}

/// Windows Credential Manager implementation. Stores a single generic
/// credential scoped to the current Windows user.
pub struct KeyringStore;

impl RefreshTokenStore for KeyringStore {
    fn load(&self) -> Result<Option<Zeroizing<String>>, AuthError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|_| {
            AuthError::Store("Could not open Windows Credential Manager for Brisk Launcher.")
        })?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(AuthError::Store(
                "Could not read the saved Microsoft session from Windows Credential Manager.",
            )),
        }
    }

    fn save(&self, token: &str) -> Result<(), AuthError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|_| {
            AuthError::Store("Could not open Windows Credential Manager for Brisk Launcher.")
        })?;
        entry.set_password(token).map_err(|_| {
            AuthError::Store("Could not save the Microsoft session to Windows Credential Manager.")
        })
    }

    fn clear(&self) -> Result<(), AuthError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|_| {
            AuthError::Store("Could not open Windows Credential Manager for Brisk Launcher.")
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AuthError::Store(
                "Could not remove the saved Microsoft session from Windows Credential Manager.",
            )),
        }
    }
}

/* -------------------------------------------------------------------------- */
/*  PKCE + authorization URL                                                  */
/* -------------------------------------------------------------------------- */

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: Zeroizing<String>,
    pub challenge: String,
}

impl PkcePair {
    pub fn generate() -> Self {
        let verifier = Zeroizing::new(random_token(32));
        let challenge = challenge_for(&verifier);
        Self {
            verifier,
            challenge,
        }
    }
}

fn challenge_for(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn random_token(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buffer);
    URL_SAFE_NO_PAD.encode(buffer)
}

/// Build the Microsoft `/consumers/oauth2/v2.0/authorize` URL.
pub fn build_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String, AuthError> {
    let mut url =
        url::Url::parse(MS_AUTHORIZE_URL).map_err(|_| AuthError::Internal("Invalid authorize URL."))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_mode", "query")
        .append_pair("scope", MS_OAUTH_SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge", code_challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");
    Ok(url.into())
}

/* -------------------------------------------------------------------------- */
/*  Loopback listener (Authorization Code callback)                           */
/* -------------------------------------------------------------------------- */

/// An authorization request waiting for Microsoft's redirect on loopback.
pub struct PendingSignIn {
    listener: TcpListener,
    pub(crate) redirect_uri: String,
    pub(crate) verifier: Zeroizing<String>,
    state: Zeroizing<String>,
    pub authorize_url: String,
}

/// Fixed loopback port for the OAuth callback. Register
/// `http://localhost:17737/callback` as a redirect URI in your Azure Entra
/// app registration (Mobile and desktop platform).
const LOOPBACK_PORT: u16 = 17737;

/// Bind an ephemeral loopback port and prepare the PKCE authorization URL.
pub async fn begin_sign_in(client_id: &str) -> Result<PendingSignIn, AuthError> {
    let listener = TcpListener::bind(("127.0.0.1", LOOPBACK_PORT)).await.map_err(|_| {
        AuthError::Network("Could not open local sign-in port 17737. Check your firewall and try again.")
    })?;
    // Microsoft's loopback exception accepts `http://localhost` for any port
    // on IPv4 loopback; the listener below captures the /callback path and
    // auth code from the actual request regardless of port.
    let redirect_uri = format!("http://localhost:{LOOPBACK_PORT}/callback");
    let pkce = PkcePair::generate();
    let state = Zeroizing::new(random_token(24));
    let authorize_url = build_authorize_url(client_id, &redirect_uri, &state, &pkce.challenge)?;
    Ok(PendingSignIn {
        listener,
        redirect_uri,
        verifier: pkce.verifier,
        state,
        authorize_url,
    })
}

impl PendingSignIn {
    /// Wait for the system browser to hit `/callback`, validate `state`, and
    /// return the one-time authorization code (zeroized on drop).
    pub async fn wait_for_code(&self) -> Result<Zeroizing<String>, AuthError> {
        let deadline = tokio::time::Instant::now() + CALLBACK_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(AuthError::Timeout);
            }
            let (mut stream, _) = match tokio::time::timeout(remaining, self.listener.accept()).await
            {
                Ok(Ok(pair)) => pair,
                Ok(Err(_)) => {
                    return Err(AuthError::Protocol(
                        "The local sign-in listener stopped unexpectedly.",
                    ))
                }
                Err(_) => return Err(AuthError::Timeout),
            };

            let mut buffer = Vec::with_capacity(4096);
            let _ = tokio::time::timeout(Duration::from_secs(5), async {
                let mut chunk = [0u8; 2048];
                loop {
                    match stream.read(&mut chunk).await {
                        Ok(0) => break,
                        Ok(n) => {
                            buffer.extend_from_slice(&chunk[..n]);
                            if buffer.windows(4).any(|w| w == b"\r\n\r\n") || buffer.len() >= 8192 {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
            .await;

            let request = String::from_utf8_lossy(&buffer);
            let Some(first_line) = request.lines().next() else {
                let _ = write_http(&mut stream, "400 Bad Request", CALLBACK_FAIL_HTML).await;
                continue;
            };
            let mut parts = first_line.split_whitespace();
            let method = parts.next().unwrap_or("");
            let target = parts.next().unwrap_or("");
            if method != "GET" {
                let _ = write_http(&mut stream, "405 Method Not Allowed", CALLBACK_FAIL_HTML).await;
                continue;
            }
            if !target.starts_with('/') {
                let _ = write_http(&mut stream, "400 Bad Request", CALLBACK_FAIL_HTML).await;
                continue;
            }
            let Ok(callback_url) = url::Url::parse(&format!("http://127.0.0.1{target}")) else {
                let _ = write_http(&mut stream, "400 Bad Request", CALLBACK_FAIL_HTML).await;
                continue;
            };
            if callback_url.path() != "/callback" {
                let _ = write_http(&mut stream, "404 Not Found", CALLBACK_FAIL_HTML).await;
                continue;
            }

            let mut code: Option<String> = None;
            let mut returned_state: Option<String> = None;
            let mut oauth_error: Option<String> = None;
            for (key, value) in callback_url.query_pairs() {
                match key.as_ref() {
                    "code" => code = Some(value.into_owned()),
                    "state" => returned_state = Some(value.into_owned()),
                    "error" => oauth_error = Some(value.into_owned()),
                    _ => {}
                }
            }

            let state_matches = returned_state
                .as_deref()
                .map(|candidate| constant_time_eq(candidate.as_bytes(), self.state.as_bytes()))
                .unwrap_or(false);
            if !state_matches {
                let _ = write_http(&mut stream, "400 Bad Request", CALLBACK_FAIL_HTML).await;
                return Err(AuthError::StateMismatch);
            }
            if oauth_error.is_some() {
                let _ = write_http(&mut stream, "200 OK", CALLBACK_DENIED_HTML).await;
                return Err(AuthError::Cancelled);
            }
            let Some(code) = code else {
                let _ = write_http(&mut stream, "400 Bad Request", CALLBACK_FAIL_HTML).await;
                return Err(AuthError::Protocol(
                    "Microsoft did not return an authorization code. Please try again.",
                ));
            };
            let _ = write_http(&mut stream, "200 OK", CALLBACK_OK_HTML).await;
            return Ok(Zeroizing::new(code));
        }
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (left, right) in a.iter().zip(b.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

async fn write_http(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

const CALLBACK_OK_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Brisk Launcher</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#19191A;color:#F4EFE9;font-family:'Segoe UI',system-ui,sans-serif}main{max-width:440px;padding:32px;border:1px solid rgba(255,246,235,.1);border-radius:12px;background:#1A1918}h1{margin:0 0 10px;font-size:22px;letter-spacing:-.02em}p{margin:0;font-size:14px;line-height:1.6;color:#B8AFA6}</style></head><body><main><h1>Signed in with Microsoft</h1><p>You can close this tab and return to Brisk Launcher.</p></main></body></html>";

const CALLBACK_DENIED_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Brisk Launcher</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#19191A;color:#F4EFE9;font-family:'Segoe UI',system-ui,sans-serif}main{max-width:440px;padding:32px;border:1px solid rgba(255,246,235,.1);border-radius:12px;background:#1A1918}h1{margin:0 0 10px;font-size:22px;letter-spacing:-.02em}p{margin:0;font-size:14px;line-height:1.6;color:#B8AFA6}</style></head><body><main><h1>Sign-in was cancelled</h1><p>Brisk Launcher did not receive permission to sign you in. You can close this tab and try again from the Account tab.</p></main></body></html>";

const CALLBACK_FAIL_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Brisk Launcher</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#19191A;color:#F4EFE9;font-family:'Segoe UI',system-ui,sans-serif}main{max-width:440px;padding:32px;border:1px solid rgba(255,246,235,.1);border-radius:12px;background:#1A1918}h1{margin:0 0 10px;font-size:22px;letter-spacing:-.02em}p{margin:0;font-size:14px;line-height:1.6;color:#B8AFA6}</style></head><body><main><h1>Brisk Launcher sign-in</h1><p>This sign-in page is not valid. Return to Brisk Launcher and start sign-in again.</p></main></body></html>";

/* -------------------------------------------------------------------------- */
/*  Microsoft identity token endpoint                                         */
/* -------------------------------------------------------------------------- */

pub fn http_client() -> Result<Client, AuthError> {
    Client::builder()
        .user_agent(format!("BriskLauncher/{APP_VERSION}"))
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| AuthError::Internal("Could not initialize the network client."))
}

/// Tokens returned by the Microsoft token endpoint. Zeroized on drop.
#[derive(Debug)]
pub struct MsTokens {
    pub access_token: Zeroizing<String>,
    pub refresh_token: Option<Zeroizing<String>>,
    pub expires_in: u64,
}

#[derive(Deserialize, Default)]
struct RawTokenResponse {
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    error: Option<String>,
}

const MS_UNREACHABLE: &str =
    "Could not reach Microsoft sign-in. Check your internet connection and try again.";

fn parse_token_response(raw: RawTokenResponse, success: bool) -> Result<MsTokens, AuthError> {
    if success {
        if let Some(access_token) = raw.access_token {
            return Ok(MsTokens {
                access_token: Zeroizing::new(access_token),
                refresh_token: raw.refresh_token.map(Zeroizing::new),
                expires_in: raw.expires_in.unwrap_or(3600),
            });
        }
    }
    match raw.error.as_deref() {
        Some("invalid_grant")
        | Some("interaction_required")
        | Some("consent_required")
        | Some("login_required") => Err(AuthError::InvalidGrant),
        Some("access_denied") => Err(AuthError::Cancelled),
        _ => Err(AuthError::Protocol(
            "Microsoft rejected the sign-in request. Please try again.",
        )),
    }
}

async fn read_token_response(response: reqwest::Response) -> Result<MsTokens, AuthError> {
    let success = response.status().is_success();
    let raw: RawTokenResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Microsoft returned an unexpected sign-in response. Please try again.")
    })?;
    parse_token_response(raw, success)
}

/// Exchange the one-time authorization code using the PKCE verifier.
pub async fn exchange_authorization_code(
    client: &Client,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<MsTokens, AuthError> {
    let response = client
        .post(MS_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Network(MS_UNREACHABLE))?;
    read_token_response(response).await
}

/// Silently refresh Microsoft tokens. The token endpoint may rotate and
/// return a new refresh token; callers must re-store it.
pub async fn refresh_ms_tokens(
    client: &Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<MsTokens, AuthError> {
    let response = client
        .post(MS_TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", MS_OAUTH_SCOPES),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Network(MS_UNREACHABLE))?;
    read_token_response(response).await
}

/* -------------------------------------------------------------------------- */
/*  Device-code fallback                                                      */
/* -------------------------------------------------------------------------- */

/// Non-sensitive prompt shown in the UI when the device-code flow is used.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodePrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
}

pub struct DeviceCodeFlow {
    pub device_code: Zeroizing<String>,
    pub prompt: DeviceCodePrompt,
    pub interval_secs: u64,
    pub expires_in_secs: u64,
}

#[derive(Deserialize)]
struct RawDeviceCodeResponse {
    #[serde(default)]
    device_code: Option<String>,
    #[serde(default)]
    user_code: Option<String>,
    #[serde(default)]
    verification_uri: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    interval: Option<u64>,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Start the device-code fallback when no system browser can be opened.
pub async fn begin_device_code(
    client: &Client,
    client_id: &str,
) -> Result<DeviceCodeFlow, AuthError> {
    let response = client
        .post(MS_DEVICE_CODE_URL)
        .form(&[
            ("client_id", client_id),
            ("scope", MS_OAUTH_SCOPES),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Network(MS_UNREACHABLE))?;
    if !response.status().is_success() {
        return Err(AuthError::Protocol(
            "Microsoft could not start the device sign-in flow. Please try again.",
        ));
    }
    let raw: RawDeviceCodeResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Microsoft returned an unexpected device sign-in response.")
    })?;
    let device_code = raw.device_code.ok_or(AuthError::Protocol(
        "Microsoft did not return a device code. Please try again.",
    ))?;
    let user_code = raw.user_code.ok_or(AuthError::Protocol(
        "Microsoft did not return a sign-in code. Please try again.",
    ))?;
    let verification_uri = raw
        .verification_uri
        .filter(|uri| uri.starts_with("https://"))
        .ok_or(AuthError::Protocol(
            "Microsoft did not return a sign-in page. Please try again.",
        ))?;
    let message = raw.message.unwrap_or_else(|| {
        format!("Open {verification_uri} and enter the code {user_code} to sign in.")
    });
    Ok(DeviceCodeFlow {
        device_code: Zeroizing::new(device_code),
        prompt: DeviceCodePrompt {
            user_code,
            verification_uri,
            message,
        },
        interval_secs: raw.interval.unwrap_or(5).clamp(1, 60),
        expires_in_secs: raw.expires_in.unwrap_or(900).max(60),
    })
}

/// Poll the token endpoint until the user finishes (or declines) device sign-in.
pub async fn poll_device_code(
    client: &Client,
    client_id: &str,
    flow: &DeviceCodeFlow,
) -> Result<MsTokens, AuthError> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(flow.expires_in_secs);
    let mut interval = flow.interval_secs.clamp(1, 60);
    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(AuthError::Timeout);
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;
        let response = client
            .post(MS_TOKEN_URL)
            .form(&[
                ("client_id", client_id),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", flow.device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|_| AuthError::Network(MS_UNREACHABLE))?;
        let success = response.status().is_success();
        let raw: RawTokenResponse = response.json().await.map_err(|_| {
            AuthError::Protocol("Microsoft returned an unexpected device sign-in response.")
        })?;
        if success && raw.access_token.is_some() {
            return parse_token_response(raw, true);
        }
        match raw.error.as_deref() {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                interval = (interval + 5).min(60);
                continue;
            }
            Some("expired_token") => return Err(AuthError::Timeout),
            Some("authorization_declined") | Some("bad_verification_code") => {
                return Err(AuthError::Cancelled)
            }
            _ => {
                return Err(AuthError::Protocol(
                    "Microsoft rejected the device sign-in request. Please try again.",
                ))
            }
        }
    }
}

/* -------------------------------------------------------------------------- */
/*  Xbox Live → XSTS → Minecraft services chain                               */
/* -------------------------------------------------------------------------- */

#[derive(Deserialize, Default)]
struct XboxDisplayClaims {
    #[serde(default)]
    xui: Vec<XboxUser>,
}

#[derive(Deserialize, Default)]
struct XboxUser {
    #[serde(default)]
    uhs: String,
}

#[derive(Deserialize, Default)]
struct XboxAuthResponse {
    #[serde(rename = "Token", default)]
    token: String,
    #[serde(rename = "DisplayClaims", default)]
    display_claims: XboxDisplayClaims,
}

#[derive(Deserialize, Default)]
struct XstsErrorBody {
    #[serde(rename = "XErr", default)]
    x_err: Option<u64>,
}

#[derive(Deserialize)]
struct McLoginResponse {
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

#[derive(Deserialize, Default)]
struct EntitlementsResponse {
    #[serde(default)]
    items: Vec<Entitlement>,
}

#[derive(Deserialize, Default)]
struct Entitlement {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct McProfileResponse {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    skins: Vec<McSkin>,
}

#[derive(Deserialize, Default)]
struct McSkin {
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

fn first_uhs(response: &XboxAuthResponse) -> Option<String> {
    response
        .display_claims
        .xui
        .iter()
        .map(|user| user.uhs.trim())
        .find(|uhs| !uhs.is_empty())
        .map(str::to_owned)
}

fn map_xerr(code: Option<u64>) -> AuthError {
    match code {
        Some(2148916233) => AuthError::NoXboxProfile,
        Some(2148916238) => AuthError::ChildAccountNeedsApproval,
        Some(2148916235) => AuthError::CountryUnavailable,
        _ => AuthError::Protocol(
            "Xbox Live could not authorize this account. Sign in again or try another Microsoft account.",
        ),
    }
}

fn owns_minecraft(items: &[Entitlement]) -> bool {
    items
        .iter()
        .any(|item| item.name == "game_minecraft" || item.name == "product_minecraft")
}

fn dash_uuid(id: &str) -> String {
    let lower = id.trim().to_ascii_lowercase();
    if lower.len() == 32 && lower.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        format!(
            "{}-{}-{}-{}-{}",
            &lower[0..8],
            &lower[8..12],
            &lower[12..16],
            &lower[16..20],
            &lower[20..32]
        )
    } else {
        lower
    }
}

fn normalize_skin_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let normalized = if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        trimmed.to_owned()
    };
    if normalized.starts_with("https://") && normalized.len() > "https://".len() {
        Some(normalized)
    } else {
        None
    }
}

async fn xbox_user_auth(
    client: &Client,
    ms_access_token: &str,
) -> Result<Zeroizing<String>, AuthError> {
    let response = client
        .post(XBOX_USER_AUTH_URL)
        .header("Accept", "application/json")
        .header("x-xbl-contract-version", "1")
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|_| AuthError::Network("Could not reach Xbox Live. Check your internet connection and try again."))?;
    if !response.status().is_success() {
        return Err(AuthError::Protocol(
            "Xbox Live rejected the Microsoft sign-in. Please try again.",
        ));
    }
    let parsed: XboxAuthResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Xbox Live returned an unexpected sign-in response. Please try again.")
    })?;
    if parsed.token.trim().is_empty() || first_uhs(&parsed).is_none() {
        return Err(AuthError::Protocol(
            "Xbox Live did not return a usable sign-in token. Please try again.",
        ));
    }
    Ok(Zeroizing::new(parsed.token))
}

async fn xsts_authorize(
    client: &Client,
    xbl_token: &str,
) -> Result<(Zeroizing<String>, String), AuthError> {
    let response = client
        .post(XSTS_AUTHORIZE_URL)
        .header("Accept", "application/json")
        .header("x-xbl-contract-version", "1")
        .json(&serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|_| AuthError::Network("Could not reach Xbox Live. Check your internet connection and try again."))?;
    let status = response.status();
    if !status.is_success() {
        let body: XstsErrorBody = response.json().await.unwrap_or_default();
        return Err(map_xerr(body.x_err));
    }
    let parsed: XboxAuthResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Xbox Live returned an unexpected authorization response. Please try again.")
    })?;
    let Some(uhs) = first_uhs(&parsed) else {
        return Err(AuthError::Protocol(
            "Xbox Live did not return a user hash. Please try again.",
        ));
    };
    if parsed.token.trim().is_empty() {
        return Err(AuthError::Protocol(
            "Xbox Live did not return an authorization token. Please try again.",
        ));
    }
    Ok((Zeroizing::new(parsed.token), uhs))
}

async fn minecraft_login(
    client: &Client,
    uhs: &str,
    xsts_token: &str,
) -> Result<(Zeroizing<String>, u64), AuthError> {
    let identity_token = Zeroizing::new(format!("XBL3.0 x={uhs};{xsts_token}"));
    let response = client
        .post(MC_LOGIN_URL)
        .header("Accept", "application/json")
        .json(&serde_json::json!({ "identityToken": identity_token.as_str() }))
        .send()
        .await
        .map_err(|_| AuthError::Network("Could not reach Minecraft services. Check your internet connection and try again."))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        eprintln!("[brisk] Minecraft login failed: status={}, body={}", status, body);
        return Err(AuthError::Protocol(
            "Minecraft services rejected the Xbox Live sign-in. Please try again.",
        ));
    }
    let parsed: McLoginResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Minecraft services returned an unexpected sign-in response. Please try again.")
    })?;
    let token = parsed.access_token.ok_or(AuthError::Protocol(
        "Minecraft services did not return an access token. Please try again.",
    ))?;
    let expires_in = parsed.expires_in.unwrap_or(86_400).max(60);
    Ok((Zeroizing::new(token), expires_in))
}

async fn check_ownership(client: &Client, mc_access_token: &str) -> Result<bool, AuthError> {
    let response = client
        .get(MC_ENTITLEMENTS_URL)
        .header("Accept", "application/json")
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|_| AuthError::Network("Could not reach Minecraft services. Check your internet connection and try again."))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(false);
    }
    if !response.status().is_success() {
        return Err(AuthError::Protocol(
            "Could not verify Minecraft ownership. Check your connection and try again.",
        ));
    }
    let parsed: EntitlementsResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Minecraft services returned an unexpected ownership response. Please try again.")
    })?;
    Ok(owns_minecraft(&parsed.items))
}

async fn fetch_profile(
    client: &Client,
    mc_access_token: &str,
) -> Result<(String, String, Option<String>), AuthError> {
    let response = client
        .get(MC_PROFILE_URL)
        .header("Accept", "application/json")
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|_| AuthError::Network("Could not reach Minecraft services. Check your internet connection and try again."))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Err(AuthError::NoMinecraftProfile);
    }
    if !response.status().is_success() {
        return Err(AuthError::Protocol(
            "Could not load the Minecraft profile. Check your connection and try again.",
        ));
    }
    let parsed: McProfileResponse = response.json().await.map_err(|_| {
        AuthError::Protocol("Minecraft services returned an unexpected profile response. Please try again.")
    })?;
    let name = parsed.name.trim().to_owned();
    if name.is_empty() || parsed.id.trim().is_empty() {
        return Err(AuthError::NoMinecraftProfile);
    }
    let skin_url = parsed
        .skins
        .iter()
        .find(|skin| skin.state.as_deref() == Some("ACTIVE"))
        .or_else(|| parsed.skins.first())
        .and_then(|skin| skin.url.as_deref())
        .and_then(normalize_skin_url);
    Ok((name, dash_uuid(&parsed.id), skin_url))
}

/* -------------------------------------------------------------------------- */
/*  In-memory session + state                                                 */
/* -------------------------------------------------------------------------- */

/// Authenticated Minecraft session. Tokens stay in memory and zeroize on drop.
struct MinecraftSession {
    /// Held in memory only while a session is active; zeroized on drop.
    #[allow(dead_code)]
    access_token: Zeroizing<String>,
    expires_at_unix: u64,
    username: String,
    uuid: String,
    skin_url: Option<String>,
    ownership_verified: bool,
}

impl MinecraftSession {
    fn is_fresh(&self, now_unix: u64) -> bool {
        self.ownership_verified && now_unix.saturating_add(TOKEN_EXPIRY_SKEW_SECS) < self.expires_at_unix
    }

    fn to_account(&self) -> Account {
        Account {
            signed_in: true,
            username: Some(self.username.clone()),
            uuid: Some(self.uuid.clone()),
            skin_url: self.skin_url.clone(),
            ownership_verified: self.ownership_verified,
        }
    }

    /// Clone the Minecraft access token for client launch injection.
    /// The token is zeroized on drop after use.
    fn access_token(&self) -> Zeroizing<String> {
        self.access_token.clone()
    }

    fn username(&self) -> &str {
        &self.username
    }

    fn uuid(&self) -> &str {
        &self.uuid
    }
}

struct MinecraftIdentity {
    access_token: Zeroizing<String>,
    expires_at_unix: u64,
    username: String,
    uuid: String,
    skin_url: Option<String>,
}

impl MinecraftIdentity {
    fn to_account(&self) -> Account {
        Account {
            signed_in: true,
            username: Some(self.username.clone()),
            uuid: Some(self.uuid.clone()),
            skin_url: self.skin_url.clone(),
            ownership_verified: true,
        }
    }

    fn into_session(self) -> MinecraftSession {
        MinecraftSession {
            access_token: self.access_token,
            expires_at_unix: self.expires_at_unix,
            username: self.username,
            uuid: self.uuid,
            skin_url: self.skin_url,
            ownership_verified: true,
        }
    }
}

async fn authenticate_minecraft(
    client: &Client,
    ms_access_token: &str,
) -> Result<MinecraftIdentity, AuthError> {
    let xbl_token = xbox_user_auth(client, ms_access_token).await?;
    let (xsts_token, uhs) = xsts_authorize(client, &xbl_token).await?;
    let (mc_token, expires_in) = minecraft_login(client, &uhs, &xsts_token).await?;
    if !check_ownership(client, &mc_token).await? {
        return Err(AuthError::NotOwned);
    }
    let (username, uuid, skin_url) = fetch_profile(client, &mc_token).await?;
    Ok(MinecraftIdentity {
        access_token: mc_token,
        expires_at_unix: now_unix().saturating_add(expires_in),
        username,
        uuid,
        skin_url,
    })
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Managed authentication state for the Tauri app.
pub struct AuthState {
    session: Mutex<Option<MinecraftSession>>,
    store: Arc<dyn RefreshTokenStore>,
    gate: tokio::sync::Mutex<()>,
}

impl Default for AuthState {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthState {
    pub fn new() -> Self {
        Self::with_store(Arc::new(KeyringStore))
    }

    pub fn with_store(store: Arc<dyn RefreshTokenStore>) -> Self {
        Self {
            session: Mutex::new(None),
            store,
            gate: tokio::sync::Mutex::new(()),
        }
    }

    fn clear_session(&self) {
        let mut guard = self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }
}

/// Non-sensitive snapshot of the current account.
pub fn current_account(state: &AuthState) -> Account {
    let guard = state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .as_ref()
        .map(MinecraftSession::to_account)
        .unwrap_or_else(Account::signed_out)
}

/// Get the Minecraft access token, username, and UUID for client launch.
/// Returns None if not signed in.
pub fn minecraft_session_info(state: &AuthState) -> Option<(Zeroizing<String>, String, String)> {
    let guard = state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.as_ref().map(|session| {
        (
            session.access_token(),
            session.username().to_string(),
            session.uuid().to_string(),
        )
    })
}

/// Finish sign-in after the Microsoft token endpoint returned tokens.
/// Nothing is persisted until the Xbox Live → XSTS → Minecraft chain and the
/// ownership check have all succeeded.
pub async fn complete_sign_in(state: &AuthState, tokens: MsTokens) -> Result<Account, AuthError> {
    let _gate = state.gate.lock().await;
    let MsTokens {
        access_token,
        refresh_token,
        ..
    } = tokens;
    let Some(refresh_token) = refresh_token else {
        return Err(AuthError::Protocol(
            "Microsoft did not return a refresh token. Please try again.",
        ));
    };
    let client = http_client()?;
    let identity = authenticate_minecraft(&client, &access_token).await?;
    state.store.save(&refresh_token)?;
    let account = identity.to_account();
    let mut guard = state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(identity.into_session());
    Ok(account)
}

async fn refresh_with_token(
    state: &AuthState,
    client: &Client,
    client_id: &str,
    refresh_token: Zeroizing<String>,
) -> Result<Account, AuthError> {
    let tokens = match refresh_ms_tokens(client, client_id, &refresh_token).await {
        Ok(tokens) => tokens,
        Err(AuthError::InvalidGrant) => {
            let _ = state.store.clear();
            state.clear_session();
            return Ok(Account::signed_out());
        }
        Err(err) => return Err(err),
    };
    let MsTokens {
        access_token,
        refresh_token: rotated,
        ..
    } = tokens;
    let next_refresh = match rotated {
        Some(rotated) => {
            state.store.save(&rotated)?;
            rotated
        }
        None => {
            state.store.save(&refresh_token)?;
            refresh_token
        }
    };
    drop(next_refresh);

    let identity = authenticate_minecraft(client, &access_token).await?;
    let account = identity.to_account();
    let mut guard = state
        .session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(identity.into_session());
    Ok(account)
}

/// Return the current account, silently restoring from Windows Credential
/// Manager (and refreshing the Minecraft session) when needed.
pub async fn get_account(state: &AuthState) -> Result<Account, AuthError> {
    let now = now_unix();
    {
        let guard = state
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(session) = guard.as_ref() {
            if session.is_fresh(now) {
                return Ok(session.to_account());
            }
        }
    }

    let Some(refresh_token) = state.store.load()? else {
        state.clear_session();
        return Ok(Account::signed_out());
    };
    let client_id = microsoft_client_id()?;
    let _gate = state.gate.lock().await;
    let now = now_unix();
    {
        let guard = state
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(session) = guard.as_ref() {
            if session.is_fresh(now) {
                return Ok(session.to_account());
            }
        }
    }
    let client = http_client()?;
    refresh_with_token(state, &client, client_id, refresh_token).await
}

/// Forget the in-memory session and delete the refresh token from Windows
/// Credential Manager.
pub fn sign_out(state: &AuthState) -> Result<Account, AuthError> {
    state.clear_session();
    state.store.clear()?;
    Ok(Account::signed_out())
}

/* -------------------------------------------------------------------------- */
/*  Launch policy helpers: online-mode=true + log redaction                   */
/* -------------------------------------------------------------------------- */

/// Force `online-mode=true` in `server.properties` contents (SPEC §0.3, §5.3).
/// Every existing `online-mode` line is replaced; a missing line is appended.
pub fn enforce_online_mode(contents: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut wrote = false;
    for line in contents.lines() {
        let trimmed = line.trim_start();
        let is_online_mode = trimmed
            .split_once('=')
            .map(|(key, _)| key.trim() == "online-mode")
            .unwrap_or(false);
        if is_online_mode {
            if !wrote {
                out.push("online-mode=true".to_owned());
                wrote = true;
            }
            continue;
        }
        out.push(line.to_owned());
    }
    if !wrote {
        out.push("online-mode=true".to_owned());
    }
    let mut result = out.join("\n");
    result.push('\n');
    result
}

/// Read `server.properties` (if present), force `online-mode=true`, and write
/// it back atomically enough for a single-file config. Call before every boot.
pub fn write_online_mode(path: &Path) -> Result<(), AuthError> {
    let existing = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return Err(AuthError::File("Could not read server.properties.")),
    };
    let enforced = enforce_online_mode(&existing);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|_| AuthError::File("Could not create the server directory."))?;
        }
    }
    std::fs::write(path, enforced)
        .map_err(|_| AuthError::File("Could not write server.properties."))
}

/// Strip secrets from text that may be surfaced in the Live Console or logs.
///
/// Removes every explicitly supplied secret, the value after `--accessToken`
/// (both `--accessToken <value>` and `--accessToken=<value>`), and JWT-shaped
/// tokens (`eyJ...` with three dot-separated segments).
pub fn redact_log(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_owned();
    for secret in secrets {
        if secret.len() >= 4 && out.contains(secret) {
            out = out.replace(secret, REDACTED);
        }
    }
    let out = redact_flag_values(&out, "--accessToken");
    redact_jwts(&out)
}

fn redact_flag_values(input: &str, flag: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(position) = rest.find(flag) {
        out.push_str(&rest[..position]);
        out.push_str(flag);
        let after = &rest[position + flag.len()..];
        let bytes = after.as_bytes();
        let mut cursor = 0usize;
        if cursor < bytes.len() && bytes[cursor] == b'=' {
            out.push('=');
            cursor += 1;
        } else if cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            out.push(' ');
            while cursor < bytes.len()
                && bytes[cursor].is_ascii_whitespace()
                && bytes[cursor] != b'\n'
                && bytes[cursor] != b'\r'
            {
                cursor += 1;
            }
        } else {
            rest = after;
            continue;
        }
        let value_start = cursor;
        while cursor < bytes.len()
            && !bytes[cursor].is_ascii_whitespace()
            && bytes[cursor] != b'"'
            && bytes[cursor] != b'\''
        {
            cursor += 1;
        }
        if cursor > value_start {
            out.push_str(REDACTED);
        }
        rest = &after[cursor..];
    }
    out.push_str(rest);
    out
}

fn redact_jwts(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"eyJ") {
            let mut cursor = index;
            let mut dots = 0usize;
            while cursor < bytes.len() {
                let byte = bytes[cursor];
                if byte == b'.' {
                    dots += 1;
                    cursor += 1;
                } else if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' {
                    cursor += 1;
                } else {
                    break;
                }
            }
            if dots >= 2 && cursor - index >= 40 {
                out.push_str(REDACTED);
                index = cursor;
                continue;
            }
        }
        let Some(ch) = input[index..].chars().next() else {
            break;
        };
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

/* -------------------------------------------------------------------------- */
/*  Tests                                                                     */
/* -------------------------------------------------------------------------- */

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemoryStore {
        token: Mutex<Option<String>>,
    }

    impl RefreshTokenStore for MemoryStore {
        fn load(&self) -> Result<Option<Zeroizing<String>>, AuthError> {
            let guard = self.token.lock().unwrap();
            Ok(guard.clone().map(Zeroizing::new))
        }

        fn save(&self, token: &str) -> Result<(), AuthError> {
            *self.token.lock().unwrap() = Some(token.to_owned());
            Ok(())
        }

        fn clear(&self) -> Result<(), AuthError> {
            *self.token.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn pkce_matches_rfc7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            challenge_for(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let pair = PkcePair::generate();
        assert!(pair.verifier.len() >= 43);
        assert_eq!(pair.challenge, challenge_for(&pair.verifier));
        assert_ne!(pair.verifier.as_str(), PkcePair::generate().verifier.as_str());
    }

    #[test]
    fn authorize_url_uses_consumers_pkce_and_required_scopes() {
        let url = build_authorize_url(
            "11111111-2222-3333-4444-555555555555",
            "http://127.0.0.1:4567/callback",
            "state-value",
            "challenge-value",
        )
        .unwrap();
        assert!(url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?"));
        let parsed = url::Url::parse(&url).unwrap();
        let pairs: std::collections::HashMap<String, String> = parsed
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        assert_eq!(pairs.get("response_type").map(String::as_str), Some("code"));
        assert_eq!(pairs.get("code_challenge_method").map(String::as_str), Some("S256"));
        assert_eq!(pairs.get("state").map(String::as_str), Some("state-value"));
        assert_eq!(pairs.get("code_challenge").map(String::as_str), Some("challenge-value"));
        assert_eq!(pairs.get("redirect_uri").map(String::as_str), Some("http://127.0.0.1:4567/callback"));
        assert_eq!(
            pairs.get("scope").map(String::as_str),
            Some("XboxLive.signin offline_access")
        );
        assert!(!url.contains("client_secret"));
    }

    #[test]
    fn state_comparison_is_exact() {
        assert!(constant_time_eq(b"abc123", b"abc123"));
        assert!(!constant_time_eq(b"abc123", b"abc124"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn client_id_validation_accepts_real_guid_and_rejects_placeholder() {
        assert!(valid_client_id("11111111-2222-3333-4444-555555555555"));
        assert!(valid_client_id("40799f6b-9ca8-460b-8dbe-a32bc882b8a2"));
        assert!(!valid_client_id("REPLACE_WITH_BRISK_ENTRA_CLIENT_ID"));
        assert!(!valid_client_id("not-a-guid"));
        assert!(!valid_client_id("11111111-2222-3333-4444-55555555555g"));
        // Brisk Launcher's registered Entra client ID is now configured.
        assert_eq!(microsoft_client_id(), Ok("40799f6b-9ca8-460b-8dbe-a32bc882b8a2"));
        assert_eq!(AuthError::NotConfigured.to_string(), "Microsoft sign-in is not configured yet. Set MS_CLIENT_ID in src-tauri/src/constants.rs to the Brisk Launcher Entra application (client) ID.");
    }

    #[test]
    fn xerr_codes_map_to_friendly_errors() {
        assert_eq!(map_xerr(Some(2148916233)), AuthError::NoXboxProfile);
        assert_eq!(map_xerr(Some(2148916238)), AuthError::ChildAccountNeedsApproval);
        assert_eq!(map_xerr(Some(2148916235)), AuthError::CountryUnavailable);
        assert!(matches!(map_xerr(Some(1)), AuthError::Protocol(_)));
        assert!(matches!(map_xerr(None), AuthError::Protocol(_)));
    }

    #[test]
    fn ownership_requires_a_minecraft_entitlement() {
        let items = |names: &[&str]| -> Vec<Entitlement> {
            names
                .iter()
                .map(|name| Entitlement {
                    name: (*name).to_owned(),
                })
                .collect()
        };
        assert!(owns_minecraft(&items(&["product_minecraft", "game_minecraft"])));
        assert!(owns_minecraft(&items(&["game_minecraft"])));
        assert!(owns_minecraft(&items(&["product_minecraft"])));
        assert!(!owns_minecraft(&items(&["other_entitlement"])));
        assert!(!owns_minecraft(&items(&[])));
    }

    #[test]
    fn uuid_is_dashed_and_skin_url_is_https() {
        assert_eq!(
            dash_uuid("069a79f444e94726a5befca90e38aaf5"),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert_eq!(
            normalize_skin_url("http://textures.minecraft.net/texture/abc").as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
        assert_eq!(normalize_skin_url("http://example.com/skin.png").as_deref(), Some("https://example.com/skin.png"));
        assert_eq!(normalize_skin_url("javascript:alert(1)"), None);
        assert_eq!(normalize_skin_url(""), None);
    }

    #[test]
    fn online_mode_is_always_written_true() {
        let replaced = enforce_online_mode("online-mode=false\nmotd=Hello\nmax-players=10\n");
        assert!(replaced.lines().any(|line| line == "online-mode=true"));
        assert!(!replaced.contains("online-mode=false"));
        assert!(replaced.contains("motd=Hello"));
        assert!(replaced.contains("max-players=10"));

        let appended = enforce_online_mode("motd=Hello\n");
        assert_eq!(appended.matches("online-mode=true").count(), 1);
        assert!(appended.ends_with('\n'));

        let empty = enforce_online_mode("");
        assert_eq!(empty, "online-mode=true\n");

        let duplicates = enforce_online_mode("online-mode=false\nonline-mode=false\n");
        assert_eq!(duplicates.matches("online-mode=true").count(), 1);
        assert!(!duplicates.contains("online-mode=false"));
    }

    #[test]
    fn write_online_mode_file_enforces_true_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server").join("server.properties");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "online-mode=false\nlevel-name=world\n").unwrap();

        write_online_mode(&path).unwrap();

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.lines().any(|line| line == "online-mode=true"));
        assert!(!saved.contains("online-mode=false"));
        assert!(saved.contains("level-name=world"));
    }

    #[test]
    fn log_redaction_strips_access_token_flags_jwts_and_known_secrets() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXRlc3QifQ.c2lnbmF0dXJlLWZha2U";
        let line = format!("java --accessToken {jwt} --username Steve --uuid 1234");
        let redacted = redact_log(&line, &[]);
        assert!(!redacted.contains("eyJhbGci"));
        assert!(!redacted.contains("c2lnbmF0dXJl"));
        assert!(redacted.contains("--accessToken [redacted]"));
        assert!(redacted.contains("--username Steve"));
        assert!(redacted.contains("--uuid 1234"));

        let equals_form = format!("--accessToken={jwt} --version 1.21.4");
        let redacted_equals = redact_log(&equals_form, &[]);
        assert!(redacted_equals.contains("--accessToken=[redacted]"));
        assert!(!redacted_equals.contains("eyJhbGci"));
        assert!(redacted_equals.contains("--version 1.21.4"));

        let secret = "fake-refresh-token-value-1234567890";
        let line2 = format!("refresh={secret} ms_access={jwt}");
        let redacted2 = redact_log(&line2, &[secret]);
        assert!(!redacted2.contains(secret));
        assert!(!redacted2.contains(jwt));
        assert!(redacted2.contains("[redacted]"));
    }

    #[test]
    fn sign_out_clears_the_saved_refresh_token() {
        let store = Arc::new(MemoryStore::default());
        store.save("fake-refresh-token").unwrap();
        let state = AuthState::with_store(store.clone());
        let account = sign_out(&state).unwrap();
        assert_eq!(account, Account::signed_out());
        assert!(store.load().unwrap().is_none());
        assert_eq!(current_account(&state), Account::signed_out());
    }

    /// Compliance: `enforce_online_mode` must NEVER emit `online-mode=false`,
    /// even with adversarial input (case variants, duplicates, junk values).
    #[test]
    fn online_mode_never_emits_false_under_any_input() {
        let cases = [
            "online-mode=false\n",
            "ONLINE-MODE=FALSE\n",
            "Online-Mode=False\n",
            "online-mode=0\n",
            "online-mode=off\n",
            "online-mode=   \n",
            "online-mode=false # comment\n",
            "  online-mode=false  \n",
            "online-mode=true\nonline-mode=false\n",
            "",
            "motd=Hello\n",
        ];
        for input in cases {
            let out = enforce_online_mode(input);
            // Exactly one online-mode line, always true.
            assert_eq!(
                out.lines().filter(|l| l.trim_start().starts_with("online-mode=")).count(),
                1,
                "input {:?} produced: {out:?}",
                input
            );
            assert!(
                out.lines().any(|l| l.trim() == "online-mode=true"),
                "input {:?} produced: {out:?}",
                input
            );
            assert!(
                !out.contains("online-mode=false") && !out.contains("online-mode=FALSE"),
                "input {:?} produced: {out:?}",
                input
            );
        }
    }

    /// Compliance (SPEC §7, item A5): no source file in the crate may contain
    /// a cracked-account / offline-mode code path. Scans every `.rs` file under
    /// `src-tauri/src/` except this test file itself for forbidden patterns.
    #[test]
    fn no_cracked_account_or_offline_mode_paths_in_source() {
        let src_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let this_file = std::path::Path::new(file!());

        let forbidden = [
            ("online-mode=false", "offline mode server property"),
            ("token: \"0\"", "deterministic offline token"),
            ("cracked", "cracked account reference"),
            ("tlauncher", "third-party cracked launcher reference"),
            ("sklauncher", "third-party cracked launcher reference"),
        ];

        let mut violations: Vec<(std::path::PathBuf, String, String)> = Vec::new();

        // Canonicalize this test file's path so we can exclude it regardless of
        // how `file!()` formats it (relative vs absolute).
        let this_file_canon = std::fs::canonicalize(this_file).ok();

        for entry in walkdir::WalkDir::new(&src_root)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map(|ext| ext == "rs").unwrap_or(false))
        {
            let path = entry.path();
            let path_canon = std::fs::canonicalize(path).ok();
            if path_canon == this_file_canon {
                continue; // this test file contains the forbidden strings as test data
            }
            let Ok(contents) = std::fs::read_to_string(path) else {
                continue;
            };
            for (pattern, description) in &forbidden {
                if contents.contains(pattern) {
                    violations.push((path.to_path_buf(), pattern.to_string(), description.to_string()));
                }
            }
        }

        assert!(
            violations.is_empty(),
            "Forbidden cracked-account / offline-mode patterns found in source:\n{:?}",
            violations
        );
    }
}
