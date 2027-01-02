use crate::ast::span::Span;
use crate::hir::*;
use crate::typeck::diagnostics::{Diagnostic, TypeckSeverity};
use crate::typeck::env::{Binding, BindingKind};
use crate::typeck::ty::Ty;

use super::{Checker, hir_expr_span};

impl<'a> Checker<'a> {
    pub(super) fn extract_iterable_element(&mut self, ty: &Ty) -> Ty {
        let resolved = self.uf.resolve(ty);
        match resolved {
            Ty::List(inner) => inner.as_ref().clone(),
            Ty::Set(inner) => inner.as_ref().clone(),
            Ty::Map(k, v) => Ty::Tuple(vec![k.as_ref().clone(), v.as_ref().clone()]),
            Ty::Stream(inner) => inner.as_ref().clone(),
            Ty::Str => Ty::Char,
            // `any` is an escape hatch — iterating over `any` yields `any` elements.
            Ty::Named(ref n) if n == "any" => Ty::Named("any".to_string()),
            _ => self.uf.fresh_var(),
        }
    }

    pub(super) fn check_unary_op(&mut self, op: HirUnOp, ty: Ty, span: Span) -> Ty {
        let ty = self.uf.resolve(&ty);
        if matches!(&ty, Ty::Named(n) if n == "PyObject") {
            self.diags.push(Diagnostic::error(
                "Cannot apply unary operator to opaque `PyObject`; decode it with `.decode(...)` first."
                    .into(),
                span,
                self.source,
            ));
            return Ty::Error;
        }
        match op {
            HirUnOp::Not => {
                let _ = self.uf.unify(&ty, &Ty::Bool);
                Ty::Bool
            }
            HirUnOp::Neg => {
                if ty == Ty::Int {
                    Ty::Int
                } else if ty == Ty::Float || ty == Ty::Decimal {
                    ty
                } else {
                    Ty::Error
                }
            }
        }
    }

    pub(super) fn check_binary_op(&mut self, op: HirBinOp, l: Ty, r: Ty, span: Span) -> Ty {
        let l = self.uf.resolve(&l);
        let r = self.uf.resolve(&r);
        if !matches!(op, HirBinOp::Pipe)
            && (matches!(&l, Ty::Named(n) if n == "PyObject")
                || matches!(&r, Ty::Named(n) if n == "PyObject"))
        {
            self.diags.push(Diagnostic::error(
                "Cannot apply binary operator to opaque `PyObject`; decode it with `.decode(...)` first."
                    .into(),
                span,
                self.source,
            ));
            return Ty::Error;
        }
        match op {
            HirBinOp::Add => {
                if matches!(l, Ty::Array(_)) || matches!(r, Ty::Array(_)) {
                    self.array_same_dtype_op(&l, &r, span)
                } else if l == Ty::Str || r == Ty::Str {
                    Ty::Str
                } else if l == Ty::Int && r == Ty::Int {
                    Ty::Int
                } else if l == Ty::Decimal && r == Ty::Decimal {
                    Ty::Decimal
                } else if (l == Ty::Float || l == Ty::Int) && (r == Ty::Float || r == Ty::Int) {
                    Ty::Float
                } else {
                    self.diags.push(Diagnostic::error(
                        format!("Invalid operands for +: {l:?} and {r:?}"),
                        span,
                        self.source,
                    ));
                    Ty::Error
                }
            }
            HirBinOp::Sub | HirBinOp::Div => {
                if matches!(l, Ty::Array(_)) || matches!(r, Ty::Array(_)) {
                    self.array_same_dtype_op(&l, &r, span)
                } else {
                    host_numeric_binop(&l, &r)
                }
            }
            HirBinOp::Mul => {
                if matches!(l, Ty::Array(_)) || matches!(r, Ty::Array(_)) {
                    self.array_same_dtype_op(&l, &r, span)
                } else {
                    host_numeric_binop(&l, &r)
                }
            }
            HirBinOp::Mod => host_numeric_binop(&l, &r),
            HirBinOp::Lt | HirBinOp::Gt | HirBinOp::Lte | HirBinOp::Gte => Ty::Bool,
            HirBinOp::Is | HirBinOp::Isnt => Ty::Bool,
            HirBinOp::And | HirBinOp::Or => {
                let _ = self.uf.unify(&l, &Ty::Bool);
                let _ = self.uf.unify(&r, &Ty::Bool);
                Ty::Bool
            }
            HirBinOp::Pipe => match r {
                Ty::Fn(params, ret) => {
                    let instantiated = self.uf.instantiate(&Ty::Fn(params, ret));
                    if let Ty::Fn(p, rt) = instantiated {
                        if !p.is_empty() {
                            let _ = self.uf.unify(&l, &p[0]);
                        }
                        rt.as_ref().clone()
                    } else {
                        Ty::Error
                    }
                }
                _ => l,
            },
        }
    }

    /// Validate `with { ... }` option bags (workflow / activity calls).
    pub(super) fn check_with_options(&mut self, options: &HirExpr, _with_span: Span) {
        match options {
            HirExpr::ObjectLit(fields, _) => {
                for (name, expr) in fields {
                    let v_ty = self.check_expr(expr, None);
                    let v_res = self.uf.resolve(&v_ty);
                    match name.as_str() {
                        "retries" => {
                            if self.uf.unify(&Ty::Int, &v_res).is_err() {
                                self.diags.push(Diagnostic::warning(
                                    format!(
                                        "'with' option 'retries' expects Int; got incompatible type ({v_res:?})"
                                    ),
                                    hir_expr_span(expr),
                                    self.source,
                                ));
                            }
                        }
                        "timeout" | "activity_id" | "id" | "meta" | "mens" | "initial_backoff" => {
                            if self.uf.unify(&Ty::Str, &v_res).is_err() {
                                self.diags.push(Diagnostic::warning(
                                    format!(
                                        "'with' option '{name}' expects Str; got incompatible type ({v_res:?})"
                                    ),
                                    hir_expr_span(expr),
                                    self.source,
                                ));
                            }
                        }
                        other => {
                            self.diags.push(Diagnostic::warning(
                                format!("Unknown 'with' option '{other}'"),
                                hir_expr_span(expr),
                                self.source,
                            ));
                        }
                    }
                }
            }
            _ => {
                let _ = self.check_expr(options, None);
                self.diags.push(Diagnostic::error(
                    "'with' options must be a record literal".into(),
                    hir_expr_span(options),
                    self.source,
                ));
            }
        }
    }

    /// Elementwise add, sub, mul, and div of two arrays. Same inner dtype
    /// yields that array, including a rank-0 plan against a rank-1 plan
    /// (rank is not part of `Ty::Array`). A mismatch names `astype` and does
    /// not fall through to host promotion.
    fn array_same_dtype_op(&mut self, l: &Ty, r: &Ty, span: Span) -> Ty {
        match (l, r) {
            (Ty::Array(a), Ty::Array(b)) if a == b => Ty::Array(a.clone()),
            _ => {
                self.diags.push(Diagnostic::error(
                    "Array add, sub, mul, and div need the same inner dtype; use astype to align them"
                        .into(),
                    span,
                    self.source,
                ));
                Ty::Error
            }
        }
    }

    /// `std` accepts only `correction` by name. Positional `std(0)` and a
    /// missing name are diagnostics. `correction` is not defaulted.
    pub(super) fn check_array_std_args(&mut self, args: &[HirArg], span: Span) {
        let named = args.len() == 1 && args[0].name.as_deref() == Some("correction");
        if !named {
            self.diags.push(Diagnostic::error(
                "std requires a named argument `correction` of type int".into(),
                span,
                self.source,
            ));
            for arg in args {
                let _ = self.check_expr(&arg.value, None);
            }
            return;
        }
        let value_ty = self.check_expr(&args[0].value, Some(&Ty::Int));
        if self.uf.unify(&Ty::Int, &value_ty).is_err() {
            let arg_span = hir_expr_span(&args[0].value);
            self.diags.push(Diagnostic::error(
                "std argument `correction` must be int".into(),
                arg_span,
                self.source,
            ));
        }
    }

    /// `sort` accepts only the name `nulls` bound to the string `first` or
    /// `last`. A missing name, a positional string, and any other string are
    /// diagnostics. The name is checked before any positional argument zip.
    /// `nulls` is not defaulted.
    pub(super) fn check_array_sort_args(&mut self, args: &[HirArg], span: Span) {
        let names: Vec<Option<String>> = args.iter().map(|arg| arg.name.clone()).collect();
        tracing::debug!(
            arg_count = args.len(),
            ?names,
            "std.array sort arguments sent to nulls check"
        );
        let named = args.len() == 1 && args[0].name.as_deref() == Some("nulls");
        if !named {
            self.diags.push(Diagnostic::error(
                "sort requires a named argument `nulls` of \"first\" or \"last\"".into(),
                span,
                self.source,
            ));
            for arg in args {
                let _ = self.check_expr(&arg.value, None);
            }
            return;
        }
        let value_ty = self.check_expr(&args[0].value, Some(&Ty::Str));
        let literal = match &args[0].value {
            HirExpr::StringLit(text, _) => Some(text.as_str()),
            _ => None,
        };
        tracing::debug!(?literal, ?value_ty, "std.array sort nulls payload");
        if self.uf.unify(&Ty::Str, &value_ty).is_err() || !matches!(literal, Some("first" | "last"))
        {
            let arg_span = hir_expr_span(&args[0].value);
            self.diags.push(Diagnostic::error(
                "sort argument `nulls` must be the string \"first\" or \"last\"".into(),
                arg_span,
                self.source,
            ));
        }
    }

    /// Frame `sort` is one positional column plus `nulls` bound to `first` or
    /// `last`. The name is not defaulted and the column is not required to be named.
    pub(super) fn check_frame_sort_args(&mut self, args: &[HirArg], span: Span) {
        let names: Vec<Option<String>> = args.iter().map(|arg| arg.name.clone()).collect();
        tracing::debug!(
            arg_count = args.len(),
            ?names,
            "std.frame sort arguments sent to nulls check"
        );
        let shaped =
            args.len() == 2 && args[0].name.is_none() && args[1].name.as_deref() == Some("nulls");
        if !shaped {
            self.diags.push(Diagnostic::error(
                "sort requires one positional column and `nulls` of \"first\" or \"last\"".into(),
                span,
                self.source,
            ));
            for arg in args {
                let _ = self.check_expr(&arg.value, None);
            }
            return;
        }
        let column_ty = self.check_expr(&args[0].value, Some(&Ty::Str));
        if self.uf.unify(&Ty::Str, &column_ty).is_err() {
            let arg_span = hir_expr_span(&args[0].value);
            self.diags.push(Diagnostic::error(
                "sort column must be str".into(),
                arg_span,
                self.source,
            ));
        }
        let value_ty = self.check_expr(&args[1].value, Some(&Ty::Str));
        let literal = match &args[1].value {
            HirExpr::StringLit(text, _) => Some(text.as_str()),
            _ => None,
        };
        tracing::debug!(?literal, ?value_ty, "std.frame sort nulls payload");
        if self.uf.unify(&Ty::Str, &value_ty).is_err() || !matches!(literal, Some("first" | "last"))
        {
            let arg_span = hir_expr_span(&args[1].value);
            self.diags.push(Diagnostic::error(
                "sort argument `nulls` must be the string \"first\" or \"last\"".into(),
                arg_span,
                self.source,
            ));
        }
    }

    /// `sum`, `count`, `mean`, `min`, and `max` inside a literal `agg` list
    /// require `.alias(name)`. A non-literal argument is left to runtime.
    pub(super) fn check_frame_agg_alias(&mut self, args: &[HirArg], span: Span) {
        for arg in args {
            if agg_literal_missing_alias(&arg.value) {
                self.diags.push(Diagnostic::error(
                    "aggregation inside agg requires .alias(name)".into(),
                    span,
                    self.source,
                ));
            }
        }
    }

    /// `from_list` of a host list. `list[int]` is Array of i64, `list[bool]`
    /// is Array of bool, and `list[float]` is Array of f64. i32 and f32 are
    /// not host-list dtypes.
    pub(super) fn check_array_from_list(&mut self, args: &[HirArg], span: Span) -> Ty {
        tracing::debug!(
            arg_count = args.len(),
            "std.array from_list arguments sent to dtype mapping"
        );
        if args.len() != 1 || args[0].name.is_some() {
            self.diags.push(Diagnostic::error(
                "from_list takes one positional list".into(),
                span,
                self.source,
            ));
            for arg in args {
                let _ = self.check_expr(&arg.value, None);
            }
            return Ty::Error;
        }
        let checked = self.check_expr(&args[0].value, None);
        let arg_ty = self.uf.resolve(&checked);
        tracing::debug!(?arg_ty, "std.array from_list host list payload");
        let dtype = match &arg_ty {
            Ty::List(inner) => match inner.as_ref() {
                Ty::Int => Some("i64"),
                Ty::Bool => Some("bool"),
                Ty::Float => Some("f64"),
                _ => None,
            },
            _ => None,
        };
        match dtype {
            Some(name) => Ty::Array(Box::new(Ty::Named(name.into()))),
            None => {
                self.diags.push(Diagnostic::error(
                    "from_list accepts list of int, list of float, or list of bool".into(),
                    hir_expr_span(&args[0].value),
                    self.source,
                ));
                Ty::Error
            }
        }
    }

    /// `astype` takes one dtype token and returns Array of that token.
    /// Legal tokens are i32, i64, f32, f64, and bool.
    pub(super) fn check_array_astype(&mut self, args: &[HirArg], span: Span) -> Ty {
        tracing::debug!(
            arg_count = args.len(),
            "std.array astype arguments sent to dtype check"
        );
        if args.len() != 1 || args[0].name.is_some() {
            self.diags.push(Diagnostic::error(
                "astype takes one dtype identifier".into(),
                span,
                self.source,
            ));
            for arg in args {
                let _ = self.check_expr(&arg.value, None);
            }
            return Ty::Error;
        }
        let value_ty = self.check_expr(&args[0].value, None);
        let name = match &args[0].value {
            HirExpr::Ident(name, _) => Some(name.as_str()),
            _ => None,
        };
        tracing::debug!(?name, ?value_ty, "std.array astype dtype payload");
        match name {
            Some(dtype @ ("i32" | "i64" | "f32" | "f64" | "bool")) => {
                Ty::Array(Box::new(Ty::Named(dtype.into())))
            }
            _ => {
                self.diags.push(Diagnostic::error(
                    "astype accepts i32, i64, f32, f64, or bool".into(),
                    hir_expr_span(&args[0].value),
                    self.source,
                ));
                Ty::Error
            }
        }
    }

    /// `mean` and `std` are legal only on Array of f32 or Array of f64.
    pub(super) fn array_float_reduction_ok(
        &mut self,
        obj_ty: &Ty,
        method: &str,
        span: Span,
    ) -> bool {
        let Ty::Array(inner) = obj_ty else {
            return true;
        };
        let inner = self.uf.resolve(inner);
        let ok = matches!(inner, Ty::Named(ref name) if name == "f32" || name == "f64");
        tracing::debug!(?inner, method, ok, "std.array reduction dtype");
        if !ok {
            self.diags.push(Diagnostic::error(
                format!(
                    "{method} is legal only on Array of f32 or Array of f64; use astype to align the dtype"
                ),
                span,
                self.source,
            ));
        }
        ok
    }

    /// Host list produced by `to_list` for integer and bool plan dtypes.
    /// f32 and f64 keep the generated `Result[list[float]]` signature.
    pub(super) fn array_to_list_ty(inner: &Ty) -> Option<Ty> {
        let elem = match inner {
            Ty::Named(name) if name == "i64" || name == "i32" => Ty::Int,
            Ty::Named(name) if name == "bool" => Ty::Bool,
            Ty::Bool => Ty::Bool,
            _ => return None,
        };
        tracing::debug!(
            ?inner,
            elem = elem.signature(),
            "std.array to_list host mapping"
        );
        Some(Ty::Result(
            Box::new(Ty::List(Box::new(elem))),
            Box::new(Ty::Str),
        ))
    }

    pub(super) fn check_arguments(&mut self, expected: &[Ty], actual: &[HirArg], span: Span) {
        if expected.len() != actual.len() {
            self.diags.push(
                Diagnostic::error(
                    crate::typeck::diagnostics::msg_arg_count_mismatch(
                        expected.len(),
                        actual.len(),
                    ),
                    span,
                    self.source,
                )
                .with_code(crate::typeck::diagnostics::codes::TYPES_ARG_COUNT_MISMATCH),
            );
            for arg in actual {
                let _ = self.check_expr(&arg.value, None);
            }
            return;
        }
        for (e, a) in expected.iter().zip(actual.iter()) {
            let a_ty = self.check_expr(&a.value, Some(e));
            if let Err(msg) = self.uf.unify(e, &a_ty) {
                let arg_span = hir_expr_span(&a.value);
                self.diags.push(Diagnostic {
                    severity: TypeckSeverity::Error,
                    message: format!("Argument type mismatch: {msg}"),
                    span: arg_span,
                    expected_type: Some(format!("{e:?}")),
                    found_type: Some(format!("{a_ty:?}")),
                    context: Some(Diagnostic::capture_context(self.source, arg_span)),
                    suggestions: vec![],
                    category: crate::typeck::diagnostics::DiagnosticCategory::Typecheck,
                    code: Some(crate::typeck::diagnostics::codes::TYPES_ARG_TYPE_MISMATCH.into()),
                    fixes: vec![],
                    line_col: None,
                    missing_cases: vec![],
                    ast_node_kind: None,
                });
            }
        }
    }

    pub(super) fn infer_model_device(&self, expr: &HirExpr) -> Option<String> {
        match expr {
            HirExpr::MethodCall(recv, method, args, _, _) => match method.as_str() {
                "to_device" => args.first().and_then(|arg| match &arg.value {
                    HirExpr::StringLit(dev, _) => Some(dev.clone()),
                    _ => None,
                }),
                "load_exported" | "load_safetensors" | "load_onnx" => Some("cpu".to_string()),
                "unwrap" | "expect" => self.infer_model_device(recv),
                _ => None,
            },
            HirExpr::Try(t) => self.infer_model_device(&t.target),
            HirExpr::Ident(name, _) => self.env.lookup_model_device(name).map(str::to_string),
            HirExpr::Block(stmts, _) => Self::infer_stmts_tail_device(self, stmts),
            HirExpr::If(_, then_stmts, else_stmts, _) => {
                let then_dev = Self::infer_stmts_tail_device(self, then_stmts);
                let else_dev = else_stmts
                    .as_deref()
                    .and_then(|s| Self::infer_stmts_tail_device(self, s));
                if then_dev
                    .as_deref()
                    .is_some_and(|d| d.trim().to_ascii_lowercase().starts_with("webgpu"))
                {
                    then_dev
                } else if else_dev
                    .as_deref()
                    .is_some_and(|d| d.trim().to_ascii_lowercase().starts_with("webgpu"))
                {
                    else_dev
                } else {
                    then_dev.or(else_dev)
                }
            }
            HirExpr::Match(_, arms, _) => {
                let mut fallback = None;
                for arm in arms {
                    if let Some(dev) = self.infer_model_device(&arm.body) {
                        if dev.trim().to_ascii_lowercase().starts_with("webgpu") {
                            return Some(dev);
                        }
                        if fallback.is_none() {
                            fallback = Some(dev);
                        }
                    }
                }
                fallback
            }
            _ => None,
        }
    }

    fn infer_stmts_tail_device(&self, stmts: &[HirStmt]) -> Option<String> {
        match stmts.last()? {
            HirStmt::Expr { expr, .. }
            | HirStmt::Return {
                value: Some(expr), ..
            } => self.infer_model_device(expr),
            _ => None,
        }
    }

    pub(super) fn bind_pattern(&mut self, pattern: &HirPattern, ty: &Ty, mutable: bool) {
        let ty = self.uf.resolve(ty);
        match pattern {
            HirPattern::Ident(name, _) => {
                self.env.define(
                    name.clone(),
                    Binding::new(ty.clone(), mutable, BindingKind::Variable),
                );
            }
            HirPattern::Tuple(patterns, span) => {
                if let Ty::Tuple(tys) = &ty {
                    if tys.len() != patterns.len() {
                        self.diags.push(Diagnostic::error(
                            crate::typeck::diagnostics::msg_tuple_size_mismatch(
                                tys.len(),
                                patterns.len(),
                            ),
                            *span,
                            self.source,
                        ));
                    }
                    for (p, t) in patterns.iter().zip(tys.iter()) {
                        self.bind_pattern(p, t, mutable);
                    }
                } else {
                    self.diags.push(Diagnostic::error(
                        format!("Cannot destructure non-tuple type {ty:?}"),
                        *span,
                        self.source,
                    ));
                }
            }
            HirPattern::Wildcard(_) => {}
            HirPattern::Literal(_, _) => {}
            HirPattern::Constructor(name, fields, span) => match &ty {
                Ty::Option(inner) if name == "Some" && fields.len() == 1 => {
                    self.bind_pattern(&fields[0], inner.as_ref(), mutable);
                }
                Ty::Result(ok, _err) if name == "Ok" && fields.len() == 1 => {
                    self.bind_pattern(&fields[0], ok.as_ref(), mutable);
                }
                Ty::Result(_ok, err) if (name == "Error" || name == "Err") && fields.len() == 1 => {
                    self.bind_pattern(&fields[0], err.as_ref(), mutable);
                }
                Ty::Option(_) if name == "None" && fields.is_empty() => {}
                _ => {
                    let expected_adt_name = match &ty {
                        Ty::Named(n) => Some(n.as_str()),
                        _ => None,
                    };
                    if let Some(field_defs) = self.env.lookup_adt_variant(name, expected_adt_name) {
                        for (i, p) in fields.iter().enumerate() {
                            let ft = field_defs
                                .get(i)
                                .map(|(_, t)| t.clone())
                                .unwrap_or(Ty::Error);
                            self.bind_pattern(p, &ft, mutable);
                        }
                    } else {
                        self.diags.push(Diagnostic::error(
                            format!("Unknown constructor or pattern mismatch: {name} on {ty:?}"),
                            *span,
                            self.source,
                        ));
                    }
                }
            },
        }
    }
}

fn agg_literal_missing_alias(expr: &HirExpr) -> bool {
    match expr {
        HirExpr::ListLit(items, _) => items.iter().any(agg_literal_missing_alias),
        HirExpr::MethodCall(_, method, _, _, _)
            if matches!(method.as_str(), "sum" | "count" | "mean" | "min" | "max") =>
        {
            true
        }
        HirExpr::MethodCall(object, method, _, _, _) if method == "alias" => {
            agg_literal_missing_alias(object)
                && !matches!(
                    object.as_ref(),
                    HirExpr::MethodCall(_, inner, _, _, _)
                        if matches!(inner.as_str(), "sum" | "count" | "mean" | "min" | "max")
                )
        }
        _ => false,
    }
}

fn host_numeric_binop(l: &Ty, r: &Ty) -> Ty {
    if l == &Ty::Int && r == &Ty::Int {
        Ty::Int
    } else if l == &Ty::Decimal && r == &Ty::Decimal {
        Ty::Decimal
    } else if (l == &Ty::Float || l == &Ty::Int) && (r == &Ty::Float || r == &Ty::Int) {
        Ty::Float
    } else {
        Ty::Error
    }
}
