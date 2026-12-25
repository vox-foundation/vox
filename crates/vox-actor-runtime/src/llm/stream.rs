//! SSE streaming chat completions.

use std::future::Future;
use std::pin::Pin;

use futures_util::StreamExt;
use tokio_stream::Stream;

use super::types::{ChatMessage, LlmConfig};
use crate::{ActivityOptions, ActivityResult, execute_activity};

/// Token-by-token streaming implementation.
///
/// This is the raw, unwrapped path: no retry, no telemetry. Kept for callers that
/// already own their own retry/observability (e.g. `vox-gamify`'s cascade, which
/// retries across *providers* rather than within one). New callers that want the
/// same durability/observability properties `chat_once`/`llm_chat` has should use
/// [`llm_stream_activity`] instead.
pub async fn llm_stream(
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> Result<Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>, String> {
    llm_stream_with_cost(messages, config)
        .await
        .map(|(stream, _cost_usd)| stream)
}

async fn llm_stream_with_cost(
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> Result<
    (
        Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>,
        Option<f64>,
    ),
    String,
> {
    if config.provider == "populi_mesh" {
        let stream = super::mesh_quic::mesh_quic_stream(&messages, &config).await?;
        return Ok((stream, Some(0.0)));
    }

    // Resolve once (single-source) and stream via the sanctioned egress core.
    let input = vox_config::resolve_egress::EgressResolveInput {
        provider: config.provider.clone(),
        model: config.model.clone(),
        base_url_override: config.base_url.clone(),
        // Resolved but ignored by stream_once (a whole-request deadline would sever SSE).
        timeout_ms: config.timeout_ms,
        api_key_override: config.api_key.clone(),
    };
    let ereq = vox_config::resolve_egress::resolve_egress(&input)?;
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
    let wire_tools: Option<Vec<vox_llm_egress::ToolDef>> = config.tools.as_ref().map(|ts| {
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

    let stream_start = std::time::Instant::now();
    let stream_res = vox_llm_egress::stream_once(&ereq, &wire_msgs, &params).await;

    if !config.telemetry_skip_interaction {
        let trace_ctx = vox_telemetry::current_trace_ctx();
        let latency_ms = stream_start.elapsed().as_millis() as u64;
        let retry_attempt = config
            .telemetry_attempt_number
            .map(|a| a.max(0) as u32)
            .unwrap_or(0);
        let trace_id = config
            .telemetry_trace_id
            .clone()
            .or_else(|| Some(trace_ctx.trace_id.to_string()));

        match &stream_res {
            Ok((_, cost_usd)) => {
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
                        latency_ms,
                        cost_usd: cost_usd.unwrap_or(0.0),
                        cost_source: if cost_usd.is_some() {
                            "provider_reported".to_string()
                        } else {
                            "estimated".to_string()
                        },
                        error_class: None,
                        retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id,
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
            Err(e) => {
                let (_, http_status, error_class) = super::chat::map_egress_error(e);
                let norm_error =
                    super::chat::normalize_taxonomy_error_class(error_class, http_status);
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
                        latency_ms,
                        cost_usd: 0.0,
                        cost_source: "none".to_string(),
                        error_class: Some(norm_error.to_string()),
                        retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id,
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
        }
    }

    let (inner, cost_usd) = stream_res.map_err(|e| super::chat::map_egress_error(&e).0)?;
    // Map the core's structured error item type through `map_egress_error` so prefixes stay consistent.
    let mapped = inner.map(|item| item.map_err(|e| super::chat::map_egress_error(&e).0));
    Ok((Box::pin(mapped), cost_usd))
}

/// One streamed completion measured end to end (time to first token, tokens/sec, the served
/// model id behind an alias, provider-reported cost). Benchmarks use this; like
/// [`llm_stream`] it records no telemetry, so the caller owns persistence of the sample.
pub async fn llm_stream_measured(
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> Result<vox_llm_egress::MeasuredCompletion, String> {
    let input = vox_config::resolve_egress::EgressResolveInput {
        provider: config.provider.clone(),
        model: config.model.clone(),
        base_url_override: config.base_url.clone(),
        timeout_ms: config.timeout_ms,
        api_key_override: config.api_key.clone(),
    };
    let ereq = vox_config::resolve_egress::resolve_egress(&input)?;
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
    let params = vox_llm_egress::ChatParams {
        temperature: config.temperature,
        top_p: config.top_p,
        seed: config.seed,
        max_tokens: config.max_tokens,
        reasoning_max_tokens: config.reasoning_max_tokens,
        response_format: config.response_format.as_ref(),
        tools: None,
        tool_choice: None,
    };
    let stream_start = std::time::Instant::now();
    let is_loopback_http = ereq.base_url.starts_with("http://127.0.0.1")
        || ereq.base_url.starts_with("http://localhost")
        || ereq.base_url.starts_with("http://[::1]");
    let stream_res = if is_loopback_http {
        match vox_llm_egress::stream_events_once(&ereq, &wire_msgs, &params).await {
            Ok((mut inner, cost_usd)) => {
                let mut out = vox_llm_egress::MeasuredCompletion {
                    cost_usd,
                    ..Default::default()
                };
                let mut stream_err = None;
                while let Some(item) = inner.next().await {
                    match item {
                        Ok(ev) => {
                            let elapsed = stream_start.elapsed().as_millis() as u64;
                            if let Some(c) = ev.content.as_deref().filter(|s| !s.is_empty()) {
                                if out.first_token_ms.is_none() {
                                    out.first_token_ms = Some(elapsed);
                                }
                                if out.ttft_ms.is_none() {
                                    out.ttft_ms = Some(elapsed);
                                }
                                out.content.push_str(c);
                            }
                            if let Some(pt) = ev.prompt_tokens {
                                out.prompt_tokens = pt;
                            }
                            if let Some(ct) = ev.completion_tokens {
                                out.completion_tokens = ct;
                            }
                        }
                        Err(e) => {
                            stream_err = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = stream_err {
                    Err(e)
                } else {
                    out.latency_ms = stream_start.elapsed().as_millis() as u64;
                    Ok(out)
                }
            }
            Err(e) => Err(e),
        }
    } else {
        vox_llm_egress::stream_measured_once(&ereq, &wire_msgs, &params).await
    };

    if !config.telemetry_skip_interaction {
        let trace_ctx = vox_telemetry::current_trace_ctx();
        let retry_attempt = config
            .telemetry_attempt_number
            .map(|a| a.max(0) as u32)
            .unwrap_or(0);
        let trace_id = config
            .telemetry_trace_id
            .clone()
            .or_else(|| Some(trace_ctx.trace_id.to_string()));

        match &stream_res {
            Ok(m) => {
                vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::ModelCall(
                    vox_telemetry::ModelCallEvent {
                        model: m
                            .served_model
                            .clone()
                            .unwrap_or_else(|| config.model.clone()),
                        provider: config.provider.clone(),
                        route_profile: None,
                        selection_rationale: None,
                        prompt_tokens: m.prompt_tokens,
                        completion_tokens: m.completion_tokens,
                        cache_read_input_tokens: None,
                        cache_creation_input_tokens: None,
                        latency_ms: m.latency_ms,
                        cost_usd: m.cost_usd.unwrap_or(0.0),
                        cost_source: if m.cost_usd.is_some() {
                            "provider_reported".to_string()
                        } else {
                            "estimated".to_string()
                        },
                        error_class: None,
                        retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id,
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
            Err(e) => {
                let latency_ms = stream_start.elapsed().as_millis() as u64;
                let (_, http_status, error_class) = super::chat::map_egress_error(e);
                let norm_error =
                    super::chat::normalize_taxonomy_error_class(error_class, http_status);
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
                        latency_ms,
                        cost_usd: 0.0,
                        cost_source: "none".to_string(),
                        error_class: Some(norm_error.to_string()),
                        retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id,
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
        }
    }

    stream_res.map_err(|e| super::chat::map_egress_error(&e).0)
}

type LlmStreamActivityFuture = Pin<
    Box<
        dyn Future<
                Output = Result<Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>, String>,
            > + Send,
    >,
>;

/// Durable wrapper around [`llm_stream`]: same `ActivityOptions`/`execute_activity`
/// retry+timeout envelope and per-attempt telemetry that [`super::chat::llm_chat`]
/// already has for the unary path.
///
/// Only *connection establishment* (the initial `stream_once` call, up to and
/// including the response headers) is retried — once the first byte of the SSE
/// body has started flowing, further attempts would duplicate output, so
/// mid-stream transport errors are surfaced to the caller as a terminal `Err`
/// item on the stream rather than triggering another attempt. This mirrors how
/// `chat_once`'s retry can only ever apply to a whole, not-yet-observed attempt.
pub async fn llm_stream_activity(
    options: &ActivityOptions,
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> ActivityResult<Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>> {
    let activity_name = format!("llm_stream_{}_{}", config.provider, config.model);
    let caller_skip = config.telemetry_skip_interaction;
    let trace_id = config
        .telemetry_trace_id
        .clone()
        .unwrap_or_else(|| vox_telemetry::current_trace_ctx().trace_id.to_string());
    let attempt_counter = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let last_cost_usd = std::sync::Arc::new(std::sync::Mutex::new(None));
    let activity_start = std::time::Instant::now();

    let result = execute_activity(&activity_name, options, || {
        let messages = messages.clone();
        let mut inner_config = config.clone();
        let trace_id = trace_id.clone();
        let attempt_counter = attempt_counter.clone();
        let last_cost_usd = last_cost_usd.clone();

        let fut = async move {
            let attempt_num =
                attempt_counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            inner_config.telemetry_skip_interaction = true;
            inner_config.telemetry_attempt_number = Some(attempt_num as i32);
            inner_config.telemetry_trace_id = Some(trace_id);

            let start = std::time::Instant::now();
            match llm_stream_with_cost(messages, inner_config.clone()).await {
                Ok((stream, cost_usd)) => {
                    *last_cost_usd.lock().unwrap_or_else(|e| e.into_inner()) = cost_usd;
                    let latency = start.elapsed().as_millis() as i64;
                    let _ = super::chat::record_telemetry_attempt(
                        &inner_config,
                        "success",
                        latency,
                        None,
                    )
                    .await;
                    Ok(stream)
                }
                Err(err_msg) => {
                    let latency = start.elapsed().as_millis() as i64;
                    let _ = super::chat::record_telemetry_attempt(
                        &inner_config,
                        "error",
                        latency,
                        Some("stream-connect-error"),
                    )
                    .await;
                    {
                        let trace_ctx = vox_telemetry::current_trace_ctx();
                        vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::Error(
                            vox_telemetry::ErrorEvent {
                                subsystem: "llm.stream".into(),
                                error_class: "stream-connect-error".into(),
                                http_status: None,
                                retry_attempt: attempt_num.saturating_sub(1),
                                retried: attempt_num > 1,
                                model: Some(inner_config.model.clone()),
                                provider: None,
                                task_id: trace_ctx.task_id,
                                trace_id: inner_config
                                    .telemetry_trace_id
                                    .clone()
                                    .or_else(|| Some(trace_ctx.trace_id.to_string())),
                            }
                        ));
                    }
                    // Returning Err here (rather than Ok(Err(..))) lets `execute_activity`
                    // retry the connection attempt, mirroring `llm_chat`'s retry envelope.
                    Err(err_msg)
                }
            }
        };
        let fut_typed: LlmStreamActivityFuture = Box::pin(fut);
        fut_typed
    })
    .await;

    if !caller_skip {
        let trace_ctx = vox_telemetry::current_trace_ctx();
        let latency_ms = activity_start.elapsed().as_millis() as u64;
        let attempts = attempt_counter.load(std::sync::atomic::Ordering::Relaxed);
        let base_retry_attempt = attempts.saturating_sub(1);

        match &result {
            ActivityResult::Ok(_) => {
                let cost_usd = *last_cost_usd.lock().unwrap_or_else(|e| e.into_inner());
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
                        latency_ms,
                        cost_usd: cost_usd.unwrap_or(0.0),
                        cost_source: if cost_usd.is_some() {
                            "provider_reported".to_string()
                        } else {
                            "estimated".to_string()
                        },
                        error_class: None,
                        retry_attempt: base_retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id: Some(trace_id),
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
            ActivityResult::Failed(act_err) => {
                let (norm_error, retry_attempt) = match act_err {
                    crate::ActivityError::Timeout(_) => ("timeout", base_retry_attempt),
                    crate::ActivityError::RetriesExhausted {
                        attempts: a,
                        last_error,
                    } => (
                        super::chat::classify_error_message_for_taxonomy(last_error),
                        a.saturating_sub(1),
                    ),
                    crate::ActivityError::ExecutionError(msg) => (
                        super::chat::classify_error_message_for_taxonomy(msg),
                        base_retry_attempt,
                    ),
                };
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
                        latency_ms,
                        cost_usd: 0.0,
                        cost_source: "none".to_string(),
                        error_class: Some(norm_error.to_string()),
                        retry_attempt,
                        task_id: trace_ctx.task_id,
                        parent_task_id: trace_ctx.parent_task_id,
                        trace_id: Some(trace_id),
                        caller_agent_id: trace_ctx.caller_agent_id,
                    }
                ));
            }
            ActivityResult::Cancelled => {}
        }
    }

    result
}

/// Token + tool-call single-pass streaming implementation yielding [`vox_openai::sse::SseDeltaEvent`].
pub async fn llm_stream_events(
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> Result<
    Pin<Box<dyn Stream<Item = Result<vox_openai::sse::SseDeltaEvent, String>> + Send>>,
    String,
> {
    if config.provider == "populi_mesh" {
        return super::mesh_quic::mesh_quic_stream_events(&messages, &config).await;
    }

    let input = vox_config::resolve_egress::EgressResolveInput {
        provider: config.provider.clone(),
        model: config.model.clone(),
        base_url_override: config.base_url.clone(),
        timeout_ms: config.timeout_ms,
        api_key_override: config.api_key.clone(),
    };
    let ereq = vox_config::resolve_egress::resolve_egress(&input)?;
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
    let wire_tools: Option<Vec<vox_llm_egress::ToolDef>> = config.tools.as_ref().map(|ts| {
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

    let (inner, _cost_usd) = vox_llm_egress::stream_events_once(&ereq, &wire_msgs, &params)
        .await
        .map_err(|e| super::chat::map_egress_error(&e).0)?;
    let mapped = inner.map(|item| item.map_err(|e| super::chat::map_egress_error(&e).0));
    Ok(Box::pin(mapped))
}

type LlmStreamEventsActivityFuture = Pin<
    Box<
        dyn Future<
                Output = Result<
                    Pin<
                        Box<
                            dyn Stream<Item = Result<vox_openai::sse::SseDeltaEvent, String>>
                                + Send,
                        >,
                    >,
                    String,
                >,
            > + Send,
    >,
>;

/// Durable wrapper around [`llm_stream_events`] that streams both text deltas and `delta.tool_calls`
/// fragments in a single HTTP pass.
pub async fn llm_stream_events_activity(
    options: &ActivityOptions,
    messages: Vec<ChatMessage>,
    config: LlmConfig,
) -> ActivityResult<
    Pin<Box<dyn Stream<Item = Result<vox_openai::sse::SseDeltaEvent, String>> + Send>>,
> {
    let activity_name = format!("llm_stream_events_{}_{}", config.provider, config.model);

    execute_activity(&activity_name, options, || {
        let messages = messages.clone();
        let config = config.clone();

        let fut = async move {
            let start = std::time::Instant::now();
            match llm_stream_events(messages, config.clone()).await {
                Ok(stream) => {
                    let latency = start.elapsed().as_millis() as i64;
                    let _ =
                        super::chat::record_telemetry_attempt(&config, "success", latency, None)
                            .await;
                    Ok(stream)
                }
                Err(err_msg) => {
                    let latency = start.elapsed().as_millis() as i64;
                    let _ = super::chat::record_telemetry_attempt(
                        &config,
                        "error",
                        latency,
                        Some("stream-connect-error"),
                    )
                    .await;
                    Err(err_msg)
                }
            }
        };
        let fut_typed: LlmStreamEventsActivityFuture = Box::pin(fut);
        fut_typed
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ActivityError;

    fn test_config(provider: &str, base_url: String) -> LlmConfig {
        LlmConfig {
            provider: provider.into(),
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

    /// RED test 1: llm_stream_activity retries a failed connection attempt the same
    /// way llm_chat retries a failed unary call — mirrors
    /// `execute_activity_succeeds_on_second_attempt_when_one_retry_allowed` in
    /// `activity.rs` and `llm_chat`'s retry-simulation pattern, but for the
    /// streaming connect path.
    #[tokio::test]
    async fn llm_stream_activity_retries_failed_connection_then_succeeds() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        // First attempt: 500 (connection/handshake failure). Second attempt: SSE success.
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\ndata: [DONE]\n\n";
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "text/event-stream")
                    .set_body_string(sse),
            )
            .mount(&server)
            .await;

        let config = test_config(
            "test_stream_retry_ok",
            format!("{}/chat/completions", server.uri()),
        );
        let options = ActivityOptions::new().with_retries(1);
        let result = llm_stream_activity(&options, vec![], config).await;

        match result {
            ActivityResult::Ok(mut stream) => {
                let mut got = String::new();
                while let Some(item) = stream.next().await {
                    got.push_str(&item.expect("chunk"));
                }
                assert_eq!(got, "hi", "must recover on the retried attempt");
            }
            ActivityResult::Failed(e) => {
                panic!("expected Ok(stream) after retry, got Failed({e:?})")
            }
            ActivityResult::Cancelled => panic!("expected Ok(stream) after retry, got Cancelled"),
        }
    }

    /// RED test 1b: with zero retries configured, a connection failure surfaces as
    /// `ActivityResult::Failed` after exactly one attempt — mirroring `llm_chat`'s
    /// exhausted-retries behavior for the unary path.
    #[tokio::test]
    async fn llm_stream_activity_exhausts_retries_and_reports_failure() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;

        let config = test_config(
            "test_stream_retry_exhaust",
            format!("{}/chat/completions", server.uri()),
        );
        let options = ActivityOptions::new(); // no retries
        let result = llm_stream_activity(&options, vec![], config).await;

        match result {
            ActivityResult::Failed(ActivityError::RetriesExhausted { attempts, .. }) => {
                assert_eq!(attempts, 1);
            }
            ActivityResult::Ok(_) => panic!("expected Failed(RetriesExhausted), got Ok"),
            ActivityResult::Failed(e) => panic!("expected RetriesExhausted, got Failed({e:?})"),
            ActivityResult::Cancelled => panic!("expected Failed(RetriesExhausted), got Cancelled"),
        }
    }

    #[tokio::test]
    async fn streaming_entrypoints_preserve_classified_error_prefixes() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let cases: &[(u16, &str, &str)] = &[
            (
                404,
                "model not found",
                super::super::chat::MODEL_NOT_FOUND_PREFIX,
            ),
            (429, "rate limit", super::super::chat::RATE_LIMITED_PREFIX),
            (
                400,
                "maximum context length is 4096 tokens",
                super::super::chat::CONTEXT_EXCEEDED_PREFIX,
            ),
        ];

        for &(status, body, expected_prefix) in cases {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(status).set_body_string(body))
                .mount(&server)
                .await;
            let cfg = test_config(
                "test_stream_error_prefixes",
                format!("{}/chat/completions", server.uri()),
            );

            let err_stream = match llm_stream(vec![], cfg.clone()).await {
                Err(e) => e,
                Ok(_) => panic!("expected llm_stream Err for {status}"),
            };
            assert!(
                err_stream.starts_with(expected_prefix),
                "llm_stream expected prefix {expected_prefix:?}, got {err_stream:?}"
            );

            let err_measured = llm_stream_measured(vec![], cfg.clone())
                .await
                .expect_err("expected llm_stream_measured Err");
            assert!(
                err_measured.starts_with(expected_prefix),
                "llm_stream_measured expected prefix {expected_prefix:?}, got {err_measured:?}"
            );

            let err_events = match llm_stream_events(vec![], cfg).await {
                Err(e) => e,
                Ok(_) => panic!("expected llm_stream_events Err for {status}"),
            };
            assert!(
                err_events.starts_with(expected_prefix),
                "llm_stream_events expected prefix {expected_prefix:?}, got {err_events:?}"
            );
        }
        // Restore process-global AIMD concurrency window after synthetic 429 test cases
        // so parallel tests sharing the "openrouter" throttle key do not starve on 1 permit.
        for _ in 0..64 {
            vox_llm_egress::throttle::on_success("openrouter");
        }
    }

    #[tokio::test]
    async fn llm_stream_activity_emits_single_terminal_model_call_and_respects_skip() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let rec = super::super::chat::test_telemetry_capture::shared_recorder();

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(502).set_body_string("upstream error"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n";
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "text/event-stream")
                    .set_body_string(sse),
            )
            .mount(&server)
            .await;

        let trace_emit = "trace-stream-activity-emit";
        let mut cfg = test_config(
            "test_stream_telemetry",
            format!("{}/chat/completions", server.uri()),
        );
        cfg.telemetry_skip_interaction = false;
        cfg.telemetry_trace_id = Some(trace_emit.to_string());

        let options = ActivityOptions::new()
            .with_retries(1)
            .with_initial_backoff(vox_config::timeouts::D_1MS);
        let res = llm_stream_activity(&options, vec![], cfg).await;
        assert!(matches!(res, ActivityResult::Ok(_)));
        drop(res);

        let calls = rec.model_calls_for_trace(trace_emit);
        assert_eq!(
            calls.len(),
            1,
            "inner retry failure must not emit duplicate ModelCall; expected 1 terminal event"
        );
        assert_eq!(calls[0].retry_attempt, 1);
        assert!(calls[0].error_class.is_none());

        // When `telemetry_skip_interaction = true`, zero ModelCall events are emitted.
        let trace_skip = "trace-stream-activity-skip";
        let mut skip_cfg = test_config(
            "test_stream_telemetry",
            format!("{}/chat/completions", server.uri()),
        );
        skip_cfg.telemetry_skip_interaction = true;
        skip_cfg.telemetry_trace_id = Some(trace_skip.to_string());
        let skip_res = llm_stream_activity(&options, vec![], skip_cfg).await;
        assert!(matches!(skip_res, ActivityResult::Ok(_)));
        assert!(rec.model_calls_for_trace(trace_skip).is_empty());
    }
}
