//! Account registry and multi-account switching commands backed by `vox-account`.

use serde::{Deserialize, Serialize};
use vox_account::{
    AccountManager, AccountRecord, AuthProviderKind, ClavisSessionStore, NewAccountParams,
    SessionSecretStore,
};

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
    let has_session = mgr.load_session(&rec.id).ok().flatten().is_some();
    let db_path = mgr
        .db_path_for(rec.id.as_str())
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
        let accounts = mgr.list_accounts().map_err(|e| e.to_string())?;
        for acc in accounts {
            mgr.sign_out_account(acc.id.as_str())
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let id = match account_id {
        Some(id) if !id.trim().is_empty() => id.trim().to_string(),
        _ => mgr
            .active_account()
            .map_err(|e| e.to_string())?
            .id
            .as_str()
            .to_string(),
    };
    mgr.sign_out_account(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_active_account() -> Result<AccountSummaryDto, String> {
    let mgr = AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?;
    get_active_account_with(&mgr)
}

#[tauri::command]
pub fn list_accounts() -> Result<AccountListResponseDto, String> {
    let mgr = AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?;
    list_accounts_with(&mgr)
}

#[tauri::command]
pub fn create_local_account(
    display_name: String,
    handle: Option<String>,
    email: Option<String>,
) -> Result<AccountSummaryDto, String> {
    let mgr = AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?;
    create_local_account_with(&mgr, display_name, handle, email)
}

#[tauri::command]
pub async fn switch_account(
    target: String,
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
) -> Result<AccountSummaryDto, String> {
    let switched = {
        let mgr =
            AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?;
        switch_account_with(&mgr, &target)?
    };
    if let crate::remote::backend::Backend::Local(daemon) = state.current().await
        && let Err(err) = daemon.restart_for_account_switch().await
    {
        tracing::warn!(
            target: "vox_gui::accounts",
            account_id = %switched.id,
            error = %err,
            "daemon restart after account switch deferred"
        );
    }
    Ok(switched)
}

#[tauri::command]
pub fn sign_out_account(account_id: Option<String>, all: Option<bool>) -> Result<(), String> {
    let mgr = AccountManager::<ClavisSessionStore>::open_default().map_err(|e| e.to_string())?;
    sign_out_account_with(&mgr, account_id, all.unwrap_or(false))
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
