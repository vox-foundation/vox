//! LLM-backed anchored summarization via the `context_condense` selection intent,
//! bounded by token/latency/cost budgets with deterministic extraction fallback (`COMPACT-06`).

use std::future::Future;
use std::time::{Duration, Instant};

use vox_actor_runtime::ActivityOptions;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, LlmResponse};
use vox_orchestrator::compaction::SessionWorkingMemory;
use vox_orchestrator::models::{SelectionIntent, select};
use vox_orchestrator::{
    AnchoredSummary, CompactionCondenseBudget, CondenseSummaryResult, ContextCompactor, Turn,
};

use crate::server_state::ServerState;

fn anchored_summary_key(session_id: &str) -> String {
    format!("anchored_summary:{session_id}")
}

/// Load a persisted [`AnchoredSummary`] for `session_id` from `ContextStore`, if any.
pub(crate) fn load_prior_anchored_summary(
    state: &ServerState,
    session_id: &str,
) -> Option<AnchoredSummary> {
    let ctx_handle = state.orchestrator.context_handle();
    let guard =
        crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context").ok()?;
    let raw = guard.get(&anchored_summary_key(session_id))?;
    serde_json::from_str(&raw).ok()
}

/// Persist `summary` into `ContextStore` under `anchored_summary:{session_id}`.
pub(crate) fn save_anchored_summary(
    state: &ServerState,
    session_id: &str,
    summary: &AnchoredSummary,
) {
    let Ok(json) = serde_json::to_string(summary) else {
        return;
    };
    let ctx_handle = state.orchestrator.context_handle();
    if let Ok(ctx) = crate::sync_poison::poison_rw_write(ctx_handle.write(), "orchestrator context")
    {
        ctx.set(
            vox_orchestrator::AgentId(0),
            anchored_summary_key(session_id),
            &json,
            0,
        );
    }
}

fn select_condense_llm_config(
    state: &ServerState,
    budget: &CompactionCondenseBudget,
) -> Option<LlmConfig> {
    let models_arc = state.orchestrator.models_handle();
    let registry = crate::sync_poison::poison_rw_read(models_arc.read(), "models registry").ok()?;
    let outcome = select::select(&SelectionIntent::context_condense(), &registry)?;
    let local_only = vox_orchestrator::route_policy::inference_privacy_local_only_from_env();
    if !vox_orchestrator::route_policy::privacy_allows_model_for_mode(
        &outcome.model_spec,
        local_only,
    ) {
        return None;
    }
    let mut cfg = super::agent_loop::model_spec_to_llm_config(&outcome.model_spec)?;
    cfg.temperature = Some(0.0);
    cfg.max_tokens = Some(budget.max_output_tokens as u64);
    cfg.timeout_ms = Some(budget.timeout_ms);
    cfg.telemetry_task_category = Some("context_condense".to_string());
    cfg.telemetry_skip_interaction = true;
    Some(cfg)
}

fn deterministic_fallback_result(
    prior: Option<&AnchoredSummary>,
    dropped: &[Turn],
    wm: Option<&SessionWorkingMemory>,
    model_name: String,
    tokens_in: usize,
    latency_ms: u64,
) -> CondenseSummaryResult {
    let extracted = AnchoredSummary::extract_deterministic(dropped, wm);
    let summary = match prior {
        Some(prev) => {
            let mut merged = prev.clone();
            merged.merge_incremental(extracted);
            merged
        }
        None => extracted,
    };
    let rendered_tokens = summary
        .to_pinned_system_turn()
        .map_or(0, |t| t.token_estimate);
    CondenseSummaryResult {
        summary,
        summarizer_model: model_name,
        tokens_in,
        tokens_out: rendered_tokens,
        latency_ms,
        used_fallback: true,
    }
}

async fn default_llm_chat_caller(
    messages: Vec<LlmChatMessage>,
    config: LlmConfig,
    timeout_ms: u64,
) -> Result<LlmResponse, String> {
    let activity_options =
        ActivityOptions::default().with_timeout(Duration::from_millis(timeout_ms.max(100)));
    match vox_actor_runtime::llm::llm_chat(&activity_options, messages, config).await {
        vox_actor_runtime::ActivityResult::Ok(Ok(resp)) => Ok(resp),
        vox_actor_runtime::ActivityResult::Ok(Err(e)) => Err(e),
        vox_actor_runtime::ActivityResult::Failed(e) => Err(e.to_string()),
        vox_actor_runtime::ActivityResult::Cancelled => Err("llm_chat cancelled".to_string()),
    }
}

/// Shared condensation implementation parameterized over the async LLM caller for deterministic tests.
pub(crate) async fn condense_dropped_turns_with_caller<F, Fut>(
    llm_config: Option<LlmConfig>,
    prior: Option<&AnchoredSummary>,
    dropped: &[Turn],
    wm: Option<&SessionWorkingMemory>,
    budget: &CompactionCondenseBudget,
    caller: F,
) -> CondenseSummaryResult
where
    F: FnOnce(Vec<LlmChatMessage>, LlmConfig) -> Fut,
    Fut: Future<Output = Result<LlmResponse, String>>,
{
    let started = Instant::now();
    if dropped.is_empty() {
        return CondenseSummaryResult {
            summary: prior.cloned().unwrap_or_default(),
            summarizer_model: "none".to_string(),
            tokens_in: 0,
            tokens_out: 0,
            latency_ms: 0,
            used_fallback: false,
        };
    }

    let (sys_prompt, user_prompt) = AnchoredSummary::build_condense_prompt(
        prior,
        dropped,
        budget.max_input_tokens,
        budget.max_output_tokens,
    );
    // Fence the real history so the prose compressor (SSOT §2.1) acts on it; code fences inside stay verbatim.
    let user_prompt = crate::prose_compress::compress_for_session(
        "context_condense",
        &format!("<session_history>\n{user_prompt}\n</session_history>"),
    );
    let est_tokens_in = ContextCompactor::estimate_tokens(&sys_prompt)
        + ContextCompactor::estimate_tokens(&user_prompt);

    let Some(cfg) = llm_config else {
        return deterministic_fallback_result(
            prior,
            dropped,
            wm,
            "deterministic_fallback".to_string(),
            est_tokens_in,
            started.elapsed().as_millis() as u64,
        );
    };

    let selected_model = cfg.model.clone();
    let messages = vec![
        LlmChatMessage {
            role: "system".to_string(),
            content: sys_prompt,
            ..Default::default()
        },
        LlmChatMessage {
            role: "user".to_string(),
            content: user_prompt,
            ..Default::default()
        },
    ];

    let timeout = Duration::from_millis(budget.timeout_ms.max(1));
    match tokio::time::timeout(timeout, caller(messages, cfg)).await {
        Ok(Ok(resp)) => {
            let tokens_in = if resp.prompt_tokens > 0 {
                resp.prompt_tokens as usize
            } else {
                est_tokens_in
            };
            let tokens_out = if resp.completion_tokens > 0 {
                resp.completion_tokens as usize
            } else {
                ContextCompactor::estimate_tokens(&resp.content)
            };
            let latency_ms = started.elapsed().as_millis() as u64;
            if let Some(mut parsed) = AnchoredSummary::parse_from_llm_output(&resp.content) {
                parsed.summarized_turns = dropped.len();
                let merged = match prior {
                    Some(prev) => {
                        let mut acc = prev.clone();
                        acc.merge_incremental(parsed);
                        acc
                    }
                    None => parsed,
                };
                CondenseSummaryResult {
                    summary: merged,
                    summarizer_model: if resp.model.trim().is_empty() {
                        selected_model
                    } else {
                        resp.model
                    },
                    tokens_in,
                    tokens_out,
                    latency_ms,
                    used_fallback: false,
                }
            } else {
                deterministic_fallback_result(
                    prior,
                    dropped,
                    wm,
                    format!("{selected_model}:fallback"),
                    tokens_in,
                    latency_ms,
                )
            }
        }
        Ok(Err(err)) => {
            tracing::debug!(model = %selected_model, error = %err, "context_condense LLM failed; using deterministic fallback");
            deterministic_fallback_result(
                prior,
                dropped,
                wm,
                format!("{selected_model}:fallback"),
                est_tokens_in,
                started.elapsed().as_millis() as u64,
            )
        }
        Err(_) => {
            tracing::debug!(model = %selected_model, timeout_ms = budget.timeout_ms, "context_condense timed out; using deterministic fallback");
            deterministic_fallback_result(
                prior,
                dropped,
                wm,
                format!("{selected_model}:timeout_fallback"),
                est_tokens_in,
                started.elapsed().as_millis() as u64,
            )
        }
    }
}

/// Condense `dropped` turns via a registry-selected `context_condense` model with
/// bounded budget and automatic deterministic extraction fallback.
pub(crate) async fn condense_dropped_turns(
    state: &ServerState,
    prior: Option<&AnchoredSummary>,
    dropped: &[Turn],
    wm: Option<&SessionWorkingMemory>,
    budget: &CompactionCondenseBudget,
) -> CondenseSummaryResult {
    let llm_config = select_condense_llm_config(state, budget);
    let timeout_ms = budget.timeout_ms;
    condense_dropped_turns_with_caller(llm_config, prior, dropped, wm, budget, |msgs, cfg| {
        default_llm_chat_caller(msgs, cfg, timeout_ms)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_turns() -> Vec<Turn> {
        vec![
            Turn::new(
                "user",
                "Goal: implement vox_context_fetch on port 9123 using crates/vox-orchestrator-mcp/src/memory_tools/handlers_compaction.rs",
            ),
            Turn::new(
                "assistant",
                "Decision: chose BLAKE3 content-addressing.\nTODO: wire hook registry.",
            ),
        ]
    }

    #[tokio::test]
    async fn condense_happy_path_merges_llm_summary_and_tracks_tokens() {
        let cfg = LlmConfig::ollama("vox-mens-harness-condense");
        let prior = AnchoredSummary {
            intent: vec!["Preserve v9.8 compaction architecture".to_string()],
            decisions: vec!["Port 8080 locked for local daemon".to_string()],
            files_touched: vec!["crates/vox-orchestrator/src/compaction.rs".to_string()],
            open_todos: vec![],
            errors_blockers: vec![],
            compaction_count: 1,
            summarized_turns: 4,
        };
        let res = condense_dropped_turns_with_caller(
            Some(cfg),
            Some(&prior),
            &sample_turns(),
            None,
            &CompactionCondenseBudget::default(),
            |_msgs, _cfg| async {
                Ok(LlmResponse {
                    content: "## Intent\n- Wire vox_context_fetch\n## Decisions\n- BLAKE3 CAS key format\n## Files Touched\n- crates/vox-orchestrator-mcp/src/memory_tools/handlers_compaction.rs\n## Open TODOs\n- Add hooks\n## Errors / Blockers\n- (none)".to_string(),
                    prompt_tokens: 180,
                    completion_tokens: 64,
                    model: "vox-mens-harness-condense".to_string(),
                    cost_usd: None,
                    tool_calls: None,
                    latency_ms: 42,
                    cache_read_tokens: 0,
                    ttft_ms: None,
                    tpot_ms: None,
                    finish_reason: Some("stop".to_string()),
                    reasoning_tokens: 0,
                    reasoning: None,
                })
            },
        )
        .await;

        assert!(!res.used_fallback);
        assert_eq!(res.summarizer_model, "vox-mens-harness-condense");
        assert_eq!(res.tokens_in, 180);
        assert_eq!(res.tokens_out, 64);
        assert_eq!(res.summary.compaction_count, 2);
        assert_eq!(res.summary.summarized_turns, 6);
        assert!(
            res.summary.decisions.iter().any(|d| d.contains("8080")),
            "prior decisions must survive incremental LLM merge: {:?}",
            res.summary.decisions
        );
        assert!(
            res.summary.decisions.iter().any(|d| d.contains("BLAKE3")),
            "new decisions must be merged: {:?}",
            res.summary.decisions
        );
    }

    #[tokio::test]
    async fn condense_input_is_fenced_as_session_history() {
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(String::new()));
        let sink = seen.clone();
        let _ = condense_dropped_turns_with_caller(
            Some(LlmConfig::ollama("vox-mens-harness-condense")),
            None,
            &sample_turns(),
            None,
            &CompactionCondenseBudget::default(),
            move |msgs, _cfg| {
                *sink.lock() = msgs.last().map(|m| m.content.clone()).unwrap_or_default();
                async { Err("stop".to_string()) }
            },
        )
        .await;
        let user = seen.lock().clone();
        assert!(user.starts_with("<session_history>"), "{user}");
        assert!(user.ends_with("</session_history>"), "{user}");
        assert!(user.contains("handlers_compaction.rs"), "{user}");
    }

    #[tokio::test]
    async fn condense_falls_back_deterministically_on_llm_error() {
        let cfg = LlmConfig::ollama("vox-mens-harness-condense");
        let res = condense_dropped_turns_with_caller(
            Some(cfg),
            None,
            &sample_turns(),
            None,
            &CompactionCondenseBudget::default(),
            |_msgs, _cfg| async { Err("upstream 503 unavailable".to_string()) },
        )
        .await;

        assert!(res.used_fallback);
        assert!(res.summarizer_model.contains("fallback"));
        assert!(
            res.summary
                .files_touched
                .iter()
                .any(|f| f.contains("handlers_compaction.rs"))
        );
        assert!(res.summary.decisions.iter().any(|d| d.contains("BLAKE3")));
    }

    #[tokio::test]
    async fn condense_falls_back_deterministically_on_timeout() {
        let cfg = LlmConfig::ollama("vox-mens-harness-condense");
        let budget = CompactionCondenseBudget {
            timeout_ms: 15,
            ..CompactionCondenseBudget::default()
        };
        let res = condense_dropped_turns_with_caller(
            Some(cfg),
            None,
            &sample_turns(),
            None,
            &budget,
            |_msgs, _cfg| async {
                tokio::time::sleep(Duration::from_millis(120)).await;
                Err("should have timed out first".to_string())
            },
        )
        .await;

        assert!(res.used_fallback);
        assert!(res.summarizer_model.contains("timeout_fallback"));
        assert!(res.summary.open_todos.iter().any(|t| t.contains("hook")));
    }

    #[tokio::test]
    async fn condense_falls_back_deterministically_on_unparseable_output() {
        let cfg = LlmConfig::ollama("vox-mens-harness-condense");
        let res = condense_dropped_turns_with_caller(
            Some(cfg),
            None,
            &sample_turns(),
            None,
            &CompactionCondenseBudget::default(),
            |_msgs, _cfg| async {
                Ok(LlmResponse {
                    content: "Unstructured prose without required headings.".to_string(),
                    prompt_tokens: 90,
                    completion_tokens: 12,
                    model: "vox-mens-harness-condense".to_string(),
                    cost_usd: None,
                    tool_calls: None,
                    latency_ms: 10,
                    cache_read_tokens: 0,
                    ttft_ms: None,
                    tpot_ms: None,
                    finish_reason: Some("stop".to_string()),
                    reasoning_tokens: 0,
                    reasoning: None,
                })
            },
        )
        .await;

        assert!(res.used_fallback);
        assert!(res.summary.intent.iter().any(|i| i.contains("9123")));
    }

    #[tokio::test]
    async fn condense_second_pass_preserves_first_pass_facts() {
        let pass1 = vec![Turn::new(
            "user",
            "Goal: preserve auth-token-42 decision in crates/vox-crypto/src/lib.rs",
        )];
        let r1 = condense_dropped_turns_with_caller(
            None,
            None,
            &pass1,
            None,
            &CompactionCondenseBudget::default(),
            |_msgs, _cfg| async { unreachable!() },
        )
        .await;
        assert!(r1.used_fallback);

        let pass2 = vec![Turn::new(
            "assistant",
            "Decision: fixed timeout in crates/vox-orchestrator/src/compaction.rs",
        )];
        let r2 = condense_dropped_turns_with_caller(
            None,
            Some(&r1.summary),
            &pass2,
            None,
            &CompactionCondenseBudget::default(),
            |_msgs, _cfg| async { unreachable!() },
        )
        .await;
        assert!(r2.used_fallback);
        assert!(
            r2.summary
                .files_touched
                .iter()
                .any(|f| f == "crates/vox-crypto/src/lib.rs")
        );
        assert!(
            r2.summary
                .files_touched
                .iter()
                .any(|f| f == "crates/vox-orchestrator/src/compaction.rs")
        );
        assert!(
            r2.summary
                .intent
                .iter()
                .any(|i| i.contains("auth-token-42"))
        );
    }
}
