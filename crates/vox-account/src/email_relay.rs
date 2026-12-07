//! Email OTP (primary) and loopback-exchange magic-link provider backed by a vox-owned relay contract.

use std::time::Duration;

use chrono::Utc;
use reqwest::header::ACCEPT;
use serde::{Deserialize, Serialize};
use vox_oauth_pkce::{LoopbackListener, generate_state};
use vox_secrets::SecretId;

use crate::error::AccountError;
use crate::model::{AuthProviderKind, SessionTokens};
use crate::oauth::{
    OAuthSignInOutcome, is_reauth_error_code, normalize_secret, resolve_non_empty, sanitize_handle,
    validate_remote_or_loopback_http_url,
};
use crate::provider::VoxAuthProvider;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailRelayConfig {
    pub base_url: String,
}

impl EmailRelayConfig {
    #[must_use]
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let trimmed = base_url.into().trim().trim_end_matches('/').to_string();
        Self { base_url: trimmed }
    }

    #[must_use]
    pub fn from_clavis_with<F>(mut resolve: F) -> Option<Self>
    where
        F: FnMut(SecretId) -> Option<String>,
    {
        normalize_secret(resolve(SecretId::VoxAuthRelayUrl)).map(Self::with_base_url)
    }

    #[must_use]
    pub fn from_clavis() -> Option<Self> {
        Self::from_clavis_with(resolve_non_empty)
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

/// Challenge handle returned after initiating an OTP or magic-link sign-in via the relay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailChallenge {
    pub challenge_id: String,
    pub delivery: String,
    pub expires_in_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_link_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EmailRelayProvider {
    config: Option<EmailRelayConfig>,
}

impl EmailRelayProvider {
    #[must_use]
    pub fn from_clavis_with<F>(resolve: F) -> Self
    where
        F: FnMut(SecretId) -> Option<String>,
    {
        Self {
            config: EmailRelayConfig::from_clavis_with(resolve),
        }
    }

    #[must_use]
    pub fn from_clavis() -> Self {
        Self::from_clavis_with(resolve_non_empty)
    }

    #[must_use]
    pub fn with_config(config: EmailRelayConfig) -> Self {
        Self {
            config: Some(config),
        }
    }

    #[must_use]
    pub fn unconfigured() -> Self {
        Self { config: None }
    }

    fn require_config(&self) -> Result<&EmailRelayConfig, AccountError> {
        self.config
            .as_ref()
            .ok_or(AccountError::ProviderNotConfigured {
                provider: "email_relay",
                hint: "Set VOX_AUTH_RELAY_URL (or configure it via Clavis) to enable email sign-in.",
            })
    }

    /// Start one-time-code delivery to `email`.
    pub async fn start_otp(&self, email: &str) -> Result<EmailChallenge, AccountError> {
        let cfg = self.require_config()?;
        let normalized = normalize_email(email)?;
        let body = StartEmailRequest {
            email: &normalized,
            mode: "otp",
            redirect_uri: None,
            state: None,
        };
        post_json_contract(
            &vox_http_client::client(),
            &cfg.endpoint("/v1/auth/email/start"),
            &body,
            None,
        )
        .await
    }

    /// Exchange a one-time code or magic-link opaque exchange code for a session.
    pub async fn verify_code(
        &self,
        challenge_id: &str,
        code: &str,
    ) -> Result<OAuthSignInOutcome, AccountError> {
        let cfg = self.require_config()?;
        let cid = challenge_id.trim();
        let trimmed_code = code.trim();
        if cid.is_empty() || trimmed_code.is_empty() {
            return Err(AccountError::OAuth(
                "challenge_id and code must not be empty".to_string(),
            ));
        }
        let body = VerifyEmailRequest {
            challenge_id: cid,
            code: trimmed_code,
        };
        let session: RelaySessionResponse = post_json_contract(
            &vox_http_client::client(),
            &cfg.endpoint("/v1/auth/email/verify"),
            &body,
            None,
        )
        .await?;
        Ok(session.into_outcome())
    }

    /// Start magic-link sign-in over a local RFC 8252 `127.0.0.1` loopback listener.
    ///
    /// Tokens never cross URL boundaries; the loopback callback receives only an opaque `code` + `state`.
    pub async fn sign_in_magic_link<F>(
        &self,
        email: &str,
        open_url: F,
        timeout: Duration,
    ) -> Result<OAuthSignInOutcome, AccountError>
    where
        F: FnOnce(&str) -> Result<(), AccountError>,
    {
        let cfg = self.require_config()?;
        let base_parsed = validate_remote_or_loopback_http_url(&cfg.base_url)?;
        let normalized = normalize_email(email)?;
        let listener = LoopbackListener::bind("/callback")
            .await
            .map_err(|e| AccountError::OAuth(e.to_string()))?;
        let redirect_uri = listener.redirect_uri();
        let state = generate_state();

        let body = StartEmailRequest {
            email: &normalized,
            mode: "magic_link",
            redirect_uri: Some(&redirect_uri),
            state: Some(&state),
        };
        let challenge: EmailChallenge = post_json_contract(
            &vox_http_client::client(),
            &cfg.endpoint("/v1/auth/email/start"),
            &body,
            None,
        )
        .await?;

        if let Some(ref url) = challenge.magic_link_url {
            let magic_parsed = validate_remote_or_loopback_http_url(url)?;
            let magic_host = magic_parsed.host_str().unwrap_or_default();
            let base_host = base_parsed.host_str().unwrap_or_default();
            if !magic_host.eq_ignore_ascii_case(base_host) && magic_host != "127.0.0.1" {
                return Err(AccountError::OAuth(format!(
                    "magic_link_url host '{magic_host}' does not match relay host '{base_host}'"
                )));
            }
            open_url(url)?;
        }

        let cb = listener
            .wait_for_callback(&state, timeout)
            .await
            .map_err(|e| AccountError::OAuth(e.to_string()))?;
        self.verify_code(&challenge.challenge_id, &cb.code).await
    }

    pub async fn refresh_session(
        &self,
        account_id: &str,
        refresh_token: &str,
    ) -> Result<SessionTokens, AccountError> {
        let cfg = self.require_config()?;
        let body = RefreshEmailRequest { refresh_token };
        let resp: RelayRefreshResponse = post_json_contract(
            &vox_http_client::client(),
            &cfg.endpoint("/v1/auth/email/refresh"),
            &body,
            Some(account_id),
        )
        .await?;
        Ok(SessionTokens {
            access_token: resp.access_token,
            refresh_token: resp.refresh_token,
            expires_at_unix: resp
                .expires_in
                .map(|secs| Utc::now().timestamp() + secs.max(0)),
            scopes: vec!["email".to_string()],
        })
    }

    pub async fn revoke_token(&self, token: &str) -> Result<(), AccountError> {
        let cfg = self.require_config()?;
        let body = RevokeEmailRequest { token };
        let _resp: RelayRevokeResponse = post_json_contract(
            &vox_http_client::client(),
            &cfg.endpoint("/v1/auth/email/revoke"),
            &body,
            None,
        )
        .await?;
        Ok(())
    }
}

impl VoxAuthProvider for EmailRelayProvider {
    fn kind(&self) -> AuthProviderKind {
        AuthProviderKind::EmailRelay
    }

    fn display_name(&self) -> &'static str {
        "Email"
    }

    fn is_configured(&self) -> bool {
        self.config.is_some()
    }
}

fn normalize_email(raw: &str) -> Result<String, AccountError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(AccountError::OAuth("invalid email address".to_string()));
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return Err(AccountError::OAuth("invalid email address".to_string()));
    }
    Ok(trimmed)
}

async fn post_json_contract<Req: Serialize + ?Sized, Resp: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
    body: &Req,
    reauth_account_id: Option<&str>,
) -> Result<Resp, AccountError> {
    validate_remote_or_loopback_http_url(url)?;
    let resp = client
        .post(url)
        .header(ACCEPT, "application/json")
        .json(body)
        .send()
        .await
        .map_err(|e| AccountError::OAuth(format!("email auth relay request failed: {e}")))?;

    let status = resp.status();
    let raw = resp
        .text()
        .await
        .map_err(|e| AccountError::OAuth(format!("read email auth relay response: {e}")))?;

    if let Ok(err_body) = serde_json::from_str::<RelayErrorBody>(&raw)
        && let Some(code) = err_body.error
    {
        let reason = err_body
            .error_description
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| code.clone());
        if let Some(acc_id) = reauth_account_id
            && is_reauth_error_code(&code, status)
        {
            return Err(AccountError::ReauthRequired {
                account_id: acc_id.to_string(),
                reason,
            });
        }
        return Err(AccountError::OAuth(format!("{code}: {reason}")));
    }

    if !status.is_success() {
        if let Some(acc_id) = reauth_account_id
            && status == reqwest::StatusCode::UNAUTHORIZED
        {
            return Err(AccountError::ReauthRequired {
                account_id: acc_id.to_string(),
                reason: format!("relay returned HTTP {status}"),
            });
        }
        return Err(AccountError::OAuth(format!(
            "email auth relay returned {status}: {raw}"
        )));
    }

    serde_json::from_str::<Resp>(&raw)
        .map_err(|e| AccountError::OAuth(format!("decode email auth relay JSON: {e}")))
}

#[derive(Serialize)]
struct StartEmailRequest<'a> {
    email: &'a str,
    mode: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    redirect_uri: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<&'a str>,
}

#[derive(Serialize)]
struct VerifyEmailRequest<'a> {
    challenge_id: &'a str,
    code: &'a str,
}

#[derive(Serialize)]
struct RefreshEmailRequest<'a> {
    refresh_token: &'a str,
}

#[derive(Serialize)]
struct RevokeEmailRequest<'a> {
    token: &'a str,
}

#[derive(Deserialize)]
struct RelayErrorBody {
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct RelaySessionResponse {
    subject: String,
    email: String,
    #[serde(default)]
    display_name: Option<String>,
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
}

impl RelaySessionResponse {
    fn into_outcome(self) -> OAuthSignInOutcome {
        let local_part = self.email.split('@').next().unwrap_or("operator");
        let display_name = self
            .display_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.email.clone());
        let handle = Some(sanitize_handle(local_part)).filter(|s| !s.is_empty());
        OAuthSignInOutcome {
            provider: AuthProviderKind::EmailRelay,
            provider_subject: self.subject,
            display_name,
            email: Some(self.email),
            handle,
            avatar_url: None,
            tokens: SessionTokens {
                access_token: self.access_token,
                refresh_token: self.refresh_token,
                expires_at_unix: self
                    .expires_in
                    .map(|secs| Utc::now().timestamp() + secs.max(0)),
                scopes: vec!["email".to_string()],
            },
        }
    }
}

#[derive(Deserialize)]
struct RelayRefreshResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
}

#[derive(Deserialize)]
struct RelayRevokeResponse {
    #[allow(dead_code)]
    revoked: bool,
}
