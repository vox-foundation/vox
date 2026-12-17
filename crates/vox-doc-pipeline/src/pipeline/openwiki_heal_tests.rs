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

    let candidate = synthesize_grounded_prose_patch(
        &root,
        rel_doc,
        "verify_session",
        "Returns true only for non-empty tokens.",
        "[src/lib.rs:L2-L4]",
        None,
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
