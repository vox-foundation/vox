//! OS-keychain-backed token storage for user account sessions via Clavis (`keyring`).

use crate::errors::SecretError;
use keyring::Entry;

/// Default OS keyring service name for Vox user account sessions.
pub const DEFAULT_ACCOUNT_KEYRING_SERVICE: &str = "dev.vox.accounts";

/// OS keychain store for per-account session/refresh material.
#[derive(Debug, Clone)]
pub struct KeyringTokenStore {
    service: String,
}

impl KeyringTokenStore {
    #[must_use]
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    #[must_use]
    pub fn default_vox() -> Self {
        Self::new(DEFAULT_ACCOUNT_KEYRING_SERVICE)
    }

    #[must_use]
    pub fn service(&self) -> &str {
        &self.service
    }

    pub fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        let entry = Entry::new(&self.service, key)
            .map_err(|e| SecretError::BackendMisconfigured(format!("keyring entry init: {e}")))?;
        entry
            .set_password(secret)
            .map_err(|e| SecretError::BackendUnavailable(format!("keyring set failed: {e}")))
    }

    pub fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let entry = Entry::new(&self.service, key)
            .map_err(|e| SecretError::BackendMisconfigured(format!("keyring entry init: {e}")))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError::BackendQueryFailed(format!(
                "keyring get failed: {e}"
            ))),
        }
    }

    pub fn delete(&self, key: &str) -> Result<(), SecretError> {
        let entry = Entry::new(&self.service, key)
            .map_err(|e| SecretError::BackendMisconfigured(format!("keyring entry init: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError::BackendUnavailable(format!(
                "keyring delete failed: {e}"
            ))),
        }
    }

    /// Write a random probe value, verify read-back equality, and remove the entry.
    pub fn probe_roundtrip(&self, probe_key: &str) -> Result<(), SecretError> {
        let probe_secret = format!("probe-{:016x}", rand::random::<u64>());
        self.set(probe_key, &probe_secret)?;
        let loaded = self.get(probe_key)?;
        let _ = self.delete(probe_key);
        match loaded {
            Some(ref val) if val == &probe_secret => Ok(()),
            Some(_) => Err(SecretError::BackendQueryFailed(
                "keyring probe read-back mismatch".to_string(),
            )),
            None => Err(SecretError::BackendUnavailable(
                "keyring probe read-back returned NoEntry".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_service_constant_is_stable() {
        let store = KeyringTokenStore::default_vox();
        assert_eq!(store.service(), DEFAULT_ACCOUNT_KEYRING_SERVICE);
    }

    #[test]
    #[ignore = "hits real OS keychain (run explicitly in Phase 599 spike verification); owner: accounts sunset: never"]
    fn keyring_native_roundtrip_spike() {
        let store = KeyringTokenStore::new("dev.vox.accounts.spike");
        store
            .probe_roundtrip("phase-599-probe")
            .expect("native OS keyring round-trip must succeed");
        assert_eq!(
            store.get("phase-599-probe").expect("get after delete"),
            None
        );
    }
}
