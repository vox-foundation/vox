//! Explicit multi-repo catalog and read-only polyrepo query tools.
//!
//! Cross-repo queries may append a **`benchmark_event`** row via `record_query_metric` (latency + trace metadata) when Codex
//! is attached — **no extra env gate** beyond having `VoxDb`. Mesh snapshot Codex mirroring is separate (see `dei_tools::orchestrator_snapshot`).

use crate::params::ToolResult;
use crate::server_state::ServerState;
use vox_actor_runtime::supervisor::spawn_supervised_infallible;
use vox_db::TrustObservationInput;

const REM_REPO_CATALOG: &str = "Add `.vox/repositories.yaml` under the current workspace root and keep local repo paths explicit.";
const REM_REPO_QUERY: &str = "Ensure the repo catalog resolves local repositories successfully before running cross-repo queries.";

pub async fn repo_status(state: &ServerState) -> String {
    let status = vox_repository::repo_workspace_status_for_cwd(&state.repository.root);
    let active_context = vox_repository::get_active_repository_context(&state.repository.root).ok();
    let is_ro = active_context.as_ref().is_some_and(|c| c.read_only);
    let target_root = active_context
        .as_ref()
        .map(|c| std::path::PathBuf::from(&c.root_path))
        .unwrap_or_else(|| status.root.clone());
    let openwiki =
        tokio::task::spawn_blocking(move || openwiki_repo_status_summary(&target_root, is_ro))
            .await
            .unwrap_or_else(|e| {
                serde_json::json!({
                    "initialized": false,
                    "error": format!("openwiki status task failed: {e}")
                })
            });
    let mut value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(obj) = value.as_object_mut() {
        if let Some(ctx) = active_context
            && let Ok(ctx_val) = serde_json::to_value(ctx)
        {
            obj.insert("active_context".to_string(), ctx_val);
        }
        obj.insert("openwiki".to_string(), openwiki);
    }
    ToolResult::ok(value).to_json()
}

/// Fire-and-forget `research_metrics` benchmark row for polyrepo queries (trace ids, backend, counts).
fn record_query_metric(
    state: &ServerState,
    query_kind: &str,
    trace: &vox_repository::CrossRepoQueryTrace,
    result_count: usize,
    skipped_count: usize,
) {
    let Some(db) = state.db.as_ref().cloned() else {
        return;
    };
    let repository_id = state.repository.repository_id.clone();
    let latency_ms = trace.latency_ms;
    let details = serde_json::json!({
        "query_kind": query_kind,
        "trace_id": trace.trace_id,
        "correlation_id": trace.correlation_id,
        "conversation_id": trace.conversation_id,
        "workspace_repository_id": trace.workspace_repository_id,
        "target_repository_ids": trace.target_repository_ids,
        "source_plane": trace.source_plane,
        "query_backend": trace.query_backend,
        "result_count": result_count,
        "skipped_count": skipped_count,
    });
    spawn_supervised_infallible("repo_catalog_metric", async move {
        let _ = db
            .record_benchmark_event(
                &repository_id,
                "cross_repo_query",
                Some(latency_ms as f64),
                Some("milliseconds"),
                Some(details),
            )
            .await;
    });
}

fn record_catalog_refresh_observation(
    state: &ServerState,
    success: bool,
    artifact_ref: Option<&str>,
    metadata_json: serde_json::Value,
) {
    let Some(db) = state.db.as_ref().cloned() else {
        return;
    };
    let repository_id = state.repository.repository_id.clone();
    let artifact_ref = artifact_ref.map(str::to_string);
    let metadata_text = metadata_json.to_string();
    spawn_supervised_infallible("repo_catalog_metric", async move {
        let _ = db
            .record_trust_observation(TrustObservationInput {
                entity_type: "repository",
                entity_id: &repository_id,
                dimension: "repo_catalog_freshness",
                domain: Some("cross_repo_query"),
                task_class: None,
                provider: None,
                model_id: None,
                repository_id: Some(&repository_id),
                source_kind: Some("vox_repo_catalog_refresh"),
                observation_value: if success { 1.0 } else { 0.0 },
                confidence_weight: 1.0,
                sample_size: 1,
                artifact_ref: artifact_ref.as_deref(),
                metadata_json: Some(&metadata_text),
                ewma_alpha: 0.10,
            })
            .await;
    });
}

async fn get_catalog(
    state: &ServerState,
) -> Result<vox_repository::ResolvedRepoCatalog, vox_repository::RepoCatalogError> {
    let manifest_path = vox_repository::repo_catalog_manifest_path(&state.repository.root);
    let mtime = std::fs::metadata(&manifest_path)
        .and_then(|m| m.modified())
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);

    {
        let cache = state.catalog_cache.read().await;
        if let Some(cached) = &*cache {
            if cached.manifest_mtime == mtime {
                return Ok(cached.resolved.clone());
            }
        }
    }

    let resolved = vox_repository::resolve_repo_catalog(&state.repository.root)?;
    let mut cache = state.catalog_cache.write().await;
    *cache = Some(crate::server_state::CachedCatalog {
        resolved: resolved.clone(),
        manifest_mtime: mtime,
    });

    Ok(resolved)
}

pub async fn repo_catalog_list(state: &ServerState) -> String {
    match get_catalog(state).await {
        Ok(catalog) => ToolResult::ok(catalog).to_json(),
        Err(e) => {
            ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG).to_json()
        }
    }
}

async fn resolve_confined_wiki_target_root(
    state: &ServerState,
    args: &serde_json::Value,
    allow_temp_dir: bool,
) -> Result<(std::path::PathBuf, bool), String> {
    let is_ro_mode = |mode: &vox_repository::RepoAccessMode| {
        !matches!(mode, vox_repository::RepoAccessMode::Local)
    };
    let catalog_match_for = |catalog: &vox_repository::ResolvedRepoCatalog,
                             canon_target: &std::path::Path|
     -> (bool, bool) {
        let mut matched = false;
        let mut matched_ro = false;
        for desc in &catalog.repositories {
            let desc_ro = desc.read_only || is_ro_mode(&desc.access_mode);
            for root_opt in [&desc.resolved_root, &desc.root_path] {
                if let Some(root_str) = root_opt.as_deref()
                    && let Ok(canon_entry) = std::fs::canonicalize(root_str)
                    && canon_target.starts_with(&canon_entry)
                {
                    matched = true;
                    if desc_ro {
                        matched_ro = true;
                    }
                }
            }
        }
        (matched, matched_ro)
    };

    let Some(raw) = args
        .get("path")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        let active = vox_repository::get_active_repository_context(&state.repository.root).ok();
        let target = active
            .as_ref()
            .map(|c| std::path::PathBuf::from(&c.root_path))
            .unwrap_or_else(|| state.repository.root.clone());
        let canon_state = std::fs::canonicalize(&state.repository.root).ok();
        let canon_target = std::fs::canonicalize(&target).ok();
        let in_state = matches!(
            (&canon_state, &canon_target),
            (Some(cs), Some(ct)) if ct.starts_with(cs)
        );
        let active_ro = active
            .as_ref()
            .is_some_and(|c| c.read_only || is_ro_mode(&c.access_mode));
        let catalog_ro =
            if let (Some(ct), Ok(catalog)) = (canon_target.as_deref(), get_catalog(state).await) {
                catalog_match_for(&catalog, ct).1
            } else {
                false
            };
        return Ok((target, !in_state || active_ro || catalog_ro));
    };
    if raw.contains('\0') {
        return Err("Refusing `path` containing NUL byte".to_string());
    }
    let raw_path = std::path::PathBuf::from(raw);
    if raw_path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "Refusing `path` containing parent-directory traversal (`..`): `{raw}`"
        ));
    }
    let candidate = if raw_path.is_absolute() {
        raw_path
    } else {
        state.repository.root.join(raw_path)
    };
    let canon_target = std::fs::canonicalize(&candidate)
        .map_err(|e| format!("Target repository path `{raw}` is invalid or inaccessible: {e}"))?;
    if !canon_target.is_dir() {
        return Err(format!("Target repository path `{raw}` is not a directory"));
    }

    let in_state = std::fs::canonicalize(&state.repository.root)
        .is_ok_and(|canon_state| canon_target.starts_with(&canon_state));
    let (in_catalog, catalog_ro) = match get_catalog(state).await {
        Ok(catalog) => catalog_match_for(&catalog, &canon_target),
        Err(_) => (false, false),
    };

    if in_state {
        return Ok((canon_target, catalog_ro));
    }
    if let Ok(active) = vox_repository::get_active_repository_context(&state.repository.root)
        && let Ok(canon_active) = std::fs::canonicalize(&active.root_path)
        && canon_target.starts_with(&canon_active)
    {
        return Ok((canon_target, true));
    }
    if in_catalog {
        return Ok((canon_target, true));
    }
    if allow_temp_dir
        && let Ok(canon_tmp) = std::fs::canonicalize(std::env::temp_dir())
        && canon_target.starts_with(&canon_tmp)
    {
        return Ok((canon_target, false));
    }
    Err(format!(
        "Refusing `path` `{raw}` outside workspace root and registered repository catalog"
    ))
}

fn resolve_confined_catalog_target_path(
    state: &ServerState,
    raw: &str,
    allow_outside_read_only: bool,
) -> Result<(std::path::PathBuf, bool), String> {
    if raw.contains('\0') {
        return Err("Refusing `path` containing NUL byte".to_string());
    }
    let raw_path = std::path::PathBuf::from(raw);
    if raw_path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "Refusing `path` containing parent-directory traversal (`..`): `{raw}`"
        ));
    }
    let candidate = if raw_path.is_absolute() {
        raw_path
    } else {
        state.repository.root.join(raw_path)
    };
    let canon_target = std::fs::canonicalize(&candidate)
        .map_err(|e| format!("Target repository path `{raw}` is invalid or inaccessible: {e}"))?;
    if !canon_target.is_dir() {
        return Err(format!("Target repository path `{raw}` is not a directory"));
    }
    let canon_state = std::fs::canonicalize(&state.repository.root)
        .map_err(|e| format!("Workspace root is inaccessible: {e}"))?;
    if canon_target.starts_with(&canon_state) {
        return Ok((canon_target, false));
    }
    if allow_outside_read_only {
        if !canon_target.join(".git").exists() {
            return Err(format!(
                "Refusing external `path` `{raw}` outside workspace root `{}`: target directory must be a git repository (missing `.git`)",
                canon_state.display()
            ));
        }
        return Ok((canon_target, true));
    }
    Err(format!(
        "Refusing `path` `{raw}` outside workspace root `{}`",
        canon_state.display()
    ))
}

pub async fn repo_catalog_refresh(state: &ServerState, args: serde_json::Value) -> String {
    let action = args
        .get("action")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("refresh");
    let read_only = args
        .get("read_only")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    match action {
        "init" => {
            let (target_root, forced_ro) = if let Some(raw_path) = args
                .get("path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                match resolve_confined_catalog_target_path(state, raw_path, false) {
                    Ok(res) => res,
                    Err(e) => {
                        return ToolResult::<String>::err_with_remediation(e, REM_REPO_CATALOG)
                            .to_json();
                    }
                }
            } else {
                (state.repository.root.clone(), false)
            };
            let eff_read_only = read_only || forced_ro;
            return match vox_repository::onboard_repository_harness(&target_root, eff_read_only) {
                Ok(summary) => {
                    *state.catalog_cache.write().await = None;
                    ToolResult::ok(summary).to_json()
                }
                Err(e) => {
                    ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG)
                        .to_json()
                }
            };
        }
        "add" => {
            let Some(raw_path) = args
                .get("path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return ToolResult::<String>::err_with_remediation(
                    "Missing `path` for action `add`",
                    REM_REPO_CATALOG,
                )
                .to_json();
            };
            let (target_path, forced_ro) =
                match resolve_confined_catalog_target_path(state, raw_path, true) {
                    Ok(res) => res,
                    Err(e) => {
                        return ToolResult::<String>::err_with_remediation(e, REM_REPO_CATALOG)
                            .to_json();
                    }
                };
            let eff_read_only = read_only || forced_ro;
            let display_name = args
                .get("display_name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            return match vox_repository::add_repository_to_catalog(
                &state.repository.root,
                &target_path,
                display_name,
                eff_read_only,
            ) {
                Ok(catalog) => {
                    *state.catalog_cache.write().await = None;
                    ToolResult::ok(catalog).to_json()
                }
                Err(e) => {
                    ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG)
                        .to_json()
                }
            };
        }
        "remove" => {
            let Some(target) = args
                .get("target")
                .or_else(|| args.get("repository_id"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return ToolResult::<String>::err_with_remediation(
                    "Missing `target` for action `remove`",
                    REM_REPO_CATALOG,
                )
                .to_json();
            };
            return match vox_repository::remove_repository_from_catalog(
                &state.repository.root,
                target,
            ) {
                Ok(catalog) => {
                    *state.catalog_cache.write().await = None;
                    ToolResult::ok(catalog).to_json()
                }
                Err(e) => {
                    ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG)
                        .to_json()
                }
            };
        }
        "switch" => {
            let Some(target) = args
                .get("target")
                .or_else(|| args.get("repository_id"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return ToolResult::<String>::err_with_remediation(
                    "Missing `target` for action `switch`",
                    REM_REPO_CATALOG,
                )
                .to_json();
            };
            return match vox_repository::switch_active_repository(&state.repository.root, target) {
                Ok(ctx) => {
                    if let Some(db) = state.db.as_ref().cloned() {
                        let switched_root = std::path::PathBuf::from(&ctx.root_path);
                        let _ = crate::kb_tools::library::ensure_kb_indexed_for_repo(
                            &db,
                            &switched_root,
                        )
                        .await;
                    }
                    ToolResult::ok(ctx).to_json()
                }
                Err(e) => {
                    ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG)
                        .to_json()
                }
            };
        }
        "wiki_init"
        | "wiki_build"
        | "wiki_status"
        | "wiki_diff"
        | "wiki_sync"
        | "wiki_heal_tier1"
        | "wiki_heal_list"
        | "wiki_heal_propose"
        | "wiki_heal_scan"
        | "wiki_heal_approve"
        | "wiki_heal_apply"
        | "wiki_heal_reject"
        | "wiki_heal_demote"
        | "wiki_staleness_queue" => {
            let (target_root, forced_target_ro) =
                match resolve_confined_wiki_target_root(state, &args, cfg!(test)).await {
                    Ok(res) => res,
                    Err(e) => {
                        return ToolResult::<String>::err_with_remediation(e, REM_REPO_CATALOG)
                            .to_json();
                    }
                };
            let eff_read_only = forced_target_ro
                || read_only
                || vox_repository::get_active_repository_context(&target_root)
                    .is_ok_and(|c| c.read_only)
                || vox_repository::get_active_repository_context(&state.repository.root)
                    .is_ok_and(|c| c.read_only);
            return match execute_openwiki_heal_mcp_action(
                state,
                action,
                &args,
                &target_root,
                eff_read_only,
            )
            .await
            {
                Ok(summary) => ToolResult::ok(summary).to_json(),
                Err(e) => ToolResult::<String>::err_with_remediation(e, REM_REPO_CATALOG).to_json(),
            };
        }
        _ => {}
    }

    match vox_repository::refresh_repo_catalog(&state.repository.root) {
        Ok(result) => {
            record_catalog_refresh_observation(
                state,
                true,
                Some(&result.snapshot_path),
                serde_json::json!({
                    "manifest_path": result.manifest_path,
                    "snapshot_path": result.snapshot_path,
                    "repository_count": result.catalog.repositories.len(),
                }),
            );
            // Invalidate the cache by removing it
            *state.catalog_cache.write().await = None;
            ToolResult::ok(result).to_json()
        }
        Err(e) => {
            record_catalog_refresh_observation(
                state,
                false,
                None,
                serde_json::json!({
                    "error": e.to_string(),
                }),
            );
            ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_CATALOG).to_json()
        }
    }
}

pub async fn repo_query_text(
    state: &ServerState,
    params: vox_repository::QueryTextParams,
) -> String {
    let catalog = get_catalog(state).await.ok();
    match vox_repository::repo_query_text_with_plane(
        &state.repository.root,
        &params,
        "mcp",
        catalog.as_ref(),
    ) {
        Ok(response) => {
            record_query_metric(
                state,
                "query_text",
                &response.trace,
                response.result_count,
                response.skipped.len(),
            );
            ToolResult::ok(response).to_json()
        }
        Err(e) => {
            ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_QUERY).to_json()
        }
    }
}

pub async fn repo_query_file(
    state: &ServerState,
    params: vox_repository::QueryFileParams,
) -> String {
    let catalog = get_catalog(state).await.ok();
    match vox_repository::repo_query_file_with_plane(
        &state.repository.root,
        &params,
        "mcp",
        catalog.as_ref(),
    ) {
        Ok(response) => {
            record_query_metric(
                state,
                "query_file",
                &response.trace,
                response.result_count,
                response.skipped.len(),
            );
            ToolResult::ok(response).to_json()
        }
        Err(e) => {
            ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_QUERY).to_json()
        }
    }
}

pub async fn repo_query_history(
    state: &ServerState,
    params: vox_repository::QueryHistoryParams,
) -> String {
    let catalog = get_catalog(state).await.ok();
    match vox_repository::repo_query_history_with_plane(
        &state.repository.root,
        &params,
        "mcp",
        catalog.as_ref(),
    ) {
        Ok(response) => {
            record_query_metric(
                state,
                "query_history",
                &response.trace,
                response.result_count,
                response.skipped.len(),
            );
            ToolResult::ok(response).to_json()
        }
        Err(e) => {
            ToolResult::<String>::err_with_remediation(format!("{e}"), REM_REPO_QUERY).to_json()
        }
    }
}

/// Zero-footprint cache override for `read_only` external repos (`~/.vox/repos/<id>/cache/openwiki`).
fn openwiki_override(target_root: &std::path::Path, read_only: bool) -> Option<std::path::PathBuf> {
    if !read_only {
        return None;
    }
    let home = vox_repository::vox_user_home_dir().ok()?;
    let repo = vox_repository::discover_repository_or_fallback(target_root);
    Some(
        vox_repository::external_repo_cache_root_under(&home, &repo.repository_id)
            .join("cache")
            .join("openwiki"),
    )
}

fn format_openwiki_summary_report(
    target_root: &std::path::Path,
    rep: &vox_doc_pipeline::pipeline::openwiki::OpenWikiStatusReport,
) -> serde_json::Value {
    let pages_rel = vox_doc_pipeline::pipeline::openwiki::openwiki_pages_rel(target_root);
    let wiki_dir = std::path::PathBuf::from(&rep.wiki_dir);
    let mut page_count = 0usize;
    let mut auto_region_count = 0usize;
    let mut legacy_mermaid_blocks = 0usize;
    let mut stale_pages: Vec<String> = Vec::new();
    let mut pages = Vec::new();
    for p in &rep.pages {
        let mut legacy = 0usize;
        if p.exists {
            page_count += 1;
            if let Ok(text) = std::fs::read_to_string(wiki_dir.join(&p.rel_path)) {
                legacy = vox_diagram::fence::extract(&text, "mermaid").len();
            }
        }
        auto_region_count += p.region_ids.len();
        legacy_mermaid_blocks += legacy;
        if p.stale {
            stale_pages.push(p.rel_path.clone());
        }
        pages.push(serde_json::json!({
            "rel_path": p.rel_path,
            "doc_path": format!("{pages_rel}/{}", p.rel_path),
            "exists": p.exists,
            "region_ids": p.region_ids,
            "stale_regions": p.stale_regions,
            "legacy_mermaid_blocks": legacy,
        }));
    }
    serde_json::json!({
        "wiki_dir": rep.wiki_dir,
        "manifest_path": rep.manifest_path,
        "manifest_present": rep.manifest_present,
        "detected_stacks": rep.detected_stacks,
        "initialized": rep.initialized,
        "page_count": page_count,
        "total_pages": rep.total_pages,
        "auto_region_count": auto_region_count,
        "legacy_mermaid_blocks": legacy_mermaid_blocks,
        "stale_pages": stale_pages,
        "pages": pages,
    })
}

fn openwiki_summary_error(err: String) -> serde_json::Value {
    serde_json::json!({
        "initialized": false,
        "page_count": 0,
        "total_pages": 0,
        "auto_region_count": 0,
        "legacy_mermaid_blocks": 0,
        "stale_pages": [],
        "pages": [],
        "error": err,
    })
}

/// Status payload from `manifest.v1.json` alone (zero polyglot repo walk); `None` when the
/// manifest is absent or unusable.
fn openwiki_manifest_summary(
    target_root: &std::path::Path,
    read_only: bool,
) -> Option<serde_json::Value> {
    let ov = openwiki_override(target_root, read_only);
    let rep = vox_doc_pipeline::pipeline::openwiki::openwiki_fast_manifest_status(
        target_root,
        ov.as_deref(),
    )?;
    let mut val = format_openwiki_summary_report(target_root, &rep);
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "status_mode".to_string(),
            serde_json::json!("manifest_cache"),
        );
    }
    Some(val)
}

/// `vox_repo_status` payload: never walks the repository, which can outlast the dispatch
/// timeout on a large one. Without a manifest, committed wiki pages also read as uninitialized.
fn openwiki_repo_status_summary(
    target_root: &std::path::Path,
    read_only: bool,
) -> serde_json::Value {
    openwiki_manifest_summary(target_root, read_only).unwrap_or_else(|| {
        serde_json::json!({
            "status_mode": "no_manifest",
            "hint": "No OpenWiki manifest, so pages were not checked. Run vox_repo_catalog_refresh with action `wiki_status` for a full check.",
            "manifest_present": false,
            "initialized": false,
            "page_count": 0,
            "total_pages": 0,
            "auto_region_count": 0,
            "legacy_mermaid_blocks": 0,
            "stale_pages": [],
            "pages": [],
        })
    })
}

/// Like [`openwiki_manifest_summary`], falling back to live `openwiki_status` when there is no
/// manifest. Keeps the legacy keys the Axis `OpenWikiHealStudio` reads.
fn inspect_openwiki_summary_fast(
    target_root: &std::path::Path,
    read_only: bool,
) -> serde_json::Value {
    if let Some(val) = openwiki_manifest_summary(target_root, read_only) {
        return val;
    }
    let ov = openwiki_override(target_root, read_only);
    match vox_doc_pipeline::pipeline::openwiki::openwiki_status(target_root, ov.as_deref()) {
        Ok(rep) => format_openwiki_summary_report(target_root, &rep),
        Err(e) => openwiki_summary_error(e),
    }
}

/// Status payload reusing an already-extracted `&PolyglotWikiSnapshot`.
fn inspect_openwiki_summary_with_snapshot(
    target_root: &std::path::Path,
    snapshot: &vox_doc_pipeline::pipeline::openwiki::PolyglotWikiSnapshot,
    read_only: bool,
) -> serde_json::Value {
    let ov = openwiki_override(target_root, read_only);
    match vox_doc_pipeline::pipeline::openwiki::openwiki_status_with_snapshot(
        target_root,
        snapshot,
        ov.as_deref(),
    ) {
        Ok(rep) => format_openwiki_summary_report(target_root, &rep),
        Err(e) => openwiki_summary_error(e),
    }
}

/// Run an OpenWiki action through the shared engine (no placeholder generator),
/// extracting `PolyglotWikiSnapshot` at most once per call.
fn execute_openwiki_mcp_action(
    action: &str,
    target_root: &std::path::Path,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    use vox_doc_pipeline::pipeline::openwiki as ow;
    let ov = openwiki_override(target_root, read_only);
    if read_only
        && ov.is_none()
        && matches!(
            action,
            "wiki_init" | "wiki_build" | "wiki_sync" | "wiki_heal_tier1"
        )
    {
        return Err(format!(
            "Refusing `{action}` on read-only repository `{}`: unable to resolve external OpenWiki cache directory",
            target_root.display()
        ));
    }
    let mut extra = serde_json::Map::new();
    let mut summary = match action {
        "wiki_init" | "wiki_build" => {
            let snapshot = ow::extract_polyglot_wiki_snapshot(target_root);
            let rep =
                ow::openwiki_build_with_snapshot(target_root, &snapshot, true, ov.as_deref())?;
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
            inspect_openwiki_summary_with_snapshot(target_root, &snapshot, read_only)
        }
        "wiki_sync" | "wiki_heal_tier1" => {
            let rep = ow::heal_tier1_deterministic(target_root, &[], true, ov.as_deref())?;
            extra.insert("llm_calls".into(), serde_json::json!(rep.llm_calls));
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
            inspect_openwiki_summary_fast(target_root, read_only)
        }
        "wiki_diff" => {
            let snapshot = ow::extract_polyglot_wiki_snapshot(target_root);
            let rep = ow::openwiki_diff_with_snapshot(target_root, &snapshot, ov.as_deref())?;
            extra.insert("has_changes".into(), serde_json::json!(rep.has_changes));
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
            inspect_openwiki_summary_with_snapshot(target_root, &snapshot, read_only)
        }
        "wiki_status" => {
            let snapshot = ow::extract_polyglot_wiki_snapshot(target_root);
            inspect_openwiki_summary_with_snapshot(target_root, &snapshot, read_only)
        }
        other => return Err(format!("Unsupported OpenWiki action `{other}`")),
    };
    if let Some(obj) = summary.as_object_mut() {
        obj.insert("action".to_string(), serde_json::json!(action));
        for (k, v) in extra {
            obj.insert(k, v);
        }
        if action == "wiki_status" {
            let has_changes = obj
                .get("stale_pages")
                .and_then(|v| v.as_array())
                .is_some_and(|a| !a.is_empty());
            obj.insert("has_changes".to_string(), serde_json::json!(has_changes));
            if let Some(telemetry) = compute_flywheel_telemetry_fast(target_root).as_object() {
                for (k, v) in telemetry {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Ok(summary)
}

const MAX_TELEMETRY_JSON_BYTES: u64 = 32 * 1024 * 1024;
const READER_FACING_SUBDIRS: [&str; 5] = [
    "tutorials",
    "reference",
    "how-to",
    "explanation",
    "concepts",
];

fn read_json_bounded(path: &std::path::Path) -> Option<serde_json::Value> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_TELEMETRY_JSON_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn round_pct_one_decimal(num: usize, den: usize) -> Option<f64> {
    if den == 0 {
        return None;
    }
    Some(((num as f64 / den as f64) * 1000.0).round() / 10.0)
}

fn is_reader_facing_page(raw_path: &str) -> bool {
    let norm = raw_path.replace('\\', "/");
    if norm.ends_with(".generated.md") || norm.ends_with("/changelog.md") || norm == "changelog.md"
    {
        return false;
    }
    READER_FACING_SUBDIRS
        .iter()
        .any(|dir| norm.contains(&format!("/{dir}/")) || norm.starts_with(&format!("{dir}/")))
}

fn is_generated_doc_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".generated.md") || lower.ends_with(".generated.mdx")
}

fn frontmatter_status_is_current(text: &str) -> bool {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(after_open) = stripped
        .strip_prefix("---\r\n")
        .or_else(|| stripped.strip_prefix("---\n"))
    else {
        return true;
    };
    for line in after_open.lines() {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("status:") {
            let val = rest.trim().trim_matches('"').trim_matches('\'');
            return val == "current";
        }
    }
    true
}

fn has_live_openwiki_auto_region(text: &str, is_mdx: bool) -> bool {
    let needle = if is_mdx {
        "{/* openwiki:auto:start"
    } else {
        "<!-- openwiki:auto:start"
    };
    let mut tracker = vox_doc_pipeline::pipeline::openwiki_inplace::CodeFenceTracker::default();
    for line in text.lines() {
        if tracker.step(line) {
            continue;
        }
        if line.contains(needle) {
            return true;
        }
    }
    false
}

fn count_reader_auto_regions_pct(repo_root: &std::path::Path) -> Option<f64> {
    let mut total = 0usize;
    let mut with_auto = 0usize;
    let docs_src = repo_root.join("docs/src");
    for subdir in READER_FACING_SUBDIRS {
        let base = docs_src.join(subdir);
        let Ok(base_meta) = std::fs::symlink_metadata(&base) else {
            continue;
        };
        if base_meta.file_type().is_symlink() || !base_meta.is_dir() {
            continue;
        }
        let mut stack = vec![base];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let path = entry.path();
                if ft.is_dir() {
                    let dname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if dname == "archive" || dname == ".well-known" {
                        continue;
                    }
                    stack.push(path);
                    continue;
                }
                if !ft.is_file() {
                    continue;
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let is_mdx = name.ends_with(".mdx");
                if !(name.ends_with(".md") || is_mdx)
                    || is_generated_doc_name(name)
                    || name == "changelog.md"
                {
                    continue;
                }
                if let Ok(text) = vox_bounded_fs::read_utf8_path_capped(&path)
                    && frontmatter_status_is_current(&text)
                {
                    total += 1;
                    if has_live_openwiki_auto_region(&text, is_mdx) {
                        with_auto += 1;
                    }
                }
            }
        }
    }
    round_pct_one_decimal(with_auto, total)
}

fn count_live_scaffold_candidates_fast(repo_root: &std::path::Path) -> Option<usize> {
    let mut count = 0usize;
    let cli_reg = repo_root.join("contracts/cli/command-registry.yaml");
    let cli_hub = repo_root.join("docs/src/reference/cli.md");
    if let (Ok(reg_raw), Ok(md)) = (
        vox_bounded_fs::read_utf8_path_capped(&cli_reg),
        vox_bounded_fs::read_utf8_path_capped(&cli_hub),
    ) && let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(&reg_raw)
        && let Some(ops) = doc.get("operations").and_then(|v| v.as_sequence())
    {
        let mut groups = std::collections::BTreeSet::new();
        for op in ops {
            if op.get("surface").and_then(|v| v.as_str()) == Some("vox-cli")
                && op.get("status").and_then(|v| v.as_str()) == Some("active")
                && let Some(top) = op
                    .get("path")
                    .and_then(|v| v.as_sequence())
                    .and_then(|p| p.first())
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                && !top.is_empty()
            {
                groups.insert(top.to_string());
            }
        }
        if groups
            .into_iter()
            .any(|g| !md.contains(&format!("`vox {g}")) && !md.contains(&format!("`{g}`")))
        {
            count += 1;
        }
    }

    let mcp_reg = repo_root.join("contracts/mcp/tool-registry.canonical.yaml");
    let mcp_hub = repo_root.join("docs/src/reference/mcp-tool-registry-contract.md");
    if let (Ok(reg_raw), Ok(mut body)) = (
        vox_bounded_fs::read_utf8_path_capped(&mcp_reg),
        vox_bounded_fs::read_utf8_path_capped(&mcp_hub),
    ) && let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(&reg_raw)
        && let Some(tools) = doc.get("tools").and_then(|v| v.as_sequence())
    {
        let compat = repo_root.join("docs/src/reference/vscode-mcp-compat.md");
        if let Ok(extra) = vox_bounded_fs::read_utf8_path_capped(&compat) {
            body.push('\n');
            body.push_str(&extra);
        }
        let mut families: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for t in tools {
            if t.get("status")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s != "active")
            {
                continue;
            }
            let name = t
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let pts: Vec<&str> = name.split('_').collect();
            let pf = if pts.len() >= 3 && pts[0] == "vox" {
                format!("{}_{}_", pts[0], pts[1])
            } else {
                name.to_string()
            };
            families.entry(pf).or_insert_with(|| name.to_string());
        }
        if families
            .into_iter()
            .any(|(pf, rep)| !body.contains(pf.as_str()) && !body.contains(rep.as_str()))
        {
            count += 1;
        }
    }

    Some(count)
}

/// Pure, bounded telemetry reader for OpenWiki flywheel health surfaced in Axis GUI `wiki_status`.
/// Reads only small precomputed reports under `contracts/reports/docs-freshness/` and scans only
/// the reader-facing `docs/src/{tutorials,reference,how-to,explanation,concepts}/` markdown files.
fn compute_flywheel_telemetry_fast(repo_root: &std::path::Path) -> serde_json::Value {
    let reports_dir = repo_root.join("contracts/reports/docs-freshness");
    let mut out = serde_json::Map::new();
    let ledger = read_json_bounded(&reports_dir.join("ledger.v1.json"));
    let mut blast_radius_tier0_live: Option<usize> = None;

    if let Some(ledger) = ledger.as_ref()
        && let Some(pages) = ledger.get("pages").and_then(|v| v.as_object())
    {
        let mut reader_total = 0usize;
        let mut enrolled = 0usize;
        let mut tier0 = 0usize;
        for (page_path, page_val) in pages {
            let state = page_val.get("state").and_then(|v| v.as_str());
            if state != Some("historical")
                && page_val
                    .get("anchors")
                    .and_then(|v| v.as_array())
                    .is_some_and(|anchors| {
                        anchors.iter().any(|a| {
                            let c = a.get("content_hash").and_then(|v| v.as_str());
                            let v = a.get("verified_hash").and_then(|v| v.as_str());
                            matches!((c, v), (Some(ch), Some(vh)) if ch != vh && vh != "unverified-enrolled")
                        })
                    })
            {
                tier0 += 1;
            }
            if !is_reader_facing_page(page_path) {
                continue;
            }
            if page_val.get("status").and_then(|v| v.as_str()) != Some("current") {
                continue;
            }
            reader_total += 1;
            let has_fm_anchor = page_val
                .get("anchors")
                .and_then(|v| v.as_array())
                .is_some_and(|anchors| {
                    anchors.iter().any(|a| {
                        a.get("source").and_then(|v| v.as_str()) == Some("frontmatter")
                            && !a
                                .get("id")
                                .and_then(|v| v.as_str())
                                .is_some_and(|id| id.starts_with("fallback:"))
                    })
                });
            if has_fm_anchor {
                enrolled += 1;
            }
        }
        blast_radius_tier0_live = Some(tier0);
        if let Some(pct) = round_pct_one_decimal(enrolled, reader_total) {
            out.insert(
                "reader_enrolled_anchors_pct".to_string(),
                serde_json::json!(pct),
            );
        }
    }

    let metrics = read_json_bounded(&reports_dir.join("metrics.v1.json"));
    let auto_pct = metrics
        .as_ref()
        .and_then(|m| {
            let auto = m.get("openwiki_auto_reader_pages")?.as_u64()? as usize;
            let authored = m.get("authored_reader_pages")?.as_u64()? as usize;
            round_pct_one_decimal(auto, authored)
        })
        .or_else(|| count_reader_auto_regions_pct(repo_root));
    if let Some(pct) = auto_pct {
        out.insert(
            "reader_auto_regions_pct".to_string(),
            serde_json::json!(pct),
        );
    }

    let tier0_val = metrics
        .as_ref()
        .and_then(|m| m.get("blast_radius_tier0_count").and_then(|v| v.as_u64()))
        .or_else(|| blast_radius_tier0_live.map(|n| n as u64));
    if let Some(tier0) = tier0_val {
        out.insert(
            "blast_radius_tier0_count".to_string(),
            serde_json::json!(tier0),
        );
    }

    let scaff_val = metrics
        .as_ref()
        .and_then(|m| m.get("scaffold_candidate_count").and_then(|v| v.as_u64()))
        .or_else(|| count_live_scaffold_candidates_fast(repo_root).map(|n| n as u64));
    if let Some(scaff) = scaff_val {
        out.insert(
            "scaffold_candidate_count".to_string(),
            serde_json::json!(scaff),
        );
    }

    if let Some(cache) = read_json_bounded(&reports_dir.join("llm-verify-cache.v1.json"))
        && let Some(entries) = cache.get("entries").and_then(|v| v.as_object())
    {
        let total = entries.len();
        let decisive = entries
            .values()
            .filter(|v| {
                matches!(
                    v.get("verdict").and_then(|x| x.as_str()),
                    Some("verified") | Some("drifted")
                )
            })
            .count();
        if let Some(pct) = round_pct_one_decimal(decisive, total) {
            out.insert("nli_decisive_rate_pct".to_string(), serde_json::json!(pct));
        }
    }

    if let Some(bot) = read_json_bounded(&reports_dir.join("bot-metrics.v1.json"))
        && let Some(branches) = bot.get("open_draft_branches").and_then(|v| v.as_object())
    {
        out.insert(
            "open_draft_pr_count".to_string(),
            serde_json::json!(branches.len()),
        );
    }

    serde_json::Value::Object(out)
}

fn grounded_backtick_symbols_from_spans(
    text: &str,
    spans: &[vox_doc_pipeline::claims::llm_verifier::EvidenceSpan],
) -> std::collections::BTreeSet<String> {
    vox_doc_pipeline::claims::llm_verifier::grounded_backtick_symbols_from_spans(text, spans)
}

struct VerifiedScanCandidate {
    verdict: vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict,
    spans: Vec<vox_doc_pipeline::claims::llm_verifier::EvidenceSpan>,
}

async fn scan_and_stage_openwiki_heals(
    db: &vox_db::VoxDb,
    target_root: &std::path::Path,
    repository_id: &str,
    rewriter: &crate::openwiki_llm::LlmSectionProseRewriter,
    judge: Option<&crate::openwiki_llm::LlmEntailmentJudge>,
) -> Result<serde_json::Value, String> {
    let target_root_owned = target_root.to_path_buf();
    let (verified_candidates, mut errors) = tokio::task::spawn_blocking(
        move || -> Result<(Vec<VerifiedScanCandidate>, Vec<String>), String> {
            use vox_doc_pipeline::claims::GroundTruthRegistry;
            use vox_doc_pipeline::claims::llm_verifier::{
                ClaimVerdictKind, DocClaimCandidate, LlmVerifyCache, load_evidence_spans_jailed,
                validate_jailed_doc_path,
            };
            use vox_doc_pipeline::claims::self_heal_bot::{
                extract_doc_claims_at_head, verify_claim_grounded,
            };

            let cache_path = target_root_owned
                .join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
            let cache = LlmVerifyCache::load_bounded(&cache_path)
                .map_err(|e| format!("failed to load verify cache: {e}"))?;

            let drifted_entries: Vec<(
                String,
                vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict,
            )> = cache
                .entries
                .into_iter()
                .filter(|(_, v)| {
                    v.verdict == ClaimVerdictKind::Drifted && !v.evidence_citations.is_empty()
                })
                .collect();
            if drifted_entries.is_empty() {
                return Ok((Vec::new(), Vec::new()));
            }

            let registry = GroundTruthRegistry::load(&target_root_owned)
                .map_err(|e| format!("failed to load ground truth registry: {e}"))?;
            let mut symbol_memo: std::collections::HashMap<String, Option<String>> =
                std::collections::HashMap::new();
            let mut doc_claims_cache: std::collections::HashMap<
                String,
                Result<Vec<DocClaimCandidate>, String>,
            > = std::collections::HashMap::new();
            let mut candidates: Vec<VerifiedScanCandidate> = Vec::new();
            let mut errors: Vec<String> = Vec::new();

            for (cache_key, verdict) in drifted_entries {
                let claims_res =
                    doc_claims_cache
                        .entry(verdict.doc_path.clone())
                        .or_insert_with(|| {
                            let full_doc =
                                validate_jailed_doc_path(&target_root_owned, &verdict.doc_path)?;
                            let disk_md =
                                vox_bounded_fs::read_utf8_path_capped(&full_doc).map_err(|e| {
                                    format!("failed to read doc `{}`: {e}", verdict.doc_path)
                                })?;
                            Ok(extract_doc_claims_at_head(
                                &target_root_owned,
                                &registry,
                                &verdict.doc_path,
                                &disk_md,
                                &mut symbol_memo,
                            ))
                        });

                let live_claims = match claims_res {
                    Ok(claims) => claims,
                    Err(e) => {
                        errors.push(format!(
                            "{}:L{}: doc path rejected: {e}",
                            verdict.doc_path, verdict.line
                        ));
                        continue;
                    }
                };

                let Some(live_claim) = live_claims.iter().find(|c| {
                    c.line == verdict.line && LlmVerifyCache::key_for_claim(c) == cache_key
                }) else {
                    errors.push(format!(
                        "{}:L{}: skipped stale or poisoned cache entry `{cache_key}` (no matching live HEAD claim)",
                        verdict.doc_path, verdict.line
                    ));
                    continue;
                };

                let grounded = verify_claim_grounded(&target_root_owned, &registry, live_claim);
                if grounded.evidence_citations.is_empty()
                    || !verdict
                        .evidence_citations
                        .iter()
                        .all(|c| grounded.evidence_citations.contains(c))
                {
                    errors.push(format!(
                        "{}:L{}: skipped cache entry `{cache_key}` (cached evidence citations {:?} not corroborated by live HEAD citations {:?})",
                        verdict.doc_path,
                        verdict.line,
                        verdict.evidence_citations,
                        grounded.evidence_citations
                    ));
                    continue;
                }

                let spans = match load_evidence_spans_jailed(
                    &target_root_owned,
                    &verdict.doc_path,
                    &verdict.evidence_citations,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        errors.push(format!(
                            "{}:L{}: evidence load failed: {e}",
                            verdict.doc_path, verdict.line
                        ));
                        continue;
                    }
                };

                candidates.push(VerifiedScanCandidate { verdict, spans });
            }

            Ok((candidates, errors))
        },
    )
    .await
    .map_err(|e| format!("openwiki action `wiki_heal_scan` task failed: {e}"))??;

    let mut staged_count = 0usize;
    for VerifiedScanCandidate { verdict, spans } in verified_candidates {
        let cand = match crate::openwiki_llm::synthesize_section_scoped_prose_heal_async(
            target_root,
            &verdict.doc_path,
            verdict.line,
            &verdict.evidence_citations,
            &spans,
            rewriter,
            judge,
        )
        .await
        {
            Ok(c) => c,
            Err(e) => {
                errors.push(format!(
                    "{}:L{}: synthesis failed: {e}",
                    verdict.doc_path, verdict.line
                ));
                continue;
            }
        };
        let Some(edit) = cand.section_edit else {
            errors.push(format!(
                "{}:L{}: synthesized candidate missing section_edit",
                verdict.doc_path, verdict.line
            ));
            continue;
        };
        let slug = cand.doc_path.trim_matches('/').replace('/', "-");
        let prop_id = format!(
            "heal:{}:{}:L{}-L{}",
            repository_id, slug, edit.line_start, edit.line_end
        );
        let resolved_graph_symbols =
            grounded_backtick_symbols_from_spans(&edit.replacement_prose, &spans);
        let verdict_fg = vox_search::promotion::ExternalFourGateVerdict {
            passed: cand.gate_report.passed,
            rewrite_guard_passed: cand.gate_report.rewrite_guard_passed,
            doc_lint_passed: cand.gate_report.doc_lint_passed,
            diagram_check_passed: cand.gate_report.diagram_check_passed,
            doctest_passed: cand.gate_report.doctest_passed,
            diagnostics: cand.gate_report.diagnostics,
        };
        let input = vox_search::promotion::StageHealProposalInput {
            proposal_id: prop_id,
            repository_id: repository_id.to_string(),
            doc_path: cand.doc_path.clone(),
            summary_claim_rewrite: None,
            prose_note: Some(cand.summary),
            evidence_citations: verdict.evidence_citations.clone(),
            mechanical_input: vox_search::kb_staleness::MechanicalEvidenceInput {
                doc_path: cand.doc_path,
                resolved_graph_symbols,
                ..Default::default()
            },
            has_mechanical_anchors: true,
            llm_config: None,
            section_target: Some(vox_search::promotion::SectionRewriteTarget {
                line_start: edit.line_start,
                line_end: edit.line_end,
                replacement_prose: edit.replacement_prose,
            }),
            four_gate_verdict: Some(verdict_fg),
            require_four_gates: true,
        };
        match vox_search::promotion::stage_verified_prose_heal_proposal(db, target_root, input)
            .await
        {
            Ok(_) => staged_count += 1,
            Err(e) => errors.push(format!(
                "{}:L{}: staging failed: {e:#}",
                verdict.doc_path, verdict.line
            )),
        }
    }

    Ok(serde_json::json!({
        "action": "wiki_heal_scan",
        "scanned": true,
        "proposals_staged": staged_count,
        "errors": errors,
    }))
}

async fn execute_openwiki_heal_mcp_action(
    state: &ServerState,
    action: &str,
    args: &serde_json::Value,
    target_root: &std::path::Path,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only
        && matches!(
            action,
            "wiki_heal_propose"
                | "wiki_heal_scan"
                | "wiki_heal_approve"
                | "wiki_heal_apply"
                | "wiki_heal_reject"
                | "wiki_heal_demote"
        )
    {
        return Err(format!(
            "Refusing mutating action `{action}` on read-only repository `{}`",
            target_root.display()
        ));
    }
    match action {
        "wiki_init" | "wiki_build" | "wiki_status" | "wiki_diff" | "wiki_sync"
        | "wiki_heal_tier1" => {
            let action_owned = action.to_string();
            let target_root_owned = target_root.to_path_buf();
            tokio::task::spawn_blocking(move || {
                execute_openwiki_mcp_action(&action_owned, &target_root_owned, read_only)
            })
            .await
            .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))?
        }
        "wiki_heal_list" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let repo_id = args
                .get("repository_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let status_filter = args
                .get("status")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let rows = db
                .kb_heal_proposals_list(repo_id, status_filter, 100)
                .await
                .map_err(|e| format!("kb_heal_proposals_list failed: {e}"))?;
            Ok(serde_json::json!({
                "action": action,
                "proposals": rows,
                "count": rows.len(),
            }))
        }
        "wiki_heal_propose" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let repository_id_arg = args
                .get("repository_id")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let doc_path = args
                .get("doc_path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `doc_path` for action `wiki_heal_propose`".to_string())?
                .to_string();
            let summary_claim_rewrite = args
                .get("summary_claim_rewrite")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let prose_note = args
                .get("prose_note")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let evidence_citations: Vec<String> = args
                .get("evidence_citations")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let section_target_raw = if let Some(sec_val) =
                args.get("section_target").filter(|v| !v.is_null())
            {
                let start = sec_val
                    .get("line_start")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as usize;
                let end = sec_val
                    .get("line_end")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as usize;
                let repl_raw = sec_val
                    .get("replacement_prose")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        "section_target.replacement_prose is required and must be a string"
                            .to_string()
                    })?;
                let repl = repl_raw.replace("\r\n", "\n");
                if repl.trim().is_empty() {
                    return Err("section_target.replacement_prose must not be empty".to_string());
                }
                Some((start, end, repl))
            } else {
                None
            };
            let proposal_id_arg = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            let target_root_owned = target_root.to_path_buf();
            let doc_path_owned = doc_path.clone();
            let summary_claim_rewrite_owned = summary_claim_rewrite.clone();
            let prose_note_owned = prose_note.clone();
            let evidence_citations_owned = evidence_citations.clone();

            let (repository_id, proposal_id, section_target, four_gate_verdict) =
                tokio::task::spawn_blocking(move || -> Result<_, String> {
                    let repository_id = repository_id_arg.unwrap_or_else(|| {
                        vox_repository::discover_repository_or_fallback(&target_root_owned)
                            .repository_id
                    });
                    let full_doc = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                        &target_root_owned,
                        &doc_path_owned,
                    )?;
                    let orig_md = vox_bounded_fs::read_utf8_path_capped(&full_doc)
                        .map_err(|e| format!("failed to read doc {}: {e}", full_doc.display()))?;
                    let norm_orig = orig_md.replace("\r\n", "\n");
                    let orig_lines: Vec<&str> = norm_orig.lines().collect();
                    let section_target = if let Some((start, end, repl)) = section_target_raw {
                        if start < 1 || start > end || end > orig_lines.len() {
                            return Err(format!(
                                "section_target bounds L{start}-L{end} out of range for `{doc_path_owned}` ({} lines)",
                                orig_lines.len()
                            ));
                        }
                        Some(vox_search::promotion::SectionRewriteTarget {
                            line_start: start,
                            line_end: end,
                            replacement_prose: repl,
                        })
                    } else {
                        None
                    };
                    let proposal_id = proposal_id_arg.unwrap_or_else(|| {
                        if let Some(ref sec) = section_target {
                            format!(
                                "heal:{}:{}:L{}-L{}",
                                repository_id, doc_path_owned, sec.line_start, sec.line_end
                            )
                        } else {
                            format!("heal:{}:{}", repository_id, doc_path_owned)
                        }
                    });

                    let patched_md = if let Some(ref sec) = section_target {
                        let prefix = &orig_lines[..sec.line_start - 1];
                        let suffix = &orig_lines[sec.line_end..];
                        let mut p = prefix.join("\n");
                        if !p.is_empty() {
                            p.push('\n');
                        }
                        p.push_str(sec.replacement_prose.trim());
                        p.push('\n');
                        p.push_str(&suffix.join("\n"));
                        if norm_orig.ends_with('\n') && !p.ends_with('\n') {
                            p.push('\n');
                        }
                        p
                    } else if let Some(ref new_sum) = summary_claim_rewrite_owned {
                        let mut lines = Vec::new();
                        let mut in_sum = false;
                        for l in norm_orig.lines() {
                            if l.trim() == "<!-- kb:summary -->" {
                                lines.push(l.to_string());
                                lines.push(new_sum.clone());
                                in_sum = true;
                            } else if l.trim() == "<!-- /kb:summary -->" {
                                lines.push(l.to_string());
                                in_sum = false;
                            } else if !in_sum {
                                lines.push(l.to_string());
                            }
                        }
                        let mut p = lines.join("\n");
                        if norm_orig.ends_with('\n') && !p.ends_with('\n') {
                            p.push('\n');
                        }
                        p
                    } else {
                        let mut p = norm_orig.clone();
                        if !p.ends_with('\n') {
                            p.push('\n');
                        }
                        if let Some(ref note) = prose_note_owned {
                            p.push_str(&format!(
                                "\n- Grounded heal note: {} ({})\n",
                                note.trim(),
                                evidence_citations_owned.join(" ")
                            ));
                        }
                        p
                    };

                    let gate_rep =
                        vox_doc_pipeline::pipeline::openwiki_heal::verify_tier2_candidate_four_gates(
                            &target_root_owned,
                            &doc_path_owned,
                            &norm_orig,
                            &patched_md,
                            &evidence_citations_owned,
                        );

                    let four_gate_verdict = vox_search::promotion::ExternalFourGateVerdict {
                        passed: gate_rep.passed,
                        rewrite_guard_passed: gate_rep.rewrite_guard_passed,
                        doc_lint_passed: gate_rep.doc_lint_passed,
                        diagram_check_passed: gate_rep.diagram_check_passed,
                        doctest_passed: gate_rep.doctest_passed,
                        diagnostics: gate_rep.diagnostics,
                    };

                    Ok((repository_id, proposal_id, section_target, four_gate_verdict))
                })
                .await
                .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))??;

            let outcome = vox_search::promotion::stage_verified_prose_heal_proposal(
                db,
                target_root,
                vox_search::promotion::StageHealProposalInput {
                    proposal_id,
                    repository_id,
                    doc_path: doc_path.clone(),
                    summary_claim_rewrite,
                    prose_note,
                    evidence_citations,
                    mechanical_input: vox_search::kb_staleness::MechanicalEvidenceInput {
                        doc_path,
                        ..Default::default()
                    },
                    has_mechanical_anchors: true,
                    llm_config: None,
                    section_target,
                    four_gate_verdict: Some(four_gate_verdict),
                    require_four_gates: true,
                },
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
            Ok(serde_json::to_value(outcome).unwrap_or_default())
        }
        "wiki_heal_scan" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let target_root_owned = target_root.to_path_buf();
            let repo = tokio::task::spawn_blocking(move || {
                vox_repository::discover_repository_or_fallback(&target_root_owned)
            })
            .await
            .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))?;
            let rewriter = crate::openwiki_llm::LlmSectionProseRewriter::from_default_model();
            let judge = crate::openwiki_llm::LlmEntailmentJudge::from_default_model();
            scan_and_stage_openwiki_heals(
                db,
                target_root,
                &repo.repository_id,
                &rewriter,
                Some(&judge),
            )
            .await
        }
        "wiki_heal_approve" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let id = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `proposal_id` for `wiki_heal_approve`".to_string())?;
            let reviewer = args
                .get("reviewed_by")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-operator");
            let note = args.get("review_note").and_then(|v| v.as_str());
            let row = db
                .kb_heal_proposal_get(id)
                .await
                .map_err(|e| format!("kb_heal_proposal_get failed: {e}"))?
                .ok_or_else(|| format!("Heal proposal `{id}` not found"))?;
            if row.status != "pending" {
                return Err(format!(
                    "Cannot approve heal proposal `{id}`: current status is `{}` (expected `pending`)",
                    row.status
                ));
            }
            let updated = db
                .kb_heal_proposal_update_status(id, "approved", Some(reviewer), note)
                .await
                .map_err(|e| format!("kb_heal_proposal_update_status failed: {e}"))?;
            Ok(serde_json::json!({
                "action": action,
                "proposal_id": id,
                "status": "approved",
                "updated": updated,
            }))
        }
        "wiki_staleness_queue" => {
            let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
            let target_root_owned = target_root.to_path_buf();
            let today_for_task = today.clone();
            let queue = tokio::task::spawn_blocking(move || {
                vox_search::kb_staleness::collect_repo_staleness_queue(
                    &target_root_owned,
                    &today_for_task,
                    &std::collections::BTreeMap::new(),
                    100,
                    100_000,
                )
            })
            .await
            .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))?;
            Ok(serde_json::json!({
                "action": action,
                "today": today,
                "count": queue.len(),
                "queue": queue,
            }))
        }
        "wiki_heal_apply" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let id = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `proposal_id` for `wiki_heal_apply`".to_string())?;
            let reviewer = args
                .get("reviewed_by")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-operator");
            let note = args.get("review_note").and_then(|v| v.as_str());
            let written = vox_search::promotion::apply_staged_heal_proposal(
                db,
                target_root,
                id,
                reviewer,
                note,
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
            let _ = crate::kb_tools::library::ensure_kb_indexed_for_repo(db, target_root).await;
            Ok(serde_json::json!({
                "action": action,
                "proposal_id": id,
                "status": "applied",
                "path": written.display().to_string(),
            }))
        }
        "wiki_heal_reject" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let id = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `proposal_id` for `wiki_heal_reject`".to_string())?;
            let reviewer = args
                .get("reviewed_by")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-operator");
            let note = args.get("review_note").and_then(|v| v.as_str());
            let updated = db
                .kb_heal_proposal_update_status(id, "rejected", Some(reviewer), note)
                .await
                .map_err(|e| format!("kb_heal_proposal_update_status failed: {e}"))?;
            Ok(serde_json::json!({
                "action": action,
                "proposal_id": id,
                "status": "rejected",
                "updated": updated,
            }))
        }
        "wiki_heal_demote" => {
            let db = state
                .db
                .as_ref()
                .ok_or_else(|| "VoxDb is not attached to MCP server state".to_string())?;
            let reviewer = args
                .get("reviewed_by")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-operator");
            let note = args.get("review_note").and_then(|v| v.as_str());
            let superseded_by = args.get("superseded_by").and_then(|v| v.as_str());

            if let Some(id) = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let row = db
                    .kb_heal_proposal_get(id)
                    .await
                    .map_err(|e| format!("kb_heal_proposal_get failed: {e}"))?
                    .ok_or_else(|| format!("Heal proposal `{id}` not found"))?;
                let target_root_owned = target_root.to_path_buf();
                let doc_path_owned = row.doc_path.clone();
                let superseded_by_owned = superseded_by.map(str::to_string);
                tokio::task::spawn_blocking(move || {
                    vox_search::kb_staleness::demote_docs_batch(
                        &target_root_owned,
                        std::slice::from_ref(&doc_path_owned),
                        superseded_by_owned.as_deref(),
                    )
                    .map_err(|e| format!("demote_docs_batch failed: {e}"))
                })
                .await
                .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))??;
                let updated = db
                    .kb_heal_proposal_update_status(id, "demoted_to_legacy", Some(reviewer), note)
                    .await
                    .map_err(|e| format!("kb_heal_proposal_update_status failed: {e}"))?;
                let _ = crate::kb_tools::library::ensure_kb_indexed_for_repo(db, target_root).await;
                Ok(serde_json::json!({
                    "action": action,
                    "proposal_id": id,
                    "doc_path": row.doc_path,
                    "status": "demoted_to_legacy",
                    "updated": updated,
                }))
            } else if let Some(doc_path) = args
                .get("doc_path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let target_root_owned = target_root.to_path_buf();
                let doc_path_owned = doc_path.to_string();
                let superseded_by_owned = superseded_by.map(str::to_string);
                let demoted = tokio::task::spawn_blocking(move || {
                    vox_search::kb_staleness::demote_docs_batch(
                        &target_root_owned,
                        &[doc_path_owned],
                        superseded_by_owned.as_deref(),
                    )
                    .map_err(|e| format!("demote_docs_batch failed: {e}"))
                })
                .await
                .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))??;
                let _ = crate::kb_tools::library::ensure_kb_indexed_for_repo(db, target_root).await;
                Ok(serde_json::json!({
                    "action": action,
                    "doc_path": doc_path,
                    "demoted": demoted,
                    "status": "demoted_to_legacy",
                }))
            } else if let Some(doc_paths) = args
                .get("doc_paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| {
                            x.as_str()
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|v| !v.is_empty())
            {
                let target_root_owned = target_root.to_path_buf();
                let doc_paths_owned = doc_paths.clone();
                let superseded_by_owned = superseded_by.map(str::to_string);
                let demoted = tokio::task::spawn_blocking(move || {
                    vox_search::kb_staleness::demote_docs_batch(
                        &target_root_owned,
                        &doc_paths_owned,
                        superseded_by_owned.as_deref(),
                    )
                    .map_err(|e| format!("demote_docs_batch failed: {e}"))
                })
                .await
                .map_err(|e| format!("openwiki action `{action}` task failed: {e}"))??;
                let _ = crate::kb_tools::library::ensure_kb_indexed_for_repo(db, target_root).await;
                Ok(serde_json::json!({
                    "action": action,
                    "doc_paths": doc_paths,
                    "demoted": demoted,
                    "status": "demoted_to_legacy",
                }))
            } else {
                Err(
                    "Missing `proposal_id`, `doc_path`, or `doc_paths` for `wiki_heal_demote`"
                        .to_string(),
                )
            }
        }
        other => Err(format!("Unsupported OpenWiki action `{other}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn repo_catalog_refresh_wiki_actions_and_status_inspect_openwiki() {
        let dir = std::env::temp_dir().join(format!("vox-mcp-openwiki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"mcp-wiki\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        let state = ServerState::new_test().await;
        let res_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "wiki_init",
                "path": dir.display().to_string(),
            }),
        )
        .await;
        let res: serde_json::Value = serde_json::from_str(&res_str).unwrap();
        assert_eq!(res["success"], true, "{res}");
        assert_eq!(res["data"]["initialized"], true);
        assert_eq!(res["data"]["page_count"], 6);
        assert_eq!(res["data"]["legacy_mermaid_blocks"], 0);

        let st_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "wiki_status",
                "path": dir.display().to_string(),
            }),
        )
        .await;
        let st: serde_json::Value = serde_json::from_str(&st_str).unwrap();
        assert_eq!(st["success"], true, "{st}");
        assert_eq!(st["data"]["stale_pages"], serde_json::json!([]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_wiki_staleness_queue_and_direct_demote_tests() {
        let (gs, _db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let state = gs.server_state();
        let dir = std::env::temp_dir().join(format!("vox-mcp-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let docs = dir.join("docs/src");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"mcp-stale\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        // Overdue doc
        std::fs::write(
            docs.join("overdue.md"),
            "---\ntitle: Overdue\nstatus: \"current\"\nreview_by: \"2026-01-01\"\n---\n# Overdue\nText\n",
        )
        .unwrap();

        let queue_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_staleness_queue",
                "path": dir.display().to_string(),
            }),
        )
        .await;
        let q: serde_json::Value = serde_json::from_str(&queue_str).unwrap();
        assert_eq!(q["success"], true, "{q}");
        assert!(q["data"]["count"].as_u64().unwrap_or(0) >= 1);

        let demote_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_demote",
                "path": dir.display().to_string(),
                "doc_path": "docs/src/overdue.md",
                "superseded_by": "docs/src/new_ssot.md",
            }),
        )
        .await;
        let d: serde_json::Value = serde_json::from_str(&demote_str).unwrap();
        assert_eq!(d["success"], true, "{d}");
        assert_eq!(d["data"]["status"], "demoted_to_legacy");

        let content = std::fs::read_to_string(docs.join("overdue.md")).unwrap();
        assert!(content.contains("status: \"legacy\""));
        assert!(content.contains("superseded_by: \"docs/src/new_ssot.md\""));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_wiki_heal_propose_list_apply_demote_and_reject_cycle() {
        let (gs, _db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let state = gs.server_state();
        let dir = std::env::temp_dir().join(format!("vox-mcp-heal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/auth.rs"), "pub fn check() -> bool { true }\n").unwrap();

        let init_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_init",
                "path": dir.display().to_string(),
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&init_str).unwrap()["success"],
            true
        );

        let propose_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_propose",
                "path": dir.display().to_string(),
                "proposal_id": "heal-p1",
                "doc_path": "docs/openwiki/interfaces-and-apis.md",
                "prose_note": "Verified `check` entry point.",
                "evidence_citations": ["[src/auth.rs:L1-L1]"],
            }),
        )
        .await;
        let prop: serde_json::Value = serde_json::from_str(&propose_str).unwrap();
        assert_eq!(prop["success"], true, "{prop}");

        let list_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_list",
                "status": "pending",
            }),
        )
        .await;
        let listed: serde_json::Value = serde_json::from_str(&list_str).unwrap();
        assert_eq!(listed["data"]["count"], 1, "{listed}");

        let unapproved_apply_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_apply",
                "path": dir.display().to_string(),
                "proposal_id": "heal-p1",
                "reviewed_by": "qa",
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&unapproved_apply_str).unwrap()["success"],
            false,
            "pending proposal must not apply before approval: {unapproved_apply_str}"
        );

        let approve_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_approve",
                "path": dir.display().to_string(),
                "proposal_id": "heal-p1",
                "reviewed_by": "qa",
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&approve_str).unwrap()["data"]["status"],
            "approved",
            "{approve_str}"
        );

        let apply_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_apply",
                "path": dir.display().to_string(),
                "proposal_id": "heal-p1",
                "reviewed_by": "qa",
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&apply_str).unwrap()["data"]["status"],
            "applied"
        );
        assert!(
            std::fs::read_to_string(dir.join("docs/openwiki/interfaces-and-apis.md"))
                .unwrap()
                .contains("Verified `check` entry point.")
        );

        let demote_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_demote",
                "path": dir.display().to_string(),
                "proposal_id": "heal-p1",
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&demote_str).unwrap()["data"]["status"],
            "demoted_to_legacy"
        );
        assert!(
            std::fs::read_to_string(dir.join("docs/openwiki/interfaces-and-apis.md"))
                .unwrap()
                .contains("status: \"legacy\"")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_wiki_build_on_docs_src_repo_targets_docs_src_and_creates_no_docs_wiki() {
        let dir = std::env::temp_dir().join(format!("vox-mcp-docsrc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs/src")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"mcp-docsrc\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/lib.rs"),
            "pub fn alpha_entry() -> bool { true }\n",
        )
        .unwrap();

        let state = ServerState::new_test().await;
        let res_str = repo_catalog_refresh(
            &state,
            serde_json::json!({"action": "wiki_build", "path": dir.display().to_string()}),
        )
        .await;
        let res: serde_json::Value = serde_json::from_str(&res_str).unwrap();
        assert_eq!(res["success"], true, "{res}");
        assert_eq!(res["data"]["initialized"], true, "{res}");
        assert!(dir.join("docs/src/openwiki/README.md").is_file());
        assert!(!dir.join("docs/wiki").exists(), "must not create docs/wiki");
        let l2 =
            std::fs::read_to_string(dir.join("docs/src/openwiki/interfaces-and-apis.md")).unwrap();
        assert!(
            l2.contains("alpha_entry"),
            "real extraction, not a 1-node stub"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn wiki_heal_propose_rejects_out_of_bounds_section_target() {
        let (gs, _db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let state = gs.server_state();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("src")).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/openwiki")).unwrap();
        std::fs::write(tmp.path().join("src/a.rs"), "pub fn ok() {}\n").unwrap();
        std::fs::write(
            tmp.path().join("docs/openwiki/guide.md"),
            "---\ntitle: Guide\nstatus: \"current\"\n---\n\n# Guide\n\nLine one.\n",
        )
        .unwrap();

        let oob_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_propose",
                "path": tmp.path().display().to_string(),
                "doc_path": "docs/openwiki/guide.md",
                "evidence_citations": ["[src/a.rs:L1-L1]"],
                "section_target": {
                    "line_start": 1,
                    "line_end": 999,
                    "replacement_prose": "x"
                }
            }),
        )
        .await;
        let oob: serde_json::Value = serde_json::from_str(&oob_str).unwrap();
        assert_eq!(oob["success"], false, "OOB end must fail closed: {oob}");

        let zero_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_propose",
                "path": tmp.path().display().to_string(),
                "doc_path": "docs/openwiki/guide.md",
                "evidence_citations": ["[src/a.rs:L1-L1]"],
                "section_target": {
                    "line_start": 0,
                    "line_end": 1,
                    "replacement_prose": "x"
                }
            }),
        )
        .await;
        let zero: serde_json::Value = serde_json::from_str(&zero_str).unwrap();
        assert_eq!(
            zero["success"], false,
            "line_start 0 must fail closed: {zero}"
        );
    }

    #[tokio::test]
    async fn wiki_heal_scan_and_approve_stage_real_section_targets_with_unique_ids_and_surface_errors()
     {
        use wiremock::matchers::{body_string_contains, method};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let (gs, db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let state = gs.server_state();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("src")).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/openwiki")).unwrap();
        std::fs::create_dir_all(tmp.path().join("contracts/reports/docs-freshness")).unwrap();
        std::fs::write(
            tmp.path().join("src/limits.rs"),
            "pub const MAX_RETRIES: usize = 5;\npub const MAX_WORKERS: usize = 8;\n",
        )
        .unwrap();
        let doc_md = "---\ntitle: Limits\nstatus: \"current\"\n---\n\n# Limits\n\nRetries cap at 3 attempts. See `src/limits.rs`.\n\nWorkers cap at 4 threads. See `src/limits.rs`.\n\nTimeouts cap at 10 seconds. See `src/limits.rs`.\n";
        std::fs::write(tmp.path().join("docs/openwiki/limits.md"), doc_md).unwrap();

        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(tmp.path()).unwrap();
        let mut memo = std::collections::HashMap::new();
        let live_claims = vox_doc_pipeline::claims::self_heal_bot::extract_doc_claims_at_head(
            tmp.path(),
            &registry,
            "docs/openwiki/limits.md",
            doc_md,
            &mut memo,
        );
        assert_eq!(live_claims.len(), 3, "{live_claims:?}");
        assert_eq!(live_claims[0].line, 8);
        assert_eq!(live_claims[1].line, 10);
        assert_eq!(live_claims[2].line, 12);

        let grounded0 = vox_doc_pipeline::claims::self_heal_bot::verify_claim_grounded(
            tmp.path(),
            &registry,
            &live_claims[0],
        );
        let grounded1 = vox_doc_pipeline::claims::self_heal_bot::verify_claim_grounded(
            tmp.path(),
            &registry,
            &live_claims[1],
        );
        assert!(
            !grounded0.evidence_citations.is_empty() && !grounded1.evidence_citations.is_empty(),
            "live claims must resolve deterministic citations: {grounded0:?} {grounded1:?}"
        );

        let mut entries = std::collections::BTreeMap::new();
        entries.insert(
            vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache::key_for_claim(&live_claims[0]),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: live_claims[0].line,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: grounded0.evidence_citations.clone(),
                rationale: "3 vs 5".into(),
                estimated_tokens: 10,
            },
        );
        entries.insert(
            vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache::key_for_claim(&live_claims[1]),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: live_claims[1].line,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: grounded1.evidence_citations.clone(),
                rationale: "4 vs 8".into(),
                estimated_tokens: 10,
            },
        );
        // Poisoned/OOB citation with an otherwise valid live HEAD cache key must be rejected.
        entries.insert(
            vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache::key_for_claim(&live_claims[2]),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: live_claims[2].line,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: vec!["[src/limits.rs:L1-L999]".into()],
                rationale: "oob span".into(),
                estimated_tokens: 10,
            },
        );
        // Stale/forged cache key with valid on-disk citation must be rejected.
        entries.insert(
            "stale-forged-key::0000".to_string(),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: live_claims[0].line,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: grounded0.evidence_citations.clone(),
                rationale: "stale cache key".into(),
                estimated_tokens: 10,
            },
        );
        let cache = vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache {
            entries,
            cache_hits: 0,
            cache_misses: 4,
            tokens_spent: 40,
            ..Default::default()
        };
        std::fs::write(
            tmp.path()
                .join("contracts/reports/docs-freshness/llm-verify-cache.v1.json"),
            serde_json::to_string_pretty(&cache).unwrap(),
        )
        .unwrap();

        let server = MockServer::start().await;
        let mk = |content: &str| {
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "chatcmpl-scan",
                "model": "test-model",
                "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 12, "completion_tokens": 8}
            }))
        };
        Mock::given(method("POST"))
            .and(body_string_contains("Retries cap at 3 attempts."))
            .respond_with(mk("Retries cap at 5 attempts (`MAX_RETRIES`)."))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_string_contains("Workers cap at 4 threads."))
            .respond_with(mk("Workers cap at 8 threads (`MAX_WORKERS`)."))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_string_contains("CLAIM ("))
            .respond_with(mk(r#"{"verdict":"verified","rationale":"grounded"}"#))
            .mount(&server)
            .await;

        let mut cfg = vox_actor_runtime::llm::LlmConfig::openai("test-model");
        cfg.api_key = Some("test-key".into());
        cfg.base_url = Some(format!("{}/v1/chat/completions", server.uri()));
        let rewriter = crate::openwiki_llm::LlmSectionProseRewriter::new(cfg.clone());
        let judge = crate::openwiki_llm::LlmEntailmentJudge::new(cfg);

        let repo_id = "test-repo";
        let scan_val =
            scan_and_stage_openwiki_heals(&db, tmp.path(), repo_id, &rewriter, Some(&judge))
                .await
                .expect("scan ok");
        assert_eq!(scan_val["proposals_staged"], 2, "{scan_val}");
        let errs = scan_val["errors"].as_array().expect("errors array");
        assert_eq!(
            errs.len(),
            2,
            "expected 2 surfaced errors (poisoned citation + stale key): {scan_val}"
        );
        assert!(
            errs.iter()
                .any(|e| e.as_str().unwrap_or("").contains("not corroborated")),
            "expected uncorroborated citation rejection in errors: {scan_val}"
        );
        assert!(
            errs.iter()
                .any(|e| e.as_str().unwrap_or("").contains("stale or poisoned")),
            "expected stale cache key rejection in errors: {scan_val}"
        );

        let id1 = format!("heal:{repo_id}:docs-openwiki-limits.md:L8-L8");
        let id2 = format!("heal:{repo_id}:docs-openwiki-limits.md:L10-L10");
        let p1 = db.kb_heal_proposal_get(&id1).await.unwrap().expect("p1");
        let p2 = db.kb_heal_proposal_get(&id2).await.unwrap().expect("p2");
        assert!(
            p1.patched_markdown
                .contains("Retries cap at 5 attempts (`MAX_RETRIES`).")
        );
        assert!(
            p2.patched_markdown
                .contains("Workers cap at 8 threads (`MAX_WORKERS`).")
        );
        assert!(!p1.patched_markdown.contains("- Grounded heal note:"));
        assert!(!p2.patched_markdown.contains("- Grounded heal note:"));

        let approve_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_approve",
                "path": tmp.path().display().to_string(),
                "proposal_id": id1,
                "reviewed_by": "qa-reviewer",
                "review_note": "looks grounded"
            }),
        )
        .await;
        let appr: serde_json::Value = serde_json::from_str(&approve_str).unwrap();
        assert_eq!(appr["success"], true, "{appr}");
        assert_eq!(appr["data"]["status"], "approved");
        assert_eq!(appr["data"]["updated"], true);
        let after = db
            .kb_heal_proposal_get(&id1)
            .await
            .unwrap()
            .expect("p1 after");
        assert_eq!(after.status, "approved");

        // Re-approving an already-approved proposal must fail loudly
        let reapprove_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_approve",
                "path": tmp.path().display().to_string(),
                "proposal_id": id1,
                "reviewed_by": "qa-reviewer",
            }),
        )
        .await;
        let reappr: serde_json::Value = serde_json::from_str(&reapprove_str).unwrap();
        assert_eq!(
            reappr["success"], false,
            "approving non-pending proposal must fail: {reappr}"
        );

        // Approving a missing proposal must fail loudly
        let missing_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_approve",
                "path": tmp.path().display().to_string(),
                "proposal_id": "does-not-exist",
            }),
        )
        .await;
        let missing: serde_json::Value = serde_json::from_str(&missing_str).unwrap();
        assert_eq!(missing["success"], false, "{missing}");

        // Reject p2 and ensure approving a rejected proposal fails loudly
        let reject_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_reject",
                "path": tmp.path().display().to_string(),
                "proposal_id": id2,
            }),
        )
        .await;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&reject_str).unwrap()["success"],
            true
        );
        let appr_rej_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_approve",
                "path": tmp.path().display().to_string(),
                "proposal_id": id2,
            }),
        )
        .await;
        let appr_rej: serde_json::Value = serde_json::from_str(&appr_rej_str).unwrap();
        assert_eq!(
            appr_rej["success"], false,
            "approving rejected proposal must fail: {appr_rej}"
        );
    }

    #[tokio::test]
    async fn wiki_heal_propose_enforces_path_jail_requires_replacement_prose_and_includes_line_range_in_fallback_id()
     {
        let (gs, _db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let state = gs.server_state();
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let outside = tmp.path().join("outside.md");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(repo.join("docs/openwiki")).unwrap();
        std::fs::write(&outside, "# Secret\n").unwrap();
        std::fs::write(
            repo.join("src/a.rs"),
            "pub const LIMIT_A: usize = 5;\npub const LIMIT_B: usize = 9;\n",
        )
        .unwrap();
        std::fs::write(
            repo.join("docs/openwiki/guide.md"),
            "---\ntitle: Guide\nstatus: \"current\"\n---\n\n# Guide\n\nLimit A is 3.\n\nLimit B is 4.\n",
        )
        .unwrap();

        // 1. Out-of-scope doc_path (`..` and non-docs/) rejected before reading
        for bad_doc in ["../outside.md", "src/a.rs", "docs/../../outside.md"] {
            let res_str = repo_catalog_refresh(
                state,
                serde_json::json!({
                    "action": "wiki_heal_propose",
                    "path": repo.display().to_string(),
                    "doc_path": bad_doc,
                    "evidence_citations": ["[src/a.rs:L1-L1]"],
                    "prose_note": "note"
                }),
            )
            .await;
            let res: serde_json::Value = serde_json::from_str(&res_str).unwrap();
            assert_eq!(
                res["success"], false,
                "path `{bad_doc}` must fail closed: {res}"
            );
        }

        // 2. Missing or non-string replacement_prose fails closed (never defaults to "")
        for bad_sec in [
            serde_json::json!({"line_start": 8, "line_end": 8}),
            serde_json::json!({"line_start": 8, "line_end": 8, "replacement_prose": 123}),
            serde_json::json!({"line_start": 8, "line_end": 8, "replacement_prose": "   "}),
        ] {
            let res_str = repo_catalog_refresh(
                state,
                serde_json::json!({
                    "action": "wiki_heal_propose",
                    "path": repo.display().to_string(),
                    "doc_path": "docs/openwiki/guide.md",
                    "evidence_citations": ["[src/a.rs:L1-L1]"],
                    "section_target": bad_sec
                }),
            )
            .await;
            let res: serde_json::Value = serde_json::from_str(&res_str).unwrap();
            assert_eq!(
                res["success"], false,
                "invalid replacement_prose must fail closed: {res}"
            );
        }

        // 3. Fallback proposal_id includes `:L{start}-L{end}` when section_target is present
        let ok_str = repo_catalog_refresh(
            state,
            serde_json::json!({
                "action": "wiki_heal_propose",
                "path": repo.display().to_string(),
                "doc_path": "docs/openwiki/guide.md",
                "evidence_citations": ["[src/a.rs:L1-L1]"],
                "section_target": {
                    "line_start": 8,
                    "line_end": 8,
                    "replacement_prose": "Limit A is 5."
                }
            }),
        )
        .await;
        let ok: serde_json::Value = serde_json::from_str(&ok_str).unwrap();
        assert_eq!(ok["success"], true, "{ok}");
        let pid = ok["data"]["proposal_id"].as_str().unwrap_or("");
        assert!(
            pid.ends_with(":docs/openwiki/guide.md:L8-L8"),
            "expected fallback proposal_id with :L8-L8, got `{pid}`"
        );

        // 4. Whole-token matching does not leak short substrings like `rs`, `src`, `fn`
        let spans = vec![vox_doc_pipeline::claims::llm_verifier::EvidenceSpan {
            citation: "[src/a.rs:L1-L2]".into(),
            text: "pub const LIMIT_A: usize = 5;\npub fn_src_rs_helper() {}\n".into(),
        }];
        let syms = grounded_backtick_symbols_from_spans(
            "Check `LIMIT_A`, not `LIMIT`, `rs`, `src`, or `fn`.",
            &spans,
        );
        assert!(syms.contains("LIMIT_A"));
        assert!(!syms.contains("LIMIT"));
        assert!(!syms.contains("rs"));
        assert!(!syms.contains("src"));
        assert!(!syms.contains("fn"));
    }

    #[tokio::test]
    async fn repo_catalog_init_and_add_reject_parent_dir_traversal() {
        let state = ServerState::new_test().await;
        for action in ["init", "add"] {
            let res_str = repo_catalog_refresh(
                &state,
                serde_json::json!({
                    "action": action,
                    "path": "../../etc",
                }),
            )
            .await;
            let res: serde_json::Value = serde_json::from_str(&res_str).unwrap();
            assert_eq!(
                res["success"], false,
                "action `{action}` must reject `../../etc`: {res}"
            );
            let err = res["error"].as_str().unwrap_or("");
            assert!(
                err.contains(".."),
                "expected parent-dir rejection message for `{action}`, got: {err}"
            );
        }
    }

    #[tokio::test]
    async fn inspect_openwiki_summary_fast_handles_uninitialized_clean_and_stale_states() {
        let dir = std::env::temp_dir().join(format!(
            "vox-mcp-openwiki-fast-summary-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"mcp-fast-wiki\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), "pub fn ping() -> bool { true }\n").unwrap();

        // 1. Before init: falls back to live openwiki_status with initialized == false.
        let uninit = inspect_openwiki_summary_fast(&dir, false);
        assert_eq!(uninit["initialized"], false, "{uninit}");
        assert_eq!(uninit["manifest_present"], false, "{uninit}");
        assert_eq!(uninit["page_count"], 0, "{uninit}");

        // 2. After wiki_init via spawn_blocking path: fast manifest status reports clean.
        let state = ServerState::new_test().await;
        let init_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "wiki_init",
                "path": dir.display().to_string(),
            }),
        )
        .await;
        let init: serde_json::Value = serde_json::from_str(&init_str).unwrap();
        assert_eq!(init["success"], true, "{init}");
        assert_eq!(init["data"]["initialized"], true, "{init}");

        let clean = inspect_openwiki_summary_fast(&dir, false);
        assert_eq!(clean["initialized"], true, "{clean}");
        assert_eq!(clean["manifest_present"], true, "{clean}");
        assert_eq!(clean["status_mode"], "manifest_cache", "{clean}");
        assert_eq!(clean["page_count"], 6, "{clean}");
        assert_eq!(clean["stale_pages"], serde_json::json!([]), "{clean}");

        // 3. After modifying README.md: fast manifest summary flags it stale.
        let readme = dir.join("docs/openwiki/README.md");
        let orig = std::fs::read_to_string(&readme).unwrap();
        std::fs::write(&readme, orig.replace("Repository:", "DriftedRepository:")).unwrap();
        let stale = inspect_openwiki_summary_fast(&dir, false);
        let stale_list = stale["stale_pages"].as_array().expect("stale_pages array");
        assert!(
            stale_list.iter().any(|v| v.as_str() == Some("README.md")),
            "expected README.md in stale_pages: {stale}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn repo_status_openwiki_without_manifest_skips_repo_walk() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = ServerState::new_test().await;
        state.repository.root = tmp.path().to_path_buf();
        let res: serde_json::Value = serde_json::from_str(&repo_status(&state).await).unwrap();
        let wiki = &res["data"]["openwiki"];
        assert_eq!(wiki["status_mode"], "no_manifest", "{res}");
        assert_eq!(wiki["initialized"], false, "{res}");
    }

    #[tokio::test]
    async fn wiki_heal_scan_fails_closed_on_corrupt_or_oversized_cache() {
        let (_gs, db) = crate::gui_ops::test_support::gateway_with_memory_db().await;
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("contracts/reports/docs-freshness");
        std::fs::create_dir_all(&cache_dir).unwrap();
        let cache_path = cache_dir.join("llm-verify-cache.v1.json");

        let mut cfg = vox_actor_runtime::llm::LlmConfig::openai("test-model");
        cfg.api_key = Some("test-key".into());
        let rewriter = crate::openwiki_llm::LlmSectionProseRewriter::new(cfg.clone());
        let judge = crate::openwiki_llm::LlmEntailmentJudge::new(cfg);

        // 1. Corrupt JSON fails closed with Err
        std::fs::write(&cache_path, "{not valid json").unwrap();
        let corrupt_err =
            scan_and_stage_openwiki_heals(&db, tmp.path(), "test-repo", &rewriter, Some(&judge))
                .await
                .expect_err("corrupt verify cache must fail closed");
        assert!(
            corrupt_err.contains("failed to load verify cache"),
            "unexpected error: {corrupt_err}"
        );

        // 2. Oversized cache (> MAX_VERIFY_CACHE_BYTES) fails closed with Err
        let oversize =
            vec![b' '; vox_doc_pipeline::claims::llm_verifier::MAX_VERIFY_CACHE_BYTES + 1];
        std::fs::write(&cache_path, oversize).unwrap();
        let oversize_err =
            scan_and_stage_openwiki_heals(&db, tmp.path(), "test-repo", &rewriter, Some(&judge))
                .await
                .expect_err("oversized verify cache must fail closed");
        assert!(
            oversize_err.contains("MAX_VERIFY_CACHE_BYTES"),
            "unexpected error: {oversize_err}"
        );
    }

    #[test]
    fn compute_flywheel_telemetry_fast_reads_bounded_reports_and_auto_regions() {
        let tmp = tempfile::tempdir().unwrap();
        let reports = tmp.path().join("contracts/reports/docs-freshness");
        std::fs::create_dir_all(&reports).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/src/tutorials")).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/src/reference")).unwrap();

        std::fs::write(
            reports.join("ledger.v1.json"),
            serde_json::to_string(&serde_json::json!({
                "pages": {
                    "docs/src/tutorials/start.md": {
                        "status": "current",
                        "state": "drifting",
                        "anchors": [{
                            "id": "fm:crate:vox",
                            "source": "frontmatter",
                            "content_hash": "aaa",
                            "verified_hash": "bbb"
                        }]
                    },
                    "docs/src/tutorials/guide.mdx": {
                        "status": "current",
                        "state": "drifting",
                        "anchors": [{
                            "id": "fm:guide",
                            "source": "frontmatter",
                            "content_hash": "ccc",
                            "verified_hash": "unverified-enrolled"
                        }]
                    },
                    "docs/src/reference/cli.md": {
                        "status": "current",
                        "state": "verified",
                        "anchors": [{
                            "id": "fallback:doctest.rs",
                            "source": "fallback",
                            "content_hash": "ddd",
                            "verified_hash": "ddd"
                        }]
                    },
                    "docs/src/reference/legacy.md": {
                        "status": "deprecated",
                        "state": "historical",
                        "anchors": []
                    },
                    "docs/src/reference/api.generated.md": {
                        "status": "current",
                        "state": "verified",
                        "anchors": []
                    },
                    "docs/src/architecture/internal.md": {
                        "status": "current",
                        "state": "verified",
                        "anchors": [{ "id": "fm:internal", "source": "frontmatter" }]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        std::fs::write(
            tmp.path().join("docs/src/tutorials/start.md"),
            "---\ntitle: \"Start\"\nstatus: \"current\"\n---\n# Start\n<!-- openwiki:auto:start id=intro -->\nhello\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("docs/src/tutorials/guide.mdx"),
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n# Guide\n{/* openwiki:auto:start id=intro */}\nhello\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("docs/src/reference/cli.md"),
            "---\ntitle: \"CLI\"\nstatus: \"current\"\n---\n# CLI\n```md\n<!-- openwiki:auto:start id=fake -->\n```\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("docs/src/reference/legacy.md"),
            "---\ntitle: \"Legacy\"\nstatus: \"deprecated\"\n---\n# Legacy\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("docs/src/reference/api.generated.md"),
            "# Generated\n",
        )
        .unwrap();
        std::fs::create_dir_all(tmp.path().join("contracts/cli")).unwrap();
        std::fs::write(
            tmp.path().join("contracts/cli/command-registry.yaml"),
            "operations:\n- surface: vox-cli\n  status: active\n  path:\n  - undocumented\n",
        )
        .unwrap();

        std::fs::write(
            reports.join("llm-verify-cache.v1.json"),
            serde_json::to_string(&serde_json::json!({
                "entries": {
                    "k1": { "verdict": "verified" },
                    "k2": { "verdict": "drifted" },
                    "k3": { "verdict": "uncertain" },
                    "k4": { "verdict": "uncertain" }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        std::fs::write(
            reports.join("bot-metrics.v1.json"),
            serde_json::to_string(&serde_json::json!({
                "open_draft_branches": {
                    "branch-a": {},
                    "branch-b": {}
                }
            }))
            .unwrap(),
        )
        .unwrap();

        // No metrics.v1.json overrides: exercises live fallbacks for region coverage, tier-0 queue, and scaffold count.
        let t = compute_flywheel_telemetry_fast(tmp.path());
        assert_eq!(t["reader_enrolled_anchors_pct"], 66.7, "{t}");
        assert_eq!(t["reader_auto_regions_pct"], 66.7, "{t}");
        assert_eq!(t["nli_decisive_rate_pct"], 50.0, "{t}");
        assert_eq!(t["open_draft_pr_count"], 2, "{t}");
        assert_eq!(t["blast_radius_tier0_count"], 1, "{t}");
        assert_eq!(t["scaffold_candidate_count"], 1, "{t}");
    }

    #[tokio::test]
    async fn external_catalog_repos_require_git_marker_and_enforce_forced_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("workspace");
        let non_git = tmp.path().join("not-a-repo");
        let ext_repo = tmp.path().join("ext-repo");
        std::fs::create_dir_all(ws.join(".git")).unwrap();
        std::fs::create_dir_all(&non_git).unwrap();
        std::fs::create_dir_all(ext_repo.join(".git")).unwrap();
        std::fs::create_dir_all(ext_repo.join("docs/src")).unwrap();
        std::fs::create_dir_all(ext_repo.join("src")).unwrap();
        std::fs::write(
            ext_repo.join("Cargo.toml"),
            "[package]\nname = \"ext-repo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            ext_repo.join("src/lib.rs"),
            "pub fn ext_fn() -> bool { true }\n",
        )
        .unwrap();
        std::fs::write(
            ext_repo.join("docs/src/guide.md"),
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n# Guide\nBody.\n",
        )
        .unwrap();

        let mut state = ServerState::new_test().await;
        state.repository = vox_repository::discover_repository_or_fallback(&ws);

        // 1. action == "add" rejects external non-git directories (e.g. ~/.ssh, /etc)
        let rej_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "add",
                "path": non_git.display().to_string(),
            }),
        )
        .await;
        let rej: serde_json::Value = serde_json::from_str(&rej_str).unwrap();
        assert_eq!(
            rej["success"], false,
            "non-git external dir must fail: {rej}"
        );
        assert!(
            rej["error"].as_str().unwrap_or("").contains(".git"),
            "expected .git error, got: {rej}"
        );

        // 2. action == "add" accepts external git repo and forces read_only
        let add_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "add",
                "path": ext_repo.display().to_string(),
                "display_name": "ext-repo",
            }),
        )
        .await;
        let add: serde_json::Value = serde_json::from_str(&add_str).unwrap();
        assert_eq!(add["success"], true, "{add}");

        // 3. resolve_confined_wiki_target_root forces read_only=true for external catalog repo
        let (resolved, forced_ro) = resolve_confined_wiki_target_root(
            &state,
            &serde_json::json!({"path": ext_repo.display().to_string()}),
            false,
        )
        .await
        .expect("external catalog repo must resolve");
        assert_eq!(resolved, std::fs::canonicalize(&ext_repo).unwrap());
        assert!(forced_ro, "external catalog repo must force read_only=true");

        // 4. wiki_init redirects to external cache and NEVER mutates ext_repo on disk
        let init_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "wiki_init",
                "path": ext_repo.display().to_string(),
            }),
        )
        .await;
        let init: serde_json::Value = serde_json::from_str(&init_str).unwrap();
        assert_eq!(init["success"], true, "{init}");
        assert!(
            !ext_repo.join("docs/src/openwiki").exists()
                && !ext_repo.join("docs/openwiki").exists(),
            "wiki_init must never write into external catalog repository"
        );

        // 5. Mutating wiki_heal_* actions are refused on external catalog repo even without read_only=true
        let demote_str = repo_catalog_refresh(
            &state,
            serde_json::json!({
                "action": "wiki_heal_demote",
                "path": ext_repo.display().to_string(),
                "doc_path": "docs/src/guide.md",
            }),
        )
        .await;
        let demote: serde_json::Value = serde_json::from_str(&demote_str).unwrap();
        assert_eq!(
            demote["success"], false,
            "wiki_heal_demote must refuse external catalog repo: {demote}"
        );
        assert!(
            demote["error"].as_str().unwrap_or("").contains("read-only"),
            "expected read-only refusal, got: {demote}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn count_reader_auto_regions_pct_ignores_symlink_loops_and_symlinked_files() {
        use std::os::unix::fs::symlink;

        let tmp = tempfile::tempdir().unwrap();
        let tut = tmp.path().join("docs/src/tutorials");
        std::fs::create_dir_all(&tut).unwrap();
        std::fs::write(
            tut.join("real.md"),
            "---\ntitle: \"Real\"\nstatus: \"current\"\n---\n# Real\n<!-- openwiki:auto:start id=x -->\n",
        )
        .unwrap();
        let outside = tmp.path().join("outside.md");
        std::fs::write(
            &outside,
            "---\ntitle: \"Outside\"\nstatus: \"current\"\n---\n# Outside\nNo region.\n",
        )
        .unwrap();
        symlink(&tut, tut.join("loop_self")).unwrap();
        symlink(&outside, tut.join("linked.md")).unwrap();

        let pct = count_reader_auto_regions_pct(tmp.path());
        assert_eq!(
            pct,
            Some(100.0),
            "symlink loop must not hang and symlinked file must not be counted"
        );
    }
}
