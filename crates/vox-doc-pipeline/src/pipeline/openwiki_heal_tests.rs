use super::*;
use crate::pipeline::openwiki_polyglot::openwiki_init;

fn setup_polyglot_fixture(name: &str) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("vox-openwiki-heal-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"heal-svc\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "/// Authenticate user session.\npub fn verify_session(token: &str) -> bool {\n    !token.is_empty()\n}\n",
    )
    .unwrap();
    openwiki_init(&root, None).expect("init openwiki");
    root
}

#[test]
fn tier1_blast_radius_heals_signature_and_shifted_line_anchors_without_llm() {
    let root = setup_polyglot_fixture("tier1");

    // Add human prose containing a valid #L2-L4 anchor to interfaces-and-apis.md
    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let api_rel = format!("{pages_rel}/interfaces-and-apis.md");
    let api_doc_path = root.join(&api_rel);
    let mut md = fs::read_to_string(&api_doc_path).unwrap();
    md.push_str("\nCustom human note pointing to [`verify_session`](../../src/lib.rs#L2-L4).\n");
    fs::write(&api_doc_path, &md).unwrap();

    // Mutate src/lib.rs: insert header comments so verify_session shifts lines & changes signature
    fs::write(
        root.join("src/lib.rs"),
        "// Header 1\n// Header 2\n// Header 3\n// Header 4\n/// Authenticate user session v2.\npub fn verify_session(token: &str, strict: bool) -> bool {\n    strict && !token.is_empty()\n}\n",
    )
    .unwrap();

    let report = heal_tier1_deterministic(&root, &["src/lib.rs".to_string()], true, None)
        .expect("tier1 heal");

    assert_eq!(report.llm_calls, 0);
    assert!(
        report
            .blast_radius
            .impacted_docs
            .iter()
            .any(|d| d.doc_path == api_rel),
        "{:?}",
        report.blast_radius
    );
    assert!(report.repaired_anchors >= 1, "{report:?}");

    let healed = fs::read_to_string(&api_doc_path).unwrap();
    assert!(
        healed.contains("verify_session(token: &str, strict: bool)"),
        "{healed}"
    );
    assert!(healed.contains("../../src/lib.rs#L6-L8"), "{healed}");
    assert!(healed.contains("Custom human note pointing to"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tier2_four_gates_accepts_grounded_patch_and_rejects_violations() {
    let root = setup_polyglot_fixture("tier2");
    let rel_doc_owned = format!(
        "{}/interfaces-and-apis.md",
        crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root)
    );
    let rel_doc = rel_doc_owned.as_str();

    let mut ledger = BotMetricsLedger::default();
    let candidate = synthesize_grounded_prose_patch(
        &root,
        rel_doc,
        "verify_session",
        "Returns true only for non-empty tokens.",
        "[src/lib.rs:L2-L4]",
        None,
        &mut ledger,
    )
    .expect("synthesize");
    assert!(candidate.gate_report.passed, "{:?}", candidate.gate_report);
    assert!(candidate.unified_diff.contains("verify_session"));

    // Demote negation / add retired symbol -> Gate 1 fails
    let orig = fs::read_to_string(root.join(rel_doc)).unwrap();
    let bad_retired = orig.replace(
        "## Human Architecture Notes",
        "## Human Architecture Notes\nProbeOnlyExecutor",
    );
    let bad_gate1 = verify_tier2_candidate_four_gates(
        &root,
        rel_doc,
        &orig,
        &bad_retired,
        &["[src/lib.rs:L2-L4]".to_string()],
    );
    assert!(!bad_gate1.rewrite_guard_passed);
    assert!(!bad_gate1.passed);

    // Inject legacy mermaid -> Gate 3 fails
    let bad_mermaid = format!("{orig}\n```mermaid\ngraph TD\nA-->B\n```\n");
    let bad_gate3 = verify_tier2_candidate_four_gates(
        &root,
        rel_doc,
        &orig,
        &bad_mermaid,
        &["[src/lib.rs:L2-L4]".to_string()],
    );
    assert!(!bad_gate3.diagram_check_passed);
    assert!(!bad_gate3.passed);

    // Apply valid patch and test demote_doc_to_legacy
    apply_heal_patch_to_file(&root, rel_doc, &candidate.patched_markdown).expect("apply");
    let on_disk = fs::read_to_string(root.join(rel_doc)).unwrap();
    assert!(on_disk.contains("Returns true only for non-empty tokens."));

    let demoted = demote_doc_to_legacy(&root, rel_doc).expect("demote");
    assert!(demoted.contains("status: \"legacy\""));

    let demoted_target =
        demote_doc_to_legacy_with_target(&root, rel_doc, Some("docs/src/adr/045.md"))
            .expect("demote with target");
    assert!(demoted_target.contains("status: \"legacy\""));
    assert!(demoted_target.contains("superseded_by: \"docs/src/adr/045.md\""));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn line_scoped_fix_changes_exactly_one_token_on_one_line_and_is_gated() {
    let root = setup_polyglot_fixture("linefix");
    let rel_doc = format!(
        "{}/interfaces-and-apis.md",
        crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root)
    );
    let path = root.join(&rel_doc);
    let mut md = fs::read_to_string(&path).unwrap();
    md.push_str("\nUse `old_helper` for sessions.\nKeep this line as is.\n");
    fs::write(&path, &md).unwrap();
    let line_no = md
        .split('\n')
        .position(|l| l.contains("`old_helper`"))
        .unwrap()
        + 1;

    let c = synthesize_line_scoped_fix(
        &root,
        &rel_doc,
        line_no,
        "old_helper",
        "verify_session",
        "[src/lib.rs:L2-L4]",
    )
    .expect("fix");
    let before: Vec<&str> = md.split('\n').collect();
    let after: Vec<&str> = c.patched_markdown.split('\n').collect();
    assert_eq!(before.len(), after.len());
    let changed: Vec<usize> = (0..before.len())
        .filter(|i| before[*i] != after[*i])
        .collect();
    assert_eq!(
        changed,
        vec![line_no - 1],
        "only the target line may change"
    );
    assert!(after[line_no - 1].contains("`verify_session`"));
    assert!(c.unified_diff.contains("-Use `old_helper` for sessions."));
    assert!(c.gate_report.passed, "{:?}", c.gate_report);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        md,
        "planning must not write"
    );

    // Refuses to guess when the token is not on that line.
    assert!(
        synthesize_line_scoped_fix(
            &root,
            &rel_doc,
            line_no,
            "absent",
            "x",
            "[src/lib.rs:L2-L4]"
        )
        .is_err()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn auto_fix_only_trusts_exact_crate_renames_not_prefix_or_command_matches() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let registry = crate::claims::GroundTruthRegistry::load(root).expect("registry");
    assert_eq!(
        registry.exact_retired_crate_replacement("vox-pm"),
        Some("vox-package")
    );
    // Prefix extension of a retired name and a command containing it: never auto-fixed.
    assert_eq!(registry.exact_retired_crate_replacement("vox-dei-d"), None);
    assert_eq!(
        registry.exact_retired_crate_replacement("vox ci no-vox-dei-import"),
        None
    );
    // Ambiguous in the contract (HITL crate vs old orchestrator): not in the exact table.
    assert_eq!(registry.exact_retired_crate_replacement("vox-dei"), None);

    // And on the real corpus no planned fix may ever target those tokens.
    let doc = "docs/src/adr/022-orchestrator-bootstrap-and-daemon-boundaries.md";
    for c in plan_retired_symbol_fixes(root, &registry, doc).expect("plan") {
        assert!(!c.summary.contains("`vox-dei"), "{}", c.summary);
        assert!(!c.summary.contains("no-vox-dei-import"), "{}", c.summary);
    }
}

#[test]
fn autofix_never_targets_point_in_time_records() {
    for blocked in [
        "docs/src/adr/022-orchestrator-bootstrap-and-daemon-boundaries.md",
        "docs/src/reference/changelog.md",
        "docs/src/architecture/history/2026-04-core-ten-charter.md",
        "docs/src/architecture/2026-05-08-crate-org-followup-design.md",
        "docs/src/architecture/mac-hub-qwen3-quantization-pipeline-decision-2026-09-05.md",
        "docs/src/archive/x.md",
    ] {
        assert!(!is_autofix_eligible_path(blocked), "{blocked}");
    }
    for ok in [
        "docs/src/reference/populi.md",
        "docs/src/how-to/how-to-model-routing.md",
        "docs/src/architecture/where-things-live.md",
        "docs/src/architecture/model-orchestration-ssot-audit-2026.md",
    ] {
        assert!(is_autofix_eligible_path(ok), "{ok}");
    }
}

#[test]
fn retired_crate_rename_is_planned_as_one_gated_line_and_writes_nothing() {
    let real_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let registry = crate::claims::GroundTruthRegistry::load(real_root).expect("registry");

    let root = setup_polyglot_fixture("retired");
    // The replacement crate must exist for its manifest to serve as evidence.
    fs::create_dir_all(root.join("crates/vox-package")).unwrap();
    fs::write(
        root.join("crates/vox-package/Cargo.toml"),
        "[package]\nname = \"vox-package\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let rel_doc = format!(
        "{}/interfaces-and-apis.md",
        crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root)
    );
    let path = root.join(&rel_doc);
    let mut md = fs::read_to_string(&path).unwrap();
    md.push_str("\nBuild it with the `vox-pm` crate.\nAnd leave this line alone.\n");
    fs::write(&path, &md).unwrap();

    let plans = plan_retired_symbol_fixes(&root, &registry, &rel_doc).expect("plan");
    assert_eq!(plans.len(), 1, "{plans:?}");
    let c = &plans[0];
    let b: Vec<&str> = md.split('\n').collect();
    let a: Vec<&str> = c.patched_markdown.split('\n').collect();
    assert_eq!(a.len(), b.len());
    assert_eq!((0..a.len()).filter(|i| a[*i] != b[*i]).count(), 1);
    assert!(
        c.patched_markdown
            .contains("Build it with the `vox-package` crate.")
    );
    assert!(c.gate_report.passed, "{:?}", c.gate_report);
    assert!(
        c.evidence_citations
            .iter()
            .all(|e| !crate::claims::llm_verifier::is_doc_self_citation(&rel_doc, e))
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        md,
        "planning must not write"
    );

    // Applying writes exactly that one fix and is idempotent.
    let applied = apply_retired_symbol_fixes(&root, &registry, &rel_doc).expect("apply");
    assert_eq!(applied.len(), 1, "{applied:?}");
    assert!(
        apply_retired_symbol_fixes(&root, &registry, &rel_doc)
            .expect("re-apply")
            .is_empty()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tier1_heal_repairs_shifted_anchors_in_nested_subpages() {
    let root = setup_polyglot_fixture("nested-tier1");
    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let subpage_dir = root.join(&pages_rel).join("notes");
    fs::create_dir_all(&subpage_dir).unwrap();
    let subpage_file = subpage_dir.join("submodule.md");

    let subpage_rel = format!("{pages_rel}/notes/submodule.md");
    let md = String::from(
        "---\ntitle: \"Submodule\"\ndescription: \"Submodule reference.\"\ncategory: \"Architecture SSOTs\"\n---\n\n# Submodule\n\nCustom human note pointing to [`verify_session`](../../../src/lib.rs#L2-L4).\n",
    );
    fs::write(&subpage_file, &md).unwrap();

    // Mutate src/lib.rs to shift lines
    fs::write(
        root.join("src/lib.rs"),
        "// Line 1\n// Line 2\n// Line 3\n// Line 4\n/// Authenticate user session v2.\npub fn verify_session(token: &str, strict: bool) -> bool {\n    strict && !token.is_empty()\n}\n",
    )
    .unwrap();

    let report = heal_tier1_deterministic(&root, &["src/lib.rs".to_string()], true, None)
        .expect("tier1 heal on subpage");

    assert_eq!(report.llm_calls, 0);
    assert!(
        report.updated_pages.contains(&subpage_rel),
        "expected {subpage_rel} in updated_pages: {:?}",
        report.updated_pages
    );
    let repaired_text = fs::read_to_string(&subpage_file).unwrap();
    assert!(
        repaired_text.contains("#L6-L8"),
        "nested subpage anchor should be repaired to #L6-L8, got:\n{repaired_text}"
    );

    let _ = fs::remove_dir_all(&root);
}

struct DummyRewriter {
    replacement: String,
}

impl SectionProseRewriter for DummyRewriter {
    fn rewrite_section(
        &self,
        _doc_rel_path: &str,
        _section: &ProseSectionSlice,
        _evidence_citations: &[String],
        _evidence_spans: &[crate::claims::llm_verifier::EvidenceSpan],
    ) -> Option<String> {
        Some(self.replacement.clone())
    }
}

struct TestJudge(crate::claims::llm_verifier::ClaimVerdictKind);

impl crate::claims::llm_verifier::ClaimEntailmentJudge for TestJudge {
    fn judge(
        &self,
        _claim: &crate::claims::llm_verifier::DocClaimCandidate,
        _evidence: &[crate::claims::llm_verifier::EvidenceSpan],
    ) -> Option<crate::claims::llm_verifier::JudgeOutput> {
        Some(crate::claims::llm_verifier::JudgeOutput {
            verdict: self.0,
            rationale: "test judge verdict".to_string(),
            estimated_tokens: 10,
        })
    }
}

#[test]
fn synthesize_section_scoped_prose_heal_end_to_end() {
    let root = setup_polyglot_fixture("sec-prose");
    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let doc_rel = format!("{pages_rel}/interfaces-and-apis.md");
    let doc_path = root.join(&doc_rel);

    let mut doc_text = fs::read_to_string(&doc_path).unwrap();
    doc_text.push_str("\n## Custom Architecture Notes\n\nExisting claim paragraph with outdated fact.\n\nFollowing paragraph stays untouched.\n");
    fs::write(&doc_path, &doc_text).unwrap();

    let lines: Vec<&str> = doc_text.lines().collect();
    let claim_line = lines
        .iter()
        .position(|l| l.contains("Existing claim paragraph"))
        .unwrap()
        + 1;

    let sec =
        extract_enclosing_prose_section(&doc_text, claim_line).expect("extract enclosing section");
    assert!(
        sec.prose_text
            .contains("Existing claim paragraph with outdated fact.")
    );

    let rewriter = DummyRewriter {
        replacement: "Updated factual claim paragraph grounded in code evidence.".to_string(),
    };
    let cit = "[src/lib.rs:L1-L4]".to_string();
    let spans = vec![crate::claims::llm_verifier::EvidenceSpan {
        citation: cit.clone(),
        text: "pub fn verify_session(token: &str) -> bool".to_string(),
    }];

    // 1. Success with passing entailment judge
    let judge_pass = TestJudge(crate::claims::llm_verifier::ClaimVerdictKind::Verified);
    let candidate = synthesize_section_scoped_prose_heal(
        &root,
        &doc_rel,
        claim_line,
        std::slice::from_ref(&cit),
        &spans,
        &rewriter,
        Some(&judge_pass),
    )
    .expect("synthesize section scoped prose heal");

    assert!(candidate.gate_report.passed);
    assert!(
        candidate
            .patched_markdown
            .contains("Updated factual claim paragraph")
    );
    assert!(
        candidate
            .patched_markdown
            .contains("Following paragraph stays untouched.")
    );

    // 2. Failure when entailment judge returns Drifted
    let judge_fail = TestJudge(crate::claims::llm_verifier::ClaimVerdictKind::Drifted);
    let err = synthesize_section_scoped_prose_heal(
        &root,
        &doc_rel,
        claim_line,
        std::slice::from_ref(&cit),
        &spans,
        &rewriter,
        Some(&judge_fail),
    );
    assert!(
        err.is_err(),
        "must reject when entailment judge reports drifted"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn check_or_heal_git_diff_anchors_reports_drift_or_repairs_inplace() {
    let root = setup_polyglot_fixture("diff-anchors");

    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let api_rel = format!("{pages_rel}/interfaces-and-apis.md");
    let api_doc_path = root.join(&api_rel);
    let mut md = fs::read_to_string(&api_doc_path).unwrap();
    md.push_str("\nReference to [`verify_session`](../../src/lib.rs#L2-L4).\n");
    fs::write(&api_doc_path, &md).unwrap();

    // Shift verify_session line locations in src/lib.rs
    fs::write(
        root.join("src/lib.rs"),
        "// line 1\n// line 2\n// line 3\n// line 4\n/// Authenticate user session.\npub fn verify_session(token: &str) -> bool {\n    !token.is_empty()\n}\n",
    )
    .unwrap();

    let changed = vec!["src/lib.rs".to_string()];

    // 1. auto_heal = false -> returns actionable Err
    let check_res = check_or_heal_git_diff_anchors(&root, &changed, false);
    assert!(
        check_res.is_err(),
        "expected error when auto_heal is false and anchors shifted"
    );
    let err_msg = check_res.unwrap_err();
    assert!(
        err_msg.contains("Shifted code line anchor drift detected"),
        "{err_msg}"
    );
    assert!(err_msg.contains(&api_rel), "{err_msg}");

    // 2. auto_heal = true -> repairs anchors in-place with zero LLM calls
    let heal_res = check_or_heal_git_diff_anchors(&root, &changed, true);
    assert!(heal_res.is_ok(), "{:?}", heal_res);
    let healed_pages = heal_res.unwrap();
    assert_eq!(healed_pages, vec![api_rel.clone()]);

    let healed_content = fs::read_to_string(&api_doc_path).unwrap();
    assert!(
        healed_content.contains("../../src/lib.rs#L6-L8"),
        "anchor should be updated to shifted line range #L6-L8: {healed_content}"
    );

    // 3. Second check with auto_heal = false now passes cleanly
    let recheck = check_or_heal_git_diff_anchors(&root, &changed, false);
    assert!(recheck.is_ok(), "recheck should pass once healed");
    assert!(recheck.unwrap().is_empty());

    let _ = fs::remove_dir_all(&root);
}

fn write_valid_docs_src_page(root: &Path, rel: &str, title: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let content = format!(
        "---\n\
title: \"{title}\"\n\
description: \"Verified documentation page for {title}.\"\n\
category: \"Architecture SSOTs\"\n\
status: \"current\"\n\
topic: \"doc-pipeline\"\n\
domain: \"documentation\"\n\
authorship: \"llm-assisted\"\n\
authorship_model: \"claude-opus-4-6\"\n\
---\n\n\
# {title}\n\n\
<!-- kb:summary -->\n\
This documentation page describes the verified runtime contract for {title} in the Vox repository, covering how grounded evidence citations, automated prose patching, and deterministic pre-PR verification gates keep documentation synchronized with the underlying source implementation across workspace subsystems without manual drift or broken code references.\n\
<!-- /kb:summary -->\n\n\
## Human Architecture Notes\n\n\
Initial verified baseline notes.\n"
    );
    fs::write(&full, content).unwrap();
}

#[test]
fn synthesize_grounded_prose_patch_mutates_caller_ledger_enforces_three_pr_cap_and_updates_in_place()
 {
    let root = setup_polyglot_fixture("ledger-cap");
    for slug in ["sub-a", "sub-b", "sub-c", "sub-d"] {
        write_valid_docs_src_page(&root, &format!("docs/src/architecture/{slug}.md"), slug);
    }

    let mut ledger = BotMetricsLedger::default();
    assert!(!ledger.is_auto_paused());

    let c_a1 = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-a.md",
        "verify_session",
        "First grounded fact for sub-a.",
        "[src/lib.rs:L2-L4]",
        Some("sub-a"),
        &mut ledger,
    )
    .expect("sub-a #1");
    assert!(c_a1.gate_report.passed, "{:?}", c_a1.gate_report);
    assert!(c_a1.section_edit.is_none());
    let pr_a1 = c_a1.draft_pr.expect("sub-a #1 draft PR");
    assert!(!pr_a1.updated_in_place);
    assert!(pr_a1.is_draft);
    assert!(!pr_a1.auto_merge);

    // Second call for sub-a updates in place rather than opening a second branch
    let c_a2 = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-a.md",
        "verify_session",
        "Second grounded fact for sub-a.",
        "[src/lib.rs:L2-L4]",
        Some("sub-a"),
        &mut ledger,
    )
    .expect("sub-a #2");
    let pr_a2 = c_a2.draft_pr.expect("sub-a #2 draft PR");
    assert!(pr_a2.updated_in_place);
    assert_eq!(ledger.open_draft_branches.len(), 1);

    let c_b = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-b.md",
        "verify_session",
        "Grounded fact for sub-b.",
        "[src/lib.rs:L2-L4]",
        Some("sub-b"),
        &mut ledger,
    )
    .expect("sub-b");
    assert!(c_b.draft_pr.is_some());

    let c_c = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-c.md",
        "verify_session",
        "Grounded fact for sub-c.",
        "[src/lib.rs:L2-L4]",
        Some("sub-c"),
        &mut ledger,
    )
    .expect("sub-c");
    assert!(c_c.draft_pr.is_some());
    assert_eq!(ledger.open_draft_branches.len(), 3);

    // Fourth distinct subsystem must be capped to None
    let c_d = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-d.md",
        "verify_session",
        "Grounded fact for sub-d.",
        "[src/lib.rs:L2-L4]",
        Some("sub-d"),
        &mut ledger,
    )
    .expect("sub-d");
    assert!(c_d.draft_pr.is_none());
    assert_eq!(ledger.open_draft_branches.len(), 3);

    // Auto-paused ledger (accepted: 1, rejected: 4 -> 20% < 80% with total >= 5) yields None
    let mut paused_ledger = BotMetricsLedger {
        accepted_prs: 1,
        rejected_prs: 4,
        ..Default::default()
    };
    assert!(paused_ledger.is_auto_paused());
    let c_paused = synthesize_grounded_prose_patch(
        &root,
        "docs/src/architecture/sub-a.md",
        "verify_session",
        "Fact under paused ledger.",
        "[src/lib.rs:L2-L4]",
        Some("sub-a"),
        &mut paused_ledger,
    )
    .expect("paused");
    assert!(c_paused.draft_pr.is_none());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn section_and_line_scoped_heals_populate_section_edit_and_derive_doc_subsystem() {
    let root = setup_polyglot_fixture("section-edit-meta");
    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let doc_rel = format!("{pages_rel}/interfaces-and-apis.md");
    let doc_path = root.join(&doc_rel);

    let mut md = fs::read_to_string(&doc_path).unwrap();
    md.push_str(
        "\n## Section Edit Test\n\nUse `old_helper` here.\n\nFirst line of paragraph.\nSecond line of paragraph.\n",
    );
    fs::write(&doc_path, &md).unwrap();

    let lines: Vec<&str> = md.lines().collect();
    let old_helper_line = lines
        .iter()
        .position(|l| l.contains("`old_helper`"))
        .unwrap()
        + 1;
    let para_start_line = lines
        .iter()
        .position(|l| l.contains("First line of paragraph."))
        .unwrap()
        + 1;
    let para_end_line = para_start_line + 1;

    // 1. synthesize_line_scoped_fix populates exact 1-based single-line section_edit
    let line_cand = synthesize_line_scoped_fix(
        &root,
        &doc_rel,
        old_helper_line,
        "old_helper",
        "verify_session",
        "[src/lib.rs:L2-L4]",
    )
    .expect("line fix");
    assert_eq!(
        line_cand.section_edit,
        Some(Tier2SectionEdit {
            line_start: old_helper_line,
            line_end: old_helper_line,
            replacement_prose: "Use `verify_session` here.".to_string(),
        })
    );

    // 2. synthesize_section_scoped_prose_heal populates exact 1-based paragraph section_edit
    let rewriter = DummyRewriter {
        replacement: "Rewritten paragraph grounded in `verify_session`.".to_string(),
    };
    let cit = "[src/lib.rs:L2-L4]".to_string();
    let spans = vec![crate::claims::llm_verifier::EvidenceSpan {
        citation: cit.clone(),
        text: "pub fn verify_session(token: &str) -> bool".to_string(),
    }];
    let judge = TestJudge(crate::claims::llm_verifier::ClaimVerdictKind::Verified);
    let sec_cand = synthesize_section_scoped_prose_heal(
        &root,
        &doc_rel,
        para_start_line,
        std::slice::from_ref(&cit),
        &spans,
        &rewriter,
        Some(&judge),
    )
    .expect("section heal");
    assert_eq!(
        sec_cand.section_edit,
        Some(Tier2SectionEdit {
            line_start: para_start_line,
            line_end: para_end_line,
            replacement_prose: "Rewritten paragraph grounded in `verify_session`.".to_string(),
        })
    );

    // 3. derive_doc_subsystem produces deterministic lowercase [a-z0-9-] slug <= 48 chars without trailing '-'
    let slug =
        derive_doc_subsystem("docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md");
    assert!(!slug.is_empty());
    assert!(slug.len() <= 48, "slug too long: {slug}");
    assert!(!slug.ends_with('-'), "trailing hyphen in {slug}");
    assert!(!slug.starts_with('-'), "leading hyphen in {slug}");
    assert!(
        slug.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "invalid chars in {slug}"
    );
    assert_eq!(
        slug,
        derive_doc_subsystem("docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md")
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn derive_doc_subsystem_preserves_uniqueness_for_long_paths_sharing_48_char_prefix() {
    let a = "docs/src/architecture/very-long-shared-subsystem-documentation-guide-alpha.md";
    let b = "docs/src/architecture/very-long-shared-subsystem-documentation-guide-beta.md";
    let slug_a = derive_doc_subsystem(a);
    let slug_b = derive_doc_subsystem(b);
    assert_ne!(
        slug_a, slug_b,
        "long slugs with shared prefix must not collide"
    );
    for slug in [&slug_a, &slug_b] {
        assert!(slug.len() <= 48, "slug exceeds 48 chars: {slug}");
        assert!(
            !slug.starts_with('-') && !slug.ends_with('-'),
            "bad hyphens: {slug}"
        );
        assert!(
            slug.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "invalid chars: {slug}"
        );
        // Must end with `-<8 hex chars>`
        let suffix = slug.rsplit('-').next().unwrap_or("");
        assert_eq!(suffix.len(), 8, "expected 8-hex hash suffix in {slug}");
        assert!(
            suffix.chars().all(|c| c.is_ascii_hexdigit()),
            "expected hex suffix in {slug}"
        );
    }
    assert_eq!(slug_a, derive_doc_subsystem(a));
}

#[test]
fn extract_cited_numbers_from_evidence_jails_paths_against_escapes_absolute_and_symlinks() {
    let base = std::env::temp_dir().join(format!(
        "vox-openwiki-cited-nums-jail-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let repo = base.join("repo");
    let outside = base.join("outside.rs");
    fs::create_dir_all(repo.join("src")).unwrap();
    fs::write(&outside, "pub const SECRET_NUM: u64 = 99999;\n").unwrap();
    fs::write(repo.join("src/ok.rs"), "pub const SAFE_NUM: u64 = 42;\n").unwrap();

    let mut cits = vec![
        "[src/ok.rs:L1-L1]".to_string(),
        "[../outside.rs:L1-L1]".to_string(),
        format!("[{}:L1-L1]", outside.display()),
    ];
    #[cfg(unix)]
    {
        let link = repo.join("src/link.rs");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        cits.push("[src/link.rs:L1-L1]".to_string());
    }

    let nums = extract_cited_numbers_from_evidence(&repo, &cits);
    assert!(
        nums.contains("42"),
        "valid in-repo number must be extracted: {nums:?}"
    );
    assert!(
        !nums.contains("99999"),
        "escaped/absolute/symlinked file must never be read: {nums:?}"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn crlf_files_preserve_line_counts_and_strip_cr_in_line_and_section_heals() {
    let root = setup_polyglot_fixture("crlf-heal");
    let pages_rel = crate::pipeline::openwiki_polyglot::openwiki_pages_rel(&root);
    let doc_rel = format!("{pages_rel}/crlf-doc.md");
    let doc_path = root.join(&doc_rel);
    let crlf_md = "---\r\ntitle: \"CRLF\"\r\nstatus: \"current\"\r\n---\r\n\r\n# CRLF\r\n\r\nUse `old_helper` here.\r\n\r\nTimeout is 30 seconds.\r\n";
    fs::write(&doc_path, crlf_md).unwrap();

    let line_cand = synthesize_line_scoped_fix(
        &root,
        &doc_rel,
        8,
        "old_helper",
        "verify_session",
        "[src/lib.rs:L2-L4]",
    )
    .expect("crlf line fix");
    assert!(line_cand.gate_report.passed, "{:?}", line_cand.gate_report);
    assert!(!line_cand.patched_markdown.contains('\r'));
    let line_edit = line_cand.section_edit.expect("line section_edit");
    assert_eq!(line_edit.line_start, 8);
    assert_eq!(line_edit.line_end, 8);
    assert_eq!(line_edit.replacement_prose, "Use `verify_session` here.");
    assert!(!line_edit.replacement_prose.contains('\r'));

    let rewriter = DummyRewriter {
        replacement: "Timeout is 30 seconds (`verify_session`).\r\n".to_string(),
    };
    let cit = "[src/lib.rs:L2-L4]".to_string();
    let spans = vec![crate::claims::llm_verifier::EvidenceSpan {
        citation: cit.clone(),
        text: "pub fn verify_session(token: &str) -> bool".to_string(),
    }];
    let sec_cand = synthesize_section_scoped_prose_heal_from_markdown(
        &root,
        &doc_rel,
        crlf_md,
        10,
        std::slice::from_ref(&cit),
        &spans,
        &rewriter,
        None,
    )
    .expect("crlf section heal");
    assert!(sec_cand.gate_report.passed, "{:?}", sec_cand.gate_report);
    assert!(!sec_cand.patched_markdown.contains('\r'));
    assert_eq!(
        sec_cand.patched_markdown.lines().count(),
        crlf_md.lines().count()
    );
    let sec_edit = sec_cand.section_edit.expect("sec_edit");
    assert_eq!((sec_edit.line_start, sec_edit.line_end), (10, 10));
    assert!(!sec_edit.replacement_prose.contains('\r'));

    let _ = fs::remove_dir_all(&root);
}
