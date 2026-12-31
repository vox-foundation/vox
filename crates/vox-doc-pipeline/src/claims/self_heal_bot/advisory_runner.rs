//! Advisory corpus verification runner (3-tier priority queue) and bot promotion gate.

use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::bot_ledger::BotMetricsLedger;
use super::verify_grounded::{extract_doc_claims_at_head, verify_claim_grounded_detailed};
use crate::claims::golden_mine;
use crate::claims::llm_verifier::{
    ClaimEntailmentJudge, ClaimVerdictKind, DocVerifyBudget, JudgeFailureKind, JudgeRunDiagnostics,
    LlmVerifyCache, validate_jailed_doc_path,
};
use crate::claims::resolver::GroundTruthRegistry;
use crate::pipeline::openwiki_heal as heal;
use crate::pipeline::openwiki_polyglot::extract_polyglot_wiki_snapshot_for_paths;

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
    let mut ordered_docs: Vec<(PathBuf, String, u8)> = Vec::new();

    if let Some(paths) = filter_paths {
        let canon_root = std::fs::canonicalize(repo_root).ok();
        let mut filtered: Vec<(PathBuf, String)> = Vec::new();
        for p in paths {
            let rel = if p.is_absolute() {
                let Some(stripped) = p
                    .strip_prefix(repo_root)
                    .ok()
                    .or_else(|| canon_root.as_ref().and_then(|cr| p.strip_prefix(cr).ok()))
                else {
                    continue;
                };
                normalize_doc_path_str(&stripped.to_string_lossy())
            } else {
                normalize_doc_path_str(&p.to_string_lossy())
            };
            if !is_eligible_verify_doc_rel(&rel) {
                continue;
            }
            if let Ok(canon_full) = validate_jailed_doc_path(repo_root, &rel) {
                filtered.push((canon_full, rel));
            }
        }
        filtered.sort_by(|a, b| a.1.cmp(&b.1));
        filtered.dedup_by(|a, b| a.1 == b.1);
        ordered_docs.extend(filtered.into_iter().map(|(f, r)| (f, r, 1)));
    } else if docs_dir.is_dir() {
        let mut active_docs: Vec<(PathBuf, String)> = Vec::new();
        for entry in walkdir::WalkDir::new(&docs_dir)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = normalize_rel_path(repo_root, entry.path());
            if is_eligible_verify_doc_rel(&rel)
                && let Ok(canon_full) = validate_jailed_doc_path(repo_root, &rel)
            {
                active_docs.push((canon_full, rel));
            }
        }

        // Tier 0: AST blast-radius pages impacted since `opts.since_commit`.
        let mut tier0_set: HashSet<String> = HashSet::new();
        if let Some(sha) = opts
            .since_commit
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && let Ok(heal::GitRangeResolution::Files(changed)) =
                heal::resolve_git_changed_files_since(repo_root, sha, false)
            && !changed.is_empty()
        {
            let changed_set: std::collections::BTreeSet<String> = changed.iter().cloned().collect();
            let snap = extract_polyglot_wiki_snapshot_for_paths(repo_root, Some(&changed_set));
            if let Ok(blast) = heal::resolve_blast_radius_with_snapshot(
                repo_root,
                &changed,
                Some(sha),
                false,
                &snap,
            ) {
                for target in blast.impacted_docs {
                    tier0_set.insert(normalize_doc_path_str(&target.doc_path));
                }
            }
        }

        let norm_priorities: BTreeMap<String, i64> = opts
            .staleness_priorities
            .iter()
            .map(|(k, &v)| (normalize_doc_path_str(k), v))
            .collect();

        let (mut tier0, mut tier1, mut tier2) = (Vec::new(), Vec::new(), Vec::new());
        for doc in active_docs {
            if tier0_set.contains(&doc.1) {
                tier0.push(doc);
            } else if norm_priorities.contains_key(&doc.1) {
                tier1.push(doc);
            } else {
                tier2.push(doc);
            }
        }

        tier0.sort_by(|a, b| a.1.cmp(&b.1));
        tier0_blast_docs = tier0.len();

        tier1.sort_by(|a, b| {
            let score_a = norm_priorities.get(&a.1).copied().unwrap_or(0);
            let score_b = norm_priorities.get(&b.1).copied().unwrap_or(0);
            score_b
                .cmp(&score_a)
                .then_with(|| {
                    heal::is_autofix_eligible_path(&b.1).cmp(&heal::is_autofix_eligible_path(&a.1))
                })
                .then_with(|| a.1.cmp(&b.1))
        });

        tier2.sort_by(|a, b| a.1.cmp(&b.1));
        // Tier 0 can hold nearly every page, so it resumes at the cursor too: restarting it at
        // the first page would spend every run on the same few.
        if let Some(ref cursor) = cache.round_robin_cursor {
            for tier in [&mut tier0, &mut tier2] {
                let split_idx = tier.partition_point(|(_, rel)| rel.as_str() <= cursor.as_str());
                if split_idx < tier.len() {
                    tier.rotate_left(split_idx);
                }
            }
        }

        for (tier, docs) in [(0, tier0), (1, tier1), (2, tier2)] {
            ordered_docs.extend(docs.into_iter().map(|(f, r)| (f, r, tier)));
        }
    }

    let mut memo: HashMap<String, Option<String>> = HashMap::new();
    let orig_cursor = cache.round_robin_cursor.clone();
    let mut diagnostics = JudgeRunDiagnostics::default();
    let mut budget_exhausted = budget.max_claims_per_run == 0 || budget.max_tokens_per_run == 0;
    let mut evaluated = 0usize;
    let mut any_judge_succeeded = false;
    let mut outage_failures = 0u64;
    let mut rotation_outage_seen = false;
    let mut last_completed_doc: Option<String> = None;
    let mut in_tier0 = true;
    let cached_docs: HashSet<String> = cache
        .entries
        .values()
        .map(|e| normalize_doc_path_str(&e.doc_path))
        .collect();
    let mut live_doc_keys: HashSet<(String, String)> = HashSet::new();

    for (full_path, rel, tier) in ordered_docs {
        let in_rotation = tier != 1;
        if in_tier0 && tier != 0 && !budget_exhausted {
            // Tier 0 is done, so the cursor belongs to Tier 2 again.
            in_tier0 = false;
            last_completed_doc = None;
        }
        if budget_exhausted && (!is_full_scan || !cached_docs.contains(&rel)) {
            if !is_full_scan {
                break;
            }
            continue;
        }
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&full_path) else {
            continue;
        };
        // A plan, study or dated record is not wrong for differing from today's code.
        if is_full_scan
            && !(heal::is_autofix_eligible_path(&rel)
                && crate::claims::lifecycle::describes_the_present(&content))
        {
            continue;
        }
        let claims = extract_doc_claims_at_head(repo_root, &registry, &rel, &content, &mut memo);
        let mut doc_finished_in_budget = !budget_exhausted;
        let mut outage_failures_in_doc = 0u64;
        let mut evaluated_in_doc = 0usize;
        let mut non_outage_fallback_in_doc = 0usize;

        for claim in claims {
            if is_full_scan {
                live_doc_keys.insert((
                    normalize_doc_path_str(&claim.doc_path),
                    LlmVerifyCache::key_for_claim(&claim),
                ));
            }
            if !budget_exhausted
                && (evaluated >= budget.max_claims_per_run
                    || cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run)
            {
                budget_exhausted = true;
            }
            if budget_exhausted {
                doc_finished_in_budget = false;
                if is_full_scan {
                    continue;
                }
                break;
            }
            if let Some(existing) = cache.get(&claim) {
                let should_retry_uncertain = judge.is_some()
                    && existing.verdict == ClaimVerdictKind::Uncertain
                    && (existing.rationale.contains("(no NLI judge)")
                        || existing
                            .rationale
                            .contains("entailment judge gave no usable verdict"));
                if !should_retry_uncertain {
                    if normalize_doc_path_str(&existing.doc_path)
                        == normalize_doc_path_str(&claim.doc_path)
                        && existing.line != claim.line
                    {
                        let key = LlmVerifyCache::key_for_claim(&claim);
                        if let Some(entry) = cache.entries.get_mut(&key) {
                            entry.line = claim.line;
                            dirty = true;
                        }
                    }
                    continue;
                }
            }
            let (verdict, failure_kind) =
                verify_claim_grounded_detailed(repo_root, &registry, &claim, judge);
            evaluated_in_doc += 1;
            // Claims settled without a model call are free, so they do not use up the limit.
            if judge.is_none() || verdict.estimated_tokens > 0 || failure_kind.is_some() {
                evaluated += 1;
            }
            let mut is_outage_failure = false;
            if let Some(kind) = failure_kind {
                diagnostics.record(kind);
                if matches!(
                    kind,
                    JudgeFailureKind::HttpError
                        | JudgeFailureKind::Timeout
                        | JudgeFailureKind::UnconfiguredProvider
                ) {
                    is_outage_failure = true;
                    outage_failures = outage_failures.saturating_add(1);
                    outage_failures_in_doc = outage_failures_in_doc.saturating_add(1);
                    if in_rotation {
                        rotation_outage_seen = true;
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
            if is_failed_judge_fallback && !is_outage_failure {
                non_outage_fallback_in_doc = non_outage_fallback_in_doc.saturating_add(1);
            }
            if !is_failed_judge_fallback && cache.insert(&claim, verdict) {
                dirty = true;
            }
            if cache.tokens_spent.saturating_sub(start_tokens) >= budget.max_tokens_per_run {
                budget_exhausted = true;
            }
        }

        let advance_cursor = (doc_finished_in_budget && !budget_exhausted)
            || (budget_exhausted
                && evaluated_in_doc >= 1
                && last_completed_doc.is_none()
                && non_outage_fallback_in_doc >= 1);
        if in_rotation && !rotation_outage_seen && outage_failures_in_doc == 0 && advance_cursor {
            last_completed_doc = Some(rel);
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
    } else if let Some(cur) = last_completed_doc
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
    use crate::claims::llm_verifier::{
        DocClaimCandidate, DocClaimVerdict, EvidenceSpan, JUDGE_CACHE_SCHEMA_VERSION, JudgeOutput,
    };
    use std::fs;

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

    #[test]
    fn cache_hit_does_not_overwrite_doc_path_across_different_docs_sharing_prose() {
        let ns = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "vox-cache-hit-cross-doc-{}-{ns}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        fs::create_dir_all(root.join("docs/src/guides")).unwrap();
        fs::write(
            root.join("crates/demo/Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(root.join("crates/demo/src/lib.rs"), "pub fn ok() {}\n").unwrap();
        let doc_a = root.join("docs/src/guides/a.md");
        let doc_b = root.join("docs/src/guides/b.md");
        fs::write(&doc_a, "Shared claim about `crates/demo/src/lib.rs`.\n").unwrap();
        fs::write(
            &doc_b,
            "# Heading\n\nShared claim about `crates/demo/src/lib.rs`.\n",
        )
        .unwrap();

        struct VerifyAll;
        impl ClaimEntailmentJudge for VerifyAll {
            fn judge(&self, _: &DocClaimCandidate, _: &[EvidenceSpan]) -> Option<JudgeOutput> {
                Some(JudgeOutput {
                    verdict: ClaimVerdictKind::Verified,
                    rationale: "ok".into(),
                    estimated_tokens: 5,
                })
            }
        }

        let cache_path = root.join("llm-verify-cache.v1.json");
        let r1 = run_advisory_claim_verification_with_options(
            &root,
            &cache_path,
            DocVerifyBudget::default(),
            Some(std::slice::from_ref(&doc_a)),
            Some(&VerifyAll),
            &VerifyRunOptions::default(),
        )
        .unwrap();
        assert_eq!(r1.cache.entries.len(), 1);
        let orig = r1.cache.entries.values().next().unwrap();
        assert_eq!(orig.doc_path, "docs/src/guides/a.md");
        assert_eq!(orig.line, 1);

        let r2 = run_advisory_claim_verification_with_options(
            &root,
            &cache_path,
            DocVerifyBudget::default(),
            Some(std::slice::from_ref(&doc_b)),
            Some(&VerifyAll),
            &VerifyRunOptions::default(),
        )
        .unwrap();
        let after = r2.cache.entries.values().next().unwrap();
        assert_eq!(
            after.doc_path, "docs/src/guides/a.md",
            "cache hit from doc_b must never overwrite doc_a's doc_path"
        );
        assert_eq!(
            after.line, 1,
            "cache hit from doc_b must never overwrite doc_a's line"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tier2_malformed_doc_exceeding_budget_advances_cursor_to_prevent_starvation() {
        let ns = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "vox-tier2-malformed-cursor-{}-{ns}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        fs::create_dir_all(root.join("docs/src/guides")).unwrap();
        fs::write(
            root.join("crates/demo/Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(root.join("crates/demo/src/lib.rs"), "pub fn ok() {}\n").unwrap();
        fs::write(
            root.join("docs/src/guides/a_bad.md"),
            concat!(
                "First claim about `crates/demo/src/lib.rs`.\n",
                "Second claim about `crates/demo/src/lib.rs`.\n",
                "Third claim about `crates/demo/src/lib.rs`.\n",
            ),
        )
        .unwrap();
        fs::write(
            root.join("docs/src/guides/b_good.md"),
            "Good claim about `crates/demo/src/lib.rs`.\n",
        )
        .unwrap();

        struct MalformedOnBadDoc;
        impl ClaimEntailmentJudge for MalformedOnBadDoc {
            fn judge(&self, _: &DocClaimCandidate, _: &[EvidenceSpan]) -> Option<JudgeOutput> {
                None
            }
            fn judge_detailed(
                &self,
                claim: &DocClaimCandidate,
                _: &[EvidenceSpan],
            ) -> Result<JudgeOutput, JudgeFailureKind> {
                if claim.doc_path.ends_with("a_bad.md") {
                    Err(JudgeFailureKind::MalformedJson)
                } else {
                    Ok(JudgeOutput {
                        verdict: ClaimVerdictKind::Verified,
                        rationale: "ok".into(),
                        estimated_tokens: 5,
                    })
                }
            }
        }

        let cache_path = root.join("llm-verify-cache.v1.json");
        let budget = DocVerifyBudget {
            max_claims_per_run: 2,
            max_tokens_per_run: 5_000,
        };
        let r1 = run_advisory_claim_verification_with_options(
            &root,
            &cache_path,
            budget,
            None,
            Some(&MalformedOnBadDoc),
            &VerifyRunOptions::default(),
        )
        .unwrap();
        assert_eq!(r1.diagnostics.malformed_json, 2);
        assert_eq!(
            r1.cache.round_robin_cursor.as_deref(),
            Some("docs/src/guides/a_bad.md"),
            "cursor must advance past a_bad.md after exhausting budget on non-outage fallbacks"
        );

        let r2 = run_advisory_claim_verification_with_options(
            &root,
            &cache_path,
            budget,
            None,
            Some(&MalformedOnBadDoc),
            &VerifyRunOptions::default(),
        )
        .unwrap();
        assert!(
            r2.cache
                .entries
                .values()
                .any(|v| v.doc_path == "docs/src/guides/b_good.md"),
            "subsequent run must reach b_good.md instead of starving on a_bad.md"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
