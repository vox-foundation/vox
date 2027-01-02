use super::value::VoxValue;
use super::{EvalError, Interpreter};
use crate::feature_matrix::{ExprFeature, Feature, unsupported_diagnostic};
use crate::hir::nodes::{HirBinOp, HirExpr, HirUnOp};
use crate::target::Target;

/// Normalize a bare constructor value into its canonical runtime form.
///
/// Zero-arg constructors (`None`) and the ADT constructor names (`Ok`, `Err`,
/// `Some`) are stored in scope as `Constructor("None")` etc. because they
/// can also appear as callables.  When used as a *value* (in `return None`,
/// `let x = None`, `?` operator, etc.) we need the real runtime shape.
///
/// One-arg constructors (`Some`, `Ok`, `Err`) are NOT normalized here because
/// they still need their inner value; only the zero-arg `None` case is safe
/// to resolve.
///
/// Call sites: `HirStmt::Return`, `HirExpr::Try`, and any place where a bare
/// Constructor would otherwise be passed downstream without being applied.
pub(crate) fn normalize_constructor(val: VoxValue) -> VoxValue {
    match val {
        VoxValue::Constructor(ref n) if n == "None" => VoxValue::Option(None),
        other => other,
    }
}

/// Refuse a user function whose declared Python effect is outside the grant.
///
/// `Python` requires namespace `py`. `PythonUnverified` requires
/// `py.unverified`. `py:allow` does not satisfy the unverified check.
pub(crate) fn deny_declared_python(interp: &Interpreter, fn_name: &str) -> Result<(), EvalError> {
    if interp.python_fns.contains(fn_name) && !interp.caps.allows_namespace("py") {
        return Err(EvalError::CapabilityDenied {
            ns: "py".into(),
            method: fn_name.to_string(),
        });
    }
    if interp.python_unverified_fns.contains(fn_name)
        && !interp.caps.allows_namespace("py.unverified")
    {
        return Err(EvalError::CapabilityDenied {
            ns: "py.unverified".into(),
            method: fn_name.to_string(),
        });
    }
    Ok(())
}

#[inline(never)]
pub fn eval_expr(interp: &mut Interpreter, expr: &HirExpr) -> Result<VoxValue, EvalError> {
    interp.track_step()?;
    match expr {
        HirExpr::IntLit(value, _) => Ok(VoxValue::Int(*value)),
        HirExpr::FloatLit(value, _) => Ok(VoxValue::Float(*value)),
        HirExpr::StringLit(value, _) => Ok(VoxValue::Str(value.clone().into())),
        HirExpr::BoolLit(value, _) => Ok(VoxValue::Bool(*value)),
        HirExpr::Ident(name, _) => {
            if let Some(val) = interp.scope.get(name) {
                Ok(val.clone())
            } else if let Some(val) = interp.module_scope.get(name) {
                Ok(val.clone())
            } else if matches!(
                name.as_str(),
                "print"
                    | "range"
                    | "str"
                    | "int"
                    | "float"
                    | "len"
                    | "assert"
                    | "chr"
                    | "abs"
                    | "max"
                    | "min"
                    | "sorted"
                    | "sum"
                    | "bool"
                    | "type_of"
                    // floor/ceil/round/sqrt as free functions (Task 2
                    // corollary — `float_formatting.vox`, one of Task 1b's
                    // eight goldens, calls `floor(1.9)` etc. rather than
                    // `(1.9).floor()`). This match only recognizes the bare
                    // *identifier* as a builtin-function placeholder;
                    // `eval/builtins.rs`'s `call_global_builtin` (which this
                    // placeholder's `Call` site dispatches to) already has
                    // the dispatch arms.
                    | "floor"
                    | "ceil"
                    | "round"
                    | "sqrt"
                    | "workflow_wait"
                    | "workflow_wait_signal"
            ) {
                // Return a placeholder function for builtins
                Ok(VoxValue::Fn {
                    params: vec!["args".into()],
                    body: std::rc::Rc::new(vec![]), // Not used for builtins
                    env: interp.scope.clone(),
                    name: String::new(),
                    is_versioned: false,
                    is_traced: false,
                })
            } else {
                Err(EvalError::UndefinedVariable(name.clone()))
            }
        }
        HirExpr::ListLit(elems, _) => {
            let mut list = Vec::new();
            for e in elems {
                list.push(eval_expr(interp, e)?);
            }
            Ok(VoxValue::list(list))
        }
        HirExpr::TupleLit(elems, _) => {
            let mut items = Vec::with_capacity(elems.len());
            for e in elems {
                items.push(eval_expr(interp, e)?);
            }
            Ok(VoxValue::tuple(items))
        }
        // DecimalLit: fixed-point decimal literal — interp approximates as Float.
        // Exact decimal arithmetic is a future enhancement; for now the corpus
        // programs only use integer arithmetic or float literals.
        HirExpr::DecimalLit(s, _) => {
            // Exact fixed-point decimal — mirrors the Rust codegen path
            // (`rust_decimal::Decimal::from_str_exact`). Falls back to a lenient
            // parse, then zero, so a malformed literal never panics the interp.
            use std::str::FromStr;
            let d = rust_decimal::Decimal::from_str_exact(s)
                .or_else(|_| rust_decimal::Decimal::from_str(s))
                .unwrap_or_default();
            Ok(VoxValue::Decimal(d))
        }
        HirExpr::ObjectLit(fields, _) => {
            let mut obj = Vec::new();
            for (k, v) in fields {
                obj.push((k.clone(), eval_expr(interp, v)?));
            }
            Ok(VoxValue::object(obj))
        }
        HirExpr::Block(stmts, _) => {
            interp.scope.push_frame();
            let mut val = VoxValue::Null;
            for stmt in stmts {
                val = super::stmt::eval_stmt(interp, stmt)?;
                if matches!(
                    val,
                    VoxValue::_Return(_) | VoxValue::_Break | VoxValue::_Continue
                ) {
                    break;
                }
            }
            interp.scope.pop_frame();
            Ok(val)
        }
        HirExpr::Binary(op, left, right, _) => {
            let l = eval_expr(interp, left)?;
            if *op == HirBinOp::And {
                if let VoxValue::Bool(false) = l {
                    return Ok(VoxValue::Bool(false));
                }
                return eval_expr(interp, right);
            }
            if *op == HirBinOp::Or {
                if let VoxValue::Bool(true) = l {
                    return Ok(VoxValue::Bool(true));
                }
                return eval_expr(interp, right);
            }
            // `lhs |> f` = `f(lhs)`: evaluate lhs as the argument, rhs as callee.
            // Pipe is left-associative: `a |> f |> g` = `g(f(a))`.
            if *op == HirBinOp::Pipe {
                // When rhs is a bare builtin identifier (str, int, len, …) that is
                // NOT bound in the current scope, dispatch through call_global_builtin
                // instead of apply_closure. Without this check, eval_expr returns a
                // placeholder Fn with an empty body and apply_closure returns Null.
                if let HirExpr::Ident(name, _) = right.as_ref()
                    && interp.scope.get(name).is_none()
                    && interp.module_scope.get(name).is_none()
                    && let Some(result) =
                        super::builtins::call_global_builtin(name, vec![l.clone()])
                {
                    return Ok(result);
                }
                let callee = eval_expr(interp, right)?;
                if let VoxValue::Fn { ref name, .. } = callee {
                    deny_declared_python(interp, name)?;
                }
                return apply_closure(interp, &callee, vec![l]);
            }
            let r = eval_expr(interp, right)?;
            match (op, l, r) {
                // Integer arithmetic — use checked_* to convert
                // overflow / div-by-zero / mod-by-zero into clean EvalError
                // halts instead of Rust panics that take down the
                // whole interpreter process. Matches the
                // "no silent-wrong-output, no opaque crashes" health
                // commitment from audit doc §10.4.
                (HirBinOp::Add, VoxValue::Int(a), VoxValue::Int(b)) => {
                    a.checked_add(b).map(VoxValue::Int).ok_or_else(|| {
                        EvalError::AssertionFailed(format!("integer overflow: {a} + {b}"))
                    })
                }
                (HirBinOp::Sub, VoxValue::Int(a), VoxValue::Int(b)) => {
                    a.checked_sub(b).map(VoxValue::Int).ok_or_else(|| {
                        EvalError::AssertionFailed(format!("integer underflow: {a} - {b}"))
                    })
                }
                (HirBinOp::Mul, VoxValue::Int(a), VoxValue::Int(b)) => {
                    a.checked_mul(b).map(VoxValue::Int).ok_or_else(|| {
                        EvalError::AssertionFailed(format!("integer overflow: {a} * {b}"))
                    })
                }
                (HirBinOp::Div, VoxValue::Int(_), VoxValue::Int(0)) => Err(
                    EvalError::AssertionFailed("integer division by zero".to_string()),
                ),
                (HirBinOp::Div, VoxValue::Int(a), VoxValue::Int(b)) => {
                    a.checked_div(b).map(VoxValue::Int).ok_or_else(|| {
                        EvalError::AssertionFailed(format!("integer division overflow: {a} / {b}"))
                    })
                }
                (HirBinOp::Mod, VoxValue::Int(_), VoxValue::Int(0)) => Err(
                    EvalError::AssertionFailed("integer modulo by zero".to_string()),
                ),
                (HirBinOp::Mod, VoxValue::Int(a), VoxValue::Int(b)) => {
                    a.checked_rem(b).map(VoxValue::Int).ok_or_else(|| {
                        EvalError::AssertionFailed(format!("integer modulo overflow: {a} % {b}"))
                    })
                }
                // Normalize bare nullary constructors (`None` is stored as
                // Constructor("None") until used as a value) so `opt is None`
                // compares against the canonical Option(None) form on both sides.
                (HirBinOp::Is, a, b) => Ok(VoxValue::Bool(
                    normalize_constructor(a) == normalize_constructor(b),
                )),
                (HirBinOp::Isnt, a, b) => Ok(VoxValue::Bool(
                    normalize_constructor(a) != normalize_constructor(b),
                )),
                (HirBinOp::Lt, VoxValue::Int(a), VoxValue::Int(b)) => Ok(VoxValue::Bool(a < b)),
                (HirBinOp::Gt, VoxValue::Int(a), VoxValue::Int(b)) => Ok(VoxValue::Bool(a > b)),
                (HirBinOp::Lte, VoxValue::Int(a), VoxValue::Int(b)) => Ok(VoxValue::Bool(a <= b)),
                (HirBinOp::Gte, VoxValue::Int(a), VoxValue::Int(b)) => Ok(VoxValue::Bool(a >= b)),
                (HirBinOp::Add, VoxValue::Str(a), other) => {
                    let rhs = super::builtins::vox_value_display(&other);
                    if let Some(limit) = interp.max_string_bytes
                        && a.len().saturating_add(rhs.len()) > limit
                    {
                        return Err(EvalError::StepLimitExceeded);
                    }
                    Ok(VoxValue::Str(format!("{a}{rhs}").into()))
                }
                (HirBinOp::Add, other, VoxValue::Str(b)) => {
                    let lhs = super::builtins::vox_value_display(&other);
                    if let Some(limit) = interp.max_string_bytes
                        && lhs.len().saturating_add(b.len()) > limit
                    {
                        return Err(EvalError::StepLimitExceeded);
                    }
                    Ok(VoxValue::Str(format!("{lhs}{b}").into()))
                }
                (HirBinOp::Add, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a + b))
                }
                (HirBinOp::Sub, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a - b))
                }
                (HirBinOp::Mul, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a * b))
                }
                (HirBinOp::Div, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a / b))
                }
                (HirBinOp::Lt, VoxValue::Float(a), VoxValue::Float(b)) => Ok(VoxValue::Bool(a < b)),
                (HirBinOp::Gt, VoxValue::Float(a), VoxValue::Float(b)) => Ok(VoxValue::Bool(a > b)),
                (HirBinOp::Lte, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool(a <= b))
                }
                (HirBinOp::Gte, VoxValue::Float(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool(a >= b))
                }
                // Exact decimal arithmetic (rust_decimal) — matches the Rust
                // codegen path so `dec` programs run identically in interp.
                (HirBinOp::Add, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Decimal(a + b))
                }
                (HirBinOp::Sub, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Decimal(a - b))
                }
                (HirBinOp::Mul, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Decimal(a * b))
                }
                (HirBinOp::Div, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    if b == rust_decimal::Decimal::ZERO {
                        Err(EvalError::AssertionFailed(
                            "decimal division by zero".to_string(),
                        ))
                    } else {
                        Ok(VoxValue::Decimal(a / b))
                    }
                }
                (HirBinOp::Lt, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Bool(a < b))
                }
                (HirBinOp::Gt, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Bool(a > b))
                }
                (HirBinOp::Lte, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Bool(a <= b))
                }
                (HirBinOp::Gte, VoxValue::Decimal(a), VoxValue::Decimal(b)) => {
                    Ok(VoxValue::Bool(a >= b))
                }
                // Mixed Int/Float — the typechecker promotes these to Float
                // (checker/expr_ops.rs), so the interpreter must compute them in
                // f64 rather than erroring.
                (HirBinOp::Add, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a as f64 + b))
                }
                (HirBinOp::Add, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Float(a + b as f64))
                }
                (HirBinOp::Sub, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a as f64 - b))
                }
                (HirBinOp::Sub, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Float(a - b as f64))
                }
                (HirBinOp::Mul, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a as f64 * b))
                }
                (HirBinOp::Mul, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Float(a * b as f64))
                }
                (HirBinOp::Div, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Float(a as f64 / b))
                }
                (HirBinOp::Div, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Float(a / b as f64))
                }
                (HirBinOp::Lt, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool((a as f64) < b))
                }
                (HirBinOp::Lt, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Bool(a < b as f64))
                }
                (HirBinOp::Gt, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool((a as f64) > b))
                }
                (HirBinOp::Gt, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Bool(a > b as f64))
                }
                (HirBinOp::Lte, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool((a as f64) <= b))
                }
                (HirBinOp::Lte, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Bool(a <= b as f64))
                }
                (HirBinOp::Gte, VoxValue::Int(a), VoxValue::Float(b)) => {
                    Ok(VoxValue::Bool((a as f64) >= b))
                }
                (HirBinOp::Gte, VoxValue::Float(a), VoxValue::Int(b)) => {
                    Ok(VoxValue::Bool(a >= b as f64))
                }
                (HirBinOp::Add, VoxValue::ArrayPlan(left), VoxValue::ArrayPlan(right)) => {
                    Ok(VoxValue::ArrayPlan(left.add(&right)))
                }
                (HirBinOp::Sub, VoxValue::ArrayPlan(left), VoxValue::ArrayPlan(right)) => {
                    Ok(VoxValue::ArrayPlan(left.sub(&right)))
                }
                (HirBinOp::Mul, VoxValue::ArrayPlan(left), VoxValue::ArrayPlan(right)) => {
                    Ok(VoxValue::ArrayPlan(left.mul(&right)))
                }
                (HirBinOp::Div, VoxValue::ArrayPlan(left), VoxValue::ArrayPlan(right)) => {
                    Ok(VoxValue::ArrayPlan(left.div(&right)))
                }
                (op, l, r) => Err(EvalError::AssertionFailed(format!(
                    "unsupported binary op `{op:?}` for operands {} and {}",
                    crate::eval::builtins::vox_value_type_name(&l),
                    crate::eval::builtins::vox_value_type_name(&r),
                ))),
            }
        }
        HirExpr::Unary(op, inner, _) => {
            let v = eval_expr(interp, inner)?;
            match (op, v) {
                (HirUnOp::Not, VoxValue::Bool(b)) => Ok(VoxValue::Bool(!b)),
                (HirUnOp::Neg, VoxValue::Int(n)) => Ok(VoxValue::Int(-n)),
                (HirUnOp::Neg, VoxValue::Float(f)) => Ok(VoxValue::Float(-f)),
                (HirUnOp::Neg, VoxValue::Decimal(d)) => Ok(VoxValue::Decimal(-d)),
                (op, other) => Err(EvalError::AssertionFailed(format!(
                    "unsupported unary op `{op:?}` for operand {}",
                    crate::eval::builtins::vox_value_type_name(&other),
                ))),
            }
        }
        HirExpr::If(cond, then_b, else_b, _) => {
            let c = eval_expr(interp, cond)?;
            let b = match c {
                VoxValue::Bool(b) => b,
                other => {
                    return Err(EvalError::TypeError {
                        expected: "bool",
                        found: super::builtins::vox_value_type_name(&other).into(),
                    });
                }
            };
            if b {
                interp.scope.push_frame();
                let mut val = VoxValue::Null;
                for stmt in then_b {
                    val = super::stmt::eval_stmt(interp, stmt)?;
                    if matches!(
                        val,
                        VoxValue::_Return(_) | VoxValue::_Break | VoxValue::_Continue
                    ) {
                        break;
                    }
                }
                interp.scope.pop_frame();
                Ok(val)
            } else if let Some(el_b) = else_b {
                interp.scope.push_frame();
                let mut val = VoxValue::Null;
                for stmt in el_b {
                    val = super::stmt::eval_stmt(interp, stmt)?;
                    if matches!(
                        val,
                        VoxValue::_Return(_) | VoxValue::_Break | VoxValue::_Continue
                    ) {
                        break;
                    }
                }
                interp.scope.pop_frame();
                Ok(val)
            } else {
                Ok(VoxValue::Null)
            }
        }
        HirExpr::Lambda(params, _, body, _, _) => {
            let b = vec![crate::hir::nodes::HirStmt::Expr {
                expr: *body.clone(),
                span: crate::ast::span::Span::new(0, 0),
            }];
            Ok(VoxValue::Fn {
                params: params.iter().map(|p| p.name.clone()).collect(),
                body: std::rc::Rc::new(b),
                env: interp.scope.clone(),
                name: String::new(),
                is_versioned: false,
                is_traced: false,
            })
        }
        HirExpr::Call(callee, args, _, span) => {
            let mut eval_args = Vec::new();
            for a in args {
                eval_args.push(eval_expr(interp, &a.value)?);
            }
            // Try global built-in first when callee is a bare identifier
            if let HirExpr::Ident(name, _) = callee.as_ref()
                && interp.scope.get(name).is_none()
            {
                if let Some(result) = super::builtins::call_global_builtin(name, eval_args.clone())
                {
                    return Ok(result);
                } else if matches!(name.as_str(), "assert") {
                    // assert returning None means failure
                    return Err(EvalError::AssertionFailed("assert failed".to_string()));
                }
            }
            let c = eval_expr(interp, callee)?;
            if let HirExpr::Ident(name, _) = callee.as_ref() {
                match name.as_str() {
                    "workflow_wait" => {
                        let deadline = match eval_args.first() {
                            Some(VoxValue::Int(n)) => *n,
                            other => {
                                return Err(EvalError::Panic(format!(
                                    "workflow_wait expects int ms, got {other:?}"
                                )));
                            }
                        };
                        return super::activity_hook::dispatch_wait(interp, deadline);
                    }
                    "workflow_wait_signal" => {
                        let key = match eval_args.first() {
                            Some(VoxValue::Str(s)) => s.to_string(),
                            other => {
                                return Err(EvalError::Panic(format!(
                                    "workflow_wait_signal expects str key, got {other:?}"
                                )));
                            }
                        };
                        return super::activity_hook::dispatch_wait_signal(interp, key);
                    }
                    _ => {}
                }
            }
            let call_key = match callee.as_ref() {
                HirExpr::Ident(name, _) => name.clone(),
                _ => "<dynamic>".to_string(),
            };
            let ordinal = interp.call_ordinals.get(span).copied().unwrap_or(0);
            let enclosing_fn = interp
                .enclosing_fn_stack
                .last()
                .cloned()
                .unwrap_or_default();
            interp
                .call_path
                .push(super::activity_hook::DurableCallFrame {
                    enclosing_fn,
                    call_key,
                    ordinal,
                });
            let result = (|| -> Result<VoxValue, EvalError> {
                if let VoxValue::Fn {
                    name: ref fn_name, ..
                } = c
                {
                    deny_declared_python(interp, fn_name)?;
                }
                if let VoxValue::Fn {
                    name: ref fn_name, ..
                } = c
                    && interp.activity_names.contains(fn_name)
                {
                    return super::activity_hook::dispatch_activity(
                        interp, fn_name, eval_args, *span,
                    );
                }
                if let VoxValue::Fn {
                    name: ref fn_name, ..
                } = c
                    && interp.workflow_names.contains(fn_name)
                {
                    return Err(EvalError::Panic(
                        "nested workflow calls are not supported".into(),
                    ));
                }
                match c {
                    VoxValue::Fn {
                        ref name,
                        is_versioned,
                        ..
                    } => {
                        let fn_name = name.clone();
                        interp.enclosing_fn_stack.push(fn_name.clone());
                        let val_res = apply_closure(interp, &c, eval_args);
                        interp.enclosing_fn_stack.pop();
                        let val = val_res?;
                        if is_versioned {
                            if !interp.caps.allows_versioned_snapshot() {
                                return Err(EvalError::CapabilityDenied {
                                    ns: "repo".into(),
                                    method: "snapshot".into(),
                                });
                            }
                            interp.repo.snapshot(Some(&format!("@versioned {fn_name}")));
                        }
                        Ok(val)
                    }
                    VoxValue::Constructor(name) => match name.as_str() {
                        // Built-in Option/Result constructors lower directly to
                        // VoxValue::Option / ::Result so downstream method dispatch
                        // (`.is_ok()`, `.unwrap()`, `.is_none()`) and pattern
                        // matching on Result/Option both work.
                        "Some" if eval_args.len() == 1 => Ok(VoxValue::Option(Some(Box::new(
                            eval_args.into_iter().next().unwrap(),
                        )))),
                        "None" if eval_args.is_empty() => Ok(VoxValue::Option(None)),
                        "Ok" if eval_args.len() == 1 => Ok(VoxValue::Result(Ok(Box::new(
                            eval_args.into_iter().next().unwrap(),
                        )))),
                        "Err" | "Error" if eval_args.len() == 1 => {
                            // Box the actual error value so typed errors `Error(MyAdt)`
                            // survive at runtime; `Error("string")` boxes to Str.
                            let err_val = eval_args.into_iter().next().unwrap();
                            Ok(VoxValue::Result(Err(Box::new(err_val))))
                        }
                        _ => Ok(VoxValue::Tagged {
                            name,
                            fields: eval_args,
                        }),
                    },
                    other => Err(EvalError::TypeError {
                        expected: "function",
                        found: super::builtins::vox_value_type_name(&other).into(),
                    }),
                }
            })();
            interp.call_path.pop();
            result
        }
        HirExpr::MethodCall(obj, method, args, opt_plan, _) => {
            // DB query-plan execution. `db.Table.op(...)` lowers to a MethodCall
            // carrying a query plan; the `db.Table` receiver is not a real value
            // (evaluating it would fail as `UndefinedVariable("db")`), so we
            // intercept here, evaluate the call args, and run the plan against
            // the interpreter's in-memory store — before touching the receiver.
            if let Some(plan) = opt_plan {
                let mut plan_args: Vec<(Option<String>, VoxValue)> = Vec::new();
                for a in args {
                    plan_args.push((a.name.clone(), eval_expr(interp, &a.value)?));
                }
                return super::db::execute_db_plan(interp, plan, plan_args);
            }
            // Detect the `str.method(receiver, ...)` / `list.method(receiver, ...)`
            // free-function-style call. These were never valid in Vox — string and
            // list operations are method-only — but the previous error message
            // ("Method foo not found") was confusing because the call site is
            // syntactically a free function, not a method on a value.
            // See: docs/src/architecture/vox-stdlib-gap-audit-2026-05-23.md §6 #9.
            if let HirExpr::Ident(ns_name, _) = obj.as_ref()
                && (ns_name == "str" || ns_name == "list")
                && !args.is_empty()
            {
                return Err(EvalError::AssertionFailed(format!(
                    "`{ns}.{m}(receiver, ...)` is not a valid call form in Vox; \
                         use the method form `receiver.{m}(...)` instead. \
                         (Vox makes string and list operations method-only \
                         per K-complexity policy.)",
                    ns = ns_name,
                    m = method,
                )));
            }
            // Native-codegen-only namespaces are not implemented by the
            // tree-walking interpreter (they require `--mode script` / compiled
            // builds — e.g. `Scrape.*` reqwest+scraper, `Browser.*` chromiumoxide
            // CDP). Evaluating the receiver would surface a confusing
            // `UndefinedVariable("Scrape")`; emit an actionable diagnostic
            // instead (CR-F4: an arm that cannot support a construct must say so
            // clearly, never fail opaquely). See where-things-live.md.
            if let HirExpr::Ident(ns_name, _) = obj.as_ref()
                && matches!(
                    ns_name.as_str(),
                    "Scrape" | "Browser" | "OpenClaw" | "Agent"
                )
            {
                return Err(EvalError::AssertionFailed(format!(
                    "`{ns}.{m}(...)` is only available in compiled builds \
                     (`vox run --mode script` / `vox build`), not the `--mode interp` \
                     interpreter: the `{ns}` namespace is native-codegen-only. \
                     Run this program with `--mode script` to use it.",
                    ns = ns_name,
                    m = method,
                )));
            }
            // `std.mobile.*` / `std.crypto.*` — two-level namespace, also native-only.
            if let HirExpr::FieldAccess(inner_obj, sub_ns, _) = obj.as_ref()
                && let HirExpr::Ident(std_kw, _) = inner_obj.as_ref()
                && std_kw == "std"
                && matches!(sub_ns.as_str(), "mobile" | "crypto")
            {
                return Err(EvalError::AssertionFailed(format!(
                    "`std.{sub}.{m}(...)` is only available in compiled native builds \
                     (`vox build --target mobile`), not the `--mode interp` interpreter. \
                     Run this program with `--mode script` to use it.",
                    sub = sub_ns,
                    m = method,
                )));
            }
            // `repo.*` namespace dispatch — gate on AST receiver identity, not
            // a spoofable `__namespace__` object field.
            if let HirExpr::Ident(ns_name, _) = obj.as_ref()
                && ns_name == "repo"
            {
                let mut eval_args = Vec::new();
                for a in args {
                    eval_args.push(eval_expr(interp, &a.value)?);
                }
                return super::repo::execute_repo_op(interp, method, eval_args);
            }
            // `python.version()` — gate on the AST receiver, then the `py` cap.
            // `allows_namespace("python")` is false even when `py` is granted.
            if let HirExpr::Ident(ns_name, _) = obj.as_ref()
                && ns_name == "python"
                && method == "version"
            {
                if !interp.caps.allows_namespace("py") {
                    return Err(EvalError::CapabilityDenied {
                        ns: "py".into(),
                        method: "version".into(),
                    });
                }
                if !args.is_empty() {
                    return Err(EvalError::AssertionFailed(
                        "python.version() takes no arguments".into(),
                    ));
                }
                return Ok(super::python::call_version(interp));
            }

            // `list.push(x)` in-place fast path (see `eval/env.rs` `get_mut`
            // doc comment). The generic dispatch below goes through
            // `call_builtin_method`, whose "push" arm clones the whole
            // receiver Vec (`v.to_vec()`) on every call — turning `xs =
            // xs.push(i)` / bare `xs.push(i)` in a loop into O(n^2) total
            // work. When the receiver is a bare identifier already bound to
            // a `List`, grow it via `Scope::get_mut` + `Rc::make_mut`:
            // amortized O(1), like `Vec::push`, and still copy-on-write
            // correct — if the `Rc` is shared with another binding (`let b =
            // a`), `make_mut` clones once for `a` only, leaving `b`'s list
            // untouched (see `eval_cow_semantics_test.rs`). Evaluate the
            // argument *before* touching the receiver so side effects (e.g.
            // `xs.push(len(xs))`) observe the pre-push list.
            if method == "push"
                && args.len() == 1
                && let HirExpr::Ident(name, _) = obj.as_ref()
                && matches!(interp.scope.get(name), Some(VoxValue::List(_)))
            {
                let val = eval_expr(interp, &args[0].value)?;
                if let Some(VoxValue::List(list_rc)) = interp.scope.get_mut(name) {
                    std::rc::Rc::make_mut(list_rc).push(val);
                    return Ok(VoxValue::List(list_rc.clone()));
                }
            }

            let o = eval_expr(interp, obj)?;
            if let VoxValue::PyObject(raw) = &o {
                if method != "decode" {
                    return Err(EvalError::AssertionFailed(format!(
                        "Cannot call `{method}` on opaque PyObject; call `.decode(...)` first."
                    )));
                }
                if args.len() > 1 {
                    return Err(EvalError::AssertionFailed(
                        "PyObject.decode expects at most 1 argument".into(),
                    ));
                }
                let hint = if let Some(arg) = args.first() {
                    decode_type_hint_from_hir(&arg.value).or_else(|| {
                        eval_expr(interp, &arg.value).ok().and_then(|v| match v {
                            VoxValue::Str(s) => Some(s.as_ref().to_string()),
                            _ => None,
                        })
                    })
                } else {
                    None
                };
                return Ok(
                    match crate::python_escape_support::json_to_vox_value(raw, hint.as_deref()) {
                        Ok(v) => VoxValue::Result(Ok(Box::new(v))),
                        Err(e) => VoxValue::Result(Err(crate::eval::value::err_str(e))),
                    },
                );
            }

            let mut eval_args = Vec::new();
            for a in args {
                if method == "astype"
                    && let HirExpr::Ident(dtype, _) = &a.value
                    && matches!(dtype.as_str(), "f64" | "f32" | "i64" | "i32" | "bool")
                {
                    eval_args.push(VoxValue::Str(dtype.clone().into()));
                    continue;
                }
                eval_args.push(eval_expr(interp, &a.value)?);
            }

            if matches!(method.as_str(), "to_list" | "item" | "shape")
                && eval_args.is_empty()
                && let VoxValue::ArrayPlan(plan) = &o
            {
                let plan = plan.clone();
                let caps = interp.caps.clone();
                let result = match method.as_str() {
                    "item" => super::builtins::materialize_item(interp, &plan, &caps),
                    "shape" => super::builtins::materialize_shape(interp, &plan, &caps),
                    _ => super::builtins::materialize_to_list(interp, &plan, &caps),
                };
                return eval_host_result(result);
            }

            if method == "collect"
                && eval_args.is_empty()
                && let VoxValue::FramePlan(plan) = &o
            {
                let plan = plan.clone();
                let caps = interp.caps.clone();
                let result = super::builtins::materialize_collect(interp, &plan, &caps);
                return eval_host_result(result);
            }

            if method == "save"
                && let VoxValue::PlotPlan(plan) = &o
            {
                let Some(VoxValue::Str(out_path)) = eval_args.first() else {
                    return Err(EvalError::AssertionFailed(
                        "Plot.save requires a file path string".into(),
                    ));
                };
                let plan = plan.clone();
                let out_path = out_path.to_string();
                let caps = interp.caps.clone();
                let result =
                    super::builtins::materialize_plot_save(interp, &plan, &out_path, &caps);
                return eval_host_result(result);
            }

            if method == "to_svg"
                && eval_args.is_empty()
                && let VoxValue::PlotPlan(plan) = &o
            {
                let plan = plan.clone();
                let caps = interp.caps.clone();
                let result = super::builtins::materialize_plot_to_svg(&plan, &caps);
                return eval_host_result(result);
            }

            if matches!(
                method.as_str(),
                "load_exported" | "load_safetensors" | "load_onnx"
            ) && let VoxValue::Object(fields) = &o
                && fields.iter().any(|(k, v)| {
                    k == "__namespace__" && matches!(v, VoxValue::Str(s) if s.as_ref() == "tensor")
                })
            {
                let Some(VoxValue::Str(path)) = eval_args.first() else {
                    return Err(EvalError::AssertionFailed(format!(
                        "tensor.{method} requires a model path string"
                    )));
                };
                let caps = interp.caps.clone();
                let result = super::builtins::materialize_tensor_load_method(
                    interp,
                    method.as_str(),
                    path.as_ref(),
                    &caps,
                );
                return eval_host_result(result);
            }

            if let VoxValue::PyModule { module, .. } = &o {
                let module = module.clone();
                let caps = interp.caps.clone();
                let result = super::builtins::materialize_escape_call(
                    interp, &module, method, eval_args, &caps,
                );
                return eval_host_result(result);
            }

            if method == "run"
                && let VoxValue::TensorModel(model) = &o
            {
                let model = model.clone();
                let mut inputs = Vec::with_capacity(eval_args.len());
                for arg in &eval_args {
                    let VoxValue::ArrayPlan(plan) = arg else {
                        return Err(EvalError::AssertionFailed(
                            "Model.run inputs must be Array values".into(),
                        ));
                    };
                    inputs.push(plan.clone());
                }
                let caps = interp.caps.clone();
                let result =
                    super::builtins::materialize_tensor_run(interp, &model, &inputs, &caps);
                return eval_host_result(result);
            }

            // Closure-taking method dispatch — handled here (not in
            // `call_builtin_method`) because applying a closure requires
            // mutable interp access (the closure body is evaluated against
            // the captured scope chain). Mirrors the eval impl plan in
            // closures-rfc-2026-05-23.md §9.5.
            if let Some(result) = apply_closure_method(interp, &o, method, &eval_args)? {
                return Ok(result);
            }

            // Namespace-method dispatch: `alias.fn_name(...)` where `alias`
            // is the namespace object produced by an
            // `import "./util.vox" as alias` (RFC §3 scope-merge / alias form).
            // Field is looked up; if it's a callable (Fn or Constructor) it
            // is applied with the call arguments. Falls through to builtin
            // dispatch otherwise so things like `process.run(...)` still work.
            if let VoxValue::Object(fields) = &o
                && let Some((_, val)) = fields.iter().find(|(k, _)| k == method)
            {
                match val.clone() {
                    VoxValue::Fn { ref name, .. } => {
                        deny_declared_python(interp, name)?;
                        return apply_closure(interp, &val.clone(), eval_args);
                    }
                    VoxValue::Constructor(name) => {
                        return Ok(VoxValue::Tagged {
                            name,
                            fields: eval_args,
                        });
                    }
                    _ => {
                        // A non-callable field with the method's name — fall
                        // through so builtin namespace dispatch (e.g.
                        // `process.run`) still gets a chance.
                    }
                }
            }

            // `env.args()` needs `Interpreter.source_path`/`script_args`
            // (Task 2 Step 9), which `call_builtin_method` doesn't have
            // access to (it takes no `&Interpreter`). Handled here instead
            // of falling through to the generic `"env"` dispatch in
            // `builtins.rs`, which only sees the OS process argv. Shape
            // matches native argv (`[bin-or-script] ++ args`,
            // `backend/native.rs`): `[source_path] ++ script_args`.
            if method == "register_exit_command"
                && let VoxValue::Object(fields) = &o
                && fields.iter().any(|(k, v)| {
                    k == "__namespace__" && matches!(v, VoxValue::Str(s) if s.as_ref() == "process")
                })
            {
                if !interp.caps.allows_namespace("process") {
                    return Err(EvalError::CapabilityDenied {
                        ns: "process".into(),
                        method: "register_exit_command".into(),
                    });
                }
                let cmd_name = match eval_args.first() {
                    Some(VoxValue::Str(s)) => s.to_string(),
                    _ => {
                        return Ok(VoxValue::Null);
                    }
                };
                let cmd_args = match eval_args.get(1) {
                    Some(VoxValue::List(ls)) => ls
                        .iter()
                        .filter_map(|v| {
                            if let VoxValue::Str(s) = v {
                                Some(s.to_string())
                            } else {
                                None
                            }
                        })
                        .collect(),
                    _ => vec![],
                };
                interp
                    .exit_commands
                    .push((cmd_name.clone(), cmd_args.clone()));
                crate::eval::record_signal_exit_command(cmd_name, cmd_args);
                return Ok(VoxValue::Result(Ok(Box::new(VoxValue::Null))));
            }

            if method == "exit"
                && let VoxValue::Object(fields) = &o
                && fields.iter().any(|(k, v)| {
                    k == "__namespace__" && matches!(v, VoxValue::Str(s) if s.as_ref() == "process")
                })
            {
                if !interp.caps.allows_namespace("process") {
                    return Err(EvalError::CapabilityDenied {
                        ns: "process".into(),
                        method: "exit".into(),
                    });
                }
                let code = match eval_args.first() {
                    Some(VoxValue::Int(c)) => *c as i32,
                    _ => 0,
                };
                interp.flush_exit_commands();
                std::process::exit(code);
            }

            #[cfg(not(unix))]
            if method == "exec"
                && let VoxValue::Object(fields) = &o
                && fields.iter().any(|(k, v)| {
                    k == "__namespace__" && matches!(v, VoxValue::Str(s) if s.as_ref() == "process")
                })
                && interp.caps.allows_namespace("process")
            {
                interp.flush_exit_commands();
            }

            if method == "args"
                && eval_args.is_empty()
                && let VoxValue::Object(fields) = &o
                && fields.iter().any(|(k, v)| {
                    k == "__namespace__" && matches!(v, VoxValue::Str(s) if s.as_ref() == "env")
                })
            {
                let mut items: Vec<VoxValue> = Vec::new();
                if let Some(p) = &interp.source_path {
                    items.push(VoxValue::Str(p.display().to_string().into()));
                }
                items.extend(
                    interp
                        .script_args
                        .iter()
                        .map(|s| VoxValue::Str(s.clone().into())),
                );
                return Ok(VoxValue::list(items));
            }

            if let Some(r) = super::builtins::call_builtin_method(
                &o,
                method,
                eval_args,
                &interp.caps,
                Some(&mut interp.fs_quota),
            ) {
                // Catch the _Panic sentinel produced by `unwrap()`/`expect()`
                // and friends and turn it into a proper EvalError. This
                // replaces the prior silent-Null behavior with a halt that
                // carries the offender's message. See eval/value.rs
                // `_Panic` variant docstring for rationale.
                match r {
                    crate::eval::value::VoxValue::_Panic(msg) => {
                        Err(EvalError::AssertionFailed(msg))
                    }
                    crate::eval::value::VoxValue::_Denied(what) => {
                        let (ns, method) = what.split_once('.').unwrap_or((what.as_str(), ""));
                        Err(EvalError::CapabilityDenied {
                            ns: ns.to_string(),
                            method: method.to_string(),
                        })
                    }
                    r => Ok(r),
                }
            } else {
                Err(EvalError::AssertionFailed(format!(
                    "Method {} not found",
                    method
                )))
            }
        }
        HirExpr::Match(subject, arms, _) => {
            let s = eval_expr(interp, subject)?;
            for arm in arms {
                interp.scope.push_frame();
                if super::stmt::eval_pattern(interp, &arm.pattern, s.clone()).is_ok() {
                    let mut is_match = true;
                    if let Some(guard) = &arm.guard {
                        if let Ok(VoxValue::Bool(b)) = eval_expr(interp, guard) {
                            is_match = b;
                        } else {
                            is_match = false;
                        }
                    }
                    if is_match {
                        let res = eval_expr(interp, &arm.body);
                        interp.scope.pop_frame();
                        return res;
                    }
                }
                interp.scope.pop_frame();
            }
            Err(EvalError::AssertionFailed("No match arm found".into()))
        }
        HirExpr::For(binding, index, iterable, body, _, _) => {
            let c = eval_expr(interp, iterable)?;
            // Iterate List, Map (as (key, value) tuples — matching the
            // typechecker's Map element type), and Str (as one-char strings).
            let items: Vec<VoxValue> = match c {
                VoxValue::List(ls) => std::rc::Rc::unwrap_or_clone(ls),
                VoxValue::Object(pairs) => pairs
                    .iter()
                    .cloned()
                    .map(|(k, v)| VoxValue::tuple(vec![VoxValue::Str(k.into()), v]))
                    .collect(),
                VoxValue::Str(s) => s
                    .chars()
                    .map(|ch| VoxValue::Str(ch.to_string().into()))
                    .collect(),
                other => {
                    return Err(EvalError::TypeError {
                        expected: "List",
                        found: crate::eval::builtins::vox_value_type_name(&other).into(),
                    });
                }
            };
            interp.scope.push_frame();
            for (i, l) in items.into_iter().enumerate() {
                interp.scope.set(binding.clone(), l);
                if let Some(idx_name) = index {
                    interp.scope.set(idx_name.clone(), VoxValue::Int(i as i64));
                }
                interp.iteration_stack.push(i as u32);
                let val = eval_expr(interp, body);
                interp.iteration_stack.pop();
                let val = val?;
                match val {
                    VoxValue::_Break => {
                        break;
                    }
                    // Propagate early-exit signals out of the for loop.
                    VoxValue::_Return(_) | VoxValue::_Panic(_) | VoxValue::_Denied(_) => {
                        interp.scope.pop_frame();
                        return Ok(val);
                    }
                    // Every other body value (including `_Continue`) is
                    // discarded (Task 2 corollary — `object_field_order.vox`,
                    // one of Task 1b's eight goldens): `typeck/checker/expr.rs`'s
                    // `HirExpr::For` arm always types a `for` loop as `Ty::Unit`
                    // — there is no list-comprehension form — so collecting
                    // each iteration's body value into a list here (as this
                    // used to do) produced a runtime value the type system
                    // never promised. That extra list was invisible everywhere
                    // a `for` loop's value is itself discarded (the overwhelmingly
                    // common case), but surfaced when a `for` loop was `main`'s
                    // last statement: `vox run --mode interp`'s driver
                    // (`vox-cli/src/commands/run.rs`) auto-prints `main`'s
                    // return value whenever it isn't `Null`, so a body of
                    // `print`-per-iteration produced a spurious trailing
                    // `[null, null, null]` line the native tier (whose `main`
                    // truly returns `()`) never emits.
                    _ => {}
                }
            }
            interp.scope.pop_frame();
            Ok(VoxValue::Null)
        }
        HirExpr::FieldAccess(obj, field, _) => {
            let o = eval_expr(interp, obj)?;
            if let VoxValue::Object(fields) = &o {
                fields
                    .iter()
                    .find(|(k, _)| k == field)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| {
                        EvalError::AssertionFailed(format!("Field {} not found on object", field))
                    })
            } else {
                Err(EvalError::TypeError {
                    expected: "Object",
                    found: super::builtins::vox_value_type_name(&o).into(),
                })
            }
        }
        HirExpr::Index(object, index, _) => {
            // Strict-Option subscript per typed-subscript decision
            // 2026-05-23: list[int] / map[K] / str[int] return Option[T];
            // out-of-bounds and wrong-receiver-type both produce None.
            // Matches the typeck signature in checker/expr.rs Index arm.
            let obj_val = eval_expr(interp, object)?;
            let idx_val = eval_expr(interp, index)?;
            match (obj_val, idx_val) {
                (VoxValue::List(items), VoxValue::Int(i)) => {
                    if i < 0 {
                        return Ok(VoxValue::Option(None));
                    }
                    Ok(VoxValue::Option(
                        items.get(i as usize).cloned().map(Box::new),
                    ))
                }
                (VoxValue::Str(s), VoxValue::Int(i)) => {
                    if i < 0 {
                        return Ok(VoxValue::Option(None));
                    }
                    Ok(VoxValue::Option(
                        s.chars()
                            .nth(i as usize)
                            .map(|c| Box::new(VoxValue::Str(c.to_string().into()))),
                    ))
                }
                // dict / Object subscript: dict["key"] → Option[V]
                (VoxValue::Object(fields), VoxValue::Str(key)) => Ok(VoxValue::Option(
                    fields
                        .iter()
                        .find(|(k, _)| k.as_str() == key.as_ref())
                        .map(|(_, v)| Box::new(v.clone())),
                )),
                _ => Ok(VoxValue::Option(None)),
            }
        }
        // `?` / try operator — propagate early-return on Err/None, unwrap on Ok/Some.
        //
        // On `Result(Ok(v))` or `Option(Some(v))`: evaluate to `v` (the unwrapped inner).
        // On `Result(Err(e))`: signal early return by producing `_Return(Result(Err(e)))`.
        // On `Option(None)`:   signal early return by producing `_Return(Option(None))`.
        //
        // The `_Return` sentinel is caught at every function-call boundary (in both
        // the function-call handler above and the closures runner below), so the
        // enclosing function's return value becomes the Err/None that was propagated.
        //
        // Callers that assign the result of `eval_expr` to a variable (e.g.
        // `HirStmt::Let`) must check for `_Return` before destructuring the value;
        // see `eval/stmt.rs`.
        HirExpr::Try(hir_try) => {
            let raw = eval_expr(interp, &hir_try.target)?;
            // Normalize zero-arg constructors: `return None` produces
            // `Constructor("None")`; normalize to `Option(None)` before matching.
            let val = normalize_constructor(raw);
            match val {
                VoxValue::Result(Ok(v)) => Ok(*v),
                VoxValue::Result(Err(e)) => {
                    Ok(VoxValue::_Return(Box::new(VoxValue::Result(Err(e)))))
                }
                VoxValue::Option(Some(v)) => Ok(*v),
                VoxValue::Option(None) => Ok(VoxValue::_Return(Box::new(VoxValue::Option(None)))),
                // Non-Result/Option: pass through unchanged (shouldn't happen in
                // well-typed programs; typechecker rejects the expression first).
                other => Ok(other),
            }
        }
        // Web/actor/compiled-only constructs are not supported by the
        // tree-walking interpreter. Codes come from the parity matrix so they
        // stay in sync with the other emitters. Never silently return Null.
        HirExpr::Jsx(..) => {
            let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::Jsx), Target::Interpreter);
            Err(EvalError::AssertionFailed(format!(
                "{}: {}",
                cell.code, cell.message
            )))
        }
        HirExpr::JsxSelfClosing(..) => {
            let cell = unsupported_diagnostic(
                Feature::Expr(ExprFeature::JsxSelfClosing),
                Target::Interpreter,
            );
            Err(EvalError::AssertionFailed(format!(
                "{}: {}",
                cell.code, cell.message
            )))
        }
        HirExpr::JsxFragment(..) => {
            let cell = unsupported_diagnostic(
                Feature::Expr(ExprFeature::JsxFragment),
                Target::Interpreter,
            );
            Err(EvalError::AssertionFailed(format!(
                "{}: {}",
                cell.code, cell.message
            )))
        }
        HirExpr::AsyncView(..) => {
            let cell =
                unsupported_diagnostic(Feature::Expr(ExprFeature::AsyncView), Target::Interpreter);
            Err(EvalError::AssertionFailed(format!(
                "{}: {}",
                cell.code, cell.message
            )))
        }
        HirExpr::Spawn(..) => {
            let cell =
                unsupported_diagnostic(Feature::Expr(ExprFeature::Spawn), Target::Interpreter);
            Err(EvalError::AssertionFailed(format!(
                "{}: {}",
                cell.code, cell.message
            )))
        }
        HirExpr::With(inner, opts, _) => {
            let opts_val = eval_expr(interp, opts)?;
            interp.with_options.push(opts_val);
            let result = eval_expr(interp, inner);
            interp.with_options.pop();
            result
        }
        HirExpr::WorkflowVersion(v) => {
            super::activity_hook::dispatch_patch(interp, &v.change_id, v.min, v.max)
        }
    }
}

/// Apply a `VoxValue::Fn` closure to a list of argument values. The
/// closure captures the scope at the point of creation (see
/// `HirExpr::Lambda` arm above); calling it pushes a frame, binds the
/// args to the param names, runs the body, and restores the prior
/// interp scope.
///
/// Returns the closure's body return value. Honors `_Return` (early-exit
/// from inside the closure) and `_Panic` (propagated up as `EvalError`).
///
/// Per closures RFC §11: `return` inside a closure body returns from the
/// closure, NOT from the enclosing function — the only `_Return` we
/// honor here is one produced inside this closure's body.
fn apply_closure(
    interp: &mut crate::eval::Interpreter,
    closure: &VoxValue,
    args: Vec<VoxValue>,
) -> Result<VoxValue, EvalError> {
    let (params, body, env) = match closure {
        VoxValue::Fn {
            params,
            body,
            env,
            name,
            ..
        } => {
            deny_declared_python(interp, name)?;
            (params.clone(), body.clone(), env.clone())
        }
        other => {
            return Err(EvalError::TypeError {
                expected: "function",
                found: super::builtins::vox_value_type_name(other).into(),
            });
        }
    };

    if interp.eval_depth >= interp.max_eval_depth {
        return Err(EvalError::RecursionLimitExceeded);
    }
    interp.eval_depth += 1;

    let mut new_env = env;
    new_env.push_frame();
    for (p, arg) in params.iter().zip(args) {
        new_env.set(p.clone(), arg);
    }

    let old_scope = std::mem::replace(&mut interp.scope, new_env);
    // Restore the caller's scope on BOTH success and the `?` error path.
    let result: Result<VoxValue, EvalError> = (|| {
        let mut val = VoxValue::Null;
        for stmt in body.iter() {
            val = super::stmt::eval_stmt(interp, stmt)?;
            if let VoxValue::_Return(v) = val {
                val = *v;
                break;
            }
            if matches!(val, VoxValue::_Break | VoxValue::_Continue) {
                break;
            }
        }
        Ok(val)
    })();
    interp.scope = old_scope;
    interp.eval_depth -= 1;
    let val = result?;

    if let VoxValue::_Panic(msg) = val {
        return Err(EvalError::AssertionFailed(msg));
    }
    if let VoxValue::_Denied(what) = val {
        let (ns, method) = what.split_once('.').unwrap_or((what.as_str(), ""));
        return Err(EvalError::CapabilityDenied {
            ns: ns.to_string(),
            method: method.to_string(),
        });
    }
    Ok(val)
}

/// Dispatch closure-taking collection methods. Returns `Ok(Some(result))`
/// when this site handled the call, `Ok(None)` when the method isn't
/// closure-taking (caller falls through to `call_builtin_method`).
fn apply_closure_method(
    interp: &mut crate::eval::Interpreter,
    obj: &VoxValue,
    method: &str,
    args: &[VoxValue],
) -> Result<Option<VoxValue>, EvalError> {
    // Only dispatch when the last arg is a closure — otherwise let the
    // non-closure-aware path handle the call (e.g. `List.contains(v)` is
    // not a closure method).
    let closure = match args.last() {
        Some(c @ VoxValue::Fn { .. }) => c.clone(),
        _ => return Ok(None),
    };

    match (obj, method) {
        // ── List ────────────────────────────────────────────────────
        (VoxValue::List(items), "map") => {
            let mut out = Vec::with_capacity(items.len());
            for item in items.iter().cloned() {
                out.push(apply_closure(interp, &closure, vec![item])?);
            }
            Ok(Some(VoxValue::list(out)))
        }
        (VoxValue::List(items), "filter") => {
            let mut out = Vec::new();
            for item in items.iter().cloned() {
                let keep = apply_closure(interp, &closure, vec![item.clone()])?;
                if matches!(keep, VoxValue::Bool(true)) {
                    out.push(item);
                }
            }
            Ok(Some(VoxValue::list(out)))
        }
        (VoxValue::List(items), "for_each") => {
            for item in items.iter().cloned() {
                apply_closure(interp, &closure, vec![item])?;
            }
            Ok(Some(VoxValue::Null))
        }
        // sorted_by_key(fn) / sort_by_key(fn) — sort using a key function.
        (VoxValue::List(items), "sorted_by_key" | "sort_by_key") => {
            let mut owned: Vec<VoxValue> = items.to_vec();
            // Compute keys eagerly to avoid repeated closure calls during sort.
            let mut keyed: Vec<(VoxValue, VoxValue)> = owned
                .iter()
                .cloned()
                .map(|item| {
                    let key = apply_closure(interp, &closure, vec![item.clone()])?;
                    Ok((key, item))
                })
                .collect::<Result<Vec<_>, EvalError>>()?;
            keyed.sort_by(|(ka, _), (kb, _)| super::builtins::vox_value_cmp(ka, kb));
            owned = keyed.into_iter().map(|(_, v)| v).collect();
            Ok(Some(VoxValue::list(owned)))
        }
        // sorted_by(fn) / sort_by(fn) — sort using a comparator fn(a, b) -> int.
        (VoxValue::List(items), "sorted_by" | "sort_by") => {
            let pairs: Vec<(usize, &VoxValue)> = items.iter().enumerate().collect();
            // Collect comparator results into a matrix for stable sort.
            let mut owned = items.to_vec();
            // Use insertion sort so we can call the async-free closure.
            for i in 1..owned.len() {
                let mut j = i;
                while j > 0 {
                    let cmp = apply_closure(
                        interp,
                        &closure,
                        vec![owned[j - 1].clone(), owned[j].clone()],
                    )?;
                    let is_gt = matches!(cmp, VoxValue::Int(n) if n > 0);
                    if is_gt {
                        owned.swap(j - 1, j);
                        j -= 1;
                    } else {
                        break;
                    }
                }
            }
            let _ = pairs; // suppress unused warning
            Ok(Some(VoxValue::list(owned)))
        }
        (VoxValue::List(items), "any") => {
            for item in items.iter().cloned() {
                let r = apply_closure(interp, &closure, vec![item])?;
                if matches!(r, VoxValue::Bool(true)) {
                    return Ok(Some(VoxValue::Bool(true)));
                }
            }
            Ok(Some(VoxValue::Bool(false)))
        }
        (VoxValue::List(items), "all") => {
            for item in items.iter().cloned() {
                let r = apply_closure(interp, &closure, vec![item])?;
                if !matches!(r, VoxValue::Bool(true)) {
                    return Ok(Some(VoxValue::Bool(false)));
                }
            }
            Ok(Some(VoxValue::Bool(true)))
        }
        (VoxValue::List(items), "fold") => {
            // fold(init, fn(acc, x) { ... }) — args = [init, closure]
            if args.len() < 2 {
                return Ok(None);
            }
            let mut acc = args[0].clone();
            for item in items.iter().cloned() {
                acc = apply_closure(interp, &closure, vec![acc, item])?;
            }
            Ok(Some(acc))
        }
        // ── Option ──────────────────────────────────────────────────
        (VoxValue::Option(opt), "map") => match opt.as_ref() {
            Some(v) => {
                let mapped = apply_closure(interp, &closure, vec![(**v).clone()])?;
                Ok(Some(VoxValue::Option(Some(Box::new(mapped)))))
            }
            None => Ok(Some(VoxValue::Option(None))),
        },
        (VoxValue::Option(opt), "and_then") => match opt.as_ref() {
            Some(v) => {
                let result = apply_closure(interp, &closure, vec![(**v).clone()])?;
                // Closure should return Option; pass through directly.
                Ok(Some(result))
            }
            None => Ok(Some(VoxValue::Option(None))),
        },
        (VoxValue::Option(opt), "filter") => match opt.as_ref() {
            Some(v) => {
                let keep = apply_closure(interp, &closure, vec![(**v).clone()])?;
                if matches!(keep, VoxValue::Bool(true)) {
                    Ok(Some(VoxValue::Option(opt.clone())))
                } else {
                    Ok(Some(VoxValue::Option(None)))
                }
            }
            None => Ok(Some(VoxValue::Option(None))),
        },
        // ── Result ──────────────────────────────────────────────────
        (VoxValue::Result(res), "map") => match res.as_ref() {
            Ok(v) => {
                let mapped = apply_closure(interp, &closure, vec![(**v).clone()])?;
                Ok(Some(VoxValue::Result(Ok(Box::new(mapped)))))
            }
            Err(e) => Ok(Some(VoxValue::Result(Err(e.clone())))),
        },
        (VoxValue::Result(res), "map_err") => match res.as_ref() {
            Ok(v) => Ok(Some(VoxValue::Result(Ok(v.clone())))),
            Err(e) => {
                // Pass the real error value to the closure and box whatever it
                // returns (no longer restricted to str-in / str-out).
                let mapped = apply_closure(interp, &closure, vec![(**e).clone()])?;
                Ok(Some(VoxValue::Result(Err(Box::new(mapped)))))
            }
        },
        (VoxValue::Result(res), "and_then") => match res.as_ref() {
            Ok(v) => {
                let r = apply_closure(interp, &closure, vec![(**v).clone()])?;
                Ok(Some(r))
            }
            Err(e) => Ok(Some(VoxValue::Result(Err(e.clone())))),
        },
        _ => Ok(None),
    }
}

fn decode_type_hint_from_hir(expr: &HirExpr) -> Option<String> {
    match expr {
        HirExpr::StringLit(s, _) => Some(s.clone()),
        HirExpr::Ident(name, _)
            if matches!(
                name.as_str(),
                "int"
                    | "Int"
                    | "i64"
                    | "float"
                    | "Float"
                    | "f64"
                    | "f32"
                    | "str"
                    | "Str"
                    | "String"
                    | "string"
                    | "bool"
                    | "Bool"
                    | "Unit"
                    | "unit"
            ) =>
        {
            Some(name.clone())
        }
        HirExpr::Index(base, inner, _) => {
            let HirExpr::Ident(container, _) = base.as_ref() else {
                return None;
            };
            let inner_s = decode_type_hint_from_hir(inner)?;
            Some(format!("{container}[{inner_s}]"))
        }
        _ => None,
    }
}

fn eval_host_result(result: VoxValue) -> Result<VoxValue, EvalError> {
    match result {
        VoxValue::_Panic(msg) => Err(EvalError::AssertionFailed(msg)),
        VoxValue::_Denied(what) => {
            if let Some(rest) = what.strip_prefix("py.unverified.") {
                return Err(EvalError::CapabilityDenied {
                    ns: "py.unverified".to_string(),
                    method: rest.to_string(),
                });
            }
            let (ns, denied_method) = what.split_once('.').unwrap_or((what.as_str(), ""));
            Err(EvalError::CapabilityDenied {
                ns: ns.to_string(),
                method: denied_method.to_string(),
            })
        }
        other => Ok(other),
    }
}

#[cfg(test)]
mod interp_exhaustiveness_tests {
    use crate::feature_matrix::{ExprFeature, Feature, unsupported_diagnostic};
    use crate::target::Target;
    use crate::typeck::diagnostics::codes;

    #[test]
    fn jsx_interp_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::Jsx), Target::Interpreter);
        assert_eq!(cell.code, codes::PARITY_FRONTEND_ONLY);
    }

    #[test]
    fn async_view_interp_routes_through_parity_matrix() {
        let cell =
            unsupported_diagnostic(Feature::Expr(ExprFeature::AsyncView), Target::Interpreter);
        assert_eq!(cell.code, codes::PARITY_FRONTEND_ONLY);
    }

    #[test]
    fn spawn_interp_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::Spawn), Target::Interpreter);
        assert_eq!(cell.code, codes::PARITY_BACKEND_ONLY);
    }

    #[test]
    fn with_interp_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(Feature::Expr(ExprFeature::With), Target::Interpreter);
        assert_eq!(cell.code, codes::PARITY_UNIMPLEMENTED);
    }

    #[test]
    fn workflow_version_interp_routes_through_parity_matrix() {
        let cell = unsupported_diagnostic(
            Feature::Expr(ExprFeature::WorkflowVersion),
            Target::Interpreter,
        );
        assert_eq!(cell.code, codes::PARITY_UNIMPLEMENTED);
    }
}
