//! Per-call effective repository context for multi-repo Project Capsules (`CDX-02`).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use vox_orchestrator::project_coordinator::{capsule_from_record, validate_live_capsule_bindings};
use vox_orchestrator_types::project_capsule::{CapsuleRepoMode, ProjectCapsuleV1};
use vox_repository::{ProjectCapsuleStore, validate_capsule_repo_root};

use crate::server_state::ServerState;

/// Effective repository binding scoped to the active MCP tool invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveRepoContext {
    pub project_id: Option<String>,
    pub repository_id: String,
    pub repo_root: PathBuf,
    pub access_mode: CapsuleRepoMode,
    pub scoped_instructions: String,
    pub pinned_kb_shards: Vec<String>,
}

tokio::task_local! {
    /// Task-local effective repository context set by `dispatch.rs` for each tool call.
    pub(crate) static CURRENT_EFFECTIVE_REPO: EffectiveRepoContext;
}

pub(crate) fn canon_or_self(root: &Path) -> PathBuf {
    root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
}

fn fallback_ctx(repo_id: &str, root: PathBuf) -> EffectiveRepoContext {
    EffectiveRepoContext {
        project_id: None,
        repository_id: repo_id.to_owned(),
        repo_root: root,
        access_mode: CapsuleRepoMode::WorkspaceIsolated,
        scoped_instructions: String::new(),
        pinned_kb_shards: Vec::new(),
    }
}

/// Return the active task-local [`EffectiveRepoContext`], or fall back to `state.repository`.
#[must_use]
pub fn active_effective_repo(state: &ServerState) -> EffectiveRepoContext {
    CURRENT_EFFECTIVE_REPO
        .try_with(Clone::clone)
        .ok()
        .unwrap_or_else(|| {
            fallback_ctx(
                &state.repository.repository_id,
                canon_or_self(&state.repository.root),
            )
        })
}

/// Open the user-level projects store and the legacy workspace-scoped store.
pub(crate) fn user_and_legacy_stores(
    state: &ServerState,
) -> (ProjectCapsuleStore, ProjectCapsuleStore) {
    let dir = vox_config::paths::dot_vox_user_dir().join("projects");
    (
        ProjectCapsuleStore::for_user_projects_dir(dir),
        ProjectCapsuleStore::for_workspace_root(&state.repository.root),
    )
}

/// Load validated capsules from user + legacy stores (user store wins on slug collisions).
pub(crate) fn load_capsules_from_stores(
    user_store: &ProjectCapsuleStore,
    legacy_store: &ProjectCapsuleStore,
) -> Result<Vec<ProjectCapsuleV1>, String> {
    let mut records = user_store.list()?;
    let mut seen: HashSet<String> = records.iter().map(|r| r.slug.clone()).collect();
    match legacy_store.list() {
        Ok(legacy) => {
            for rec in legacy {
                if seen.contains(&rec.slug) {
                    continue;
                }
                match capsule_from_record(rec.clone()) {
                    Ok(c) => match validate_live_capsule_bindings(&c) {
                        Ok(_) => {
                            seen.insert(rec.slug.clone());
                            records.push(rec);
                        }
                        Err(e) => {
                            tracing::warn!(
                                slug = %rec.slug,
                                error = %e,
                                "skipping legacy capsule with invalid repo bindings"
                            );
                        }
                    },
                    Err(e) => {
                        tracing::warn!(
                            slug = %rec.slug,
                            error = %e,
                            "skipping invalid legacy capsule manifest"
                        );
                    }
                }
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "failed to read legacy capsule store");
        }
    }
    records.sort_by(|a, b| a.slug.cmp(&b.slug));
    let mut capsules = Vec::with_capacity(records.len());
    for rec in records {
        match capsule_from_record(rec) {
            Ok(c) => capsules.push(c),
            Err(e) => {
                tracing::warn!(error = %e, "skipping invalid capsule manifest");
            }
        }
    }
    Ok(capsules)
}

fn norm_opt(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}

fn within(req: &Path, base: &Path) -> bool {
    req == base || req.starts_with(base)
}

fn checked_canon(raw: &str) -> Result<PathBuf, String> {
    if Path::new(raw)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("invalid repo_root: parent directory traversal is forbidden".to_owned());
    }
    Path::new(raw)
        .canonicalize()
        .map_err(|e| format!("invalid repo_root '{raw}': {e}"))
}

fn binding_ctx(
    cap: &ProjectCapsuleV1,
    idx: usize,
    override_root: Option<&Path>,
) -> Result<EffectiveRepoContext, String> {
    let b = cap
        .repo_bindings
        .get(idx)
        .ok_or_else(|| format!("capsule '{}' has no matching repo binding", cap.slug))?;
    let canon = validate_capsule_repo_root(&b.root_path).map_err(|e| {
        format!(
            "invalid capsule repo binding '{}' in '{}': {e}",
            b.repository_id, cap.project_id.0
        )
    })?;
    let repo_root = match override_root {
        Some(r) if within(r, &canon) => r.to_path_buf(),
        Some(r) => {
            return Err(format!(
                "repo_root '{}' escapes binding '{}'",
                r.display(),
                b.repository_id
            ));
        }
        None => canon,
    };
    Ok(EffectiveRepoContext {
        project_id: Some(cap.project_id.0.clone()),
        repository_id: b.repository_id.clone(),
        repo_root,
        access_mode: b.access_mode,
        scoped_instructions: cap.scoped_instructions.clone(),
        pinned_kb_shards: cap.pinned_kb_shards.clone(),
    })
}

/// Resolve an [`EffectiveRepoContext`] against explicit user + legacy capsule stores.
pub fn resolve_effective_repo_from_stores(
    server_root: &Path,
    server_repo_id: &str,
    user_store: &ProjectCapsuleStore,
    legacy_store: &ProjectCapsuleStore,
    project_id: Option<&str>,
    repository_id: Option<&str>,
    explicit_repo_root: Option<&str>,
) -> Result<EffectiveRepoContext, String> {
    let (pid, rid, raw_root) = (
        norm_opt(project_id),
        norm_opt(repository_id),
        norm_opt(explicit_repo_root),
    );
    let fallback_root = canon_or_self(server_root);
    if pid.is_none() && rid.is_none() && raw_root.is_none() {
        return Ok(fallback_ctx(server_repo_id, fallback_root));
    }
    let req = raw_root.map(checked_canon).transpose()?;
    let caps = load_capsules_from_stores(user_store, legacy_store)?;
    let root_matches = |b: &vox_orchestrator_types::project_capsule::ProjectRepoBinding,
                        p: &Path| {
        validate_capsule_repo_root(&b.root_path).is_ok_and(|c| within(p, &c))
    };

    if let Some(pid) = pid {
        let cap = caps
            .iter()
            .find(|c| c.project_id.0 == pid || c.slug == pid)
            .ok_or_else(|| format!("unregistered project_id: '{pid}'"))?;
        let idx = match (rid, req.as_deref()) {
            (Some(r), _) => cap
                .repo_bindings
                .iter()
                .position(|b| b.repository_id == r)
                .ok_or_else(|| format!("repository_id '{r}' not bound in project '{pid}'"))?,
            (None, Some(p)) => cap
                .repo_bindings
                .iter()
                .position(|b| root_matches(b, p))
                .ok_or_else(|| format!("repo_root '{}' not bound in '{pid}'", p.display()))?,
            (None, None) if !cap.repo_bindings.is_empty() => 0,
            (None, None) => return Err(format!("project '{pid}' has no repo bindings")),
        };
        return binding_ctx(cap, idx, req.as_deref());
    }
    if let Some(rid) = rid {
        let mut matches: Vec<(&ProjectCapsuleV1, usize, PathBuf)> = Vec::new();
        for cap in caps.iter().filter(|c| !c.archived) {
            for (i, b) in cap.repo_bindings.iter().enumerate() {
                if b.repository_id == rid {
                    let canon = validate_capsule_repo_root(&b.root_path).map_err(|e| {
                        format!(
                            "invalid capsule repo binding '{}' in '{}': {e}",
                            b.repository_id, cap.project_id.0
                        )
                    })?;
                    matches.push((cap, i, canon));
                }
            }
        }
        if !matches.is_empty() {
            let first_root = &matches[0].2;
            if let Some((other_cap, _, other_root)) =
                matches.iter().find(|(_, _, r)| r != first_root)
            {
                return Err(format!(
                    "CONFLICTING_REPO_BINDINGS: repository_id '{rid}' is bound to different roots ('{}' in '{}' vs '{}' in '{}')",
                    first_root.display(),
                    matches[0].0.project_id.0,
                    other_root.display(),
                    other_cap.project_id.0,
                ));
            }
            let any_readonly = matches
                .iter()
                .any(|(c, i, _)| c.repo_bindings[*i].access_mode == CapsuleRepoMode::ReadOnly);
            let (cap, idx, _) = matches[0];
            let mut ctx = binding_ctx(cap, idx, req.as_deref())?;
            if any_readonly {
                ctx.access_mode = CapsuleRepoMode::ReadOnly;
            }
            return Ok(ctx);
        }
        if rid == server_repo_id {
            return match req {
                Some(r) if within(&r, &fallback_root) => Ok(fallback_ctx(server_repo_id, r)),
                Some(r) => Err(format!("repo_root '{}' escapes server root", r.display())),
                None => Ok(fallback_ctx(server_repo_id, fallback_root)),
            };
        }
        return Err(format!("unregistered repository_id: '{rid}'"));
    }
    let req = req.expect("one selector is Some");
    let mut best_depth: usize = 0;
    let mut best_matches: Vec<(&ProjectCapsuleV1, usize, PathBuf)> = Vec::new();
    for cap in caps.iter().filter(|c| !c.archived) {
        for (i, b) in cap.repo_bindings.iter().enumerate() {
            let Ok(canon) = validate_capsule_repo_root(&b.root_path) else {
                continue;
            };
            if !within(&req, &canon) {
                continue;
            }
            let depth = canon.components().count();
            if depth > best_depth {
                best_depth = depth;
                best_matches.clear();
                best_matches.push((cap, i, canon));
            } else if depth == best_depth {
                best_matches.push((cap, i, canon));
            }
        }
    }
    if !best_matches.is_empty() {
        let any_readonly = best_matches
            .iter()
            .any(|(c, i, _)| c.repo_bindings[*i].access_mode == CapsuleRepoMode::ReadOnly);
        let (cap, idx, _) = best_matches[0];
        let mut ctx = binding_ctx(cap, idx, Some(&req))?;
        if any_readonly {
            ctx.access_mode = CapsuleRepoMode::ReadOnly;
        }
        return Ok(ctx);
    }
    if within(&req, &fallback_root) {
        return Ok(fallback_ctx(server_repo_id, req));
    }
    Err(format!("unregistered repo_root '{}'", req.display()))
}

/// Resolve an [`EffectiveRepoContext`] using the live user and legacy capsule stores.
pub fn resolve_effective_repo(
    state: &ServerState,
    project_id: Option<&str>,
    repository_id: Option<&str>,
    explicit_repo_root: Option<&str>,
) -> Result<EffectiveRepoContext, String> {
    let (user_store, legacy_store) = user_and_legacy_stores(state);
    resolve_effective_repo_from_stores(
        &state.repository.root,
        &state.repository.repository_id,
        &user_store,
        &legacy_store,
        project_id,
        repository_id,
        explicit_repo_root,
    )
}

/// Extract optional repo-targeting selectors, skipping domain-payload fields on non-scoping tools.
pub(crate) fn extract_repo_selectors<'a>(
    canonical_tool: &str,
    args: &'a serde_json::Value,
) -> (Option<&'a str>, Option<&'a str>, Option<&'a str>) {
    let Some(obj) = args.as_object() else {
        return (None, None, None);
    };
    let skip_pid = canonical_tool == "vox_project_capsule_upsert";
    let skip_rid = matches!(
        canonical_tool,
        "vox_project_capsule_upsert"
            | "vox_db_research_session_upsert"
            | "vox_db_research_metric_linked"
            | "vox_db_trust_rollups"
            | "vox_db_trust_summary"
            | "vox_db_trust_propagate"
    ) || (canonical_tool == "vox_repo_catalog_refresh"
        && matches!(
            obj.get("action").and_then(serde_json::Value::as_str),
            Some("add" | "init" | "remove" | "switch")
        ));
    let get = |k| obj.get(k).and_then(serde_json::Value::as_str);
    (
        (!skip_pid).then(|| get("project_id")).flatten(),
        (!skip_rid).then(|| get("repository_id")).flatten(),
        get("repo_root"),
    )
}

/// Explicit non-repo-filesystem user/DB state tools permitted on `ReadOnly` repo bindings.
const READONLY_ALLOWED_STATE_TOOLS: &[&str] = &[
    "vox_chat_message",
    "vox_chat_session_create",
    "vox_chat_session_append",
    "vox_chat_session_rename",
    "vox_chat_session_archive",
    "vox_chat_preview_context_envelope",
    "vox_chat_compaction_get",
    "vox_chat_compaction_set",
    "vox_chat_edit_message_in_place",
    "vox_project_capsule_upsert",
    "vox_resolve_approval",
    "vox_hopper_submit",
    "vox_hopper_reprioritize",
    "vox_hopper_cancel",
    "vox_hopper_mark_done",
    "vox_hopper_rename",
    "vox_hopper_reopen",
    "vox_plan_node_upsert",
    "vox_plan_node_status",
    "vox_plan_node_delete",
    "vox_workflow_list",
    "vox_workflow_inspect",
    "vox_memory_save",
    "vox_memory_store",
    "vox_preference_set",
];

fn is_readonly_allowed(canonical_tool: &str, args: &serde_json::Value) -> bool {
    if canonical_tool == "vox_plan" {
        return args
            .get("write_to_disk")
            .and_then(serde_json::Value::as_bool)
            != Some(true);
    }
    if canonical_tool == "vox_hopper_submit" {
        return args
            .get("dispatch_mode")
            .and_then(serde_json::Value::as_str)
            != Some("run_now");
    }
    if READONLY_ALLOWED_STATE_TOOLS.contains(&canonical_tool) {
        return true;
    }
    matches!(
        vox_mcp_registry::registry_entry(canonical_tool).map(|e| e.side_effect_class),
        Some(vox_mcp_registry::SideEffectClass::None | vox_mcp_registry::SideEffectClass::ReadOnly)
    )
}

/// Return true when `canonical_tool` may mutate files, VCS refs, or worktrees in the target repo.
#[must_use]
pub fn is_repo_mutating_tool(canonical_tool: &str) -> bool {
    if canonical_tool == "vox_plan" {
        return true;
    }
    if READONLY_ALLOWED_STATE_TOOLS.contains(&canonical_tool) {
        return false;
    }
    !matches!(
        vox_mcp_registry::registry_entry(canonical_tool).map(|e| e.side_effect_class),
        Some(vox_mcp_registry::SideEffectClass::None | vox_mcp_registry::SideEffectClass::ReadOnly)
    )
}

/// Refuse mutating or unregistered tool execution when the target repository binding is mounted `ReadOnly`.
pub(crate) fn check_readonly_denial(
    tool: &str,
    args: &serde_json::Value,
    eff: &EffectiveRepoContext,
) -> Option<String> {
    (eff.access_mode == CapsuleRepoMode::ReadOnly && !is_readonly_allowed(tool, args)).then(|| {
        format!(
            "READ_ONLY_REPO: repository '{}' (project: {:?}) is mounted read_only; tool '{tool}' is denied.",
            eff.repository_id, eff.project_id
        )
    })
}

#[cfg(test)]
#[path = "effective_repo_tests.rs"]
mod tests;
