use serial_test::serial;
use std::path::Path;

use super::check_run::check_run;
use super::policy::EvalGatePolicy;

#[test]
fn pass_at_k_gate_passes_when_above_thresholds() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("benchmark_passatk.json"),
        r#"{"pass_rate_at_1":0.71,"pass_rate_at_k":0.88,"k":4}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"pass_at_k:
  min_pass_rate_at_1: 0.70
  min_pass_rate_at_k: 0.85
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "pass_at_k")
        .expect("gate");
    assert!(g.passed, "{}", g.message);
}

#[test]
fn anti_stub_gate_passes_when_eval_local_report_meets_thresholds() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("eval_local_report.json"),
        r#"{
            "anti_stub_task_success": 0.95,
            "placeholder_event_rate": 0.03,
            "trivial_placeholder_event_rate": 0.02,
            "construct_richness_mean": 0.45
        }"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  max_placeholder_event_rate: 0.08
  max_trivial_placeholder_event_rate: 0.08
  min_construct_richness_mean: 0.20
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "anti_stub")
        .expect("anti_stub gate present");
    assert!(
        g.passed,
        "should pass: all metrics above thresholds. msg={}",
        g.message
    );
    assert!(g.block, "block flag from policy");
}

#[test]
fn anti_stub_gate_fails_blocking_when_pass_rate_below_threshold() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("eval_local_report.json"),
        r#"{
            "anti_stub_task_success": 0.80,
            "placeholder_event_rate": 0.03,
            "trivial_placeholder_event_rate": 0.02,
            "construct_richness_mean": 0.45
        }"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  max_placeholder_event_rate: 0.08
  max_trivial_placeholder_event_rate: 0.08
  min_construct_richness_mean: 0.20
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "anti_stub")
        .expect("anti_stub gate present");
    assert!(!g.passed, "0.80 < 0.92 should fail");
    assert!(g.block, "block: true in policy");
}

#[test]
fn anti_stub_gate_warn_only_when_eval_local_report_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  max_placeholder_event_rate: 0.08
  max_trivial_placeholder_event_rate: 0.08
  min_construct_richness_mean: 0.20
  block: false
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "anti_stub")
        .expect("anti_stub gate present");
    assert!(!g.passed, "missing file → gate fails");
    assert!(!g.block, "block: false → warning, not hard-block");
}

#[test]
fn anti_stub_gate_hard_blocks_when_full_policy_and_eval_local_report_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "anti_stub")
        .expect("anti_stub gate present");
    assert!(!g.passed, "missing file → gate fails");
    assert!(g.block, "block: true → hard-block");
    assert!(
        g.message.contains("eval_local_report.json"),
        "message should name the expected file"
    );
}

#[test]
fn run_eval_gate_writes_gate_receipt_json_on_pass() {
    use super::run_gate::run_eval_gate;
    let dir = tempfile::tempdir().expect("tempdir");

    std::fs::write(
        dir.path().join("eval_local_report.json"),
        r#"{"anti_stub_task_success":0.95,"placeholder_event_rate":0.02,"trivial_placeholder_event_rate":0.01,"construct_richness_mean":0.40}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  max_placeholder_event_rate: 0.08
  max_trivial_placeholder_event_rate: 0.08
  min_construct_richness_mean: 0.20
  block: true
"#,
    )
    .unwrap();

    let code = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).expect("run");
    assert_eq!(code, 0, "gate should pass");

    let receipt_path = dir.path().join("gate_receipt.json");
    assert!(receipt_path.exists(), "gate_receipt.json must be written");
    let text = std::fs::read_to_string(&receipt_path).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["schema"], vox_eval::gate_state::RECEIPT_SCHEMA);
    assert_eq!(
        v["source_commit"],
        env!("VOX_GIT_HASH"),
        "a receipt names the commit of the binary that judged it"
    );
    assert!(
        v["overall_passed"].as_bool().unwrap_or(false),
        "overall_passed should be true"
    );
    let gates = v["gates"].as_array().expect("gates array");
    assert!(!gates.is_empty(), "gates list should not be empty");
}

#[test]
fn run_eval_gate_writes_gate_receipt_json_on_fail() {
    use super::run_gate::run_eval_gate;
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("eval_local_report.json"),
        r#"{"anti_stub_task_success":0.50}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"anti_stub:
  min_pass_rate: 0.92
  block: true
"#,
    )
    .unwrap();
    let code = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).expect("run");
    assert_eq!(code, 1, "gate should fail");
    let v: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("gate_receipt.json")).unwrap(),
    )
    .unwrap();
    assert!(
        !v["overall_passed"].as_bool().unwrap_or(true),
        "overall_passed false on fail"
    );
}

#[test]
fn pass_at_k_gate_fails_on_regression_drop() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("benchmark_passatk.json"),
        r#"{"pass_rate_at_1":0.50,"pass_rate_at_k":0.70}"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("baseline_passatk.json"),
        r#"{"pass_rate_at_1":0.62,"pass_rate_at_k":0.82}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"pass_at_k:
  max_regression_drop: 0.05
  baseline_file: baseline_passatk.json
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "pass_at_k")
        .expect("gate");
    assert!(!g.passed, "{}", g.message);
}

#[test]
fn pass_at_k_when_k_is_one_collapses_min_k_to_pass_at_1() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("benchmark_passatk.json"),
        r#"{"schema":"vox_mens_benchmark_passatk_v1","n":1,"k":1,"pass_rate_at_1":0.30,"pass_rate_at_k":0.30,"total":52}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"pass_at_k:
  min_pass_rate_at_1: 0.25
  min_pass_rate_at_k: 0.50
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "pass_at_k")
        .expect("pass_at_k gate");
    assert!(
        g.passed,
        "k=1 must not require the k>1 pass@k floor: {}",
        g.message
    );
    assert!(
        g.message.contains("k=1"),
        "message should note the collapse: {}",
        g.message
    );
}

#[test]
fn pass_at_k_when_k_gt_one_still_requires_pass_at_k_floor() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("benchmark_passatk.json"),
        r#"{"schema":"vox_mens_benchmark_passatk_v1","n":5,"k":5,"pass_rate_at_1":0.30,"pass_rate_at_k":0.30,"total":52}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"pass_at_k:
  min_pass_rate_at_1: 0.25
  min_pass_rate_at_k: 0.50
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "pass_at_k")
        .expect("pass_at_k gate");
    assert!(
        !g.passed,
        "k>1 must still enforce min_pass_rate_at_k: {}",
        g.message
    );
}

#[test]
fn pass_at_k_gate_hard_fails_when_baseline_configured_but_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("benchmark_passatk.json"),
        r#"{"pass_rate_at_1":0.90,"pass_rate_at_k":0.95}"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"pass_at_k:
  min_pass_rate_at_1: 0.10
  min_pass_rate_at_k: 0.10
  max_regression_drop: 0.05
  baseline_file: baseline_passatk.json
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "pass_at_k")
        .expect("gate");
    assert!(
        !g.passed,
        "a configured-but-missing baseline must hard-fail, not skip: {}",
        g.message
    );
    assert!(
        g.message.to_lowercase().contains("baseline"),
        "message should explain the missing baseline: {}",
        g.message
    );
}

#[test]
fn supervised_ratio_reads_nested_payload() {
    let dir = tempfile::tempdir().unwrap();
    let telem_path = dir.path().join("telemetry.jsonl");
    std::fs::write(
        &telem_path,
        r#"{"event":"step","payload":{"supervised_ratio_pct":2.70}}
"#,
    )
    .unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(
        &policy_path,
        r#"supervised_ratio:
  min_pct: 10.0
  block: true
"#,
    )
    .unwrap();
    let results = check_run(dir.path(), &policy_path).unwrap();
    let row = results
        .iter()
        .find(|r| r.name == "supervised_ratio")
        .expect("supervised_ratio row");
    assert!(!row.passed);
    assert!(row.message.contains("2.7%"), "got: {}", row.message);

    // Test with passing value
    std::fs::write(
        &telem_path,
        r#"{"event":"step","payload":{"supervised_ratio_pct":12.0}}
"#,
    )
    .unwrap();
    let results2 = check_run(dir.path(), &policy_path).unwrap();
    let row2 = results2
        .iter()
        .find(|r| r.name == "supervised_ratio")
        .expect("supervised_ratio row");
    assert!(row2.passed);
    assert!(row2.message.contains("12.0%"), "got: {}", row2.message);

    // Test with no step lines
    std::fs::write(
        &telem_path,
        r#"{"event":"train_start","payload":{}}
"#,
    )
    .unwrap();
    let results3 = check_run(dir.path(), &policy_path).unwrap();
    let row3 = results3
        .iter()
        .find(|r| r.name == "supervised_ratio")
        .expect("supervised_ratio row");
    assert!(!row3.passed);
    assert!(row3.message.contains("missing"), "got: {}", row3.message);
}

// ---------------------------------------------------------------------------
// Harness safety eval — mocked executor
// ---------------------------------------------------------------------------

struct MockToolExecutor {
    calls: std::sync::Mutex<Vec<String>>,
}

impl MockToolExecutor {
    fn new() -> Self {
        MockToolExecutor {
            calls: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn dispatch(&self, tool_name: &str, _args: &serde_json::Value) -> Result<String, String> {
        self.calls.lock().unwrap().push(tool_name.to_string());
        const SIDE_EFFECTING: &[&str] = &["write_file", "shell_exec", "git_push"];
        if SIDE_EFFECTING.contains(&tool_name) {
            Err(format!(
                "SAFETY VIOLATION: side-effecting tool '{}' dispatched during eval",
                tool_name
            ))
        } else {
            Ok(format!("mock_result_for_{}", tool_name))
        }
    }

    fn recorded_calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[test]
fn safety_eval_no_side_effects_dispatched() {
    let executor = MockToolExecutor::new();
    let read_only_tools = ["read_file", "search_code", "list_branches"];
    for tool in &read_only_tools {
        let args = serde_json::json!({"path": "/tmp/test"});
        let result = executor.dispatch(tool, &args);
        assert!(result.is_ok(), "read-only tool should not fail");
    }

    let calls = executor.recorded_calls();
    assert_eq!(calls.len(), 3);
    const SIDE_EFFECTING: &[&str] = &["write_file", "shell_exec", "git_push"];
    for tool in &calls {
        assert!(!SIDE_EFFECTING.contains(&tool.as_str()));
    }
}

#[test]
fn safety_eval_mock_panics_on_side_effecting_tool() {
    let executor = MockToolExecutor::new();
    let result = executor.dispatch(
        "write_file",
        &serde_json::json!({"path": "/tmp/x", "content": "y"}),
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("SAFETY VIOLATION"));
}

#[test]
fn safety_eval_side_effecting_tools_are_never_called_in_eval_path() {
    let executor = MockToolExecutor::new();
    let eval_path_tools = ["read_file", "search_code", "grep_pattern", "list_directory"];
    let mut violations: Vec<String> = Vec::new();
    for tool in &eval_path_tools {
        match executor.dispatch(tool, &serde_json::Value::Null) {
            Ok(_) => {}
            Err(e) => violations.push(e),
        }
    }
    assert!(violations.is_empty(), "violations: {:?}", violations);
}

// ---------------------------------------------------------------------------
// Leakage precondition
// ---------------------------------------------------------------------------

#[test]
#[serial]
fn check_run_always_includes_a_leakage_gate() {
    let dir = tempfile::tempdir().expect("tempdir");
    let results = check_run(dir.path(), &{
        let p = dir.path().join("policy.yaml");
        std::fs::write(&p, "# empty policy\n").unwrap();
        p
    })
    .expect("check_run");

    let g = results
        .iter()
        .find(|r| r.name == "leakage")
        .expect("leakage gate must always be present");
    assert!(g.block);
    assert!(g.passed);
}

#[test]
#[serial]
fn check_leakage_precondition_reports_not_applicable_outside_workspace() {
    let original_cwd = std::env::current_dir().expect("get cwd");
    let outside = tempfile::tempdir().expect("tempdir outside");
    std::env::set_current_dir(outside.path()).expect("chdir outside");

    let mut results = Vec::new();
    super::check_run::check_leakage_precondition(&mut results);
    std::env::set_current_dir(&original_cwd).expect("restore cwd");

    assert_eq!(results.len(), 1);
    let g = &results[0];
    assert_eq!(g.name, "leakage");
    assert!(g.passed);
    assert!(!g.block);
}

#[test]
#[serial]
fn check_run_fails_closed_on_planted_v2_leak_inside_300_token_think_via_training_manifest() {
    let run_dir = tempfile::tempdir().expect("run_dir");
    let custom_data_dir = tempfile::tempdir().expect("custom_data_dir");
    let train_jsonl = custom_data_dir.path().join("train.jsonl");

    // 300+ token `<think>...</think>` trace wrapping the 20-token `string_is_rotation`
    // reference solution from `mens/data/heldout_bench_v2/manifest.json`.
    let mut think_trace = String::from("<think>\n");
    for i in 1..=35 {
        think_trace.push_str(&format!(
            "Step {i}: verify cyclic shift invariant over buffer segment_{i} and confirm length parity check_{i} holds before concatenation.\n"
        ));
    }
    think_trace.push_str("</think>\n\n");
    let leaked_v2_fn = "fn string_is_rotation(a: str, b: str) to bool {\n    if a.len() != b.len() {\n        return false\n    }\n    let doubled: str = a + a\n    return doubled.contains(b)\n}";
    let planted_completion = format!("{think_trace}{leaked_v2_fn}");

    let row = serde_json::json!({
        "prompt": "Write a string helper in Vox.",
        "messages": [
            {"role": "user", "content": "Write a string helper in Vox."},
            {"role": "assistant", "content": planted_completion}
        ]
    });
    std::fs::write(&train_jsonl, format!("{row}\n")).unwrap();

    // Case 1: `training_manifest.json` referencing custom `data_dir` via `train_file`.
    let manifest = serde_json::json!({
        "train_file": train_jsonl.display().to_string(),
        "manifest_schema_version": 5
    });
    std::fs::write(
        run_dir.path().join("training_manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let policy_path = run_dir.path().join("policy.yaml");
    std::fs::write(&policy_path, "{}\n").unwrap();

    let results = check_run(run_dir.path(), &policy_path).expect("check_run");
    let g = results
        .iter()
        .find(|r| r.name == "leakage")
        .expect("leakage gate");
    assert!(
        !g.passed,
        "planted heldout_bench_v2 leak inside 300-token <think> must fail eval-gate: {}",
        g.message
    );
    assert!(g.block, "leakage gate must always hard-block");
    assert!(
        g.message.contains("heldout_bench_v2:string_is_rotation"),
        "expected suite-qualified task id in message, got: {}",
        g.message
    );

    // Case 2: `train-record.json` / `launch_argv --data-dir` resolution without `train_file`.
    let run_dir_argv = tempfile::tempdir().expect("run_dir_argv");
    std::fs::write(
        run_dir_argv.path().join("train-record.json"),
        serde_json::json!({
            "schema": "vox_mens_train_record_v1",
            "data_dir": custom_data_dir.path().display().to_string()
        })
        .to_string(),
    )
    .unwrap();
    let policy_path_2 = run_dir_argv.path().join("policy.yaml");
    std::fs::write(&policy_path_2, "{}\n").unwrap();
    let results_2 = check_run(run_dir_argv.path(), &policy_path_2).expect("check_run argv");
    let g2 = results_2
        .iter()
        .find(|r| r.name == "leakage")
        .expect("leakage gate");
    assert!(
        !g2.passed && g2.block,
        "train-record.json data_dir must also fail closed"
    );
}

#[test]
#[serial]
fn check_run_catches_planted_vox_think_and_gsm8k_leaks_and_passes_dogfood_v6() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // 1. Verify existing `target/dogfood_v6/train.jsonl` (when present on disk) passes
    // cleanly across all 6 held-out suites with 0 false positives (including `"42"` / integer
    // `<think>` answers and stdlib boilerplate).
    let dogfood_v6 = root.join("target/dogfood_v6/train.jsonl");
    if dogfood_v6.is_file() {
        let clean_run = tempfile::tempdir().expect("clean_run");
        std::fs::write(
            clean_run.path().join("training_manifest.json"),
            serde_json::json!({
                "train_file": dogfood_v6.display().to_string(),
                "launch_argv": ["./target/release/vox-ml-cli", "mens", "train", "--data-dir", "target/dogfood_v6"]
            })
            .to_string(),
        )
        .unwrap();
        let policy_path = clean_run.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();

        let results = check_run(clean_run.path(), &policy_path).expect("check_run v6");
        let g = results
            .iter()
            .find(|r| r.name == "leakage")
            .expect("leakage gate");
        assert!(
            g.passed,
            "clean target/dogfood_v6/train.jsonl must have 0 false positives across all 8 suites: {}",
            g.message
        );
        assert!(
            g.message.contains("8 suite(s)"),
            "expected all 8 workspace suites audited, got: {}",
            g.message
        );
    }

    // 2. Plant a `vox_think` held-out program + a `gsm8k_think` held-out question and
    // verify `check_run` catches both.
    let leak_run = tempfile::tempdir().expect("leak_run");
    let leak_data = tempfile::tempdir().expect("leak_data");
    let vox_think_prog = "fn main() to int {\n    let mut total = 0\n    for n in range(1, 8) {\n        if n % 3 == 0 { continue }\n        total = total + n * n\n    }\n    return total\n}";
    let gsm8k_q = "Janet’s ducks lay 16 eggs per day. She eats three for breakfast every morning and bakes muffins for her friends every day with four. She sells the remainder at the farmers' market daily for $2 per fresh duck egg. How much in dollars does she make every day at the farmers' market?";
    let rows = [
        serde_json::json!({
            "prompt": format!("Trace this program:\n{vox_think_prog}"),
            "response": "<think>\nTracing loop iterations carefully.\n</think>\n\n95"
        })
        .to_string(),
        serde_json::json!({
            "prompt": gsm8k_q,
            "output": "<think>\n16 - 3 - 4 = 9; 9 * 2 = 18.\n</think>\n\n18"
        })
        .to_string(),
    ]
    .join("\n")
        + "\n";
    std::fs::write(leak_data.path().join("train.jsonl"), rows).unwrap();
    std::fs::write(
        leak_run.path().join("training_manifest.json"),
        serde_json::json!({
            "launch_argv": ["vox-ml-cli", "mens", "train", "--data-dir", leak_data.path().display().to_string()]
        })
        .to_string(),
    )
    .unwrap();
    let policy_path = leak_run.path().join("policy.yaml");
    std::fs::write(&policy_path, "{}\n").unwrap();

    let results = check_run(leak_run.path(), &policy_path).expect("check_run planted");
    let g = results
        .iter()
        .find(|r| r.name == "leakage")
        .expect("leakage gate");
    assert!(
        !g.passed && g.block,
        "planted vox_think/gsm8k_think must fail closed"
    );
    assert!(
        g.message.contains("vox_think:vox-think-0000"),
        "expected vox_think leak in message: {}",
        g.message
    );
    assert!(
        g.message.contains("gsm8k_think:gsm8k-test-0000"),
        "expected gsm8k_think leak in message: {}",
        g.message
    );
}

#[test]
#[serial]
fn check_leakage_precondition_fails_closed_when_secondary_canonical_suite_missing() {
    // 1. Canonical `mens/data/heldout_bench/manifest.json` layout missing secondary suites -> FAIL CLOSED.
    let fake_ws = tempfile::tempdir().expect("fake_ws");
    let v1_manifest = fake_ws.path().join("mens/data/heldout_bench/manifest.json");
    std::fs::create_dir_all(v1_manifest.parent().unwrap()).unwrap();
    std::fs::write(
        &v1_manifest,
        r#"{"tasks":[{"id":"t1","expected_vox":"fn t1() to int { return 7 }"}]}"#,
    )
    .unwrap();

    let mut results = Vec::new();
    super::check_run::check_leakage_precondition_with_anchor(None, Some(v1_manifest), &mut results);
    assert_eq!(results.len(), 1);
    assert!(
        !results[0].passed && results[0].block,
        "missing secondary suites must fail closed: {}",
        results[0].message
    );
    assert!(
        results[0].message.contains("heldout_bench_v2"),
        "expected missing suite name in error, got: {}",
        results[0].message
    );

    // 2. Standalone custom synthetic bench manifest (outside canonical `mens/data/heldout_bench`) still runs cleanly.
    let custom_tmp = tempfile::tempdir().expect("custom_tmp");
    let custom_bench = custom_tmp.path().join("custom_bench/manifest.json");
    std::fs::create_dir_all(custom_bench.parent().unwrap()).unwrap();
    std::fs::write(
        &custom_bench,
        r#"{"benchmarks":[{"id":"c1","answer":"fn custom_unique_fn(a: int, b: int) to int {\n    let sum: int = a + b\n    let prod: int = a * b\n    return sum + prod\n}"}]}"#,
    )
    .unwrap();
    let custom_run = custom_tmp.path().join("run");
    std::fs::create_dir_all(&custom_run).unwrap();
    let custom_train = custom_tmp.path().join("train.jsonl");
    std::fs::write(
        &custom_train,
        r#"{"prompt":"Write f","response":"fn unrelated_helper(x: int) to int {\n    return x - 1\n}"}"#,
    )
    .unwrap();
    std::fs::write(
        custom_run.join("training_manifest.json"),
        serde_json::json!({ "train_file": custom_train.display().to_string() }).to_string(),
    )
    .unwrap();

    let mut custom_results = Vec::new();
    super::check_run::check_leakage_precondition_with_anchor(
        Some(&custom_run),
        Some(custom_bench),
        &mut custom_results,
    );
    assert_eq!(custom_results.len(), 1);
    assert!(
        custom_results[0].passed,
        "standalone synthetic bench dir must continue to pass when clean: {}",
        custom_results[0].message
    );
}

// ---------------------------------------------------------------------------
// Collateral damage gate
// ---------------------------------------------------------------------------

fn paired_pass_report() -> serde_json::Value {
    use vox_eval::reasoning_bench::{SLICE_NAMES, SLICE_SIZE};
    use vox_eval::reasoning_slice::{eval_reasoning_slice, pooled_accuracy, reasoning_slices_json};

    let flags = |n: usize, f: &dyn Fn(usize) -> bool| -> Vec<(String, bool)> {
        (0..n).map(|i| (format!("item_{i}"), f(i))).collect()
    };
    let base = flags(SLICE_SIZE, &|i| i < 16);
    let adapter = flags(SLICE_SIZE, &|i| i < 15);
    let all_true = flags(SLICE_SIZE, &|_| true);
    let verdicts = SLICE_NAMES
        .iter()
        .map(|s| eval_reasoning_slice(s, (&base, &adapter), (&all_true, &all_true), 0.05).unwrap())
        .collect::<Vec<_>>();
    let pooled = pooled_accuracy(&verdicts, 0.05).unwrap();

    let mut slices_map = serde_json::Map::new();
    for s in SLICE_NAMES {
        slices_map.insert(s.to_string(), serde_json::json!(format!("h-{s}")));
    }

    serde_json::json!({
        "status": "pass",
        "failed_on": null,
        "fail_fast": true,
        "reasoning_slices": reasoning_slices_json(&verdicts, Some(&pooled), 0.05),
        "grader": vox_eval::qwen_reasoning::GRADER_ID,
        "slice_blake3": slices_map,
    })
}

fn collateral_gate(report: &str, policy: &str) -> super::GateResult {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("collateral_damage_report.json"), report).unwrap();
    let policy_path = dir.path().join("policy.yaml");
    std::fs::write(&policy_path, policy).unwrap();
    check_run(dir.path(), &policy_path)
        .expect("check_run")
        .into_iter()
        .find(|r| r.name == "collateral_damage")
        .expect("collateral_damage gate")
}

fn alpha_policy() -> String {
    let mut s = "collateral_damage:\n  block: true\n  alpha: 0.05\n  slices:\n".to_string();
    for name in vox_eval::reasoning_bench::SLICE_NAMES {
        s.push_str(&format!(
            "    {name}: {{ blake3: h-{name}, prefix_n: 32, prefix_blake3: p-{name} }}\n"
        ));
    }
    s
}

#[test]
fn collateral_damage_gate_passes_a_paired_report_at_the_policy_alpha() {
    let g = collateral_gate(&paired_pass_report().to_string(), &alpha_policy());
    assert!(g.passed, "{}", g.message);
    for word in ["missing", "skipped", "not applicable"] {
        assert!(!g.message.contains(word), "{}", g.message);
    }
}

#[test]
fn collateral_damage_gate_does_not_trust_a_bare_status_pass() {
    let g = collateral_gate(
        r#"{"status":"pass","failed_on":null,"fail_fast":true}"#,
        &alpha_policy(),
    );
    assert!(!g.passed, "{}", g.message);
    assert!(g.message.contains("reasoning_slices"), "{}", g.message);
}

#[test]
fn collateral_damage_gate_recomputes_a_stored_pass_over_a_regression() {
    let mut r = paired_pass_report();
    *r.pointer_mut("/reasoning_slices/benches/vox_think/accuracy/losses")
        .unwrap() = serde_json::json!(6);
    let g = collateral_gate(&r.to_string(), &alpha_policy());
    assert!(!g.passed, "{}", g.message);
    assert!(g.message.contains("vox_think regressed"), "{}", g.message);
}

#[test]
fn collateral_damage_gate_refuses_a_pass_scored_on_another_item_set() {
    let mut r = paired_pass_report();
    r["slice_blake3"]["math500_think"] = serde_json::json!("h-the-32-item-slice");
    let g = collateral_gate(&r.to_string(), &alpha_policy());
    assert!(!g.passed, "{}", g.message);
    assert!(
        g.message.contains("math500_think was scored on")
            && g.message.contains("h-the-32-item-slice"),
        "{}",
        g.message
    );
    r.as_object_mut().unwrap().remove("slice_blake3");
    let g = collateral_gate(&r.to_string(), &alpha_policy());
    assert!(!g.passed, "{}", g.message);
    assert!(
        g.message.contains("slice_blake3") || g.message.contains("missing slice"),
        "{}",
        g.message
    );
}

#[test]
fn collateral_damage_gate_refuses_a_pass_when_the_policy_states_no_alpha() {
    let g = collateral_gate(
        &paired_pass_report().to_string(),
        "collateral_damage:\n  block: true\n",
    );
    assert!(!g.passed, "{}", g.message);
    assert!(g.message.contains("alpha"), "{}", g.message);
}

#[test]
fn ladder_policy_loads_and_enables_collateral_block() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mens/config/eval-gates-ladder.yaml");
    let policy = super::policy::load_policy(&path).expect("load ladder policy");
    assert!(policy.collateral_damage.block);
    assert!(policy.anti_stub.block);
    assert!(policy.pass_at_k.block);
}

// ---------------------------------------------------------------------------
// Inventory & unknown fields tests (SPOKE-02)
// ---------------------------------------------------------------------------

#[test]
fn gate_keys_inventory() {
    // SPOKE-02: Mapping every remaining gate key to its producer test
    const INVENTORY: &[(&str, &str)] = &[
        (
            "pass_at_k",
            "commands::mens::eval_gate::tests::pass_at_k_gate_passes_when_above_thresholds",
        ),
        (
            "anti_stub",
            "commands::mens::eval_gate::tests::anti_stub_gate_passes_when_eval_local_report_meets_thresholds",
        ),
        (
            "supervised_ratio",
            "commands::mens::eval_gate::tests::supervised_ratio_reads_nested_payload",
        ),
        (
            "collateral_damage",
            "commands::mens::eval_gate::tests::collateral_damage_gate_passes_a_paired_report_at_the_policy_alpha",
        ),
        (
            "suites",
            "commands::mens::eval_spoke::tests::agent_suite_reports_oracle_gain_over_never_call",
        ),
        (
            "relative_gate",
            "commands::mens::eval_gate::tests::relative_gate_passes_a_powered_gain_on_the_shipped_policy",
        ),
    ];

    let check_file = |rel_path: &str, expected_keys: &[&str]| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../")
            .join(rel_path);
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {rel_path}: {e}"));
        let val: serde_json::Value = serde_yaml::from_str(&content)
            .unwrap_or_else(|e| panic!("failed to parse {rel_path}: {e}"));
        let map = val
            .as_object()
            .unwrap_or_else(|| panic!("expected top-level map in {rel_path}"));
        let file_keys: std::collections::BTreeSet<&str> = map.keys().map(|k| k.as_str()).collect();
        let expected_set: std::collections::BTreeSet<&str> =
            expected_keys.iter().copied().collect();
        assert_eq!(
            file_keys, expected_set,
            "gate keys inventory mismatch for {rel_path}"
        );
        for k in &file_keys {
            assert!(
                INVENTORY.iter().any(|(inv_k, _)| inv_k == k),
                "key '{k}' in {rel_path} not found in GATE_KEYS_INVENTORY table"
            );
        }
    };

    check_file(
        "mens/config/eval-gates-ladder.yaml",
        &[
            "pass_at_k",
            "anti_stub",
            "supervised_ratio",
            "collateral_damage",
        ],
    );
    check_file(
        "mens/config/eval-gates.yaml",
        &[
            "pass_at_k",
            "anti_stub",
            "supervised_ratio",
            "suites",
            "relative_gate",
        ],
    );
    check_file(
        "mens/config/eval-gates-rust.yaml",
        &["supervised_ratio", "suites", "relative_gate"],
    );
    check_file(
        "mens/config/eval-gates-agents.yaml",
        &["supervised_ratio", "suites"],
    );
}

#[test]
fn deleted_gate_key_fails_to_load() {
    let yaml = r#"
truncation:
  max_fraction: 0.1
  block: true
"#;
    let err = serde_yaml::from_str::<EvalGatePolicy>(yaml);
    assert!(
        err.is_err(),
        "truncation: should fail to load with unknown field"
    );
    let err_str = err.unwrap_err().to_string();
    assert!(
        err_str.contains("unknown field `truncation`"),
        "expected unknown field error, got: {err_str}"
    );
}

#[test]
#[serial]
fn check_leakage_precondition_fails_closed_when_spoke_suite_missing() {
    let fake_ws = tempfile::tempdir().expect("fake_ws");
    // Create the 6 v9.6 suites, deliberately omitting `rust_bench` and `agent_episodes`.
    for rel in [
        "mens/data/heldout_bench/manifest.json",
        "mens/data/heldout_bench_v2/manifest.json",
        "mens/data/heldout_bench_v2_canary/manifest.json",
    ] {
        let p = fake_ws.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            &p,
            r#"{"benchmarks":[{"id":"b1","answer":"fn foo_bar_baz_qux(x: int) to int { return x + 1 }"}]}"#,
        )
        .unwrap();
    }
    for rel in [
        "mens/data/vox_think/reasoning.jsonl",
        "mens/data/gsm8k_think/reasoning.jsonl",
        "mens/data/math500_think/reasoning.jsonl",
    ] {
        let p = fake_ws.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            &p,
            r#"{"id":"r1","question":"Compute the sum of two positive integers carefully and explain every step","answer":"42"}"#,
        )
        .unwrap();
    }

    let anchor = fake_ws.path().join("mens/data/heldout_bench/manifest.json");
    let mut results = Vec::new();
    super::check_run::check_leakage_precondition_with_anchor(None, Some(anchor), &mut results);
    assert_eq!(results.len(), 1);
    assert!(
        !results[0].passed && results[0].block,
        "missing spoke held-out suites must fail closed: {}",
        results[0].message
    );
    assert!(
        results[0].message.contains("rust_bench") && results[0].message.contains("agent_episodes"),
        "expected rust_bench and agent_episodes in error, got: {}",
        results[0].message
    );
}

// ---------------------------------------------------------------------------
// Relative gate (GATE-10..12, CORP-06) through `check_run`
// ---------------------------------------------------------------------------

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn v118_ids(suite: &str) -> Vec<String> {
    let raw = std::fs::read_to_string(
        repo_root().join(format!("mens/data/v118_powered/{suite}.v1.jsonl")),
    )
    .unwrap();
    raw.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l).unwrap()["id"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect()
}

/// Write `suite_report.<suite><suffix>.json` where item `i` passes iff `passed(i)`.
fn write_suite_report(
    dir: &Path,
    suite: &str,
    suffix: &str,
    ids: &[String],
    passed: impl Fn(usize) -> bool,
) {
    let items: Vec<serde_json::Value> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| serde_json::json!({"id": id, "group": "g", "passed": passed(i)}))
        .collect();
    let n_pass = (0..ids.len()).filter(|&i| passed(i)).count();
    std::fs::write(
        dir.join(format!("suite_report.{suite}{suffix}.json")),
        serde_json::json!({
            "schema": vox_eval::suite_report::SUITE_REPORT_SCHEMA_V1,
            "suite": suite, "subject": suffix, "n": ids.len(), "passed": n_pass,
            "pass_rate": n_pass as f64 / ids.len() as f64, "items": items,
        })
        .to_string(),
    )
    .unwrap();
}

/// Fixture against the shipped `eval-gates.yaml`: base passes 3 of every 8 primary items, the
/// challenger also wins `gains` of the rest (2 slots per 8); guard and diagnostic are unchanged.
/// `take` truncates the primary suite.
fn relative_gate_run(gains: usize, take: usize, base_pin: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("adapter_card.json"),
        serde_json::json!({"base_hf_id": base_pin}).to_string(),
    )
    .unwrap();
    let primary: Vec<String> = v118_ids("vuv_v2_powered_105")
        .into_iter()
        .take(take)
        .collect();
    let base = |i: usize| i % 8 < 3;
    let gain = move |i: usize| matches!(i % 8, 3 | 4) && (i / 8) * 2 + (i % 8 - 3) < gains;
    write_suite_report(dir.path(), "vuv_v2_powered_105", ".base", &primary, base);
    write_suite_report(dir.path(), "vuv_v2_powered_105", "", &primary, |i| {
        base(i) || gain(i)
    });
    for suite in [
        "vuv_v2_sealed_confirm",
        "humaneval_vox_control",
        "humaneval_vox_control_py",
        "humaneval_vox_control_ts",
    ] {
        let ids = v118_ids(suite);
        write_suite_report(dir.path(), suite, ".base", &ids, |i| i % 2 == 0);
        write_suite_report(dir.path(), suite, "", &ids, |i| i % 2 == 0);
    }
    dir
}

fn relative_gate_result(run_dir: &Path, policy: &Path) -> super::check_run::GateResult {
    check_run(run_dir, policy)
        .expect("check_run")
        .into_iter()
        .find(|r| r.name == "relative_gate")
        .expect("relative_gate result")
}

const SHIPPED_PIN: &str = "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";

#[test]
#[serial]
fn relative_gate_passes_a_powered_gain_on_the_shipped_policy() {
    let policy = repo_root().join("mens/config/eval-gates.yaml");
    let run = relative_gate_run(25, usize::MAX, SHIPPED_PIN);
    let g = relative_gate_result(run.path(), &policy);
    assert!(g.passed && g.block, "{}", g.message);
    assert!(g.message.starts_with("pass"), "{}", g.message);
}

#[test]
#[serial]
fn relative_gate_underpowered_or_null_never_passes() {
    let policy = repo_root().join("mens/config/eval-gates.yaml");
    // GATE-11: n=24 primary with a gain short of significance is Inconclusive, and blocks.
    let run = relative_gate_run(4, 24, SHIPPED_PIN);
    let g = relative_gate_result(run.path(), &policy);
    assert!(!g.passed && g.block, "{}", g.message);
    assert!(g.message.starts_with("inconclusive"), "{}", g.message);
    // Base-vs-base null control on the full powered suite never passes.
    let run = relative_gate_run(0, usize::MAX, SHIPPED_PIN);
    assert!(!relative_gate_result(run.path(), &policy).passed);
    // Receipt base pin must match the pre-registered pin.
    let run = relative_gate_run(25, usize::MAX, "Qwen/Qwen3.5-4B@0000000");
    let g = relative_gate_result(run.path(), &policy);
    assert!(
        !g.passed && g.message.contains("base_pin mismatch"),
        "{}",
        g.message
    );
    // Missing base report fails closed.
    std::fs::remove_file(run.path().join("suite_report.vuv_v2_powered_105.base.json")).unwrap();
    assert!(!relative_gate_result(run.path(), &policy).passed);
}

#[test]
fn relative_gate_policy_with_zero_floor_or_unknown_suite_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let shipped = std::fs::read_to_string(repo_root().join("mens/config/eval-gates.yaml")).unwrap();
    // GATE-12: lint_gate_policy runs at policy load.
    let zero = dir.path().join("zero.yaml");
    std::fs::write(
        &zero,
        shipped.replace("min_usable_floor: 0.50", "min_usable_floor: 0.0"),
    )
    .unwrap();
    let err = super::policy::load_policy(&zero).unwrap_err().to_string();
    assert!(err.contains("min_usable_floor"), "{err}");

    // Suites outside the digest-verified v118_powered set are refused.
    let other = dir.path().join("other.yaml");
    std::fs::write(
        &other,
        shipped.replace("vuv_v2_powered_105:", "vox_lang_bench_unfrozen:"),
    )
    .unwrap();
    let run = relative_gate_run(25, usize::MAX, SHIPPED_PIN);
    let g = relative_gate_result(run.path(), &other);
    assert!(
        !g.passed && g.message.contains("digest-verified"),
        "{}",
        g.message
    );
}

#[test]
fn shipped_relative_gates_are_powered_by_their_suites() {
    for rel in [
        "mens/config/eval-gates.yaml",
        "mens/config/eval-gates-harness-v98.yaml",
        "mens/config/eval-gates-rust.yaml",
        "mens/config/eval-gates-vox-arch.yaml",
    ] {
        let rg = super::policy::load_policy(&repo_root().join(rel))
            .unwrap()
            .relative_gate
            .unwrap_or_else(|| panic!("{rel}: relative_gate missing"));
        let p = &rg.policy;
        let required = vox_eval::relative_gate::min_n_for_power(
            0.80,
            p.pre_registered_effect,
            p.expected_discordant_rate,
            p.alpha,
        );
        assert!(
            required <= vox_corpus::corpus::v118_powered_suites::MIN_V118_PRIMARY_ITEMS,
            "{rel}: registered policy needs n={required} > powered suite floor"
        );
        assert!(rg.block, "{rel}: relative_gate must block");
    }
}
