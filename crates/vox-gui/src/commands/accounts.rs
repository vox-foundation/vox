//! Account registry and multi-account switching commands backed by `vox-account`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vox_account::{
    AccountError, AccountManager, AccountRecord, AuthProviderDescriptor, AuthProviderKind,
    ClavisSessionStore, EmailChallenge, EmailRelayProvider, GitHubOAuthProvider,
    GoogleOAuthProvider, NewAccountParams, SessionSecretStore, SessionStatus, VoxAuthProvider,
    available_auth_providers,
};

type InnerAccountManager = Arc<AccountManager<ClavisSessionStore>>;

#[derive(Clone)]
pub struct SharedAccountManager(Arc<Mutex<Option<InnerAccountManager>>>);

impl SharedAccountManager {
    #[must_use]
    pub fn new_default() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    pub fn get(&self) -> Result<InnerAccountManager, String> {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(ref mgr) = *guard {
            return Ok(Arc::clone(mgr));
        }
        let mgr = Arc::new(
            AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?,
        );
        *guard = Some(Arc::clone(&mgr));
        Ok(mgr)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountSummaryDto {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub in_place_db: bool,
    pub has_session: bool,
    pub session_status: String,
    pub active: bool,
    pub db_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountListResponseDto {
    pub active_account_id: String,
    pub accounts: Vec<AccountSummaryDto>,
}

fn to_dto<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    rec: &AccountRecord,
    active_id: &str,
) -> AccountSummaryDto {
    let tokens = mgr.load_session(&rec.id).ok().flatten();
    let has_session = tokens.is_some();
    let session_status = if rec.provider == AuthProviderKind::LocalOffline {
        SessionStatus::LocalOffline
    } else if rec.reauth_required {
        SessionStatus::NeedsReauth
    } else if let Some(ref tok) = tokens {
        if let Some(exp) = tok.expires_at_unix
            && exp <= chrono::Utc::now().timestamp()
            && tok.refresh_token.is_none()
        {
            SessionStatus::NeedsReauth
        } else {
            SessionStatus::Active
        }
    } else {
        SessionStatus::SignedOut
    };
    let db_path = vox_config::account_db_path_in(mgr.data_dir(), rec.id.as_str(), rec.in_place_db)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    AccountSummaryDto {
        id: rec.id.as_str().to_string(),
        provider: rec.provider.as_str().to_string(),
        display_name: rec.display_name.clone(),
        email: rec.email.clone(),
        handle: rec.handle.clone(),
        avatar_url: rec.avatar_url.clone(),
        in_place_db: rec.in_place_db,
        has_session,
        session_status: session_status.as_str().to_string(),
        active: rec.id.as_str() == active_id,
        db_path,
    }
}

pub fn get_active_account_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
) -> Result<AccountSummaryDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    Ok(to_dto(mgr, &active, active.id.as_str()))
}

pub fn list_accounts_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
) -> Result<AccountListResponseDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    let active_id = active.id.as_str().to_string();
    let accounts = mgr
        .list_accounts()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|rec| to_dto(mgr, rec, &active_id))
        .collect();
    Ok(AccountListResponseDto {
        active_account_id: active_id,
        accounts,
    })
}

pub fn create_local_account_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    display_name: String,
    handle: Option<String>,
    email: Option<String>,
) -> Result<AccountSummaryDto, String> {
    let trimmed = display_name.trim().to_string();
    if trimmed.is_empty() {
        return Err("display_name cannot be empty".to_string());
    }
    let clean_opt = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let created = mgr
        .create_account(
            NewAccountParams {
                provider: AuthProviderKind::LocalOffline,
                display_name: trimmed,
                email: clean_opt(email),
                handle: clean_opt(handle),
                avatar_url: None,
                provider_subject: None,
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    let active_id = mgr
        .active_account()
        .map(|a| a.id.as_str().to_string())
        .unwrap_or_default();
    Ok(to_dto(mgr, &created, &active_id))
}

pub fn switch_account_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    target: &str,
) -> Result<AccountSummaryDto, String> {
    let switched = mgr.switch_account(target).map_err(|e| e.to_string())?;
    Ok(to_dto(mgr, &switched, switched.id.as_str()))
}

pub fn sign_out_account_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    account_id: Option<String>,
    all: bool,
) -> Result<(), String> {
    if all {
        mgr.sign_out_all().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let id = match account_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(target) => mgr
            .list_accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|a| {
                a.id.as_str() == target
                    || a.handle
                        .as_deref()
                        .is_some_and(|h| h.eq_ignore_ascii_case(target))
            })
            .map(|a| a.id.as_str().to_string())
            .unwrap_or_else(|| target.to_string()),
        None => mgr
            .active_account()
            .map_err(|e| e.to_string())?
            .id
            .as_str()
            .to_string(),
    };
    mgr.sign_out_account(&id).map_err(|e| e.to_string())
}

async fn restart_local_daemon_for_account(
    state: &crate::remote::backend::BackendState,
    account_id: &str,
) {
    if let crate::remote::backend::Backend::Local(daemon) = state.current().await
        && let Err(err) = daemon.restart_for_account_switch().await
    {
        tracing::warn!(
            target: "vox_gui::accounts",
            account_id = %account_id,
            error = %err,
            "daemon restart after account switch deferred"
        );
    }
}

fn collect_revocation_targets<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    account_id: Option<&str>,
    all: bool,
) -> Vec<(AuthProviderKind, String)> {
    let Ok(accounts) = mgr.list_accounts() else {
        return Vec::new();
    };
    let targets: Vec<AccountRecord> = if all {
        accounts
            .into_iter()
            .filter(|a| {
                matches!(
                    a.provider,
                    AuthProviderKind::Google
                        | AuthProviderKind::GitHub
                        | AuthProviderKind::EmailRelay
                )
            })
            .collect()
    } else if let Some(target) = account_id.map(str::trim).filter(|s| !s.is_empty()) {
        accounts
            .into_iter()
            .filter(|a| {
                matches!(
                    a.provider,
                    AuthProviderKind::Google
                        | AuthProviderKind::GitHub
                        | AuthProviderKind::EmailRelay
                ) && (a.id.as_str() == target
                    || a.handle
                        .as_deref()
                        .is_some_and(|h| h.eq_ignore_ascii_case(target)))
            })
            .collect()
    } else if let Ok(active) = mgr.active_account()
        && matches!(
            active.provider,
            AuthProviderKind::Google | AuthProviderKind::GitHub | AuthProviderKind::EmailRelay
        )
    {
        vec![active]
    } else {
        Vec::new()
    };

    let mut tokens = Vec::new();
    for acc in targets {
        if let Ok(Some(tok)) = mgr.load_session(&acc.id) {
            let revoke_target = if acc.provider == AuthProviderKind::GitHub {
                tok.access_token
            } else {
                tok.refresh_token.unwrap_or(tok.access_token)
            };
            tokens.push((acc.provider, revoke_target));
        }
    }
    tokens
}

async fn revoke_remote_sessions_best_effort(
    shared_mgr: SharedAccountManager,
    account_id: Option<String>,
    all: bool,
) {
    let Ok((google, github, email_relay, targets)) = tokio::task::spawn_blocking(move || {
        let google = GoogleOAuthProvider::from_clavis();
        let github = GitHubOAuthProvider::from_clavis();
        let email_relay = EmailRelayProvider::from_clavis();
        let targets = shared_mgr
            .get()
            .map(|mgr| collect_revocation_targets(&mgr, account_id.as_deref(), all))
            .unwrap_or_default();
        (google, github, email_relay, targets)
    })
    .await
    else {
        return;
    };

    for (provider, revoke_target) in targets {
        match provider {
            AuthProviderKind::Google if google.is_configured() => {
                let _ = google.revoke_token(&revoke_target).await;
            }
            AuthProviderKind::GitHub if github.is_configured() => {
                let _ = github.revoke_token(&revoke_target).await;
            }
            AuthProviderKind::EmailRelay if email_relay.is_configured() => {
                let _ = email_relay.revoke_token(&revoke_target).await;
            }
            _ => {}
        }
    }
}

#[tauri::command]
pub async fn get_active_account(
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        get_active_account_with(&mgr)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_accounts(
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountListResponseDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        list_accounts_with(&mgr)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_local_account(
    display_name: String,
    handle: Option<String>,
    email: Option<String>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        create_local_account_with(&mgr, display_name, handle, email)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn switch_account(
    target: String,
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    let switched = tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        switch_account_with(&mgr, &target)
    })
    .await
    .map_err(|e| e.to_string())??;
    restart_local_daemon_for_account(&state, &switched.id).await;
    Ok(switched)
}

#[tauri::command]
pub async fn sign_out_account(
    account_id: Option<String>,
    all: Option<bool>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<(), String> {
    let sign_out_all = all.unwrap_or(false);
    let shared_mgr = shared_mgr.inner().clone();
    revoke_remote_sessions_best_effort(shared_mgr.clone(), account_id.clone(), sign_out_all).await;
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        sign_out_account_with(&mgr, account_id, sign_out_all)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sign_out_all_accounts(
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<usize, String> {
    let shared_mgr = shared_mgr.inner().clone();
    revoke_remote_sessions_best_effort(shared_mgr.clone(), None, true).await;
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        mgr.sign_out_all().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_auth_providers() -> Vec<AuthProviderDescriptor> {
    tokio::task::spawn_blocking(available_auth_providers)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn start_email_otp(
    email: String,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<EmailChallenge, String> {
    let _ = &shared_mgr;
    let relay = tokio::task::spawn_blocking(EmailRelayProvider::from_clavis)
        .await
        .map_err(|e| e.to_string())?;
    relay.start_otp(&email).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verify_email_otp(
    challenge_id: String,
    code: String,
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    let relay = tokio::task::spawn_blocking(EmailRelayProvider::from_clavis)
        .await
        .map_err(|e| e.to_string())?;
    let outcome = relay
        .verify_code(&challenge_id, &code)
        .await
        .map_err(|e| e.to_string())?;
    let dto = tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        let rec = mgr
            .upsert_oauth_account(outcome, true)
            .map_err(|e| e.to_string())?;
        Ok::<AccountSummaryDto, String>(to_dto(&mgr, &rec, rec.id.as_str()))
    })
    .await
    .map_err(|e| e.to_string())??;
    restart_local_daemon_for_account(&state, &dto.id).await;
    Ok(dto)
}

#[tauri::command]
pub async fn start_email_magic_link(
    email: String,
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    let relay = tokio::task::spawn_blocking(EmailRelayProvider::from_clavis)
        .await
        .map_err(|e| e.to_string())?;
    let outcome = relay
        .sign_in_magic_link(
            &email,
            |url| vox_oauth_pkce::open_browser(url).map_err(|e| AccountError::OAuth(e.to_string())),
            Duration::from_secs(180),
        )
        .await
        .map_err(|e| e.to_string())?;
    let dto = tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        let rec = mgr
            .upsert_oauth_account(outcome, true)
            .map_err(|e| e.to_string())?;
        Ok::<AccountSummaryDto, String>(to_dto(&mgr, &rec, rec.id.as_str()))
    })
    .await
    .map_err(|e| e.to_string())??;
    restart_local_daemon_for_account(&state, &dto.id).await;
    Ok(dto)
}

#[tauri::command]
pub async fn start_oauth_sign_in(
    provider: String,
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
    shared_mgr: tauri::State<'_, SharedAccountManager>,
) -> Result<AccountSummaryDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    let key = provider.trim().to_ascii_lowercase();
    let outcome = match key.as_str() {
        "google" => {
            let google = tokio::task::spawn_blocking(GoogleOAuthProvider::from_clavis)
                .await
                .map_err(|e| e.to_string())?;
            google
                .sign_in_loopback(
                    |url| {
                        vox_oauth_pkce::open_browser(url)
                            .map_err(|e| AccountError::OAuth(e.to_string()))
                    },
                    Duration::from_secs(180),
                )
                .await
                .map_err(|e| e.to_string())?
        }
        "github" => {
            let github = tokio::task::spawn_blocking(GitHubOAuthProvider::from_clavis)
                .await
                .map_err(|e| e.to_string())?;
            github
                .sign_in_loopback(
                    |url| {
                        vox_oauth_pkce::open_browser(url)
                            .map_err(|e| AccountError::OAuth(e.to_string()))
                    },
                    Duration::from_secs(180),
                )
                .await
                .map_err(|e| e.to_string())?
        }
        other => return Err(format!("Unsupported browser OAuth provider '{other}'")),
    };

    let dto = tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        let rec = mgr
            .upsert_oauth_account(outcome, true)
            .map_err(|e| e.to_string())?;
        Ok::<AccountSummaryDto, String>(to_dto(&mgr, &rec, rec.id.as_str()))
    })
    .await
    .map_err(|e| e.to_string())??;
    restart_local_daemon_for_account(&state, &dto.id).await;
    Ok(dto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_account::{MemorySessionStore, SessionTokens};

    #[test]
    fn account_commands_create_switch_list_and_sign_out() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mgr =
            AccountManager::open_at(tmp.path().to_path_buf(), MemorySessionStore::new()).unwrap();

        let initial = get_active_account_with(&mgr).expect("auto local profile");
        assert_eq!(initial.provider, "local_offline");
        assert!(initial.in_place_db);
        assert!(initial.active);

        let work = create_local_account_with(
            &mgr,
            "Work Profile".into(),
            Some("work".into()),
            Some("work@example.com".into()),
        )
        .expect("create second account");
        assert!(!work.in_place_db);
        assert!(!work.active);

        let switched = switch_account_with(&mgr, "work").expect("switch to work");
        assert_eq!(switched.id, work.id);
        assert!(switched.active);

        let list = list_accounts_with(&mgr).expect("list accounts");
        assert_eq!(list.active_account_id, work.id);
        assert_eq!(list.accounts.len(), 2);

        mgr.store_session(
            &vox_account::AccountId::parse(&work.id).unwrap(),
            &SessionTokens {
                access_token: "tok".into(),
                refresh_token: None,
                expires_at_unix: None,
                scopes: vec![],
            },
        )
        .unwrap();
        assert!(get_active_account_with(&mgr).unwrap().has_session);

        sign_out_account_with(&mgr, None, false).expect("sign out active");
        assert!(!get_active_account_with(&mgr).unwrap().has_session);
    }
}
