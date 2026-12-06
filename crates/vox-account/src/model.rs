use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::AccountError;

/// Validated, path-safe Vox account identifier (`acc_<32hex>` or explicit safe token).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(String);

impl AccountId {
    /// Generate a fresh unique account identifier (`acc_<uuid_v4_simple>`).
    #[must_use]
    pub fn new_generated() -> Self {
        Self(format!("acc_{}", uuid::Uuid::new_v4().simple()))
    }

    /// Parse and validate an existing account identifier.
    pub fn parse(raw: &str) -> Result<Self, AccountError> {
        let trimmed = raw.trim();
        if !vox_config::is_valid_account_id(trimmed) {
            return Err(AccountError::InvalidAccountId(raw.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Identity/authentication provider backing an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthProviderKind {
    LocalOffline,
    Google,
    GitHub,
    EmailRelay,
}

impl AuthProviderKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalOffline => "local_offline",
            Self::Google => "google",
            Self::GitHub => "github",
            Self::EmailRelay => "email_relay",
        }
    }
}

impl fmt::Display for AuthProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Public (non-secret) account metadata persisted in `<data_dir>/accounts/index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountRecord {
    pub id: AccountId,
    pub provider: AuthProviderKind,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_subject: Option<String>,
    #[serde(default)]
    pub in_place_db: bool,
    #[serde(default)]
    pub reauth_required: bool,
    #[serde(default)]
    pub telemetry_attribution_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telemetry_subject_id: Option<String>,
    #[serde(default)]
    pub sync_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_endpoint_url: Option<String>,
    pub created_at: String,
    pub last_used_at: String,
}

/// Generate a fresh random pseudonymous per-account telemetry subject ID (`tsub_<32hex>`).
///
/// Uses CSPRNG UUID v4 and is never derived from email, handle, or `provider_subject`.
#[must_use]
pub fn generate_telemetry_subject_id() -> String {
    format!("tsub_{}", uuid::Uuid::new_v4().simple())
}

/// Validate strict format `tsub_<32 lowercase hex chars>`.
#[must_use]
pub fn is_valid_telemetry_subject_id(raw: &str) -> bool {
    raw.len() == 37
        && raw.starts_with("tsub_")
        && raw[5..]
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Runtime credential state of an account returned to CLI/GUI surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    LocalOffline,
    Active,
    NeedsReauth,
    SignedOut,
}

impl SessionStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalOffline => "local_offline",
            Self::Active => "active",
            Self::NeedsReauth => "needs_reauth",
            Self::SignedOut => "signed_out",
        }
    }
}

/// Configuration status of an authentication provider surfaced to pickers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthProviderDescriptor {
    pub id: &'static str,
    pub display_name: &'static str,
    pub configured: bool,
    pub supports_device_flow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// On-disk registry persisted at `<data_dir>/accounts/index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountIndex {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_account: Option<String>,
    #[serde(default)]
    pub accounts: Vec<AccountRecord>,
}

impl Default for AccountIndex {
    fn default() -> Self {
        Self {
            version: 1,
            active_account: None,
            accounts: Vec::new(),
        }
    }
}

/// Parameters for creating a new account entry in [`crate::AccountManager`].
#[derive(Debug, Clone)]
pub struct NewAccountParams {
    pub provider: AuthProviderKind,
    pub display_name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub provider_subject: Option<String>,
}

/// OAuth/session credentials stored strictly in the OS keychain (never in `index.toml` or plain files).
///
/// `Debug` redacts `access_token` and `refresh_token` so secrets never leak to logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTokens {
    pub access_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_unix: Option<i64>,
    #[serde(default)]
    pub scopes: Vec<String>,
}

impl fmt::Debug for SessionTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionTokens")
            .field("access_token", &"[redacted]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[redacted]"),
            )
            .field("expires_at_unix", &self.expires_at_unix)
            .field("scopes", &self.scopes)
            .finish()
    }
}
