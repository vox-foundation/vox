use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::evidence_spans::inline_code_tokens;
use super::*;
use crate::claims::llm_verifier::{
    ClaimEntailmentJudge, ClaimVerdictKind, DocClaimVerdict, DocVerifyBudget, EvidenceSpan,
    LlmVerifyCache, extract_claim_candidates,
};
use crate::claims::resolver::GroundTruthRegistry;

fn valid_patch(subsystem: &str, path: &str) -> CandidateDocPatch {
    CandidateDocPatch {
        subsystem: subsystem.to_string(),
        target_doc_path: path.to_string(),
        updated_markdown: "---\ntitle: \"Guide\"\ndescription: \"Updated guide.\"\ncategory: \"How-To Guides\"\n---\n\n# Guide\n\n```mermaid\nflowchart TD\n  A[\"Valid Node\"] --> B[\"Target\"]\n```\n".to_string(),
        evidence_citations: vec!["[crates/vox-db/src/schema.rs:L10-L25]".to_string()],
        summary: "Synchronize table primary key documentation with schema.rs.".to_string(),
    }
}

fn repo_root_for_tests() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn claim_for(doc: &str, text: &str) -> super::super::llm_verifier::DocClaimCandidate {
    extract_claim_candidates(doc, text, &BTreeMap::new())
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no claim extracted from {text:?}"))
}

#[test]
fn grounded_verifier_cites_code_never_the_doc_and_never_claims_verified_offline() {
    let root = repo_root_for_tests();
    let registry = GroundTruthRegistry::load(root).expect("registry");
    let doc = "docs/src/architecture/example.md";
    let claim = claim_for(
        doc,
        "The entry point lives in `crates/vox-doc-pipeline/src/lib.rs` today.\n",
    );
    let v = verify_claim_grounded(root, &registry, &claim);
    assert_eq!(v.verdict, ClaimVerdictKind::Uncertain, "{v:?}");
    assert!(
        v.evidence_citations
            .iter()
            .any(|c| c.starts_with("[crates/vox-doc-pipeline/src/lib.rs:L1-L")),
        "{v:?}"
    );
    assert!(
        v.evidence_citations
            .iter()
            .all(|c| !super::super::llm_verifier::is_doc_self_citation(doc, c)),
        "{v:?}"
    );
    assert_eq!(v.estimated_tokens, 0);
}

#[test]
fn grounded_verifier_gives_no_evidence_for_a_missing_anchor() {
    let root = repo_root_for_tests();
    let registry = GroundTruthRegistry::load(root).expect("registry");
    let claim = claim_for(
        "docs/src/architecture/example.md",
        "Configured by `crates/vox-nonexistent-zzz/src/lib.rs` always.\n",
    );
    let v = verify_claim_grounded(root, &registry, &claim);
    assert_eq!(v.verdict, ClaimVerdictKind::Uncertain, "{v:?}");
    assert!(v.evidence_citations.is_empty(), "{v:?}");
}

struct FixedJudge(ClaimVerdictKind);
impl ClaimEntailmentJudge for FixedJudge {
    fn judge(
        &self,
        _claim: &super::super::llm_verifier::DocClaimCandidate,
        evidence: &[EvidenceSpan],
    ) -> Option<super::super::llm_verifier::JudgeOutput> {
        assert!(!evidence.is_empty(), "judge must only see real evidence");
        Some(super::super::llm_verifier::JudgeOutput {
            verdict: self.0,
            rationale: "fake".to_string(),
            estimated_tokens: 7,
        })
    }
}

#[test]
fn judge_verdict_is_accepted_only_with_real_non_self_evidence() {
    let root = repo_root_for_tests();
    let registry = GroundTruthRegistry::load(root).expect("registry");
    let doc = "docs/src/architecture/example.md";

    let grounded = claim_for(
        doc,
        "The entry point lives in `crates/vox-doc-pipeline/src/lib.rs` today.\n",
    );
    let judge = FixedJudge(ClaimVerdictKind::Verified);
    let v = verify_claim_grounded_with(root, &registry, &grounded, Some(&judge));
    assert_eq!(v.verdict, ClaimVerdictKind::Verified, "{v:?}");
    assert_eq!(v.estimated_tokens, 7);
    assert!(
        v.evidence_citations
            .iter()
            .all(|c| !super::super::llm_verifier::is_doc_self_citation(doc, c))
    );

    // Missing anchor: the judge must never be consulted (FixedJudge asserts non-empty evidence).
    let missing = claim_for(
        doc,
        "Configured by `crates/vox-nonexistent-zzz/src/lib.rs` always.\n",
    );
    let v = verify_claim_grounded_with(root, &registry, &missing, Some(&judge));
    assert_eq!(v.verdict, ClaimVerdictKind::Uncertain, "{v:?}");
}

#[test]
fn inline_code_tokens_are_deduplicated_and_skip_unclosed_ticks() {
    let toks = inline_code_tokens("a `x/y` b `x/y` c `z` d `open");
    assert_eq!(toks, vec!["x/y".to_string(), "z".to_string()]);
}

#[test]
fn bot_rejects_code_contracts_generated_and_archive_paths() {
    assert_eq!(
        validate_bot_target_path("crates/vox-db/src/lib.rs"),
        Err(BotPatchRejection::OutOfScopePath(
            "crates/vox-db/src/lib.rs".to_string()
        ))
    );
    assert_eq!(
        validate_bot_target_path("contracts/index.yaml"),
        Err(BotPatchRejection::OutOfScopePath(
            "contracts/index.yaml".to_string()
        ))
    );
    assert_eq!(
        validate_bot_target_path("docs/src/reference/cli.generated.md"),
        Err(BotPatchRejection::GeneratedDocForbidden(
            "docs/src/reference/cli.generated.md".to_string()
        ))
    );
    assert_eq!(
        validate_bot_target_path("docs/src/archive/old.md"),
        Err(BotPatchRejection::ArchiveDocForbidden(
            "docs/src/archive/old.md".to_string()
        ))
    );
    assert!(validate_bot_target_path("docs/src/architecture/db.md").is_ok());
}

#[test]
fn bot_enforces_pre_pr_gates_concurrency_cap_and_in_place_updates() {
    let mut ledger = BotMetricsLedger::default();
    let p1 = valid_patch("db", "docs/src/architecture/db.md");
    let pr1 = ledger
        .plan_or_update_draft_pr(&p1)
        .expect("valid")
        .expect("opened");
    assert!(pr1.is_draft);
    assert!(!pr1.auto_merge);
    assert!(!pr1.updated_in_place);

    // Updating same subsystem updates in place rather than opening a duplicate PR.
    let pr1_update = ledger
        .plan_or_update_draft_pr(&p1)
        .expect("valid")
        .expect("updated");
    assert!(pr1_update.updated_in_place);
    assert_eq!(ledger.open_draft_branches.len(), 1);

    // Fill up to MAX_CONCURRENT_BOT_DRAFT_PRS (3).
    let p2 = valid_patch("mcp", "docs/src/architecture/mcp.md");
    let p3 = valid_patch("search", "docs/src/architecture/search.md");
    let p4 = valid_patch("cli", "docs/src/architecture/cli.md");
    assert!(ledger.plan_or_update_draft_pr(&p2).unwrap().is_some());
    assert!(ledger.plan_or_update_draft_pr(&p3).unwrap().is_some());
    assert!(ledger.plan_or_update_draft_pr(&p4).unwrap().is_none());
}

#[test]
fn bot_rejects_a_patch_with_an_invalid_vox_diagram_fence() {
    let mut p = valid_patch("db", "docs/src/architecture/db.md");
    p.updated_markdown.push_str(
        "\n```vox-diagram\ngraph {\n  node a: \"A\"\n  node b: \"B\"\n  a -> b\n}\n```\n",
    );
    assert_eq!(validate_bot_patch_scope_and_gates(&p), Ok(()));

    p.updated_markdown
        .push_str("\n```vox-diagram\ngraph {\n  a -> \n}\n```\n");
    assert!(matches!(
        validate_bot_patch_scope_and_gates(&p),
        Err(BotPatchRejection::DiagramValidationFailed(_))
    ));
}

#[test]
fn bot_auto_pauses_when_precision_drops_below_threshold() {
    let mut ledger = BotMetricsLedger {
        accepted_prs: 2,
        rejected_prs: 4,
        ..Default::default()
    };
    assert!(ledger.is_auto_paused());
    let p = valid_patch("db", "docs/src/architecture/db.md");
    assert!(ledger.plan_or_update_draft_pr(&p).unwrap().is_none());
}

#[test]
fn verify_claim_grounded_with_ast_span_and_contract_citations() {
    let root = repo_root_for_tests();
    let registry = GroundTruthRegistry::load(root).expect("registry");
    let make_claim = |doc: &str, text: &str| {
        extract_claim_candidates(doc, text, &BTreeMap::new())
            .into_iter()
            .next()
            .unwrap_or_else(|| super::super::llm_verifier::DocClaimCandidate {
                doc_path: doc.to_string(),
                line: 1,
                claim_text: text.trim().to_string(),
                symbol_anchors: inline_code_tokens(text),
                symbol_span_hash: "test-span-hash".to_string(),
            })
    };

    // 1. RustSymbol past line 25 resolves to its real AST span
    let claim_sym = make_claim(
        "docs/src/architecture/example.md",
        "The AST visitor runs in `vox_graph_reader::ast::extract_ast_in_module` across languages.\n",
    );
    let v_sym = verify_claim_grounded(root, &registry, &claim_sym);
    assert_eq!(v_sym.verdict, ClaimVerdictKind::Uncertain);
    assert!(
        v_sym
            .evidence_citations
            .iter()
            .any(|c| c.contains("vox-graph-reader/src/ast.rs:L")),
        "expected AST span citation in ast.rs, got {:?}",
        v_sym.evidence_citations
    );

    // 2. CliCommand resolves to command-registry.yaml contract citation
    let claim_cli = make_claim(
        "docs/src/architecture/example.md",
        "Add dependencies with `vox add` in your workspace.\n",
    );
    let v_cli = verify_claim_grounded(root, &registry, &claim_cli);
    assert_eq!(v_cli.verdict, ClaimVerdictKind::Uncertain);
    assert!(
        v_cli
            .evidence_citations
            .iter()
            .any(|c| c.contains("contracts/cli/command-registry.yaml:L")),
        "expected contract citation for vox add, got {:?}",
        v_cli.evidence_citations
    );

    // 3. EnvVar resolves to env-vars.v1.yaml contract citation
    let claim_env = make_claim(
        "docs/src/architecture/example.md",
        "Control network usage via `VOX_ROUTE_ALLOW_NET` at runtime.\n",
    );
    let v_env = verify_claim_grounded(root, &registry, &claim_env);
    assert_eq!(v_env.verdict, ClaimVerdictKind::Uncertain);
    assert!(
        v_env
            .evidence_citations
            .iter()
            .any(|c| c.contains("contracts/config/env-vars.v1.yaml:L")),
        "expected contract citation for VOX_ROUTE_ALLOW_NET, got {:?}",
        v_env.evidence_citations
    );

    // 4. Prescriptive retired symbol emits Drifted
    let claim_ret = make_claim(
        "docs/src/architecture/example.md",
        "You must use `vox-lexer` for tokenization in this subsystem.\n",
    );
    let v_ret = verify_claim_grounded(root, &registry, &claim_ret);
    assert_eq!(v_ret.verdict, ClaimVerdictKind::Drifted);
    assert!(
        v_ret
            .evidence_citations
            .iter()
            .any(|c| c.contains("contracts/documentation/retired-symbols.v1.yaml:L")),
        "expected retired symbol contract citation, got {:?}",
        v_ret.evidence_citations
    );

    // 5. Doc-to-self citations are rejected
    let claim_self = make_claim(
        "docs/src/architecture/example.md",
        "See `docs/src/architecture/example.md` for complete architecture details.\n",
    );
    let v_self = verify_claim_grounded(root, &registry, &claim_self);
    assert!(
        v_self.evidence_citations.is_empty(),
        "doc-to-self citations must be rejected, got {:?}",
        v_self.evidence_citations
    );
}

#[test]
fn advisory_verification_purges_self_citations_and_upgrades_no_judge_uncertain_entries() {
    let base = std::env::temp_dir().join(format!(
        "vox-self-heal-advisory-upgrade-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(base.join("docs/src/architecture")).unwrap();
    fs::write(
        base.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        base.join("crates/vox-demo/src/lib.rs"),
        "pub const TIMEOUT_SECS: u64 = 45;\n",
    )
    .unwrap();

    let doc_rel = "docs/src/architecture/demo.md";
    let doc_path = base.join(doc_rel);
    let doc_text = "The default timeout is defined in `crates/vox-demo/src/lib.rs` as 30s.\n";
    fs::write(&doc_path, doc_text).unwrap();

    // Seed cache via an offline run first (creates a real "(no NLI judge)" Uncertain entry),
    // then inject a legacy self-citing Verified entry into the cache file.
    let cache_path = base.join("llm-verify-cache.v1.json");
    let mut seeded = run_advisory_claim_verification_with_judge(
        &base,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        None,
    )
    .expect("seed offline cache");
    assert_eq!(seeded.entries.len(), 1);
    let orig_entry = seeded.entries.values().next().unwrap();
    assert_eq!(orig_entry.verdict, ClaimVerdictKind::Uncertain);
    assert!(
        orig_entry.rationale.contains("(no NLI judge)"),
        "{orig_entry:?}"
    );

    seeded.entries.insert(
        "legacy_self_cite_key".to_string(),
        DocClaimVerdict {
            doc_path: doc_rel.to_string(),
            line: 1,
            verdict: ClaimVerdictKind::Verified,
            evidence_citations: vec![format!("[{doc_rel}:L1-L1]")],
            rationale: "legacy self cite".to_string(),
            estimated_tokens: 15,
        },
    );
    fs::write(&cache_path, serde_json::to_string_pretty(&seeded).unwrap()).unwrap();

    // Run with FixedJudge(Drifted): must purge self-citing entry and upgrade "(no NLI judge)" entry
    let judge = FixedJudge(ClaimVerdictKind::Drifted);
    let upgraded = run_advisory_claim_verification_with_judge(
        &base,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&judge),
    )
    .expect("upgrade with judge");
    assert!(
        !upgraded.entries.contains_key("legacy_self_cite_key"),
        "legacy self-citing Verified entry must be purged"
    );
    assert_eq!(upgraded.entries.len(), 1);
    let upgraded_entry = upgraded.entries.values().next().unwrap();
    assert_eq!(upgraded_entry.verdict, ClaimVerdictKind::Drifted);

    // Running again with judge: None must NOT overwrite the existing valid Drifted verdict
    let preserved = run_advisory_claim_verification_with_judge(
        &base,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        None,
    )
    .expect("offline re-run preserves valid verdicts");
    assert_eq!(preserved.entries.len(), 1);
    let preserved_entry = preserved.entries.values().next().unwrap();
    assert_eq!(preserved_entry.verdict, ClaimVerdictKind::Drifted);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn advisory_verification_enforces_per_run_token_and_claim_budget_without_starving_persisted_cache()
{
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct CountingJudge {
        calls: AtomicUsize,
    }
    impl ClaimEntailmentJudge for CountingJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            assert!(!evidence.is_empty(), "judge must only see real evidence");
            self.calls.fetch_add(1, Ordering::SeqCst);
            Some(super::super::llm_verifier::JudgeOutput {
                verdict: ClaimVerdictKind::Verified,
                rationale: "ok".to_string(),
                estimated_tokens: 600,
            })
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-per-run-budget-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const ALPHA: u64 = 1;\npub const BETA: u64 = 2;\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guide.md"),
        concat!(
            "# Guide\n\n",
            "Claim one references `crates/vox-demo/src/lib.rs` for alpha configuration.\n",
            "Claim two references `crates/vox-demo/src/lib.rs` for beta configuration.\n",
            "Claim three references `crates/vox-demo/src/lib.rs` for gamma defaults.\n",
            "Claim four references `crates/vox-demo/src/lib.rs` for delta limits.\n",
        ),
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let preseeded = LlmVerifyCache {
        entries: BTreeMap::new(),
        cache_hits: 0,
        cache_misses: 0,
        tokens_spent: 60_000,
    };
    fs::write(
        &cache_path,
        serde_json::to_string_pretty(&preseeded).unwrap(),
    )
    .unwrap();

    let judge = CountingJudge {
        calls: AtomicUsize::new(0),
    };
    let updated = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 1_000,
            max_claims_per_run: 10,
        },
        None,
        Some(&judge),
    )
    .expect("advisory verification with persisted cache");

    assert_eq!(
        judge.calls.load(Ordering::SeqCst),
        2,
        "prior cumulative tokens must not starve the run, and per-run ceiling (1000) must stop after 2 claims (1200 tokens)"
    );
    assert_eq!(updated.entries.len(), 2);
    assert_eq!(updated.tokens_spent, 61_200);

    let saved: LlmVerifyCache =
        serde_json::from_str(&fs::read_to_string(&cache_path).unwrap()).unwrap();
    assert_eq!(saved.tokens_spent, 61_200);
}

#[test]
fn advisory_verification_does_not_freeze_failed_judge_claims_and_skips_clean_rewrite() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct FailingJudge {
        calls: AtomicUsize,
    }
    impl ClaimEntailmentJudge for FailingJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            None
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-failed-judge-and-dirty-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const TIMEOUT_SECS: u64 = 45;\n",
    )
    .unwrap();
    let doc_rel = "docs/src/architecture/demo.md";
    let doc_path = root.join(doc_rel);
    fs::write(
        &doc_path,
        "The default timeout is defined in `crates/vox-demo/src/lib.rs` as 45s.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let failing = FailingJudge {
        calls: AtomicUsize::new(0),
    };
    let after_fail = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&failing),
    )
    .expect("failing judge run");
    assert_eq!(failing.calls.load(Ordering::SeqCst), 1);
    assert!(
        after_fail.entries.is_empty(),
        "failed/secretless judge fallback Uncertain must not be permanently cached"
    );

    // Even if a pre-existing cache file already recorded a failed-judge Uncertain entry,
    // a working judge must retry and upgrade it.
    let mut legacy_fail_cache = LlmVerifyCache::default();
    let mut sym_hashes = BTreeMap::new();
    if let Ok(h) = super::super::hasher::hash_anchor(&root, "crates/vox-demo/src/lib.rs") {
        sym_hashes.insert("crates/vox-demo/src/lib.rs".to_string(), h);
    }
    let claim = extract_claim_candidates(
        doc_rel,
        "The default timeout is defined in `crates/vox-demo/src/lib.rs` as 45s.\n",
        &sym_hashes,
    )
    .into_iter()
    .next()
    .unwrap();
    legacy_fail_cache.insert(
        &claim,
        DocClaimVerdict {
            doc_path: doc_rel.to_string(),
            line: 1,
            verdict: ClaimVerdictKind::Uncertain,
            evidence_citations: vec!["[crates/vox-demo/src/lib.rs:L1-L1]".to_string()],
            rationale:
                "anchors resolve to real files/crates; entailment judge gave no usable verdict"
                    .to_string(),
            estimated_tokens: 0,
        },
    );
    fs::write(
        &cache_path,
        serde_json::to_string_pretty(&legacy_fail_cache).unwrap(),
    )
    .unwrap();

    let working = FixedJudge(ClaimVerdictKind::Verified);
    let upgraded = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&working),
    )
    .expect("working judge retries failed-judge Uncertain entry");
    assert_eq!(upgraded.entries.len(), 1);
    assert_eq!(
        upgraded.entries.values().next().unwrap().verdict,
        ClaimVerdictKind::Verified
    );

    // Second run with 0 newly judged claims must leave llm-verify-cache.v1.json byte-identical.
    let bytes_before = fs::read(&cache_path).unwrap();
    let _rerun = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&working),
    )
    .expect("idempotent second run");
    let bytes_after = fs::read(&cache_path).unwrap();
    assert_eq!(
        bytes_before, bytes_after,
        "second run with 0 newly judged claims must leave llm-verify-cache.v1.json byte-identical"
    );
}

#[test]
fn advisory_verification_max_tokens_zero_halts_immediately_with_zero_judge_calls() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct CountingJudge {
        calls: AtomicUsize,
    }
    impl ClaimEntailmentJudge for CountingJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Some(super::super::llm_verifier::JudgeOutput {
                verdict: ClaimVerdictKind::Verified,
                rationale: "ok".to_string(),
                estimated_tokens: 10,
            })
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-zero-token-budget-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const ALPHA: u64 = 1;\n",
    )
    .unwrap();
    let doc_path = root.join("docs/src/guide.md");
    fs::write(
        &doc_path,
        "Claim one references `crates/vox-demo/src/lib.rs` for alpha configuration.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let judge = CountingJudge {
        calls: AtomicUsize::new(0),
    };
    let cache = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 0,
            max_claims_per_run: 10,
        },
        Some(std::slice::from_ref(&doc_path)),
        Some(&judge),
    )
    .expect("zero-token budget run");

    assert_eq!(
        judge.calls.load(Ordering::SeqCst),
        0,
        "max_tokens_per_run: 0 must execute 0 judge calls"
    );
    assert!(cache.entries.is_empty());
}

#[test]
fn advisory_verifier_skips_frontmatter_and_inherits_relevant_code_anchors_for_anchorless_prose() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct VerifiedStubJudge {
        calls: AtomicUsize,
    }
    impl ClaimEntailmentJudge for VerifiedStubJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if evidence
                .iter()
                .any(|e| e.citation.contains("crates/demo/src/lib.rs:L"))
            {
                Some(super::super::llm_verifier::JudgeOutput {
                    verdict: ClaimVerdictKind::Verified,
                    rationale: "Matches validate_token".to_string(),
                    estimated_tokens: 12,
                })
            } else {
                None
            }
        }
    }

    let root =
        std::env::temp_dir().join(format!("vox-nli02-anchor-inherit-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/reference")).unwrap();
    fs::write(
        root.join("crates/demo/Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/demo/src/lib.rs"),
        "/// Checks token validity.\npub fn validate_token(tok: &str) -> bool {\n    !tok.is_empty()\n}\n",
    )
    .unwrap();
    let doc_path = root.join("docs/src/reference/auth.md");
    fs::write(
        &doc_path,
        concat!(
            "---\n",
            "title: \"Auth\"\n",
            "code_anchors:\n",
            "  - \"crates/demo/src/lib.rs#validate_token\"\n",
            "---\n\n",
            "# Auth\n\n",
            "<!-- openwiki:auto:start id=\"skip-me\" -->\n",
            "Generated text referencing validate_token must be skipped.\n",
            "<!-- openwiki:auto:end -->\n\n",
            "Unrelated introductory overview sentence with no overlap.\n\n",
            "The validate_token helper rejects empty strings.\n"
        ),
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let judge = VerifiedStubJudge {
        calls: AtomicUsize::new(0),
    };
    let cache = run_advisory_claim_verification_with_judge(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 10,
        },
        Some(std::slice::from_ref(&doc_path)),
        Some(&judge),
    )
    .expect("advisory verify ok");

    assert_eq!(
        judge.calls.load(Ordering::SeqCst),
        1,
        "only the lexically overlapping prose claim outside frontmatter/auto-region should hit the judge"
    );
    let entry = cache.entries.values().next().expect("cached verdict");
    assert_eq!(entry.verdict, ClaimVerdictKind::Verified);
    assert!(
        entry
            .evidence_citations
            .iter()
            .any(|c| c.contains("crates/demo/src/lib.rs:L")),
        "{:?}",
        entry.evidence_citations
    );
    assert_eq!(entry.line, 15, "must skip frontmatter and auto region");
    let _ = fs::remove_dir_all(&root);
}
