//! Model-agnostic MIT / Apache-2.0 open-weight teacher gap-fill distillation (`GAP-01..04`).
//!
//! Routes all LLM inference strictly through `vox_actor_runtime::llm` (`FacadeBackend`) and
//! Clavis `vox_secrets::resolve_secret(...)`. Enforces MIT/Apache-2.0 allowlisting, deficit-aware
//! multi-domain synthesis, 1-turn compiler-error self-repair (harvesting real `error_correction`
//! pairs), anti-tautology `wrong_stub` + `Interpreter` `main()` verification, live structural
//! deduplication (`< 0.72` shingle Jaccard), and 6-suite held-out decontamination.

#[path = "distill_gaps_worker.rs"]
mod distill_gaps_worker;

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use clap::Args;
use serde_json::Value;
use tokio::sync::Semaphore;
use vox_corpus::corpus::v7::{
    HeldoutFirewall, V7CorpusRow, exact_sorted_jaccard, extract_row_structural_key,
    ingest_jsonl_file,
};

use super::build_v7::{V7_CATEGORY_QUOTAS, collect_existing_candidates};
use super::gapfill_seeds::{DistillBrief, load_distill_briefs};
use super::synth::{ChatBackend, FacadeBackend, SynthLlmArgs};

#[derive(Args, Debug, Clone)]
pub struct DistillGapsArgs {
    #[arg(
        short,
        long,
        default_value = "mens/data/mix_sources/v7_teacher_gapfill.jsonl"
    )]
    pub output: PathBuf,
    #[arg(
        long,
        default_value = "mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl"
    )]
    pub mirror_output: PathBuf,
    #[arg(long, default_value = "mens/data/mix_sources/v7_teacher_repairs.jsonl")]
    pub repairs_output: PathBuf,
    #[arg(long, default_value_t = 260)]
    pub max_seeds: usize,
    #[arg(long, default_value_t = 10)]
    pub concurrency: usize,
    #[arg(long, default_value_t = true)]
    pub think_bridge: bool,
    #[arg(long, default_value_t = 0.35)]
    pub temperature: f32,
    #[command(flatten)]
    pub llm: SynthLlmArgs,
}

pub fn verify_mit_or_apache_teacher(model_slug: &str) -> Result<&'static str> {
    let lo = model_slug
        .trim()
        .trim_start_matches('~')
        .to_ascii_lowercase();
    if lo.is_empty() {
        bail!("empty teacher model slug");
    }
    let (provider, family) = match lo.split_once('/') {
        Some((p, f)) => (p.trim(), f.trim()),
        None => ("", lo.as_str()),
    };
    if matches!(
        provider,
        "anthropic" | "openai" | "google" | "meta-llama" | "x-ai" | "cohere"
    ) || [
        "claude", "gpt", "o1-", "o3-", "o4-", "gemini", "llama", "grok",
    ]
    .iter()
    .any(|prefix| family.starts_with(prefix) || lo.starts_with(prefix))
    {
        bail!("teacher model `{model_slug}` is not on the MIT/Apache-2.0 open-weight allowlist");
    }
    if ["deepseek", "kimi", "moonshot", "glm", "z-ai"]
        .iter()
        .any(|k| provider.contains(k) || family.contains(k))
    {
        return Ok("MIT");
    }
    if ["qwen", "mistral", "codestral", "devstral", "minimax"]
        .iter()
        .any(|k| provider.contains(k) || family.contains(k))
    {
        return Ok("Apache-2.0");
    }
    bail!("teacher model `{model_slug}` lacks MIT/Apache-2.0 allowlist entry")
}

#[must_use]
pub fn clavis_provider_secret_present(provider: &str) -> bool {
    match provider.trim() {
        "openrouter" => vox_secrets::resolve_secret(vox_secrets::SecretId::OpenRouterApiKey)
            .expose()
            .is_some_and(|s| !s.trim().is_empty()),
        "openai" => vox_secrets::resolve_secret(vox_secrets::SecretId::OpenaiApiKey)
            .expose()
            .is_some_and(|s| !s.trim().is_empty()),
        "ollama" => true,
        _ => false,
    }
}

fn candidate_allowlisted_models(explicit: Option<&str>) -> Result<Vec<String>> {
    if let Some(m) = explicit {
        verify_mit_or_apache_teacher(m)?;
        return Ok(vec![m.to_string()]);
    }
    let mut out: Vec<String> = vox_config::model_defaults::all()
        .iter()
        .find(|d| d.role == "distill_teacher")
        .map_or(&[][..], |d| d.models)
        .iter()
        .filter(|m| verify_mit_or_apache_teacher(m).is_ok())
        .map(|m| (*m).to_string())
        .collect();
    let prefs = vox_actor_runtime::model_resolution::RouteResolutionInput::default();
    let cfg = prefs.openrouter_model.trim();
    if !cfg.is_empty() && verify_mit_or_apache_teacher(cfg).is_ok() && !out.iter().any(|x| x == cfg)
    {
        out.insert(0, cfg.to_string());
    }
    Ok(out)
}

pub(super) fn parse_json_array_loose(raw: &str) -> Vec<Value> {
    let t = raw.trim();
    let stripped = if let (Some(s), Some(e)) = (t.find('['), t.rfind(']'))
        && e > s
    {
        &t[s..=e]
    } else {
        t
    };
    serde_json::from_str::<Vec<Value>>(stripped).unwrap_or_default()
}

pub(super) struct DedupGuard {
    pub skeletons: HashSet<(String, u128)>,
    pub shingles_by_part: BTreeMap<String, Vec<Vec<u64>>>,
    pub used_ids_by_cat: BTreeMap<String, Vec<String>>,
    pub deficits: BTreeMap<(String, bool), isize>,
    pub construct_deficits: BTreeMap<String, isize>,
    pub spent_usd: f64,
    pub reserved_usd: f64,
    pub accepted: usize,
    pub repairs: usize,
}

impl DedupGuard {
    pub fn committed_usd(&self) -> f64 {
        self.spent_usd + self.reserved_usd
    }

    pub fn try_reserve_call_budget(&mut self, est_usd: f64, max_spend_usd: f64) -> Option<f64> {
        let est = est_usd.max(0.0);
        if max_spend_usd <= 0.0 || self.committed_usd() + est > max_spend_usd {
            return None;
        }
        self.reserved_usd += est;
        Some(est)
    }

    pub fn seed_existing_output_row(&mut self, row: &V7CorpusRow) -> bool {
        let (part, dual) = extract_row_structural_key(row);
        if !self
            .skeletons
            .insert((part.clone(), dual.exact_skeleton_hash))
        {
            return false;
        }
        self.shingles_by_part
            .entry(part)
            .or_default()
            .push(dual.shingles);
        self.used_ids_by_cat
            .entry(row.category.clone())
            .or_default()
            .push(row.id.clone());
        let is_think = row.response_mode == "reasoning_trace";
        if let Some(d) = self.deficits.get_mut(&(row.category.clone(), is_think)) {
            *d -= 1;
        }
        for tag in &row.construct_tags {
            if let Some(cd) = self.construct_deficits.get_mut(tag) {
                *cd -= 1;
            }
        }
        true
    }

    pub fn try_accept_unique(&mut self, row: &V7CorpusRow) -> bool {
        let (part, dual) = extract_row_structural_key(row);
        if self
            .skeletons
            .contains(&(part.clone(), dual.exact_skeleton_hash))
        {
            return false;
        }
        if let Some(existing) = self.shingles_by_part.get(&part)
            && existing
                .iter()
                .any(|s| exact_sorted_jaccard(s, &dual.shingles) >= 0.72)
        {
            return false;
        }
        self.skeletons
            .insert((part.clone(), dual.exact_skeleton_hash));
        self.shingles_by_part
            .entry(part)
            .or_default()
            .push(dual.shingles);
        self.used_ids_by_cat
            .entry(row.category.clone())
            .or_default()
            .push(row.id.clone());
        let is_think = row.response_mode == "reasoning_trace";
        if let Some(d) = self.deficits.get_mut(&(row.category.clone(), is_think)) {
            *d -= 1;
        }
        for tag in &row.construct_tags {
            if let Some(cd) = self.construct_deficits.get_mut(tag) {
                *cd -= 1;
            }
        }
        self.accepted += 1;
        true
    }

    pub fn brief_still_needed(&self, brief: &DistillBrief) -> bool {
        if let Some(req) = brief.required_tag {
            return self.construct_deficits.get(req).copied().unwrap_or(0) > 0;
        }
        let c_def = self
            .deficits
            .get(&(brief.category.to_string(), false))
            .copied()
            .unwrap_or(0);
        let t_def = self
            .deficits
            .get(&(brief.category.to_string(), true))
            .copied()
            .unwrap_or(0);
        c_def > 0 || t_def > 0
    }

    pub fn remaining_total_deficit(&self) -> isize {
        let cat_rem: isize = self.deficits.values().copied().filter(|&v| v > 0).sum();
        let con_rem: isize = self
            .construct_deficits
            .values()
            .copied()
            .filter(|&v| v > 0)
            .sum();
        cat_rem + con_rem
    }
}

pub async fn run_distill_gaps(args: DistillGapsArgs) -> Result<()> {
    let root =
        vox_corpus::training::contract::find_workspace_root().unwrap_or_else(|| PathBuf::from("."));
    let firewall =
        Arc::new(HeldoutFirewall::load_all_six(&root).context("load 6-suite heldout firewall")?);
    let briefs = load_distill_briefs();
    let models = candidate_allowlisted_models(args.llm.model.as_deref())?;
    let has_secret = clavis_provider_secret_present(&args.llm.provider);

    println!(
        "distill-gaps plan: briefs={} max_seeds={} provider={} models={:?} clavis_secret_present={} max_spend_usd=${:.2} apply={}",
        briefs.len(),
        args.max_seeds,
        args.llm.provider,
        models,
        has_secret,
        args.llm.max_spend_usd,
        args.llm.apply
    );
    if !args.llm.apply {
        println!("Dry-run complete (0 LLM calls). Pass --apply to execute teacher distillation.");
        return Ok(());
    }
    if !has_secret {
        println!("Clavis secret absent; skipping live HTTP teacher calls cleanly.");
        return Ok(());
    }

    let mut active: Option<(Arc<FacadeBackend>, String, &'static str)> = None;
    for cand in &models {
        let mut llm_args = args.llm.clone();
        llm_args.model = Some(cand.clone());
        let (Ok(probe_b), Ok(full_b)) = (
            FacadeBackend::from_args(&llm_args, 64),
            FacadeBackend::from_args(&llm_args, 1500),
        ) else {
            continue;
        };
        if let Ok(reply) = probe_b
            .chat("Reply concisely.", "Reply with `ok` only.", 0.0)
            .await
            && !reply.text.trim().is_empty()
        {
            let resolved = if reply.model.trim().is_empty() {
                cand.clone()
            } else {
                reply.model.clone()
            };
            if let Ok(lic) = verify_mit_or_apache_teacher(&resolved) {
                println!("✓ Teacher probe succeeded: model={resolved} license={lic}");
                active = Some((Arc::new(full_b), resolved, lic));
                break;
            }
        }
    }
    let Some((backend, model_used, license)) = active else {
        println!("No allowlisted MIT/Apache-2.0 teacher responded; skipping cleanly.");
        return Ok(());
    };

    let existing = collect_existing_candidates(&root)?;
    let (deduped, _) = vox_corpus::corpus::v7::curate_dogfood_v7_rows(
        &existing,
        &firewall,
        &vox_corpus::corpus::v7::BuildV7Config::default(),
    )?;
    let initial_construct_deficits = vox_corpus::corpus::v7::ConstructFloorPolicy::default()
        .evaluate(&deduped)
        .deficits
        .into_iter()
        .map(|(k, v)| (k, v as isize))
        .collect::<BTreeMap<String, isize>>();
    let mut guard = DedupGuard {
        skeletons: HashSet::new(),
        shingles_by_part: BTreeMap::new(),
        used_ids_by_cat: BTreeMap::new(),
        deficits: BTreeMap::new(),
        construct_deficits: initial_construct_deficits,
        spent_usd: 0.0,
        reserved_usd: 0.0,
        accepted: 0,
        repairs: 0,
    };
    for (cat, cq, tq) in V7_CATEGORY_QUOTAS {
        guard.deficits.insert((cat.to_string(), false), cq as isize);
        guard.deficits.insert((cat.to_string(), true), tq as isize);
    }
    for r in &deduped {
        let (part, dual) = extract_row_structural_key(r);
        guard
            .skeletons
            .insert((part.clone(), dual.exact_skeleton_hash));
        guard
            .shingles_by_part
            .entry(part)
            .or_default()
            .push(dual.shingles);
        let is_think = r.response_mode == "reasoning_trace";
        if let Some(d) = guard.deficits.get_mut(&(r.category.clone(), is_think)) {
            *d -= 1;
        }
    }
    if args.output.is_file()
        && let Ok(prev) = ingest_jsonl_file(&args.output, "mit_teacher_gapfill_v96")
    {
        let mut newly_seeded = 0usize;
        for row in &prev {
            if guard.seed_existing_output_row(row) {
                newly_seeded += 1;
            }
        }
        println!(
            "Loaded {} existing rows ({} new structural skeletons seeded) from {}",
            prev.len(),
            newly_seeded,
            args.output.display()
        );
    }

    let est_call_reserve_usd =
        super::synth::estimate_usd(2400, 900, args.llm.usd_per_1k_tokens.max(0.0008));
    let state = Arc::new(Mutex::new(guard));
    let sem = Arc::new(Semaphore::new(args.concurrency.max(1)));
    let mut budgets_left = args.max_seeds;

    for round in 1..=4usize {
        if budgets_left == 0 {
            break;
        }
        {
            let g = state.lock().unwrap();
            if g.committed_usd() >= args.llm.max_spend_usd || g.remaining_total_deficit() <= 0 {
                break;
            }
            println!(
                "--- distill-gaps round {round}: remaining_deficit={} accepted_so_far={} spent=${:.4} ---",
                g.remaining_total_deficit(),
                g.accepted,
                g.spent_usd
            );
        }
        let mut handles = Vec::new();
        for brief in briefs.iter().cloned() {
            if budgets_left == 0 {
                break;
            }
            let reserved_usd = {
                let mut g = state.lock().unwrap();
                if !g.brief_still_needed(&brief) {
                    continue;
                }
                let Some(res) =
                    g.try_reserve_call_budget(est_call_reserve_usd, args.llm.max_spend_usd)
                else {
                    continue;
                };
                res
            };
            budgets_left -= 1;
            let permit = sem.clone().acquire_owned().await?;
            let backend = backend.clone();
            let fw = firewall.clone();
            let st = state.clone();
            let args_cl = args.clone();
            let model_cl = model_used.clone();
            handles.push(tokio::spawn(async move {
                let _p = permit;
                distill_gaps_worker::run_one_brief(
                    brief,
                    round,
                    &args_cl,
                    backend.as_ref(),
                    &model_cl,
                    license,
                    &fw,
                    &st,
                    reserved_usd,
                )
                .await;
            }));
        }
        for h in handles {
            let _ = h.await;
        }
    }

    let g = state.lock().unwrap();
    println!(
        "✓ distill-gaps complete: accepted={} repairs_harvested={} spent_usd=${:.4} -> {}",
        g.accepted,
        g.repairs,
        g.spent_usd,
        args.output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::commands::corpus::gapfill_seeds::{BriefMode, GapfillSeed};
    use crate::commands::corpus::synth::{append_jsonl, test_support::MockBackend};

    #[test]
    fn allowlist_accepts_mit_and_apache_and_rejects_proprietary() {
        assert_eq!(
            verify_mit_or_apache_teacher("~deepseek/deepseek-pro-latest").unwrap(),
            "MIT"
        );
        assert_eq!(
            verify_mit_or_apache_teacher("deepseek/deepseek-chat").unwrap(),
            "MIT"
        );
        assert_eq!(
            verify_mit_or_apache_teacher("qwen/qwen3-coder").unwrap(),
            "Apache-2.0"
        );
        assert_eq!(verify_mit_or_apache_teacher("z-ai/glm-4.5").unwrap(), "MIT");
        assert!(verify_mit_or_apache_teacher("anthropic/claude-sonnet-4").is_err());
        assert!(verify_mit_or_apache_teacher("openai/gpt-4o").is_err());
        assert!(verify_mit_or_apache_teacher("meta-llama/llama-3.3-70b").is_err());
        let defaults = candidate_allowlisted_models(None).unwrap();
        assert!(!defaults.is_empty());
    }

    #[test]
    fn dedup_guard_seeds_existing_rows_and_caps_concurrent_spend_reservation() {
        let mut g = DedupGuard {
            skeletons: HashSet::new(),
            shingles_by_part: BTreeMap::new(),
            used_ids_by_cat: BTreeMap::new(),
            deficits: BTreeMap::from([(("algorithm".to_string(), false), 3)]),
            construct_deficits: BTreeMap::from([("fn".to_string(), 2)]),
            spent_usd: 0.0,
            reserved_usd: 0.0,
            accepted: 0,
            repairs: 0,
        };
        let row = vox_corpus::corpus::v7::normalize_jsonl_row(
            r#"{"id":"seed_1","prompt":"Write add","response":"fn add_two(a: int, b: int) to int {\n    return a + b\n}","category":"algorithm"}"#,
            "mit_teacher_gapfill_v96",
        )
        .unwrap()
        .unwrap();
        assert!(g.seed_existing_output_row(&row));
        assert!(!g.seed_existing_output_row(&row));
        assert!(!g.try_accept_unique(&row));
        assert_eq!(g.deficits[&("algorithm".to_string(), false)], 2);
        assert_eq!(g.construct_deficits["fn"], 1);

        assert_eq!(g.try_reserve_call_budget(0.004, 0.010), Some(0.004));
        assert_eq!(g.try_reserve_call_budget(0.004, 0.010), Some(0.004));
        assert_eq!(
            g.try_reserve_call_budget(0.004, 0.010),
            None,
            "third parallel worker must not overshoot $0.010 cap"
        );
    }

    #[tokio::test]
    async fn one_turn_compiler_repair_harvests_error_correction_and_gapfill_row() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let fw = HeldoutFirewall::load_all_six(root).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let out_path = tmp.path().join("gapfill.jsonl");
        let rep_path = tmp.path().join("repairs.jsonl");

        let seed = GapfillSeed {
            id: "unit_abs_diff".into(),
            category: "algorithm".into(),
            spec_prose: "Return absolute difference between two integers a and b.".into(),
            signature: "fn unit_abs_diff(a: int, b: int) to int".into(),
            reference_vox: "fn unit_abs_diff(a: int, b: int) to int {\n    if a >= b { return a - b }\n    return b - a\n}".into(),
            test_harness: Some("fn __vox_eval_harness() to str {\n    assert(unit_abs_diff(10, 3) == 7)\n    assert(unit_abs_diff(3, 10) == 7)\n    return \"ok\"\n}".into()),
            wrong_stub: Some("fn unit_abs_diff(a: int, b: int) to int {\n    return 0\n}".into()),
            think_plan: None,
            emit_think_bridge: false,
            difficulty: 3,
        };
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let backend = MockBackend::new(move |_sys, _usr| {
            let c = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if c == 0 {
                "fn unit_abs_diff(a: int, b: int) to int {\n    let bad: str = a - b\n    return bad\n}".into()
            } else {
                "fn unit_abs_diff(a: int, b: int) to int {\n    if a >= b { return a - b }\n    return b - a\n}".into()
            }
        });
        let args = DistillGapsArgs {
            output: out_path.clone(),
            mirror_output: out_path.clone(),
            repairs_output: rep_path.clone(),
            max_seeds: 1,
            concurrency: 1,
            think_bridge: false,
            temperature: 0.0,
            llm: SynthLlmArgs {
                provider: "openrouter".into(),
                model: Some("deepseek/deepseek-chat".into()),
                base_url: None,
                max_spend_usd: 1.0,
                usd_per_1k_tokens: 0.001,
                apply: true,
            },
        };
        let brief = DistillBrief {
            slug: "unit",
            category: "algorithm",
            mode: BriefMode::CodeAndThinkBridge,
            required_tag: None,
            domain_brief: "unit test",
        };
        let state = Arc::new(Mutex::new(DedupGuard {
            skeletons: HashSet::new(),
            shingles_by_part: BTreeMap::new(),
            used_ids_by_cat: BTreeMap::new(),
            deficits: BTreeMap::from([(("algorithm".to_string(), false), 5)]),
            construct_deficits: BTreeMap::new(),
            spent_usd: 0.0,
            reserved_usd: 0.0,
            accepted: 0,
            repairs: 0,
        }));
        let r1 = backend
            .chat("sys", &seed.format_prompt(false), 0.0)
            .await
            .unwrap();
        let item = json!({
            "id": seed.id,
            "prompt": seed.format_prompt(false),
            "vox_code": r1.text,
            "test_harness": seed.test_harness,
            "wrong_stub": seed.wrong_stub,
        });
        let mut rep_flag = false;
        let (row, _) = distill_gaps_worker::process_code_or_surface_item(
            &brief,
            &seed.id,
            &item,
            &mut rep_flag,
            &args,
            &backend,
            "deepseek/deepseek-chat",
            "MIT",
            &fw,
            &state,
        )
        .await
        .unwrap();
        append_jsonl(&args.output, &row.to_dogfood_v1_json()).unwrap();
        assert_eq!(backend.calls(), 2);
        assert!(out_path.is_file());
        assert!(rep_path.is_file());
    }
}
