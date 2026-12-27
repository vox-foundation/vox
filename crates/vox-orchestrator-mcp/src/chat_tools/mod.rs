//! Chat, inline edit, planning, ghost text, and ambient editor tools for the Vox MCP server.
//!
//! These back the VS Code extension thin-client layer. All context gathering,
//! @mention resolution, LLM routing, and history persistence happen here in Rust.

pub mod params;

mod ambient;
pub mod chat;
mod ghost_text;
mod inline_edit;
mod plan;
mod plan_gap;
mod plan_loop;
pub mod skill_catalog;

pub use ambient::ambient_state;
#[cfg(test)]
pub(crate) use chat::begin_turn_checkpoint;
pub use chat::{
    chat_compact_up_to, chat_edit_message_in_place, chat_history, chat_message, chat_queue_steer,
    chat_regenerate, chat_stream_cancel, chat_stream_resume,
};
pub(crate) use chat::{checkpoint_root, forget_session_context};
pub use ghost_text::ghost_text;
pub use inline_edit::inline_edit;
pub use params::*;
pub use plan::{plan_goal, plan_list_sessions, plan_replan, plan_resume, plan_status};
pub use plan_gap::analyze_plan_gaps;

use std::time::{SystemTime, UNIX_EPOCH};

use super::chat_socrates_meta::socrates_system_rider;
use crate::server_state::ServerState;
use vox_telemetry::{SkillActivationEvent, TelemetryEvent};

pub(crate) fn now_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Simple ISO date formatter (YYYY-MM-DD) without external chrono/time deps.
pub(crate) fn ts_to_date_str(secs: u64) -> String {
    let days = secs / 86400;
    // Base 1970-01-01 was a Thursday
    // Simple proleptic Gregorian algorithm (good until 2100)
    let z = (days as i64) + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", y + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Map a raw model key to the taxonomy `canonical_model_id` enum bucket.
///
/// The taxonomy uses underscored family names; the registry key may use hyphens
/// or provider-specific suffixes.  This is a best-effort prefix match; unknown
/// models map to "unknown" so they are dropped by the server-side allowlist.
///
/// Matching is by family word only (case-insensitive, never a version number), so a new
/// release of a known family lands in the same bucket. The returned strings are the
/// frozen `canonical_model_id` enum in `contracts/telemetry/collection-taxonomy.v1.json`
/// (the server-side allowlist); renaming them there is a schema change, not done here.
fn telemetry_model_bucket(key: &str) -> &'static str {
    let key = key.to_ascii_lowercase();
    let key = key.as_str();
    if key.contains("fable") {
        "claude_fable_5"
    } else if key.contains("opus") {
        "claude_opus_4"
    } else if key.contains("haiku") {
        "claude_haiku_4"
    } else if key.contains("sonnet") {
        "claude_sonnet_4"
    } else if key.contains("gemini") && key.contains("flash") {
        "gemini_flash_2"
    } else if key.contains("gemini") {
        "gemini_pro_2"
    } else if (key.contains("gpt") && key.contains("mini")) || key.contains("gpt4o_mini") {
        "gpt4o_mini"
    } else if (key.contains("gpt")
        && (key.contains("4o") || key.contains("astra") || key.contains("sol")))
        || key.contains("gpt4o")
    {
        "gpt4o"
    } else if key.contains("deepseek") {
        "deepseek_v3"
    } else if key.contains("ollama") || key.contains("local") {
        "local_ollama"
    } else {
        "unknown"
    }
}

/// Build the full system prompt for the Vox chat assistant.
pub(crate) async fn build_system_prompt(state: &ServerState, session_id: Option<&str>) -> String {
    build_system_prompt_with_skill(state, session_id, None, None, &[]).await
}

/// Drop excluded skills before either consumer (the tier-1 catalog and the
/// pinned-skill lookup) ever sees them. A single filter point upstream of
/// both — rather than filtering each consumer separately — is what makes
/// "cannot be pinned" a structural guarantee instead of a second place this
/// could be (and, per the harness-unification plan's Task E2 note, first
/// was) forgotten.
fn filter_excluded_skills(
    manifests: Vec<vox_skills::SkillManifest>,
    excluded: &[String],
) -> Vec<vox_skills::SkillManifest> {
    if excluded.is_empty() {
        return manifests;
    }
    manifests
        .into_iter()
        .filter(|m| !excluded.iter().any(|e| e == &m.id || e == &m.name))
        .collect()
}

#[cfg(test)]
mod telemetry_bucket_tests {
    use super::telemetry_model_bucket;

    #[test]
    fn buckets_by_family_not_version_or_case() {
        for (key, want) in [
            ("claude-opus-4-1", "claude_opus_4"),
            ("Claude-Opus-9", "claude_opus_4"),
            ("anthropic/claude-sonnet-7", "claude_sonnet_4"),
            ("claude-haiku-3-5", "claude_haiku_4"),
            ("google/gemini-3.5-flash-lite", "gemini_flash_2"),
            ("GEMINI-9-FLASH", "gemini_flash_2"),
            ("gemini-4-pro", "gemini_pro_2"),
            ("openai/gpt-6-mini", "gpt4o_mini"),
            ("deepseek-r2", "deepseek_v3"),
            ("something-else", "unknown"),
        ] {
            assert_eq!(telemetry_model_bucket(key), want, "{key}");
        }
    }
}

#[cfg(test)]
mod skill_exclusion_tests {
    use super::filter_excluded_skills;
    use vox_skills::SkillManifest;

    fn manifest(id: &str) -> SkillManifest {
        SkillManifest {
            id: id.to_string(),
            name: id.to_string(),
            version: "1.0.0".to_string(),
            description: "d".to_string(),
            ..Default::default()
        }
    }

    /// Task E2 Step 1: an excluded id must be absent from the rendered
    /// catalog and cannot be pinned. `filter_excluded_skills` is the single
    /// upstream filter `build_system_prompt_with_skill` applies before
    /// either consumer runs, so "absent from the catalog" and "cannot be
    /// pinned" are both proven by this one assertion: the excluded skill is
    /// gone from the list both the catalog renderer and the pinned-skill
    /// `.find()` read from.
    #[test]
    fn excluded_skill_is_absent_and_therefore_unpinnable() {
        let manifests = vec![manifest("ponytail"), manifest("brainstorming")];
        let filtered = filter_excluded_skills(manifests, &["ponytail".to_string()]);
        assert!(filtered.iter().all(|m| m.id != "ponytail"));
        assert!(filtered.iter().any(|m| m.id == "brainstorming"));
        // The pinned-skill lookup in `build_system_prompt_with_skill` is
        // `manifests.iter().find(|m| m.id == pinned || m.name == pinned)` —
        // proving it against the SAME filtered list is what makes "cannot be
        // pinned" a real assertion, not just a catalog-rendering one.
        assert!(filtered.iter().find(|m| m.id == "ponytail").is_none());
    }

    #[test]
    fn no_exclusions_is_a_no_op() {
        let manifests = vec![manifest("a"), manifest("b")];
        let filtered = filter_excluded_skills(manifests, &[]);
        assert_eq!(filtered.len(), 2);
    }
}

/// Read a UTF-8 file with an in-memory `(mtime, len)` cache (`SOTA-KVCACHE-02`)
/// so `build_system_prompt_with_skill` does not hit disk on every chat turn.
fn read_utf8_path_cached_by_mtime(path: &std::path::Path) -> Result<String, String> {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};

    type CacheKey = (std::path::PathBuf, Option<std::time::SystemTime>, u64);
    static PROMPT_FILE_CACHE: OnceLock<RwLock<HashMap<std::path::PathBuf, (CacheKey, String)>>> =
        OnceLock::new();

    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mtime = meta.modified().ok();
    let len = meta.len();
    let key: CacheKey = (path.to_path_buf(), mtime, len);

    let cache = PROMPT_FILE_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(guard) = cache.read()
        && let Some((cached_key, cached_content)) = guard.get(path)
        && *cached_key == key
    {
        return Ok(cached_content.clone());
    }

    let content = vox_bounded_fs::read_utf8_path_capped(path).map_err(|e| e.to_string())?;
    if let Ok(mut guard) = cache.write() {
        guard.insert(path.to_path_buf(), (key, content.clone()));
    }
    Ok(content)
}

/// Project repository structural signals into orchestrator [`vox_orchestrator::mode::RepoContextHints`].
#[must_use]
pub fn repo_context_hints_from_repository(
    repo: &vox_repository::RepositoryContext,
) -> vox_orchestrator::mode::RepoContextHints {
    let fp = repo.workspace_fingerprint();
    vox_orchestrator::mode::RepoContextHints {
        is_vox_monorepo: fp.is_vox_monorepo,
        vox_project: fp.vox_project,
        has_vox_sources: fp.has_vox_sources,
        cargo_workspace: fp.cargo_workspace,
        cargo_package: fp.cargo_package,
        node_workspace: fp.node_workspace,
        typescript_project: fp.typescript_project,
        svelte_project: fp.svelte_project,
        python_project: fp.python_project,
        go_module: fp.go_module,
    }
}

/// Day-stable workspace introduction paragraph for the static system prompt (`HARNESS-01`).
///
/// Keyed only on the workspace's baseline [`vox_orchestrator::mode::WorkspaceTargetProfile`] so
/// provider KV-cache prefixes stay byte-identical across turns within the same repository.
#[must_use]
pub fn build_workspace_baseline_intro(
    profile: vox_orchestrator::mode::WorkspaceTargetProfile,
) -> &'static str {
    use vox_orchestrator::mode::WorkspaceTargetProfile;
    match profile {
        WorkspaceTargetProfile::VoxApp => {
            "You are assisting with a **Vox** application workspace (`.vox` source files). \
             Vox is AI-native, full-stack, and compiles to Rust/TypeScript/WASM. \
             Prefer `Option[T]` and explicit errors over null, and follow current Vox grammar \
             (bare `table`, `query`, `mutation`, `server`, `tool`, `resource`, `form`, `index`, \
             `component`, `actor`, `workflow`, `state_machine`; `@`-prefixed decorators).\n\n"
        }
        WorkspaceTargetProfile::VoxArch => {
            "You are assisting with the **Vox monorepo** Rust architecture and workspace. \
             Follow `docs/src/architecture/where-things-live.md` and `layers.toml`, route cryptography \
             through `vox-crypto` and secrets through `vox-secrets` (Clavis), route LLM calls through \
             `vox_actor_runtime::llm`, and write workspace automation scripts as `.vox` files.\n\n"
        }
        WorkspaceTargetProfile::RustExternal => {
            "You are assisting with a **Rust** workspace. \
             Write idiomatic, safe Rust matching the repository's existing crate layout, dependencies, \
             and conventions without assuming Vox-monorepo-internal crates or `.vox` syntax.\n\n"
        }
        WorkspaceTargetProfile::TypeScript => {
            "You are assisting with a **TypeScript / JavaScript** workspace. \
             Write idiomatic, type-safe TypeScript matching the repository's existing framework, \
             package manager, and conventions without assuming `.vox` syntax or Rust crates.\n\n"
        }
        WorkspaceTargetProfile::Python => {
            "You are assisting with a **Python** workspace. \
             Write idiomatic, well-typed Python matching the repository's existing tooling, \
             test runner, and conventions without assuming `.vox` syntax or Rust crates.\n\n"
        }
        WorkspaceTargetProfile::Go => {
            "You are assisting with a **Go** workspace. \
             Write idiomatic Go with explicit error handling matching the repository's module structure \
             and conventions without assuming `.vox` syntax or Rust crates.\n\n"
        }
        WorkspaceTargetProfile::General | WorkspaceTargetProfile::Auto => {
            "You are assisting with a general software engineering workspace. \
             Match the language, toolchain, and conventions of the files in this repository without \
             assuming `.vox` syntax unless `.vox` files are explicitly targeted.\n\n"
        }
    }
}

/// Like `build_system_prompt`, but injects the full body of a user-pinned
/// skill (by id or name) so prompt-only models honor it without a tool call.
///
/// When `model_key` is `Some`, a cache-stable `## Model guidance` segment is
/// appended after the skill catalog if a `Confirmed` prompt profile exists for
/// that key (see `ModelPromptRegistry`).
pub async fn build_system_prompt_with_skill(
    state: &ServerState,
    _session_id: Option<&str>,
    pinned_skill: Option<&str>,
    model_key: Option<&str>,
    excluded_skills: &[String],
) -> String {
    let ws_root = state
        .workspace_root
        .as_deref()
        .unwrap_or(std::path::Path::new("."));

    let baseline_profile = vox_orchestrator::mode::resolve_repo_baseline_profile(
        repo_context_hints_from_repository(&state.repository),
    );
    let mut prompt = String::from(build_workspace_baseline_intro(baseline_profile));
    let vox_md = ws_root.join("VOX.md");
    if let Ok(content) = read_utf8_path_cached_by_mtime(&vox_md) {
        prompt.push_str("## VOX.md\n\n");
        prompt.push_str(&content);
        prompt.push_str("\n\n");
    }

    let memory_path = state.orchestrator_config.memory.memory_md_path.clone();
    if let Ok(content) = read_utf8_path_cached_by_mtime(&memory_path) {
        prompt.push_str("## Repository memory (MEMORY.md)\n\n");
        prompt.push_str(&content);
        prompt.push_str("\n\n");
    } else {
        // Legacy layout (pre–`.vox/memory/`): single file at repo `.vox/MEMORY.md`
        let legacy = ws_root.join(vox_config::paths::REPO_MEMORY_INDEX_FILE);
        if legacy != memory_path {
            if let Ok(content) = read_utf8_path_cached_by_mtime(&legacy) {
                prompt.push_str("## Repository memory (.vox/MEMORY.md legacy)\n\n");
                prompt.push_str(&content);
                prompt.push_str("\n\n");
            }
        }
    }

    prompt.push_str(&format!(
        "## Environment\nWorkspace Root: {}\n\nYou are Vox, an elite AI coding assistant. You have access to the Vox MCP toolbelt. You can read and modify files, run tests, inspect VCS history, manage agents, and query the knowledge graph.\n\nRules:\n- Be concise and precise. Prefer code over prose.\n- Always cite which files you modified or plan to modify.\n- When generating code, produce valid, complete implementations — no stubs or placeholders.\n- Use Markdown code blocks with language tags.\n- For multi-file changes, use a structured diff or list each file separately.\n- When asked to plan, produce a numbered task list in Markdown.\n",
        ws_root.display()
    ));

    // Tier-1 skill disclosure (agentskills.io progressive disclosure): name +
    // description for every installed skill, so even prompt-only models (MENS)
    // know which skills exist. Alphabetical + capped → cache-prefix stable.
    // One registry read, reused below for the pinned-skill lookup.
    let reg = &state.orchestrator.skill_registry;
    // Filtered once here: both the tier-1 catalog below and the pinned-skill
    // lookup (`manifests.iter().find(...)`) read from this same, already-
    // excluded list — see `filter_excluded_skills`'s doc comment.
    let manifests = filter_excluded_skills(reg.list(None), excluded_skills);
    // Task 3.1: join against `reliability_scores` (`entity_type = 'skill'`) so
    // the catalog ranks by reliability rather than alphabet. No producer has
    // written skill rows yet, so this is typically empty — every skill then
    // falls back to alphabetical, which is exactly the graceful-degradation
    // behavior `render_skill_catalog` implements. A DB error is swallowed to
    // `None`-for-all rather than failing the whole system prompt.
    let reliability: std::collections::HashMap<String, f64> = match state.db.as_ref() {
        Some(db) => db.list_skill_reliability().await.unwrap_or_default(),
        None => std::collections::HashMap::new(),
    };
    let skill_entries: Vec<skill_catalog::CatalogEntry> = manifests
        .iter()
        .map(|m| skill_catalog::CatalogEntry {
            name: m.name.clone(),
            description: m.description.clone(),
            reliability: reliability.get(&m.name).copied(),
        })
        .collect();
    prompt.push_str(&skill_catalog::render_skill_catalog(&skill_entries, 24));

    // Pinned-skill ("tier-pinned") disclosure: inject the full SKILL.md body
    // for an explicitly selected skill. Matched by id or name; works on the
    // prompt-only MENS path because it needs no tool round-trip.
    if let Some(pinned) = pinned_skill.map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(m) = manifests
            .iter()
            .find(|m| m.id == pinned || m.name == pinned)
        {
            let body = reg.lookup(&m.id).ok().map(|s| s.body).unwrap_or_default();
            if !body.is_empty() {
                tracing::info!(skill = %m.id, source = "pinned", "skill_activated");
                // Track E — skill_activation: hash the id with install-salt (never upload raw id).
                let salt = vox_telemetry::config::install_salt();
                let mut hash_input = Vec::from(salt.as_ref());
                hash_input.extend_from_slice(m.id.as_bytes());
                let hash = vox_crypto::hex_encode(&vox_crypto::interop_sha256(&hash_input));
                vox_telemetry::record_event!(&TelemetryEvent::SkillActivation(
                    SkillActivationEvent {
                        skill_id_hash: hash,
                        trigger_source: "pinned".to_string(),
                        accepted: true,
                        surface: "mcp".to_string(),
                    }
                ));
                prompt.push_str(&skill_catalog::render_pinned_skill(&m.name, &body));
            }
        } else {
            tracing::warn!(pinned = %pinned, "pinned skill not found in registry");
        }
    }

    // F3/F6: inject cache-stable model guidance + emit telemetry for Confirmed profiles.
    if let Some(key) = model_key {
        let profile_variant_id = match state.model_prompt_registry.active_profile(key) {
            Some(p) => {
                prompt.push_str(&format!(
                    "\n\n## Model guidance ({})\n\n{}\n",
                    key, p.preamble_text
                ));
                format!("confirmed_{}", p.variant_id)
            }
            None => "none".to_string(),
        };
        // Normalize to taxonomy canonical_model_id enum (underscores, family-level bucketing).
        let canonical_model_id = telemetry_model_bucket(key);
        vox_telemetry::record_event!(&TelemetryEvent::ModelPrompt(
            vox_telemetry::ModelPromptEvent {
                canonical_model_id: canonical_model_id.to_string(),
                profile_variant_id,
                task_category: "unknown".to_string(),
                quality_bucket: "unknown".to_string(),
            }
        ));
    }

    prompt.push_str(params::ANTI_LAZINESS_RIDER);

    if baseline_profile == vox_orchestrator::mode::WorkspaceTargetProfile::VoxArch {
        prompt.push_str(
            "\n\n## Premature completion / anti-skeleton (Vox SSOT)\n\
             Do not treat plans or code as finished without **verifiable** evidence (tests passing, CI gates, or an explicit per-file audit). \
             Plans must name concrete paths, impacted callers, and verification steps — avoid thin task lists. \
             Repository policy: `contracts/operations/completion-policy.v1.yaml`; CI guard: `vox ci completion-audit` (TOESTUB victory-claim merge when built with `completion-toestub`).\n",
        );
    } else {
        prompt.push_str(
            "\n\n## Verification discipline\n\
             Do not treat plans or code as finished without **verifiable** evidence (tests passing, type checks, or an explicit per-file audit). \
             Plans must name concrete paths, impacted callers, and verification steps — avoid thin task lists.\n",
        );
    }
    let ts = now_ts();
    let date_str = ts_to_date_str(ts);

    // NOTE: Keep this section day-stable to preserve DeepSeek/Anthropic prompt-prefix caching (`CONT-04`).
    // Do NOT embed per-second Unix timestamps, attention_budget, operating_mode, or active_file here —
    // they bust the prefix cache on every call. Per-turn volatile data belongs in
    // `chat::system_prompt_vars::build_volatile_turn_system_rider`.
    prompt.push_str(&format!(
        "\n\n## Temporal Context\nCurrent date: {date_str}.\n\
         **Enforcement**: Before triggering any compilation, re-reindexing, or full file walk, \
         check if things are fresh (< 30s since last run).\n"
    ));

    let pol = state.orchestrator_config.effective_socrates_policy();
    prompt.push_str(&socrates_system_rider(&pol));

    let runtime_vars = chat::system_prompt_vars::build_live_runtime_vars(ws_root, &date_str, None);
    chat::system_prompt_vars::interpolate_static_system_prompt_variables(&prompt, &runtime_vars)
}

#[cfg(test)]
mod routing_tests {
    use super::super::chat_socrates_meta::{SocratesJsonMeta, socrates_tool_meta};
    use super::chat::mentions::{chat_grounding_score, safe_truncate_for_prompt};
    use super::ghost_text::ghost_grounding_score;
    use super::params::{ChatMessageParams, GhostTextParams, PlanTask};
    use crate::llm_bridge::clamp_http_max_output_tokens;
    use vox_orchestrator_types::socrates_policy::ConfidencePolicy;

    #[test]
    fn clamp_http_max_output_respects_bounds() {
        assert_eq!(clamp_http_max_output_tokens(0), 1);
        assert_eq!(clamp_http_max_output_tokens(100), 100);
        assert_eq!(clamp_http_max_output_tokens(9000), 8192);
    }

    #[test]
    fn socrates_meta_contains_required_fields() {
        let p = ConfidencePolicy::workspace_default();
        let v = socrates_tool_meta(&p, 0.61, false, 0, 0, 0, None);
        assert!(v.get("risk_decision").is_some());
        assert!(v.get("confidence_estimate").is_some());
        assert!(v.get("contradiction_ratio").is_some());
    }

    #[test]
    fn socrates_tool_meta_matches_telemetry_deserializer() {
        let p = ConfidencePolicy::workspace_default();
        let v = socrates_tool_meta(&p, 0.71, true, 0, 0, 0, None);
        let m: SocratesJsonMeta = serde_json::from_value(v).expect("telemetry JSON must parse");
        assert!((m.confidence_estimate - 0.71).abs() < 1e-9);
        assert!((m.contradiction_ratio - 0.35).abs() < 1e-9);
    }

    #[test]
    fn socrates_tool_meta_includes_retrieval_refinement_hints() {
        let p = ConfidencePolicy::workspace_default();
        let retrieval = crate::memory::RetrievalEvidenceEnvelope {
            trigger: crate::memory::RetrievalTriggerMode::ExplicitToolQuery,
            retrieval_tier: "lexical_fallback".to_string(),
            memory_hit_count: 1,
            knowledge_hit_count: 0,
            chunk_hit_count: 0,
            repo_hit_count: 1,
            used_vector: false,
            used_bm25: false,
            used_lexical_fallback: true,
            contradiction_count: 0,
            top_score: Some(0.2),
            search_intent: "code_navigation".to_string(),
            selected_mode: "fulltext".to_string(),
            backend_mix: vec!["repo_path".to_string()],
            source_diversity: 1,
            evidence_quality: 0.2,
            citation_coverage: 0.25,
            verification_performed: true,
            verification_reason: Some("lexical_fallback_only".to_string()),
            verification_query: Some("memorysearchengine".to_string()),
            recommended_next_action: Some("focus_repo".to_string()),
            search_plan: serde_json::json!({ "intent": "code_navigation" }),
            search_diagnostics: serde_json::json!({ "verification_performed": true }),
            sqlite_journal_mode: None,
            sqlite_fts5_reported: None,
            sqlite_foreign_keys_on: None,
            rrf_fused_hit_count: 0,
            min_trust_tier: None,
        };
        let v = socrates_tool_meta(&p, 0.48, false, 0, 0, 0, Some(&retrieval));
        let refinement = v.get("search_refinement").expect("search_refinement field");
        assert_eq!(refinement["recommended_action"], "focus_repo");
        assert_eq!(refinement["verification_performed"], true);
    }

    #[test]
    fn ghost_grounding_score_respects_file_and_fim_boundaries() {
        let thin = GhostTextParams {
            prefix: "a".into(),
            suffix: "".into(),
            language: None,
            file_path: None,
            max_tokens: None,
            session_id: None,
            temperature: None,
            top_p: None,
        };
        let rich = GhostTextParams {
            prefix: "fn main() {\n    let x = 1;\n".into(),
            suffix: "\n}\n".into(),
            language: Some("rust".into()),
            file_path: Some("src/main.rs".into()),
            max_tokens: None,
            session_id: None,
            temperature: None,
            top_p: None,
        };
        assert!(ghost_grounding_score(&rich) > ghost_grounding_score(&thin));
    }

    #[test]
    fn grounding_score_increases_with_context() {
        let empty = ChatMessageParams {
            prompt: "Hi".into(),
            context_files: vec![],
            open_files: vec![],
            active_file: None,
            active_line: None,
            selected_text: None,
            diagnostics: vec![],
            session_id: None,
            thread_id: None,
            journey_id: None,
            cognitive_profile: None,
            json_mode: false,
            trace_id: None,
            turn_id: None,
            correlation_id: None,
            attachment_manifest: None,
            temperature: None,
            top_p: None,
            skill: None,
            model_override: None,
            tier: None,
            clutch: None,
            risk: None,
            skill_exclusions: vec![],
            mode: None,
            priority: None,
            dry_run: None,
            force_research: None,
            research_mode: None,
            research_scope: None,
            waves: None,
            domain_mode: None,
            site_scope: None,
            oversight_level: None,
            kb_scope: None,
            grounding_check_enabled: None,
            cv_mode: None,
            cv_max_passes: None,
            target_profile: None,
            spoke_policy: None,
        };
        let rich = ChatMessageParams {
            prompt: "Hi".into(),
            context_files: vec!["foo.rs".into()],
            open_files: vec!["bar.rs".into()],
            active_file: Some("src/main.rs".into()),
            active_line: Some(42),
            selected_text: Some("let x = 1;".into()),
            diagnostics: vec![],
            session_id: None,
            thread_id: None,
            journey_id: None,
            cognitive_profile: None,
            json_mode: false,
            trace_id: None,
            turn_id: None,
            correlation_id: None,
            attachment_manifest: None,
            temperature: None,
            top_p: None,
            skill: None,
            model_override: None,
            tier: None,
            clutch: None,
            risk: None,
            skill_exclusions: vec![],
            mode: None,
            priority: None,
            dry_run: None,
            force_research: None,
            research_mode: None,
            research_scope: None,
            waves: None,
            domain_mode: None,
            site_scope: None,
            oversight_level: None,
            kb_scope: None,
            grounding_check_enabled: None,
            cv_mode: None,
            cv_max_passes: None,
            target_profile: None,
            spoke_policy: None,
        };
        let a = chat_grounding_score(&empty, 0);
        let b = chat_grounding_score(&rich, 3);
        assert!(b > a);
    }

    #[test]
    fn test_plan_response_schema_extraction() {
        let json = r#"{
            "summary": "Fixing the bug",
            "tasks": [
                { "id": 1, "description": "Identify root cause", "files": ["src/main.rs"], "estimated_complexity": 2, "depends_on": [] },
                { "id": 2, "description": "Write fix", "files": ["src/main.rs"], "estimated_complexity": 3, "depends_on": [1] }
            ]
        }"#;
        let parsed: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
        assert_eq!(parsed["summary"], "Fixing the bug");
        let tasks = parsed["tasks"].as_array().expect("tasks array");
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0]["id"], 1);
        let deps: Vec<usize> = serde_json::from_value(tasks[1]["depends_on"].clone()).unwrap();
        assert_eq!(deps, vec![1]);
    }

    #[test]
    fn test_plan_schema_empty_tasks_is_valid() {
        let json = r#"{"summary": "Empty plan", "tasks": []}"#;
        let parsed: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
        assert_eq!(parsed["summary"], "Empty plan");
        assert_eq!(parsed["tasks"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_plan_schema_raw_json_no_fence() {
        let json = r#"{
            "summary": "Raw JSON",
            "tasks": [
                { "id": 1, "description": "Do thing", "files": [], "estimated_complexity": 1, "depends_on": [] }
            ]
        }"#;
        let tasks: Vec<PlanTask> = serde_json::from_value(
            serde_json::from_str::<serde_json::Value>(json).unwrap()["tasks"].clone(),
        )
        .expect("PlanTask deserialization");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].description, "Do thing");
        assert_eq!(tasks[0].estimated_complexity, 1);
        assert!(tasks[0].depends_on.is_empty());
    }

    #[test]
    fn truncate_for_prompt_keeps_utf8_boundaries() {
        let s = "abc🙂def🙂ghi";
        let t = safe_truncate_for_prompt(s, 7);
        assert!(t.contains("...[truncated]..."));
        let prefix = t.split("\n...[truncated]...").next().unwrap_or("");
        assert!(s.starts_with(prefix));
        assert!(!prefix.contains('\u{FFFD}'));
    }

    #[tokio::test]
    async fn kv_cache_prefix_stability_across_varying_turns() {
        use std::path::PathBuf;
        use std::sync::Arc;
        use tokio::sync::Mutex;
        use vox_orchestrator::context_envelope::OperatingMode;
        use vox_orchestrator::{
            AffinityGroupRegistry, ContextEnvelope, Orchestrator, OrchestratorConfig,
            SessionConfig, SessionManager,
        };
        use vox_repository::{RepoCapabilities, RepositoryContext};

        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = OrchestratorConfig::default();
        cfg.memory.memory_md_path = PathBuf::from("__vox_hermetic_kv_test_no_memory__.md");
        let orch = Arc::new(Orchestrator::with_groups(
            cfg.clone(),
            AffinityGroupRegistry::new(vec![]),
        ));
        let session_cfg = SessionConfig {
            persist: false,
            sessions_dir: tmp.path().join("sessions"),
            ..SessionConfig::default()
        };
        let sm = SessionManager::new(session_cfg).expect("session manager");
        let repository = RepositoryContext {
            root: tmp.path().to_path_buf(),
            git_root: None,
            repository_id: "kv-cache-test".into(),
            origin_url: None,
            capabilities: RepoCapabilities {
                vox_project: false,
                cargo_workspace: false,
                cargo_package: false,
                node_workspace: false,
                python_project: false,
                go_module: false,
                git: false,
            },
            has_vox_agents_dir: false,
            vox_toml: None,
        };
        let mut state = crate::server_state::ServerState::hermetic_stub(
            cfg,
            repository,
            orch,
            Arc::new(Mutex::new(sm)),
            vox_skills::new_registry_arc(),
        );
        state.workspace_root = Some(tmp.path().to_path_buf());

        let sid = "kv-cache-test-session";
        let env_key = vox_orchestrator::socrates::session_context_envelope_key(sid);
        let retrieval: vox_orchestrator::socrates::SessionRetrievalEnvelope =
            serde_json::from_str("{}").expect("empty retrieval envelope");

        let turns = [
            (
                0u64,
                OperatingMode::Generation,
                "crates/vox-scientia/src/lib.rs",
            ),
            (
                25_000,
                OperatingMode::PlanExecution { execution_depth: 1 },
                "crates/vox-orchestrator-mcp/src/chat_tools/mod.rs",
            ),
            (
                85_000,
                OperatingMode::Verification {
                    reason: Some("verify citation grounding".into()),
                },
                "crates/vox-cli-research/src/eval.rs",
            ),
            (
                40_000,
                OperatingMode::PlanExecution { execution_depth: 2 },
                "crates/vox-db/src/research_session_pages.rs",
            ),
            (
                10_000,
                OperatingMode::Generation,
                "crates/vox-gui/ui/src/App.tsx",
            ),
        ];

        let mut prompts = Vec::with_capacity(turns.len());
        for (debit_ms, mode, active_file) in turns {
            let bm = state.orchestrator.budget_manager_handle();
            vox_orchestrator::sync_lock::rw_read(&*bm).add_questioning_attention_debit_ms(debit_ms);
            let mut env = ContextEnvelope::from_session_retrieval("kv-cache-test", sid, &retrieval);
            env.created_at_unix_ms = 1_700_000_000_000;
            env.expires_at_unix_ms = Some(1_700_003_600_000);
            env.envelope_id = "env-fixed-kv-test".into();
            env.operating_mode = Some(mode.clone());
            if let Ok(g) = state.orchestrator.context_store().read() {
                g.set(
                    vox_orchestrator::AgentId(0),
                    env_key.clone(),
                    serde_json::to_string(&env).expect("serialize env"),
                    3600,
                );
            }
            let raw =
                super::build_system_prompt_with_skill(&state, Some(sid), None, None, &[]).await;
            let vars = super::chat::system_prompt_vars::SystemPromptRuntimeVars {
                current_datetime: "2026-11-15T00:00:00Z".into(),
                user_platform: "linux".into(),
                active_spoke: "vox-scientia".into(),
                session_id: sid.into(),
                active_file: active_file.into(),
                ..super::chat::system_prompt_vars::SystemPromptRuntimeVars::default()
            };
            prompts.push(
                super::chat::system_prompt_vars::interpolate_system_prompt_variables(&raw, &vars),
            );
            let signal = vox_orchestrator::sync_lock::rw_read(&*bm).attention_signal(0.7);
            let rider = super::chat::system_prompt_vars::build_volatile_turn_system_rider(
                signal,
                Some(&mode),
                &vars,
            );
            assert!(rider.contains("Attention Budget Signal:"));
            assert!(rider.contains(active_file));
            assert!(rider.contains(&mode.system_rider()));
        }

        let sum: f64 = prompts
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0].as_bytes(), w[1].as_bytes());
                let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
                common as f64 / a.len().max(b.len()).max(1) as f64
            })
            .sum();
        let ratio = sum / (prompts.len() - 1) as f64;
        assert!(
            ratio >= 0.99,
            "expected KV-cache prefix stability >= 0.99, got {ratio:.6}"
        );
    }
}

#[cfg(test)]
mod system_prefix_determinism_tests {
    /// Two independently built system prefixes for one model/profile are byte-identical:
    /// no timestamps, UUIDs or other per-build entropy (KV-cache prefix stability).
    #[tokio::test]
    async fn independently_built_system_prefixes_are_byte_identical() {
        let a_state = crate::server_state::ServerState::new_test().await;
        let b_state = crate::server_state::ServerState::new_test().await;
        let a =
            super::build_system_prompt_with_skill(&a_state, Some("s1"), None, Some("m"), &[]).await;
        let b =
            super::build_system_prompt_with_skill(&b_state, Some("s2"), None, Some("m"), &[]).await;
        assert!(!a.is_empty());
        assert_eq!(a.as_bytes(), b.as_bytes());
    }

    #[test]
    fn workspace_baseline_intro_is_polyglot_honest_and_repo_hints_map_cleanly() {
        use vox_orchestrator::mode::WorkspaceTargetProfile;
        use vox_repository::{RepoCapabilities, RepositoryContext};

        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            tmp.path().join("pyproject.toml"),
            "[project]\nname = \"demo\"\n",
        )
        .unwrap();
        let repo = RepositoryContext {
            root: tmp.path().to_path_buf(),
            git_root: None,
            repository_id: "py-demo".into(),
            origin_url: None,
            capabilities: RepoCapabilities {
                vox_project: false,
                cargo_workspace: false,
                cargo_package: false,
                node_workspace: false,
                python_project: true,
                go_module: false,
                git: false,
            },
            has_vox_agents_dir: false,
            vox_toml: None,
        };
        let hints = super::repo_context_hints_from_repository(&repo);
        assert!(hints.python_project);
        assert!(!hints.is_vox_monorepo);
        assert!(!hints.vox_project);
        let profile = vox_orchestrator::mode::resolve_repo_baseline_profile(hints);
        assert_eq!(profile, WorkspaceTargetProfile::Python);

        let py_intro = super::build_workspace_baseline_intro(WorkspaceTargetProfile::Python);
        assert!(py_intro.contains("Python"));
        assert!(!py_intro.contains("Option[T]"));
        assert!(!py_intro.contains("Vox programming language"));

        let ts_intro = super::build_workspace_baseline_intro(WorkspaceTargetProfile::TypeScript);
        assert!(ts_intro.contains("TypeScript"));
        assert!(!ts_intro.contains("Option[T]"));

        let rs_intro = super::build_workspace_baseline_intro(WorkspaceTargetProfile::RustExternal);
        assert!(rs_intro.contains("Rust"));
        assert!(!rs_intro.contains("Option[T]"));
        assert!(!rs_intro.contains("vox-crypto"));

        let vox_app_intro = super::build_workspace_baseline_intro(WorkspaceTargetProfile::VoxApp);
        assert!(vox_app_intro.contains("Option[T]"));
        assert!(vox_app_intro.contains(".vox"));

        let vox_arch_intro = super::build_workspace_baseline_intro(WorkspaceTargetProfile::VoxArch);
        assert!(vox_arch_intro.contains("Vox monorepo"));
        assert!(vox_arch_intro.contains("vox-crypto"));
    }

    /// VERIFY-01: 7-scenario end-to-end polyglot integration matrix across detection,
    /// baseline intro, volatile rider, conversational spoke classification, preflight write
    /// guards, model selection exclusion, and Oratio domain resolution.
    #[test]
    fn polyglot_seven_scenario_workspace_spoke_integration_matrix() {
        use crate::chat_tools::chat::agent_loop::preflight_check_write_guards_for_repo;
        use crate::chat_tools::chat::system_prompt_vars::{
            build_live_runtime_vars, build_volatile_turn_system_rider,
        };
        use crate::llm_bridge::tool_selection::{
            TurnContext, select_tools_for_turn_ranked_with_context,
        };
        use vox_orchestrator::mode::{
            CodeLanguage, RepoContextHints, SpokeRoutingPolicy, TurnContextInput,
            WorkspaceTargetProfile, resolve_repo_baseline_profile, resolve_workspace_turn_context,
        };
        use vox_orchestrator::models::{
            CandidateScope, ModelCapabilities, ModelRegistry, ModelSelectionRequest, ModelSpec,
            ProviderType, SelectionIntent, StrengthTag, TaskCategory, decide,
        };

        let make_spec = |id: &str| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "vox-local".into(),
            provider_type: ProviderType::VoxLocal,
            max_tokens: 32_768,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![StrengthTag::Codegen, StrengthTag::Generalist],
            capabilities: ModelCapabilities::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: vox_orchestrator::mode::PricingSource::Bootstrap,
            supported_parameters: vec![],
        };
        let mut reg = ModelRegistry::default();
        reg.register(make_spec("mens/vox-lang-qwen3-4b"));
        reg.register(make_spec("mens/vox-arch-qwen3-9b"));
        reg.register(make_spec("qwen3-coder-30b-base"));
        let skill_reg = vox_skills::new_registry_arc();
        let turn_ctx = TurnContext::default();

        // Scenario 1: Pure .vox application repository
        let vox_app_repo = RepoContextHints {
            vox_project: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_repo_baseline_profile(vox_app_repo),
            WorkspaceTargetProfile::VoxApp
        );
        let ctx1 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add a table query for users",
            active_file: Some("src/users.vox"),
            repo_hints: vox_app_repo,
            ..Default::default()
        });
        assert_eq!(ctx1.target, WorkspaceTargetProfile::VoxApp);
        assert_eq!(ctx1.preferred_mens_spoke.as_deref(), Some("vox-lang"));
        assert!(super::build_workspace_baseline_intro(ctx1.target).contains("Option[T]"));
        let mut intent1 = SelectionIntent::for_task(TaskCategory::CodeGen);
        intent1.prefer_local = true;
        intent1.workspace_context = Some(ctx1.clone());
        let mut req1 = ModelSelectionRequest::from_intent(intent1);
        req1.candidate_scope = CandidateScope::LocalOnly;
        let d1 = decide(&req1, &reg).expect("s1 model");
        assert!(
            d1.selected_model.contains("vox-lang"),
            "got {}",
            d1.selected_model
        );

        // Scenario 2: Vox monorepo editing Rust architecture (.rs)
        let vox_monorepo = RepoContextHints {
            is_vox_monorepo: true,
            cargo_workspace: true,
            node_workspace: true,
            ..Default::default()
        };
        assert_eq!(
            resolve_repo_baseline_profile(vox_monorepo),
            WorkspaceTargetProfile::VoxArch
        );
        let ctx2 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "refactor orchestrator router",
            active_file: Some("crates/vox-orchestrator/src/models/select.rs"),
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(ctx2.target, WorkspaceTargetProfile::VoxArch);
        assert_eq!(ctx2.preferred_mens_spoke.as_deref(), Some("vox-arch"));
        assert!(super::build_workspace_baseline_intro(ctx2.target).contains("vox-crypto"));
        let mut intent2 = SelectionIntent::for_task(TaskCategory::CodeGen);
        intent2.prefer_local = true;
        intent2.workspace_context = Some(ctx2.clone());
        let mut req2 = ModelSelectionRequest::from_intent(intent2);
        req2.candidate_scope = CandidateScope::LocalOnly;
        let d2 = decide(&req2, &reg).expect("s2 model");
        assert!(
            d2.selected_model.contains("vox-arch"),
            "got {}",
            d2.selected_model
        );

        // Scenario 3: Vox monorepo editing a .vox file (turn-level override to VoxApp)
        let ctx3 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "fix golden component",
            active_file: Some("examples/golden/hello.vox"),
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(ctx3.target, WorkspaceTargetProfile::VoxApp);
        assert_eq!(ctx3.preferred_mens_spoke.as_deref(), Some("vox-lang"));

        // Scenario 4: Vox monorepo editing TypeScript UI (turn-level override to TypeScript)
        let ctx4 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "fix toolbar layout",
            active_file: Some("crates/vox-gui/ui/src/App.tsx"),
            repo_hints: vox_monorepo,
            ..Default::default()
        });
        assert_eq!(ctx4.target, WorkspaceTargetProfile::TypeScript);
        assert_eq!(ctx4.language, CodeLanguage::TypeScript);
        assert!(ctx4.preferred_mens_spoke.is_none());
        assert!(ctx4.excluded_mens_spokes.iter().any(|s| s == "vox-lang"));
        assert!(ctx4.excluded_mens_spokes.iter().any(|s| s == "vox-arch"));
        let mut intent4 = SelectionIntent::for_task(TaskCategory::CodeGen);
        intent4.prefer_local = true;
        intent4.workspace_context = Some(ctx4.clone());
        let mut req4 = ModelSelectionRequest::from_intent(intent4);
        req4.candidate_scope = CandidateScope::LocalOnly;
        let d4 = decide(&req4, &reg).expect("s4 model");
        assert_eq!(d4.selected_model, "qwen3-coder-30b-base");

        // Scenario 5: External Rust repository (excludes Vox adapters & skips monorepo write bans)
        let ext_rust_repo = RepoContextHints {
            cargo_package: true,
            ..Default::default()
        };
        let ctx5 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "hash request body with sha2",
            active_file: Some("src/hash.rs"),
            repo_hints: ext_rust_repo,
            ..Default::default()
        });
        assert_eq!(ctx5.target, WorkspaceTargetProfile::RustExternal);
        assert!(ctx5.preferred_mens_spoke.is_none());
        let ext_guard = preflight_check_write_guards_for_repo(
            "src/hash.rs",
            "use sha2::Sha256;\npub fn h() {}\n",
            None,
            ext_rust_repo.is_vox_monorepo,
        );
        assert!(ext_guard.banned_imports.is_empty());
        let mono_guard = preflight_check_write_guards_for_repo(
            "crates/foo/src/hash.rs",
            "use sha2::Sha256;\npub fn h() {}\n",
            None,
            vox_monorepo.is_vox_monorepo,
        );
        assert!(!mono_guard.banned_imports.is_empty());

        // Scenario 6: Pure Python repo (table/query SQL prompt must NOT misclassify as VoxLang)
        let py_repo = RepoContextHints {
            python_project: true,
            ..Default::default()
        };
        let ctx6 = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "write a sqlalchemy table query for active orders",
            active_file: Some("app/orders.py"),
            repo_hints: py_repo,
            ..Default::default()
        });
        assert_eq!(ctx6.target, WorkspaceTargetProfile::Python);
        assert!(ctx6.preferred_mens_spoke.is_none());
        let (_, spoke6, _) = select_tools_for_turn_ranked_with_context(
            vox_mcp_registry::TOOL_REGISTRY,
            &skill_reg,
            &turn_ctx,
            "write a sqlalchemy table query for active orders",
            None,
            Some(&ctx6),
        );
        assert_ne!(
            spoke6,
            Some(vox_corpus::training::contract::OrganicSpokeKind::VoxLang),
            "Python SQL table/query prompt must never classify as VoxLang"
        );
        let mut vars6 = build_live_runtime_vars(std::path::Path::new("/tmp"), "2026-12-24", None);
        vars6.workspace_target = ctx6.target.as_str().to_string();
        vars6.code_language = ctx6.language.as_str().to_string();
        vars6.detection_reason = ctx6.reason.clone();
        vars6.spoke_policy = ctx6.spoke_policy.to_label();
        let rider6 = build_volatile_turn_system_rider((), None, &vars6);
        assert!(rider6.contains("Workspace Target: python"));
        assert!(rider6.contains("Code Language: python"));

        // Scenario 7: Pure Go repo + explicit overrides (target_profile & spoke_policy)
        let go_repo = RepoContextHints {
            go_module: true,
            ..Default::default()
        };
        let ctx7_auto = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add http handler",
            active_file: Some("cmd/api/main.go"),
            repo_hints: go_repo,
            ..Default::default()
        });
        assert_eq!(ctx7_auto.target, WorkspaceTargetProfile::Go);
        assert_eq!(ctx7_auto.language, CodeLanguage::Go);
        assert!(ctx7_auto.preferred_mens_spoke.is_none());

        let pin_vox = SpokeRoutingPolicy::PinSpoke("vox-lang".into());
        let ctx7_override = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add http handler",
            active_file: Some("cmd/api/main.go"),
            explicit_target: Some(WorkspaceTargetProfile::VoxApp),
            spoke_policy: Some(&pin_vox),
            repo_hints: go_repo,
            ..Default::default()
        });
        assert_eq!(ctx7_override.target, WorkspaceTargetProfile::VoxApp);
        assert_eq!(
            ctx7_override.preferred_mens_spoke.as_deref(),
            Some("vox-lang")
        );

        let base_only = SpokeRoutingPolicy::BasePlusHarness;
        let ctx7_base_only = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "write .vox actor",
            active_file: Some("src/app.vox"),
            spoke_policy: Some(&base_only),
            repo_hints: vox_app_repo,
            ..Default::default()
        });
        assert!(ctx7_base_only.preferred_mens_spoke.is_none());
        assert!(
            ctx7_base_only
                .excluded_mens_spokes
                .iter()
                .any(|s| s == "vox-lang")
        );
        assert!(
            ctx7_base_only
                .excluded_mens_spokes
                .iter()
                .any(|s| s == "vox-arch")
        );

        #[cfg(feature = "oratio-rerank")]
        {
            use vox_speech::refine::DomainMode;
            assert_eq!(
                DomainMode::from_path("src/users.vox"),
                Some(DomainMode::Vox)
            );
            assert_eq!(
                DomainMode::from_path("crates/vox-orchestrator/src/models/select.rs"),
                Some(DomainMode::Rust)
            );
            assert_eq!(
                DomainMode::from_path("crates/vox-gui/ui/src/App.tsx"),
                Some(DomainMode::TypeScript)
            );
            assert_eq!(
                DomainMode::from_path("app/orders.py"),
                Some(DomainMode::Python)
            );
            assert_eq!(
                DomainMode::from_path("cmd/api/main.go"),
                Some(DomainMode::Go)
            );
        }
    }
}
