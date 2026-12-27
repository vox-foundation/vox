//! Grounded claim verification, advisory corpus verification runner, and bot promotion gate.

use anyhow::Result;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::bot_ledger::BotMetricsLedger;
use super::evidence_spans::{
    cli_command_contract_span, contract_line_citation, extract_frontmatter_code_anchors, file_head,
    inherit_relevant_doc_anchors, inline_code_tokens, resolve_rust_symbol_span, symbol_ast_span,
};
use crate::claims::extractor::extract_mentions;
use crate::claims::golden_mine;
use crate::claims::hasher;
use crate::claims::llm_verifier::{
    ClaimEntailmentJudge, ClaimVerdictKind, DocClaimCandidate, DocClaimVerdict, DocVerifyBudget,
    EvidenceSpan, JudgeFailureKind, LlmVerifyCache, enforce_citation_requirement,
    extract_claim_candidates_with_doc_anchors, is_doc_self_citation, is_prohibited_evidence_path,
};
use crate::claims::resolver::GroundTruthRegistry;
use crate::claims::types::{MentionKind, MentionRole, ResolutionStatus};

/// Deterministic, offline claim verification grounded in repository ground truth
/// (`LLM-HEAL-01`). Evidence always points into code or contracts, never into the document
/// being checked.
///
/// - A prescriptive mention of a retired symbol is `Drifted`, cited to the retired-symbols
///   contract line that retires it.
/// - Mentions that all resolve to real files/crates are `Uncertain`: the anchors exist, but
///   whether the prose is *entailed* by the code needs an NLI judge, which this offline path
///   does not run, so it never claims `Verified`.
/// - Anything missing or ambiguous is `Uncertain` and left to the reality audit.
pub fn verify_claim_grounded(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    claim: &DocClaimCandidate,
) -> DocClaimVerdict {
    verify_claim_grounded_with(repo_root, registry, claim, None)
}

/// [`verify_claim_grounded`] with an optional entailment judge. The judge only runs when every
/// anchor resolved and there is real evidence; its `Verified`/`Drifted` verdicts still pass
/// through [`enforce_citation_requirement`], so they cannot stand without a non-self citation.
pub fn verify_claim_grounded_with(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    claim: &DocClaimCandidate,
    judge: Option<&dyn ClaimEntailmentJudge>,
) -> DocClaimVerdict {
    let mentions: Vec<_> = extract_mentions(Path::new(&claim.doc_path), &claim.claim_text)
        .into_iter()
        .map(|m| registry.resolve_mention(&m))
        .collect();

    let mut spans: Vec<EvidenceSpan> = Vec::new();
    let mut evidence: Vec<String> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    for rm in &mentions {
        match rm.status {
            ResolutionStatus::Retired if rm.extracted.role == MentionRole::Prescribes => {
                if let Some(c) = contract_line_citation(
                    repo_root,
                    "contracts/documentation/retired-symbols.v1.yaml",
                    &rm.extracted.normalized_target,
                )
                .or_else(|| {
                    contract_line_citation(
                        repo_root,
                        "crates/vox-doc-pipeline/src/claims/resolver.rs",
                        &format!("\"{}\"", rm.extracted.normalized_target),
                    )
                }) {
                    return enforce_citation_requirement(DocClaimVerdict {
                        doc_path: claim.doc_path.clone(),
                        line: claim.line,
                        verdict: ClaimVerdictKind::Drifted,
                        evidence_citations: vec![c],
                        rationale: format!(
                            "`{}` is retired{}",
                            rm.extracted.normalized_target,
                            rm.replacement
                                .as_ref()
                                .map(|r| format!("; use `{r}`"))
                                .unwrap_or_default()
                        ),
                        estimated_tokens: 0,
                    });
                }
                unresolved.push(rm.extracted.raw_text.clone());
            }
            ResolutionStatus::Resolved => {
                let mut resolved_spans: Vec<EvidenceSpan> = match rm.extracted.kind {
                    MentionKind::FilePath => {
                        let target = &rm.extracted.normalized_target;
                        if let Some((f, sym)) = target.split_once('#') {
                            let cached = registry.resolve_symbol_evidence_spans(target);
                            if !cached.is_empty() {
                                cached
                            } else {
                                symbol_ast_span(repo_root, f.trim(), sym.trim())
                                    .or_else(|| file_head(repo_root, f.trim()))
                                    .into_iter()
                                    .collect()
                            }
                        } else {
                            file_head(repo_root, target).into_iter().collect()
                        }
                    }
                    MentionKind::CrateName => {
                        let overview =
                            registry.resolve_crate_overview_spans(&rm.extracted.normalized_target);
                        if !overview.is_empty() {
                            overview
                        } else {
                            file_head(
                                repo_root,
                                &format!("crates/{}/Cargo.toml", rm.extracted.normalized_target),
                            )
                            .into_iter()
                            .collect()
                        }
                    }
                    MentionKind::RustSymbol => {
                        let cached =
                            registry.resolve_symbol_evidence_spans(&rm.extracted.normalized_target);
                        if !cached.is_empty() {
                            cached
                        } else {
                            resolve_rust_symbol_span(repo_root, &rm.extracted.normalized_target)
                                .into_iter()
                                .collect()
                        }
                    }
                    MentionKind::CliCommand => registry
                        .resolve_cli_command_span(&rm.extracted.normalized_target)
                        .or_else(|| {
                            cli_command_contract_span(repo_root, &rm.extracted.normalized_target)
                        })
                        .into_iter()
                        .collect(),
                    MentionKind::EnvVar => registry
                        .resolve_env_var_span(&rm.extracted.normalized_target)
                        .or_else(|| {
                            contract_line_citation(
                                repo_root,
                                "contracts/config/env-vars.v1.yaml",
                                &rm.extracted.normalized_target,
                            )
                            .and_then(|cit| {
                                let (path, range) =
                                    cit.trim().trim_matches(&['[', ']'][..]).rsplit_once(":L")?;
                                let line_num: usize = range
                                    .split('-')
                                    .next()?
                                    .trim_start_matches('L')
                                    .parse()
                                    .ok()?;
                                let text = fs::read_to_string(repo_root.join(path)).ok()?;
                                let line_content =
                                    text.lines().nth(line_num.saturating_sub(1))?.to_string();
                                Some(EvidenceSpan {
                                    citation: cit,
                                    text: line_content,
                                })
                            })
                        })
                        .into_iter()
                        .collect(),
                    _ => registry
                        .resolve_mcp_tool_span(&rm.extracted.normalized_target)
                        .into_iter()
                        .collect(),
                };
                for s in resolved_spans.drain(..) {
                    let cit_path = s
                        .citation
                        .trim()
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .rsplit_once(":L")
                        .map(|(p, _)| p.trim())
                        .unwrap_or("");
                    // Reject doc-to-self and prohibited non-code/cross-doc/report/secret citations
                    if !is_doc_self_citation(&claim.doc_path, &s.citation)
                        && !is_prohibited_evidence_path(cit_path)
                    {
                        evidence.push(s.citation.clone());
                        spans.push(s);
                    }
                }
            }
            _ => unresolved.push(rm.extracted.raw_text.clone()),
        }
    }
    if spans.is_empty() && unresolved.is_empty() && !claim.symbol_anchors.is_empty() {
        for anc in &claim.symbol_anchors {
            let anc_spans: Vec<EvidenceSpan> = if let Some((f, sym)) = anc.split_once('#') {
                let cached = registry.resolve_symbol_evidence_spans(anc);
                if !cached.is_empty() {
                    cached
                } else {
                    symbol_ast_span(repo_root, f.trim(), sym.trim())
                        .or_else(|| file_head(repo_root, f.trim()))
                        .into_iter()
                        .collect()
                }
            } else if anc.contains("::") {
                let cached = registry.resolve_symbol_evidence_spans(anc);
                if !cached.is_empty() {
                    cached
                } else {
                    resolve_rust_symbol_span(repo_root, anc)
                        .into_iter()
                        .collect()
                }
            } else if anc.starts_with("vox ") || anc.starts_with("cargo run -p vox-cli") {
                registry
                    .resolve_cli_command_span(anc)
                    .or_else(|| cli_command_contract_span(repo_root, anc))
                    .into_iter()
                    .collect()
            } else if anc.starts_with("vox_") && !anc.contains('/') {
                registry.resolve_mcp_tool_span(anc).into_iter().collect()
            } else if anc.starts_with("VOX_") {
                registry.resolve_env_var_span(anc).into_iter().collect()
            } else if anc.starts_with("vox-") && !anc.contains('/') {
                registry.resolve_crate_overview_spans(anc)
            } else {
                file_head(repo_root, anc).into_iter().collect()
            };
            for s in anc_spans {
                let cit_path = s
                    .citation
                    .trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .rsplit_once(":L")
                    .map(|(p, _)| p.trim())
                    .unwrap_or("");
                if !is_doc_self_citation(&claim.doc_path, &s.citation)
                    && !is_prohibited_evidence_path(cit_path)
                {
                    evidence.push(s.citation.clone());
                    spans.push(s);
                }
            }
        }
    }
    evidence.sort();
    evidence.dedup();
    spans.sort_by(|a, b| a.citation.cmp(&b.citation));
    spans.dedup_by(|a, b| a.citation == b.citation);

    let mut judge_failure: Option<JudgeFailureKind> = None;
    if unresolved.is_empty()
        && !spans.is_empty()
        && let Some(j) = judge
    {
        match j.judge_detailed(claim, &spans) {
            Ok(out) => {
                return enforce_citation_requirement(DocClaimVerdict {
                    doc_path: claim.doc_path.clone(),
                    line: claim.line,
                    verdict: out.verdict,
                    evidence_citations: evidence,
                    rationale: out.rationale,
                    estimated_tokens: out.estimated_tokens,
                });
            }
            Err(kind) => {
                judge_failure = Some(kind);
            }
        }
    }

    let rationale = if !unresolved.is_empty() {
        format!("anchors not resolvable to evidence: {unresolved:?}; see reality audit")
    } else if evidence.is_empty() {
        "no file/crate anchors to ground; semantic entailment not evaluated".to_string()
    } else if let Some(kind) = judge_failure {
        format!(
            "anchors resolve to real files/crates; entailment judge gave no usable verdict ({kind:?})"
        )
    } else {
        "anchors resolve to real files/crates; semantic entailment not evaluated (no NLI judge)"
            .to_string()
    };
    DocClaimVerdict {
        doc_path: claim.doc_path.clone(),
        line: claim.line,
        verdict: ClaimVerdictKind::Uncertain,
        evidence_citations: evidence,
        rationale,
        estimated_tokens: 0,
    }
}

/// Run an advisory, budget-capped LLM/anchor claim verification pass over `docs/src/` (`OPENWIKI-VERIFY-01..03`).
pub fn run_advisory_claim_verification(
    repo_root: &Path,
    cache_path: &Path,
    budget: DocVerifyBudget,
    filter_paths: Option<&[PathBuf]>,
) -> Result<LlmVerifyCache> {
    run_advisory_claim_verification_with_judge(repo_root, cache_path, budget, filter_paths, None)
}

/// [`run_advisory_claim_verification`] with an optional entailment judge (`LLM-HEAL-01`).
pub fn run_advisory_claim_verification_with_judge(
    repo_root: &Path,
    cache_path: &Path,
    budget: DocVerifyBudget,
    filter_paths: Option<&[PathBuf]>,
    judge: Option<&dyn ClaimEntailmentJudge>,
) -> Result<LlmVerifyCache> {
    let cache_existed = cache_path.is_file();
    let mut cache = if let Ok(raw) = fs::read_to_string(cache_path) {
        serde_json::from_str::<LlmVerifyCache>(&raw).unwrap_or_default()
    } else {
        LlmVerifyCache::default()
    };
    let mut dirty = !cache_existed;
    if cache.purge_invalid_or_self_citing(repo_root) > 0 {
        dirty = true;
    }
    let start_tokens = cache.tokens_spent;
    let registry = GroundTruthRegistry::load(repo_root)?;
    let docs_dir = repo_root.join("docs/src");
    let mut md_paths = Vec::new();
    if let Some(paths) = filter_paths {
        for p in paths {
            let full = if p.is_absolute() {
                p.clone()
            } else {
                repo_root.join(p)
            };
            if full.is_file() {
                md_paths.push(full);
            }
        }
    } else if docs_dir.is_dir() {
        for entry in walkdir::WalkDir::new(&docs_dir)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let p = entry.path();
            if p.is_file() && p.extension().is_some_and(|e| e == "md" || e == "mdx") {
                let rel = p.strip_prefix(repo_root).unwrap_or(p).to_string_lossy();
                if !rel.contains("/archive/") && !rel.ends_with(".generated.md") {
                    md_paths.push(p.to_path_buf());
                }
            }
        }
    }
    if filter_paths.is_none() {
        md_paths.sort_by(|a, b| {
            let rel_a = a
                .strip_prefix(repo_root)
                .unwrap_or(a)
                .to_string_lossy()
                .replace('\\', "/");
            let rel_b = b
                .strip_prefix(repo_root)
                .unwrap_or(b)
                .to_string_lossy()
                .replace('\\', "/");
            let eligible_a = crate::pipeline::openwiki_heal::is_autofix_eligible_path(&rel_a);
            let eligible_b = crate::pipeline::openwiki_heal::is_autofix_eligible_path(&rel_b);
            eligible_b.cmp(&eligible_a).then_with(|| rel_a.cmp(&rel_b))
        });
    } else {
        md_paths.sort();
    }

    let mut evaluated = 0usize;
    'outer: for full_path in md_paths {
        let Ok(content) = fs::read_to_string(&full_path) else {
            continue;
        };
        let rel = full_path
            .strip_prefix(repo_root)
            .unwrap_or(&full_path)
            .to_string_lossy()
            .replace('\\', "/");
        let mut symbol_hashes: BTreeMap<String, String> = BTreeMap::new();
        let doc_anchors = extract_frontmatter_code_anchors(&content);
        for sym in inline_code_tokens(&content)
            .into_iter()
            .chain(doc_anchors.iter().cloned())
        {
            if let Ok(h) = hasher::hash_anchor(repo_root, &sym) {
                symbol_hashes.insert(sym, h);
            }
        }
        let claims = extract_claim_candidates_with_doc_anchors(
            &rel,
            &content,
            &symbol_hashes,
            &doc_anchors,
            inherit_relevant_doc_anchors,
        );
        for claim in claims {
            if evaluated >= budget.max_claims_per_run
                || cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run
            {
                break 'outer;
            }
            if let Some(existing) = cache.get(&claim) {
                let should_retry_uncertain = judge.is_some()
                    && existing.verdict == ClaimVerdictKind::Uncertain
                    && (existing.rationale.contains("(no NLI judge)")
                        || existing
                            .rationale
                            .contains("entailment judge gave no usable verdict"));
                if !should_retry_uncertain {
                    continue;
                }
            }
            evaluated += 1;
            let verdict = verify_claim_grounded_with(repo_root, &registry, &claim, judge);
            let is_failed_judge_fallback = verdict.verdict == ClaimVerdictKind::Uncertain
                && verdict.estimated_tokens == 0
                && verdict
                    .rationale
                    .contains("entailment judge gave no usable verdict");
            if !is_failed_judge_fallback && cache.insert(&claim, verdict) {
                dirty = true;
            }
            if cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run {
                break 'outer;
            }
        }
    }
    if dirty {
        if let Some(parent) = cache_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(cache_path, serde_json::to_string_pretty(&cache)?)?;
    }
    Ok(cache)
}

/// Gate the bot on the v2 golden drift benchmark and persist advisory bot metrics
/// (`LLM-HEAL-02`, `OPENWIKI-BOT-01..04`). The bot stays off until the benchmark holds at least
/// [`crate::claims::golden_mine::MIN_HUMAN_REVIEWED_CASES`] human-reviewed real cases that clear the
/// precision and false-positive thresholds.
pub fn run_self_heal_bot_check(repo_root: &Path, write_metrics: bool) -> Result<BotMetricsLedger> {
    let eval_path =
        repo_root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
    let registry = GroundTruthRegistry::load(repo_root)?;
    let metrics = golden_mine::evaluate_golden_set_v2(&eval_path, &registry)?;
    if !metrics.eligible_for_bot_promotion {
        anyhow::bail!(
            "Golden drift benchmark does not license the bot: {} (human-reviewed={}, agent-reviewed={}, pending={}, precision={:.2}%, fp_rate={:.2}%)",
            metrics.ineligible_reason.as_deref().unwrap_or("unknown"),
            metrics.human_reviewed,
            metrics.agent_reviewed,
            metrics.pending,
            metrics.precision * 100.0,
            metrics.false_positive_rate * 100.0
        );
    }
    let bot_path = repo_root.join("contracts/reports/docs-freshness/bot-metrics.v1.json");
    let ledger = BotMetricsLedger::load_strict(&bot_path)?;
    if write_metrics || !bot_path.is_file() {
        ledger.save_to_file(&bot_path)?;
    }
    Ok(ledger)
}
