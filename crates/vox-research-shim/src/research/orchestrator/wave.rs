//! Multi-wave iterative deep research execution.
//!
//! Coordinates progressive research waves:
//! - Wave 1: Reconnaissance (broad coverage, initial claim extraction)
//! - Wave 2: Contradiction isolation & targeted deep-dives
//! - Wave 3: Adversarial validation & sandboxed empirical execution
//!
//! Enforces mathematical multi-factor stability stopping criteria:
//! S = 0.50 * (N_supported / N_total) + 0.30 * mean_resample_stability + 0.20 * ((N_total - N_unverified) / N_total) - 0.30 * min(1.0, N_unresolved / N_total)
//!
//! Early termination rule:
//! S >= 0.85 AND N_unresolved == 0 AND (N_supported / N_total) >= 0.70 AND (N_unverified / N_total) <= 0.15.

use serde::{Deserialize, Serialize};

use crate::research::domain::codegen::verify_rust_code_in_sandbox;
use crate::research::types::{
    ClaimVerdict, EvidenceSpan, ResearchHit, SpanType, Verdict, WaveMetrics,
};

/// Absolute ceiling on research waves, whatever the caller asks for.
pub const HARD_MAX_WAVES: usize = 5;

/// A wave (after the first) whose share of newly seen sources falls below this stops the run.
pub const MIN_NOVELTY_GAIN: f64 = 0.10;

/// Inputs for [`compute_wave_metrics`]; everything is data the pipeline already holds.
pub struct WaveObservation<'a> {
    pub wave_index: usize,
    pub queries_executed: usize,
    /// Source URLs known before this wave started.
    pub prior_urls: &'a std::collections::HashSet<String>,
    /// All hits retrieved so far, including this wave's.
    pub hits: &'a [ResearchHit],
    pub verdicts: &'a [ClaimVerdict],
    pub contradictions_resolved: usize,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub wall_clock_ms: u64,
    pub convergence_score: f64,
}

fn ratio(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        num as f64 / den as f64
    }
}

/// Computes one wave's [`WaveMetrics`] from the pipeline's current state.
pub fn compute_wave_metrics(o: &WaveObservation<'_>) -> WaveMetrics {
    let urls: std::collections::HashSet<&str> = o.hits.iter().map(|h| h.url.as_str()).collect();
    let new_sources = urls.iter().filter(|u| !o.prior_urls.contains(**u)).count();
    let primary = o.hits.iter().filter(|h| h.trust_score >= 1.0).count();
    let supported = o
        .verdicts
        .iter()
        .filter(|v| v.verdict == Verdict::Supported)
        .count();
    let covered = o.verdicts.iter().filter(|v| v.supporting_count > 0).count();
    WaveMetrics {
        wave_index: o.wave_index,
        queries_executed: o.queries_executed,
        unique_sources: urls.len(),
        primary_source_ratio: ratio(primary, o.hits.len()),
        verified_citation_rate: ratio(supported, o.verdicts.len()),
        claim_evidence_coverage: ratio(covered, o.verdicts.len()),
        novelty_gain_delta: ratio(new_sources, urls.len()),
        contradictions_resolved: o.contradictions_resolved,
        tokens_in: o.tokens_in,
        tokens_out: o.tokens_out,
        wall_clock_ms: o.wall_clock_ms,
        convergence_score: o.convergence_score,
    }
}

/// Accumulates [`WaveMetrics`] across a run, deriving per-wave token and time deltas.
pub struct WaveTracker {
    pub metrics: Vec<WaveMetrics>,
    seen_urls: std::collections::HashSet<String>,
    tokens_mark: (u64, u64),
    wave_started: std::time::Instant,
}

impl WaveTracker {
    /// `run_start` is when wave 1 began, so wave 1 absorbs planning and retrieval cost.
    pub fn new(run_start: std::time::Instant) -> Self {
        Self {
            metrics: Vec::new(),
            seen_urls: Default::default(),
            tokens_mark: (0, 0),
            wave_started: run_start,
        }
    }

    /// Closes the wave that just finished, stores its metrics, and returns them.
    pub fn record(
        &mut self,
        wave_index: usize,
        queries_executed: usize,
        hits: &[ResearchHit],
        verdicts: &[ClaimVerdict],
        contradictions_resolved: usize,
        convergence_score: f64,
    ) -> WaveMetrics {
        let usage = crate::research::metering::snapshot();
        let m = compute_wave_metrics(&WaveObservation {
            wave_index,
            queries_executed,
            prior_urls: &self.seen_urls,
            hits,
            verdicts,
            contradictions_resolved,
            tokens_in: usage.prompt_tokens.saturating_sub(self.tokens_mark.0),
            tokens_out: usage.completion_tokens.saturating_sub(self.tokens_mark.1),
            wall_clock_ms: self.wave_started.elapsed().as_millis() as u64,
            convergence_score,
        });
        self.seen_urls.extend(hits.iter().map(|h| h.url.clone()));
        self.tokens_mark = (usage.prompt_tokens, usage.completion_tokens);
        self.wave_started = std::time::Instant::now();
        self.metrics.push(m.clone());
        m
    }
}

/// Diminishing-returns stop: a follow-up wave that surfaced almost nothing new ends the run.
pub fn diminishing_returns(m: &WaveMetrics) -> bool {
    m.wave_index >= 2 && m.novelty_gain_delta < MIN_NOVELTY_GAIN
}

/// Classification of source or claim conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContradictionCategory {
    DirectFactualOpposition,
    NumericDiscrepancy,
    TemporalVersionMismatch,
    ScopeOrPlatformDifference,
}

/// Resolution status of a detected contradiction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContradictionStatus {
    Unresolved,
    ResolvedByAuthority {
        winning_claim_id: u64,
        authoritative_url: String,
        rationale: String,
    },
    ResolvedByEmpiricalSandbox {
        winning_claim_id: u64,
        compiler_stdout: String,
    },
    DismissedAsContextDifference {
        explanation: String,
    },
    IrreconcilableDispute,
}

/// A structured record of contradictory findings across sources or claims.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContradictionRecord {
    pub contradiction_id: u64,
    pub claim_id_a: u64,
    pub claim_text_a: String,
    pub source_url_a: String,
    pub claim_id_b: u64,
    pub claim_text_b: String,
    pub source_url_b: String,
    pub category: ContradictionCategory,
    pub severity: f64,
    pub status: ContradictionStatus,
    pub disambiguation_query: Option<String>,
}

/// Reason for research wave execution termination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminationReason {
    StabilityThresholdMet,
    MaxWavesReached,
    BudgetExhausted,
    StagnantContradiction,
    /// The last wave found too few new sources (see [`MIN_NOVELTY_GAIN`]).
    DiminishingReturns,
}

/// State and tracker for multi-wave deep research.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveExecutionPlan {
    pub session_id: String,
    pub max_waves: usize,
    pub current_wave: usize,
    pub stability_threshold: f64,
    pub unresolved_contradictions: Vec<ContradictionRecord>,
    pub resolved_verdicts: Vec<ClaimVerdict>,
    pub max_sandbox_runs: usize,
    pub sandbox_runs_performed: usize,
    pub termination_reason: Option<TerminationReason>,
}

impl WaveExecutionPlan {
    pub fn new(session_id: impl Into<String>, max_waves: usize) -> Self {
        Self {
            session_id: session_id.into(),
            max_waves: max_waves.clamp(1, HARD_MAX_WAVES),
            current_wave: 1,
            stability_threshold: 0.85,
            unresolved_contradictions: Vec::new(),
            resolved_verdicts: Vec::new(),
            max_sandbox_runs: 5,
            sandbox_runs_performed: 0,
            termination_reason: None,
        }
    }

    /// Computes multi-factor stability metric:
    /// S = 0.50 * (N_supported / N_total) + 0.30 * mean_resample_stability + 0.20 * (1.0 - N_unverified / N_total) - 0.30 * (N_unresolved / N_total)
    pub fn compute_stability(&self) -> f64 {
        let total = self.resolved_verdicts.len();
        if total == 0 {
            return 0.0;
        }

        let supported_count = self
            .resolved_verdicts
            .iter()
            .filter(|v| v.verdict == Verdict::Supported)
            .count();
        let unverified_count = self
            .resolved_verdicts
            .iter()
            .filter(|v| v.verdict == Verdict::Unverified)
            .count();

        let supported_ratio = supported_count as f64 / total as f64;
        let verified_ratio = (total - unverified_count) as f64 / total as f64;

        let mean_resample_stability = self
            .resolved_verdicts
            .iter()
            .map(|v| v.resample_stability)
            .sum::<f64>()
            / total as f64;

        let unresolved_count = self
            .unresolved_contradictions
            .iter()
            .filter(|c| matches!(c.status, ContradictionStatus::Unresolved))
            .count();
        let contradiction_penalty = (unresolved_count as f64 / total as f64).min(1.0);

        let raw_s = 0.50 * supported_ratio + 0.30 * mean_resample_stability + 0.20 * verified_ratio
            - 0.30 * contradiction_penalty;

        raw_s.clamp(0.0, 1.0)
    }

    /// Evaluates early exit condition:
    /// S >= S_threshold AND N_unresolved == 0 AND (N_supported / N_total) >= 0.70 AND (N_unverified / N_total) <= 0.15.
    pub fn should_early_terminate(&self) -> bool {
        let total = self.resolved_verdicts.len();
        if total == 0 {
            return false;
        }

        let supported_count = self
            .resolved_verdicts
            .iter()
            .filter(|v| v.verdict == Verdict::Supported)
            .count();
        let unverified_count = self
            .resolved_verdicts
            .iter()
            .filter(|v| v.verdict == Verdict::Unverified)
            .count();

        let supported_ratio = supported_count as f64 / total as f64;
        let unverified_ratio = unverified_count as f64 / total as f64;

        let unresolved_count = self
            .unresolved_contradictions
            .iter()
            .filter(|c| matches!(c.status, ContradictionStatus::Unresolved))
            .count();

        self.compute_stability() >= self.stability_threshold
            && unresolved_count == 0
            && supported_ratio >= 0.70
            && unverified_ratio <= 0.15
    }

    /// Detects contradictions among a set of verdicts and extracts disambiguation queries for Wave 2.
    pub fn detect_contradictions(&mut self, verdicts: &[ClaimVerdict]) {
        self.resolved_verdicts = verdicts.to_vec();
        let mut new_records = Vec::new();

        const NEGATION_WORDS: &[&str] = &["not", "never", "cannot", "no", "without"];
        let parsed: Vec<_> = verdicts
            .iter()
            .map(|v| {
                let normalized = v.claim.text.replace(['\u{2019}', '\u{2018}'], "'");
                let has_neg = normalized.split_whitespace().any(|w| {
                    let cleaned = w
                        .trim_matches(|c: char| !c.is_alphabetic() && c != '\'')
                        .to_ascii_lowercase();
                    NEGATION_WORDS.contains(&cleaned.as_str())
                        || cleaned.ends_with("n't")
                        || cleaned.contains("n't")
                        || matches!(
                            cleaned.as_str(),
                            "cant"
                                | "wont"
                                | "dont"
                                | "doesnt"
                                | "didnt"
                                | "isnt"
                                | "arent"
                                | "wasnt"
                                | "werent"
                                | "havent"
                                | "hasnt"
                        )
                });
                let words: std::collections::HashSet<String> = normalized
                    .split_whitespace()
                    .map(|w| {
                        w.trim_matches(|c: char| !c.is_alphabetic())
                            .to_ascii_lowercase()
                    })
                    .filter(|w| w.len() > 3)
                    .collect();
                let non_neg_words: std::collections::HashSet<String> = words
                    .iter()
                    .filter(|w| !NEGATION_WORDS.contains(&w.as_str()) && !w.ends_with("n't"))
                    .cloned()
                    .collect();
                (has_neg, words, non_neg_words)
            })
            .collect();

        for i in 0..verdicts.len() {
            for j in (i + 1)..verdicts.len() {
                let v_a = &verdicts[i];
                let v_b = &verdicts[j];
                let (has_neg_a, words_a, non_neg_a) = &parsed[i];
                let (has_neg_b, words_b, non_neg_b) = &parsed[j];

                let common = words_a.intersection(words_b).count();
                if common >= 2 {
                    let is_opposite = (v_a.verdict == Verdict::Supported
                        && v_b.verdict == Verdict::Contradicted)
                        || (v_a.verdict == Verdict::Contradicted
                            && v_b.verdict == Verdict::Supported);

                    let is_numeric_mismatch = v_a.claim.is_numeric
                        && v_b.claim.is_numeric
                        && v_a.claim.text != v_b.claim.text;

                    let min_non_neg = non_neg_a.len().min(non_neg_b.len());
                    let is_semantic_negation = if v_a.verdict == Verdict::Supported
                        && v_b.verdict == Verdict::Supported
                        && *has_neg_a != *has_neg_b
                        && min_non_neg >= 2
                    {
                        let non_neg_common = non_neg_a.intersection(non_neg_b).count();
                        (non_neg_common as f64 / min_non_neg as f64) >= 0.70
                    } else {
                        false
                    };

                    if is_opposite || is_numeric_mismatch || is_semantic_negation {
                        let category = if is_numeric_mismatch {
                            ContradictionCategory::NumericDiscrepancy
                        } else if v_a.claim.is_recent || v_b.claim.is_recent {
                            ContradictionCategory::TemporalVersionMismatch
                        } else {
                            ContradictionCategory::DirectFactualOpposition
                        };

                        let id = v_a.claim.claim_id.rotate_left(32) ^ v_b.claim.claim_id;
                        let disambiguation_query = Some(compact_disambiguation_query(
                            &v_a.claim.text,
                            Some(&v_b.claim.text),
                        ));

                        new_records.push(ContradictionRecord {
                            contradiction_id: id,
                            claim_id_a: v_a.claim.claim_id,
                            claim_text_a: v_a.claim.text.clone(),
                            source_url_a: v_a
                                .evidence_spans
                                .first()
                                .map(|s| format!("source-{}", s.source_id))
                                .unwrap_or_default(),
                            claim_id_b: v_b.claim.claim_id,
                            claim_text_b: v_b.claim.text.clone(),
                            source_url_b: v_b
                                .evidence_spans
                                .first()
                                .map(|s| format!("source-{}", s.source_id))
                                .unwrap_or_default(),
                            category,
                            severity: 0.85,
                            status: ContradictionStatus::Unresolved,
                            disambiguation_query,
                        });
                    }
                }
            }
        }

        let existing_statuses: std::collections::HashMap<u64, ContradictionStatus> = self
            .unresolved_contradictions
            .iter()
            .map(|c| (c.contradiction_id, c.status.clone()))
            .collect();

        let mut preserved_records = Vec::new();
        for mut record in new_records {
            if let Some(prev_status) = existing_statuses.get(&record.contradiction_id)
                && !matches!(prev_status, ContradictionStatus::Unresolved)
            {
                record.status = prev_status.clone();
            }
            preserved_records.push(record);
        }

        self.unresolved_contradictions = preserved_records;
    }

    /// Returns subqueries needed for Wave 2 disambiguation and unresolved-claim gap filling.
    pub fn generate_disambiguation_subqueries(&self) -> Vec<String> {
        let mut queries: Vec<String> = self
            .unresolved_contradictions
            .iter()
            .filter(|c| matches!(c.status, ContradictionStatus::Unresolved))
            .filter_map(|c| c.disambiguation_query.clone())
            .take(3)
            .collect();

        if queries.len() < 3 && !self.should_early_terminate() {
            for verdict in &self.resolved_verdicts {
                if queries.len() >= 3 {
                    break;
                }
                if matches!(verdict.verdict, Verdict::Supported) {
                    continue;
                }
                let q = compact_disambiguation_query(&verdict.claim.text, None);
                if !q.is_empty() && !queries.contains(&q) {
                    queries.push(q);
                }
            }
        }
        queries
    }

    /// Compiler Sandbox Overrule Hierarchy for CodeGen research.
    ///
    /// If `rustc` fails, it unconditionally overrules any LLM verdict:
    /// - Marks claim as `Verdict::Contradicted`
    /// - Locks confidence to `1.00`
    /// - Injects compiler stderr into evidence spans
    pub fn apply_sandbox_verdict_overrule(
        &mut self,
        claim_id: u64,
        passed: bool,
        stderr: &str,
        stdout: &str,
    ) {
        self.sandbox_runs_performed += 1;

        if let Some(verdict) = self
            .resolved_verdicts
            .iter_mut()
            .find(|v| v.claim.claim_id == claim_id)
        {
            if !passed {
                verdict.verdict = Verdict::Contradicted;
                verdict.confidence = 1.0;
                verdict.contradicting_count += 1;
                verdict.evidence_spans.push(EvidenceSpan {
                    source_id: 999999, // Canonical synthetic sandbox source
                    span_start: 0,
                    span_end: stderr.len(),
                    text: format!("Compiler execution failed (empirical overrule): {stderr}"),
                    span_type: SpanType::Contradicting,
                });
            } else {
                verdict.verdict = Verdict::Supported;
                verdict.confidence = 1.0;
                verdict.supporting_count += 1;
            }
        }

        // Update corresponding contradiction status if present
        for c in &mut self.unresolved_contradictions {
            if c.claim_id_a == claim_id || c.claim_id_b == claim_id {
                let winning_id = if passed {
                    claim_id
                } else if c.claim_id_a == claim_id {
                    c.claim_id_b
                } else {
                    c.claim_id_a
                };
                let rationale = if passed {
                    format!("Empirical compilation succeeded: {stdout}")
                } else {
                    format!("Claim {claim_id} failed compilation: {stderr}")
                };
                c.status = ContradictionStatus::ResolvedByEmpiricalSandbox {
                    winning_claim_id: winning_id,
                    compiler_stdout: rationale,
                };
            }
        }
    }

    /// Applies the outcome of a code self-correction attempt to claim verdicts and matching contradictions.
    pub fn apply_sandbox_self_correction(
        &mut self,
        claim_id: u64,
        correction: &crate::research::domain::codegen::CodeSelfCorrectionResult,
    ) {
        self.sandbox_runs_performed += 1;

        if let Some(verdict) = self
            .resolved_verdicts
            .iter_mut()
            .find(|v| v.claim.claim_id == claim_id)
        {
            if correction.final_passed {
                verdict.verdict = Verdict::Supported;
                verdict.confidence = 1.0;
                verdict.supporting_count += 1;
                let note = if correction.iterations > 0 {
                    format!(
                        "Self-corrected via compiler sandbox (iteration {}): {}\nRepaired Code:\n{}\nOriginal Error: {}",
                        correction.iterations,
                        correction
                            .repair_explanation
                            .as_deref()
                            .unwrap_or("syntax/type auto-fix"),
                        correction.corrected_code.as_deref().unwrap_or_default(),
                        correction.initial_error.as_deref().unwrap_or_default(),
                    )
                } else {
                    format!(
                        "Empirically verified via compiler sandbox:\n{}",
                        correction.corrected_code.as_deref().unwrap_or_default()
                    )
                };
                verdict.evidence_spans.push(EvidenceSpan {
                    source_id: 999999,
                    span_start: 0,
                    span_end: note.len(),
                    text: note,
                    span_type: SpanType::Supporting,
                });
            } else {
                let err_msg = correction
                    .final_error
                    .as_deref()
                    .or(correction.initial_error.as_deref())
                    .unwrap_or("Compiler execution failed");
                let is_harness_artifact = err_msg.contains("E0432")
                    || err_msg.contains("E0433")
                    || err_msg.contains("cannot find function `main`");
                if is_harness_artifact {
                    verdict.verdict = Verdict::Unverified;
                    verdict.confidence = 0.50;
                } else {
                    verdict.verdict = Verdict::Contradicted;
                    verdict.confidence = 1.0;
                    verdict.contradicting_count += 1;
                    verdict.evidence_spans.push(EvidenceSpan {
                        source_id: 999999,
                        span_start: 0,
                        span_end: err_msg.len(),
                        text: format!("Compiler execution failed (empirical overrule): {err_msg}"),
                        span_type: SpanType::Contradicting,
                    });
                }
            }
        }

        // Update contradictions matching this claim_id so early exit does not deadlock.
        // If it was a harness artifact (e.g. missing external dependency in sandbox),
        // we DO NOT declare the opposing claim as an empirical winner!
        let is_harness_artifact = if !correction.final_passed {
            let err_msg = correction
                .final_error
                .as_deref()
                .or(correction.initial_error.as_deref())
                .unwrap_or("");
            err_msg.contains("E0432")
                || err_msg.contains("E0433")
                || err_msg.contains("cannot find function `main`")
        } else {
            false
        };

        if !is_harness_artifact {
            for c in &mut self.unresolved_contradictions {
                if c.claim_id_a == claim_id || c.claim_id_b == claim_id {
                    let winning_id = if correction.final_passed {
                        claim_id
                    } else if c.claim_id_a == claim_id {
                        c.claim_id_b
                    } else {
                        c.claim_id_a
                    };
                    let rationale = if correction.final_passed {
                        format!(
                            "Empirical compilation succeeded: {}",
                            correction.corrected_code.as_deref().unwrap_or_default()
                        )
                    } else {
                        format!(
                            "Compilation failed: {}",
                            correction.final_error.as_deref().unwrap_or("error")
                        )
                    };
                    c.status = ContradictionStatus::ResolvedByEmpiricalSandbox {
                        winning_claim_id: winning_id,
                        compiler_stdout: rationale,
                    };
                }
            }
        }
    }

    /// Executes sandboxed compilation for a CodeGen claim if budget allows.
    pub async fn verify_claim_in_sandbox(
        &mut self,
        claim_id: u64,
        code_snippet: &str,
        dependencies: &[&str],
    ) -> anyhow::Result<bool> {
        if self.sandbox_runs_performed >= self.max_sandbox_runs {
            return Ok(false);
        }

        let res = verify_rust_code_in_sandbox(code_snippet, dependencies).await?;
        self.apply_sandbox_verdict_overrule(claim_id, res.passed, &res.stderr, &res.stdout);
        Ok(res.passed)
    }
}

fn compact_disambiguation_query(claim_a: &str, claim_b: Option<&str>) -> String {
    const STOP: &[&str] = &[
        "the", "and", "for", "that", "with", "this", "from", "are", "was", "were", "has", "have",
        "had", "into", "over", "under", "when", "where", "which", "while", "than", "then", "also",
        "such", "only", "both", "each", "more", "most", "some", "very", "can", "will", "may",
        "does", "not", "never", "cannot",
    ];
    let mut terms: Vec<String> = Vec::new();
    let max_a = if claim_b.is_some() { 6 } else { 11 };
    for raw in claim_a.split_whitespace() {
        let clean = raw
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.')
            .to_string();
        let lower = clean.to_ascii_lowercase();
        if clean.len() >= 3 && !STOP.contains(&lower.as_str()) && !terms.contains(&clean) {
            terms.push(clean);
            if terms.len() >= max_a {
                break;
            }
        }
    }
    if let Some(other) = claim_b {
        for raw in other.split_whitespace() {
            let clean = raw
                .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.')
                .to_string();
            let lower = clean.to_ascii_lowercase();
            if clean.len() >= 3 && !STOP.contains(&lower.as_str()) && !terms.contains(&clean) {
                terms.push(clean);
                if terms.len() >= 11 {
                    break;
                }
            }
        }
    }
    if terms.is_empty() {
        return String::new();
    }
    terms.push("empirical".to_string());
    terms.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::claims::Claim;

    #[test]
    fn test_generate_disambiguation_subqueries_covers_unverified_claims() {
        let mut plan = WaveExecutionPlan::new("wave-gap-test", 2);
        plan.resolved_verdicts = vec![ClaimVerdict {
            claim: Claim {
                claim_id: 1,
                text: "Argyrodite Li6PS5Cl exhibits critical current density above 2.0 mA/cm2 under stack pressure".into(),
                is_numeric: true,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.9,
            },
            verdict: Verdict::Unverified,
            confidence: 0.0,
            supporting_count: 0,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 1.0,
        }];
        let qs = plan.generate_disambiguation_subqueries();
        assert_eq!(qs.len(), 1);
        assert!(qs[0].contains("Li6PS5Cl"));
        assert!(qs[0].split_whitespace().count() <= 13);
    }

    #[test]
    fn test_multi_factor_stability_and_early_exit() {
        let mut plan = WaveExecutionPlan::new("test-session-1", 3);

        // Initially no verdicts -> stability 0.0, no early exit
        assert_eq!(plan.compute_stability(), 0.0);
        assert!(!plan.should_early_terminate());

        // Add 5 supported verdicts with high resample stability (1.0) and 0 contradictions
        plan.resolved_verdicts = (1..=5)
            .map(|id| ClaimVerdict {
                claim: Claim {
                    claim_id: id,
                    text: format!("Claim {id} is valid."),
                    is_numeric: false,
                    is_recent: false,
                    is_named_event: false,
                    salience_score: 0.5,
                },
                verdict: Verdict::Supported,
                confidence: 0.95,
                supporting_count: 3,
                contradicting_count: 0,
                evidence_spans: vec![],
                resample_stability: 1.0,
            })
            .collect();

        // S = 0.50*(5/5) + 0.30*(1.0) + 0.20*(5/5) - 0.30*(0) = 0.50 + 0.30 + 0.20 = 1.0
        let s = plan.compute_stability();
        assert!((s - 1.0).abs() < 1e-6, "Stability should be 1.0, got {s}");
        assert!(
            plan.should_early_terminate(),
            "Early exit condition must be met"
        );

        // Introduce an unresolved contradiction
        plan.unresolved_contradictions.push(ContradictionRecord {
            contradiction_id: 100,
            claim_id_a: 1,
            claim_text_a: "Claim 1".into(),
            source_url_a: "url1".into(),
            claim_id_b: 2,
            claim_text_b: "Claim 2".into(),
            source_url_b: "url2".into(),
            category: ContradictionCategory::DirectFactualOpposition,
            severity: 0.9,
            status: ContradictionStatus::Unresolved,
            disambiguation_query: Some("Claim 1 vs Claim 2".into()),
        });

        // Unresolved contradiction must immediately block early exit!
        assert!(
            !plan.should_early_terminate(),
            "Unresolved contradictions must block early termination"
        );
    }

    #[test]
    fn test_compiler_sandbox_overrule_hierarchy() {
        let mut plan = WaveExecutionPlan::new("codegen-session-2", 3);
        let claim_id = 77;

        plan.resolved_verdicts.push(ClaimVerdict {
            claim: Claim {
                claim_id,
                text: "fn parse(s: &str) -> i32 is valid".into(),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: Verdict::Supported, // LLM hallucinated that broken code is supported
            confidence: 0.88,
            supporting_count: 1,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 0.9,
        });

        // Compiler fails on this code snippet
        plan.apply_sandbox_verdict_overrule(claim_id, false, "error[E0308]: mismatched types", "");

        let v = plan.resolved_verdicts.first().unwrap();
        assert_eq!(
            v.verdict,
            Verdict::Contradicted,
            "Compiler error must overrule LLM and mark Contradicted"
        );
        assert_eq!(
            v.confidence, 1.0,
            "Compiler overrule confidence must be locked to 1.0"
        );
        assert!(
            v.evidence_spans
                .iter()
                .any(|s| s.text.contains("mismatched types")),
            "Compiler stderr must be recorded in evidence spans"
        );
    }

    #[test]
    fn test_detect_contradictions_semantic_negation_on_supported_claims() {
        let mut plan = WaveExecutionPlan::new("test-negation", 2);
        let verdicts = vec![
            ClaimVerdict {
                claim: Claim {
                    claim_id: 101,
                    text: "PostgreSQL supports parallel query execution".into(),
                    is_numeric: false,
                    is_recent: false,
                    is_named_event: false,
                    salience_score: 0.5,
                },
                verdict: Verdict::Supported,
                confidence: 0.90,
                supporting_count: 2,
                contradicting_count: 0,
                evidence_spans: vec![],
                resample_stability: 1.0,
            },
            ClaimVerdict {
                claim: Claim {
                    claim_id: 102,
                    text: "PostgreSQL cannot support parallel query execution".into(),
                    is_numeric: false,
                    is_recent: false,
                    is_named_event: false,
                    salience_score: 0.5,
                },
                verdict: Verdict::Supported,
                confidence: 0.85,
                supporting_count: 2,
                contradicting_count: 0,
                evidence_spans: vec![],
                resample_stability: 1.0,
            },
        ];

        plan.detect_contradictions(&verdicts);
        assert_eq!(
            plan.unresolved_contradictions.len(),
            1,
            "Semantic negation between supported claims must produce an unresolved contradiction"
        );
        let c = &plan.unresolved_contradictions[0];
        assert_eq!(c.claim_id_a, 101);
        assert_eq!(c.claim_id_b, 102);
        assert_eq!(c.category, ContradictionCategory::DirectFactualOpposition);
    }

    fn hit(url: &str, trust: f64) -> ResearchHit {
        ResearchHit {
            url: url.into(),
            title: String::new(),
            snippet: String::new(),
            score: 0.5,
            http_status: 200,
            trust_score: trust,
            raw_content: String::new(),
        }
    }

    fn verdict(id: u64, v: Verdict, supporting: usize) -> ClaimVerdict {
        ClaimVerdict {
            claim: Claim {
                claim_id: id,
                text: format!("claim {id}"),
                is_numeric: false,
                is_recent: false,
                is_named_event: false,
                salience_score: 0.5,
            },
            verdict: v,
            confidence: 0.8,
            supporting_count: supporting,
            contradicting_count: 0,
            evidence_spans: vec![],
            resample_stability: 1.0,
        }
    }

    #[test]
    fn wave_metrics_are_computed_from_pipeline_state() {
        let prior: std::collections::HashSet<String> = ["https://a.org/1".to_string()].into();
        let hits = vec![
            hit("https://a.org/1", 1.0),
            hit("https://b.org/2", 0.4),
            hit("https://c.org/3", 1.2),
            hit("https://c.org/3", 1.2), // duplicate URL counts once as a source
        ];
        let verdicts = vec![
            verdict(1, Verdict::Supported, 2),
            verdict(2, Verdict::Supported, 1),
            verdict(3, Verdict::Contradicted, 0),
            verdict(4, Verdict::Unverified, 0),
        ];
        let m = compute_wave_metrics(&WaveObservation {
            wave_index: 2,
            queries_executed: 3,
            prior_urls: &prior,
            hits: &hits,
            verdicts: &verdicts,
            contradictions_resolved: 1,
            tokens_in: 900,
            tokens_out: 120,
            wall_clock_ms: 4200,
            convergence_score: 0.61,
        });
        assert_eq!(m.wave_index, 2);
        assert_eq!(m.queries_executed, 3);
        assert_eq!(m.unique_sources, 3);
        assert!((m.primary_source_ratio - 0.75).abs() < 1e-9); // 3 of 4 hits trusted
        assert!((m.verified_citation_rate - 0.5).abs() < 1e-9);
        assert!((m.claim_evidence_coverage - 0.5).abs() < 1e-9);
        assert!((m.novelty_gain_delta - 2.0 / 3.0).abs() < 1e-9); // b and c are new
        assert_eq!(m.contradictions_resolved, 1);
        assert_eq!(
            (m.tokens_in, m.tokens_out, m.wall_clock_ms),
            (900, 120, 4200)
        );
        assert_eq!(m.convergence_score, 0.61);
    }

    #[test]
    fn wave_metrics_handle_empty_inputs_without_nan() {
        let prior = std::collections::HashSet::new();
        let m = compute_wave_metrics(&WaveObservation {
            wave_index: 1,
            queries_executed: 0,
            prior_urls: &prior,
            hits: &[],
            verdicts: &[],
            contradictions_resolved: 0,
            tokens_in: 0,
            tokens_out: 0,
            wall_clock_ms: 0,
            convergence_score: 0.0,
        });
        assert_eq!(m.primary_source_ratio, 0.0);
        assert_eq!(m.novelty_gain_delta, 0.0);
        assert_eq!(m.verified_citation_rate, 0.0);
    }

    #[test]
    fn diminishing_returns_stops_follow_up_waves_only() {
        let low = WaveMetrics {
            wave_index: 3,
            novelty_gain_delta: MIN_NOVELTY_GAIN - 0.01,
            ..Default::default()
        };
        let ok = WaveMetrics {
            wave_index: 3,
            novelty_gain_delta: MIN_NOVELTY_GAIN,
            ..Default::default()
        };
        // Wave 1 is always "all new" or empty; it must never trip the stop.
        let first = WaveMetrics {
            wave_index: 1,
            novelty_gain_delta: 0.0,
            ..Default::default()
        };
        assert!(diminishing_returns(&low));
        assert!(!diminishing_returns(&ok));
        assert!(!diminishing_returns(&first));
    }

    #[test]
    fn max_waves_is_hard_capped() {
        assert_eq!(WaveExecutionPlan::new("s", 99).max_waves, HARD_MAX_WAVES);
        assert_eq!(WaveExecutionPlan::new("s", 0).max_waves, 1);
    }
}
