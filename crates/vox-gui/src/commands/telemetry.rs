//! Unified telemetry consent, per-account pseudonymous ID, spool purge, and offline preview commands.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vox_account::{AccountManager, ClavisSessionStore, SessionSecretStore};
use vox_telemetry::config::{ConsentState, is_remote_allowed, remote_consent, set_remote_consent};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelemetryAccountStateDto {
    pub consent_state: String,
    pub remote_allowed: bool,
    pub account_id: String,
    pub account_display_name: String,
    pub attribution_enabled: bool,
    pub telemetry_subject_id: Option<String>,
    pub pending_spool_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelemetryPreviewDto {
    pub pending_count: usize,
    pub account_subject_id: Option<String>,
    pub consent_state: String,
    pub payload: serde_json::Value,
}

fn shared_spool_root() -> PathBuf {
    vox_telemetry_otlp::spool::canonical_spool_root()
}

fn legacy_workspace_spool_root() -> PathBuf {
    vox_config::paths::repo_dot_vox_dir().join("telemetry-upload-queue")
}

fn pending_json_paths(dir: &Path) -> Vec<PathBuf> {
    let pending = dir.join("pending");
    let Ok(entries) = std::fs::read_dir(pending) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    out.sort();
    out
}

fn consent_label(state: ConsentState) -> &'static str {
    match state {
        ConsentState::Granted => "granted",
        ConsentState::Denied => "denied",
        ConsentState::Unset => "unset",
    }
}

pub(crate) fn purge_all_pending_spools_best_effort() {
    let shared = shared_spool_root();
    let legacy = legacy_workspace_spool_root();
    let _ = vox_telemetry_otlp::spool::purge_all_spools(&[shared.clone(), legacy.clone()]);
    if let Ok(mgr) = AccountManager::<ClavisSessionStore>::open_default() {
        let _ = mgr.purge_all_accounts_telemetry_spools(Some(&shared));
        if legacy != shared {
            let _ = mgr.purge_all_accounts_telemetry_spools(Some(&legacy));
        }
    }
}

pub fn get_account_telemetry_state_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    shared_spool: &Path,
) -> Result<TelemetryAccountStateDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    let acc_spool = mgr
        .account_telemetry_spool_dir(active.id.as_str())
        .map_err(|e| e.to_string())?;
    let mut pending = pending_json_paths(&acc_spool).len();
    if shared_spool != acc_spool {
        pending += pending_json_paths(shared_spool).len();
    }
    Ok(TelemetryAccountStateDto {
        consent_state: consent_label(remote_consent()).to_string(),
        remote_allowed: is_remote_allowed(),
        account_id: active.id.as_str().to_string(),
        account_display_name: active.display_name,
        attribution_enabled: active.telemetry_attribution_enabled,
        telemetry_subject_id: active.telemetry_subject_id,
        pending_spool_count: pending,
    })
}

pub fn set_account_telemetry_opt_in_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    enabled: bool,
    shared_spool: &Path,
) -> Result<TelemetryAccountStateDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    mgr.set_account_telemetry_opt_in(active.id.as_str(), enabled, Some(shared_spool))
        .map_err(|e| e.to_string())?;
    get_account_telemetry_state_with(mgr, shared_spool)
}

pub fn rotate_account_telemetry_id_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    shared_spool: &Path,
) -> Result<TelemetryAccountStateDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    mgr.rotate_account_telemetry_id(active.id.as_str(), Some(shared_spool))
        .map_err(|e| e.to_string())?;
    get_account_telemetry_state_with(mgr, shared_spool)
}

pub fn preview_telemetry_spool_with<S: SessionSecretStore>(
    mgr: &AccountManager<S>,
    shared_spool: &Path,
    limit: usize,
) -> Result<TelemetryPreviewDto, String> {
    let active = mgr.active_account().map_err(|e| e.to_string())?;
    let subject = mgr.active_telemetry_subject_id(None);
    let acc_spool = mgr
        .account_telemetry_spool_dir(active.id.as_str())
        .map_err(|e| e.to_string())?;
    let mut paths = pending_json_paths(&acc_spool);
    if shared_spool != acc_spool {
        paths.extend(pending_json_paths(shared_spool));
    }
    let pending_count = paths.len();
    let mut records = Vec::new();
    for p in paths.into_iter().take(limit.max(1)) {
        if let Ok(raw) = std::fs::read_to_string(&p)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            records.push(val);
        }
    }
    let mut payload = serde_json::json!({
        "records": records,
    });
    if let Some(ref sub) = subject
        && let Some(obj) = payload.as_object_mut()
    {
        obj.insert(
            "account_subject_id".to_string(),
            serde_json::Value::String(sub.clone()),
        );
    }
    Ok(TelemetryPreviewDto {
        pending_count,
        account_subject_id: subject,
        consent_state: consent_label(remote_consent()).to_string(),
        payload,
    })
}

#[tauri::command]
pub async fn get_account_telemetry_state(
    shared_mgr: tauri::State<'_, crate::commands::accounts::SharedAccountManager>,
) -> Result<TelemetryAccountStateDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        get_account_telemetry_state_with(&mgr, &shared_spool_root())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_telemetry_consent_mode(
    mode: String,
    shared_mgr: tauri::State<'_, crate::commands::accounts::SharedAccountManager>,
) -> Result<TelemetryAccountStateDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let consent = crate::commands::preferences::consent_state_for_gui_telemetry_mode(&mode);
        set_remote_consent(consent);
        let mgr = shared_mgr.get()?;
        let shared = shared_spool_root();
        if consent == ConsentState::Denied {
            let legacy = legacy_workspace_spool_root();
            let _ = vox_telemetry_otlp::spool::purge_all_spools(&[shared.clone(), legacy.clone()]);
            let _ = mgr.purge_all_accounts_telemetry_spools(Some(&shared));
            if legacy != shared {
                let _ = mgr.purge_all_accounts_telemetry_spools(Some(&legacy));
            }
        }
        get_account_telemetry_state_with(&mgr, &shared)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_account_telemetry_opt_in(
    enabled: bool,
    shared_mgr: tauri::State<'_, crate::commands::accounts::SharedAccountManager>,
) -> Result<TelemetryAccountStateDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        set_account_telemetry_opt_in_with(&mgr, enabled, &shared_spool_root())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn rotate_account_telemetry_id(
    shared_mgr: tauri::State<'_, crate::commands::accounts::SharedAccountManager>,
) -> Result<TelemetryAccountStateDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        rotate_account_telemetry_id_with(&mgr, &shared_spool_root())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn preview_telemetry_spool(
    limit: Option<usize>,
    shared_mgr: tauri::State<'_, crate::commands::accounts::SharedAccountManager>,
) -> Result<TelemetryPreviewDto, String> {
    let shared_mgr = shared_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mgr = shared_mgr.get()?;
        preview_telemetry_spool_with(&mgr, &shared_spool_root(), limit.unwrap_or(50))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Emit a privacy-safe `axis_usage` telemetry event from Vox Axis UI actions (`SIGNAL-01`).
#[tauri::command]
pub async fn telemetry_record_axis_usage(
    surface_view: String,
    action_kind: String,
    outcome: Option<String>,
    duration_ms: Option<u64>,
) -> Result<(), String> {
    let view = match surface_view.as_str() {
        "dashboard" | "chat" | "arena" | "terminal" | "plan" | "mission_control" | "models"
        | "routing" | "mens_studio" | "populi" | "mesh" | "scientia" | "knowledge" | "memory"
        | "policies" | "approvals" | "gsd_studio" | "oratio" | "browser" | "gamify"
        | "settings" | "accounts" | "secrets" | "command_palette" => surface_view,
        _ => "other".to_string(),
    };
    let action = match action_kind.as_str() {
        "view_open"
        | "command_dispatch"
        | "workflow_run"
        | "terminal_ai_block"
        | "terminal_block_feedback"
        | "browser_preview"
        | "oratio_transcribe"
        | "approval_decision"
        | "gsd_action"
        | "search_query" => action_kind,
        _ => "other".to_string(),
    };
    let outcome_slug = match outcome.as_deref() {
        Some("error") => "error",
        Some("cancelled") => "cancelled",
        Some("accepted") => "accepted",
        Some("rejected") => "rejected",
        _ => "success",
    };
    let ms = duration_ms.unwrap_or(0);
    let duration_bucket = if ms < 1_000 {
        "lt1s"
    } else if ms < 5_000 {
        "1_to_5s"
    } else if ms < 30_000 {
        "5_to_30s"
    } else if ms < 300_000 {
        "30s_to_5m"
    } else {
        "gt5m"
    };
    vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::AxisUsage(
        vox_telemetry::AxisUsageEvent {
            surface_view: view,
            action_kind: action,
            outcome: outcome_slug.to_string(),
            duration_bucket: duration_bucket.to_string(),
        }
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_account::{MemorySessionStore, is_valid_telemetry_subject_id};

    #[test]
    fn account_telemetry_commands_opt_in_rotate_and_purge_spool() {
        let tmp = tempfile::tempdir().unwrap();
        let mgr =
            AccountManager::open_at(tmp.path().join("data"), MemorySessionStore::new()).unwrap();
        let shared = tmp.path().join("shared-spool");

        let s0 = get_account_telemetry_state_with(&mgr, &shared).unwrap();
        assert!(!s0.attribution_enabled);
        assert!(s0.telemetry_subject_id.is_none());

        let s1 = set_account_telemetry_opt_in_with(&mgr, true, &shared).unwrap();
        assert!(s1.attribution_enabled);
        let id1 = s1.telemetry_subject_id.clone().unwrap();
        assert!(is_valid_telemetry_subject_id(&id1));

        std::fs::create_dir_all(shared.join("pending")).unwrap();
        std::fs::write(shared.join("pending/a.json"), br#"{"event":"vox.check"}"#).unwrap();

        let prev1 = preview_telemetry_spool_with(&mgr, &shared, 10).unwrap();
        assert_eq!(prev1.pending_count, 1);
        assert_eq!(prev1.account_subject_id.as_deref(), Some(id1.as_str()));

        let s2 = rotate_account_telemetry_id_with(&mgr, &shared).unwrap();
        assert_ne!(s2.telemetry_subject_id.as_deref(), Some(id1.as_str()));
        assert_eq!(s2.pending_spool_count, 0);

        let s3 = set_account_telemetry_opt_in_with(&mgr, false, &shared).unwrap();
        assert!(!s3.attribution_enabled);
    }
}
