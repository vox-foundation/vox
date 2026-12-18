use std::time::Instant;

use anyhow::Result;
use vox_db::Codex;
use vox_research_events::ResearchEvent;
use vox_search::{SearchPolicy, SearchRuntimeContext};

use super::super::claims::extract_claims_with_model;
use super::super::discovery_bridge::{
    finding_candidate_from_research_result, persist_finding_candidate_from_research,
};
use super::super::gate::{GateInput, score_with_config};
use super::super::planner::{decompose_query_with_config, passthrough_plan, plan_to_json};
use super::super::provider::ProviderRegistry;
use super::super::types::{
    Citation, CitationAuditResult, ClaimSupport, CompetenceSignal, ResearchDomainMode, ResearchHit,
    ResearchMetadata, ResearchPlan, ResearchQuery, ResearchResult, ResearchRunArtifact,
    ResearchRunFailure, ResearchScope, ResearchStage, RetrievalDiagnostics, RoutingTier,
};
use super::super::verifier::verify_claims_with_config;
use super::config::ResearchConfig;
use super::helpers::{attempt_session_key, fnv1a_hash, verifier_config_for_research_run};
use super::pipeline_cache::{research_cache_short_circuit, research_cache_store};
use super::stages::{
    JudgeParams, SynthesisParams, chat_stage, evaluate_citation_diversity, judge_quality,
    repair_inconsistent_synthesis, run_self_verification, synthesize_answer_with_llm,
};
use super::web_gather::{gather_local_hits_for_plan, gather_web_hits_for_plan};

/// Run the full research pipeline for `query`. Returns a `ResearchResult` with
/// a cited answer, sources, citations, and telemetry metadata.
#[inline(never)]
pub async fn run_research(
    query: ResearchQuery,
    db: Option<&Codex>,
    config: &ResearchConfig,
) -> Result<ResearchResult> {
    run_research_with_context(query, None, db, config).await
}

/// Run research with an optional full retrieval context for local repo/memory fusion.
pub async fn run_research_with_context(
    query: ResearchQuery,
    search_ctx: Option<&SearchRuntimeContext>,
    db: Option<&Codex>,
    config: &ResearchConfig,
) -> Result<ResearchResult> {
    run_research_with_context_and_session(query, search_ctx, db, config, None).await
}

/// Run research using a pre-created session id, for async job submission paths.
#[inline(never)]
pub async fn run_research_with_context_and_session(
    query: ResearchQuery,
    search_ctx: Option<&SearchRuntimeContext>,
    db: Option<&Codex>,
    config: &ResearchConfig,
    precreated_session_id: Option<i64>,
) -> Result<ResearchResult> {
    run_research_with_warm_seed(
        query,
        Vec::new(),
        search_ctx,
        db,
        config,
        precreated_session_id,
    )
    .await
}

/// Runs deep/multi-wave research starting from prior warm-seeded hits (e.g., CRAG escalation
/// from a fast/quick tier) so already gathered evidence participates in deduplication,
/// scoring, verification, and synthesis.
#[inline(never)]
pub async fn run_research_with_warm_seed(
    query: ResearchQuery,
    warm_seed_hits: Vec<ResearchHit>,
    search_ctx: Option<&SearchRuntimeContext>,
    db: Option<&Codex>,
    config: &ResearchConfig,
    precreated_session_id: Option<i64>,
) -> Result<ResearchResult> {
    super::super::metering::scope(run_research_metered_with_seed(
        query,
        warm_seed_hits,
        search_ctx,
        db,
        config,
        precreated_session_id,
    ))
    .await
}

#[inline(never)]
async fn run_research_metered_with_seed(
    mut query: ResearchQuery,
    warm_seed_hits: Vec<ResearchHit>,
    search_ctx: Option<&SearchRuntimeContext>,
    db: Option<&Codex>,
    config: &ResearchConfig,
    precreated_session_id: Option<i64>,
) -> Result<ResearchResult> {
    // ── (0) Check Rollout Flags ──────────────────────────────────────────────
    let web_enabled = true;
    let claim_enabled = config.claim_detection_enabled;
    // PHASE_0a_STUB: rollout flag queries not yet wired to Codex; always use defaults.
    // Phase 1 re-enables after vox_db gains get_retrieval_config.
    let persist_enabled = true;

    if warm_seed_hits.is_empty()
        && let Some(db) = db
        && result_cache_enabled(config)
        && let Some(mut cached) = research_cache_short_circuit(&query, db, config).await
    {
        cached.research_metadata.served_from_cache = true;
        cached.research_metadata.usage = Default::default();
        if let Some(id) = precreated_session_id {
            set_session_stage(Some(db), id, ResearchStage::Completed).await;
        }
        return Ok(cached);
    }

    if !web_enabled && query.scope == ResearchScope::Web {
        query.scope = ResearchScope::Both;
    }
    if !claim_enabled {
        query.verify_claims = false;
    }
    let _ = web_enabled; // used above

    let registry = ProviderRegistry::from_env_with_config(config.provider.clone());
    let llm_model_registry = vox_orchestrator::models::ModelRegistry::new();
    let base_inference = config.model_pick_inference.clone().unwrap_or_default();
    let resolved_llm =
        super::super::model_select::resolve_research_models(&llm_model_registry, &base_inference);
    let research_verifier_cfg = verifier_config_for_research_run(&config.verifier, &resolved_llm);
    tracing::info!(
        target: "vox_orchestrator::model_route",
        route_source = "research_pipeline",
        planner = %resolved_llm.planner_model,
        claim = %resolved_llm.claim_model,
        synthesis = %resolved_llm.synthesis_model,
        judge = %resolved_llm.judge_model,
        "research_models_resolved"
    );
    let start = Instant::now();

    let search_policy = resolved_search_policy_for_research_run(db, config).await;

    // ── (a) Session tracking ─────────────────────────────────────────────────
    let session_key = attempt_session_key(&query.query, &format!("{:?}", query.scope));
    let session_id: i64 = if let Some(id) = precreated_session_id {
        id
    } else if let Some(db) = db {
        db.create_research_session(&session_key, &query.query)
            .await
            .unwrap_or(0)
    } else {
        0
    };
    super::super::metering::set_run_session(run_session_label(config, session_id, session_key));

    let report_progress = |msg: String, pct: Option<f32>| {
        if let Some(ref cb) = config.progress_callback {
            cb(msg, pct);
        }
    };
    emit_research_event(
        config,
        db,
        ResearchEvent::TelemetryObservation {
            provider: registry.primary_name().to_string(),
            metric_type: "research_started".to_string(),
            value: 1.0,
            session_id: session_id.to_string(),
            recorded_at_ms: now_ms_i64(),
        },
    );
    // Set status → planning before decomposition.
    set_session_stage(db, session_id, ResearchStage::Planning).await;

    report_progress(
        "Decomposing query into subqueries...".to_string(),
        Some(0.05),
    );

    // ── (b) Query decomposition ──────────────────────────────────────────────
    let mut plan: ResearchPlan = if query.lane == vox_search::policy::ResearchLane::Fast {
        fast_lane_plan(&query)
    } else {
        decompose_query_with_config(
            &query,
            config.llm_endpoint.as_deref(),
            config.api_key.as_deref(),
            Some(resolved_llm.planner_model.as_str()),
            Some(config.planner_temperature),
            Some(config.planner_max_subqueries),
        )
        .await
        .unwrap_or_else(|_| passthrough_plan(&query, true))
    };

    super::domain_modes::extend_domain_subqueries(
        query.domain_mode,
        &query.query,
        &mut plan.subqueries,
    );
    emit_research_event(
        config,
        db,
        ResearchEvent::AggregateComputed {
            provider: registry.primary_name().to_string(),
            metric_type: "subqueries_emitted".to_string(),
            window_start_ms: now_ms_i64(),
            window_end_ms: now_ms_i64(),
            value: plan.subqueries.len() as f64,
            sample_count: plan.subqueries.len() as u64,
            session_id: session_id.to_string(),
        },
    );
    if let Some(db) = db
        && session_id > 0
    {
        let metadata_json =
            serde_json::to_string(&plan_to_json(&plan)).unwrap_or_else(|_| "{}".into());
        let _ = db
            .record_research_metric(
                session_id,
                "subqueries_emitted",
                plan.subqueries.len() as f64,
                Some(&metadata_json),
            )
            .await;
    }

    // Set status → retrieving before web/local gather.
    set_session_stage(db, session_id, ResearchStage::Retrieving).await;

    report_progress(
        format!("Running {} subqueries...", plan.subqueries.len()),
        Some(0.15),
    );

    let mut all_hits: Vec<ResearchHit> = Vec::new();
    merge_warm_seed_hits(&mut all_hits, warm_seed_hits);
    let mut subqueries_with_hits = 0;
    let mut total_dropped_count = 0usize;
    let mut total_sources_attempted = 0usize;
    let do_local = matches!(query.scope, ResearchScope::Local | ResearchScope::Both);
    let do_web = matches!(query.scope, ResearchScope::Web | ResearchScope::Both);

    let synthesized_ctx;
    let effective_search_ctx = match search_ctx {
        Some(ctx) => Some(ctx),
        None => {
            if let Some(db) = db {
                synthesized_ctx = Some(fallback_search_ctx(
                    db,
                    std::env::current_dir().unwrap_or_default(),
                ));
                synthesized_ctx.as_ref()
            } else {
                None
            }
        }
    };

    if do_local && let Some(ctx) = effective_search_ctx {
        let (h, s, d, t) = gather_local_hits_for_plan(ctx, &query, &plan, &search_policy).await;
        subqueries_with_hits += s;
        total_dropped_count += d;
        total_sources_attempted += t;
        all_hits.extend(h);
    }

    if do_web {
        let (h, s, d, t) = gather_web_hits_for_plan(
            db,
            session_id,
            &query,
            &plan,
            &registry,
            &search_policy,
            config,
        )
        .await;
        subqueries_with_hits += s;
        total_dropped_count += d;
        total_sources_attempted += t;
        all_hits.extend(h);
    }

    dedupe_hits_by_url(&mut all_hits);

    super::domain_modes::post_process_domain_hits(query.domain_mode, &mut all_hits);

    all_hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if all_hits.is_empty() {
        set_session_stage(db, session_id, ResearchStage::Failed).await;
        const ZERO_HITS: &str =
            "Zero research hits retrieved. Halting to prevent hallucinated synthesis.";
        // Name the cause when the web-research switch is off. It goes in the
        // error CHAIN (visible via `{:#}` / `chain()`), so the top-level text
        // every caller and test matches on stays exactly `ZERO_HITS`.
        let error = if do_web && !search_policy.web_research_enabled {
            anyhow::anyhow!("web research disabled — no providers contacted").context(ZERO_HITS)
        } else {
            anyhow::anyhow!(ZERO_HITS)
        };
        return Err(failed_with_provider_log(error, registry, Vec::new()));
    }

    // ── (d) Retrieval diagnostics ─────────────────────────────────────────────
    let query_terms: Vec<&str> = query.query.split_whitespace().collect();
    let matched_terms = query_terms
        .iter()
        .filter(|term| {
            all_hits.iter().any(|h| {
                h.snippet
                    .to_ascii_lowercase()
                    .contains(&term.to_ascii_lowercase())
            })
        })
        .count();
    let coverage_pct = if query_terms.is_empty() {
        1.0
    } else {
        matched_terms as f64 / query_terms.len() as f64
    };
    let avg_score = if all_hits.is_empty() {
        0.0
    } else {
        all_hits.iter().map(|h| h.score).sum::<f64>() / all_hits.len() as f64
    };
    let subquery_coverage_pct = if plan.subqueries.is_empty() {
        0.0
    } else {
        subqueries_with_hits as f64 / plan.subqueries.len() as f64
    };
    let (distinct_domain_count, citation_diversity_below_threshold) =
        evaluate_citation_diversity(&all_hits, config.min_distinct_domains);
    // `providers` / `tavily_credits` are filled from the registry's log when the
    // metadata is built, after the multi-wave loop's searches (see below).
    let diagnostics = RetrievalDiagnostics {
        providers: Vec::new(),
        tavily_credits: None,
        coverage_pct,
        subquery_coverage_pct,
        avg_provider_score: avg_score,
        fusion_weights: config.fusion_weights,
        dropped_source_count: total_dropped_count,
        hit_rate: if total_sources_attempted == 0 {
            0.0
        } else {
            (all_hits.len() as f64 / total_sources_attempted as f64).min(1.0)
        },
        distinct_domain_count,
        citation_diversity_below_threshold,
    };
    emit_research_event(
        config,
        db,
        ResearchEvent::AggregateComputed {
            provider: registry.primary_name().to_string(),
            metric_type: "retrieval_hit_rate".to_string(),
            window_start_ms: now_ms_i64(),
            window_end_ms: now_ms_i64(),
            value: diagnostics.hit_rate,
            sample_count: total_sources_attempted as u64,
            session_id: session_id.to_string(),
        },
    );
    emit_research_event(
        config,
        db,
        ResearchEvent::TelemetryObservation {
            provider: registry.primary_name().to_string(),
            metric_type: "sources_total".to_string(),
            value: all_hits.len() as f64,
            session_id: session_id.to_string(),
            recorded_at_ms: now_ms_i64(),
        },
    );

    // ── (e) Confidence gate → routing decision ────────────────────────────────
    let draft_claims = {
        let claim_extraction_text = if !all_hits.is_empty() {
            let snippets: Vec<String> = all_hits
                .iter()
                .take(16)
                .map(|h| format!("- {}: {}", h.title, h.snippet))
                .collect();
            format!(
                "Topic: {}\n\nEvidence Sources:\n{}",
                query.query,
                snippets.join("\n")
            )
        } else {
            query.query.clone()
        };

        let mut claims = extract_claims_with_model(
            &claim_extraction_text,
            config.llm_endpoint.as_deref(),
            config.api_key.as_deref(),
            Some(resolved_llm.claim_model.as_str()),
            Some(config.claim_max_tokens),
        )
        .await;
        // rag-2: assign stable claim_id (FNV-1a hash of claim text) for ClaimCorrection references
        for claim in &mut claims {
            claim.claim_id = fnv1a_hash(&claim.text);
            emit_research_event(
                config,
                db,
                ResearchEvent::ClaimExtracted {
                    claim_id: claim.claim_id,
                    text: claim.text.clone(),
                    verifiability_score: 0.75,
                    session_id: session_id.to_string(),
                },
            );
        }
        claims
    };

    // ── (f) Claim verification ────────────────────────────────────────────────
    // Set status → verifying_claims before NLI classification.
    set_session_stage(db, session_id, ResearchStage::VerifyingClaims).await;
    report_progress("Verifying research claims...".to_string(), Some(0.60));
    // Task 15d: how many of `draft_claims` actually went through a real (fresh
    // or cached) verification this run vs. were skipped by the per-run cap.
    // `claims_extracted_count` == `draft_claims.len()` whenever verification ran
    // at all; both feed the "claims" trace stage's "K verified of M extracted".
    let mut claims_verified_count: usize = 0;
    let claims_extracted_count = draft_claims.len();
    let mut claim_verdicts = if query.verify_claims && !draft_claims.is_empty() {
        let max_age_ms: i64 = 14 * 24 * 60 * 60 * 1000; // 14 days
        let mut cached_verdicts = Vec::new();
        let mut claims_to_verify = Vec::new();

        if let Some(db) = db {
            for claim in &draft_claims {
                if let Ok(Some(cached)) = db
                    .get_cached_claim_verdict_filtered(claim.claim_id, max_age_ms, Some(0.80))
                    .await
                    && cached.confidence >= 0.80
                {
                    let verdict = match cached.verdict.to_ascii_lowercase().as_str() {
                        "supported" => super::super::verifier::Verdict::Supported,
                        "contradicted" => super::super::verifier::Verdict::Contradicted,
                        "contested" => super::super::verifier::Verdict::Contested,
                        _ => super::super::verifier::Verdict::Unverified,
                    };
                    cached_verdicts.push(super::super::verifier::ClaimVerdict {
                        claim: claim.clone(),
                        verdict,
                        confidence: cached.confidence,
                        supporting_count: if matches!(
                            verdict,
                            super::super::verifier::Verdict::Supported
                        ) {
                            1
                        } else {
                            0
                        },
                        contradicting_count: if matches!(
                            verdict,
                            super::super::verifier::Verdict::Contradicted
                        ) {
                            1
                        } else {
                            0
                        },
                        evidence_spans: if matches!(
                            verdict,
                            super::super::verifier::Verdict::Supported
                        ) && !all_hits.is_empty()
                        {
                            vec![super::super::verifier::EvidenceSpan {
                                source_id: 0,
                                span_start: 0,
                                span_end: 100,
                                text: "Corroborated by cached verification evidence".to_string(),
                                span_type: super::super::verifier::SpanType::Supporting,
                            }]
                        } else {
                            vec![]
                        },
                        resample_stability: 1.0,
                    });
                    continue;
                }
                claims_to_verify.push(claim.clone());
            }
        } else {
            claims_to_verify = draft_claims.clone();
        }

        let (fresh_verdicts, fresh_verified_count) = if !claims_to_verify.is_empty() {
            verify_claims_with_config(
                &claims_to_verify,
                &query.query,
                &all_hits,
                &registry,
                &research_verifier_cfg,
                config.llm_endpoint.as_deref(),
                config.api_key.as_deref(),
            )
            .await
        } else {
            (vec![], 0)
        };
        // Cache hits are genuinely verified too (just cheaply, from a prior run).
        claims_verified_count = cached_verdicts.len() + fresh_verified_count;
        super::super::metering::record_verdict_cache_hits(cached_verdicts.len());

        if let Some(db) = db
            && session_id > 0
        {
            for verdict in &fresh_verdicts {
                let claim = &verdict.claim;
                let _ = db
                    .store_claim(
                        session_id,
                        claim.claim_id,
                        &claim.text,
                        claim.is_numeric,
                        claim.is_recent,
                        claim.is_named_event,
                    )
                    .await;
                let _ = db
                    .store_claim_verdict(
                        claim.claim_id,
                        &verdict.verdict.to_string(),
                        verdict.confidence,
                        &research_verifier_cfg.nli_model_id,
                    )
                    .await;
                for span in &verdict.evidence_spans {
                    let _ = db
                        .store_evidence_span(
                            claim.claim_id,
                            span.span_start,
                            span.span_end,
                            &span.text,
                        )
                        .await;
                }
            }
            for verdict in &cached_verdicts {
                let claim = &verdict.claim;
                let _ = db
                    .store_claim(
                        session_id,
                        claim.claim_id,
                        &claim.text,
                        claim.is_numeric,
                        claim.is_recent,
                        claim.is_named_event,
                    )
                    .await;
            }
        }

        let mut all_verdicts = fresh_verdicts;
        all_verdicts.extend(cached_verdicts);
        all_verdicts
    } else {
        vec![]
    };
    for verdict in &claim_verdicts {
        if matches!(verdict.verdict, super::super::verifier::Verdict::Supported)
            && verdict.confidence > 0.8
        {
            emit_research_event(
                config,
                db,
                ResearchEvent::ClaimVerified {
                    claim_id: verdict.claim.claim_id,
                    verdict: verdict.verdict.to_string(),
                    confidence: verdict.confidence,
                    verifier_model: research_verifier_cfg.nli_model_id.clone(),
                    session_id: session_id.to_string(),
                },
            );
        }
    }

    // ── (f.2) Multi-Wave Iteration Loop ───────────────────────────────────────
    let max_waves = query.waves.clamp(1, super::wave::HARD_MAX_WAVES);
    let mut wave_plan = if max_waves > 1 {
        let mut wp = super::wave::WaveExecutionPlan::new(session_id.to_string(), max_waves);
        wp.detect_contradictions(&claim_verdicts);
        Some(wp)
    } else {
        None
    };
    let mut wave_tracker = super::wave::WaveTracker::new(start);
    wave_tracker.record(
        1,
        plan.subqueries.len(),
        &all_hits,
        &claim_verdicts,
        0,
        wave_plan.as_ref().map_or(0.0, |w| w.compute_stability()),
    );

    if let Some(ref mut wp) = wave_plan {
        emit_research_event(
            config,
            db,
            ResearchEvent::TelemetryObservation {
                provider: "wave_engine".to_string(),
                metric_type: "wave_started".to_string(),
                value: 1.0,
                session_id: session_id.to_string(),
                recorded_at_ms: now_ms_i64(),
            },
        );

        for wave_idx in 2..=max_waves {
            // Check if early exit criteria met before launching wave
            if wp.should_early_terminate() {
                wp.termination_reason = Some(super::wave::TerminationReason::StabilityThresholdMet);
                tracing::info!(
                    session_id,
                    wave_idx,
                    stability = wp.compute_stability(),
                    "Multi-wave research met early termination stability threshold"
                );
                break;
            }

            wp.current_wave = wave_idx;
            emit_research_event(
                config,
                db,
                ResearchEvent::TelemetryObservation {
                    provider: "wave_engine".to_string(),
                    metric_type: "wave_started".to_string(),
                    value: wave_idx as f64,
                    session_id: session_id.to_string(),
                    recorded_at_ms: now_ms_i64(),
                },
            );

            report_progress(
                format!(
                    "Wave {wave_idx}/{}: Investigating contradictions...",
                    query.waves
                ),
                Some(0.60 + (wave_idx as f32 / query.waves as f32) * 0.20),
            );

            // 1. Disambiguation subqueries for detected contradictions
            let disambig_queries = wp.generate_disambiguation_subqueries();
            let wave_queries = disambig_queries.len();
            if !disambig_queries.is_empty() {
                let disambig_plan = ResearchPlan {
                    original_query: query.query.clone(),
                    subqueries: disambig_queries,
                    scope: query.scope.clone(),
                    max_sources_per_subquery: (query.max_sources / 2).max(2),
                    planner_degraded: false,
                };
                let mut wave_hits = Vec::new();
                if do_web {
                    let (h, _, _, _) = gather_web_hits_for_plan(
                        db,
                        session_id,
                        &query,
                        &disambig_plan,
                        &registry,
                        &search_policy,
                        config,
                    )
                    .await;
                    wave_hits.extend(h);
                }
                if do_local && let Some(ctx) = search_ctx {
                    let (h, _, _, _) =
                        gather_local_hits_for_plan(ctx, &query, &disambig_plan, &search_policy)
                            .await;
                    wave_hits.extend(h);
                }
                if !wave_hits.is_empty() {
                    all_hits.extend(wave_hits);
                    dedupe_hits_by_url(&mut all_hits);

                    let unresolved_claims: Vec<super::super::claims::Claim> = claim_verdicts
                        .iter()
                        .filter(|v| {
                            !matches!(v.verdict, super::super::verifier::Verdict::Supported)
                        })
                        .map(|v| v.claim.clone())
                        .collect();

                    if !unresolved_claims.is_empty() {
                        let (reverified, _) = verify_claims_with_config(
                            &unresolved_claims,
                            &query.query,
                            &all_hits,
                            &registry,
                            &research_verifier_cfg,
                            config.llm_endpoint.as_deref(),
                            config.api_key.as_deref(),
                        )
                        .await;
                        for new_v in reverified {
                            if let Some(existing) = claim_verdicts
                                .iter_mut()
                                .find(|v| v.claim.claim_id == new_v.claim.claim_id)
                            {
                                *existing = new_v.clone();
                            }
                            if let Some(db) = db
                                && session_id > 0
                            {
                                let _ = db
                                    .store_claim_verdict(
                                        new_v.claim.claim_id,
                                        &new_v.verdict.to_string(),
                                        new_v.confidence,
                                        &research_verifier_cfg.nli_model_id,
                                    )
                                    .await;
                            }
                        }
                        wp.resolved_verdicts = claim_verdicts.clone();
                    }
                }
            }

            // 2. Wave 3 / CodeGen: Sandboxed Empirical Code Validation
            if query.domain_mode == ResearchDomainMode::CodeGen {
                let candidates: Vec<(u64, String)> = claim_verdicts
                    .iter()
                    .filter_map(|verdict| {
                        let snippets =
                            crate::research::domain::codegen::extract_code_snippets_from_markdown(
                                &verdict.claim.text,
                            );
                        if let Some(first) = snippets.into_iter().next() {
                            Some((verdict.claim.claim_id, first))
                        } else if verdict.claim.text.contains("fn ")
                            || verdict.claim.text.contains("let ")
                            || verdict.claim.text.contains("struct ")
                            || verdict.claim.text.contains("impl ")
                        {
                            Some((verdict.claim.claim_id, verdict.claim.text.clone()))
                        } else {
                            None
                        }
                    })
                    .collect();

                let mut updated = false;
                for (claim_id, snippet) in candidates {
                    let wrapped =
                        crate::research::domain::codegen::wrap_code_snippet_if_needed(&snippet);
                    let repair_model = resolved_llm.synthesis_model.clone();
                    let repair_endpoint = config.llm_endpoint.clone();
                    let repair_api_key = config.api_key.clone();

                    let correction_res = crate::research::domain::codegen::attempt_code_self_correction(
                        &wrapped,
                        &[],
                        2,
                        |code_to_fix, compiler_err| {
                            let model = repair_model.clone();
                            let endpoint = repair_endpoint.clone();
                            let api_key = repair_api_key.clone();
                            let code_str = code_to_fix.to_string();
                            let err_str = compiler_err.to_string();

                            async move {
                                let sys = "You are an expert Rust compiler diagnostic repair assistant. \
Fix the compilation error in the provided Rust code. \
Return ONLY the corrected code inside a ```rust ... ``` code fence, followed by a one-line explanation of what was fixed."
                                    .to_string();
                                let user = format!(
                                    "The following Rust code failed to compile:\n\n```rust\n{code_str}\n```\n\nCompiler error:\n{err_str}\n\nPlease fix the code."
                                );
                                let raw_res = chat_stage(
                                    vox_actor_runtime::llm::cascade::ResearchStage::SelfVerification,
                                    endpoint.as_deref(),
                                    api_key.as_deref(),
                                    &model,
                                    0.2,
                                    1000,
                                    vec![("system".to_string(), sys), ("user".to_string(), user)],
                                    None,
                                )
                                .await?;

                                let snippets = crate::research::domain::codegen::extract_code_snippets_from_markdown(&raw_res);
                                let repaired = if let Some(first) = snippets.into_iter().next() {
                                    crate::research::domain::codegen::wrap_code_snippet_if_needed(&first)
                                } else {
                                    crate::research::domain::codegen::wrap_code_snippet_if_needed(&raw_res)
                                };
                                let explanation = raw_res
                                    .lines()
                                    .filter(|l| !l.trim().starts_with("```"))
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                Ok((repaired, explanation))
                            }
                        },
                    )
                    .await;

                    if let Ok(correction) = correction_res {
                        wp.apply_sandbox_self_correction(claim_id, &correction);
                        updated = true;
                    }
                }
                if updated {
                    claim_verdicts = wp.resolved_verdicts.clone();
                }
            }

            // Re-detect contradictions with updated evidence and verdicts
            wp.detect_contradictions(&claim_verdicts);

            let resolved = wp
                .unresolved_contradictions
                .iter()
                .filter(|c| !matches!(c.status, super::wave::ContradictionStatus::Unresolved))
                .count();
            let wave_m = wave_tracker.record(
                wave_idx,
                wave_queries,
                &all_hits,
                &claim_verdicts,
                resolved,
                wp.compute_stability(),
            );
            if super::wave::diminishing_returns(&wave_m) {
                wp.termination_reason = Some(super::wave::TerminationReason::DiminishingReturns);
                tracing::info!(
                    session_id,
                    wave_idx,
                    novelty = wave_m.novelty_gain_delta,
                    "Multi-wave research stopped: diminishing returns"
                );
                break;
            }

            emit_research_event(
                config,
                db,
                ResearchEvent::TelemetryObservation {
                    provider: "wave_engine".to_string(),
                    metric_type: "wave_stability".to_string(),
                    value: wp.compute_stability(),
                    session_id: session_id.to_string(),
                    recorded_at_ms: now_ms_i64(),
                },
            );

            if wp.should_early_terminate() {
                wp.termination_reason = Some(super::wave::TerminationReason::StabilityThresholdMet);
                tracing::info!(
                    session_id,
                    wave_idx,
                    stability = wp.compute_stability(),
                    "Multi-wave research completed with high stability"
                );
                break;
            }
        }

        if wp.termination_reason.is_none() {
            wp.termination_reason = Some(super::wave::TerminationReason::MaxWavesReached);
        }
    }

    // ── (e) Confidence gate → routing decision ────────────────────────────────
    // NOTE: kept as f32 (not rounded to a claim count) so that
    // resample_stability weighting isn't destroyed before it reaches the
    // gate — see `weighted_supported_claim_score`'s doc comment.
    let supported_claim_count = weighted_supported_claim_score(&claim_verdicts);
    let distinct_domain_count = {
        use std::collections::HashSet;
        let mut domains = HashSet::<String>::new();
        for hit in &all_hits {
            if let Some(host) = super::stages::registrable_domain(&hit.url) {
                domains.insert(host);
            }
        }
        domains.len()
    };
    // Cap each hit's contribution at 1.0: a high-reputation source (trust_score
    // up to 1.5) should not count as MORE than one citation, only a low-trust
    // or retracted source (trust_score down to 0.1) should count as LESS than
    // one — otherwise the sum can exceed citation_count and saturate
    // citation_score with fewer real citations than min_citations_for_full_score
    // was calibrated for. See docs/src/architecture/deep-research-trust-novelty-scoring-landscape-2026-08-01.md.
    let trust_weighted_citation_score: f32 = all_hits
        .iter()
        .map(|h| (h.trust_score as f32).min(1.0))
        .sum();
    let gate_input = GateInput {
        claims: &draft_claims,
        citation_count: all_hits.len(),
        trust_weighted_citation_score,
        supported_claim_count,
        distinct_domain_count,
        no_retrieval_hits: all_hits.is_empty(),
        answer_is_empty: false,
    };
    let confidence_signal = score_with_config(&gate_input, &config.gate);
    let routing_tier = confidence_signal.routing_tier_for(
        config.routing_thresholds.direct,
        config.routing_thresholds.light,
        config.routing_thresholds.deep,
    );

    // ── (h) Build citations ───────────────────────────────────────────────────
    let citations: Vec<Citation> = all_hits
        .iter()
        .enumerate()
        .map(|(i, h)| Citation {
            source_id: i as i64,
            url: h.url.clone(),
            title: h.title.clone(),
            snippet: h.snippet.chars().take(300).collect(),
            confidence: h.score,
        })
        .collect();

    // ── (i) Synthesize answer ─────────────────────────────────────────────────
    // Set status → synthesizing before LLM synthesis call.
    set_session_stage(db, session_id, ResearchStage::Synthesizing).await;
    report_progress(
        "Synthesizing final research report...".to_string(),
        Some(0.85),
    );
    let synthesis_query =
        super::domain_modes::decorate_synthesis_query(query.domain_mode, &query.query);
    let (mut answer, winning_synthesis_model) = match synthesize_answer_with_llm(SynthesisParams {
        query: &synthesis_query,
        hits: &all_hits,
        verdicts: &claim_verdicts,
        endpoint: config.llm_endpoint.as_deref(),
        api_key: config.api_key.as_deref(),
        model: resolved_llm.synthesis_model.as_str(),
        temperature: config.synthesis_temperature,
        max_tokens: config.synthesis_max_tokens,
        context_max_chars: config.synthesis_context_max_chars,
    })
    .await
    {
        Ok(a) => a,
        Err(e) => {
            set_session_stage(db, session_id, ResearchStage::Failed).await;
            return Err(failed_with_provider_log(e, registry, all_hits));
        }
    };

    // ── (i) Evaluate final quality via judge ──────────────────────────────────
    let judged = judge_quality(JudgeParams {
        query: &query.query,
        answer: &answer,
        citations: &citations,
        endpoint: config.llm_endpoint.as_deref(),
        api_key: config.api_key.as_deref(),
        model: resolved_llm.judge_model.as_str(),
        temperature: config.judge_temperature,
        max_tokens: config.judge_max_tokens,
    })
    .await;
    if let Err(e) = &judged {
        tracing::warn!(error = %e, "research judge failed");
    }
    let (quality_score, judge_error) = judge_outcome(config, judged);

    let self_verification_enabled = matches!(routing_tier, RoutingTier::DeepResearch);

    // ── (k) Citation audit stage ──────────────────────────────────────────────
    // Set status → auditing_citations before citation audit computation.
    set_session_stage(db, session_id, ResearchStage::AuditingCitations).await;

    // ── (l) Optional CoVE-style self-verification & closed-loop repair ────────
    let self_verification =
        if self_verification_enabled && !answer.is_empty() && !all_hits.is_empty() {
            report_progress("Running self-verification step...".to_string(), Some(0.95));
            let mut sv = run_self_verification(
                &query.query,
                &answer,
                &all_hits,
                config.llm_endpoint.as_deref(),
                config.api_key.as_deref(),
                resolved_llm.synthesis_model.as_str(),
            )
            .await;
            if sv.critical_inconsistency {
                report_progress(
                    "Repairing synthesis inconsistencies...".to_string(),
                    Some(0.97),
                );
                if let Some(repaired) = repair_inconsistent_synthesis(
                    &query.query,
                    &answer,
                    &all_hits,
                    &claim_verdicts,
                    config.llm_endpoint.as_deref(),
                    config.api_key.as_deref(),
                    resolved_llm.synthesis_model.as_str(),
                    config.synthesis_max_tokens,
                )
                .await
                {
                    answer = repaired;
                    sv.critical_inconsistency = false;
                }
            }
            Some(sv)
        } else {
            None
        };

    // ── (m) Compute CompetenceSignal ──────────────────────────────────────────
    let competence = Some(CompetenceSignal::from_verdicts(
        confidence_signal.score,
        quality_score,
        &claim_verdicts,
        // "verified" = we ran NLI classification on at least one claim
        !claim_verdicts.is_empty(),
    ));
    let supported_claim_ids: Vec<u64> = claim_verdicts
        .iter()
        .filter(|verdict| {
            matches!(verdict.verdict, super::super::verifier::Verdict::Supported)
                && verdict.confidence > 0.8
        })
        .map(|verdict| verdict.claim.claim_id)
        .collect();
    let meets_high_bar = quality_score >= 70 && supported_claim_ids.len() >= 3;
    let meets_low_bar = quality_score >= 50 && !supported_claim_ids.is_empty();
    emit_research_event(
        config,
        db,
        ResearchEvent::TelemetryObservation {
            provider: "vox-research".to_string(),
            metric_type: "research_session_completed".to_string(),
            value: (quality_score as f64 / 100.0).clamp(0.0, 1.0),
            session_id: session_id.to_string(),
            recorded_at_ms: now_ms_i64(),
        },
    );
    let citation_audit = audit_citations(&answer, &citations, &claim_verdicts);
    emit_research_event(
        config,
        db,
        ResearchEvent::AggregateComputed {
            provider: "vox-research".to_string(),
            metric_type: "citation_precision".to_string(),
            window_start_ms: now_ms_i64(),
            window_end_ms: now_ms_i64(),
            value: citation_audit.precision,
            sample_count: citation_audit.checked_citations as u64,
            session_id: session_id.to_string(),
        },
    );
    if let Some(self_verification) = &self_verification {
        emit_research_event(
            config,
            db,
            ResearchEvent::TelemetryObservation {
                provider: resolved_llm.synthesis_model.clone(),
                metric_type: "self_verification_reliability".to_string(),
                value: if self_verification.critical_inconsistency {
                    0.0
                } else {
                    1.0
                },
                session_id: session_id.to_string(),
                recorded_at_ms: now_ms_i64(),
            },
        );
    }

    let corroboration_counts = compute_corroboration_counts(&citations, &claim_verdicts);

    let confidence = confidence_signal.score as f64;
    let low_grounding_evidence = confidence < 0.35;

    // The whole run's provider outcomes and final Tavily credits — read only
    // now, after every search (waves 2..N included). `into_retrieval_log`
    // consumes the registry, so reading it any earlier does not compile.
    let provider_name = registry.primary_name().to_string();
    let (providers, tavily_credits) = registry.into_retrieval_log();
    let diagnostics = RetrievalDiagnostics {
        providers,
        tavily_credits,
        ..diagnostics
    };

    let metadata = ResearchMetadata {
        session_id,
        duration_ms: start.elapsed().as_millis() as u64,
        provider: provider_name,
        routing_tier,
        confidence,
        subquery_count: plan.subqueries.len(),
        source_count: all_hits.len(),
        claim_verdicts: claim_verdicts.clone(),
        retrieval_diagnostics: diagnostics,
        quality_score,
        planner_degraded: plan.planner_degraded,
        competence,
        self_verification,
        citation_audit: Some(citation_audit),
        corroboration_counts,
        wave_count: wave_plan.as_ref().map(|w| w.current_wave).unwrap_or(1),
        wave_stability: wave_plan.as_ref().map(|w| w.compute_stability()),
        wave_metrics: wave_tracker.metrics,
        low_grounding_evidence,
        subqueries: plan.subqueries.clone(),
        // The candidate that actually produced `answer` — not necessarily
        // `resolved_llm.synthesis_model`, since `chat_with_cascade` may fall
        // through to a different candidate. Under a pin (`VOX_MODEL_FORCE`)
        // this equals the pin, because the cascade collapses to one candidate.
        synthesis_model: winning_synthesis_model,
        judge_error,
        served_from_cache: false,
        claims_extracted_count,
        claims_verified_count,
        usage: super::super::metering::snapshot(),
    };

    let mut result = ResearchResult {
        answer,
        sources: all_hits,
        citations,
        research_metadata: metadata,
    };

    if meets_high_bar || meets_low_bar {
        let finding_candidate = finding_candidate_from_research_result(&result);
        let finding_id = finding_candidate.candidate_id.clone();
        let finding_candidate_json = serde_json::to_value(&finding_candidate).ok();
        emit_research_event(
            config,
            db,
            ResearchEvent::FindingCandidateProposed {
                finding_id,
                claim_ids: supported_claim_ids,
                worthiness_score: (quality_score as f64 / 100.0).clamp(0.0, 1.0),
                session_id: session_id.to_string(),
                finding_candidate: finding_candidate_json,
            },
        );
        if let Some(db) = db
            && let Err(e) = persist_finding_candidate_from_research(&result, db).await
        {
            tracing::warn!(session_id, error = %e, "discovery_bridge_persist_failed");
        }
    }

    refresh_run_totals(&mut result.research_metadata, start);
    // Set status → persisting_artifact before artifact store.
    set_session_stage(db, session_id, ResearchStage::PersistingArtifact).await;
    if let Some(db) = db
        && session_id > 0
    {
        let report_markdown = render_research_report_markdown(&query, &plan, &result);
        let artifact = ResearchRunArtifact {
            schema_version: 1,
            query: query.clone(),
            plan: plan.clone(),
            result: result.clone(),
            report_markdown: report_markdown.clone(),
        };
        if let Ok(artifact_json) = serde_json::to_string(&artifact) {
            let _ = db
                .store_research_artifact(session_id, &artifact_json, &report_markdown)
                .await;
        }
        let session_label = format!("research_session:{session_id}");
        let (tagged_memory_content, mem_meta) =
            tag_research_memory_provenance(&report_markdown, &query.query, &result);
        let _ = db
            .save_memory(vox_db::SaveMemoryParams {
                agent_id: "vox-research",
                session_id: &session_label,
                memory_type: "research_result",
                content: &tagged_memory_content,
                metadata: Some(&mem_meta),
                importance: (result.research_metadata.quality_score as f64 / 100.0).clamp(0.1, 1.0),
                vcs_snapshot_id: None,
            })
            .await;

        let usage = &result.research_metadata.usage;
        let cost_domain = match query.domain_mode {
            ResearchDomainMode::General => "general",
            ResearchDomainMode::Shopping => "shopping",
            ResearchDomainMode::CodeGen => "codegen",
            ResearchDomainMode::Scholarly => "scholarly",
        };
        let _ = db
            .insert_scientia_cost_telemetry(
                "vox-research",
                &session_label,
                "vox-workspace",
                cost_domain,
                Some(&result.research_metadata.provider),
                Some(&result.research_metadata.synthesis_model),
                Some(usage.prompt_tokens as i64),
                Some(usage.completion_tokens as i64),
                usage.cost_usd,
                Some(&mem_meta),
            )
            .await;
    }

    refresh_run_totals(&mut result.research_metadata, start);
    // Set status → completed after all work is done.
    set_session_stage(db, session_id, ResearchStage::Completed).await;

    if persist_enabled
        && session_id > 0
        && result_cache_enabled(config)
        && let Some(db) = db
    {
        research_cache_store(&query, &result, db, config).await;
    }

    Ok(result)
}

/// Wrap a run failure with the provider log gathered so far and the sources
/// kept at that point (see [`ResearchRunFailure`]); the error text callers see
/// is unchanged.
fn failed_with_provider_log(
    error: anyhow::Error,
    registry: ProviderRegistry,
    sources: Vec<ResearchHit>,
) -> anyhow::Error {
    let (providers, tavily_credits) = registry.into_retrieval_log();
    anyhow::Error::new(ResearchRunFailure {
        error,
        providers,
        tavily_credits,
        sources,
    })
}

/// Re-reads run duration and metered usage so they include work done after
/// the metadata was first built (finding and artifact persistence).
fn refresh_run_totals(metadata: &mut ResearchMetadata, start: Instant) {
    metadata.duration_ms = start.elapsed().as_millis() as u64;
    metadata.usage = super::super::metering::snapshot();
}

/// Best-effort stage status update. Errors are logged and swallowed so a
/// transient DB failure never aborts the research pipeline.
async fn set_session_stage(db: Option<&Codex>, session_id: i64, stage: ResearchStage) {
    if session_id <= 0 {
        return;
    }
    if let Some(db) = db
        && let Err(e) = db
            .update_research_session_status(session_id, stage.as_str())
            .await
    {
        tracing::warn!(
            session_id,
            stage = stage.as_str(),
            error = %e,
            "research_stage_update_failed"
        );
    }
}

/// Weights each `Supported` claim's contribution to the gate's citation
/// coverage signal by how stable its verdict was across LLM resamples — a
/// claim that flipped between Supported/Contested across resamples
/// (low `resample_stability`) counts for less than one that was
/// consistently Supported, rather than every Supported verdict counting
/// identically regardless of reliability.
fn weighted_supported_claim_score(verdicts: &[super::super::verifier::ClaimVerdict]) -> f32 {
    verdicts
        .iter()
        .filter(|v| matches!(v.verdict, super::super::verifier::Verdict::Supported))
        .map(|v| v.resample_stability as f32)
        .sum()
}

fn dedupe_hits_by_url(hits: &mut Vec<ResearchHit>) {
    let mut seen = std::collections::HashSet::new();
    hits.retain(|hit| seen.insert(hit.url.clone()));
}

/// LLM telemetry session for the run: the trial run id when set, else today's rule.
fn run_session_label(config: &ResearchConfig, session_id: i64, session_key: String) -> String {
    match &config.trial_run_label {
        Some(label) => label.clone(),
        None if session_id > 0 => format!("research_session:{session_id}"),
        None => session_key,
    }
}

/// Whether the result cache is read and written for this run.
fn result_cache_enabled(config: &ResearchConfig) -> bool {
    !config.bypass_result_cache
}

/// A judge failure is Missing: quality 0 plus the error, never the configured fallback score.
fn judge_outcome(_config: &ResearchConfig, result: Result<i32, String>) -> (i32, Option<String>) {
    match result {
        Ok(score) => (score, None),
        Err(e) => (0, Some(e)),
    }
}

/// The content-bearing event bridge writes query/claim JSON into `research_metrics`; trial runs must not (D-12).
pub fn content_metrics_bridge_enabled(config: &ResearchConfig) -> bool {
    config.trial_run_label.is_none()
}

fn emit_research_event(config: &ResearchConfig, db: Option<&Codex>, event: ResearchEvent) {
    if let Some(emitter) = config.event_emitter.as_ref() {
        emitter.emit(event.clone());
    }
    if let Some(db) = db
        && content_metrics_bridge_enabled(config)
    {
        crate::research::spawn_persist_research_event_for_metrics(db.clone(), event);
    }
}

#[inline(never)]
pub async fn resolved_search_policy_for_research_run(
    db: Option<&Codex>,
    config: &ResearchConfig,
) -> SearchPolicy {
    let mut policy = config.search_policy.clone();
    let feedback = if let Some(fb) = config.search_policy_feedback {
        Some(fb)
    } else if let Some(db) = db {
        crate::research::load_rolling_search_policy_feedback(db).await
    } else {
        None
    };
    if let Some(fb) = feedback {
        policy = policy.with_scientia_feedback(fb);
    }
    if let Some(db) = db {
        if let Ok(penalties) = db.get_domain_penalties().await {
            policy.domain_penalties.extend(penalties);
        }
        if let Ok(blacklist) = db.get_blacklisted_domains().await {
            policy.blacklisted_domains.extend(blacklist);
        }
    }
    policy
}

fn extract_referenced_citation_indices(
    answer: &str,
    max_citations: usize,
) -> std::collections::BTreeSet<usize> {
    let mut out = std::collections::BTreeSet::new();
    if max_citations == 0 || answer.is_empty() {
        return out;
    }
    let bytes = answer.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let mut j = i + 1;
            let mut aborted = false;
            while j < bytes.len() {
                if bytes[j] == b']' {
                    break;
                }
                if bytes[j] == b'[' || bytes[j] == b'\n' || bytes[j] == b'\r' {
                    aborted = true;
                    break;
                }
                j += 1;
            }
            if !aborted && j < bytes.len() && bytes[j] == b']' {
                let inner = answer[i + 1..j].trim();
                if !inner.is_empty()
                    && inner.chars().all(|c| {
                        c.is_ascii_digit()
                            || c.is_ascii_whitespace()
                            || matches!(c, ',' | ';' | '-' | '\u{2013}')
                    })
                {
                    for part in inner.split([',', ';']) {
                        let part = part.trim();
                        if part.is_empty() {
                            continue;
                        }
                        if let Some((a, b)) = part.split_once(['-', '\u{2013}']) {
                            if let (Ok(lo), Ok(hi)) =
                                (a.trim().parse::<usize>(), b.trim().parse::<usize>())
                                && lo >= 1
                                && lo <= hi
                                && hi - lo <= 64
                            {
                                for n in lo..=hi.min(max_citations) {
                                    out.insert(n - 1);
                                }
                            }
                        } else if let Ok(n) = part.parse::<usize>()
                            && n >= 1
                            && n - 1 < max_citations
                        {
                            out.insert(n - 1);
                        }
                    }
                }
                i = j + 1;
                continue;
            } else if aborted && j < bytes.len() && bytes[j] == b'[' {
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn audit_citations(
    answer: &str,
    citations: &[Citation],
    verdicts: &[super::super::verifier::ClaimVerdict],
) -> CitationAuditResult {
    let referenced = extract_referenced_citation_indices(answer, citations.len());
    let indices_to_check: Vec<usize> = if referenced.is_empty() {
        (0..citations.len()).collect()
    } else {
        referenced.into_iter().collect()
    };
    let mut unsupported_citation_indices = Vec::new();
    let mut supports = Vec::new();
    for &idx in &indices_to_check {
        let citation = &citations[idx];
        let mut citation_supported = false;
        for verdict in verdicts {
            let mut matched_this_verdict = false;
            for span in &verdict.evidence_spans {
                if span.source_id == citation.source_id
                    && span.span_type == super::super::verifier::SpanType::Supporting
                    && quote_overlaps(&citation.snippet, &span.text)
                {
                    citation_supported = true;
                    matched_this_verdict = true;
                    supports.push(ClaimSupport {
                        claim_id: verdict.claim.claim_id,
                        citation_source_id: citation.source_id,
                        quote: span.text.clone(),
                        support_type: span.span_type,
                    });
                }
            }
            if !matched_this_verdict
                && matches!(verdict.verdict, super::super::verifier::Verdict::Supported)
            {
                let (score, has_conflict) = super::super::verifier::lexical_containment_score(
                    &verdict.claim.text,
                    &citation.snippet,
                );
                if !has_conflict && score >= 0.55 {
                    citation_supported = true;
                    supports.push(ClaimSupport {
                        claim_id: verdict.claim.claim_id,
                        citation_source_id: citation.source_id,
                        quote: citation.snippet.clone(),
                        support_type: super::super::verifier::SpanType::Supporting,
                    });
                }
            }
        }
        if !citation_supported {
            unsupported_citation_indices.push(idx);
        }
    }
    let checked_citations = indices_to_check.len();
    let supported_citations = checked_citations - unsupported_citation_indices.len();
    CitationAuditResult {
        checked_citations,
        supported_citations,
        unsupported_citation_indices,
        precision: if checked_citations == 0 {
            1.0
        } else {
            supported_citations as f64 / checked_citations as f64
        },
        supports,
    }
}

fn has_human_approved_primary_evidence(result: &ResearchResult) -> bool {
    !result.sources.is_empty()
        && result.sources.iter().any(|s| {
            s.raw_content.contains("[origin:human_approved_primary]")
                || s.snippet.contains("[origin:human_approved_primary]")
                || s.url.starts_with("vox://attested/")
        })
}

pub(crate) fn tag_research_memory_provenance(
    report_markdown: &str,
    query_text: &str,
    result: &ResearchResult,
) -> (String, String) {
    let origin = if has_human_approved_primary_evidence(result) {
        "human_approved_primary"
    } else {
        "untrusted_synthesis"
    };
    let tagged_content = if origin == "untrusted_synthesis"
        && !report_markdown.contains("[origin:untrusted_synthesis]")
    {
        format!("[origin:untrusted_synthesis]\n{report_markdown}")
    } else {
        report_markdown.to_string()
    };
    let mem_meta = serde_json::json!({
        "query": query_text,
        "origin": origin,
        "quality_score": result.research_metadata.quality_score,
        "confidence": result.research_metadata.confidence,
        "source_count": result.sources.len(),
    })
    .to_string();
    (tagged_content, mem_meta)
}

/// For each verified claim, counts the number of distinct-domain citations
/// whose evidence spans support it (see `vox_search::corroboration`) — a
/// domain-agnostic trust fallback for hits with no DOI/academic venue
/// signal. Mirrors `audit_citations`'s evidence-span matching: a citation
/// counts as supporting a claim when it has a `Supporting`-type evidence
/// span with a matching `source_id` for that claim.
///
/// Excludes `untrusted_synthesis` memory entries so model-generated prior
/// research cannot self-corroborate future research waves (VERI-04).
pub(crate) fn compute_corroboration_counts(
    citations: &[Citation],
    verdicts: &[super::super::verifier::ClaimVerdict],
) -> Vec<(u64, usize)> {
    verdicts
        .iter()
        .map(|verdict| {
            let supporting_source_ids: std::collections::HashSet<i64> = verdict
                .evidence_spans
                .iter()
                .filter(|span| span.span_type == super::super::verifier::SpanType::Supporting)
                .map(|span| span.source_id)
                .collect();
            let eligible_supporting_citations: Vec<&Citation> = citations
                .iter()
                .filter(|citation| {
                    supporting_source_ids.contains(&citation.source_id)
                        && !super::web_gather::is_untrusted_synthesis_citation(citation)
                })
                .collect();
            let hits: Vec<vox_search::corroboration::CorroboratingHit> =
                eligible_supporting_citations
                    .iter()
                    .map(|citation| vox_search::corroboration::CorroboratingHit {
                        url: citation.url.clone(),
                        supports_claim: true,
                    })
                    .collect();
            let mut count = vox_search::corroboration::count_corroboration(
                &verdict.claim.claim_id.to_string(),
                &hits,
            )
            .count();
            // Preserve honest domain corroboration count: if zero distinct web domains were verified,
            // report 0 or the citation hit count without forging multi-domain corroboration.
            // Never allow untrusted_synthesis memory citations to inflate corroboration to 1.
            let has_non_tainted_support = if citations.is_empty() {
                verdict.supporting_count > 0
            } else {
                !eligible_supporting_citations.is_empty()
            };
            if count == 0
                && verdict.verdict == super::super::verifier::Verdict::Supported
                && has_non_tainted_support
            {
                count = verdict.supporting_count.min(1);
            }
            (verdict.claim.claim_id, count)
        })
        .collect()
}

fn quote_overlaps(citation_snippet: &str, quote: &str) -> bool {
    let snippet = citation_snippet.to_ascii_lowercase();
    let quote = quote.to_ascii_lowercase();
    if quote.len() >= 24 && snippet.contains(quote.trim()) {
        return true;
    }
    quote
        .split_whitespace()
        .filter(|token| token.len() >= 4)
        .filter(|token| snippet.contains(*token))
        .take(3)
        .count()
        >= 3
}

fn now_ms_i64() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

/// Search context for a run given a DB but no caller context: the repo's own memory
/// layout under `cwd`, as `vox research` and `vox memory search` resolve it.
fn fallback_search_ctx(db: &Codex, cwd: std::path::PathBuf) -> SearchRuntimeContext {
    let mem = vox_orchestrator::MemoryConfig::default();
    SearchRuntimeContext::new(
        cwd.clone(),
        Some(std::sync::Arc::new(db.clone())),
        cwd.join(&mem.log_dir),
        cwd.join(&mem.memory_md_path),
    )
}

fn render_research_report_markdown(
    query: &ResearchQuery,
    plan: &ResearchPlan,
    result: &ResearchResult,
) -> String {
    let mut out = String::new();
    out.push_str("# Research Report\n\n");
    out.push_str("## Query\n\n");
    out.push_str(&query.query);
    out.push_str("\n\n## Answer\n\n");
    out.push_str(result.answer.trim());
    out.push_str("\n\n## Research Plan\n\n");
    for subquery in &plan.subqueries {
        out.push_str("- ");
        out.push_str(subquery);
        out.push('\n');
    }
    out.push_str("\n## Sources\n\n");
    if result.sources.is_empty() {
        out.push_str("- No sources were retrieved.\n");
    } else {
        for (idx, source) in result.sources.iter().enumerate() {
            out.push_str(&format!(
                "- [{}] {} — {} (score {:.3})\n",
                idx + 1,
                source.title,
                source.url,
                source.score
            ));
        }
    }
    out.push_str("\n## Claim Ledger\n\n");
    if result.research_metadata.claim_verdicts.is_empty() {
        out.push_str("- No verified claims were produced for this run.\n");
    } else {
        for verdict in &result.research_metadata.claim_verdicts {
            out.push_str(&format!(
                "- {} — {} ({:.2})\n",
                verdict.claim.text, verdict.verdict, verdict.confidence
            ));
        }
    }
    out.push_str("\n## Citation Audit\n\n");
    if let Some(audit) = &result.research_metadata.citation_audit {
        out.push_str(&format!(
            "- Precision: {:.3}\n- Checked citations: {}\n- Supported citations: {}\n",
            audit.precision, audit.checked_citations, audit.supported_citations
        ));
        if !audit.unsupported_citation_indices.is_empty() {
            out.push_str(&format!(
                "- Unsupported citation indices: {:?}\n",
                audit.unsupported_citation_indices
            ));
        }
    } else {
        out.push_str("- Citation audit was not run.\n");
    }
    out.push_str("\n## Diagnostics\n\n");
    out.push_str(&format!(
        "- Routing tier: {:?}\n- Sources: {}\n- Quality score: {}\n",
        result.research_metadata.routing_tier,
        result.sources.len(),
        result.research_metadata.quality_score
    ));
    out
}

/// Fast lane runs no LLM planner, but its single subquery still goes through the keyword
/// condenser: a long conversational prompt sent verbatim matches unrelated pages.
fn fast_lane_plan(query: &ResearchQuery) -> ResearchPlan {
    passthrough_plan(query, false)
}

/// Appends warm-seeded hits from an earlier continuum tier into `all_hits`, skipping hits
/// that have already been collected with an identical URL and higher or equal score.
fn merge_warm_seed_hits(all_hits: &mut Vec<ResearchHit>, warm_seed_hits: Vec<ResearchHit>) {
    for hit in warm_seed_hits {
        if hit.url.trim().is_empty() && hit.snippet.trim().is_empty() {
            continue;
        }
        if let Some(existing) = all_hits.iter_mut().find(|h| h.url == hit.url) {
            if hit.score > existing.score {
                *existing = hit;
            }
        } else {
            all_hits.push(hit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::verifier::{EvidenceSpan, SpanType, Verdict};
    use super::*;

    #[test]
    fn merge_warm_seed_hits_preserves_and_deduplicates_by_highest_score() {
        let mut all_hits = vec![ResearchHit {
            url: "https://docs.rs/vox".to_string(),
            title: "Docs".to_string(),
            snippet: "old".to_string(),
            score: 0.5,
            http_status: 200,
            trust_score: 0.5,
            raw_content: String::new(),
        }];
        let seeds = vec![
            ResearchHit {
                url: "https://docs.rs/vox".to_string(),
                title: "Docs".to_string(),
                snippet: "higher-score warm hit".to_string(),
                score: 0.9,
                http_status: 200,
                trust_score: 0.9,
                raw_content: String::new(),
            },
            ResearchHit {
                url: "https://arxiv.org/abs/2501.00001".to_string(),
                title: "Paper".to_string(),
                snippet: "new seed".to_string(),
                score: 0.85,
                http_status: 200,
                trust_score: 0.85,
                raw_content: String::new(),
            },
        ];
        merge_warm_seed_hits(&mut all_hits, seeds);
        assert_eq!(all_hits.len(), 2);
        assert_eq!(all_hits[0].snippet, "higher-score warm hit");
        assert_eq!(all_hits[1].url, "https://arxiv.org/abs/2501.00001");
    }

    #[test]
    fn domain_modes_wire_subqueries_and_synthesis_for_all_variants() {
        let mut subqueries = vec!["base".to_string()];
        super::super::domain_modes::extend_domain_subqueries(
            ResearchDomainMode::Scholarly,
            "socrates crag",
            &mut subqueries,
        );
        assert!(subqueries.len() > 1);
        assert!(
            super::super::domain_modes::decorate_synthesis_query(
                ResearchDomainMode::Scholarly,
                "socrates crag"
            )
            .contains("SCHOLARLY LITERATURE")
        );
    }

    fn fast_query(text: &str) -> ResearchQuery {
        ResearchQuery {
            query: text.to_string(),
            scope: ResearchScope::Web,
            max_sources: 5,
            persist_to_docs: false,
            verify_claims: false,
            site_scope: None,
            domain_mode: Default::default(),
            waves: 1,
            lane: vox_search::policy::ResearchLane::Fast,
        }
    }

    #[tokio::test]
    async fn fallback_search_ctx_reads_repo_memory_not_the_system_temp_dir() {
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("memory db");
        let cwd = std::path::PathBuf::from("/work/repo");
        let ctx = fallback_search_ctx(&db, cwd.clone());
        let mem = vox_orchestrator::MemoryConfig::default();
        // The memory corpus is walked recursively; the system temp dir can hold
        // hundreds of thousands of entries and stalled every DB-backed run.
        assert!(!ctx.memory_log_dir.starts_with(std::env::temp_dir()));
        assert_eq!(ctx.memory_log_dir, cwd.join(&mem.log_dir));
        assert_eq!(ctx.memory_md_path, cwd.join(&mem.memory_md_path));
        assert_eq!(ctx.repo_root, cwd);
        assert!(ctx.db.is_some());
    }

    #[test]
    fn fast_lane_plan_condenses_long_prompt_and_keeps_original() {
        let long = "Find all high-value sources of data for events in Tucson that are updated \
                    regularly so that I can build an aggregator app modeled after nerdyorkcity";
        let plan = fast_lane_plan(&fast_query(long));
        assert_eq!(plan.original_query, long);
        assert_eq!(plan.subqueries.len(), 1);
        let sub = &plan.subqueries[0];
        assert_ne!(
            sub, long,
            "fast lane must not send the raw prompt to web search"
        );
        assert!(sub.split_whitespace().count() <= 8, "{sub}");
        assert!(sub.contains("Tucson"), "{sub}");
        assert!(!plan.planner_degraded);
    }

    #[test]
    fn fast_lane_plan_passes_short_query_through() {
        let plan = fast_lane_plan(&fast_query("tucson tech events"));
        assert_eq!(plan.subqueries, vec!["tucson tech events".to_string()]);
    }

    fn sample_metadata() -> ResearchMetadata {
        ResearchMetadata {
            session_id: 1,
            duration_ms: 10,
            provider: "test".to_string(),
            routing_tier: RoutingTier::Direct,
            confidence: 0.5,
            subquery_count: 1,
            source_count: 0,
            claim_verdicts: vec![],
            retrieval_diagnostics: RetrievalDiagnostics::default(),
            quality_score: 50,
            planner_degraded: false,
            competence: None,
            self_verification: None,
            citation_audit: None,
            corroboration_counts: vec![],
            wave_count: 1,
            wave_stability: None,
            wave_metrics: Vec::new(),
            low_grounding_evidence: false,
            subqueries: vec![],
            synthesis_model: String::new(),
            judge_error: None,
            served_from_cache: false,
            claims_extracted_count: 0,
            claims_verified_count: 0,
            usage: Default::default(),
        }
    }

    #[tokio::test]
    async fn run_totals_include_work_after_metadata_was_built() {
        let start = Instant::now();
        let metadata = crate::research::metering::scope(async {
            let mut metadata = sample_metadata();
            metadata.duration_ms = 0;
            // drift-allow(duplicate-numeric-literal): test delay
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            crate::research::metering::meter_failure();
            refresh_run_totals(&mut metadata, start);
            metadata
        })
        .await;
        assert!(metadata.duration_ms >= 5, "{}", metadata.duration_ms);
        assert_eq!(metadata.usage.failed_llm_calls, 1);
    }

    #[test]
    fn research_run_artifact_matches_report_schema() {
        let query = ResearchQuery {
            query: "artifact schema smoke".to_string(),
            scope: ResearchScope::Local,
            max_sources: 3,
            persist_to_docs: false,
            verify_claims: false,
            site_scope: None,
            domain_mode: ResearchDomainMode::default(),
            waves: 1,
            lane: vox_search::policy::ResearchLane::Fast,
        };
        let plan = ResearchPlan {
            original_query: query.query.clone(),
            subqueries: vec![query.query.clone()],
            scope: ResearchScope::Local,
            max_sources_per_subquery: 3,
            planner_degraded: false,
        };
        let result = ResearchResult {
            answer: "A concise answer.".to_string(),
            sources: vec![],
            citations: vec![],
            research_metadata: sample_metadata(),
        };
        let report_markdown = render_research_report_markdown(&query, &plan, &result);
        let artifact = ResearchRunArtifact {
            schema_version: 1,
            query,
            plan,
            result,
            report_markdown,
        };
        let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/reports/research/artifact.v1.schema.json"
        )))
        .expect("schema parses");
        let value = serde_json::to_value(artifact).expect("artifact serializes");
        let validator = jsonschema::validator_for(&schema).expect("schema compiles");
        validator.validate(&value).expect("artifact validates");
    }

    #[test]
    fn citation_audit_requires_quote_backed_support() {
        let citations = vec![Citation {
            source_id: 0,
            url: "repo://doc".to_string(),
            title: "Doc".to_string(),
            snippet: "The system supports durable research artifacts.".to_string(),
            confidence: 0.9,
        }];
        let verdicts = vec![super::super::super::verifier::ClaimVerdict {
            claim: super::super::super::claims::Claim {
                claim_id: 1,
                text: "The system supports durable research artifacts.".to_string(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported,
            confidence: 0.9,
            supporting_count: 1,
            contradicting_count: 0,
            evidence_spans: vec![EvidenceSpan {
                source_id: 0,
                span_start: 4,
                span_end: 41,
                text: "supports durable research artifacts".to_string(),
                span_type: SpanType::Supporting,
            }],
            resample_stability: 1.0,
        }];

        let audit = audit_citations("", &citations, &verdicts);

        assert_eq!(audit.checked_citations, 1);
        assert_eq!(audit.supported_citations, 1);
        assert!(audit.unsupported_citation_indices.is_empty());
        assert_eq!(audit.precision, 1.0);
    }

    #[test]
    fn extract_referenced_citation_indices_parses_markers_and_ignores_non_citations() {
        let answer = "Claim A [2][5] and [1, 3], range [6-7], invalid [0] [99] [INSUFFICIENT_EVIDENCE] [note].";
        let indices = extract_referenced_citation_indices(answer, 8);
        assert_eq!(
            indices.into_iter().collect::<Vec<_>>(),
            vec![0, 1, 2, 4, 5, 6]
        );
    }

    #[test]
    fn audit_citations_scopes_to_referenced_markers_and_credits_lexical_containment() {
        use super::super::super::claims::Claim;
        use super::super::super::verifier::ClaimVerdict;

        let citations = vec![
            Citation {
                source_id: 0,
                url: "https://example.com/1".into(),
                title: "Uncited 1".into(),
                snippet: "Unrelated gardening notes.".into(),
                confidence: 0.9,
            },
            Citation {
                source_id: 1,
                url: "https://example.com/2".into(),
                title: "Cited 2".into(),
                snippet: "Vox routes synthesis with separate reasoning budgets.".into(),
                confidence: 0.9,
            },
            Citation {
                source_id: 2,
                url: "https://example.com/3".into(),
                title: "Uncited 3".into(),
                snippet: "Completely unused source.".into(),
                confidence: 0.8,
            },
            Citation {
                source_id: 3,
                url: "https://example.com/4".into(),
                title: "Cited 4".into(),
                snippet:
                    "OpenRouter reasoning.max_tokens prevents thinking tokens from starving output."
                        .into(),
                confidence: 0.85,
            },
        ];
        // Verdict 1 has an explicit span on source 1; Verdict 2 is Supported without a span on source 3
        // (simulating a hit outside the claim's top-k evidence_spans) so lexical containment >= 0.55 credits it.
        let verdicts = vec![
            ClaimVerdict {
                claim: Claim {
                    claim_id: 10,
                    text: "Vox routes synthesis with separate reasoning budgets.".into(),
                    is_numeric: false,
                    is_recent: false,
                    is_named_event: false,
                    salience_score: 0.9,
                },
                verdict: Verdict::Supported,
                confidence: 0.95,
                supporting_count: 1,
                contradicting_count: 0,
                evidence_spans: vec![EvidenceSpan {
                    source_id: 1,
                    span_start: 0,
                    span_end: 50,
                    text: "Vox routes synthesis with separate reasoning budgets.".into(),
                    span_type: SpanType::Supporting,
                }],
                resample_stability: 1.0,
            },
            ClaimVerdict {
                claim: Claim {
                    claim_id: 11,
                    text: "OpenRouter reasoning.max_tokens prevents thinking tokens from starving output."
                        .into(),
                    is_numeric: false,
                    is_recent: false,
                    is_named_event: false,
                    salience_score: 0.85,
                },
                verdict: Verdict::Supported,
                confidence: 0.9,
                supporting_count: 1,
                contradicting_count: 0,
                evidence_spans: vec![],
                resample_stability: 1.0,
            },
        ];

        let answer = "Synthesis separates reasoning budgets [2, 4] cleanly.";
        let audit = audit_citations(answer, &citations, &verdicts);
        assert_eq!(audit.checked_citations, 2);
        assert_eq!(audit.supported_citations, 2);
        assert!(audit.unsupported_citation_indices.is_empty());
        assert_eq!(audit.precision, 1.0);
    }

    #[test]
    fn audit_citations_rejects_conflicting_lexical_overlap_snippet() {
        use super::super::super::claims::Claim;
        use super::super::super::verifier::ClaimVerdict;

        let citations = vec![Citation {
            source_id: 0,
            url: "https://example.com/negated".into(),
            title: "Negated".into(),
            snippet: "OpenRouter reasoning.max_tokens does not prevent thinking tokens from starving output.".into(),
            confidence: 0.9,
        }];
        let verdicts = vec![ClaimVerdict {
            claim: Claim {
                claim_id: 12,
                text:
                    "OpenRouter reasoning.max_tokens prevents thinking tokens from starving output."
                        .into(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.9,
            },
            verdict: Verdict::Supported,
            confidence: 0.95,
            supporting_count: 1,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 1.0,
        }];

        let audit = audit_citations("Claim [1].", &citations, &verdicts);
        assert_eq!(audit.checked_citations, 1);
        assert_eq!(audit.supported_citations, 0);
        assert_eq!(audit.unsupported_citation_indices, vec![0]);
        assert_eq!(audit.precision, 0.0);
    }

    #[test]
    fn corroboration_counts_reflect_distinct_supporting_domains() {
        use super::super::super::claims::Claim;
        use super::super::super::verifier::ClaimVerdict;

        // claim-1: two supporting citations on distinct domains -> count 2.
        // claim-2: one supporting citation -> count 1.
        let citations = vec![
            Citation {
                source_id: 0,
                url: "https://reuters.com/a".to_string(),
                title: "Reuters".to_string(),
                snippet: "s".to_string(),
                confidence: 0.9,
            },
            Citation {
                source_id: 1,
                url: "https://apnews.com/b".to_string(),
                title: "AP".to_string(),
                snippet: "s".to_string(),
                confidence: 0.9,
            },
            Citation {
                source_id: 2,
                url: "https://example.com/c".to_string(),
                title: "Example".to_string(),
                snippet: "s".to_string(),
                confidence: 0.9,
            },
        ];
        let make_verdict = |claim_id: u64, source_ids: Vec<i64>| ClaimVerdict {
            claim: Claim {
                claim_id,
                text: format!("claim {claim_id}"),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported,
            confidence: 0.9,
            supporting_count: source_ids.len(),
            contradicting_count: 0,
            evidence_spans: source_ids
                .into_iter()
                .map(|source_id| EvidenceSpan {
                    source_id,
                    span_start: 0,
                    span_end: 1,
                    text: "t".to_string(),
                    span_type: SpanType::Supporting,
                })
                .collect(),
            resample_stability: 1.0,
        };
        let verdicts = vec![make_verdict(1, vec![0, 1]), make_verdict(2, vec![2])];

        let counts = compute_corroboration_counts(&citations, &verdicts);

        assert_eq!(counts, vec![(1, 2), (2, 1)]);
    }

    #[test]
    fn uncorroborated_supported_claim_does_not_inflate_to_two() {
        use super::super::super::claims::Claim;
        use super::super::super::verifier::ClaimVerdict;

        let citations = vec![];
        let verdict = ClaimVerdict {
            claim: Claim {
                claim_id: 42,
                text: "Uncorroborated supported claim".to_string(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported,
            confidence: 0.9,
            supporting_count: 1,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 1.0,
        };

        let counts = compute_corroboration_counts(&citations, &[verdict]);
        assert_eq!(
            counts,
            vec![(42, 1)],
            "must not inflate to 2 when zero distinct domains match"
        );
    }

    #[test]
    fn supported_claim_weighted_by_resample_stability() {
        use super::super::super::claims::Claim;
        use super::super::super::verifier::ClaimVerdict;

        let stable_claim = ClaimVerdict {
            claim: Claim {
                claim_id: 1,
                text: "Stable claim".to_string(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported,
            confidence: 0.9,
            supporting_count: 3,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 1.0,
        };
        let flaky_claim = ClaimVerdict {
            claim: Claim {
                claim_id: 2,
                text: "Flaky claim".to_string(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported,
            confidence: 0.6,
            supporting_count: 1,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 0.34,
        };

        let weighted_stable = weighted_supported_claim_score(&[stable_claim]);
        let weighted_flaky = weighted_supported_claim_score(&[flaky_claim]);

        assert!(
            weighted_stable > weighted_flaky,
            "a stable-verdict claim must contribute more to the gate than a flaky one"
        );
        assert_eq!(weighted_stable, 1.0);
        assert_eq!(weighted_flaky, 0.34);
    }

    fn trial_config(label: &str) -> ResearchConfig {
        ResearchConfig {
            trial_run_label: Some(label.to_string()),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn trial_label_reaches_llm_telemetry_session() {
        use super::super::super::metering;
        let cfg = trial_config("run-abc");
        let tagged = metering::scope(async {
            metering::set_run_session(run_session_label(&cfg, 42, "key".into()));
            let mut candidates = vec![vox_actor_runtime::llm::LlmConfig::ollama("m")];
            metering::tag_candidates(&mut candidates);
            candidates
        })
        .await;
        assert_eq!(tagged[0].telemetry_session_id.as_deref(), Some("run-abc"));
    }

    #[test]
    fn session_label_unchanged_without_trial() {
        let cfg = ResearchConfig::default();
        assert_eq!(
            run_session_label(&cfg, 42, "key".into()),
            "research_session:42"
        );
        assert_eq!(run_session_label(&cfg, 0, "k".into()), "k");
    }

    #[test]
    fn bypass_disables_result_cache() {
        let mut cfg = ResearchConfig::default();
        assert!(result_cache_enabled(&cfg));
        cfg.bypass_result_cache = true;
        assert!(!result_cache_enabled(&cfg));
    }

    #[test]
    fn judge_error_is_missing() {
        let cfg = ResearchConfig {
            fallback_quality_score: 40,
            ..Default::default()
        };
        assert_eq!(
            judge_outcome(&cfg, Err("boom".into())),
            (0, Some("boom".into()))
        );
        assert_eq!(judge_outcome(&cfg, Ok(73)), (73, None));
    }

    const CANARY: &str = "canary-claim-text-7f3a";

    fn candidate_event(session: i64) -> ResearchEvent {
        ResearchEvent::FindingCandidateProposed {
            finding_id: "f-1".into(),
            claim_ids: vec![1],
            worthiness_score: 0.9,
            session_id: session.to_string(),
            finding_candidate: Some(serde_json::json!({ "claim": CANARY })),
        }
    }

    fn started_event(session: i64) -> ResearchEvent {
        ResearchEvent::TelemetryObservation {
            provider: "unit".into(),
            metric_type: "research_started".into(),
            value: 1.0,
            session_id: session.to_string(),
            recorded_at_ms: 1,
        }
    }

    /// Polls up to 2 s until `metric` has at least one row for `session`.
    async fn wait_for_metric(db: &Codex, session: i64, metric: &str) -> Vec<Option<String>> {
        let deadline = Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let rows = db
                .list_research_metrics_by_session(&session.to_string(), Some(metric), 10)
                .await
                .expect("list");
            if !rows.is_empty() || Instant::now() >= deadline {
                return rows.into_iter().map(|r| r.3).collect();
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    }

    async fn memory_db_with_session() -> (Codex, i64) {
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("memory db");
        let sid = db
            .create_research_session("bridge:test", "q")
            .await
            .expect("session");
        (db, sid)
    }

    #[tokio::test]
    async fn trial_run_skips_content_metrics_bridge() {
        let (db, sid) = memory_db_with_session().await;
        let trial = trial_config("run-abc");
        assert!(!content_metrics_bridge_enabled(&trial));
        emit_research_event(&trial, Some(&db), candidate_event(sid));
        // Sentinel through the non-trial path proves the bridge task ran before we assert absence.
        emit_research_event(&ResearchConfig::default(), Some(&db), started_event(sid));
        assert_eq!(wait_for_metric(&db, sid, "research_started").await.len(), 1);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let rows = db
            .list_research_metrics_by_session(
                &sid.to_string(),
                Some("scientia.finding_candidate_proposed"),
                10,
            )
            .await
            .expect("list");
        assert!(rows.is_empty(), "trial run leaked content row: {rows:?}");
    }

    #[tokio::test]
    async fn non_trial_run_keeps_metrics_bridge() {
        let (db, sid) = memory_db_with_session().await;
        let cfg = ResearchConfig::default();
        assert!(content_metrics_bridge_enabled(&cfg));
        emit_research_event(&cfg, Some(&db), candidate_event(sid));
        let rows = wait_for_metric(&db, sid, "scientia.finding_candidate_proposed").await;
        assert_eq!(rows.len(), 1);
        assert!(rows[0].as_deref().is_some_and(|m| m.contains(CANARY)));
    }

    #[test]
    fn tag_research_memory_provenance_marks_untrusted_synthesis_unless_human_approved() {
        let result = ResearchResult {
            answer: "Synthesized conclusion".to_string(),
            sources: vec![],
            citations: vec![],
            research_metadata: sample_metadata(),
        };
        let (tagged_md, meta_json) =
            tag_research_memory_provenance("# Report\n\nBody", "test query", &result);
        assert!(tagged_md.starts_with("[origin:untrusted_synthesis]\n"));
        let parsed: serde_json::Value = serde_json::from_str(&meta_json).expect("valid json");
        assert_eq!(parsed["origin"], "untrusted_synthesis");

        let approved_result = ResearchResult {
            answer: "Approved conclusion".to_string(),
            sources: vec![ResearchHit {
                url: "vox://attested/doc-1".to_string(),
                title: "Attested Primary".to_string(),
                snippet: "[origin:human_approved_primary] Verified".to_string(),
                score: 1.0,
                http_status: 200,
                trust_score: 1.0,
                raw_content: String::new(),
            }],
            citations: vec![],
            research_metadata: sample_metadata(),
        };
        let (approved_md, approved_meta_json) =
            tag_research_memory_provenance("# Report\n\nBody", "test query", &approved_result);
        assert!(!approved_md.contains("[origin:untrusted_synthesis]"));
        let approved_parsed: serde_json::Value =
            serde_json::from_str(&approved_meta_json).expect("valid json");
        assert_eq!(approved_parsed["origin"], "human_approved_primary");
    }
}
