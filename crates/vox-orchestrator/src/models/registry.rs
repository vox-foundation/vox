pub(super) use std::cmp::Ord;
use std::collections::HashMap;
pub(super) use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) use crate::catalog::{ModelCatalog, OpenRouterCatalog};
pub(super) use crate::config::CostPreference;
use crate::types::TaskCategory;

pub(super) use super::RoutingTask;

pub(super) use super::health::MODEL_CATALOG_LAST_REFRESH_KEY;
pub(super) use super::spec::{
    ModelCapabilities, ModelConfig, ModelSpec, PricingSource, ProviderType, task_category_strength,
};
/// Receipt for one step of a multi-spoke `AgentHarness` + Axis development workflow.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiSpokeHarnessStepReceipt {
    pub step_index: usize,
    pub classified_spoke: vox_corpus::training::contract::OrganicSpokeKind,
    pub task_category: TaskCategory,
    pub complexity: u8,
    pub routed_model_id: String,
    pub provider_type: ProviderType,
    pub oracle_passed: bool,
    pub deep_compilation_passed: bool,
    pub constructs_covered: Vec<String>,
}

/// Summary report of an 8-step multi-spoke `AgentHarness` + Axis local LLM workflow.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiSpokeHarnessWorkflowReport {
    pub total_steps: usize,
    pub spokes_wielded: usize,
    pub admitted_sft_records: usize,
    pub all_steps_passed: bool,
    pub steps: Vec<MultiSpokeHarnessStepReceipt>,
}

/// How a multi-turn human utterance relates to prior conversation context in `ConversationalHarnessSession`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationalTurnMode {
    /// Standalone natural-language request introducing a new task or spoke.
    FreshIntent,
    /// Follow-up turn referencing earlier turns/artifacts ("in that file", "what we just built").
    ContextualContinuation,
    /// Follow-up turn reporting an error or requesting a fix ("wait, that gave a borrow error—fix it"),
    /// which escalates Axis routing to `SelectionIntent::repair_loop()`.
    SelfRepairLoop,
}

/// Detailed routing telemetry for a single turn in an extended human conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationalRoutingDecision {
    pub chosen_spoke: vox_corpus::training::contract::OrganicSpokeKind,
    pub turn_mode: ConversationalTurnMode,
    pub task_category: TaskCategory,
    pub complexity: u8,
    pub primary_score: i32,
    pub runner_up_spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
    pub runner_up_score: i32,
    pub matched_signals: Vec<String>,
    pub used_prior_turn_context: bool,
    pub routed_model_id: String,
    pub routed_provider: ProviderType,
    pub selection_rationale: String,
}

/// Receipt for one turn of an extended multi-turn human conversation through Axis + `AgentHarness`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationalTurnReceipt {
    pub turn_index: usize,
    pub user_prompt: String,
    pub routing: ConversationalRoutingDecision,
    pub assistant_reply: String,
    pub assistant_artifact: String,
    pub oracle_passed: bool,
    pub deep_compilation_passed: bool,
    pub constructs_covered: Vec<String>,
    pub repaired_from_rejected: Option<String>,
    pub admitted_sft: bool,
    pub emitted_dpo: bool,
}

/// End-to-end report for an extended multi-turn human conversation across all 8 spokes.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationalSessionReport {
    pub session_id: String,
    pub total_turns: usize,
    pub unique_spokes_used: usize,
    pub context_carryover_turns: usize,
    pub self_repair_turns: usize,
    pub sft_records_admitted: usize,
    pub dpo_records_emitted: usize,
    pub all_turns_verified: bool,
    pub turns: Vec<ConversationalTurnReceipt>,
    pub dpo_contrast_records: Vec<vox_corpus::training::contract::TrainingRecordV2>,
}

/// Before/After SOTA Agent Harness scorecard (`SOTA-FLYWHEEL-02..04`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SotaHarnessScorecardV1 {
    pub schema_version: String,
    pub legacy_tool_schema_cap: usize,
    pub sota_ranked_tool_schema_cap: usize,
    pub tool_schema_token_reduction_pct: f64,
    pub legacy_unpinned_late_alphabet_tool_recall: f64,
    pub sota_ranked_late_alphabet_tool_recall: f64,
    pub legacy_inline_verified_file_classes: usize,
    pub sota_inline_verified_file_classes: usize,
    pub observation_masking_tokens_saved: usize,
    pub kv_cache_prefix_overlap_ratio: f64,
    pub kv_cache_hit_predicted: bool,
    pub working_memory_artifacts_preserved: bool,
    pub extended_session_turns_verified: usize,
    pub extended_session_spokes_covered: usize,
    pub extended_session_context_carryover_turns: usize,
    pub extended_session_self_repairs: usize,
    pub live_sft_records_admitted: usize,
    pub live_dpo_contrast_pairs_harvested: usize,
    pub single_pass_sse_tool_calls_enabled: bool,
    pub tool_turn_http_requests_per_iteration_before: usize,
    pub tool_turn_http_requests_per_iteration_after: usize,
    pub provider_tool_loop_coverage_after: f64,
    pub symbol_skeleton_compression_ratio: f64,
    pub system_prompt_kv_prefix_stable: bool,
    pub streaming_cache_read_accounting_enabled: bool,
    pub intent_gated_preamble_enabled: bool,
    pub intraturn_tool_masking_enabled: bool,
    pub progressive_tool_schema_compression_pct: f64,
    pub wire_cache_breakpoints_enabled: bool,
    pub streaming_goodput_feedback_closed_loop: bool,
    pub cache_aware_efficiency_routing_enabled: bool,
    pub intraturn_read_tool_dedup_enabled: bool,
    pub rust_structural_ast_verification_enabled: bool,
    pub rolling_intraturn_cache_breakpoints_enabled: bool,
    pub live_context_fill_and_spoke_router_wired: bool,
    pub path_scoped_read_memo_invalidation_enabled: bool,
    pub edit_window_recovery_enabled: bool,
    pub adversarial_48_case_spoke_pass_rate: f64,
    pub write_tool_priority_and_target_content_recovery_enabled: bool,
    pub prefix_immutable_kv_cache_tool_loops_enabled: bool,
    pub universal_multi_format_tool_salvage_enabled: bool,
    pub syn_ast_rust_structural_verification_enabled: bool,
    pub speculative_repair_deescalation_enabled: bool,
    pub adversarial_64_case_spoke_pass_rate: f64,
}

/// A performance score from the `model_scoreboard`.
#[derive(Debug, Clone, Default)]
pub struct ModelScore {
    pub success_rate: f64,
    pub quality_score: f64,
    pub cost_per_success_usd: Option<f64>,
    pub p50_latency_ms: Option<i64>,
    pub n_calls: i64,
    pub success_count: i64,
    /// Task M3: p95 time-to-first-token, ms. See [`vox_db::store::types::ModelScoreboardRow::p95_ttft_ms`].
    pub p95_ttft_ms: Option<i64>,
    /// Task M3: p95 time-per-output-token, ms.
    pub p95_tpot_ms: Option<f64>,
    /// Task M3: mean successful-call throughput, tokens/sec ("goodput").
    pub goodput_tokens_per_sec: Option<f64>,
    /// Exponential moving average of deterministic `ResponseQualityAnalyzer` scores (`0.0..=1.0`, normalized from `0..=100`, `T3-ROUTER-DPO-FLY-02`).
    pub response_quality_ema: Option<f64>,
    /// Multi-benchmark composite prior (`SWE-Bench`, `LiveBench`, `ArtificialAnalysis`, `SkateBench`, `SnitchBench`, `T3-ROUTER-DPO-FLY-01`).
    pub benchmark_prior: Option<super::bench_evidence::ExternalBenchmarkPrior>,
}

impl From<vox_db::store::types::ModelScoreboardRow> for ModelScore {
    fn from(row: vox_db::store::types::ModelScoreboardRow) -> Self {
        Self {
            success_rate: row.success_rate,
            quality_score: row.quality_score,
            cost_per_success_usd: row.cost_per_success_usd,
            p50_latency_ms: row.p50_latency_ms,
            n_calls: row.n_calls,
            success_count: row.success_count,
            p95_ttft_ms: row.p95_ttft_ms,
            p95_tpot_ms: row.p95_tpot_ms,
            goodput_tokens_per_sec: row.goodput_tokens_per_sec,
            response_quality_ema: None,
            benchmark_prior: None,
        }
    }
}

/// Task M3: 95% Wilson score interval for a success rate — unlike the naive normal
/// approximation, stays well-behaved at small `n` and near 0%/100%, which is exactly the
/// regime a freshly-onboarded or rarely-used model sits in. Returns `None` when `n == 0`
/// (nothing to estimate).
///
/// Reporting-only: does not feed model *selection* (`ModelSelectionEngine`) — see
/// `crates/vox-orchestrator/src/routing/engine.rs`'s `pick_with_auto_score_thompson`, which
/// already runs its own Beta-Thompson exploration and is out of scope here.
#[must_use]
pub fn wilson_score_interval(successes: i64, n: i64) -> Option<(f64, f64)> {
    if n <= 0 {
        return None;
    }
    const Z: f64 = 1.96; // 95% confidence
    let n = n as f64;
    let p_hat = successes as f64 / n;
    let z2 = Z * Z;
    let denom = 1.0 + z2 / n;
    let center = (p_hat + z2 / (2.0 * n)) / denom;
    let margin = (Z * ((p_hat * (1.0 - p_hat) / n) + z2 / (4.0 * n * n)).sqrt()) / denom;
    Some(((center - margin).max(0.0), (center + margin).min(1.0)))
}

/// Task M3: below this many observed *calls*, a model holds no rank position — see
/// `vox model explain`'s `partition_by_rank_confidence`.
///
/// Deliberately distinct from `vox model scoreboard`'s `COST_PER_SUCCESS_MIN_SUCCESSES` (10):
/// these gate different statistics on different denominators. Ranking needs enough *calls* to
/// place a model relative to others; a cost-per-success *ratio* needs enough *successes* in
/// its denominator before one expensive fallback swings it by an order of magnitude.
/// Equalizing them would make one of the two wrong.
///
/// The two surfaces also read it differently, deliberately: `explain` **suppresses**
/// sub-threshold models from its ranked list (a rank position is a claim), while `scoreboard`
/// only **marks** them — a scoreboard is a full inventory keyed (model, category, strength),
/// and hiding thin rows would hide what a reader queries it for. Neither surface will mark a
/// sub-threshold row Pareto-optimal.
pub const MIN_CALLS_FOR_CONFIDENT_RANK: i64 = 5;

#[cfg(test)]
mod wilson_interval_tests {
    use super::wilson_score_interval;

    #[test]
    fn zero_calls_is_none() {
        assert_eq!(wilson_score_interval(0, 0), None);
    }

    #[test]
    fn perfect_record_interval_still_excludes_zero_and_stays_below_one() {
        let (lo, hi) = wilson_score_interval(3, 3).expect("n=3");
        assert!(lo > 0.0, "lo={lo}");
        assert!(hi <= 1.0, "hi={hi}");
        assert!(
            hi - lo > 0.1,
            "small n must leave real uncertainty, got {lo}..{hi}"
        );
    }

    #[test]
    fn interval_narrows_as_n_grows_for_the_same_rate() {
        let (lo_small, hi_small) = wilson_score_interval(5, 10).expect("n=10");
        let (lo_large, hi_large) = wilson_score_interval(500, 1000).expect("n=1000");
        assert!(
            (hi_large - lo_large) < (hi_small - lo_small),
            "more data at the same rate must produce a tighter interval"
        );
    }

    #[test]
    fn interval_is_centered_near_the_observed_rate_for_large_n() {
        let (lo, hi) = wilson_score_interval(800, 1000).expect("n=1000");
        assert!(
            lo < 0.8 && hi > 0.8,
            "0.8 observed rate should sit inside its own interval: {lo}..{hi}"
        );
        assert!(
            hi - lo < 0.05,
            "n=1000 should give a tight interval, got {lo}..{hi}"
        );
    }
}

/// Cached on-disk scoring overlay hydrated by [`ModelRegistry::from_cache`] (`SCORE-02`).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AutonomicScoringOverlay {
    #[serde(default = "default_overlay_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub scoreboard_rows: Vec<vox_db::store::types::ModelScoreboardRow>,
    #[serde(default)]
    pub response_quality_ema: HashMap<String, f64>,
    #[serde(default)]
    pub arm_stats: HashMap<String, (u32, u32)>,
    #[serde(default)]
    pub benchmark_priors: HashMap<String, super::bench_evidence::ExternalBenchmarkPrior>,
}

const fn default_overlay_schema_version() -> u32 {
    1
}

fn normalize_task_category_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// A container of validated `ModelSpec`s that also tracks dynamic scoreboard scores.
#[derive(Debug, Clone, Default)]
pub struct ModelRegistry {
    pub(super) models: HashMap<String, ModelSpec>,
    pub(super) agent_overrides: HashMap<u64, String>,
    pub(super) premium_alias: HashMap<String, String>,
    /// Dynamic scores retrieved from `vox-db` `model_scoreboard` (keyed by model_id).
    pub(super) scoreboard: HashMap<String, ModelScore>,
    /// Task-scoped scores keyed by `(model_id, normalized_task_category)` (`SCORE-02`).
    pub(super) task_scoreboard: HashMap<(String, String), ModelScore>,
    /// Thompson/Beta arm stats `(successes, failures)` from DB scoreboard aggregates.
    pub(super) arm_stats: HashMap<String, (u32, u32)>,
    /// In-memory penalty map for models that abstain (FIX-12).
    /// Key: (model_id, task_category). Value: Expiry time.
    pub(super) penalty_map: HashMap<(String, TaskCategory), SystemTime>,
    /// Catalog-derived scales (`models::reference`); re-derived by [`Self::apply_routing_reference`].
    pub(super) reference: super::reference::RoutingReference,
    /// Graded `vox models bench` evidence (keyed by model_id); stamped into quality priors.
    pub(super) bench: HashMap<String, super::bench_evidence::BenchEvidence>,
    /// Live operational status map (`VOX-ROUTER-T3-01`), keyed by `model_id`.
    pub(super) operational_status: HashMap<String, super::spec::ModelOperationalStatus>,
    /// Expiring `Retry-After` HTTP 429 cooldown tracker (`SCORE-03`).
    pub(super) rate_limit_cooldowns: std::sync::Arc<super::credit_health::RateLimitCooldownTracker>,
    /// Live provider credit / remaining budget snapshots (`SCORE-03`).
    pub(super) credit_budgets: Vec<crate::usage::RemainingBudget>,
}

impl ModelRegistry {
    /// Set the live operational health status for `model_id` (`VOX-ROUTER-T3-01`).
    pub fn set_operational_status(
        &mut self,
        model_id: impl Into<String>,
        status: super::spec::ModelOperationalStatus,
    ) {
        self.operational_status.insert(model_id.into(), status);
    }

    /// Query whether an exact model ID key is registered (no fuzzy suffix match).
    #[must_use]
    pub fn contains_exact_id(&self, model_id: &str) -> bool {
        self.models.contains_key(model_id.trim())
    }

    /// Apply active 404 deprecation tombstones by marking matching models `Outage`,
    /// respecting provider scope so direct-provider 404s never poison OpenRouter peers.
    pub fn apply_tombstone_ledger(
        &mut self,
        ledger: &super::tombstone::ModelTombstoneLedgerV1,
        now_unix: u64,
    ) -> usize {
        let mut marked = 0usize;
        let mut matching_ids: Vec<String> = Vec::new();
        let mut expired_ids: Vec<String> = Vec::new();
        for m in self.models.values() {
            if ledger.is_tombstoned_for_spec(m, now_unix) {
                matching_ids.push(m.id.clone());
            } else if ledger.has_only_expired_tombstone_for_spec(m, now_unix) {
                expired_ids.push(m.id.clone());
            }
        }
        for id in expired_ids {
            if self.operational_status.get(&id)
                == Some(&super::spec::ModelOperationalStatus::Outage)
            {
                self.operational_status.remove(&id);
            }
        }
        for id in matching_ids {
            self.operational_status
                .insert(id, super::spec::ModelOperationalStatus::Outage);
            marked += 1;
        }
        marked
    }

    /// Record an observed HTTP 404 / model-not-found tombstone to the local cache ledger,
    /// mark matching registered models as `Outage`, and return any extracted replacement hint.
    pub fn record_404_tombstone(
        &mut self,
        model_id: &str,
        provider: &str,
        body: &str,
        now_unix: u64,
    ) -> Option<String> {
        let cache_path = super::tombstone::ModelTombstoneLedgerV1::default_cache_path();
        let mut ledger =
            super::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(&cache_path);
        ledger.prune_expired(now_unix);
        let hint = ledger.record_tombstone(model_id, provider, 404, body, now_unix);
        let _ = ledger.save_to_cache_path(&cache_path);
        self.operational_status.insert(
            model_id.to_string(),
            super::spec::ModelOperationalStatus::Outage,
        );
        self.apply_tombstone_ledger(&ledger, now_unix);
        hint
    }

    /// Query the live operational health status for `model_id` (defaults to `Operational`;
    /// temporarily returns `Outage` while in an active HTTP 429 `Retry-After` cooldown).
    #[must_use]
    pub fn operational_status(&self, model_id: &str) -> super::spec::ModelOperationalStatus {
        let explicit = self
            .operational_status
            .get(model_id)
            .copied()
            .unwrap_or(super::spec::ModelOperationalStatus::Operational);
        if explicit == super::spec::ModelOperationalStatus::Outage
            || self.is_in_rate_limit_cooldown(model_id)
        {
            return super::spec::ModelOperationalStatus::Outage;
        }
        explicit
    }

    /// Record an HTTP 429 rate-limit cooldown for `model_id` (honoring `Retry-After` seconds or bounded backoff).
    pub fn record_rate_limit_429(&self, model_id: &str, retry_after_secs: Option<u64>) {
        self.rate_limit_cooldowns
            .record_429(model_id, retry_after_secs);
    }

    /// Clear any active HTTP 429 cooldown for `model_id` upon successful completion.
    pub fn clear_rate_limit_cooldown(&self, model_id: &str) {
        self.rate_limit_cooldowns.record_success(model_id);
    }

    /// Returns `true` when `model_id` (or its provider namespace) is currently in an active 429 cooldown.
    #[must_use]
    pub fn is_in_rate_limit_cooldown(&self, model_id: &str) -> bool {
        if self.rate_limit_cooldowns.is_cooling_down(model_id) {
            return true;
        }
        if let Some(spec) = self.models.get(model_id)
            && self.rate_limit_cooldowns.is_cooling_down(&spec.provider)
        {
            return true;
        }
        false
    }

    /// Update live provider credit / remaining budget hints (`SCORE-03`).
    pub fn set_credit_budget_hints(&mut self, budgets: Vec<crate::usage::RemainingBudget>) {
        self.credit_budgets = budgets;
    }

    /// Return live provider credit / remaining budget hints if present (`SCORE-03`).
    #[must_use]
    pub fn credit_budget_hints(&self) -> Option<Vec<crate::usage::RemainingBudget>> {
        (!self.credit_budgets.is_empty()).then(|| self.credit_budgets.clone())
    }

    /// Register a `ServeablePassed` MENS checkpoint spec while preserving any `QualitySource::Measured`
    /// benchmark evidence across subsequent `apply_routing_reference()` passes.
    pub fn register_mens_spec(&mut self, spec: ModelSpec) {
        let measured = match spec.capabilities.quality_prior.as_ref().map(|p| &p.source) {
            Some(super::spec::QualitySource::Measured { score, cases, .. }) => {
                Some((*score, *cases))
            }
            _ => None,
        };
        let model_id = spec.id.clone();
        self.register(spec);
        if let Some((score, cases)) = measured
            && !self.bench.contains_key(&model_id)
        {
            let total_cases = i64::from(cases.max(25));
            let passed =
                ((f64::from(score) * total_cases as f64).round() as i64).clamp(0, total_cases);
            self.bench.insert(
                model_id,
                super::bench_evidence::BenchEvidence {
                    cases: total_cases,
                    passed,
                    errors: 0,
                    mean_score: f64::from(score),
                    resolved_model_id: None,
                    p50_ttft_ms: Some(40),
                    p50_latency_ms: Some(140),
                    p95_latency_ms: Some(280),
                    mean_tokens_per_sec: Some(65.0),
                    cost_per_solve_usd: Some(0.0),
                    tokens_per_solve: Some(512.0),
                    last_recorded_at_ms: 1_710_000_002_000,
                },
            );
            self.apply_routing_reference();
        }
    }

    /// Ingest a T3 Chat / provider status indicator string (`"operational"`, `"degraded"`, `"outage"`)
    /// and record the mapped [`super::spec::ModelOperationalStatus`].
    pub fn ingest_t3_status_indicator(
        &mut self,
        model_id: &str,
        indicator: &str,
    ) -> super::spec::ModelOperationalStatus {
        let status = super::spec::ModelOperationalStatus::parse_t3_indicator(indicator);
        self.operational_status.insert(model_id.to_string(), status);
        status
    }

    /// Reconcile a turn's exact credit/cost delta and billing tier (`VOX-ROUTER-T3-03`).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn reconcile_turn_cost_delta(
        &self,
        model_id: &str,
        has_user_byok: bool,
        pre_balance: Option<f64>,
        post_balance: Option<f64>,
        prompt_tokens: u32,
        completion_tokens: u32,
        cache_read_tokens: u32,
        reported_cost_usd: Option<f64>,
    ) -> super::spec::TurnCostDeltaReceipt {
        let spec = self.models.get(model_id);
        let tier = super::spec::TurnCostDeltaReceipt::classify_tier(spec, model_id, has_user_byok);
        let credits_deducted = match (pre_balance, post_balance) {
            (Some(before), Some(after)) => Some((before - after).max(0.0)),
            _ => None,
        };
        let cost_usd_delta = match tier {
            super::spec::CostProvenanceTier::LocalZeroCost
            | super::spec::CostProvenanceTier::FreeTier => 0.0,
            super::spec::CostProvenanceTier::Byok
            | super::spec::CostProvenanceTier::PlatformCredits => {
                if let Some(reported) = reported_cost_usd {
                    reported.max(0.0)
                } else if let Some(s) = spec {
                    let uncached_prompt = prompt_tokens.saturating_sub(cache_read_tokens) as f64;
                    let cached_prompt = cache_read_tokens as f64;
                    let completion = completion_tokens as f64;
                    if s.cost_per_1k_input > 0.0 || s.cost_per_1k_output > 0.0 {
                        let cache_rate = if s.cache_read_cost_per_1k > 0.0 {
                            s.cache_read_cost_per_1k
                        } else {
                            s.cost_per_1k_input * 0.1
                        };
                        (uncached_prompt / 1000.0) * s.cost_per_1k_input
                            + (cached_prompt / 1000.0) * cache_rate
                            + (completion / 1000.0) * s.cost_per_1k_output
                    } else {
                        ((prompt_tokens + completion_tokens) as f64 / 1000.0) * s.cost_per_1k
                    }
                } else {
                    0.0
                }
            }
        };
        super::spec::TurnCostDeltaReceipt {
            model_id: model_id.to_string(),
            tier,
            cost_usd_delta,
            credits_deducted,
            credits_remaining: post_balance,
            prompt_tokens,
            completion_tokens,
            cache_read_tokens,
        }
    }

    pub fn record_penalty(&mut self, model_id: String, category: TaskCategory, duration: Duration) {
        let expiry = SystemTime::now() + duration;
        self.penalty_map.insert((model_id, category), expiry);
    }

    pub fn is_penalized(&self, model_id: &str, category: TaskCategory) -> bool {
        if let Some(expiry) = self.penalty_map.get(&(model_id.to_string(), category)) {
            if *expiry > SystemTime::now() {
                return true;
            }
        }
        false
    }

    pub fn inject_scoreboard(&mut self, mut scores: HashMap<String, ModelScore>) {
        for (model_id, prev) in std::mem::take(&mut self.scoreboard) {
            if let Some(dest) = scores.get_mut(&model_id) {
                if dest.response_quality_ema.is_none() {
                    dest.response_quality_ema = prev.response_quality_ema;
                }
                if dest.benchmark_prior.is_none() {
                    dest.benchmark_prior = prev.benchmark_prior;
                }
            } else if prev.response_quality_ema.is_some() || prev.benchmark_prior.is_some() {
                scores.insert(model_id, prev);
            }
        }
        self.scoreboard = scores;
    }

    /// Aggregate multi-row `(model_id, task_category, strength_tag)` scoreboard slices into
    /// one `n_calls`-weighted [`ModelScore`] per `model_id` (`WR-04`).
    #[must_use]
    pub fn aggregate_scoreboard_rows(
        rows: &[vox_db::store::types::ModelScoreboardRow],
    ) -> HashMap<String, ModelScore> {
        let mut grouped: HashMap<String, Vec<&vox_db::store::types::ModelScoreboardRow>> =
            HashMap::new();
        for row in rows {
            grouped.entry(row.model_id.clone()).or_default().push(row);
        }

        let mut out = HashMap::with_capacity(grouped.len());
        for (model_id, group) in grouped {
            if group.len() == 1 {
                out.insert(model_id, ModelScore::from(group[0].clone()));
                continue;
            }
            let total_calls: i64 = group.iter().map(|r| r.n_calls.max(0)).sum();
            let total_successes: i64 = group.iter().map(|r| r.success_count.max(0)).sum();
            let use_equal_weights = total_calls == 0;
            let row_weight = |r: &vox_db::store::types::ModelScoreboardRow| -> f64 {
                if use_equal_weights {
                    1.0
                } else {
                    r.n_calls.max(0) as f64
                }
            };
            let row_weight_u128 = |r: &vox_db::store::types::ModelScoreboardRow| -> u128 {
                if use_equal_weights {
                    1
                } else {
                    r.n_calls.max(0) as u128
                }
            };

            let weight_sum: f64 = group.iter().map(|r| row_weight(r)).sum::<f64>().max(1.0);
            let success_rate = group
                .iter()
                .map(|r| r.success_rate * row_weight(r))
                .sum::<f64>()
                / weight_sum;
            let quality_score = group
                .iter()
                .map(|r| r.quality_score * row_weight(r))
                .sum::<f64>()
                / weight_sum;

            let mut cost_sum = 0.0_f64;
            let mut cost_w = 0.0_f64;
            let mut p50_sum = 0_u128;
            let mut p50_w = 0_u128;
            let mut ttft_sum = 0_u128;
            let mut ttft_w = 0_u128;
            let mut tpot_sum = 0.0_f64;
            let mut tpot_w = 0.0_f64;
            let mut goodput_sum = 0.0_f64;
            let mut goodput_w = 0.0_f64;

            for r in &group {
                let wf = row_weight(r);
                let wi = row_weight_u128(r);
                if wf > 0.0 {
                    if let Some(c) = r.cost_per_success_usd {
                        cost_sum += c * wf;
                        cost_w += wf;
                    }
                    if let Some(tpot) = r.p95_tpot_ms {
                        tpot_sum += tpot * wf;
                        tpot_w += wf;
                    }
                    if let Some(gp) = r.goodput_tokens_per_sec {
                        goodput_sum += gp * wf;
                        goodput_w += wf;
                    }
                }
                if wi > 0 {
                    if let Some(lat) = r.p50_latency_ms
                        && lat > 0
                    {
                        p50_sum = p50_sum.saturating_add((lat as u128).saturating_mul(wi));
                        p50_w = p50_w.saturating_add(wi);
                    }
                    if let Some(ttft) = r.p95_ttft_ms
                        && ttft > 0
                    {
                        ttft_sum = ttft_sum.saturating_add((ttft as u128).saturating_mul(wi));
                        ttft_w = ttft_w.saturating_add(wi);
                    }
                }
            }

            out.insert(
                model_id,
                ModelScore {
                    success_rate,
                    quality_score,
                    cost_per_success_usd: (cost_w > 0.0).then(|| cost_sum / cost_w),
                    p50_latency_ms: (p50_w > 0)
                        .then(|| ((p50_sum / p50_w).min(i64::MAX as u128)) as i64),
                    n_calls: total_calls,
                    success_count: total_successes,
                    p95_ttft_ms: (ttft_w > 0)
                        .then(|| ((ttft_sum / ttft_w).min(i64::MAX as u128)) as i64),
                    p95_tpot_ms: (tpot_w > 0.0).then(|| tpot_sum / tpot_w),
                    goodput_tokens_per_sec: (goodput_w > 0.0).then(|| goodput_sum / goodput_w),
                    response_quality_ema: None,
                    benchmark_prior: None,
                },
            );
        }
        out
    }

    /// Aggregate `(model_id, task_category, strength_tag)` scoreboard slices per
    /// `(model_id, normalized_task_category)` (`SCORE-02`).
    #[must_use]
    pub fn aggregate_task_scoreboard_rows(
        rows: &[vox_db::store::types::ModelScoreboardRow],
    ) -> HashMap<(String, String), ModelScore> {
        let mut by_task: HashMap<(String, String), Vec<vox_db::store::types::ModelScoreboardRow>> =
            HashMap::new();
        for row in rows {
            let task_key = normalize_task_category_key(&row.task_category);
            if task_key.is_empty() {
                continue;
            }
            by_task
                .entry((row.model_id.clone(), task_key))
                .or_default()
                .push(row.clone());
        }
        let mut out = HashMap::with_capacity(by_task.len());
        for ((model_id, task_key), slice) in by_task {
            let mut single = Self::aggregate_scoreboard_rows(&slice);
            if let Some(score) = single.remove(&model_id) {
                out.insert((model_id, task_key), score);
            }
        }
        out
    }

    /// Aggregate and inject multi-row scoreboard slices into both task-scoped and model-wide
    /// scoreboards while preserving any existing in-memory `response_quality_ema` and
    /// `benchmark_prior` values (`WR-04`, `SCORE-02`).
    pub fn inject_scoreboard_rows(&mut self, rows: &[vox_db::store::types::ModelScoreboardRow]) {
        let aggregated = Self::aggregate_scoreboard_rows(rows);
        self.inject_scoreboard(aggregated);

        let mut task_scores = Self::aggregate_task_scoreboard_rows(rows);
        for ((model_id, task_key), prev) in std::mem::take(&mut self.task_scoreboard) {
            if let Some(dest) = task_scores.get_mut(&(model_id.clone(), task_key.clone())) {
                if dest.response_quality_ema.is_none() {
                    dest.response_quality_ema = prev.response_quality_ema;
                }
                if dest.benchmark_prior.is_none() {
                    dest.benchmark_prior = prev.benchmark_prior;
                }
            } else if prev.response_quality_ema.is_some() || prev.benchmark_prior.is_some() {
                task_scores.insert((model_id, task_key), prev);
            }
        }
        for ((model_id, _), dest) in &mut task_scores {
            if let Some(global) = self.scoreboard.get(model_id) {
                if dest.response_quality_ema.is_none() {
                    dest.response_quality_ema = global.response_quality_ema;
                }
                if dest.benchmark_prior.is_none() {
                    dest.benchmark_prior = global.benchmark_prior.clone();
                }
            }
        }
        self.task_scoreboard = task_scores;
    }

    /// Task-scoped score for `(model_id, task)`, returning the task-specific slice when
    /// `n_calls > 0` and falling back to the aggregated `model_id` score (`SCORE-02`).
    #[must_use]
    pub fn score_for_task(&self, model_id: &str, task: TaskCategory) -> Option<&ModelScore> {
        let task_key = normalize_task_category_key(&format!("{task:?}"));
        if let Some(task_score) = self.task_scoreboard.get(&(model_id.to_string(), task_key))
            && task_score.n_calls > 0
        {
            return Some(task_score);
        }
        self.scoreboard.get(model_id)
    }

    /// Apply a cached [`AutonomicScoringOverlay`] without clobbering richer live values (`SCORE-02`).
    pub fn apply_autonomic_scoring_overlay(&mut self, overlay: &AutonomicScoringOverlay) {
        if !overlay.scoreboard_rows.is_empty() {
            self.inject_scoreboard_latency(&overlay.scoreboard_rows);
            self.inject_scoreboard_rows(&overlay.scoreboard_rows);
        }
        for (model_id, &ema) in &overlay.response_quality_ema {
            let clamped = ema.clamp(0.0, 1.0);
            let entry = self
                .scoreboard
                .entry(model_id.clone())
                .or_insert_with(|| ModelScore {
                    success_rate: 1.0,
                    quality_score: 1.0,
                    n_calls: 1,
                    success_count: 1,
                    ..ModelScore::default()
                });
            if entry.response_quality_ema.is_none() {
                entry.response_quality_ema = Some(clamped);
            }
            for ((mid, _), ts) in &mut self.task_scoreboard {
                if mid == model_id && ts.response_quality_ema.is_none() {
                    ts.response_quality_ema = Some(clamped);
                }
            }
        }
        for (model_id, prior) in &overlay.benchmark_priors {
            self.set_model_benchmark_prior(model_id, prior.clone());
        }
        for (model_id, &(alpha, beta)) in &overlay.arm_stats {
            self.arm_stats
                .entry(model_id.clone())
                .or_insert((alpha, beta));
        }
    }

    /// Hydrate cached `autonomic-scoring-overlay.v1.json` and `external-benchmark-priors.v1.json`
    /// from `cache_dir` if present on disk (`SCORE-02`).
    pub fn hydrate_cached_scoring_overlays_from_dir(&mut self, cache_dir: &std::path::Path) {
        let overlay_path = cache_dir.join("autonomic-scoring-overlay.v1.json");
        if let Ok(raw) = std::fs::read_to_string(&overlay_path)
            && let Ok(overlay) = serde_json::from_str::<AutonomicScoringOverlay>(&raw)
        {
            self.apply_autonomic_scoring_overlay(&overlay);
        }
        let priors_path = cache_dir.join("external-benchmark-priors.v1.json");
        if let Ok(raw) = std::fs::read_to_string(&priors_path)
            && let Ok(priors) = serde_json::from_str::<
                HashMap<String, super::bench_evidence::ExternalBenchmarkPrior>,
            >(&raw)
        {
            for (model_id, prior) in priors {
                self.set_model_benchmark_prior(&model_id, prior);
            }
        }
    }

    /// Update the deterministic `ResponseQualityAnalyzer` EMA (`0.0..=1.0`, normalized from `0..=100`)
    /// for `model_id` in the live scoreboard (`T3-ROUTER-DPO-FLY-02`).
    pub fn record_response_quality_observation(
        &mut self,
        model_id: &str,
        quality_score_0_100: f64,
    ) {
        let normalized = (quality_score_0_100 / 100.0).clamp(0.0, 1.0);
        let entry = self
            .scoreboard
            .entry(model_id.to_string())
            .or_insert_with(|| ModelScore {
                success_rate: 1.0,
                quality_score: 1.0,
                n_calls: 1,
                success_count: 1,
                ..ModelScore::default()
            });
        let updated_ema = match entry.response_quality_ema {
            Some(prev) => (prev * 0.75 + normalized * 0.25).clamp(0.0, 1.0),
            None => normalized,
        };
        entry.response_quality_ema = Some(updated_ema);
        for ((mid, _), ts) in &mut self.task_scoreboard {
            if mid == model_id {
                ts.response_quality_ema = Some(updated_ema);
            }
        }
    }

    /// Attach an [`super::bench_evidence::ExternalBenchmarkPrior`] to `model_id`'s scoreboard entry (`T3-ROUTER-DPO-FLY-01`).
    pub fn set_model_benchmark_prior(
        &mut self,
        model_id: &str,
        prior: super::bench_evidence::ExternalBenchmarkPrior,
    ) {
        let entry = self
            .scoreboard
            .entry(model_id.to_string())
            .or_insert_with(|| ModelScore {
                success_rate: 1.0,
                quality_score: 1.0,
                n_calls: 1,
                success_count: 1,
                ..ModelScore::default()
            });
        entry.benchmark_prior = Some(prior.clone());
        for ((mid, _), ts) in &mut self.task_scoreboard {
            if mid == model_id {
                ts.benchmark_prior = Some(prior.clone());
            }
        }
    }

    /// Replace the benchmark evidence and restamp every quality prior from it.
    pub fn inject_benchmark_evidence(
        &mut self,
        evidence: HashMap<String, super::bench_evidence::BenchEvidence>,
    ) {
        self.bench = evidence;
        self.apply_routing_reference();
    }

    /// Inject every persisted routing signal — scoreboard (+ observed p50), arm stats,
    /// observed pricing, and benchmark evidence — then restamp priors. Each source is
    /// best-effort: a failing query leaves that signal at its prior state. The one builder
    /// every surface (daemon, GUI, CLI `--model auto`) uses so they route identically.
    pub async fn inject_evidence_from_db(&mut self, db: &vox_db::VoxDb) {
        if let Ok(rows) = db.get_model_scoreboard(7).await {
            self.inject_scoreboard_latency(&rows);
            self.inject_scoreboard_rows(&rows);
        }
        if let Ok(arms) = db.list_model_arm_stats(7).await {
            self.inject_arm_stats(arms);
        }
        if let Ok(pricing) = db.get_pricing_catalog().await {
            self.inject_pricing_catalog(pricing);
        }
        match super::bench_evidence::load(db, super::bench_evidence::BENCH_EVIDENCE_WINDOW_DAYS)
            .await
        {
            Ok(ev) => self.inject_benchmark_evidence(ev),
            Err(_) => {
                self.apply_routing_reference();
            }
        }
        if let Some(bundle) = super::intelligence_bundle::load_cached_bundle_if_valid(None) {
            self.apply_community_intelligence_bundle(&bundle);
        }
    }

    #[must_use]
    pub fn bench_evidence(&self, model_id: &str) -> Option<&super::bench_evidence::BenchEvidence> {
        self.bench.get(model_id)
    }

    pub fn inject_arm_stats(&mut self, stats: HashMap<String, (u32, u32)>) {
        self.arm_stats = stats;
    }

    #[must_use]
    pub fn arm_stats_snapshot(&self) -> &HashMap<String, (u32, u32)> {
        &self.arm_stats
    }

    #[must_use]
    pub fn scoreboard_snapshot(&self) -> &HashMap<String, ModelScore> {
        &self.scoreboard
    }

    /// Record a bandit outcome for `model_id` and update the in-memory Beta posterior.
    /// `success = true` increments the success counter; `false` increments failures.
    /// Used by [`crate::calibration::ContextualBandit`] to feed outcomes back.
    pub fn record_bandit_outcome(&mut self, model_id: &str, success: bool) {
        let entry = self.arm_stats.entry(model_id.to_string()).or_insert((0, 0));
        if success {
            entry.0 = entry.0.saturating_add(1);
        } else {
            entry.1 = entry.1.saturating_add(1);
        }
    }

    pub fn inject_pricing_catalog(
        &mut self,
        pricing: Vec<vox_db::store::types::ModelPricingCatalogRow>,
    ) {
        for row in pricing {
            if row.confidence == "medium" || row.confidence == "high" {
                if let Some(spec) = self.models.get_mut(&row.model_id) {
                    if let Some(blended) = row.observed_blended_per_1k {
                        tracing::info!(
                            model_id = %row.model_id,
                            catalog_price = %spec.cost_per_1k,
                            observed_price = %blended,
                            confidence = %row.confidence,
                            "Calibrating model price from telemetry loop"
                        );
                        spec.cost_per_1k = blended;
                        spec.observed_cost_per_1k = Some(blended);

                        // If provider separates inputs/outputs, override those too
                        if let Some(input) = row.observed_input_per_1k {
                            spec.cost_per_1k_input = input;
                        }
                        if let Some(output) = row.observed_output_per_1k {
                            spec.cost_per_1k_output = output;
                        }
                        spec.pricing_source = super::spec::PricingSource::Telemetry;
                    }
                }
            }
        }
        self.apply_routing_reference();
    }

    /// Inject observed p50 latency from the `model_scoreboard` into each matching
    /// [`ModelSpec`]'s `capabilities.latency_p50_ms`, closing the gap where the scorer's
    /// `crate::models::scoring::latency_score` read only the *static* catalog field and
    /// never the measured telemetry p50.
    ///
    /// Mirrors [`Self::inject_pricing_catalog`]: only rows with a positive, present
    /// `p50_latency_ms` overwrite the spec, and only for models already in the registry.
    /// Returns the number of specs updated (useful for logging / tests).
    pub fn inject_scoreboard_latency(
        &mut self,
        rows: &[vox_db::store::types::ModelScoreboardRow],
    ) -> usize {
        let mut weighted_by_id: HashMap<&str, (u128, u128)> = HashMap::new();
        for row in rows {
            let Some(p50) = row.p50_latency_ms else {
                continue;
            };
            if p50 <= 0 {
                continue;
            }
            let w = row.n_calls.max(1) as u128;
            let entry = weighted_by_id
                .entry(row.model_id.as_str())
                .or_insert((0, 0));
            entry.0 = entry.0.saturating_add((p50 as u128).saturating_mul(w));
            entry.1 = entry.1.saturating_add(w);
        }

        let mut updated = 0;
        for (model_id, (sum, weight)) in weighted_by_id {
            if weight == 0 {
                continue;
            }
            if let Some(spec) = self.models.get_mut(model_id) {
                let avg = sum / weight;
                let clamped = avg.min(u32::MAX as u128) as u32;
                tracing::debug!(
                    model_id = %model_id,
                    catalog_p50 = ?spec.capabilities.latency_p50_ms,
                    observed_p50 = clamped,
                    "Calibrating model latency p50 from scoreboard telemetry"
                );
                spec.capabilities.latency_p50_ms = Some(clamped);
                updated += 1;
            }
        }
        updated
    }

    /// Apply supplementary pricing from the LiteLLM oracle.
    ///
    /// Fills fields that OpenRouter doesn't expose (cache-hit prices, Anthropic models, etc.).
    /// Will not overwrite an entry whose `pricing_source` is already `Telemetry`.
    pub fn apply_litellm_pricing(
        &mut self,
        entries: &std::collections::HashMap<String, crate::catalog::LiteLLMPricingEntry>,
    ) {
        use super::spec::PricingSource;

        for (litellm_id, entry) in entries {
            // Build a candidate list of IDs to try (exact → prefixed → suffix).
            let suffix = litellm_id
                .split('/')
                .next_back()
                .unwrap_or(litellm_id.as_str());
            let with_provider = entry
                .litellm_provider
                .as_deref()
                .map(|p| format!("{}/{}", p, suffix));

            let mut target_keys: Vec<String> = Vec::new();
            if self.models.contains_key(litellm_id.as_str()) {
                target_keys.push(litellm_id.clone());
            }
            if let Some(ref wp) = with_provider
                && self.models.contains_key(wp.as_str())
                && !target_keys.contains(wp)
            {
                target_keys.push(wp.clone());
            }
            // Match exact bare-slug across canonical provider namespaces (e.g. OpenRouter `google/<slug>`
            // AND `GoogleDirect` `google-direct/<slug>`, or `anthropic/<slug>`) so coexistence never aborts.
            for k in self.models.keys() {
                let exact_provider_slug = k == suffix
                    || k.strip_prefix("google/") == Some(suffix)
                    || k.strip_prefix("google-direct/") == Some(suffix)
                    || k.strip_prefix("anthropic/") == Some(suffix);
                if exact_provider_slug && !target_keys.contains(k) {
                    target_keys.push(k.clone());
                }
            }
            if target_keys.is_empty() {
                let slash_suffix = format!("/{suffix}");
                let mut matches = self
                    .models
                    .keys()
                    .filter(|k| k.as_str() == suffix || k.ends_with(&slash_suffix));
                if let (Some(key), None) = (matches.next().cloned(), matches.next()) {
                    target_keys.push(key);
                } else {
                    tracing::debug!(
                        target: "vox.orchestrator.models",
                        suffix,
                        litellm_id,
                        "ambiguous or missing suffix match in apply_litellm_pricing; skipping"
                    );
                }
            }

            for key in target_keys {
                let Some(spec) = self.models.get_mut(&key) else {
                    continue;
                };

                // Telemetry is always the highest-trust source; never downgrade it.
                if spec.pricing_source == PricingSource::Telemetry {
                    continue;
                }

                if let Some(cost_in) = entry.cost_per_1k_input {
                    if cost_in > 0.0 {
                        spec.cost_per_1k_input = cost_in;
                    }
                }
                if let Some(cost_out) = entry.cost_per_1k_output {
                    if cost_out > 0.0 {
                        spec.cost_per_1k_output = cost_out;
                        spec.cost_per_1k = cost_out; // keep legacy blended field in sync
                    }
                }
                if let Some(cache_create) = entry.cache_creation_cost_per_1k {
                    spec.cache_creation_cost_per_1k = cache_create;
                }
                if let Some(cache_read) = entry.cache_read_cost_per_1k {
                    spec.cache_read_cost_per_1k = cache_read;
                }
                if let Some(caching) = entry.supports_prompt_caching {
                    spec.supports_prompt_caching = caching;
                }
                if !matches!(
                    spec.pricing_source,
                    PricingSource::GoogleDirect | PricingSource::AnthropicDirect
                ) {
                    spec.pricing_source = PricingSource::LiteLLM;
                }
            }
        }
    }

    pub fn scoreboard_len(&self) -> usize {
        self.scoreboard.len()
    }

    pub fn get_score(&self, model_id: &str) -> Option<&ModelScore> {
        self.scoreboard.get(model_id)
    }

    pub(crate) fn matches_strength(m: &ModelSpec, strength: crate::models::StrengthTag) -> bool {
        m.strengths
            .iter()
            .any(|s| *s == strength || *s == crate::models::StrengthTag::Generalist)
    }

    /// Credential gate used by the canonical selector: true iff the provider's
    /// primary key is resolvable right now (local providers always pass).
    pub(crate) fn key_is_present_for(m: &ModelSpec) -> bool {
        // Through `inference_wire_for` so a test can pin the provider set per thread
        // (`key_guard::set_test_key_availability`). `OpenRouterFallback` requires `m.id` to be
        // a genuine `vendor/model` OpenRouter slug (excluding internal `google-direct/*` /
        // `anthropic-direct/*` prefixes or bare vendor-native IDs).
        match super::key_guard::inference_wire_for(&m.provider_type) {
            Some(super::key_guard::InferenceWire::Native) => true,
            Some(super::key_guard::InferenceWire::OpenRouterFallback) => {
                m.id.contains('/')
                    && !m.id.starts_with("google-direct/")
                    && !m.id.starts_with("anthropic-direct/")
            }
            None => false,
        }
    }

    pub(super) fn min_refresh_interval() -> Duration {
        let secs = vox_secrets::resolve_secret(
            vox_secrets::SecretId::VoxOpenRouterCatalogMinRefreshIntervalSecs,
        )
        .expose()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(3600);
        Duration::from_secs(secs.max(30))
    }

    pub(super) fn jitter_ms() -> u64 {
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxOpenRouterCatalogRefreshJitterMs)
            .expose()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
            .min(60_000)
    }
}

pub(super) use super::{
    ModelTier, bench_evidence, family, intelligence_bundle, key_guard, ranking, reference, scoring,
    select, spec, tiering,
};

mod catalog_seed;
mod conversational_routing;
mod conversational_workflows;
mod mens_spoke_routing;
mod predict_candidate;
mod selection_queries;
mod sota_harness_eval;

pub use mens_spoke_routing::{
    B3_RETRIEVAL_EMBEDDER_PIN, research_expert_reward_hook, route_retrieval_lane_to_embedder,
};
pub use predict_candidate::PredictLocalCandidate;
#[cfg(feature = "runtime")]
pub use selection_queries::llm_config_for_spec;

#[cfg(all(test, feature = "runtime"))]
mod tests;

#[cfg(test)]
mod scoreboard_aggregation_tests {
    use super::*;
    use vox_db::store::types::ModelScoreboardRow;

    fn sample_row(
        model_id: &str,
        task_category: &str,
        n_calls: i64,
        success_rate: f64,
        quality_score: f64,
        p50_latency_ms: Option<i64>,
    ) -> ModelScoreboardRow {
        ModelScoreboardRow {
            model_id: model_id.into(),
            task_category: task_category.into(),
            strength_tag: "codegen".into(),
            window_days: 7,
            n_calls,
            success_rate,
            p50_latency_ms,
            p99_latency_ms: None,
            cost_per_success_usd: Some(0.01),
            quality_score,
            updated_at_ms: 1_760_000_000_000,
            success_count: ((n_calls as f64) * success_rate).round() as i64,
            cumulative_cost_usd: 0.1,
            p95_ttft_ms: Some(150),
            p95_tpot_ms: Some(12.0),
            goodput_tokens_per_sec: Some(65.0),
        }
    }

    #[test]
    fn multi_row_scoreboard_aggregates_weighted_by_n_calls_and_preserves_ema_and_bench_prior() {
        let mut reg = ModelRegistry::default();
        reg.clear();
        reg.record_response_quality_observation("acme/multi", 80.0);
        let prior = super::bench_evidence::ExternalBenchmarkPrior {
            swe_bench_verified: Some(0.72),
            ..Default::default()
        };
        reg.set_model_benchmark_prior("acme/multi", prior.clone());

        let rows = vec![
            sample_row("acme/multi", "codegen", 90, 0.90, 0.80, Some(200)),
            sample_row("acme/multi", "review", 10, 0.40, 0.30, Some(1200)),
        ];
        reg.inject_scoreboard_rows(&rows);

        let score = reg.get_score("acme/multi").expect("aggregated score");
        assert_eq!(score.n_calls, 100);
        assert_eq!(score.success_count, 85);
        assert!((score.success_rate - 0.85).abs() < 1e-9);
        assert!((score.quality_score - 0.75).abs() < 1e-9);
        assert_eq!(score.p50_latency_ms, Some(300));
        assert_eq!(score.response_quality_ema, Some(0.80));
        assert_eq!(score.benchmark_prior, Some(prior.clone()));

        // Task-scoped lookup returns distinct CodeGen vs Review slices while preserving EMA + prior
        let codegen = reg
            .score_for_task("acme/multi", TaskCategory::CodeGen)
            .expect("codegen task slice");
        assert_eq!(codegen.n_calls, 90);
        assert!((codegen.success_rate - 0.90).abs() < 1e-9);
        assert_eq!(codegen.response_quality_ema, Some(0.80));
        assert_eq!(codegen.benchmark_prior, Some(prior.clone()));

        let review = reg
            .score_for_task("acme/multi", TaskCategory::Review)
            .expect("review task slice");
        assert_eq!(review.n_calls, 10);
        assert!((review.success_rate - 0.40).abs() < 1e-9);
        assert_eq!(review.response_quality_ema, Some(0.80));
        assert_eq!(review.benchmark_prior, Some(prior));

        // Unseen task falls back to aggregated model score
        let research = reg
            .score_for_task("acme/multi", TaskCategory::Research)
            .expect("fallback aggregate score");
        assert_eq!(research.n_calls, 100);
    }

    #[test]
    fn rate_limit_429_cooldown_temporarily_gates_operational_status_and_clears() {
        let mut reg = ModelRegistry::default();
        reg.clear();
        assert!(reg.operational_status("acme/rl-model").is_routable());

        reg.record_rate_limit_429("acme/rl-model", Some(5));
        assert!(reg.is_in_rate_limit_cooldown("acme/rl-model"));
        assert!(!reg.operational_status("acme/rl-model").is_routable());

        reg.clear_rate_limit_cooldown("acme/rl-model");
        assert!(!reg.is_in_rate_limit_cooldown("acme/rl-model"));
        assert!(reg.operational_status("acme/rl-model").is_routable());

        reg.set_credit_budget_hints(vec![crate::usage::RemainingBudget {
            provider: "openrouter".into(),
            model: "*".into(),
            calls_used: 100,
            daily_limit: 1000,
            remaining: 900,
            cost_today: 1.0,
            rate_limited: false,
        }]);
        assert_eq!(reg.credit_budget_hints().expect("hints").len(), 1);
    }
}
