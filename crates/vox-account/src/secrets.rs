use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::AccountError;
use crate::model::{AccountId, SessionTokens};

/// Storage seam for account session/refresh tokens (OS keychain in production, in-memory in tests).
pub trait SessionSecretStore: Send + Sync {
    fn store_session(
        &self,
        account_id: &AccountId,
        tokens: &SessionTokens,
    ) -> Result<(), AccountError>;

    fn load_session(&self, account_id: &AccountId) -> Result<Option<SessionTokens>, AccountError>;

    fn delete_session(&self, account_id: &AccountId) -> Result<(), AccountError>;
}

/// Clavis OS-keychain session store backed by `vox_secrets::KeyringTokenStore`.
#[derive(Debug, Clone)]
pub struct ClavisSessionStore {
    keyring: vox_secrets::KeyringTokenStore,
}

impl ClavisSessionStore {
    #[must_use]
    pub fn new(keyring: vox_secrets::KeyringTokenStore) -> Self {
        Self { keyring }
    }

    #[must_use]
    pub fn default_vox() -> Self {
        Self::new(vox_secrets::KeyringTokenStore::default_vox())
    }

    fn entry_key(account_id: &AccountId) -> String {
        format!("session:{}", account_id.as_str())
    }
}

impl SessionSecretStore for ClavisSessionStore {
    fn store_session(
        &self,
        account_id: &AccountId,
        tokens: &SessionTokens,
    ) -> Result<(), AccountError> {
        let json = serde_json::to_string(tokens)
            .map_err(|e| AccountError::Serialize(format!("encode session tokens: {e}")))?;
        self.keyring.set(&Self::entry_key(account_id), &json)?;
        Ok(())
    }

    fn load_session(&self, account_id: &AccountId) -> Result<Option<SessionTokens>, AccountError> {
        let Some(raw) = self.keyring.get(&Self::entry_key(account_id))? else {
            return Ok(None);
        };
        let parsed = serde_json::from_str(&raw)
            .map_err(|e| AccountError::Serialize(format!("decode session tokens: {e}")))?;
        Ok(Some(parsed))
    }

    fn delete_session(&self, account_id: &AccountId) -> Result<(), AccountError> {
        self.keyring.delete(&Self::entry_key(account_id))?;
        Ok(())
    }
}

/// Ephemeral in-memory session store for deterministic unit and integration tests.
#[derive(Debug, Default)]
pub struct MemorySessionStore {
    entries: Mutex<HashMap<String, String>>,
}

impl MemorySessionStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SessionSecretStore for MemorySessionStore {
    fn store_session(
        &self,
        account_id: &AccountId,
        tokens: &SessionTokens,
    ) -> Result<(), AccountError> {
        let json = serde_json::to_string(tokens)
            .map_err(|e| AccountError::Serialize(format!("encode session tokens: {e}")))?;
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.insert(account_id.as_str().to_string(), json);
        Ok(())
    }

    fn load_session(&self, account_id: &AccountId) -> Result<Option<SessionTokens>, AccountError> {
        let guard = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(raw) = guard.get(account_id.as_str()) else {
            return Ok(None);
        };
        let parsed = serde_json::from_str(raw)
            .map_err(|e| AccountError::Serialize(format!("decode session tokens: {e}")))?;
        Ok(Some(parsed))
    }

    fn delete_session(&self, account_id: &AccountId) -> Result<(), AccountError> {
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(account_id.as_str());
        Ok(())
    }
}
