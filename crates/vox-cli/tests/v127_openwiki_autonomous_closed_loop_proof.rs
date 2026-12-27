//! Hermetic Un-Mocked 2-Commit, 4-Mutation Autonomous OpenWiki Closed-Loop Proof (`DDD-02`).
//!
//! Exercises the shipped v12.7 self-healing documentation pipeline end-to-end inside an
//! isolated `tempfile::tempdir()` git repository (scrubbing all inherited `GIT_*` env vars,
//! forcing `VOX_POPULI_OFFLINE=1` + `VOX_SECRETS_BACKEND=env_only`, and routing `LlmConfig`
//! exclusively to a local `127.0.0.1` `wiremock::MockServer` so zero external LLM egress occurs):
//!
//! - Mutation (a): Commit 1 -> Commit 2 Rust signature change & `+14` line shift
//!   (`enforce_budget(limit_secs: u64) -> bool` at `L6-L8` -> `enforce_budget(limit_secs: u64, strict_mode: bool) -> bool`
//!   at `L20-L22`, threshold `30 -> 45`) on a clean working tree.
//! - Mutation (b): Prescriptive retired symbol `` `vox-pm` `` in active prose (`## Package Resolution`).
//! - Mutation (c): Contradicted numeric claim `"30 seconds"` in `## Timeout Contract` backed by
//!   path-jailed on-disk `EvidenceSpan` `[crates/vox-demo-core/src/lib.rs:L20-L22]` (with fail-closed
//!   negative proofs for `../` traversal, self-citation, and `L1-L999`).
//! - Mutation (d): Unprotected ISO-dated sprint plan `docs/src/architecture/2026-04-12-legacy-sprint-plan.md`
//!   (`status: "current"`), duplicate/redirect stub `docs/src/architecture/demo-pipeline-copy.md`, and
//!   archive tombstone `docs/src/archive/demo-pipeline-archived.md`.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use serial_test::serial;
use tempfile::tempdir;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use vox_actor_runtime::llm::LlmConfig;
use vox_cli_research::audit::materialize_draft_pr_branch_in_temp_worktree;
use vox_db::VoxDb;
use vox_doc_pipeline::claims::consolidation::{
    MANAGED_REDIRECTS_END, MANAGED_REDIRECTS_START, discover_duplicate_clusters,
    plan_verified_duplicate_consolidation, write_consolidated_redirects,
};
use vox_doc_pipeline::claims::lifecycle::{
    LifecycleDisposition, apply_lifecycle_demotions, triage_corpus_lifecycle,
};
use vox_doc_pipeline::claims::llm_verifier::{
    ClaimVerdictKind, DocClaimCandidate, DocClaimVerdict, LlmVerifyCache,
    load_evidence_spans_jailed,
};
use vox_doc_pipeline::claims::resolver::GroundTruthRegistry;
use vox_doc_pipeline::claims::self_heal_bot::{BotMetricsLedger, CandidateDocPatch};
use vox_doc_pipeline::pipeline::openwiki_heal::{
    check_or_heal_git_diff_anchors, heal_tier1_deterministic_with_range, plan_retired_symbol_fixes,
    synthesize_grounded_prose_patch,
};
use vox_doc_pipeline::pipeline::openwiki_inplace::{
    CanonicalAutoSyncError, sync_canonical_docs_auto_regions,
};
use vox_orchestrator_mcp::kb_tools::library::{
    KbSearchParams, ensure_kb_indexed_for_repo, kb_reindex, kb_search,
};
use vox_orchestrator_mcp::openwiki_llm::{
    LlmEntailmentJudge, LlmSectionProseRewriter, synthesize_section_scoped_prose_heal_async,
};
use vox_orchestrator_mcp::repo_catalog_tools::repo_catalog_refresh;
use vox_orchestrator_mcp::server_state::ServerState;
use vox_repository::discover_repository_or_fallback;
use vox_search::kb_staleness::MechanicalEvidenceInput;
use vox_search::promotion::{
    ExternalFourGateVerdict, SectionRewriteTarget, StageHealProposalInput,
    apply_staged_heal_proposal, stage_verified_prose_heal_proposal,
};

/// Scoped RAII environment guard ensuring zero external provider keys or proxy routes can leak
/// into the test while permitting loopback `127.0.0.1` `wiremock::MockServer` calls.
struct OfflineLoopbackEnvGuard {
    saved: Vec<(String, Option<String>)>,
}

impl OfflineLoopbackEnvGuard {
    #[allow(unsafe_code)]
    fn activate() -> Self {
        let mut keys: Vec<String> = vec![
            "VOX_POPULI_OFFLINE".to_string(),
            "VOX_SECRETS_BACKEND".to_string(),
            "HTTP_PROXY".to_string(),
            "HTTPS_PROXY".to_string(),
            "ALL_PROXY".to_string(),
            "http_proxy".to_string(),
            "https_proxy".to_string(),
            "all_proxy".to_string(),
        ];
        for secret_env in vox_secrets::managed_secret_env_names() {
            let s = secret_env.to_string();
            if !keys.contains(&s) {
                keys.push(s);
            }
        }

        let mut saved = Vec::with_capacity(keys.len());
        for k in &keys {
            saved.push((k.clone(), std::env::var(k).ok()));
        }

        // SAFETY: Test is annotated `#[serial]` so no concurrent threads mutate process env vars.
        unsafe {
            for k in &keys {
                std::env::remove_var(k);
            }
            std::env::set_var("VOX_POPULI_OFFLINE", "1");
            std::env::set_var("VOX_SECRETS_BACKEND", "env_only");
        }

        Self { saved }
    }
}

impl Drop for OfflineLoopbackEnvGuard {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: Test is annotated `#[serial]` and restores exact prior env state on exit.
        unsafe {
            for (k, v) in &self.saved {
                match v {
                    Some(val) => std::env::set_var(k, val),
                    None => std::env::remove_var(k),
                }
            }
        }
    }
}

/// Spawn `git` isolated from inherited `GIT_*` hook/worktree variables.
fn isolated_git(repo: &Path) -> Command {
    // Hermetic temporary git fixture for closed-loop proof; isolated from parent worktree state.
    // vox-arch-check: allow git-exec
    let mut cmd = Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(&k);
        }
    }
    cmd.current_dir(repo);
    cmd
}

fn git_ok(repo: &Path, args: &[&str]) -> String {
    let out = isolated_git(repo)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("failed to run git {args:?}: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} failed (status={}):\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write_repo_file(repo: &Path, rel: &str, content: &str) {
    let full = repo.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("create parent directories");
    }
    fs::write(&full, content).unwrap_or_else(|e| panic!("write {rel}: {e}"));
}

#[tokio::test]
#[serial]
async fn v127_openwiki_autonomous_closed_loop_proof() {
    let _env_guard = OfflineLoopbackEnvGuard::activate();

    let tmp = tempdir().expect("create isolated temp repo dir");
    let repo = tmp.path().join("vox-v127-proof");
    fs::create_dir_all(&repo).expect("create repo root");

    // =========================================================================
    // 1. Seed Commit 1 (c1_sha) in an Isolated Git Repository
    // =========================================================================
    git_ok(&repo, &["init", "-b", "main"]);
    git_ok(&repo, &["config", "user.name", "v127-proof"]);
    git_ok(&repo, &["config", "user.email", "v127-proof@vox.dev"]);
    git_ok(&repo, &["config", "commit.gpgsign", "false"]);

    // Workspace + vox-demo-core (Commit 1: enforce_budget at L6-L8 with timeout <= 30) + vox-package
    write_repo_file(
        &repo,
        "Cargo.toml",
        "[workspace]\nresolver = \"2\"\nmembers = [\"crates/vox-demo-core\", \"crates/vox-package\"]\n",
    );
    write_repo_file(
        &repo,
        "crates/vox-demo-core/Cargo.toml",
        "[package]\nname = \"vox-demo-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write_repo_file(
        &repo,
        "crates/vox-demo-core/src/lib.rs",
        concat!(
            "pub struct PipelineLimits {\n",
            "    pub max_seconds: u64,\n",
            "    pub strict: bool,\n",
            "}\n",
            "\n",
            "pub fn enforce_budget(limit_secs: u64) -> bool {\n",
            "    limit_secs <= 30\n",
            "}\n",
        ),
    );
    write_repo_file(
        &repo,
        "crates/vox-package/Cargo.toml",
        "[package]\nname = \"vox-package\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    write_repo_file(
        &repo,
        "crates/vox-package/src/lib.rs",
        "pub fn resolve_manifest() -> bool {\n    true\n}\n",
    );

    // Canonical Vox layers.toml (activates canonical in-place mode; zero docs/wiki/ or docs/src/openwiki/)
    write_repo_file(
        &repo,
        "docs/src/architecture/layers.toml",
        concat!(
            "[crates]\n",
            "vox-demo-core = { layer = 2 }\n",
            "vox-package = { layer = 2 }\n",
        ),
    );

    // Contracts & protected surfaces
    write_repo_file(
        &repo,
        "contracts/documentation/retired-symbols.v1.yaml",
        concat!(
            "x-vox-version: 1\n",
            "symbols:\n",
            "  - id: vox-pm-crate\n",
            "    pattern: \"\\\\bvox-pm\\\\b\"\n",
            "    replacement: \"vox-package\"\n",
            "    rationale: \"Retired crate; renamed to vox-package.\"\n",
        ),
    );
    write_repo_file(
        &repo,
        "contracts/documentation/canonical-map.v1.yaml",
        concat!(
            "schema_version: 1\n",
            "domains:\n",
            "  - id: demo-pipeline\n",
            "    canon_doc: docs/src/architecture/demo-pipeline-ssot.md\n",
            "    aliases: []\n",
        ),
    );
    write_repo_file(
        &repo,
        "docs/src/.well-known/llms.txt",
        concat!(
            "# Vox Demo LLMS Index\n\n",
            "## Architecture SSOTs\n\n",
            "- [Demo Pipeline SSOT](https://voxlang.org/architecture/demo-pipeline-ssot/)\n",
        ),
    );
    write_repo_file(
        &repo,
        "docs-astro/public/_redirects",
        "/archive/* /retired/ 301\n",
    );

    // Active canonical SSOT with Mutations (a)-(c) seeded cleanly at Commit 1
    let ssot_rel = "docs/src/architecture/demo-pipeline-ssot.md";
    write_repo_file(
        &repo,
        ssot_rel,
        concat!(
            "---\n",
            "title: \"Demo Pipeline Architecture SSOT\"\n",
            "description: \"Canonical architecture and timeout contract for the vox-demo-core pipeline.\"\n",
            "category: \"Architecture SSOTs\"\n",
            "status: \"current\"\n",
            "topic: \"doc-pipeline\"\n",
            "domain: \"documentation\"\n",
            "authorship: \"human\"\n",
            "---\n\n",
            "# Demo Pipeline Architecture SSOT\n\n",
            "<!-- kb:summary -->\n",
            "This architecture specification defines the canonical execution pipeline, budget enforcement boundaries, and workspace manifest resolution rules for `vox-demo-core` and `vox-package`. Operators rely on its embedded source-anchored symbol tables and verified behavioral contracts to audit drift across commits without duplicating standalone wiki hierarchies outside canonical documentation pages.\n",
            "<!-- /kb:summary -->\n\n",
            "## Topology\n\n",
            "```vox-diagram\n",
            "graph {\n",
            "    direction: right\n",
            "    node core: \"vox-demo-core\"\n",
            "    node pkg: \"vox-package\"\n",
            "    pkg -> core\n",
            "}\n",
            "```\n\n",
            "## Live Symbols\n\n",
            "<!-- openwiki:auto:start id=\"file-symbols:crates/vox-demo-core/src/lib.rs\" -->\n",
            "<!-- openwiki:auto:end -->\n\n",
            "## Budget Anchors\n\n",
            "Budget checks call [`enforce_budget`](../../../crates/vox-demo-core/src/lib.rs#L6-L8) with authoritative logic in `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L6-L8]).\n\n",
            "```diff\n",
            "- `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L6-L8])\n",
            "+ `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L6-L8])\n",
            "```\n\n",
            "## Package Resolution\n\n",
            "Install workspace manifests via `vox-pm` before running pipelines.\n\n",
            "## Timeout Contract\n\n",
            "Every pipeline stage enforces a maximum execution timeout of 30 seconds.\n",
        ),
    );

    // Active canonical .mdx tutorial with JSX auto-region + illustrative fenced markdown block
    let mdx_rel = "docs/src/tutorials/demo-openwiki.mdx";
    write_repo_file(
        &repo,
        mdx_rel,
        concat!(
            "---\n",
            "title: \"Demo OpenWiki Tutorial\"\n",
            "description: \"Tutorial demonstrating in-place MDX living regions and fenced markdown preservation.\"\n",
            "category: \"Tutorials\"\n",
            "status: \"current\"\n",
            "topic: \"doc-pipeline\"\n",
            "domain: \"documentation\"\n",
            "authorship: \"human\"\n",
            "---\n\n",
            "# Demo OpenWiki Tutorial\n\n",
            "{/* kb:summary */}\n",
            "This tutorial demonstrates how canonical MDX documentation pages embed in-place OpenWiki living regions using JSX comment delimiters while keeping illustrative HTML comment marker examples inside fenced markdown blocks completely untouched during automated region synchronization passes across the canonical repository documentation tree.\n",
            "{/* /kb:summary */}\n\n",
            "## Embedded Living Regions\n\n",
            "{/* openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" */}\n",
            "{/* openwiki:auto:end */}\n\n",
            "## Fenced Example\n\n",
            "```markdown\n",
            "<!-- openwiki:auto:start id=\"interface-inventory\" -->\n",
            "Illustrative fenced example that must remain untouched.\n",
            "<!-- openwiki:auto:end -->\n",
            "```\n",
        ),
    );

    // Mutation (d): Unprotected ISO-dated sprint plan + duplicate redirect stub + archive tombstone
    let sprint_plan_rel = "docs/src/architecture/2026-04-12-legacy-sprint-plan.md";
    write_repo_file(
        &repo,
        sprint_plan_rel,
        concat!(
            "---\n",
            "title: \"Legacy Sprint Plan (2026-04-12)\"\n",
            "description: \"Point-in-time historical sprint plan awaiting research demotion.\"\n",
            "category: \"Architecture SSOTs\"\n",
            "status: \"current\"\n",
            "topic: \"doc-pipeline\"\n",
            "domain: \"documentation\"\n",
            "authorship: \"human\"\n",
            "---\n\n",
            "# Legacy Sprint Plan (2026-04-12)\n\n",
            "<!-- kb:summary -->\n",
            "This point-in-time sprint plan documents historical milestone tasks from April 2026 for the demo pipeline architecture and is eligible for deterministic lifecycle demotion to research status without affecting curated SSOT pages linked from the active documentation index.\n",
            "<!-- /kb:summary -->\n\n",
            "Historical planning checklist for early prototype delivery.\n",
        ),
    );

    let duplicate_stub_rel = "docs/src/architecture/demo-pipeline-copy.md";
    write_repo_file(
        &repo,
        duplicate_stub_rel,
        concat!(
            "---\n",
            "title: \"Demo Pipeline Architecture (Redirect)\"\n",
            "description: \"Legacy filename pointing to docs/src/architecture/demo-pipeline-ssot.md.\"\n",
            "category: \"Architecture SSOTs\"\n",
            "status: \"legacy\"\n",
            "---\n\n",
            "# Demo Pipeline Architecture (Redirect)\n\n",
            "Moved to [Demo Pipeline Architecture SSOT](./demo-pipeline-ssot.md).\n",
        ),
    );

    let archive_tombstone_rel = "docs/src/archive/demo-pipeline-archived.md";
    write_repo_file(
        &repo,
        archive_tombstone_rel,
        concat!(
            "---\n",
            "title: \"Demo Pipeline Architecture (Redirect)\"\n",
            "description: \"Legacy filename pointing to docs/src/architecture/demo-pipeline-ssot.md.\"\n",
            "category: \"archive\"\n",
            "status: \"archived\"\n",
            "---\n\n",
            "# Archived Demo Pipeline\n\n",
            "Archived tombstone pointing to [Demo Pipeline Architecture SSOT](../architecture/demo-pipeline-ssot.md).\n",
        ),
    );

    // Sync initial living regions at Commit 1 before committing c1_sha
    let initial_sync =
        sync_canonical_docs_auto_regions(&repo, true).expect("initial Commit 1 region sync");
    assert_eq!(initial_sync.files_with_regions, 2);
    assert!(
        fs::read_to_string(repo.join(ssot_rel))
            .unwrap()
            .contains("#L6-L8"),
        "Commit 1 auto-region must anchor enforce_budget at L6-L8"
    );

    git_ok(&repo, &["add", "-A"]);
    git_ok(
        &repo,
        &["commit", "-m", "c1: initial canonical docs and core"],
    );
    let c1_sha = git_ok(&repo, &["rev-parse", "HEAD"]);

    // =========================================================================
    // 2. Commit 2 (c2_sha): Mutation (a) — Rust Signature & +14 Line Shift on Clean Checkout
    // =========================================================================
    let mut shifted_rust = String::new();
    for i in 1..=14 {
        shifted_rust.push_str(&format!("// Commit 2 shift header line {i:02}\n"));
    }
    shifted_rust.push_str(concat!(
        "pub struct PipelineLimits {\n",
        "    pub max_seconds: u64,\n",
        "    pub strict: bool,\n",
        "}\n",
        "\n",
        "pub fn enforce_budget(limit_secs: u64, strict_mode: bool) -> bool {\n",
        "    let _ = strict_mode; limit_secs <= 45\n",
        "}\n",
    ));
    write_repo_file(&repo, "crates/vox-demo-core/src/lib.rs", &shifted_rust);

    git_ok(&repo, &["add", "crates/vox-demo-core/src/lib.rs"]);
    git_ok(
        &repo,
        &[
            "commit",
            "-m",
            "c2: shift enforce_budget +14 lines, add strict_mode, raise timeout to 45",
        ],
    );
    let c2_sha = git_ok(&repo, &["rev-parse", "HEAD"]);
    assert_ne!(c1_sha, c2_sha);
    assert!(
        git_ok(&repo, &["status", "--porcelain"]).is_empty(),
        "Commit 2 working tree must be clean before RED detection"
    );

    // =========================================================================
    // 3. Spin Up Local Loopback Wiremock OpenAI-Compatible Endpoint (Zero Paid Egress)
    // =========================================================================
    let mock_server = MockServer::start().await;

    let nli_drifted_reply = serde_json::json!({
        "id": "chatcmpl-v127-drifted",
        "model": "v127-judge",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "{\"verdict\":\"drifted\",\"rationale\":\"Code evidence at L20-L22 enforces limit_secs <= 45, contradicting the 30 seconds claim.\"}"
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 60, "completion_tokens": 22}
    });
    let rewriter_reply = serde_json::json!({
        "id": "chatcmpl-v127-rewrite",
        "model": "v127-rewriter",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "Every pipeline stage enforces a maximum execution timeout of 45 seconds."
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 90, "completion_tokens": 18}
    });
    let nli_verified_reply = serde_json::json!({
        "id": "chatcmpl-v127-verified",
        "model": "v127-judge",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "{\"verdict\":\"verified\",\"rationale\":\"Updated 45 seconds claim matches limit_secs <= 45 in crates/vox-demo-core/src/lib.rs:L20-L22.\"}"
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 60, "completion_tokens": 20}
    });

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_string_contains(
            "You are a strict NLI documentation auditor.",
        ))
        .and(body_string_contains("30 seconds"))
        .respond_with(ResponseTemplate::new(200).set_body_json(nli_drifted_reply))
        .with_priority(1)
        .expect(1)
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_string_contains(
            "You are a strict NLI documentation auditor.",
        ))
        .and(body_string_contains("45 seconds"))
        .respond_with(ResponseTemplate::new(200).set_body_json(nli_verified_reply))
        .with_priority(2)
        .expect(1)
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_string_contains("EXISTING PROSE:"))
        .respond_with(ResponseTemplate::new(200).set_body_json(rewriter_reply))
        .with_priority(3)
        .expect(1)
        .mount(&mock_server)
        .await;

    let mut mock_llm_cfg = LlmConfig::openai("v127-test-model");
    mock_llm_cfg.base_url = Some(format!("{}/v1/chat/completions", mock_server.uri()));
    mock_llm_cfg.api_key = Some("v127-loopback-key".to_string());
    mock_llm_cfg.telemetry_skip_interaction = true;

    let judge = LlmEntailmentJudge::new(mock_llm_cfg.clone());
    let rewriter = LlmSectionProseRewriter::new(mock_llm_cfg.clone());

    // =========================================================================
    // 4. Assert RED Pre-Heal Detection Across ALL 4 Drift Classes (Before Any Heal Runs)
    // =========================================================================

    // RED (a.1): In-place openwiki:auto region is stale
    let red_region_err = sync_canonical_docs_auto_regions(&repo, false)
        .expect_err("pre-heal region check must fail on shifted enforce_budget");
    match red_region_err {
        CanonicalAutoSyncError::StaleRegions { stale_files } => {
            assert!(
                stale_files.contains(&ssot_rel.to_string()),
                "StaleRegions must name {ssot_rel}, got {stale_files:?}"
            );
        }
        other => panic!("expected StaleRegions, got {other:?}"),
    }

    // RED (a.2): Commit-range shifted dual anchors (#L6-L8 and :L6-L8) fail check across c1_sha..HEAD
    let red_anchor_err = check_or_heal_git_diff_anchors(&repo, &[], Some(&c1_sha), true, false)
        .expect_err("pre-heal commit-range anchor check must fail on shifted L6-L8 anchors");
    assert!(
        red_anchor_err.contains(ssot_rel),
        "anchor drift error must identify {ssot_rel}: {red_anchor_err}"
    );

    // RED (b): Prescriptive retired symbol `vox-pm` detected in active prose
    let registry = GroundTruthRegistry::load(&repo).expect("load ground truth registry");
    let red_retired_plans =
        plan_retired_symbol_fixes(&repo, &registry, ssot_rel).expect("plan retired fixes");
    assert_eq!(
        red_retired_plans.len(),
        1,
        "must detect exactly 1 prescriptive retired symbol (`vox-pm`) in {ssot_rel}"
    );
    assert!(red_retired_plans[0].summary.contains("`vox-pm`"));
    assert!(red_retired_plans[0].summary.contains("`vox-package`"));

    // RED (c): Path-jailed EvidenceSpan loads real `limit_secs <= 45` + fail-closed negative tests + Drifted NLI verdict
    let evidence_citation = "[crates/vox-demo-core/src/lib.rs:L20-L22]".to_string();
    let jailed_spans =
        load_evidence_spans_jailed(&repo, ssot_rel, std::slice::from_ref(&evidence_citation))
            .expect("path-jailed evidence span must load L20-L22");
    assert_eq!(jailed_spans.len(), 1);
    assert!(
        jailed_spans[0].text.contains("limit_secs <= 45"),
        "real on-disk evidence span must contain limit_secs <= 45: {:?}",
        jailed_spans[0]
    );

    // Negative fail-closed security/bounds checks on load_evidence_spans_jailed
    assert!(
        load_evidence_spans_jailed(&repo, ssot_rel, &["[../escape.rs:L1-L1]".to_string()]).is_err(),
        "path traversal (`../`) must fail closed"
    );
    assert!(
        load_evidence_spans_jailed(&repo, ssot_rel, &[format!("[{ssot_rel}:L1-L5]")]).is_err(),
        "doc-to-self citation must fail closed"
    );
    assert!(
        load_evidence_spans_jailed(
            &repo,
            ssot_rel,
            &["[crates/vox-demo-core/src/lib.rs:L1-L999]".to_string()],
        )
        .is_err(),
        "out-of-range line span L1-L999 must fail closed"
    );

    let ssot_before = fs::read_to_string(repo.join(ssot_rel)).unwrap();
    let red_claim_line = ssot_before
        .lines()
        .position(|l| l.contains("timeout of 30 seconds"))
        .expect("find 30 seconds claim line")
        + 1;
    let red_claim = DocClaimCandidate {
        doc_path: ssot_rel.to_string(),
        line: red_claim_line,
        claim_text: "Every pipeline stage enforces a maximum execution timeout of 30 seconds."
            .to_string(),
        symbol_anchors: vec!["enforce_budget".to_string()],
        symbol_span_hash: "c2-enforce-budget".to_string(),
    };
    let red_judgment = judge
        .judge_async(&red_claim, &jailed_spans)
        .await
        .expect("NLI judge must return Drifted verdict over wiremock");
    assert_eq!(
        red_judgment.verdict,
        ClaimVerdictKind::Drifted,
        "pre-heal 30 seconds claim must be judged Drifted"
    );

    // RED (d): Pre-heal lifecycle triage flags dated sprint plan + duplicate discovery finds redirect stub
    let red_triage = triage_corpus_lifecycle(&repo, &registry).expect("pre-heal lifecycle triage");
    assert!(
        red_triage.pages.iter().any(|p| {
            p.doc_path == sprint_plan_rel && p.disposition == LifecycleDisposition::DemoteToResearch
        }),
        "unprotected dated sprint plan must be classified DemoteToResearch"
    );
    assert!(
        red_triage.pages.iter().any(|p| {
            p.doc_path == ssot_rel
                && matches!(
                    p.disposition,
                    LifecycleDisposition::ProtectedActive
                        | LifecycleDisposition::ProtectedStaleNeedsManualReplacement
                )
                && p.protection_reasons.iter().any(|r| r == "llms.txt")
        }),
        "llms.txt-protected SSOT must remain protected"
    );
    let red_clusters = discover_duplicate_clusters(&repo).expect("discover duplicate clusters");
    assert!(
        red_clusters.iter().any(|c| {
            c.paths.contains(&duplicate_stub_rel.to_string())
                && c.paths.contains(&ssot_rel.to_string())
        }),
        "duplicate discovery must cluster {duplicate_stub_rel} with {ssot_rel}: {red_clusters:?}"
    );
    assert!(
        !red_clusters
            .iter()
            .any(|c| c.paths.iter().any(|p| p.contains("/archive/"))),
        "archive tombstones must never enter duplicate clusters: {red_clusters:?}"
    );

    // =========================================================================
    // 5. Local BotMetricsLedger <= 3 Draft-PR Cap & Clean Temp-Worktree Materialization
    //    Exercises `synthesize_grounded_prose_patch` + `BotMetricsLedger` strictly to verify the
    //    <= 3 concurrent Draft-PR cap, same-subsystem in-place updates, and clean temp-worktree
    //    branch staging (while primary checkout stays clean on `main` at c2_sha). The real Tier-2
    //    in-place `SectionRewriteTarget` prose heal is proven separately in Step 7.
    // =========================================================================
    let mut ledger = BotMetricsLedger::default();
    assert_eq!(ledger.accepted_prs, 0);
    assert_eq!(ledger.rejected_prs, 0);
    assert!(
        !ledger.is_auto_paused(),
        "0/0 cold-start BotMetricsLedger must NOT auto-pause"
    );

    let sub_a_cand = synthesize_grounded_prose_patch(
        &repo,
        ssot_rel,
        "enforce_budget",
        "timeout limit is 45 seconds with strict_mode flag",
        &evidence_citation,
        Some("sub-a"),
        &mut ledger,
    )
    .expect("synthesize grounded prose patch for sub-a");
    assert!(
        sub_a_cand.gate_report.passed,
        "grounded patch must pass 4 gates: {:?}",
        sub_a_cand.gate_report.diagnostics
    );
    let spec_sub_a = sub_a_cand
        .draft_pr
        .clone()
        .expect("sub-a must open Draft PR spec");
    assert_eq!(spec_sub_a.branch_name, "bot/doc-self-heal-sub-a");
    assert!(spec_sub_a.is_draft);
    assert!(!spec_sub_a.auto_merge);
    assert!(!spec_sub_a.updated_in_place);
    assert_eq!(ledger.open_draft_branches.len(), 1);

    // Repeat sub-a -> updates in place without increasing open count
    let make_valid_patch = |subsystem: &str, target: &str| CandidateDocPatch {
        subsystem: subsystem.to_string(),
        target_doc_path: target.to_string(),
        updated_markdown: sub_a_cand.patched_markdown.clone(),
        evidence_citations: vec![evidence_citation.clone()],
        summary: format!("Self-heal drift for {subsystem}"),
    };
    let spec_sub_a_update = ledger
        .plan_or_update_draft_pr(&make_valid_patch("sub-a", ssot_rel))
        .expect("sub-a update must pass gates")
        .expect("sub-a update must succeed");
    assert!(
        spec_sub_a_update.updated_in_place,
        "second sub-a call must update in place"
    );
    assert_eq!(ledger.open_draft_branches.len(), 1);

    // Fill slots 2 and 3 (sub-b, sub-c), then prove sub-d is capped -> None
    let spec_sub_b = ledger
        .plan_or_update_draft_pr(&make_valid_patch("sub-b", ssot_rel))
        .expect("sub-b valid")
        .expect("sub-b slot 2");
    assert!(spec_sub_b.is_draft && !spec_sub_b.auto_merge && !spec_sub_b.updated_in_place);
    let spec_sub_c = ledger
        .plan_or_update_draft_pr(&make_valid_patch("sub-c", ssot_rel))
        .expect("sub-c valid")
        .expect("sub-c slot 3");
    assert!(spec_sub_c.is_draft && !spec_sub_c.auto_merge && !spec_sub_c.updated_in_place);
    assert_eq!(ledger.open_draft_branches.len(), 3);

    let spec_sub_d = ledger
        .plan_or_update_draft_pr(&make_valid_patch("sub-d", ssot_rel))
        .expect("sub-d valid but capped");
    assert!(
        spec_sub_d.is_none(),
        "4th concurrent subsystem sub-d must be capped to None"
    );
    assert_eq!(ledger.open_draft_branches.len(), 3);

    // Materialize bot/doc-self-heal-sub-a in an ephemeral worktree, leaving primary checkout clean on `main`
    materialize_draft_pr_branch_in_temp_worktree(&repo, &spec_sub_a, &sub_a_cand.patched_markdown)
        .expect("materialize draft PR branch in temp worktree");
    assert_eq!(
        git_ok(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "primary checkout must remain on `main`"
    );
    assert_eq!(
        git_ok(&repo, &["rev-parse", "HEAD"]),
        c2_sha,
        "primary `main` HEAD must not advance"
    );
    assert!(
        git_ok(&repo, &["status", "--porcelain"]).is_empty(),
        "primary checkout working tree must remain strictly clean after temp-worktree materialization"
    );
    assert_eq!(
        git_ok(
            &repo,
            &[
                "diff-tree",
                "--no-commit-id",
                "--name-only",
                "-r",
                "bot/doc-self-heal-sub-a",
            ],
        ),
        ssot_rel,
        "draft PR branch must commit strictly spec.modified_paths"
    );

    // =========================================================================
    // 6. GREEN Recovery Step 1: Tier-1 Commit-Range Auto-Fence & Dual Anchor Heal (llm_calls == 0)
    // =========================================================================
    let t1_report =
        heal_tier1_deterministic_with_range(&repo, &[], Some(&c1_sha), true, true, None)
            .expect("Tier-1 commit-range heal");
    assert_eq!(t1_report.llm_calls, 0, "Tier-1 heal must make 0 LLM calls");
    assert!(
        t1_report.repaired_anchors >= 2,
        "Tier-1 must repair both #L and :L anchors on the prose line, got {}",
        t1_report.repaired_anchors
    );
    assert!(
        !repo.join("docs/wiki").exists(),
        "canonical Vox mode must NEVER create docs/wiki/"
    );
    assert!(
        !repo.join("docs/src/openwiki").exists(),
        "canonical Vox mode must NEVER create docs/src/openwiki/"
    );

    let ssot_after_t1 = fs::read_to_string(repo.join(ssot_rel)).unwrap();
    assert!(
        ssot_after_t1.contains("enforce_budget(limit_secs: u64, strict_mode: bool) -> bool")
            || (ssot_after_t1.contains("enforce_budget")
                && ssot_after_t1.contains("strict_mode: bool")),
        "file-symbols auto-region must reflect updated enforce_budget signature:\n{ssot_after_t1}"
    );
    assert!(
        ssot_after_t1.contains(
            "Budget checks call [`enforce_budget`](../../../crates/vox-demo-core/src/lib.rs#L20-L22) with authoritative logic in `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L20-L22])."
        ),
        "human prose outside markers must repair BOTH #L20-L22 and [path:L20-L22]:\n{ssot_after_t1}"
    );
    assert!(
        ssot_after_t1.contains(
            "```diff\n- `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L6-L8])\n+ `enforce_budget` ([crates/vox-demo-core/src/lib.rs:L6-L8])\n```"
        ),
        "fenced ```diff block must remain untouched:\n{ssot_after_t1}"
    );

    let mdx_after_t1 = fs::read_to_string(repo.join(mdx_rel)).unwrap();
    assert!(
        mdx_after_t1.contains("file-symbols:crates/vox-demo-core/src/lib.rs")
            && mdx_after_t1.contains("openwiki-canonical-regions-catalog"),
        ".mdx JSX openwiki:auto catalog region must be synced:\n{mdx_after_t1}"
    );
    assert!(
        mdx_after_t1.contains(
            "```markdown\n<!-- openwiki:auto:start id=\"interface-inventory\" -->\nIllustrative fenced example that must remain untouched.\n<!-- openwiki:auto:end -->\n```"
        ),
        "illustrative markdown fence inside .mdx must remain byte-preserved:\n{mdx_after_t1}"
    );

    // =========================================================================
    // 7. GREEN Recovery Step 2: Tier-2 Retired Symbol Fix + 4-Gate Section Rewrite +
    //    Pending -> Approved MCP Gate + Immediate KB Search Visibility
    // =========================================================================

    // 7a. Retired symbol fix (`vox-pm` -> `vox-package`) preserving on-disk :Lstart-Lend citation
    let retired_plans =
        plan_retired_symbol_fixes(&repo, &registry, ssot_rel).expect("re-plan retired symbol fix");
    assert_eq!(retired_plans.len(), 1);
    let retired_cand = &retired_plans[0];
    assert!(
        retired_cand.gate_report.passed,
        "retired-symbol fix must pass all 4 gates: {:?}",
        retired_cand.gate_report.diagnostics
    );
    assert!(
        retired_cand.section_edit.is_some(),
        "retired-symbol fix must emit a SectionRewriteTarget-compatible section_edit"
    );
    assert!(
        retired_cand
            .evidence_citations
            .iter()
            .any(|c| c.contains("contracts/documentation/retired-symbols.v1.yaml:L")),
        "retired-symbol fix must preserve real on-disk :Lstart-Lend citation: {:?}",
        retired_cand.evidence_citations
    );
    assert!(
        retired_cand
            .patched_markdown
            .contains("Install workspace manifests via `vox-package` before running pipelines."),
        "retired-symbol fix must rewrite vox-pm -> vox-package"
    );
    fs::write(repo.join(ssot_rel), &retired_cand.patched_markdown)
        .expect("apply 4-gate-passing retired symbol replacement");

    // 7b. Write llm-verify-cache.v1.json with the real Drifted verdict cited to [crates/vox-demo-core/src/lib.rs:L20-L22]
    let ssot_after_retired = fs::read_to_string(repo.join(ssot_rel)).unwrap();
    let claim_line_now = ssot_after_retired
        .lines()
        .position(|l| l.contains("timeout of 30 seconds"))
        .expect("locate 30 seconds claim after Tier-1 & retired heal")
        + 1;
    let drifted_claim = DocClaimCandidate {
        doc_path: ssot_rel.to_string(),
        line: claim_line_now,
        claim_text: "Every pipeline stage enforces a maximum execution timeout of 30 seconds."
            .to_string(),
        symbol_anchors: vec!["enforce_budget".to_string()],
        symbol_span_hash: "c2-enforce-budget".to_string(),
    };
    let mut verify_cache = LlmVerifyCache::default();
    verify_cache.insert(
        &drifted_claim,
        DocClaimVerdict {
            doc_path: ssot_rel.to_string(),
            line: claim_line_now,
            verdict: ClaimVerdictKind::Drifted,
            evidence_citations: vec![evidence_citation.clone()],
            rationale: red_judgment.rationale.clone(),
            estimated_tokens: red_judgment.estimated_tokens,
        },
    );
    let cache_json = serde_json::to_string_pretty(&verify_cache).expect("serialize verify cache");
    write_repo_file(
        &repo,
        "contracts/reports/docs-freshness/llm-verify-cache.v1.json",
        &cache_json,
    );

    // 7c. Synthesize 4-gate-passing SectionRewriteTarget prose heal over local wiremock
    let section_cand = synthesize_section_scoped_prose_heal_async(
        &repo,
        ssot_rel,
        claim_line_now,
        std::slice::from_ref(&evidence_citation),
        &jailed_spans,
        &rewriter,
        Some(&judge),
    )
    .await
    .expect("synthesize section-scoped prose heal via wiremock openwiki_llm");

    assert!(
        section_cand.gate_report.passed
            && section_cand.gate_report.rewrite_guard_passed
            && section_cand.gate_report.doc_lint_passed
            && section_cand.gate_report.diagram_check_passed
            && section_cand.gate_report.doctest_passed,
        "all 4 deterministic gates must pass: {:?}",
        section_cand.gate_report
    );
    let section_edit = section_cand
        .section_edit
        .clone()
        .expect("section-scoped heal must populate section_edit");
    assert!(
        section_cand
            .patched_markdown
            .contains("maximum execution timeout of 45 seconds."),
        "patched markdown must update 30 seconds -> 45 seconds"
    );
    assert!(
        !section_cand
            .patched_markdown
            .contains("- Grounded heal note:"),
        "section rewrite must emit ZERO '- Grounded heal note:' footer appends"
    );

    // Prove wiremock actually served all 3 loopback LLM requests (pre-heal Drifted judge,
    // section prose rewriter, and post-patch Verified entailment judge)
    let received_llm_requests = mock_server
        .received_requests()
        .await
        .expect("wiremock must record received requests");
    assert_eq!(
        received_llm_requests.len(),
        3,
        "expected exactly 3 wiremock LLM requests (pre-heal judge + rewriter + post-patch judge), got {}",
        received_llm_requests.len()
    );
    mock_server.verify().await;

    // 7d. Stage as `pending` in VoxDb::open_memory() -> prove `approved` gating -> approve via MCP `wiki_heal_approve`
    let db = Arc::new(VoxDb::open_memory().await.expect("open in-memory VoxDb"));
    let discovered = discover_repository_or_fallback(&repo);
    let repo_id = discovered.repository_id.clone();

    let slug = ssot_rel.trim_matches('/').replace('/', "-");
    let proposal_id = format!(
        "heal:{repo_id}:{slug}:L{}-L{}",
        section_edit.line_start, section_edit.line_end
    );

    let mut mech_input = MechanicalEvidenceInput {
        doc_path: ssot_rel.to_string(),
        ..Default::default()
    };
    mech_input
        .referenced_paths
        .push("crates/vox-demo-core/src/lib.rs".to_string());
    mech_input
        .referenced_symbols
        .push("enforce_budget".to_string());
    mech_input
        .resolved_graph_symbols
        .insert("enforce_budget".to_string());

    let stage_outcome = stage_verified_prose_heal_proposal(
        &db,
        &repo,
        StageHealProposalInput {
            proposal_id: proposal_id.clone(),
            repository_id: repo_id.clone(),
            doc_path: ssot_rel.to_string(),
            summary_claim_rewrite: None,
            prose_note: Some("Update timeout contract from 30s to 45s per lib.rs:L20-L22".into()),
            evidence_citations: vec![evidence_citation.clone()],
            mechanical_input: mech_input,
            has_mechanical_anchors: true,
            llm_config: None,
            section_target: Some(SectionRewriteTarget {
                line_start: section_edit.line_start,
                line_end: section_edit.line_end,
                replacement_prose: section_edit.replacement_prose.clone(),
            }),
            four_gate_verdict: Some(ExternalFourGateVerdict {
                passed: section_cand.gate_report.passed,
                rewrite_guard_passed: section_cand.gate_report.rewrite_guard_passed,
                doc_lint_passed: section_cand.gate_report.doc_lint_passed,
                diagram_check_passed: section_cand.gate_report.diagram_check_passed,
                doctest_passed: section_cand.gate_report.doctest_passed,
                diagnostics: section_cand.gate_report.diagnostics.clone(),
            }),
            require_four_gates: true,
        },
    )
    .await
    .expect("stage verified section-scoped heal proposal");

    assert_eq!(stage_outcome.proposal_id, proposal_id);
    assert!(
        stage_outcome.unified_diff.contains("45 seconds")
            && !stage_outcome.unified_diff.contains("- Grounded heal note:"),
        "staged unified_diff must rewrite in-place with zero footer notes:\n{}",
        stage_outcome.unified_diff
    );

    // Set up MCP ServerState pointing at isolated repo + in-memory DB
    let _indexed = ensure_kb_indexed_for_repo(&db, &repo)
        .await
        .expect("initial KB index");
    let mut state = ServerState::new_test()
        .await
        .with_db_initialized(db.clone())
        .await;
    state.repository = discovered;

    // Gating assertion: `vox_cli::commands::ci::run_body::auto_apply_approved_heal_proposals` is
    // private (`pub(crate) mod run_body`, private `async fn`), so we verify the exact same
    // approved-only DB & MCP queue boundary that `vox ci wiki-sync --auto-apply` queries:
    // while status == "pending", the proposal is present in `pending`, skipped/rejected by both
    // `db.kb_heal_proposals_list(..., Some("approved"), ...)` and MCP `wiki_heal_list(status="approved")`,
    // and on-disk prose remains unmodified ("30 seconds") prior to explicit `wiki_heal_approve`.
    let pending_before = db
        .kb_heal_proposals_list(Some(&repo_id), Some("pending"), 50)
        .await
        .expect("list pending proposals before approval");
    assert_eq!(
        pending_before.len(),
        1,
        "newly staged proposal must sit in status == 'pending'"
    );
    assert_eq!(pending_before[0].id, proposal_id);

    let approved_before = db
        .kb_heal_proposals_list(Some(&repo_id), Some("approved"), 50)
        .await
        .expect("list approved proposals before approval");
    assert!(
        approved_before.is_empty(),
        "unapproved pending proposals must be skipped by status == 'approved' auto-apply queue"
    );

    let mcp_approved_before_raw = repo_catalog_refresh(
        &state,
        serde_json::json!({
            "action": "wiki_heal_list",
            "path": repo.to_string_lossy(),
            "repository_id": repo_id,
            "status": "approved"
        }),
    )
    .await;
    let mcp_approved_before: serde_json::Value =
        serde_json::from_str(&mcp_approved_before_raw).expect("parse wiki_heal_list json");
    assert_eq!(mcp_approved_before["success"], true);
    assert!(
        mcp_approved_before["data"]["proposals"]
            .as_array()
            .expect("proposals array")
            .is_empty(),
        "MCP wiki_heal_list(status='approved') must reject/skip pending proposal before approval: {mcp_approved_before}"
    );
    assert!(
        fs::read_to_string(repo.join(ssot_rel))
            .unwrap()
            .contains("timeout of 30 seconds."),
        "unapproved pending proposal must leave disk untouched before approval"
    );

    // Direct server-side approval gate check: MCP `wiki_heal_apply` must refuse pending proposal
    let unapproved_apply_raw = repo_catalog_refresh(
        &state,
        serde_json::json!({
            "action": "wiki_heal_apply",
            "proposal_id": proposal_id,
            "path": repo.to_string_lossy(),
            "reviewed_by": "v127-operator",
        }),
    )
    .await;
    let unapproved_apply_json: serde_json::Value =
        serde_json::from_str(&unapproved_apply_raw).expect("parse unapproved wiki_heal_apply json");
    assert_eq!(
        unapproved_apply_json["success"], false,
        "MCP wiki_heal_apply must reject pending proposal before approval: {unapproved_apply_json}"
    );

    // Approve via real MCP `vox_repo_catalog_refresh` action `wiki_heal_approve`
    let approve_raw = repo_catalog_refresh(
        &state,
        serde_json::json!({
            "action": "wiki_heal_approve",
            "proposal_id": proposal_id,
            "path": repo.to_string_lossy(),
            "reviewed_by": "v127-operator",
            "review_note": "4-gate verified over loopback wiremock"
        }),
    )
    .await;
    let approve_json: serde_json::Value =
        serde_json::from_str(&approve_raw).expect("parse wiki_heal_approve response");
    assert_eq!(
        approve_json["success"], true,
        "wiki_heal_approve must succeed: {approve_json}"
    );
    assert_eq!(approve_json["data"]["status"], "approved");

    let approved_after = db
        .kb_heal_proposals_list(Some(&repo_id), Some("approved"), 50)
        .await
        .expect("list approved proposals after approval");
    assert_eq!(approved_after.len(), 1);
    assert_eq!(approved_after[0].id, proposal_id);

    // Apply approved proposal to disk
    let applied_path = apply_staged_heal_proposal(
        &db,
        &repo,
        &proposal_id,
        "v127-operator",
        Some("applied after approval"),
    )
    .await
    .expect("apply approved heal proposal");
    let final_ssot = fs::read_to_string(&applied_path).expect("read healed SSOT");
    assert!(final_ssot.contains("maximum execution timeout of 45 seconds."));
    assert!(final_ssot.contains("via `vox-package` before running pipelines."));
    assert!(!final_ssot.contains("30 seconds"));
    assert!(!final_ssot.contains("vox-pm"));
    assert!(!final_ssot.contains("- Grounded heal note:"));

    // Reindex KB and assert immediate search hits for BOTH "45 seconds" and "vox-package",
    // plus negative post-heal assertions that retired/stale phrases ("30 seconds", "vox-pm")
    // no longer match `ssot_rel`.
    let reindex_raw = kb_reindex(&state).await;
    let reindex_json: serde_json::Value =
        serde_json::from_str(&reindex_raw).expect("parse kb_reindex json");
    assert_eq!(
        reindex_json["success"], true,
        "kb_reindex after heal must succeed: {reindex_json}"
    );

    for needle in [
        "45 seconds",
        "vox-package",
        "\"45 seconds\"",
        "\"vox-package\"",
    ] {
        let search_raw = kb_search(
            &state,
            KbSearchParams {
                query: needle.to_string(),
                limit: Some(10),
            },
        )
        .await;
        let search_json: serde_json::Value =
            serde_json::from_str(&search_raw).expect("parse kb_search json");
        let hits = search_json["data"]["hits"]
            .as_array()
            .expect("hits array in kb_search");
        assert!(
            hits.iter().any(|h| h["doc_path"] == ssot_rel),
            "kb_search for `{needle}` must hit {ssot_rel}: {search_json}"
        );
    }

    for stale_phrase in ["\"30 seconds\"", "\"vox-pm\""] {
        let search_raw = kb_search(
            &state,
            KbSearchParams {
                query: stale_phrase.to_string(),
                limit: Some(10),
            },
        )
        .await;
        let search_json: serde_json::Value =
            serde_json::from_str(&search_raw).expect("parse negative kb_search json");
        let hits = search_json["data"]["hits"]
            .as_array()
            .expect("hits array in negative kb_search");
        assert!(
            !hits.iter().any(|h| h["doc_path"] == ssot_rel),
            "post-heal kb_search for stale phrase `{stale_phrase}` must NOT match {ssot_rel}: {search_json}"
        );
    }

    // =========================================================================
    // 8. GREEN Recovery Step 3: `status: "research"` Demotion & Loop-Free Idempotent 301 Redirects
    // =========================================================================
    let triage = triage_corpus_lifecycle(&repo, &registry).expect("triage lifecycle");
    let demoted_files = apply_lifecycle_demotions(&repo, &triage).expect("apply demotions");
    assert_eq!(
        demoted_files,
        vec![sprint_plan_rel.to_string()],
        "only unprotected dated sprint plan should be demoted"
    );

    let demoted_sprint = fs::read_to_string(repo.join(sprint_plan_rel)).unwrap();
    assert!(
        demoted_sprint.contains("status: \"research\""),
        "dated sprint plan must be demoted to status: \"research\":\n{demoted_sprint}"
    );
    let protected_ssot = fs::read_to_string(repo.join(ssot_rel)).unwrap();
    assert!(
        protected_ssot.contains("status: \"current\""),
        "llms.txt-protected SSOT must remain status: \"current\""
    );

    let existing_redirects = fs::read_to_string(repo.join("docs-astro/public/_redirects")).unwrap();
    let clusters = discover_duplicate_clusters(&repo).expect("discover duplicate clusters");
    let plans = plan_verified_duplicate_consolidation(&repo, &clusters, &existing_redirects)
        .expect("plan verified duplicate consolidation");
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].canonical_path, ssot_rel);

    let changed_first =
        write_consolidated_redirects(&repo, &plans).expect("write consolidated _redirects pass 1");
    assert!(changed_first, "first _redirects write must report changed");

    let redirects_after_first =
        fs::read_to_string(repo.join("docs-astro/public/_redirects")).unwrap();
    assert!(redirects_after_first.contains(MANAGED_REDIRECTS_START));
    assert!(redirects_after_first.contains(MANAGED_REDIRECTS_END));
    assert!(
        redirects_after_first
            .contains("/architecture/demo-pipeline-copy/ /architecture/demo-pipeline-ssot/ 301"),
        "managed redirects block must emit 301 rule:\n{redirects_after_first}"
    );
    let managed_body = redirects_after_first
        .split(MANAGED_REDIRECTS_START)
        .nth(1)
        .and_then(|s| s.split(MANAGED_REDIRECTS_END).next())
        .expect("extract managed redirects body");
    assert!(
        !managed_body.contains("/archive/"),
        "managed redirects block must emit ZERO /archive/* rules:\n{managed_body}"
    );
    assert!(
        redirects_after_first.contains("/archive/* /retired/ 301"),
        "unmanaged pre-existing /archive/* rule must be preserved verbatim"
    );

    // Idempotency check: second write returns Ok(false) with byte-identical file
    let changed_second =
        write_consolidated_redirects(&repo, &plans).expect("write consolidated _redirects pass 2");
    assert!(
        !changed_second,
        "second write_consolidated_redirects call must be idempotent (Ok(false))"
    );
    let redirects_after_second =
        fs::read_to_string(repo.join("docs-astro/public/_redirects")).unwrap();
    assert_eq!(redirects_after_first, redirects_after_second);

    // =========================================================================
    // 9. Final Post-Heal Invariant Checks (0 Stale Regions, 0 Shifted Anchors)
    // =========================================================================
    let post_region_sync = sync_canonical_docs_auto_regions(&repo, false)
        .expect("post-heal in-place auto-region verification must pass with 0 stale regions");
    assert!(
        post_region_sync.updated_files.is_empty(),
        "expected 0 stale auto-region files after heal, got {:?}",
        post_region_sync.updated_files
    );

    let post_anchor_check = check_or_heal_git_diff_anchors(&repo, &[], Some(&c1_sha), true, false)
        .expect("post-heal commit-range anchor check must pass with 0 unhealed anchors");
    assert!(post_anchor_check.is_empty());
}
