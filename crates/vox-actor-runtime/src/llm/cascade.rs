//! Research-oriented LLM cascade helpers.

use crate::model_resolution::{RouteResolutionInput, chat_route_to_llm_config};
use crate::{ActivityOptions, ActivityResult};

use super::{LlmChatMessage, LlmConfig, LlmResponse, infer_with_retry};
use vox_config::{CloudFallbackPolicy, InferencePrivacyMode};
use vox_telemetry::{AiFixtureEvent, PromptDispatchTelemetryEvent, TelemetryEvent};

/// A recorded failover hop between candidate models.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FallbackHop {
    pub from_model: String,
    pub from_tier: String,
    pub to_model: String,
    pub to_tier: String,
    pub reason: String,
    pub http_status: Option<u16>,
    pub elapsed_ms: u64,
}

/// The result of executing a candidate cascade with pre-first-token failover.
#[derive(Debug, Clone)]
pub struct CascadeExecutionOutcome<T> {
    pub response: Option<T>,
    pub final_config: LlmConfig,
    pub fallback_hops: Vec<FallbackHop>,
    pub cloud_consent_required: Option<String>,
}

/// Helper to classify the tier of a model candidate.
#[must_use]
pub fn candidate_tier(cfg: &LlmConfig) -> &'static str {
    match cfg.provider.as_str() {
        "populi_mesh" => "mesh",
        "ollama" | "voxlocal" | "populi_local" | "omlx" | "omlx_local" => "local",
        _ => "cloud",
    }
}

/// Helper to check if a candidate model is free (e.g. cost_per_1k == 0 or openrouter :free).
#[must_use]
pub fn is_candidate_free(cfg: &LlmConfig) -> bool {
    if let Some(cost) = cfg.cost_per_1k {
        if cost <= 0.0 {
            return true;
        }
    }
    if cfg.provider == "populi_mesh" || candidate_tier(cfg) == "local" {
        return true;
    }
    if cfg.model.ends_with(":free") || cfg.model.contains("/free") {
        return true;
    }
    false
}

fn parse_http_status_from_err(err: &str) -> Option<u16> {
    if err.starts_with(super::chat::RATE_LIMITED_PREFIX) {
        return Some(429);
    }
    if err.starts_with(super::chat::MODEL_NOT_FOUND_PREFIX) {
        return Some(404);
    }
    if let Some(after) = err.strip_prefix("LLM API returned error (") {
        if let Some((code_str, _)) = after.split_once(')') {
            if let Ok(code) = code_str.parse::<u16>() {
                return Some(code);
            }
        }
    }
    None
}

/// Executes an ordered list of candidate models with pre-first-token failover.
///
/// Enforces:
/// 1. `InferencePrivacyMode`:
///    - `LocalOnly`: strips any candidate where `candidate_tier != "local"`.
///    - `MeshOnly`: strips any candidate where `candidate_tier == "cloud"`.
///    - `Any`: allows all candidates.
/// 2. `CloudFallbackPolicy`:
///    - `Never`: refuses transitions from local/mesh to cloud candidates.
///    - `FreeCloudFirst`: reorders fallback cloud candidates so free cloud models precede metered cloud models.
///    - `AskBeforeCloud`: if the transition is to a cloud or metered model and `cloud_consent_granted == false`,
///      stops immediately and returns `CascadeExecutionOutcome` with `cloud_consent_required = Some(model)`.
///    - `Auto`: cascades directly in score order.
/// 3. Pre-first-token guarantee:
///    - Cascade failover triggers ONLY while `ttft_ms.is_none()` (no partial tokens emitted).
///    - If an error occurs after `ttft_ms.is_some()`, failover is halted and the error is returned directly.
pub async fn execute_pre_first_token_cascade<F, Fut, T>(
    candidates: &[LlmConfig],
    privacy_mode: InferencePrivacyMode,
    cloud_fallback_policy: CloudFallbackPolicy,
    cloud_consent_granted: bool,
    mut dispatch_fn: F,
) -> Result<CascadeExecutionOutcome<T>, String>
where
    F: FnMut(LlmConfig) -> Fut,
    Fut: std::future::Future<Output = Result<(T, Option<u64>), (String, Option<u64>)>>,
{
    // Filter candidates by privacy mode
    let mut filtered_candidates: Vec<LlmConfig> = candidates
        .iter()
        .filter(|c| {
            let tier = candidate_tier(c);
            match privacy_mode {
                InferencePrivacyMode::LocalOnly => tier == "local",
                InferencePrivacyMode::MeshOnly => tier == "local" || tier == "mesh",
                InferencePrivacyMode::Any => true,
            }
        })
        .cloned()
        .collect();

    if filtered_candidates.is_empty() {
        return Err(format!(
            "No LLM candidates eligible under privacy mode '{privacy_mode:?}'"
        ));
    }

    // Apply CloudFallbackPolicy reordering: FreeCloudFirst reorders cloud candidates
    if cloud_fallback_policy == CloudFallbackPolicy::FreeCloudFirst && filtered_candidates.len() > 1
    {
        let first = filtered_candidates.remove(0);
        let mut non_cloud = Vec::new();
        let mut free_cloud = Vec::new();
        let mut paid_cloud = Vec::new();

        for c in filtered_candidates {
            if candidate_tier(&c) == "cloud" {
                if is_candidate_free(&c) {
                    free_cloud.push(c);
                } else {
                    paid_cloud.push(c);
                }
            } else {
                non_cloud.push(c);
            }
        }
        let mut reordered = vec![first];
        reordered.extend(non_cloud);
        reordered.extend(free_cloud);
        reordered.extend(paid_cloud);
        filtered_candidates = reordered;
    }

    let mut fallback_hops = Vec::new();
    let mut prev_failure: Option<(LlmConfig, String, Option<u16>, u64)> = None;
    let mut last_error = "no candidates executed".to_string();

    for candidate in filtered_candidates {
        let target_tier = candidate_tier(&candidate);

        // Check fallback policy and record hop on transition from a prior failed candidate
        if let Some((ref prev, ref reason, http_status, elapsed_ms)) = prev_failure {
            let prev_tier = candidate_tier(prev);
            if (prev_tier == "local" || prev_tier == "mesh") && target_tier == "cloud" {
                if cloud_fallback_policy == CloudFallbackPolicy::Never {
                    return Err(format!(
                        "Cloud fallback refused by policy 'Never' (transition from {}/{} to {}/{})",
                        prev_tier, prev.model, target_tier, candidate.model
                    ));
                }
            }
            fallback_hops.push(FallbackHop {
                from_model: prev.model.clone(),
                from_tier: prev_tier.to_string(),
                to_model: candidate.model.clone(),
                to_tier: target_tier.to_string(),
                reason: reason.clone(),
                http_status,
                elapsed_ms,
            });
            if (prev_tier == "local" || prev_tier == "mesh")
                && target_tier == "cloud"
                && cloud_fallback_policy == CloudFallbackPolicy::AskBeforeCloud
                && !cloud_consent_granted
            {
                return Ok(CascadeExecutionOutcome {
                    response: None,
                    final_config: candidate.clone(),
                    fallback_hops,
                    cloud_consent_required: Some(candidate.model.clone()),
                });
            }
        }

        let start = std::time::Instant::now();
        match dispatch_fn(candidate.clone()).await {
            Ok((resp, _ttft_ms)) => {
                return Ok(CascadeExecutionOutcome {
                    response: Some(resp),
                    final_config: candidate,
                    fallback_hops,
                    cloud_consent_required: None,
                });
            }
            Err((err, ttft_ms)) => {
                // If tokens have already begun streaming to caller (ttft_ms.is_some()),
                // we CANNOT fail over cleanly without duplicate/corrupted stream output.
                if ttft_ms.is_some() {
                    return Err(format!(
                        "Mid-stream failure after first token emitted on {}: {err}",
                        candidate.model
                    ));
                }

                let elapsed_ms = start.elapsed().as_millis() as u64;
                let http_status = parse_http_status_from_err(&err);

                prev_failure = Some((candidate, err.clone(), http_status, elapsed_ms));
                last_error = err;
            }
        }
    }

    Err(format!(
        "Pre-first-token cascade failed across all candidates: {last_error}"
    ))
}

/// Research pipeline stage requesting an LLM call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResearchStage {
    Planner,
    ClaimExtraction,
    Verification,
    Synthesis,
    Judge,
    SelfVerification,
}

impl ResearchStage {
    /// The model role whose pin governs this stage (Task 13). Claim extraction
    /// and self-verification belong to verification.
    #[must_use]
    pub const fn model_role(self) -> vox_config::inference::ModelRole {
        use vox_config::inference::ModelRole;
        match self {
            Self::Planner => ModelRole::Planner,
            Self::Synthesis => ModelRole::Synthesis,
            Self::Judge => ModelRole::Judge,
            Self::ClaimExtraction | Self::Verification | Self::SelfVerification => {
                ModelRole::Verifier
            }
        }
    }
}

/// One successful research-stage LLM call: the id that was requested (the
/// candidate's `model` — a pin, possibly a `~vendor/…-latest` alias) and the
/// concrete id the provider reported answering (`LlmResponse::model`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResearchModelUse {
    pub stage: ResearchStage,
    pub requested: String,
    pub resolved: String,
}

tokio::task_local! {
    static RESEARCH_MODEL_USES: std::cell::RefCell<Vec<ResearchModelUse>>;
}

/// Run `f`, collecting every successful research-stage call made on this task
/// ([`chat_with_cascade`] / [`chat_with_cascade_parsed`] with a stage). Calls
/// made outside such a scope are simply not recorded.
pub async fn record_research_model_uses<F: std::future::Future>(
    f: F,
) -> (F::Output, Vec<ResearchModelUse>) {
    RESEARCH_MODEL_USES
        .scope(std::cell::RefCell::new(Vec::new()), async move {
            let out = f.await;
            let uses = RESEARCH_MODEL_USES.with(|u| u.take());
            (out, uses)
        })
        .await
}

fn note_research_model_use(stage: Option<ResearchStage>, cfg: &LlmConfig, resp: &LlmResponse) {
    if let Some(stage) = stage {
        let _ = RESEARCH_MODEL_USES.try_with(|u| {
            u.borrow_mut().push(ResearchModelUse {
                stage,
                requested: cfg.model.clone(),
                resolved: resp.model.clone(),
            });
        });
    }
}

fn research_stage_label(stage: Option<ResearchStage>) -> String {
    stage
        .map(|s| format!("{s:?}"))
        .unwrap_or_else(|| "unspecified".to_string())
}

/// Returns `true` when an LLM response produced no visible text because its completion
/// budget was exhausted inside reasoning tokens.
#[must_use]
pub fn is_empty_reasoning_exhausted_response(response: &LlmResponse) -> bool {
    response.content.trim().is_empty()
        && (response.finish_reason.as_deref() == Some("length") || response.reasoning_tokens > 0)
}

/// Run chat completion over an explicit candidate cascade.
///
/// When `research_stage` is `Some`, emits [`TelemetryEvent::AiFixture`] prompt-dispatch telemetry.
pub async fn chat_with_cascade(
    opts: &ActivityOptions,
    messages: Vec<LlmChatMessage>,
    candidates: Vec<LlmConfig>,
    research_stage: Option<ResearchStage>,
) -> Result<LlmResponse, String> {
    if candidates.is_empty() {
        let stage_lbl = research_stage_label(research_stage);
        vox_telemetry::record_event!(&TelemetryEvent::AiFixture(AiFixtureEvent::PromptDispatch(
            PromptDispatchTelemetryEvent {
                stage: stage_lbl,
                outcome: "error".into(),
                error: Some("no LLM candidates available for research cascade".into()),
                redact_count: 0,
            }
        )));
        return Err("no LLM candidates available for research cascade".to_string());
    }

    let stage_lbl = research_stage_label(research_stage);
    let mut last_error = "No LLM candidates provided".to_string();

    for candidate in candidates {
        match infer_with_retry(opts, messages.clone(), vec![candidate.clone()]).await {
            ActivityResult::Ok(Ok((response, cfg))) => {
                if is_empty_reasoning_exhausted_response(&response) {
                    tracing::warn!(
                        candidate_model = %candidate.model,
                        finish_reason = ?response.finish_reason,
                        reasoning_tokens = response.reasoning_tokens,
                        "candidate exhausted token budget in reasoning with empty visible content; trying next candidate"
                    );
                    last_error = format!(
                        "Candidate {} exhausted token budget in reasoning with empty visible content",
                        candidate.model
                    );
                    continue;
                }
                vox_telemetry::record_event!(&TelemetryEvent::AiFixture(
                    AiFixtureEvent::PromptDispatch(PromptDispatchTelemetryEvent {
                        stage: stage_lbl,
                        outcome: "ok".into(),
                        error: None,
                        redact_count: 0,
                    })
                ));
                note_research_model_use(research_stage, &cfg, &response);
                return Ok(response);
            }
            ActivityResult::Ok(Err(e)) => {
                last_error = e;
            }
            ActivityResult::Failed(e) => {
                last_error = format!("research cascade activity failed: {e:?}");
            }
            ActivityResult::Cancelled => {
                vox_telemetry::record_event!(&TelemetryEvent::AiFixture(
                    AiFixtureEvent::PromptDispatch(PromptDispatchTelemetryEvent {
                        stage: stage_lbl,
                        outcome: "cancelled".into(),
                        error: Some("research cascade cancelled".into()),
                        redact_count: 0,
                    })
                ));
                return Err("research cascade cancelled".to_string());
            }
        }
    }

    vox_telemetry::record_event!(&TelemetryEvent::AiFixture(AiFixtureEvent::PromptDispatch(
        PromptDispatchTelemetryEvent {
            stage: stage_lbl,
            outcome: "error".into(),
            error: Some(last_error.clone()),
            redact_count: 0,
        }
    )));
    Err(last_error)
}

/// Run chat completion over an explicit candidate cascade with schema parsing and fallback.
///
/// Iterates through `candidates`, executing each candidate in order with `infer_with_retry`.
/// If a candidate succeeds and `parser` successfully parses the content, returns `Ok((parsed, response))`.
/// If `parser` fails or the candidate execution fails, logs a warning/debug and falls back to the next candidate in the cascade.
pub async fn chat_with_cascade_parsed<T, F>(
    opts: &ActivityOptions,
    messages: Vec<LlmChatMessage>,
    candidates: Vec<LlmConfig>,
    research_stage: Option<ResearchStage>,
    parser: F,
) -> Result<(T, LlmResponse), String>
where
    F: Fn(&str) -> Result<T, String>,
{
    if candidates.is_empty() {
        let stage_lbl = research_stage_label(research_stage);
        vox_telemetry::record_event!(&TelemetryEvent::AiFixture(AiFixtureEvent::PromptDispatch(
            PromptDispatchTelemetryEvent {
                stage: stage_lbl,
                outcome: "error".into(),
                error: Some("no LLM candidates available for research cascade".into()),
                redact_count: 0,
            }
        )));
        return Err("no LLM candidates available for research cascade".to_string());
    }

    let mut last_err = String::from("no candidates succeeded");
    for candidate in candidates {
        let res = infer_with_retry(opts, messages.clone(), vec![candidate.clone()]).await;
        match res {
            ActivityResult::Ok(Ok((response, cfg))) => match parser(&response.content) {
                Ok(parsed) => {
                    note_research_model_use(research_stage, &cfg, &response);
                    let stage_lbl = research_stage_label(research_stage);
                    vox_telemetry::record_event!(&TelemetryEvent::AiFixture(
                        AiFixtureEvent::PromptDispatch(PromptDispatchTelemetryEvent {
                            stage: stage_lbl,
                            outcome: "ok".into(),
                            error: None,
                            redact_count: 0,
                        })
                    ));
                    return Ok((parsed, response));
                }
                Err(parse_err) => {
                    tracing::warn!(
                        candidate_model = %candidate.model,
                        error = %parse_err,
                        "cascade candidate response failed to parse; trying next candidate"
                    );
                    last_err = format!("parse error on model {}: {}", candidate.model, parse_err);
                }
            },
            ActivityResult::Ok(Err(e)) => {
                tracing::debug!(
                    candidate_model = %candidate.model,
                    error = %e,
                    "cascade candidate inference error; trying next candidate"
                );
                last_err = e;
            }
            ActivityResult::Failed(e) => {
                tracing::debug!(
                    candidate_model = %candidate.model,
                    error = ?e,
                    "cascade candidate activity failed; trying next candidate"
                );
                last_err = format!("activity failed: {e:?}");
            }
            ActivityResult::Cancelled => {
                let stage_lbl = research_stage_label(research_stage);
                vox_telemetry::record_event!(&TelemetryEvent::AiFixture(
                    AiFixtureEvent::PromptDispatch(PromptDispatchTelemetryEvent {
                        stage: stage_lbl,
                        outcome: "cancelled".into(),
                        error: Some("research cascade cancelled".into()),
                        redact_count: 0,
                    })
                ));
                return Err("research cascade cancelled".to_string());
            }
        }
    }

    let stage_lbl = research_stage_label(research_stage);
    vox_telemetry::record_event!(&TelemetryEvent::AiFixture(AiFixtureEvent::PromptDispatch(
        PromptDispatchTelemetryEvent {
            stage: stage_lbl,
            outcome: "error".into(),
            error: Some(last_err.clone()),
            redact_count: 0,
        }
    )));
    Err(format!(
        "all cascade candidates failed or failed to parse: {last_err}"
    ))
}

/// Ordered, dispatchable OpenRouter model ids for a research call.
///
/// Concrete `:free` slugs (plus the self-healing `openrouter/free` tail) from
/// [`vox_config::OPENROUTER_FREE_FALLBACK_MODELS`] are ALWAYS appended as a zero-cost
/// fallback floor so research degrades to free instead of failing. `prefer_free` moves
/// the free floor ahead of the caller-configured model; a configured model that is
/// already in the free floor is not duplicated.
#[must_use]
fn research_openrouter_model_ids(configured: &str, prefer_free: bool) -> Vec<String> {
    let free: Vec<String> = vox_config::OPENROUTER_FREE_FALLBACK_MODELS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let configured_is_free = free.iter().any(|f| f == configured);

    let mut ordered = Vec::with_capacity(free.len() + 1);
    if prefer_free {
        ordered.extend(free.iter().cloned());
        if !configured_is_free {
            ordered.push(configured.to_string());
        }
    } else {
        if !configured_is_free {
            ordered.push(configured.to_string());
        }
        ordered.extend(free.iter().cloned());
    }
    ordered
}

fn openrouter_fallback_for_stage(stage: ResearchStage) -> &'static str {
    match stage {
        ResearchStage::Planner | ResearchStage::Synthesis => vox_config::RESEARCH_FLASH_FALLBACK,
        ResearchStage::ClaimExtraction
        | ResearchStage::Verification
        | ResearchStage::SelfVerification => vox_config::NLI_FALLBACK,
        ResearchStage::Judge => vox_config::REVIEW_PREMIUM_FALLBACK,
    }
}

fn is_local_only_model_slug(model: &str) -> bool {
    let trimmed = model.trim();
    trimmed.is_empty()
        || trimmed == "default-model"
        || trimmed.starts_with("mens/")
        || trimmed.starts_with("voxlocal/")
        || !trimmed.contains('/')
}

/// Build the default research cascade: local Mens/Ollama first, then OpenRouter.
#[must_use]
pub fn cascade_for_research_stage(
    stage: ResearchStage,
    input: &RouteResolutionInput,
) -> Vec<LlmConfig> {
    // Per-role pin (Task 13): the stage's role key, then VOX_MODEL_FORCE_RESEARCH,
    // then VOX_MODEL_FORCE.
    if let Some(forced) = vox_config::inference::forced_model_for(stage.model_role()) {
        return pinned_research_candidates(stage, &forced);
    }

    let mut candidates = Vec::new();

    if vox_config::inference::inference_profile_allows_local_ollama_http() {
        let base = vox_config::inference::local_ollama_populi_base_url();
        let mut local = chat_route_to_llm_config(
            &vox_orchestrator_types::ChatProviderRouteKind::PopuliLocal {
                base_url: base,
                model: input.mens_chat_model.clone(),
            },
        );
        apply_stage_defaults(stage, &mut local);
        candidates.push(local);
    }

    if vox_config::inference::openrouter_api_key().is_some() {
        let prefer_free = vox_config::inference::research_prefer_free_tier();
        let effective_openrouter_model = if is_local_only_model_slug(&input.openrouter_model) {
            openrouter_fallback_for_stage(stage)
        } else {
            input.openrouter_model.as_str()
        };
        for model_id in research_openrouter_model_ids(effective_openrouter_model, prefer_free) {
            let mut openrouter = LlmConfig::openrouter(model_id);
            apply_stage_defaults(stage, &mut openrouter);
            candidates.push(openrouter);
        }
    }

    candidates
}

/// Exactly one OpenRouter candidate for a pinned model: no local lane, no free floor.
#[must_use]
pub fn pinned_research_candidates(stage: ResearchStage, model: &str) -> Vec<LlmConfig> {
    let mut c = LlmConfig::openrouter(model.to_string());
    apply_stage_defaults(stage, &mut c);
    vec![c]
}

/// Add a manual OpenAI-compatible candidate before the default cascade.
#[must_use]
pub fn cascade_with_optional_manual(
    stage: ResearchStage,
    input: &RouteResolutionInput,
    endpoint: Option<&str>,
    api_key: Option<&str>,
    model: Option<&str>,
) -> Vec<LlmConfig> {
    let mut candidates = Vec::new();
    if let (Some(endpoint), Some(model)) = (endpoint, model) {
        let mut manual = LlmConfig {
            provider: "openai_compatible".to_string(),
            model: model.to_string(),
            cost_per_1k: None,
            base_url: Some(format!(
                "{}/v1/chat/completions",
                endpoint.trim_end_matches('/')
            )),
            api_key: api_key.map(str::to_string),
            temperature: None,
            top_p: None,
            max_tokens: None,
            reasoning_max_tokens: None,
            response_format: None,
            tools: None,
            tool_choice: None,
            timeout_ms: Some(30_000),
            telemetry_session_id: None,
            telemetry_user_id: None,
            telemetry_task_category: Some("research".to_string()),
            telemetry_strength_tag: Some(format!("{stage:?}").to_ascii_lowercase()),
            telemetry_trace_id: None,
            telemetry_attempt_number: None,
            telemetry_skip_interaction: false,
            seed: None,
        };
        apply_stage_defaults(stage, &mut manual);
        candidates.push(manual);
    }
    candidates.extend(cascade_for_research_stage(stage, input));
    candidates
}

fn apply_stage_defaults(stage: ResearchStage, cfg: &mut LlmConfig) {
    cfg.telemetry_task_category = Some("research".to_string());
    cfg.telemetry_strength_tag = Some(format!("{stage:?}").to_ascii_lowercase());
    cfg.temperature = Some(match stage {
        ResearchStage::Planner => 0.2,
        ResearchStage::ClaimExtraction | ResearchStage::Judge => 0.0,
        // Nonzero so SelfCheckGPT-style resampling (see
        // `verify_claims_with_config` in vox-research-shim) produces
        // genuine variation across samples instead of near-identical
        // deterministic output.
        ResearchStage::Verification => 0.3,
        ResearchStage::Synthesis => 0.2,
        ResearchStage::SelfVerification => 0.0,
    });
    // Synthesis max_tokens is NOT set here — controlled by ResearchConfig::synthesis_max_tokens.
    if stage != ResearchStage::Synthesis {
        cfg.max_tokens = Some(match stage {
            ResearchStage::Planner => 700,
            ResearchStage::ClaimExtraction => 900,
            ResearchStage::Verification => 500,
            // D8 (Task 8 fix round 2): kept in sync with
            // `ResearchConfig::judge_max_tokens` in vox-research-shim — 400 was
            // too tight for the judge's own JSON schema (3 free-text
            // `*_reasoning` fields plus 4 integer scores), live-probed truncating
            // every time against google/gemini-3.8-flash.
            ResearchStage::Judge => 4000,
            ResearchStage::SelfVerification => 700,
            ResearchStage::Synthesis => unreachable!("guarded by outer if"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[serial_test::serial(model_pin_env)]
    fn cascade_includes_local_candidate_when_profile_allows_it() {
        let candidates =
            cascade_for_research_stage(ResearchStage::Planner, &RouteResolutionInput::default());

        assert!(
            candidates
                .iter()
                .any(|candidate| candidate.provider == "ollama")
        );
    }

    #[test]
    fn pinned_research_candidates_is_exactly_the_pin() {
        let c = pinned_research_candidates(ResearchStage::Synthesis, "google/gemini-3.8-flash");
        assert_eq!(
            c.len(),
            1,
            "a pin must not append free-floor or local candidates"
        );
        assert_eq!(c[0].model, "google/gemini-3.8-flash");
        assert_eq!(c[0].provider, LlmConfig::openrouter("x").provider);
    }

    #[test]
    #[serial_test::serial(model_pin_env)]
    fn manual_candidate_is_first_when_endpoint_and_model_are_supplied() {
        let candidates = cascade_with_optional_manual(
            ResearchStage::Verification,
            &RouteResolutionInput::default(),
            Some("http://localhost:9999"),
            None,
            Some("local-test-model"),
        );

        assert_eq!(candidates[0].provider, "openai_compatible");
        assert_eq!(candidates[0].model, "local-test-model");
        assert_eq!(
            candidates[0].base_url.as_deref(),
            Some("http://localhost:9999/v1/chat/completions")
        );
    }

    #[test]
    #[serial_test::serial(model_pin_env)]
    fn synthesis_stage_does_not_force_1800_max_tokens() {
        use crate::model_resolution::RouteResolutionInput;
        let candidates = cascade_with_optional_manual(
            ResearchStage::Synthesis,
            &RouteResolutionInput::default(),
            None,
            None,
            None,
        );
        if let Some(c) = candidates.first() {
            assert_ne!(
                c.max_tokens,
                Some(1_800),
                "Synthesis max_tokens must not be hard-coded; got {:?}",
                c.max_tokens
            );
        }
    }

    #[test]
    #[serial_test::serial(model_pin_env)]
    fn verification_stage_uses_nonzero_temperature() {
        let candidates = cascade_with_optional_manual(
            ResearchStage::Verification,
            &RouteResolutionInput::default(),
            None,
            None,
            None,
        );
        assert!(
            candidates.iter().all(|c| c.temperature == Some(0.3)),
            "Verification stage must use nonzero temperature for self-consistency resampling to work"
        );
    }

    #[test]
    #[serial_test::serial(model_pin_env)]
    fn claim_extraction_and_judge_stages_stay_deterministic() {
        let claim_extraction = cascade_with_optional_manual(
            ResearchStage::ClaimExtraction,
            &RouteResolutionInput::default(),
            None,
            None,
            None,
        );
        assert!(claim_extraction.iter().all(|c| c.temperature == Some(0.0)));

        let judge = cascade_with_optional_manual(
            ResearchStage::Judge,
            &RouteResolutionInput::default(),
            None,
            None,
            None,
        );
        assert!(judge.iter().all(|c| c.temperature == Some(0.0)));
    }

    fn expected_free() -> Vec<String> {
        vox_config::OPENROUTER_FREE_FALLBACK_MODELS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    }

    #[test]
    fn research_models_append_free_floor_by_default() {
        let v = research_openrouter_model_ids("anthropic/claude-sonnet-4.6", false);
        // configured model first, then the dispatchable :free floor + openrouter/free tail.
        assert_eq!(v[0], "anthropic/claude-sonnet-4.6");
        assert_eq!(v[1..].to_vec(), expected_free());
        assert!(
            v[1..]
                .iter()
                .all(|m| m.ends_with(":free") || m == vox_config::OPENROUTER_FREE)
        );
        assert_eq!(
            v.last().map(String::as_str),
            Some(vox_config::OPENROUTER_FREE)
        );
    }

    #[test]
    fn research_models_prefer_free_moves_it_first() {
        let v = research_openrouter_model_ids("anthropic/claude-sonnet-4.6", true);
        let n = expected_free().len();
        assert_eq!(v[..n].to_vec(), expected_free());
        assert_eq!(v.last().unwrap(), "anthropic/claude-sonnet-4.6");
        assert!(
            v[..n]
                .iter()
                .all(|m| m.ends_with(":free") || m == vox_config::OPENROUTER_FREE)
        );
    }

    #[test]
    fn research_models_no_duplicate_when_configured_is_already_free() {
        let slug = vox_config::OPENROUTER_FREE_FALLBACK_MODELS[0];
        let v = research_openrouter_model_ids(slug, false);
        // a configured model that is already a free slug appears exactly once.
        assert_eq!(v.iter().filter(|m| m.as_str() == slug).count(), 1);
        assert_eq!(v, expected_free());
    }

    /// Task 13: each research stage is pinned through its model role.
    #[test]
    fn research_stages_map_to_model_roles() {
        use vox_config::inference::ModelRole;
        assert_eq!(ResearchStage::Planner.model_role(), ModelRole::Planner);
        assert_eq!(ResearchStage::Synthesis.model_role(), ModelRole::Synthesis);
        assert_eq!(ResearchStage::Judge.model_role(), ModelRole::Judge);
        assert_eq!(
            ResearchStage::Verification.model_role(),
            ModelRole::Verifier
        );
        assert_eq!(
            ResearchStage::ClaimExtraction.model_role(),
            ModelRole::Verifier
        );
        assert_eq!(
            ResearchStage::SelfVerification.model_role(),
            ModelRole::Verifier
        );
    }

    /// Task 13: the research cascade honours the stage's own role pin. Every
    /// test in this module that builds a cascade (and so reads the pin env) is
    /// `#[serial(model_pin_env)]`, so this env mutation cannot race them.
    #[test]
    #[serial_test::serial(model_pin_env)]
    #[allow(unsafe_code)]
    fn research_cascade_uses_the_stage_role_pin() {
        let prev = std::env::var("VOX_MODEL_FORCE_JUDGE").ok();
        // SAFETY: serialized with every pin-env reader in this module (above).
        unsafe { std::env::set_var("VOX_MODEL_FORCE_JUDGE", "vendor/judge-pin") };
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE_JUDGE"]);
        let judge =
            cascade_for_research_stage(ResearchStage::Judge, &RouteResolutionInput::default());
        unsafe {
            match prev {
                Some(v) => std::env::set_var("VOX_MODEL_FORCE_JUDGE", v),
                None => std::env::remove_var("VOX_MODEL_FORCE_JUDGE"),
            }
        }
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE_JUDGE"]);
        assert_eq!(judge.len(), 1, "a pin is exactly one candidate");
        assert_eq!(judge[0].model, "vendor/judge-pin");
    }

    /// Task 13: a successful research-stage call records the requested id (a pin
    /// or `~…-latest` alias) next to the concrete id the provider reported, so a
    /// trace can show both. Outside a recording scope nothing is recorded.
    #[tokio::test]
    async fn research_calls_record_requested_and_resolved_model_ids() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "vendor/concrete-model-1",
                "choices": [{"message": {"role": "assistant", "content": "{\"ok\":true}"}}],
                "usage": {"prompt_tokens": 3, "completion_tokens": 1}
            })))
            .mount(&server)
            .await;
        let candidate = || {
            let mut c = LlmConfig::ollama("~vendor/model-latest".to_string());
            c.provider = "test_cascade_record".to_string();
            c.base_url = Some(format!("{}/chat/completions", server.uri()));
            c.api_key = Some("test-key".into());
            c.telemetry_skip_interaction = true;
            vec![c]
        };

        let (res, uses) = record_research_model_uses(async {
            let a = chat_with_cascade(
                &ActivityOptions::default(),
                vec![],
                candidate(),
                Some(ResearchStage::Judge),
            )
            .await;
            let b = chat_with_cascade_parsed(
                &ActivityOptions::default(),
                vec![],
                candidate(),
                Some(ResearchStage::Verification),
                |s| Ok::<_, String>(s.to_string()),
            )
            .await;
            (a.is_ok(), b.is_ok())
        })
        .await;
        assert_eq!(res, (true, true));
        assert_eq!(
            uses,
            vec![
                ResearchModelUse {
                    stage: ResearchStage::Judge,
                    requested: "~vendor/model-latest".into(),
                    resolved: "vendor/concrete-model-1".into(),
                },
                ResearchModelUse {
                    stage: ResearchStage::Verification,
                    requested: "~vendor/model-latest".into(),
                    resolved: "vendor/concrete-model-1".into(),
                },
            ]
        );

        // No recording scope: the call still works and nothing panics.
        assert!(
            chat_with_cascade(
                &ActivityOptions::default(),
                vec![],
                candidate(),
                Some(ResearchStage::Judge)
            )
            .await
            .is_ok()
        );
    }

    #[test]
    fn local_only_slug_maps_to_stage_openrouter_fallback() {
        assert!(is_local_only_model_slug("mens/qwen3-8b"));
        assert!(is_local_only_model_slug("voxlocal/qwen3"));
        assert!(is_local_only_model_slug("default-model"));
        assert!(!is_local_only_model_slug(vox_config::NLI_FALLBACK));
        assert_eq!(
            openrouter_fallback_for_stage(ResearchStage::Verification),
            vox_config::NLI_FALLBACK
        );
    }

    #[tokio::test]
    async fn chat_with_cascade_parsed_empty_candidates_errors() {
        let res = chat_with_cascade_parsed::<String, _>(
            &ActivityOptions::default(),
            vec![],
            vec![],
            None,
            |s| Ok(s.to_string()),
        )
        .await;
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("no LLM candidates available"));
    }

    #[test]
    fn empty_reasoning_exhausted_predicate_detects_empty_length_and_reasoning_tokens() {
        let base = LlmResponse {
            content: String::new(),
            prompt_tokens: 10,
            completion_tokens: 4000,
            model: "m".into(),
            cost_usd: None,
            tool_calls: None,
            latency_ms: 10,
            cache_read_tokens: 0,
            ttft_ms: None,
            tpot_ms: None,
            finish_reason: Some("length".into()),
            reasoning_tokens: 0,
            reasoning: Some("thinking...".into()),
        };
        assert!(is_empty_reasoning_exhausted_response(&base));

        let with_reasoning_tokens = LlmResponse {
            content: "   \n ".into(),
            finish_reason: Some("stop".into()),
            reasoning_tokens: 512,
            ..base.clone()
        };
        assert!(is_empty_reasoning_exhausted_response(
            &with_reasoning_tokens
        ));

        let plain_empty_stop = LlmResponse {
            content: String::new(),
            finish_reason: Some("stop".into()),
            reasoning_tokens: 0,
            ..base.clone()
        };
        assert!(!is_empty_reasoning_exhausted_response(&plain_empty_stop));

        let visible_output = LlmResponse {
            content: "# Executive Summary".into(),
            finish_reason: Some("length".into()),
            reasoning_tokens: 512,
            ..base
        };
        assert!(!is_empty_reasoning_exhausted_response(&visible_output));
    }

    #[tokio::test]
    async fn chat_with_cascade_falls_back_when_first_candidate_exhausts_reasoning_budget() {
        use wiremock::matchers::{body_partial_json, method};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_partial_json(serde_json::json!({"model": "thinking-exhausted"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "thinking-exhausted",
                "choices": [{
                    "finish_reason": "length",
                    "message": {"role": "assistant", "content": "", "reasoning": "ran out of budget"}
                }],
                "usage": {
                    "prompt_tokens": 20,
                    "completion_tokens": 4000,
                    "completion_tokens_details": {"reasoning_tokens": 4000}
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_partial_json(
                serde_json::json!({"model": "fallback-visible"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "fallback-visible",
                "choices": [{
                    "finish_reason": "stop",
                    "message": {"role": "assistant", "content": "Complete synthesis report."}
                }],
                "usage": {"prompt_tokens": 20, "completion_tokens": 12}
            })))
            .mount(&server)
            .await;

        let url = format!("{}/chat/completions", server.uri());
        let mut c1 = LlmConfig::ollama("thinking-exhausted");
        c1.provider = "test_cascade_budget".to_string();
        c1.base_url = Some(url.clone());
        c1.api_key = Some("k".into());
        c1.telemetry_skip_interaction = true;
        let mut c2 = LlmConfig::ollama("fallback-visible");
        c2.provider = "test_cascade_budget".to_string();
        c2.base_url = Some(url);
        c2.api_key = Some("k".into());
        c2.telemetry_skip_interaction = true;

        let resp = chat_with_cascade(
            &ActivityOptions::default(),
            vec![],
            vec![c1, c2],
            Some(ResearchStage::Synthesis),
        )
        .await
        .expect("cascade should fall back to second candidate");
        assert_eq!(resp.model, "fallback-visible");
        assert_eq!(resp.content, "Complete synthesis report.");
    }

    #[tokio::test]
    async fn pre_first_token_cascade_privacy_mode_filtering() {
        let local_cfg = LlmConfig::ollama("qwen2.5:7b");
        let mut mesh_cfg = LlmConfig::ollama("mesh-peer-model");
        mesh_cfg.provider = "populi_mesh".to_string();
        let mut cloud_cfg = LlmConfig::ollama("anthropic/claude-3.5-sonnet");
        cloud_cfg.provider = "openrouter".to_string();

        let candidates = vec![local_cfg.clone(), mesh_cfg.clone(), cloud_cfg.clone()];

        // LocalOnly must reject cloud and mesh
        let outcome = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::LocalOnly,
            CloudFallbackPolicy::Auto,
            false,
            |cfg| async move { Ok((format!("answered by {}", cfg.model), Some(10))) },
        )
        .await
        .expect("local only executes local");
        assert_eq!(outcome.final_config.model, "qwen2.5:7b");

        // MeshOnly allows local and mesh, rejects cloud
        let mesh_only_candidates = vec![cloud_cfg.clone()];
        let err = execute_pre_first_token_cascade(
            &mesh_only_candidates,
            InferencePrivacyMode::MeshOnly,
            CloudFallbackPolicy::Auto,
            false,
            |_| async move { Ok(("ans".to_string(), Some(10))) },
        )
        .await
        .expect_err("should reject cloud candidate under MeshOnly");
        assert!(err.contains("No LLM candidates eligible under privacy mode"));
    }

    #[tokio::test]
    async fn pre_first_token_cascade_failover_and_hops() {
        let c1 = LlmConfig::ollama("failing-local");
        let mut c2 = LlmConfig::ollama("healthy-mesh");
        c2.provider = "populi_mesh".to_string();

        let candidates = vec![c1, c2];

        let outcome = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::Any,
            CloudFallbackPolicy::Auto,
            false,
            |cfg| async move {
                if cfg.model == "failing-local" {
                    Err((
                        "LLM API returned error (429): rate limited".to_string(),
                        None,
                    ))
                } else {
                    Ok((format!("ok from {}", cfg.model), Some(20)))
                }
            },
        )
        .await
        .expect("cascade fails over to c2");

        assert_eq!(outcome.final_config.model, "healthy-mesh");
        assert_eq!(outcome.fallback_hops.len(), 1);
        assert_eq!(outcome.fallback_hops[0].from_model, "failing-local");
        assert_eq!(outcome.fallback_hops[0].to_model, "healthy-mesh");
        assert_eq!(outcome.fallback_hops[0].http_status, Some(429));
    }

    #[tokio::test]
    async fn pre_first_token_cascade_halts_on_mid_stream_failure() {
        let c1 = LlmConfig::ollama("mid-stream-fail");
        let mut c2 = LlmConfig::ollama("healthy-cloud");
        c2.provider = "openrouter".to_string();

        let candidates = vec![c1, c2];

        let err = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::Any,
            CloudFallbackPolicy::Auto,
            false,
            |cfg| async move {
                if cfg.model == "mid-stream-fail" {
                    // Tokens were already emitted (ttft_ms is Some(15))!
                    Err(("connection lost mid-stream".to_string(), Some(15)))
                } else {
                    Ok(("should not reach".to_string(), Some(5)))
                }
            },
        )
        .await
        .expect_err("must halt mid-stream and NOT cascade");

        assert!(err.contains("Mid-stream failure after first token emitted"));
    }

    #[tokio::test]
    async fn pre_first_token_cascade_cloud_fallback_policy_ask_and_never() {
        let local_cfg = LlmConfig::ollama("failing-local");
        let mut cloud_cfg = LlmConfig::ollama("claude-paid");
        cloud_cfg.provider = "openrouter".to_string();

        let candidates = vec![local_cfg.clone(), cloud_cfg.clone()];

        // Policy Never
        let err = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::Any,
            CloudFallbackPolicy::Never,
            false,
            |cfg| async move {
                if cfg.model == "failing-local" {
                    Err(("local engine crashed".to_string(), None))
                } else {
                    Ok(("ok".to_string(), Some(10)))
                }
            },
        )
        .await
        .expect_err("should refuse transition to cloud under Never");
        assert!(err.contains("Cloud fallback refused by policy 'Never'"));

        // Policy AskBeforeCloud without consent
        let outcome = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::Any,
            CloudFallbackPolicy::AskBeforeCloud,
            false,
            |cfg| async move {
                if cfg.model == "failing-local" {
                    Err(("local engine crashed".to_string(), None))
                } else {
                    Ok(("ok".to_string(), Some(10)))
                }
            },
        )
        .await
        .expect("returns consent required outcome");
        assert_eq!(
            outcome.cloud_consent_required.as_deref(),
            Some("claude-paid")
        );
        assert!(outcome.response.is_none());

        // Policy AskBeforeCloud WITH consent
        let outcome_granted = execute_pre_first_token_cascade(
            &candidates,
            InferencePrivacyMode::Any,
            CloudFallbackPolicy::AskBeforeCloud,
            true,
            |cfg| async move {
                if cfg.model == "failing-local" {
                    Err(("local engine crashed".to_string(), None))
                } else {
                    Ok(("cloud response".to_string(), Some(10)))
                }
            },
        )
        .await
        .expect("proceeds when consent granted");
        assert_eq!(outcome_granted.final_config.model, "claude-paid");
        assert_eq!(outcome_granted.response.as_deref(), Some("cloud response"));
    }
}
