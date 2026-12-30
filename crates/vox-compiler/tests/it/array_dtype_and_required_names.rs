//! Compile-error coverage for `std.array` dtype pairs and required names.
//!
//! Mixed array arithmetic must name `astype`. `sort` accepts only
//! `nulls="first"` or `nulls="last"`. Host scalar `1 + 1.0` stays the
//! existing promotion and is not asserted here.

use vox_compiler::hir::{HirModule, HirType, lower_module};
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;
use vox_compiler::typeck::diagnostics::TypeckSeverity;
use vox_compiler::typeck::typecheck_hir_module;

fn check(src: &str) -> (Vec<String>, HirModule) {
    let module = parse(lex(src)).unwrap_or_else(|errs| panic!("parse failed: {errs:?}\n{src}"));
    let mut hir = lower_module(&module);
    let errors = typecheck_hir_module(src, &mut hir)
        .into_iter()
        .filter(|diag| diag.severity == TypeckSeverity::Error)
        .map(|diag| diag.message)
        .collect();
    (errors, hir)
}

fn type_at<'a>(src: &str, hir: &'a HirModule, snippet: &str) -> &'a HirType {
    hir.inferred_types
        .iter()
        .find_map(|(span, ty)| {
            let text = src.get(span.start..span.end)?;
            (text.trim() == snippet).then_some(ty)
        })
        .unwrap_or_else(|| {
            let seen: Vec<_> = hir
                .inferred_types
                .keys()
                .filter_map(|span| src.get(span.start..span.end))
                .collect();
            panic!("no inferred type for {snippet:?}; spans: {seen:?}");
        })
}

fn array_of(dtype: &str) -> HirType {
    HirType::Generic("Array".into(), vec![HirType::Named(dtype.into())])
}

fn result_of_list(elem: &str) -> HirType {
    HirType::Generic(
        "Result".into(),
        vec![HirType::Generic(
            "list".into(),
            vec![HirType::Named(elem.into())],
        )],
    )
}

#[test]
fn mixed_array_arithmetic_names_astype() {
    let src = "\
fn mismatch(a: Array[i64], b: Array[f64]) {
    let _ = a + b
    let _ = a - b
    let _ = a * b
    let _ = a / b
}
fn widths(a: Array[i32], b: Array[i64]) {
    let _ = a + b
}
";
    let (errors, _) = check(src);
    assert!(
        errors.len() >= 5,
        "add, sub, mul, div, and i32/i64 must each diagnose, got {errors:?}"
    );
    assert!(
        errors.iter().all(|message| message.contains("astype")),
        "every mixed-dtype diagnostic must name astype, got {errors:?}"
    );

    let same = "\
import std.array
fn same(a: Array[f64], b: Array[f64], xs: list[float]) {
    let s = a + b
    let p = a * b
    let broadcast = a + a.mean()
    let _ = array.from_list(xs)
}
";
    let (same_errors, hir) = check(same);
    assert!(
        same_errors.is_empty(),
        "same-dtype add, mul, and 0-d mean must typecheck: {same_errors:?}"
    );
    assert_eq!(type_at(same, &hir, "a + b"), &array_of("f64"));
    assert_eq!(type_at(same, &hir, "a * b"), &array_of("f64"));
    assert_eq!(type_at(same, &hir, "a + a.mean()"), &array_of("f64"));
}

#[test]
fn std_requires_named_correction() {
    let missing = "\
import std.array
fn missing(xs: list[float]) {
    let a = array.from_list(xs)
    let _ = a.std()
}
";
    let (missing_errors, _) = check(missing);
    assert!(
        !missing_errors.is_empty(),
        "std() must be a diagnostic, got none"
    );

    let positional = "\
import std.array
fn positional(xs: list[float]) {
    let a = array.from_list(xs)
    let _ = a.std(0)
}
";
    let (positional_errors, _) = check(positional);
    assert!(
        !positional_errors.is_empty(),
        "positional std(0) must be a diagnostic, got none"
    );

    let named = "\
import std.array
fn named(a: Array[f64]) {
    let _ = a.std(correction=0)
}
";
    let (named_errors, _) = check(named);
    assert!(
        named_errors.is_empty(),
        "std(correction=0) on Array of f64 typechecks: {named_errors:?}"
    );
}

#[test]
fn sort_requires_nulls_first_or_last() {
    let missing = "\
fn missing(a: Array[f64]) {
    let _ = a.sort()
}
";
    let (missing_errors, _) = check(missing);
    assert!(
        !missing_errors.is_empty(),
        "sort() must be a diagnostic, got none"
    );

    let positional = "\
fn positional(a: Array[f64]) {
    let _ = a.sort(\"first\")
}
";
    let (positional_errors, _) = check(positional);
    assert!(
        !positional_errors.is_empty(),
        "positional sort(\"first\") must be a diagnostic, got none"
    );
    assert!(
        positional_errors
            .iter()
            .any(|message| message.contains("nulls")),
        "positional sort must name nulls, got {positional_errors:?}"
    );

    let other = "\
fn other(a: Array[f64]) {
    let _ = a.sort(nulls=\"middle\")
}
";
    let (other_errors, _) = check(other);
    assert!(
        !other_errors.is_empty(),
        "nulls=\"middle\" must be a diagnostic, got none"
    );
    assert!(
        other_errors.iter().any(|message| message.contains("nulls")),
        "other nulls string must name nulls, got {other_errors:?}"
    );

    for literal in ["first", "last"] {
        let src =
            format!("fn legal(a: Array[f64]) {{\n    let _ = a.sort(nulls=\"{literal}\")\n}}\n");
        let (errors, _) = check(&src);
        assert!(
            errors.is_empty(),
            "nulls={literal:?} on Array of f64 typechecks: {errors:?}"
        );
    }
}

#[test]
fn from_list_int_and_bool_map_to_host_lists() {
    let src = "\
import std.array
@uses(python)
fn host_lists(ints: list[int], flags: list[bool]) {
    let a = array.from_list(ints)
    let b = array.from_list(flags)
    let ai = a.to_list()
    let bi = b.to_list()
}
";
    let (errors, hir) = check(src);
    assert!(
        errors.is_empty(),
        "from_list of list[int] and list[bool] must typecheck: {errors:?}"
    );
    assert_eq!(
        type_at(src, &hir, "array.from_list(ints)"),
        &array_of("i64")
    );
    assert_ne!(
        type_at(src, &hir, "array.from_list(ints)"),
        &array_of("i32"),
        "from_list of a host int list is i64, not i32"
    );
    assert_eq!(
        type_at(src, &hir, "array.from_list(flags)"),
        &array_of("bool")
    );
    assert_eq!(type_at(src, &hir, "a.to_list()"), &result_of_list("int"));
    assert_eq!(type_at(src, &hir, "b.to_list()"), &result_of_list("bool"));
}

#[test]
fn mean_and_std_only_on_f32_and_f64() {
    let ints = "\
fn int_stats(a: Array[i64]) {
    let _ = a.mean()
    let _ = a.std(correction=0)
}
";
    let (int_errors, _) = check(ints);
    assert!(
        int_errors.len() >= 2,
        "mean and std on Array of i64 must each diagnose, got {int_errors:?}"
    );

    let floats = "\
fn float_stats(a: Array[f64], b: Array[f32]) {
    let _ = a.mean()
    let _ = a.std(correction=0)
    let _ = b.mean()
    let _ = b.std(correction=0)
}
";
    let (float_errors, _) = check(floats);
    assert!(
        float_errors.is_empty(),
        "mean and std on Array of f32 and f64 typecheck: {float_errors:?}"
    );
}

#[test]
fn i32_and_f32_exist_only_after_astype() {
    let hosts = "\
import std.array
fn hosts(ints: list[int], floats: list[float]) {
    let a = array.from_list(ints)
    let b = array.from_list(floats)
}
";
    let (host_errors, host_hir) = check(hosts);
    assert!(
        host_errors.is_empty(),
        "host lists must typecheck before the astype check: {host_errors:?}"
    );
    assert_eq!(
        type_at(hosts, &host_hir, "array.from_list(ints)"),
        &array_of("i64")
    );
    assert_ne!(
        type_at(hosts, &host_hir, "array.from_list(ints)"),
        &array_of("i32")
    );
    assert_eq!(
        type_at(hosts, &host_hir, "array.from_list(floats)"),
        &array_of("f64")
    );
    assert_ne!(
        type_at(hosts, &host_hir, "array.from_list(floats)"),
        &array_of("f32")
    );

    let casts = "\
fn casts(a: Array[i64], b: Array[f64]) {
    let narrow = a.astype(i32)
    let single = b.astype(f32)
}
";
    let (cast_errors, cast_hir) = check(casts);
    assert!(
        cast_errors.is_empty(),
        "astype(i32) and astype(f32) must typecheck: {cast_errors:?}"
    );
    assert_eq!(type_at(casts, &cast_hir, "a.astype(i32)"), &array_of("i32"));
    assert_eq!(type_at(casts, &cast_hir, "b.astype(f32)"), &array_of("f32"));
}

#[test]
fn from_list_and_astype_reject_a_named_argument() {
    let (errors, _) = check("import std.array\nfn f() {\n    let _ = array.from_list(xs=[1])\n}\n");
    assert!(
        errors
            .iter()
            .any(|m| m.contains("from_list takes one positional list")),
        "{errors:?}"
    );
    let (errors, _) = check("fn f(a: Array[i64]) {\n    let _ = a.astype(dtype=f64)\n}\n");
    assert!(
        errors
            .iter()
            .any(|m| m.contains("astype takes one dtype identifier")),
        "{errors:?}"
    );
}

#[test]
fn to_list_of_a_bool_array_is_a_bool_list() {
    let src = "import std.array\nfn f(a: Array[bool]) uses python {\n    let _ = a.to_list()\n}\n";
    let (errors, hir) = check(src);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(type_at(src, &hir, "a.to_list()"), &result_of_list("bool"));
}

#[test]
fn tuple_pattern_size_must_match() {
    let (errors, _) = check("fn f() {\n    let (a, b) = (1, 2)\n}\n");
    assert!(errors.is_empty(), "{errors:?}");
    let (errors, _) = check("fn f() {\n    let (a, b, c) = (1, 2)\n}\n");
    assert!(!errors.is_empty(), "three names for a pair must not check");
}

/// Type the checker gave `x` in the arm `pattern => x`, and every error.
fn bound_in_arm(ty: &str, pattern: &str) -> (Option<HirType>, Vec<String>) {
    let src = format!(
        "fn f(v: {ty}) {{\n    match v {{\n        {pattern} => x\n        _ => 0\n    }}\n}}\n"
    );
    let (errors, hir) = check(&src);
    let x = hir
        .inferred_types
        .iter()
        .find_map(|(span, ty)| (src.get(span.start..span.end)?.trim() == "x").then(|| ty.clone()));
    (x, errors)
}

#[test]
fn option_and_result_patterns_bind_their_payload() {
    let int = Some(HirType::Named("int".into()));
    for (ty, pattern) in [
        ("Option[int]", "Some(x)"),
        ("Result[int, str]", "Ok(x)"),
        ("Result[str, int]", "Error(x)"),
    ] {
        let (x, errors) = bound_in_arm(ty, pattern);
        assert_eq!(x, int, "{ty} {pattern}: {errors:?}");
    }
}

#[test]
fn constructor_patterns_of_the_wrong_type_do_not_take_the_payload_type() {
    let int = Some(HirType::Named("int".into()));
    for (ty, pattern) in [("Option[int]", "Ok(x)"), ("Result[str, int]", "Some(x)")] {
        let (x, errors) = bound_in_arm(ty, pattern);
        assert_ne!(x, int, "{ty} {pattern} bound the payload: {errors:?}");
    }
    let (_, errors) = bound_in_arm("Option[int]", "Nope");
    assert!(errors.iter().any(|m| m.contains("Nope")), "{errors:?}");
}

#[test]
fn constructor_pattern_binds_from_the_subject_adt_when_variant_names_collide() {
    let decls = "type A =\n    | Item(x: int)\ntype B =\n    | Item(x: str)\n";
    // Without the subject type the variant lookup follows HashMap order, so repeat.
    for (adt, want) in [("A", "int"), ("B", "str")].repeat(16) {
        let src =
            format!("{decls}fn f(v: {adt}) {{\n    match v {{\n        Item(x) => x\n    }}\n}}\n");
        let (errors, hir) = check(&src);
        let x = type_at(&src, &hir, "x");
        assert_eq!(x, &HirType::Named(want.into()), "{adt}: {errors:?}");
    }
}

#[test]
fn alias_around_a_list_does_not_hide_an_unaliased_aggregation_inside_it() {
    let (errors, _) = check(
        "import std.frame\n@uses(python, fs)\nfn f() {\n    let _ = frame.scan_csv(\"a.csv\").group_by([\"m\"]).agg([[frame.col(\"v\").sum()].alias(\"n\")])\n}\n",
    );
    assert!(
        errors.iter().any(|m| m.contains("requires .alias(name)")),
        "{errors:?}"
    );
}

#[test]
fn host_numeric_operators_need_matching_or_int_float_operands() {
    let type_of = |left: &str, right: &str| {
        let src = format!("fn f(a: {left}, b: {right}) {{\n    let r = a - b\n}}\n");
        let (_, hir) = check(&src);
        format!("{:?}", type_at(&src, &hir, "a - b"))
    };
    let int = type_of("int", "int");
    let float = type_of("float", "float");
    let decimal = type_of("dec", "dec");
    assert!(
        int != float && float != decimal && int != decimal,
        "{int} {float} {decimal}"
    );
    assert_eq!(type_of("float", "int"), float);
    assert_eq!(type_of("int", "float"), float);
    let invalid = type_of("str", "str");
    assert_ne!(decimal, invalid);
    for (left, right) in [("int", "dec"), ("str", "float"), ("float", "str")] {
        assert_eq!(type_of(left, right), invalid, "{left} - {right}");
    }
}

#[test]
fn a_bool_match_is_checked_for_exhaustiveness() {
    let missing = "Non-exhaustive match on bool";
    let (errors, _) = check("fn f(v: bool) {\n    match v {\n        Some(x) => 1\n    }\n}\n");
    assert!(errors.iter().any(|m| m.contains(missing)), "{errors:?}");
    let (errors, _) = check("fn f(v: bool) {\n    match v {\n        _ => 1\n    }\n}\n");
    assert!(!errors.iter().any(|m| m.contains(missing)), "{errors:?}");
}

#[test]
fn a_bare_binding_name_covers_the_remaining_variants() {
    let (errors, _) = check(
        "type C =\n    | Red\n    | Blue\nfn f(v: C) {\n    match v {\n        Red => 1\n        other => 2\n    }\n}\n",
    );
    assert!(
        !errors.iter().any(|m| m.contains("Non-exhaustive")),
        "{errors:?}"
    );
}
