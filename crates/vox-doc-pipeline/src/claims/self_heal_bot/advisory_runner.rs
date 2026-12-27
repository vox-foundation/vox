//! Grounded claim verification, advisory corpus verification runner, and bot promotion gate.

use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet};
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
    EvidenceSpan, JudgeFailureKind, JudgeRunDiagnostics, LlmVerifyCache,
    enforce_citation_requirement, extract_claim_candidates_with_doc_anchors, is_doc_self_citation,
    is_prohibited_evidence_path,
};
use crate::claims::resolver::GroundTruthRegistry;
use crate::claims::types::{MentionKind, MentionRole, ResolutionStatus};

/// Options controlling blast-radius prioritization, staleness ordering, and prior-cache merging
/// during an advisory verification run (`BLAST-01`, `BLAST-02`).
#[derive(Debug, Clone, Default)]
pub struct VerifyRunOptions {
    pub since_commit: Option<String>,
    pub staleness_priorities: BTreeMap<String, i64>,
    pub merge_cache_from: Option<PathBuf>,
}

/// Summary report returned by [`run_advisory_claim_verification_with_options`] (`BLAST-01`, `BLAST-02`).
#[derive(Debug, Clone, Default)]
pub struct VerifyRunReport {
    pub cache: LlmVerifyCache,
    pub diagnostics: JudgeRunDiagnostics,
    pub evaluated_claims: usize,
    pub tier0_blast_docs: usize,
    pub gc_purged_entries: usize,
}

fn normalize_doc_path_str(doc_path: &str) -> String {
    let norm = doc_path.replace('\\', "/");
    let mut s = norm.as_str();
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s.to_string()
}

fn normalize_rel_path(repo_root: &Path, path: &Path) -> String {
    let stripped = path.strip_prefix(repo_root).unwrap_or(path);
    normalize_doc_path_str(&stripped.to_string_lossy())
}

fn is_eligible_verify_doc_rel(rel: &str) -> bool {
    rel.starts_with("docs/src/")
        && !rel.split('/').any(|seg| seg == "..")
        && !rel.contains("/archive/")
        && !rel.ends_with(".generated.md")
        && !rel.ends_with(".generated.mdx")
        && (rel.ends_with(".md") || rel.ends_with(".mdx"))
}

/// Resolve and memoize evidence-grounded symbol/anchor span hashes for a document (`BLAST-01`, `BLAST-03`).
///
/// Extracts frontmatter `code_anchors` and inline backtick tokens, hashes each anchor via
/// [`hasher::hash_anchor`], and folds any resolved [`EvidenceSpan`] content from `registry`
/// (1-hop AST callees/types, CLI/MCP/env contract blocks, and crate overview spans) into a single
/// SHA-256 hex digest so downstream code/contract edits automatically invalidate stale cache keys.
pub fn build_doc_symbol_span_hashes(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    content: &str,
    memo: &mut HashMap<String, Option<String>>,
) -> (BTreeMap<String, String>, Vec<String>) {
    let doc_anchors = extract_frontmatter_code_anchors(content);
    let mut symbol_hashes: BTreeMap<String, String> = BTreeMap::new();
    let mut seen: HashSet<String> = HashSet::new();

    for sym in inline_code_tokens(content)
        .into_iter()
        .chain(doc_anchors.iter().cloned())
    {
        if !seen.insert(sym.clone()) {
            continue;
        }
        let computed = if let Some(cached) = memo.get(&sym) {
            cached.clone()
        } else {
            let base_hash = hasher::hash_anchor(repo_root, &sym).ok();
            let mut extra_spans: Vec<EvidenceSpan> = if sym.contains('#') || sym.contains("::") {
                registry.resolve_symbol_evidence_spans(&sym)
            } else if sym.starts_with("vox ") || sym.starts_with("cargo run -p vox-cli") {
                registry
                    .resolve_cli_command_span(&sym)
                    .into_iter()
                    .collect()
            } else if sym.starts_with("vox_") && !sym.contains('/') {
                registry.resolve_mcp_tool_span(&sym).into_iter().collect()
            } else if sym.starts_with("VOX_") {
                registry.resolve_env_var_span(&sym).into_iter().collect()
            } else if sym.starts_with("vox-") && !sym.contains('/') {
                registry.resolve_crate_overview_spans(&sym)
            } else {
                Vec::new()
            };

            let digest = if extra_spans.is_empty() {
                base_hash
            } else {
                extra_spans.sort_by(|a, b| a.citation.cmp(&b.citation));
                extra_spans.dedup_by(|a, b| a.citation == b.citation);
                let mut buf = Vec::new();
                buf.extend_from_slice(b"base:");
                if let Some(ref h) = base_hash {
                    buf.extend_from_slice(h.as_bytes());
                }
                buf.push(b'\n');
                for span in &extra_spans {
                    buf.extend_from_slice(b"span:");
                    buf.extend_from_slice(span.citation.as_bytes());
                    buf.push(b'\n');
                    buf.extend_from_slice(span.text.as_bytes());
                    buf.push(b'\n');
                }
                Some(vox_crypto::hex_encode(&vox_crypto::interop_sha256(&buf)))
            };

            memo.insert(sym.clone(), digest.clone());
            digest
        };
        if let Some(h) = computed {
            symbol_hashes.insert(sym, h);
        }
    }

    (symbol_hashes, doc_anchors)
}

/// Extract live `HEAD` claim candidates for a document using the shared evidence-grounded
/// symbol-span hasher (`BLAST-01`, `BLAST-03`).
pub fn extract_doc_claims_at_head(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    doc_rel: &str,
    content: &str,
    memo: &mut HashMap<String, Option<String>>,
) -> Vec<DocClaimCandidate> {
    let (symbol_hashes, doc_anchors) =
        build_doc_symbol_span_hashes(repo_root, registry, content, memo);
    extract_claim_candidates_with_doc_anchors(
        doc_rel,
        content,
        &symbol_hashes,
        &doc_anchors,
        inherit_relevant_doc_anchors,
    )
}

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
    verify_claim_grounded_detailed(repo_root, registry, claim, judge).0
}

/// Like [`verify_claim_grounded_with`], but also returns the exact [`JudgeFailureKind`] when the
/// entailment judge returned `Err(kind)` (`BLAST-02`).
pub fn verify_claim_grounded_detailed(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    claim: &DocClaimCandidate,
    judge: Option<&dyn ClaimEntailmentJudge>,
) -> (DocClaimVerdict, Option<JudgeFailureKind>) {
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
                    return (
                        enforce_citation_requirement(DocClaimVerdict {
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
                        }),
                        None,
                    );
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
                                let text =
                                    vox_bounded_fs::read_utf8_path_capped(&repo_root.join(path))
                                        .ok()?;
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
                return (
                    enforce_citation_requirement(DocClaimVerdict {
                        doc_path: claim.doc_path.clone(),
                        line: claim.line,
                        verdict: out.verdict,
                        evidence_citations: evidence,
                        rationale: out.rationale,
                        estimated_tokens: out.estimated_tokens,
                    }),
                    None,
                );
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
    (
        DocClaimVerdict {
            doc_path: claim.doc_path.clone(),
            line: claim.line,
            verdict: ClaimVerdictKind::Uncertain,
            evidence_citations: evidence,
            rationale,
            estimated_tokens: 0,
        },
        judge_failure,
    )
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
    Ok(run_advisory_claim_verification_with_options(
        repo_root,
        cache_path,
        budget,
        filter_paths,
        judge,
        &VerifyRunOptions::default(),
    )?
    .cache)
}

/// Full-featured advisory verification runner with bounded fail-closed cache loading,
/// prior-cache union merge, 3-tier priority ordering (AST blast radius -> staleness queue ->
/// round-robin tail), memoized evidence-grounded hashing, dead-claim GC, and provider-outage
/// cursor freeze (`BLAST-01`, `BLAST-02`).
pub fn run_advisory_claim_verification_with_options(
    repo_root: &Path,
    cache_path: &Path,
    budget: DocVerifyBudget,
    filter_paths: Option<&[PathBuf]>,
    judge: Option<&dyn ClaimEntailmentJudge>,
    opts: &VerifyRunOptions,
) -> Result<VerifyRunReport> {
    let cache_existed = cache_path.is_file();
    let mut cache = LlmVerifyCache::load_bounded(cache_path)?;
    let mut dirty = !cache_existed;

    if let Some(ref merge_path) = opts.merge_cache_from
        && merge_path.is_file()
    {
        let prior = LlmVerifyCache::load_bounded(merge_path)?;
        let cursor_before = cache.round_robin_cursor.clone();
        if cache.union_merge_from_with_cursor(&prior, repo_root, true) > 0
            || cache.round_robin_cursor != cursor_before
        {
            dirty = true;
        }
    }
    if cache.purge_invalid_or_self_citing(repo_root) > 0 {
        dirty = true;
    }

    let start_tokens = cache.tokens_spent;
    let registry = GroundTruthRegistry::load(repo_root)?;
    let docs_dir = repo_root.join("docs/src");
    let is_full_scan = filter_paths.is_none();

    let mut tier0_blast_docs = 0usize;
    let mut ordered_docs: Vec<(PathBuf, String, bool)> = Vec::new();

    if let Some(paths) = filter_paths {
        let mut filtered: Vec<(PathBuf, String)> = Vec::new();
        for p in paths {
            let full = if p.is_absolute() {
                p.clone()
            } else {
                repo_root.join(p)
            };
            if !full.is_file() {
                continue;
            }
            let rel = normalize_rel_path(repo_root, &full);
            if is_eligible_verify_doc_rel(&rel) {
                filtered.push((full, rel));
            }
        }
        filtered.sort_by(|a, b| a.1.cmp(&b.1));
        filtered.dedup_by(|a, b| a.1 == b.1);
        for (full, rel) in filtered {
            ordered_docs.push((full, rel, false));
        }
    } else if docs_dir.is_dir() {
        let mut active_docs: Vec<(PathBuf, String)> = Vec::new();
        for entry in walkdir::WalkDir::new(&docs_dir)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let rel = normalize_rel_path(repo_root, p);
            if is_eligible_verify_doc_rel(&rel) {
                active_docs.push((p.to_path_buf(), rel));
            }
        }

        // Tier 0: AST blast-radius pages impacted since `opts.since_commit`.
        let mut tier0_set: HashSet<String> = HashSet::new();
        if let Some(sha) = opts
            .since_commit
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && let Ok(crate::pipeline::openwiki_heal::GitRangeResolution::Files(changed)) =
                crate::pipeline::openwiki_heal::resolve_git_changed_files_since(
                    repo_root, sha, false,
                )
            && !changed.is_empty()
        {
            let changed_set: std::collections::BTreeSet<String> = changed.iter().cloned().collect();
            let snapshot =
                crate::pipeline::openwiki_polyglot::extract_polyglot_wiki_snapshot_for_paths(
                    repo_root,
                    Some(&changed_set),
                );
            if let Ok(blast) = crate::pipeline::openwiki_heal::resolve_blast_radius_with_snapshot(
                repo_root,
                &changed,
                Some(sha),
                false,
                &snapshot,
            ) {
                for target in blast.impacted_docs {
                    let norm = target.doc_path.replace('\\', "/");
                    let mut s = norm.as_str();
                    while let Some(rest) = s.strip_prefix("./") {
                        s = rest;
                    }
                    tier0_set.insert(s.to_string());
                }
            }
        }

        let norm_priorities: BTreeMap<String, i64> = opts
            .staleness_priorities
            .iter()
            .map(|(k, &v)| {
                let norm = k.replace('\\', "/");
                let mut s = norm.as_str();
                while let Some(rest) = s.strip_prefix("./") {
                    s = rest;
                }
                (s.to_string(), v)
            })
            .collect();

        let mut tier0: Vec<(PathBuf, String)> = Vec::new();
        let mut tier1: Vec<(PathBuf, String)> = Vec::new();
        let mut tier2: Vec<(PathBuf, String)> = Vec::new();

        for (full, rel) in active_docs {
            if tier0_set.contains(&rel) {
                tier0.push((full, rel));
            } else if norm_priorities.contains_key(&rel) {
                tier1.push((full, rel));
            } else {
                tier2.push((full, rel));
            }
        }

        tier0.sort_by(|a, b| a.1.cmp(&b.1));
        tier0_blast_docs = tier0.len();

        tier1.sort_by(|a, b| {
            let score_a = norm_priorities.get(&a.1).copied().unwrap_or(0);
            let score_b = norm_priorities.get(&b.1).copied().unwrap_or(0);
            let eligible_a = crate::pipeline::openwiki_heal::is_autofix_eligible_path(&a.1);
            let eligible_b = crate::pipeline::openwiki_heal::is_autofix_eligible_path(&b.1);
            score_b
                .cmp(&score_a)
                .then_with(|| eligible_b.cmp(&eligible_a))
                .then_with(|| a.1.cmp(&b.1))
        });

        tier2.sort_by(|a, b| a.1.cmp(&b.1));
        if let Some(ref cursor) = cache.round_robin_cursor {
            let split_idx = tier2.partition_point(|(_, rel)| rel.as_str() <= cursor.as_str());
            if split_idx < tier2.len() {
                tier2.rotate_left(split_idx);
            }
        }

        for (full, rel) in tier0 {
            ordered_docs.push((full, rel, false));
        }
        for (full, rel) in tier1 {
            ordered_docs.push((full, rel, false));
        }
        for (full, rel) in tier2 {
            ordered_docs.push((full, rel, true));
        }
    }

    let mut memo: HashMap<String, Option<String>> = HashMap::new();
    let orig_cursor = cache.round_robin_cursor.clone();
    let mut diagnostics = JudgeRunDiagnostics::default();
    let mut budget_exhausted = budget.max_claims_per_run == 0 || budget.max_tokens_per_run == 0;
    let mut evaluated = 0usize;
    let mut any_judge_succeeded = false;
    let mut outage_failures = 0u64;
    let mut tier2_outage_seen = false;
    let mut last_completed_tier2_doc: Option<String> = None;
    let cached_docs: HashSet<String> = cache
        .entries
        .values()
        .map(|e| normalize_doc_path_str(&e.doc_path))
        .collect();
    let mut live_doc_keys: HashSet<(String, String)> = HashSet::new();

    for (full_path, rel, is_tier2) in ordered_docs {
        if budget_exhausted && (!is_full_scan || !cached_docs.contains(&rel)) {
            if !is_full_scan {
                break;
            }
            continue;
        }
        let Ok(content) = fs::read_to_string(&full_path) else {
            continue;
        };
        let claims = extract_doc_claims_at_head(repo_root, &registry, &rel, &content, &mut memo);
        let mut doc_finished_in_budget = !budget_exhausted;
        let mut outage_failures_in_doc = 0u64;

        for claim in claims {
            if is_full_scan {
                live_doc_keys.insert((
                    normalize_doc_path_str(&claim.doc_path),
                    LlmVerifyCache::key_for_claim(&claim),
                ));
            }
            if budget_exhausted {
                doc_finished_in_budget = false;
                if is_full_scan {
                    continue;
                } else {
                    break;
                }
            }
            if evaluated >= budget.max_claims_per_run
                || cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run
            {
                budget_exhausted = true;
                doc_finished_in_budget = false;
                if is_full_scan {
                    continue;
                } else {
                    break;
                }
            }
            if let Some(existing) = cache.get(&claim) {
                let should_retry_uncertain = judge.is_some()
                    && existing.verdict == ClaimVerdictKind::Uncertain
                    && (existing.rationale.contains("(no NLI judge)")
                        || existing
                            .rationale
                            .contains("entailment judge gave no usable verdict"));
                if !should_retry_uncertain {
                    if existing.line != claim.line || existing.doc_path != claim.doc_path {
                        let key = LlmVerifyCache::key_for_claim(&claim);
                        if let Some(entry) = cache.entries.get_mut(&key) {
                            entry.line = claim.line;
                            entry.doc_path = claim.doc_path.clone();
                            dirty = true;
                        }
                    }
                    continue;
                }
            }
            evaluated += 1;
            let (verdict, failure_kind) =
                verify_claim_grounded_detailed(repo_root, &registry, &claim, judge);
            if let Some(kind) = failure_kind {
                diagnostics.record(kind);
                if matches!(
                    kind,
                    JudgeFailureKind::HttpError
                        | JudgeFailureKind::Timeout
                        | JudgeFailureKind::UnconfiguredProvider
                ) {
                    outage_failures = outage_failures.saturating_add(1);
                    outage_failures_in_doc = outage_failures_in_doc.saturating_add(1);
                    if is_tier2 {
                        tier2_outage_seen = true;
                    }
                    doc_finished_in_budget = false;
                }
            } else if judge.is_some()
                && (verdict.estimated_tokens > 0
                    || (verdict.verdict != ClaimVerdictKind::Uncertain
                        && !verdict.rationale.contains("is retired")))
            {
                any_judge_succeeded = true;
            }
            let is_failed_judge_fallback = verdict.verdict == ClaimVerdictKind::Uncertain
                && verdict.estimated_tokens == 0
                && verdict
                    .rationale
                    .contains("entailment judge gave no usable verdict");
            if !is_failed_judge_fallback && cache.insert(&claim, verdict) {
                dirty = true;
            }
            if cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run {
                budget_exhausted = true;
            }
        }

        if is_tier2
            && doc_finished_in_budget
            && !budget_exhausted
            && !tier2_outage_seen
            && outage_failures_in_doc == 0
        {
            last_completed_tier2_doc = Some(rel);
        }
    }

    let mut gc_purged_entries = 0usize;
    if is_full_scan {
        let before_gc = cache.entries.len();
        cache.entries.retain(|k, v| {
            live_doc_keys.contains(&(normalize_doc_path_str(&v.doc_path), k.clone()))
        });
        gc_purged_entries = before_gc.saturating_sub(cache.entries.len());
        if gc_purged_entries > 0 {
            dirty = true;
        }
    }

    let provider_outage = judge.is_some() && !any_judge_succeeded && outage_failures > 0;
    if provider_outage {
        cache.round_robin_cursor = orig_cursor;
    } else if let Some(cur) = last_completed_tier2_doc
        && cache.round_robin_cursor.as_deref() != Some(cur.as_str())
    {
        cache.round_robin_cursor = Some(cur);
        dirty = true;
    }

    if dirty {
        cache.save_bounded(cache_path)?;
    }

    Ok(VerifyRunReport {
        cache,
        diagnostics,
        evaluated_claims: evaluated,
        tier0_blast_docs,
        gc_purged_entries,
    })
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

#[cfg(test)]
mod gc_norm_tests {
    use super::*;
    use crate::claims::llm_verifier::JUDGE_CACHE_SCHEMA_VERSION;

    #[test]
    fn full_scan_gc_preserves_live_cache_entries_with_dot_slash_prefix() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vox-gc-norm-{}-{ns}", std::process::id()));
        fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        fs::create_dir_all(root.join("docs/src/reference")).unwrap();
        fs::create_dir_all(root.join("contracts/reports/docs-freshness")).unwrap();
        fs::write(root.join("crates/demo/src/lib.rs"), "pub fn real_fn() {}\n").unwrap();
        let doc = "---\ntitle: \"Demo\"\nstatus: \"current\"\ncode_anchors:\n  - \"crates/demo/src/lib.rs\"\n---\nUse `real_fn` from `crates/demo/src/lib.rs`.\n";
        fs::write(root.join("docs/src/reference/demo.md"), doc).unwrap();

        let registry = GroundTruthRegistry::load(&root).unwrap();
        let mut memo = HashMap::new();
        let claims = extract_doc_claims_at_head(
            &root,
            &registry,
            "docs/src/reference/demo.md",
            doc,
            &mut memo,
        );
        assert!(!claims.is_empty(), "expected at least one claim");

        let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
        let mut cache = LlmVerifyCache {
            schema_version: JUDGE_CACHE_SCHEMA_VERSION,
            ..Default::default()
        };
        let c = &claims[0];
        cache.insert(
            c,
            DocClaimVerdict {
                doc_path: format!("./{}", c.doc_path),
                line: c.line,
                verdict: ClaimVerdictKind::Verified,
                evidence_citations: vec!["[crates/demo/src/lib.rs:L1-L1]".into()],
                rationale: "ok".into(),
                estimated_tokens: 1,
            },
        );
        cache.save_bounded(&cache_path).unwrap();

        let budget = DocVerifyBudget {
            max_claims_per_run: 0,
            max_tokens_per_run: 0,
        };
        let report = run_advisory_claim_verification_with_options(
            &root,
            &cache_path,
            budget,
            None,
            None,
            &VerifyRunOptions::default(),
        )
        .unwrap();
        assert_eq!(
            report.gc_purged_entries, 0,
            "dot-slash live entry must not be purged"
        );
        assert_eq!(report.cache.entries.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}
