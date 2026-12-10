use std::path::PathBuf;
use vox_codegen::codegen_ts::emitter::CodegenOptions;
use vox_compiler::{hir::lower_module, lexer::lex, parser::parse};
use vox_rn_codegen::generate_rn;

#[test]
fn vuv2_forbidden_examples_fire_identical_diagnostics_in_mobile_codegen() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/forbidden");
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("examples/forbidden must exist") {
        let path = entry.unwrap().path();
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if !name.starts_with("vuv2_") || path.extension().and_then(|e| e.to_str()) != Some("vox") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let expected = src
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("// expect-error:"))
            .unwrap()
            .trim()
            .to_string();

        let module = parse(lex(&src)).unwrap_or_else(|e| panic!("{path:?} must parse: {e:?}"));
        let hir = lower_module(&module);
        let out = generate_rn(&hir, &CodegenOptions::default())
            .unwrap_or_else(|e| panic!("{path:?}: generate_rn failed: {e}"));
        assert!(
            out.diagnostics.iter().any(|d| d.code == expected),
            "{path:?}: mobile codegen expected `{expected}`, got {:?}",
            out.diagnostics
        );
        checked += 1;
    }
    assert!(
        checked >= 25,
        "expected >= 25 vuv2_* fixtures in mobile parity test, got {checked}"
    );
}
