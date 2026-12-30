//! Unified tool registry and dispatcher for the Vox MCP server.
//!
//! Extracted from `vox-orchestrator/src/mcp_tools/` in 2026-05-08 reorg Phase 4.

// Linux-only: with `--all-features`, proving the websocket upgrade future is `Send`
// walks netlink-packet-route's recursive `Tc*` option enums past the default limit
// (E0275 in `http_gateway/ws.rs`). rustc's own suggested fix.
#![recursion_limit = "256"]

extern crate vox_codegen;

/// HTTP routes (moved from vox-orchestrator/services/routes).
pub mod services;

/// T1.5 follow-up: bridges `AiTaskProcessor`'s autonomous `@tool` intent
/// lines into real MCP dispatch (`handle_tool_call_with_mode`), so autonomous
/// dangerous-tool calls go through the same approval gate as GUI-invoked
/// ones, with `task_id` threaded through as an explicit parameter.
pub mod autonomous_tool_dispatch;
/// Persisted cross-session compiler-repair circuit breakers (`feedback-loop-state.json`).
pub mod breaker_state;
/// `<TOOL_CALLS>` XML fallback for LLM providers without native function-call support.
pub mod chat_fallback_tools;
pub mod daemon_extra;
/// T2.2: `vox mcp` stdio server's tool-call forwarding to `vox-orchestrator-d`.
pub mod daemon_route;
pub mod feedback_tools;
/// T1.4: restore visibility for open approvals/feedback from the durable
/// op-log on `ServerState` boot (MCP stdio + `vox-orchestrator-d`).
pub mod hitl_rehydrate;
/// MCP tools for local MENS / Ollama lifecycle (`vox_local_model_*`).
pub mod local_model_tools;
/// Local model lifecycle supervisor (staged serve, hot-swap, Ollama eviction, lease hooks).
pub mod local_supervisor;
pub mod params;
pub mod pending_approvals;
pub mod profiles;
/// Deterministic compression of XML-fenced prose (never code), pluggable backend.
pub mod prose_compress;
/// CaMeL-style quarantined reader and taint flow control for untrusted tool output.
pub mod quarantine;
pub mod server_state;
pub use server_state::McpToolContext;
pub mod skill_promotion;

/// T0.3: persisted per-repo "always allow this tool" allowlist (tier 3 of the
/// dangerous-tool gate's precedence order).
pub mod approval_allowlist;
mod floor_gate;
/// MCP tool access matrix, 16 KiB model context, 20 KiB DOM shedding, and stateless DPoP auth (`T3-HANDOFF-MCP-02..04`).
pub mod mcp_tool_access;
/// T0.3: registry-driven risk classification + `PermissionMode` auto-approve
/// matrix (tier 2 of the dangerous-tool gate's precedence order).
pub mod permission_modes;
/// Typed MCP tools for multi-repo Project Capsules, jj workspace status/op restore, and pity telemetry.
pub mod project_jj_scheduler_tools;
/// Live MCP tool handlers for T3 Wave 2/3 subsystems (`T3-MCP-RPC-WIRE-01..03`).
pub mod t3_wave3_tools;

pub mod aci;
/// Agent native gateway and skill tools.
pub mod agent_tools;
mod agentos_telemetry;
pub(crate) mod attention_policy;
/// Benchmark telemetry query tools (`research_metrics`).
pub mod benchmark_tools;
/// Chromium CDP browser automation (`vox_browser_*`).
#[cfg(feature = "heavy-browser")]
pub mod browser_tools;
/// Bidirectional `brPrompts` <-> `agentskills.io` `SKILL.md` sync and overlay adapter (`v12.6`).
pub mod brprompts_sync;
/// Trusted caller role for browser control-lock authorization.
pub mod caller_role;
/// 3-tier context-width governance, GSD-primary precedence, `BrainstormHandoff`, and leased lifecycle (`v12.6`).
pub mod capability_lifecycle;
/// `vox_capability_explain` / `vox_capability_features`: answers from the embedded capability index.
pub mod capability_tools;
pub mod capture_exempt;
#[cfg(test)]
mod capture_exempt_canary;
pub mod chat_hop;
/// Shared LLM model resolution for chat tools.
pub mod chat_model_resolve;
/// Socrates grounding + telemetry helpers for chat tools.
pub mod chat_socrates_meta;
/// Chat, inline edit, ghost text, planning, and ambient editor decorations.
pub mod chat_tools;
/// Structured .vox diagnostics and repair tools.
pub mod code_validator;
/// Codex relational V17/V16 helpers over connected `VoxDb`.
pub mod codex_tools;
/// `cargo`/LSP validation helpers (`vox_validate_file`, `vox_run_tests`, ...).
pub mod compiler_tools;
/// Codex schema digest + sample row tools for `.vox` modules.
pub mod db_tools;
/// VoxDiagram validation (`vox_validate_diagram`).
pub mod diagram_tools;
pub mod dispatch;
pub mod dispatch_domains;
/// T4.3: per-tool-call execution timeout table (outer `tokio::time::timeout`
/// wrapping actual tool dispatch — independent of the HITL approval-wait).
pub mod dispatch_timeout;
/// Per-call effective repository context for multi-repo Project Capsules (`CDX-02`).
pub mod effective_repo;
/// Execution time tracking tools.
pub mod exec_time_tools;
/// Central `git` executor with banned-command denylist and `vox.vcs.exec` telemetry.
pub mod git_exec;
/// Thin `git` CLI wrappers scoped to the discovered git root.
pub mod git_tools;
/// Grammar export tools
pub mod grammar_tools;
/// Graphify corpus freshness and lexical search (`vox_graphify_status`, `vox_graphify_search`).
pub mod graph_tools;
/// GSD (Get Shit Done) workflow suite tools (`vox_gsd_*`).
pub mod gsd_tools;
/// GUI registry + validation tools (`vox_gui_components`, `vox_gui_tokens`, `vox_gui_rules`, `vox_validate_vuv`).
pub mod gui_ops;
pub mod gui_registry_tools;
/// `vox_search_history`: first-parent repo history for agents (same facade as `vox graph history`).
pub mod history_tools;
pub mod input_schemas;
/// Introspection tools for language visualization (AST, surface, pipeline).
pub mod introspection_tools;
pub mod llm_bridge;
pub(crate) mod lock_guard;
/// Unified News Publishing System tools
#[cfg(feature = "news-publish")]
pub mod news_tools;
/// OpenClaw native gateway and skill tools.
pub mod openclaw_tools;
/// Best-effort, redacted capture of every MCP tool call into `agent_operations`.
pub mod operation_capture;
/// Oratio speech-to-text (Candle Whisper).
#[cfg(feature = "oratio-rerank")]
pub mod oratio_tools;
/// Orchestrator persistence outbox inspection helpers.
pub mod persistence_tools;
/// Local mens registry status (`vox_populi_local_status`).
pub mod populi_tools;
/// Automatic post-mutation `.vox` verification feedback (verification-driven agent loop).
pub mod post_verification;
/// Local-first prediction engine core: cloud gate, context scrubbing, the one outbound call.
pub mod predict;
/// `vox init` parity scaffold (`vox_project_init`).
pub mod project_init_tools;
/// Socrates questioning / clarification answer persistence (`VoxDb`).
pub mod questioning_tools;
/// Multi-modal Visual Retrieval-Augmented Generation RAG handler.
pub mod rag_tools;
/// Tool execution receipt claim verification.
pub mod receipt_tools;
pub mod registry;
/// Explicit repo catalog + read-only polyrepo query tools.
pub mod repo_catalog_tools;
/// Bounded repo walk + on-disk JSON cache under `.vox/cache/repos/...`.
pub mod repo_index;
/// Scientia publication lifecycle tools (manifest, approval, submission).
#[cfg(feature = "news-publish")]
pub mod scientia_tools;
pub mod scope_guard;
/// Secrets credential tools.
pub mod secrets_tools;
pub mod session_identity;
/// Speech → codegen orchestration (`vox_speech_to_code`).
#[cfg(feature = "oratio-rerank")]
pub mod speech_pipeline_tools;
/// `VoxMens` spoke hot-swap coordinator, skill telemetry, A/B eval, and tweak proposals (`v12.6`).
pub mod spoke_telemetry_coordinator;
pub mod sync_poison;
/// Orchestrator task submit/status/cancel/drain tools.
pub mod task_tools;
pub(crate) mod text_normalization;
/// TOESTUB (Todo/Stubs/Empty) finding ingestion and queue management.
#[cfg(feature = "toestub-gate")]
pub mod toestub_tools;
pub mod tool_aliases;
pub mod tool_catalog;
pub mod tool_envelope;
/// Strip `image_base64` from MCP tool JSON and build image parts for chat.
pub mod tool_images;
/// `vox_tool_search` — keyword search over the tool registry (progressive disclosure).
pub mod tool_search;
/// Training-intent submission via orchestrator (Mens CLI remains canonical executor).
pub mod training_tools;
/// Trust rollup inspection tools (`trust_rollups` over VoxDb).
pub mod trust_tools;
/// Snapshot / oplog / workspace orchestrator VCS tools.
pub mod vcs_tools;
/// GUI visual AI adversarial review (advisory; also backs `cv_flywheel` Stage 2 cache).
pub mod visus_review;
/// GUI Visual Intelligence tools.
#[cfg(feature = "gui-visual-review")]
pub mod visus_tools;
/// Workspace-relative path resolution (repo root joining, in-repo canonical checks).
pub(crate) mod workspace_path;

pub mod a2a_tools;
pub use a2a_tools as a2a;
pub mod affinity_tools;
pub use affinity_tools as affinity;
pub mod gamify_tools;
pub use gamify_tools as gamify;
pub mod memory_tools;
pub use memory_tools as memory;
pub mod qa_tools;
pub use qa_tools as qa;
pub mod models_tools;
pub use models_tools as models;
pub mod skill_permissions;
pub mod skill_search_index;
pub mod skills_hydrate;
pub mod skills_resources;
pub mod skills_tools;
pub mod workspace_mcp;
pub use skills_tools as skills;
pub mod plugin_tools;
pub use plugin_tools as plugins;
pub mod trace_log;
pub mod trace_tools;
pub use trace_tools as trace;
pub mod dei_tools;
pub mod kb_resources;
pub mod kb_tools;
pub use kb_tools as kb;

pub mod mcp_context;
pub use mcp_context as context;
pub mod mcp_client;
pub use mcp_client as client;
mod external_mcp;
#[cfg(test)]
mod redteam_corpus_tests;
pub use external_mcp::{
    ExternalMcpServer, LazyMcpGroup, LazyMcpGroupRegistry, LazyMcpToolEntry,
    MAX_LAZY_MCP_WRAPPER_ROUNDS, connect_and_list_tools, sanitize_mcp_tool_search_env,
};
pub mod dei_ipc;
pub mod http_gateway;
pub mod journey_envelope;
#[cfg(feature = "populi-transport")]
pub mod populi_startup;
pub mod speech_constraints;

// Wired from sibling modules (`dispatch`, `registry`, …); anchor for unwired-module scans.
pub use vox_mcp_registry::TOOL_REGISTRY;

pub use dispatch::{handle_tool_call, handle_tool_call_with_mode};
pub use registry::tool_registry;
pub use tool_aliases::canonical_tool_name;
/// VoxMens runtime integration — semantic tool retrieval (B3+).
pub mod mens;
/// B4 — Schema-constrained decoding helpers (`GuidedDecodingSpec`, `attach_guided_decoding`).
pub mod schema_guided;
pub mod schema_shield;

pub mod agy_doctor;
pub mod agy_exec;
pub mod agy_gates;
pub mod agy_ledger;
pub mod agy_pipeline;
pub mod agy_tools;
pub mod agy_worktree;
pub mod lifecycle;
pub mod plugin_skills_bridge;
pub mod server;

pub use lifecycle::{
    load_config, mcp_agent_fleet_env_enabled, run_stdio_server_blocking,
    run_stdio_server_blocking_with_profile,
};
pub use params::ToolResult;
pub use server::VoxMcpServer;
pub use server_state::{CachedCatalog, ServerState};

/// Task 8e: keep this crate's tests hermetic — none of them may read the
/// developer's real `~/.vox/config.toml`.
///
/// `vox_config::toml_config::load_user_config()` caches `~/.vox/config.toml`
/// (via `vox_config::paths::dot_vox_user_dir()`, which honors `VOX_HOME`) in a
/// process-wide `OnceLock`, populated lazily on first access and never
/// refreshed. On a machine where `~/.vox/config.toml` pins
/// `VOX_MODEL_FORCE`, any test in this binary that resolves a chat model
/// against its own (unpinned) test registry fails with "pinned model ... is
/// not in the model registry" — see `resolve.rs::check_strict_pin`.
///
/// A `std::sync::Once` guard placed in a shared test helper (e.g.
/// `ServerState::hermetic_stub`/`new_test`) is not enough: several of the
/// affected tests (`llm_bridge::model_route_policy::tests::*`) call
/// `Orchestrator`/`resolve_mcp_chat_model_sync` directly and never construct
/// a `ServerState`, so no single in-test-code choke point runs ahead of
/// every other test in the (parallel, multi-threaded) binary. Only code that
/// runs before `main()` — i.e. before any `#[test]` fn can race it — closes
/// that gap, hence `#[ctor]` rather than a lazily-invoked `Once`.
///
/// Also sets `VOX_SEARCH_WEB_RESEARCH_DISABLED` (Task 8e fix round 1): the
/// chat preamble's autonomous-retrieval leg calls `SearchPolicy::from_env()`
/// fresh on every turn, so without this a "unit" test could still make a
/// real, unmocked web request (Wikipedia/arXiv/SearXNG/...) regardless of
/// research intent. See `vox_search::policy::SearchPolicy::from_env`.
#[cfg(test)]
#[allow(unsafe_code)] // test-only std::env::set_var, run pre-main by #[ctor]/#[dtor] — see module docs
mod hermetic_test_env {
    /// The directory this binary's `VOX_HOME` points at. Deterministic from
    /// the process id alone (stable for the process's whole lifetime), so
    /// the matching `#[dtor]` below can remove it without any shared state.
    fn vox_home_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "vox-orchestrator-mcp-test-home-{}",
            std::process::id()
        ))
    }

    /// Points `VOX_HOME` at an empty, per-process temp directory before any
    /// test in this binary runs, so `load_user_config()`'s first (and only)
    /// read of `~/.vox/config.toml` sees an empty config regardless of which
    /// test happens to trigger it first. Production code never compiles this
    /// module (`#[cfg(test)]`), so `vox` itself still reads the real
    /// `~/.vox/config.toml`.
    #[ctor::ctor(unsafe)]
    fn set_hermetic_vox_home() {
        let dir = vox_home_dir();
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: `#[ctor]` functions run before any other code in the
        // binary (including test threads), so this mutation cannot race any
        // concurrent env read/write.
        unsafe {
            std::env::set_var("VOX_HOME", &dir);
            std::env::set_var("VOX_SEARCH_WEB_RESEARCH_DISABLED", "1");
        }
    }

    /// Removes the per-process temp `VOX_HOME` at process exit — Task 8e fix
    /// round 1: without this the directory (and whatever the catalog cache
    /// or other code under `dot_vox_user_dir()` writes into it) leaks for
    /// every `cargo test` invocation. `ctor` 1.x dropped the `#[dtor]`
    /// companion it had in 0.x, so this uses the standalone `dtor` crate
    /// instead (same `#[ctor]`-style pre-/post-main mechanism, exit side).
    #[dtor::dtor]
    fn remove_hermetic_vox_home() {
        let _ = std::fs::remove_dir_all(vox_home_dir());
    }
}
