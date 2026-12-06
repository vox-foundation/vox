use super::ownership::OwnershipMode;
use std::collections::HashMap;
use vox_compiler::ast::span::Span;
use vox_compiler::builtin_registry::{BuiltinArgKind, lookup_builtin, std_namespace_runtime_call};
use vox_compiler::feature_matrix::{ExprFeature, Feature, unsupported_diagnostic};
use vox_compiler::hir::{HirArg, HirBinOp, HirExpr, HirPattern, HirStmt, HirType};
use vox_compiler::target::Target;

/// Escape `s` for inclusion inside a Rust `"..."` string literal (content only).
pub(super) fn escape_rust_double_quoted_content(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Value-semantic list mutator method names whose bare-statement call (no
/// assignment) auto-reassigns the result back to the receiver identifier.
/// Kept in sync with the mutator arms in `method_emit.rs`'s
/// `try_emit_list_method`/`try_emit_list_hof` — every method here already
/// lowers to a `{ let mut __lst = <recv>; __lst.<op>(...); __lst }`
/// expression block that returns the UPDATED list, so binding it back to
/// the receiver identifier reproduces the interpreter's write-back
/// heuristic (see `emit_stmt`'s `HirStmt::Expr` arm below).
const VALUE_SEMANTIC_LIST_MUTATORS: &[&str] = &[
    "push",
    "reverse",
    "reversed",
    "extend",
    "remove",
    "remove_at",
    "sort_by_key",
    "sorted_by_key",
    "sort_by",
    "sorted_by",
    "sorted",
];

pub(super) fn emit_stmt(
    stmt: &HirStmt,
    indent: usize,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    // Rust expression for `Option<String>` request id (e.g. `vox_rid.clone()`), or omit with `None`.
    http_error_rid: Option<&str>,
    enclosing_return_type: Option<&HirType>,
) -> String {
    let pad = " ".repeat(indent * 4);
    match stmt {
        HirStmt::Let {
            pattern,
            type_ann,
            value,
            mutable,
            ..
        } => {
            let mut_kw = if *mutable { "mut " } else { "" };
            // `Result[T]` (no explicit error type) lowers via `Ty::to_hir_type`
            // (`typeck/ty.rs`) to `HirType::Generic("Result", vec![ok_hir])` —
            // one type arg, defaulting the error type to `str`/`String`
            // (`emit_type`'s "Result" arm). Rust's inference can't recover
            // that default from `Ok(1i64)` alone (E0282: type annotations
            // needed for `Result<i64, _>`), so annotate the binding when the
            // declared type is `Result` — the only shape this collapses for.
            // `Option`/other types never hit this: `Some(x)` fully pins `T`.
            // No annotation (empty) is the normal case, not a dropped construct.
            let ty_ann_str = if let Some(ty @ HirType::Generic(name, _)) = type_ann
                && name == "Result"
            {
                format!(": {}", super::types::emit_type(ty))
            } else {
                String::new()
            };
            if is_actor {
                format!(
                    "{pad}let {}{} = ctx.heap.allocate({});\n",
                    mut_kw,
                    emit_pattern(pattern, is_route, is_actor, mutation_tx),
                    emit_expr_with(
                        value,
                        is_route,
                        is_actor,
                        mutation_tx,
                        inferred_types,
                        usage,
                        OwnershipMode::Owned,
                        None,
                    )
                )
            } else {
                format!(
                    "{pad}let {}{}{} = {};\n",
                    mut_kw,
                    emit_pattern(pattern, is_route, is_actor, mutation_tx),
                    ty_ann_str,
                    emit_expr_with(
                        value,
                        is_route,
                        is_actor,
                        mutation_tx,
                        inferred_types,
                        usage,
                        OwnershipMode::Owned,
                        None,
                    )
                )
            }
        }
        HirStmt::Assign { target, value, .. } => {
            // The target must be an l-value; do not emit `.clone()` on ident targets.
            let lhs = emit_assign_target(target, inferred_types, usage);
            format!(
                "{pad}{lhs} = {};\n",
                emit_expr_with(
                    value,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    OwnershipMode::Owned,
                    None,
                )
            )
        }
        HirStmt::Return { value, .. } => emit_return_stmt(
            value.as_ref(),
            &pad,
            is_actor,
            is_route,
            mutation_tx,
            inferred_types,
            usage,
            http_error_rid,
            enclosing_return_type,
        ),
        HirStmt::Expr { expr, .. } => emit_expr_stmt(
            expr,
            indent,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            http_error_rid,
            enclosing_return_type,
        ),
        HirStmt::While {
            condition, body, ..
        } => {
            let mut s = format!(
                "{pad}while {} {{\n",
                emit_expr_with(
                    condition,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    OwnershipMode::Owned,
                    None,
                )
            );
            if is_actor {
                push_actor_loop_prelude(&mut s, &pad);
            }
            for stmt in body {
                s.push_str(&emit_stmt(
                    stmt,
                    indent + 1,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    http_error_rid,
                    enclosing_return_type,
                ));
            }
            s.push_str(&format!("{pad}}}\n"));
            s
        }
        HirStmt::Loop { body, .. } => {
            let mut s = format!("{pad}loop {{\n");
            if is_actor {
                push_actor_loop_prelude(&mut s, &pad);
            }
            for stmt in body {
                s.push_str(&emit_stmt(
                    stmt,
                    indent + 1,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    http_error_rid,
                    enclosing_return_type,
                ));
            }
            s.push_str(&format!("{pad}}}\n"));
            s
        }
        HirStmt::Break { .. } => format!("{pad}break;\n"),
        HirStmt::Continue { .. } => format!("{pad}continue;\n"),
    }
}

/// Emit a sequence of statements at `indent`.
#[allow(clippy::too_many_arguments)]
fn emit_stmt_seq(
    stmts: &[HirStmt],
    indent: usize,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    http_error_rid: Option<&str>,
    enclosing_return_type: Option<&HirType>,
) -> String {
    let mut s = String::new();
    for stmt in stmts {
        s.push_str(&emit_stmt(
            stmt,
            indent,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            http_error_rid,
            enclosing_return_type,
        ));
    }
    s
}

/// Emit an expression in statement position so nested `if` / `match` / `{ ... }`
/// statements recurse through `emit_stmt` and preserve value-semantic list
/// mutator write-backs (`xs.push(v)` -> `xs = ...;`).
#[allow(clippy::too_many_arguments)]
fn emit_expr_stmt(
    expr: &HirExpr,
    indent: usize,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    http_error_rid: Option<&str>,
    enclosing_return_type: Option<&HirType>,
) -> String {
    let pad = " ".repeat(indent * 4);
    let emit_owned = |e: &HirExpr| {
        emit_expr_with(
            e,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            OwnershipMode::Owned,
            None,
        )
    };
    match expr {
        // Auto-reassignment for value-semantic mutator methods called as a
        // bare statement (Task 2 corollary — `list_sort_value_semantics.vox`,
        // one of Task 1b's eight goldens: `test_sort_by_key_bare_statement_reassigns`
        // does `xs.sort_by_key(f)` with no assignment and expects `xs` updated).
        //
        // Vox's interpreter (`eval/stmt.rs`'s `HirStmt::Expr` arm) evaluates a
        // bare `recv.method(...)` call and, when `recv` is a plain identifier
        // and the result has the same runtime kind (List/Str/Object) as the
        // current binding, writes the result back via `set_mut` — so idioms
        // like `xs.push(y)`, `xs.reverse()`, `xs.sort_by_key(f)` "just work"
        // without `xs = `. Native codegen has no runtime kind dispatch, so
        // this mirrors that heuristic with a static allowlist of the
        // value-semantic list mutators `try_emit_list_method`/
        // `try_emit_list_hof` (method_emit.rs) already lower to
        // expression-returning blocks: emit `name = <call>;` instead of a
        // bare `<call>;`, so the block's result is bound back to `name`
        // exactly like an explicit `xs = xs.push(y)`.
        HirExpr::MethodCall(obj, method_name, ..)
            if matches!(obj.as_ref(), HirExpr::Ident(..))
                && VALUE_SEMANTIC_LIST_MUTATORS.contains(&method_name.as_str()) =>
        {
            let HirExpr::Ident(name, _) = obj.as_ref() else {
                unreachable!();
            };
            format!("{pad}{name} = {};\n", emit_owned(expr))
        }
        HirExpr::Block(stmts, _) => {
            let mut s = format!("{pad}{{\n");
            s.push_str(&emit_stmt_seq(
                stmts,
                indent + 1,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
                http_error_rid,
                enclosing_return_type,
            ));
            s.push_str(&format!("{pad}}}\n"));
            s
        }
        HirExpr::If(cond, then_b, else_b, _) => {
            let mut s = format!("{pad}if {} {{\n", emit_owned(cond));
            s.push_str(&emit_stmt_seq(
                then_b,
                indent + 1,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
                http_error_rid,
                enclosing_return_type,
            ));
            s.push_str(&format!("{pad}}}"));
            if let Some(eb) = else_b {
                s.push_str(" else {\n");
                s.push_str(&emit_stmt_seq(
                    eb,
                    indent + 1,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    http_error_rid,
                    enclosing_return_type,
                ));
                s.push_str(&format!("{pad}}}"));
            }
            s.push('\n');
            s
        }
        HirExpr::Match(obj, arms, _) => {
            let matches_result = super::method_emit::is_db_table_op_call(obj)
                && arms.iter().any(|a| {
                    matches!(
                        &a.pattern,
                        HirPattern::Constructor(n, _, _) if n == "Ok" || n == "Error"
                    )
                });
            let scrutinee = if matches_result {
                super::method_emit::with_db_result_mode(|| emit_owned(obj))
            } else {
                emit_owned(obj)
            };
            let arm_pad = " ".repeat((indent + 1) * 4);
            let mut s = format!("{pad}match {scrutinee} {{\n");
            for arm in arms {
                s.push_str(&format!(
                    "{arm_pad}{} => {{\n",
                    emit_pattern(&arm.pattern, is_route, is_actor, mutation_tx)
                ));
                s.push_str(&emit_expr_stmt(
                    &arm.body,
                    indent + 2,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    http_error_rid,
                    enclosing_return_type,
                ));
                s.push_str(&format!("{arm_pad}}}\n"));
            }
            s.push_str(&format!("{pad}}}\n"));
            s
        }
        _ => format!("{pad}{};\n", emit_owned(expr)),
    }
}

/// Emit one statement for script-mode `main` (no route/actor return wrapping).
pub fn emit_main_stmt(
    stmt: &HirStmt,
    indent: usize,
    inferred_types: Option<&HashMap<Span, HirType>>,
) -> String {
    emit_stmt(
        stmt,
        indent,
        false,
        false,
        false,
        inferred_types,
        None,
        None,
        None,
    )
}

/// Emit an assignment l-value target without adding `.clone()`.
///
/// The standard `emit_expr_with` appends `.clone()` to every identifier,
/// which produces invalid Rust like `j.clone() = rhs`. This function emits
/// a bare identifier or a simple field-access path instead.
fn emit_assign_target(
    expr: &HirExpr,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
) -> String {
    match expr {
        HirExpr::Ident(n, _) => n.clone(),
        HirExpr::FieldAccess(obj, field, _) => {
            format!(
                "{}.{}",
                emit_assign_target(obj, inferred_types, usage),
                field
            )
        }
        // Index on the LHS of an assignment (`xs[i] = v`) needs a raw,
        // assignable lvalue `xs[i as usize]` — NOT the Option-returning
        // `.get(i).cloned()` READ form (which is not an lvalue -> E0070). The
        // index is itself a read expression.
        HirExpr::Index(obj, idx, _) => format!(
            "{}[{} as usize]",
            emit_assign_target(obj, inferred_types, usage),
            emit_expr_with(
                idx,
                false,
                false,
                false,
                inferred_types,
                usage,
                OwnershipMode::Owned,
                None,
            ),
        ),
        // Fallback: use the generic emitter for complex lvalues.
        other => emit_expr_with(
            other,
            false,
            false,
            false,
            inferred_types,
            usage,
            OwnershipMode::Owned,
            None,
        ),
    }
}

/// Emit the actor-owned loop reduction/GC prelude (reduction counter bump,
/// yield, heap collect check). Emitted at the top of every `while` / `loop`
/// body when `is_actor` is true.
///
/// Extracted from `emit_stmt`'s While and Loop arms per CR-A1: the identical
/// 6-line block appeared twice, each contributing ~2 DPs to the caller.
fn push_actor_loop_prelude(s: &mut String, pad: &str) {
    s.push_str(&format!("{pad}    ctx.reduction_count += 1;\n"));
    s.push_str(&format!(
        "{pad}    if ctx.reduction_count >= ctx.max_reductions {{\n"
    ));
    s.push_str(&format!("{pad}        ctx.reduction_count = 0;\n"));
    s.push_str(&format!(
        "{pad}        if ctx.heap.should_collect() {{ ctx.heap.collect(); }}\n"
    ));
    s.push_str(&format!("{pad}        tokio::task::yield_now().await;\n"));
    s.push_str(&format!("{pad}    }}\n"));
}

/// Emit a `return` statement, handling actor scaffolding, route wrapping,
/// and plain returns.
///
/// Extracted from `emit_stmt`'s Return arm per CR-A1: the inline block
/// contributed ~7 decision points (is_actor + if-let + is_route + mutation_tx
/// combinations).
#[allow(clippy::too_many_arguments)]
fn emit_return_stmt(
    value: Option<&HirExpr>,
    pad: &str,
    is_actor: bool,
    is_route: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    http_error_rid: Option<&str>,
    enclosing_return_type: Option<&HirType>,
) -> String {
    if is_actor {
        if let Some(v) = value {
            format!(
                "{pad}let _ = {}; // return ignored in actor; scaffolding only\n",
                emit_expr_with(
                    v,
                    is_route,
                    is_actor,
                    mutation_tx,
                    inferred_types,
                    usage,
                    OwnershipMode::Owned,
                    None,
                )
            )
        } else {
            format!("{pad}// return ignored in actor; scaffolding only\n")
        }
    } else if let Some(v) = value {
        let expr_str = if let HirExpr::Call(callee, args, _, _) = v
            && let HirExpr::Ident(name, _) = callee.as_ref()
            && name == "Ok"
            && args.len() == 1
            && let HirExpr::ObjectLit(fields, _) = &args[0].value
            && let Some(struct_name) =
                enclosing_return_type.and_then(super::types::result_ok_struct_name)
        {
            let props: Vec<String> = fields
                .iter()
                .map(|(k, field_expr)| {
                    format!(
                        "{k}: {}",
                        emit_expr_with(
                            field_expr,
                            is_route,
                            is_actor,
                            mutation_tx,
                            inferred_types,
                            usage,
                            OwnershipMode::Owned,
                            enclosing_return_type,
                        )
                    )
                })
                .collect();
            format!("Ok({struct_name} {{ {} }})", props.join(", "))
        } else if let HirExpr::ObjectLit(..) = v
            && let Some(struct_name) = enclosing_return_type.and_then(super::types::struct_name)
        {
            // `fn f() to Table { return { .. } }`: the literal emits as JSON; convert it
            // through serde so omitted optional fields still default.
            let json = emit_expr_with(
                v,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
                OwnershipMode::Owned,
                None,
            );
            if json.starts_with("serde_json::json!") {
                format!(
                    "serde_json::from_value::<{struct_name}>({json}).expect(\"vox codegen: object literal as {struct_name}\")"
                )
            } else {
                // Typeck already resolved the literal to the struct; it emitted a struct literal.
                json
            }
        } else {
            emit_expr_with(
                v,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
                OwnershipMode::Owned,
                enclosing_return_type,
            )
        };
        let rid_tok = http_error_rid.unwrap_or("None");
        let route_inference_safe_expr = if is_route {
            route_json_shortcut(v, is_route, is_actor, mutation_tx, inferred_types, usage)
        } else {
            None
        };
        if is_route && mutation_tx {
            let inner = route_inference_safe_expr.unwrap_or_else(|| format!(
                "serde_json::to_value({}).map_err(|e| vox_db::StoreError::Serialization(format!(\"{{}}\", e)))?",
                expr_str
            ));
            format!("{pad}return Ok(Json({inner}));\n")
        } else if is_route {
            let inner = route_inference_safe_expr.unwrap_or_else(|| format!(
                "serde_json::to_value({expr}).map_err(|e| (\n    StatusCode::INTERNAL_SERVER_ERROR,\n    Json(vox_http_client::envelope::error_json(\"SERIALIZATION_ERROR\", format!(\"{{}}\", e), {rid}, None)),\n))?",
                expr = expr_str,
                rid = rid_tok,
            ));
            format!("{pad}return Ok(Json({inner}));\n")
        } else {
            let wrapped =
                super::types::wrap_vox_json_return_value(&expr_str, enclosing_return_type);
            if super::script_db::activity_journal_inner() {
                if let Some(payload) = wrapped
                    .strip_prefix("Err(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    format!("{pad}return Err(anyhow::anyhow!({payload}));\n")
                } else {
                    format!("{pad}return {wrapped};\n")
                }
            } else {
                format!("{pad}return {wrapped};\n")
            }
        }
    } else if is_route {
        format!("{pad}return Ok(Json(serde_json::Value::Null));\n")
    } else {
        format!("{pad}return;\n")
    }
}

/// When one side of an `is`/`isnt` comparison is a `Some(..)` constructor and the
/// other is a `.get(i)` call, return the two emitted operands unchanged (beyond
/// normal ownership-mode emission).
///
/// `<list/map>.get(i)` lowers to Rust `Vec::get`/`HashMap::get`, which return a
/// *borrow* (`Option<&T>`); the interpreter's `.get` is value-semantic, so
/// `try_emit_list_method`'s own `"get"` arm (`method_emit.rs`) already appends
/// `.cloned()` to produce an owned `Option<T>` that type-checks against the
/// owned `Some(..)` on the other side. This function used to append a *second*
/// `.cloned()` here — a leftover from before that arm did its own cloning —
/// which produced `Option<T>: .cloned()` (E0599, `cloned` is only defined on
/// `Option<&T>`/iterators) once the method-call path started cloning itself.
/// Shared by the binary `is` path and the `assert(x is y)` → `assert_eq!` path.
/// Returns `None` when the pattern doesn't apply (operands are emitted
/// unchanged by the caller).
fn normalize_get_vs_some<F>(l: &HirExpr, r: &HirExpr, emit: &F) -> Option<(String, String)>
where
    F: Fn(&HirExpr, OwnershipMode) -> String,
{
    let is_some_ctor = |e: &HirExpr| {
        matches!(e, HirExpr::Call(callee, _, _, _)
            if matches!(callee.as_ref(), HirExpr::Ident(n, _) if n == "Some"))
    };
    let is_borrowing_get =
        |e: &HirExpr| matches!(e, HirExpr::MethodCall(_, m, _, _, _) if m == "get");
    if (is_some_ctor(r) && is_borrowing_get(l)) || (is_some_ctor(l) && is_borrowing_get(r)) {
        Some((emit(l, OwnershipMode::Owned), emit(r, OwnershipMode::Owned)))
    } else {
        None
    }
}

/// Emit a binary expression, handling the Pipe short-circuit and the
/// arithmetic-vs-comparison borrow distinction.
///
/// Extracted from `emit_expr_with` per CR-A1: the 13-arm op match + the Pipe
/// early-return + the arithmetic `&` decoration contributed ~15 DPs inline.
fn emit_binary_expr<F>(
    op: &HirBinOp,
    l: &HirExpr,
    r: &HirExpr,
    bin_span: &Span,
    inferred_types: Option<&HashMap<Span, HirType>>,
    emit: &F,
) -> String
where
    F: Fn(&HirExpr, OwnershipMode) -> String,
{
    if matches!(op, HirBinOp::Pipe) {
        return format!(
            "{}({})",
            emit(r, OwnershipMode::Owned),
            emit(l, OwnershipMode::Owned)
        );
    }
    // `x is null` / `x isnt null` are Option None-checks. `null` is a bare Ident in
    // HIR (not a Rust value), so `== null` is invalid Rust — lower to `.is_none()` /
    // `.is_some()` on the non-null operand.
    if matches!(op, HirBinOp::Is | HirBinOp::Isnt) {
        let is_null = |e: &HirExpr| matches!(e, HirExpr::Ident(n, _) if n == "null");
        let opt = if is_null(r) {
            Some(l)
        } else if is_null(l) {
            Some(r)
        } else {
            None
        };
        if let Some(opt_expr) = opt {
            let method = if matches!(op, HirBinOp::Is) {
                "is_none"
            } else {
                "is_some"
            };
            return format!("({}).{}()", emit(opt_expr, OwnershipMode::Owned), method);
        }
        // Normalize a `<list/map>.get(i) is/isnt Some(..)` comparison: the
        // borrowing `.get` (`Option<&T>`) is `.cloned()` to an owned `Option<T>`
        // so it type-checks against the owned `Some(..)`. See
        // `normalize_get_vs_some`.
        if let Some((ls, rs)) = normalize_get_vs_some(l, r, emit) {
            let cmp = if matches!(op, HirBinOp::Is) {
                "=="
            } else {
                "!="
            };
            return format!("({} {} {})", ls, cmp, rs);
        }
    }
    let op_str = match op {
        HirBinOp::Add => "+",
        HirBinOp::Sub => "-",
        HirBinOp::Mul => "*",
        HirBinOp::Div => "/",
        HirBinOp::Lt => "<",
        HirBinOp::Gt => ">",
        HirBinOp::Lte => "<=",
        HirBinOp::Gte => ">=",
        HirBinOp::And => "&&",
        HirBinOp::Or => "||",
        HirBinOp::Is => "==",
        HirBinOp::Isnt => "!=",
        HirBinOp::Mod => "%",
        HirBinOp::Pipe => unreachable!("handled above"),
    };
    // String concatenation: the interpreter auto-stringifies the non-`str`
    // operand (`eval/expr.rs`: `(Add, Str(a), other) => format!(...)`), and
    // typeck types `str + X` as `str` regardless of `X`. Match that here with
    // `format!`, which `Display`s BOTH operands — correct for `str + str` AND
    // `str + <numeric>` (e.g. `s + 5`). Without this, `str + numeric` emits
    // `String + i64`, which has no `Add` impl and fails to compile (the program
    // type-checks but the generated Rust does not).
    if matches!(op, HirBinOp::Add) {
        let is_str_concat = matches!(l, HirExpr::StringLit(..))
            || matches!(r, HirExpr::StringLit(..))
            || inferred_types
                .and_then(|m| m.get(bin_span))
                .is_some_and(|t| matches!(t, HirType::Named(n) if n == "str"));
        if is_str_concat {
            return format!(
                "format!(\"{{}}{{}}\", {}, {})",
                emit(l, OwnershipMode::Owned),
                emit(r, OwnershipMode::Owned),
            );
        }
    }
    // All remaining `+ - * /` (and `%` etc.) are numeric — string concatenation
    // is handled above, and typeck restricts `- * / %` to numeric operands. Plain
    // infix with no borrow: `i64 + i64`, `f64 * f64`, `Decimal - Decimal` all work
    // by value (this also removes the old spurious `1 + &2` unused-borrow).
    //
    // Comparisons wrap each side so `expr as i64 < n` lowers to
    // `(expr as i64) < n` — otherwise rustc parses `<` as the start of generic
    // arguments on the cast type (E0433-style parse error on script builds).
    // Mixed int/float numerics: the interpreter promotes the int side to float
    // (`Int op Float → Float`), but Rust has no `i64 op f64` impls (E0277).
    // When one side is known-int and the other known-float, cast the int side.
    let mut l_txt = emit(l, OwnershipMode::Owned);
    let mut r_txt = emit(r, OwnershipMode::Owned);
    if matches!(
        op,
        HirBinOp::Add
            | HirBinOp::Sub
            | HirBinOp::Mul
            | HirBinOp::Div
            | HirBinOp::Mod
            | HirBinOp::Lt
            | HirBinOp::Gt
            | HirBinOp::Lte
            | HirBinOp::Gte
            | HirBinOp::Is
            | HirBinOp::Isnt
    ) {
        let lk = numeric_kind(l, inferred_types);
        let rk = numeric_kind(r, inferred_types);
        match (lk, rk) {
            (Some("int"), Some("float")) => l_txt = format!("(({l_txt}) as f64)"),
            (Some("float"), Some("int")) => r_txt = format!("(({r_txt}) as f64)"),
            _ => {}
        }
    }
    let (l, r) = (l_txt, r_txt);
    if matches!(
        op,
        HirBinOp::Lt | HirBinOp::Gt | HirBinOp::Lte | HirBinOp::Gte
    ) {
        format!("(({l}) {op_str} ({r}))")
    } else {
        format!("({l} {op_str} {r})")
    }
}

/// Best-effort numeric classification of an operand: `Some("int")` /
/// `Some("float")` from a literal or the typechecker's span-keyed inference,
/// `None` when unknown. Used for int→float promotion in `emit_binary_expr`.
fn numeric_kind(
    e: &HirExpr,
    inferred_types: Option<&HashMap<Span, HirType>>,
) -> Option<&'static str> {
    match e {
        HirExpr::IntLit(..) => Some("int"),
        HirExpr::FloatLit(..) => Some("float"),
        HirExpr::Ident(_, span)
        | HirExpr::FieldAccess(_, _, span)
        | HirExpr::MethodCall(_, _, _, _, span)
        | HirExpr::Call(_, _, _, span)
        | HirExpr::Index(_, _, span)
        | HirExpr::Binary(_, _, _, span) => {
            match inferred_types.and_then(|m| m.get(span)) {
                Some(HirType::Named(n)) if n == "int" => Some("int"),
                Some(HirType::Named(n)) if n == "float" => Some("float"),
                _ => {
                    // `int(x)` / `float(x)` conversion calls are definitive even
                    // without span-type info (the script lane's map is sparse).
                    if let HirExpr::Call(callee, _, _, _) = e
                        && let HirExpr::Ident(n, _) = callee.as_ref()
                        && (n == "int" || n == "float")
                    {
                        return Some(if n == "int" { "int" } else { "float" });
                    }
                    None
                }
            }
        }
        _ => None,
    }
}

/// Emit an identifier reference, applying ownership mode and copy/move heuristics.
///
/// Extracted from `emit_expr_with`'s Ident arm per CR-A1: the arm had ~5 DPs
/// (namespace bypass, is_copy nested match, is_last_use, mode match).
fn emit_ident_expr(
    n: &str,
    span: &vox_compiler::ast::span::Span,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    mode: OwnershipMode,
) -> String {
    // `null` is Vox's typed None literal (typeck binds it as a `Constructor`
    // of type `Option[T]`). In value position it lowers to Rust `None`; the
    // `is null` / `isnt null` comparison forms are handled earlier in
    // `emit_binary_expr` (→ `.is_none()` / `.is_some()`).
    if n == "null" {
        return "None".to_string();
    }
    if n == "Unit" {
        return "()".to_string();
    }
    // These identifiers are always passed bare — no `.clone()` or `.as_str()`.
    if n == "request"
        || n == "std"
        || n == "fs"
        || n.chars().next().is_some_and(|c| c.is_uppercase())
    {
        return n.to_string();
    }
    let is_copy = inferred_types.and_then(|m| m.get(span)).is_some_and(|t| {
        matches!(
            t,
            HirType::Named(name) if matches!(name.as_str(), "int" | "bool" | "float" | "char" | "dec")
        ) || matches!(t, HirType::Unit | HirType::Decimal)
    });
    if is_copy {
        n.to_string()
    } else if usage.is_some_and(|u| u.is_last_use(n, *span)) {
        // Last use of a non-Copy type: move it.
        n.to_string()
    } else {
        match mode {
            OwnershipMode::Owned => format!("{}.clone()", n),
            OwnershipMode::Borrowed => {
                // Borrow without cloning. A `str`-typed value uses `.as_str()`
                // (what the borrowing string builtins expect); anything else
                // uses a plain reference — `&Vec<T>` coerces to `&[T]`, `&T` to
                // `&T`. Emitting `.as_str()` unconditionally (the prior behavior)
                // produced uncompilable Rust the moment a non-string argument was
                // borrowed, a latent landmine for widening borrow inference.
                let is_str = inferred_types
                    .and_then(|m| m.get(span))
                    .is_some_and(|t| matches!(t, HirType::Named(name) if name == "str"));
                if is_str {
                    format!("{}.as_str()", n)
                } else {
                    format!("&{}", n)
                }
            }
        }
    }
}

/// True when a subscript/`get` key expression is string-typed — either a string
/// literal or an expression whose inferred type is `str`. Distinguishes
/// object/JSON keyed lookup (`obj[key]`, `VoxJson::get(String)`) from list
/// indexing (`xs[i]`, `Vec::get(usize)`); mirrors the interpreter's
/// `(Object, Str)` vs `(List, Int)` Index arms in eval/expr.rs.
pub(super) fn index_key_is_string(
    idx: &HirExpr,
    inferred_types: Option<&HashMap<Span, HirType>>,
) -> bool {
    match idx {
        HirExpr::StringLit(..) => true,
        HirExpr::Ident(_, span)
        | HirExpr::FieldAccess(_, _, span)
        | HirExpr::MethodCall(_, _, _, _, span)
        | HirExpr::Call(_, _, _, span)
        | HirExpr::Index(_, _, span)
        | HirExpr::Binary(_, _, _, span) => inferred_types
            .and_then(|m| m.get(span))
            .is_some_and(|t| matches!(t, HirType::Named(n) if n == "str")),
        _ => false,
    }
}

pub(super) fn emit_pattern(
    pat: &HirPattern,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
) -> String {
    match pat {
        HirPattern::Ident(n, _) => n.clone(),
        HirPattern::Wildcard(_) => "_".into(),
        HirPattern::Literal(lit, _) => emit_expr_with(
            lit,
            is_route,
            is_actor,
            mutation_tx,
            None,
            None,
            OwnershipMode::Owned,
            None,
        ),
        HirPattern::Tuple(pats, _) => format!(
            "({})",
            pats.iter()
                .map(|p| emit_pattern(p, is_route, is_actor, mutation_tx))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        HirPattern::Constructor(n, pats, _) => {
            // Vox `Error(msg)` is the Result error constructor; Rust spells it `Err`.
            let rust_name = if n == "Error" { "Err" } else { n.as_str() };
            if pats.is_empty() {
                rust_name.to_string()
            } else {
                format!(
                    "{}({})",
                    rust_name,
                    pats.iter()
                        .map(|p| emit_pattern(p, is_route, is_actor, mutation_tx))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
    }
}

/// Emit one HIR expression as a Rust expression string (for nested codegen / tools).
pub fn emit_expr(expr: &HirExpr) -> String {
    emit_expr_with(
        expr,
        false,
        false,
        false,
        None,
        None,
        OwnershipMode::Owned,
        None,
    )
}

pub(super) fn emit_expr_with(
    expr: &HirExpr,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
    mode: OwnershipMode,
    fn_return_type: Option<&HirType>,
) -> String {
    let fallible_db = mutation_tx;
    let emit = |e: &HirExpr, m: OwnershipMode| {
        emit_expr_with(
            e,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            m,
            fn_return_type,
        )
    };
    if let Some(s) = super::stmt_expr_tail::try_emit_expr_tail(
        expr,
        is_route,
        is_actor,
        mutation_tx,
        fallible_db,
        inferred_types,
        usage,
        mode,
        fn_return_type,
        &emit,
    ) {
        return s;
    }
    match expr {
        // Append the `i64` suffix (Task 2 corollary — `int_overflow_boundary.vox`,
        // one of Task 1b's eight goldens): an unsuffixed Rust integer literal
        // defaults to `i32` unless surrounding context forces a wider type.
        // Vox `int` is always `i64`, and `i64::MAX` (9223372036854775807)
        // overflows `i32`'s literal range, so a bare `let x = 9223372036854775807;`
        // with no type annotation fails to compile (E0600-adjacent "literal out
        // of range for `i32`"). Match `HirExpr::FloatLit`'s existing `f64`
        // suffix below for the same reason.
        HirExpr::IntLit(v, _) => format!("{v}i64"),
        // Append the `f64` suffix so whole-number floats stay floats: Rust's
        // `f64::to_string()` renders `0.0` as `"0"`, which would otherwise emit
        // as an `i32` and break type unification (e.g. a `match` arm `0.0`
        // among `f64` arms -> E0308). Vox `float` is always `f64`.
        HirExpr::FloatLit(v, _) => format!("{v}f64"),
        HirExpr::StringLit(v, _) => {
            let escaped = escape_rust_double_quoted_content(v).replace('\n', "\\n");
            match mode {
                OwnershipMode::Owned => format!("\"{escaped}\".to_string()"),
                OwnershipMode::Borrowed => format!("\"{escaped}\""),
            }
        }
        HirExpr::BoolLit(v, _) => v.to_string(),
        HirExpr::DecimalLit(v, _) => {
            format!("rust_decimal::Decimal::from_str_exact(\"{v}\").unwrap()")
        }
        HirExpr::ListLit(elements, _) => format!(
            "vec![{}]",
            elements
                .iter()
                .map(|e| emit(e, OwnershipMode::Owned))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        HirExpr::TupleLit(elements, _) => format!(
            "({})",
            elements
                .iter()
                .map(|e| emit(e, OwnershipMode::Owned))
                .collect::<Vec<_>>()
                .join(", ")
        ),

        HirExpr::Ident(n, span) => emit_ident_expr(n, span, inferred_types, usage, mode),
        HirExpr::Binary(op, l, r, bin_span) => {
            emit_binary_expr(op, l, r, bin_span, inferred_types, &emit)
        }
        HirExpr::Call(callee, args, is_await, _) => {
            if let HirExpr::Ident(n, _) = &**callee
                && let Some(s) = emit_builtin_ident_call(n, args, &emit, inferred_types)
            {
                return s;
            }
            // std.* call forms (std.fs.read, std.json.parse, OpenClaw.X,
            // Browser.X, etc.) — see helper below.
            if let Some(s) = try_emit_namespace_call(
                callee,
                args,
                *is_await,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
            ) {
                return s;
            }
            let c = emit(callee, OwnershipMode::Owned);
            let a: Vec<_> = args
                .iter()
                .map(|arg| emit(&arg.value, OwnershipMode::Owned))
                .collect();
            let script_auto_await = (super::script_db::script_db_emit_mode()
                || super::script_db::app_lane_mode())
                && matches!(callee.as_ref(), HirExpr::Ident(name, _) if super::script_db::script_async_call(name));
            if *is_await || script_auto_await {
                format!("{}({}).await", c, a.join(", "))
            } else {
                format!("{}({})", c, a.join(", "))
            }
        }
        HirExpr::Index(obj, idx, _) => {
            // Vox indexing returns `Option[T]` (interpreter eval::expr Index arm
            // wraps in `VoxValue::Option`; typeck `list[i] : Option[T]`), so
            // `match xs[i] { Some(v) => .. None => .. }` is the idiomatic form.
            // Emit `.get(i).cloned()` -> `Option<T>` rather than raw `xs[i]`
            // (which returns `T` and panics out of bounds) so the Option match
            // typechecks and bounds are safe.
            //
            // A STRING-typed key means object subscript (`obj[key]`, interpreter
            // eval::expr Index arm `(Object, Str)`), which lowers to
            // `VoxJson::get(String) -> Option<VoxJson>` — already owned, no
            // `.cloned()`, and never cast to `usize` (E0308/E0605 otherwise).
            if index_key_is_string(idx, inferred_types) {
                format!(
                    "{}.get({})",
                    emit(obj, OwnershipMode::Owned),
                    emit(idx, OwnershipMode::Owned)
                )
            } else {
                format!(
                    "{}.get({} as usize).cloned()",
                    emit(obj, OwnershipMode::Owned),
                    emit(idx, OwnershipMode::Owned)
                )
            }
        }
        // Frontend/web-only constructs must never panic the codegen pass.
        // Emit a `compile_error!` so rustc surfaces a clear, actionable message
        // instead of the Vox compiler aborting opaquely.
        // Codes come from the parity matrix (feature_matrix.rs) so they stay in sync.
        HirExpr::Jsx(..) | HirExpr::JsxSelfClosing(..) | HirExpr::JsxFragment(..) => {
            let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::Jsx), Target::RustAxum);
            format!(r#"compile_error!("{}: {}")"#, cell.code, cell.message)
        }
        HirExpr::AsyncView(..) => {
            let cell =
                unsupported_diagnostic(Feature::Expr(ExprFeature::AsyncView), Target::RustAxum);
            format!(r#"compile_error!("{}: {}")"#, cell.code, cell.message)
        }
        // `spawn expr` → `tokio::spawn(async move { expr })` → JoinHandle.
        // The actor-runtime ProcessHandle is the higher-level abstraction; for
        // bare spawn-expressions in script/server context tokio is correct.
        HirExpr::Spawn(target, _) => {
            let inner = emit(target, OwnershipMode::Owned);
            format!("tokio::spawn(async move {{ {inner} }})")
        }
        // `workflow.version("id", min, max)` — a deploy-time version gate.
        // Task 6.1 (ADR-021): generated `workflow` fns are pure passthrough
        // shells — `emit_workflow_body` proxies the *entire* call straight to
        // `interpret_workflow_durable` and never runs `emit_stmt`/`emit_expr`
        // over the workflow's own body (see `durability_lower.rs`). The real
        // `workflow.version(...)` gate is the interpreter's `WorkflowPatch`
        // handling (`vox-workflow-runtime::workflow::run::handle_workflow_patch`),
        // driven from the *interpreted* HIR, not from any Rust codegen'd for
        // this expression. This arm is therefore unreachable on the workflow
        // path; a `compile_error!` here previously misfired as "unimplemented"
        // for code that Task 1.2–1.4 already backs at runtime. Emit an inert
        // unit expression so a stray/misplaced `workflow.version(...)` (e.g.
        // outside a `workflow` body, a case the type checker should reject
        // before codegen) does not hard-fail the build here.
        HirExpr::WorkflowVersion(_) => "()".to_string(),
        HirExpr::With(..) => {
            let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::With), Target::RustAxum);
            format!(r#"compile_error!("{}: {}")"#, cell.code, cell.message)
        }
        // All other variants are handled by try_emit_expr_tail above.
        // Reaching here is a delegate-order bug — name the variant for easier diagnosis.
        other => unreachable!(
            "HIR expr variant {:?} was not handled by stmt_expr_tail (delegate order bug)",
            std::mem::discriminant(other)
        ),
    }
}

/// Try to emit a namespaced call: `std.fs.read(path)`, `OpenClaw.X(...)`,
/// `Browser.X(...)`, or `fs.X(...)`. Returns `None` if the call shape
/// doesn't match a namespace path, so the caller falls through to
/// generic Fn dispatch.
///
/// Extracted from `emit_expr_with` per CR-A1 plan §5.6 — the nested
/// if-let chains here contributed ~10-12 decision points and made the
/// caller hard to read.
#[allow(clippy::too_many_arguments)]
fn try_emit_namespace_call(
    callee: &HirExpr,
    args: &[HirArg],
    is_await: bool,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
) -> Option<String> {
    let HirExpr::FieldAccess(namespace_expr, fn_name, _) = callee else {
        return None;
    };
    let emit_owned = |e: &HirExpr| {
        emit_expr_with(
            e,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            OwnershipMode::Owned,
            None,
        )
    };
    let with_await = |s: String| -> String { if is_await { format!("{}.await", s) } else { s } };

    // Shape 1: `Module.fn(args)` where Module is OpenClaw / Browser / Scrape / fs.
    if let HirExpr::Ident(module_name, _) = namespace_expr.as_ref() {
        let a: Vec<_> = args.iter().map(|arg| emit_owned(&arg.value)).collect();
        if module_name == "OpenClaw"
            || module_name == "Browser"
            || module_name == "Scrape"
            || module_name == "Agent"
        {
            if let Some(expr) = emit_openclaw_or_browser_registry_call(module_name, fn_name, &a) {
                return Some(expr);
            }
        } else if module_name == "fs"
            && let Some(call) = std_namespace_runtime_call("fs", fn_name, &a)
        {
            return Some(call);
        }
    }

    // Shape 2: `std.fn(args)` — root-namespace call.
    if let HirExpr::Ident(std_kw, _) = namespace_expr.as_ref()
        && std_kw == "std"
    {
        let a = emit_call_args_with_borrow_inference(
            args,
            "std",
            fn_name,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
        );
        if let Some(call) = emit_registry_runtime_call("std", fn_name, &a) {
            return Some(with_await(call));
        }
    }

    // Shape 3: `std.ns.fn(args)` — nested-namespace call.
    if let HirExpr::FieldAccess(std_expr, ns_name, _) = namespace_expr.as_ref()
        && let HirExpr::Ident(std_kw, _) = std_expr.as_ref()
        && std_kw == "std"
    {
        let a = emit_call_args_with_borrow_inference(
            args,
            ns_name,
            fn_name,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
        );
        if let Some(b) = std_namespace_runtime_call(ns_name.as_str(), fn_name.as_str(), &a) {
            return Some(with_await(b));
        }
        // Native-only sub-namespaces (mobile, crypto) have no Rust equivalents —
        // emitting `::std::mobile::...` would produce invalid Rust. Emit a
        // compile_error! so rustc surfaces a clear actionable message (CR-F4).
        if matches!(ns_name.as_str(), "mobile" | "crypto") {
            return Some(format!(
                r#"compile_error!("vox.codegen_rust.native_namespace_in_server: \
                    `std.{ns}.*` is only available in native/mobile compiled targets, \
                    not the Rust server target")"#,
                ns = ns_name,
            ));
        }
        let call = format!("::std::{}::{}({})", ns_name, fn_name, a.join(", "));
        return Some(with_await(call));
    }
    None
}

/// Lower a sequence of call arguments with per-position
/// `is_builtin_arg_borrowed(ns, fn, i)` borrow inference. Used by both
/// the `std.fn(...)` and `std.ns.fn(...)` shapes — pulled out to keep
/// `try_emit_namespace_call` readable.
#[allow(clippy::too_many_arguments)]
fn emit_call_args_with_borrow_inference(
    args: &[HirArg],
    namespace: &str,
    fn_name: &str,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
) -> Vec<String> {
    args.iter()
        .enumerate()
        .map(|(i, arg)| {
            let mode = if is_builtin_arg_borrowed(namespace, fn_name, i) {
                OwnershipMode::Borrowed
            } else {
                OwnershipMode::Owned
            };
            emit_expr_with(
                &arg.value,
                is_route,
                is_actor,
                mutation_tx,
                inferred_types,
                usage,
                mode,
                None,
            )
        })
        .collect()
}

/// In a route-handler return position, side-step the serde_json
/// inference dead-ends `Ok(...)` / `Err(...)` (Result<T, _> with
/// unconstrained T) and `[]` (Vec<_> with unconstrained element
/// type) by emitting a `serde_json::json!` literal directly. The
/// wire shape matches what `serde_json::to_value` would have produced
/// for the corresponding Vox Result / List.
///
/// Returns `None` when the expression isn't one of the inference-
/// fragile shapes; the caller then falls back to the generic
/// `serde_json::to_value(...)` form.
///
/// Per the 2026-05-23 slot-2 todo-auth bring-up.
fn route_json_shortcut(
    v: &HirExpr,
    is_route: bool,
    is_actor: bool,
    mutation_tx: bool,
    inferred_types: Option<&HashMap<Span, HirType>>,
    usage: Option<&super::usage::UsageTracker>,
) -> Option<String> {
    let emit = |e: &HirExpr| {
        emit_expr_with(
            e,
            is_route,
            is_actor,
            mutation_tx,
            inferred_types,
            usage,
            OwnershipMode::Owned,
            None,
        )
    };
    match v {
        HirExpr::Call(callee, args, _await, _span) => {
            if let HirExpr::Ident(name, _) = &**callee
                && args.len() == 1
            {
                match name.as_str() {
                    "Ok" => Some(format!(
                        "serde_json::json!({{ \"Ok\": {} }})",
                        emit(&args[0].value)
                    )),
                    "Error" | "Err" => Some(format!(
                        "serde_json::json!({{ \"Err\": {} }})",
                        emit(&args[0].value)
                    )),
                    _ => None,
                }
            } else {
                None
            }
        }
        HirExpr::ListLit(items, _) if items.is_empty() => {
            Some("serde_json::Value::Array(Vec::new())".to_string())
        }
        _ => None,
    }
}

/// Emit `str(e)` / one `print(..)` argument as a Rust expression yielding a
/// `String` — the SSOT-matching surface text
/// (`vox_actor_runtime::builtins::vox_display`, mirroring the interpreter's
/// `vox_value_display`). Task 2 Step 5.
///
/// `Some(x)` / `Ok(x)` / `Error(x)`/`Err(x)` / bare `None` and tuple
/// literals are special-cased at codegen time (recursive `format!`),
/// **not** routed through `vox_display(&serde_json::to_value(...))`,
/// for two different reasons:
///  - `Ok(x)`/`Err(x)`: `Result<T, E>` is `Serialize` only when both `T`
///    and `E` are; a bare literal leaves `E` unconstrained, which is a
///    compile error (E0282) rather than a runtime one. See
///    `route_json_shortcut` above, which hits the identical dead end for
///    route-return position and solves it the same way: never call
///    `to_value` on the untyped literal at all.
///  - `Some(x)`/`None`: serde's `Option<T>` impl is *transparent*
///    (`Some(x)` serializes as `x`'s own JSON, `None` as `null`), so a
///    round trip through `Value` would make `Some(0)` and a bare `0`
///    indistinguishable — there's no tag to recover the "Option-ness"
///    from on the other side.
///  - `(a, b)` tuples: JSON has no tuple type; `serde_json::to_value` on a
///    Rust tuple produces a JSON *array*, which `vox_display` would then
///    render as `[a, b]` — losing the `(a, b)` surface form entirely.
///
/// Recursing through this same function for the *inner* value(s) means a
/// nested literal (`Some((1, 2))`, `Ok(Some(1))`, …) still renders
/// correctly. Idents/method-calls/etc. whose *inferred type* is
/// `Option[T]`/`Result[T, E]` (Task 2 re-review, Important — "Option
/// display via serde") go through [`emit_typed_display_of`] instead, for
/// the exact same reason as the literal case: serde's `Option`/`Result`
/// impls are tag-transparent, so `let x = Some(3); str(x)` would otherwise
/// fall through to the generic `vox_display(&serde_json::to_value(x))`
/// path below and print the bare `3` — matching what `Some(3)` itself
/// serializes to — instead of `Some(3)`. Anything else (no type info, or a
/// non-Option/Result type) falls through to that generic path, which is
/// exact for every shape JSON can represent losslessly (null/bool/number/
/// string/array/object).
fn emit_display_arg<F>(
    e: &HirExpr,
    emit: &F,
    inferred_types: Option<&HashMap<Span, HirType>>,
) -> String
where
    F: Fn(&HirExpr, OwnershipMode) -> String,
{
    if let HirExpr::Ident(name, _) = e
        && name == "None"
    {
        return "\"None\".to_string()".to_string();
    }
    // `null` is a distinct Vox value from the `None` constructor (interpreter:
    // `eval/mod.rs` binds `null` to `VoxValue::Null`, display "null"; `None`
    // constructs `VoxValue::Option(None)`, display "None" — see
    // `eval/builtins.rs`'s `vox_value_display`). Native codegen collapses both
    // to Rust's `None` token (`emit_ident_expr`'s `n == "null"` arm) and
    // typeck infers `null`'s type as `Option[T]` too, so without this check
    // `null` would fall into the `Option[T]` branch below and print "None"
    // instead of "null", diverging from the interpreter
    // (`display_composites.vox`'s `print(str(null))` case).
    if let HirExpr::Ident(name, _) = e
        && name == "null"
    {
        return "\"null\".to_string()".to_string();
    }
    if let HirExpr::TupleLit(items, _) = e {
        let parts: Vec<String> = items
            .iter()
            .map(|it| emit_display_arg(it, emit, inferred_types))
            .collect();
        return format!(
            "format!(\"({{}})\", vec![{}].join(\", \"))",
            parts.join(", ")
        );
    }
    if let HirExpr::Call(callee, args, _, _) = e
        && let HirExpr::Ident(name, _) = callee.as_ref()
        && args.len() == 1
    {
        let tag = match name.as_str() {
            "Some" => Some("Some"),
            "Ok" => Some("Ok"),
            "Error" | "Err" => Some("Err"),
            _ => None,
        };
        if let Some(tag) = tag {
            let inner = emit_display_arg(&args[0].value, emit, inferred_types);
            return format!("format!(\"{tag}({{}})\", {inner})");
        }
    }
    if let Some(ty) =
        inferred_types.and_then(|m| m.get(&super::stmt_expr_tail::hir_expr_span(e)))
        // `Ty::to_hir_type` (`typeck/ty.rs`) lowercases only `option`'s tag —
        // `Result`'s stays capitalized (see its own `HirType::Generic("Result", ..)`
        // arm right above `option`'s in that match) — so match each spelling
        // exactly as that conversion emits it, not a case-insensitive guess.
        && matches!(ty, HirType::Generic(n, _) if n == "option" || n == "Result")
    {
        return emit_typed_display_of(&emit(e, OwnershipMode::Owned), ty);
    }
    emit_generic_display(&emit(e, OwnershipMode::Owned))
}

/// The generic, JSON-round-trip display fallback shared by
/// [`emit_display_arg`] and [`emit_typed_display_of`]'s base case.
fn emit_generic_display(rust_expr: &str) -> String {
    format!(
        "vox_actor_runtime::builtins::vox_display(&serde_json::to_value(&({rust_expr})).unwrap_or_default())"
    )
}

/// Type-directed counterpart to [`emit_display_arg`]'s literal-shape
/// special cases, for a value that is *already* a Rust expression string
/// (e.g. a match-bound identifier during recursion) paired with its known
/// Vox type. Recurses through `Option[T]`/`Result[T, E]` so a typed,
/// non-literal value — not just a literal `Some(..)`/`Ok(..)` call —
/// renders as `Some(3)`/`Ok(1)`/`Err(..)`/`None`, matching the
/// interpreter's `vox_value_display` on both tiers.
fn emit_typed_display_of(rust_expr: &str, ty: &HirType) -> String {
    match ty {
        // Lowercase "option" — matches `Ty::to_hir_type`'s
        // `HirType::Generic("option".into(), ..)` arm (`typeck/ty.rs`), unlike
        // `Result`, whose tag stays capitalized there.
        HirType::Generic(name, args) if name == "option" => {
            let inner = args
                .first()
                .map(|t| emit_typed_display_of("__vox_v", t))
                .unwrap_or_else(|| emit_generic_display("__vox_v"));
            format!(
                "match ({rust_expr}) {{ Some(__vox_v) => format!(\"Some({{}})\", {inner}), None => \"None\".to_string() }}"
            )
        }
        HirType::Generic(name, args) if name == "Result" => {
            let ok_inner = args
                .first()
                .map(|t| emit_typed_display_of("__vox_v", t))
                .unwrap_or_else(|| emit_generic_display("__vox_v"));
            let err_inner = args
                .get(1)
                .map(|t| emit_typed_display_of("__vox_e", t))
                .unwrap_or_else(|| emit_generic_display("__vox_e"));
            format!(
                "match ({rust_expr}) {{ Ok(__vox_v) => format!(\"Ok({{}})\", {ok_inner}), Err(__vox_e) => format!(\"Err({{}})\", {err_inner}) }}"
            )
        }
        _ => emit_generic_display(rust_expr),
    }
}

/// Try to emit a builtin function call by name (the `Call(Ident("..."), ...)`
/// shape). Returns `None` if the ident isn't a recognized builtin, in which
/// case the caller falls through to namespace / generic dispatch.
///
/// Extracted from `emit_expr_with` per CR-A1 plan §5.6 refactoring pass:
/// the inline if-chain contributed ~16 decision points and obscured the
/// dispatcher pattern.
fn emit_builtin_ident_call<F>(
    name: &str,
    args: &[HirArg],
    emit: &F,
    inferred_types: Option<&HashMap<Span, HirType>>,
) -> Option<String>
where
    F: Fn(&HirExpr, OwnershipMode) -> String,
{
    match (name, args.len()) {
        // broadcast(msg) — actor handler body emit. Pushes the payload
        // through SubscriptionManager::notify_payload keyed on the
        // runtime-resolved actor name (env var VOX_BROADCAST_CHANNEL,
        // set when the actor body is spawned). The payload is
        // as_string-coerced so broadcast(42) and broadcast("hi") both
        // work. Symmetric send side that pairs with the SSE handler's
        // subscribe_payload(...) bridge (B5).
        ("broadcast", 1) => Some(format!(
            "{{ let __vox_mgr = ::vox_actor_runtime::SubscriptionManager::default(); \
             let __vox_ch = std::env::var(\"VOX_BROADCAST_CHANNEL\").unwrap_or_default(); \
             __vox_mgr.notify_payload(&__vox_ch, as_string(&({}))).await; }}",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // Task 2 Step 5 (interpreter-first execution, PR 2): route through
        // `vox_actor_runtime::builtins::vox_display` — the native-tier twin
        // of the interpreter's `vox_value_display` — instead of the older
        // `as_string` helper (which round-tripped through
        // `serde_json::Value::to_string()` and produced JSON-shaped output,
        // e.g. `{"a":1}` / `[1,"two"]`, not the Vox surface form
        // `{a: 1}` / `(1, two)`). See `emit_display_arg` below.
        ("str", 1) => Some(emit_display_arg(&args[0].value, &emit, inferred_types)),
        // `int(x)` numeric conversion — interpreter truncates floats
        // (`f as i64`) and passes ints through; `as i64` matches both.
        // (String parsing, which the interpreter also supports, has no
        // type-directed emission here yet; a cast on a String is an honest
        // compile error rather than a silent misparse.)
        ("int", 1) => Some(format!(
            "(({}) as i64)",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // `float(x)` numeric conversion — interpreter widens ints (`n as f64`) and
        // passes floats through; `as f64` matches both. String parsing has no
        // type-directed emission here yet (same stance as `int`).
        ("float", 1) => Some(format!(
            "(({}) as f64)",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        ("assert", 1) => {
            if let HirExpr::Binary(HirBinOp::Is, l, r, _) = &args[0].value {
                // Apply the same borrowing-`.get` vs `Some(..)` normalization as
                // the binary `is` path, so `assert(xs.get(i) is Some(..))` emits a
                // type-correct `assert_eq!` (Option<T> on both sides).
                let (ls, rs) =
                    normalize_get_vs_some(l.as_ref(), r.as_ref(), emit).unwrap_or_else(|| {
                        (
                            emit(l.as_ref(), OwnershipMode::Owned),
                            emit(r.as_ref(), OwnershipMode::Owned),
                        )
                    });
                Some(format!("assert_eq!({}, {})", ls, rs))
            } else {
                Some(format!(
                    "assert!({})",
                    emit(&args[0].value, OwnershipMode::Owned)
                ))
            }
        }
        ("assert_eq", n) if n >= 2 => Some(format!(
            "assert_eq!({}, {})",
            emit(&args[0].value, OwnershipMode::Owned),
            emit(&args[1].value, OwnershipMode::Owned)
        )),
        ("assert_ne", n) if n >= 2 => Some(format!(
            "assert_ne!({}, {})",
            emit(&args[0].value, OwnershipMode::Owned),
            emit(&args[1].value, OwnershipMode::Owned)
        )),
        // `print` accepts n >= 1 args, joined by a single space — matches
        // the interpreter's `call_global_builtin("print", ...)`
        // (`crates/vox-compiler/src/eval/builtins.rs`), which maps
        // `vox_value_display` over every arg and joins with `" "`. Each
        // arg goes through the same `emit_display_arg` as `str`.
        ("print", n) if n >= 1 => Some(format!(
            "println!(\"{{}}\", vec![{}].join(\" \"))",
            args.iter()
                .map(|a| emit_display_arg(&a.value, &emit, inferred_types))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        // len works on Vec / String / &str (db.Table.all() lowers to Vec).
        // Rust `.len()` is `usize`; Vox `int` is `i64`.
        ("len", 1) => Some(format!(
            "({}).len() as i64",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // Vox `Error(VariantName(payload))` is the Result-error
        // constructor. The Vox surface spells it `Error(...)` (matches
        // the ADT-variant terminology); Rust's std spells it `Err(...)`.
        // Without this rewrite, codegen emits a bare `Error(...)` call
        // and rustc errors with "cannot find function Error". Per the
        // 2026-05-23 slot-2 todo-auth bring-up.
        //
        // Type inference at the `return` site is the route wrapper's
        // job — see `emit_stmt`'s HirStmt::Return arm for route
        // contexts, which now wraps Err(...) in `serde_json::json!`
        // form so `serde_json::to_value` doesn't choke on Result<T, _>
        // with unconstrained T.
        ("Error", 1) => Some(format!(
            "Err({})",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // `panic` is a Rust macro, not a function — emit `panic!(..)`.
        ("panic", 1) => Some(format!(
            "panic!(\"{{}}\", {})",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // `range(n)` / `range(start, end)` materialize an integer list, matching
        // the interpreter (which returns a `VoxValue::List` of ints).
        ("range", 1) => Some(format!(
            "(0..({}) as i64).map(|__i| __i as i64).collect::<Vec<i64>>()",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        ("range", 2) => Some(format!(
            "(({}) as i64..({}) as i64).map(|__i| __i as i64).collect::<Vec<i64>>()",
            emit(&args[0].value, OwnershipMode::Owned),
            emit(&args[1].value, OwnershipMode::Owned)
        )),
        // `abs`/`floor`/`ceil`/`round`/`sqrt` as free functions (Task 2
        // corollary — `float_formatting.vox`, one of Task 1b's eight
        // goldens). Both `i64` and `f64` have a `.abs()` inherent method in
        // Rust, so `(expr).abs()` is valid for either of `abs`'s two typeck
        // signatures (`(int) -> int` or the Float special case in
        // `typeck/checker/expr.rs`) without branching on the arg's type here;
        // the other three are Float-only per `typeck/builtins.rs`, so the
        // same direct-method-call shape is unconditionally correct.
        ("abs" | "floor" | "ceil" | "round" | "sqrt", 1) => Some(format!(
            "({}).{name}()",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        // chr(code: int) -> str — matches eval/builtins.rs (`char::from_u32(n as u32)` with replacement fallback).
        ("chr", 1) => Some(format!(
            "char::from_u32(({}) as u32).unwrap_or(char::REPLACEMENT_CHARACTER).to_string()",
            emit(&args[0].value, OwnershipMode::Owned)
        )),
        _ => None,
    }
}

/// Raw `vox_actor_runtime::builtins::…` invoke (`std.*` root calls).
fn emit_registry_runtime_call(namespace: &str, fn_name: &str, args: &[String]) -> Option<String> {
    let entry = lookup_builtin(namespace, fn_name, args.len())?;
    let symbol = entry.runtime_symbol?;
    let kinds: Vec<BuiltinArgKind> = if entry.arg_kinds.is_empty() {
        vec![BuiltinArgKind::Str; args.len()]
    } else {
        entry.arg_kinds.to_vec()
    };
    if kinds.len() != args.len() {
        return None;
    }
    let mut parts = Vec::with_capacity(args.len());
    for (k, a) in kinds.iter().zip(args.iter()) {
        parts.push(match k {
            BuiltinArgKind::Str => format!("({a}).as_str()"),
            BuiltinArgKind::Bool => a.clone(),
            BuiltinArgKind::Int => format!("({a}) as u64"),
        });
    }
    Some(format!("{}({})", symbol, parts.join(", ")))
}

/// `OpenClaw.*` / `Browser.*` → Vox `Result` ADT (`Browser` is `wasm32`-guarded).
fn emit_openclaw_or_browser_registry_call(
    module_name: &str,
    fn_name: &str,
    args: &[String],
) -> Option<String> {
    let inv = emit_registry_runtime_call(module_name, fn_name, args)?;
    let entry = lookup_builtin(module_name, fn_name, args.len())?;
    let inner = if entry.returns_unit {
        format!("match {inv} {{ Ok(()) => Ok(()), Err(m) => Error(m) }}")
    } else {
        format!("match {inv} {{ Ok(v) => Ok(v), Err(m) => Error(m) }}")
    };
    if module_name == "Browser" {
        Some(format!(
            "({{ #[cfg(target_arch = \"wasm32\")] {{ Error(\"Browser.* is not available in WASI scripts\".to_string()) }} #[cfg(not(target_arch = \"wasm32\"))] {{ {inner} }} }})"
        ))
    } else {
        Some(format!("({inner})"))
    }
}

/// Helper to determine if a builtin function argument should be passed by reference.
fn is_builtin_arg_borrowed(namespace: &str, fn_name: &str, arg_index: usize) -> bool {
    matches!(
        (namespace, fn_name, arg_index),
        ("fs", "read" | "read_to_string" | "write" | "remove_file", 0)
            | ("path", "exists" | "is_dir" | "is_file", 0)
            | ("env", "get" | "set" | "remove", 0)
            | ("http", "get" | "post" | "put" | "delete", 0)
            | ("std", "print" | "println", _)
    )
}

#[cfg(test)]
mod scrape_emit_tests {
    use super::emit_openclaw_or_browser_registry_call;

    #[test]
    fn scrape_lowers_to_runtime_symbol_without_wasm_guard() {
        let out = emit_openclaw_or_browser_registry_call("Scrape", "fetch", &["url".to_string()])
            .expect("Scrape.fetch should be in the builtin registry");
        assert!(
            out.contains("vox_actor_runtime::builtins::vox_scrape_fetch((url).as_str())"),
            "unexpected emit: {out}"
        );
        // Static scraping is pure-Rust — it must NOT carry the Browser wasm32 guard.
        assert!(
            !out.contains("wasm32"),
            "Scrape.* must not be wasm-guarded: {out}"
        );
        assert!(out.contains("Ok(v) => Ok(v)") && out.contains("Err(m) => Error(m)"));
    }

    #[test]
    fn scrape_select_attr_lowers_three_args() {
        let out = emit_openclaw_or_browser_registry_call(
            "Scrape",
            "select_attr",
            &["h".to_string(), "a".to_string(), "href".to_string()],
        )
        .expect("Scrape.select_attr in registry");
        assert!(
            out.contains("vox_scrape_select_attr((h).as_str(), (a).as_str(), (href).as_str())"),
            "unexpected emit: {out}"
        );
    }

    #[test]
    fn browser_still_wasm_guarded() {
        let out = emit_openclaw_or_browser_registry_call(
            "Browser",
            "text",
            &["p".to_string(), "s".to_string()],
        )
        .expect("Browser.text in registry");
        assert!(
            out.contains("wasm32"),
            "Browser.* must keep the wasm guard: {out}"
        );
    }

    #[test]
    fn agent_emits_correctly() {
        let out = emit_openclaw_or_browser_registry_call(
            "Agent",
            "call",
            &["method".to_string(), "params".to_string()],
        )
        .expect("Agent.call in registry");
        assert!(
            out.contains(
                "vox_actor_runtime::builtins::vox_agent_call((method).as_str(), (params).as_str())"
            ),
            "unexpected emit: {out}"
        );
    }
}

#[cfg(test)]
mod borrow_emission_tests {
    use super::OwnershipMode;
    use super::emit_ident_expr;
    use std::collections::HashMap;
    use vox_compiler::ast::span::Span;
    use vox_compiler::hir::HirType;

    fn typed(name: &str) -> (Span, HashMap<Span, HirType>) {
        let span = Span::new(0, 0);
        let mut m = HashMap::new();
        m.insert(span, HirType::Named(name.to_string()));
        (span, m)
    }

    /// `str`-typed borrowed args keep `.as_str()` (what borrowing string builtins
    /// expect) — preserves existing behavior, no golden churn.
    #[test]
    fn borrowed_str_emits_as_str() {
        let (span, types) = typed("str");
        let out = emit_ident_expr("x", &span, Some(&types), None, OwnershipMode::Borrowed);
        assert_eq!(out, "x.as_str()");
    }

    /// Non-`str` borrowed args emit a plain reference, NOT `.as_str()` (which
    /// would be uncompilable on a `Vec`/struct). This is the latent-bug fix:
    /// before, this returned `x.as_str()` regardless of type.
    #[test]
    fn borrowed_non_str_emits_reference() {
        let (span, types) = typed("MyRecord");
        let out = emit_ident_expr("x", &span, Some(&types), None, OwnershipMode::Borrowed);
        assert_eq!(out, "&x", "non-str borrow must be `&x`, not `.as_str()`");
    }

    /// Owned, non-last-use, non-Copy still clones (unchanged).
    #[test]
    fn owned_non_copy_still_clones() {
        let (span, types) = typed("str");
        let out = emit_ident_expr("x", &span, Some(&types), None, OwnershipMode::Owned);
        assert_eq!(out, "x.clone()");
    }
}

/// Emit a Rust closure for a bare Vox lambda (used by HOF method lowering, e.g.
/// `method_emit`). Params are left UNANNOTATED unless `annotate` is set (only the
/// list-HOF predicate lowering sets it, where the param type can't otherwise be
/// inferred — E0282). Closure VALUES returned/assigned are `Rc::new`-wrapped by
/// the caller to match the `Rc<dyn Fn>` repr in `types.rs`. (Ported from #231:
/// main's `stmt_expr.rs` is canonical for the rest; this helper is net-new.)
// Note: tests for parity matrix routing are below.
pub(super) fn emit_bare_lambda<F>(
    params: &[vox_compiler::hir::HirParam],
    body: &HirExpr,
    annotate: bool,
    emit_owned: &F,
) -> String
where
    F: Fn(&HirExpr) -> String,
{
    let param_strs: Vec<String> = params
        .iter()
        .map(|p| match (annotate, &p.type_ann) {
            (true, Some(ty)) => format!("{}: {}", p.name, super::types::emit_type(ty)),
            _ => p.name.clone(),
        })
        .collect();
    format!("move |{}| {}", param_strs.join(", "), emit_owned(body))
}

#[cfg(test)]
mod rust_emit_exhaustiveness_tests {
    use vox_compiler::feature_matrix::{ExprFeature, Feature, unsupported_diagnostic};
    use vox_compiler::target::Target;

    #[test]
    fn jsx_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::Jsx), Target::RustAxum);
        // Matrix declares JSX frontend-only; code must be the canonical parity code.
        assert_eq!(
            cell.code,
            vox_compiler::typeck::diagnostics::codes::PARITY_FRONTEND_ONLY
        );
    }

    #[test]
    fn async_view_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::AsyncView), Target::RustAxum);
        assert_eq!(
            cell.code,
            vox_compiler::typeck::diagnostics::codes::PARITY_FRONTEND_ONLY
        );
    }

    #[test]
    fn with_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::With), Target::RustAxum);
        assert_eq!(
            cell.code,
            vox_compiler::typeck::diagnostics::codes::PARITY_UNIMPLEMENTED
        );
    }

    #[test]
    fn workflow_version_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(
            Feature::Expr(ExprFeature::WorkflowVersion),
            Target::RustAxum,
        );
        assert_eq!(
            cell.code,
            vox_compiler::typeck::diagnostics::codes::PARITY_UNIMPLEMENTED
        );
    }

    #[test]
    fn rust_axum_and_tauri_agree_on_unsupported_exprs() {
        // Both Rust shells share the same emitter — their parity status must be identical.
        for feat in [
            ExprFeature::Jsx,
            ExprFeature::AsyncView,
            ExprFeature::With,
            ExprFeature::WorkflowVersion,
        ] {
            let axum = unsupported_diagnostic(Feature::Expr(feat), Target::RustAxum);
            let tauri = unsupported_diagnostic(Feature::Expr(feat), Target::RustTauri);
            assert_eq!(
                axum.code, tauri.code,
                "RustAxum/RustTauri must agree on code for {feat:?}"
            );
        }
    }
}

#[cfg(test)]
mod semcov_escape_tests {
    use super::escape_rust_double_quoted_content;

    #[test]
    fn escapes_backslash_before_quote_in_correct_order() {
        // Catches: wrong replace ordering — escaping " first then \ would double-escape
        // the inserted backslashes and corrupt the literal. Backslash MUST be escaped first.
        assert_eq!(escape_rust_double_quoted_content("a\"b"), "a\\\"b");
        assert_eq!(escape_rust_double_quoted_content("a\\b"), "a\\\\b");
        // Combined: input `\"` -> `\\` then `\"` => `\\\"`.
        assert_eq!(escape_rust_double_quoted_content("\\\""), "\\\\\\\"");
        // Plain text is untouched (content-only, no surrounding quotes added).
        assert_eq!(escape_rust_double_quoted_content("plain"), "plain");
    }
}

#[cfg(test)]
mod chr_builtin_tests {
    #[test]
    fn emits_char_from_u32_for_chr_builtin() {
        let src = "fn letter_a() to str { return chr(65) }";
        let module =
            vox_compiler::parser::parse_script(vox_compiler::lexer::lex(src)).expect("parse");
        let mut hir = vox_compiler::hir::lower_module(&module);
        let _ = vox_compiler::typeck::typecheck_hir_module(src, &mut hir);
        let f = hir.functions.first().expect("at least one function");
        let out = crate::codegen_rust::emit::emit_fn(f, Some(&hir.inferred_types), &[]);
        assert!(
            out.contains("char::from_u32"),
            "chr(65) must emit char::from_u32; got:\n{out}"
        );
        assert!(
            !out.contains("chr.clone()"),
            "chr(65) must not emit chr.clone(); got:\n{out}"
        );
    }
}

#[cfg(test)]
mod stmt_list_mutator_tests {
    fn emit_first_fn(src: &str) -> String {
        let module =
            vox_compiler::parser::parse_script(vox_compiler::lexer::lex(src)).expect("parse");
        let mut hir = vox_compiler::hir::lower_module(&module);
        let _ = vox_compiler::typeck::typecheck_hir_module(src, &mut hir);
        let f = hir.functions.first().expect("at least one function");
        crate::codegen_rust::emit::emit_fn(f, Some(&hir.inferred_types), &[])
    }

    #[test]
    fn if_stmt_ending_in_list_push_writes_back_without_let_discard() {
        let out = emit_first_fn(
            "fn collect(tags: list[str]) to list[str] {
                let mut kept: list[str] = []
                for tag in tags {
                    if true {
                        kept.push(tag)
                    }
                }
                return kept
            }",
        );
        assert!(
            out.contains("kept = "),
            "statement-position if ending in kept.push(tag) must write back to kept; got:\n{out}"
        );
        assert!(
            !out.contains("let _ = "),
            "statement-position if must not wrap kept.push(tag) in `let _ =`; got:\n{out}"
        );
    }

    #[test]
    fn match_stmt_bare_and_block_arms_write_back_list_push() {
        let out = emit_first_fn(
            "fn collect_matches(a: Option[int], b: Option[int]) to list[int] {
                let mut out: list[int] = []
                match a {
                    Some(v) => out.push(v)
                    None => {}
                }
                match b {
                    Some(v) => {
                        out.push(v)
                    }
                    None => {}
                }
                return out
            }",
        );
        let write_backs = out.matches("out = ({").count();
        assert_eq!(
            write_backs, 2,
            "both bare and block match arms must emit `out = ...;` write-backs; got:\n{out}"
        );
    }

    #[test]
    fn expr_position_if_keeps_value_returning_form_without_semicolon() {
        let out = emit_first_fn(
            "fn pick(cond: bool) to int {
                let x = if cond { 1 } else { 2 }
                return x
            }",
        );
        assert!(
            out.contains("let x = if cond"),
            "expression-position if must remain attached to let binding; got:\n{out}"
        );
        assert!(
            out.contains("1i64\n") && !out.contains("1i64;\n"),
            "expression-position if branch tail must not have a semicolon; got:\n{out}"
        );
        assert!(
            out.contains("2i64\n") && !out.contains("2i64;\n"),
            "expression-position else branch tail must not have a semicolon; got:\n{out}"
        );
    }

    #[test]
    fn tail_return_match_keeps_value_returning_arms_without_semicolon() {
        let out = emit_first_fn(
            "fn pick_opt(x: Option[int]) to int {
                match x {
                    Some(v) => v
                    None => 0
                }
            }",
        );
        assert!(
            out.contains("match x"),
            "tail match must be emitted; got:\n{out}"
        );
        assert!(
            out.contains("0i64\n") && !out.contains("0i64;\n"),
            "tail-return match arm must not end with a semicolon; got:\n{out}"
        );
    }
}
