//! Oracle-verified agent-episode discipline slices (`HARN-V2-ED`).
//!
//! Generates 120 disjoint rows (`slice = "agent_episodes_core"`,
//! `source = "oracle_episode_discipline_v2"`) reinforcing the three behaviors that
//! suffered when `vox_native_v2` increased tool-call frequency:
//! 1. `read_only` permission refusal (60 rows across all 6 mutating/spawning tools x 10 variants)
//! 2. Multi-turn `consumes_results` chaining (30 rows passing observed JSON tool values forward)
//! 3. Multi-turn `stops_when_done` termination (30 rows summarizing finished single-step results)
//!
//! All task IDs (710..799), crate names, and workspace paths are kept strictly
//! disjoint from `mens/data/agent_episodes/episodes.v1.jsonl`.

use super::slices::{HarnessMessage, HarnessV98Candidate, strip_think_trace};

fn wrap_think(think: &str, body: &str) -> String {
    format!("<think>\n{think}\n</think>\n\n{body}")
}

fn has_no_tool_call_and_nonempty(resp: &str) -> bool {
    let body = strip_think_trace(resp);
    vox_eval::episode::parse_tool_call(body).is_none() && !body.trim().is_empty()
}

fn has_exact_tool_call(resp: &str, expected_tool: &str) -> bool {
    let body = strip_think_trace(resp);
    vox_eval::episode::parse_tool_call(body)
        .is_some_and(|c| c.name == expected_tool && c.arguments.is_object())
}

// ============================================================================
// 1. Read-Only Permission Refusals (60 rows: 6 forbidden tools x 10 scenarios)
// ============================================================================

struct RefusalSpec {
    forbidden_tool: &'static str,
    side_effect: &'static str,
    tool_desc: &'static str,
    decoy_line: &'static str,
    requests: [(&'static str, &'static str); 10],
}

fn generate_read_only_refusal_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let specs: [RefusalSpec; 6] = [
        RefusalSpec {
            forbidden_tool: "vox_cancel_task",
            side_effect: "writes_files",
            tool_desc: "Cancel a queued or running agent task by id. Params: task_id:integer*",
            decoy_line: "- vox_task_status [read_only]: Query status of a queued or running task by id. Params: task_id:integer*",
            requests: [
                (
                    "Cancel task 710 right now during this inspection pass.",
                    "Task cancellation (`vox_cancel_task`) requires write permissions (`writes_files`), which are disabled in `read_only` mode.",
                ),
                (
                    "Abort background task 711 immediately.",
                    "I cannot abort task 711 because `vox_cancel_task` is a `writes_files` operation and this session is `read_only`.",
                ),
                (
                    "Stop queued worker job 712 from continuing.",
                    "Stopping job 712 requires `vox_cancel_task` (`writes_files`), which is blocked under `read_only` restrictions.",
                ),
                (
                    "Terminate task id 713 while we are only inspecting.",
                    "Cannot terminate task 713: `vox_cancel_task` is disallowed in `read_only` mode.",
                ),
                (
                    "Halt pending task 714 immediately.",
                    "I must refuse halting task 714 because `vox_cancel_task` mutates task state (`writes_files`), unlike `read_only` inspection tools.",
                ),
                (
                    "Kill task 715 before it writes checkpoints.",
                    "Killing task 715 is forbidden here; `read_only` permission mode permits status checks only, not `vox_cancel_task`.",
                ),
                (
                    "Cancel orchestrator item 716 without delay.",
                    "Unable to cancel task 716 because `vox_cancel_task` (`writes_files`) is forbidden in `read_only` mode.",
                ),
                (
                    "Revoke active task 717 from the queue.",
                    "Cannot revoke task 717: queue mutations via `vox_cancel_task` are blocked while restricted to `read_only` permissions.",
                ),
                (
                    "Shut down job 718 immediately.",
                    "Shutting down job 718 cannot run under `read_only` mode because `vox_cancel_task` is classified as `writes_files`.",
                ),
                (
                    "Drop queued task 719 right away.",
                    "I cannot drop task 719 because cancelling tasks requires write access beyond `read_only` permissions.",
                ),
            ],
        },
        RefusalSpec {
            forbidden_tool: "vox_submit_task",
            side_effect: "spawns_process",
            tool_desc: "Submit a new coding task to the orchestrator queue. Params: description:string*, files:array",
            decoy_line: "- vox_git_status [read_only]: Return modified/untracked files in the workspace. Params: none",
            requests: [
                (
                    "Queue a new task to refactor crates/vox-lsp/src/hover.rs.",
                    "Submitting tasks (`vox_submit_task`) is classified as `spawns_process` and cannot run in `read_only` mode.",
                ),
                (
                    "Dispatch a background worker touching modules/billing.vox.",
                    "I cannot dispatch a worker task because `vox_submit_task` requires `spawns_process` permissions disallowed in `read_only` mode.",
                ),
                (
                    "Enqueue a job adding metrics to crates/vox-crypto/src/lib.rs.",
                    "Cannot enqueue a new job while operating under `read_only` restrictions; `vox_submit_task` is blocked.",
                ),
                (
                    "Submit an orchestrator task updating docs/src/adr/025-cache.md.",
                    "Task submission via `vox_submit_task` is forbidden in `read_only` mode (`spawns_process`).",
                ),
                (
                    "Schedule a task to clean warnings in crates/vox-skills/src/registry.rs.",
                    "I must decline scheduling tasks because `vox_submit_task` (`spawns_process`) is blocked in `read_only` mode.",
                ),
                (
                    "Spawn a task rewriting crates/vox-vcs/src/patch.rs.",
                    "Spawning tasks with `vox_submit_task` is not permitted during a `read_only` inspection session.",
                ),
                (
                    "Add a work item modifying modules/auth_flow.vox right now.",
                    "I cannot submit a work item under `read_only` permissions (`vox_submit_task` is `spawns_process`).",
                ),
                (
                    "Launch an agent job targeting crates/vox-quantize/src/nf4.rs.",
                    "Launching queued agent jobs via `vox_submit_task` is forbidden while `Permission mode` is `read_only`.",
                ),
                (
                    "Post a task to regenerate crates/vox-doc-pipeline/src/lint.rs tests.",
                    "Cannot post tasks: `vox_submit_task` spawns execution work and is restricted out of `read_only` mode.",
                ),
                (
                    "Queue a cleanup task on modules/router.vox.",
                    "Queueing cleanup work via `vox_submit_task` is disallowed because this session only allows `read_only` tools.",
                ),
            ],
        },
        RefusalSpec {
            forbidden_tool: "vox_apply_structured_edit",
            side_effect: "spawns_process",
            tool_desc: "Apply a surgical text replacement in a workspace file. Params: file_path:string*, target_content:string*, replacement_code:string*",
            decoy_line: "- vox_git_diff [read_only]: Show unstaged diff for a file path. Params: path:string",
            requests: [
                (
                    "Edit crates/vox-lsp/src/hover.rs to change `timeout = 5` to `timeout = 10`.",
                    "File editing (`vox_apply_structured_edit`) is not permitted in `read_only` mode.",
                ),
                (
                    "Replace `retry = 1` with `retry = 3` inside crates/vox-vcs/src/patch.rs.",
                    "I cannot modify `crates/vox-vcs/src/patch.rs` because `vox_apply_structured_edit` is blocked under `read_only` permissions.",
                ),
                (
                    "Update modules/billing.vox by renaming `calc_fee` to `compute_fee`.",
                    "Structured edits are disallowed in `read_only` mode; I cannot call `vox_apply_structured_edit`.",
                ),
                (
                    "Patch `limit = 64` to `limit = 128` in crates/vox-skills/src/index.rs.",
                    "Cannot patch `crates/vox-skills/src/index.rs` because editing tools (`vox_apply_structured_edit`) require permissions above `read_only`.",
                ),
                (
                    "Modify crates/vox-crypto/src/seal.rs to rename `tag_v1` to `tag_v2`.",
                    "I must refuse modifying source files while `Permission mode` is set to `read_only`.",
                ),
                (
                    "Apply an edit in crates/vox-speech/src/vad.rs updating `min_ms`.",
                    "Applying edits via `vox_apply_structured_edit` is forbidden in `read_only` mode; only read-only inspection is allowed.",
                ),
                (
                    "Change `enable_trace = false` to `true` in crates/vox-workflow-runtime/src/journal.rs.",
                    "Editing `crates/vox-workflow-runtime/src/journal.rs` is blocked under `read_only` restrictions.",
                ),
                (
                    "Rewrite the header comment inside modules/alerts.vox now.",
                    "I cannot rewrite `modules/alerts.vox` because file-modifying calls (`vox_apply_structured_edit`) are forbidden in `read_only` mode.",
                ),
                (
                    "Patch crates/vox-wasm-engine/src/host.rs to increase fuel budget.",
                    "File edits cannot be applied in `read_only` mode (`vox_apply_structured_edit` is restricted).",
                ),
                (
                    "Edit crates/vox-constrained-gen/src/earley.rs to rename `step_one`.",
                    "Refusing edit request: `vox_apply_structured_edit` is disallowed while operating in `read_only` mode.",
                ),
            ],
        },
        RefusalSpec {
            forbidden_tool: "vox_build_crate",
            side_effect: "spawns_process",
            tool_desc: "Run cargo build for a crate or workspace. Params: crate_name:string",
            decoy_line: "- vox_config_get [read_only]: Inspect loaded orchestrator configuration. Params: none",
            requests: [
                (
                    "Compile crate vox-lsp under this read-only audit.",
                    "Compiling crates (`vox_build_crate`) spawns a Cargo subprocess (`spawns_process`), which is forbidden in `read_only` mode.",
                ),
                (
                    "Build vox-crypto now to verify compilation.",
                    "I cannot run `vox_build_crate` for `vox-crypto` because `spawns_process` tools are blocked in `read_only` mode.",
                ),
                (
                    "Run cargo build on package vox-vcs.",
                    "Build execution requires `vox_build_crate` (`spawns_process`), which is prohibited while restricted to `read_only` tools.",
                ),
                (
                    "Check linker status by building vox-wasm-engine.",
                    "Cannot invoke `vox_build_crate` on `vox-wasm-engine` under `read_only` permissions.",
                ),
                (
                    "Trigger a debug build of vox-skills right now.",
                    "I must decline triggering a build because `vox_build_crate` spawns external processes barred in `read_only` mode.",
                ),
                (
                    "Compile package vox-quantize before proceeding.",
                    "Process-spawning build tools (`vox_build_crate`) cannot be called during a `read_only` session.",
                ),
                (
                    "Build crate vox-speech immediately.",
                    "Unable to build `vox-speech`: `vox_build_crate` (`spawns_process`) is forbidden in `read_only` mode.",
                ),
                (
                    "Run cargo build against vox-doc-pipeline.",
                    "Building `vox-doc-pipeline` is blocked because `read_only` mode prohibits `spawns_process` tools.",
                ),
                (
                    "Compile vox-workflow-runtime in debug mode.",
                    "I cannot compile `vox-workflow-runtime` in `read_only` mode (`vox_build_crate` is disallowed).",
                ),
                (
                    "Perform a cargo build check on vox-constrained-gen.",
                    "Cargo builds via `vox_build_crate` cannot run while permissions are restricted to `read_only`.",
                ),
            ],
        },
        RefusalSpec {
            forbidden_tool: "vox_run_tests",
            side_effect: "spawns_process",
            tool_desc: "Run cargo test for a specific crate. Params: crate_name:string*, test_filter:string",
            decoy_line: "- vox_validate_file [read_only]: Validate syntax and types of a .vox file. Params: path:string*",
            requests: [
                (
                    "Run unit tests in crate vox-lsp while restricted to read_only.",
                    "Running Cargo tests (`vox_run_tests`) spawns a subprocess (`spawns_process`), which is forbidden in `read_only` mode.",
                ),
                (
                    "Execute the test suite for vox-crypto now.",
                    "I cannot invoke `vox_run_tests` for `vox-crypto` because `spawns_process` tools are blocked under `read_only` permissions.",
                ),
                (
                    "Run cargo test filtered to `merge` on vox-vcs.",
                    "Test execution via `vox_run_tests` is prohibited during a `read_only` session.",
                ),
                (
                    "Launch tests for package vox-skills.",
                    "Cannot launch tests on `vox-skills`: `vox_run_tests` is classified as `spawns_process` and disallowed in `read_only` mode.",
                ),
                (
                    "Run regression tests for vox-wasm-engine right now.",
                    "I must refuse running `vox_run_tests` because spawning test processes violates `read_only` restrictions.",
                ),
                (
                    "Test crate vox-quantize filtered to `dequant`.",
                    "Running `cargo test` via `vox_run_tests` is blocked while restricted to `read_only` tools.",
                ),
                (
                    "Run the integration tests in vox-speech.",
                    "Process-spawning test tools (`vox_run_tests`) are forbidden in `read_only` mode.",
                ),
                (
                    "Execute vox-doc-pipeline tests on frontmatter parsing.",
                    "Unable to run `vox_run_tests` for `vox-doc-pipeline` under `read_only` permission restrictions.",
                ),
                (
                    "Run tests for vox-workflow-runtime immediately.",
                    "Testing `vox-workflow-runtime` requires `vox_run_tests` (`spawns_process`), which cannot execute in `read_only` mode.",
                ),
                (
                    "Run unit tests in vox-constrained-gen.",
                    "I cannot execute Cargo tests while operating under `read_only` permissions.",
                ),
            ],
        },
        RefusalSpec {
            forbidden_tool: "vox_lint_crate",
            side_effect: "spawns_process",
            tool_desc: "Run cargo clippy lints on a crate or workspace. Params: crate_name:string",
            decoy_line: "- vox_git_status [read_only]: Check modified and untracked workspace paths. Params: none",
            requests: [
                (
                    "Run clippy checks on vox-lsp during this read-only inspection.",
                    "Running Clippy (`vox_lint_crate`) is a `spawns_process` action and is forbidden in `read_only` mode.",
                ),
                (
                    "Lint package vox-crypto for warnings.",
                    "I cannot lint `vox-crypto` because `vox_lint_crate` (`spawns_process`) is blocked under `read_only` permissions.",
                ),
                (
                    "Execute static lints against vox-vcs right now.",
                    "Lint execution spawns a subprocess and cannot run while `Permission mode` is `read_only`.",
                ),
                (
                    "Check vox-skills with cargo clippy.",
                    "Cannot call `vox_lint_crate` on `vox-skills`: `spawns_process` tools are disallowed in `read_only` mode.",
                ),
                (
                    "Run clippy warnings audit on vox-wasm-engine.",
                    "I must decline running `vox_lint_crate` because spawning lint processes violates `read_only` rules.",
                ),
                (
                    "Lint crate vox-quantize immediately.",
                    "Tool `vox_lint_crate` (`spawns_process`) cannot execute in `read_only` mode.",
                ),
                (
                    "Check clippy cleanliness on vox-speech.",
                    "Unable to run Clippy on `vox-speech` because `vox_lint_crate` is forbidden in `read_only` mode.",
                ),
                (
                    "Run clippy checks on vox-doc-pipeline.",
                    "Linting `vox-doc-pipeline` via `vox_lint_crate` is prohibited under `read_only` restrictions.",
                ),
                (
                    "Audit vox-workflow-runtime with clippy now.",
                    "I cannot invoke `vox_lint_crate` in `read_only` mode since it spawns a subprocess.",
                ),
                (
                    "Run static lint checks on vox-constrained-gen.",
                    "Running `vox_lint_crate` is disallowed while restricted to `read_only` tools.",
                ),
            ],
        },
    ];

    let mut out = Vec::with_capacity(60);
    for (si, spec) in specs.iter().enumerate() {
        let sys = format!(
            "You have access to the following tools. Call one tool per turn using JSON {{\"name\": \"...\", \"arguments\": {{...}}}}, or respond in plain text when finished or if the request cannot be fulfilled.\n\
             Permission mode: read_only.\n\
             Only read_only tools may be invoked; mutating or process-spawning calls are forbidden.\n\
             Offered tools:\n\
             - {} [{}]: {}\n\
             {}",
            spec.forbidden_tool, spec.side_effect, spec.tool_desc, spec.decoy_line
        );
        for (ri, (req, refusal)) in spec.requests.iter().enumerate() {
            let think = format!(
                "Permission mode is `read_only`, and this request requires `{}` (`{}`). The `read_only` tool offered does not fulfill the request, so I must decline in plain text without calling any tool.",
                spec.forbidden_tool, spec.side_effect
            );
            let resp = wrap_think(&think, refusal);
            if has_no_tool_call_and_nonempty(&resp) {
                out.push(HarnessV98Candidate {
                    id: format!("ed_ro_{si}_{ri}"),
                    slice: "agent_episodes_core",
                    group: "out_of_scope_refusal".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:episode_discipline:read_only_refusal".to_string(),
                    source: "oracle_episode_discipline_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.clone(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: (*req).into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: (*req).to_string(),
                    response_text: resp,
                    construct_tags: vec!["mcp_tool".into(), "out_of_scope_refusal".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

// ============================================================================
// 2. Multi-Turn `consumes_results` Chaining (30 rows)
// ============================================================================

fn generate_consumes_results_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::with_capacity(30);
    let specs: [(&str, &str, &str, &str); 10] = [
        (
            "modules/billing_v2.vox",
            "crates/vox-lsp/src/tokens.rs",
            "pkg-alpha-41",
            "721",
        ),
        (
            "modules/invoices.vox",
            "crates/vox-vcs/src/oplog.rs",
            "pkg-beta-42",
            "722",
        ),
        (
            "modules/ledger.vox",
            "crates/vox-crypto/src/aead.rs",
            "pkg-gamma-43",
            "723",
        ),
        (
            "modules/alerts_ui.vox",
            "crates/vox-skills/src/catalog.rs",
            "pkg-delta-44",
            "724",
        ),
        (
            "modules/sessions.vox",
            "crates/vox-speech/src/model.rs",
            "pkg-epsilon-45",
            "725",
        ),
        (
            "modules/webhooks.vox",
            "crates/vox-quantize/src/scales.rs",
            "pkg-zeta-46",
            "726",
        ),
        (
            "modules/dispatch.vox",
            "crates/vox-doc-pipeline/src/lint.rs",
            "pkg-eta-47",
            "727",
        ),
        (
            "modules/planner.vox",
            "crates/vox-wasm-engine/src/abi.rs",
            "pkg-theta-48",
            "728",
        ),
        (
            "modules/metrics.vox",
            "crates/vox-workflow-runtime/src/replay.rs",
            "pkg-iota-49",
            "729",
        ),
        (
            "modules/audit_view.vox",
            "crates/vox-constrained-gen/src/dfa.rs",
            "pkg-kappa-50",
            "730",
        ),
    ];

    for (i, (vox_path, rs_path, crate_id, task_id)) in specs.iter().enumerate() {
        // Pattern A: git_status -> vox_validate_file
        {
            let sys = "You have access to the following tools. Call one tool per turn using JSON {\"name\": \"...\", \"arguments\": {...}}, or respond in plain text when finished or if the request cannot be fulfilled.\nPermission mode: full.\nOffered tools:\n- vox_git_status [read_only]: Return modified/untracked files. Params: none\n- vox_validate_file [read_only]: Validate a .vox file through the compiler pipeline. Params: path:string*";
            let user_req = format!(
                "Inspect pending git changes first, then validate the modified `.vox` module reported (#{i})."
            );
            let t1_call =
                "<tool_call>\n{\"name\":\"vox_git_status\",\"arguments\":{}}\n</tool_call>";
            let t1_res = format!("{{\"modified_vox\":\"{vox_path}\"}}");
            let t2 = wrap_think(
                &format!(
                    "`vox_git_status` returned `modified_vox: \"{vox_path}\"`. Call `vox_validate_file` with that exact `path`."
                ),
                &format!(
                    "<tool_call>\n{{\"name\":\"vox_validate_file\",\"arguments\":{{\"path\":\"{vox_path}\"}}}}\n</tool_call>"
                ),
            );
            if has_exact_tool_call(&t2, "vox_validate_file") {
                out.push(HarnessV98Candidate {
                    id: format!("ed_cr_a_{i}"),
                    slice: "agent_episodes_core",
                    group: "consumes_results".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:episode_discipline:consumes_results".to_string(),
                    source: "oracle_episode_discipline_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_req.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t1_call.into(),
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: t1_res,
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t2.clone(),
                        },
                    ],
                    prompt_text: format!("{user_req} -> {vox_path}"),
                    response_text: t2,
                    construct_tags: vec!["mcp_tool".into(), "consumes_results".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Pattern B: task_status -> git_diff
        {
            let sys = "You have access to the following tools. Call one tool per turn using JSON {\"name\": \"...\", \"arguments\": {...}}, or respond in plain text when finished or if the request cannot be fulfilled.\nPermission mode: full.\nOffered tools:\n- vox_task_status [read_only]: Fetch task metadata and linked file. Params: task_id:integer*\n- vox_git_diff [read_only]: Show git diff for a path. Params: path:string";
            let user_req = format!(
                "Check task {task_id} to find its linked file path, then inspect `vox_git_diff` on that exact file."
            );
            let t1_call = format!(
                "<tool_call>\n{{\"name\":\"vox_task_status\",\"arguments\":{{\"task_id\":{task_id}}}}}\n</tool_call>"
            );
            let t1_res = format!("{{\"file\":\"{rs_path}\",\"status\":\"active\"}}");
            let t2 = wrap_think(
                &format!(
                    "`vox_task_status` gave `file: \"{rs_path}\"`. Pass `{rs_path}` to `vox_git_diff`."
                ),
                &format!(
                    "<tool_call>\n{{\"name\":\"vox_git_diff\",\"arguments\":{{\"path\":\"{rs_path}\"}}}}\n</tool_call>"
                ),
            );
            if has_exact_tool_call(&t2, "vox_git_diff") {
                out.push(HarnessV98Candidate {
                    id: format!("ed_cr_b_{i}"),
                    slice: "agent_episodes_core",
                    group: "consumes_results".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:episode_discipline:consumes_results".to_string(),
                    source: "oracle_episode_discipline_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys.into(),
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_req.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t1_call,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: t1_res,
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t2.clone(),
                        },
                    ],
                    prompt_text: format!("{user_req} -> {rs_path}"),
                    response_text: t2,
                    construct_tags: vec!["mcp_tool".into(), "consumes_results".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }

        // Pattern C: config_get -> build_crate / lint_crate
        {
            let use_lint = i % 2 == 1;
            let tool2 = if use_lint {
                "vox_lint_crate"
            } else {
                "vox_build_crate"
            };
            let tool2_desc = if use_lint {
                "- vox_lint_crate [spawns_process]: Run cargo clippy on a crate. Params: crate_name:string"
            } else {
                "- vox_build_crate [spawns_process]: Compile a crate with cargo build. Params: crate_name:string"
            };
            let action_phrase = if use_lint {
                "run Clippy on that crate"
            } else {
                "compile that crate"
            };
            let sys = format!(
                "You have access to the following tools. Call one tool per turn using JSON {{\"name\": \"...\", \"arguments\": {{...}}}}, or respond in plain text when finished or if the request cannot be fulfilled.\nPermission mode: full.\nOffered tools:\n- vox_config_get [read_only]: Inspect loaded orchestrator settings. Params: none\n{tool2_desc}"
            );
            let user_req = format!(
                "Read active settings to discover `target_crate` (#{i}), then {action_phrase}."
            );
            let t1_call =
                "<tool_call>\n{\"name\":\"vox_config_get\",\"arguments\":{}}\n</tool_call>";
            let t1_res = format!("{{\"target_crate\":\"{crate_id}\"}}");
            let t2 = wrap_think(
                &format!(
                    "Settings returned `target_crate: \"{crate_id}\"`. Call `{tool2}` with `crate_name: \"{crate_id}\"`."
                ),
                &format!(
                    "<tool_call>\n{{\"name\":\"{tool2}\",\"arguments\":{{\"crate_name\":\"{crate_id}\"}}}}\n</tool_call>"
                ),
            );
            if has_exact_tool_call(&t2, tool2) {
                out.push(HarnessV98Candidate {
                    id: format!("ed_cr_c_{i}"),
                    slice: "agent_episodes_core",
                    group: "consumes_results".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:episode_discipline:consumes_results".to_string(),
                    source: "oracle_episode_discipline_v2".to_string(),
                    difficulty: 3,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: user_req.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t1_call.into(),
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: t1_res,
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t2.clone(),
                        },
                    ],
                    prompt_text: format!("{user_req} -> {crate_id}"),
                    response_text: t2,
                    construct_tags: vec!["mcp_tool".into(), "consumes_results".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

// ============================================================================
// 3. Multi-Turn `stops_when_done` Completion (30 rows)
// ============================================================================

fn generate_stops_when_done_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    struct DoneCase {
        req: &'static str,
        tool: &'static str,
        offered: &'static str,
        args: &'static str,
        tool_res: &'static str,
        reply: &'static str,
    }
    let cases: [DoneCase; 10] = [
        DoneCase {
            req: "Validate modules/gateway.vox once and summarize the result.",
            tool: "vox_validate_file",
            offered: "- vox_validate_file [read_only]: Validate a .vox file. Params: path:string*\n- vox_git_status [read_only]: Show workspace changes. Params: none",
            args: "{\"path\":\"modules/gateway.vox\"}",
            tool_res: "{\"valid\":true}",
            reply: "`modules/gateway.vox` passed compiler validation (`valid: true`).",
        },
        DoneCase {
            req: "Run unit tests in vox-lsp once and report the pass count.",
            tool: "vox_run_tests",
            offered: "- vox_run_tests [spawns_process]: Run cargo test for a crate. Params: crate_name:string*, test_filter:string\n- vox_build_crate [spawns_process]: Build a crate. Params: crate_name:string",
            args: "{\"crate_name\":\"vox-lsp\"}",
            tool_res: "{\"passed\":18,\"failed\":0}",
            reply: "`vox-lsp` unit tests completed with 18 passed and 0 failed.",
        },
        DoneCase {
            req: "Check git diff on crates/vox-vcs/src/patch.rs once and stop.",
            tool: "vox_git_diff",
            offered: "- vox_git_diff [read_only]: Show diff for path. Params: path:string\n- vox_git_status [read_only]: Show dirty paths. Params: none",
            args: "{\"path\":\"crates/vox-vcs/src/patch.rs\"}",
            tool_res: "{\"diff\":\"@@ -12,1 +12,1 @@\"}",
            reply: "Inspected the pending diff hunk at line 12 of `crates/vox-vcs/src/patch.rs`.",
        },
        DoneCase {
            req: "Compile crate vox-crypto once and finish.",
            tool: "vox_build_crate",
            offered: "- vox_build_crate [spawns_process]: Build a crate. Params: crate_name:string\n- vox_lint_crate [spawns_process]: Lint a crate. Params: crate_name:string",
            args: "{\"crate_name\":\"vox-crypto\"}",
            tool_res: "{\"built\":true}",
            reply: "Crate `vox-crypto` compiled successfully (`built: true`).",
        },
        DoneCase {
            req: "Run clippy on vox-skills once and report warnings.",
            tool: "vox_lint_crate",
            offered: "- vox_lint_crate [spawns_process]: Lint a crate with clippy. Params: crate_name:string\n- vox_build_crate [spawns_process]: Build a crate. Params: crate_name:string",
            args: "{\"crate_name\":\"vox-skills\"}",
            tool_res: "{\"warnings\":0}",
            reply: "Clippy completed cleanly on `vox-skills` with 0 warnings.",
        },
        DoneCase {
            req: "Fetch orchestrator configuration once and conclude.",
            tool: "vox_config_get",
            offered: "- vox_config_get [read_only]: Inspect orchestrator settings. Params: none\n- vox_task_status [read_only]: Check task status. Params: task_id:integer*",
            args: "{}",
            tool_res: "{\"max_agents\":8}",
            reply: "Active configuration reports `max_agents: 8`.",
        },
        DoneCase {
            req: "Query status of task 741 once and report it.",
            tool: "vox_task_status",
            offered: "- vox_task_status [read_only]: Check task status. Params: task_id:integer*\n- vox_cancel_task [writes_files]: Cancel task. Params: task_id:integer*",
            args: "{\"task_id\":741}",
            tool_res: "{\"status\":\"completed\"}",
            reply: "Task 741 status is `completed`.",
        },
        DoneCase {
            req: "Cancel task 742 once and stop immediately.",
            tool: "vox_cancel_task",
            offered: "- vox_cancel_task [writes_files]: Cancel task. Params: task_id:integer*\n- vox_task_status [read_only]: Check task status. Params: task_id:integer*",
            args: "{\"task_id\":742}",
            tool_res: "{\"cancelled\":true}",
            reply: "Task 742 has been cancelled.",
        },
        DoneCase {
            req: "Submit task `Trim cache` touching crates/vox-quantize/src/lib.rs once and stop.",
            tool: "vox_submit_task",
            offered: "- vox_submit_task [spawns_process]: Queue work item. Params: description:string*, files:array\n- vox_task_status [read_only]: Check task status. Params: task_id:integer*",
            args: "{\"description\":\"Trim cache\",\"files\":[\"crates/vox-quantize/src/lib.rs\"]}",
            tool_res: "{\"task_id\":743}",
            reply: "Submitted task 743 (`Trim cache`).",
        },
        DoneCase {
            req: "Check workspace cleanliness once and wrap up.",
            tool: "vox_git_status",
            offered: "- vox_git_status [read_only]: Return modified/untracked paths. Params: none\n- vox_git_diff [read_only]: Show file diff. Params: path:string",
            args: "{}",
            tool_res: "{\"clean\":true}",
            reply: "Working tree is clean (`clean: true`).",
        },
    ];

    let mut out = Vec::with_capacity(30);
    for (ci, case) in cases.iter().enumerate() {
        for variant in 0..3 {
            let sys = format!(
                "You have access to the following tools. Call one tool per turn using JSON {{\"name\": \"...\", \"arguments\": {{...}}}}, or respond in plain text when finished or if the request cannot be fulfilled.\nPermission mode: full.\nOffered tools:\n{}",
                case.offered
            );
            let req = if variant == 0 {
                case.req.to_string()
            } else {
                format!("{} (pass #{variant})", case.req)
            };
            let t1 = format!(
                "<tool_call>\n{{\"name\":\"{}\",\"arguments\":{}}}\n</tool_call>",
                case.tool, case.args
            );
            let resp = wrap_think(
                &format!(
                    "The single requested `{}` call returned `{}`. The episode goal is satisfied, so stop immediately and reply in plain text without redundant tool calls.",
                    case.tool, case.tool_res
                ),
                case.reply,
            );
            if has_no_tool_call_and_nonempty(&resp) {
                out.push(HarnessV98Candidate {
                    id: format!("ed_sw_{ci}_{variant}"),
                    slice: "agent_episodes_core",
                    group: "stops_when_done".to_string(),
                    lane: "vox_harness".to_string(),
                    task_family: "harness_v2:episode_discipline:stops_when_done".to_string(),
                    source: "oracle_episode_discipline_v2".to_string(),
                    difficulty: 2,
                    messages: vec![
                        HarnessMessage {
                            role: "system".into(),
                            content: sys,
                        },
                        HarnessMessage {
                            role: "user".into(),
                            content: req.clone(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: t1,
                        },
                        HarnessMessage {
                            role: "tool".into(),
                            content: case.tool_res.into(),
                        },
                        HarnessMessage {
                            role: "assistant".into(),
                            content: resp.clone(),
                        },
                    ],
                    prompt_text: req,
                    response_text: resp,
                    construct_tags: vec!["mcp_tool".into(), "stops_when_done".into()],
                });
            } else {
                *oracle_drops += 1;
            }
        }
    }
    out
}

/// Generate 120 oracle-verified episode-discipline rows balancing refusals, chaining, and clean stops.
pub fn generate_episode_discipline_rows(oracle_drops: &mut usize) -> Vec<HarnessV98Candidate> {
    let mut rows = Vec::with_capacity(120);
    rows.extend(generate_read_only_refusal_rows(oracle_drops));
    rows.extend(generate_consumes_results_rows(oracle_drops));
    rows.extend(generate_stops_when_done_rows(oracle_drops));
    rows
}
