//! Axis `gui.*` preferences (plan 07 D1). Remote mode keeps them client-side in
//! [`AxisLocalPrefs`]; local mode reaches the workspace DB through the local daemon's
//! loopback-only `vox_gui_preference_*` ops.

use std::sync::Arc;

use serde_json::json;
use vox_telemetry::config::ConsentState;

use crate::remote::backend::{Backend, BackendState};
use crate::remote::calls::{BackendCalls, tool_data};
use crate::remote::local_prefs::AxisLocalPrefs;

/// Local mode never writes the client file: a denial or an unreachable daemon is surfaced
/// to the UI, so preferences have exactly one home per mode.
/// Map Settings `gui.telemetry` mode string to canonical `vox_telemetry` `ConsentState` (`TELEM-01`).
#[must_use]
pub fn consent_state_for_gui_telemetry_mode(value: &str) -> ConsentState {
    match value.trim().to_ascii_lowercase().as_str() {
        "cloud" | "granted" => ConsentState::Granted,
        _ => ConsentState::Denied,
    }
}

/// Reconcile a persisted `gui.telemetry` preference with the SSOT `vox_telemetry::config::remote_consent()`.
#[must_use]
pub fn reconcile_gui_telemetry_pref(
    stored: Option<String>,
    consent: ConsentState,
) -> Option<String> {
    match consent {
        ConsentState::Granted => Some("cloud".to_string()),
        ConsentState::Denied => match stored.as_deref() {
            Some("off") => Some("off".to_string()),
            _ => Some("local".to_string()),
        },
        ConsentState::Unset => stored,
    }
}

pub(crate) async fn get_gui_preference_impl<B: BackendCalls>(
    b: &B,
    remote: bool,
    local: &AxisLocalPrefs,
    key: String,
) -> Result<Option<String>, String> {
    if remote {
        return local.get(&key);
    }
    let env = b
        .call_tool("vox_gui_preference_get", json!({ "key": key }))
        .await?;
    tool_data::<Option<String>>("vox_gui_preference_get", env)
}

pub(crate) async fn set_gui_preference_impl<B: BackendCalls>(
    b: &B,
    remote: bool,
    local: &AxisLocalPrefs,
    key: String,
    value: String,
) -> Result<(), String> {
    if remote {
        return local.set(&key, &value);
    }
    let env = b
        .call_tool(
            "vox_gui_preference_set",
            json!({ "key": key, "value": value }),
        )
        .await?;
    tool_data::<String>("vox_gui_preference_set", env).map(|_| ())
}

#[tauri::command]
pub async fn get_gui_preference(
    key: String,
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<BackendState>>,
) -> Result<Option<String>, String> {
    let local = AxisLocalPrefs::for_app(&app)?;
    let b = backend.current().await;
    let remote = matches!(b, Backend::Remote(_));
    let val = get_gui_preference_impl(&b, remote, &local, key.clone()).await?;
    if key == "gui.telemetry" {
        return Ok(reconcile_gui_telemetry_pref(
            val,
            vox_telemetry::config::remote_consent(),
        ));
    }
    Ok(val)
}

#[tauri::command]
pub async fn set_gui_preference(
    key: String,
    value: String,
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<BackendState>>,
) -> Result<(), String> {
    let local = AxisLocalPrefs::for_app(&app)?;
    let b = backend.current().await;
    let remote = matches!(b, Backend::Remote(_));
    set_gui_preference_impl(&b, remote, &local, key.clone(), value.clone()).await?;
    if key == "gui.telemetry" {
        let consent = consent_state_for_gui_telemetry_mode(&value);
        vox_telemetry::config::set_remote_consent(consent);
        if consent == ConsentState::Denied {
            crate::commands::telemetry::purge_all_pending_spools_best_effort();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::remote::calls::fake::FakeBackend;

    fn store(dir: &tempfile::TempDir) -> (AxisLocalPrefs, std::path::PathBuf) {
        let path = dir.path().join("axis-preferences.json");
        (AxisLocalPrefs::at(path.clone()), path)
    }

    #[tokio::test]
    async fn remote_mode_uses_only_the_client_store() {
        let dir = tempfile::tempdir().unwrap();
        let (local, _) = store(&dir);
        let b = FakeBackend::new();
        set_gui_preference_impl(&b, true, &local, "gui.theme".into(), "dark".into())
            .await
            .unwrap();
        let v = get_gui_preference_impl(&b, true, &local, "gui.theme".into())
            .await
            .unwrap();
        assert_eq!(v.as_deref(), Some("dark"));
        assert!(b.calls().is_empty());
    }

    #[tokio::test]
    async fn local_mode_goes_through_the_daemon_ops() {
        let dir = tempfile::tempdir().unwrap();
        let (local, path) = store(&dir);
        let b = FakeBackend::new()
            .on_tool(
                "vox_gui_preference_get",
                Ok(json!({"success": true, "data": "light"})),
            )
            .on_tool(
                "vox_gui_preference_set",
                Ok(json!({"success": true, "data": "gui.theme"})),
            );
        let v = get_gui_preference_impl(&b, false, &local, "gui.theme".into())
            .await
            .unwrap();
        assert_eq!(v.as_deref(), Some("light"));
        set_gui_preference_impl(&b, false, &local, "gui.theme".into(), "dark".into())
            .await
            .unwrap();
        let calls = b.calls();
        assert_eq!(calls[0].0, "tool:vox_gui_preference_get");
        assert_eq!(calls[1].0, "tool:vox_gui_preference_set");
        assert_eq!(calls[1].1, json!({"key": "gui.theme", "value": "dark"}));
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn local_mode_surfaces_denials_without_writing_the_client_file() {
        let dir = tempfile::tempdir().unwrap();
        let (local, path) = store(&dir);
        let denied = FakeBackend::new().on_tool(
            "vox_gui_preference_set",
            Ok(json!({"error": {"code": "tool_not_in_profile", "message": "not served"}})),
        );
        let e = set_gui_preference_impl(&denied, false, &local, "gui.theme".into(), "x".into())
            .await
            .unwrap_err();
        assert!(e.starts_with("tool_not_in_profile"), "{e}");
        assert!(!path.exists());

        let down =
            FakeBackend::new().on_tool("vox_gui_preference_set", Err("unreachable".to_string()));
        let e = set_gui_preference_impl(&down, false, &local, "gui.theme".into(), "x".into())
            .await
            .unwrap_err();
        assert_eq!(e, "unreachable");
        assert!(!path.exists());
    }

    #[test]
    fn preferences_module_has_no_direct_db_access() {
        let src = include_str!("preferences.rs");
        let (body, _) = src.split_once("#[cfg(test)]").unwrap();
        assert!(!body.contains("vox_db"));
    }

    #[test]
    fn gui_telemetry_mode_maps_and_reconciles_with_consent_state() {
        assert_eq!(
            consent_state_for_gui_telemetry_mode("cloud"),
            ConsentState::Granted
        );
        assert_eq!(
            consent_state_for_gui_telemetry_mode("local"),
            ConsentState::Denied
        );
        assert_eq!(
            consent_state_for_gui_telemetry_mode("off"),
            ConsentState::Denied
        );

        assert_eq!(
            reconcile_gui_telemetry_pref(Some("local".into()), ConsentState::Granted).as_deref(),
            Some("cloud")
        );
        assert_eq!(
            reconcile_gui_telemetry_pref(Some("cloud".into()), ConsentState::Denied).as_deref(),
            Some("local")
        );
        assert_eq!(
            reconcile_gui_telemetry_pref(Some("off".into()), ConsentState::Denied).as_deref(),
            Some("off")
        );
    }
}
