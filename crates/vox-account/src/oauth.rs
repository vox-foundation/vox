//! Direct OAuth providers (Google PKCE, GitHub PKCE + Device Flow) via system browser
//! and RFC 8252 loopback HTTP listeners. Never uses embedded webviews.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use chrono::Utc;
use reqwest::header::{ACCEPT, AUTHORIZATION};
use serde::Deserialize;
use vox_oauth_pkce::{LoopbackListener, PkcePair, generate_pkce, generate_state};
use vox_secrets::SecretId;

use crate::error::AccountError;
use crate::model::{AuthProviderDescriptor, AuthProviderKind, SessionTokens};
use crate::provider::{LocalOfflineProvider, VoxAuthProvider};

pub const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const GOOGLE_USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
pub const GOOGLE_REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

pub const GITHUB_AUTH_URL: &str = "https://github.com/login/oauth/authorize";
pub const GITHUB_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
pub const GITHUB_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
pub const GITHUB_USERINFO_URL: &str = "https://api.github.com/user";

/// Identity and token material produced by completing a direct OAuth sign-in flow.
#[derive(Debug, Clone)]
pub struct OAuthSignInOutcome {
    pub provider: AuthProviderKind,
    pub provider_subject: String,
    pub display_name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub tokens: SessionTokens,
}

/// Device authorization prompt displayed to the operator for browserless GitHub login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCodePrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: Option<String>,
    pub expires_in: u64,
    pub interval_secs: u64,
}

#[derive(Debug, Clone)]
pub struct GoogleOAuthConfig {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: String,
    pub revoke_url: String,
}

impl GoogleOAuthConfig {
    #[must_use]
    pub fn with_endpoints(
        client_id: impl Into<String>,
        client_secret: Option<String>,
        auth_url: impl Into<String>,
        token_url: impl Into<String>,
        userinfo_url: impl Into<String>,
        revoke_url: impl Into<String>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret,
            auth_url: auth_url.into(),
            token_url: token_url.into(),
            userinfo_url: userinfo_url.into(),
            revoke_url: revoke_url.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GoogleOAuthProvider {
    config: Option<GoogleOAuthConfig>,
}

impl GoogleOAuthProvider {
    #[must_use]
    pub fn from_clavis_with<F>(mut resolve: F) -> Self
    where
        F: FnMut(SecretId) -> Option<String>,
    {
        let config = normalize_secret(resolve(SecretId::VoxGoogleClientId)).map(|id| {
            let client_secret = normalize_secret(resolve(SecretId::VoxGoogleClientSecret));
            GoogleOAuthConfig {
                client_id: id,
                client_secret,
                auth_url: GOOGLE_AUTH_URL.to_string(),
                token_url: GOOGLE_TOKEN_URL.to_string(),
                userinfo_url: GOOGLE_USERINFO_URL.to_string(),
                revoke_url: GOOGLE_REVOKE_URL.to_string(),
            }
        });
        Self { config }
    }

    #[must_use]
    pub fn from_clavis() -> Self {
        Self::from_clavis_with(resolve_non_empty)
    }

    #[must_use]
    pub fn with_config(config: GoogleOAuthConfig) -> Self {
        Self {
            config: Some(config),
        }
    }

    fn require_config(&self) -> Result<&GoogleOAuthConfig, AccountError> {
        self.config
            .as_ref()
            .ok_or(AccountError::ProviderNotConfigured {
                provider: "google",
                hint: "Set VOX_GOOGLE_CLIENT_ID (or store it via Clavis) to enable Google sign-in.",
            })
    }

    /// Execute Google OAuth 2.0 Authorization Code + PKCE flow via system browser and loopback listener.
    pub async fn sign_in_loopback<F>(
        &self,
        open_url: F,
        timeout: Duration,
    ) -> Result<OAuthSignInOutcome, AccountError>
    where
        F: FnOnce(&str) -> Result<(), AccountError>,
    {
        let cfg = self.require_config()?;
        let (code, redirect_uri, pkce) = run_pkce_loopback_authorize(
            &cfg.auth_url,
            &cfg.client_id,
            "openid email profile",
            &[("access_type", "offline"), ("prompt", "consent")],
            open_url,
            timeout,
        )
        .await?;

        let mut form = HashMap::from([
            ("grant_type", "authorization_code".to_string()),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", cfg.client_id.clone()),
            ("code_verifier", pkce.verifier.clone()),
        ]);
        if let Some(ref secret) = cfg.client_secret {
            form.insert("client_secret", secret.clone());
        }

        let token_resp: OAuthTokenResponse =
            post_form_json(&vox_http_client::client(), &cfg.token_url, &form, None).await?;
        let user: GoogleUserInfo = fetch_bearer_json(
            &vox_http_client::client(),
            &cfg.userinfo_url,
            &token_resp.access_token,
        )
        .await?;

        let verified_email = if user.email_verified == Some(false) {
            None
        } else {
            user.email.filter(|e| !e.trim().is_empty())
        };
        let display_name = user
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| verified_email.clone())
            .unwrap_or_else(|| "Google Operator".to_string());
        let handle = verified_email
            .as_deref()
            .and_then(|e| e.split('@').next())
            .map(sanitize_handle)
            .filter(|s| !s.is_empty());

        Ok(OAuthSignInOutcome {
            provider: AuthProviderKind::Google,
            provider_subject: user.sub,
            display_name,
            email: verified_email,
            handle,
            avatar_url: user.picture,
            tokens: token_resp.into_session_tokens(&["openid", "email", "profile"]),
        })
    }

    pub async fn refresh_session(
        &self,
        account_id: &str,
        refresh_token: &str,
    ) -> Result<SessionTokens, AccountError> {
        let cfg = self.require_config()?;
        let mut form = HashMap::from([
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", refresh_token.to_string()),
            ("client_id", cfg.client_id.clone()),
        ]);
        if let Some(ref secret) = cfg.client_secret {
            form.insert("client_secret", secret.clone());
        }
        let resp: OAuthTokenResponse = post_form_json(
            &vox_http_client::client(),
            &cfg.token_url,
            &form,
            Some(account_id),
        )
        .await?;
        Ok(resp.into_session_tokens(&["openid", "email", "profile"]))
    }

    pub async fn revoke_token(&self, token: &str) -> Result<(), AccountError> {
        let cfg = self.require_config()?;
        let client = vox_http_client::client();
        let resp = client
            .post(&cfg.revoke_url)
            .form(&[("token", token)])
            .send()
            .await
            .map_err(|e| AccountError::OAuth(format!("google revoke request failed: {e}")))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AccountError::OAuth(format!(
                "google revoke failed with {status}: {body}"
            )));
        }
        Ok(())
    }
}

impl VoxAuthProvider for GoogleOAuthProvider {
    fn kind(&self) -> AuthProviderKind {
        AuthProviderKind::Google
    }

    fn display_name(&self) -> &'static str {
        "Google"
    }

    fn is_configured(&self) -> bool {
        self.config.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct GitHubOAuthConfig {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub auth_url: String,
    pub token_url: String,
    pub device_code_url: String,
    pub userinfo_url: String,
}

impl GitHubOAuthConfig {
    #[must_use]
    pub fn with_endpoints(
        client_id: impl Into<String>,
        client_secret: Option<String>,
        auth_url: impl Into<String>,
        token_url: impl Into<String>,
        device_code_url: impl Into<String>,
        userinfo_url: impl Into<String>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret,
            auth_url: auth_url.into(),
            token_url: token_url.into(),
            device_code_url: device_code_url.into(),
            userinfo_url: userinfo_url.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitHubOAuthProvider {
    config: Option<GitHubOAuthConfig>,
}

impl GitHubOAuthProvider {
    #[must_use]
    pub fn from_clavis_with<F>(mut resolve: F) -> Self
    where
        F: FnMut(SecretId) -> Option<String>,
    {
        let config = normalize_secret(resolve(SecretId::VoxGithubClientId)).map(|id| {
            let client_secret = normalize_secret(resolve(SecretId::VoxGithubClientSecret));
            GitHubOAuthConfig {
                client_id: id,
                client_secret,
                auth_url: GITHUB_AUTH_URL.to_string(),
                token_url: GITHUB_TOKEN_URL.to_string(),
                device_code_url: GITHUB_DEVICE_CODE_URL.to_string(),
                userinfo_url: GITHUB_USERINFO_URL.to_string(),
            }
        });
        Self { config }
    }

    #[must_use]
    pub fn from_clavis() -> Self {
        Self::from_clavis_with(resolve_non_empty)
    }

    #[must_use]
    pub fn with_config(config: GitHubOAuthConfig) -> Self {
        Self {
            config: Some(config),
        }
    }

    fn require_config(&self) -> Result<&GitHubOAuthConfig, AccountError> {
        self.config
            .as_ref()
            .ok_or(AccountError::ProviderNotConfigured {
                provider: "github",
                hint: "Set VOX_GITHUB_CLIENT_ID (or store it via Clavis) to enable GitHub sign-in.",
            })
    }

    /// Execute GitHub OAuth Authorization Code + PKCE flow via system browser and loopback listener.
    pub async fn sign_in_loopback<F>(
        &self,
        open_url: F,
        timeout: Duration,
    ) -> Result<OAuthSignInOutcome, AccountError>
    where
        F: FnOnce(&str) -> Result<(), AccountError>,
    {
        let cfg = self.require_config()?;
        let (code, redirect_uri, pkce) = run_pkce_loopback_authorize(
            &cfg.auth_url,
            &cfg.client_id,
            "read:user user:email",
            &[],
            open_url,
            timeout,
        )
        .await?;

        let mut form = HashMap::from([
            ("client_id", cfg.client_id.clone()),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", pkce.verifier.clone()),
        ]);
        if let Some(ref secret) = cfg.client_secret {
            form.insert("client_secret", secret.clone());
        }

        let token_resp: OAuthTokenResponse =
            post_form_json(&vox_http_client::client(), &cfg.token_url, &form, None).await?;
        self.finish_sign_in(cfg, token_resp).await
    }

    /// Browserless GitHub OAuth 2.0 Device Authorization Grant (`--no-browser`).
    pub async fn sign_in_device_flow<F>(
        &self,
        mut on_prompt: F,
        timeout: Duration,
    ) -> Result<OAuthSignInOutcome, AccountError>
    where
        F: FnMut(&DeviceCodePrompt),
    {
        let cfg = self.require_config()?;
        let client = vox_http_client::client();
        let start_resp = client
            .post(&cfg.device_code_url)
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", cfg.client_id.as_str()),
                ("scope", "read:user user:email"),
            ])
            .send()
            .await
            .map_err(|e| AccountError::OAuth(format!("github device/code failed: {e}")))?;

        if !start_resp.status().is_success() {
            let status = start_resp.status();
            let body = start_resp.text().await.unwrap_or_default();
            return Err(AccountError::OAuth(format!(
                "github device/code returned {status}: {body}"
            )));
        }

        let device: DeviceCodeResponse = start_resp
            .json()
            .await
            .map_err(|e| AccountError::OAuth(format!("invalid device/code JSON: {e}")))?;

        let mut interval = Duration::from_secs(device.interval.unwrap_or(5).max(1));
        let prompt = DeviceCodePrompt {
            user_code: device.user_code.clone(),
            verification_uri: device.verification_uri.clone(),
            verification_uri_complete: device.verification_uri_complete.clone(),
            expires_in: device.expires_in,
            interval_secs: interval.as_secs(),
        };
        on_prompt(&prompt);

        let deadline = Instant::now() + timeout.min(Duration::from_secs(device.expires_in.max(10)));
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(AccountError::OAuth(
                    "timed out waiting for GitHub device confirmation".to_string(),
                ));
            }
            tokio::time::sleep(interval.min(remaining)).await;

            let poll_resp = client
                .post(&cfg.token_url)
                .header(ACCEPT, "application/json")
                .form(&[
                    ("client_id", cfg.client_id.as_str()),
                    ("device_code", device.device_code.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device-code"),
                ])
                .send()
                .await
                .map_err(|e| {
                    AccountError::OAuth(format!("github device token poll failed: {e}"))
                })?;

            if poll_resp.status().is_server_error() {
                continue;
            }

            let value: serde_json::Value = poll_resp
                .json()
                .await
                .map_err(|e| AccountError::OAuth(format!("invalid device token JSON: {e}")))?;

            if let Some(err) = value.get("error").and_then(|v| v.as_str()) {
                match err {
                    "authorization_pending" => continue,
                    "slow_down" => {
                        interval += Duration::from_secs(5);
                        continue;
                    }
                    "expired_token" => {
                        return Err(AccountError::OAuth("GitHub device code expired".into()));
                    }
                    "access_denied" => {
                        return Err(AccountError::OAuth(
                            "GitHub sign-in was cancelled by user".into(),
                        ));
                    }
                    other => {
                        let desc = value
                            .get("error_description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(other);
                        return Err(AccountError::OAuth(format!(
                            "GitHub device flow failed: {desc}"
                        )));
                    }
                }
            }

            let token_resp: OAuthTokenResponse = serde_json::from_value(value)
                .map_err(|e| AccountError::OAuth(format!("decode GitHub access token: {e}")))?;
            return self.finish_sign_in(cfg, token_resp).await;
        }
    }

    async fn finish_sign_in(
        &self,
        cfg: &GitHubOAuthConfig,
        token_resp: OAuthTokenResponse,
    ) -> Result<OAuthSignInOutcome, AccountError> {
        let client = vox_http_client::client();
        let user: GitHubUser =
            fetch_bearer_json(&client, &cfg.userinfo_url, &token_resp.access_token).await?;

        let email = match user.email.filter(|e| !e.trim().is_empty()) {
            Some(e) => Some(e),
            None => {
                let emails_url = format!("{}/emails", cfg.userinfo_url.trim_end_matches('/'));
                fetch_bearer_json::<Vec<GitHubUserEmail>>(
                    &client,
                    &emails_url,
                    &token_resp.access_token,
                )
                .await
                .ok()
                .and_then(|emails| {
                    emails
                        .into_iter()
                        .find(|e| e.primary && e.verified && !e.email.trim().is_empty())
                        .map(|e| e.email)
                })
            }
        };

        let display_name = user
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| user.login.clone());
        Ok(OAuthSignInOutcome {
            provider: AuthProviderKind::GitHub,
            provider_subject: user.id.to_string(),
            display_name,
            email,
            handle: Some(sanitize_handle(&user.login)),
            avatar_url: user.avatar_url,
            tokens: token_resp.into_session_tokens(&["read:user", "user:email"]),
        })
    }

    pub async fn refresh_session(
        &self,
        account_id: &str,
        refresh_token: &str,
    ) -> Result<SessionTokens, AccountError> {
        let cfg = self.require_config()?;
        let mut form = HashMap::from([
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", refresh_token.to_string()),
            ("client_id", cfg.client_id.clone()),
        ]);
        if let Some(ref secret) = cfg.client_secret {
            form.insert("client_secret", secret.clone());
        }
        let resp: OAuthTokenResponse = post_form_json(
            &vox_http_client::client(),
            &cfg.token_url,
            &form,
            Some(account_id),
        )
        .await?;
        Ok(resp.into_session_tokens(&["read:user", "user:email"]))
    }

    pub async fn revoke_token(&self, access_token: &str) -> Result<(), AccountError> {
        let cfg = self.require_config()?;
        let Some(secret) = cfg
            .client_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            tracing::info!(
                "GitHub local session cleared; remote app token revocation requires VOX_GITHUB_CLIENT_SECRET"
            );
            return Ok(());
        };

        let trimmed_userinfo = cfg.userinfo_url.trim_end_matches('/');
        let api_base = trimmed_userinfo
            .strip_suffix("/user")
            .unwrap_or(trimmed_userinfo);
        let url = format!("{api_base}/applications/{}/token", cfg.client_id);
        let client = vox_http_client::client();
        #[derive(serde::Serialize)]
        struct GitHubRevokeBody<'a> {
            access_token: &'a str,
        }

        let resp = client
            .delete(&url)
            .basic_auth(&cfg.client_id, Some(secret))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "vox-account")
            .json(&GitHubRevokeBody { access_token })
            .send()
            .await
            .map_err(|e| AccountError::OAuth(format!("github revoke request failed: {e}")))?;

        let status = resp.status();
        if matches!(
            status,
            reqwest::StatusCode::NO_CONTENT
                | reqwest::StatusCode::OK
                | reqwest::StatusCode::NOT_FOUND
        ) {
            return Ok(());
        }

        let body = resp.text().await.unwrap_or_default();
        Err(AccountError::OAuth(format!(
            "github revoke failed with {status}: {body}"
        )))
    }
}

impl VoxAuthProvider for GitHubOAuthProvider {
    fn kind(&self) -> AuthProviderKind {
        AuthProviderKind::GitHub
    }

    fn display_name(&self) -> &'static str {
        "GitHub"
    }

    fn is_configured(&self) -> bool {
        self.config.is_some()
    }
}

/// Enumerate configured and discoverable Vox authentication providers using a custom secret resolver.
///
/// `email_relay` is omitted when `VOX_AUTH_RELAY_URL` is unset so surfaces hide it cleanly.
#[must_use]
pub fn available_auth_providers_with<F>(mut resolve: F) -> Vec<AuthProviderDescriptor>
where
    F: FnMut(SecretId) -> Option<String>,
{
    let local = LocalOfflineProvider;
    let google = GoogleOAuthProvider::from_clavis_with(&mut resolve);
    let github = GitHubOAuthProvider::from_clavis_with(&mut resolve);
    let email = crate::email_relay::EmailRelayProvider::from_clavis_with(&mut resolve);

    let mut providers = vec![
        AuthProviderDescriptor {
            id: local.kind().as_str(),
            display_name: local.display_name(),
            configured: local.is_configured(),
            supports_device_flow: false,
            hint: None,
        },
        AuthProviderDescriptor {
            id: google.kind().as_str(),
            display_name: google.display_name(),
            configured: google.is_configured(),
            supports_device_flow: false,
            hint: (!google.is_configured()).then(|| {
                "Configure VOX_GOOGLE_CLIENT_ID in Clavis to enable browser OAuth.".to_string()
            }),
        },
        AuthProviderDescriptor {
            id: github.kind().as_str(),
            display_name: github.display_name(),
            configured: github.is_configured(),
            supports_device_flow: true,
            hint: (!github.is_configured()).then(|| {
                "Configure VOX_GITHUB_CLIENT_ID in Clavis to enable GitHub sign-in.".to_string()
            }),
        },
    ];
    if email.is_configured() {
        providers.push(AuthProviderDescriptor {
            id: email.kind().as_str(),
            display_name: email.display_name(),
            configured: true,
            supports_device_flow: false,
            hint: None,
        });
    }
    providers
}

/// Enumerate configured and discoverable Vox authentication providers.
///
/// `email_relay` is omitted when `VOX_AUTH_RELAY_URL` is unset so surfaces hide it cleanly.
#[must_use]
pub fn available_auth_providers() -> Vec<AuthProviderDescriptor> {
    available_auth_providers_with(resolve_non_empty)
}

async fn run_pkce_loopback_authorize<F>(
    auth_url: &str,
    client_id: &str,
    scope: &str,
    extra_params: &[(&str, &str)],
    open_url: F,
    timeout: Duration,
) -> Result<(String, String, PkcePair), AccountError>
where
    F: FnOnce(&str) -> Result<(), AccountError>,
{
    let listener = LoopbackListener::bind("/callback")
        .await
        .map_err(|e| AccountError::OAuth(e.to_string()))?;
    let redirect_uri = listener.redirect_uri();
    let pkce = generate_pkce();
    let state = generate_state();

    let mut url = url::Url::parse(auth_url)
        .map_err(|e| AccountError::OAuth(format!("invalid authorize URL '{auth_url}': {e}")))?;
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("client_id", client_id)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", scope)
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state);
        for (k, v) in extra_params {
            qp.append_pair(k, v);
        }
    }

    open_url(url.as_str())?;
    let callback = listener
        .wait_for_callback(&state, timeout)
        .await
        .map_err(|e| AccountError::OAuth(e.to_string()))?;
    Ok((callback.code, redirect_uri, pkce))
}

async fn post_form_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
    form: &HashMap<&str, String>,
    reauth_account_id: Option<&str>,
) -> Result<T, AccountError> {
    let resp = client
        .post(url)
        .header(ACCEPT, "application/json")
        .form(form)
        .send()
        .await
        .map_err(|e| AccountError::OAuth(format!("OAuth token request failed: {e}")))?;

    let status = resp.status();
    let raw = resp
        .text()
        .await
        .map_err(|e| AccountError::OAuth(format!("read token response: {e}")))?;

    if let Ok(err_body) = serde_json::from_str::<OAuthErrorBody>(&raw)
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
                reason: format!("provider returned HTTP {status}"),
            });
        }
        return Err(AccountError::OAuth(format!(
            "OAuth token endpoint returned {status}: {raw}"
        )));
    }

    serde_json::from_str::<T>(&raw)
        .map_err(|e| AccountError::OAuth(format!("decode OAuth token JSON: {e}")))
}

async fn fetch_bearer_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
    access_token: &str,
) -> Result<T, AccountError> {
    let auth_header = vox_http_client::bearer_auth_header(access_token)
        .map_err(|e| AccountError::OAuth(format!("invalid access token header: {e}")))?;
    let resp = client
        .get(url)
        .header(AUTHORIZATION, auth_header)
        .header(ACCEPT, "application/json")
        .send()
        .await
        .map_err(|e| AccountError::OAuth(format!("userinfo request failed: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AccountError::OAuth(format!(
            "userinfo endpoint returned {status}: {body}"
        )));
    }

    resp.json::<T>()
        .await
        .map_err(|e| AccountError::OAuth(format!("decode userinfo JSON: {e}")))
}

/// Validate that an outbound endpoint URL uses `https` or loopback `http` (`127.0.0.1`, `localhost`, `::1`).
pub fn validate_remote_or_loopback_http_url(raw: &str) -> Result<url::Url, AccountError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(AccountError::OAuth(
            "endpoint URL must be non-empty and free of control characters".to_string(),
        ));
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| AccountError::OAuth(format!("invalid endpoint URL '{trimmed}': {e}")))?;
    let host = parsed
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AccountError::OAuth(format!("endpoint URL missing host: '{trimmed}'")))?;
    let allowed = match parsed.scheme() {
        "https" => true,
        "http" => {
            host.eq_ignore_ascii_case("localhost")
                || host == "127.0.0.1"
                || host == "[::1]"
                || host == "::1"
        }
        _ => false,
    };
    if !allowed {
        return Err(AccountError::OAuth(format!(
            "endpoint URL must use https or loopback http: '{trimmed}'"
        )));
    }
    Ok(parsed)
}

pub(crate) fn is_reauth_error_code(code: &str, status: reqwest::StatusCode) -> bool {
    matches!(
        code,
        "invalid_grant" | "bad_refresh_token" | "invalid_token"
    ) || status == reqwest::StatusCode::UNAUTHORIZED
}

pub(crate) fn normalize_secret(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub(crate) fn resolve_non_empty(id: SecretId) -> Option<String> {
    normalize_secret(vox_secrets::resolve_secret(id).expose().map(str::to_string))
}

pub(crate) fn sanitize_handle(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase()
}

#[derive(Debug, Deserialize)]
struct OAuthErrorBody {
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    scope: Option<String>,
}

impl OAuthTokenResponse {
    fn into_session_tokens(self, default_scopes: &[&str]) -> SessionTokens {
        let expires_at_unix = self
            .expires_in
            .map(|secs| Utc::now().timestamp() + secs.max(0));
        let scopes = self
            .scope
            .map(|s| {
                s.split([' ', ','])
                    .filter(|part| !part.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| default_scopes.iter().map(|s| (*s).to_string()).collect());
        SessionTokens {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at_unix,
            scopes,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GoogleUserInfo {
    sub: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: Option<bool>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    picture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUser {
    id: u64,
    login: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUserEmail {
    email: String,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    verified: bool,
}

#[derive(Debug, Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default)]
    verification_uri_complete: Option<String>,
    expires_in: u64,
    #[serde(default)]
    interval: Option<u64>,
}
