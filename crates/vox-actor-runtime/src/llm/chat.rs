//! Durable chat completion and multi-candidate retry.
//!
//! ## Context-overflow signal (Task 2.3)
//!
//! `llm_chat`'s error type is a plain `String` (`Result<LlmResponse, String>`), so
//! there is no structured slot to carry "this failed because the prompt exceeded the
//! model's context window" across that boundary. Rather than widening the error type
//! (a larger, more invasive change — every caller of `llm_chat` across the codebase
//! matches on `String` today), the error message is prefixed with the documented
//! [`CONTEXT_EXCEEDED_PREFIX`] marker whenever
//! `vox_llm_egress::EgressError::is_context_exceeded()` reports true. Callers that
//! care can check `err_msg.starts_with(CONTEXT_EXCEEDED_PREFIX)`; callers that don't
//! see an ordinary human-readable error string (the prefix is plain text, not a
//! sentinel byte).
//!
//! ## Rate-limit signal (Task 12b)
//!
//! Same problem, same fix, for `vox_llm_egress::EgressError::RateLimited` (e.g.
//! OpenRouter's free-tier 50/day cap): the error message is prefixed with
//! [`RATE_LIMITED_PREFIX`]. Callers check `err_msg.starts_with(RATE_LIMITED_PREFIX)`.
//! Previously this class was only ever surfaced by `vox doctor`'s diagnostic path
//! (Task 12); this prefix is what lets the *live* chat dispatch path
//! (`try_run_agent_turn`, via `llm_chat`) distinguish it too.

use std::future::Future;
use std::pin::Pin;

use super::types::{ChatMessage, LlmConfig, LlmResponse};
use crate::{ActivityOptions, ActivityResult, execute_activity};

/// Prefix `llm_chat` prepends to its `String` error when
/// `vox_llm_egress::EgressError::is_context_exceeded()` classifies the underlying
/// provider failure as a context-window overflow. See the module doc for why a
/// string prefix rather than a richer error type. Kept `pub` so callers can detect
/// this class of failure (e.g. to surface an actionable message, or as the anchor
/// point for a future retry-with-larger-context-model cascade) without re-parsing the
/// message body themselves.
pub const CONTEXT_EXCEEDED_PREFIX: &str = "CONTEXT_LENGTH_EXCEEDED: ";
pub const MODEL_NOT_FOUND_PREFIX: &str = "MODEL_NOT_FOUND: ";

/// `error_class` tag `map_egress_error` assigns to `vox_llm_egress::EgressError::RateLimited`.
/// Kept `pub` (and re-exported via `vox_actor_runtime::llm`) so downstream callers —
/// e.g. `vox-cli`'s `vox doctor` rate-limit check, which reads this same tag back out of
/// the `llm_attempts.error_class` DB column written by `record_telemetry_attempt` —
/// can match on this constant instead of re-guessing the string literal.
pub const RATE_LIMITED_ERROR_CLASS: &str = "rate-limited";

/// Prefix `llm_chat` prepends to its `String` error when the underlying provider
/// failure is `vox_llm_egress::EgressError::RateLimited` (e.g. OpenRouter's
/// free-tier 50/day cap) — the live-dispatch sibling of [`CONTEXT_EXCEEDED_PREFIX`],
/// same rationale: no structured error type to carry this across the `Result<_,
/// String>` boundary, so a plain-text marker callers can `starts_with()` on. See
/// `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs`'s
/// `RATE_LIMITED_PREFIX` for this crate's sibling funnel (raw-`reqwest` dispatch,
/// a separate HTTP-issuing path — see that module's doc for why there are two).
pub const RATE_LIMITED_PREFIX: &str = "RATE_LIMITED: ";

/// Prefix `llm_chat` returns when strict offline mode refuses a model endpoint.
pub const OFFLINE_REFUSED_PREFIX: &str = "OFFLINE_REFUSED: ";

/// Strict offline mode (`--offline` exports `VOX_POPULI_OFFLINE=1|true|yes`, CTRL-05):
/// model dispatch may reach loopback only, and never through a proxy. Returns the
/// refusal message, or `None` when the call may proceed. Same env and policy as
/// `vox_populi::transport::privacy_ledger::validate_outbound_endpoint` (which this
/// crate cannot depend on).
pub fn offline_egress_refusal(base_url: &str) -> Option<String> {
    let offline = std::env::var("VOX_POPULI_OFFLINE")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
    if !offline {
        return None;
    }
    let proxied = [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
    ]
    .iter()
    .any(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()));
    offline_refusal(base_url, proxied)
}

fn offline_refusal(base_url: &str, proxied: bool) -> Option<String> {
    let loopback = reqwest::Url::parse(base_url)
        .ok()
        .filter(|u| u.username().is_empty() && u.password().is_none())
        .and_then(|u| {
            let host = u
                .host_str()?
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_string();
            Some(
                host.eq_ignore_ascii_case("localhost")
                    || host
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback()),
            )
        })
        .unwrap_or(false);
    (proxied || !loopback).then(|| {
        format!(
            "{OFFLINE_REFUSED_PREFIX}offline mode allows loopback model endpoints only, without a proxy (got {base_url})"
        )
    })
}

/// Normalizes an egress/internal error class and optional HTTP status code onto
/// the canonical taxonomy enum: `"rate_limited"`, `"timeout"`, `"auth_error"`,
/// `"not_found"`, `"server_error"`, `"client_error"`, `"transport_error"`, `"unknown"`.
pub fn normalize_taxonomy_error_class(error_class: &str, http_status: Option<u16>) -> &'static str {
    if error_class == "rate-limited" || error_class == "rate_limited" || http_status == Some(429) {
        return "rate_limited";
    }
    if error_class == "timeout"
        || error_class == "connection-timeout"
        || http_status == Some(408)
        || http_status == Some(504)
    {
        return "timeout";
    }
    if error_class == "auth_error"
        || error_class == "auth-error"
        || error_class == "auth"
        || http_status == Some(401)
        || http_status == Some(403)
    {
        return "auth_error";
    }
    if error_class == "model-not-found"
        || error_class == "not_found"
        || error_class == "not-found"
        || http_status == Some(404)
    {
        return "not_found";
    }
    if error_class == "server-error"
        || error_class == "server_error"
        || error_class == "server"
        || http_status.is_some_and(|s| s >= 500)
    {
        return "server_error";
    }
    if error_class == "transport-error"
        || error_class == "transport_error"
        || error_class == "transport"
        || error_class == "stream-connect-error"
    {
        return "transport_error";
    }
    if error_class == "client-error"
        || error_class == "client_error"
        || error_class == "client"
        || error_class == "context-exceeded"
        || error_class == "decode-error"
        || http_status.is_some_and(|s| (400..500).contains(&s))
    {
        return "client_error";
    }
    "unknown"
}

pub(super) fn classify_error_message_for_taxonomy(msg: &str) -> &'static str {
    if msg.starts_with(RATE_LIMITED_PREFIX) {
        return "rate_limited";
    }
    if msg.starts_with(MODEL_NOT_FOUND_PREFIX) {
        return "not_found";
    }
    if msg.starts_with(CONTEXT_EXCEEDED_PREFIX) || msg.starts_with("Failed to parse response JSON:")
    {
        return "client_error";
    }
    if msg.starts_with("HTTP request failed:") {
        let lower = msg.to_ascii_lowercase();
        if lower.contains("timed out") || lower.contains("timeout") {
            return "timeout";
        }
        return "transport_error";
    }
    if let Some(after) = msg.strip_prefix("LLM API returned error (")
        && let Some((code_str, _)) = after.split_once(')')
        && let Ok(code) = code_str.parse::<u16>()
    {
        return normalize_taxonomy_error_class("unknown", Some(code));
    }
    "unknown"
}

/// Maps a `vox_llm_egress::EgressError` to `llm_chat`'s `(message, http_status,
/// error_class)` triple. Pulled out of the `llm_chat` closure body so the
/// context-overflow prefixing (and the rest of the classification) is unit-testable
/// without spinning up the whole durable-activity/telemetry plumbing.
pub(crate) fn map_egress_error(
    e: &vox_llm_egress::EgressError,
) -> (String, Option<u16>, &'static str) {
    match e {
        vox_llm_egress::EgressError::RateLimited { .. } => (
            format!("{RATE_LIMITED_PREFIX}{e}"),
            Some(429u16),
            RATE_LIMITED_ERROR_CLASS,
        ),
        vox_llm_egress::EgressError::Status { code, body } => {
            let msg = format!("LLM API returned error ({}): {}", code, body);
            if *code == 404
                || (*code == 400
                    && (body.to_lowercase().contains("no longer available")
                        || body.to_lowercase().contains("model not found")
                        || body.to_lowercase().contains("not_found")))
            {
                (
                    format!("{MODEL_NOT_FOUND_PREFIX}{msg}"),
                    Some(*code),
                    "model-not-found",
                )
            } else if e.is_context_exceeded() {
                (
                    format!("{CONTEXT_EXCEEDED_PREFIX}{msg}"),
                    Some(*code),
                    "context-exceeded",
                )
            } else {
                (
                    msg,
                    Some(*code),
                    if *code >= 500 {
                        "server-error"
                    } else {
                        "client-error"
                    },
                )
            }
        }
        vox_llm_egress::EgressError::Http(m) => (
            format!("HTTP request failed: {}", m),
            None,
            "transport-error",
        ),
        vox_llm_egress::EgressError::Decode(m) => (
            format!("Failed to parse response JSON: {}", m),
            None,
            "decode-error",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_egress_error_model_not_found() {
        let e = vox_llm_egress::EgressError::Status {
            code: 404,
            body: "Model not found".to_string(),
        };
        let (msg, status, class) = map_egress_error(&e);
        assert!(msg.starts_with(MODEL_NOT_FOUND_PREFIX));
        assert_eq!(status, Some(404));
        assert_eq!(class, "model-not-found");
    }

    #[test]
    fn test_normalize_taxonomy_error_class() {
        assert_eq!(
            normalize_taxonomy_error_class("rate-limited", Some(429)),
            "rate_limited"
        );
        assert_eq!(
            normalize_taxonomy_error_class("rate_limited", None),
            "rate_limited"
        );
        assert_eq!(
            normalize_taxonomy_error_class("timeout", Some(408)),
            "timeout"
        );
        assert_eq!(
            normalize_taxonomy_error_class("connection-timeout", None),
            "timeout"
        );
        assert_eq!(
            normalize_taxonomy_error_class("auth_error", Some(401)),
            "auth_error"
        );
        assert_eq!(
            normalize_taxonomy_error_class("model-not-found", Some(404)),
            "not_found"
        );
        assert_eq!(
            normalize_taxonomy_error_class("server-error", Some(500)),
            "server_error"
        );
        assert_eq!(
            normalize_taxonomy_error_class("transport-error", None),
            "transport_error"
        );
        assert_eq!(
            normalize_taxonomy_error_class("client-error", Some(400)),
            "client_error"
        );
        assert_eq!(
            normalize_taxonomy_error_class("decode-error", None),
            "client_error"
        );
        assert_eq!(
            normalize_taxonomy_error_class("something_unexpected", None),
            "unknown"
        );
    }
}

type LlmChatActivityFuture =
    Pin<Box<dyn Future<Output = Result<Result<LlmResponse, String>, String>> + Send>>;

/// Core durable wrapper for LLM chat (single complete response).
pub async fn llm_chat(
    options: &ActivityOptions,
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> ActivityResult<Result<LlmResponse, String>> {
    let activity_name = format!("llm_chat_{}_{}", config.provider, config.model);

    execute_activity(&activity_name, options, || {
        let messages = messages.clone();
        let config = config.clone();

        let fut = async move {
            if config.provider == "populi_mesh" {
                let start = std::time::Instant::now();
                match super::mesh_quic::mesh_quic_chat(&messages, &config).await {
                    Ok(resp) => {
                        let latency = resp.latency_ms as i64;
                        let _ = record_telemetry_attempt(&config, "success", latency, None).await;
                        if !config.telemetry_skip_interaction {
                            let trace_ctx = vox_telemetry::current_trace_ctx();
                            vox_telemetry::record_event!(
                                &vox_telemetry::TelemetryEvent::ModelCall(
                                    vox_telemetry::ModelCallEvent {
                                        model: resp.model.clone(),
                                        provider: config.provider.clone(),
                                        route_profile: None,
                                        selection_rationale: None,
                                        prompt_tokens: resp.prompt_tokens,
                                        completion_tokens: resp.completion_tokens,
                                        cache_read_input_tokens: (resp.cache_read_tokens > 0)
                                            .then_some(resp.cache_read_tokens),
                                        cache_creation_input_tokens: None,
                                        latency_ms: resp.latency_ms,
                                        cost_usd: 0.0,
                                        cost_source: "populi_mesh".to_string(),
                                        error_class: None,
                                        retry_attempt: config
                                            .telemetry_attempt_number
                                            .map(|a| a.max(0) as u32)
                                            .unwrap_or(0),
                                        task_id: trace_ctx.task_id,
                                        parent_task_id: trace_ctx.parent_task_id,
                                        trace_id: config
                                            .telemetry_trace_id
                                            .clone()
                                            .or_else(|| Some(trace_ctx.trace_id.to_string())),
                                        caller_agent_id: trace_ctx.caller_agent_id,
                                    }
                                )
                            );
                        }
                        return Ok(Ok(resp));
                    }
                    Err(e) => {
                        let latency = start.elapsed().as_millis() as i64;
                        let _ = record_telemetry_attempt(
                            &config,
                            "error",
                            latency,
                            Some("transport-error"),
                        )
                        .await;
                        return Ok(Err(e));
                    }
                }
            }

            // Resolve the provider request once (single-source resolution), then issue
            // the wire call through the sanctioned egress core. The durable-activity
            // wrapper, telemetry, and cost-per-1k fallback stay here in the facade.
            let input = vox_config::resolve_egress::EgressResolveInput {
                provider: config.provider.clone(),
                model: config.model.clone(),
                base_url_override: config.base_url.clone(),
                timeout_ms: config.timeout_ms,
                api_key_override: config.api_key.clone(),
            };
            let ereq = match vox_config::resolve_egress::resolve_egress(&input) {
                Ok(r) => r,
                Err(e) => return Ok(Err(e)),
            };
            if let Some(refusal) = offline_egress_refusal(&ereq.base_url) {
                return Ok(Err(refusal));
            }
            // `tool_calls`/`tool_call_id`/`name` pass straight through unchanged:
            // `LlmChatMessage::tool_calls` already reuses `vox_llm_egress::EgressToolCall`
            // (no JSON-string/Value conversion needed at this layer — that conversion is
            // the wire layer's job, in `vox_llm_egress::wire::build_request`, since it's
            // the one place with a concrete outbound wire format to target).
            let wire_msgs: Vec<vox_llm_egress::ChatMessage> = messages
                .iter()
                .map(|m| vox_llm_egress::ChatMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                    tool_calls: m.tool_calls.clone(),
                    tool_call_id: m.tool_call_id.clone(),
                    name: m.name.clone(),
                    content_parts: m.content_parts.clone(),
                })
                .collect();
            let wire_tools: Option<Vec<vox_llm_egress::ToolDef>> =
                config.tools.as_ref().map(|ts| {
                    ts.iter()
                        .map(|t| vox_llm_egress::ToolDef {
                            name: t.name.clone(),
                            description: t.description.clone(),
                            parameters: t.parameters.clone(),
                        })
                        .collect()
                });
            let params = vox_llm_egress::ChatParams {
                temperature: config.temperature,
                top_p: config.top_p,
                seed: config.seed,
                max_tokens: config.max_tokens,
                reasoning_max_tokens: config.reasoning_max_tokens,
                response_format: config.response_format.as_ref(),
                tools: wire_tools.as_deref(),
                tool_choice: config.tool_choice.as_ref(),
            };

            // Timeout (origin/main feature) is now carried by EgressRequest.timeout_ms,
            // resolved in resolve_egress and applied inside chat_once (unary only).
            match vox_llm_egress::chat_once(&ereq, &wire_msgs, &params).await {
                Ok(resp) => {
                    let prompt_tokens = resp.prompt_tokens as i64;
                    let completion_tokens = resp.completion_tokens as i64;
                    // Provider-reported cost, else the single estimate_cost helper.
                    let cost_usd = resp.cost_usd.or_else(|| {
                        config.cost_per_1k.map(|c| {
                            vox_llm_egress::estimate_cost(
                                resp.prompt_tokens,
                                resp.completion_tokens,
                                c,
                            )
                        })
                    });
                    let latency = resp.latency_ms as i64;
                    // Non-streaming: no partial data exists, so "first token" and "whole
                    // response" arrive at the same instant (mirrors the LlmResponse
                    // construction below).
                    let tpot_ms =
                        (completion_tokens > 0).then(|| latency as f64 / completion_tokens as f64);

                    let _ = record_telemetry_attempt(&config, "success", latency, None).await;
                    if !config.telemetry_skip_interaction {
                        let trace_ctx = vox_telemetry::current_trace_ctx();
                        vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::ModelCall(
                            vox_telemetry::ModelCallEvent {
                                model: resp.model.clone(),
                                provider: config.provider.clone(),
                                route_profile: None,
                                selection_rationale: None,
                                prompt_tokens: resp.prompt_tokens,
                                completion_tokens: resp.completion_tokens,
                                cache_read_input_tokens: (resp.cache_read_tokens > 0)
                                    .then_some(resp.cache_read_tokens),
                                cache_creation_input_tokens: None,
                                latency_ms: resp.latency_ms,
                                cost_usd: cost_usd.unwrap_or(0.0),
                                cost_source: if resp.cost_usd.is_some() {
                                    "provider_reported".to_string()
                                } else {
                                    "catalog_estimate".to_string()
                                },
                                error_class: None,
                                retry_attempt: config
                                    .telemetry_attempt_number
                                    .map(|a| a.max(0) as u32)
                                    .unwrap_or(0),
                                task_id: trace_ctx.task_id,
                                parent_task_id: trace_ctx.parent_task_id,
                                trace_id: config
                                    .telemetry_trace_id
                                    .clone()
                                    .or_else(|| Some(trace_ctx.trace_id.to_string())),
                                caller_agent_id: trace_ctx.caller_agent_id,
                            }
                        ));
                        let _ = record_telemetry_outcome(
                            &config,
                            &messages,
                            &resp.content,
                            &resp.model,
                            prompt_tokens,
                            completion_tokens,
                            resp.cache_read_tokens as i64,
                            cost_usd,
                            latency,
                            true,
                            Some(latency),
                            tpot_ms,
                        )
                        .await;
                    }

                    Ok(Ok(LlmResponse {
                        content: resp.content,
                        prompt_tokens: resp.prompt_tokens,
                        completion_tokens: resp.completion_tokens,
                        model: resp.model,
                        cost_usd,
                        tool_calls: resp.tool_calls,
                        latency_ms: resp.latency_ms,
                        cache_read_tokens: resp.cache_read_tokens,
                        ttft_ms: Some(resp.latency_ms),
                        tpot_ms,
                        finish_reason: resp.finish_reason,
                        reasoning_tokens: resp.reasoning_tokens,
                        reasoning: resp.reasoning,
                    }))
                }
                Err(e) => {
                    let (err_msg, http_status, error_class) = map_egress_error(&e);
                    let status_str = http_status.map(|s| s.to_string());
                    let _ =
                        record_telemetry_attempt(&config, "error", 0, status_str.as_deref()).await;
                    {
                        let trace_ctx = vox_telemetry::current_trace_ctx();
                        vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::Error(
                            vox_telemetry::ErrorEvent {
                                subsystem: "llm.http".into(),
                                error_class: error_class.into(),
                                http_status,
                                retry_attempt: 0,
                                retried: false,
                                model: Some(config.model.clone()),
                                provider: None,
                                task_id: trace_ctx.task_id,
                                trace_id: Some(trace_ctx.trace_id.to_string()),
                            }
                        ));
                    }
                    if !config.telemetry_skip_interaction {
                        let trace_ctx = vox_telemetry::current_trace_ctx();
                        let norm_error = normalize_taxonomy_error_class(error_class, http_status);
                        vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::ModelCall(
                            vox_telemetry::ModelCallEvent {
                                model: config.model.clone(),
                                provider: config.provider.clone(),
                                route_profile: None,
                                selection_rationale: None,
                                prompt_tokens: 0,
                                completion_tokens: 0,
                                cache_read_input_tokens: None,
                                cache_creation_input_tokens: None,
                                latency_ms: 0,
                                cost_usd: 0.0,
                                cost_source: "none".to_string(),
                                error_class: Some(norm_error.to_string()),
                                retry_attempt: config
                                    .telemetry_attempt_number
                                    .map(|a| a.max(0) as u32)
                                    .unwrap_or(0),
                                task_id: trace_ctx.task_id,
                                parent_task_id: trace_ctx.parent_task_id,
                                trace_id: config
                                    .telemetry_trace_id
                                    .clone()
                                    .or_else(|| Some(trace_ctx.trace_id.to_string())),
                                caller_agent_id: trace_ctx.caller_agent_id,
                            }
                        ));
                        let _ = record_telemetry_outcome(
                            &config,
                            &messages,
                            &err_msg,
                            &config.model,
                            0,
                            0,
                            0,
                            None,
                            0,
                            false,
                            None,
                            None,
                        )
                        .await;
                    }
                    Ok(Err(err_msg))
                }
            }
        };
        let fut_typed: LlmChatActivityFuture = Box::pin(fut);
        fut_typed
    })
    .await
}

#[allow(unused_variables)]
#[allow(clippy::too_many_arguments)]
async fn record_telemetry_outcome(
    config: &LlmConfig,
    messages: &[ChatMessage],
    response: &str,
    model_id: &str,
    prompt_tokens: i64,
    completion_tokens: i64,
    cache_read_tokens: i64,
    cost_usd: Option<f64>,
    latency_ms: i64,
    success: bool,
    ttft_ms: Option<i64>,
    tpot_ms: Option<f64>,
) -> Result<(), String> {
    #[cfg(all(feature = "database", not(test)))]
    {
        let session_id = config
            .telemetry_session_id
            .clone()
            .unwrap_or_else(|| "anon-session".to_string());
        let user_id = config.telemetry_user_id.clone();
        let task_category = config
            .telemetry_task_category
            .clone()
            .unwrap_or_else(|| "general".to_string());
        let strength_tag = config
            .telemetry_strength_tag
            .clone()
            .unwrap_or_else(|| "medium".to_string());
        let trace_id = config.telemetry_trace_id.clone();
        let provider = config.provider.clone();
        let model_id_owned = model_id.to_string();
        let response_owned = response.to_string();
        let prompt_owned = messages
            .iter()
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>()
            .join("\n---\n");

        tokio::spawn(async move {
            if let Ok(db) = crate::db::get_db().await {
                let outcome = vox_db::store::types::ModelOutcome {
                    session_id: &session_id,
                    user_id: user_id.as_deref(),
                    tenant_id: None,
                    prompt: &prompt_owned,
                    response: &response_owned,
                    model_id: &model_id_owned,
                    provider: &provider,
                    task_category: &task_category,
                    strength_tag: &strength_tag,
                    latency_ms: Some(latency_ms),
                    input_tokens: Some(prompt_tokens),
                    output_tokens: Some(completion_tokens),
                    cache_read_tokens: Some(cache_read_tokens),
                    trace_id: trace_id.as_deref(),
                    context_utilization_pct: None,
                    success,
                    cost_usd,
                    // A completed HTTP call says nothing about answer quality; quality comes
                    // only from graded benchmark cases (`model_benchmark_results`) or user
                    // feedback, never from `success`.
                    quality_score: None,
                    ttft_ms,
                    tpot_ms,
                };

                let _ = db.record_unified_llm_turn(outcome, None).await;
            }
        });
    }
    Ok(())
}

#[allow(unused_variables)]
pub(super) async fn record_telemetry_attempt(
    config: &LlmConfig,
    outcome: &str,
    latency_ms: i64,
    error_class: Option<&str>,
) -> Result<(), String> {
    #[cfg(all(feature = "database", not(test)))]
    {
        let trace_id = config
            .telemetry_trace_id
            .clone()
            .unwrap_or_else(|| "anon-trace".to_string());
        let attempt_number = config.telemetry_attempt_number.unwrap_or(1);
        let model_id = config.model.clone();
        let provider = config.provider.clone();
        let outcome_owned = outcome.to_string();
        let error_class_owned = error_class.map(|s| s.to_string());

        tokio::spawn(async move {
            if let Ok(db) = crate::db::get_db().await {
                let attempt = vox_db::store::types::ModelAttempt {
                    trace_id: &trace_id,
                    attempt_number,
                    model_id: &model_id,
                    provider: &provider,
                    outcome: &outcome_owned,
                    latency_ms: Some(latency_ms),
                    error_class: error_class_owned.as_deref(),
                };
                let _ = db.record_llm_attempt(attempt).await;
            }
        });
    }
    Ok(())
}

/// Sequential fallback over multiple candidate LLM configurations.
///
/// Tries each candidate exactly once, in order, and returns the first success.
/// There is deliberately no per-candidate retry and no error classification
/// here: 401, 429, 5xx, timeout, and transport failures all take the same
/// branch and advance to the next candidate. Cancellation is the one
/// exception -- it returns immediately rather than advancing.
///
/// Rate-limit backoff is not this function's job. `vox_llm_egress::wire` hands
/// the `Retry-After` header to `throttle::on_rate_limited` before surfacing
/// `EgressError::RateLimited`; that halves the provider's concurrency window
/// and sets a cooldown which the next `acquire_permit` awaits.
///
/// Callers needing genuine provider fallback must pass a multi-candidate
/// vector; `vec![cfg]` yields exactly one attempt with no fallback.
pub async fn infer_with_retry(
    options: &ActivityOptions,
    messages: Vec<ChatMessage>,
    candidates: Vec<LlmConfig>,
) -> ActivityResult<Result<(LlmResponse, LlmConfig), String>> {
    let mut last_error = "No LLM candidates provided".to_string();
    // Inherit explicit trace_id from the first candidate if set, else ambient TRACE_CTX.
    let trace_id = candidates
        .first()
        .and_then(|c| c.telemetry_trace_id.clone())
        .unwrap_or_else(|| vox_telemetry::current_trace_ctx().trace_id.to_string());
    let mut attempt_number: i32 = 0;
    let mut attempts: u32 = 0;
    let mut terminal_error_class: &'static str = "unknown";
    let started = std::time::Instant::now();

    let terminal_fallback = candidates.first().cloned();

    for mut candidate in candidates {
        attempt_number += 1;
        attempts += 1;
        let caller_skip = candidate.telemetry_skip_interaction;
        candidate.telemetry_trace_id = Some(trace_id.clone());
        candidate.telemetry_attempt_number = Some(attempt_number);
        candidate.telemetry_skip_interaction = true;

        match llm_chat(options, messages.clone(), candidate.clone()).await {
            ActivityResult::Ok(Ok(response)) => {
                candidate.telemetry_skip_interaction = caller_skip;
                if !caller_skip {
                    let trace_ctx = vox_telemetry::current_trace_ctx();
                    vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::ModelCall(
                        vox_telemetry::ModelCallEvent {
                            model: response.model.clone(),
                            provider: candidate.provider.clone(),
                            route_profile: None,
                            selection_rationale: None,
                            prompt_tokens: response.prompt_tokens,
                            completion_tokens: response.completion_tokens,
                            cache_read_input_tokens: (response.cache_read_tokens > 0)
                                .then_some(response.cache_read_tokens),
                            cache_creation_input_tokens: None,
                            latency_ms: response.latency_ms,
                            cost_usd: response.cost_usd.unwrap_or(0.0),
                            cost_source: if response.cost_usd.is_some()
                                && candidate.cost_per_1k.is_none()
                            {
                                "provider_reported".to_string()
                            } else {
                                "catalog_estimate".to_string()
                            },
                            error_class: None,
                            retry_attempt: attempts.saturating_sub(1),
                            task_id: trace_ctx.task_id,
                            parent_task_id: trace_ctx.parent_task_id,
                            trace_id: Some(trace_id.clone()),
                            caller_agent_id: trace_ctx.caller_agent_id,
                        }
                    ));
                    // Record final interaction success. `latency_ms` and
                    // `cache_read_tokens` come from the egress response the served
                    // candidate produced.
                    let _ = record_telemetry_outcome(
                        &candidate,
                        &messages,
                        &response.content,
                        &response.model,
                        response.prompt_tokens as i64,
                        response.completion_tokens as i64,
                        response.cache_read_tokens as i64,
                        response.cost_usd,
                        response.latency_ms as i64,
                        true,
                        response.ttft_ms.map(|v| v as i64),
                        response.tpot_ms,
                    )
                    .await;
                }

                return ActivityResult::Ok(Ok((response, candidate)));
            }
            ActivityResult::Ok(Err(api_err)) => {
                terminal_error_class = classify_error_message_for_taxonomy(&api_err);
                last_error = format!("Candidate {} failed: {}", candidate.model, api_err);
            }
            ActivityResult::Failed(activity_err) => {
                terminal_error_class = match &activity_err {
                    crate::ActivityError::Timeout(_) => "timeout",
                    crate::ActivityError::RetriesExhausted { last_error, .. } => {
                        classify_error_message_for_taxonomy(last_error)
                    }
                    crate::ActivityError::ExecutionError(msg) => {
                        classify_error_message_for_taxonomy(msg)
                    }
                };
                last_error = format!(
                    "Candidate {} activity error: {:?}",
                    candidate.model, activity_err
                );
            }
            ActivityResult::Cancelled => {
                return ActivityResult::Cancelled;
            }
        }
    }

    // Record terminal failure interaction when caller did not skip telemetry.
    if let Some(mut terminal_config) = terminal_fallback {
        let caller_skip = terminal_config.telemetry_skip_interaction;
        if !caller_skip {
            terminal_config.telemetry_trace_id = Some(trace_id.clone());
            let trace_ctx = vox_telemetry::current_trace_ctx();
            vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::ModelCall(
                vox_telemetry::ModelCallEvent {
                    model: terminal_config.model.clone(),
                    provider: terminal_config.provider.clone(),
                    route_profile: None,
                    selection_rationale: None,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    cache_read_input_tokens: None,
                    cache_creation_input_tokens: None,
                    latency_ms: started.elapsed().as_millis() as u64,
                    cost_usd: 0.0,
                    cost_source: "none".to_string(),
                    error_class: Some(terminal_error_class.to_string()),
                    retry_attempt: attempts.saturating_sub(1),
                    task_id: trace_ctx.task_id,
                    parent_task_id: trace_ctx.parent_task_id,
                    trace_id: Some(trace_id),
                    caller_agent_id: trace_ctx.caller_agent_id,
                }
            ));
            let _ = record_telemetry_outcome(
                &terminal_config,
                &messages,
                &last_error,
                &terminal_config.model,
                0,
                0,
                0,
                None,
                0,
                false,
                None,
                None,
            )
            .await;
        }
    }

    ActivityResult::Ok(Err(last_error))
}

#[cfg(test)]
mod context_exceeded_tests {
    use super::*;

    #[test]
    fn status_error_with_overflow_body_is_prefixed_and_classified() {
        let e = vox_llm_egress::EgressError::Status {
            code: 400,
            body: "This model's maximum context length is 4096 tokens.".into(),
        };
        let (msg, status, class) = map_egress_error(&e);
        assert!(
            msg.starts_with(CONTEXT_EXCEEDED_PREFIX),
            "expected prefixed message, got: {msg}"
        );
        assert_eq!(status, Some(400));
        assert_eq!(class, "context-exceeded");
    }

    #[test]
    fn status_error_with_unrelated_body_is_not_prefixed() {
        let e = vox_llm_egress::EgressError::Status {
            code: 401,
            body: "Invalid API key provided.".into(),
        };
        let (msg, status, class) = map_egress_error(&e);
        assert!(!msg.starts_with(CONTEXT_EXCEEDED_PREFIX));
        assert_eq!(status, Some(401));
        assert_eq!(class, "client-error");
    }

    #[test]
    fn rate_limited_and_transport_errors_are_never_context_exceeded() {
        let (_, _, class) =
            map_egress_error(&vox_llm_egress::EgressError::RateLimited { retry_after: None });
        assert_eq!(class, RATE_LIMITED_ERROR_CLASS);

        let (_, _, class) = map_egress_error(&vox_llm_egress::EgressError::Http(
            "connection reset".into(),
        ));
        assert_eq!(class, "transport-error");

        let (_, _, class) =
            map_egress_error(&vox_llm_egress::EgressError::Decode("bad json".into()));
        assert_eq!(class, "decode-error");
    }
}

#[cfg(test)]
mod rate_limited_prefix_tests {
    use super::*;

    #[test]
    fn rate_limited_error_is_prefixed_and_classified() {
        let e = vox_llm_egress::EgressError::RateLimited { retry_after: None };
        let (msg, status, class) = map_egress_error(&e);
        assert!(
            msg.starts_with(RATE_LIMITED_PREFIX),
            "expected prefixed message, got: {msg}"
        );
        assert_eq!(status, Some(429));
        assert_eq!(class, RATE_LIMITED_ERROR_CLASS);
    }

    #[test]
    fn non_rate_limited_errors_are_never_rate_limited_prefixed() {
        let (msg, _, _) = map_egress_error(&vox_llm_egress::EgressError::Status {
            code: 400,
            body: "This model's maximum context length is 4096 tokens.".into(),
        });
        assert!(!msg.starts_with(RATE_LIMITED_PREFIX));

        let (msg, _, _) = map_egress_error(&vox_llm_egress::EgressError::Status {
            code: 401,
            body: "Invalid API key provided.".into(),
        });
        assert!(!msg.starts_with(RATE_LIMITED_PREFIX));

        let (msg, _, _) = map_egress_error(&vox_llm_egress::EgressError::Http(
            "connection reset".into(),
        ));
        assert!(!msg.starts_with(RATE_LIMITED_PREFIX));

        let (msg, _, _) = map_egress_error(&vox_llm_egress::EgressError::Decode("bad json".into()));
        assert!(!msg.starts_with(RATE_LIMITED_PREFIX));
    }
}

/// Regression: `infer_with_retry` must record the real elapsed time.
///
/// Its success arm passed a literal `0` for both `latency_ms` and
/// `cache_read_tokens` into `record_telemetry_outcome`, so every
/// `llm_interactions.latency_ms` row written through the retry/fallback path
/// (the path the orchestrator actually uses) was zero.
#[cfg(test)]
mod infer_with_retry_latency_tests {
    use super::*;
    use crate::llm::types::LlmConfig;

    fn mock_config(base_url: String) -> LlmConfig {
        LlmConfig {
            provider: "test_chat_egress".into(),
            model: "test-model".into(),
            cost_per_1k: None,
            base_url: Some(base_url),
            api_key: Some("test-key".into()),
            temperature: None,
            top_p: None,
            max_tokens: None,
            reasoning_max_tokens: None,
            response_format: None,
            tools: None,
            tool_choice: None,
            timeout_ms: None,
            telemetry_session_id: None,
            telemetry_user_id: None,
            telemetry_task_category: None,
            telemetry_strength_tag: None,
            telemetry_trace_id: None,
            telemetry_attempt_number: None,
            telemetry_skip_interaction: true,
            seed: None,
        }
    }

    #[tokio::test]
    async fn served_response_carries_nonzero_latency() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        let body = serde_json::json!({
            "model": "test-model",
            "choices": [{"message": {"role": "assistant", "content": "hi"}}],
            "usage": {"prompt_tokens": 3, "completion_tokens": 1}
        });
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(body)
                    // drift-allow(timeout-literal,duplicate-numeric-literal): wiremock artificial latency fixture
                    .set_delay(std::time::Duration::from_millis(120)),
            )
            .mount(&server)
            .await;

        let cfg = mock_config(format!("{}/chat/completions", server.uri()));
        let result = infer_with_retry(&ActivityOptions::new(), vec![], vec![cfg]).await;

        let (response, _cfg) = match result {
            ActivityResult::Ok(Ok(pair)) => pair,
            other => panic!("expected a served response, got {other:?}"),
        };
        assert!(
            response.latency_ms >= 100,
            "infer_with_retry must surface the real elapsed time, got {}ms",
            response.latency_ms
        );
    }

    #[tokio::test]
    async fn llm_chat_forwards_seed_to_the_wire() {
        use wiremock::matchers::body_partial_json;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(body_partial_json(serde_json::json!({"seed": 77})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "test-model",
                "choices": [{"message": {"role": "assistant", "content": "hi"}}],
                "usage": {"prompt_tokens": 3, "completion_tokens": 1}
            })))
            .mount(&server)
            .await;

        let mut cfg = mock_config(format!("{}/chat/completions", server.uri()));
        cfg.seed = Some(77);
        cfg.telemetry_skip_interaction = true;
        match llm_chat(&ActivityOptions::new(), vec![], cfg).await {
            ActivityResult::Ok(Ok(_)) => {}
            other => panic!("seeded request must match the mock and succeed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn llm_chat_surfaces_why_an_empty_reply_stopped() {
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "test-model",
                "choices": [{
                    "finish_reason": "length",
                    "message": {"role": "assistant", "content": "", "reasoning": "hmm"}
                }],
                "usage": {
                    "prompt_tokens": 3,
                    "completion_tokens": 9,
                    "completion_tokens_details": {"reasoning_tokens": 9}
                }
            })))
            .mount(&server)
            .await;

        let cfg = mock_config(format!("{}/chat/completions", server.uri()));
        let resp = match llm_chat(&ActivityOptions::new(), vec![], cfg).await {
            ActivityResult::Ok(Ok(r)) => r,
            other => panic!("expected a served response, got {other:?}"),
        };
        assert_eq!(resp.finish_reason.as_deref(), Some("length"));
        assert_eq!(resp.reasoning_tokens, 9);
        assert_eq!(resp.reasoning.as_deref(), Some("hmm"));
    }

    #[test]
    fn llm_config_without_seed_key_still_deserializes() {
        let mut v = serde_json::to_value(mock_config("http://x".into())).expect("serialize");
        v.as_object_mut().expect("object").remove("seed");
        let cfg: LlmConfig = serde_json::from_value(v).expect("deserialize without seed");
        assert!(cfg.seed.is_none());
    }

    #[tokio::test]
    async fn infer_with_retry_respects_telemetry_skip_interaction_and_emits_single_model_call() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let rec = super::test_telemetry_capture::shared_recorder();

        let fail_server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(503).set_body_string("overloaded"))
            .mount(&fail_server)
            .await;

        let ok_server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "served-model",
                "choices": [{"message": {"role": "assistant", "content": "recovered"}}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5}
            })))
            .mount(&ok_server)
            .await;

        // 1. When `telemetry_skip_interaction = true`, ZERO `ModelCall` events are emitted
        // on both success and terminal exhaustion.
        let skip_trace = "trace-infer-skip-true";
        let mut skip_fail = mock_config(format!("{}/chat/completions", fail_server.uri()));
        skip_fail.telemetry_trace_id = Some(skip_trace.to_string());
        skip_fail.telemetry_skip_interaction = true;
        let mut skip_ok = mock_config(format!("{}/chat/completions", ok_server.uri()));
        skip_ok.telemetry_trace_id = Some(skip_trace.to_string());
        skip_ok.telemetry_skip_interaction = true;

        let res = infer_with_retry(
            &ActivityOptions::new(),
            vec![],
            vec![skip_fail.clone(), skip_ok],
        )
        .await;
        match res {
            ActivityResult::Ok(Ok((_, winning_cfg))) => {
                assert!(winning_cfg.telemetry_skip_interaction);
            }
            other => panic!("expected Ok, got {other:?}"),
        }
        let _ = infer_with_retry(&ActivityOptions::new(), vec![], vec![skip_fail]).await;
        assert!(
            rec.model_calls_for_trace(skip_trace).is_empty(),
            "telemetry_skip_interaction = true must suppress terminal ModelCall events"
        );

        // 2. When `telemetry_skip_interaction = false`, inner candidate failures do not emit
        // duplicate ModelCall events; exactly ONE terminal ModelCall is emitted with retry_attempt = 1.
        let emit_trace = "trace-infer-skip-false-ok";
        let mut c1 = mock_config(format!("{}/chat/completions", fail_server.uri()));
        c1.telemetry_trace_id = Some(emit_trace.to_string());
        c1.telemetry_skip_interaction = false;
        let mut c2 = mock_config(format!("{}/chat/completions", ok_server.uri()));
        c2.telemetry_trace_id = Some(emit_trace.to_string());
        c2.telemetry_skip_interaction = false;

        let res2 = infer_with_retry(&ActivityOptions::new(), vec![], vec![c1, c2]).await;
        match res2 {
            ActivityResult::Ok(Ok((_, winning_cfg))) => {
                assert!(!winning_cfg.telemetry_skip_interaction);
            }
            other => panic!("expected Ok, got {other:?}"),
        }
        let emitted = rec.model_calls_for_trace(emit_trace);
        assert_eq!(emitted.len(), 1, "expected exactly 1 terminal ModelCall");
        assert_eq!(emitted[0].model, "served-model");
        assert_eq!(emitted[0].retry_attempt, 1);
        assert!(emitted[0].error_class.is_none());

        // 3. Terminal exhaustion with `telemetry_skip_interaction = false` emits ONE error ModelCall.
        let err_trace = "trace-infer-skip-false-err";
        let mut e1 = mock_config(format!("{}/chat/completions", fail_server.uri()));
        e1.telemetry_trace_id = Some(err_trace.to_string());
        e1.telemetry_skip_interaction = false;
        let mut e2 = e1.clone();
        e2.model = "second-fail".to_string();

        let err_res = infer_with_retry(&ActivityOptions::new(), vec![], vec![e1, e2]).await;
        assert!(matches!(err_res, ActivityResult::Ok(Err(_))));
        let err_calls = rec.model_calls_for_trace(err_trace);
        assert_eq!(err_calls.len(), 1, "expected 1 terminal failure ModelCall");
        assert_eq!(err_calls[0].retry_attempt, 1);
        assert_eq!(err_calls[0].error_class.as_deref(), Some("server_error"));
    }
}

#[cfg(test)]
pub(super) mod test_telemetry_capture {
    use std::sync::{Arc, Mutex, OnceLock};
    use vox_telemetry::{ModelCallEvent, TelemetryEvent, TelemetryRecorder, set_global_recorder};

    #[derive(Default)]
    pub(crate) struct CapturingRecorder {
        events: Mutex<Vec<TelemetryEvent>>,
    }

    impl CapturingRecorder {
        pub(crate) fn model_calls_for_trace(&self, trace_id: &str) -> Vec<ModelCallEvent> {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .filter_map(|ev| match ev {
                    TelemetryEvent::ModelCall(mc) if mc.trace_id.as_deref() == Some(trace_id) => {
                        Some(mc.clone())
                    }
                    _ => None,
                })
                .collect()
        }
    }

    impl TelemetryRecorder for CapturingRecorder {
        fn record(&self, event: &TelemetryEvent) {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(event.clone());
        }
    }

    pub(crate) fn shared_recorder() -> &'static Arc<CapturingRecorder> {
        static REC: OnceLock<Arc<CapturingRecorder>> = OnceLock::new();
        REC.get_or_init(|| {
            let r = Arc::new(CapturingRecorder::default());
            set_global_recorder(r.clone());
            r
        })
    }
}

#[cfg(test)]
mod offline_guard_tests {
    use super::*;

    #[test]
    fn offline_policy_allows_only_unproxied_loopback() {
        for ok in [
            "http://127.0.0.1:11434/v1/chat/completions",
            "http://localhost:8000/v1",
            "http://[::1]:9000/chat",
        ] {
            assert_eq!(offline_refusal(ok, false), None, "{ok}");
        }
        for bad in [
            "https://openrouter.ai/api/v1/chat/completions",
            "http://198.51.100.7/chat",
            "http://user:pw@127.0.0.1/chat",
            "localhost:11434",
        ] {
            let msg = offline_refusal(bad, false).unwrap_or_default();
            assert!(msg.starts_with(OFFLINE_REFUSED_PREFIX), "{bad}: {msg}");
        }
        assert!(offline_refusal("http://127.0.0.1:1/chat", true).is_some());
    }

    /// Wired path: `llm_chat` (what lowered `@ai` bodies call) refuses a remote
    /// endpoint under `--offline` before any request is issued.
    #[tokio::test]
    #[serial_test::serial]
    #[allow(unsafe_code)]
    async fn llm_chat_refuses_remote_endpoint_when_offline() {
        // SAFETY: serialized; restored below.
        unsafe { std::env::set_var("VOX_POPULI_OFFLINE", "1") };
        let mut cfg = LlmConfig::openrouter("openrouter/auto");
        cfg.base_url = Some("http://198.51.100.7/chat/completions".into());
        cfg.api_key = Some("test-key".into());
        cfg.telemetry_skip_interaction = true;
        let res = llm_chat(&ActivityOptions::new(), vec![], cfg).await;
        unsafe { std::env::remove_var("VOX_POPULI_OFFLINE") };
        match res {
            ActivityResult::Ok(Err(e)) => assert!(e.starts_with(OFFLINE_REFUSED_PREFIX), "{e}"),
            other => panic!("expected offline refusal, got {other:?}"),
        }
    }
}
