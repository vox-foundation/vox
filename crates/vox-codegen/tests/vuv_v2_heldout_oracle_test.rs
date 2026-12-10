//! Verifies that every `.vox` reference solution in `mens/data/vuv_v2_bench/items.v1.jsonl`
//! lowers cleanly to WebIR and passes `validate_web_ir_with_metrics` with zero blocking diagnostics (`SPOKE-02`).

use std::path::Path;

use vox_codegen::web_ir::lower::lower_hir_to_web_ir_with_summary;
use vox_codegen::web_ir::validate::{is_advisory_diagnostic, validate_web_ir_with_metrics};
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::lex;
use vox_compiler::parser::parse;

#[test]
fn vuv_v2_heldout_bench_passes_web_ir_validation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let path = root.join("mens/data/vuv_v2_bench/items.v1.jsonl");
    let raw = std::fs::read_to_string(&path).expect("read mens/data/vuv_v2_bench/items.v1.jsonl");

    let mut count = 0usize;
    let mut failures = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: serde_json::Value = serde_json::from_str(trimmed)
            .unwrap_or_else(|e| panic!("invalid JSON line {}: {e}", idx + 1));
        let id = val["id"].as_str().unwrap_or("unknown");
        let code = val["reference"].as_str().expect("reference field");
        let ast = parse(lex(code)).unwrap_or_else(|e| panic!("{id}: parse failed: {e:?}"));
        let hir = lower_module(&ast);
        let (web_ir, _) = lower_hir_to_web_ir_with_summary(&hir);
        let (diags, _) = validate_web_ir_with_metrics(&web_ir);
        let blocking: Vec<String> = diags
            .into_iter()
            .filter(|d| !is_advisory_diagnostic(d))
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        if !blocking.is_empty() {
            failures.push(format!("{id}: {}", blocking.join(" | ")));
        }
        count += 1;
    }

    assert!(
        count >= 60,
        "expected >= 60 vuv_v2_bench items, got {count}"
    );

    let poly_path = root.join("mens/data/polyglot_ui_interop_bench/items.v1.jsonl");
    let poly_raw = std::fs::read_to_string(&poly_path)
        .expect("read mens/data/polyglot_ui_interop_bench/items.v1.jsonl");
    let mut lift_count = 0usize;
    for (idx, line) in poly_raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: serde_json::Value = serde_json::from_str(trimmed)
            .unwrap_or_else(|e| panic!("invalid JSON line {}: {e}", idx + 1));
        if val["family"].as_str() != Some("ui_to_vox_lift") {
            continue;
        }
        let id = val["id"].as_str().unwrap_or("unknown");
        let code = val["reference"].as_str().expect("reference field");
        let ast = parse(lex(code)).unwrap_or_else(|e| panic!("{id}: parse failed: {e:?}"));
        let hir = lower_module(&ast);
        let (web_ir, _) = lower_hir_to_web_ir_with_summary(&hir);
        let (diags, _) = validate_web_ir_with_metrics(&web_ir);
        let blocking: Vec<String> = diags
            .into_iter()
            .filter(|d| !is_advisory_diagnostic(d))
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        if !blocking.is_empty() {
            failures.push(format!("{id}: {}", blocking.join(" | ")));
        }
        lift_count += 1;
    }
    assert!(
        lift_count >= 12,
        "expected >= 12 ui_to_vox_lift items, got {lift_count}"
    );

    assert!(
        failures.is_empty(),
        "vuv_v2_bench / ui_to_vox_lift WebIR validation failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn v11_vox_lang_corpus_passes_web_ir_validation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let path = root.join("mens/data/mix_sources/v11_vox_lang_vuv2.jsonl");
    if !path.is_file() {
        panic!(
            "missing {} — run `cargo test -p vox-corpus --lib v11_spoke_corpora` first",
            path.display()
        );
    }
    let raw = std::fs::read_to_string(&path).expect("read v11_vox_lang_vuv2.jsonl");
    let mut count = 0usize;
    let mut failures = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: serde_json::Value = serde_json::from_str(trimmed)
            .unwrap_or_else(|e| panic!("invalid JSON line {}: {e}", idx + 1));
        let id = val["id"].as_str().unwrap_or("unknown");
        let code = val["response"].as_str().expect("response field");
        let ast = parse(lex(code)).unwrap_or_else(|e| panic!("{id}: parse failed: {e:?}"));
        let hir = lower_module(&ast);
        let (web_ir, _) = lower_hir_to_web_ir_with_summary(&hir);
        let (diags, _) = validate_web_ir_with_metrics(&web_ir);
        let blocking: Vec<String> = diags
            .into_iter()
            .filter(|d| !is_advisory_diagnostic(d))
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        if !blocking.is_empty() {
            failures.push(format!("{id}: {}", blocking.join(" | ")));
        }
        count += 1;
    }
    assert!(
        count >= 48,
        "expected >= 48 v11_vox_lang_vuv2 rows, got {count}"
    );
    assert!(
        failures.is_empty(),
        "v11_vox_lang_vuv2 WebIR validation failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
