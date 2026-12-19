//! `@ai` runtime dispatch wiring at the HIR level.
//!
//! An `@ai` function lowers to an `async fn` whose body calls
//! `vox_actor_runtime::llm::llm_chat` (see `vox-codegen` `ai_fixture/llm.rs`). For that
//! dispatch to be reachable, every direct call to an `@ai` function — and, transitively,
//! to any function made async by such a call — must be awaited. [`await_llm_calls`]
//! marks those call sites; [`validate_llm_dispatch`] reports the shapes the lowering
//! cannot express.

use std::collections::HashSet;

use crate::ast::span::Span;
use crate::hir::db_op_walk::{
    for_each_hir_expr_in_module, for_each_hir_expr_in_module_mut, walk_expr, walk_stmts,
};
use crate::hir::validate::HirValidationError;
use crate::hir::{HirExpr, HirModule};

fn calls_any(expr: &HirExpr, names: &HashSet<String>) -> bool {
    matches!(expr, HirExpr::Call(callee, ..) if matches!(callee.as_ref(), HirExpr::Ident(n, _) if names.contains(n)))
}

/// Names of every function whose call must be awaited because it reaches an `@ai` dispatch.
#[must_use]
pub fn llm_async_fn_names(hir: &HirModule) -> HashSet<String> {
    let mut names: HashSet<String> = hir
        .functions
        .iter()
        .filter(|f| f.is_llm)
        .map(|f| f.name.clone())
        .collect();
    if names.is_empty() {
        return names;
    }
    loop {
        let callers: Vec<String> = hir
            .functions
            .iter()
            .filter(|f| !names.contains(&f.name))
            .filter(|f| {
                let mut hit = false;
                walk_stmts(&f.body, &mut |e| hit |= calls_any(e, &names));
                hit
            })
            .map(|f| f.name.clone())
            .collect();
        if callers.is_empty() {
            return names;
        }
        names.extend(callers);
    }
}

/// Mark every call to an `@ai` function (or a caller made async by one) as awaited.
pub fn await_llm_calls(hir: &mut HirModule) {
    let names = llm_async_fn_names(hir);
    if names.is_empty() {
        return;
    }
    for_each_hir_expr_in_module_mut(hir, &mut |e| {
        if calls_any(e, &names)
            && let HirExpr::Call(_, _, is_await, _) = e
        {
            *is_await = true;
        }
    });
}

/// Structural checks for `@ai` dispatch (see [`crate::hir::validate::validate_module`]).
#[must_use]
pub fn validate_llm_dispatch(module: &HirModule) -> Vec<HirValidationError> {
    let mut errors = Vec::new();
    for f in module.functions.iter().filter(|f| f.is_llm) {
        if f.llm_model.as_deref().is_some_and(|m| m.trim().is_empty()) {
            errors.push(HirValidationError {
                message: format!("@ai function '{}' has an empty model", f.name),
                span: f.span,
                correction_hint: Some(
                    "Give a provider/model id, e.g. @ai(model = \"openrouter/auto\"), or drop `model` to use the configured default"
                        .into(),
                ),
            });
        }
    }
    let names = llm_async_fn_names(module);
    if names.is_empty() {
        return errors;
    }
    let mut seen = HashSet::<Span>::new();
    for_each_hir_expr_in_module(module, &mut |e| {
        let HirExpr::Lambda(_, _, body, _, _) = e else {
            return;
        };
        walk_expr(body, &mut |inner| {
            if let HirExpr::Call(callee, _, _, span) = inner
                && let HirExpr::Ident(n, _) = callee.as_ref()
                && names.contains(n)
                && seen.insert(*span)
            {
                errors.push(HirValidationError {
                    message: format!(
                        "call to @ai function '{n}' inside a lambda cannot await its model dispatch"
                    ),
                    span: *span,
                    correction_hint: Some(format!(
                        "Call '{n}' outside the lambda (e.g. `let r = {n}(...)`) and use the result inside it"
                    )),
                });
            }
        });
    });
    errors
}
