//! Typed MCP tools for One-Tab-Per-Project capsules, colocated `jj` workspace
//! status / operation restore, and pity-timer scheduler telemetry (`704-02`,
//! `CDX-03`).
//!
//! ## Security / Guard Policy (`CDX-03`)
//! - `vox_project_capsule_upsert`: registered in `permission-modes.v2.yaml` +
//!   `permission_modes.rs::RISK_CLASSES` as `class: mutating`,
//!   `reversible: true`, `always_requires_approval: true`, `floor: policy_grant`.
//!   Authenticated human GUI callers skip the HITL park; agent loops and
//!   untrusted external MCP callers always park on `[floor:policy_grant]`.
//! - `vox_jj_op_restore`: registered in `permission-modes.v2.yaml` +
//!   `permission_modes.rs::RISK_CLASSES` as `class: destructive`,
//!   `reversible: false`, `always_requires_approval: true` (always parks for
//!   human approval, even under `accept_all` or persisted allowlists).
//! - **`scope_guard::WRITE_TOOLS` & `lock_guard`:** Neither write tool is added
//!   to `scope_guard::WRITE_TOOLS` because neither accepts arbitrary
//!   caller-supplied `PATH_ARG_KEYS`: `vox_project_capsule_upsert` strictly
//!   enforces `[a-z0-9_-]` slug confinement inside `<VOX_HOME or ~/.vox>/projects/`,
//!   validates every repo binding root via `validate_live_capsule_bindings`,
//!   and `vox_jj_op_restore` operates repo-wide behind
//!   `always_requires_approval: true`. If any future variant accepts a file path
//!   argument, it MUST be added to `scope_guard::WRITE_TOOLS`.
//! - **`tool_aliases`:** Zero aliases exist in `tool_aliases_wire.rs` for any
//!   of these 5 canonical tool names so no alternate name can bypass the gate.

use crate::params::ToolResult;
use crate::server_state::ServerState;
use serde::{Deserialize, Serialize};
use vox_orchestrator::pity_dispatcher::PityQueueItemDto;
use vox_orchestrator::project_coordinator::{
    capsule_from_record, capsule_to_record, validate_live_capsule_bindings,
};
use vox_orchestrator::vcs_bridge;
use vox_orchestrator_types::pity_types::PitySchedulePolicy;
use vox_orchestrator_types::project_capsule::{ProjectCapsuleV1, validate_project_slug};
use vox_repository::ProjectCapsuleStore;

/// Wire payload returned by legacy single-repo `vox_jj_workspace_status` callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JjWorkspaceStatusDto {
    pub repo_root: String,
    pub feature_enabled: bool,
    pub change_id: Option<String>,
    pub commit_id: Option<String>,
    pub op_id: Option<String>,
    pub conflict_count: usize,
    pub message: Option<String>,
}

/// Wire slot returned inside `vox_jj_workspace_status` (`{ "workspaces": [...] }`).
/// Mirrors TypeScript `JjWorkspaceSlotDto` in `crates/vox-gui/ui/src/transport/projectTabsRpc.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JjWorkspaceSlotDto {
    pub project_id: String,
    pub repository_id: String,
    pub workspace_name: String,
    pub agent_slot: String,
    pub change_id: String,
    pub commit_id: String,
    pub op_id: String,
    pub freshness: String,
    pub conflict_count: usize,
    pub preview_port: Option<u16>,
    pub target_slot: Option<String>,
    pub dag_nodes: Vec<serde_json::Value>,
}

/// Wire payload returned by `vox_scheduler_queue_status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchedulerQueueStatusDto {
    pub policy: PitySchedulePolicy,
    pub pending_count: usize,
    pub items: Vec<PityQueueItemDto>,
    pub foreground_share_pct: f32,
    pub active_local_model: Option<String>,
}

fn validate_op_hex(op_id: &str) -> Result<String, String> {
    let trimmed = op_id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || !trimmed.len().is_multiple_of(2) {
        return Err("op_id must be a non-empty even-length hex string (2..=128 chars)".to_owned());
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("op_id must be hexadecimal: '{trimmed}'"));
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn project_capsule_list_from_stores(
    user_store: &ProjectCapsuleStore,
    legacy_store: &ProjectCapsuleStore,
) -> String {
    let mut records = match user_store.list() {
        Ok(r) => r,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    let mut seen_slugs: std::collections::HashSet<String> =
        records.iter().map(|r| r.slug.clone()).collect();
    if let Ok(legacy_records) = legacy_store.list() {
        for rec in legacy_records {
            if seen_slugs.contains(&rec.slug) {
                continue;
            }
            match capsule_from_record(rec.clone()) {
                Ok(cap) => {
                    if let Err(e) = validate_live_capsule_bindings(&cap) {
                        tracing::warn!(
                            slug = %rec.slug,
                            error = %e,
                            "skipping legacy workspace capsule with invalid repo bindings"
                        );
                        continue;
                    }
                    seen_slugs.insert(rec.slug.clone());
                    records.push(rec);
                }
                Err(e) => {
                    tracing::warn!(
                        slug = %rec.slug,
                        error = %e,
                        "skipping invalid legacy workspace capsule manifest"
                    );
                }
            }
        }
    }
    records.sort_by(|a, b| a.slug.cmp(&b.slug));
    let mut capsules = Vec::with_capacity(records.len());
    for rec in records {
        match capsule_from_record(rec) {
            Ok(c) => capsules.push(c),
            Err(e) => {
                return ToolResult::<()>::err(format!("invalid capsule manifest: {e}")).to_json();
            }
        }
    }
    ToolResult::ok(serde_json::json!({ "capsules": capsules })).to_json()
}

/// List all validated [`ProjectCapsuleV1`] manifests under `<VOX_HOME or ~/.vox>/projects/`,
/// merging any valid legacy manifests under `<repo_root>/.vox/projects/` whose slug is not yet
/// present in the user projects directory.
pub async fn project_capsule_list(state: &ServerState) -> String {
    let (user_store, legacy_store) = crate::effective_repo::user_and_legacy_stores(state);
    project_capsule_list_from_stores(&user_store, &legacy_store)
}

/// Validate canonicalized capsule repository roots against an optional remote
/// operator allowlist. When `allowlist_roots` is `Some`, every canonical root
/// must reside inside at least one canonicalized allowlist directory; empty or
/// wholly-invalid allowlists fail closed.
fn validate_remote_capsule_allowlist_roots(
    canon_roots: &[std::path::PathBuf],
    allowlist_roots: Option<&[std::path::PathBuf]>,
) -> Result<(), String> {
    let Some(allowed) = allowlist_roots else {
        if crate::caller_role::in_human_remote_operator() {
            return Err(
                "remote capsule upsert requires a configured repository allowlist".to_owned(),
            );
        }
        return Ok(());
    };
    if allowed.is_empty() {
        return Err(
            "remote capsule upsert allowlist is empty; no repository roots are permitted"
                .to_owned(),
        );
    }
    let canon_allowed: Vec<std::path::PathBuf> = allowed
        .iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .collect();
    if canon_allowed.is_empty() {
        return Err(
            "remote capsule upsert allowlist contains no valid canonical directories".to_owned(),
        );
    }
    for root in canon_roots {
        let canonical = std::fs::canonicalize(root).map_err(|e| {
            format!(
                "remote capsule root '{}' cannot be canonicalized: {e}",
                root.display()
            )
        })?;
        if !canon_allowed.iter().any(|base| canonical.starts_with(base)) {
            return Err(format!(
                "remote capsule root '{}' is outside the configured allowlist",
                canonical.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
fn project_capsule_upsert_in_store(store: &ProjectCapsuleStore, args: serde_json::Value) -> String {
    project_capsule_upsert_in_store_with_allowlist(store, args, None)
}

fn project_capsule_upsert_in_store_with_allowlist(
    store: &ProjectCapsuleStore,
    args: serde_json::Value,
    allowlist_roots: Option<&[std::path::PathBuf]>,
) -> String {
    let mut capsule: ProjectCapsuleV1 = match serde_json::from_value(args) {
        Ok(c) => c,
        Err(e) => return ToolResult::<()>::err(format!("invalid capsule payload: {e}")).to_json(),
    };
    if let Err(e) = validate_project_slug(&capsule.slug) {
        return ToolResult::<()>::err(e).to_json();
    }
    if let Err(e) = validate_project_slug(&capsule.project_id.0) {
        return ToolResult::<()>::err(e).to_json();
    }
    let canon_roots = match validate_live_capsule_bindings(&capsule) {
        Ok(roots) => roots,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    if crate::caller_role::in_human_remote_operator() {
        if let Err(e) = validate_remote_capsule_allowlist_roots(&canon_roots, allowlist_roots) {
            return ToolResult::<()>::err(e).to_json();
        }
    }
    for (binding, canon_root) in capsule.repo_bindings.iter_mut().zip(canon_roots) {
        binding.root_path = canon_root;
    }
    let rec = capsule_to_record(&capsule);
    if let Err(e) = capsule_from_record(rec.clone()) {
        return ToolResult::<()>::err(e.to_string()).to_json();
    }
    match store.save(&rec) {
        Ok(path) => ToolResult::ok(serde_json::json!({
            "slug": capsule.slug,
            "path": path.display().to_string(),
        }))
        .to_json(),
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

/// Persist a validated [`ProjectCapsuleV1`] inside `<VOX_HOME or ~/.vox>/projects/<slug>.json`.
/// Remote human operators (`CallerOrigin::HumanRemoteOperator`) are confined to the server's
/// canonical repository root unless a narrower allowlist is explicitly supplied.
pub async fn project_capsule_upsert(state: &ServerState, args: serde_json::Value) -> String {
    let store = ProjectCapsuleStore::for_user_projects_dir(
        vox_config::paths::dot_vox_user_dir().join("projects"),
    );
    let remote_allowlist = if crate::caller_role::in_human_remote_operator() {
        Some(vec![state.repository.root.clone()])
    } else {
        None
    };
    project_capsule_upsert_in_store_with_allowlist(&store, args, remote_allowlist.as_deref())
}

/// Return read-only Jujutsu workspace status slots across matching capsule bindings
/// (or a single default slot for `active_effective_repo(state)` when no capsules exist).
pub async fn jj_workspace_status(state: &ServerState, args: serde_json::Value) -> String {
    let project_filter = args
        .get("project_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let repo_filter = args
        .get("repository_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let (user_store, legacy_store) = crate::effective_repo::user_and_legacy_stores(state);
    let capsules =
        match crate::effective_repo::load_capsules_from_stores(&user_store, &legacy_store) {
            Ok(c) => c,
            Err(e) => return ToolResult::<()>::err(e).to_json(),
        };

    let mut targets: Vec<(String, String, String, String, std::path::PathBuf)> = Vec::new();
    for cap in &capsules {
        if let Some(pid) = project_filter {
            if cap.project_id.0 != pid && cap.slug != pid {
                continue;
            }
        }
        for binding in &cap.repo_bindings {
            if let Some(rid) = repo_filter {
                if binding.repository_id != rid {
                    continue;
                }
            }
            let canon_root = match vox_repository::validate_capsule_repo_root(&binding.root_path) {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(
                        project_id = %cap.project_id.0,
                        repository_id = %binding.repository_id,
                        root_path = %binding.root_path.display(),
                        error = %e,
                        "skipping capsule repo binding with invalid root_path"
                    );
                    continue;
                }
            };
            targets.push((
                cap.project_id.0.clone(),
                binding.repository_id.clone(),
                format!("{}/{}", cap.project_id.0, binding.repository_id),
                binding.integration_bookmark.clone(),
                canon_root,
            ));
        }
    }

    if targets.is_empty() {
        let effective = crate::effective_repo::active_effective_repo(state);
        if let Some(pid) = project_filter {
            if effective.project_id.as_deref() != Some(pid) {
                return ToolResult::<()>::err(format!("unregistered project_id: '{pid}'"))
                    .to_json();
            }
        }
        if let Some(rid) = repo_filter {
            if effective.repository_id != rid {
                return ToolResult::<()>::err(format!("unregistered repository_id: '{rid}'"))
                    .to_json();
            }
        }
        targets.push((
            effective.project_id.unwrap_or_else(|| "default".to_owned()),
            effective.repository_id,
            "default".to_owned(),
            "default".to_owned(),
            effective.repo_root,
        ));
    }

    let mut slots = Vec::with_capacity(targets.len());
    for (project_id, repository_id, workspace_name, agent_slot, binding_root) in targets {
        let probe = vcs_bridge::probe_workspace_status(&binding_root).await;
        let freshness = if probe.conflict_count > 0 {
            "conflict"
        } else if probe.change_id.is_some() {
            "fresh"
        } else {
            "stale"
        }
        .to_owned();
        slots.push(JjWorkspaceSlotDto {
            project_id,
            repository_id,
            workspace_name,
            agent_slot,
            change_id: probe.change_id.unwrap_or_default(),
            commit_id: probe.commit_id.unwrap_or_default(),
            op_id: probe.op_id.unwrap_or_default(),
            freshness,
            conflict_count: probe.conflict_count,
            preview_port: None,
            target_slot: None,
            dag_nodes: Vec::new(),
        });
    }
    ToolResult::ok(serde_json::json!({ "workspaces": slots })).to_json()
}

/// Restore a Jujutsu operation checkpoint across the target registered repository working copy.
/// Always gated behind `always_requires_approval: true` AND `HISTORY_REWRITE_TOOLS` floor.
pub async fn jj_op_restore(state: &ServerState, args: serde_json::Value) -> String {
    let project_id = args
        .get("project_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let repository_id = args
        .get("repository_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let effective =
        match crate::effective_repo::resolve_effective_repo(state, project_id, repository_id, None)
        {
            Ok(ctx) => ctx,
            Err(e) => return ToolResult::<()>::err(e).to_json(),
        };
    if let Some(denial) =
        crate::effective_repo::check_readonly_denial("vox_jj_op_restore", &args, &effective)
    {
        return ToolResult::<()>::err(denial).to_json();
    }
    let raw_op = args.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
    let op_hex = match validate_op_hex(raw_op) {
        Ok(h) => h,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    match vcs_bridge::restore_checkpoint(&effective.repo_root, &op_hex).await {
        Ok(meta) => ToolResult::ok(serde_json::json!({
            "restored": true,
            "repository_id": effective.repository_id,
            "op_id": op_hex,
            "revision": serde_json::to_value(meta).unwrap_or(serde_json::Value::Null),
        }))
        .to_json(),
        Err(e) => ToolResult::<()>::err(e.to_string()).to_json(),
    }
}

/// Return read-only pity-timer scheduler policy and active queue score breakdowns.
pub async fn scheduler_queue_status(state: &ServerState, _args: serde_json::Value) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let snap = state.orchestrator.pity_scheduler_snapshot(now_ms);
    let dto = SchedulerQueueStatusDto {
        policy: snap.policy,
        pending_count: snap.pending_count,
        items: snap.items,
        foreground_share_pct: snap.foreground_share_pct,
        active_local_model: snap.active_local_model,
    };
    ToolResult::ok(dto).to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::floor_gate::plan_gate;
    use crate::permission_modes::PermissionMode;
    use std::path::Path;

    #[test]
    fn op_hex_and_slug_validation_fail_closed() {
        assert!(validate_op_hex("deadbeef0123").is_ok());
        assert!(validate_op_hex("").is_err());
        assert!(validate_op_hex("../bad").is_err());
        assert!(validate_op_hex("zzzz").is_err());
        assert!(validate_project_slug("../escape").is_err());
        assert!(validate_project_slug("alpha-1_ok").is_ok());
    }

    #[test]
    fn hitl_gates_block_op_restore_even_under_accept_all_and_upsert_under_ask() {
        use vox_orchestrator::oversight::floor::FloorCategory;

        let root = Path::new(".");
        let restore_args = serde_json::json!({ "op_id": "deadbeef" });
        let gate_restore = plan_gate(
            "vox_jj_op_restore",
            &restore_args,
            root,
            PermissionMode::AcceptAll,
        );
        assert!(gate_restore.gated);
        assert!(
            !gate_restore.mode_auto_approved,
            "vox_jj_op_restore must NEVER auto-approve even under AcceptAll"
        );
        assert!(!gate_restore.allowlist_eligible);

        let upsert_args = serde_json::json!({ "slug": "alpha" });
        for mode in [
            PermissionMode::Ask,
            PermissionMode::AcceptEdits,
            PermissionMode::AcceptAll,
        ] {
            let gate = plan_gate("vox_project_capsule_upsert", &upsert_args, root, mode);
            assert!(gate.gated);
            assert_eq!(gate.floor, Some(FloorCategory::PolicyGrant));
            assert!(
                !gate.mode_auto_approved,
                "vox_project_capsule_upsert must NOT auto-approve under {mode:?}"
            );
            assert!(!gate.allowlist_eligible);
        }
    }

    fn capsule_payload(slug: &str, bindings: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "project_id": slug,
            "slug": slug,
            "display_name": "Alpha",
            "priority_tier": "foreground_interactive",
            "repo_bindings": bindings,
            "scoped_instructions": "Stay focused",
            "pinned_kb_shards": [],
            "protected_bookmarks": ["main"],
            "created_at_ms": 1_700_000_000_000u64,
            "archived": false
        })
    }

    #[test]
    fn project_capsule_upsert_rejects_unsafe_and_invalid_roots_and_accepts_git_repo() {
        let legacy_root = tempfile::tempdir().expect("legacy repo root tempdir");
        let vox_home = tempfile::tempdir().expect("vox home tempdir");
        let user_store =
            ProjectCapsuleStore::for_user_projects_dir(vox_home.path().join("projects"));
        let legacy_store = ProjectCapsuleStore::for_workspace_root(legacy_root.path());

        // 1. /etc rejected
        let etc_payload = capsule_payload(
            "bad-etc",
            serde_json::json!([{
                "repository_id": "etc",
                "root_path": "/etc",
                "access_mode": "read_only",
                "integration_bookmark": "main",
                "verification_cmd": null
            }]),
        );
        let etc_res: serde_json::Value =
            serde_json::from_str(&project_capsule_upsert_in_store(&user_store, etc_payload))
                .expect("valid json");
        assert_eq!(etc_res["success"].as_bool(), Some(false));

        // 2. Empty repo_bindings rejected
        let empty_payload = capsule_payload("bad-empty", serde_json::json!([]));
        let empty_res: serde_json::Value =
            serde_json::from_str(&project_capsule_upsert_in_store(&user_store, empty_payload))
                .expect("valid json");
        assert_eq!(empty_res["success"].as_bool(), Some(false));

        // 3. Non-repo tempdir rejected
        let non_repo = tempfile::tempdir().expect("non-repo tempdir");
        let non_repo_payload = capsule_payload(
            "bad-nonrepo",
            serde_json::json!([{
                "repository_id": "nonrepo",
                "root_path": non_repo.path(),
                "access_mode": "workspace_isolated",
                "integration_bookmark": "main",
                "verification_cmd": null
            }]),
        );
        let non_repo_res: serde_json::Value = serde_json::from_str(
            &project_capsule_upsert_in_store(&user_store, non_repo_payload),
        )
        .expect("valid json");
        assert_eq!(non_repo_res["success"].as_bool(), Some(false));

        // 4. Real .git tempdir accepted and saved canonically under projects/<slug>.json
        let valid_repo = tempfile::tempdir().expect("valid repo tempdir");
        std::fs::create_dir_all(valid_repo.path().join(".git")).expect("create .git dir");
        let ok_payload = capsule_payload(
            "good-alpha",
            serde_json::json!([{
                "repository_id": "alpha",
                "root_path": valid_repo.path(),
                "access_mode": "workspace_isolated",
                "integration_bookmark": "main",
                "verification_cmd": null
            }]),
        );
        let ok_res: serde_json::Value =
            serde_json::from_str(&project_capsule_upsert_in_store(&user_store, ok_payload))
                .expect("valid json");
        assert_eq!(ok_res["success"].as_bool(), Some(true), "got: {ok_res}");
        let expected_path = vox_home.path().join("projects").join("good-alpha.json");
        assert!(
            expected_path.is_file(),
            "expected {}",
            expected_path.display()
        );
        let saved = user_store.load("good-alpha").expect("load saved capsule");
        assert_eq!(
            saved.repo_bindings[0].root_path,
            std::fs::canonicalize(valid_repo.path()).expect("canon repo")
        );

        // 5. Invalid legacy manifest is skipped; valid legacy manifest is merged
        let valid_legacy_repo = tempfile::tempdir().expect("valid legacy repo");
        std::fs::create_dir_all(valid_legacy_repo.path().join(".git")).expect("create .git dir");
        let bad_legacy_rec = vox_repository::CapsuleManifestRecord {
            project_id: "legacy-bad".to_owned(),
            slug: "legacy-bad".to_owned(),
            display_name: "Legacy Bad".to_owned(),
            priority_tier: "active_background".to_owned(),
            repo_bindings: vec![],
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
            protected_bookmarks: vec!["main".to_owned()],
            created_at_ms: 1_700_000_000_001u64,
            archived: false,
        };
        legacy_store.save(&bad_legacy_rec).expect("save bad legacy");
        let legacy_rec = vox_repository::CapsuleManifestRecord {
            project_id: "legacy-one".to_owned(),
            slug: "legacy-one".to_owned(),
            display_name: "Legacy".to_owned(),
            priority_tier: "active_background".to_owned(),
            repo_bindings: vec![vox_repository::RepoBindingRecord {
                repository_id: "leg".to_owned(),
                root_path: valid_legacy_repo.path().to_path_buf(),
                access_mode: "workspace_isolated".to_owned(),
                integration_bookmark: "main".to_owned(),
                verification_cmd: None,
            }],
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
            protected_bookmarks: vec!["main".to_owned()],
            created_at_ms: 1_700_000_000_002u64,
            archived: false,
        };
        legacy_store.save(&legacy_rec).expect("save legacy");
        let list_res: serde_json::Value = serde_json::from_str(&project_capsule_list_from_stores(
            &user_store,
            &legacy_store,
        ))
        .expect("valid json");
        assert_eq!(list_res["success"].as_bool(), Some(true));
        let slugs: Vec<&str> = list_res["data"]["capsules"]
            .as_array()
            .expect("capsules array")
            .iter()
            .filter_map(|c| c["slug"].as_str())
            .collect();
        assert_eq!(slugs, vec!["good-alpha", "legacy-one"]);
    }

    #[test]
    fn no_tool_aliases_bypass_canonical_names() {
        for name in [
            "vox_project_capsule_list",
            "vox_project_capsule_upsert",
            "vox_jj_workspace_status",
            "vox_jj_op_restore",
            "vox_scheduler_queue_status",
        ] {
            assert_eq!(crate::tool_aliases::canonical_tool_name(name), name);
        }
    }

    #[test]
    fn status_dto_serializes_cleanly() {
        let dto = SchedulerQueueStatusDto {
            policy: PitySchedulePolicy::default(),
            pending_count: 0,
            items: Vec::new(),
            foreground_share_pct: 0.0,
            active_local_model: None,
        };
        let s = serde_json::to_string(&dto).unwrap();
        let back: SchedulerQueueStatusDto = serde_json::from_str(&s).unwrap();
        assert_eq!(back.pending_count, 0);
        assert_eq!(back.policy.starvation_ceiling_ms, 15_000);
        assert_eq!(back.foreground_share_pct, 0.0);
        assert!(back.active_local_model.is_none());
    }

    #[tokio::test]
    async fn scheduler_queue_status_reads_live_orchestrator_pity_snapshot() {
        let state = ServerState::new_test().await;
        state
            .orchestrator
            .spawn_agent("pity-worker")
            .expect("spawn agent");
        state
            .orchestrator
            .submit_task(
                "live-pity-task",
                vec![],
                Some(vox_orchestrator::TaskPriority::Background),
                None,
                None,
            )
            .await
            .expect("submit task");

        let raw = scheduler_queue_status(&state, serde_json::json!({})).await;
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(parsed["success"].as_bool(), Some(true));
        let data = &parsed["data"];
        assert_eq!(data["pending_count"].as_u64(), Some(1));
        let items = data["items"].as_array().expect("items array");
        assert_eq!(items.len(), 1);
        assert!(items[0]["task_id"].as_str().is_some());
        assert!(items[0]["agent_source"].as_str().is_some());
        assert!(items[0]["breakdown"]["total_score"].as_f64().is_some());
        assert!(data["foreground_share_pct"].as_f64().is_some());
    }

    #[test]
    fn jj_workspace_status_dto_round_trips() {
        let dto = JjWorkspaceStatusDto {
            repo_root: "/tmp/repo".into(),
            feature_enabled: false,
            change_id: None,
            commit_id: None,
            op_id: None,
            conflict_count: 0,
            message: Some("disabled".into()),
        };
        let s = serde_json::to_string(&dto).unwrap();
        let back: JjWorkspaceStatusDto = serde_json::from_str(&s).unwrap();
        assert_eq!(back, dto);
    }

    #[test]
    fn jj_workspace_slot_dto_matches_ts_wire_shape() {
        let slot = JjWorkspaceSlotDto {
            project_id: "alpha".into(),
            repository_id: "repo-a".into(),
            workspace_name: "alpha/repo-a".into(),
            agent_slot: "main".into(),
            change_id: "chg".into(),
            commit_id: "cmt".into(),
            op_id: "op".into(),
            freshness: "fresh".into(),
            conflict_count: 0,
            preview_port: None,
            target_slot: None,
            dag_nodes: Vec::new(),
        };
        let v = serde_json::to_value(&slot).unwrap();
        for key in [
            "project_id",
            "repository_id",
            "workspace_name",
            "agent_slot",
            "change_id",
            "commit_id",
            "op_id",
            "freshness",
            "conflict_count",
            "preview_port",
            "target_slot",
            "dag_nodes",
        ] {
            assert!(v.get(key).is_some(), "missing key {key}");
        }
        let back: JjWorkspaceSlotDto = serde_json::from_value(v).unwrap();
        assert_eq!(back, slot);
    }

    #[tokio::test]
    async fn jj_workspace_status_returns_default_slot_and_op_restore_rejects_unregistered() {
        let state = ServerState::new_test().await;
        let raw = jj_workspace_status(&state, serde_json::json!({})).await;
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(parsed["success"].as_bool(), Some(true), "{parsed}");
        let slots = parsed["data"]["workspaces"]
            .as_array()
            .expect("workspaces array");
        assert_eq!(slots.len(), 1);
        assert_eq!(
            slots[0]["repository_id"].as_str(),
            Some(state.repository.repository_id.as_str())
        );

        let bad_restore = jj_op_restore(
            &state,
            serde_json::json!({ "repository_id": "unregistered-repo", "op_id": "deadbeef" }),
        )
        .await;
        let bad_parsed: serde_json::Value = serde_json::from_str(&bad_restore).expect("valid json");
        assert_eq!(bad_parsed["success"].as_bool(), Some(false));
    }

    #[tokio::test]
    async fn remote_capsule_allowlist_allows_inside_and_rejects_outside_roots() {
        let allowed_dir = tempfile::tempdir().expect("allowed root tempdir");
        let inside_repo = allowed_dir.path().join("repo-in");
        std::fs::create_dir_all(inside_repo.join(".git")).expect("create inside .git");
        let canon_inside = std::fs::canonicalize(&inside_repo).expect("canon inside");

        let outside_dir = tempfile::tempdir().expect("outside root tempdir");
        let outside_repo = outside_dir.path().join("repo-out");
        std::fs::create_dir_all(outside_repo.join(".git")).expect("create outside .git");
        let canon_outside = std::fs::canonicalize(&outside_repo).expect("canon outside");

        let allowlist = vec![allowed_dir.path().to_path_buf()];

        assert!(validate_remote_capsule_allowlist_roots(&[canon_inside.clone()], None).is_ok());
        assert!(
            validate_remote_capsule_allowlist_roots(&[canon_inside.clone()], Some(&allowlist))
                .is_ok()
        );
        assert!(
            validate_remote_capsule_allowlist_roots(&[canon_outside.clone()], Some(&allowlist))
                .is_err()
        );
        assert!(validate_remote_capsule_allowlist_roots(&[canon_inside], Some(&[])).is_err());

        let vox_home = tempfile::tempdir().expect("vox home tempdir");
        let store = ProjectCapsuleStore::for_user_projects_dir(vox_home.path().join("projects"));
        let inside_payload = capsule_payload(
            "remote-ok",
            serde_json::json!([{
                "repository_id": "in",
                "root_path": inside_repo,
                "access_mode": "workspace_isolated",
                "integration_bookmark": "main",
                "verification_cmd": null
            }]),
        );
        let outside_payload = capsule_payload(
            "remote-denied",
            serde_json::json!([{
                "repository_id": "out",
                "root_path": outside_repo,
                "access_mode": "workspace_isolated",
                "integration_bookmark": "main",
                "verification_cmd": null
            }]),
        );

        let (ok_raw, err_raw, missing_allowlist_raw) =
            crate::caller_role::with_human_remote_operator(async {
                let ok_raw = project_capsule_upsert_in_store_with_allowlist(
                    &store,
                    inside_payload,
                    Some(&allowlist),
                );
                let err_raw = project_capsule_upsert_in_store_with_allowlist(
                    &store,
                    outside_payload.clone(),
                    Some(&allowlist),
                );
                let missing_allowlist_raw =
                    project_capsule_upsert_in_store(&store, outside_payload);
                (ok_raw, err_raw, missing_allowlist_raw)
            })
            .await;

        let ok_val: serde_json::Value = serde_json::from_str(&ok_raw).expect("ok json");
        let err_val: serde_json::Value = serde_json::from_str(&err_raw).expect("err json");
        let missing_val: serde_json::Value =
            serde_json::from_str(&missing_allowlist_raw).expect("missing allowlist json");
        assert_eq!(ok_val["success"].as_bool(), Some(true), "got: {ok_val}");
        assert_eq!(err_val["success"].as_bool(), Some(false), "got: {err_val}");
        assert_eq!(
            missing_val["success"].as_bool(),
            Some(false),
            "missing allowlist must fail closed: {missing_val}"
        );
    }
}
