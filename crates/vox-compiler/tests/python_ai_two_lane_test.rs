//! Phase 784 (P784-01..04): Two-Lane Python AI Engine 15-workflow verification suite.
//!
//! Covers all 15 canonical Python AI / data workflows:
//! - Workflows 1–7: 7 curated zero-`any` AI `.vox.pyi` sidecars (`safetensors.torch`,
//!   `onnxruntime`, `tokenizers`, `transformers`, `sentence_transformers`, `numpy`, `polars`).
//! - Workflows 8–12: 5 existing curated `.vox.pyi` sidecars (`pandas`, `scipy.signal`,
//!   `scipy.stats`, `sklearn.cluster`, `PIL.Image`).
//! - Workflow 13: Safe tensor loaders (`load_safetensors`, `load_onnx`, `.pt2`) allowed while
//!   `.pt`/`.pth`/`.pkl`/`.pickle`/`pickle`/`torch.load` remain permanently rejected.
//! - Workflow 14: Deterministic, accessible, XML-escaped `PlotPlan::to_svg()` & `std.plot.to_svg()`.
//! - Workflow 15: Compile-time `E-WEBGPU-F64-UNSUPPORTED` guard on `Array[f64]` targeting `"webgpu"`,
//!   clearing cleanly on `Array[f32]` via `.astype_f32()` / `.astype(f32)`.

use std::path::{Path, PathBuf};

use vox_compiler::ast::span::Span;
use vox_compiler::eval::frame_plan::FramePlan;
use vox_compiler::eval::plot_plan::{PlotPlan, plot_worker_calls};
use vox_compiler::eval::tensor_model::{ModelFormat, validate_model_path};
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;
use vox_compiler::python_escape_support::{
    PySidecar, check_webgpu_array_dtype, is_denied_python_target, load_curated_sidecar,
    load_sidecar_file,
};
use vox_compiler::typeck::diagnostics::{Diagnostic, TypeckSeverity};
use vox_compiler::typeck::ty::Ty;
use vox_compiler::typeck::typecheck_hir_module_with_path;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn sidecars_dir() -> PathBuf {
    repo_root().join("contracts/python/sidecars")
}

fn check_vox(src: &str, path: Option<&Path>) -> Vec<Diagnostic> {
    let module = parse(lex(src)).unwrap_or_else(|e| panic!("parse failed for `{src}`: {e:?}"));
    let mut hir = lower_module(&module);
    typecheck_hir_module_with_path(src, &mut hir, path)
}

fn errors_of(diags: &[Diagnostic]) -> Vec<Diagnostic> {
    diags
        .iter()
        .filter(|d| d.severity == TypeckSeverity::Error)
        .cloned()
        .collect()
}

fn ty_contains_any(ty: &Ty) -> bool {
    match ty {
        Ty::Named(name) => name.eq_ignore_ascii_case("any"),
        Ty::List(inner)
        | Ty::Array(inner)
        | Ty::Option(inner)
        | Ty::Stream(inner)
        | Ty::Set(inner) => ty_contains_any(inner),
        Ty::Result(ok, err) | Ty::Map(ok, err) => ty_contains_any(ok) || ty_contains_any(err),
        Ty::Tuple(items) => items.iter().any(ty_contains_any),
        Ty::Record(fields) => fields.iter().any(|(_, t)| ty_contains_any(t)),
        Ty::Fn(params, ret) => params.iter().any(ty_contains_any) || ty_contains_any(ret),
        _ => false,
    }
}

fn assert_curated_sidecar_workflow(module: &str, expected_fns: &[&str]) -> PySidecar {
    let path = sidecars_dir().join(format!("{module}.vox.pyi"));
    assert!(
        path.is_file(),
        "expected curated sidecar file to exist at {}",
        path.display()
    );
    let sidecar = load_sidecar_file(module, &path)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()));
    assert_eq!(sidecar.module, module);
    assert!(sidecar.is_curated);
    assert!(
        !sidecar.fns.is_empty(),
        "sidecar `{module}` must declare at least one typed function"
    );
    for sig in &sidecar.fns {
        assert!(!sig.name.is_empty(), "empty fn name in `{module}`");
        assert!(
            !ty_contains_any(&sig.ret),
            "`{module}.{}` return type must not contain `any`: {:?}",
            sig.name,
            sig.ret
        );
        for (pname, pty) in &sig.params {
            assert!(
                !ty_contains_any(pty),
                "`{module}.{}` param `{pname}` must not contain `any`: {:?}",
                sig.name,
                pty
            );
        }
    }
    for expected in expected_fns {
        assert!(
            sidecar.fns.iter().any(|f| f.name == *expected),
            "sidecar `{module}` missing expected fn `{expected}`"
        );
    }

    let resolved = load_curated_sidecar(module, Some(&repo_root()))
        .unwrap_or_else(|e| panic!("load_curated_sidecar({module}) failed: {e}"))
        .unwrap_or_else(|| panic!("load_curated_sidecar({module}) returned None"));
    assert_eq!(resolved.fns, sidecar.fns);
    sidecar
}

// ── Workflows 1–7: 7 new curated zero-`any` AI `.vox.pyi` sidecars ──────────

#[test]
fn workflow_01_safetensors_torch_sidecar() {
    let sc = assert_curated_sidecar_workflow("safetensors.torch", &["load_file", "save_file"]);
    assert!(sc.fns.len() >= 2);
    let src = "import py st from \"safetensors.torch\"\n@uses(python)\nfn load_weights(p: str) {\n    let _ = st.load_file(p, \"cpu\")\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "safetensors.torch call errors: {errs:?}");
}

#[test]
fn workflow_02_onnxruntime_sidecar() {
    let sc = assert_curated_sidecar_workflow("onnxruntime", &["run_session", "list_providers"]);
    assert!(sc.fns.len() >= 2);
    let src = "import py ort from \"onnxruntime\"\n@uses(python)\nfn providers() to list[str] {\n    return ort.list_providers()\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "onnxruntime call errors: {errs:?}");
}

#[test]
fn workflow_03_tokenizers_sidecar() {
    let sc = assert_curated_sidecar_workflow(
        "tokenizers",
        &["encode_ids", "decode_ids", "count_tokens"],
    );
    assert!(sc.fns.len() >= 3);
    let src = "import py tok from \"tokenizers\"\n@uses(python)\nfn count(path: str, text: str) to int {\n    return tok.count_tokens(path, text)\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "tokenizers call errors: {errs:?}");
}

#[test]
fn workflow_04_transformers_sidecar() {
    let sc = assert_curated_sidecar_workflow(
        "transformers",
        &["embed_texts", "generate_text", "classify_text"],
    );
    assert!(sc.fns.len() >= 3);
    let src = "import py hf from \"transformers\"\n@uses(python)\nfn gen(model: str, prompt: str) to str {\n    return hf.generate_text(model, prompt, 64)\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "transformers call errors: {errs:?}");
}

#[test]
fn workflow_05_sentence_transformers_sidecar() {
    let sc = assert_curated_sidecar_workflow(
        "sentence_transformers",
        &["encode_sentences", "cosine_similarity"],
    );
    assert!(sc.fns.len() >= 2);
    let src = "import py st from \"sentence_transformers\"\n@uses(python)\nfn sim(a: list[float], b: list[float]) to float {\n    return st.cosine_similarity(a, b)\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(
        errs.is_empty(),
        "sentence_transformers call errors: {errs:?}"
    );
}

#[test]
fn workflow_06_numpy_sidecar() {
    let sc =
        assert_curated_sidecar_workflow("numpy", &["matmul_f32", "l2_normalize", "quantize_int8"]);
    assert!(sc.fns.len() >= 3);
    let src = "import py np from \"numpy\"\n@uses(python)\nfn norm(xs: list[float]) to list[float] {\n    return np.l2_normalize(xs)\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "numpy call errors: {errs:?}");
}

#[test]
fn workflow_07_polars_sidecar() {
    let sc = assert_curated_sidecar_workflow("polars", &["scan_parquet_summary", "filter_top_k"]);
    assert!(sc.fns.len() >= 2);
    let src = "import py pl from \"polars\"\n@uses(python)\nfn summary(path: str) {\n    let _ = pl.scan_parquet_summary(path)\n}\n";
    let errs = errors_of(&check_vox(src, Some(&repo_root())));
    assert!(errs.is_empty(), "polars call errors: {errs:?}");
}

// ── Workflows 8–12: 5 existing curated `.vox.pyi` sidecars ──────────────────

#[test]
fn workflow_08_pandas_sidecar() {
    assert_curated_sidecar_workflow("pandas", &["read_csv_columns", "read_csv_row_count"]);
}

#[test]
fn workflow_09_scipy_signal_sidecar() {
    assert_curated_sidecar_workflow("scipy.signal", &["welch", "periodogram"]);
}

#[test]
fn workflow_10_scipy_stats_sidecar() {
    assert_curated_sidecar_workflow("scipy.stats", &["zscore", "pearsonr"]);
}

#[test]
fn workflow_11_sklearn_cluster_sidecar() {
    assert_curated_sidecar_workflow("sklearn.cluster", &["kmeans_labels", "dbscan_labels"]);
}

#[test]
fn workflow_12_pil_image_sidecar() {
    assert_curated_sidecar_workflow("PIL.Image", &["image_size", "image_mode"]);
}

// ── Workflow 13: Safe tensor formats allowed; pickle / torch.load denied ────

#[test]
fn workflow_13_tensor_safe_formats_and_pickle_ban() {
    assert_eq!(
        validate_model_path("weights/model.safetensors"),
        Ok(ModelFormat::Safetensors)
    );
    assert_eq!(
        validate_model_path("weights/model.onnx"),
        Ok(ModelFormat::Onnx)
    );
    assert_eq!(
        validate_model_path("weights/model.pt2"),
        Ok(ModelFormat::Pt2)
    );

    for denied_path in ["weights.pkl", "weights.pickle", "weights.pt", "weights.pth"] {
        let err = validate_model_path(denied_path).expect_err("pickle path must be rejected");
        assert!(
            err.contains("pickle archives are denied"),
            "unexpected error for {denied_path}: {err}"
        );
    }

    let pkl_hint = is_denied_python_target("pickle", None).expect("pickle denied");
    assert!(pkl_hint.contains("std.tensor.load_safetensors"));
    assert!(pkl_hint.contains("std.tensor.load_onnx"));
    assert!(pkl_hint.contains("std.tensor.load_exported"));

    let torch_hint = is_denied_python_target("torch", Some("load")).expect("torch.load denied");
    assert!(torch_hint.contains("std.tensor.load_safetensors"));
    assert!(torch_hint.contains("std.tensor.load_onnx"));
    assert!(torch_hint.contains("std.tensor.load_exported"));

    let safe_src = r#"
import std.tensor
@uses(python, fs)
fn load_all() {
    let _a = tensor.load_safetensors("model.safetensors")
    let _b = tensor.load_onnx("model.onnx")
    let _c = tensor.load_exported("model.pt2")
}
"#;
    let safe_errs = errors_of(&check_vox(safe_src, None));
    assert!(
        safe_errs.is_empty(),
        "safe tensor loaders must typecheck cleanly: {safe_errs:?}"
    );

    // `load_safetensors` and `load_onnx` must enforce `uses python` + `uses fs` capability checks.
    for missing_caps_src in [
        "import std.tensor\nfn bad() { let _ = tensor.load_safetensors(\"model.safetensors\") }",
        "import std.tensor\n@uses(python)\nfn bad_no_fs() { let _ = tensor.load_onnx(\"model.onnx\") }",
        "import std.tensor\n@uses(fs)\nfn bad_no_py() { let _ = tensor.load_safetensors(\"model.safetensors\") }",
    ] {
        let errs = errors_of(&check_vox(missing_caps_src, None));
        assert!(
            errs.iter()
                .any(|e| e.message.contains("requires `uses python` and `uses fs`")),
            "expected `uses python` + `uses fs` error for `{missing_caps_src}`, got: {errs:?}"
        );
    }

    for bad_src in [
        "import py p from \"pickle\"\nfn main() { }",
        "import py t from \"torch\"\n@uses(python_unverified)\nfn main() { let _ = t.load(\"bad.pth\") }",
    ] {
        let errs = errors_of(&check_vox(bad_src, None));
        assert!(
            errs.iter().any(|e| e.message.contains("Denied tier")),
            "expected Denied tier error for `{bad_src}`, got: {errs:?}"
        );
    }
}

// ── Workflow 14: PlotPlan::to_svg() deterministic + accessible + escaped + real data ────

#[test]
fn workflow_14_plot_plan_to_svg_deterministic_and_escaped() {
    let before = plot_worker_calls();
    let frame = FramePlan::scan_csv("metrics/loss.csv");
    let svg = PlotPlan::line(frame.clone())
        .title("Loss")
        .x("epoch")
        .y("loss")
        .to_svg()
        .expect("PlotPlan::line to_svg");

    assert!(svg.starts_with("<svg "), "svg prefix: {svg}");
    assert!(svg.ends_with("</svg>\n"), "svg suffix: {svg}");
    assert!(svg.contains("viewBox=\"0 0 640 360\""));
    assert!(svg.contains("role=\"img\""));
    assert!(svg.contains("data-mode=\"skeleton\""));
    assert!(svg.contains("<title>Loss</title>"));
    assert!(svg.contains(">epoch</text>"));
    assert!(svg.contains(">loss</text>"));
    assert_eq!(plot_worker_calls(), before);

    let escaped = PlotPlan::line(frame)
        .title("Loss <Train & Val> \"run\"")
        .x("epoch<0>")
        .y("loss&std")
        .to_svg()
        .expect("escaped svg");
    assert!(escaped.contains("Loss &lt;Train &amp; Val&gt; &quot;run&quot;"));
    assert!(escaped.contains("epoch&lt;0&gt;"));
    assert!(escaped.contains("loss&amp;std"));
    assert!(!escaped.contains("<Train"));

    let vox_src = r#"
import std.frame
import std.plot
@uses(python, fs)
fn render_chart() to Result[str, str] {
    let rows = frame.scan_csv("metrics/loss.csv")
    return plot.line(rows).title("Loss").x("epoch").y("loss").to_svg()
}
"#;
    let errs = errors_of(&check_vox(vox_src, None));
    assert!(
        errs.is_empty(),
        "std.plot.to_svg typecheck errors: {errs:?}"
    );
}

// ── Workflow 15: E-WEBGPU-F64-UNSUPPORTED fires on f64, clears on f32 ───────

#[test]
fn workflow_15_webgpu_f64_unsupported_and_f32_clears() {
    let f64_arr = Ty::Array(Box::new(Ty::Named("f64".into())));
    let f32_arr = Ty::Array(Box::new(Ty::Named("f32".into())));
    let span = Span::new(0, 12);

    let helper_diag = check_webgpu_array_dtype("webgpu", &f64_arr, span)
        .expect("direct helper must reject Array[f64] on webgpu");
    assert_eq!(
        helper_diag.code.as_deref(),
        Some("E-WEBGPU-F64-UNSUPPORTED")
    );
    assert!(
        check_webgpu_array_dtype("webgpu", &f32_arr, span).is_none(),
        "direct helper must accept Array[f32] on webgpu"
    );

    // Chained `to_device("webgpu").run(x)` with `Array[f64]` triggers `E-WEBGPU-F64-UNSUPPORTED`.
    let bad_chained = r#"
import std.array
import std.tensor
@uses(python, fs, gpu_compute)
fn infer_bad(xs: list[float]) {
    let x = array.from_list(xs)
    let _ = tensor.load_onnx("model.onnx").unwrap().to_device("webgpu").run(x)
}
"#;
    let bad_diags = check_vox(bad_chained, None);
    let bad_errs = errors_of(&bad_diags);
    assert!(
        bad_errs
            .iter()
            .any(|d| d.code.as_deref() == Some("E-WEBGPU-F64-UNSUPPORTED")),
        "expected E-WEBGPU-F64-UNSUPPORTED on Array[f64] targeting webgpu, got: {bad_errs:?}"
    );

    // Variable-bound `.to_device("webgpu")` under `@uses(python, fs)` (without `@uses(gpu_compute)`)
    // must ALSO track the WebGPU target device across the `let` binding and emit `E-WEBGPU-F64-UNSUPPORTED`.
    let bad_bound = r#"
import std.array
import std.tensor
@uses(python, fs)
fn infer_bound_bad(xs: list[float]) {
    let m = tensor.load_safetensors("weights.safetensors").unwrap().to_device("webgpu")
    let x = array.from_list(xs)
    let _ = m.run(x)
}
"#;
    let bound_errs = errors_of(&check_vox(bad_bound, None));
    assert!(
        bound_errs
            .iter()
            .any(|d| d.code.as_deref() == Some("E-WEBGPU-F64-UNSUPPORTED")),
        "expected E-WEBGPU-F64-UNSUPPORTED on variable-bound webgpu model, got: {bound_errs:?}"
    );

    // Default-CPU model inside `@uses(python, fs, gpu_compute)` must NOT false-positive `E-WEBGPU-F64-UNSUPPORTED`.
    let cpu_in_gpu_fn = r#"
import std.array
import std.tensor
@uses(python, fs, gpu_compute)
fn infer_cpu_ok(xs: list[float]) {
    let m = tensor.load_safetensors("weights.safetensors").unwrap()
    let x = array.from_list(xs)
    let _ = m.run(x)
}
"#;
    let cpu_errs = errors_of(&check_vox(cpu_in_gpu_fn, None));
    assert!(
        cpu_errs.is_empty(),
        "default-CPU model inside @uses(gpu_compute) must not false-positive: {cpu_errs:?}"
    );

    // Casting with `.astype_f32()` or `.astype(f32)` clears the diagnostic completely.
    let good_f32 = r#"
import std.array
import std.tensor
@uses(python, fs, gpu_compute)
fn infer_good(xs: list[float]) {
    let m = tensor.load_onnx("model.onnx").unwrap().to_device("webgpu")
    let x1 = array.from_list(xs).astype_f32()
    let x2 = array.from_list(xs).astype(f32)
    let _ = m.run(x1)
    let _ = m.run(x2)
}
"#;
    let good_errs = errors_of(&check_vox(good_f32, None));
    assert!(
        good_errs.is_empty(),
        "Array[f32] targeting webgpu must clear E-WEBGPU-F64-UNSUPPORTED, got: {good_errs:?}"
    );
}

#[test]
fn runtime_interp_wires_load_safetensors_load_onnx_astype_f32_and_data_driven_to_svg() {
    use vox_compiler::eval::Interpreter;
    use vox_compiler::eval::caps::CapabilitySet;
    use vox_compiler::eval::value::VoxValue;

    let dir = tempfile::tempdir().expect("tempdir");
    let st_path = dir.path().join("weights.safetensors");
    let onnx_path = dir.path().join("encoder.onnx");
    let pkl_path = dir.path().join("evil.safetensors");
    let csv_path = dir.path().join("metrics.csv");

    // Non-pickle SafeTensors & ONNX headers vs disguised pickle magic byte 0x80
    std::fs::write(&st_path, b"\x08\x00\x00\x00\x00\x00\x00\x00{}").expect("write safetensors");
    std::fs::write(&onnx_path, b"\x08\x07\x12\x04vox1").expect("write onnx");
    std::fs::write(&pkl_path, b"\x80\x04\x95\x00").expect("write disguised pickle");
    std::fs::write(&csv_path, "step,val\n1,12.0\n2,36.0\n3,24.0\n").expect("write csv");

    let src = r#"
import std.array
import std.frame
import std.plot
import std.tensor

@uses(python, fs)
fn verify_runtime(st_file: str, onnx_file: str, pkl_file: str, csv_file: str) to str {
    let m1 = tensor.load_safetensors(st_file).unwrap().to_device("webgpu")
    let m2 = tensor.load_onnx(onnx_file).unwrap()
    let bad_pkl = tensor.load_safetensors(pkl_file)
    let pkl_rejected = match bad_pkl {
        Ok(_) => false
        Error(_) => true
    }
    let arr = array.from_list([1.0, 2.0, 3.0]).astype_f32()
    let _ = arr
    let svg = plot.line(frame.scan_csv(csv_file)).title("Metrics").x("step").y("val").to_svg().unwrap()
    if m1.device() is "webgpu" and m2.device() is "cpu" and pkl_rejected {
        return svg
    }
    return "FAIL"
}
"#;
    let ast = parse(lex(src)).expect("parse verify_runtime");
    let hir = lower_module(&ast);

    let mut interp = Interpreter::new(50_000);
    interp.caps = CapabilitySet::developer_default();
    interp.run_module(&hir).expect("run_module");
    let out = interp
        .call(
            "verify_runtime",
            vec![
                VoxValue::Str(st_path.to_string_lossy().into_owned().into()),
                VoxValue::Str(onnx_path.to_string_lossy().into_owned().into()),
                VoxValue::Str(pkl_path.to_string_lossy().into_owned().into()),
                VoxValue::Str(csv_path.to_string_lossy().into_owned().into()),
            ],
        )
        .expect("call verify_runtime");

    let VoxValue::Str(svg) = out else {
        panic!("expected SVG string, got {out:?}");
    };
    assert!(
        svg.contains("data-mode=\"data\""),
        "expected data-driven SVG: {svg}"
    );
    assert!(svg.contains("<title>Metrics</title>"), "{svg}");
}
