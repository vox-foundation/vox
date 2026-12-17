//! Verifies that every `.vox` reference solution in `mens/data/vuv_v2_bench/items.v1.jsonl`
//! and `mens/data/vuv_v2_heldout/items.v1.jsonl` lowers cleanly to WebIR and passes `validate_web_ir_with_metrics` with zero blocking diagnostics (`SPOKE-02`),
//! and that the held-out set is new: untrained repair classes, no bench composition reused.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use vox_codegen::web_ir::DomNode;
use vox_codegen::web_ir::lower::lower_hir_to_web_ir_with_summary;
use vox_codegen::web_ir::validate::{is_advisory_diagnostic, validate_web_ir_with_metrics};
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::lex;
use vox_compiler::parser::parse;

const BENCH: &str = "mens/data/vuv_v2_bench/items.v1.jsonl";
const HELDOUT: &str = "mens/data/vuv_v2_heldout/items.v1.jsonl";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn read_items(rel: &str) -> Vec<serde_json::Value> {
    let raw = std::fs::read_to_string(workspace_root().join(rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"));
    raw.lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            serde_json::from_str(l)
                .unwrap_or_else(|e| panic!("{rel}: invalid JSON line {}: {e}", i + 1))
        })
        .collect()
}

#[test]
fn vuv_v2_heldout_bench_passes_web_ir_validation() {
    let root = workspace_root();
    // The bench and the generalization set (`vuv_v2_heldout`) are graded the same way.
    let mut failures = Vec::new();
    for (rel, want) in [(BENCH, 64), (HELDOUT, 24)] {
        let items = read_items(rel);
        assert_eq!(items.len(), want, "{rel}: item count");
        for val in &items {
            let id = val["id"].as_str().unwrap_or("unknown");
            let code = val["reference"].as_str().expect("reference field");
            let ast =
                parse(lex(code)).unwrap_or_else(|e| panic!("{rel} {id}: parse failed: {e:?}"));
            let hir = lower_module(&ast);
            let (web_ir, _) = lower_hir_to_web_ir_with_summary(&hir);
            let (diags, _) = validate_web_ir_with_metrics(&web_ir);
            let blocking: Vec<String> = diags
                .into_iter()
                .filter(|d| !is_advisory_diagnostic(d))
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect();
            if !blocking.is_empty() {
                failures.push(format!("{rel} {id}: {}", blocking.join(" | ")));
            }
        }
    }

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
            failures.push(format!(
                "polyglot_ui_interop_bench {id}: {}",
                blocking.join(" | ")
            ));
        }
        lift_count += 1;
    }
    assert!(
        lift_count >= 12,
        "expected >= 12 ui_to_vox_lift items, got {lift_count}"
    );

    assert!(
        failures.is_empty(),
        "vuv_v2_bench / vuv_v2_heldout / ui_to_vox_lift WebIR validation failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The defect class each bench repair item trains on (its bench id -> validator code).
const BENCH_REPAIR_CODES: &[(&str, &str)] = &[
    ("vuv_fix_style_49", "web_ir_validate.style.digital_hue_leak"),
    (
        "vuv_fix_style_50",
        "web_ir_validate.a11y.insufficient_contrast",
    ),
    (
        "vuv_fix_style_50",
        "web_ir_validate.style.theme_matrix_contrast",
    ),
    (
        "vuv_fix_style_51",
        "web_ir_validate.style.font_budget_exceeded",
    ),
    (
        "vuv_fix_style_52",
        "web_ir_validate.style.unbeveled_control",
    ),
    ("vuv_fix_style_53", "web_ir_validate.style.sub_floor_font"),
    ("vuv_fix_style_54", "vox/vuv/raw-backtick-label"),
    ("vuv_fix_style_55", "vox/vuv/banned-glyph"),
    ("vuv_fix_style_56", "vox/vuv/fixed-chart-size"),
    ("vuv_fix_tot_57", "vox/vuv/paper-control"),
    ("vuv_fix_tot_58", "vox/vuv/paper-control"),
    ("vuv_fix_tot_59", "vox/vuv/paper-control"),
    ("vuv_fix_tot_59", "vox/vuv/hollow-handler"),
    ("vuv_fix_tot_60", "vox/vuv/untyped-ipc"),
    ("vuv_fix_tot_61", "web_ir_validate.overlay.duplicate_z"),
    ("vuv_fix_tot_62", "vox/layer/nested-surface-header"),
    ("vuv_fix_tot_63", "web_ir_validate.layout.overflow_risk"),
    ("vuv_fix_tot_64", "web_ir_validate.style.raw_native_select"),
];

/// Every code the frontend (admission's typecheck) and the WebIR validators report for `src`.
fn reported_codes(src: &str) -> BTreeSet<String> {
    let mut codes = BTreeSet::new();
    if let Ok(res) = vox_compiler::pipeline::run_frontend_str(src, "<fixture.vox>") {
        codes.extend(res.diagnostics.into_iter().filter_map(|d| d.code));
    }
    if let Ok(ast) = parse(lex(src)) {
        let (web_ir, _) = lower_hir_to_web_ir_with_summary(&lower_module(&ast));
        codes.extend(
            validate_web_ir_with_metrics(&web_ir)
                .0
                .into_iter()
                .map(|d| d.code),
        );
    }
    codes
}

/// A held-out repair exercises a defect class with no training repair pair: its
/// `expected_error_code` is neither declared nor reported by any `examples/forbidden/`
/// fixture (each becomes a DPO repair row) nor the class of any bench repair item.
#[test]
fn vuv_heldout_repairs_target_untrained_defect_classes() {
    let bench = read_items(BENCH);
    for b in &bench {
        let is_repair = b["family"].as_str().unwrap().starts_with("vuv_repair_");
        let id = b["id"].as_str().unwrap();
        assert_eq!(
            is_repair,
            BENCH_REPAIR_CODES.iter().any(|(bid, _)| *bid == id),
            "{BENCH} {id}: BENCH_REPAIR_CODES out of date"
        );
    }

    let dir = workspace_root().join("examples/forbidden");
    let mut trained: BTreeSet<String> = BENCH_REPAIR_CODES
        .iter()
        .map(|(_, c)| c.to_string())
        .collect();
    for entry in std::fs::read_dir(&dir).expect("read examples/forbidden") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "vox") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        trained.extend(
            src.lines()
                .filter_map(|l| l.trim().strip_prefix("// expect-error:"))
                .map(|c| c.trim().to_string()),
        );
        trained.extend(reported_codes(&src));
    }

    let mut seen = BTreeSet::new();
    for item in read_items(HELDOUT) {
        let id = item["id"].as_str().unwrap();
        let is_repair = item["family"].as_str().unwrap().starts_with("vuv_repair_");
        let code = item["expected_error_code"].as_str();
        assert_eq!(
            is_repair,
            code.is_some(),
            "{HELDOUT} {id}: expected_error_code"
        );
        let Some(code) = code else { continue };
        assert!(
            !trained.contains(code),
            "{HELDOUT} {id}: `{code}` is a trained repair class"
        );
        assert!(
            seen.insert(code.to_string()),
            "{HELDOUT} {id}: `{code}` repeats another held-out repair"
        );
    }
}

/// Each held-out repair's broken source: (id, fixed text in the reference, defect, codes
/// the same defect also reports beside `expected_error_code`).
type Break = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
const HELDOUT_BREAKS: &[Break] = &[
    (
        "vuv_heldout_fix_style_01",
        r##""#1f2937" dark"##,
        r##""#1f29zz" dark"##,
        &[],
    ),
    (
        "vuv_heldout_fix_style_02",
        "on: surface_page",
        "on: surface_paper",
        &[],
    ),
    (
        "vuv_heldout_fix_style_03",
        r#"image(src=avatar_url, alt="Signed-in user avatar")"#,
        "image(src=avatar_url)",
        &[],
    ),
    (
        "vuv_heldout_fix_tot_01",
        "in tasks key=task {",
        "in tasks {",
        &[],
    ),
    // The WebIR link check reports the dead link too, and `/history` loses its only link.
    (
        "vuv_heldout_fix_tot_02",
        r#"link(to="/history")"#,
        r#"link(to="/archive")"#,
        &[
            "web_ir_validate.route.broken_link",
            "web_ir_validate.route.unreachable",
        ],
    ),
    (
        "vuv_heldout_fix_tot_03",
        "page: 2 }",
        r#"page: "two" }"#,
        &[],
    ),
];

/// Breaking a repair's reference back into its defect makes the compiler report exactly
/// its `expected_error_code`, and the broken text is what `forbidden` rejects.
#[test]
fn vuv_heldout_repair_defects_report_their_expected_code() {
    let items = read_items(HELDOUT);
    let repairs: Vec<_> = items
        .iter()
        .filter(|i| i["expected_error_code"].is_string())
        .collect();
    assert_eq!(
        repairs.len(),
        HELDOUT_BREAKS.len(),
        "HELDOUT_BREAKS out of date"
    );
    for (id, fixed, broken, also) in HELDOUT_BREAKS {
        let item = repairs
            .iter()
            .find(|i| i["id"] == *id)
            .unwrap_or_else(|| panic!("{id}: no such repair"));
        let reference = item["reference"].as_str().unwrap();
        assert_eq!(reference.matches(fixed).count(), 1, "{id}: `{fixed}`");
        let src = reference.replacen(fixed, broken, 1);
        let new: BTreeSet<String> = reported_codes(&src)
            .difference(&reported_codes(reference))
            .cloned()
            .collect();
        let want = item["expected_error_code"].as_str().unwrap();
        let mut expected: BTreeSet<String> = also.iter().map(|c| c.to_string()).collect();
        expected.insert(want.to_string());
        assert_eq!(new, expected, "{id}");
        let forbidden = item["forbidden"].as_array().expect("forbidden");
        assert!(
            forbidden
                .iter()
                .any(|f| src.contains(f.as_str().unwrap())
                    && !reference.contains(f.as_str().unwrap())),
            "{id}: no forbidden term names the defect"
        );
    }
}

/// `w`/`h`/`min_*`/`max_*` sizes in held-out references emit real Tailwind classes: the
/// spacing scale or a keyword, not `min-h-44px`.
#[test]
fn vuv_heldout_size_classes_exist_in_tailwind() {
    fn known(v: &str) -> bool {
        const KEYWORDS: &[&str] = &[
            "px", "auto", "full", "screen", "svh", "lvh", "dvh", "min", "max", "fit", "none", "xs",
            "sm", "md", "lg", "xl", "2xl", "3xl", "4xl", "5xl", "6xl", "7xl", "prose",
        ];
        const SCALE: &[f32] = &[
            0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
            14.0, 16.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 52.0, 56.0, 60.0, 64.0,
            72.0, 80.0, 96.0,
        ];
        KEYWORDS.contains(&v)
            || v.parse::<f32>().is_ok_and(|n| SCALE.contains(&n))
            || v.split_once('/').is_some_and(|(a, b)| {
                a.parse::<u8>().is_ok() && b.parse::<u8>().is_ok_and(|b| b > 0)
            })
    }
    let mut bad = Vec::new();
    for item in read_items(HELDOUT) {
        let ast = parse(lex(item["reference"].as_str().unwrap())).expect("parse");
        let (web_ir, _) = lower_hir_to_web_ir_with_summary(&lower_module(&ast));
        for n in &web_ir.dom_nodes {
            let DomNode::Element { attrs, .. } = n else {
                continue;
            };
            for (_, classes) in attrs.iter().filter(|(k, _)| k == "className") {
                for class in classes.split(|c: char| c.is_whitespace() || "\"'`{}".contains(c)) {
                    let value = ["min-h-", "min-w-", "max-h-", "max-w-", "h-", "w-"]
                        .iter()
                        .find_map(|p| class.strip_prefix(p));
                    if value.is_some_and(|v| !known(v)) {
                        bad.push(format!("{}: {class}", item["id"].as_str().unwrap()));
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "unknown Tailwind size classes:\n{}",
        bad.join("\n")
    );
}

/// Every `state` a held-out reference declares is read by its view (text or a `bind=`),
/// not only written or re-read inside an `on_click` handler.
#[test]
fn vuv_heldout_state_is_read() {
    let mut unread = Vec::new();
    for item in read_items(HELDOUT) {
        let src = item["reference"].as_str().unwrap();
        // The source minus `state` lines and `on_click={...}` handler bodies.
        let mut view = String::new();
        for line in src.lines().filter(|l| !l.trim().starts_with("state ")) {
            view.push_str(line);
            view.push('\n');
        }
        while let Some(start) = view.find("on_click={") {
            let mut depth = 0;
            let end = view[start..]
                .char_indices()
                .find(|&(_, c)| {
                    depth += match c {
                        '{' => 1,
                        '}' => -1,
                        _ => 0,
                    };
                    c == '}' && depth == 0
                })
                .map(|(i, _)| start + i + 1)
                .expect("balanced handler");
            view.replace_range(start..end, "");
        }
        let names = src
            .lines()
            .filter_map(|l| l.trim().strip_prefix("state "))
            .filter_map(|s| s.split_once(':'))
            .map(|(name, _)| name.trim());
        for name in names {
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let read = view.match_indices(name).any(|(i, _)| {
                !word(view[..i].chars().next_back()) && !word(view[i + name.len()..].chars().next())
            });
            if !read {
                unread.push(format!("{}: {name}", item["id"].as_str().unwrap()));
            }
        }
    }
    assert!(
        unread.is_empty(),
        "state written but never read:\n{}",
        unread.join("\n")
    );
}

/// The view primitives and the sorted `state` types of a reference.
fn composition(src: &str) -> (BTreeSet<String>, Vec<String>) {
    let ast = parse(lex(src)).expect("parse");
    let (web_ir, _) = lower_hir_to_web_ir_with_summary(&lower_module(&ast));
    let prims = web_ir
        .dom_nodes
        .iter()
        .filter_map(|n| match n {
            DomNode::Element { tag, attrs, .. } => Some(
                attrs
                    .iter()
                    .find(|(k, _)| k == "data-vox-primitive")
                    .map_or(tag.clone(), |(_, v)| v.trim_matches('"').to_string()),
            ),
            _ => None,
        })
        .collect();
    let mut states: Vec<String> = src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("state "))
        .filter_map(|s| s.split_once(':'))
        .map(|(_, ty)| ty.split('=').next().unwrap().trim().to_string())
        .collect();
    states.sort();
    (prims, states)
}

/// Lower-cased word tokens of a prompt.
fn tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    a.intersection(b).count() as f64 / a.union(b).count().max(1) as f64
}

/// A held-out item is a new composition, not a bench item with its names swapped: ids
/// are unique, each bench family has exactly 3 items, no prompt is a near copy (token
/// Jaccard >= 0.5) of a bench prompt or a training prompt, and no reference shares a
/// bench reference's primitive set and state shape.
#[test]
fn vuv_heldout_items_are_new_compositions() {
    let heldout = read_items(HELDOUT);
    let bench_items = read_items(BENCH);
    let ids: BTreeSet<&str> = heldout.iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), heldout.len(), "{HELDOUT}: duplicate ids");
    let families: BTreeSet<&str> = bench_items
        .iter()
        .map(|b| b["family"].as_str().unwrap())
        .collect();
    for item in &heldout {
        assert!(
            families.contains(item["family"].as_str().unwrap()),
            "{}: unknown family",
            item["id"]
        );
    }
    for family in &families {
        let n = heldout.iter().filter(|i| i["family"] == *family).count();
        assert_eq!(n, 3, "{HELDOUT}: family {family}");
    }

    // Training prompts: the generated VUV corpus (`v11_vox_lang_vuv2`), each prompt's
    // first paragraph (DPO rows append the rejected fixture after a blank line).
    let corpus = workspace_root().join("mens/data/mix_sources/v11_vox_lang_vuv2.jsonl");
    let corpus = std::fs::read_to_string(&corpus).unwrap_or_else(|e| {
        panic!(
            "read {}: {e} — run `cargo test -p vox-corpus --lib v11_spoke_corpora` first",
            corpus.display()
        )
    });
    let mut others: Vec<(String, BTreeSet<String>)> = bench_items
        .iter()
        .map(|b| {
            (
                b["id"].as_str().unwrap().to_string(),
                tokens(b["prompt"].as_str().unwrap()),
            )
        })
        .collect();
    for line in corpus.lines().filter(|l| !l.trim().is_empty()) {
        let row: serde_json::Value = serde_json::from_str(line).expect("corpus row");
        let prompt = row["prompt"].as_str().expect("prompt");
        let head = prompt.split("\n\n").next().unwrap();
        others.push((row["id"].as_str().unwrap().to_string(), tokens(head)));
    }
    let mut near = Vec::new();
    for item in &heldout {
        let mine = tokens(item["prompt"].as_str().unwrap());
        for (oid, theirs) in &others {
            let j = jaccard(&mine, theirs);
            if j >= 0.5 {
                near.push(format!("{}: prompt Jaccard {j:.2} with {oid}", item["id"]));
            }
        }
    }
    assert!(near.is_empty(), "{}", near.join("\n"));

    let bench: Vec<_> = bench_items
        .iter()
        .map(|b| {
            (
                b["id"].as_str().unwrap().to_string(),
                composition(b["reference"].as_str().unwrap()),
            )
        })
        .collect();
    let mut reused = Vec::new();
    for item in &heldout {
        let shape = composition(item["reference"].as_str().unwrap());
        for (bid, bshape) in &bench {
            if *bshape == shape {
                reused.push(format!(
                    "{HELDOUT} {}: same composition as {bid}",
                    item["id"].as_str().unwrap()
                ));
            }
        }
    }
    assert!(reused.is_empty(), "{}", reused.join("\n"));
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
