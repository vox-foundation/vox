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
fn plan_or_update_batch_draft_pr_holds_many_pages_and_drops_invalid_ones() {
    let mut ledger = BotMetricsLedger::default();
    let batch = [
        valid_patch("architecture", "docs/src/architecture/db.md"),
        valid_patch("architecture", "docs/src/architecture/x.generated.md"),
        valid_patch("architecture", "docs/src/architecture/mcp.md"),
    ];
    let pr = ledger
        .plan_or_update_batch_draft_pr("architecture", &batch)
        .unwrap()
        .unwrap();
    assert_eq!(
        pr.modified_paths,
        [
            "docs/src/architecture/db.md",
            "docs/src/architecture/mcp.md"
        ]
    );
    assert!(pr.is_draft && !pr.auto_merge);
    assert!(pr.title.contains("2 pages"), "{}", pr.title);
    assert!(pr.body.contains("docs/src/architecture/mcp.md"));
    assert_eq!(ledger.discarded_candidates, 1);
    assert_eq!(ledger.open_draft_branches.len(), 1);
    assert!(
        ledger
            .plan_or_update_batch_draft_pr("architecture", &batch[1..2])
            .is_err()
    );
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
fn validate_bot_subsystem_slug_and_crlf_frontmatter_align_with_scope_gates() {
    assert_eq!(validate_bot_subsystem_slug("cli-audit"), Ok(()));
    assert!(matches!(
        validate_bot_subsystem_slug(""),
        Err(BotPatchRejection::OutOfScopePath(_))
    ));
    assert!(matches!(
        validate_bot_subsystem_slug("Upper_Case"),
        Err(BotPatchRejection::OutOfScopePath(_))
    ));
    assert!(matches!(
        validate_bot_subsystem_slug(&"a".repeat(49)),
        Err(BotPatchRejection::OutOfScopePath(_))
    ));

    let mut bad_sub = valid_patch("Bad_Slug", "docs/src/architecture/db.md");
    assert!(matches!(
        validate_bot_patch_scope_and_gates(&bad_sub),
        Err(BotPatchRejection::OutOfScopePath(_))
    ));

    bad_sub.subsystem = "db".to_string();
    bad_sub.updated_markdown =
        "---\r\ntitle: \"DB\"\r\n---\r\n\r\n# DB\r\n\r\nUpdated body.\r\n".to_string();
    assert_eq!(validate_bot_patch_scope_and_gates(&bad_sub), Ok(()));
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
        ..Default::default()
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
    let claim = extract_doc_claims_at_head(
        &root,
        &GroundTruthRegistry::load(&root).unwrap(),
        doc_rel,
        "The default timeout is defined in `crates/vox-demo/src/lib.rs` as 45s.\n",
        &mut std::collections::HashMap::new(),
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

#[test]
fn advisory_verification_three_tier_ordering_and_round_robin_cursor_wrap() {
    use std::sync::Mutex;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct RecordingJudge {
        seen_docs: Mutex<Vec<String>>,
    }
    impl ClaimEntailmentJudge for RecordingJudge {
        fn judge(
            &self,
            claim: &super::super::llm_verifier::DocClaimCandidate,
            evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            assert!(!evidence.is_empty());
            self.seen_docs.lock().unwrap().push(claim.doc_path.clone());
            Some(super::super::llm_verifier::JudgeOutput {
                verdict: ClaimVerdictKind::Verified,
                rationale: "verified".to_string(),
                estimated_tokens: 10,
            })
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-three-tier-rr-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/guides")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const LIMIT: u64 = 10;\n",
    )
    .unwrap();

    for (name, claim_label) in [
        ("a_doc.md", "alpha"),
        ("b_doc.md", "beta"),
        ("c_doc.md", "gamma"),
        ("z_stale.md", "zeta"),
    ] {
        fs::write(
            root.join("docs/src/guides").join(name),
            format!("The {claim_label} limit is defined in `crates/vox-demo/src/lib.rs`.\n"),
        )
        .unwrap();
    }

    let cache_path = root.join("llm-verify-cache.v1.json");
    let mut staleness_priorities = BTreeMap::new();
    staleness_priorities.insert("docs/src/guides/z_stale.md".to_string(), 900);
    let opts = VerifyRunOptions {
        since_commit: None,
        staleness_priorities,
        merge_cache_from: None,
    };

    // Run 1: max 2 claims -> Tier 1 (`z_stale.md`) runs first despite sorting last, then Tier 2 `a_doc.md`.
    let judge1 = RecordingJudge {
        seen_docs: Mutex::new(Vec::new()),
    };
    let r1 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 2,
        },
        None,
        Some(&judge1),
        &opts,
    )
    .expect("run 1");
    assert_eq!(
        *judge1.seen_docs.lock().unwrap(),
        vec![
            "docs/src/guides/z_stale.md".to_string(),
            "docs/src/guides/a_doc.md".to_string(),
        ]
    );
    assert_eq!(
        r1.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/a_doc.md")
    );

    // Run 2: max 1 claim -> z_stale is cached; Tier 2 starts strictly after `a_doc.md` -> `b_doc.md`.
    let judge2 = RecordingJudge {
        seen_docs: Mutex::new(Vec::new()),
    };
    let r2 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 1,
        },
        None,
        Some(&judge2),
        &opts,
    )
    .expect("run 2");
    assert_eq!(
        *judge2.seen_docs.lock().unwrap(),
        vec!["docs/src/guides/b_doc.md".to_string()]
    );
    assert_eq!(
        r2.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/b_doc.md")
    );

    // Run 3: max 1 claim -> advances to `c_doc.md`.
    let judge3 = RecordingJudge {
        seen_docs: Mutex::new(Vec::new()),
    };
    let r3 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 1,
        },
        None,
        Some(&judge3),
        &opts,
    )
    .expect("run 3");
    assert_eq!(
        *judge3.seen_docs.lock().unwrap(),
        vec!["docs/src/guides/c_doc.md".to_string()]
    );
    assert_eq!(
        r3.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/c_doc.md")
    );

    // Edit `a_doc.md` so its claim is uncached, then Run 4 wraps from `c_doc.md` back to `a_doc.md`.
    fs::write(
        root.join("docs/src/guides/a_doc.md"),
        "The updated alpha limit is defined in `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    let judge4 = RecordingJudge {
        seen_docs: Mutex::new(Vec::new()),
    };
    let r4 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 1,
        },
        None,
        Some(&judge4),
        &opts,
    )
    .expect("run 4");
    assert_eq!(
        *judge4.seen_docs.lock().unwrap(),
        vec!["docs/src/guides/a_doc.md".to_string()]
    );
    assert_eq!(
        r4.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/a_doc.md")
    );
}

/// Most nights the changed code touches nearly every page. Each run must still go on where the
/// last one stopped instead of judging the first pages again.
#[test]
fn a_run_continues_through_pages_hit_by_changed_code() {
    struct Judge;
    impl ClaimEntailmentJudge for Judge {
        fn judge(
            &self,
            _: &super::super::llm_verifier::DocClaimCandidate,
            _: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            Some(super::super::llm_verifier::JudgeOutput {
                verdict: ClaimVerdictKind::Verified,
                rationale: "ok".to_string(),
                estimated_tokens: 10,
            })
        }
    }
    let root = std::env::temp_dir().join(format!("vox-tier0-rotation-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/guides")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    for name in ["a", "b", "c"] {
        fs::write(
            root.join(format!("docs/src/guides/{name}.md")),
            format!("---\ncode_anchors:\n  - crates/vox-demo/src/lib.rs\n---\n\nPage {name} uses `crates/vox-demo/src/lib.rs`.\n"),
        )
        .unwrap();
    }
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q"]);
    let mut visited = Vec::new();
    for night in 0..4 {
        // The code every page is about changes before each run, so every verdict goes stale.
        fs::write(
            root.join("crates/vox-demo/src/lib.rs"),
            format!("pub const LIMIT: u64 = {night};\n"),
        )
        .unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-qm", "change"]);
        if night == 0 {
            continue;
        }
        let report = run_advisory_claim_verification_with_options(
            &root,
            &root.join("target-cache.json"),
            DocVerifyBudget {
                max_tokens_per_run: 5_000,
                max_claims_per_run: 1,
            },
            None,
            Some(&Judge),
            &VerifyRunOptions {
                since_commit: Some("HEAD~1".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.tier0_blast_docs, 3, "every page counts as affected");
        visited.push(report.cache.round_robin_cursor.unwrap());
    }
    assert_eq!(
        visited,
        ["a", "b", "c"].map(|n| format!("docs/src/guides/{n}.md"))
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn advisory_verification_freezes_round_robin_cursor_on_provider_outage() {
    use crate::claims::llm_verifier::JudgeFailureKind;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct OutageJudge(JudgeFailureKind);
    impl ClaimEntailmentJudge for OutageJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            None
        }

        fn judge_detailed(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Result<super::super::llm_verifier::JudgeOutput, JudgeFailureKind> {
            Err(self.0)
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-outage-cursor-freeze-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/guides")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const LIMIT: u64 = 10;\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guides/a.md"),
        "Claim A uses `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guides/b.md"),
        "Claim B uses `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let preseeded = LlmVerifyCache {
        schema_version: crate::claims::llm_verifier::JUDGE_CACHE_SCHEMA_VERSION,
        round_robin_cursor: Some("docs/src/guides/a.md".to_string()),
        ..Default::default()
    };
    fs::write(
        &cache_path,
        serde_json::to_string_pretty(&preseeded).unwrap(),
    )
    .unwrap();

    let http_outage = OutageJudge(JudgeFailureKind::HttpError);
    let report = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        None,
        Some(&http_outage),
        &VerifyRunOptions::default(),
    )
    .expect("outage run completes");
    assert_eq!(report.diagnostics.http_error, 2);
    assert_eq!(
        report.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/a.md"),
        "provider outage must freeze round_robin_cursor at prior position"
    );

    let timeout_outage = OutageJudge(JudgeFailureKind::Timeout);
    let report_to = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        None,
        Some(&timeout_outage),
        &VerifyRunOptions::default(),
    )
    .expect("timeout run completes");
    assert_eq!(report_to.diagnostics.timeout, 2);
    assert_eq!(
        report_to.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/a.md"),
        "timeout outage must also freeze round_robin_cursor"
    );
}

#[test]
fn advisory_verification_dead_claim_gc_purges_removed_and_edited_claims_while_keeping_live_ones() {
    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-dead-claim-gc-{}",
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
        "pub const LIMIT: u64 = 10;\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/a.md"),
        "Stable claim one in `crates/vox-demo/src/lib.rs`.\nEditable claim two in `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/b.md"),
        "Removable claim three in `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let judge = FixedJudge(ClaimVerdictKind::Verified);
    let r1 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        None,
        Some(&judge),
        &VerifyRunOptions::default(),
    )
    .expect("initial full scan");
    assert_eq!(r1.cache.entries.len(), 3);
    assert_eq!(r1.gc_purged_entries, 0);

    // Edit claim two in `a.md` and remove `b.md`.
    fs::write(
        root.join("docs/src/a.md"),
        "Stable claim one in `crates/vox-demo/src/lib.rs`.\nEdited claim two now different in `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    fs::remove_file(root.join("docs/src/b.md")).unwrap();

    // Run unfiltered full scan with 0 claim budget: dead claims must still be GC'd while live claim one stays!
    let r2 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget {
            max_tokens_per_run: 5_000,
            max_claims_per_run: 0,
        },
        None,
        Some(&judge),
        &VerifyRunOptions::default(),
    )
    .expect("gc full scan");
    assert_eq!(r2.gc_purged_entries, 2);
    assert_eq!(r2.cache.entries.len(), 1);
}

#[test]
fn llm_verify_cache_load_bounded_fails_closed_on_corrupt_json_and_excess_entries() {
    use crate::claims::llm_verifier::{JUDGE_CACHE_SCHEMA_VERSION, MAX_VERIFY_CACHE_ENTRIES};

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-bounded-cache-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());
    fs::create_dir_all(&root).unwrap();

    // Missing file returns empty schema-v2 cache.
    let missing = root.join("missing.json");
    let fresh = LlmVerifyCache::load_bounded(&missing).expect("missing cache returns default");
    assert_eq!(fresh.schema_version, JUDGE_CACHE_SCHEMA_VERSION);
    assert!(fresh.entries.is_empty());

    // Corrupt JSON fails closed.
    let corrupt = root.join("corrupt.json");
    fs::write(&corrupt, "{ not valid json").unwrap();
    let corrupt_err = LlmVerifyCache::load_bounded(&corrupt)
        .expect_err("corrupt JSON must fail closed")
        .to_string();
    assert!(corrupt_err.contains("parse"), "{corrupt_err}");

    // Excessive entries (> MAX_VERIFY_CACHE_ENTRIES = 20_000) fails closed.
    let too_many = root.join("too-many.json");
    let mut json = String::with_capacity(2_600_000);
    json.push_str(
        "{\"schema_version\":2,\"cache_hits\":0,\"cache_misses\":0,\"tokens_spent\":0,\"entries\":{",
    );
    for i in 0..=MAX_VERIFY_CACHE_ENTRIES {
        if i > 0 {
            json.push(',');
        }
        use std::fmt::Write as _;
        let _ = write!(
            json,
            "\"k{i}\":{{\"doc_path\":\"a\",\"line\":1,\"verdict\":\"uncertain\",\"evidence_citations\":[],\"rationale\":\"\",\"estimated_tokens\":0}}"
        );
    }
    json.push_str("}}");
    fs::write(&too_many, &json).unwrap();
    let entries_err = LlmVerifyCache::load_bounded(&too_many)
        .expect_err("cache with 20_001 entries must fail closed")
        .to_string();
    assert!(
        entries_err.contains("MAX_VERIFY_CACHE_ENTRIES"),
        "{entries_err}"
    );
}

#[test]
fn advisory_verification_filter_paths_skips_archive_generated_and_outside_docs_src() {
    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root =
        std::env::temp_dir().join(format!("vox-self-heal-filter-paths-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/archive")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const LIMIT: u64 = 10;\n",
    )
    .unwrap();

    let active = root.join("docs/src/active.md");
    let archived = root.join("docs/src/archive/old.md");
    let generated = root.join("docs/src/api.generated.md");
    let outside = root.join("README.md");
    let non_md = root.join("docs/src/notes.txt");
    for p in [&active, &archived, &generated, &outside, &non_md] {
        fs::write(p, "The limit lives in `crates/vox-demo/src/lib.rs`.\n").unwrap();
    }

    let cache_path = root.join("llm-verify-cache.v1.json");
    let judge = FixedJudge(ClaimVerdictKind::Verified);
    let report = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(&[active, archived, generated, outside, non_md]),
        Some(&judge),
        &VerifyRunOptions::default(),
    )
    .expect("filtered run");

    assert_eq!(report.evaluated_claims, 1);
    assert_eq!(report.cache.entries.len(), 1);
    let only = report.cache.entries.values().next().unwrap();
    assert_eq!(only.doc_path, "docs/src/active.md");
}

#[test]
fn build_doc_symbol_span_hashes_folds_one_hop_callee_evidence_and_invalidates_on_edit() {
    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root =
        std::env::temp_dir().join(format!("vox-self-heal-one-hop-hash-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-hop/src")).unwrap();
    fs::write(
        root.join("crates/vox-hop/Cargo.toml"),
        "[package]\nname = \"vox-hop\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let lib_rs = root.join("crates/vox-hop/src/lib.rs");
    fs::write(
        &lib_rs,
        "pub fn callee_helper(x: u32) -> u32 {\n    x + 1\n}\n\npub fn entry_fn(x: u32) -> u32 {\n    callee_helper(x)\n}\n",
    )
    .unwrap();

    let md = "The `vox_hop::entry_fn` function computes the incremented value.\n";
    let reg1 = GroundTruthRegistry::load(&root).expect("reg1");
    let mut memo1 = std::collections::HashMap::new();
    let (h1, _) = build_doc_symbol_span_hashes(&root, &reg1, md, &mut memo1);
    let claims1 = extract_doc_claims_at_head(&root, &reg1, "docs/src/hop.md", md, &mut memo1);
    assert_eq!(claims1.len(), 1);

    // Edit only the 1-hop callee body; entry_fn itself is untouched.
    fs::write(
        &lib_rs,
        "pub fn callee_helper(x: u32) -> u32 {\n    x + 99\n}\n\npub fn entry_fn(x: u32) -> u32 {\n    callee_helper(x)\n}\n",
    )
    .unwrap();
    let reg2 = GroundTruthRegistry::load(&root).expect("reg2");
    let mut memo2 = std::collections::HashMap::new();
    let (h2, _) = build_doc_symbol_span_hashes(&root, &reg2, md, &mut memo2);
    let claims2 = extract_doc_claims_at_head(&root, &reg2, "docs/src/hop.md", md, &mut memo2);

    assert_ne!(
        h1.get("vox_hop::entry_fn"),
        h2.get("vox_hop::entry_fn"),
        "editing 1-hop callee must invalidate folded symbol span hash"
    );
    assert_ne!(
        LlmVerifyCache::key_for_claim(&claims1[0]),
        LlmVerifyCache::key_for_claim(&claims2[0])
    );

    // Also exercise verify_claim_grounded_detailed directly.
    let (verdict, failure) = verify_claim_grounded_detailed(&root, &reg2, &claims2[0], None);
    assert_eq!(verdict.verdict, ClaimVerdictKind::Uncertain);
    assert!(failure.is_none());
}

#[test]
fn advisory_verification_updates_cached_entry_line_on_line_shift_cache_hit() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct CountingDriftedJudge {
        calls: AtomicUsize,
    }
    impl ClaimEntailmentJudge for CountingDriftedJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            assert!(!evidence.is_empty());
            self.calls.fetch_add(1, Ordering::SeqCst);
            Some(super::super::llm_verifier::JudgeOutput {
                verdict: ClaimVerdictKind::Drifted,
                rationale: "drifted timeout".to_string(),
                estimated_tokens: 15,
            })
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-line-drift-cache-hit-{}",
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
        "pub const TIMEOUT_SECS: u64 = 45;\n",
    )
    .unwrap();
    let doc_path = root.join("docs/src/guide.md");
    fs::write(
        &doc_path,
        "The timeout in `crates/vox-demo/src/lib.rs` is 30s.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let judge = CountingDriftedJudge {
        calls: AtomicUsize::new(0),
    };
    let r1 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&judge),
        &VerifyRunOptions::default(),
    )
    .expect("first run");
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
    assert_eq!(r1.cache.entries.values().next().unwrap().line, 1);

    // Shift the unchanged claim down by 3 lines without modifying the claim text or code.
    fs::write(
        &doc_path,
        "# Guide\n\nIntro paragraph.\nThe timeout in `crates/vox-demo/src/lib.rs` is 30s.\n",
    )
    .unwrap();

    let r2 = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        Some(std::slice::from_ref(&doc_path)),
        Some(&judge),
        &VerifyRunOptions::default(),
    )
    .expect("second run");
    assert_eq!(
        judge.calls.load(Ordering::SeqCst),
        1,
        "unchanged claim must hit cache without invoking judge"
    );
    let entry = r2.cache.entries.values().next().unwrap();
    assert_eq!(entry.verdict, ClaimVerdictKind::Drifted);
    assert_eq!(
        entry.line, 4,
        "cache hit must update entry.line when claim shifts lines"
    );
    let persisted = LlmVerifyCache::load_bounded(&cache_path).expect("load persisted cache");
    assert_eq!(persisted.entries.values().next().unwrap().line, 4);
}

#[test]
fn advisory_verification_partial_outage_does_not_advance_cursor_past_failed_doc() {
    use crate::claims::llm_verifier::JudgeFailureKind;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct PartialOutageJudge;
    impl ClaimEntailmentJudge for PartialOutageJudge {
        fn judge(
            &self,
            _claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Option<super::super::llm_verifier::JudgeOutput> {
            None
        }

        fn judge_detailed(
            &self,
            claim: &super::super::llm_verifier::DocClaimCandidate,
            _evidence: &[EvidenceSpan],
        ) -> Result<super::super::llm_verifier::JudgeOutput, JudgeFailureKind> {
            if claim.doc_path.ends_with("/a.md") {
                Ok(super::super::llm_verifier::JudgeOutput {
                    verdict: ClaimVerdictKind::Verified,
                    rationale: "doc A ok".to_string(),
                    estimated_tokens: 10,
                })
            } else {
                Err(JudgeFailureKind::HttpError)
            }
        }
    }

    let root = std::env::temp_dir().join(format!(
        "vox-self-heal-partial-outage-cursor-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let _guard = TempDirGuard(root.clone());

    fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
    fs::create_dir_all(root.join("docs/src/guides")).unwrap();
    fs::write(
        root.join("crates/vox-demo/Cargo.toml"),
        "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("crates/vox-demo/src/lib.rs"),
        "pub const LIMIT: u64 = 10;\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guides/a.md"),
        "Doc A uses `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guides/b.md"),
        "Doc B uses `crates/vox-demo/src/lib.rs`.\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/src/guides/c.md"),
        "# Doc C\n\nPure prose without anchored claims.\n",
    )
    .unwrap();

    let cache_path = root.join("llm-verify-cache.v1.json");
    let report = run_advisory_claim_verification_with_options(
        &root,
        &cache_path,
        DocVerifyBudget::default(),
        None,
        Some(&PartialOutageJudge),
        &VerifyRunOptions::default(),
    )
    .expect("partial outage run");

    assert_eq!(report.diagnostics.http_error, 1);
    assert_eq!(
        report.cache.round_robin_cursor.as_deref(),
        Some("docs/src/guides/a.md"),
        "cursor must stop at doc A and never advance past failed doc B onto doc C"
    );
}

/// The healer once spent every nightly budget on dated records and claims with no evidence, so
/// it stayed silent while looking healthy. Runs on the real docs with a stand-in judge.
#[test]
fn healer_budget_goes_to_checkable_claims_on_current_pages() {
    use crate::claims::llm_verifier::{DocClaimCandidate, JudgeOutput};
    struct Unsure;
    impl ClaimEntailmentJudge for Unsure {
        fn judge(&self, _: &DocClaimCandidate, spans: &[EvidenceSpan]) -> Option<JudgeOutput> {
            assert!(!spans.is_empty());
            Some(JudgeOutput {
                verdict: ClaimVerdictKind::Uncertain,
                rationale: "stand-in".to_string(),
                estimated_tokens: 1,
            })
        }
    }
    let root = repo_root_for_tests();
    let cache = std::env::temp_dir().join(format!("vox-budget-{}.json", std::process::id()));
    let _ = fs::remove_file(&cache);
    let started = std::time::Instant::now();
    let report = run_advisory_claim_verification_with_options(
        root,
        &cache,
        DocVerifyBudget {
            max_claims_per_run: 40,
            max_tokens_per_run: 25_000,
        },
        None,
        Some(&Unsure),
        &VerifyRunOptions::default(),
    )
    .unwrap();
    let _ = fs::remove_file(&cache);
    let entries: Vec<_> = report.cache.entries.values().collect();
    let judged = entries.iter().filter(|v| v.estimated_tokens > 0).count();
    println!(
        "judged {judged} of {} claims seen in {:?}",
        entries.len(),
        started.elapsed()
    );
    // Claims with the same text and evidence share one entry.
    assert!(judged >= 30, "only {judged} claims reached the judge");
    for v in entries {
        assert!(
            crate::pipeline::openwiki_heal::is_autofix_eligible_path(&v.doc_path),
            "{}",
            v.doc_path
        );
    }
}
