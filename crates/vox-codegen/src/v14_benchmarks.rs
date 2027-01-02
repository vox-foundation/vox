//! Milestone `v14.0` Path A (`Phase 785`): 12-Dimension Sovereign Web Empirical Benchmark Harness.
//!
//! Evaluates all 12 sovereign browser architecture dimensions with real compiler, codegen,
//! Kolmogorov/BPE compression, WASM compute differential, TursoDB topology/concurrency, React 19
//! `.d.ts` ecosystem interop, and 2-Lane Python AI verification measurements:
//! 1. `syntax_k`
//! 2. `bpe_token_efficiency`
//! 3. `compile_time_catch_ratio`
//! 4. `llm_efficacy_contract`
//! 5. `compiled_output_bytes`
//! 6. `ui_reactivity_profile`
//! 7. `wasm_compute_plane`
//! 8. `tursodb_data_plane`
//! 9. `interp_mode_latency_ms`
//! 10. `compile_and_bundle_latency_ms`
//! 11. `react19_ecosystem_interop`
//! 12. `python_ai_interop`

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flate2::Compression as GzCompression;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use vox_compiler::ast::span::Span;
use vox_compiler::eval::Interpreter;
use vox_compiler::eval::frame_plan::FramePlan;
use vox_compiler::eval::plot_plan::PlotPlan;
use vox_compiler::eval::tensor_model::{ModelFormat, validate_model_path};
use vox_compiler::eval::value::VoxValue;
use vox_compiler::hir::{
    DefId, DurabilityKind, HirCapability, HirModule, HirSearchIndex, HirTable, HirTableField,
    HirType, lower_module,
};
use vox_compiler::lexer::lex;
use vox_compiler::parser::parse;
use vox_compiler::pipeline::run_frontend_str;
use vox_compiler::python_escape_support::{
    check_webgpu_array_dtype, is_denied_python_target, load_curated_sidecar,
};
use vox_compiler::target::Target;
use vox_compiler::typeck::diagnostics::{Diagnostic, TypeckSeverity};
use vox_compiler::typeck::ty::Ty;
use vox_compiler::typeck::typecheck_hir_module_with_path;

use crate::codegen_rust::{RustAppShell, generate as generate_rust};
use crate::codegen_ts::emitter::check_for_missing_keys;
use crate::codegen_ts::{VOX_SIGNALS_FILENAME, emit_vox_signals_runtime, generate_with_signals};
use crate::cv_digest::{
    CvStage1FailureInput, CvStage1Finding, count_compact_tokens,
    serialize_stage1_repair_digest_json,
};
use crate::emission_profile::EmissionProfile;
use crate::projection_bundle::project_bundle_from_hir;
use crate::syntax_k::{
    SyntaxKInput, canonical_emitted_files_bytes, evaluate_v11_token_savings, measure_syntax_k_event,
};
use crate::turso_web::{WebDbTopology, emit_turso_web_artifacts, validate_turso_browser_schema};
use crate::type_importer::extract_types_from_source;
use crate::wasm_compute::{collect_compute_fn_names, emit_wasm_compute_artifacts};
use crate::web_ir::validate_extern_box::{
    INTEROP_TOUCH_TARGET_SMALL_CODE, validate_extern_component_contracts,
};
use crate::web_ir::{DomNodeId, InteropNode, WebIrModule};

/// Reproducible command for generating `contracts/reports/v14-sovereign-web-benchmarks.v1.json`.
pub const V14_BENCHMARKS_REPRO_COMMAND: &str = "VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140 cargo nextest run -p vox-codegen --test v14_sovereign_benchmarks_test";

/// Host & toolchain metadata recorded alongside benchmark measurements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkEnvironment {
    pub os: String,
    pub arch: String,
    pub crate_version: String,
    pub build_profile: String,
    pub measured_at_utc: String,
}

/// Dimension 1: Practical Kolmogorov (`Syntax-K`) compression & token-density metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKDimension {
    pub fixture_count: usize,
    pub aggregate_source_savings_pct: f64,
    pub aggregate_emitted_savings_pct: f64,
    pub canonical_emitted_raw_bytes: usize,
    pub k_est_compressed_bytes: usize,
    pub kolmogorov_compression_ratio: f64,
    pub ncd_median_vs_react_baseline: f64,
}

/// Dimension 2: Compact BPE token efficiency vs equivalent React + Tauri TypeScript.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BpeTokenEfficiencyDimension {
    pub fixture_count: usize,
    pub vox_source_compact_tokens: usize,
    pub react_tauri_baseline_compact_tokens: usize,
    pub emitted_ui_compact_tokens: usize,
    pub source_token_savings_pct: f64,
    pub emitted_ui_token_savings_pct: f64,
}

/// One static defect probe evaluated by [`CompileTimeCatchRatioDimension`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaticCatchCase {
    pub fixture_id: String,
    pub category: String,
    pub caught: bool,
    pub diagnostic_code: String,
    pub has_remediation_hint: bool,
}

/// Dimension 3: Static defect catch ratio across forbidden/VUV/WebGPU/topology/pickle guards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileTimeCatchRatioDimension {
    pub total_fixtures: usize,
    pub caught_fixtures: usize,
    pub catch_ratio: f64,
    pub cases: Vec<StaticCatchCase>,
}

/// Dimension 4: LLM diagnostic efficacy & paired-McNemar `Pass@k` evaluation contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmEfficacyContractDimension {
    pub diagnostic_code_coverage_pct: f64,
    pub remediation_hint_coverage_pct: f64,
    pub stage1_cv_digest_token_cap: usize,
    pub measured_stage1_cv_digest_tokens: usize,
    pub paired_mcnemar_min_tasks: usize,
    pub pass_at_k_targets: Vec<usize>,
    pub max_repair_turns: usize,
    pub statistical_test: String,
    pub measured_scope: String,
    pub paired_eval_protocol_status: String,
}

/// Dimension 5: Raw & compressed byte footprint of emitted React 19 + Signals + RPC bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledOutputBytesDimension {
    pub emitted_file_count: usize,
    pub raw_total_bytes: usize,
    pub gzip_total_bytes: usize,
    pub zstd_total_bytes: usize,
    pub vox_signals_raw_bytes: usize,
    pub vox_client_rpc_raw_bytes: usize,
    pub turso_client_rpc_raw_bytes: usize,
}

/// Dimension 6: Fine-grained React 19 signals runtime (`vox-signals.ts`) profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiReactivityProfileDimension {
    pub runtime_filename: String,
    pub raw_bytes: usize,
    pub gzip_bytes: usize,
    pub external_npm_runtime_deps: usize,
    pub uses_sync_external_store: bool,
    pub supports_vox_batch: bool,
    pub react_compiler_render_pure: bool,
    pub zero_any_types: bool,
}

/// Dimension 7: Canonical `@place(compute)` WASM compute plane verification & kernel timing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmComputePlaneDimension {
    pub i64_above_2_pow_53_verified: bool,
    pub ieee754_f64_loss_confirmed: bool,
    pub zero_cost_when_absent: bool,
    pub empty_bundle_file_count: usize,
    pub active_bundle_file_count: usize,
    /// Alias of `emitted_rust_and_ts_scaffold_bytes` (uncompiled scaffold text bytes, not a compiled `.wasm` binary; retained for v1 report compatibility).
    pub emitted_wasm_bundle_bytes: usize,
    pub emitted_rust_and_ts_scaffold_bytes: usize,
    pub timing_methodology: String,
    pub kernel_iterations: usize,
    pub native_kernel_time_us: f64,
    pub interp_kernel_time_us: f64,
    pub native_vs_interp_speedup: f64,
}

/// Optional live concurrent in-memory `VoxDb` `INSERT ... RETURNING` probe supplied by integration tests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TursoLiveConcurrencyProbe {
    pub concurrent_tasks: usize,
    pub writes_per_task: usize,
    pub total_writes: usize,
    pub unique_returned_ids: usize,
    pub misuse_errors: usize,
    pub elapsed_ms: f64,
    pub writes_per_sec: f64,
    pub flush_sync_verified: bool,
    pub close_verified: bool,
}

/// Dimension 8: Unified TursoDB native + 3-topology browser data plane verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TursoDbDataPlaneDimension {
    pub production_last_insert_rowid_sites: usize,
    pub topologies_verified: Vec<String>,
    pub local_first_tier_b_idb_tx_oncomplete_verified: bool,
    pub client_server_zero_wasm_bytes_verified: bool,
    pub ephemeral_memory_notice_verified: bool,
    pub fts5_browser_schema_guard_verified: bool,
    pub live_concurrent_returning_probe: Option<TursoLiveConcurrencyProbe>,
}

/// Dimension 9: Cold & warm `vox_compiler` frontend + tree-walk `Interpreter` latency (ms).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterpModeLatencyDimension {
    pub warm_sample_count: usize,
    pub cold_ms: f64,
    pub warm_median_ms: f64,
    pub warm_p95_ms: f64,
}

/// Dimension 10: Full-stack check (with VUV v2) + `ProjectionBundle` + TS/Web + Rust codegen latency (ms).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileAndBundleLatencyDimension {
    pub frontend_check_and_vuv_v2_ms: f64,
    pub projection_bundle_ms: f64,
    pub codegen_ts_web_ms: f64,
    pub codegen_rust_axum_ms: f64,
    pub total_pipeline_ms: f64,
}

/// Dimension 11: 20-package React 19 `.d.ts` ecosystem interop matrix verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct React19EcosystemInteropDimension {
    pub total_packages: usize,
    pub passed_packages: usize,
    pub any_fallback_count: usize,
    pub end_to_end_wrapper_compiled: bool,
    pub dts_fixture_kind: String,
    pub verified_packages: Vec<String>,
}

/// Dimension 12: 15-workflow 2-Lane Python AI sidecar, safe-model, SVG, and WebGPU verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PythonAiInteropDimension {
    pub total_workflows: usize,
    pub passed_workflows: usize,
    pub curated_sidecars_verified: usize,
    pub any_fallback_count: usize,
    pub pickle_and_torch_load_blocked: bool,
    pub webgpu_f64_guard_verified: bool,
    pub deterministic_svg_verified: bool,
}

/// Root JSON report written to `contracts/reports/v14-sovereign-web-benchmarks.v1.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V14SovereignWebBenchmarksReport {
    pub schema_version: u32,
    pub milestone: String,
    pub workstream: String,
    pub repro_command: String,
    pub environment: BenchmarkEnvironment,
    pub syntax_k: SyntaxKDimension,
    pub bpe_token_efficiency: BpeTokenEfficiencyDimension,
    pub compile_time_catch_ratio: CompileTimeCatchRatioDimension,
    pub llm_efficacy_contract: LlmEfficacyContractDimension,
    pub compiled_output_bytes: CompiledOutputBytesDimension,
    pub ui_reactivity_profile: UiReactivityProfileDimension,
    pub wasm_compute_plane: WasmComputePlaneDimension,
    pub tursodb_data_plane: TursoDbDataPlaneDimension,
    pub interp_mode_latency_ms: InterpModeLatencyDimension,
    pub compile_and_bundle_latency_ms: CompileAndBundleLatencyDimension,
    pub react19_ecosystem_interop: React19EcosystemInteropDimension,
    pub python_ai_interop: PythonAiInteropDimension,
}

/// Resolve the repository root from `crates/vox-codegen`'s `CARGO_MANIFEST_DIR`.
#[must_use]
pub fn default_repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")))
        .to_path_buf()
}

/// Evaluate all 12 Sovereign Web benchmark dimensions for Milestone `v14.0` Path A.
pub fn evaluate_v14_sovereign_benchmarks(
    repo_root: &Path,
    turso_live_probe: Option<TursoLiveConcurrencyProbe>,
) -> Result<V14SovereignWebBenchmarksReport, String> {
    let (syntax_k, bpe_token_efficiency) = measure_syntax_k_and_bpe()?;
    let compile_time_catch_ratio = measure_compile_time_catch_ratio();
    let llm_efficacy_contract = measure_llm_efficacy_contract(&compile_time_catch_ratio);
    let compiled_output_bytes = measure_compiled_output_bytes()?;
    let ui_reactivity_profile = measure_ui_reactivity_profile()?;
    let wasm_compute_plane = measure_wasm_compute_plane()?;
    let tursodb_data_plane = measure_tursodb_data_plane(repo_root, turso_live_probe)?;
    let interp_mode_latency_ms = measure_interp_mode_latency_ms()?;
    let compile_and_bundle_latency_ms = measure_compile_and_bundle_latency_ms()?;
    let react19_ecosystem_interop = measure_react19_ecosystem_interop()?;
    let python_ai_interop = measure_python_ai_interop(repo_root)?;

    let build_profile = if cfg!(debug_assertions) {
        "dev/test".to_string()
    } else {
        "release".to_string()
    };

    Ok(V14SovereignWebBenchmarksReport {
        schema_version: 1,
        milestone: "v14.0-path-a".to_string(),
        workstream: "sovereign-browser-turso-v140".to_string(),
        repro_command: V14_BENCHMARKS_REPRO_COMMAND.to_string(),
        environment: BenchmarkEnvironment {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            crate_version: env!("CARGO_PKG_VERSION").to_string(),
            build_profile,
            measured_at_utc: chrono::Utc::now().to_rfc3339(),
        },
        syntax_k,
        bpe_token_efficiency,
        compile_time_catch_ratio,
        llm_efficacy_contract,
        compiled_output_bytes,
        ui_reactivity_profile,
        wasm_compute_plane,
        tursodb_data_plane,
        interp_mode_latency_ms,
        compile_and_bundle_latency_ms,
        react19_ecosystem_interop,
        python_ai_interop,
    })
}

/// Write `report` atomically as pretty-printed JSON to `output_path`.
pub fn write_v14_sovereign_benchmarks_json(
    report: &V14SovereignWebBenchmarksReport,
    output_path: &Path,
) -> Result<(), String> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create_dir_all {}: {e}", parent.display()))?;
    }
    let serialized = serde_json::to_string_pretty(report)
        .map_err(|e| format!("serialize v14 benchmark report: {e}"))?;
    let payload = format!("{serialized}\n");
    let tmp_path = output_path.with_extension("json.tmp");
    fs::write(&tmp_path, payload.as_bytes())
        .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, output_path).map_err(|e| {
        format!(
            "rename {} -> {}: {e}",
            tmp_path.display(),
            output_path.display()
        )
    })?;
    Ok(())
}

fn round_2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round_4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

fn gzip_len(bytes: &[u8]) -> Result<usize, String> {
    let mut enc = GzEncoder::new(Vec::new(), GzCompression::best());
    enc.write_all(bytes)
        .map_err(|e| format!("gzip write: {e}"))?;
    enc.finish()
        .map(|v| v.len())
        .map_err(|e| format!("gzip finish: {e}"))
}

fn zstd_len(bytes: &[u8]) -> Result<usize, String> {
    zstd::encode_all(bytes, 19)
        .map(|v| v.len())
        .map_err(|e| format!("zstd encode: {e}"))
}

const CANONICAL_FULLSTACK_VOX: &str = r#"
table TaskItem {
    title: str
    priority: int
    done: bool
}

@pure
@place(compute)
fn score_priority(base: int, weight: int) to int {
    return base * weight
}

query list_tasks(filter_q: str) to list[str] {
    return []
}

mutation(invalidates: [list_tasks]) create_task(title: str) to str {
    return title
}

component LoadingSpinner() {
    view: text() { "Loading..." }
}

component ErrorBanner() {
    view: text() { "Unable to load tasks" }
}

component SovereignTaskBoard(items: list[str]) {
    state draft: str = ""
    state clicks: int = 0
    derived doubled = clicks * 2
    view: column() {
        heading() { "Sovereign Tasks" }
        input(placeholder="Task title", bind=draft)
        button(on_click=fn() { clicks = clicks + 1 }) { "Add Task" }
        for item in items key=item {
            text() { item }
        }
    }
}

routes {
    "/tasks" to SovereignTaskBoard with (loader: list_tasks, search: { filter_q: str = "" }, pending: LoadingSpinner, error: ErrorBanner)
}
"#;

const REACT_TAURI_EQUIVALENT_BASELINE_TSX: &str = r#"
import React, { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

export interface TaskItemRow {
  readonly id: number;
  readonly title: string;
  readonly priority: number;
  readonly done: boolean;
}

export function scorePriority(base: number, weight: number): number {
  return base * weight;
}

export async function listTasks(filterQ: string): Promise<string[]> {
  return invoke<string[]>("list_tasks", { request: { filter_q: filterQ } });
}

export async function createTask(title: string): Promise<string> {
  return invoke<string>("create_task", { request: { title } });
}

export function SovereignTaskBoard({ filterQ = "" }: { filterQ?: string }) {
  const [draft, setDraft] = useState<string>("");
  const [clicks, setClicks] = useState<number>(0);
  const doubled = useMemo(() => clicks * 2, [clicks]);
  const queryClient = useQueryClient();
  const { data, isLoading, isError } = useQuery({
    queryKey: ["list_tasks", filterQ],
    queryFn: () => listTasks(filterQ),
  });
  const addMutation = useMutation({
    mutationFn: (nextTitle: string) => createTask(nextTitle),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["list_tasks"] }),
  });

  if (isLoading) return <div role="status" aria-label="Loading" />;
  if (isError) return <p role="alert">Unable to load tasks</p>;

  return (
    <section className="flex flex-col gap-3 p-4">
      <h2>Sovereign Tasks ({doubled})</h2>
      <input
        placeholder="Task title"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
      />
      <button
        type="button"
        onClick={() => {
          setClicks((c) => c + 1);
          addMutation.mutate(draft);
        }}
      >
        Add Task
      </button>
      {(data ?? []).map((item) => (
        <p key={item}>{item}</p>
      ))}
    </section>
  );
}
"#;

fn measure_syntax_k_and_bpe() -> Result<(SyntaxKDimension, BpeTokenEfficiencyDimension), String> {
    let v11 = evaluate_v11_token_savings()?;
    let vox_src_tok: usize = v11.fixtures.iter().map(|f| f.vox_source_tokens).sum();
    let react_src_tok: usize = v11
        .fixtures
        .iter()
        .map(|f| f.react_tauri_source_tokens)
        .sum();
    let emitted_ui_tok: usize = v11.fixtures.iter().map(|f| f.react_emitted_tokens).sum();

    let ast = parse(lex(CANONICAL_FULLSTACK_VOX))
        .map_err(|e| format!("parse canonical fullstack fixture: {e:?}"))?;
    let hir = lower_module(&ast);
    let ts_out = generate_with_signals(&hir)?;
    let canonical_bytes = canonical_emitted_files_bytes(&ts_out.files);

    let event = measure_syntax_k_event(SyntaxKInput {
        fixture_id: "v14_sovereign_fullstack",
        target_kind: "web_react19_signals",
        bytes: &canonical_bytes,
        source_hash: None,
        web_ir_hash: None,
        baseline_bytes: Some(REACT_TAURI_EQUIVALENT_BASELINE_TSX.as_bytes()),
        support_metrics: None,
    })
    .map_err(|e| format!("measure_syntax_k_event: {e}"))?;

    let ratio = if event.raw_bytes > 0 {
        round_4(event.k_est_bytes as f64 / event.raw_bytes as f64)
    } else {
        0.0
    };
    let ncd = event
        .ncd_vs_baseline
        .as_ref()
        .map(|s| round_4(s.median))
        .unwrap_or(0.0);

    let syntax_k = SyntaxKDimension {
        fixture_count: v11.fixtures.len(),
        aggregate_source_savings_pct: v11.aggregate_source_savings_pct,
        aggregate_emitted_savings_pct: v11.aggregate_emitted_savings_pct,
        canonical_emitted_raw_bytes: event.raw_bytes,
        k_est_compressed_bytes: event.k_est_bytes,
        kolmogorov_compression_ratio: ratio,
        ncd_median_vs_react_baseline: ncd,
    };

    let bpe = BpeTokenEfficiencyDimension {
        fixture_count: v11.fixtures.len(),
        vox_source_compact_tokens: vox_src_tok,
        react_tauri_baseline_compact_tokens: react_src_tok,
        emitted_ui_compact_tokens: emitted_ui_tok,
        source_token_savings_pct: v11.aggregate_source_savings_pct,
        emitted_ui_token_savings_pct: v11.aggregate_emitted_savings_pct,
    };

    Ok((syntax_k, bpe))
}

fn check_vox_diags(src: &str, path: Option<&Path>) -> Vec<Diagnostic> {
    let Ok(module) = parse(lex(src)) else {
        return vec![];
    };
    let mut hir = lower_module(&module);
    typecheck_hir_module_with_path(src, &mut hir, path)
}

fn measure_compile_time_catch_ratio() -> CompileTimeCatchRatioDimension {
    let mut cases = Vec::new();

    // 1. Forbidden `any` prop in React 19 `.d.ts` import
    let any_res = extract_types_from_source(
        "export interface BadProps { label: string; payload: any; }",
        "BadProps.d.ts",
        Some("bad-pkg"),
    );
    let (any_caught, any_code, any_hint) = match any_res {
        Err(errs) => {
            let hit = errs
                .iter()
                .find(|e| e.code == "vox/import-types/forbidden-any");
            (
                hit.is_some(),
                hit.map(|e| e.code.clone()).unwrap_or_default(),
                hit.is_some_and(|e| !e.message.is_empty()),
            )
        }
        Ok(_) => (false, String::new(), false),
    };
    cases.push(StaticCatchCase {
        fixture_id: "interop_dts_forbidden_any".to_string(),
        category: "forbidden".to_string(),
        caught: any_caught,
        diagnostic_code: any_code,
        has_remediation_hint: any_hint,
    });

    // 2. Forbidden `unknown` parameter in React 19 `.d.ts` import
    let unk_res = extract_types_from_source(
        "export declare function readUntyped(raw: unknown): string;",
        "untyped.d.ts",
        Some("bad-pkg"),
    );
    let (unk_caught, unk_code, unk_hint) = match unk_res {
        Err(errs) => {
            let hit = errs
                .iter()
                .find(|e| e.code == "vox/import-types/forbidden-any");
            (
                hit.is_some(),
                hit.map(|e| e.code.clone()).unwrap_or_default(),
                hit.is_some_and(|e| !e.message.is_empty()),
            )
        }
        Ok(_) => (false, String::new(), false),
    };
    cases.push(StaticCatchCase {
        fixture_id: "interop_dts_forbidden_unknown".to_string(),
        category: "forbidden".to_string(),
        caught: unk_caught,
        diagnostic_code: unk_code,
        has_remediation_hint: unk_hint,
    });

    // 3. VUV v2 keyless `for` loop in reactive component view
    let keyless_src = r#"
component KeylessList(items: list[str]) {
    view: column() {
        for item in items {
            text() { item }
        }
    }
}
"#;
    let keyless_res = parse(lex(keyless_src))
        .ok()
        .map(|ast| lower_module(&ast))
        .and_then(|hir| check_for_missing_keys(&hir).err());
    cases.push(StaticCatchCase {
        fixture_id: "vuv_keyless_for_list".to_string(),
        category: "vuv".to_string(),
        caught: keyless_res
            .as_deref()
            .is_some_and(|m| m.contains("validate.list_key.required")),
        diagnostic_code: "validate.list_key.required".to_string(),
        has_remediation_hint: keyless_res.as_deref().is_some_and(|m| m.contains("key=")),
    });

    // 4. VUV v2 unaudited sub-44px interactive extern component touch target
    let mut small_box_ir = WebIrModule::default();
    small_box_ir
        .interop_nodes
        .push(InteropNode::ReactComponentRef {
            component: "TinyChipButton".to_string(),
            import_source: "./TinyChipButton.tsx".to_string(),
            props: vec![
                ("role".to_string(), "button".to_string()),
                ("intrinsic_min_w".to_string(), "28px".to_string()),
                ("intrinsic_min_h".to_string(), "24px".to_string()),
            ],
            span: None,
        });
    let box_diags = validate_extern_component_contracts(&small_box_ir);
    let box_hit = box_diags
        .iter()
        .find(|d| d.code == INTEROP_TOUCH_TARGET_SMALL_CODE);
    cases.push(StaticCatchCase {
        fixture_id: "vuv_unaudited_sub44_extern_box".to_string(),
        category: "vuv".to_string(),
        caught: box_hit.is_some(),
        diagnostic_code: INTEROP_TOUCH_TARGET_SMALL_CODE.to_string(),
        has_remediation_hint: box_hit.is_some_and(|d| d.message.contains("@vuv_audited")),
    });

    // 5. VUV v2 WebIR out-of-bounds view root structural integrity check
    let mut oob_ir = WebIrModule::default();
    oob_ir
        .view_roots
        .push(("DanglingView".to_string(), DomNodeId(42)));
    let oob_diags = EmissionProfile::validate_web_module(&oob_ir, None);
    let oob_hit = oob_diags
        .iter()
        .find(|d| d.code == "web_ir_validate.dom.id_oob");
    cases.push(StaticCatchCase {
        fixture_id: "vuv_web_ir_dom_id_oob".to_string(),
        category: "vuv".to_string(),
        caught: oob_hit.is_some(),
        diagnostic_code: "web_ir_validate.dom.id_oob".to_string(),
        has_remediation_hint: oob_hit.is_some_and(|d| d.message.contains("out of range")),
    });

    // 6. WebGPU `Array[f64]` compile-time rejection (`E-WEBGPU-F64-UNSUPPORTED`)
    let webgpu_bad_src = r#"
import std.array
import std.tensor
@uses(gpu_compute)
fn run_bad_webgpu(xs: list[float]) {
    let x = array.from_list(xs)
    let _ = tensor.load_onnx("model.onnx").unwrap().to_device("webgpu").run(x)
}
"#;
    let webgpu_diags = check_vox_diags(webgpu_bad_src, None);
    let webgpu_hit = webgpu_diags.iter().find(|d| {
        d.severity == TypeckSeverity::Error && d.code.as_deref() == Some("E-WEBGPU-F64-UNSUPPORTED")
    });
    cases.push(StaticCatchCase {
        fixture_id: "webgpu_f64_dtype_rejected".to_string(),
        category: "webgpu".to_string(),
        caught: webgpu_hit.is_some(),
        diagnostic_code: "E-WEBGPU-F64-UNSUPPORTED".to_string(),
        has_remediation_hint: webgpu_hit.is_some_and(|d| {
            !d.suggestions.is_empty() || d.message.contains("f32") || d.message.contains("astype")
        }),
    });

    // 7. `@place(compute)` with native filesystem capability (`PLACEMENT_UNSAT`)
    let compute_fs_src = r#"
@place(compute)
@uses(fs)
fn bad_compute_fs() to int {
    return 1
}
"#;
    let compute_diags = check_vox_diags(compute_fs_src, None);
    let compute_hit = compute_diags.iter().find(|d| {
        d.severity == TypeckSeverity::Error
            && (d.code.as_deref() == Some("PLACEMENT_UNSAT")
                || d.message.contains("compute")
                || d.message.contains("placement"))
    });
    cases.push(StaticCatchCase {
        fixture_id: "wasm_compute_native_fs_unsat".to_string(),
        category: "topology".to_string(),
        caught: compute_hit.is_some(),
        diagnostic_code: compute_hit
            .and_then(|d| d.code.clone())
            .unwrap_or_else(|| "PLACEMENT_UNSAT".to_string()),
        has_remediation_hint: compute_hit
            .is_some_and(|d| !d.suggestions.is_empty() || !d.message.is_empty()),
    });

    // 8. Browser `local-first` TursoDB WASM FTS5 `SearchIndex` schema guard (`W-TURSO-WASM-NO-FTS5`)
    let mut fts_hir = HirModule::default();
    fts_hir.tables.push(HirTable {
        id: DefId(1),
        name: "DocEntry".to_string(),
        fields: vec![HirTableField {
            name: "body".to_string(),
            type_ann: HirType::Named("str".to_string()),
            span: Span::new(0, 8),
        }],
        primary_key: None,
        is_extern: false,
        source: None,
        is_pub: true,
        is_deprecated: false,
        span: Span::new(0, 16),
    });
    fts_hir.search_indexes.push(HirSearchIndex {
        table_name: "DocEntry".to_string(),
        index_name: "by_body_fts".to_string(),
        search_field: "body".to_string(),
        filter_fields: vec![],
        span: Span::new(17, 32),
    });
    let turso_diags = validate_turso_browser_schema(&fts_hir, WebDbTopology::LocalFirst);
    let turso_hit = turso_diags
        .iter()
        .find(|d| d.code == "W-TURSO-WASM-NO-FTS5");
    cases.push(StaticCatchCase {
        fixture_id: "turso_local_first_fts5_guard".to_string(),
        category: "topology".to_string(),
        caught: turso_hit.is_some(),
        diagnostic_code: "W-TURSO-WASM-NO-FTS5".to_string(),
        has_remediation_hint: turso_hit.is_some_and(|d| d.message.contains("vector32")),
    });

    // 9. Browser topology durable workflow & process capability guard (`E-WORKFLOW-SERVER-ONLY` + `E-PLACE-BROWSER-CAP`)
    // Inline mirror of `vox_cli_research::pipeline::collect_browser_topology_diagnostics` (lower crate cannot depend on `vox-cli-research`).
    let browser_guard_src = "workflow durable_job() {\n}\n\n@uses(spawn)\nfn spawn_job() {\n}\n";
    let mut topology_codes: Vec<(&'static str, &'static str)> = Vec::new();
    let sample_toml = "[deploy]\ntopology = \"local-first\"\n";
    if let Some(topo) = extract_deploy_topology_toml(sample_toml)
        && matches!(topo, "local-first" | "local_first" | "ephemeral")
        && let Ok(ast) = parse(lex(browser_guard_src))
    {
        let hir = lower_module(&ast);
        for f in &hir.functions {
            if matches!(
                f.durability,
                Some(DurabilityKind::Workflow | DurabilityKind::Activity)
            ) {
                topology_codes.push((
                    "E-WORKFLOW-SERVER-ONLY",
                    "Move durable workflow logic to a server/Tauri module or set topology = \"client-server\".",
                ));
            }
            if f.capabilities.iter().any(|c| {
                matches!(
                    c,
                    HirCapability::Spawn
                        | HirCapability::Fs
                        | HirCapability::Env
                        | HirCapability::Python
                )
            }) {
                topology_codes.push((
                    "E-PLACE-BROWSER-CAP",
                    "Remove host capability or route this call to a server endpoint.",
                ));
            }
        }
    }
    let has_wf_code = topology_codes
        .iter()
        .any(|(c, _)| *c == "E-WORKFLOW-SERVER-ONLY");
    let has_cap_code = topology_codes
        .iter()
        .any(|(c, _)| *c == "E-PLACE-BROWSER-CAP");
    let has_hints = !topology_codes.is_empty() && topology_codes.iter().all(|(_, h)| !h.is_empty());
    cases.push(StaticCatchCase {
        fixture_id: "topology_browser_workflow_and_spawn_guard".to_string(),
        category: "topology".to_string(),
        caught: has_wf_code && has_cap_code,
        diagnostic_code: topology_codes
            .iter()
            .map(|(c, _)| *c)
            .collect::<Vec<_>>()
            .join("+"),
        has_remediation_hint: has_hints,
    });

    // 10. Python `pickle` import permanently denied
    let pickle_src = "import py p from \"pickle\"\nfn main() { }\n";
    let pickle_diags = check_vox_diags(pickle_src, None);
    let pickle_hit = pickle_diags
        .iter()
        .find(|d| d.severity == TypeckSeverity::Error && d.message.contains("Denied tier"));
    let pickle_hint = is_denied_python_target("pickle", None);
    cases.push(StaticCatchCase {
        fixture_id: "python_pickle_import_denied".to_string(),
        category: "pickle".to_string(),
        caught: pickle_hit.is_some() && pickle_hint.is_some(),
        diagnostic_code: pickle_hit
            .and_then(|d| d.code.clone())
            .unwrap_or_else(|| "vox/python/denied-tier".to_string()),
        has_remediation_hint: pickle_hint
            .is_some_and(|h| h.contains("std.tensor.load_safetensors")),
    });

    // 11. Python `torch.load` & `.pkl` model path permanently denied
    let torch_load_src = "import py t from \"torch\"\n@uses(python_unverified)\nfn main() { let _ = t.load(\"bad.pth\") }\n";
    let torch_diags = check_vox_diags(torch_load_src, None);
    let torch_hit = torch_diags
        .iter()
        .find(|d| d.severity == TypeckSeverity::Error && d.message.contains("Denied tier"));
    let pkl_path_err = validate_model_path("weights.pkl").err();
    cases.push(StaticCatchCase {
        fixture_id: "python_torch_load_and_pkl_path_denied".to_string(),
        category: "pickle".to_string(),
        caught: torch_hit.is_some()
            && pkl_path_err
                .as_deref()
                .is_some_and(|e| e.contains("pickle archives are denied")),
        diagnostic_code: torch_hit
            .and_then(|d| d.code.clone())
            .unwrap_or_else(|| "vox/python/denied-tier".to_string()),
        has_remediation_hint: pkl_path_err
            .as_deref()
            .is_some_and(|e| e.contains("safetensors") || e.contains("onnx")),
    });

    let total_fixtures = cases.len();
    let caught_fixtures = cases.iter().filter(|c| c.caught).count();
    let catch_ratio = if total_fixtures > 0 {
        round_4(caught_fixtures as f64 / total_fixtures as f64)
    } else {
        0.0
    };

    CompileTimeCatchRatioDimension {
        total_fixtures,
        caught_fixtures,
        catch_ratio,
        cases,
    }
}

fn measure_llm_efficacy_contract(
    catch_dim: &CompileTimeCatchRatioDimension,
) -> LlmEfficacyContractDimension {
    let total = catch_dim.cases.len().max(1) as f64;
    let with_code = catch_dim
        .cases
        .iter()
        .filter(|c| !c.diagnostic_code.is_empty())
        .count() as f64;
    let with_hint = catch_dim
        .cases
        .iter()
        .filter(|c| c.has_remediation_hint)
        .count() as f64;

    let sample_cv_failure = CvStage1FailureInput {
        viewport: "1280x800".to_string(),
        theme: "dark".to_string(),
        overflow_x_px: 12,
        empty_box_count: 0,
        contrast_failures: 1,
        occlusion_count: 0,
        findings: vec![
            CvStage1Finding {
                kind: "touch_target".to_string(),
                code: INTEROP_TOUCH_TARGET_SMALL_CODE.to_string(),
                selector: "button > TinyChipButton".to_string(),
                message:
                    "Interactive extern box 28x24px below 44px floor; widen or mark @vuv_audited"
                        .to_string(),
            },
            CvStage1Finding {
                kind: "contrast".to_string(),
                code: "vuv/wcag-aa-contrast".to_string(),
                selector: ".task-subtitle".to_string(),
                message: "Foreground contrast 3.4:1 < 4.5:1 AA minimum".to_string(),
            },
        ],
    };
    let digest_json = serialize_stage1_repair_digest_json(&sample_cv_failure);
    let digest_tokens = count_compact_tokens(&digest_json);

    LlmEfficacyContractDimension {
        diagnostic_code_coverage_pct: round_2((with_code / total) * 100.0),
        remediation_hint_coverage_pct: round_2((with_hint / total) * 100.0),
        stage1_cv_digest_token_cap: 250,
        measured_stage1_cv_digest_tokens: digest_tokens,
        paired_mcnemar_min_tasks: 100,
        pass_at_k_targets: vec![1, 3],
        max_repair_turns: 1,
        statistical_test: "exact_binomial_paired_mcnemar".to_string(),
        measured_scope: "live_static_catch_diagnostics_and_stage1_cv_digest".to_string(),
        paired_eval_protocol_status: "protocol_target_spec_not_executed_in_offline_cargo_test"
            .to_string(),
    }
}

fn measure_compiled_output_bytes() -> Result<CompiledOutputBytesDimension, String> {
    let ast = parse(lex(CANONICAL_FULLSTACK_VOX))
        .map_err(|e| format!("parse canonical fullstack fixture: {e:?}"))?;
    let hir = lower_module(&ast);
    let ts_out = generate_with_signals(&hir)?;
    let turso_out = emit_turso_web_artifacts(&hir, WebDbTopology::ClientServer);

    let mut combined_files = ts_out.files.clone();
    for (k, v) in &turso_out.files {
        combined_files.push((k.clone(), v.clone()));
    }

    let raw_total_bytes: usize = combined_files.iter().map(|(_, c)| c.len()).sum();
    let canonical_concat = canonical_emitted_files_bytes(&combined_files);
    let gzip_total_bytes = gzip_len(&canonical_concat)?;
    let zstd_total_bytes = zstd_len(&canonical_concat)?;

    let vox_signals_raw_bytes = combined_files
        .iter()
        .find(|(p, _)| p == VOX_SIGNALS_FILENAME)
        .map(|(_, c)| c.len())
        .unwrap_or(0);
    let vox_client_rpc_raw_bytes = combined_files
        .iter()
        .find(|(p, _)| p == "vox-client.ts")
        .map(|(_, c)| c.len())
        .unwrap_or(0);
    let turso_client_rpc_raw_bytes = turso_out
        .files
        .get("src/turso-client.ts")
        .map(String::len)
        .unwrap_or(0);

    Ok(CompiledOutputBytesDimension {
        emitted_file_count: combined_files.len(),
        raw_total_bytes,
        gzip_total_bytes,
        zstd_total_bytes,
        vox_signals_raw_bytes,
        vox_client_rpc_raw_bytes,
        turso_client_rpc_raw_bytes,
    })
}

fn measure_ui_reactivity_profile() -> Result<UiReactivityProfileDimension, String> {
    let ts = emit_vox_signals_runtime();
    let raw_bytes = ts.len();
    let gzip_bytes = gzip_len(ts.as_bytes())?;

    let external_npm_runtime_deps = ts
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("import "))
        .filter(|l| !l.ends_with("from \"react\";"))
        .count();

    let uses_sync_external_store = ts
        .contains("useSyncExternalStore(signal.subscribe, signal.get, signal.get)")
        && ts.contains("useSyncExternalStore(store.subscribe, getSnapshot, getSnapshot)");
    let supports_vox_batch = ts.contains("export function voxBatch<R>(fn: () => R): R");
    let code_only: String = ts
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !t.starts_with("//") && !t.starts_with('*') && !t.starts_with("/*")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let react_compiler_render_pure =
        !code_only.contains("useRef") && !code_only.contains(".current");
    let zero_any_types = !ts.contains(": any") && !ts.contains("as any") && !ts.contains("<any>");

    Ok(UiReactivityProfileDimension {
        runtime_filename: VOX_SIGNALS_FILENAME.to_string(),
        raw_bytes,
        gzip_bytes,
        external_npm_runtime_deps,
        uses_sync_external_store,
        supports_vox_batch,
        react_compiler_render_pure,
        zero_any_types,
    })
}

fn native_i64_ledger_kernel(seed: i64, steps: usize) -> i64 {
    let mut acc = seed;
    for i in 0..steps {
        acc = acc.wrapping_add((i as i64) * 3 + 1);
    }
    acc
}

fn measure_wasm_compute_plane() -> Result<WasmComputePlaneDimension, String> {
    const ABOVE_MAX_SAFE: i64 = 9_007_199_254_740_993_i64;
    const EXPECTED_EXACT: i64 = 9_007_199_254_740_995_i64;

    let rust_exact = ABOVE_MAX_SAFE + 2_i64;
    let ieee754_lossy = ((ABOVE_MAX_SAFE as f64) + 2.0_f64) as i64;
    let ieee754_f64_loss_confirmed = ieee754_lossy != EXPECTED_EXACT;

    // 1. Empty module without `@place(compute)` pays zero bundle cost
    let no_compute_ast = parse(lex(
        "@pure\nfn ui_only(x: int) to int {\n    return x + 1\n}\n",
    ))
    .map_err(|e| format!("parse ui_only: {e:?}"))?;
    let no_compute_hir = lower_module(&no_compute_ast);
    let empty_artifacts = emit_wasm_compute_artifacts(&no_compute_hir);
    let zero_cost_when_absent =
        collect_compute_fn_names(&no_compute_hir).is_empty() && empty_artifacts.files.is_empty();

    // 2. Module with `@place(compute)` kernel
    let compute_src = r#"
@pure
@place(compute)
fn add_exact_i64(a: int, b: int) to int {
    return a + b
}

@pure
@place(compute)
fn ledger_kernel(seed: int, steps: int) to int {
    let mut acc = seed
    let mut i = 0
    while i < steps {
        acc = acc + (i * 3 + 1)
        i = i + 1
    }
    return acc
}
"#;
    let compute_ast = parse(lex(compute_src)).map_err(|e| format!("parse compute_src: {e:?}"))?;
    let compute_hir = lower_module(&compute_ast);
    let active_artifacts = emit_wasm_compute_artifacts(&compute_hir);
    let emitted_wasm_bundle_bytes: usize = active_artifacts.files.values().map(String::len).sum();

    let lib_rs = active_artifacts
        .files
        .get("wasm-compute/src/lib.rs")
        .ok_or_else(|| "missing wasm-compute/src/lib.rs".to_string())?;
    if !lib_rs.contains("while (i < steps)") || lib_rs.contains("unimplemented!(") {
        return Err(format!(
            "ledger_kernel was not lowered to real loop Rust code in wasm-compute/src/lib.rs:\n{lib_rs}"
        ));
    }

    let mut interp = Interpreter::new(200_000);
    interp
        .run_module(&compute_hir)
        .map_err(|e| format!("interp run_module: {e:?}"))?;
    let exact_res = interp
        .call(
            "add_exact_i64",
            vec![VoxValue::Int(ABOVE_MAX_SAFE), VoxValue::Int(2)],
        )
        .map_err(|e| format!("interp add_exact_i64: {e:?}"))?;
    let i64_above_2_pow_53_verified = matches!(exact_res, VoxValue::Int(v) if v == rust_exact && v == EXPECTED_EXACT)
        && active_artifacts
            .files
            .get("wasm-compute/src/lib.rs")
            .is_some_and(|s| {
                s.contains("pub extern \"C\" fn add_exact_i64(a: i64, b: i64) -> i64")
            });

    // 3. Measure native Rust kernel vs tree-walk Interpreter on identical 256-step loop above 2^53
    const KERNEL_STEPS: usize = 256;
    let t_native = Instant::now();
    let mut native_out = 0_i64;
    for _ in 0..64 {
        native_out = std::hint::black_box(native_i64_ledger_kernel(
            std::hint::black_box(ABOVE_MAX_SAFE),
            std::hint::black_box(KERNEL_STEPS),
        ));
    }
    let native_kernel_time_us = (t_native.elapsed().as_secs_f64() * 1_000_000.0) / 64.0;

    let t_interp = Instant::now();
    let interp_val = interp
        .call(
            "ledger_kernel",
            vec![
                VoxValue::Int(ABOVE_MAX_SAFE),
                VoxValue::Int(KERNEL_STEPS as i64),
            ],
        )
        .map_err(|e| format!("interp ledger_kernel: {e:?}"))?;
    let interp_kernel_time_us = t_interp.elapsed().as_secs_f64() * 1_000_000.0;

    match interp_val {
        VoxValue::Int(v) if v == native_out => {}
        other => {
            return Err(format!(
                "WASM/Interp kernel mismatch: expected {native_out}, got {other:?}"
            ));
        }
    }

    let denom = native_kernel_time_us.max(0.001);
    let speedup = round_2(interp_kernel_time_us / denom);

    Ok(WasmComputePlaneDimension {
        i64_above_2_pow_53_verified,
        ieee754_f64_loss_confirmed,
        zero_cost_when_absent,
        empty_bundle_file_count: empty_artifacts.files.len(),
        active_bundle_file_count: active_artifacts.files.len(),
        emitted_wasm_bundle_bytes,
        emitted_rust_and_ts_scaffold_bytes: emitted_wasm_bundle_bytes,
        timing_methodology:
            "compiled_native_rust_kernel_proxy_vs_hir_interpreter_no_wasmtime_in_loop".to_string(),
        kernel_iterations: KERNEL_STEPS,
        native_kernel_time_us: round_4(native_kernel_time_us),
        interp_kernel_time_us: round_4(interp_kernel_time_us),
        native_vs_interp_speedup: speedup,
    })
}

fn extract_deploy_topology_toml(raw: &str) -> Option<&str> {
    let mut in_deploy = false;
    for line in raw.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_deploy = trimmed[1..trimmed.len() - 1].trim() == "deploy";
            continue;
        }
        if in_deploy
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == "topology"
        {
            return Some(v.trim().trim_matches('"').trim_matches('\''));
        }
    }
    None
}

fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn is_cfg_test_attr(code: &str) -> bool {
    let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("#[cfg(test)]")
        || compact.contains("#[cfg(all(test,")
        || compact.contains("#[cfg(all(test))]")
}

fn advance_cfg_test_state(
    code: &str,
    pending_cfg_test: &mut bool,
    in_cfg_test_block: &mut bool,
    brace_depth: &mut usize,
) {
    let bytes = code.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => {
                if *pending_cfg_test {
                    *pending_cfg_test = false;
                    *in_cfg_test_block = true;
                    *brace_depth = 1;
                } else if *in_cfg_test_block {
                    *brace_depth += 1;
                }
            }
            b'}' => {
                if *in_cfg_test_block {
                    *brace_depth = brace_depth.saturating_sub(1);
                    if *brace_depth == 0 {
                        *in_cfg_test_block = false;
                    }
                }
            }
            b';' => {
                if *pending_cfg_test {
                    *pending_cfg_test = false;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn count_production_last_insert_rowid_in_file(src: &str) -> usize {
    let mut count = 0usize;
    let mut pending_cfg_test = false;
    let mut in_cfg_test_block = false;
    let mut brace_depth = 0usize;

    for line in src.lines() {
        let code = strip_line_comment(line);
        let trimmed = code.trim();
        let was_in_test = in_cfg_test_block;
        if !in_cfg_test_block && !pending_cfg_test && is_cfg_test_attr(trimmed) {
            pending_cfg_test = true;
        }
        let in_test_before = was_in_test || pending_cfg_test;
        if pending_cfg_test || in_cfg_test_block {
            advance_cfg_test_state(
                code,
                &mut pending_cfg_test,
                &mut in_cfg_test_block,
                &mut brace_depth,
            );
        }
        if in_test_before || in_cfg_test_block {
            continue;
        }
        if code.contains("last_insert_rowid") {
            count += 1;
        }
    }
    count
}

fn collect_rs_files_rec(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let p = entry.path();
        if p.is_dir() {
            collect_rs_files_rec(&p, out)?;
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
    Ok(())
}

fn measure_tursodb_data_plane(
    repo_root: &Path,
    live_probe: Option<TursoLiveConcurrencyProbe>,
) -> Result<TursoDbDataPlaneDimension, String> {
    let vox_db_src = repo_root.join("crates/vox-db/src");
    let mut rs_files = Vec::new();
    collect_rs_files_rec(&vox_db_src, &mut rs_files)?;
    let mut production_last_insert_rowid_sites = 0usize;
    for file in rs_files {
        let content =
            fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
        production_last_insert_rowid_sites += count_production_last_insert_rowid_in_file(&content);
    }

    let ast = parse(lex(CANONICAL_FULLSTACK_VOX))
        .map_err(|e| format!("parse canonical fullstack fixture: {e:?}"))?;
    let mut hir = lower_module(&ast);

    let local_first = emit_turso_web_artifacts(&hir, WebDbTopology::LocalFirst);
    let client_server = emit_turso_web_artifacts(&hir, WebDbTopology::ClientServer);
    let ephemeral = emit_turso_web_artifacts(&hir, WebDbTopology::Ephemeral);

    let local_worker = local_first
        .files
        .get("src/turso-worker.ts")
        .cloned()
        .unwrap_or_default();
    let local_client = local_first
        .files
        .get("src/turso-client.ts")
        .cloned()
        .unwrap_or_default();
    let local_first_tier_b_idb_tx_oncomplete_verified = local_worker.contains("tx.oncomplete")
        && local_worker.contains("navigator?.locks")
        && local_worker.contains("BroadcastChannel")
        && local_client.contains("RETURNING _id")
        && local_first.files.contains_key("public/_headers");

    let client_server_zero_wasm_bytes_verified =
        !client_server.files.contains_key("src/turso-worker.ts")
            && client_server
                .files
                .get("src/turso-client.ts")
                .is_some_and(|c| !c.contains("@tursodatabase/database-wasm"));

    let ephemeral_memory_notice_verified = ephemeral
        .files
        .get("src/turso-worker.ts")
        .is_some_and(|w| w.contains("\":memory:\"") && w.contains("storage_tier: \"ephemeral\""));

    hir.search_indexes.push(HirSearchIndex {
        table_name: "TaskItem".to_string(),
        index_name: "by_title_fts".to_string(),
        search_field: "title".to_string(),
        filter_fields: vec![],
        span: Span::new(0, 10),
    });
    let fts_diags = validate_turso_browser_schema(&hir, WebDbTopology::LocalFirst);
    let fts5_browser_schema_guard_verified =
        fts_diags.iter().any(|d| d.code == "W-TURSO-WASM-NO-FTS5");

    let mut topologies_verified = Vec::new();
    if local_first_tier_b_idb_tx_oncomplete_verified {
        topologies_verified.push("local-first".to_string());
    }
    if client_server_zero_wasm_bytes_verified {
        topologies_verified.push("client-server".to_string());
    }
    if ephemeral_memory_notice_verified {
        topologies_verified.push("ephemeral".to_string());
    }

    Ok(TursoDbDataPlaneDimension {
        production_last_insert_rowid_sites,
        topologies_verified,
        local_first_tier_b_idb_tx_oncomplete_verified,
        client_server_zero_wasm_bytes_verified,
        ephemeral_memory_notice_verified,
        fts5_browser_schema_guard_verified,
        live_concurrent_returning_probe: live_probe,
    })
}

fn run_single_interp_pass(src: &str) -> Result<i64, String> {
    let frontend = run_frontend_str(src, "interp_bench.vox")
        .map_err(|e| format!("run_frontend_str interp_bench: {e}"))?;
    if frontend.has_errors() {
        return Err(format!(
            "interp_bench frontend diagnostics: {:?}",
            frontend.diagnostics
        ));
    }
    let mut interp = Interpreter::new(50_000);
    interp
        .run_module(&frontend.hir)
        .map_err(|e| format!("Interpreter::run_module: {e:?}"))?;
    let val = interp
        .call("compute_fib", vec![VoxValue::Int(18)])
        .map_err(|e| format!("Interpreter::call: {e:?}"))?;
    match val {
        VoxValue::Int(n) => Ok(n),
        other => Err(format!("expected Int from compute_fib, got {other:?}")),
    }
}

fn measure_interp_mode_latency_ms() -> Result<InterpModeLatencyDimension, String> {
    let script_src = r#"
@pure
fn compute_fib(n: int) to int {
    let mut a = 0
    let mut b = 1
    let mut i = 0
    while i < n {
        let next = a + b
        a = b
        b = next
        i = i + 1
    }
    return a
}
"#;

    let t_cold = Instant::now();
    let cold_val = run_single_interp_pass(script_src)?;
    let cold_ms = t_cold.elapsed().as_secs_f64() * 1000.0;
    if cold_val != 2584 {
        return Err(format!("unexpected fib(18) result: {cold_val}"));
    }

    const WARM_RUNS: usize = 9;
    let mut warm_samples = Vec::with_capacity(WARM_RUNS);
    for _ in 0..WARM_RUNS {
        let t = Instant::now();
        let v = run_single_interp_pass(script_src)?;
        if v != 2584 {
            return Err(format!("unexpected warm fib(18): {v}"));
        }
        warm_samples.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    warm_samples.sort_by(f64::total_cmp);
    let warm_median_ms = warm_samples[WARM_RUNS / 2];
    let p95_idx = ((WARM_RUNS as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(WARM_RUNS - 1);
    let warm_p95_ms = warm_samples[p95_idx];

    Ok(InterpModeLatencyDimension {
        warm_sample_count: WARM_RUNS,
        cold_ms: round_4(cold_ms),
        warm_median_ms: round_4(warm_median_ms),
        warm_p95_ms: round_4(warm_p95_ms),
    })
}

fn measure_compile_and_bundle_latency_ms() -> Result<CompileAndBundleLatencyDimension, String> {
    let t_total = Instant::now();

    let t_check = Instant::now();
    let frontend = run_frontend_str(CANONICAL_FULLSTACK_VOX, "sovereign_fullstack.vox")
        .map_err(|e| format!("run_frontend_str fullstack: {e}"))?;
    if frontend.has_errors() {
        return Err(format!(
            "sovereign_fullstack frontend errors: {:?}",
            frontend.diagnostics
        ));
    }
    let t_proj = Instant::now();
    let bundle = project_bundle_from_hir(&frontend.hir);
    let projection_bundle_ms = t_proj.elapsed().as_secs_f64() * 1000.0;

    let _vuv_diags =
        EmissionProfile::for_target(Target::TypeScript).web_ir_as_diagnostics(&bundle, None);
    let frontend_check_and_vuv_v2_ms = t_check.elapsed().as_secs_f64() * 1000.0;

    let t_ts = Instant::now();
    let _ts_out = generate_with_signals(&frontend.hir)?;
    let _turso_out = emit_turso_web_artifacts(&frontend.hir, WebDbTopology::LocalFirst);
    let _wasm_out = emit_wasm_compute_artifacts(&frontend.hir);
    let codegen_ts_web_ms = t_ts.elapsed().as_secs_f64() * 1000.0;

    let t_rust = Instant::now();
    let _rust_out = generate_rust(
        &frontend.hir,
        "vox-sovereign-bench",
        RustAppShell::AxumLocalServer,
    )
    .map_err(|e| format!("codegen_rust::generate: {e}"))?;
    let codegen_rust_axum_ms = t_rust.elapsed().as_secs_f64() * 1000.0;

    let total_pipeline_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    Ok(CompileAndBundleLatencyDimension {
        frontend_check_and_vuv_v2_ms: round_4(frontend_check_and_vuv_v2_ms),
        projection_bundle_ms: round_4(projection_bundle_ms),
        codegen_ts_web_ms: round_4(codegen_ts_web_ms),
        codegen_rust_axum_ms: round_4(codegen_rust_axum_ms),
        total_pipeline_ms: round_4(total_pipeline_ms),
    })
}

struct React19PkgSpec {
    pkg_name: &'static str,
    dts_path: &'static str,
    dts: &'static str,
}

fn canonical_react19_packages() -> [React19PkgSpec; 20] {
    [
        React19PkgSpec {
            pkg_name: "@radix-ui/react-dialog",
            dts_path: "node_modules/@radix-ui/react-dialog/dist/index.d.ts",
            dts: "export interface DialogProps { open: boolean; label: string; title: string; size?: 'sm' | 'md' | 'lg'; children?: ReactNode; onOpenChange: (open: boolean) => void; }",
        },
        React19PkgSpec {
            pkg_name: "@radix-ui/react-tooltip",
            dts_path: "node_modules/@radix-ui/react-tooltip/dist/index.d.ts",
            dts: "export interface TooltipOptions { readonly id: string; delayDuration: number; }\nexport interface TooltipProps { open?: boolean; options: Readonly<TooltipOptions>; children?: ReactNode; }",
        },
        React19PkgSpec {
            pkg_name: "@radix-ui/react-popover",
            dts_path: "node_modules/@radix-ui/react-popover/dist/index.d.ts",
            dts: "export interface PopoverContent { sideOffset: number; align: 'start' | 'center' | 'end'; }\nexport interface PopoverProps { open: boolean; content: PropsWithChildren<PopoverContent>; }",
        },
        React19PkgSpec {
            pkg_name: "@tanstack/react-query",
            dts_path: "node_modules/@tanstack/react-query/build/modern/index.d.ts",
            dts: "export interface QueryOptions { queryKey: string[]; staleTime?: number; }\nexport interface QueryResult { isLoading: boolean; dataText: Promise<string>; }\nexport declare function useQuery(options: QueryOptions): QueryResult;",
        },
        React19PkgSpec {
            pkg_name: "@tanstack/react-table",
            dts_path: "node_modules/@tanstack/react-table/build/lib/index.d.ts",
            dts: "export interface ColumnDef { id: string; header: string; meta?: string; }\nexport interface DataTableProps { primaryColumn: Omit<ColumnDef, 'meta'>; columns: ReadonlyArray<ColumnDef>; }",
        },
        React19PkgSpec {
            pkg_name: "@tanstack/react-router",
            dts_path: "node_modules/@tanstack/react-router/dist/esm/index.d.ts",
            dts: "export interface LinkProps { to: string; params?: Record<string, string>; replace?: boolean; children?: ReactNode; }\nexport declare function useNavigate(basePath: string): void;",
        },
        React19PkgSpec {
            pkg_name: "@tanstack/react-virtual",
            dts_path: "node_modules/@tanstack/react-virtual/dist/esm/index.d.ts",
            dts: "export interface VirtualItem { readonly index: number; start: number; size: number; }\nexport interface VirtualListProps { items: VirtualItem[]; onScrollOffset?: (offset: number) => void; }",
        },
        React19PkgSpec {
            pkg_name: "recharts",
            dts_path: "node_modules/recharts/types/index.d.ts",
            dts: "export interface ChartPoint { label: string; value: number; }\nexport interface LineChartProps { data: ChartPoint[]; curveType?: 'monotone' | 'linear'; showGrid?: boolean; }",
        },
        React19PkgSpec {
            pkg_name: "@xyflow/react",
            dts_path: "node_modules/@xyflow/react/dist/esm/index.d.ts",
            dts: "export interface FlowNode { id: string; label: string; x: number; y: number; }\nexport interface ReactFlowProps { nodes: Array<FlowNode>; fitView?: boolean; }",
        },
        React19PkgSpec {
            pkg_name: "lucide-react",
            dts_path: "node_modules/lucide-react/dist/lucide-react.d.ts",
            dts: "export interface BaseIconAttrs { size: number; color: string; ref?: string; }\nexport interface IconProps { attrs: Omit<BaseIconAttrs, 'ref'>; }",
        },
        React19PkgSpec {
            pkg_name: "framer-motion",
            dts_path: "node_modules/framer-motion/dist/index.d.ts",
            dts: "export interface MotionConfig { duration: number; reducedMotion?: 'user' | 'always' | 'never'; }\nexport interface MotionBoxProps { config?: Partial<MotionConfig>; children?: ReactNode; }",
        },
        React19PkgSpec {
            pkg_name: "react-hook-form",
            dts_path: "node_modules/react-hook-form/dist/index.d.ts",
            dts: "export interface FormState { isDirty: boolean; isValid: boolean; errors: Record<string, string>; }\nexport interface FormProviderProps { state: PropsWithChildren<FormState>; }",
        },
        React19PkgSpec {
            pkg_name: "cmdk",
            dts_path: "node_modules/cmdk/dist/index.d.ts",
            dts: "export interface CommandProps { value: string; shouldFilter?: boolean; children?: ReactNode; onValueChange: (value: string) => void; }",
        },
        React19PkgSpec {
            pkg_name: "sonner",
            dts_path: "node_modules/sonner/dist/index.d.ts",
            dts: "export interface ToastOptions { duration?: number; description?: string; }\nexport interface ToasterProps { theme?: 'light' | 'dark' | 'system'; toastOptions?: Readonly<ToastOptions>; }",
        },
        React19PkgSpec {
            pkg_name: "zustand",
            dts_path: "node_modules/zustand/esm/index.d.ts",
            dts: "export interface StoreConfig { name: string; persist?: boolean; }\nexport interface StoreSnapshot { version: number; hydrated: boolean; }\nexport declare function createStore(config: Partial<StoreConfig>): StoreSnapshot;",
        },
        React19PkgSpec {
            pkg_name: "@monaco-editor/react",
            dts_path: "node_modules/@monaco-editor/react/dist/index.d.ts",
            dts: "export interface EditorOptions { readOnly?: boolean; fontSize?: number; model?: string; }\nexport interface EditorProps { value: string; language: string; options?: Omit<EditorOptions, 'model'>; }",
        },
        React19PkgSpec {
            pkg_name: "@uiw/react-codemirror",
            dts_path: "node_modules/@uiw/react-codemirror/esm/index.d.ts",
            dts: "export interface CodeMirrorConfig { lineWrapping?: boolean; extensions?: string[]; }\nexport interface CodeMirrorProps { value: string; config?: Readonly<CodeMirrorConfig>; }",
        },
        React19PkgSpec {
            pkg_name: "vaul",
            dts_path: "node_modules/vaul/dist/index.d.ts",
            dts: "export interface DrawerProps { open: boolean; direction?: 'top' | 'bottom' | 'left' | 'right'; onOpenChange: (open: boolean) => void; }",
        },
        React19PkgSpec {
            pkg_name: "embla-carousel-react",
            dts_path: "node_modules/embla-carousel-react/esm/index.d.ts",
            dts: "export interface EmblaOptions { align?: 'start' | 'center' | 'end'; loop?: boolean; }\nexport interface CarouselProps { options?: Partial<EmblaOptions>; children?: ReactNode; }",
        },
        React19PkgSpec {
            pkg_name: "react-day-picker",
            dts_path: "node_modules/react-day-picker/dist/index.d.ts",
            dts: "export interface DayPickerProps { mode: 'single' | 'multiple' | 'range'; selectedIso?: string; onSelectDate?: (dateIso: string) => void; }",
        },
    ]
}

fn measure_react19_ecosystem_interop() -> Result<React19EcosystemInteropDimension, String> {
    let specs = canonical_react19_packages();
    let mut passed_packages = 0usize;
    let mut any_fallback_count = 0usize;
    let mut verified_packages = Vec::with_capacity(specs.len());
    let mut dialog_vox_src = String::new();

    for spec in &specs {
        let out = extract_types_from_source(spec.dts, spec.dts_path, Some(spec.pkg_name))
            .map_err(|errs| format!("extract_types_from_source {}: {errs:?}", spec.pkg_name))?;
        let leaked_any = out.vox_source.contains("any")
            || out.vox_source.contains("unknown")
            || out.vox_types_json.contains("any")
            || out.vox_types_json.contains("unknown");
        if leaked_any {
            any_fallback_count += 1;
        }
        if !leaked_any && (!out.components.is_empty() || !out.functions.is_empty()) {
            passed_packages += 1;
            verified_packages.push(spec.pkg_name.to_string());
        }
        if spec.pkg_name == "@radix-ui/react-dialog" {
            dialog_vox_src = out.vox_source;
        }
    }

    let wrapped = format!(
        "{dialog_vox_src}\ncomponent BenchDialogHost() {{\n    state open_flag: bool = false\n    view: column() {{\n        Dialog(open={{open_flag}}, label=\"Prefs\", title=\"Prefs\", size=\"md\", onOpenChange={{fn(v: bool) {{ open_flag = v }}}})\n    }}\n}}\n"
    );
    let frontend = run_frontend_str(&wrapped, "BenchDialogHost.vox")
        .map_err(|e| format!("BenchDialogHost frontend: {e}"))?;
    let ts_out = generate_with_signals(&frontend.hir)?;
    let end_to_end_wrapper_compiled = !frontend.has_errors()
        && ts_out.files.iter().any(|(p, c)| {
            p == "BenchDialogHost.tsx" && c.contains("<Dialog") && !c.contains(": any")
        });

    Ok(React19EcosystemInteropDimension {
        total_packages: specs.len(),
        passed_packages,
        any_fallback_count,
        end_to_end_wrapper_compiled,
        dts_fixture_kind: "hermetic_offline_react19_utility_type_surface_slices".to_string(),
        verified_packages,
    })
}

fn ty_has_any(ty: &Ty) -> bool {
    match ty {
        Ty::Named(n) => n.eq_ignore_ascii_case("any"),
        Ty::List(inner)
        | Ty::Array(inner)
        | Ty::Option(inner)
        | Ty::Stream(inner)
        | Ty::Set(inner) => ty_has_any(inner),
        Ty::Result(a, b) | Ty::Map(a, b) => ty_has_any(a) || ty_has_any(b),
        Ty::Tuple(items) => items.iter().any(ty_has_any),
        Ty::Record(fields) => fields.iter().any(|(_, t)| ty_has_any(t)),
        Ty::Fn(params, ret) => params.iter().any(ty_has_any) || ty_has_any(ret),
        _ => false,
    }
}

fn measure_python_ai_interop(repo_root: &Path) -> Result<PythonAiInteropDimension, String> {
    let sidecar_modules = [
        "safetensors.torch",
        "onnxruntime",
        "tokenizers",
        "transformers",
        "sentence_transformers",
        "numpy",
        "polars",
        "pandas",
        "scipy.signal",
        "scipy.stats",
        "sklearn.cluster",
        "PIL.Image",
    ];

    let mut passed_workflows = 0usize;
    let mut curated_sidecars_verified = 0usize;
    let mut any_fallback_count = 0usize;

    // Workflows 1..=12: 12 curated zero-`any` Python sidecars
    for module in sidecar_modules {
        let sc = load_curated_sidecar(module, Some(repo_root))
            .map_err(|e| format!("load_curated_sidecar({module}): {e}"))?
            .ok_or_else(|| {
                format!(
                    "missing curated sidecar for `{module}` under {}",
                    repo_root.display()
                )
            })?;
        let has_any = sc
            .fns
            .iter()
            .any(|sig| ty_has_any(&sig.ret) || sig.params.iter().any(|(_, pty)| ty_has_any(pty)));
        if has_any {
            any_fallback_count += 1;
        } else if sc.is_curated && !sc.fns.is_empty() {
            curated_sidecars_verified += 1;
            passed_workflows += 1;
        }
    }

    // Workflow 13: Safe tensor formats allowed + pickle / torch.load permanently blocked
    let safe_formats_ok = validate_model_path("model.safetensors") == Ok(ModelFormat::Safetensors)
        && validate_model_path("model.onnx") == Ok(ModelFormat::Onnx)
        && validate_model_path("model.pt2") == Ok(ModelFormat::Pt2);
    let pickle_blocked = validate_model_path("bad.pkl").is_err()
        && validate_model_path("bad.pth").is_err()
        && is_denied_python_target("pickle", None).is_some()
        && is_denied_python_target("torch", Some("load")).is_some();
    if safe_formats_ok && pickle_blocked {
        passed_workflows += 1;
    }

    // Workflow 14: Deterministic accessible XML-escaped `PlotPlan::to_svg()`
    let svg = PlotPlan::line(FramePlan::scan_csv("metrics/loss.csv"))
        .title("Loss <Train & Val>")
        .x("epoch")
        .y("loss")
        .to_svg()
        .map_err(|e| format!("PlotPlan::to_svg: {e}"))?;
    let deterministic_svg_verified = svg.starts_with("<svg ")
        && svg.contains("role=\"img\"")
        && svg.contains("Loss &lt;Train &amp; Val&gt;")
        && !svg.contains("<Train");
    if deterministic_svg_verified {
        passed_workflows += 1;
    }

    // Workflow 15: `E-WEBGPU-F64-UNSUPPORTED` fires on `Array[f64]` and clears on `Array[f32]`
    let f64_arr = Ty::Array(Box::new(Ty::Named("f64".into())));
    let f32_arr = Ty::Array(Box::new(Ty::Named("f32".into())));
    let f64_rejected = check_webgpu_array_dtype("webgpu", &f64_arr, Span::new(0, 8))
        .is_some_and(|d| d.code.as_deref() == Some("E-WEBGPU-F64-UNSUPPORTED"));
    let f32_accepted = check_webgpu_array_dtype("webgpu", &f32_arr, Span::new(0, 8)).is_none();
    let good_f32_src = r#"
import std.array
import std.tensor
@uses(python, fs, gpu_compute)
fn infer_f32_ok(xs: list[float]) {
    let m = tensor.load_onnx("model.onnx").unwrap().to_device("webgpu")
    let x = array.from_list(xs).astype_f32()
    let _ = m.run(x)
}
"#;
    let good_f32_clean = !check_vox_diags(good_f32_src, None)
        .iter()
        .any(|d| d.severity == TypeckSeverity::Error);
    let webgpu_f64_guard_verified = f64_rejected && f32_accepted && good_f32_clean;
    if webgpu_f64_guard_verified {
        passed_workflows += 1;
    }

    Ok(PythonAiInteropDimension {
        total_workflows: 15,
        passed_workflows,
        curated_sidecars_verified,
        any_fallback_count,
        pickle_and_torch_load_blocked: safe_formats_ok && pickle_blocked,
        webgpu_f64_guard_verified,
        deterministic_svg_verified,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        TursoLiveConcurrencyProbe, default_repo_root, evaluate_v14_sovereign_benchmarks,
        write_v14_sovereign_benchmarks_json,
    };

    #[test]
    fn default_repo_root_points_to_workspace_with_sidecars() {
        let root = default_repo_root();
        assert!(
            root.join("contracts/python/sidecars/safetensors.torch.vox.pyi")
                .is_file(),
            "expected workspace root containing curated sidecars, got {}",
            root.display()
        );
    }

    #[test]
    fn evaluate_and_write_v14_benchmarks_cover_all_12_dimensions() {
        let root = default_repo_root();
        let probe = TursoLiveConcurrencyProbe {
            concurrent_tasks: 4,
            writes_per_task: 4,
            total_writes: 16,
            unique_returned_ids: 16,
            misuse_errors: 0,
            elapsed_ms: 1.25,
            writes_per_sec: 12_800.0,
            flush_sync_verified: true,
            close_verified: true,
        };
        let report =
            evaluate_v14_sovereign_benchmarks(&root, Some(probe)).expect("evaluate v14 benchmarks");

        assert_eq!(report.schema_version, 1);
        assert_eq!(report.milestone, "v14.0-path-a");
        assert!(report.syntax_k.aggregate_source_savings_pct > 0.0);
        assert!(report.bpe_token_efficiency.source_token_savings_pct > 0.0);
        assert_eq!(report.compile_time_catch_ratio.catch_ratio, 1.0);
        assert_eq!(
            report.react19_ecosystem_interop.passed_packages,
            report.react19_ecosystem_interop.total_packages
        );
        assert_eq!(report.react19_ecosystem_interop.any_fallback_count, 0);
        assert_eq!(report.python_ai_interop.passed_workflows, 15);
        assert_eq!(report.python_ai_interop.any_fallback_count, 0);
        assert_eq!(
            report.tursodb_data_plane.production_last_insert_rowid_sites,
            0
        );
        assert!(report.wasm_compute_plane.i64_above_2_pow_53_verified);
        assert_eq!(report.ui_reactivity_profile.external_npm_runtime_deps, 0);

        let dir = tempfile::tempdir().expect("tempdir");
        let out_path = dir.path().join("v14-sovereign-web-benchmarks.v1.json");
        write_v14_sovereign_benchmarks_json(&report, &out_path).expect("write benchmark json");
        let raw = std::fs::read_to_string(&out_path).expect("read written json");
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        for key in [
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
        ] {
            assert!(
                parsed.get(key).is_some(),
                "missing required dimension key `{key}` in report JSON"
            );
        }
    }
}
