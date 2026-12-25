//! Behaviour in `typeck/checker/expr.rs` that the nightly mutation run found untested (#585).

use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;
use vox_compiler::typeck::diagnostics::TypeckSeverity;
use vox_compiler::typeck::typecheck_hir_module_with_path;

fn errors(src: &str) -> Vec<String> {
    let module = parse(lex(src)).unwrap_or_else(|e| panic!("parse failed: {e:?}\n{src}"));
    let mut hir = lower_module(&module);
    typecheck_hir_module_with_path(src, &mut hir, None)
        .into_iter()
        .filter(|d| d.severity == TypeckSeverity::Error)
        .map(|d| d.message)
        .collect()
}

#[track_caller]
fn accepts(src: &str) {
    let e = errors(src);
    assert!(e.is_empty(), "expected no errors for:\n{src}\ngot {e:#?}");
}

#[track_caller]
fn rejects(src: &str, needle: &str) {
    let e = errors(src);
    assert!(
        e.iter().any(|m| m.contains(needle)),
        "expected an error containing {needle:?} for:\n{src}\ngot {e:#?}"
    );
}

#[test]
fn spawn_of_a_non_actor_binding_says_so() {
    rejects(
        "fn f() { let worker = 1\n let _ = spawn(worker) }",
        "is not an actor",
    );
}

#[test]
fn subscript_result_types_are_known() {
    // A fresh inference variable would unify with the wrong annotation silently.
    rejects(
        "fn f(m: Map[str, int]) { let x: int = m[\"a\"] }",
        "mismatch",
    );
    rejects("fn f() { let x: int = \"abc\"[0] }", "mismatch");
    rejects("fn f() { let x: str = (1, 2)[0] }", "mismatch");
}

#[test]
fn try_operator_is_accepted_where_the_return_type_matches() {
    accepts("fn f(r: Result[int]) to Result[int] { let v = r?\n return Ok(v) }");
    accepts("fn f(o: Option[int]) to Option[int] { let v = o?\n return Some(v) }");
}

fn decode(ret: &str, args: &str) -> String {
    format!(
        "import py math from \"math\"\n@uses(python_unverified)\nfn f() to Result[{ret}, str] {{\n return math.sqrt(9.0).decode({args})\n}}\n"
    )
}

#[test]
fn decode_takes_at_most_one_type_argument() {
    let too_many = "takes at most 1 type argument";
    rejects(&decode("int", "int, str"), too_many);
    accepts(&decode("int", "int"));
    accepts(&decode("int", ""));
}

#[test]
fn decode_type_argument_sets_the_ok_type() {
    for (ret, arg) in [
        ("int", "int"),
        ("int", "\"int\""),
        ("list[int]", "list[int]"),
    ] {
        accepts(&decode(ret, arg));
        rejects(&decode("bool", arg), "mismatch");
    }
}

#[test]
fn link_href_is_checked_against_routes() {
    rejects(
        "routes {\n \"/\" to Home\n}\ncomponent Home() {\n view: column() { link(href=\"/nope\") }\n}\n",
        "Unknown route",
    );
}

fn component(params: &str, props: &str) -> String {
    format!(
        "component Card({params}) {{\n view: column() {{}}\n}}\ncomponent Page(n: int, o: Option[int]) {{\n view: column() {{ Card({props}) }}\n}}\n"
    )
}

#[test]
fn declared_component_params_are_enforced() {
    rejects(
        &component("title: str", "title=\"a\", bogus=1"),
        "Unknown prop",
    );
    // A component that declares no params accepts anything.
    accepts(&component("", "bogus=1"));
}

#[test]
fn optional_prop_accepts_both_a_value_and_an_option() {
    accepts(&component("count: Option[int]", "count=n"));
    accepts(&component("count: Option[int]", "count=o"));
}
