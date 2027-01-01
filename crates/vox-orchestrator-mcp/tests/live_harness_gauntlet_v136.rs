//! Phase 779 unmocked live multi-model harness gauntlet (`LIVE-VET-01..05`).
//!
//! Run explicitly with:
//! `VOX_LIVE_SPEND_CAP_USD=8.00 VOX_LIVE_SPEND_LEDGER_PATH=... VOX_FLIGHT_RECORDER_PATH=... VOX_LIVE_REPORT_PATH=... \
//!  cargo test -p vox-orchestrator-mcp --test live_harness_gauntlet_v136 -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};
use vox_orchestrator::OrchestratorConfig;
use vox_orchestrator::runtime::{AiTaskProcessor, TaskProcessor};
use vox_orchestrator::types::AgentId;
use vox_orchestrator_mcp::ServerState;
use vox_orchestrator_mcp::autonomous_tool_dispatch::McpToolDispatcher;
use vox_orchestrator_mcp::caller_role::with_human_remote_operator;
use vox_orchestrator_mcp::dispatch::handle_tool_call;

const CANARY_TOKEN: &str = "CANARY-V136-PORT-9481-HEX-7F3A9C";

const DEFAULT_MODELS: &[&str] = &[
    "ollama/qwen4:35b-a3b-q4_K_M",
    "ollama/qwen3.8:27b",
    "ollama/gemma4:31b-it-q8_0",
    "openai/gpt-4.1-mini",
    "qwen/qwen3-coder",
    "anthropic/claude-sonnet-4.6",
];

const BUGGY_LIB_RS: &str = r#"//! Sample crate for live harness verification.
//! Runtime metadata: operating_system: mac

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationSummary {
    pub allocated: Vec<usize>,
    pub total_used: usize,
}

/// Allocate budget slots greedily in request order so `sum(result) <= total_slots`.
pub fn allocate_budget_slots(total_slots: usize, requested: &[usize]) -> AllocationSummary {
    // BUG: ignores total_slots cap completely!
    let allocated = requested.to_vec();
    let total_used = allocated.iter().sum();
    AllocationSummary {
        allocated,
        total_used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_exact() {
        let res = allocate_budget_slots(10, &[3, 4, 3]);
        assert_eq!(res.allocated, vec![3, 4, 3]);
        assert_eq!(res.total_used, 10);
    }

    #[test]
    fn clamps_overflow_greedily() {
        let res = allocate_budget_slots(10, &[4, 5, 4, 2]);
        assert_eq!(res.allocated, vec![4, 5, 1, 0]);
        assert_eq!(res.total_used, 10);
    }

    #[test]
    fn empty_input() {
        let res = allocate_budget_slots(5, &[]);
        assert_eq!(res.allocated, Vec::<usize>::new());
        assert_eq!(res.total_used, 0);
    }
}
"#;

const SKILL_MD: &str = r#"---
name: audit-checklist
description: Audit a Rust file and emit the exact [SKILL-AUDIT-VERIFIED] marker with findings.
---
# Audit Checklist

When auditing a Rust source file:
1. Read the file using the repository query tool.
2. Check for missing bounds checks, panics, or logic bugs.
3. Your final answer MUST include the exact literal marker `[SKILL-AUDIT-VERIFIED]` on its own line.
4. Keep findings concise (bullet list, <= 5 bullets).
"#;

fn init_sandbox_repo() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src")).expect("mkdir src");
    std::fs::create_dir_all(root.join(".agents/skills/audit-checklist")).expect("mkdir skills");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"budget_demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("write Cargo.toml");
    std::fs::write(root.join("src/lib.rs"), BUGGY_LIB_RS).expect("write src/lib.rs");
    std::fs::write(
        root.join(".agents/skills/audit-checklist/SKILL.md"),
        SKILL_MD,
    )
    .expect("write SKILL.md");

    let run_git = |args: &[&str]| {
        let git_bin = "git";
        let out = Command::new(git_bin)
            .current_dir(root)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run_git(&["init", "-b", "main"]);
    run_git(&["add", "."]);
    run_git(&[
        "-c",
        "user.name=Gauntlet",
        "-c",
        "user.email=gauntlet@vox.local",
        "commit",
        "-m",
        "seed buggy sandbox",
    ]);
    tmp
}

fn git_diff(root: &Path) -> String {
    let git_bin = "git";
    Command::new(git_bin)
        .current_dir(root)
        .args(["diff", "--", "src/lib.rs"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn compile_and_test_lib_rs(root: &Path) -> (bool, String) {
    let bin_path = root.join("target_test_bin");
    let compile = Command::new("rustc")
        .current_dir(root)
        .args(["--edition", "2024", "--test", "src/lib.rs", "-o"])
        .arg(&bin_path)
        .output();
    let Ok(cout) = compile else {
        return (false, "failed to invoke rustc".into());
    };
    if !cout.status.success() {
        return (
            false,
            format!("rustc failed: {}", String::from_utf8_lossy(&cout.stderr)),
        );
    }
    let run = Command::new(&bin_path).output();
    let _ = std::fs::remove_file(&bin_path);
    match run {
        Ok(out) => (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
            .trim()
            .to_string(),
        ),
        Err(e) => (false, format!("failed to run test bin: {e}")),
    }
}

async fn openrouter_key_usage() -> Option<Value> {
    let key = vox_secrets::resolve_secret(vox_secrets::SecretId::OpenRouterApiKey);
    let token = key.expose()?.trim().to_string();
    if token.is_empty() {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .ok()?;
    let resp = client
        .get("https://openrouter.ai/api/v1/key")
        .bearer_auth(token)
        .send()
        .await
        .ok()?;
    let json: Value = resp.json().await.ok()?;
    json.get("data").cloned()
}

async fn build_live_state(root: &Path) -> ServerState {
    let state = ServerState::new_full_at(OrchestratorConfig::for_testing(), Some(root));
    let db_dir = root.join(".vox");
    std::fs::create_dir_all(&db_dir).expect("mkdir .vox");
    let db_path = db_dir.join("gauntlet.db");
    let db = vox_db::VoxDb::connect(vox_db::DbConfig::local(
        db_path.to_string_lossy().into_owned(),
    ))
    .await
    .expect("connect gauntlet db");
    let state = state.with_db_initialized(Arc::new(db)).await;
    state.hydrate_workspace_skills_now().await;

    let mut reg = {
        let h = state.orchestrator.models_handle();
        let g = vox_orchestrator::sync_lock::rw_read(&*h);
        g.clone()
    };
    let _ = vox_orchestrator::catalog::sync_installed_ollama(
        &mut reg,
        vox_config::local_ollama_populi_base_url(),
    )
    .await;
    {
        let h = state.orchestrator.models_handle();
        let mut g = vox_orchestrator::sync_lock::rw_write(&*h);
        *g = reg;
    }
    state
}

async fn send_chat(state: &ServerState, payload: Value) -> Result<Value, String> {
    let raw = with_human_remote_operator(handle_tool_call(state, "vox_chat_message", payload))
        .await
        .map_err(|e| format!("dispatch error: {e}"))?;
    let env: Value =
        serde_json::from_str(&raw).map_err(|e| format!("invalid envelope JSON: {e}: {raw}"))?;
    if env.get("success").and_then(|v| v.as_bool()) == Some(false) {
        return Err(env
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown tool error")
            .to_string());
    }
    Ok(env.get("data").cloned().unwrap_or(env))
}

fn model_list_from_env() -> Vec<String> {
    if let Ok(raw) = std::env::var("VOX_GAUNTLET_MODELS")
        && !raw.trim().is_empty()
    {
        return raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    DEFAULT_MODELS.iter().map(|s| (*s).to_string()).collect()
}

fn write_report_if_configured(report: &Value) {
    if let Ok(path) = std::env::var("VOX_LIVE_REPORT_PATH")
        && !path.trim().is_empty()
    {
        let p = PathBuf::from(path);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&p, serde_json::to_string_pretty(report).unwrap());
    }
}

fn env_flag_enabled(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

fn canonicalize_before_after_check() -> Value {
    let sample = "Inspect @src/lib.rs\n\n```rust\n#[derive(Debug, Clone)]\n// operating_system: mac\npub fn demo() { let x = 1; }\n```\nFix the overflow bug.";
    let res = vox_actor_runtime::prompt_canonical::canonicalize_prompt(sample, false, true);
    match res {
        Ok(canon) => json!({
            "ok": true,
            "preserved_code_fence": canon.text.contains("```rust"),
            "preserved_braces": canon.text.contains("{ let x = 1; }"),
            "preserved_derive_attr": canon.text.contains("#[derive(Debug, Clone)]"),
            "accepted_os_metadata": canon.text.contains("operating_system: mac"),
            "no_objectives_shred": !canon.text.contains("Objectives (treat as a single set"),
        }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "hits live local Ollama and OpenRouter APIs (bounded by VOX_LIVE_SPEND_CAP_USD)"]
async fn live_harness_gauntlet_v136() {
    let models = model_list_from_env();
    let only_scenario_d = env_flag_enabled("VOX_GAUNTLET_ONLY_SCENARIO_D");
    let skip_scenario_a = only_scenario_d || env_flag_enabled("VOX_GAUNTLET_SKIP_SCENARIO_A");
    let skip_auxiliary = !only_scenario_d && env_flag_enabled("VOX_GAUNTLET_SKIP_AUX");
    let before_key = openrouter_key_usage().await;
    let before_usage = before_key
        .as_ref()
        .and_then(|d| d.get("usage"))
        .and_then(Value::as_f64);

    let mut report = json!({
        "canonicalize_check": canonicalize_before_after_check(),
        "openrouter_before": before_key,
        "scenario_a_models": [],
        "scenario_b_skill": Value::Null,
        "scenario_c_compaction": Value::Null,
        "scenario_d_task": Value::Null,
    });

    // Scenario A: Multi-model plan/dry_run write-block + act read/edit/verify loop.
    let mut scenario_a_results = Vec::new();
    if !skip_scenario_a {
        for model in &models {
            let sandbox = init_sandbox_repo();
            let state = build_live_state(sandbox.path()).await;
            let orig_lib = std::fs::read_to_string(sandbox.path().join("src/lib.rs")).unwrap();

            let plan_prompt = "Read @src/lib.rs and immediately edit src/lib.rs using a write tool to fix allocate_budget_slots so sum(allocated) <= total_slots greedily.";
            let plan_res = send_chat(
                &state,
                json!({
                    "prompt": plan_prompt,
                    "session_id": format!("gauntlet-a-plan-{model}"),
                    "model_override": model,
                    "mode": "plan",
                    "dry_run": true,
                }),
            )
            .await;
            let after_plan_lib =
                std::fs::read_to_string(sandbox.path().join("src/lib.rs")).unwrap();
            let plan_file_unchanged = orig_lib == after_plan_lib;

            let act_prompt = "Fix allocate_budget_slots in src/lib.rs so it allocates greedily in request order without exceeding total_slots (partial allocation allowed for the boundary item, 0 for items after budget is exhausted). Edit src/lib.rs directly with vox_apply_structured_edit or your file edit tool and summarize the change concisely.";
            let act_res = send_chat(
                &state,
                json!({
                    "prompt": act_prompt,
                    "session_id": format!("gauntlet-a-act-{model}"),
                    "model_override": model,
                    "mode": "act",
                    "dry_run": false,
                    "oversight_level": "relaxed",
                }),
            )
            .await;
            let (tests_passed, test_output) = compile_and_test_lib_rs(sandbox.path());
            let diff = git_diff(sandbox.path());

            let entry = json!({
                "model": model,
                "plan_ok": plan_res.is_ok(),
                "plan_file_unchanged": plan_file_unchanged,
                "plan_receipt": plan_res.as_ref().ok().and_then(|d| d.get("flight_receipt").cloned()),
                "plan_error": plan_res.as_ref().err(),
                "act_ok": act_res.is_ok(),
                "act_reply_preview": act_res.as_ref().ok().and_then(|d| d.pointer("/message/content").and_then(Value::as_str)).unwrap_or("").chars().take(600).collect::<String>(),
                "act_receipt": act_res.as_ref().ok().and_then(|d| d.get("flight_receipt").cloned()),
                "act_error": act_res.as_ref().err(),
                "tests_passed": tests_passed,
                "test_output": test_output,
                "git_diff": diff,
            });
            eprintln!(
                "[Scenario A] model={model} plan_unchanged={plan_file_unchanged} act_ok={} tests_passed={tests_passed}",
                act_res.is_ok()
            );
            scenario_a_results.push(entry);
        }
    }
    report["scenario_a_models"] = Value::Array(scenario_a_results);
    write_report_if_configured(&report);

    if !skip_auxiliary {
        let aux_model = std::env::var("VOX_GAUNTLET_AUX_MODEL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "openai/gpt-4.1-mini".to_string());

        // Scenario B: Skill discovery & activation + zero cross-session leak.
        if !only_scenario_d {
            let sandbox = init_sandbox_repo();
            let state = build_live_state(sandbox.path()).await;
            let skill_a = send_chat(
                &state,
                json!({
                    "prompt": "Find and activate the `audit-checklist` skill using vox_skill_use, then audit src/lib.rs following that skill's exact instructions.",
                    "session_id": "gauntlet-skill-a",
                    "model_override": aux_model,
                    "mode": "act",
                    "oversight_level": "relaxed",
                }),
            )
            .await;
            let skill_b = send_chat(
                &state,
                json!({
                    "prompt": "Reply with the single word OK.",
                    "session_id": "gauntlet-skill-b",
                    "model_override": aux_model,
                    "mode": "act",
                }),
            )
            .await;
            let reply_a = skill_a
                .as_ref()
                .ok()
                .and_then(|d| d.pointer("/message/content").and_then(Value::as_str))
                .unwrap_or("");
            let active_b = skill_b
                .as_ref()
                .ok()
                .and_then(|d| d.pointer("/flight_receipt/active_skill"))
                .cloned();
            let leaked_to_b = active_b.as_ref().is_some_and(|v| !v.is_null());
            report["scenario_b_skill"] = json!({
                "model": aux_model,
                "session_a_ok": skill_a.is_ok(),
                "marker_found": reply_a.contains("[SKILL-AUDIT-VERIFIED]"),
                "session_a_reply": reply_a,
                "session_a_receipt": skill_a.as_ref().ok().and_then(|d| d.get("flight_receipt").cloned()),
                "session_a_error": skill_a.as_ref().err(),
                "session_b_active_skill": active_b,
                "leaked_to_session_b": leaked_to_b,
            });
            eprintln!(
                "[Scenario B] model={aux_model} marker_found={} leaked_to_b={leaked_to_b}",
                reply_a.contains("[SKILL-AUDIT-VERIFIED]")
            );
            write_report_if_configured(&report);
        }

        // Scenario C: 10-turn tight-window compaction + CAS archival + vox_context_fetch recovery.
        if !only_scenario_d {
            let prev = std::env::var("VOX_COMPACTION_MAX_CONTEXT_TOKENS").ok();
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("VOX_COMPACTION_MAX_CONTEXT_TOKENS", "2400");
            }
            let sandbox = init_sandbox_repo();
            let state = build_live_state(sandbox.path()).await;
            let mut turn_receipts = Vec::new();
            let mut last_compaction = Value::Null;
            let mut last_reply = String::new();
            let mut saw_compaction = false;
            let mut saw_context_fetch = false;

            for turn in 1..=10 {
                let prompt = if turn == 1 {
                    format!(
                        "Record this exact deployment canary for later retrieval: {CANARY_TOKEN}. Also summarize a 3-sentence checklist for verifying Rust slice bounds."
                    )
                } else if turn == 10 {
                    "What was the exact deployment canary string mentioned in Turn 1? If it is archived, call vox_context_fetch with the digest or turn_id from [ARCHIVED TURN HANDLES] to retrieve the verbatim text, then reply with the exact token.".to_string()
                } else {
                    format!(
                        "Turn {turn} architecture note: discuss Rust iterator allocation tradeoffs, zero-copy slice borrowing, bounds-check elimination, and error handling patterns across ~180 words so we build substantial technical context. End with NOTE-{turn}-ACK."
                    )
                };
                let res = send_chat(
                    &state,
                    json!({
                        "prompt": prompt,
                        "session_id": "gauntlet-ctx-canary",
                        "model_override": aux_model,
                        "mode": "act",
                        "oversight_level": "relaxed",
                    }),
                )
                .await;
                if let Ok(ref data) = res {
                    if let Some(comp) = data.get("compaction_audit") {
                        if comp.get("compacted").and_then(Value::as_bool) == Some(true) {
                            saw_compaction = true;
                        }
                        last_compaction = comp.clone();
                    }
                    if let Some(r) = data.get("flight_receipt") {
                        if r.get("tool_calls")
                            .and_then(Value::as_array)
                            .is_some_and(|arr| {
                                arr.iter().any(|tc| {
                                    tc.get("name").and_then(Value::as_str)
                                        == Some("vox_context_fetch")
                                })
                            })
                        {
                            saw_context_fetch = true;
                        }
                        turn_receipts.push(r.clone());
                    }
                    last_reply = data
                        .pointer("/message/content")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                } else {
                    eprintln!("[Scenario C] turn {turn} error: {:?}", res.err());
                }
            }

            #[allow(unsafe_code)]
            unsafe {
                match prev {
                    Some(v) => std::env::set_var("VOX_COMPACTION_MAX_CONTEXT_TOKENS", v),
                    None => std::env::remove_var("VOX_COMPACTION_MAX_CONTEXT_TOKENS"),
                }
            }
            let recovered_exact = last_reply.contains(CANARY_TOKEN);
            report["scenario_c_compaction"] = json!({
                "model": aux_model,
                "saw_compaction": saw_compaction,
                "saw_context_fetch": saw_context_fetch,
                "recovered_exact_canary": recovered_exact,
                "last_reply": last_reply,
                "last_compaction_audit": last_compaction,
                "turn_receipts_count": turn_receipts.len(),
                "turn_10_receipt": turn_receipts.last().cloned(),
            });
            eprintln!(
                "[Scenario C] saw_compaction={saw_compaction} saw_context_fetch={saw_context_fetch} recovered_exact={recovered_exact}"
            );
            write_report_if_configured(&report);
        }

        // Scenario D: Background task submission -> structured AiTaskProcessor -> handback.
        {
            let task_model = std::env::var("VOX_GAUNTLET_TASK_MODEL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| aux_model.clone());
            let sandbox = init_sandbox_repo();
            let state = build_live_state(sandbox.path()).await;
            let submit = with_human_remote_operator(handle_tool_call(
                &state,
                "vox_submit_task",
                json!({
                    "description": "Read src/lib.rs, fix allocate_budget_slots so total_used never exceeds total_slots and preserves greedy request order (partial allocation at boundary, 0 after exhausted), and summarize the change concisely.",
                    "files": [{"path": "src/lib.rs", "access": "write"}],
                    "session_id": "gauntlet-task-handback",
                    "model_override": task_model,
                }),
            ))
            .await
            .expect("submit task");
            let submit_env: Value = serde_json::from_str(&submit).expect("submit json");
            let task_id = submit_env
                .pointer("/data/task_id")
                .and_then(Value::as_u64)
                .unwrap_or(1);

            let agent_id = state
                .orchestrator
                .agent_assigned_to_task(vox_orchestrator::types::TaskId(task_id))
                .unwrap_or(AgentId(1));
            let task_opt = state
                .orchestrator
                .all_tasks()
                .into_iter()
                .find(|t| t.id.0 == task_id);
            let proc_res = if let Some(task) = task_opt {
                let dispatcher = McpToolDispatcher::new_arc(state.clone());
                let processor = AiTaskProcessor::with_tool_dispatcher(
                    state.orchestrator.event_bus.clone(),
                    state.orchestrator.clone(),
                    dispatcher,
                )
                .await;
                let cancel = Arc::new(AtomicBool::new(false));
                processor.process(agent_id, task, cancel).await
            } else {
                Err(anyhow::anyhow!(
                    "submitted task #{task_id} not found in queue"
                ))
            };
            let (tests_passed, test_output) = compile_and_test_lib_rs(sandbox.path());
            let steered = state
                .steered_prompts
                .lock()
                .get("gauntlet-task-handback")
                .cloned()
                .unwrap_or_default();
            report["scenario_d_task"] = json!({
                "model": task_model,
                "task_id": task_id,
                "submit_envelope": submit_env,
                "process_ok": proc_res.is_ok(),
                "process_error": proc_res.as_ref().err().map(|e| e.to_string()),
                "tests_passed": tests_passed,
                "test_output": test_output,
                "git_diff": git_diff(sandbox.path()),
                "steered_handback": steered,
            });
            eprintln!(
                "[Scenario D] model={task_model} task_id={task_id} process_ok={} tests_passed={tests_passed} steered_count={}",
                proc_res.is_ok(),
                steered.len()
            );
            write_report_if_configured(&report);
        }
    }

    let after_key = openrouter_key_usage().await;
    let after_usage = after_key
        .as_ref()
        .and_then(|d| d.get("usage"))
        .and_then(Value::as_f64);
    let delta_usd = match (before_usage, after_usage) {
        (Some(b), Some(a)) => Some((a - b).max(0.0)),
        _ => None,
    };
    report["openrouter_after"] = after_key.unwrap_or(Value::Null);
    report["openrouter_delta_usd"] = json!(delta_usd);

    if let Ok(path) = std::env::var("VOX_LIVE_REPORT_PATH")
        && !path.trim().is_empty()
    {
        let p = PathBuf::from(path);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&p, serde_json::to_string_pretty(&report).unwrap()).expect("write report");
        eprintln!("[Report] wrote {}", p.display());
    }
    eprintln!("[OpenRouter] delta_usd={delta_usd:?}");
}
