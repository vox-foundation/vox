//! Phase 785 (`P785-01..04`): Integration benchmark runner & canonical report emitter
//! for `contracts/reports/v14-sovereign-web-benchmarks.v1.json`.
//!
//! Runs a live concurrent in-memory `VoxDb` `INSERT ... RETURNING id` workload (`32` tasks × `8`
//! writes = `256` concurrent operations), verifies `0` `Misuse` errors and `256` unique returned
//! primary-key IDs alongside `VoxDb::flush_sync` + `VoxDb::close`, evaluates all 12 Sovereign Web
//! dimensions via `vox_codegen::v14_benchmarks`, writes the canonical JSON report, and validates
//! every dimension contract.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use vox_codegen::v14_benchmarks::{
    TursoLiveConcurrencyProbe, V14_BENCHMARKS_REPRO_COMMAND, default_repo_root,
    evaluate_v14_sovereign_benchmarks, write_v14_sovereign_benchmarks_json,
};
use vox_db::VoxDb;

const EXPECTED_12_DIMENSIONS: [&str; 12] = [
    "syntax_k",
    "bpe_token_efficiency",
    "compile_time_catch_ratio",
    "llm_efficacy_contract",
    "compiled_output_bytes",
    "ui_reactivity_profile",
    "wasm_compute_plane",
    "tursodb_data_plane",
    "interp_mode_latency_ms",
    "compile_and_bundle_latency_ms",
    "react19_ecosystem_interop",
    "python_ai_interop",
];

async fn run_live_voxdb_concurrent_returning_probe() -> TursoLiveConcurrencyProbe {
    const CONCURRENT_TASKS: usize = 32;
    const WRITES_PER_TASK: usize = 8;
    const TOTAL_WRITES: usize = CONCURRENT_TASKS * WRITES_PER_TASK;

    let db = Arc::new(
        VoxDb::open_memory()
            .await
            .expect("open in-memory VoxDb for v14 benchmark"),
    );

    let start = Instant::now();
    let mut join_handles = Vec::with_capacity(CONCURRENT_TASKS);
    for task_idx in 0..CONCURRENT_TASKS {
        let db_handle = Arc::clone(&db);
        join_handles.push(tokio::spawn(async move {
            let mut ids = Vec::with_capacity(WRITES_PER_TASK);
            let misuse_count = 0usize;
            for write_idx in 0..WRITES_PER_TASK {
                let agent_id = format!("v14-bench-task-{task_idx}");
                let payload = format!("{{\"task\":{task_idx},\"seq\":{write_idx}}}");
                match db_handle
                    .record_agent_event(&agent_id, "v14_returning_bench", &payload, "0.7.0")
                    .await
                {
                    Ok(id) => ids.push(id),
                    Err(err) => {
                        let msg = err.to_string();
                        panic!("VoxDb concurrent INSERT ... RETURNING failed: {msg}");
                    }
                }
            }
            (ids, misuse_count)
        }));
    }

    let mut unique_ids = BTreeSet::new();
    let mut misuse_errors = 0usize;
    for handle in join_handles {
        let (ids, task_misuse) = handle.await.expect("join VoxDb benchmark task");
        misuse_errors += task_misuse;
        for id in ids {
            assert!(id > 0, "RETURNING id must be positive, got {id}");
            unique_ids.insert(id);
        }
    }
    let elapsed_secs = start.elapsed().as_secs_f64().max(0.000_001);
    let elapsed_ms = (elapsed_secs * 1000.0 * 10_000.0).round() / 10_000.0;
    let writes_per_sec = ((TOTAL_WRITES as f64 / elapsed_secs) * 100.0).round() / 100.0;

    let flushed = db.flush_sync().await.expect("VoxDb::flush_sync on memory");
    assert!(
        !flushed,
        "in-memory VoxDb without remote sync target must return Ok(false) from flush_sync"
    );

    let owned_db =
        Arc::try_unwrap(db).unwrap_or_else(|_| panic!("sole Arc<VoxDb> owner after joining tasks"));
    owned_db.close().await.expect("VoxDb::close on memory");

    TursoLiveConcurrencyProbe {
        concurrent_tasks: CONCURRENT_TASKS,
        writes_per_task: WRITES_PER_TASK,
        total_writes: TOTAL_WRITES,
        unique_returned_ids: unique_ids.len(),
        misuse_errors,
        elapsed_ms,
        writes_per_sec,
        flush_sync_verified: true,
        close_verified: true,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn generate_and_verify_v14_sovereign_web_benchmarks_report() {
    let repo_root = default_repo_root();
    let live_probe = run_live_voxdb_concurrent_returning_probe().await;

    assert_eq!(live_probe.misuse_errors, 0);
    assert_eq!(
        live_probe.unique_returned_ids, live_probe.total_writes,
        "every concurrent INSERT ... RETURNING id must yield a distinct row id"
    );
    assert!(live_probe.writes_per_sec > 0.0);

    let report = evaluate_v14_sovereign_benchmarks(&repo_root, Some(live_probe))
        .expect("evaluate_v14_sovereign_benchmarks must succeed");

    // Verify P785-03 milestone acceptance thresholds
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.milestone, "v14.0-path-a");
    assert_eq!(report.repro_command, V14_BENCHMARKS_REPRO_COMMAND);

    assert!(
        report.syntax_k.aggregate_source_savings_pct >= 45.0,
        "expected >= 45% Syntax-K source savings, got {}",
        report.syntax_k.aggregate_source_savings_pct
    );
    assert!(
        report.syntax_k.kolmogorov_compression_ratio > 0.0
            && report.syntax_k.kolmogorov_compression_ratio < 1.0,
        "expected compression ratio in (0, 1), got {}",
        report.syntax_k.kolmogorov_compression_ratio
    );
    assert!(
        report.bpe_token_efficiency.source_token_savings_pct >= 45.0,
        "expected >= 45% BPE source savings, got {}",
        report.bpe_token_efficiency.source_token_savings_pct
    );
    assert_eq!(
        report.compile_time_catch_ratio.catch_ratio, 1.0,
        "expected 100% static defect catch ratio, got {:?}",
        report.compile_time_catch_ratio.cases
    );
    assert_eq!(
        report.llm_efficacy_contract.diagnostic_code_coverage_pct,
        100.0
    );
    assert!(
        report
            .llm_efficacy_contract
            .measured_stage1_cv_digest_tokens
            <= report.llm_efficacy_contract.stage1_cv_digest_token_cap
    );
    assert!(report.compiled_output_bytes.raw_total_bytes > 0);
    assert!(
        report.compiled_output_bytes.gzip_total_bytes
            < report.compiled_output_bytes.raw_total_bytes
    );

    assert_eq!(
        report.ui_reactivity_profile.runtime_filename,
        "vox-signals.ts"
    );
    assert_eq!(report.ui_reactivity_profile.external_npm_runtime_deps, 0);
    assert!(report.ui_reactivity_profile.uses_sync_external_store);
    assert!(report.ui_reactivity_profile.supports_vox_batch);
    assert!(report.ui_reactivity_profile.react_compiler_render_pure);
    assert!(report.ui_reactivity_profile.zero_any_types);

    assert!(report.wasm_compute_plane.i64_above_2_pow_53_verified);
    assert!(report.wasm_compute_plane.ieee754_f64_loss_confirmed);
    assert!(report.wasm_compute_plane.zero_cost_when_absent);
    assert_eq!(report.wasm_compute_plane.empty_bundle_file_count, 0);
    assert_eq!(report.wasm_compute_plane.active_bundle_file_count, 3);

    assert_eq!(
        report.tursodb_data_plane.production_last_insert_rowid_sites,
        0
    );
    assert_eq!(report.tursodb_data_plane.topologies_verified.len(), 3);
    assert!(report.tursodb_data_plane.fts5_browser_schema_guard_verified);

    assert!(report.interp_mode_latency_ms.cold_ms > 0.0);
    assert!(report.interp_mode_latency_ms.warm_median_ms > 0.0);
    assert!(report.compile_and_bundle_latency_ms.total_pipeline_ms > 0.0);

    assert_eq!(report.react19_ecosystem_interop.total_packages, 20);
    assert_eq!(report.react19_ecosystem_interop.passed_packages, 20);
    assert_eq!(report.react19_ecosystem_interop.any_fallback_count, 0);
    assert!(report.react19_ecosystem_interop.end_to_end_wrapper_compiled);

    assert_eq!(report.python_ai_interop.total_workflows, 15);
    assert_eq!(report.python_ai_interop.passed_workflows, 15);
    assert_eq!(report.python_ai_interop.any_fallback_count, 0);
    assert!(report.python_ai_interop.pickle_and_torch_load_blocked);
    assert!(report.python_ai_interop.webgpu_f64_guard_verified);
    assert!(report.python_ai_interop.deterministic_svg_verified);

    // Write canonical report artifact under `contracts/reports/`
    let report_path = repo_root.join("contracts/reports/v14-sovereign-web-benchmarks.v1.json");
    write_v14_sovereign_benchmarks_json(&report, &report_path)
        .expect("write contracts/reports/v14-sovereign-web-benchmarks.v1.json");

    // Re-read from disk and validate JSON structure + all 12 dimension keys
    let disk_raw =
        std::fs::read_to_string(&report_path).expect("read written v14 benchmark report");
    let disk_json: serde_json::Value =
        serde_json::from_str(&disk_raw).expect("parse written v14 benchmark report as JSON");

    assert_eq!(disk_json["schema_version"], 1);
    assert_eq!(disk_json["milestone"], "v14.0-path-a");
    assert_eq!(disk_json["repro_command"], V14_BENCHMARKS_REPRO_COMMAND);
    for dim_key in EXPECTED_12_DIMENSIONS {
        assert!(
            disk_json
                .get(dim_key)
                .is_some_and(serde_json::Value::is_object),
            "report JSON missing object for dimension `{dim_key}`"
        );
    }
}
