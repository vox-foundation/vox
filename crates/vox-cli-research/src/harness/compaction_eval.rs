//! `vox harness eval compaction` — CI-gated benchmark comparing no-compaction vs
//! multi-pass `ContextCompactor` + incremental `AnchoredSummary` retention (`COMPACT-08`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use vox_orchestrator::compaction::SessionWorkingMemory;
use vox_orchestrator::{
    AnchoredSummary, CompactionConfig, CompactionStrategy, ContextCompactor, Turn,
};

const DEFAULT_COMPACTION_FIXTURE: &str = "contracts/eval/compaction-eval-v1.json";

#[derive(Parser, Debug, Clone)]
pub struct CompactionEvalArgs {
    /// Path to the compaction evaluation fixture JSON.
    #[arg(long, default_value = DEFAULT_COMPACTION_FIXTURE)]
    pub fixture: PathBuf,
    /// Optional path to write the JSON evaluation report.
    #[arg(long)]
    pub json_out: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompactionEvalFixture {
    pub schema_version: String,
    pub thresholds: CompactionEvalThresholds,
    pub transcripts: Vec<TranscriptCase>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompactionEvalThresholds {
    pub min_probe_recall: f64,
    pub min_continuation_pass: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptCase {
    pub id: String,
    #[serde(default)]
    pub description: String,
    pub model_window: usize,
    pub reserved_tokens: usize,
    pub compaction_threshold: f64,
    pub turns: Vec<FixtureTurn>,
    pub probes: Vec<FixtureProbe>,
    pub continuation: FixtureContinuation,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureProbe {
    pub id: String,
    pub question: String,
    pub expected_substrings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureContinuation {
    pub prompt: String,
    pub required_facts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptScore {
    pub id: String,
    pub total_turns: usize,
    pub compaction_passes: usize,
    pub dropped_turns_total: usize,
    pub prefix_stable: bool,
    pub baseline_tokens: usize,
    pub compacted_tokens: usize,
    pub compression_ratio: f64,
    pub baseline_probe_hits: usize,
    pub compacted_probe_hits: usize,
    pub probe_total: usize,
    pub baseline_continuation_ok: bool,
    pub compacted_continuation_ok: bool,
    pub missed_probes: Vec<String>,
    pub missed_continuation_facts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionEvalReport {
    pub schema_version: String,
    pub fixture_path: String,
    pub thresholds: CompactionThresholdsReport,
    pub baseline_probe_recall: f64,
    pub compacted_probe_recall: f64,
    pub baseline_continuation_pass: f64,
    pub compacted_continuation_pass: f64,
    pub all_prefix_stable: bool,
    pub mean_compression_ratio: f64,
    pub passed: bool,
    pub cases: Vec<TranscriptScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionThresholdsReport {
    pub min_probe_recall: f64,
    pub min_continuation_pass: f64,
}

fn contains_all_case_insensitive(haystack: &str, needles: &[String]) -> bool {
    let lower = haystack.to_ascii_lowercase();
    needles
        .iter()
        .all(|n| lower.contains(&n.to_ascii_lowercase()))
}

fn collect_working_memory(turns: &[Turn]) -> SessionWorkingMemory {
    let mut wm = SessionWorkingMemory::new();
    for (idx, t) in turns.iter().enumerate() {
        if t.content.contains("error[E") || t.content.contains("error[Metal") {
            let line = t.content.lines().next().unwrap_or(&t.content);
            wm.record_diagnostic(line.to_string());
        }
        if t.role == "assistant"
            && (t.content.contains("fn ") || t.content.contains("struct "))
            && let Some(line) = t.content.lines().next()
        {
            wm.record_turn_artifact("eval", format!("turn_{idx}"), line.to_string());
        }
    }
    wm
}

fn run_single_case(case: &TranscriptCase) -> Result<TranscriptScore> {
    if case.turns.len() < 8 {
        bail!("transcript '{}' must have at least 8 turns", case.id);
    }
    let all_turns: Vec<Turn> = case
        .turns
        .iter()
        .map(|t| Turn::new(t.role.clone(), t.content.clone()))
        .collect();
    let baseline_tokens = ContextCompactor::count_tokens(&all_turns);
    let baseline_text = all_turns
        .iter()
        .map(|t| t.content.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let mut baseline_probe_hits = 0usize;
    for p in &case.probes {
        if contains_all_case_insensitive(&baseline_text, &p.expected_substrings) {
            baseline_probe_hits += 1;
        }
    }
    let baseline_continuation_ok =
        contains_all_case_insensitive(&baseline_text, &case.continuation.required_facts);

    let cfg = CompactionConfig::for_model_window(
        case.model_window,
        case.reserved_tokens,
        case.compaction_threshold,
        CompactionStrategy::Balanced,
    );
    let compactor = ContextCompactor::new(cfg);

    let prefix_end = all_turns
        .iter()
        .position(|t| t.role != "system")
        .unwrap_or(0);
    let initial_prefix = all_turns[..prefix_end].to_vec();

    let body_len = all_turns.len().saturating_sub(prefix_end);
    let split_idx = prefix_end + (body_len * 3 / 5).max(1);

    let pass1_input = &all_turns[..split_idx];
    let wm1 = collect_working_memory(pass1_input);
    let out1 = compactor
        .compact_messages(pass1_input, 2, Some(&wm1), false)
        .or_else(|_| compactor.compact_messages(pass1_input, 2, Some(&wm1), true))
        .with_context(|| format!("pass 1 compaction failed for '{}'", case.id))?;

    let mut passes = usize::from(out1.result.compacted);
    let mut dropped_total = out1.result.dropped_turns.len();
    let mut prefix_stable =
        out1.prefix_stable && out1.result.retained_turns[..prefix_end] == initial_prefix[..];

    let mut summary =
        AnchoredSummary::extract_deterministic(&out1.result.dropped_turns, Some(&wm1));
    let mut retained1 = out1.result.retained_turns;
    ContextCompactor::inject_anchored_summary(&mut retained1, &summary);

    let mut pass2_input = retained1;
    pass2_input.extend_from_slice(&all_turns[split_idx..]);
    let wm2 = collect_working_memory(&pass2_input);
    let out2 = compactor
        .compact_messages(&pass2_input, 2, Some(&wm2), false)
        .or_else(|_| compactor.compact_messages(&pass2_input, 2, Some(&wm2), true))
        .with_context(|| format!("pass 2 compaction failed for '{}'", case.id))?;

    if out2.result.compacted {
        passes += 1;
    }
    dropped_total += out2.result.dropped_turns.len();
    prefix_stable = prefix_stable
        && out2.prefix_stable
        && out2.result.retained_turns.len() >= prefix_end
        && out2.result.retained_turns[..prefix_end] == initial_prefix[..];

    let pass2_summary =
        AnchoredSummary::extract_deterministic(&out2.result.dropped_turns, Some(&wm2));
    if !pass2_summary.is_empty() {
        if summary.is_empty() {
            summary = pass2_summary;
        } else {
            summary.merge_incremental(pass2_summary);
        }
    }
    let mut final_retained = out2.result.retained_turns;
    ContextCompactor::inject_anchored_summary(&mut final_retained, &summary);
    prefix_stable = prefix_stable
        && final_retained.len() >= prefix_end
        && final_retained[..prefix_end] == initial_prefix[..];

    let compacted_tokens = ContextCompactor::count_tokens(&final_retained);
    let compression_ratio = if baseline_tokens > 0 {
        compacted_tokens as f64 / baseline_tokens as f64
    } else {
        1.0
    };
    let compacted_text = final_retained
        .iter()
        .map(|t| t.content.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let mut compacted_probe_hits = 0usize;
    let mut missed_probes = Vec::new();
    for p in &case.probes {
        if contains_all_case_insensitive(&compacted_text, &p.expected_substrings) {
            compacted_probe_hits += 1;
        } else {
            missed_probes.push(format!("{} ({})", p.id, p.question));
        }
    }

    let mut missed_continuation_facts = Vec::new();
    for fact in &case.continuation.required_facts {
        if !compacted_text
            .to_ascii_lowercase()
            .contains(&fact.to_ascii_lowercase())
        {
            missed_continuation_facts.push(fact.clone());
        }
    }
    let compacted_continuation_ok = missed_continuation_facts.is_empty();

    Ok(TranscriptScore {
        id: case.id.clone(),
        total_turns: all_turns.len(),
        compaction_passes: passes,
        dropped_turns_total: dropped_total,
        prefix_stable,
        baseline_tokens,
        compacted_tokens,
        compression_ratio,
        baseline_probe_hits,
        compacted_probe_hits,
        probe_total: case.probes.len(),
        baseline_continuation_ok,
        compacted_continuation_ok,
        missed_probes,
        missed_continuation_facts,
    })
}

/// Evaluate an in-memory [`CompactionEvalFixture`].
pub fn evaluate_fixture(
    fixture: &CompactionEvalFixture,
    fixture_path: &Path,
) -> Result<CompactionEvalReport> {
    if fixture.transcripts.is_empty() {
        bail!("compaction eval fixture contains no transcripts");
    }
    let mut cases = Vec::with_capacity(fixture.transcripts.len());
    for tc in &fixture.transcripts {
        cases.push(run_single_case(tc)?);
    }

    let total_probes: usize = cases.iter().map(|c| c.probe_total).sum();
    let base_hits: usize = cases.iter().map(|c| c.baseline_probe_hits).sum();
    let comp_hits: usize = cases.iter().map(|c| c.compacted_probe_hits).sum();
    let total_cases = cases.len();
    let base_cont = cases.iter().filter(|c| c.baseline_continuation_ok).count();
    let comp_cont = cases.iter().filter(|c| c.compacted_continuation_ok).count();

    let baseline_probe_recall = if total_probes > 0 {
        base_hits as f64 / total_probes as f64
    } else {
        1.0
    };
    let compacted_probe_recall = if total_probes > 0 {
        comp_hits as f64 / total_probes as f64
    } else {
        1.0
    };
    let baseline_continuation_pass = base_cont as f64 / total_cases as f64;
    let compacted_continuation_pass = comp_cont as f64 / total_cases as f64;
    let all_prefix_stable = cases.iter().all(|c| c.prefix_stable);
    let mean_compression_ratio =
        cases.iter().map(|c| c.compression_ratio).sum::<f64>() / total_cases as f64;

    let passed = compacted_probe_recall >= fixture.thresholds.min_probe_recall
        && compacted_continuation_pass >= fixture.thresholds.min_continuation_pass
        && all_prefix_stable;

    Ok(CompactionEvalReport {
        schema_version: fixture.schema_version.clone(),
        fixture_path: fixture_path.display().to_string(),
        thresholds: CompactionThresholdsReport {
            min_probe_recall: fixture.thresholds.min_probe_recall,
            min_continuation_pass: fixture.thresholds.min_continuation_pass,
        },
        baseline_probe_recall,
        compacted_probe_recall,
        baseline_continuation_pass,
        compacted_continuation_pass,
        all_prefix_stable,
        mean_compression_ratio,
        passed,
        cases,
    })
}

/// Resolve the default compaction eval fixture path from cwd or crate ancestors.
#[must_use]
pub fn resolve_fixture_path(requested: &Path) -> PathBuf {
    if requested.is_file() {
        return requested.to_path_buf();
    }
    if requested == Path::new(DEFAULT_COMPACTION_FIXTURE) {
        let mut dir = std::env::current_dir().ok();
        while let Some(d) = dir {
            let candidate = d.join(DEFAULT_COMPACTION_FIXTURE);
            if candidate.is_file() {
                return candidate;
            }
            dir = d.parent().map(Path::to_path_buf);
        }
        let manifest_fallback = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../")
            .join(DEFAULT_COMPACTION_FIXTURE);
        if manifest_fallback.is_file() {
            return manifest_fallback;
        }
    }
    requested.to_path_buf()
}

/// Load a compaction eval fixture file, evaluate it, and enforce the committed gate thresholds.
pub fn evaluate_fixture_file(path: &Path) -> Result<CompactionEvalReport> {
    let resolved = resolve_fixture_path(path);
    let raw = std::fs::read_to_string(&resolved)
        .with_context(|| format!("failed to read compaction fixture {}", resolved.display()))?;
    let fixture: CompactionEvalFixture = serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse compaction fixture {}", resolved.display()))?;
    let report = evaluate_fixture(&fixture, &resolved)?;
    if !report.passed {
        bail!(
            "compaction eval gate failed: recall={:.3} (min {:.3}), continuation={:.3} (min {:.3}), prefix_stable={}",
            report.compacted_probe_recall,
            report.thresholds.min_probe_recall,
            report.compacted_continuation_pass,
            report.thresholds.min_continuation_pass,
            report.all_prefix_stable
        );
    }
    Ok(report)
}

/// CLI entrypoint for `vox harness eval compaction`.
pub fn run(args: CompactionEvalArgs) -> Result<()> {
    let resolved = resolve_fixture_path(&args.fixture);
    let raw = std::fs::read_to_string(&resolved)
        .with_context(|| format!("failed to read compaction fixture {}", resolved.display()))?;
    let fixture: CompactionEvalFixture = serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse compaction fixture {}", resolved.display()))?;
    let report = evaluate_fixture(&fixture, &resolved)?;

    println!(
        "{} Compaction Eval ({} transcripts, fixture: {})",
        " HARNESS EVAL COMPACTION ".on_blue().white().bold(),
        report.cases.len(),
        report.fixture_path
    );
    for c in &report.cases {
        println!(
            "  - {:<24} passes={} dropped={} tokens={}->{} ({:.2}x) probes={}/{} (base {}/{}) cont={} (base {}) prefix_stable={}",
            c.id,
            c.compaction_passes,
            c.dropped_turns_total,
            c.baseline_tokens,
            c.compacted_tokens,
            c.compression_ratio,
            c.compacted_probe_hits,
            c.probe_total,
            c.baseline_probe_hits,
            c.probe_total,
            c.compacted_continuation_ok,
            c.baseline_continuation_ok,
            c.prefix_stable,
        );
        if !c.missed_probes.is_empty() {
            println!("    missed probes: {:?}", c.missed_probes);
        }
        if !c.missed_continuation_facts.is_empty() {
            println!(
                "    missed continuation facts: {:?}",
                c.missed_continuation_facts
            );
        }
    }
    println!(
        "\nAggregate: probe_recall={:.2}% (baseline {:.2}%, min {:.2}%), continuation={:.2}% (baseline {:.2}%, min {:.2}%), prefix_stable={}, mean_ratio={:.2}x",
        report.compacted_probe_recall * 100.0,
        report.baseline_probe_recall * 100.0,
        report.thresholds.min_probe_recall * 100.0,
        report.compacted_continuation_pass * 100.0,
        report.baseline_continuation_pass * 100.0,
        report.thresholds.min_continuation_pass * 100.0,
        report.all_prefix_stable,
        report.mean_compression_ratio,
    );

    if let Some(ref out_path) = args.json_out {
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, serde_json::to_string_pretty(&report)?)?;
    }

    if !report.passed {
        bail!(
            "compaction eval gate failed: recall={:.3} (min {:.3}), continuation={:.3} (min {:.3}), prefix_stable={}",
            report.compacted_probe_recall,
            report.thresholds.min_probe_recall,
            report.compacted_continuation_pass,
            report.thresholds.min_continuation_pass,
            report.all_prefix_stable
        );
    }

    println!("{} Compaction eval gate passed.", "PASS".green().bold());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_committed_fixture() -> (PathBuf, CompactionEvalFixture) {
        let path = resolve_fixture_path(Path::new(DEFAULT_COMPACTION_FIXTURE));
        let raw = std::fs::read_to_string(&path).expect("committed fixture readable");
        let fixture: CompactionEvalFixture =
            serde_json::from_str(&raw).expect("committed fixture parses");
        (path, fixture)
    }

    #[test]
    fn compaction_eval_fixture_passes_committed_thresholds() {
        let report = evaluate_fixture_file(Path::new(DEFAULT_COMPACTION_FIXTURE))
            .expect("committed compaction eval fixture must pass thresholds");
        assert!(report.passed);
        assert!(report.all_prefix_stable);
        assert_eq!(report.baseline_probe_recall, 1.0);
        assert_eq!(report.baseline_continuation_pass, 1.0);
        assert!(report.compacted_probe_recall >= report.thresholds.min_probe_recall);
        assert!(report.compacted_continuation_pass >= report.thresholds.min_continuation_pass);
    }

    #[test]
    fn compaction_eval_proves_two_passes_and_prefix_stability() {
        let (path, fixture) = load_committed_fixture();
        let report = evaluate_fixture(&fixture, &path).expect("evaluate");
        assert_eq!(report.cases.len(), 3);
        for case in &report.cases {
            assert!(
                case.compaction_passes >= 2,
                "transcript '{}' expected >=2 real compaction passes, got {}",
                case.id,
                case.compaction_passes
            );
            assert!(
                case.dropped_turns_total > 0,
                "transcript '{}' must drop older turns during compaction",
                case.id
            );
            assert!(case.prefix_stable, "prefix stability required");
            assert!(
                case.compacted_tokens < case.baseline_tokens,
                "compacted tokens ({}) must shrink vs baseline ({})",
                case.compacted_tokens,
                case.baseline_tokens
            );
        }
    }

    #[test]
    fn compaction_eval_fails_when_threshold_unmet() {
        let (path, mut fixture) = load_committed_fixture();
        // Inject an impossible probe substring that does not exist anywhere in compacted turns.
        fixture.transcripts[0].probes[0]
            .expected_substrings
            .push("NONEXISTENT_IMPOSSIBLE_FACT_9999".to_string());
        fixture.thresholds.min_probe_recall = 0.99;

        let report = evaluate_fixture(&fixture, &path).expect("evaluation completes");
        assert!(
            !report.passed,
            "unmet recall threshold must mark compaction eval gate failed"
        );
    }
}
