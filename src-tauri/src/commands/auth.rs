//! Tauri command shims for the official Microsoft account system.
//! All policy and token handling lives in `core::auth`; no business logic here.

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::core::auth::{
    self, Account, AuthError, AuthState, DeviceCodeFlow,
};
use crate::AppState;

#[tauri::command]
pub async fn get_account(state: State<'_, AppState>) -> Result<Account, String> {
    auth::get_account(&state.auth)
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn sign_in(app: AppHandle, state: State<'_, AppState>) -> Result<Account, String> {
    run_sign_in(&app, &state.auth)
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn sign_out(state: State<'_, AppState>) -> Result<Account, String> {
    auth::sign_out(&state.auth).map_err(|err| err.to_string())
}

async fn run_sign_in(app: &AppHandle, state: &AuthState) -> Result<Account, AuthError> {
    let client_id = auth::microsoft_client_id()?;
    let pending = auth::begin_sign_in(client_id).await?;

    // Primary flow: Authorization Code + PKCE in the system browser.
    let opened = app
        .opener()
        .open_url(pending.authorize_url.as_str(), None::<&str>)
        .is_ok();
    if !opened {
        // Fallback when no browser can be opened: device-code flow.
        return run_device_code(app, state, client_id).await;
    }

    let code = pending.wait_for_code().await?;
    let client = auth::http_client()?;
    let tokens = auth::exchange_authorization_code(
        &client,
        client_id,
        code.as_str(),
        &pending.redirect_uri,
        &pending.verifier,
    )
    .await?;
    auth::complete_sign_in(state, tokens).await
}

async fn run_device_code(
    app: &AppHandle,
    state: &AuthState,
    client_id: &str,
) -> Result<Account, AuthError> {
    let client = auth::http_client()?;
    let flow: DeviceCodeFlow = auth::begin_device_code(&client, client_id).await?;
    let _ = app.emit("auth://device-code", &flow.prompt);
    let _ = app
        .opener()
        .open_url(flow.prompt.verification_uri.as_str(), None::<&str>);
    let polled = auth::poll_device_code(&client, client_id, &flow).await;
    let _ = app.emit("auth://device-code-cleared", ());
    let tokens = polled?;
    auth::complete_sign_in(state, tokens).await
}
