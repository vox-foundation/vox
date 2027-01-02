//! Canonical WASM compute plane codegen for `@place(compute)` functions (`v14.0` Phase 782).
//!
//! Emits a standalone `wasm-compute/` Rust `cdylib` (`wasm32-unknown-unknown`, `edition = "2024"`,
//! `libm`, `rust_decimal` with `default-features = false`, and optional `vox-crypto` delegation)
//! paired with a pre-mount `src/vox-wasm-compute.ts` async loader using lossless `i64` (`BigInt`),
//! `BigInt64Array`, `Float64Array`, `TextEncoder`, and `TextDecoder` linear-memory views.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vox_compiler::ast::decl::fundecl::PlacementHint;
use vox_compiler::hir::{
    HirArg, HirBinOp, HirExpr, HirFn, HirModule, HirParam, HirPattern, HirStmt, HirType,
    HirTypeDef, HirUnOp,
};

/// Generated file map and exported function inventory for the `@place(compute)` WASM bundle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmComputeArtifacts {
    /// Relative output path -> generated file contents. Empty when no `@place(compute)` fns exist.
    pub files: BTreeMap<String, String>,
    /// Ordered list of `@place(compute)` function names exported across the WASM C-ABI boundary.
    pub exported_fns: Vec<String>,
    /// Compile-time diagnostics for `@place(compute)` functions containing unsupported HIR constructs.
    #[serde(default)]
    pub diagnostics: Vec<String>,
}

/// Collects all function names in `hir` carrying an explicit `@place(compute)` placement override.
#[must_use]
pub fn collect_compute_fn_names(hir: &HirModule) -> Vec<String> {
    hir.functions
        .iter()
        .filter(|f| f.placement_override == Some(PlacementHint::Compute))
        .map(|f| f.name.clone())
        .collect()
}

/// Emits the standalone `wasm-compute/` Rust `cdylib` crate and `src/vox-wasm-compute.ts` loader
/// for all `@place(compute)` functions in `hir`.
///
/// Returns an empty [`WasmComputeArtifacts`] when no `@place(compute)` functions exist so modules
/// without WASM compute pay zero bundle or build cost.
#[must_use]
pub fn emit_wasm_compute_artifacts(hir: &HirModule) -> WasmComputeArtifacts {
    let compute_fns: Vec<&HirFn> = hir
        .functions
        .iter()
        .filter(|f| f.placement_override == Some(PlacementHint::Compute))
        .collect();

    if compute_fns.is_empty() {
        return WasmComputeArtifacts::default();
    }

    let exported_fns: Vec<String> = compute_fns.iter().map(|f| f.name.clone()).collect();
    let uses_crypto = compute_fns_use_crypto(hir, &compute_fns);
    let mut diagnostics = Vec::new();

    let mut files = BTreeMap::new();
    files.insert(
        "wasm-compute/Cargo.toml".to_string(),
        emit_wasm_compute_cargo_toml(uses_crypto),
    );
    files.insert(
        "wasm-compute/src/lib.rs".to_string(),
        emit_wasm_compute_lib_rs(&hir.types, &compute_fns, uses_crypto, &mut diagnostics),
    );
    files.insert(
        "src/vox-wasm-compute.ts".to_string(),
        emit_vox_wasm_compute_ts(&compute_fns),
    );

    WasmComputeArtifacts {
        files,
        exported_fns,
        diagnostics,
    }
}

fn emit_wasm_compute_cargo_toml(uses_crypto: bool) -> String {
    let mut out = String::from(
        r#"[package]
name = "vox-wasm-compute"
version = "0.1.0"
edition = "2024"

[workspace]

[lib]
crate-type = ["cdylib"]

[dependencies]
libm = "0.2"
rust_decimal = { version = "1.36", default-features = false }
"#,
    );

    if uses_crypto {
        out.push_str("# Override via workspace layout if emitting outside the repo root.\n");
        out.push_str("vox-crypto = { path = \"../crates/vox-crypto\" }\n");
    }

    out.push_str(
        r#"
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
"#,
    );
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WasmAbiScalar {
    I64,
    F64,
    BoolI32,
    DecimalScaledI64,
    SliceHandleI64,
    Unit,
}

impl WasmAbiScalar {
    fn rust_inner_type(self) -> &'static str {
        match self {
            Self::I64 | Self::SliceHandleI64 => "i64",
            Self::F64 => "f64",
            Self::BoolI32 => "bool",
            Self::DecimalScaledI64 => "Decimal",
            Self::Unit => "()",
        }
    }

    fn rust_c_abi_type(self) -> &'static str {
        match self {
            Self::I64 | Self::DecimalScaledI64 | Self::SliceHandleI64 => "i64",
            Self::F64 => "f64",
            Self::BoolI32 => "i32",
            Self::Unit => "()",
        }
    }

    fn ts_type(self) -> &'static str {
        match self {
            Self::I64 | Self::SliceHandleI64 => "bigint",
            Self::DecimalScaledI64 => "string",
            Self::F64 => "number",
            Self::BoolI32 => "boolean",
            Self::Unit => "void",
        }
    }

    fn ts_raw_wasm_type(self) -> &'static str {
        match self {
            Self::I64 | Self::DecimalScaledI64 | Self::SliceHandleI64 => "bigint",
            Self::F64 | Self::BoolI32 => "number",
            Self::Unit => "void",
        }
    }
}

fn classify_hir_type(ty: Option<&HirType>) -> WasmAbiScalar {
    match ty {
        None | Some(HirType::Unit) => WasmAbiScalar::Unit,
        Some(HirType::Decimal) => WasmAbiScalar::DecimalScaledI64,
        Some(HirType::Named(name)) => match name.as_str() {
            "int" => WasmAbiScalar::I64,
            "float" => WasmAbiScalar::F64,
            "bool" => WasmAbiScalar::BoolI32,
            "dec" | "Decimal" => WasmAbiScalar::DecimalScaledI64,
            "Unit" => WasmAbiScalar::Unit,
            _ => WasmAbiScalar::SliceHandleI64,
        },
        Some(HirType::Generic(name, _)) if name == "Id" => WasmAbiScalar::I64,
        Some(_) => WasmAbiScalar::SliceHandleI64,
    }
}

fn sanitize_rust_ident(raw: &str) -> String {
    match raw {
        "type" | "match" | "fn" | "let" | "mut" | "ref" | "in" | "as" | "mod" | "use" | "pub"
        | "self" | "super" | "crate" | "move" | "loop" | "while" | "for" | "if" | "else"
        | "return" | "async" | "await" | "where" => format!("r#{raw}"),
        _ => raw.to_string(),
    }
}

fn collect_variant_owner_map(types: &[HirTypeDef]) -> BTreeMap<String, (String, usize)> {
    let mut map = BTreeMap::new();
    for td in types {
        for v in &td.variants {
            map.insert(v.name.clone(), (td.name.clone(), v.fields.len()));
        }
    }
    map
}

fn emit_hir_type_defs(types: &[HirTypeDef]) -> String {
    let mut out = String::new();
    for td in types {
        let type_name = sanitize_rust_ident(&td.name);
        if !td.variants.is_empty() {
            out.push_str(&format!(
                "\n#[derive(Debug, Clone)]\npub enum {type_name} {{\n"
            ));
            for v in &td.variants {
                let v_name = sanitize_rust_ident(&v.name);
                if v.fields.is_empty() {
                    out.push_str(&format!("    {v_name},\n"));
                } else {
                    let field_tys: Vec<&str> = v
                        .fields
                        .iter()
                        .map(|(_, ty)| classify_hir_type(Some(ty)).rust_inner_type())
                        .collect();
                    out.push_str(&format!("    {v_name}({}),\n", field_tys.join(", ")));
                }
            }
            out.push_str("}\n");
        } else if !td.fields.is_empty() {
            out.push_str(&format!(
                "\n#[derive(Debug, Clone)]\npub struct {type_name} {{\n"
            ));
            for (fname, fty) in &td.fields {
                let f_ident = sanitize_rust_ident(fname);
                let rust_ty = classify_hir_type(Some(fty)).rust_inner_type();
                out.push_str(&format!("    pub {f_ident}: {rust_ty},\n"));
            }
            out.push_str("}\n");
        }
    }
    out
}

fn emit_wasm_compute_lib_rs(
    types: &[HirTypeDef],
    compute_fns: &[&HirFn],
    uses_crypto: bool,
    diagnostics: &mut Vec<String>,
) -> String {
    let mut out = String::from(
        r#"//! Generated by `vox-codegen::wasm_compute` — canonical WASM compute plane (`wasm32-unknown-unknown`).
//! Do not hand-edit; regenerate with `vox build --target web`.
#![allow(clippy::needless_return, unused_imports)]

use libm as _;
use rust_decimal::Decimal;
"#,
    );

    if uses_crypto {
        out.push_str(
            r#"use vox_crypto::facades as vox_crypto_facades;

/// Deterministic BLAKE3 32-byte digest routed strictly through `vox_crypto::facades::secure_hash`.
pub fn __vox_wasm_blake3(data: &[u8]) -> [u8; 32] {
    vox_crypto_facades::secure_hash(data)
}

/// Deterministic SHA3-256 32-byte digest routed strictly through `vox_crypto::facades::compliance_hash`.
pub fn __vox_wasm_sha3_256(data: &[u8]) -> [u8; 32] {
    vox_crypto_facades::compliance_hash(data)
}
"#,
        );
    }

    out.push_str(
        r#"
/// Pack a UTF-8 string into an 8-byte aligned linear-memory buffer as `(ptr << 32) | len`
/// for lossless `Decimal` (all 28 decimal digits) and string transport across the WASM C-ABI.
#[allow(unsafe_code)]
pub fn __vox_wasm_pack_utf8(text: &str) -> i64 {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return 0;
    }
    assert!(
        bytes.len() <= u32::MAX as usize,
        "UTF-8 payload exceeds 32-bit WASM ABI length limit"
    );
    let ptr = vox_wasm_alloc(bytes.len());
    assert!(!ptr.is_null(), "vox_wasm_alloc failed for UTF-8 payload");
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    }
    (((ptr as usize as u64) << 32) | (bytes.len() as u64)) as i64
}

/// Decode and release a packed `(ptr << 32) | len` UTF-8 Decimal buffer losslessly across all 28 digits.
#[allow(unsafe_code)]
pub fn __vox_wasm_unpack_decimal(packed: i64) -> Decimal {
    let raw = packed as u64;
    let ptr_addr = (raw >> 32) as usize;
    let len = (raw & 0xFFFF_FFFF) as usize;
    if len == 0 || ptr_addr == 0 {
        panic!("invalid empty packed Decimal across WASM ABI");
    }
    assert!(
        ptr_addr.is_multiple_of(8) && len <= isize::MAX as usize && ptr_addr.checked_add(len).is_some(),
        "invalid pointer alignment or length for packed Decimal across WASM ABI"
    );
    let ptr = ptr_addr as *mut u8;
    let parsed = {
        let bytes = unsafe { core::slice::from_raw_parts(ptr, len) };
        let text = core::str::from_utf8(bytes).map(|s| s.to_owned());
        text.map(|owned| Decimal::from_str_exact(&owned))
    };
    vox_wasm_dealloc(ptr, len);
    parsed
        .expect("invalid UTF-8 Decimal across WASM ABI")
        .expect("invalid Decimal literal across WASM ABI")
}

/// Allocate `len` bytes aligned to 8 bytes in WASM linear memory for `BigInt64Array` / `Float64Array` / `TextEncoder` host views.
/// (`#[no_mangle]` C-ABI export using Rust 2024 `#[unsafe(no_mangle)]`.)
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn vox_wasm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return core::ptr::NonNull::<u8>::dangling().as_ptr();
    }
    let Ok(layout) = core::alloc::Layout::from_size_align(len, 8) else {
        return core::ptr::null_mut();
    };
    unsafe { std::alloc::alloc(layout) }
}

/// Release an 8-byte aligned buffer previously allocated by [`vox_wasm_alloc`].
/// (`#[no_mangle]` C-ABI export using Rust 2024 `#[unsafe(no_mangle)]`.)
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn vox_wasm_dealloc(ptr: *mut u8, len: usize) {
    if len == 0 || ptr.is_null() || !(ptr as usize).is_multiple_of(8) {
        return;
    }
    let Ok(layout) = core::alloc::Layout::from_size_align(len, 8) else {
        return;
    };
    unsafe {
        std::alloc::dealloc(ptr, layout);
    }
}
"#,
    );

    let variant_owners = collect_variant_owner_map(types);
    out.push_str(&emit_hir_type_defs(types));

    for func in compute_fns {
        out.push('\n');
        out.push_str(&emit_single_compute_fn_rust(
            func,
            &variant_owners,
            diagnostics,
        ));
    }

    out
}

fn emit_single_compute_fn_rust(
    func: &HirFn,
    variant_owners: &BTreeMap<String, (String, usize)>,
    diagnostics: &mut Vec<String>,
) -> String {
    let fn_name = &func.name;
    let inner_name = format!("__vox_compute_{fn_name}");
    let ret_scalar = classify_hir_type(func.return_type.as_ref());

    let inner_params: Vec<String> = func
        .params
        .iter()
        .map(|p| {
            let ident = sanitize_rust_ident(&p.name);
            let ty = classify_hir_type(p.type_ann.as_ref()).rust_inner_type();
            format!("{ident}: {ty}")
        })
        .collect();

    let c_abi_params: Vec<String> = func
        .params
        .iter()
        .map(|p| {
            let ident = sanitize_rust_ident(&p.name);
            let ty = classify_hir_type(p.type_ann.as_ref()).rust_c_abi_type();
            format!("{ident}: {ty}")
        })
        .collect();

    let converted_args: Vec<String> = func
        .params
        .iter()
        .map(|p| {
            let ident = sanitize_rust_ident(&p.name);
            match classify_hir_type(p.type_ann.as_ref()) {
                WasmAbiScalar::I64 | WasmAbiScalar::F64 | WasmAbiScalar::SliceHandleI64 => ident,
                WasmAbiScalar::BoolI32 => format!("{ident} != 0"),
                WasmAbiScalar::DecimalScaledI64 => format!("__vox_wasm_unpack_decimal({ident})"),
                WasmAbiScalar::Unit => "()".to_string(),
            }
        })
        .collect();

    let body_rust =
        try_lower_pure_body(&func.body, ret_scalar, variant_owners).unwrap_or_else(|| {
            diagnostics.push(format!(
                "E-WASM-COMPUTE-UNSUPPORTED: `@place(compute)` fn `{fn_name}` uses an HIR construct unsupported by wasm-compute lowering"
            ));
            let mut fallback = String::new();
            for p in &func.params {
                let ident = sanitize_rust_ident(&p.name);
                fallback.push_str(&format!("    let _ = &{ident};\n"));
            }
            fallback.push_str(&format!(
                "    compile_error!(\"unsupported HIR construct in `@place(compute)` fn `{fn_name}`\");\n"
            ));
            fallback
        });

    let inner_ret_sig = if ret_scalar == WasmAbiScalar::Unit {
        String::new()
    } else {
        format!(" -> {}", ret_scalar.rust_inner_type())
    };

    let c_abi_ret_sig = if ret_scalar == WasmAbiScalar::Unit {
        String::new()
    } else {
        format!(" -> {}", ret_scalar.rust_c_abi_type())
    };

    let call_inner = format!("{inner_name}({})", converted_args.join(", "));
    let c_abi_call_expr = match ret_scalar {
        WasmAbiScalar::I64 | WasmAbiScalar::F64 | WasmAbiScalar::SliceHandleI64 => call_inner,
        WasmAbiScalar::BoolI32 => format!("i32::from({call_inner})"),
        WasmAbiScalar::DecimalScaledI64 => {
            format!("__vox_wasm_pack_utf8(&({call_inner}).normalize().to_string())")
        }
        WasmAbiScalar::Unit => format!("{call_inner};"),
    };

    format!(
        r#"/// Typed lossless Rust implementation for `@place(compute)` fn `{fn_name}`.
pub fn {inner_name}({inner_params}){inner_ret_sig} {{
{body_rust}}}

/// C-ABI WASM export (`#[no_mangle]` / Rust 2024 `#[unsafe(no_mangle)]`) for `@place(compute)` fn `{fn_name}`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn {fn_name}({c_abi_params}){c_abi_ret_sig} {{
    {c_abi_call_expr}
}}
"#,
        inner_params = inner_params.join(", "),
        c_abi_params = c_abi_params.join(", "),
    )
}

fn try_lower_pure_body(
    stmts: &[HirStmt],
    ret_scalar: WasmAbiScalar,
    variant_owners: &BTreeMap<String, (String, usize)>,
) -> Option<String> {
    if stmts.is_empty() {
        return if ret_scalar == WasmAbiScalar::Unit {
            Some(String::new())
        } else {
            None
        };
    }
    try_lower_stmts(stmts, ret_scalar != WasmAbiScalar::Unit, 1, variant_owners)
}

fn try_lower_pattern(
    pat: &HirPattern,
    variant_owners: &BTreeMap<String, (String, usize)>,
) -> Option<String> {
    match pat {
        HirPattern::Wildcard(_) => Some("_".to_string()),
        HirPattern::Ident(name, _) => {
            if let Some((owner, 0)) = variant_owners.get(name) {
                Some(format!("{owner}::{name}"))
            } else {
                Some(sanitize_rust_ident(name))
            }
        }
        HirPattern::Literal(expr, _) => try_lower_pure_expr(expr, variant_owners),
        HirPattern::Tuple(items, _) => {
            let parts: Option<Vec<String>> = items
                .iter()
                .map(|p| try_lower_pattern(p, variant_owners))
                .collect();
            Some(format!("({})", parts?.join(", ")))
        }
        HirPattern::Constructor(name, subpats, _) => {
            let qualified = if let Some((owner, _)) = variant_owners.get(name) {
                format!("{owner}::{name}")
            } else {
                sanitize_rust_ident(name)
            };
            if subpats.is_empty() {
                Some(qualified)
            } else {
                let parts: Option<Vec<String>> = subpats
                    .iter()
                    .map(|p| try_lower_pattern(p, variant_owners))
                    .collect();
                Some(format!("{qualified}({})", parts?.join(", ")))
            }
        }
    }
}

fn try_lower_stmts(
    stmts: &[HirStmt],
    yield_last_expr: bool,
    indent_level: usize,
    variant_owners: &BTreeMap<String, (String, usize)>,
) -> Option<String> {
    let indent = "    ".repeat(indent_level);
    let mut out = String::new();
    for (idx, stmt) in stmts.iter().enumerate() {
        let is_last = idx + 1 == stmts.len();
        match stmt {
            HirStmt::Let {
                pattern: HirPattern::Ident(name, _),
                mutable,
                value,
                ..
            } => {
                let expr = try_lower_pure_expr(value, variant_owners)?;
                let mut_kw = if *mutable { "mut " } else { "" };
                let ident = sanitize_rust_ident(name);
                out.push_str(&format!("{indent}let {mut_kw}{ident} = {expr};\n"));
            }
            HirStmt::Assign { target, value, .. } => {
                let lhs = try_lower_pure_expr(target, variant_owners)?;
                let rhs = try_lower_pure_expr(value, variant_owners)?;
                out.push_str(&format!("{indent}{lhs} = {rhs};\n"));
            }
            HirStmt::Return { value, .. } => {
                if let Some(v) = value {
                    let expr = try_lower_pure_expr(v, variant_owners)?;
                    out.push_str(&format!("{indent}return {expr};\n"));
                } else {
                    out.push_str(&format!("{indent}return;\n"));
                }
            }
            HirStmt::While {
                condition, body, ..
            } => {
                let cond = try_lower_pure_expr(condition, variant_owners)?;
                let inner = try_lower_stmts(body, false, indent_level + 1, variant_owners)?;
                out.push_str(&format!("{indent}while {cond} {{\n{inner}{indent}}}\n"));
            }
            HirStmt::Loop { body, .. } => {
                let inner = try_lower_stmts(body, false, indent_level + 1, variant_owners)?;
                out.push_str(&format!("{indent}loop {{\n{inner}{indent}}}\n"));
            }
            HirStmt::Break { .. } => {
                out.push_str(&format!("{indent}break;\n"));
            }
            HirStmt::Continue { .. } => {
                out.push_str(&format!("{indent}continue;\n"));
            }
            HirStmt::Expr { expr, .. } => {
                let lowered = try_lower_pure_expr(expr, variant_owners)?;
                if is_last && yield_last_expr {
                    out.push_str(&format!("{indent}{lowered}\n"));
                } else {
                    out.push_str(&format!("{indent}{lowered};\n"));
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

fn try_lower_pure_expr(
    expr: &HirExpr,
    variant_owners: &BTreeMap<String, (String, usize)>,
) -> Option<String> {
    match expr {
        HirExpr::IntLit(v, _) => Some(format!("{v}_i64")),
        HirExpr::FloatLit(v, _) => {
            if v.is_finite() {
                Some(format!("{v:?}_f64"))
            } else {
                None
            }
        }
        HirExpr::BoolLit(b, _) => Some(b.to_string()),
        HirExpr::DecimalLit(d, _) => Some(format!(
            "Decimal::from_str_exact({d:?}).expect(\"invalid Decimal literal\")"
        )),
        HirExpr::Ident(name, _) => {
            if let Some((owner, 0)) = variant_owners.get(name) {
                Some(format!("{owner}::{name}"))
            } else {
                Some(sanitize_rust_ident(name))
            }
        }
        HirExpr::Unary(op, inner, _) => {
            let inner_s = try_lower_pure_expr(inner, variant_owners)?;
            match op {
                HirUnOp::Neg => Some(format!("(-{inner_s})")),
                HirUnOp::Not => Some(format!("(!{inner_s})")),
            }
        }
        HirExpr::Binary(op, lhs, rhs, _) => {
            let l = try_lower_pure_expr(lhs, variant_owners)?;
            let r = try_lower_pure_expr(rhs, variant_owners)?;
            let op_str = match op {
                HirBinOp::Add => "+",
                HirBinOp::Sub => "-",
                HirBinOp::Mul => "*",
                HirBinOp::Div => "/",
                HirBinOp::Mod => "%",
                HirBinOp::Lt => "<",
                HirBinOp::Gt => ">",
                HirBinOp::Lte => "<=",
                HirBinOp::Gte => ">=",
                HirBinOp::Is => "==",
                HirBinOp::Isnt => "!=",
                HirBinOp::And => "&&",
                HirBinOp::Or => "||",
                HirBinOp::Pipe => return None,
            };
            Some(format!("({l} {op_str} {r})"))
        }
        HirExpr::If(cond, then_stmts, else_stmts, _) => {
            let c = try_lower_pure_expr(cond, variant_owners)?;
            let t = try_lower_stmts(then_stmts, true, 1, variant_owners)?;
            if let Some(e_stmts) = else_stmts {
                let e = try_lower_stmts(e_stmts, true, 1, variant_owners)?;
                Some(format!("if {c} {{\n{t}}} else {{\n{e}}}"))
            } else {
                Some(format!("if {c} {{\n{t}}}"))
            }
        }
        HirExpr::Match(scrutinee, arms, _) => {
            let scrut = try_lower_pure_expr(scrutinee, variant_owners)?;
            let mut out = format!("match {scrut} {{\n");
            for arm in arms {
                let pat = try_lower_pattern(&arm.pattern, variant_owners)?;
                let body = try_lower_pure_expr(&arm.body, variant_owners)?;
                if let Some(guard) = &arm.guard {
                    let g = try_lower_pure_expr(guard, variant_owners)?;
                    out.push_str(&format!("        {pat} if {g} => {body},\n"));
                } else {
                    out.push_str(&format!("        {pat} => {body},\n"));
                }
            }
            out.push_str("    }");
            Some(out)
        }
        HirExpr::Block(stmts, _) => {
            let body = try_lower_stmts(stmts, true, 1, variant_owners)?;
            Some(format!("{{\n{body}}}"))
        }
        HirExpr::MethodCall(recv, method, args, _, _) => {
            if let HirExpr::Ident(base, _) = recv.as_ref()
                && (base == "crypto" || base == "vox_crypto")
                && args.len() == 1
                && matches!(
                    method.as_str(),
                    "hash_secure" | "secure_hash" | "compliance_hash"
                )
            {
                // `str` parameters cross the WASM C-ABI as packed `i64` slice handles while
                // `__vox_wasm_blake3`/`__vox_wasm_sha3_256` take `&[u8]` -> `[u8; 32]`;
                // reject until byte-slice ABI marshaling is wired to avoid emitting uncompilable Rust.
                return None;
            }
            None
        }
        HirExpr::Call(callee, args, _, _) => {
            if let HirExpr::Ident(name, _) = callee.as_ref() {
                let lowered_args: Option<Vec<String>> = args
                    .iter()
                    .map(|a| try_lower_pure_expr(&a.value, variant_owners))
                    .collect();
                let lowered_args = lowered_args?;
                if let Some((owner, arity)) = variant_owners.get(name)
                    && lowered_args.len() == *arity
                {
                    if *arity == 0 {
                        return Some(format!("{owner}::{name}"));
                    }
                    return Some(format!("{owner}::{name}({})", lowered_args.join(", ")));
                }
                match name.as_str() {
                    "blake3" | "hash_secure" | "secure_hash" | "sha3_256" | "compliance_hash"
                        if lowered_args.len() == 1 =>
                    {
                        // Reject until packed `i64` UTF-8/byte-slice ABI marshaling is wired.
                        return None;
                    }
                    _ => return None,
                }
            }
            None
        }
        _ => None,
    }
}

fn emit_vox_wasm_compute_ts(compute_fns: &[&HirFn]) -> String {
    let mut raw_interface_fields = String::new();
    let mut typed_wrappers = String::new();

    for func in compute_fns {
        let fn_name = &func.name;
        let ret_scalar = classify_hir_type(func.return_type.as_ref());

        let raw_params: Vec<String> = func
            .params
            .iter()
            .map(|p: &HirParam| {
                format!(
                    "{}: {}",
                    p.name,
                    classify_hir_type(p.type_ann.as_ref()).ts_raw_wasm_type()
                )
            })
            .collect();
        raw_interface_fields.push_str(&format!(
            "  readonly {fn_name}: ({}) => {};\n",
            raw_params.join(", "),
            ret_scalar.ts_raw_wasm_type()
        ));

        let ts_params: Vec<String> = func
            .params
            .iter()
            .map(|p: &HirParam| {
                format!(
                    "{}: {}",
                    p.name,
                    classify_hir_type(p.type_ann.as_ref()).ts_type()
                )
            })
            .collect();
        let forward_args: Vec<String> = func
            .params
            .iter()
            .map(
                |p: &HirParam| match classify_hir_type(p.type_ann.as_ref()) {
                    WasmAbiScalar::BoolI32 => format!("{} ? 1 : 0", p.name),
                    WasmAbiScalar::DecimalScaledI64 => format!("encodeDecimalToWasm({})", p.name),
                    _ => p.name.clone(),
                },
            )
            .collect();

        let invoke_expr = format!("exports.{fn_name}({})", forward_args.join(", "));
        let return_stmt = match ret_scalar {
            WasmAbiScalar::BoolI32 => format!("return {invoke_expr} !== 0;"),
            WasmAbiScalar::DecimalScaledI64 => {
                format!("return decodeDecimalFromWasm({invoke_expr});")
            }
            WasmAbiScalar::Unit => format!("{invoke_expr};"),
            _ => format!("return {invoke_expr};"),
        };

        typed_wrappers.push_str(&format!(
            r#"export function {fn_name}({params}): {ret} {{
  const exports = requireWasmExports();
  {return_stmt}
}}

"#,
            params = ts_params.join(", "),
            ret = ret_scalar.ts_type(),
        ));
    }

    format!(
        r#"// Generated by `vox-codegen::wasm_compute` — pre-mount WASM compute loader & linear-memory bridge.
// Uses lossless WebAssembly `i64` <-> JS `bigint`, `BigInt64Array`, `Float64Array`, `TextEncoder`, and `TextDecoder`.

export interface VoxWasmSlicePtr {{
  readonly ptr: number;
  readonly len: number;
}}

export interface VoxWasmComputeExports extends WebAssembly.Exports {{
  readonly memory: WebAssembly.Memory;
  readonly vox_wasm_alloc: (len: number) => number;
  readonly vox_wasm_dealloc: (ptr: number, len: number) => void;
{raw_interface_fields}}}

const utf8Encoder = new TextEncoder();
const utf8Decoder = new TextDecoder("utf-8", {{ fatal: true }});

let wasmInstanceExports: VoxWasmComputeExports | null = null;
let wasmInitPromise: Promise<VoxWasmComputeExports> | null = null;

/** Synchronous readiness check for pre-mount reactive signal guards. */
export function isWasmComputeReady(): boolean {{
  return wasmInstanceExports !== null;
}}

function requireWasmExports(): VoxWasmComputeExports {{
  if (wasmInstanceExports === null) {{
    throw new Error(
      "Vox WASM compute module is not initialized; await initVoxWasmCompute() before mounting root signals.",
    );
  }}
  return wasmInstanceExports;
}}

/** Pre-mount idempotent async loader for `vox_wasm_compute.wasm`. */
export async function initVoxWasmCompute(
  wasmUrl: string | URL = "/wasm/vox_wasm_compute.wasm",
): Promise<VoxWasmComputeExports> {{
  if (wasmInstanceExports !== null) {{
    return wasmInstanceExports;
  }}
  if (wasmInitPromise !== null) {{
    return wasmInitPromise;
  }}

  let activeMemory: WebAssembly.Memory | null = null;
  const imports: WebAssembly.Imports = {{
    vox_host: {{
      fill_random_bytes(ptr: number, len: number): void {{
        const mem = activeMemory ?? requireWasmExports().memory;
        if (len < 0 || ptr < 0 || ptr + len > mem.buffer.byteLength) {{
          throw new RangeError("fill_random_bytes slice out of WASM linear memory bounds");
        }}
        const target = new Uint8Array(mem.buffer, ptr, len);
        const MAX_RANDOM_CHUNK = 65536;
        for (let offset = 0; offset < len; offset += MAX_RANDOM_CHUNK) {{
          const end = Math.min(offset + MAX_RANDOM_CHUNK, len);
          globalThis.crypto.getRandomValues(target.subarray(offset, end));
        }}
      }},
    }},
  }};

  wasmInitPromise = (async () => {{
    const urlStr = typeof wasmUrl === "string" ? wasmUrl : wasmUrl.toString();
    const response = await fetch(urlStr);
    if (!response.ok) {{
      throw new Error(`Failed to fetch Vox WASM compute binary (${{response.status}}): ${{urlStr}}`);
    }}

    let instantiated: WebAssembly.WebAssemblyInstantiatedSource;
    if (
      typeof WebAssembly.instantiateStreaming === "function" &&
      (response.headers.get("content-type") ?? "").includes("application/wasm")
    ) {{
      instantiated = await WebAssembly.instantiateStreaming(response, imports);
    }} else {{
      const bytes = await response.arrayBuffer();
      instantiated = await WebAssembly.instantiate(bytes, imports);
    }}

    const exports = instantiated.instance.exports as VoxWasmComputeExports;
    activeMemory = exports.memory;
    wasmInstanceExports = exports;
    return wasmInstanceExports;
  }})().catch((err) => {{
    wasmInitPromise = null;
    throw err;
  }});

  return wasmInitPromise;
}}

/** Encode a UTF-8 string into WASM linear memory via `TextEncoder`. */
export function encodeUtf8ToWasm(text: string): VoxWasmSlicePtr {{
  const exports = requireWasmExports();
  const encoded = utf8Encoder.encode(text);
  const ptr = exports.vox_wasm_alloc(encoded.byteLength);
  if (encoded.byteLength > 0 && ptr === 0) {{
    throw new Error("vox_wasm_alloc failed while encoding UTF-8 payload");
  }}
  new Uint8Array(exports.memory.buffer, ptr, encoded.byteLength).set(encoded);
  return {{ ptr, len: encoded.byteLength }};
}}

/** Decode a UTF-8 byte slice from WASM linear memory via `TextDecoder`. */
export function decodeUtf8FromWasm(ptr: number, len: number): string {{
  const exports = requireWasmExports();
  const bytes = new Uint8Array(exports.memory.buffer, ptr, len);
  return utf8Decoder.decode(bytes);
}}

/** Encode an exact Decimal string into WASM linear memory as packed `(ptr << 32) | len` `bigint`. */
export function encodeDecimalToWasm(value: string): bigint {{
  const slice = encodeUtf8ToWasm(value);
  return (BigInt(slice.ptr) << 32n) | BigInt(slice.len);
}}

/** Decode and free a packed `(ptr << 32) | len` lossless Decimal UTF-8 buffer from WASM linear memory. */
export function decodeDecimalFromWasm(packed: bigint): string {{
  const exports = requireWasmExports();
  const ptr = Number(BigInt.asUintN(64, packed) >> 32n);
  const len = Number(BigInt.asUintN(32, packed));
  try {{
    return decodeUtf8FromWasm(ptr, len);
  }} finally {{
    if (len > 0 && ptr !== 0) {{
      exports.vox_wasm_dealloc(ptr, len);
    }}
  }}
}}

/** Zero-copy lossless 64-bit integer view over WASM linear memory (`BigInt64Array`). */
export function viewInt64Buffer(byteOffset: number, length: number): BigInt64Array {{
  const exports = requireWasmExports();
  const byteLen = length * BigInt64Array.BYTES_PER_ELEMENT;
  if (byteOffset < 0 || byteOffset % 8 !== 0 || byteOffset + byteLen > exports.memory.buffer.byteLength) {{
    throw new RangeError("viewInt64Buffer offset/length must be 8-byte aligned and in bounds");
  }}
  return new BigInt64Array(exports.memory.buffer, byteOffset, length);
}}

/** Zero-copy 64-bit float view over WASM linear memory (`Float64Array`). */
export function viewFloat64Buffer(byteOffset: number, length: number): Float64Array {{
  const exports = requireWasmExports();
  const byteLen = length * Float64Array.BYTES_PER_ELEMENT;
  if (byteOffset < 0 || byteOffset % 8 !== 0 || byteOffset + byteLen > exports.memory.buffer.byteLength) {{
    throw new RangeError("viewFloat64Buffer offset/length must be 8-byte aligned and in bounds");
  }}
  return new Float64Array(exports.memory.buffer, byteOffset, length);
}}

/** Copy a `bigint[]` slice into WASM linear memory via `BigInt64Array`. */
export function writeInt64Slice(values: readonly bigint[]): VoxWasmSlicePtr {{
  const exports = requireWasmExports();
  const byteLen = values.length * BigInt64Array.BYTES_PER_ELEMENT;
  const ptr = exports.vox_wasm_alloc(byteLen);
  if (byteLen > 0 && ptr === 0) {{
    throw new Error("vox_wasm_alloc failed while writing i64 slice");
  }}
  const view = new BigInt64Array(exports.memory.buffer, ptr, values.length);
  for (let i = 0; i < values.length; i += 1) {{
    view[i] = values[i];
  }}
  return {{ ptr, len: values.length }};
}}

/** Copy a `number[]` slice into WASM linear memory via `Float64Array`. */
export function writeFloat64Slice(values: readonly number[]): VoxWasmSlicePtr {{
  const exports = requireWasmExports();
  const byteLen = values.length * Float64Array.BYTES_PER_ELEMENT;
  const ptr = exports.vox_wasm_alloc(byteLen);
  if (byteLen > 0 && ptr === 0) {{
    throw new Error("vox_wasm_alloc failed while writing f64 slice");
  }}
  const view = new Float64Array(exports.memory.buffer, ptr, values.length);
  view.set(values);
  return {{ ptr, len: values.length }};
}}

{typed_wrappers}"#
    )
}

fn compute_fns_use_crypto(hir: &HirModule, compute_fns: &[&HirFn]) -> bool {
    if hir
        .rust_imports
        .iter()
        .any(|imp| imp.crate_name == "vox-crypto" || imp.crate_name == "vox_crypto")
    {
        return true;
    }
    compute_fns.iter().any(|f| stmts_use_crypto(&f.body))
}

fn stmts_use_crypto(stmts: &[HirStmt]) -> bool {
    stmts.iter().any(stmt_uses_crypto)
}

fn stmt_uses_crypto(stmt: &HirStmt) -> bool {
    match stmt {
        HirStmt::Let { value, .. } => expr_uses_crypto(value),
        HirStmt::Assign { target, value, .. } => {
            expr_uses_crypto(target) || expr_uses_crypto(value)
        }
        HirStmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_crypto),
        HirStmt::Expr { expr, .. } => expr_uses_crypto(expr),
        HirStmt::While {
            condition, body, ..
        } => expr_uses_crypto(condition) || stmts_use_crypto(body),
        HirStmt::Loop { body, .. } => stmts_use_crypto(body),
        HirStmt::Break { .. } | HirStmt::Continue { .. } => false,
    }
}

fn is_crypto_method_name(name: &str) -> bool {
    matches!(
        name,
        "hash_fast"
            | "hash_fast_hex"
            | "hash_secure"
            | "secure_hash"
            | "compliance_hash"
            | "keyed_hash"
            | "encrypt"
            | "decrypt"
            | "encrypt_with_nonce"
            | "decrypt_with_nonce"
            | "encrypt_with_aad"
            | "decrypt_with_aad"
            | "sign"
            | "verify"
    )
}

fn args_use_crypto(args: &[HirArg]) -> bool {
    args.iter().any(|a| expr_uses_crypto(&a.value))
}

fn expr_uses_crypto(expr: &HirExpr) -> bool {
    match expr {
        HirExpr::Ident(name, _) => {
            name == "crypto" || name == "vox_crypto" || is_crypto_method_name(name)
        }
        HirExpr::FieldAccess(base, field, _) => {
            field == "crypto" || is_crypto_method_name(field) || expr_uses_crypto(base)
        }
        HirExpr::MethodCall(recv, method, args, _, _) => {
            is_crypto_method_name(method) || expr_uses_crypto(recv) || args_use_crypto(args)
        }
        HirExpr::Call(callee, args, _, _) => expr_uses_crypto(callee) || args_use_crypto(args),
        HirExpr::Binary(_, lhs, rhs, _) => expr_uses_crypto(lhs) || expr_uses_crypto(rhs),
        HirExpr::Unary(_, inner, _)
        | HirExpr::Spawn(inner, _)
        | HirExpr::Lambda(_, _, inner, _, _) => expr_uses_crypto(inner),
        HirExpr::Try(t) => expr_uses_crypto(&t.target),
        HirExpr::With(a, b, _) | HirExpr::Index(a, b, _) => {
            expr_uses_crypto(a) || expr_uses_crypto(b)
        }
        HirExpr::ObjectLit(entries, _) => entries.iter().any(|(_, v)| expr_uses_crypto(v)),
        HirExpr::ListLit(items, _)
        | HirExpr::TupleLit(items, _)
        | HirExpr::JsxFragment(items, _) => items.iter().any(expr_uses_crypto),
        HirExpr::Match(scrutinee, arms, _) => {
            expr_uses_crypto(scrutinee)
                || arms.iter().any(|arm| {
                    arm.guard.as_deref().is_some_and(expr_uses_crypto)
                        || expr_uses_crypto(&arm.body)
                })
        }
        HirExpr::If(cond, then_stmts, else_stmts, _) => {
            expr_uses_crypto(cond)
                || stmts_use_crypto(then_stmts)
                || else_stmts.as_deref().is_some_and(stmts_use_crypto)
        }
        HirExpr::For(_, _, iter, body, key, _) => {
            expr_uses_crypto(iter)
                || expr_uses_crypto(body)
                || key.as_deref().is_some_and(expr_uses_crypto)
        }
        HirExpr::Block(stmts, _) => stmts_use_crypto(stmts),
        HirExpr::Jsx(el) => {
            el.attributes.iter().any(|a| expr_uses_crypto(&a.value))
                || el.children.iter().any(expr_uses_crypto)
        }
        HirExpr::JsxSelfClosing(el) => el.attributes.iter().any(|a| expr_uses_crypto(&a.value)),
        HirExpr::IntLit(_, _)
        | HirExpr::FloatLit(_, _)
        | HirExpr::StringLit(_, _)
        | HirExpr::BoolLit(_, _)
        | HirExpr::DecimalLit(_, _)
        | HirExpr::AsyncView(_)
        | HirExpr::WorkflowVersion(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{WasmComputeArtifacts, collect_compute_fn_names, emit_wasm_compute_artifacts};
    use vox_compiler::hir::{HirModule, lower_module};
    use vox_compiler::lexer::lex;
    use vox_compiler::parser::parse;

    fn lower_vox(source: &str) -> HirModule {
        let ast = parse(lex(source)).expect("Vox fixture must parse cleanly");
        lower_module(&ast)
    }

    #[test]
    fn collect_compute_fn_names_selects_only_compute_placement_overrides() {
        let hir = lower_vox(
            r#"
@pure
fn plain_helper(x: int) to int {
    return x + 1
}

@place(shared)
fn shared_helper(x: int) to int {
    return x * 2
}

@pure
@place(compute)
fn exact_ledger_sum(a: int, b: int) to int {
    return a + b
}

@place(native)
fn server_only(x: int) to int {
    return x
}

@pure
@place(compute)
fn scale_signal(x: float, factor: float) to float {
    return x * factor
}
"#,
        );

        let names = collect_compute_fn_names(&hir);
        assert_eq!(
            names,
            vec!["exact_ledger_sum".to_string(), "scale_signal".to_string()]
        );
    }

    #[test]
    fn emit_wasm_compute_artifacts_returns_empty_bundle_when_unused() {
        let hir = lower_vox(
            r#"
@pure
fn inline_only(a: int, b: int) to int {
    return a + b
}
"#,
        );

        let artifacts: WasmComputeArtifacts = emit_wasm_compute_artifacts(&hir);
        assert!(artifacts.files.is_empty(), "expected zero emitted files");
        assert!(
            artifacts.exported_fns.is_empty(),
            "expected zero exported fns"
        );
    }

    #[test]
    fn emit_wasm_compute_artifacts_emits_cdylib_lossless_i64_and_ts_loader() {
        let hir = lower_vox(
            r#"
@pure
@place(compute)
fn add_exact_i64(a: int, b: int) to int {
    return a + b
}
"#,
        );

        let artifacts = emit_wasm_compute_artifacts(&hir);
        assert_eq!(artifacts.exported_fns, vec!["add_exact_i64".to_string()]);
        assert_eq!(artifacts.files.len(), 3);

        let cargo_toml = artifacts
            .files
            .get("wasm-compute/Cargo.toml")
            .expect("wasm-compute/Cargo.toml");
        assert!(cargo_toml.contains("crate-type = [\"cdylib\"]"));
        assert!(cargo_toml.contains("edition = \"2024\""));
        assert!(cargo_toml.contains("libm ="));
        assert!(cargo_toml.contains("rust_decimal ="));
        assert!(cargo_toml.contains("default-features = false"));
        assert!(
            !cargo_toml.contains("vox-crypto"),
            "vox-crypto must stay omitted when no crypto builtins appear"
        );

        let lib_rs = artifacts
            .files
            .get("wasm-compute/src/lib.rs")
            .expect("wasm-compute/src/lib.rs");
        assert!(lib_rs.contains("no_mangle"));
        assert!(lib_rs.contains("pub extern \"C\" fn add_exact_i64(a: i64, b: i64) -> i64"));
        assert!(lib_rs.contains("pub fn __vox_compute_add_exact_i64(a: i64, b: i64) -> i64"));

        let loader_ts = artifacts
            .files
            .get("src/vox-wasm-compute.ts")
            .expect("src/vox-wasm-compute.ts");
        assert!(loader_ts.contains("export async function initVoxWasmCompute"));
        assert!(loader_ts.contains("export function isWasmComputeReady(): boolean"));
        assert!(loader_ts.contains("BigInt64Array"));
        assert!(loader_ts.contains("Float64Array"));
        assert!(loader_ts.contains("TextEncoder"));
        assert!(loader_ts.contains("TextDecoder"));
        assert!(loader_ts.contains("export function add_exact_i64(a: bigint, b: bigint): bigint"));
    }

    #[test]
    fn emit_wasm_compute_artifacts_links_vox_crypto_when_crypto_builtin_present() {
        let hir = lower_vox(
            r#"
@place(compute)
fn digest_payload(payload: str) to str {
    return crypto.hash_secure(payload)
}
"#,
        );

        let artifacts = emit_wasm_compute_artifacts(&hir);
        let cargo_toml = artifacts
            .files
            .get("wasm-compute/Cargo.toml")
            .expect("wasm-compute/Cargo.toml");
        assert!(
            cargo_toml.contains("vox-crypto"),
            "expected vox-crypto dependency when crypto builtin is called: {cargo_toml}"
        );

        let lib_rs = artifacts
            .files
            .get("wasm-compute/src/lib.rs")
            .expect("wasm-compute/src/lib.rs");
        assert!(lib_rs.contains("vox_crypto::facades"));
    }
}
