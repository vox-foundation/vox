use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;

use crate::error::AccountError;
use crate::model::{
    AccountId, AccountIndex, AccountRecord, AuthProviderKind, NewAccountParams, SessionTokens,
};
use crate::prefs::AccountPrefsStore;
use crate::provider::LocalOfflineProvider;
use crate::secrets::{ClavisSessionStore, SessionSecretStore};

/// Multi-account registry and per-account storage coordinator.
///
/// Public metadata lives in `<data_dir>/accounts/index.toml`; session/refresh tokens
/// are kept exclusively in `S` (OS keychain via Clavis in production).
pub struct AccountManager<S: SessionSecretStore> {
    data_dir: PathBuf,
    secret_store: S,
    lock: Mutex<()>,
}

impl AccountManager<ClavisSessionStore> {
    /// Open the account manager against the platform/env Vox data directory using the OS keychain.
    pub fn open_default() -> Result<Self, AccountError> {
        let data_dir = vox_config::data_dir().ok_or(AccountError::DataDirUnavailable)?;
        Self::open_at(data_dir, ClavisSessionStore::default_vox())
    }
}

impl<S: SessionSecretStore> AccountManager<S> {
    pub fn open_at(data_dir: PathBuf, secret_store: S) -> Result<Self, AccountError> {
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(vox_config::accounts_dir_in(&data_dir))?;
        Ok(Self {
            data_dir,
            secret_store,
            lock: Mutex::new(()),
        })
    }

    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    #[must_use]
    pub fn index_path(&self) -> PathBuf {
        vox_config::accounts_index_path_in(&self.data_dir)
    }

    /// Ensure at least one local offline profile exists; if none exist, create it and
    /// adopt any pre-existing `<data_dir>/vox.db` in place (`in_place_db = true`).
    pub fn ensure_local_profile(&self) -> Result<AccountRecord, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        if let Some(existing) = index
            .accounts
            .iter()
            .find(|a| a.provider == AuthProviderKind::LocalOffline)
            .cloned()
        {
            if index.active_account.is_none() {
                index.active_account = Some(existing.id.as_str().to_string());
                self.save_index_atomic_unlocked(&index)?;
            }
            return Ok(existing);
        }

        let now = now_rfc3339();
        let id = AccountId::new_generated();
        if let Some(dir) = vox_config::account_dir_in(&self.data_dir, id.as_str()) {
            std::fs::create_dir_all(dir)?;
        }
        let record = AccountRecord {
            id: id.clone(),
            provider: AuthProviderKind::LocalOffline,
            display_name: LocalOfflineProvider::default_display_name(),
            email: None,
            handle: Some("local".to_string()),
            avatar_url: None,
            provider_subject: None,
            in_place_db: index.accounts.is_empty(),
            created_at: now.clone(),
            last_used_at: now,
        };
        if index.active_account.is_none() {
            index.active_account = Some(id.as_str().to_string());
        }
        index.accounts.push(record.clone());
        self.save_index_atomic_unlocked(&index)?;
        Ok(record)
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountRecord>, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(self.load_index_unlocked()?.accounts)
    }

    /// Resolve the active account, honoring `VOX_ACCOUNT` and auto-creating a local
    /// offline profile on first run.
    pub fn active_account(&self) -> Result<AccountRecord, AccountError> {
        let env_override = std::env::var("VOX_ACCOUNT").ok();
        self.active_account_with_override(env_override.as_deref())
    }

    /// Resolve the active account with an explicit override string (e.g. `VOX_ACCOUNT`),
    /// without mutating `index.toml` when an override is active.
    pub fn active_account_with_override(
        &self,
        env_override: Option<&str>,
    ) -> Result<AccountRecord, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let index = self.load_index_unlocked()?;
        if index.accounts.is_empty() && env_override.is_none_or(|s| s.trim().is_empty()) {
            drop(_guard);
            return self.ensure_local_profile();
        }

        if let Some(raw) = env_override {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return find_account(&index.accounts, trimmed)
                    .cloned()
                    .ok_or_else(|| AccountError::NotFound(trimmed.to_string()));
            }
        }

        if let Some(ref active_id) = index.active_account
            && let Some(found) = index.accounts.iter().find(|a| a.id.as_str() == active_id)
        {
            return Ok(found.clone());
        }

        index
            .accounts
            .first()
            .cloned()
            .ok_or_else(|| AccountError::NotFound("no active account".to_string()))
    }

    /// Create an additional account with its own isolated `<data_dir>/accounts/<id>/` directory.
    pub fn create_account(
        &self,
        params: NewAccountParams,
        initial_session: Option<&SessionTokens>,
    ) -> Result<AccountRecord, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;

        if let Some(ref handle) = params.handle
            && find_account(&index.accounts, handle).is_some()
        {
            return Err(AccountError::AlreadyExists(handle.clone()));
        }

        let id = AccountId::new_generated();
        let dir = vox_config::account_dir_in(&self.data_dir, id.as_str())
            .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))?;
        std::fs::create_dir_all(&dir)?;

        if let Some(tokens) = initial_session {
            self.secret_store.store_session(&id, tokens)?;
        }

        let now = now_rfc3339();
        let record = AccountRecord {
            id: id.clone(),
            provider: params.provider,
            display_name: params.display_name,
            email: params.email,
            handle: params.handle,
            avatar_url: params.avatar_url,
            provider_subject: params.provider_subject,
            in_place_db: false,
            created_at: now.clone(),
            last_used_at: now,
        };
        if index.active_account.is_none() {
            index.active_account = Some(id.as_str().to_string());
        }
        index.accounts.push(record.clone());
        self.save_index_atomic_unlocked(&index)?;
        Ok(record)
    }

    /// Switch the active account in `<data_dir>/accounts/index.toml` by id or handle.
    pub fn switch_account(&self, id_or_handle: &str) -> Result<AccountRecord, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let pos = find_account_pos(&index.accounts, id_or_handle)
            .ok_or_else(|| AccountError::NotFound(id_or_handle.to_string()))?;

        let now = now_rfc3339();
        index.accounts[pos].last_used_at = now;
        let updated = index.accounts[pos].clone();
        index.active_account = Some(updated.id.as_str().to_string());
        self.save_index_atomic_unlocked(&index)?;
        Ok(updated)
    }

    /// Remove stored session tokens for `id` from the keychain without deleting local data.
    pub fn sign_out_account(&self, id: &str) -> Result<(), AccountError> {
        let parsed = AccountId::parse(id)?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let index = self.load_index_unlocked()?;
        if !index.accounts.iter().any(|a| a.id == parsed) {
            return Err(AccountError::NotFound(id.to_string()));
        }
        self.secret_store.delete_session(&parsed)
    }

    pub fn store_session(
        &self,
        account_id: &AccountId,
        tokens: &SessionTokens,
    ) -> Result<(), AccountError> {
        self.secret_store.store_session(account_id, tokens)
    }

    pub fn load_session(
        &self,
        account_id: &AccountId,
    ) -> Result<Option<SessionTokens>, AccountError> {
        self.secret_store.load_session(account_id)
    }

    pub fn delete_session(&self, account_id: &AccountId) -> Result<(), AccountError> {
        self.secret_store.delete_session(account_id)
    }

    /// Resolve the SQLite database file path for `id`.
    ///
    /// Note: callers honoring `VOX_DB_PATH` override should check `VOX_DB_PATH` before calling.
    pub fn db_path_for(&self, id: &str) -> Result<PathBuf, AccountError> {
        let parsed = AccountId::parse(id)?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let index = self.load_index_unlocked()?;
        let record = index
            .accounts
            .iter()
            .find(|a| a.id == parsed)
            .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
        vox_config::account_db_path_in(&self.data_dir, record.id.as_str(), record.in_place_db)
            .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))
    }

    /// Open the per-account preferences store for `id`.
    pub fn prefs_for(&self, id: &str) -> Result<AccountPrefsStore, AccountError> {
        let parsed = AccountId::parse(id)?;
        let path = vox_config::account_prefs_path_in(&self.data_dir, parsed.as_str())
            .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))?;
        Ok(AccountPrefsStore::new(path))
    }

    fn load_index_unlocked(&self) -> Result<AccountIndex, AccountError> {
        let path = self.index_path();
        match std::fs::read_to_string(&path) {
            Ok(raw) => {
                if raw.trim().is_empty() {
                    return Ok(AccountIndex::default());
                }
                toml::from_str(&raw)
                    .map_err(|e| AccountError::Serialize(format!("decode accounts index: {e}")))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AccountIndex::default()),
            Err(e) => Err(AccountError::Io(e)),
        }
    }

    fn save_index_atomic_unlocked(&self, index: &AccountIndex) -> Result<(), AccountError> {
        let path = self.index_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(index)
            .map_err(|e| AccountError::Serialize(format!("encode accounts index: {e}")))?;
        let tmp = path.with_extension(format!("toml.tmp.{}", std::process::id()));
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

fn find_account<'a>(accounts: &'a [AccountRecord], key: &str) -> Option<&'a AccountRecord> {
    find_account_pos(accounts, key).map(|idx| &accounts[idx])
}

fn find_account_pos(accounts: &[AccountRecord], key: &str) -> Option<usize> {
    let trimmed = key.trim();
    accounts.iter().position(|a| {
        a.id.as_str() == trimmed
            || a.handle
                .as_deref()
                .is_some_and(|h| h.eq_ignore_ascii_case(trimmed))
    })
}

fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::VoxAuthProvider;
    use crate::secrets::MemorySessionStore;

    #[test]
    fn local_offline_provider_is_always_configured() {
        let p = LocalOfflineProvider;
        assert_eq!(p.kind(), AuthProviderKind::LocalOffline);
        assert!(p.is_configured());
    }

    #[test]
    fn session_tokens_debug_redacts_secrets() {
        let tok = SessionTokens {
            access_token: "super_secret_access_123".into(),
            refresh_token: Some("super_secret_refresh_456".into()),
            expires_at_unix: Some(1_900_000_000),
            scopes: vec!["read:user".into()],
        };
        let dbg = format!("{tok:?}");
        assert!(!dbg.contains("super_secret_access_123"));
        assert!(!dbg.contains("super_secret_refresh_456"));
        assert!(dbg.contains("[redacted]"));
    }

    #[test]
    fn account_id_rejects_traversal() {
        assert!(AccountId::parse("../escape").is_err());
        assert!(AccountId::parse("foo/bar").is_err());
        assert!(AccountId::parse("").is_err());
        assert!(AccountId::parse("acc_abc123").is_ok());
    }

    #[test]
    fn duplicate_handle_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let mgr =
            AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap();
        mgr.create_account(
            NewAccountParams {
                provider: AuthProviderKind::Google,
                display_name: "Alice".into(),
                email: Some("alice@example.com".into()),
                handle: Some("alice".into()),
                avatar_url: None,
                provider_subject: Some("sub-1".into()),
            },
            None,
        )
        .unwrap();

        let err = mgr
            .create_account(
                NewAccountParams {
                    provider: AuthProviderKind::Google,
                    display_name: "Alice 2".into(),
                    email: None,
                    handle: Some("ALICE".into()),
                    avatar_url: None,
                    provider_subject: None,
                },
                None,
            )
            .unwrap_err();
        assert!(matches!(err, AccountError::AlreadyExists(_)));
    }
}
