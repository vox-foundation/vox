use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;

use crate::error::AccountError;
use crate::model::{
    AccountId, AccountIndex, AccountRecord, AuthProviderKind, NewAccountParams, SessionStatus,
    SessionTokens, generate_telemetry_subject_id, is_valid_telemetry_subject_id,
};
use crate::oauth::{OAuthSignInOutcome, validate_remote_or_loopback_http_url};
use crate::prefs::AccountPrefsStore;
use crate::provider::LocalOfflineProvider;
use crate::refresh::{CrossProcessRefreshLock, in_process_refresh_mutex};
use crate::secrets::{ClavisSessionStore, SessionSecretStore};
use crate::sync::{SyncFlushReport, SyncOutboxEnvelope, seal_sync_envelope};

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
            reauth_required: false,
            telemetry_attribution_enabled: false,
            telemetry_subject_id: None,
            sync_enabled: false,
            sync_endpoint_url: None,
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
            reauth_required: false,
            telemetry_attribution_enabled: false,
            telemetry_subject_id: None,
            sync_enabled: false,
            sync_endpoint_url: None,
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
        let prev_active = index.active_account.clone();
        index.active_account = Some(updated.id.as_str().to_string());
        self.save_index_atomic_unlocked(&index)?;
        drop(_guard);
        if prev_active.as_deref() != Some(updated.id.as_str()) {
            let _ = self.purge_account_telemetry_spool(updated.id.as_str(), None);
        }
        Ok(updated)
    }

    /// Remove stored session tokens for `id` from the keychain without deleting local data.
    pub fn sign_out_account(&self, id: &str) -> Result<(), AccountError> {
        let parsed = AccountId::parse(id)?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let Some(rec) = index.accounts.iter_mut().find(|a| a.id == parsed) else {
            return Err(AccountError::NotFound(id.to_string()));
        };
        if rec.reauth_required {
            rec.reauth_required = false;
            self.save_index_atomic_unlocked(&index)?;
        }
        self.secret_store.delete_session(&parsed)
    }

    /// Sign out every registered account on this machine (clearing all keychain sessions).
    pub fn sign_out_all(&self) -> Result<usize, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let mut count = 0usize;
        let mut dirty = false;
        for rec in &mut index.accounts {
            if rec.reauth_required {
                rec.reauth_required = false;
                dirty = true;
            }
            self.secret_store.delete_session(&rec.id)?;
            count += 1;
        }
        if dirty {
            self.save_index_atomic_unlocked(&index)?;
        }
        Ok(count)
    }

    /// Create or update an OAuth-backed account deduplicated by `(provider, provider_subject)` and store its tokens.
    pub fn upsert_oauth_account(
        &self,
        outcome: OAuthSignInOutcome,
        make_active: bool,
    ) -> Result<AccountRecord, AccountError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let now = now_rfc3339();

        let existing_pos = index.accounts.iter().position(|a| {
            a.provider == outcome.provider
                && a.provider_subject.as_deref() == Some(outcome.provider_subject.as_str())
        });

        let record = if let Some(pos) = existing_pos {
            let rec_id = index.accounts[pos].id.clone();
            let resolved_handle =
                resolve_unique_handle(&index.accounts, Some(pos), &rec_id, outcome.handle);
            let rec = &mut index.accounts[pos];
            rec.display_name = outcome.display_name;
            if outcome.email.is_some() {
                rec.email = outcome.email;
            }
            if resolved_handle.is_some() {
                rec.handle = resolved_handle;
            }
            if outcome.avatar_url.is_some() {
                rec.avatar_url = outcome.avatar_url;
            }
            rec.reauth_required = false;
            rec.last_used_at = now;
            self.secret_store.store_session(&rec.id, &outcome.tokens)?;
            rec.clone()
        } else {
            let id = AccountId::new_generated();
            let dir = vox_config::account_dir_in(&self.data_dir, id.as_str())
                .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))?;
            std::fs::create_dir_all(&dir)?;
            self.secret_store.store_session(&id, &outcome.tokens)?;

            let unique_handle = resolve_unique_handle(&index.accounts, None, &id, outcome.handle);

            let rec = AccountRecord {
                id: id.clone(),
                provider: outcome.provider,
                display_name: outcome.display_name,
                email: outcome.email,
                handle: unique_handle,
                avatar_url: outcome.avatar_url,
                provider_subject: Some(outcome.provider_subject),
                in_place_db: false,
                reauth_required: false,
                telemetry_attribution_enabled: false,
                telemetry_subject_id: None,
                sync_enabled: false,
                sync_endpoint_url: None,
                created_at: now.clone(),
                last_used_at: now,
            };
            index.accounts.push(rec.clone());
            rec
        };

        if make_active || index.active_account.is_none() {
            index.active_account = Some(record.id.as_str().to_string());
        }
        self.save_index_atomic_unlocked(&index)?;
        Ok(record)
    }

    pub fn mark_reauth_required(&self, id: &str, required: bool) -> Result<(), AccountError> {
        let parsed = AccountId::parse(id)?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let Some(rec) = index.accounts.iter_mut().find(|a| a.id == parsed) else {
            return Err(AccountError::NotFound(id.to_string()));
        };
        if rec.reauth_required != required {
            rec.reauth_required = required;
            self.save_index_atomic_unlocked(&index)?;
        }
        Ok(())
    }

    /// Inspect current session readiness for `id` (local_offline / active / needs_reauth / signed_out).
    pub fn session_status(&self, id: &str) -> Result<SessionStatus, AccountError> {
        let parsed = AccountId::parse(id)?;
        let record = {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let index = self.load_index_unlocked()?;
            index
                .accounts
                .into_iter()
                .find(|a| a.id == parsed)
                .ok_or_else(|| AccountError::NotFound(id.to_string()))?
        };
        if record.provider == AuthProviderKind::LocalOffline {
            return Ok(SessionStatus::LocalOffline);
        }
        if record.reauth_required {
            return Ok(SessionStatus::NeedsReauth);
        }
        let Some(tokens) = self.secret_store.load_session(&parsed)? else {
            return Ok(SessionStatus::SignedOut);
        };
        if let Some(exp) = tokens.expires_at_unix
            && exp <= Utc::now().timestamp()
            && tokens.refresh_token.is_none()
        {
            return Ok(SessionStatus::NeedsReauth);
        }
        Ok(SessionStatus::Active)
    }

    /// Return valid session tokens for `account_id`, executing at most one refresh across concurrent tasks/processes.
    pub async fn ensure_fresh_session<F, Fut>(
        &self,
        account_id: &str,
        leeway_secs: i64,
        refresher: F,
    ) -> Result<SessionTokens, AccountError>
    where
        F: FnOnce(String) -> Fut,
        Fut: Future<Output = Result<SessionTokens, AccountError>>,
    {
        let parsed = AccountId::parse(account_id)?;
        let current = self.secret_store.load_session(&parsed)?.ok_or_else(|| {
            AccountError::ReauthRequired {
                account_id: account_id.to_string(),
                reason: "no session stored in keychain".to_string(),
            }
        })?;
        if !is_expiring(&current, leeway_secs) {
            return Ok(current);
        }

        let lock_path = vox_config::account_dir_in(&self.data_dir, parsed.as_str())
            .ok_or_else(|| AccountError::InvalidAccountId(account_id.to_string()))?
            .join(".refresh.lock");
        let proc_mutex = in_process_refresh_mutex(&lock_path);
        let _in_proc_guard = proc_mutex.lock().await;
        let _file_guard = CrossProcessRefreshLock::acquire(lock_path, account_id).await?;

        // Re-check keychain after acquiring locks so peer CLI/GUI refresh wins without duplicating work.
        let latest = self.secret_store.load_session(&parsed)?.ok_or_else(|| {
            AccountError::ReauthRequired {
                account_id: account_id.to_string(),
                reason: "session cleared during refresh".to_string(),
            }
        })?;
        if !is_expiring(&latest, leeway_secs) {
            return Ok(latest);
        }

        let Some(refresh_token) = latest.refresh_token.clone() else {
            let _ = self.mark_reauth_required(account_id, true);
            return Err(AccountError::ReauthRequired {
                account_id: account_id.to_string(),
                reason: "access token expired and no refresh token is available".to_string(),
            });
        };

        match refresher(refresh_token.clone()).await {
            Ok(mut rotated) => {
                if rotated.refresh_token.is_none() {
                    rotated.refresh_token = Some(refresh_token);
                }
                {
                    let _guard = self
                        .lock
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if self.secret_store.load_session(&parsed)?.is_none() {
                        return Err(AccountError::ReauthRequired {
                            account_id: account_id.to_string(),
                            reason: "session signed out during token refresh".to_string(),
                        });
                    }
                    self.secret_store.store_session(&parsed, &rotated)?;
                }
                let _ = self.mark_reauth_required(account_id, false);
                Ok(rotated)
            }
            Err(err @ AccountError::ReauthRequired { .. }) => {
                let _ = self.mark_reauth_required(account_id, true);
                let _ = self.secret_store.delete_session(&parsed);
                Err(err)
            }
            Err(err) => Err(err),
        }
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

    /// Directory holding queued pending telemetry files scoped to `id`.
    pub fn account_telemetry_spool_dir(&self, id: &str) -> Result<PathBuf, AccountError> {
        let parsed = AccountId::parse(id)?;
        let dir = vox_config::account_dir_in(&self.data_dir, parsed.as_str())
            .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))?;
        Ok(dir.join("telemetry-spool"))
    }

    /// Delete all pending `.json`/`.tmp-*`, `quarantine/*.json`, and `.spool-state.json`
    /// files in `id`'s spool (and an optional extra spool root such as CLI/repo queue).
    pub fn purge_account_telemetry_spool(
        &self,
        id: &str,
        extra_spool_root: Option<&Path>,
    ) -> Result<usize, AccountError> {
        let account_spool = self.account_telemetry_spool_dir(id)?;
        let mut removed = purge_spool_tree(&account_spool)?;
        if let Some(extra) = extra_spool_root
            && extra != account_spool
        {
            removed += purge_spool_tree(extra)?;
        }
        Ok(removed)
    }

    /// Delete all pending/quarantine/state files across every registered account's telemetry spool
    /// (plus an optional shared spool root such as CLI/repo queue).
    pub fn purge_all_accounts_telemetry_spools(
        &self,
        shared_spool_root: Option<&Path>,
    ) -> Result<usize, AccountError> {
        let accounts = self.list_accounts()?;
        let mut removed = 0usize;
        for acc in accounts {
            removed += self.purge_account_telemetry_spool(acc.id.as_str(), None)?;
        }
        if let Some(shared) = shared_spool_root {
            removed += purge_spool_tree(shared)?;
        }
        Ok(removed)
    }

    /// Enable or disable per-account pseudonymous telemetry attribution (`TELEM-02`, `TELEM-03`).
    ///
    /// Enabling generates a random `tsub_<32hex>` ID if absent; disabling clears opt-in and
    /// `telemetry_subject_id`, and purges pending telemetry spool files for this account.
    pub fn set_account_telemetry_opt_in(
        &self,
        id: &str,
        enabled: bool,
        extra_spool_root: Option<&Path>,
    ) -> Result<(AccountRecord, usize), AccountError> {
        let parsed = AccountId::parse(id)?;
        let updated = {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut index = self.load_index_unlocked()?;
            let rec = index
                .accounts
                .iter_mut()
                .find(|a| a.id == parsed)
                .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
            let was_enabled = rec.telemetry_attribution_enabled;
            rec.telemetry_attribution_enabled = enabled;
            if enabled {
                if rec
                    .telemetry_subject_id
                    .as_deref()
                    .is_none_or(|s| !is_valid_telemetry_subject_id(s))
                {
                    rec.telemetry_subject_id = Some(generate_telemetry_subject_id());
                }
            } else {
                rec.telemetry_subject_id = None;
            }
            let cloned = rec.clone();
            self.save_index_atomic_unlocked(&index)?;
            (cloned, was_enabled)
        };
        let (updated, was_enabled) = updated;
        let purged = if !enabled || !was_enabled {
            self.purge_account_telemetry_spool(parsed.as_str(), extra_spool_root)?
        } else {
            0
        };
        Ok((updated, purged))
    }

    /// Rotate an account's random pseudonymous telemetry subject ID and purge its pending spool (`TELEM-02`, `TELEM-03`).
    pub fn rotate_account_telemetry_id(
        &self,
        id: &str,
        extra_spool_root: Option<&Path>,
    ) -> Result<(AccountRecord, usize), AccountError> {
        let parsed = AccountId::parse(id)?;
        let updated = {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut index = self.load_index_unlocked()?;
            let rec = index
                .accounts
                .iter_mut()
                .find(|a| a.id == parsed)
                .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
            let prev = rec.telemetry_subject_id.clone();
            let mut next = generate_telemetry_subject_id();
            while prev.as_deref() == Some(next.as_str()) {
                next = generate_telemetry_subject_id();
            }
            rec.telemetry_subject_id = Some(next);
            let cloned = rec.clone();
            self.save_index_atomic_unlocked(&index)?;
            cloned
        };
        let purged = self.purge_account_telemetry_spool(parsed.as_str(), extra_spool_root)?;
        Ok((updated, purged))
    }

    /// Return the active account's pseudonymous telemetry ID iff attribution is explicitly opted in.
    #[must_use]
    pub fn active_telemetry_subject_id(&self, env_override: Option<&str>) -> Option<String> {
        let rec = self.active_account_with_override(env_override).ok()?;
        if !rec.telemetry_attribution_enabled {
            return None;
        }
        rec.telemetry_subject_id
            .filter(|id| is_valid_telemetry_subject_id(id))
    }

    /// Directory holding encrypted sync outbox envelopes for `id`.
    pub fn account_sync_outbox_dir(&self, id: &str) -> Result<PathBuf, AccountError> {
        let parsed = AccountId::parse(id)?;
        let dir = vox_config::account_dir_in(&self.data_dir, parsed.as_str())
            .ok_or_else(|| AccountError::InvalidAccountId(id.to_string()))?;
        Ok(dir.join("sync-outbox"))
    }

    /// Enable or disable optional encrypted account sync (`OPS-03`).
    pub fn set_account_sync_enabled(
        &self,
        id: &str,
        enabled: bool,
        endpoint_url: Option<String>,
    ) -> Result<AccountRecord, AccountError> {
        let parsed = AccountId::parse(id)?;
        let validated_endpoint = match endpoint_url {
            Some(ep) => {
                let trimmed = ep.trim().trim_end_matches('/').to_string();
                if trimmed.is_empty() {
                    Some(None)
                } else {
                    validate_remote_or_loopback_http_url(&trimmed)?;
                    Some(Some(trimmed))
                }
            }
            None => None,
        };
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut index = self.load_index_unlocked()?;
        let rec = index
            .accounts
            .iter_mut()
            .find(|a| a.id == parsed)
            .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
        rec.sync_enabled = enabled;
        if let Some(ep) = validated_endpoint {
            rec.sync_endpoint_url = ep;
        }
        let cloned = rec.clone();
        self.save_index_atomic_unlocked(&index)?;
        Ok(cloned)
    }

    /// Encrypt and stage a payload into `<account>/sync-outbox/` iff `sync_enabled == true`.
    ///
    /// Returns `Ok(None)` without writing anything when sync is disabled (default).
    pub fn enqueue_encrypted_sync(
        &self,
        id: &str,
        kind: &str,
        plaintext: &[u8],
        key: &vox_crypto::SymKey,
    ) -> Result<Option<PathBuf>, AccountError> {
        let parsed = AccountId::parse(id)?;
        let enabled = {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let index = self.load_index_unlocked()?;
            let rec = index
                .accounts
                .iter()
                .find(|a| a.id == parsed)
                .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
            rec.sync_enabled
        };
        if !enabled {
            return Ok(None);
        }

        let env = seal_sync_envelope(parsed.as_str(), kind, plaintext, key)?;
        let outbox_dir = self.account_sync_outbox_dir(parsed.as_str())?;
        std::fs::create_dir_all(&outbox_dir)?;
        let file_path = outbox_dir.join(format!("{}.json", env.entry_id));
        let body = serde_json::to_vec_pretty(&env)
            .map_err(|e| AccountError::Serialize(format!("encode sync envelope: {e}")))?;
        std::fs::write(&file_path, body)?;
        Ok(Some(file_path))
    }

    /// Flush staged encrypted sync envelopes iff `sync_enabled == true`; stops with zero egress when disabled.
    pub async fn flush_sync_outbox(
        &self,
        id: &str,
        bearer_token: Option<&str>,
    ) -> Result<SyncFlushReport, AccountError> {
        let parsed = AccountId::parse(id)?;
        let rec = {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let index = self.load_index_unlocked()?;
            index
                .accounts
                .into_iter()
                .find(|a| a.id == parsed)
                .ok_or_else(|| AccountError::NotFound(id.to_string()))?
        };

        let outbox_dir = self.account_sync_outbox_dir(parsed.as_str())?;
        let mut pending = list_sync_files(&outbox_dir)?;
        pending.sort();

        if !rec.sync_enabled {
            return Ok(SyncFlushReport {
                delivered: 0,
                remaining: pending.len(),
                stopped_because_disabled: true,
            });
        }

        let Some(ref base_url) = rec.sync_endpoint_url else {
            return Err(AccountError::ProviderNotConfigured {
                provider: "sync",
                hint: "Set sync endpoint URL when enabling optional encrypted sync.",
            });
        };

        let url = format!("{}/v1/sync/outbox", base_url.trim_end_matches('/'));
        validate_remote_or_loopback_http_url(&url)?;
        let client = vox_http_client::client();
        let mut delivered = 0usize;
        let mut remaining = 0usize;

        for path in pending {
            let raw = std::fs::read_to_string(&path)?;
            let env: SyncOutboxEnvelope = serde_json::from_str(&raw)
                .map_err(|e| AccountError::Serialize(format!("decode sync envelope: {e}")))?;
            let mut req = client.post(&url).json(&env);
            if let Some(tok) = bearer_token.filter(|s| !s.trim().is_empty()) {
                let auth = vox_http_client::bearer_auth_header(tok).map_err(|e| {
                    AccountError::OAuth(format!("invalid sync bearer token header: {e}"))
                })?;
                req = req.header(reqwest::header::AUTHORIZATION, auth);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| AccountError::OAuth(format!("sync outbox delivery failed: {e}")))?;
            if resp.status().is_success() {
                if let Err(err) = std::fs::remove_file(&path) {
                    tracing::warn!(
                        target: "vox_account::sync",
                        path = %path.display(),
                        error = %err,
                        "failed to remove delivered sync outbox envelope"
                    );
                }
                delivered += 1;
            } else {
                remaining += 1;
            }
        }

        Ok(SyncFlushReport {
            delivered,
            remaining,
            stopped_because_disabled: false,
        })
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
        let tmp = path.with_extension(format!("toml.tmp.{}", uuid::Uuid::new_v4()));
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

fn resolve_unique_handle(
    accounts: &[AccountRecord],
    exclude_pos: Option<usize>,
    id: &AccountId,
    raw_handle: Option<String>,
) -> Option<String> {
    let candidate = raw_handle
        .map(|h| h.trim().to_string())
        .filter(|s| !s.is_empty())?;
    let collides = accounts.iter().enumerate().any(|(idx, a)| {
        Some(idx) != exclude_pos
            && (a.id.as_str() == candidate
                || a.handle
                    .as_deref()
                    .is_some_and(|h| h.eq_ignore_ascii_case(&candidate)))
    });
    if collides {
        let suffix = id.as_str().get(4..8).unwrap_or(id.as_str());
        Some(format!("{candidate}-{suffix}"))
    } else {
        Some(candidate)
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

fn is_expiring(tokens: &SessionTokens, leeway_secs: i64) -> bool {
    match tokens.expires_at_unix {
        Some(exp) => exp <= Utc::now().timestamp() + leeway_secs.max(0),
        None => false,
    }
}

fn list_sync_files(dir: &Path) -> Result<Vec<PathBuf>, AccountError> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(out)
}

fn purge_spool_tree(root: &Path) -> Result<usize, AccountError> {
    let mut removed = 0usize;
    for sub in ["pending", "quarantine"] {
        removed += purge_pending_dir(&root.join(sub))?;
    }
    let state_path = root.join(".spool-state.json");
    if state_path.is_file() && std::fs::remove_file(&state_path).is_ok() {
        removed += 1;
    }
    Ok(removed)
}

fn purge_pending_dir(dir: &Path) -> Result<usize, AccountError> {
    if !dir.is_dir() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if (name.ends_with(".json") || name.starts_with(".tmp-"))
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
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
