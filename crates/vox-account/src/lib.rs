//! Multi-account registry, `VoxAuthProvider` trait, Clavis keychain sessions,
//! and per-account database & preferences isolation.

pub mod error;
pub mod manager;
pub mod model;
pub mod prefs;
pub mod provider;
pub mod secrets;

pub use error::AccountError;
pub use manager::AccountManager;
pub use model::{
    AccountId, AccountIndex, AccountRecord, AuthProviderKind, NewAccountParams, SessionTokens,
};
pub use prefs::AccountPrefsStore;
pub use provider::{LocalOfflineProvider, VoxAuthProvider};
pub use secrets::{ClavisSessionStore, MemorySessionStore, SessionSecretStore};
