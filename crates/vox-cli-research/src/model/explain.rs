use clap::Parser;
use owo_colors::OwoColorize;
use std::collections::HashMap;
use vox_db::store::types::ModelScoreboardRow;
use vox_orchestrator::mode::{ClutchProfile, RiskPosture, effective_axes};
use vox_orchestrator::models::{
    MIN_CALLS_FOR_CONFIDENT_RANK, ModelRegistry, ModelScore, ModelSpec, RoutingTask, SelectionAxes,
    pareto_frontier, pareto_point_for,
};
use vox_orchestrator::types::TaskCategory;

/// Explain model selection for a given task description.
#[derive(Parser)]
pub struct ExplainArgs {
    /// Task description or prompt.
    pub task: String,
    /// Explicit task category (optional; inferred from task description when omitted).
    #[arg(long)]
    pub category: Option<String>,
    /// Estimated complexity (1-10; inferred from task description when omitted).
    #[arg(long)]
    pub complexity: Option<u8>,
    /// Clutch detent (`free`, `efficiency`, `balanced`, `genius`) routed through canonical `decide()`.
    #[arg(long)]
    pub clutch: Option<String>,
    /// Acceptable risk posture (`high`, `moderate`, `low`).
    #[arg(long)]
    pub risk: Option<String>,
    /// Also show the free-tier router's ranked candidates with the human-readable
    /// rationale for each (the same rationale the MCP selection path emits).
    #[arg(long)]
    pub free_tier: bool,
    /// (with --free-tier) Prioritize ultra-low-latency free models.
    #[arg(long)]
    pub latency_critical: bool,
    /// (with --free-tier) Request fill-in-the-middle-capable free models.
    #[arg(long)]
    pub fim: bool,
}

/// Infer [`TaskCategory`] from a natural-language task prompt when `--category` is omitted.
#[must_use]
pub(crate) fn infer_task_category(prompt: &str) -> TaskCategory {
    use std::str::FromStr;
    let trimmed = prompt.trim();
    if !trimmed.contains(char::is_whitespace)
        && let Ok(exact) = TaskCategory::from_str(trimmed)
    {
        return exact;
    }
    let lower = trimmed.to_ascii_lowercase();
    let has_any = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));

    if has_any(&["screenshot", "image", "visual", "vision", "ui mockup"]) {
        TaskCategory::Visus
    } else if has_any(&[
        "debug",
        "deadlock",
        "race condition",
        "segfault",
        "regression",
        "root cause",
        "panic",
        "fix bug",
        "broken",
    ]) {
        TaskCategory::Debugging
    } else if has_any(&[
        "review",
        "audit",
        "security",
        "vulnerability",
        "threat model",
        "critique",
    ]) {
        TaskCategory::Review
    } else if has_any(&[
        "architect",
        "architecture",
        "roadmap",
        "migration plan",
        "system design",
        "design a ",
        "plan ",
        "decompose",
    ]) {
        TaskCategory::Planning
    } else if has_any(&[
        "research",
        "literature",
        "survey",
        "citation",
        "compare ",
        "investigate",
    ]) {
        TaskCategory::Research
    } else if has_any(&["unit test", "integration test", "test suite", "coverage"]) {
        TaskCategory::Testing
    } else if has_any(&["typecheck", "borrow check", "lifetime", "trait bound"]) {
        TaskCategory::TypeChecking
    } else if has_any(&["parse", "extract", "classify", "triage", "summarize"]) {
        TaskCategory::Parsing
    } else if has_any(&["mcp", "tool chain", "orchestrat", "workflow"]) {
        TaskCategory::ToolOrchestration
    } else if has_any(&[
        "implement",
        "refactor",
        "write ",
        "function",
        "struct ",
        "crate",
        "rust",
        ".vox",
        "code",
    ]) {
        TaskCategory::CodeGen
    } else {
        TaskCategory::General
    }
}

/// Infer task complexity (`1..=10`) from a natural-language task prompt when `--complexity` is omitted.
#[must_use]
pub(crate) fn infer_task_complexity(prompt: &str, category: TaskCategory) -> u8 {
    let lower = prompt.trim().to_ascii_lowercase();
    let words = lower.split_whitespace().count();

    if words <= 4
        && ["hi", "hello", "ping", "typo", "rename"]
            .iter()
            .any(|k| lower.contains(k))
    {
        return 2;
    }

    let mut score: u8 = match category {
        TaskCategory::Debugging | TaskCategory::Planning => 6,
        TaskCategory::Review
        | TaskCategory::Research
        | TaskCategory::CodeGen
        | TaskCategory::TypeChecking
        | TaskCategory::ToolOrchestration => 5,
        TaskCategory::Testing | TaskCategory::Visus | TaskCategory::Ars => 5,
        TaskCategory::Parsing | TaskCategory::InterAgent => 3,
        TaskCategory::General | TaskCategory::Chat | TaskCategory::CodeEffortJudge => 4,
    };

    if words >= 40 {
        score = score.max(8);
    } else if words >= 20 {
        score = score.max(7);
    } else if words >= 10 {
        score = score.max(6);
    }

    let hard_signals = [
        "architect",
        "architecture",
        "distributed",
        "consensus",
        "deadlock",
        "race condition",
        "root cause",
        "security",
        "migration",
        "multi-tier",
        "cross-crate",
        "end-to-end",
        "concurrency",
        "pareto",
        "bayesian",
        "regression",
    ];
    let hits = hard_signals.iter().filter(|s| lower.contains(**s)).count();
    if hits >= 3 {
        score = score.saturating_add(3).max(8);
    } else if hits >= 2 {
        score = score.saturating_add(2).max(7);
    } else if hits == 1 {
        score = score.saturating_add(1).max(6);
    }

    if words >= 24 {
        score = score.saturating_add(1);
    }

    score.clamp(1, 10)
}

/// Task M3: renders a model's success rate with its 95% Wilson credible interval, and a
/// low-confidence marker below [`vox_orchestrator::models::MIN_CALLS_FOR_CONFIDENT_RANK`]
/// calls — a bare "Success: 100%" off 2 calls reads as far more certain than it is.
fn success_rate_display(success_count: i64, n_calls: i64) -> String {
    let Some((lo, hi)) = vox_orchestrator::models::wilson_score_interval(success_count, n_calls)
    else {
        return "Success: no data yet".to_string();
    };
    let point = if n_calls > 0 {
        success_count as f64 / n_calls as f64
    } else {
        0.0
    };
    if n_calls < vox_orchestrator::models::MIN_CALLS_FOR_CONFIDENT_RANK {
        format!(
            "Success: {:.0}% (low confidence, n={n_calls}, 95% CI {:.0}-{:.0}%)",
            point * 100.0,
            lo * 100.0,
            hi * 100.0
        )
    } else {
        format!(
            "Success: {:.1}% (95% CI {:.0}-{:.0}%, n={n_calls})",
            point * 100.0,
            lo * 100.0,
            hi * 100.0
        )
    }
}

/// Pure helper: rank free models via the FreeTierRouter and return each
/// candidate's id paired with its rationale. No I/O — unit-testable.
fn render_free_tier(
    req: &vox_research_shim::selection::FreeTierRouteRequest,
    models: &[vox_orchestrator::models::ModelSpec],
) -> Vec<(String, &'static str)> {
    vox_research_shim::selection::FreeTierRouter::new()
        .route(req, models)
        .into_iter()
        .map(|c| (c.model.id, c.rationale))
        .collect()
}

/// Task M3 ("suppress ranks below minimum-N"): splits candidates into those with enough
/// observations to hold a rank position and those without. `e497a82fb` only *marked* low-N
/// rows, so a 2-call model still printed as rank #1 — the false confidence the requirement
/// targets. `None` (no scoreboard row) is unranked: no data is not evidence of rank-worthiness.
fn partition_by_rank_confidence(
    candidates: &[ModelSpec],
    n_calls_of: impl Fn(&str) -> Option<i64>,
) -> (Vec<&ModelSpec>, Vec<&ModelSpec>) {
    candidates
        .iter()
        .partition(|m| n_calls_of(&m.id).is_some_and(|n| n >= MIN_CALLS_FOR_CONFIDENT_RANK))
}

/// Annotation for the `Selection:` line when the router's pick is not rankable. The pick itself
/// is never changed — printing the listed leader as "Selection" would fabricate a routing claim.
///
/// The note must not claim the list is ordered by measurement: `render_candidate_sections`
/// renders an order-preserving filter of `explain_selection`, which sorts by `auto_score_model`'s
/// composite priority (tier, cost, strength and scoreboard signal combined), not by observed
/// performance.
fn selection_note(n_calls: i64) -> String {
    if n_calls >= MIN_CALLS_FOR_CONFIDENT_RANK {
        String::new()
    } else {
        format!(
            " (unranked: {n_calls} observed call(s) < {MIN_CALLS_FOR_CONFIDENT_RANK}; the list \
             above is ordered by the router's composite priority score, not by observed \
             performance)"
        )
    }
}

/// Pure render of both candidate sections, extracted so the partition *and* its presentation
/// are testable — `run()` is async and touches the DB and env, so it never can be.
fn render_candidate_sections(
    ranked: &[&ModelSpec],
    unranked: &[&ModelSpec],
    score_of: impl Fn(&str) -> Option<ModelScore>,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();

    // Frontier over the ranked half only: `partition_by_rank_confidence` already excluded
    // unobserved rows, so this is confidence-gated by construction.
    //
    // Deliberately computed over ALL ranked candidates, not only the five printed below. A
    // displayed row can therefore lack the mark because something outside the top five
    // dominates it. That is the honest direction to err: scoring only the printed five would
    // hand out marks a wider view contradicts, and the legend claims "no other row", not
    // "no other row shown".
    let points: Vec<_> = ranked
        .iter()
        .map(|m| pareto_point_for(score_of(&m.id).as_ref()))
        .collect();
    let frontier = pareto_frontier(&points);

    let _ = writeln!(
        out,
        "Top Candidates (sorted by the router's composite priority score; models with < \
         {MIN_CALLS_FOR_CONFIDENT_RANK} observed calls are listed separately):"
    );
    for (i, entry) in ranked.iter().take(5).enumerate() {
        let prefix = match i {
            0 => "🥇",
            1 => "🥈",
            2 => "🥉",
            _ => "  ",
        };
        let mut details = vec![format!("Tier: {:?}", entry.capabilities.tier)];
        if let Some(score) = score_of(&entry.id) {
            details.push(success_rate_display(score.success_count, score.n_calls));
        }
        let mark = if frontier.contains(&i) {
            " [pareto-optimal]"
        } else {
            ""
        };
        let _ = writeln!(out, "{prefix} {}: {}{mark}", entry.id, details.join(", "));
    }
    if ranked.is_empty() {
        let _ = writeln!(out, "  (no model has enough observations to rank yet)");
    } else {
        // The `[pareto-optimal]` mark needs the same disclosures the scoreboard's `*` needs:
        // which axes, that the ranking axis is the Wilson lower bound rather than the raw rate
        // printed beside it, and that "success" is a non-error provider response. Reused
        // verbatim so the two surfaces cannot drift into explaining the same mark differently.
        let _ = writeln!(out, "\n{}", crate::model::scoreboard::pareto_legend());
        // Honesty about the slice these figures come from: `run()` injects the scoreboard via
        // `ModelRegistry::inject_scoreboard`, whose registry-side API is keyed by `model_id`
        // alone, so each model's counts are whichever (task_category, strength_tag) row landed
        // last. `vox model scoreboard` renders the triples separately.
        let _ = writeln!(
            out,
            "Per-model figures above are one arbitrary (task_category, strength_tag) scoreboard \
             slice, not a per-model total — see `vox model scoreboard` for the per-triple rows."
        );
    }

    if !unranked.is_empty() {
        let _ = writeln!(
            out,
            "\nInsufficient data to rank ({} model(s)):",
            unranked.len()
        );
        for entry in unranked.iter().take(5) {
            let n = score_of(&entry.id).map_or(0, |s| s.n_calls);
            let _ = writeln!(out, "  - {}: {n} observed call(s)", entry.id);
        }
    }
    out
}

/// Parses daemon `/models/scoreboard` JSON payload (array of ScoreboardRowDto or ModelScoreboardRow)
/// into `ModelScoreboardRow` entries.
pub(crate) fn parse_daemon_scoreboard_json(
    val: &serde_json::Value,
    window_days: i64,
) -> Vec<ModelScoreboardRow> {
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let model_id = item.get("model_id")?.as_str()?.to_string();
            let task_category = item
                .get("task_category")
                .and_then(|v| v.as_str())
                .unwrap_or("general")
                .to_string();
            let strength_tag = item
                .get("strength_tag")
                .and_then(|v| v.as_str())
                .unwrap_or("general")
                .to_string();
            let n_calls = item.get("n_calls").and_then(|v| v.as_i64()).unwrap_or(0);
            let success_rate = item
                .get("success_rate")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let p50_latency_ms = item.get("p50_latency_ms").and_then(|v| v.as_i64());
            let p99_latency_ms = item.get("p99_latency_ms").and_then(|v| v.as_i64());
            let cost_per_success_usd = item.get("cost_per_success_usd").and_then(|v| v.as_f64());
            let quality_score = item
                .get("quality_score")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let success_count = item
                .get("success_count")
                .and_then(|v| v.as_i64())
                .unwrap_or_else(|| (n_calls as f64 * success_rate).round() as i64);
            let cumulative_cost_usd = item
                .get("cumulative_cost_usd")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let updated_at_ms = item
                .get("updated_at_ms")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let p95_ttft_ms = item.get("p95_ttft_ms").and_then(|v| v.as_i64());
            let p95_tpot_ms = item.get("p95_tpot_ms").and_then(|v| v.as_f64());
            let goodput_tokens_per_sec =
                item.get("goodput_tokens_per_sec").and_then(|v| v.as_f64());
            Some(ModelScoreboardRow {
                model_id,
                task_category,
                strength_tag,
                window_days,
                n_calls,
                success_rate,
                p50_latency_ms,
                p99_latency_ms,
                cost_per_success_usd,
                quality_score,
                updated_at_ms,
                success_count,
                cumulative_cost_usd,
                p95_ttft_ms,
                p95_tpot_ms,
                goodput_tokens_per_sec,
            })
        })
        .collect()
}

/// Hydrates registry scoreboard while preserving community intelligence bundle priors.
///
/// If `scores` is non-empty, injects the local scoreboard rows, replacing the scoreboard.
/// Then, if a valid signed `bundle` is present, applies the community intelligence priors
/// on top so that bundle priors are not wiped out for models lacking local scoreboard entries.
pub fn hydrate_scoreboard_preserving_bundle_priors(
    registry: &mut ModelRegistry,
    scores: HashMap<String, ModelScore>,
    bundle: Option<&vox_orchestrator::models::intelligence_bundle::CommunityIntelligenceBundleV1>,
) {
    if !scores.is_empty() {
        registry.inject_scoreboard(scores);
    }
    if let Some(b) = bundle {
        registry.apply_community_intelligence_bundle(b);
    }
}

pub async fn run(args: ExplainArgs) -> anyhow::Result<()> {
    // 1. Setup Registry
    let mut registry = ModelRegistry::from_cache();

    // 2. Load Scoreboard from DB or daemon fallback
    let db =
        vox_db::connect_workspace_journey_optional(vox_db::DbConnectSurface::CliWorkspace, true)
            .await;

    let db_scores: Vec<ModelScoreboardRow> = if let Some(ref db) = db {
        db.get_model_scoreboard(7).await.unwrap_or_default()
    } else {
        match crate::daemon_db_proxy::api_v2_get("/models/scoreboard").await {
            Ok(val) => parse_daemon_scoreboard_json(&val, 7),
            Err(e) => {
                eprintln!(
                    "note: vox.db unreachable and daemon /models/scoreboard unavailable ({e}); proceeding with empty scoreboard"
                );
                Vec::new()
            }
        }
    };

    // 2b. Sync installed local Ollama tags and DB benchmark evidence when available
    vox_orchestrator::catalog::sync_installed_ollama(
        &mut registry,
        vox_config::local_ollama_populi_base_url(),
    )
    .await;
    if let Some(ref db) = db {
        registry.inject_evidence_from_db(db).await;
    }

    let mut scores = HashMap::new();
    for row in db_scores {
        scores.insert(row.model_id.clone(), ModelScore::from(row));
    }
    let cached_bundle =
        vox_orchestrator::models::intelligence_bundle::load_cached_bundle_if_valid(None);
    hydrate_scoreboard_preserving_bundle_priors(&mut registry, scores, cached_bundle.as_ref());

    // 3. Construct simulation parameters (inferring category & complexity when omitted)
    let description = args.task;
    let category = if let Some(ref cat_str) = args.category {
        use std::str::FromStr;
        TaskCategory::from_str(cat_str).unwrap_or_else(|()| infer_task_category(&description))
    } else {
        infer_task_category(&description)
    };
    let complexity = args
        .complexity
        .map(|c| c.clamp(1, 10))
        .unwrap_or_else(|| infer_task_complexity(&description, category));

    let parsed_clutch = match args.clutch.as_deref() {
        Some(raw) => Some(ClutchProfile::from_label(raw).ok_or_else(|| {
            anyhow::anyhow!(
                "invalid --clutch '{}': expected free, efficiency, balanced, or genius",
                raw
            )
        })?),
        None => None,
    };
    let parsed_risk = match args.risk.as_deref() {
        Some(raw) => Some(RiskPosture::from_label(raw).ok_or_else(|| {
            anyhow::anyhow!("invalid --risk '{}': expected high, moderate, or low", raw)
        })?),
        None => None,
    };

    // 4. Run Selection Explain
    println!(
        "{} Model Selection for task: \"{}\"",
        " EXPLAIN ".on_blue().white().bold(),
        description.italic()
    );
    println!(
        "Category: {:?}{} | Complexity: {}{}",
        category,
        if args.category.is_none() {
            " (inferred)"
        } else {
            ""
        },
        complexity,
        if args.complexity.is_none() {
            " (inferred)"
        } else {
            ""
        }
    );
    if parsed_clutch.is_some() || parsed_risk.is_some() {
        let risk = parsed_risk.unwrap_or(RiskPosture::Moderate);
        let resolved_risk = risk.resolve();
        if let Some(clutch) = parsed_clutch {
            let resolved_clutch = clutch.resolve();
            let axes = effective_axes(clutch, risk);
            println!(
                "Clutch: {:?} (cost_preference={:?}, axes={:?}, force_free_pool={})",
                clutch, resolved_clutch.cost_preference, axes, resolved_clutch.force_free_pool
            );
        }
        println!(
            "Risk: {:?} (grounding={}, socrates={}, approval={:?})",
            risk,
            resolved_risk.grounding_enforce,
            resolved_risk.socrates_enforce,
            resolved_risk.approval
        );
    }
    let snap =
        vox_actor_runtime::route_capability_policy::RouteCapabilityPolicySnapshot::from_env();
    println!(
        "Route policy profile: {} (net={}, provider_net={}, local_http={})",
        snap.profile, snap.allow_net, snap.allow_provider_network, snap.allow_local_model_http
    );
    let exclusions = registry.explain_route_policy_exclusions();
    if !exclusions.is_empty() {
        println!("{}", " Policy exclusions (VOX_ROUTE_*):".yellow().bold());
        for (id, reason) in exclusions.iter().take(25) {
            println!("  - {}: {}", id.dimmed(), reason);
        }
        if exclusions.len() > 25 {
            println!("  … {} more", exclusions.len() - 25);
        }
    }
    println!("---");

    if let Some(clutch) = parsed_clutch {
        let risk = parsed_risk.unwrap_or(RiskPosture::Moderate);
        let (cost, responsiveness, intelligence) = effective_axes(clutch, risk);
        let mut routing_task = RoutingTask::default();
        routing_task.category = category;
        routing_task.complexity = complexity;
        let mut req = ModelRegistry::request_for_mode(&routing_task, clutch);
        req.intent.axes = SelectionAxes {
            cost,
            responsiveness,
            intelligence,
        };
        for p_intent in vox_orchestrator::models::infer_prompt_intents(&description) {
            for cap in vox_orchestrator::models::intent_required_capabilities(p_intent) {
                if !req.required_capabilities.contains(cap) {
                    req.required_capabilities.push(*cap);
                }
            }
        }

        let Some(decision) =
            vox_orchestrator::models::select::decide_with_telemetry(&req, &registry, false)
        else {
            println!(
                "{}",
                "❌ No eligible models satisfied canonical decide() under this clutch.".red()
            );
            return Ok(());
        };

        let mut ordered_specs: Vec<ModelSpec> = vec![decision.outcome.model_spec.clone()];
        for alt_id in &decision.alternatives {
            if let Some(spec) = registry.get(alt_id) {
                ordered_specs.push(spec);
            }
        }

        let (ranked, unranked) = partition_by_rank_confidence(&ordered_specs, |id| {
            registry.get_score(id).map(|s| s.n_calls)
        });
        println!(
            "{} {}",
            " RANK ".on_green().black().bold(),
            render_candidate_sections(&ranked, &unranked, |id| registry.get_score(id).cloned())
        );

        let sb = &decision.score_breakdown;
        println!(
            "Decision Breakdown: route={:?}, candidates={}, intelligence={:.3}, efficiency={:.3}, latency={:.3}, pricing={:?}, confidence={}",
            decision.provider_route,
            sb.candidate_count,
            sb.intelligence_score,
            sb.efficiency_score,
            sb.latency_score,
            decision.pricing_confidence,
            decision.discovery_state.as_str()
        );
        println!("Rationale: {}", decision.outcome.reason);
        if !decision.alternatives.is_empty() {
            println!("Alternatives: {}", decision.alternatives.join(", "));
        }
        if !decision.rejection_reasons.is_empty() {
            println!(
                "Demotions / Exclusions ({} total, showing up to 8):",
                decision.rejection_reasons.len()
            );
            for r in decision.rejection_reasons.iter().take(8) {
                println!("  - {}", r.dimmed());
            }
        }

        let selected_calls = registry
            .get_score(&decision.selected_model)
            .map_or(0, |s| s.n_calls);
        println!(
            "\nSelection: {} (tier={:?}, cost_per_1k=${:.5}){}",
            decision.selected_model.green().bold(),
            decision.outcome.model_spec.capabilities.tier,
            decision.outcome.model_spec.cost_per_1k,
            selection_note(selected_calls).yellow()
        );
    } else {
        let strength = vox_orchestrator::models::task_category_strength(category);
        let candidates = registry.explain_selection(
            category,
            strength,
            complexity,
            vox_orchestrator::config::CostPreference::Performance,
        );

        if candidates.is_empty() {
            println!("{}", "❌ No suitable models found in registry.".red());
            return Ok(());
        }

        let (ranked, unranked) = partition_by_rank_confidence(&candidates, |id| {
            registry.get_score(id).map(|s| s.n_calls)
        });
        println!(
            "{} {}",
            " RANK ".on_green().black().bold(),
            render_candidate_sections(&ranked, &unranked, |id| registry.get_score(id).cloned())
        );

        let selected_calls = registry
            .get_score(&candidates[0].id)
            .map_or(0, |s| s.n_calls);
        println!(
            "\nSelection: {}{}",
            candidates[0].id.green().bold(),
            selection_note(selected_calls).yellow()
        );
    }

    // 4b. Free-tier router rationale (opt-in) — surfaces WHY each free model is
    // chosen, using the same FreeTierRouter the MCP selection path uses.
    if args.free_tier {
        let req = vox_research_shim::selection::FreeTierRouteRequest {
            task: category,
            context_tokens: 0,
            requires_vision: false,
            requires_structured_output: false,
            requires_fill_in_middle: args.fim,
            latency_critical: args.latency_critical,
            max_candidates: 5,
        };
        let ranked = render_free_tier(&req, &registry.free_models());
        println!(
            "\n{} Free-tier candidates (with rationale):",
            " FREE ".on_cyan().black().bold()
        );
        if ranked.is_empty() {
            println!("  (no free models satisfy the request)");
        } else {
            for (id, rationale) in &ranked {
                println!("  - {}: {}", id.bold(), rationale.dimmed());
            }
        }
    }

    // 5. Show most recent trace ID
    if let Some(ref db) = db {
        if let Ok(Some(tid)) = db
            .get_last_interaction_trace_id(&category.to_string())
            .await
        {
            println!("Recent Trace ID: {}", tid.dimmed());
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        MIN_CALLS_FOR_CONFIDENT_RANK, partition_by_rank_confidence, render_candidate_sections,
        render_free_tier, selection_note, success_rate_display,
    };
    use vox_orchestrator::models::{
        ModelCapabilities, ModelScore, ModelSpec, ModelTier, PricingSource, ProviderType,
        StrengthTag,
    };
    use vox_orchestrator::types::TaskCategory;
    use vox_research_shim::selection::FreeTierRouteRequest;

    #[test]
    fn success_rate_display_flags_low_confidence_below_the_threshold() {
        let s = success_rate_display(2, 2);
        assert!(s.contains("low confidence"), "{s}");
        assert!(s.contains("100%"), "{s}");
    }

    #[test]
    fn success_rate_display_omits_low_confidence_marker_at_and_above_the_threshold() {
        let s = success_rate_display(18, 20);
        assert!(!s.contains("low confidence"), "{s}");
        assert!(s.contains("90.0%"), "{s}");
    }

    #[test]
    fn success_rate_display_handles_no_data() {
        assert_eq!(success_rate_display(0, 0), "Success: no data yet");
    }

    fn free_spec(id: &str, provider_type: ProviderType, tier: ModelTier) -> ModelSpec {
        ModelSpec {
            id: id.to_string(),
            canonical_slug: String::new(),
            provider: "test".to_string(),
            provider_type,
            max_tokens: 32_000,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            observed_cost_per_1k: None,
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::OpenRouter,
            is_free: true,
            strengths: vec![StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                max_context: 32_000,
                tier,
                ..Default::default()
            },
            supported_parameters: vec![],
        }
    }

    #[test]
    fn render_free_tier_returns_ids_with_nonempty_rationale() {
        let models = vec![
            free_spec("groq/fast", ProviderType::Groq, ModelTier::Fast),
            free_spec("or/pro", ProviderType::OpenRouter, ModelTier::Pro),
        ];
        let req = FreeTierRouteRequest {
            task: TaskCategory::CodeGen,
            context_tokens: 0,
            requires_vision: false,
            requires_structured_output: false,
            requires_fill_in_middle: false,
            latency_critical: true,
            max_candidates: 5,
        };
        let ranked = render_free_tier(&req, &models);
        assert!(!ranked.is_empty(), "free models should be ranked");
        for (id, rationale) in &ranked {
            assert!(
                !rationale.is_empty(),
                "every candidate must carry a rationale ({id})"
            );
        }
        // The Fast-tier model under latency_critical earns the low-latency rationale.
        let fast = ranked
            .iter()
            .find(|(id, _)| id == "groq/fast")
            .expect("fast present");
        assert_eq!(fast.1, "Candidate selected for ultra-low latency");
    }

    #[test]
    fn render_free_tier_empty_when_no_free_models() {
        let req = FreeTierRouteRequest {
            task: TaskCategory::CodeGen,
            context_tokens: 0,
            requires_vision: false,
            requires_structured_output: false,
            requires_fill_in_middle: false,
            latency_critical: false,
            max_candidates: 5,
        };
        assert!(render_free_tier(&req, &[]).is_empty());
    }

    #[test]
    fn partition_by_rank_confidence_demotes_low_call_models_out_of_the_ranked_list() {
        let models = vec![
            free_spec("a/low-n", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("b/confident", ProviderType::OpenRouter, ModelTier::Pro),
        ];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |id| match id {
            "a/low-n" => Some(2),
            "b/confident" => Some(40),
            _ => None,
        });
        assert_eq!(
            ranked.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["b/confident"]
        );
        assert_eq!(
            unranked.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["a/low-n"]
        );
    }

    #[test]
    fn partition_by_rank_confidence_treats_a_missing_scoreboard_row_as_unranked() {
        let models = vec![free_spec(
            "novel/model",
            ProviderType::OpenRouter,
            ModelTier::Pro,
        )];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |_| None);
        assert!(
            ranked.is_empty(),
            "no data is not evidence of rank-worthiness"
        );
        assert_eq!(unranked.len(), 1);
    }

    #[test]
    fn partition_by_rank_confidence_admits_exactly_at_the_threshold() {
        // Uses the symbolic constant: a hardcoded `n >= 5` that drifts when the constant changes
        // would still pass a literal-valued test.
        let models = vec![free_spec(
            "edge/model",
            ProviderType::OpenRouter,
            ModelTier::Pro,
        )];
        let (ranked, _) =
            partition_by_rank_confidence(&models, |_| Some(MIN_CALLS_FOR_CONFIDENT_RANK));
        assert_eq!(ranked.len(), 1, "the threshold is inclusive");
        let (ranked, _) =
            partition_by_rank_confidence(&models, |_| Some(MIN_CALLS_FOR_CONFIDENT_RANK - 1));
        assert!(
            ranked.is_empty(),
            "one call below the threshold is not rankable"
        );
    }

    #[test]
    fn partition_by_rank_confidence_preserves_input_order_within_each_half() {
        let models = vec![
            free_spec("a/hi", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("b/lo", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("c/hi", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("d/lo", ProviderType::OpenRouter, ModelTier::Pro),
        ];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |id| {
            if id.ends_with("/hi") {
                Some(50)
            } else {
                Some(1)
            }
        });
        assert_eq!(
            ranked.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["a/hi", "c/hi"]
        );
        assert_eq!(
            unranked.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["b/lo", "d/lo"]
        );
    }

    #[test]
    fn partition_by_rank_confidence_handles_an_empty_candidate_list() {
        let (ranked, unranked) = partition_by_rank_confidence(&[], |_| Some(99));
        assert!(ranked.is_empty() && unranked.is_empty());
    }

    #[test]
    fn render_candidate_sections_never_puts_a_medal_on_an_unranked_model() {
        // The defect e497a82fb shipped: present-but-marked is not suppression.
        let models = vec![
            free_spec("a/low-n", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("b/confident", ProviderType::OpenRouter, ModelTier::Pro),
        ];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |id| {
            if id == "b/confident" {
                Some(40)
            } else {
                Some(2)
            }
        });
        let out = render_candidate_sections(&ranked, &unranked, |_| None::<ModelScore>);
        let medal_line = out
            .lines()
            .find(|l| l.contains('🥇'))
            .expect("a medal is rendered");
        assert!(
            medal_line.contains("b/confident"),
            "medal must go to the ranked model: {medal_line}"
        );
        assert!(
            out.contains("a/low-n"),
            "the demoted model must still be listed"
        );
        let low_n_line = out.lines().find(|l| l.contains("a/low-n")).expect("listed");
        assert!(
            !low_n_line.contains('🥇') && !low_n_line.contains('🥈') && !low_n_line.contains('🥉'),
            "a 2-call model must hold no rank position: {low_n_line}"
        );
    }

    #[test]
    fn render_candidate_sections_says_so_when_nothing_is_rankable() {
        let models = vec![free_spec("x/new", ProviderType::OpenRouter, ModelTier::Pro)];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |_| None);
        let out = render_candidate_sections(&ranked, &unranked, |_| None::<ModelScore>);
        assert!(out.contains("no model has enough observations"), "{out}");
        assert!(
            !out.contains('🥇'),
            "an empty ranked half renders no medals: {out}"
        );
    }

    fn model_score(success_count: i64, n_calls: i64, cost: f64, p50: i64) -> ModelScore {
        ModelScore {
            success_count,
            n_calls,
            cost_per_success_usd: Some(cost),
            p50_latency_ms: Some(p50),
            ..ModelScore::default()
        }
    }

    /// Renders both candidates as ranked, with real scores on every axis — the state `run()`
    /// actually produces. The pre-existing tests pass `|_| None`, which makes every point
    /// all-unknown, hence incomparable, hence trivially marked.
    fn marks_with_scores(a: ModelScore, b: ModelScore) -> (bool, bool) {
        let models = vec![
            free_spec("a/x", ProviderType::OpenRouter, ModelTier::Pro),
            free_spec("b/y", ProviderType::OpenRouter, ModelTier::Pro),
        ];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |_| Some(100));
        assert!(unranked.is_empty(), "both candidates must be rankable");
        let out = render_candidate_sections(&ranked, &unranked, |id| match id {
            "a/x" => Some(a.clone()),
            "b/y" => Some(b.clone()),
            _ => None,
        });
        let marked = |id: &str| {
            out.lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} listed:\n{out}"))
                .contains("[pareto-optimal]")
        };
        (marked("a/x"), marked("b/y"))
    }

    #[test]
    fn render_candidate_sections_withholds_the_mark_from_a_dominated_candidate() {
        // a/x is better on all three axes, so b/y is dominated and must lose the mark.
        let (a, b) = marks_with_scores(
            model_score(95, 100, 0.01, 100),
            model_score(50, 100, 0.10, 900),
        );
        assert!(a, "the dominating candidate keeps the mark");
        assert!(
            !b,
            "a dominated candidate must not be marked pareto-optimal"
        );
    }

    #[test]
    fn render_candidate_sections_marks_a_row_saved_only_by_latency() {
        let (reliable, fast) = marks_with_scores(
            model_score(95, 100, 0.02, 900),
            model_score(70, 100, 0.02, 100),
        );
        assert!(
            reliable && fast,
            "equal cost means lower latency alone must preserve the less reliable row"
        );
    }

    #[test]
    fn render_candidate_sections_marks_both_halves_of_a_genuine_tradeoff() {
        // a/x is more reliable, b/y is cheaper and faster: neither dominates, so both are marked.
        let (a, b) = marks_with_scores(
            model_score(95, 100, 0.10, 900),
            model_score(50, 100, 0.01, 100),
        );
        assert!(a && b, "a trade-off pair are both on the frontier");
    }

    #[test]
    fn render_candidate_sections_legend_explains_the_pareto_mark() {
        // The mark shipped with no legend (F3): the reader's only nearby number is the raw
        // success rate, which is not what the mark is computed from.
        let models = vec![free_spec("a/x", ProviderType::OpenRouter, ModelTier::Pro)];
        let (ranked, unranked) = partition_by_rank_confidence(&models, |_| Some(100));
        let out = render_candidate_sections(&ranked, &unranked, |_| {
            Some(model_score(95, 100, 0.01, 100))
        });
        assert!(out.contains("[pareto-optimal]"), "{out}");
        assert!(out.contains("Wilson lower bound"), "{out}");
        assert!(out.contains("not answer correctness"), "{out}");
        assert!(out.contains("reliability"), "{out}");
        // F4: the per-model figures are one arbitrary triple slice, and must say so.
        assert!(out.contains("(task_category, strength_tag)"), "{out}");
    }

    #[test]
    fn selection_note_does_not_claim_the_list_is_ordered_by_measurement() {
        // `explain_selection` sorts by `auto_score_model`'s composite priority, not by observed
        // performance.
        let note = selection_note(2);
        assert!(note.contains("composite priority score"), "{note}");
        assert!(!note.contains("ordered by observed performance"), "{note}");
    }

    #[test]
    fn selection_note_flags_a_selection_that_is_not_rankable() {
        // The router's pick is reported as-is (changing it would fabricate a routing claim), but
        // it must not read as endorsed when it sits in the UNRANKED section.
        assert!(
            selection_note(2).contains("unranked"),
            "{}",
            selection_note(2)
        );
        assert_eq!(selection_note(MIN_CALLS_FOR_CONFIDENT_RANK), "");
    }

    #[test]
    fn infer_category_and_complexity_elevate_architecture_and_debugging_prompts() {
        let arch_prompt = "Architect a distributed multi-tier model routing consensus engine across crates with Bayesian priors";
        let cat_arch = super::infer_task_category(arch_prompt);
        let cx_arch = super::infer_task_complexity(arch_prompt, cat_arch);
        assert_eq!(cat_arch, TaskCategory::Planning);
        assert!(
            cx_arch >= 7,
            "complex architecture prompt must infer complexity >= 6, got {cx_arch}"
        );

        let dbg_prompt = "Debug a deadlock and race condition regression in the actor runtime";
        let cat_dbg = super::infer_task_category(dbg_prompt);
        let cx_dbg = super::infer_task_complexity(dbg_prompt, cat_dbg);
        assert_eq!(cat_dbg, TaskCategory::Debugging);
        assert!(
            cx_dbg >= 7,
            "debugging race/deadlock prompt must infer complexity >= 6, got {cx_dbg}"
        );

        let simple_prompt = "fix typo";
        let cat_simple = super::infer_task_category(simple_prompt);
        let cx_simple = super::infer_task_complexity(simple_prompt, cat_simple);
        assert!(
            cx_simple <= 3,
            "trivial prompt should infer low complexity, got {cx_simple}"
        );
    }

    #[test]
    #[allow(unsafe_code)]
    fn hydrate_scoreboard_preserving_bundle_priors_preserves_local_scores_and_applies_bundle() {
        use std::collections::HashMap;
        use vox_orchestrator::models::intelligence_bundle::{
            BundleScope, CommunityIntelligenceBundleV1, ModelRoutingPriorRowV1, model_id_blake3_hex,
        };
        use vox_orchestrator::models::{ModelRegistry, ModelTier, ProviderType};

        let mut reg = ModelRegistry::default();
        let model_a = "provider/model-a";
        let model_b = "provider/model-b";
        reg.register(free_spec(model_a, ProviderType::OpenRouter, ModelTier::Pro));
        reg.register(free_spec(model_b, ProviderType::OpenRouter, ModelTier::Pro));

        // Create local scores only for model_a
        let mut scores = HashMap::new();
        let local_score_a = model_score(95, 100, 0.01, 100);
        scores.insert(model_a.to_string(), local_score_a);

        // Create a signed bundle with priors for model_b
        let mut bundle = CommunityIntelligenceBundleV1 {
            schema_version: 1,
            bundle_version: "2026.12.08.1".into(),
            bundle_scope: BundleScope::PublicCommunityK20,
            generated_at_ms: 1_729_380_000_000,
            expires_at_ms: 4_102_444_800_000,
            k_anonymity_floor: 20,
            min_events_floor: 50,
            laplace_epsilon: 1.0,
            signer_public_key_hex: String::new(),
            ed25519_signature_hex: String::new(),
            model_routing_priors: vec![ModelRoutingPriorRowV1 {
                model_id_hash: model_id_blake3_hex(model_b),
                provider: "openrouter".into(),
                task_category: "codegen".into(),
                distinct_clients: 24,
                total_events: 82,
                empirical_success_rate: 0.88,
                modal_duration_bucket: "lt1s".into(),
            }],
            model_bench_spoke_priors: vec![],
            error_surface_priors: vec![],
            default_decision_priors: vec![],
            prompt_profile_priors: vec![],
            skill_reliability_priors: vec![],
            training_throughput_priors: vec![],
            domain_misguidance_hotspots: vec![],
        };
        bundle.sign_with_seed(&[7u8; 32]);

        // When bundle is None
        super::hydrate_scoreboard_preserving_bundle_priors(&mut reg, scores.clone(), None);
        assert!(reg.get_score(model_a).is_some());
        assert!(reg.get_score(model_b).is_none());

        // Allowlist the test signer so apply_community_intelligence_bundle verifies and hydrates model_b
        let prev_allow = std::env::var("VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST").ok();
        unsafe {
            std::env::set_var(
                "VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST",
                &bundle.signer_public_key_hex,
            );
        }
        super::hydrate_scoreboard_preserving_bundle_priors(&mut reg, scores, Some(&bundle));
        unsafe {
            match prev_allow {
                Some(v) => std::env::set_var("VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST", v),
                None => std::env::remove_var("VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST"),
            }
        }
        assert_eq!(
            reg.get_score(model_a)
                .expect("local score preserved")
                .n_calls,
            100
        );
        let b_score = reg
            .get_score(model_b)
            .expect("bundle prior applied for locally unobserved model_b");
        assert!(
            b_score.success_rate > 0.50 && b_score.success_rate <= 0.95,
            "expected Empirical-Bayes blended bundle prior > 0.50, got {}",
            b_score.success_rate
        );
    }
}
