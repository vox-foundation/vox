//! Grounded claim extraction, evidence-grounded symbol-span hashing, and claim verification.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::evidence_spans::{
    cli_command_contract_span, contract_line_citation, extract_frontmatter_code_anchors, file_head,
    inherit_relevant_doc_anchors, inline_code_tokens, relevant_windows, resolve_rust_symbol_span,
    symbol_ast_span,
};
use crate::claims::extractor::extract_mentions;
use crate::claims::hasher;
use crate::claims::llm_verifier::{
    ClaimEntailmentJudge, ClaimVerdictKind, DocClaimCandidate, DocClaimVerdict, EvidenceSpan,
    JudgeFailureKind, enforce_citation_requirement, extract_claim_candidates_with_doc_anchors,
    is_doc_self_citation, is_prohibited_evidence_path,
};
use crate::claims::resolver::{GroundTruthRegistry, is_permitted_evidence_rel_path};
use crate::claims::types::{MentionKind, MentionRole, ResolutionStatus};

fn push_allowed_spans(
    doc_path: &str,
    resolved: Vec<EvidenceSpan>,
    evidence: &mut Vec<String>,
    spans: &mut Vec<EvidenceSpan>,
) {
    for s in resolved {
        let cit_path = s
            .citation
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .rsplit_once(":L")
            .map(|(p, _)| p.trim())
            .unwrap_or("");
        // Reject doc-to-self and prohibited non-code/cross-doc/report/secret citations
        if !is_doc_self_citation(doc_path, &s.citation) && !is_prohibited_evidence_path(cit_path) {
            evidence.push(s.citation.clone());
            spans.push(s);
        }
    }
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
            let file_part = sym
                .split_once('#')
                .map_or(sym.as_str(), |(f, _)| f)
                .trim()
                .trim_end_matches('/');
            let is_file_like = !file_part.contains("::")
                && !sym.starts_with("vox ")
                && !sym.starts_with("cargo run -p vox")
                && !sym.starts_with("VOX_")
                && !sym.starts_with("RUST_")
                && !sym.starts_with("TURSO_")
                && (file_part.contains('/') || file_part.contains('.'));
            let digest = if is_file_like && !is_permitted_evidence_rel_path(repo_root, file_part) {
                None
            } else {
                let base_hash = hasher::hash_anchor(repo_root, &sym).ok();
                let mut extra_spans: Vec<EvidenceSpan> = if sym.contains('#') || sym.contains("::")
                {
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

                if extra_spans.is_empty() {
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
                }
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
    let mut claims = extract_claim_candidates_with_doc_anchors(
        doc_rel,
        content,
        &symbol_hashes,
        &doc_anchors,
        inherit_relevant_doc_anchors,
    );
    // The judge also reads these windows, so a change in them must retire its cached verdict.
    for claim in &mut claims {
        let windows = relevant_windows(registry, &claim.symbol_anchors, &claim.claim_text);
        if !windows.is_empty() {
            let mut buf = claim.symbol_span_hash.clone();
            for w in &windows {
                buf.push_str(&format!("\n{}\n{}", w.citation, w.text));
            }
            claim.symbol_span_hash =
                vox_crypto::hex_encode(&vox_crypto::interop_sha256(buf.as_bytes()));
        }
    }
    claims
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
                let resolved_spans: Vec<EvidenceSpan> = match rm.extracted.kind {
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
                push_allowed_spans(&claim.doc_path, resolved_spans, &mut evidence, &mut spans);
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
            push_allowed_spans(&claim.doc_path, anc_spans, &mut evidence, &mut spans);
        }
    }
    if unresolved.is_empty() {
        let found = relevant_windows(registry, &claim.symbol_anchors, &claim.claim_text);
        push_allowed_spans(&claim.doc_path, found, &mut evidence, &mut spans);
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
