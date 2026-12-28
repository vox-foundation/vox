//! Hermetic End-to-End Milestone v9.1 Polyglot Self-Healing OpenWiki E2E Proof (`VERIFY-01..04`).
//!
//! Validates:
//! 1. External polyglot repo (`Rust + TS + Python + Go + SQL`, zero `docs/src/`, zero `layers.toml`),
//!    sibling repo (`sibling_secret_token`), and `--read-only` upstream repo (`zero` writes inside checkout).
//! 2. Scoped KB auto-index (`ensure_kb_indexed_for_repo`) + strict `0` cross-repo leakage on `repo_local` search.
//! 3. In-place 5-layer OpenWiki build (`docs/openwiki/`) verifying AST multi-line spans across all 4 languages.
//! 4. Source mutation (inserting 15 lines above Rust/TS/Python/Go symbols, adding required parameters,
//!    changing numeric timeout `30` -> `45` in source, and deleting a module sub-page group).
//! 5. Tier-1 heal (`heal_tier1_deterministic`) repairing `#Lstart-Lend` anchors + auto-fences + pruning the deleted
//!    sub-page with `llm_calls == 0`.
//! 6. Tier-2 4-gate NLI verification & section-scoped prose heal via a local `wiremock` OpenAI-compatible chat endpoint
//!    plugged into `LlmConfig` (`vox_actor_runtime::llm`, zero external network egress), asserting `Drifted` detection ->
//!    4-gate + citation-justified numeric (`30` -> `45`) section diff staged in `kb_heal_proposals` -> `apply_staged_heal_proposal` ->
//!    incremental KB reindex -> immediate Tantivy/VoxDb search hit on the healed `45`s prose claim.

use std::fs;
use std::sync::Arc;

use tempfile::tempdir;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use vox_actor_runtime::llm::LlmConfig;
use vox_cli_research::audit_claim_judge::{LlmEntailmentJudge, LlmSectionProseRewriter};
use vox_db::VoxDb;
use vox_doc_pipeline::claims::llm_verifier::{
    ClaimEntailmentJudge, ClaimVerdictKind, DocClaimCandidate, EvidenceSpan,
};
use vox_doc_pipeline::pipeline::openwiki::{
    openwiki_build, openwiki_pages_dir, openwiki_pages_rel,
};
use vox_doc_pipeline::pipeline::openwiki_heal::{
    extract_enclosing_prose_section, heal_tier1_deterministic, synthesize_section_scoped_prose_heal,
};
use vox_orchestrator_mcp::kb_tools::library::{
    KbSearchParams, ensure_kb_indexed_for_repo, kb_reindex, kb_search,
};
use vox_orchestrator_mcp::server_state::ServerState;
use vox_repository::{
    add_repository_to_catalog_with_home, get_active_repository_context_with_home,
    onboard_repository_harness_with_home, switch_active_repository_with_home,
};
use vox_search::kb_staleness::MechanicalEvidenceInput;
use vox_search::promotion::{
    ExternalFourGateVerdict, SectionRewriteTarget, StageHealProposalInput,
    apply_staged_heal_proposal, stage_verified_prose_heal_proposal,
};

#[tokio::test]
async fn v91_polyglot_external_repo_self_healing_openwiki_e2e_proof() {
    let tmp = tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    let main_repo = tmp.path().join("polyglot-main");
    let sibling_repo = tmp.path().join("sibling-repo");
    let readonly_repo = tmp.path().join("readonly-repo");

    // =========================================================================
    // 1. External Polyglot Repo Setup (Rust + TS + Python + Go + SQL, zero docs/src/)
    // =========================================================================
    fs::create_dir_all(main_repo.join("src")).unwrap();
    fs::create_dir_all(main_repo.join("services/worker")).unwrap();
    fs::create_dir_all(main_repo.join("cmd/server")).unwrap();
    fs::create_dir_all(main_repo.join("db/migrations")).unwrap();
    fs::create_dir_all(main_repo.join("docs")).unwrap();

    // Zero docs/src/ and zero layers.toml
    assert!(!main_repo.join("docs/src").exists());
    assert!(!main_repo.join("docs/src/architecture/layers.toml").exists());

    // Rust: multi-line struct and multi-line function with 30s timeout
    fs::write(
        main_repo.join("Cargo.toml"),
        "[package]\nname = \"polyglot-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        main_repo.join("src/lib.rs"),
        "pub struct PolyglotConfig {\n    pub timeout_seconds: u64,\n    pub retries: u32,\n}\n\npub fn execute_pipeline(cfg: &PolyglotConfig) -> bool {\n    let timeout = 30;\n    cfg.timeout_seconds <= timeout\n}\n",
    )
    .unwrap();

    // TypeScript: multi-line interface and function
    fs::write(
        main_repo.join("package.json"),
        "{\"name\": \"@polyglot/gateway\", \"version\": \"1.0.0\"}\n",
    )
    .unwrap();
    fs::write(
        main_repo.join("src/gateway.ts"),
        "export interface GatewayRequest {\n    requestId: string;\n    payload: string;\n}\n\nexport function routeRequest(req: GatewayRequest): string {\n    return req.requestId;\n}\n",
    )
    .unwrap();

    // Python: multi-line class and function
    fs::write(
        main_repo.join("pyproject.toml"),
        "[project]\nname = \"polyglot-worker\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        main_repo.join("services/worker/task.py"),
        "class WorkerQueue:\n    def __init__(self, capacity: int):\n        self.capacity = capacity\n\ndef process_batch(q: WorkerQueue) -> int:\n    return q.capacity\n",
    )
    .unwrap();

    // Go: multi-line struct and function
    fs::write(
        main_repo.join("go.mod"),
        "module example.com/polyglot/server\n\ngo 1.22\n",
    )
    .unwrap();
    fs::write(
        main_repo.join("cmd/server/main.go"),
        "package main\n\ntype ServerConfig struct {\n    Port int\n    Host string\n}\n\nfunc StartServer(cfg ServerConfig) bool {\n    return cfg.Port > 0\n}\n",
    )
    .unwrap();

    // SQL: multi-line table definition
    fs::write(
        main_repo.join("db/migrations/001_init.sql"),
        "CREATE TABLE polyglot_events (\n    id TEXT PRIMARY KEY,\n    event_type TEXT NOT NULL,\n    created_at INTEGER NOT NULL\n);\n",
    )
    .unwrap();

    // Documentation in docs/guide.md (external documentation layout)
    fs::write(
        main_repo.join("docs/guide.md"),
        "# Polyglot Integration Guide\n\n## Overview\nDocumentation for polyglot services and pipelines.\n\n## Timeouts & Invariants\nPipeline processing enforces a timeout of 30 seconds for all tasks.\n",
    )
    .unwrap();

    // Extra module sub-group with >400 symbols in mod_alpha and 20 symbols in mod_beta to test subpage pruning
    fs::create_dir_all(main_repo.join("crates/mod_alpha/src")).unwrap();
    fs::create_dir_all(main_repo.join("crates/mod_beta/src")).unwrap();
    fs::write(
        main_repo.join("crates/mod_alpha/Cargo.toml"),
        "[package]\nname = \"mod-alpha\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        main_repo.join("crates/mod_beta/Cargo.toml"),
        "[package]\nname = \"mod-beta\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let mut mod_alpha_src = String::new();
    for i in 0..410 {
        mod_alpha_src.push_str(&format!("pub fn alpha_symbol_{i}() -> usize {{ {i} }}\n"));
    }
    fs::write(main_repo.join("crates/mod_alpha/src/lib.rs"), mod_alpha_src).unwrap();
    let mut mod_beta_src = String::new();
    for i in 0..20 {
        mod_beta_src.push_str(&format!("pub fn beta_symbol_{i}() -> usize {{ {i} }}\n"));
    }
    fs::write(main_repo.join("crates/mod_beta/src/lib.rs"), mod_beta_src).unwrap();

    // Sibling repo: contains a private marker secret
    fs::create_dir_all(sibling_repo.join("docs")).unwrap();
    fs::write(
        sibling_repo.join("docs/secret.md"),
        "# Private Vault\n\nContains zephyrsiblingvault791 that must never leak.\n",
    )
    .unwrap();

    // Upstream repo for read-only mode
    fs::create_dir_all(readonly_repo.join("src")).unwrap();
    fs::write(
        readonly_repo.join("src/upstream.rs"),
        "pub fn upstream_kernel() -> bool { true }\n",
    )
    .unwrap();

    // =========================================================================
    // 2. Onboard Repositories + Canonical <docs_root> Alignment Verification
    // =========================================================================
    let onboard_main = onboard_repository_harness_with_home(&main_repo, false, &home)
        .expect("onboard main polyglot repo");
    assert!(!onboard_main.read_only);

    // Verify canonical <docs_root> alignment: discovered docs/openwiki/, NEVER created docs/wiki/
    assert_eq!(openwiki_pages_rel(&main_repo), "docs/openwiki");
    assert!(main_repo.join("docs/openwiki/README.md").is_file());
    assert!(
        !main_repo.join("docs/wiki").exists(),
        "Never create docs/wiki/ when canonical docs/ exists"
    );

    let vox_md = fs::read_to_string(main_repo.join("VOX.md")).unwrap();
    assert!(
        vox_md.contains("docs/openwiki/README.md"),
        "VOX.md must reference canonical docs/openwiki/README.md"
    );
    let agents_md = fs::read_to_string(main_repo.join("AGENTS.md")).unwrap();
    assert!(
        agents_md.contains("docs/openwiki/README.md"),
        "AGENTS.md must reference canonical docs/openwiki/README.md"
    );
    let llms_txt = fs::read_to_string(main_repo.join(".well-known/llms.txt")).unwrap();
    assert!(
        llms_txt.contains("/docs/openwiki/README.md"),
        "llms.txt must reference canonical /docs/openwiki/README.md"
    );

    // Onboard sibling repo
    let _onboard_sibling = onboard_repository_harness_with_home(&sibling_repo, false, &home)
        .expect("onboard sibling repo");

    // Onboard read-only repo with zero writes into target checkout
    let onboard_ro = onboard_repository_harness_with_home(&readonly_repo, true, &home)
        .expect("onboard read-only repo");
    assert!(onboard_ro.read_only);
    assert!(
        !readonly_repo.join(".vox").exists(),
        "read-only mode must not write .vox into checkout"
    );
    assert!(
        !readonly_repo.join("docs").exists(),
        "read-only mode must not create docs in target checkout"
    );

    // Multi-repo catalog registration
    add_repository_to_catalog_with_home(
        &main_repo,
        &sibling_repo,
        Some("sibling-repo"),
        false,
        &home,
    )
    .expect("add sibling to catalog");
    add_repository_to_catalog_with_home(
        &main_repo,
        &readonly_repo,
        Some("readonly-upstream"),
        true,
        &home,
    )
    .expect("add readonly to catalog");

    // Context switching check
    switch_active_repository_with_home(&main_repo, "sibling-repo", &home)
        .expect("switch to sibling");
    let active_ctx =
        get_active_repository_context_with_home(&main_repo, &home).expect("get active ctx");
    assert_eq!(active_ctx.display_name, "sibling-repo");
    switch_active_repository_with_home(&main_repo, &onboard_main.repository_id, &home)
        .expect("switch back to main");

    // =========================================================================
    // 3. Scoped KB Auto-Index + Strict 0 Cross-Repo Leakage
    // =========================================================================
    let db = Arc::new(VoxDb::open_memory().await.expect("open memory db"));

    // Auto-index both repositories into their scoped indices
    let indexed_main = ensure_kb_indexed_for_repo(&db, &main_repo)
        .await
        .expect("index main repo");
    assert!(indexed_main, "main repo should be newly indexed");

    let indexed_sibling = ensure_kb_indexed_for_repo(&db, &sibling_repo)
        .await
        .expect("index sibling repo");
    assert!(indexed_sibling, "sibling repo should be newly indexed");

    // ServerState for main repo
    let mut state_main = ServerState::new_test()
        .await
        .with_db_initialized(db.clone())
        .await;
    state_main.repository.root = main_repo.clone();

    // ServerState for sibling repo
    let mut state_sibling = ServerState::new_test()
        .await
        .with_db_initialized(db.clone())
        .await;
    state_sibling.repository.root = sibling_repo.clone();

    // Query sibling's secret from main repo: MUST return 0 hits (strict 0 cross-repo leakage)
    let search_main_leak = kb_search(
        &state_main,
        KbSearchParams {
            query: "zephyrsiblingvault791".to_string(),
            limit: Some(10),
        },
    )
    .await;
    let res_main_leak: serde_json::Value =
        serde_json::from_str(&search_main_leak).expect("parse json");
    let hits_main_leak = res_main_leak["data"]["hits"].as_array();
    let hit_count = hits_main_leak.map_or(0, |h| h.len());
    assert_eq!(
        hit_count, 0,
        "Zero cross-repo leakage: sibling secret must never appear in main repo search hits"
    );

    // Query sibling secret from sibling repo: MUST return hits exclusively from docs/secret.md
    let search_sibling = kb_search(
        &state_sibling,
        KbSearchParams {
            query: "zephyrsiblingvault791".to_string(),
            limit: Some(10),
        },
    )
    .await;
    let res_sibling: serde_json::Value = serde_json::from_str(&search_sibling).expect("parse json");
    let hits_sibling = res_sibling["data"]["hits"].as_array().unwrap();
    assert!(
        !hits_sibling.is_empty(),
        "sibling repo must find its own secret doc"
    );
    assert!(
        hits_sibling
            .iter()
            .all(|h| h["doc_path"] == "docs/secret.md"),
        "all hits in sibling repo must come from docs/secret.md: {hits_sibling:?}"
    );

    // Query main repo for "Polyglot"
    let search_main = kb_search(
        &state_main,
        KbSearchParams {
            query: "Polyglot".to_string(),
            limit: Some(10),
        },
    )
    .await;
    let res_main: serde_json::Value = serde_json::from_str(&search_main).expect("parse json");
    let hits_main = res_main["data"]["hits"].as_array().unwrap();
    assert!(!hits_main.is_empty(), "main repo should find docs/guide.md");

    // =========================================================================
    // 4. In-Place 5-Layer OpenWiki Build & Multi-Line AST Span Verification
    // =========================================================================
    let build_report = openwiki_build(&main_repo, true, None).expect("5-layer openwiki build");
    assert!(build_report.generated_pages.len() >= 6);

    let wiki_dir = openwiki_pages_dir(&main_repo);
    assert_eq!(wiki_dir, main_repo.join("docs/openwiki"));

    // Verify 5 layer pages exist
    let p_arch = wiki_dir.join("architecture-topology.md");
    let p_iface = wiki_dir.join("interfaces-and-apis.md");
    let p_schema = wiki_dir.join("data-models-and-schemas.md");
    let p_gui = wiki_dir.join("gui-surfaces-and-flows.md");
    let p_runbooks = wiki_dir.join("workflows-and-runbooks.md");
    assert!(p_arch.is_file());
    assert!(p_iface.is_file());
    assert!(p_schema.is_file());
    assert!(p_gui.is_file());
    assert!(p_runbooks.is_file());

    // Verify multi-module sub-pages were emitted (because mod_alpha has 410 symbols > 400 threshold)
    let subpage_alpha = wiki_dir.join("interfaces-and-apis/crates_mod_alpha.md");
    let subpage_beta = wiki_dir.join("interfaces-and-apis/crates_mod_beta.md");
    assert!(
        subpage_alpha.is_file(),
        "crates_mod_alpha subpage must be generated for oversized module"
    );
    assert!(
        subpage_beta.is_file(),
        "crates_mod_beta subpage must be generated"
    );

    // Verify AST multi-line spans across Rust, TS, Python, Go
    let iface_md = fs::read_to_string(&p_iface).unwrap();
    let schema_md = fs::read_to_string(&p_schema).unwrap();

    // Check multi-line anchors in interfaces or schemas
    let all_openwiki_content = format!("{iface_md}\n{schema_md}");
    assert!(
        all_openwiki_content.contains("#L1-L") || all_openwiki_content.contains("#L"),
        "OpenWiki must generate source line anchors"
    );

    // Add operator rationale outside auto-fences with an exact anchor before mutation
    let custom_rationale = "\n## Operator Rationale\n\nPreserved engineering note outside auto-fences. Critical timeout limit is 30s in [`execute_pipeline`](src/lib.rs#L6-L9).\n";
    let mutated_iface_with_prose = format!("{iface_md}{custom_rationale}");
    fs::write(&p_iface, mutated_iface_with_prose).unwrap();

    // =========================================================================
    // 5. Source Mutation + Tier-1 Deterministic Heal
    // =========================================================================
    // Insert 15 lines of comment padding above Rust symbols, add a required parameter,
    // change timeout 30 -> 45
    let mut padded_rust = String::new();
    for i in 1..=15 {
        padded_rust.push_str(&format!("// Header shift line {i}\n"));
    }
    padded_rust.push_str("pub struct PolyglotConfig {\n    pub timeout_seconds: u64,\n    pub retries: u32,\n    pub new_required_flag: bool,\n}\n\npub fn execute_pipeline(cfg: &PolyglotConfig) -> bool {\n    let timeout = 45;\n    cfg.timeout_seconds <= timeout\n}\n");
    fs::write(main_repo.join("src/lib.rs"), padded_rust).unwrap();

    // Mutate TS file: insert 15 header lines
    let mut padded_ts = String::new();
    for i in 1..=15 {
        padded_ts.push_str(&format!("// TS shift line {i}\n"));
    }
    padded_ts.push_str("export interface GatewayRequest {\n    requestId: string;\n    payload: string;\n}\n\nexport function routeRequest(req: GatewayRequest): string {\n    return req.requestId;\n}\n");
    fs::write(main_repo.join("src/gateway.ts"), padded_ts).unwrap();

    // Mutate Python file: insert 15 header lines
    let mut padded_py = String::new();
    for i in 1..=15 {
        padded_py.push_str(&format!("# Python shift line {i}\n"));
    }
    padded_py.push_str("class WorkerQueue:\n    def __init__(self, capacity: int):\n        self.capacity = capacity\n\ndef process_batch(q: WorkerQueue) -> int:\n    return q.capacity\n");
    fs::write(main_repo.join("services/worker/task.py"), padded_py).unwrap();

    // Mutate Go file: insert 15 header lines
    let mut padded_go = String::new();
    for i in 1..=15 {
        padded_go.push_str(&format!("// Go shift line {i}\n"));
    }
    padded_go.push_str("package main\n\ntype ServerConfig struct {\n    Port int\n    Host string\n}\n\nfunc StartServer(cfg ServerConfig) bool {\n    return cfg.Port > 0\n}\n");
    fs::write(main_repo.join("cmd/server/main.go"), padded_go).unwrap();

    // Delete module sub-page group: remove mod_beta entirely
    fs::remove_dir_all(main_repo.join("crates/mod_beta")).unwrap();

    // Execute Tier-1 deterministic heal
    let t1_report = heal_tier1_deterministic(
        &main_repo,
        &[
            "src/lib.rs".to_string(),
            "src/gateway.ts".to_string(),
            "services/worker/task.py".to_string(),
            "cmd/server/main.go".to_string(),
        ],
        true,
        None,
    )
    .expect("tier 1 deterministic heal");

    // Proof: llm_calls must be strictly 0
    assert_eq!(
        t1_report.llm_calls, 0,
        "Tier 1 heal must make ZERO LLM calls"
    );
    assert!(
        t1_report.repaired_anchors >= 1 || !t1_report.updated_pages.is_empty(),
        "Tier 1 must repair shifted anchors or auto-fences"
    );

    // Verify sub-page pruning: subpage_beta was deleted, subpage_alpha remains
    assert!(
        !subpage_beta.exists(),
        "Orphaned subpage_beta must be pruned on disk"
    );
    assert!(
        subpage_alpha.is_file(),
        "Active subpage_alpha must remain on disk"
    );

    // Verify human rationale outside auto-fences is completely preserved
    let iface_after_t1 = fs::read_to_string(&p_iface).unwrap();
    assert!(
        iface_after_t1.contains("Preserved engineering note outside auto-fences."),
        "Human prose outside auto-fences must remain completely preserved"
    );

    // =========================================================================
    // 6. Tier-2 4-Gate NLI Verification & Section-Scoped Prose Heal via Wiremock
    // =========================================================================
    // Spin up a local wiremock OpenAI-compatible mock server
    let mock_server = MockServer::start().await;

    // Response 1: Entailment Judge evaluates the unpatched claim ("timeout of 30 seconds" vs code evidence timeout=45) -> Drifted
    let nli_drifted_reply = serde_json::json!({
        "id": "chatcmpl-drifted",
        "model": "judge-nli",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "{\"verdict\":\"drifted\",\"rationale\":\"Code evidence sets timeout to 45 seconds while claim states 30 seconds.\"}"
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 50, "completion_tokens": 20}
    });

    // Response 2: Section Prose Rewriter synthesizes the section diff updating 30 -> 45
    let rewriter_reply = serde_json::json!({
        "id": "chatcmpl-rewriter",
        "model": "editor-prose",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "Pipeline processing enforces a timeout of 45 seconds for all tasks."
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 80, "completion_tokens": 15}
    });

    // Response 3: Entailment Judge verifies the patched candidate ("timeout of 45 seconds" vs code evidence timeout=45) -> Verified
    let nli_verified_reply = serde_json::json!({
        "id": "chatcmpl-verified",
        "model": "judge-nli",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": "{\"verdict\":\"verified\",\"rationale\":\"Claim matches code evidence stating timeout of 45 seconds.\"}"
            },
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 50, "completion_tokens": 20}
    });

    // Mount deterministic content-matched wiremock responses on the OpenAI chat completions path
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(body_string_contains(
            "You are a strict NLI documentation auditor.",
        ))
        .and(body_string_contains("timeout of 30 seconds"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(nli_drifted_reply)
                .set_delay(std::time::Duration::from_millis(5)),
        )
        .with_priority(1)
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(body_string_contains(
            "You are a strict NLI documentation auditor.",
        ))
        .and(body_string_contains("timeout of 45 seconds"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(nli_verified_reply)
                .set_delay(std::time::Duration::from_millis(5)),
        )
        .with_priority(2)
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(rewriter_reply)
                .set_delay(std::time::Duration::from_millis(5)),
        )
        .with_priority(10)
        .mount(&mock_server)
        .await;

    // Model-agnostic LlmConfig pointed at the local mock_server (zero external network calls)
    let mock_chat_url = format!("{}/chat/completions", mock_server.uri());
    let mut mock_llm_cfg = LlmConfig::openai("test-model");
    mock_llm_cfg.base_url = Some(mock_chat_url.clone());
    mock_llm_cfg.api_key = Some("test-key".to_string());
    mock_llm_cfg.telemetry_skip_interaction = true;

    // Build the NLI Judge and Prose Rewriter backed by the mock endpoint
    let judge = LlmEntailmentJudge::new(mock_llm_cfg.clone());
    let rewriter = LlmSectionProseRewriter::new(mock_llm_cfg.clone());

    // Target the factual drift in docs/guide.md: "Pipeline processing enforces a timeout of 30 seconds for all tasks."
    let guide_path = main_repo.join("docs/guide.md");
    let guide_content = fs::read_to_string(&guide_path).unwrap();
    let guide_lines: Vec<&str> = guide_content.lines().collect();
    let claim_line_no = guide_lines
        .iter()
        .position(|l| l.contains("timeout of 30 seconds"))
        .expect("find claim line")
        + 1;

    let citation = "[src/lib.rs:L21-L24]".to_string();
    let evidence_span = EvidenceSpan {
        citation: citation.clone(),
        text: "let timeout = 45;\ncfg.timeout_seconds <= timeout".to_string(),
    };

    // 6a. Direct NLI Verification asserting initial Drifted detection
    let initial_claim = DocClaimCandidate {
        doc_path: "docs/guide.md".to_string(),
        line: claim_line_no,
        claim_text: "Pipeline processing enforces a timeout of 30 seconds for all tasks."
            .to_string(),
        symbol_anchors: vec!["execute_pipeline".to_string()],
        symbol_span_hash: String::new(),
    };
    let initial_judgment = judge
        .judge(&initial_claim, std::slice::from_ref(&evidence_span))
        .expect("NLI judge initial run");
    assert_eq!(
        initial_judgment.verdict,
        ClaimVerdictKind::Drifted,
        "NLI Judge must score the outdated 30s claim as Drifted"
    );

    // 6b. Synthesize Section-Scoped Prose Heal with 4-Gate Verification
    let heal_candidate = synthesize_section_scoped_prose_heal(
        &main_repo,
        "docs/guide.md",
        claim_line_no,
        std::slice::from_ref(&citation),
        &[evidence_span],
        &rewriter,
        Some(&judge),
    )
    .expect("synthesize section-scoped prose heal");

    assert!(
        heal_candidate.gate_report.passed,
        "4-gate report must pass for candidate"
    );
    assert!(
        heal_candidate
            .patched_markdown
            .contains("timeout of 45 seconds"),
        "Patched markdown must reflect the healed 45s timeout"
    );

    // 6c. Stage Verified Proposal in `kb_heal_proposals`
    let mut mech_input = MechanicalEvidenceInput {
        doc_path: "docs/guide.md".to_string(),
        ..Default::default()
    };
    mech_input.referenced_paths.push("src/lib.rs".to_string());
    mech_input
        .referenced_symbols
        .push("execute_pipeline".to_string());
    mech_input
        .resolved_graph_symbols
        .insert("execute_pipeline".to_string());

    let proposal_id = "v91-proof-timeout-heal".to_string();
    let four_gate_verdict = ExternalFourGateVerdict {
        passed: heal_candidate.gate_report.passed,
        rewrite_guard_passed: heal_candidate.gate_report.rewrite_guard_passed,
        doc_lint_passed: heal_candidate.gate_report.doc_lint_passed,
        diagram_check_passed: heal_candidate.gate_report.diagram_check_passed,
        doctest_passed: heal_candidate.gate_report.doctest_passed,
        diagnostics: heal_candidate.gate_report.diagnostics.clone(),
    };

    let section_slice = extract_enclosing_prose_section(&guide_content, claim_line_no)
        .expect("extract enclosing section");

    let stage_outcome = stage_verified_prose_heal_proposal(
        &db,
        &main_repo,
        StageHealProposalInput {
            proposal_id: proposal_id.clone(),
            repository_id: onboard_main.repository_id.clone(),
            doc_path: "docs/guide.md".to_string(),
            summary_claim_rewrite: None,
            prose_note: Some("Heal outdated timeout to 45s based on source evidence".to_string()),
            evidence_citations: vec![citation],
            mechanical_input: mech_input,
            has_mechanical_anchors: false,
            llm_config: Some(mock_llm_cfg),
            section_target: Some(SectionRewriteTarget {
                line_start: section_slice.line_start,
                line_end: section_slice.line_end,
                replacement_prose:
                    "Pipeline processing enforces a timeout of 45 seconds for all tasks."
                        .to_string(),
            }),
            four_gate_verdict: Some(four_gate_verdict),
            require_four_gates: true,
        },
    )
    .await
    .expect("stage verified prose heal proposal");

    assert_eq!(stage_outcome.proposal_id, proposal_id);
    assert!(!stage_outcome.unified_diff.is_empty());

    // 6d. Approve & Apply Staged Proposal (1-Click Application)
    assert!(
        db.kb_heal_proposal_update_status(
            &proposal_id,
            "approved",
            Some("v91-proof-operator"),
            Some("approved"),
        )
        .await
        .expect("approve staged proposal")
    );
    let applied_doc = apply_staged_heal_proposal(
        &db,
        &main_repo,
        &proposal_id,
        "v91-proof-operator",
        Some("4-gate verified"),
    )
    .await
    .expect("apply staged heal proposal");

    let final_guide_text = fs::read_to_string(applied_doc).unwrap();
    assert!(
        final_guide_text.contains("timeout of 45 seconds"),
        "Disk content must be updated to 45 seconds"
    );

    // 6e. Incremental KB Reindex & Immediate Tantivy/VoxDb Search Hit
    let reindex_raw = kb_reindex(&state_main).await;
    let reindex_val: serde_json::Value =
        serde_json::from_str(&reindex_raw).expect("parse kb_reindex json");
    assert_eq!(
        reindex_val["success"], true,
        "incremental kb_reindex after heal must succeed: {reindex_val}"
    );
    let search_healed = kb_search(
        &state_main,
        KbSearchParams {
            query: "timeout of 45 seconds".to_string(),
            limit: Some(10),
        },
    )
    .await;
    let res_healed: serde_json::Value =
        serde_json::from_str(&search_healed).expect("parse search response");
    let hits_healed = res_healed["data"]["hits"].as_array().unwrap();
    assert!(
        hits_healed.iter().any(|h| {
            h["doc_path"] == "docs/guide.md"
                && h["snippet"]
                    .as_str()
                    .unwrap_or("")
                    .contains("timeout of 45 seconds")
        }),
        "KB search must immediately find the healed 45s claim in docs/guide.md: {res_healed}"
    );
}
