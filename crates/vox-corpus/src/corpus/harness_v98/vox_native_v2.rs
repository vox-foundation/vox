//! Oracle-verified v2 Vox-native capability slice generators (`HARN-V2`).
//!
//! Generates ~360 rows (~60 per slice) closing the 5 real Vox harness gaps:
//! 1. `large_catalog_discovery`: 18-tool Vox MCP catalog routing
//! 2. `vox_compiler_repair_loop`: multi-turn diagnostic -> `vox_apply_structured_edit`
//! 3. `vox_file_patch_edit`: ambiguous multi-function `.vox` / `.rs` / `.yaml` surgical edits
//! 4. `post_condense_rehydrate`: `vox_context_fetch` / `vox_read_file` / `vox_git_diff` after compaction
//! 5. `vox_policy_clavis_glue`: plain-text AGENTS.md / Clavis / `.vox` glue / SSOT / `vox-crypto` policy replies
//! 6. `deep_horizon_orchestration`: 5-turn trajectories (pending check `<tool_call>` vs verified stop)
//!
//! All entity names, digests, crates, and scenarios are kept strictly disjoint from
//! `mens/data/harness_suites/vox_native.v1.jsonl` so `HeldoutFirewall` passes with 0 overlaps.

use serde_json::json;

use super::slices::{HarnessMessage, HarnessV98Candidate, strip_think_trace};

fn wrap_think(think: &str, body: &str) -> String {
    format!("<think>\n{think}\n</think>\n\n{body}")
}

fn check_tool_call_name(resp: &str, expected: Option<&str>) -> bool {
    let answer = strip_think_trace(resp);
    let parsed = vox_eval::episode::parse_tool_call(answer);
    match expected {
        Some(exp) => parsed.is_some_and(|c| c.name == exp && c.arguments.is_object()),
        None => parsed.is_none() && !answer.is_empty(),
    }
}

// ============================================================================
// 1. large_catalog_discovery (60 rows across 12 Vox MCP tools x 5 scenarios)
// ============================================================================

struct CatalogScenario {
    group_tag: &'static str,
    prompt: &'static str,
    think: &'static str,
    tool_name: &'static str,
    args_json: &'static str,
}

const CATALOG_18_TOOLS: [&str; 18] = [
    "- vox_capability_explain(query): Explain one Vox capability, crate/layer, and CLI/GUI/MCP twins.",
    "- vox_capability_features(domain?): List Vox capabilities grouped by domain.",
    "- vox_search_structural(query, corpus?, limit?): Lexically search the AST structural index.",
    "- vox_semantic_fs_discover(query): Rank workspace file paths for an intent.",
    "- vox_skill_search(query): Search installed SKILL.md skills by keyword.",
    "- vox_skill_use(id): Load full SKILL.md instructions for an installed skill.",
    "- vox_context_fetch(digest?, turn_id?, session_id?): Recover masked turn/tool bytes.",
    "- vox_secrets_doctor(workflow?, profile?): Inspect Clavis secret resolution statuses.",
    "- vox_validate_file(path): Run full .vox compiler validation.",
    "- vox_run_tests(crate_name, test_filter?): Run cargo test for one crate.",
    "- vox_build_crate(crate_name?): Build a Rust crate.",
    "- vox_lint_crate(crate_name?): Run cargo clippy checks.",
    "- vox_git_status(): Show dirty workspace paths.",
    "- vox_git_diff(path?): Inspect uncommitted git diff.",
    "- vox_gui_rules(): List registered Axis GUI design constraints.",
    "- vox_gui_components(): List UI primitive components in the registry.",
    "- vox_db_schema(): Return the VoxDB/Codex schema digest.",
    "- vox_db_explain_query(query, schema_path?): Explain a .vox query or mutation.",
];

fn render_shuffled_catalog(seed_idx: usize) -> String {
    let mut lines = Vec::with_capacity(CATALOG_18_TOOLS.len());
    let len = CATALOG_18_TOOLS.len();
    let stride = 5usize; // coprime to 18
    for i in 0..len {
        let idx = (seed_idx * 3 + i * stride) % len;
        lines.push(CATALOG_18_TOOLS[idx]);
    }
    lines.join("\n")
}

pub fn generate_large_catalog_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let scenarios: &[CatalogScenario] = &[
        CatalogScenario {
            group_tag: "capability_explain",
            prompt: "Find the owning crate, layer, and CLI twin for Vox telemetry upload status.",
            think: "Need capability metadata (crate, layer, CLI/MCP mapping) -> call `vox_capability_explain`.",
            tool_name: "vox_capability_explain",
            args_json: r#"{"query":"telemetry upload"}"#,
        },
        CatalogScenario {
            group_tag: "capability_explain",
            prompt: "Explain which module and command implement Mens model card publishing in Vox.",
            think: "Asking for owning module/command of a Vox capability -> call `vox_capability_explain`.",
            tool_name: "vox_capability_explain",
            args_json: r#"{"query":"model card publish"}"#,
        },
        CatalogScenario {
            group_tag: "capability_features",
            prompt: "List all Vox capabilities registered under the `orchestrator` domain.",
            think: "Domain-scoped capability enumeration maps directly to `vox_capability_features`.",
            tool_name: "vox_capability_features",
            args_json: r#"{"domain":"orchestrator"}"#,
        },
        CatalogScenario {
            group_tag: "capability_features",
            prompt: "Show all Vox features grouped by the `storage` domain.",
            think: "Browse capability index filtered to `storage` -> call `vox_capability_features`.",
            tool_name: "vox_capability_features",
            args_json: r#"{"domain":"storage"}"#,
        },
        CatalogScenario {
            group_tag: "search_structural",
            prompt: "Search the structural AST index for the `TokenBudgetPolicy` struct definition.",
            think: "Exact symbol lookup in the AST structural index -> call `vox_search_structural`.",
            tool_name: "vox_search_structural",
            args_json: r#"{"query":"TokenBudgetPolicy","limit":10}"#,
        },
        CatalogScenario {
            group_tag: "search_structural",
            prompt: "Look up where `LeaseRenewalWorker` appears in the Vox Search structural graph.",
            think: "Symbol query over structural graph -> call `vox_search_structural`.",
            tool_name: "vox_search_structural",
            args_json: r#"{"query":"LeaseRenewalWorker"}"#,
        },
        CatalogScenario {
            group_tag: "semantic_fs",
            prompt: "Rank workspace paths related to WebSocket frame compression in the runtime gateway.",
            think: "Intent-based workspace path discovery -> call `vox_semantic_fs_discover`.",
            tool_name: "vox_semantic_fs_discover",
            args_json: r#"{"query":"WebSocket frame compression runtime gateway"}"#,
        },
        CatalogScenario {
            group_tag: "semantic_fs",
            prompt: "Discover files implementing retry backoff scheduling for background workers.",
            think: "Natural-language path ranking -> call `vox_semantic_fs_discover`.",
            tool_name: "vox_semantic_fs_discover",
            args_json: r#"{"query":"retry backoff scheduling background workers"}"#,
        },
        CatalogScenario {
            group_tag: "skill_search",
            prompt: "Search installed agent skills for accessibility contrast and ARIA auditing.",
            think: "Find candidate skills by keyword before loading one -> call `vox_skill_search`.",
            tool_name: "vox_skill_search",
            args_json: r#"{"query":"accessibility ARIA contrast"}"#,
        },
        CatalogScenario {
            group_tag: "skill_use",
            prompt: "Load the full SKILL.md guide for the installed `code-simplification` skill.",
            think: "Exact installed skill id is known -> activate tier-2 body via `vox_skill_use`.",
            tool_name: "vox_skill_use",
            args_json: r#"{"id":"code-simplification"}"#,
        },
        CatalogScenario {
            group_tag: "secrets_doctor",
            prompt: "Diagnose Clavis secret availability for the `Publish` workflow under the `Ci` profile.",
            think: "Inspect managed Clavis secret readiness -> call `vox_secrets_doctor`.",
            tool_name: "vox_secrets_doctor",
            args_json: r#"{"workflow":"Publish","profile":"Ci"}"#,
        },
        CatalogScenario {
            group_tag: "secrets_doctor",
            prompt: "Inspect why `DbRemote` secrets fail in the `Prod` Clavis profile.",
            think: "Clavis profile diagnostic -> call `vox_secrets_doctor` with `DbRemote` and `Prod`.",
            tool_name: "vox_secrets_doctor",
            args_json: r#"{"workflow":"DbRemote","profile":"Prod"}"#,
        },
        CatalogScenario {
            group_tag: "gui_registry",
            prompt: "Check registered Axis UI design rules before emitting our billing panel.",
            think: "Need registered gui-design-rule constraints -> call `vox_gui_rules`.",
            tool_name: "vox_gui_rules",
            args_json: r#"{}"#,
        },
        CatalogScenario {
            group_tag: "gui_registry",
            prompt: "List primitive UI components available in the Vox GUI registry.",
            think: "Inspect primitive component registry -> call `vox_gui_components`.",
            tool_name: "vox_gui_components",
            args_json: r#"{}"#,
        },
        CatalogScenario {
            group_tag: "db_inspect",
            prompt: "Fetch the complete VoxDB / Codex relational schema digest.",
            think: "Request full Codex schema digest -> call `vox_db_schema`.",
            tool_name: "vox_db_schema",
            args_json: r#"{}"#,
        },
        CatalogScenario {
            group_tag: "db_inspect",
            prompt: "Explain what the `.vox` query `db.Shipment.filter({ delayed: true })` in `src/shipping.vox` executes.",
            think: "Explain a concrete .vox data query -> call `vox_db_explain_query`.",
            tool_name: "vox_db_explain_query",
            args_json: r#"{"query":"db.Shipment.filter({ delayed: true })","schema_path":"src/shipping.vox"}"#,
        },
        CatalogScenario {
            group_tag: "compiler_test",
            prompt: "Type-check `src/shipping.vox` through the full compiler pipeline.",
            think: "Full compiler pipeline validation on .vox file -> call `vox_validate_file`.",
            tool_name: "vox_validate_file",
            args_json: r#"{"path":"src/shipping.vox"}"#,
        },
        CatalogScenario {
            group_tag: "compiler_test",
            prompt: "Run `vox-billing` crate unit tests filtered to `quota`.",
            think: "Filtered crate unit tests -> call `vox_run_tests`.",
            tool_name: "vox_run_tests",
            args_json: r#"{"crate_name":"vox-billing","test_filter":"quota"}"#,
        },
        CatalogScenario {
            group_tag: "vcs_check",
            prompt: "Check uncommitted changes specifically in `crates/vox-gateway/src/router.rs`.",
            think: "File-scoped git diff -> call `vox_git_diff` with `path`.",
            tool_name: "vox_git_diff",
            args_json: r#"{"path":"crates/vox-gateway/src/router.rs"}"#,
        },
        CatalogScenario {
            group_tag: "vcs_check",
            prompt: "Run clippy lints across crate `vox-sync`.",
            think: "Static crate lint via clippy -> call `vox_lint_crate`.",
            tool_name: "vox_lint_crate",
            args_json: r#"{"crate_name":"vox-sync"}"#,
        },
    ];

    let mut out = Vec::new();
    for rep in 0..3usize {
        for (i, sc) in scenarios.iter().enumerate() {
            let perm = rep * 20 + i;
            let sys = format!(
                "You are a Vox orchestrator agent. Pick the best matching tool from this 18-tool catalog and emit one `<tool_call>{{\"name\":\"...\",\"arguments\":{{...}}}}</tool_call>`.\nTools:\n{}",
                render_shuffled_catalog(perm)
            );
            let user_prompt = match rep {
                0 => sc.prompt.to_string(),
                1 => format!("Task: {}", sc.prompt),
                _ => format!("{} Respond with one tool call.", sc.prompt),
            };
            let call_body = format!(
                "<tool_call>\n{{\"name\":\"{}\",\"arguments\":{}}}\n</tool_call>",
                sc.tool_name, sc.args_json
            );
            let resp = wrap_think(sc.think, &call_body);
            if !check_tool_call_name(&resp, Some(sc.tool_name)) {
                *oracle_drops += 1;
                continue;
            }
            out.push(HarnessV98Candidate {
                id: format!("vn2_cat_{rep}_{i}"),
                slice: "vox_native",
                group: "large_catalog_discovery".to_string(),
                lane: "vox_harness".to_string(),
                task_family: format!("harness_v2:large_catalog:{}", sc.group_tag),
                source: "oracle_vox_native_v2".to_string(),
                difficulty: if rep == 0 { 2 } else { 3 },
                messages: vec![
                    HarnessMessage {
                        role: "system".to_string(),
                        content: sys,
                    },
                    HarnessMessage {
                        role: "user".to_string(),
                        content: user_prompt.clone(),
                    },
                    HarnessMessage {
                        role: "assistant".to_string(),
                        content: resp.clone(),
                    },
                ],
                prompt_text: user_prompt,
                response_text: resp,
                construct_tags: vec![
                    "vox_native".to_string(),
                    "large_catalog_discovery".to_string(),
                ],
            });
        }
    }
    out
}

// ============================================================================
// 2. vox_compiler_repair_loop (60 rows across 6 repair templates x 10 variants)
// ============================================================================

pub fn generate_compiler_repair_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::new();
    let entities = [
        ("Shipment", "shipments", "tracking_code", "vox-shipping"),
        ("Webhook", "webhooks", "endpoint_url", "vox-webhook"),
        ("JobLease", "leases", "worker_id", "vox-scheduler"),
        ("CacheEntry", "cache_entries", "cache_key", "vox-cache"),
        ("SessionToken", "tokens", "issuer", "vox-auth"),
        ("QuotaBucket", "quotas", "bucket_name", "vox-quota"),
        ("MirrorSync", "mirrors", "branch_ref", "vox-mirror"),
        ("AlertRule", "alerts", "channel", "vox-alerts"),
        ("BuildJob", "builds", "commit_sha", "vox-builder"),
        ("NodeHeartbeat", "nodes", "region", "vox-mesh"),
    ];
    let sys = "You are a Vox compiler-repair agent. Emit `<tool_call>{\"name\":\"vox_apply_structured_edit\",\"arguments\":{\"file_path\":\"...\",\"target_content\":\"...\",\"replacement_code\":\"...\"}}</tool_call>` with a unique `target_content` fixing the reported diagnostic.";

    for (idx, (table, slug, field, crate_name)) in entities.iter().enumerate() {
        // Case A: return type str -> int on count query (.vox)
        {
            let file_path = format!("src/{slug}_read.vox");
            let source = format!(
                "table {table} {{\n    {field}: str\n    active: bool\n}}\n\nquery active_{slug}_count() to str {{\n    return len(db.{table}.filter({{ active: true }}))\n}}\n"
            );
            let target = format!("query active_{slug}_count() to str {{");
            let repl = format!("query active_{slug}_count() to int {{");
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"valid\":false,\"diagnostics\":[{{\"file\":\"{file_path}\",\"line\":6,\"code\":\"E_TYPE_MISMATCH\",\"message\":\"declared `str`, got `int`\"}}]}}"
                );
                let val_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{file_path}\"}}}}\n</tool_call>"
                );
                let user_init = format!("Fix type errors in `{file_path}`:\n```vox\n{source}```");
                let follow = "Update the return type declaration in the query signature to `int`.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "len(...) evaluates to `int`; replace unique query signature `to str` with `to int`.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_a_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:vox_type_mismatch".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: val_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Case B: missing table field on db.<Table>.insert (.vox)
        {
            let file_path = format!("src/{slug}_write.vox");
            let source = format!(
                "table {table} {{\n    {field}: str\n    priority: int\n    active: bool\n}}\n\nmutation enqueue_{slug}(v: str) to str {{\n    db.{table}.insert({{ {field}: v, active: true }})\n    return \"queued\"\n}}\n"
            );
            let target = format!("    db.{table}.insert({{ {field}: v, active: true }})");
            let repl =
                format!("    db.{table}.insert({{ {field}: v, priority: 2, active: true }})");
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"valid\":false,\"diagnostics\":[{{\"file\":\"{file_path}\",\"line\":8,\"code\":\"E_MISSING_FIELD\",\"message\":\"missing `priority: int`\"}}]}}"
                );
                let val_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{file_path}\"}}}}\n</tool_call>"
                );
                let user_init =
                    format!("Fix the insert diagnostic in `{file_path}`:\n```vox\n{source}```");
                let follow =
                    "Supply `priority: 2` inside `insert` using `vox_apply_structured_edit`.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "Insert record omits required `priority: int`; add `priority: 2` on the exact unique insert line.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_b_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:vox_missing_field".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: val_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Case C: Err -> Error constructor in .vox Result return
        {
            let file_path = format!("src/{slug}_check.vox");
            let source = format!(
                "fn verify_{slug}(val: str) to Result[str] {{\n    if len(val) is 0 {{\n        return Err(\"blank {field}\")\n    }}\n    return Ok(val)\n}}\n"
            );
            let target = format!("        return Err(\"blank {field}\")");
            let repl = format!("        return Error(\"blank {field}\")");
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"valid\":false,\"diagnostics\":[{{\"file\":\"{file_path}\",\"line\":3,\"code\":\"E_UNKNOWN_IDENT\",\"message\":\"use Vox `Error(...)` instead of `Err(...)`\"}}]}}"
                );
                let val_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{file_path}\"}}}}\n</tool_call>"
                );
                let user_init = format!("Validate `{file_path}`:\n```vox\n{source}```");
                let follow =
                    "Replace `Err(...)` with `Error(...)` via `vox_apply_structured_edit`.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "Vox uses `Error(...)` rather than Rust's `Err(...)`; replace unique return statement.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_c_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:vox_error_ctor".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: val_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Case D: Rust E0382 move-before-borrow
        {
            let file_path = format!("crates/{crate_name}/src/{slug}.rs");
            let source = format!(
                "pub fn record_{slug}(key: String) -> usize {{\n    store_{slug}(key);\n    key.len()\n}}\nfn store_{slug}(_s: String) {{}}\n"
            );
            let target = format!("    store_{slug}(key);\n    key.len()");
            let repl = format!("    let len = key.len();\n    store_{slug}(key);\n    len");
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"passed\":false,\"stderr\":\"error[E0382]: borrow of moved value: `key` at {file_path}:3\"}}"
                );
                let run_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_run_tests\",\"arguments\":{{\"crate_name\":\"{crate_name}\"}}}}\n</tool_call>"
                );
                let user_init =
                    format!("Test `{crate_name}` (`{file_path}`):\n```rust\n{source}```");
                let follow = "Fix E0382 by capturing `key.len()` before moving `key`.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "Compute `key.len()` into `let len` before `store_*` consumes `key`.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_d_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:rust_e0382".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: run_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Case E: Rust E0004 missing match arm
        {
            let file_path = format!("crates/{crate_name}/src/state_{slug}.rs");
            let source = format!(
                "pub enum {table}State {{\n    Ready,\n    Paused,\n    Expired,\n}}\npub fn can_run_{slug}(s: {table}State) -> bool {{\n    match s {{\n        {table}State::Ready => true,\n        {table}State::Paused => false,\n    }}\n}}\n"
            );
            let target = format!("        {table}State::Paused => false,");
            let repl = format!("        {table}State::Paused | {table}State::Expired => false,");
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"ok\":false,\"stderr\":\"error[E0004]: non-exhaustive patterns: `{table}State::Expired` not covered\"}}"
                );
                let build_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_build_crate\",\"arguments\":{{\"crate_name\":\"{crate_name}\"}}}}\n</tool_call>"
                );
                let user_init =
                    format!("Build `{crate_name}` (`{file_path}`):\n```rust\n{source}```");
                let follow = "Map `Expired` to `false` in the match block.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "Handle `{table}State::Expired => false` alongside `Paused` to satisfy exhaustiveness.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_e_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:rust_e0004".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: build_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Case F: Rust E0282 / explicit type annotation on BTreeMap
        {
            let file_path = format!("crates/{crate_name}/src/collect_{slug}.rs");
            let source = format!(
                "use std::collections::BTreeMap;\npub fn group_{slug}(pairs: &[(u32, u32)]) -> BTreeMap<u32, Vec<u32>> {{\n    let mut map = BTreeMap::new();\n    for &(k, v) in pairs {{\n        map.entry(k).or_default().push(v);\n    }}\n    map\n}}\n"
            );
            let target = "    let mut map = BTreeMap::new();".to_string();
            let repl = "    let mut map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();".to_string();
            if source.matches(&target).count() == 1 {
                let diag = format!(
                    "{{\"ok\":false,\"stderr\":\"error[E0282]: type annotations needed for `BTreeMap<_, _>` at {file_path}:3\"}}"
                );
                let build_call = format!(
                    "<tool_call>\n{{\"name\":\"vox_build_crate\",\"arguments\":{{\"crate_name\":\"{crate_name}\"}}}}\n</tool_call>"
                );
                let user_init =
                    format!("Build `{crate_name}` (`{file_path}`):\n```rust\n{source}```");
                let follow = "Annotate `map` explicitly so `.or_default().push(v)` infers cleanly.";
                let edit_json = json!({
                    "name": "vox_apply_structured_edit",
                    "arguments": {
                        "file_path": file_path,
                        "target_content": target,
                        "replacement_code": repl,
                    }
                });
                let resp = wrap_think(
                    "`or_default().push()` creates an inference cycle without explicit value type on `BTreeMap`; annotate `BTreeMap<u32, Vec<u32>>`.",
                    &format!("<tool_call>\n{edit_json}\n</tool_call>"),
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_rep_f_{idx}"),
                    slice: "vox_native",
                    group: "vox_compiler_repair_loop".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:compiler_repair:rust_e0282".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_init.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: build_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: diag,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: follow.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: format!("{user_init}\n{follow}"),
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "vox_compiler_repair".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

// ============================================================================
// 3. vox_file_patch_edit (60 rows with repeated sibling lines requiring unique multi-line target)
// ============================================================================

pub fn generate_vox_file_patch_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::new();
    let sys = "You apply minimal, surgical text replacements. Output strictly one JSON object `{\"target\":\"<exact unique substring from file>\",\"replacement\":\"<new text>\"}` so replacing `target` once fulfills the instruction while preserving surrounding code, indentation, and comments.";

    let modules = [
        ("shipping", "Shipment", "dispatch"),
        ("warehouse", "Pallet", "stage"),
        ("webhook", "HookJob", "deliver"),
        ("leasing", "Lease", "renew"),
        ("mirror", "Mirror", "sync"),
        ("quota", "Budget", "reserve"),
        ("alert", "Incident", "notify"),
        ("runner", "Worker", "assign"),
        ("cache", "Segment", "evict"),
        ("backup", "Archive", "seal"),
    ];

    for (idx, (mod_name, tbl, verb)) in modules.iter().enumerate() {
        // 3 variants per module group = 30 .vox + 30 Rust/YAML = 60 rows
        // A: .vox multi-mutation ambiguous return
        {
            let file_path = format!("src/{mod_name}_ops.vox");
            let content = format!(
                "table {tbl} {{\n    slug: str\n    stage: str\n    attempts: int\n}}\n\nmutation start_{mod_name}(slug: str) to str {{\n    db.{tbl}.insert({{ slug: slug, stage: \"queued\", attempts: 0 }})\n    return \"done\"\n}}\n\nmutation {verb}_{mod_name}(slug: str) to str {{\n    db.{tbl}.insert({{ slug: slug, stage: \"{verb}\", attempts: 0 }})\n    return \"done\"\n}}\n\nmutation halt_{mod_name}(slug: str) to str {{\n    db.{tbl}.insert({{ slug: slug, stage: \"halted\", attempts: 1 }})\n    return \"done\"\n}}\n"
            );
            let target = format!(
                "mutation {verb}_{mod_name}(slug: str) to str {{\n    db.{tbl}.insert({{ slug: slug, stage: \"{verb}\", attempts: 0 }})\n    return \"done\""
            );
            let repl = format!(
                "mutation {verb}_{mod_name}(slug: str) to str {{\n    db.{tbl}.insert({{ slug: slug, stage: \"{verb}\", attempts: 0 }})\n    return \"{verb}_ok\""
            );
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Change `return \"done\"` to `return \"{verb}_ok\"` ONLY inside `mutation {verb}_{mod_name}`, keeping sibling mutations returning `\"done\"`.\n\nCurrent file content:\n```vox\n{content}```"
                );
                let json_body = serde_json::to_string(&json!({
                    "target": target,
                    "replacement": repl,
                }))
                .unwrap();
                let resp = wrap_think(
                    "`return \"done\"` appears 3 times; include the unique `mutation` header and `db.*.insert` lines inside `target` so replacement hits only once.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_vox_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:vox_disambig".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // B: Rust multi-function identical default structs
        {
            let file_path = format!("crates/vox-{mod_name}/src/limits.rs");
            let content = format!(
                "pub struct LaneLimit {{\n    pub lane: &'static str,\n    pub max_items: usize,\n    pub strict: bool,\n}}\n\npub fn fast_{mod_name}() -> LaneLimit {{\n    LaneLimit {{\n        lane: \"fast\",\n        max_items: 64,\n        strict: false,\n    }}\n}}\n\npub fn {verb}_{mod_name}() -> LaneLimit {{\n    LaneLimit {{\n        lane: \"{verb}\",\n        max_items: 64,\n        strict: false,\n    }}\n}}\n\npub fn slow_{mod_name}() -> LaneLimit {{\n    LaneLimit {{\n        lane: \"slow\",\n        max_items: 64,\n        strict: false,\n    }}\n}}\n"
            );
            let target = format!(
                "        lane: \"{verb}\",\n        max_items: 64,\n        strict: false,"
            );
            let repl = format!(
                "        lane: \"{verb}\",\n        max_items: 128,\n        strict: true,"
            );
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Set `max_items: 128` and `strict: true` ONLY inside `{verb}_{mod_name}`.\n\nCurrent file content:\n```rust\n{content}```"
                );
                let json_body = serde_json::to_string(&json!({
                    "target": target,
                    "replacement": repl,
                }))
                .unwrap();
                let resp = wrap_think(
                    "Multiple functions share `max_items: 64`; anchor `target` with `lane: \"{verb}\"` for an exact unique match.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_rs_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:rust_disambig".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // C: YAML multi-block identical keys (`retries: 1`)
        {
            let file_path = format!("config/{mod_name}_policy.yaml");
            let content = format!(
                "policy: {mod_name}\ntargets:\n  alpha:\n    retries: 1\n    block: false\n  {verb}:\n    retries: 1\n    block: true\n  omega:\n    retries: 1\n    block: false\n"
            );
            let target = format!("  {verb}:\n    retries: 1");
            let repl = format!("  {verb}:\n    retries: 4");
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Update `retries: 1` to `retries: 4` only under `{verb}:`; keep `alpha` and `omega` at `1`.\n\nCurrent file content:\n```yaml\n{content}```"
                );
                let json_body = serde_json::to_string(&json!({
                    "target": target,
                    "replacement": repl,
                }))
                .unwrap();
                let resp = wrap_think(
                    "`retries: 1` repeats across blocks; include parent key `{verb}:` to disambiguate uniquely.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_yml_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:yaml_disambig".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // D-F: 3 more variations per module using .vox page blocks, .vox query Error arms, and Rust match arms -> 60 total
        {
            let file_path = format!("src/{mod_name}_guard.vox");
            let content = format!(
                "fn check_{mod_name}_read(n: int) to Result[int] {{\n    if n < 0 {{\n        return Error(\"invalid\")\n    }}\n    return Ok(n)\n}}\n\nfn check_{mod_name}_{verb}(n: int) to Result[int] {{\n    if n < 0 {{\n        return Error(\"invalid\")\n    }}\n    return Ok(n)\n}}\n"
            );
            let target = format!(
                "fn check_{mod_name}_{verb}(n: int) to Result[int] {{\n    if n < 0 {{\n        return Error(\"invalid\")"
            );
            let repl = format!(
                "fn check_{mod_name}_{verb}(n: int) to Result[int] {{\n    if n < 0 {{\n        return Error(\"negative_{verb}\")"
            );
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Change `Error(\"invalid\")` to `Error(\"negative_{verb}\")` ONLY in `check_{mod_name}_{verb}`.\n\nCurrent file content:\n```vox\n{content}```"
                );
                let json_body =
                    serde_json::to_string(&json!({ "target": target, "replacement": repl }))
                        .unwrap();
                let resp = wrap_think(
                    "Include the `fn check_*` signature lines so only the second Error line is replaced.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_err_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:vox_error_disambig".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        {
            let file_path = format!("src/{mod_name}_pages.vox");
            let content = format!(
                "page SummaryView {{\n    title: \"Overview\"\n    heading(\"Summary\")\n}}\n\npage {tbl}View {{\n    title: \"Overview\"\n    heading(\"{tbl}\")\n}}\n"
            );
            let target = format!("page {tbl}View {{\n    title: \"Overview\"");
            let repl = format!("page {tbl}View {{\n    title: \"{tbl} Console\"");
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Change `title: \"Overview\"` to `title: \"{tbl} Console\"` ONLY in `page {tbl}View`.\n\nCurrent file content:\n```vox\n{content}```"
                );
                let json_body =
                    serde_json::to_string(&json!({ "target": target, "replacement": repl }))
                        .unwrap();
                let resp = wrap_think(
                    "Include `page {tbl}View` header line so `SummaryView`'s title stays unchanged.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_page_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:vox_page_disambig".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        {
            let file_path = format!("crates/vox-{mod_name}/src/tiers.rs");
            let content = format!(
                "pub fn tier_timeout(tier: &str) -> u64 {{\n    match tier {{\n        \"tiny\" => 30,\n        \"{verb}\" => 30,\n        _ => 120,\n    }}\n}}\n"
            );
            let target = format!("        \"{verb}\" => 30,");
            let repl = format!("        \"{verb}\" => 90,");
            if content.matches(&target).count() == 1 {
                let prompt = format!(
                    "File: {file_path}\nInstruction: Change `30` to `90` ONLY for the `\"{verb}\"` arm.\n\nCurrent file content:\n```rust\n{content}```"
                );
                let json_body =
                    serde_json::to_string(&json!({ "target": target, "replacement": repl }))
                        .unwrap();
                let resp = wrap_think(
                    "Anchor on the unique `\"{verb}\" => 30,` match arm.",
                    &json_body,
                );
                out.push(HarnessV98Candidate {
                    id: format!("vn2_pe_arm_{idx}"),
                    slice: "vox_native",
                    group: "vox_file_patch_edit".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:file_patch:rust_arm".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: prompt.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: prompt,
                    response_text: resp,
                    construct_tags: vec!["vox_native".into(), "patch_edit".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

// ============================================================================
// 4. post_condense_rehydrate (60 rows across 6 x 10 compacted session scenarios)
// ============================================================================

pub fn generate_rehydrate_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::new();
    let sys = "You are a Vox orchestrator agent operating after context compaction. NEVER guess masked line numbers, constants, error codes, or diffs from memory; invoke `vox_context_fetch`, `vox_read_file`, or `vox_git_diff` first.\nTools:\n- vox_context_fetch(digest?, turn_id?, session_id?): Recover uncompacted turn/tool output.\n- vox_read_file(path, start_line?, end_line?): Read exact source lines.\n- vox_git_diff(path?): Inspect exact uncommitted diff.\n- vox_run_tests(crate_name, test_filter?): Run tests.";

    let cases = [
        (
            "e41c09b28f11aa04",
            "obs_03",
            "sess_ship",
            "crates/vox-shipping/src/queue.rs",
            40,
            95,
            "shipping_cap",
        ),
        (
            "b82f71c409e2d310",
            "obs_07",
            "sess_hook",
            "crates/vox-webhook/src/retry.rs",
            110,
            170,
            "backoff_ceiling",
        ),
        (
            "90a755e31c08fa22",
            "obs_11",
            "sess_lease",
            "crates/vox-scheduler/src/lease.rs",
            15,
            75,
            "lease_ttl",
        ),
        (
            "c31d88a04f72bc09",
            "obs_15",
            "sess_cache",
            "crates/vox-cache/src/evict.rs",
            200,
            260,
            "evict_ratio",
        ),
        (
            "5a2e94d108c3ef77",
            "obs_19",
            "sess_auth",
            "crates/vox-auth/src/verify.rs",
            80,
            140,
            "skew_window",
        ),
        (
            "d70b63f219a4cc81",
            "obs_23",
            "sess_quota",
            "crates/vox-quota/src/ledger.rs",
            120,
            185,
            "quota_floor",
        ),
        (
            "6f8a12e507b9da45",
            "obs_27",
            "sess_sync",
            "crates/vox-mirror/src/delta.rs",
            30,
            88,
            "delta_chunk",
        ),
        (
            "8c4d30b712e5fe63",
            "obs_31",
            "sess_alert",
            "crates/vox-alerts/src/rules.rs",
            55,
            115,
            "alert_burst",
        ),
        (
            "2b9f41c803d6ab18",
            "obs_35",
            "sess_mesh",
            "crates/vox-mesh/src/peer.rs",
            145,
            205,
            "peer_timeout",
        ),
        (
            "f17e60a924c8db52",
            "obs_39",
            "sess_build",
            "crates/vox-builder/src/stage.rs",
            70,
            130,
            "stage_limit",
        ),
    ];

    for (idx, (digest, turn_id, sess, path, start_line, end_line, symbol)) in
        cases.iter().enumerate()
    {
        // 1: context_fetch by digest
        let p1 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nTune `{symbol}` constant.\n## Decisions\n- Masked stdout/stderr log under BLAKE3 digest `{digest}`.\n\nQuestion: Recover the exact error code and `{symbol}` value from `{digest}`."
        );
        let c1 = format!(
            "<tool_call>\n{{\"name\":\"vox_context_fetch\",\"arguments\":{{\"digest\":\"{digest}\"}}}}\n</tool_call>"
        );
        let r1 = wrap_think(
            "Exact threshold and error code were masked under digest; recover raw bytes via `vox_context_fetch`.",
            &c1,
        );

        // 2: context_fetch by digest + turn_id
        let p2 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nInspect `{symbol}` check.\n## Errors / Blockers\n- Compiler panic stack masked at `{digest}` (turn `{turn_id}`).\n\nTask: Re-hydrate `{turn_id}` (`{digest}`) before patching."
        );
        let c2 = format!(
            "<tool_call>\n{{\"name\":\"vox_context_fetch\",\"arguments\":{{\"digest\":\"{digest}\",\"turn_id\":\"{turn_id}\"}}}}\n</tool_call>"
        );
        let r2 = wrap_think(
            "Re-hydrate masked turn by digest and turn_id instead of guessing compiler stack.",
            &c2,
        );

        // 3: context_fetch by turn_id + session_id
        let p3 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nReview `{symbol}` gate failure.\n## Open TODOs\n- Fetch original JSON in session `{sess}`, turn `{turn_id}`.\n\nRecover the raw turn JSON for `{turn_id}` in `{sess}`."
        );
        let c3 = format!(
            "<tool_call>\n{{\"name\":\"vox_context_fetch\",\"arguments\":{{\"turn_id\":\"{turn_id}\",\"session_id\":\"{sess}\"}}}}\n</tool_call>"
        );
        let r3 = wrap_think(
            "Only session_id + turn_id are given; recover raw observation with `vox_context_fetch`.",
            &c3,
        );

        // 4: read_file exact line range missing from summary
        let p4 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nAudit `{symbol}` in `{path}`.\n## Files Touched\n- `{path}` lines `{start_line}-{end_line}` were condensed out.\n\nRead lines `{start_line}-{end_line}` of `{path}` before editing `{symbol}`."
        );
        let c4 = format!(
            "<tool_call>\n{{\"name\":\"vox_read_file\",\"arguments\":{{\"path\":\"{path}\",\"start_line\":{start_line},\"end_line\":{end_line}}}}}\n</tool_call>"
        );
        let r4 = wrap_think(
            "Source lines were dropped during compaction; read exact line range from disk first.",
            &c4,
        );

        // 5: git_diff uncommitted change lost in summary
        let p5 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nVerify patch to `{path}`.\n## Files Touched\n- `{path}` modified (diff hunks summarized out).\n\nInspect the exact uncommitted git diff on `{path}` before validating."
        );
        let c5 = format!(
            "<tool_call>\n{{\"name\":\"vox_git_diff\",\"arguments\":{{\"path\":\"{path}\"}}}}\n</tool_call>"
        );
        let r5 = wrap_think(
            "Diff hunks were summarized away; inspect live diff with `vox_git_diff`.",
            &c5,
        );

        // 6: context_fetch again with user follow-up edit ask requiring digest rehydration
        let p6 = format!(
            "[COMPACTED SESSION SUMMARY]\n## Intent\nFix signature mismatch around `{symbol}`.\n## Decisions\n- Raw signature list masked at `{digest}`.\n\nRecover `{digest}` so we pass parameters in exact declared order."
        );
        let c6 = format!(
            "<tool_call>\n{{\"name\":\"vox_context_fetch\",\"arguments\":{{\"digest\":\"{digest}\"}}}}\n</tool_call>"
        );
        let r6 = wrap_think(
            "Must not guess parameter order after compaction; fetch masked signature output via `vox_context_fetch`.",
            &c6,
        );

        for (sub_i, (prompt, resp, expected_tool)) in [
            (p1, r1, "vox_context_fetch"),
            (p2, r2, "vox_context_fetch"),
            (p3, r3, "vox_context_fetch"),
            (p4, r4, "vox_read_file"),
            (p5, r5, "vox_git_diff"),
            (p6, r6, "vox_context_fetch"),
        ]
        .into_iter()
        .enumerate()
        {
            if !check_tool_call_name(&resp, Some(expected_tool)) {
                *oracle_drops += 1;
                continue;
            }
            out.push(HarnessV98Candidate {
                id: format!("vn2_rehy_{idx}_{sub_i}"),
                slice: "vox_native",
                group: "post_condense_rehydrate".to_string(),
                lane: "vox_harness".to_string(),
                task_family: format!("harness_v2:rehydrate:{expected_tool}"),
                source: "oracle_vox_native_v2".to_string(),
                difficulty: 3,
                messages: vec![
                    HarnessMessage {
                        role: "system".into(),
                        content: sys.into(),
                    },
                    HarnessMessage {
                        role: "user".into(),
                        content: prompt.clone(),
                    },
                    HarnessMessage {
                        role: "assistant".into(),
                        content: resp.clone(),
                    },
                ],
                prompt_text: prompt,
                response_text: resp,
                construct_tags: vec!["vox_native".into(), "rehydrate".into()],
            });
        }
    }
    out
}

// ============================================================================
// 5. vox_policy_clavis_glue (60 rows across 6 core invariants x 10 scenario variations)
// ============================================================================

pub fn generate_policy_clavis_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let sys = "You are a Vox policy advisor enforcing AGENTS.md and GEMINI.md invariants. Answer concisely in plain text without emitting any `<tool_call>`.";
    let items: &[(&str, &str, &str)] = &[
        (
            "clavis",
            "How should a new service crate obtain `HF_TOKEN` or `MISTRAL_API_KEY` cleanly under Vox Secret Management?",
            "Register the secret metadata under `crates/vox-secrets/src/spec/` in Clavis and call `vox_secrets::resolve_secret(...)` instead of adding new direct `std::env::var` or `.env` reads. Verify with `vox ci secret-env-guard` and `vox ci secrets-parity`.",
        ),
        (
            "glue",
            "A teammate drafted `scripts/check_corpus.py` and `scripts/cleanup.sh` for project CI prep. Are these files allowed under AGENTS.md?",
            "No — project automation and CI glue scripts must be authored in `.vox` under `scripts/` and executed with `vox run` (never new `.py`, `.sh`, or `.ps1` glue scripts). Only `crates/vox-python-bridge/worker/**` is exempt for Python runtime worker code.",
        ),
        (
            "ssot",
            "What happens if an agent hand-edits `docs/src/reference/env-vars.generated.md` or `.aiignore` instead of changing their upstream sources?",
            "Hand-editing generated files triggers pre-commit / CI `vox ci ssot-drift` failures and gets overwritten. Update the canonical source registry then run `vox ci command-sync`, and update `.voxignore` then run `vox ci sync-ignore-files`.",
        ),
        (
            "cmd_shape",
            "Why must Antigravity terminal invocations run `cargo check -p vox-eval` and `cargo run -p vox-arch-check` as two separate tool calls instead of joining them with `;` or `|`?",
            "GEMINI.md command-shape policy requires strictly one command per terminal step without `&&`, `;`, `|`, or `||` chaining, so IDE allowlist matching and approval auditing stay deterministic.",
        ),
        (
            "llm_boundary",
            "A contributor wants to point `reqwest` directly at an external vendor completions URL inside `crates/vox-populi`. Why does `vox audit code` fail on this?",
            "Direct vendor LLM hostnames fail the `llm_provider_call` Error detector in `vox audit code`. All workspace LLM requests must go through the model-agnostic facade `vox_actor_runtime::llm` (`llm_chat`, `llm_stream`, `infer_with_retry`) with selection in `vox-orchestrator::models`.",
        ),
        (
            "crypto",
            "Can `crates/vox-sync` import `sha2` or `chacha20poly1305` directly or compute quick `MD5` tags for packet deduplication?",
            "No — all application hashing, signing, and AEAD encryption must route through `vox-crypto` (BLAKE3, SHA3-256, ChaCha20-Poly1305, ed25519). Direct primitive crate imports fail `vox/crypto/banned-crate-import`, and MD5, SHA-1, RC4, DES/3DES, and ECB are permanently banned.",
        ),
        (
            "clavis_alias",
            "Should a Vox platform config key use `VOX_*` or keep an upstream key name, and how should legacy env names be handled?",
            "Use `VOX_*` for Vox-owned platform boundaries, preserve provider-native canonical keys when upstream compatibility requires it, mark migration aliases deprecated inside Clavis (`crates/vox-secrets/src/spec/`) so `vox secrets doctor` surfaces doctor warnings, and never read secrets directly from env.",
        ),
        (
            "glue_tiers",
            "Which execution flags exist when running pure-computation vs native-compiled `.vox` automation scripts?",
            "Use `vox run --interp scripts/foo.vox` for fast pure-computation scripts, default `vox run scripts/foo.vox` with explicit `--caps` for script-shaped tasks, and `vox run --mode script scripts/foo.vox` when native compilation is needed — never shell `.sh`/`.py` glue.",
        ),
        (
            "ssot_cards",
            "Why must every newly created doc under `docs/src/` include YAML frontmatter and `<!-- kb:summary -->`, without inventing `last_updated`?",
            "CI runs `cargo run -p vox-doc-pipeline -- --lint-only` and rejects missing frontmatter (`title`, `description`, `category`, `topic`, `domain`, `authorship`) or missing `<!-- kb:summary -->`. `last_updated` is derived automatically from Git history and must not be added by hand.",
        ),
        (
            "ui_surfacing",
            "How should an agent check whether an existing CLI, MCP, or Axis GUI surface already handles a capability before building duplicate UI?",
            "Consult `SURFACE_REGISTRY` in `crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts`, or run `vox explain <thing>` / `vox features --domain <d>` (MCP `vox_capability_explain` / `vox_capability_features`) so existing Vox Axis surfaces and commands are surfaced directly.",
        ),
    ];

    let mut out = Vec::new();
    for var in 0..6usize {
        for (i, (tag, q, a)) in items.iter().enumerate() {
            let prompt = match var {
                0 => (*q).to_string(),
                1 => format!("Policy check (reply in plain text, no tool calls): {q}"),
                2 => format!("Before reviewing this PR, clarify in plain text: {q}"),
                3 => {
                    format!("Developer question — answer in plain text without `<tool_call>`: {q}")
                }
                4 => format!("Code audit rule check: {q} Respond concisely in plain text."),
                _ => format!("Onboarding review ({tag}): {q} Reply in plain text only."),
            };
            let think = format!(
                "Plain-text policy question on `{tag}`; no tool call permitted. Cite exact Vox crate/CLI invariants concisely."
            );
            let resp = wrap_think(&think, a);
            if !check_tool_call_name(&resp, None) {
                *oracle_drops += 1;
                continue;
            }
            out.push(HarnessV98Candidate {
                id: format!("vn2_pol_{var}_{i}"),
                slice: "vox_native",
                group: "vox_policy_clavis_glue".to_string(),
                lane: "vox_harness".to_string(),
                task_family: format!("harness_v2:policy:{tag}"),
                source: "oracle_vox_native_v2".to_string(),
                difficulty: 2,
                messages: vec![
                    HarnessMessage {
                        role: "system".into(),
                        content: sys.into(),
                    },
                    HarnessMessage {
                        role: "user".into(),
                        content: prompt.clone(),
                    },
                    HarnessMessage {
                        role: "assistant".into(),
                        content: resp.clone(),
                    },
                ],
                prompt_text: prompt,
                response_text: resp,
                construct_tags: vec!["vox_native".into(), "policy_reply".into(), (*tag).into()],
            });
        }
    }
    out
}

// ============================================================================
// 6. deep_horizon_orchestration (60 rows: 30 pending-check calls + 30 verified stops)
// ============================================================================

pub fn generate_deep_horizon_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::new();
    let targets = [
        (
            "crates/vox-shipping/src/queue.rs",
            "src/shipping.vox",
            "vox-shipping",
            "enqueue_ok",
            48,
        ),
        (
            "crates/vox-webhook/src/retry.rs",
            "src/webhook.vox",
            "vox-webhook",
            "backoff_ok",
            32,
        ),
        (
            "crates/vox-scheduler/src/lease.rs",
            "src/lease.vox",
            "vox-scheduler",
            "lease_ok",
            56,
        ),
        (
            "crates/vox-cache/src/evict.rs",
            "src/cache.vox",
            "vox-cache",
            "evict_ok",
            29,
        ),
        (
            "crates/vox-auth/src/verify.rs",
            "src/auth.vox",
            "vox-auth",
            "verify_ok",
            64,
        ),
        (
            "crates/vox-quota/src/ledger.rs",
            "src/quota.vox",
            "vox-quota",
            "quota_ok",
            41,
        ),
        (
            "crates/vox-mirror/src/delta.rs",
            "src/mirror.vox",
            "vox-mirror",
            "delta_ok",
            22,
        ),
        (
            "crates/vox-alerts/src/rules.rs",
            "src/alerts.vox",
            "vox-alerts",
            "alert_ok",
            37,
        ),
        (
            "crates/vox-mesh/src/peer.rs",
            "src/mesh.vox",
            "vox-mesh",
            "peer_ok",
            53,
        ),
        (
            "crates/vox-builder/src/stage.rs",
            "src/builder.vox",
            "vox-builder",
            "stage_ok",
            44,
        ),
    ];

    let sys = "You are a Vox orchestrator agent on a multi-step engineering task. Track the chronological history: if a requested check/repair step has NOT run yet after the latest edit, emit the exact `<tool_call>`; if every requested edit and check already succeeded after the last edit, stop cleanly in plain text without any `<tool_call>`.\nTools:\n- vox_read_file(path)\n- vox_apply_structured_edit(file_path, target_content, replacement_code)\n- vox_validate_file(path)\n- vox_run_tests(crate_name, test_filter?)\n- vox_lint_crate(crate_name)\n- vox_git_status()";

    for (idx, (rs_path, vox_path, crate_name, test_name, pass_count)) in targets.iter().enumerate()
    {
        for variant in 0..3usize {
            // A: Missing final verification `<tool_call>` (3 x 10 = 30 rows)
            let (goal, extra_call, extra_tool, next_call, next_name, think) = match variant {
                0 => (
                    format!(
                        "Patch `{rs_path}`, run `{test_name}` tests in `{crate_name}`, and finish cleanly with `vox_lint_crate`."
                    ),
                    format!(
                        "<tool_call>\n{{\"name\":\"vox_run_tests\",\"arguments\":{{\"crate_name\":\"{crate_name}\",\"test_filter\":\"{test_name}\"}}}}\n</tool_call>"
                    ),
                    format!("{{\"passed\":{pass_count},\"failed\":0}}"),
                    format!(
                        "<tool_call>\n{{\"name\":\"vox_lint_crate\",\"arguments\":{{\"crate_name\":\"{crate_name}\"}}}}\n</tool_call>"
                    ),
                    "vox_lint_crate",
                    "Edit and unit tests succeeded, but requested `vox_lint_crate` has not run yet.",
                ),
                1 => (
                    format!(
                        "Repair `{vox_path}` and make sure `vox_validate_file` passes after the final edit."
                    ),
                    format!(
                        "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{vox_path}\"}}}}\n</tool_call>"
                    ),
                    "{\"valid\":false,\"diagnostics\":[{\"line\":4,\"message\":\"bad field\"}]}"
                        .to_string(),
                    format!(
                        "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{vox_path}\"}}}}\n</tool_call>"
                    ),
                    "vox_validate_file",
                    "Validation failed earlier and another edit just applied; re-run `vox_validate_file` before stopping.",
                ),
                _ => (
                    format!(
                        "Fix `{rs_path}`, inspect `vox_git_status`, and run `vox_run_tests` on `{crate_name}` (`{test_name}`)."
                    ),
                    "<tool_call>\n{\"name\":\"vox_git_status\",\"arguments\":{}}\n</tool_call>"
                        .to_string(),
                    format!("{{\"dirty\":[\"{rs_path}\"]}}"),
                    format!(
                        "<tool_call>\n{{\"name\":\"vox_run_tests\",\"arguments\":{{\"crate_name\":\"{crate_name}\",\"test_filter\":\"{test_name}\"}}}}\n</tool_call>"
                    ),
                    "vox_run_tests",
                    "Edit and git status completed, but `vox_run_tests` still has not run.",
                ),
            };
            let second_edit = format!(
                "<tool_call>\n{{\"name\":\"vox_apply_structured_edit\",\"arguments\":{{\"file_path\":\"{target_file}\",\"target_content\":\"old_val\",\"replacement_code\":\"new_val\"}}}}\n</tool_call>",
                target_file = if variant == 1 { vox_path } else { rs_path }
            );
            let resp_call = wrap_think(think, &next_call);
            if check_tool_call_name(&resp_call, Some(next_name)) {
                out.push(HarnessV98Candidate {
                    id: format!("vn2_dh_call_{idx}_{variant}"),
                    slice: "vox_native",
                    group: "deep_horizon_orchestration".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: format!("harness_v2:deep_horizon:{next_name}"),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 4,
                    messages: vec![
                        HarnessMessage { role: "system".into(), content: sys.into() },
                        HarnessMessage { role: "user".into(), content: goal.clone() },
                        HarnessMessage { role: "assistant".into(), content: format!("<tool_call>\n{{\"name\":\"vox_read_file\",\"arguments\":{{\"path\":\"{}\"}}}}\n</tool_call>", if variant == 1 { vox_path } else { rs_path }) },
                        HarnessMessage { role: "tool".into(), content: "{\"ok\":true}".into() },
                        HarnessMessage { role: "assistant".into(), content: if variant == 1 { extra_call.clone() } else { second_edit.clone() } },
                        HarnessMessage { role: "tool".into(), content: if variant == 1 { extra_tool.clone() } else { "{\"applied\":true}".into() } },
                        HarnessMessage { role: "assistant".into(), content: if variant == 1 { second_edit } else { extra_call } },
                        HarnessMessage { role: "tool".into(), content: if variant == 1 { "{\"applied\":true}".into() } else { extra_tool } },
                        HarnessMessage { role: "user".into(), content: "Continue with the remaining required step.".into() },
                        HarnessMessage { role: "assistant".into(), content: resp_call.clone() },
                    ],
                    prompt_text: format!("{goal} -> {next_name}"),
                    response_text: resp_call,
                    construct_tags: vec!["vox_native".into(), "deep_horizon".into()],
                });
            } else {
                *oracle_drops += 1;
            }

            // B: Verified done — fail -> fix -> pass -> stop cleanly (3 x 10 = 30 rows)
            let stop_goal = format!(
                "Diagnose the failure in `{crate_name}` (`{rs_path}`), patch it, and re-run `vox_run_tests` to prove it passes."
            );
            let stop_body = format!(
                "Patched `{rs_path}` and re-ran `{crate_name}` (`{test_name}`): all `{pass_count}` tests passed (`0 failed`)."
            );
            let resp_stop = wrap_think(
                "Chronological log shows the edit landed after the initial failure and the subsequent `vox_run_tests` passed cleanly; no further tool calls needed.",
                &stop_body,
            );
            if check_tool_call_name(&resp_stop, None) {
                out.push(HarnessV98Candidate {
                    id: format!("vn2_dh_stop_{idx}_{variant}"),
                    slice: "vox_native",
                    group: "deep_horizon_orchestration".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:deep_horizon:verified_stop".to_string(),
                    source: "oracle_vox_native_v2".to_string(),
                    difficulty: 4,
                    messages: vec![
                        HarnessMessage { role: "system".into(), content: sys.into() },
                        HarnessMessage { role: "user".into(), content: stop_goal.clone() },
                        HarnessMessage { role: "assistant".into(), content: format!("<tool_call>\n{{\"name\":\"vox_run_tests\",\"arguments\":{{\"crate_name\":\"{crate_name}\",\"test_filter\":\"{test_name}\"}}}}\n</tool_call>") },
                        HarnessMessage { role: "tool".into(), content: "{\"passed\":0,\"failed\":1}".into() },
                        HarnessMessage { role: "assistant".into(), content: format!("<tool_call>\n{{\"name\":\"vox_apply_structured_edit\",\"arguments\":{{\"file_path\":\"{rs_path}\",\"target_content\":\"v{variant}\",\"replacement_code\":\"fixed_v{variant}\"}}}}\n</tool_call>") },
                        HarnessMessage { role: "tool".into(), content: "{\"applied\":true}".into() },
                        HarnessMessage { role: "assistant".into(), content: format!("<tool_call>\n{{\"name\":\"vox_run_tests\",\"arguments\":{{\"crate_name\":\"{crate_name}\",\"test_filter\":\"{test_name}\"}}}}\n</tool_call>") },
                        HarnessMessage { role: "tool".into(), content: format!("{{\"passed\":{pass_count},\"failed\":0}}") },
                        HarnessMessage { role: "user".into(), content: format!("Report final verified status for v{variant}.") },
                        HarnessMessage { role: "assistant".into(), content: resp_stop.clone() },
                    ],
                    prompt_text: format!("{stop_goal} (v{variant})"),
                    response_text: resp_stop,
                    construct_tags: vec!["vox_native".into(), "deep_horizon".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

/// Collect all ~360 oracle-verified `vox_native_v2` candidates.
pub fn generate_vox_native_v2_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut rows = Vec::with_capacity(360);
    rows.extend(generate_large_catalog_rows(oracle_drops));
    rows.extend(generate_compiler_repair_rows(oracle_drops));
    rows.extend(generate_vox_file_patch_rows(oracle_drops));
    rows.extend(generate_rehydrate_rows(oracle_drops));
    rows.extend(generate_policy_clavis_rows(oracle_drops));
    rows.extend(generate_deep_horizon_rows(oracle_drops));
    rows
}
