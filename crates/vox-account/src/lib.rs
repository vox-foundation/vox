//! Multi-account registry, `VoxAuthProvider` trait, Clavis keychain sessions,
//! and per-account database & preferences isolation.

pub mod email_relay;
pub mod error;
pub mod manager;
pub mod model;
pub mod oauth;
pub mod prefs;
pub mod provider;
mod refresh;
pub mod secrets;
pub mod sync;

pub use email_relay::{EmailChallenge, EmailRelayConfig, EmailRelayProvider};

pub use error::AccountError;
pub use manager::AccountManager;
pub use model::{
    AccountId, AccountIndex, AccountRecord, AuthProviderDescriptor, AuthProviderKind,
    NewAccountParams, SessionStatus, SessionTokens, generate_telemetry_subject_id,
    is_valid_telemetry_subject_id,
};
pub use oauth::{
    DeviceCodePrompt, GitHubOAuthConfig, GitHubOAuthProvider, GoogleOAuthConfig,
    GoogleOAuthProvider, OAuthSignInOutcome, available_auth_providers,
    available_auth_providers_with, validate_remote_or_loopback_http_url,
};
pub use prefs::AccountPrefsStore;
pub use provider::{LocalOfflineProvider, VoxAuthProvider};
pub use secrets::{ClavisSessionStore, MemorySessionStore, SessionSecretStore};
pub use sync::{SyncFlushReport, SyncOutboxEnvelope, seal_sync_envelope, unseal_sync_envelope};
pub use vox_oauth_pkce::open_browser;
