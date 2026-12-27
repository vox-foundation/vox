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
    let openwiki = inspect_openwiki_summary(&target_root, is_ro);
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
) -> Result<std::path::PathBuf, String> {
    let Some(raw) = args
        .get("path")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(
            vox_repository::get_active_repository_context(&state.repository.root)
                .map(|c| std::path::PathBuf::from(c.root_path))
                .unwrap_or_else(|_| state.repository.root.clone()),
        );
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

    if let Ok(canon_state) = std::fs::canonicalize(&state.repository.root)
        && canon_target.starts_with(&canon_state)
    {
        return Ok(canon_target);
    }
    if let Ok(active) = vox_repository::get_active_repository_context(&state.repository.root)
        && let Ok(canon_active) = std::fs::canonicalize(&active.root_path)
        && canon_target.starts_with(&canon_active)
    {
        return Ok(canon_target);
    }
    if let Ok(catalog) = get_catalog(state).await {
        for desc in &catalog.repositories {
            for root_opt in [&desc.resolved_root, &desc.root_path] {
                if let Some(root_str) = root_opt.as_deref()
                    && let Ok(canon_entry) = std::fs::canonicalize(root_str)
                    && canon_target.starts_with(&canon_entry)
                {
                    return Ok(canon_target);
                }
            }
        }
    }
    if allow_temp_dir
        && let Ok(canon_tmp) = std::fs::canonicalize(std::env::temp_dir())
        && canon_target.starts_with(&canon_tmp)
    {
        return Ok(canon_target);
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
            let target_root =
                match resolve_confined_wiki_target_root(state, &args, cfg!(test)).await {
                    Ok(p) => p,
                    Err(e) => {
                        return ToolResult::<String>::err_with_remediation(e, REM_REPO_CATALOG)
                            .to_json();
                    }
                };
            let eff_read_only = read_only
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

/// Status payload backed by the shared `vox-doc-pipeline` engine (same pages, same regions as
/// `vox ci wiki-sync`). Keeps the legacy keys the Axis `OpenWikiHealStudio` reads.
fn inspect_openwiki_summary(target_root: &std::path::Path, read_only: bool) -> serde_json::Value {
    let ov = openwiki_override(target_root, read_only);
    let pages_rel = vox_doc_pipeline::pipeline::openwiki::openwiki_pages_rel(target_root);
    let rep =
        match vox_doc_pipeline::pipeline::openwiki::openwiki_status(target_root, ov.as_deref()) {
            Ok(rep) => rep,
            Err(e) => {
                return serde_json::json!({
                    "initialized": false,
                    "page_count": 0,
                    "total_pages": 0,
                    "auto_region_count": 0,
                    "legacy_mermaid_blocks": 0,
                    "stale_pages": [],
                    "pages": [],
                    "error": e,
                });
            }
        };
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

/// Run an OpenWiki action through the shared engine (no placeholder generator).
fn execute_openwiki_mcp_action(
    action: &str,
    target_root: &std::path::Path,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    use vox_doc_pipeline::pipeline::openwiki as ow;
    let ov = openwiki_override(target_root, read_only);
    let mut extra = serde_json::Map::new();
    match action {
        "wiki_init" => {
            let rep = ow::openwiki_init(target_root, ov.as_deref())?;
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
        }
        "wiki_build" => {
            let rep = ow::openwiki_build(target_root, true, ov.as_deref())?;
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
        }
        "wiki_sync" | "wiki_heal_tier1" => {
            let rep = ow::heal_tier1_deterministic(target_root, &[], true, ov.as_deref())?;
            extra.insert("llm_calls".into(), serde_json::json!(rep.llm_calls));
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
        }
        "wiki_diff" => {
            let rep = ow::openwiki_diff(target_root, ov.as_deref())?;
            extra.insert("has_changes".into(), serde_json::json!(rep.has_changes));
            extra.insert(
                "report".into(),
                serde_json::to_value(rep).unwrap_or_default(),
            );
        }
        "wiki_status" => {}
        other => return Err(format!("Unsupported OpenWiki action `{other}`")),
    }
    let mut summary = inspect_openwiki_summary(target_root, read_only);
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
        }
    }
    Ok(summary)
}

fn grounded_backtick_symbols_from_spans(
    text: &str,
    spans: &[vox_doc_pipeline::claims::llm_verifier::EvidenceSpan],
) -> std::collections::BTreeSet<String> {
    vox_doc_pipeline::claims::llm_verifier::grounded_backtick_symbols_from_spans(text, spans)
}

async fn scan_and_stage_openwiki_heals(
    db: &vox_db::VoxDb,
    target_root: &std::path::Path,
    repository_id: &str,
    rewriter: &crate::openwiki_llm::LlmSectionProseRewriter,
    judge: Option<&crate::openwiki_llm::LlmEntailmentJudge>,
) -> Result<serde_json::Value, String> {
    let cache_path = target_root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
    let mut staged_count = 0usize;
    let mut errors: Vec<String> = Vec::new();

    let raw_cache = match std::fs::read_to_string(&cache_path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(serde_json::json!({
                "action": "wiki_heal_scan",
                "scanned": true,
                "proposals_staged": 0,
                "errors": errors,
            }));
        }
        Err(e) => {
            errors.push(format!("failed to read {}: {e}", cache_path.display()));
            return Ok(serde_json::json!({
                "action": "wiki_heal_scan",
                "scanned": true,
                "proposals_staged": 0,
                "errors": errors,
            }));
        }
    };

    let cache = match serde_json::from_str::<vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache>(
        &raw_cache,
    ) {
        Ok(c) => c,
        Err(e) => {
            errors.push(format!("failed to parse {}: {e}", cache_path.display()));
            return Ok(serde_json::json!({
                "action": "wiki_heal_scan",
                "scanned": true,
                "proposals_staged": 0,
                "errors": errors,
            }));
        }
    };

    for verdict in cache.entries.values() {
        if verdict.verdict != vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted
            || verdict.evidence_citations.is_empty()
        {
            continue;
        }
        if let Err(e) = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
            target_root,
            &verdict.doc_path,
        ) {
            errors.push(format!(
                "{}:L{}: doc path rejected: {e}",
                verdict.doc_path, verdict.line
            ));
            continue;
        }
        let spans = match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
            target_root,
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
        | "wiki_heal_tier1" => execute_openwiki_mcp_action(action, target_root, read_only),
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
            let repo = vox_repository::discover_repository_or_fallback(target_root);
            let repository_id = args
                .get("repository_id")
                .and_then(|v| v.as_str())
                .unwrap_or(&repo.repository_id)
                .to_string();
            let doc_path = args
                .get("doc_path")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing `doc_path` for action `wiki_heal_propose`".to_string())?
                .to_string();
            let full_doc = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                target_root,
                &doc_path,
            )?;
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

            // Run four gates
            let orig_md = vox_bounded_fs::read_utf8_path_capped(&full_doc)
                .map_err(|e| format!("failed to read doc {}: {e}", full_doc.display()))?;
            let norm_orig = orig_md.replace("\r\n", "\n");
            let orig_lines: Vec<&str> = norm_orig.lines().collect();
            let section_target = if let Some(sec_val) =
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
                if start < 1 || start > end || end > orig_lines.len() {
                    return Err(format!(
                        "section_target bounds L{start}-L{end} out of range for `{doc_path}` ({} lines)",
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
            let proposal_id = args
                .get("proposal_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if let Some(ref sec) = section_target {
                        format!(
                            "heal:{}:{}:L{}-L{}",
                            repository_id, doc_path, sec.line_start, sec.line_end
                        )
                    } else {
                        format!("heal:{}:{}", repository_id, doc_path)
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
            } else if let Some(ref new_sum) = summary_claim_rewrite {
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
                if let Some(ref note) = prose_note {
                    p.push_str(&format!(
                        "\n- Grounded heal note: {} ({})\n",
                        note.trim(),
                        evidence_citations.join(" ")
                    ));
                }
                p
            };

            let gate_rep =
                vox_doc_pipeline::pipeline::openwiki_heal::verify_tier2_candidate_four_gates(
                    target_root,
                    &doc_path,
                    &norm_orig,
                    &patched_md,
                    &evidence_citations,
                );

            let four_gate_verdict = vox_search::promotion::ExternalFourGateVerdict {
                passed: gate_rep.passed,
                rewrite_guard_passed: gate_rep.rewrite_guard_passed,
                doc_lint_passed: gate_rep.doc_lint_passed,
                diagram_check_passed: gate_rep.diagram_check_passed,
                doctest_passed: gate_rep.doctest_passed,
                diagnostics: gate_rep.diagnostics,
            };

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
            let repo = vox_repository::discover_repository_or_fallback(target_root);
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
            let queue = vox_search::kb_staleness::collect_repo_staleness_queue(
                target_root,
                &today,
                &std::collections::BTreeMap::new(),
                100,
                100_000,
            );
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
                vox_search::kb_staleness::demote_docs_batch(
                    target_root,
                    std::slice::from_ref(&row.doc_path),
                    superseded_by,
                )
                .map_err(|e| format!("demote_docs_batch failed: {e}"))?;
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
                let demoted = vox_search::kb_staleness::demote_docs_batch(
                    target_root,
                    &[doc_path.to_string()],
                    superseded_by,
                )
                .map_err(|e| format!("demote_docs_batch failed: {e}"))?;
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
                let demoted = vox_search::kb_staleness::demote_docs_batch(
                    target_root,
                    &doc_paths,
                    superseded_by,
                )
                .map_err(|e| format!("demote_docs_batch failed: {e}"))?;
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
        std::fs::write(
            tmp.path().join("docs/openwiki/limits.md"),
            "---\ntitle: Limits\nstatus: \"current\"\n---\n\n# Limits\n\nRetries cap at 3 attempts.\n\nWorkers cap at 4 threads.\n",
        )
        .unwrap();

        let mut entries = std::collections::BTreeMap::new();
        entries.insert(
            "k1".to_string(),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: 8,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: vec!["[src/limits.rs:L1-L1]".into()],
                rationale: "3 vs 5".into(),
                estimated_tokens: 10,
            },
        );
        entries.insert(
            "k2".to_string(),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: 10,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: vec!["[src/limits.rs:L2-L2]".into()],
                rationale: "4 vs 8".into(),
                estimated_tokens: 10,
            },
        );
        entries.insert(
            "k3".to_string(),
            vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict {
                doc_path: "docs/openwiki/limits.md".into(),
                line: 8,
                verdict: vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted,
                evidence_citations: vec!["[src/limits.rs:L1-L999]".into()],
                rationale: "oob span".into(),
                estimated_tokens: 10,
            },
        );
        let cache = vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache {
            entries,
            cache_hits: 0,
            cache_misses: 3,
            tokens_spent: 30,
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
        assert_eq!(errs.len(), 1, "expected 1 surfaced OOB error: {scan_val}");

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
}
