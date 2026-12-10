//! The selector's ranked, explained candidate list: the same filter chain and ordering as
//! `ModelRegistry::best_for_with_filter`, recording why each excluded model was excluded and
//! each candidate's `ScoreParts`. `best_for_with_filter` returns this ranking's first entry, so
//! an explanation cannot disagree with the choice.

use super::RoutingTask;
use super::scoring::{ScoreParts, auto_score_parts};
use super::spec::task_category_strength;
use super::{ModelRegistry, ModelSpec, ProviderType, StrengthTag, TaskCategory};
use crate::config::CostPreference;

/// Why a registered model was not a candidate.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Exclusion {
    /// Recently abstained on this task category.
    Penalized,
    /// Free models are skipped in performance mode.
    FreeInPerformanceMode,
    /// Estimated request cost is above the configured per-request safety cap.
    OverRequestCostCap,
    /// Estimated cost is above the task's own budget.
    OverTaskBudget,
    /// `VOX_ROUTE_*` policy excludes it.
    RoutePolicy,
    /// Local-only privacy mode excludes cloud models.
    PrivacyLocalOnly,
    /// Not suited to this task category.
    StrengthMismatch,
    /// The caller's own filter.
    Filtered,
    /// No resolvable key for its provider.
    NoProviderKey,
    /// The mode keeps flagships out while another model fits.
    FlagshipExcludedByMode,
    /// Free mode: only zero-cost models (`mode_select::DispatchGate`).
    NotFree,
    /// Today's exploration budget is spent, so unpriced models are skipped (`DispatchGate`).
    ExplorationBudgetSpent,
    /// Its provider has no usage budget left today (`DispatchGate`).
    ProviderBudgetExhausted,
    /// A newer member of its family is a candidate.
    Superseded { by: String },
    /// Its graded `vox models bench` pass rate is confidently below the floor.
    FailedBenchmark,
    /// Tombstoned or marked in operational outage (`!operational_status.is_routable()`).
    Outage,
}

/// A candidate and the parts of its routing score.
#[derive(Debug, Clone)]
pub struct RankedModel {
    pub spec: ModelSpec,
    pub parts: ScoreParts,
}

/// Candidates best-first, and every excluded model with its reason.
#[derive(Debug, Clone, Default)]
pub struct Ranking {
    pub ranked: Vec<RankedModel>,
    pub excluded: Vec<(String, Exclusion)>,
}

impl Ranking {
    /// The model routing picks: the first ranked candidate.
    #[must_use]
    pub fn chosen(&self) -> Option<&ModelSpec> {
        self.ranked.first().map(|r| &r.spec)
    }
}

/// How much higher (0–1 quality prior) the mode's pick must be when strength tags are ignored
/// before the tags stop gating. Tags are catalog heuristics, so a gap this wide is stronger
/// evidence than a missing tag. Vision tags always gate: a text-only model cannot stand in.
const STRENGTH_OVERRIDE_MARGIN: f64 = 0.15;

impl ModelRegistry {
    /// Lookup recorded contextual-bandit `(alpha, beta)` (`(successes, failures)`) observations for `model_id`.
    #[must_use]
    pub fn arm_stats_for(&self, model_id: &str) -> Option<(u32, u32)> {
        self.arm_stats.get(model_id).copied()
    }

    /// The ranking behind [`Self::best_for_with_filter`], with the same two passes: penalties
    /// are respected unless that leaves nothing.
    pub fn rank_with_filter(
        &self,
        task_type: TaskCategory,
        complexity: u8,
        preference: CostPreference,
        allow_free_in_performance_mode: bool,
        mut filter: impl FnMut(&ModelSpec) -> Option<Exclusion>,
        task: Option<&RoutingTask>,
    ) -> Ranking {
        let strength = task_category_strength(task_type);
        let mut ranking = |enforce_strength: bool| {
            let first = self.rank_pass(
                task_type,
                strength,
                complexity,
                preference,
                allow_free_in_performance_mode,
                &mut filter,
                true,
                task,
                enforce_strength,
            );
            if !first.ranked.is_empty() {
                return first;
            }
            self.rank_pass(
                task_type,
                strength,
                complexity,
                preference,
                allow_free_in_performance_mode,
                &mut filter,
                false,
                task,
                enforce_strength,
            )
        };
        let gated = ranking(true);
        if matches!(strength, StrengthTag::Vision | StrengthTag::Visus) {
            return gated;
        }
        let open = ranking(false);
        let quality = |r: &Ranking| {
            r.chosen()
                .and_then(|m| m.capabilities.quality_prior.as_ref())
                .map(|p| p.value)
        };
        match (quality(&gated), quality(&open)) {
            (Some(g), Some(o)) if o >= g + STRENGTH_OVERRIDE_MARGIN => open,
            (None, Some(_)) if gated.ranked.is_empty() => open,
            _ => gated,
        }
    }

    /// [`Self::rank_with_filter`] for a task, with [`Self::best_for_task_with_filter`]'s
    /// adjustments (research hints route as Research; two or more tool hints raise complexity to 7).
    pub fn rank_task_with_filter(
        &self,
        task: &RoutingTask,
        preference: CostPreference,
        filter: impl FnMut(&ModelSpec) -> Option<Exclusion>,
    ) -> Ranking {
        let mut complexity = task.complexity;
        let mut task_type = task.category;
        if !task.research_hints.is_empty() && task_type != TaskCategory::Research {
            task_type = TaskCategory::Research;
        }
        if task.tool_hints.len() >= 2 && complexity < 7 {
            complexity = 7;
        }
        self.rank_with_filter(task_type, complexity, preference, false, filter, Some(task))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rank_pass(
        &self,
        task_type: TaskCategory,
        strength: StrengthTag,
        complexity: u8,
        preference: CostPreference,
        allow_free_in_performance_mode: bool,
        filter: &mut dyn FnMut(&ModelSpec) -> Option<Exclusion>,
        respect_penalties: bool,
        task: Option<&RoutingTask>,
        enforce_strength: bool,
    ) -> Ranking {
        let safety_cap = vox_config::load_model_routing_config()
            .safety
            .max_cost_usd_per_request;
        let privacy_local_only = crate::route_policy::inference_privacy_local_only_from_env();
        let scoreboard = self.scoreboard_snapshot();
        let budget_hints = self.credit_budget_hints();
        let mut excluded: Vec<(String, Exclusion)> = Vec::new();
        let mut candidates: Vec<&ModelSpec> = Vec::new();
        // Eligible but for a strength tag: they still supersede older family members, so a
        // stale tagged entry cannot outlive its untagged successor.
        let mut untagged_successors: Vec<&ModelSpec> = Vec::new();
        for m in self.models_iter() {
            let why = if !self.operational_status(&m.id).is_routable() {
                Some(Exclusion::Outage)
            } else if self.is_in_rate_limit_cooldown(&m.id) {
                Some(Exclusion::Outage)
            } else if respect_penalties && self.is_penalized(&m.id, task_type) {
                Some(Exclusion::Penalized)
            } else if preference == CostPreference::Performance
                && m.is_free
                && !allow_free_in_performance_mode
            {
                Some(Exclusion::FreeInPerformanceMode)
            } else if request_cost(m, task) > safety_cap {
                Some(Exclusion::OverRequestCostCap)
            } else if over_task_budget(m, task, scoreboard) {
                Some(Exclusion::OverTaskBudget)
            } else if !crate::route_policy::route_policy_allows_model(m) {
                Some(Exclusion::RoutePolicy)
            } else if !crate::route_policy::privacy_allows_model_for_mode(m, privacy_local_only) {
                Some(Exclusion::PrivacyLocalOnly)
            } else if enforce_strength && !Self::matches_strength(m, strength) {
                Some(Exclusion::StrengthMismatch)
            } else {
                filter(m)
            };
            match why {
                Some(Exclusion::StrengthMismatch)
                    if !matches!(strength, StrengthTag::Vision | StrengthTag::Visus)
                        && filter(m).is_none() =>
                {
                    untagged_successors.push(m);
                    excluded.push((m.id.clone(), Exclusion::StrengthMismatch));
                }
                Some(e) => excluded.push((m.id.clone(), e)),
                None => candidates.push(m),
            }
        }
        let leaders = super::family::FamilyLeaderSet::from_specs(
            candidates.iter().chain(untagged_successors.iter()).copied(),
            self,
        );
        let mut ranked: Vec<RankedModel> = Vec::new();
        for m in &candidates {
            let health = super::family::endpoint_health_for_spec(m, self);
            if let Some(by) = leaders.superseded_by(m, health) {
                excluded.push((m.id.clone(), Exclusion::Superseded { by }));
            } else {
                let mut parts = auto_score_parts(
                    m,
                    complexity,
                    false,
                    task.and_then(|t| t.context_fill_ratio),
                    preference,
                    budget_hints.as_deref(),
                    self.score_for_task(&m.id, task_type)
                        .or_else(|| scoreboard.get(&m.id)),
                );
                let latest_delta =
                    super::family::latest_endpoint_metrics_bonus(m, health, &leaders);
                if latest_delta != 0.0 {
                    parts.telemetry += latest_delta;
                    parts.total += latest_delta;
                }
                let bandit_flag =
                    crate::orchestration_feature_flags::orchestration_feature_flags_cached()
                        .contextual_bandit_enabled();
                if let Some((alpha, beta)) = self.arm_stats_for(&m.id)
                    && (bandit_flag || alpha.saturating_add(beta) > 0)
                {
                    parts.total += bandit_posterior_mean_bonus(alpha, beta);
                }
                ranked.push(RankedModel {
                    spec: (*m).clone(),
                    parts,
                });
            }
        }
        let prefer_mesh = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxRoutingPreferMesh)
            .expose()
            .map(|s: &str| s.trim() == "true")
            .unwrap_or(false);
        ranked.sort_by(|a, b| self.rank_order_with_mesh(b, a, prefer_mesh));
        Ranking { ranked, excluded }
    }

    /// `Greater` when `a` should be chosen over `b`: score, then cheaper, then higher observed
    /// success, then lower observed latency, then mesh when mesh is preferred, then larger
    /// `param_count_b`, then alias/newer release, then smaller id.
    pub(crate) fn rank_order(&self, a: &RankedModel, b: &RankedModel) -> std::cmp::Ordering {
        let prefer_mesh = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxRoutingPreferMesh)
            .expose()
            .map(|s: &str| s.trim() == "true")
            .unwrap_or(false);
        self.rank_order_with_mesh(a, b, prefer_mesh)
    }

    pub(crate) fn rank_order_with_mesh(
        &self,
        a: &RankedModel,
        b: &RankedModel,
        prefer_mesh: bool,
    ) -> std::cmp::Ordering {
        let sb = self.scoreboard_snapshot();
        let success = |m: &ModelSpec| sb.get(&m.id).map(|s| s.success_rate).unwrap_or(0.5);
        let latency = |m: &ModelSpec| sb.get(&m.id).and_then(|s| s.p50_latency_ms).unwrap_or(2000);
        let params = |m: &ModelSpec| {
            m.capabilities
                .param_count_b
                .filter(|p| p.is_finite() && *p > 0.0)
                .unwrap_or(0.0)
        };
        a.parts
            .total
            .total_cmp(&b.parts.total)
            .then_with(|| b.spec.cost_per_1k.total_cmp(&a.spec.cost_per_1k))
            .then_with(|| success(&a.spec).total_cmp(&success(&b.spec)))
            .then_with(|| latency(&b.spec).cmp(&latency(&a.spec)))
            .then_with(|| {
                if prefer_mesh {
                    (a.spec.provider_type == ProviderType::PopuliMesh)
                        .cmp(&(b.spec.provider_type == ProviderType::PopuliMesh))
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| params(&a.spec).total_cmp(&params(&b.spec)))
            .then_with(|| {
                a.spec
                    .capabilities
                    .is_alias_target
                    .cmp(&b.spec.capabilities.is_alias_target)
            })
            .then_with(|| {
                a.spec
                    .capabilities
                    .released_at
                    .unwrap_or(0)
                    .cmp(&b.spec.capabilities.released_at.unwrap_or(0))
            })
            .then_with(|| {
                super::family::version_tuple_for_spec(&a.spec)
                    .cmp(&super::family::version_tuple_for_spec(&b.spec))
            })
            .then_with(|| b.spec.id.cmp(&a.spec.id))
    }
}

#[inline]
fn bandit_posterior_mean_bonus(alpha: u32, beta: u32) -> f64 {
    let total = f64::from(alpha) + f64::from(beta);
    if total <= 0.0 {
        return 0.0;
    }
    (((f64::from(alpha) / total) - 0.5) * 0.10).clamp(-0.05, 0.05)
}

fn request_cost(m: &ModelSpec, task: Option<&RoutingTask>) -> f64 {
    let est_tokens = task.map(|t| t.estimated_token_count()).unwrap_or(1024) as f64;
    let per_1k = if m.cost_per_1k_input > 0.0 || m.cost_per_1k_output > 0.0 {
        (m.cost_per_1k_input + m.cost_per_1k_output) / 2.0
    } else {
        m.cost_per_1k
    };
    (est_tokens / 1000.0) * per_1k
}

fn over_task_budget(
    m: &ModelSpec,
    task: Option<&RoutingTask>,
    scoreboard: &std::collections::HashMap<String, super::ModelScore>,
) -> bool {
    let Some(t) = task else { return false };
    let Some(max) = t.max_cost_usd else {
        return false;
    };
    let basis = scoreboard
        .get(&m.id)
        .and_then(|s| s.cost_per_success_usd)
        .unwrap_or(m.cost_per_1k);
    (t.estimated_token_count() as f64 / 1000.0) * basis > max
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::spec::PricingSource;
    use crate::models::{ModelCapabilities, StrengthTag};

    fn spec(
        id: &str,
        provider_type: ProviderType,
        cost: f64,
        is_free: bool,
        strengths: Vec<StrengthTag>,
    ) -> ModelSpec {
        ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type,
            max_tokens: 64_000,
            cost_per_1k: cost,
            cost_per_1k_input: cost,
            cost_per_1k_output: cost,
            is_free,
            observed_cost_per_1k: None,
            strengths,
            capabilities: ModelCapabilities::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Bootstrap,
            supported_parameters: vec![],
        }
    }

    fn reason(r: &Ranking, id: &str) -> Option<Exclusion> {
        r.excluded
            .iter()
            .find(|(x, _)| x == id)
            .map(|(_, e)| e.clone())
    }

    #[test]
    #[serial_test::file_serial]
    fn the_ranking_agrees_with_best_for_on_the_bootstrap_registry() {
        let reg = ModelRegistry::new();
        for task in [
            TaskCategory::CodeGen,
            TaskCategory::Research,
            TaskCategory::General,
        ] {
            for pref in [CostPreference::Economy, CostPreference::Performance] {
                for complexity in [2u8, 5, 9] {
                    let chosen =
                        reg.best_for_with_filter(task, complexity, pref, false, |_| true, None);
                    let ranking =
                        reg.rank_with_filter(task, complexity, pref, false, |_| None, None);
                    let top = ranking.ranked.first().map(|r| r.parts.total);
                    let chosen_score = chosen.as_ref().map(|m| {
                        crate::models::scoring::auto_score_model(
                            m,
                            complexity,
                            false,
                            None,
                            pref,
                            None,
                            reg.scoreboard_snapshot().get(&m.id),
                        )
                    });
                    assert_eq!(chosen_score, top, "{task:?} {pref:?} cx{complexity}");
                }
            }
        }
    }

    #[test]
    #[serial_test::serial]
    fn ranked_models_are_in_descending_score_order_ties_by_id() {
        let mut reg = ModelRegistry::default();
        reg.register(spec(
            "acme/b-twin",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/a-twin",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/pricey",
            ProviderType::Ollama,
            0.9,
            false,
            vec![StrengthTag::Generalist],
        ));
        let r = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Economy,
            false,
            |_| None,
            None,
        );
        for w in r.ranked.windows(2) {
            assert!(w[0].parts.total >= w[1].parts.total);
        }
        let ids: Vec<&str> = r.ranked.iter().map(|m| m.spec.id.as_str()).collect();
        assert_eq!(
            &ids[..2],
            &["acme/a-twin", "acme/b-twin"],
            "exact ties resolve by id"
        );
    }

    #[test]
    fn every_model_is_ranked_or_excluded_exactly_once() {
        let reg = ModelRegistry::new();
        let r = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Performance,
            false,
            |_| None,
            None,
        );
        let mut seen: Vec<String> = r
            .ranked
            .iter()
            .map(|m| m.spec.id.clone())
            .chain(r.excluded.iter().map(|(id, _)| id.clone()))
            .collect();
        seen.sort();
        let mut all: Vec<String> = reg.list_models().into_iter().map(|m| m.id).collect();
        all.sort();
        assert_eq!(seen, all);
    }

    fn indexed(id: &str, tag: StrengthTag, index: f32) -> ModelSpec {
        let mut s = spec(id, ProviderType::OpenRouter, 0.01, false, vec![tag]);
        s.capabilities.intelligence_index = Some(index);
        s
    }

    fn pick(reg: &ModelRegistry, cat: TaskCategory) -> Option<String> {
        reg.rank_with_filter(cat, 5, CostPreference::Performance, false, |_| None, None)
            .chosen()
            .map(|m| m.id.clone())
    }

    #[test]
    fn a_much_smarter_untagged_model_beats_a_weak_tagged_one() {
        let mut reg = ModelRegistry::default();
        reg.register(indexed("acme/weak-planner", StrengthTag::Planning, 15.0));
        reg.register(indexed("other/strong", StrengthTag::Codegen, 70.0));
        assert_eq!(
            pick(&reg, TaskCategory::Planning).as_deref(),
            Some("other/strong")
        );
    }

    #[test]
    fn a_close_untagged_model_does_not_beat_a_tagged_one() {
        let mut reg = ModelRegistry::default();
        reg.register(indexed("acme/planner", StrengthTag::Planning, 60.0));
        reg.register(indexed("other/coder", StrengthTag::Codegen, 62.0));
        assert_eq!(
            pick(&reg, TaskCategory::Planning).as_deref(),
            Some("acme/planner")
        );
    }

    #[test]
    fn a_tagged_model_yields_to_its_untagged_successor() {
        let mut reg = ModelRegistry::default();
        let mut old = indexed("acme/widget-4.8", StrengthTag::Planning, 60.0);
        old.capabilities.released_at = Some(1_700_000_000);
        let mut new = indexed("acme/widget-5.5", StrengthTag::Codegen, 62.0);
        new.capabilities.released_at = Some(1_760_000_000);
        reg.register(old);
        reg.register(new);
        assert_eq!(
            pick(&reg, TaskCategory::Planning).as_deref(),
            Some("acme/widget-5.5")
        );
    }

    #[test]
    fn vision_tags_gate_whatever_the_quality_gap() {
        let mut reg = ModelRegistry::default();
        reg.register(indexed("acme/eyes", StrengthTag::Visus, 15.0));
        reg.register(indexed("other/blind", StrengthTag::Codegen, 70.0));
        assert_eq!(
            pick(&reg, TaskCategory::Visus).as_deref(),
            Some("acme/eyes")
        );
    }

    #[test]
    fn exclusions_name_their_reason() {
        let mut reg = ModelRegistry::default();
        reg.register(spec(
            "acme/ok",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/free",
            ProviderType::Ollama,
            0.0,
            true,
            vec![StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/vision-only",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Vision],
        ));
        reg.register(spec(
            "acme/huge",
            ProviderType::Ollama,
            1.0e6,
            false,
            vec![StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/dropped",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        ));
        reg.record_penalty(
            "acme/ok-2".into(),
            TaskCategory::CodeGen,
            // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
            std::time::Duration::from_secs(600),
        );
        reg.register(spec(
            "acme/ok-2",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        ));
        let r = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Performance,
            false,
            |m| (m.id == "acme/dropped").then_some(Exclusion::Filtered),
            None,
        );
        assert_eq!(r.chosen().map(|m| m.id.as_str()), Some("acme/ok"));
        assert_eq!(
            reason(&r, "acme/free"),
            Some(Exclusion::FreeInPerformanceMode)
        );
        assert_eq!(
            reason(&r, "acme/vision-only"),
            Some(Exclusion::StrengthMismatch)
        );
        assert_eq!(reason(&r, "acme/huge"), Some(Exclusion::OverRequestCostCap));
        assert_eq!(reason(&r, "acme/dropped"), Some(Exclusion::Filtered));
        assert_eq!(reason(&r, "acme/ok-2"), Some(Exclusion::Penalized));
    }

    #[test]
    fn a_superseded_member_names_its_successor() {
        let mut reg = ModelRegistry::default();
        let mut old = spec(
            "acme/widget-4.8",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Generalist],
        );
        old.capabilities.released_at = Some(1_700_000_000);
        let mut new = spec(
            "acme/widget-5.5",
            ProviderType::Ollama,
            0.02,
            false,
            vec![StrengthTag::Generalist],
        );
        new.capabilities.released_at = Some(1_760_000_000);
        reg.register(old);
        reg.register(new);
        let r = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Economy,
            false,
            |_| None,
            None,
        );
        assert_eq!(
            reason(&r, "acme/widget-4.8"),
            Some(Exclusion::Superseded {
                by: "acme/widget-5.5".into()
            })
        );
    }

    #[test]
    fn exact_ties_resolve_by_id_ascending() {
        let reg = ModelRegistry::default();
        let parts = auto_score_parts(
            &spec(
                "acme/any",
                ProviderType::Ollama,
                0.01,
                false,
                vec![StrengthTag::Generalist],
            ),
            5,
            false,
            None,
            CostPreference::Economy,
            None,
            None,
        );
        let twin = |id: &str| RankedModel {
            spec: spec(
                id,
                ProviderType::Ollama,
                0.01,
                false,
                vec![StrengthTag::Generalist],
            ),
            parts,
        };
        let (a, b) = (twin("acme/a-twin"), twin("acme/b-twin"));
        assert_eq!(
            reg.rank_order(&a, &b),
            std::cmp::Ordering::Greater,
            "the smaller id is chosen"
        );
        assert_eq!(reg.rank_order(&b, &a), std::cmp::Ordering::Less);
    }

    #[test]
    fn exact_ties_break_by_param_count_b_descending_before_id() {
        let reg = ModelRegistry::default();
        let parts = auto_score_parts(
            &spec(
                "acme/any",
                ProviderType::Ollama,
                0.0,
                true,
                vec![StrengthTag::Generalist],
            ),
            5,
            false,
            None,
            CostPreference::Balanced,
            None,
            None,
        );
        let rung = |id: &str, b: f32| {
            let mut s = spec(
                id,
                ProviderType::Ollama,
                0.0,
                true,
                vec![StrengthTag::Generalist],
            );
            s.capabilities.param_count_b = Some(b);
            RankedModel { spec: s, parts }
        };
        let mut rungs = [
            rung("local/a-0.8b", 0.8),
            rung("local/b-4b", 4.0),
            rung("local/c-9b", 9.0),
            rung("local/d-27b", 27.0),
        ];
        rungs.sort_by(|a, b| reg.rank_order(b, a));
        let ordered: Vec<&str> = rungs.iter().map(|r| r.spec.id.as_str()).collect();
        assert_eq!(
            ordered,
            vec!["local/d-27b", "local/c-9b", "local/b-4b", "local/a-0.8b"],
            "larger parameter count must win ties before lexicographical id"
        );
    }

    #[test]
    fn the_ranking_agrees_with_best_for_on_every_gate() {
        use crate::types::{AgentTask, Budget, TaskId, TaskPriority};
        fn agree(
            reg: &ModelRegistry,
            pref: CostPreference,
            reject: &str,
            task: Option<&RoutingTask>,
        ) -> Ranking {
            let chosen = reg.best_for_with_filter(
                TaskCategory::CodeGen,
                5,
                pref,
                false,
                |m| m.id != reject,
                task,
            );
            let ranking = reg.rank_with_filter(
                TaskCategory::CodeGen,
                5,
                pref,
                false,
                |m| (m.id == reject).then_some(Exclusion::Filtered),
                task,
            );
            assert_eq!(chosen.map(|m| m.id), ranking.chosen().map(|m| m.id.clone()));
            ranking
        }
        let g = || vec![StrengthTag::Generalist];

        // 1. Supersession: the older member is cheaper, so it would win on cost.
        let mut reg = ModelRegistry::default();
        let mut old = spec("acme/widget-4.8", ProviderType::Ollama, 0.001, false, g());
        old.capabilities.released_at = Some(1_700_000_000);
        let mut new = spec("acme/widget-5.5", ProviderType::Ollama, 0.02, false, g());
        new.capabilities.released_at = Some(1_760_000_000);
        reg.register(old);
        reg.register(new);
        let r = agree(&reg, CostPreference::Economy, "", None);
        assert_eq!(r.chosen().map(|m| m.id.as_str()), Some("acme/widget-5.5"));

        // 2. The caller's filter rejects the model that would win.
        let mut reg = ModelRegistry::default();
        reg.register(spec("acme/cheap", ProviderType::Ollama, 0.001, false, g()));
        reg.register(spec("acme/dear", ProviderType::Ollama, 0.02, false, g()));
        let r = agree(&reg, CostPreference::Economy, "acme/cheap", None);
        assert_eq!(r.chosen().map(|m| m.id.as_str()), Some("acme/dear"));
        assert_eq!(reason(&r, "acme/cheap"), Some(Exclusion::Filtered));

        // 3. The task budget excludes the pricier model.
        let mut reg = ModelRegistry::default();
        reg.register(spec("acme/cheap", ProviderType::Ollama, 0.0001, false, g()));
        reg.register(spec("acme/big", ProviderType::Ollama, 0.5, false, g()));
        let mut task = AgentTask::new(TaskId(1), "budgeted", TaskPriority::Normal, vec![]);
        task.budget = Some(Budget {
            max_cost_usd: Some(0.001),
            max_latency_ms: None,
        });
        let rt = RoutingTask::from(&task);
        let r = agree(&reg, CostPreference::Performance, "", Some(&rt));
        assert_eq!(reason(&r, "acme/big"), Some(Exclusion::OverTaskBudget));

        // 4. Every model is penalised: the second pass must still choose.
        let mut reg = ModelRegistry::default();
        reg.register(spec("acme/only", ProviderType::Ollama, 0.01, false, g()));
        reg.record_penalty(
            "acme/only".into(),
            TaskCategory::CodeGen,
            // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
            std::time::Duration::from_secs(600),
        );
        let r = agree(&reg, CostPreference::Economy, "", None);
        assert_eq!(r.chosen().map(|m| m.id.as_str()), Some("acme/only"));
    }

    #[test]
    fn bandit_arm_stats_posterior_bonus_is_bounded_and_steers_ranking_and_decide() {
        assert_eq!(bandit_posterior_mean_bonus(0, 0), 0.0);
        assert!((bandit_posterior_mean_bonus(5, 5) - 0.0).abs() < 1e-12);
        assert!((bandit_posterior_mean_bonus(100, 0) - 0.05).abs() < 1e-12);
        assert!((bandit_posterior_mean_bonus(0, 100) - (-0.05)).abs() < 1e-12);

        let mut reg = ModelRegistry::default();
        let mut a = spec(
            "acme/a-twin",
            ProviderType::Ollama,
            0.01,
            false,
            vec![StrengthTag::Codegen, StrengthTag::Generalist],
        );
        a.pricing_source = PricingSource::UserConfig;
        let mut b = a.clone();
        b.id = "acme/b-twin".into();
        b.canonical_slug = "acme/b-twin".into();
        reg.register(a);
        reg.register(b);

        // Baseline: lexicographical tie-break picks `acme/a-twin`.
        let before = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Balanced,
            false,
            |_| None,
            None,
        );
        assert_eq!(before.chosen().map(|m| m.id.as_str()), Some("acme/a-twin"));

        // Record strong positive outcomes on `acme/b-twin` and failures on `acme/a-twin`.
        for _ in 0..8 {
            reg.record_bandit_outcome("acme/b-twin", true);
            reg.record_bandit_outcome("acme/a-twin", false);
        }
        assert_eq!(reg.arm_stats_for("acme/b-twin"), Some((8, 0)));
        assert_eq!(reg.arm_stats_for("acme/a-twin"), Some((0, 8)));

        let after = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Balanced,
            false,
            |_| None,
            None,
        );
        assert_eq!(after.chosen().map(|m| m.id.as_str()), Some("acme/b-twin"));

        let req = crate::models::select::ModelSelectionRequest::from_intent(
            crate::models::select::SelectionIntent::for_task(TaskCategory::CodeGen),
        );
        let decision =
            crate::models::select::decide_with_telemetry(&req, &reg, false).expect("decide pick");
        assert_eq!(decision.selected_model, "acme/b-twin");
    }

    #[test]
    fn tombstoned_outage_models_are_excluded_from_rank_and_best_for() {
        let mut reg = ModelRegistry::default();
        reg.register(spec(
            "acme/tombstoned-cheap",
            ProviderType::Ollama,
            0.0001,
            false,
            vec![StrengthTag::Codegen, StrengthTag::Generalist],
        ));
        reg.register(spec(
            "acme/healthy-backup",
            ProviderType::Ollama,
            0.05,
            false,
            vec![StrengthTag::Codegen, StrengthTag::Generalist],
        ));
        reg.set_operational_status(
            "acme/tombstoned-cheap",
            crate::models::spec::ModelOperationalStatus::Outage,
        );

        let r = reg.rank_with_filter(
            TaskCategory::CodeGen,
            5,
            CostPreference::Economy,
            false,
            |_| None,
            None,
        );
        assert_eq!(
            r.chosen().map(|m| m.id.as_str()),
            Some("acme/healthy-backup")
        );
        assert_eq!(reason(&r, "acme/tombstoned-cheap"), Some(Exclusion::Outage));
        assert_eq!(
            reg.best_for(TaskCategory::CodeGen, 5, CostPreference::Economy)
                .map(|m| m.id),
            Some("acme/healthy-backup".into())
        );
    }
}
