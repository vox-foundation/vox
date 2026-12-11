use super::*;

impl ModelRegistry {
    /// Register candidate entries for Mens 27B quantization tiers and 8B fallback under [`ProviderType::VoxLocal`].
    pub fn register_mens_local_candidates(&mut self) {
        let tiers = [
            ("mens/runs/qwen3_27b_metal_check/merged_bf16", 27.0),
            ("mens/runs/qwen3_27b_metal_check/quant_q8_0", 27.0),
            ("mens/runs/qwen3_27b_metal_check/quant_q6_k", 27.0),
            ("mens/runs/qwen3_27b_metal_check/quant_q5_k_m", 27.0),
            ("mens/runs/qwen3_27b_metal_check/quant_q4_k_m", 27.0),
            ("vox-mens-8b-v0.6", 8.0),
        ];
        for (id, param_count) in tiers {
            if !self.models.contains_key(id) {
                let spec = ModelSpec {
                    id: id.to_string(),
                    canonical_slug: format!("voxlocal/{}", id),
                    provider: "voxlocal".to_string(),
                    provider_type: ProviderType::VoxLocal,
                    max_tokens: 8192,
                    cost_per_1k: 0.0,
                    cost_per_1k_input: 0.0,
                    cost_per_1k_output: 0.0,
                    is_free: true,
                    observed_cost_per_1k: None,
                    strengths: vec![
                        crate::models::generated::StrengthTag::Generalist,
                        crate::models::generated::StrengthTag::Codegen,
                        crate::models::generated::StrengthTag::UiCodegen,
                        crate::models::generated::StrengthTag::Parsing,
                        crate::models::generated::StrengthTag::Debugging,
                        crate::models::generated::StrengthTag::Review,
                        crate::models::generated::StrengthTag::Security,
                        crate::models::generated::StrengthTag::Logic,
                        crate::models::generated::StrengthTag::InterAgent,
                        crate::models::generated::StrengthTag::Planning,
                    ],
                    capabilities: ModelCapabilities {
                        supports_json: true,
                        supports_jsonl: true,
                        supports_tool_use: true,
                        supports_native_tools: true,
                        supports_reasoning: true,
                        writes_vox: true,
                        max_context: 32768,
                        latency_p50_ms: Some(140),
                        tier: crate::models::generated::ModelTier::Local,
                        param_count_b: Some(param_count),
                        ..Default::default()
                    },
                    cache_creation_cost_per_1k: 0.0,
                    cache_read_cost_per_1k: 0.0,
                    supports_prompt_caching: false,
                    pricing_source: PricingSource::Bootstrap,
                    supported_parameters: vec![],
                };
                self.register(spec);
            }
        }
    }

    /// Register a calibrated Mens adapter from a 5-spoke [`vox_corpus::training::adapter_registry::MensAdapterRegistryEntry`]
    /// into the Axis [`ModelRegistry`], populating `BenchEvidence` (`ModelConfidence::Confirmed`),
    /// `ModelScore`, `arm_stats`, and per-spoke [`crate::models::StrengthTag`]s (`MENS-HARNESS-01..03`).
    pub fn register_calibrated_mens_adapter(
        &mut self,
        entry: &vox_corpus::training::adapter_registry::MensAdapterRegistryEntry,
    ) -> String {
        use vox_corpus::training::contract::SpokeKind;

        let model_id = if entry.checkpoint_id.starts_with("mens/") {
            entry.checkpoint_id.clone()
        } else {
            format!("mens/{}", entry.checkpoint_id)
        };

        let mut strengths = vec![crate::models::generated::StrengthTag::Generalist];
        let mut supported_parameters: Vec<String> = Vec::new();
        for (spoke_key, &score) in &entry.per_spoke_scores {
            if score < 0.50 {
                continue;
            }
            match spoke_key.as_str() {
                k if k == SpokeKind::VoxLang.as_str() => {
                    strengths.push(crate::models::generated::StrengthTag::Codegen);
                    strengths.push(crate::models::generated::StrengthTag::UiCodegen);
                }
                k if k == SpokeKind::RustWorkspace.as_str() => {
                    strengths.push(crate::models::generated::StrengthTag::Debugging);
                    strengths.push(crate::models::generated::StrengthTag::Review);
                    strengths.push(crate::models::generated::StrengthTag::Security);
                }
                k if k == SpokeKind::StructuredShell.as_str() => {
                    strengths.push(crate::models::generated::StrengthTag::Parsing);
                }
                k if k == SpokeKind::McpToolChain.as_str() => {
                    strengths.push(crate::models::generated::StrengthTag::InterAgent);
                    strengths.push(crate::models::generated::StrengthTag::Logic);
                }
                k if k == SpokeKind::AgentHarness.as_str() => {
                    strengths.push(crate::models::generated::StrengthTag::Planning);
                    strengths.push(crate::models::generated::StrengthTag::LongContext);
                    supported_parameters.push("context_condense".to_string());
                }
                "context_condense" => {
                    strengths.push(crate::models::generated::StrengthTag::Planning);
                    strengths.push(crate::models::generated::StrengthTag::LongContext);
                    supported_parameters.push("context_condense".to_string());
                }
                "speech_to_code" => {
                    strengths.push(crate::models::generated::StrengthTag::Parsing);
                    strengths.push(crate::models::generated::StrengthTag::Codegen);
                    strengths.push(crate::models::generated::StrengthTag::Logic);
                }
                "populi_mesh" => {
                    strengths.push(crate::models::generated::StrengthTag::InterAgent);
                    strengths.push(crate::models::generated::StrengthTag::Planning);
                }
                "skill_creation" => {
                    strengths.push(crate::models::generated::StrengthTag::Research);
                    strengths.push(crate::models::generated::StrengthTag::Logic);
                }
                _ => {}
            }
        }
        strengths.dedup();
        supported_parameters.dedup();

        let pass1 = entry.overall_pass_at_1.clamp(0.0, 1.0);
        let spec = ModelSpec {
            id: model_id.clone(),
            canonical_slug: entry.adapter_trusty_uri.clone(),
            provider: "voxlocal".to_string(),
            provider_type: ProviderType::VoxLocal,
            max_tokens: 16384,
            cost_per_1k: entry.cost_per_1k_tokens_usd,
            cost_per_1k_input: entry.cost_per_1k_tokens_usd,
            cost_per_1k_output: entry.cost_per_1k_tokens_usd,
            is_free: entry.cost_per_1k_tokens_usd <= 0.0,
            observed_cost_per_1k: Some(entry.cost_per_1k_tokens_usd),
            strengths,
            capabilities: ModelCapabilities {
                supports_json: true,
                supports_jsonl: true,
                supports_tool_use: true,
                supports_native_tools: true,
                supports_reasoning: true,
                writes_vox: true,
                max_context: 32768,
                latency_p50_ms: Some(entry.latency_ms_p50 as u32),
                intelligence_index: Some((pass1 * 100.0) as f32),
                tier: crate::models::generated::ModelTier::Local,
                param_count_b: Some(27.0),
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Telemetry,
            supported_parameters,
        };
        self.register(spec);

        let total_problems: i64 = entry.total_cases_evaluated.max(25) as i64;
        let successes = ((pass1 * total_problems as f64).round() as i64).min(total_problems);
        let failures = (total_problems - successes).max(0) as u32;

        self.bench.insert(
            model_id.clone(),
            super::bench_evidence::BenchEvidence {
                cases: total_problems,
                passed: successes,
                errors: 0,
                mean_score: pass1,
                resolved_model_id: Some(model_id.clone()),
                p50_ttft_ms: Some(40),
                p50_latency_ms: Some(entry.latency_ms_p50 as i64),
                p95_latency_ms: Some((entry.latency_ms_p50 * 2) as i64),
                mean_tokens_per_sec: Some(65.0),
                cost_per_solve_usd: Some(0.0),
                tokens_per_solve: Some(512.0),
                last_recorded_at_ms: 1_710_000_002_000,
            },
        );
        self.scoreboard.insert(
            model_id.clone(),
            ModelScore {
                success_rate: pass1,
                quality_score: pass1,
                cost_per_success_usd: Some(0.0),
                p50_latency_ms: Some(entry.latency_ms_p50 as i64),
                n_calls: total_problems,
                success_count: successes,
                p95_ttft_ms: Some(40),
                p95_tpot_ms: Some(15.0),
                goodput_tokens_per_sec: Some(65.0),
                response_quality_ema: None,
                benchmark_prior: None,
            },
        );
        self.arm_stats
            .insert(model_id.clone(), ((successes as u32).max(1), failures));
        self.apply_routing_reference();
        model_id
    }

    /// Map a canonical [`vox_corpus::training::contract::SpokeKind`] to its Axis [`RoutingTask`]
    /// and select the highest-scoring model in the registry (`MENS-HARNESS-02..03`).
    #[must_use]
    pub fn route_spoke_task(
        &self,
        spoke: vox_corpus::training::contract::SpokeKind,
    ) -> Option<ModelSpec> {
        self.route_spoke_task_with_policy(
            spoke,
            crate::mode::ClutchProfile::Free,
            crate::mode::RiskPosture::Moderate,
            true,
        )
    }

    /// Policy-aware spoke routing across `(clutch, risk, prefer_local)` (`ROUTE-MENS-01..04`).
    #[must_use]
    pub fn route_spoke_task_with_policy(
        &self,
        spoke: vox_corpus::training::contract::SpokeKind,
        clutch: crate::mode::ClutchProfile,
        risk: crate::mode::RiskPosture,
        prefer_local: bool,
    ) -> Option<ModelSpec> {
        use vox_corpus::training::contract::SpokeKind;

        let (category, complexity) = match spoke {
            SpokeKind::VoxLang => (TaskCategory::CodeGen, 6),
            SpokeKind::RustWorkspace => (TaskCategory::Debugging, 6),
            SpokeKind::StructuredShell => (TaskCategory::Parsing, 4),
            SpokeKind::McpToolChain => (TaskCategory::ToolOrchestration, 6),
            SpokeKind::AgentHarness => (TaskCategory::Planning, 6),
        };
        let (cost, responsiveness, intelligence) = crate::mode::effective_axes(clutch, risk);
        let mut intent = super::select::SelectionIntent::for_task(category);
        intent.complexity = complexity;
        intent.prefer_local = prefer_local;
        intent.allow_free_in_performance_mode =
            prefer_local || matches!(clutch, crate::mode::ClutchProfile::Free);
        if clutch.resolve().force_free_pool {
            intent.max_cost_usd_per_call = Some(0.0);
        }
        intent.axes = super::select::SelectionAxes {
            cost,
            responsiveness,
            intelligence,
        };
        let req = super::select::ModelSelectionRequest::from_intent(intent);
        super::select::decide(&req, self)
            .map(|d| d.outcome.model_spec)
            .or_else(|| {
                let task = RoutingTask {
                    category,
                    complexity,
                    ..Default::default()
                };
                self.best_for_task(&task, CostPreference::Economy)
            })
    }

    /// Continuous 5-spoke MENS adapter auto-eval gate and 60-cell `(clutch, risk, spoke)`
    /// drift ratchet (`MENS-GATE-01..04`).
    pub fn verify_full_flywheel_routing_and_spoke_ratchet(
        &self,
        expected_mens_id: &str,
    ) -> Result<usize, String> {
        use crate::mode::{ClutchProfile, RiskPosture};
        use vox_corpus::training::contract::SpokeKind;
        use vox_corpus::training::spoke_roundtrip::{
            canonical_five_spoke_benchmark_suite_25, evaluate_multi_spoke_suite,
        };

        let suite = canonical_five_spoke_benchmark_suite_25();
        let scorecard = evaluate_multi_spoke_suite(&suite);
        if (scorecard.overall_pass_at_1 - 1.0).abs() > f64::EPSILON {
            return Err(format!(
                "5-spoke benchmark pass@1 regressed below 1.0: {}",
                scorecard.overall_pass_at_1
            ));
        }

        let clutches = [
            ClutchProfile::Free,
            ClutchProfile::Efficiency,
            ClutchProfile::Balanced,
            ClutchProfile::Genius,
        ];
        let risks = [RiskPosture::High, RiskPosture::Moderate, RiskPosture::Low];
        let mut verified_cells = 0usize;
        for spoke in SpokeKind::ALL {
            for clutch in clutches {
                for risk in risks {
                    let chosen = self
                        .route_spoke_task_with_policy(spoke, clutch, risk, true)
                        .ok_or_else(|| {
                            format!(
                                "spoke {:?} failed to route under clutch={:?} risk={:?}",
                                spoke, clutch, risk
                            )
                        })?;
                    if chosen.id != expected_mens_id {
                        return Err(format!(
                            "spoke {:?} routed to {} instead of {} under clutch={:?} risk={:?}",
                            spoke, chosen.id, expected_mens_id, clutch, risk
                        ));
                    }
                    verified_cells += 1;
                }
            }
        }
        Ok(verified_cells)
    }

    /// Deterministically classify a developer task prompt or everyday human conversational utterance
    /// to the exact [`vox_corpus::training::contract::OrganicSpokeKind`] that should execute it,
    /// using weighted primary-deliverable, everyday natural-language phrasing, and domain-evidence
    /// scoring so both colloquial human requests and technical prompts resolve accurately.
    #[must_use]
    pub fn classify_task_to_organic_spoke(
        prompt: &str,
    ) -> vox_corpus::training::contract::OrganicSpokeKind {
        Self::score_conversational_turn_across_spokes(prompt, None).0
    }

    /// Register a gate-passing MENS `harness` adapter as a `context_condense` candidate in
    /// `models::select` (`HARN-09`).
    pub fn register_harness_condense_candidate(
        &mut self,
        model_id: &str,
        condense_pass_rate: f64,
        latency_p50_ms: u32,
    ) {
        let score = condense_pass_rate.clamp(0.0, 1.0);
        let id = model_id.to_string();
        let spec = ModelSpec {
            id: id.clone(),
            canonical_slug: format!("voxlocal/{id}"),
            provider: "voxlocal".to_string(),
            provider_type: ProviderType::VoxLocal,
            max_tokens: 8192,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: Some(0.0),
            strengths: vec![
                crate::models::generated::StrengthTag::Generalist,
                crate::models::generated::StrengthTag::Planning,
                crate::models::generated::StrengthTag::LongContext,
            ],
            capabilities: ModelCapabilities {
                supports_json: true,
                supports_jsonl: true,
                supports_tool_use: true,
                supports_native_tools: true,
                supports_reasoning: true,
                writes_vox: false,
                max_context: 32768,
                latency_p50_ms: Some(latency_p50_ms),
                intelligence_index: Some((score * 100.0) as f32),
                tier: crate::models::generated::ModelTier::Local,
                param_count_b: Some(4.0),
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Telemetry,
            supported_parameters: vec!["context_condense".to_string()],
        };
        self.register(spec);

        let total_cases: i64 = 164;
        let successes = ((score * total_cases as f64).round() as i64).min(total_cases);
        let failures = (total_cases - successes).max(0) as u32;
        self.bench.insert(
            id.clone(),
            super::bench_evidence::BenchEvidence {
                cases: total_cases,
                passed: successes,
                errors: 0,
                mean_score: score,
                resolved_model_id: Some(id.clone()),
                p50_ttft_ms: Some(40),
                p50_latency_ms: Some(i64::from(latency_p50_ms)),
                p95_latency_ms: Some(i64::from(latency_p50_ms) * 2),
                mean_tokens_per_sec: Some(65.0),
                cost_per_solve_usd: Some(0.0),
                tokens_per_solve: Some(512.0),
                last_recorded_at_ms: 1_710_000_002_000,
            },
        );
        self.scoreboard.insert(
            id.clone(),
            ModelScore {
                success_rate: score,
                quality_score: score,
                cost_per_success_usd: Some(0.0),
                p50_latency_ms: Some(i64::from(latency_p50_ms)),
                n_calls: total_cases,
                success_count: successes,
                p95_ttft_ms: Some(40),
                p95_tpot_ms: Some(15.0),
                goodput_tokens_per_sec: Some(65.0),
                response_quality_ema: None,
                benchmark_prior: None,
            },
        );
        self.arm_stats
            .insert(id, ((successes as u32).max(1), failures));
        self.apply_routing_reference();
    }

    /// Register multi-spoke adapter slots served by a single Apple Silicon `oMLX`
    /// `EnginePool` daemon (`ProviderType::OmlxLocal`) (`OMLX-03`).
    pub fn register_omlx_engine_pool_spokes(&mut self, slots: &[OmlxSpokeSlot]) {
        use vox_corpus::training::contract::SpokeKind;

        for slot in slots {
            let spoke_str = slot.spoke.as_str();
            let mut strengths = vec![crate::models::generated::StrengthTag::Generalist];
            let mut supported_parameters = vec![
                "omlx_engine_pool".to_string(),
                format!("omlx_spoke:{spoke_str}"),
            ];
            match slot.spoke {
                SpokeKind::VoxLang => {
                    strengths.push(crate::models::generated::StrengthTag::Codegen);
                    strengths.push(crate::models::generated::StrengthTag::UiCodegen);
                }
                SpokeKind::RustWorkspace => {
                    strengths.push(crate::models::generated::StrengthTag::Debugging);
                    strengths.push(crate::models::generated::StrengthTag::Review);
                    strengths.push(crate::models::generated::StrengthTag::Security);
                    strengths.push(crate::models::generated::StrengthTag::Logic);
                }
                SpokeKind::StructuredShell => {
                    strengths.push(crate::models::generated::StrengthTag::Parsing);
                }
                SpokeKind::McpToolChain => {
                    strengths.push(crate::models::generated::StrengthTag::InterAgent);
                    strengths.push(crate::models::generated::StrengthTag::Logic);
                }
                SpokeKind::AgentHarness => {
                    strengths.push(crate::models::generated::StrengthTag::Planning);
                    strengths.push(crate::models::generated::StrengthTag::LongContext);
                }
            }
            if slot.supports_context_condense || matches!(slot.spoke, SpokeKind::AgentHarness) {
                supported_parameters.push("context_condense".to_string());
            }
            if slot.supports_vision {
                strengths.push(crate::models::generated::StrengthTag::Vision);
                strengths.push(crate::models::generated::StrengthTag::Visus);
                strengths.push(crate::models::generated::StrengthTag::UiCodegen);
            }
            strengths.dedup();
            supported_parameters.dedup();

            let pass1 = slot.pass_at_1.clamp(0.0, 1.0);
            let spec = ModelSpec {
                id: slot.adapter_id.clone(),
                canonical_slug: format!("omlx/{}", slot.adapter_id),
                provider: "omlx".to_string(),
                provider_type: ProviderType::OmlxLocal,
                max_tokens: 16384,
                cost_per_1k: 0.0,
                cost_per_1k_input: 0.0,
                cost_per_1k_output: 0.0,
                is_free: true,
                observed_cost_per_1k: Some(0.0),
                strengths,
                capabilities: ModelCapabilities {
                    supports_json: true,
                    supports_jsonl: true,
                    supports_tool_use: true,
                    supports_native_tools: true,
                    supports_reasoning: true,
                    supports_vision: slot.supports_vision,
                    writes_vox: true,
                    max_context: u64::from(slot.max_context).max(8192),
                    latency_p50_ms: Some(slot.latency_ms_p50),
                    intelligence_index: Some((pass1 * 100.0) as f32),
                    tier: crate::models::generated::ModelTier::Local,
                    ..Default::default()
                },
                cache_creation_cost_per_1k: 0.0,
                cache_read_cost_per_1k: 0.0,
                supports_prompt_caching: true,
                pricing_source: PricingSource::Telemetry,
                supported_parameters,
            };
            self.register(spec);

            let total_problems: i64 = 100;
            let successes = ((pass1 * total_problems as f64).round() as i64).min(total_problems);
            let failures = (total_problems - successes).max(0) as u32;
            self.bench.insert(
                slot.adapter_id.clone(),
                super::bench_evidence::BenchEvidence {
                    cases: total_problems,
                    passed: successes,
                    errors: 0,
                    mean_score: pass1,
                    resolved_model_id: Some(slot.adapter_id.clone()),
                    p50_ttft_ms: Some(25),
                    p50_latency_ms: Some(i64::from(slot.latency_ms_p50)),
                    p95_latency_ms: Some(i64::from(slot.latency_ms_p50) * 2),
                    mean_tokens_per_sec: Some(95.0),
                    cost_per_solve_usd: Some(0.0),
                    tokens_per_solve: Some(512.0),
                    last_recorded_at_ms: 1_710_000_003_000,
                },
            );
            self.scoreboard.insert(
                slot.adapter_id.clone(),
                ModelScore {
                    success_rate: pass1,
                    quality_score: pass1,
                    cost_per_success_usd: Some(0.0),
                    p50_latency_ms: Some(i64::from(slot.latency_ms_p50)),
                    n_calls: total_problems,
                    success_count: successes,
                    p95_ttft_ms: Some(25),
                    p95_tpot_ms: Some(10.0),
                    goodput_tokens_per_sec: Some(95.0),
                    response_quality_ema: None,
                    benchmark_prior: None,
                },
            );
            self.arm_stats.insert(
                slot.adapter_id.clone(),
                ((successes as u32).max(1), failures),
            );
        }
        self.apply_routing_reference();
    }

    /// Select the highest-scoring `oMLX` `EnginePool` adapter slot matching `spoke` and optional
    /// multimodal vision requirement (`OMLX-03`).
    #[must_use]
    pub fn select_omlx_engine_pool_adapter(
        &self,
        spoke: vox_corpus::training::contract::SpokeKind,
        require_vision: bool,
    ) -> Option<ModelSpec> {
        let spoke_tag = format!("omlx_spoke:{}", spoke.as_str());
        self.list_models()
            .into_iter()
            .filter(|m| m.provider_type == ProviderType::OmlxLocal)
            .filter(|m| !require_vision || m.capabilities.supports_vision)
            .filter(|m| m.supported_parameters.iter().any(|p| p == &spoke_tag))
            .max_by(|a, b| {
                let qa = self.scoreboard.get(&a.id).map_or(
                    f64::from(a.capabilities.intelligence_index.unwrap_or(0.0)) / 100.0,
                    |s| s.quality_score,
                );
                let qb = self.scoreboard.get(&b.id).map_or(
                    f64::from(b.capabilities.intelligence_index.unwrap_or(0.0)) / 100.0,
                    |s| s.quality_score,
                );
                qa.total_cmp(&qb).then_with(|| a.id.cmp(&b.id))
            })
    }
}

/// Adapter slot served concurrently from a single Apple Silicon `oMLX` `EnginePool` (`OMLX-03`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OmlxSpokeSlot {
    pub adapter_id: String,
    pub spoke: vox_corpus::training::contract::SpokeKind,
    pub supports_vision: bool,
    pub supports_context_condense: bool,
    pub max_context: u32,
    pub pass_at_1: f64,
    pub latency_ms_p50: u32,
}

/// Pinned Qwen3-Embedding-0.6B bi-encoder embedder used for B3 retrieval-only lanes (`340-02`).
pub const B3_RETRIEVAL_EMBEDDER_PIN: &str =
    "Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3";

/// Map B3 retrieval-only lane tokens to the pinned `B3_RETRIEVAL_EMBEDDER_PIN` (`340-02`).
#[must_use]
pub fn route_retrieval_lane_to_embedder(lane: &str) -> Option<&'static str> {
    match lane.trim() {
        "lane:vox_populi_meta" | "lane:vox_research" | "lane:vox_rocks" => {
            Some(B3_RETRIEVAL_EMBEDDER_PIN)
        }
        _ => None,
    }
}

/// Return the reward hook identifier for `research-expert` (`lane:vox_research_expert`) (`340-02`).
#[must_use]
pub fn research_expert_reward_hook(lane: &str) -> Option<&'static str> {
    match lane.trim() {
        "research-expert" | "lane:vox_research_expert" => Some("research_synthesis_eval"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_corpus::training::contract::{OrganicSpokeKind, SpokeKind};

    fn mens_only_registry() -> ModelRegistry {
        let mut reg = ModelRegistry::new();
        reg.clear();
        reg.register_mens_local_candidates();
        reg
    }

    #[test]
    fn register_mens_local_candidates_is_idempotent_and_local() {
        let mut reg = mens_only_registry();
        assert_eq!(reg.list_models().len(), 6);
        reg.register_mens_local_candidates();
        let models = reg.list_models();
        assert_eq!(models.len(), 6);
        assert!(
            models
                .iter()
                .all(|m| m.provider_type == ProviderType::VoxLocal && m.is_free)
        );
    }

    #[test]
    fn route_spoke_task_picks_a_local_mens_model_for_every_spoke() {
        let reg = mens_only_registry();
        for spoke in SpokeKind::ALL {
            let chosen = reg
                .route_spoke_task(spoke)
                .unwrap_or_else(|| panic!("{spoke:?} should route to a mens candidate"));
            assert_eq!(chosen.provider_type, ProviderType::VoxLocal);
        }
    }

    #[test]
    fn classify_task_to_organic_spoke_resolves_domain_prompts() {
        assert_eq!(
            ModelRegistry::classify_task_to_organic_spoke(
                "Invoke MCP tool call vox_compiler_check on a Rust crate"
            ),
            OrganicSpokeKind::McpToolChain
        );
        assert_eq!(
            ModelRegistry::classify_task_to_organic_spoke(
                "Implement pub fn in Rust for MCP tool registry lookup"
            ),
            OrganicSpokeKind::RustWorkspace
        );
    }

    #[test]
    fn retrieval_lanes_and_research_expert_hooks_resolve_deterministically() {
        for lane in [
            "lane:vox_populi_meta",
            "lane:vox_research",
            "lane:vox_rocks",
        ] {
            assert_eq!(
                route_retrieval_lane_to_embedder(lane),
                Some(B3_RETRIEVAL_EMBEDDER_PIN),
                "expected embedder pin for {lane}"
            );
        }
        assert_eq!(route_retrieval_lane_to_embedder("lane:vox_rust"), None);
        assert!(B3_RETRIEVAL_EMBEDDER_PIN.starts_with("Qwen/Qwen3-Embedding-0.6B@97b0c614"));
        assert_eq!(
            research_expert_reward_hook("research-expert"),
            Some("research_synthesis_eval")
        );
        assert_eq!(
            research_expert_reward_hook("lane:vox_research_expert"),
            Some("research_synthesis_eval")
        );
        assert_eq!(research_expert_reward_hook("rust"), None);
    }

    #[test]
    fn harness_condense_candidate_selected_for_context_condense_intent() {
        let mut reg = mens_only_registry();
        reg.register_harness_condense_candidate("mens/v98-harness-4b", 0.701, 4384);
        let req = super::select::ModelSelectionRequest::from_intent(
            super::select::SelectionIntent::context_condense(),
        );
        let decision = super::select::decide(&req, &reg)
            .expect("expected a decision for context_condense intent");
        assert_eq!(decision.outcome.model_spec.id, "mens/v98-harness-4b");
    }

    #[test]
    fn omlx_engine_pool_registers_and_selects_multi_spoke_adapters() {
        let mut reg = ModelRegistry::new();
        reg.clear();
        let slots = vec![
            OmlxSpokeSlot {
                adapter_id: "omlx/vox-lang-mlx".to_string(),
                spoke: SpokeKind::VoxLang,
                supports_vision: false,
                supports_context_condense: false,
                max_context: 32768,
                pass_at_1: 0.91,
                latency_ms_p50: 180,
            },
            OmlxSpokeSlot {
                adapter_id: "omlx/vox-lang-vlm-mlx".to_string(),
                spoke: SpokeKind::VoxLang,
                supports_vision: true,
                supports_context_condense: false,
                max_context: 32768,
                pass_at_1: 0.88,
                latency_ms_p50: 210,
            },
            OmlxSpokeSlot {
                adapter_id: "omlx/harness-mlx".to_string(),
                spoke: SpokeKind::AgentHarness,
                supports_vision: false,
                supports_context_condense: true,
                max_context: 65536,
                pass_at_1: 0.86,
                latency_ms_p50: 140,
            },
            OmlxSpokeSlot {
                adapter_id: "omlx/rust-arch-mlx".to_string(),
                spoke: SpokeKind::RustWorkspace,
                supports_vision: false,
                supports_context_condense: false,
                max_context: 32768,
                pass_at_1: 0.89,
                latency_ms_p50: 190,
            },
            OmlxSpokeSlot {
                adapter_id: "omlx/mcp-tools-mlx".to_string(),
                spoke: SpokeKind::McpToolChain,
                supports_vision: false,
                supports_context_condense: false,
                max_context: 32768,
                pass_at_1: 0.87,
                latency_ms_p50: 160,
            },
        ];
        reg.register_omlx_engine_pool_spokes(&slots);

        let vox_text = reg
            .select_omlx_engine_pool_adapter(SpokeKind::VoxLang, false)
            .expect("vox-lang text adapter");
        assert_eq!(vox_text.id, "omlx/vox-lang-mlx");
        assert_eq!(vox_text.provider_type, ProviderType::OmlxLocal);
        assert!(vox_text.supports_prompt_caching);

        let vox_vlm = reg
            .select_omlx_engine_pool_adapter(SpokeKind::VoxLang, true)
            .expect("vox-lang VLM adapter");
        assert_eq!(vox_vlm.id, "omlx/vox-lang-vlm-mlx");
        assert!(vox_vlm.capabilities.supports_vision);

        assert_eq!(
            reg.select_omlx_engine_pool_adapter(SpokeKind::RustWorkspace, false)
                .map(|m| m.id)
                .as_deref(),
            Some("omlx/rust-arch-mlx")
        );
        assert_eq!(
            reg.select_omlx_engine_pool_adapter(SpokeKind::McpToolChain, false)
                .map(|m| m.id)
                .as_deref(),
            Some("omlx/mcp-tools-mlx")
        );

        let condense_req = super::select::ModelSelectionRequest::from_intent(
            super::select::SelectionIntent::context_condense(),
        );
        let condense_decision =
            super::select::decide(&condense_req, &reg).expect("harness condense decision");
        assert_eq!(condense_decision.outcome.model_spec.id, "omlx/harness-mlx");

        // Verify TaskCategory::Visus routes to the vision-capable OmlxLocal slot.
        let mut visus_intent = super::select::SelectionIntent::for_task(TaskCategory::Visus);
        visus_intent.prefer_local = true;
        visus_intent.allow_free_in_performance_mode = true;
        let visus_req = super::select::ModelSelectionRequest {
            intent: visus_intent,
            required_capabilities: vec![crate::models::generated::Capability::SupportsVision],
            candidate_scope: super::select::CandidateScope::LocalOnly,
            clutch: None,
            force_free_pool: false,
            requires_fim: false,
            latency_critical: false,
        };
        let visus_decision = super::select::decide(&visus_req, &reg).expect("visus omlx decision");
        assert_eq!(
            visus_decision.outcome.model_spec.id,
            "omlx/vox-lang-vlm-mlx"
        );
        assert_eq!(
            super::selection_queries::llm_config_for_spec(
                &visus_decision.outcome.model_spec,
                TaskCategory::Visus,
            )
            .provider,
            "omlx"
        );
    }
}
