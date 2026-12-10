//! Svelte 5 `.svelte` component & `{#snippet}` emitter (`SVELTE-02`).

use std::collections::{BTreeSet, HashMap, HashSet};

use vox_compiler::hir::{
    HirExpr, HirFragmentDecl, HirImport, HirJsxAttr, HirModule, HirReactiveComponent,
    HirReactiveMember, HirStmt,
};

use crate::codegen_ts::hir_emit::{
    EmitCtx, emit_block_stmts, emit_hir_expr, emit_hir_stmt, map_hir_type_to_ts,
};

struct MarkupEnv<'a> {
    ctx: &'a EmitCtx<'a>,
    handler_ctx: &'a EmitCtx<'a>,
    fragments: &'a HashMap<&'a str, &'a HirFragmentDecl>,
    known_components: &'a HashSet<String>,
    extern_comp_modules: &'a HashMap<String, String>,
    component_params: HashMap<&'a str, Vec<&'a str>>,
}

impl MarkupEnv<'_> {
    fn is_component(&self, tag: &str) -> bool {
        self.known_components.contains(tag) || self.extern_comp_modules.contains_key(tag)
    }
}

fn is_valid_ts_ident(s: &str) -> bool {
    let mut chs = s.chars();
    let Some(first) = chs.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// Emit `<Name>.svelte` for a non-extern `HirReactiveComponent`.
#[must_use]
pub fn emit_svelte_component(
    hir: &HirModule,
    rc: &HirReactiveComponent,
    known_components: &HashSet<String>,
    extern_comp_modules: &HashMap<String, String>,
    endpoint_params: &HashMap<String, Vec<String>>,
) -> (String, String) {
    let empty_states = HashSet::new();
    let async_fn_names: HashSet<String> = hir.endpoint_fns.iter().map(|e| e.name.clone()).collect();
    let mut ctx = EmitCtx::new(&empty_states);
    ctx.async_fn_names = &async_fn_names;
    ctx.endpoint_params = endpoint_params;

    let handler_ctx = EmitCtx {
        state_names: &empty_states,
        async_fn_names: &async_fn_names,
        endpoint_params,
        local_exec_db: false,
        handler_await: true,
        current_fn: "",
    };

    let bound_names = rc
        .view
        .as_ref()
        .map(collect_bound_names)
        .unwrap_or_default();
    let used_idents = collect_component_idents(rc);
    let fragment_map: HashMap<&str, &HirFragmentDecl> =
        hir.fragments.iter().map(|f| (f.name.as_str(), f)).collect();

    let mut used_fragments = BTreeSet::new();
    let mut imported_components = BTreeSet::new();
    let mut imported_externs = BTreeSet::new();
    if let Some(view) = &rc.view {
        collect_view_refs(
            view,
            &rc.name,
            known_components,
            extern_comp_modules,
            &fragment_map,
            &mut imported_components,
            &mut imported_externs,
            &mut used_fragments,
        );
    }

    let mut script = String::new();
    let needs_on_mount = rc.members.iter().any(|m| {
        matches!(
            m,
            HirReactiveMember::OnMount(_) | HirReactiveMember::OnCleanup(_)
        )
    });
    if needs_on_mount {
        script.push_str("  import { onMount } from \"svelte\";\n");
    }
    for mod_spec in imported_externs_list(&imported_externs, extern_comp_modules) {
        script.push_str(&mod_spec);
    }
    for comp in &imported_components {
        script.push_str(&format!("  import {comp} from \"./{comp}.svelte\";\n"));
    }

    let live_endpoints: HashMap<&str, usize> = hir
        .endpoint_fns
        .iter()
        .filter(|e| e.is_live)
        .map(|e| (e.name.as_str(), e.params.len()))
        .collect();
    let stream_channels: HashSet<&str> = rc
        .members
        .iter()
        .filter_map(|m| match m {
            HirReactiveMember::OnStream(os) => Some(os.channel.as_str()),
            _ => None,
        })
        .collect();

    let mut named_endpoint_imports = BTreeSet::new();
    for e in &hir.endpoint_fns {
        if used_idents.contains(&e.name) {
            named_endpoint_imports.insert(e.name.clone());
        }
        let sub_name = format!("subscribe_{}", e.name);
        if e.is_live
            && (stream_channels.contains(e.name.as_str()) || used_idents.contains(&sub_name))
        {
            named_endpoint_imports.insert(sub_name);
        }
    }
    if !named_endpoint_imports.is_empty() {
        let joined = named_endpoint_imports
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        script.push_str(&format!("  import {{ {joined} }} from \"./vox-client\";\n"));
    }
    let needs_client_ns = !hir.endpoint_fns.is_empty()
        && stream_channels
            .iter()
            .any(|ch| !live_endpoints.contains_key(ch));
    if needs_client_ns {
        script.push_str("  import * as __voxClient from \"./vox-client\";\n");
    }

    let import_lines = collect_es_imports(&hir.imports, &used_idents);
    for line in import_lines {
        script.push_str(&format!("  {line}\n"));
    }

    // Typed `$props()` interface + `$bindable(...)` support.
    let mut prop_fields = Vec::new();
    let mut prop_bindings = Vec::new();
    for param in &rc.params {
        let ts_ty = param
            .type_ann
            .as_ref()
            .map_or_else(|| "unknown".to_string(), svelte_map_type);
        let optional = param.default.is_some() || ts_ty.ends_with("| undefined");
        let q = if optional { "?" } else { "" };
        prop_fields.push(format!("{}{q}: {ts_ty}", param.name));
        if bound_names.contains(&param.name) {
            let def_val = param
                .default
                .as_ref()
                .map(|d| emit_hir_expr(d, &ctx))
                .unwrap_or_else(|| default_for_ts(&ts_ty));
            prop_bindings.push(format!("{} = $bindable({def_val})", param.name));
        } else if let Some(def) = &param.default {
            let def_val = emit_hir_expr(def, &ctx);
            prop_bindings.push(format!("{} = {def_val}", param.name));
        } else {
            prop_bindings.push(param.name.clone());
        }
    }
    prop_fields.push("children?: import(\"svelte\").Snippet".to_string());
    prop_bindings.push("children".to_string());

    script.push_str(&format!(
        "  interface Props {{\n    {};\n  }}\n",
        prop_fields.join(";\n    ")
    ));
    script.push_str(&format!(
        "  let {{ {} }}: Props = $props();\n",
        prop_bindings.join(", ")
    ));

    let mut mount_blocks = Vec::new();
    let mut cleanup_blocks = Vec::new();
    let mut effect_blocks = Vec::new();

    for member in &rc.members {
        match member {
            HirReactiveMember::State(s) => {
                let init = emit_hir_expr(&s.init, &ctx);
                let ty_ann =
                    s.ty.as_ref()
                        .map(|t| format!("<{}>", svelte_map_type(t)))
                        .unwrap_or_default();
                script.push_str(&format!("  let {} = $state{ty_ann}({init});\n", s.name));
            }
            HirReactiveMember::Derived(d) => {
                let expr = emit_hir_expr(&d.expr, &ctx);
                script.push_str(&format!("  let {} = $derived({expr});\n", d.name));
            }
            HirReactiveMember::OnMount(om) => {
                mount_blocks.push(emit_block_stmts(&om.body, &ctx, 2));
            }
            HirReactiveMember::Effect(ef) => {
                effect_blocks.push(emit_block_stmts(&ef.body, &ctx, 2));
            }
            HirReactiveMember::OnCleanup(oc) => {
                cleanup_blocks.push(emit_block_stmts(&oc.body, &ctx, 3));
            }
            HirReactiveMember::OnStream(os) => {
                let binding = &os.binding;
                let body = emit_block_stmts(&os.body, &ctx, 3);
                if let Some(&param_count) = live_endpoints.get(os.channel.as_str())
                    && is_valid_ts_ident(&os.channel)
                {
                    let sub_fn = format!("subscribe_{}", os.channel);
                    let call_expr = if param_count == 0 {
                        format!("{sub_fn}(({binding}) => {{\n{body}    }})")
                    } else {
                        format!(
                            "{sub_fn}({{}} as unknown as Parameters<typeof {sub_fn}>[0], ({binding}) => {{\n{body}    }})"
                        )
                    };
                    effect_blocks.push(format!(
                        "    const unsub = {call_expr};\n    return () => {{\n      if (typeof unsub === \"function\") unsub();\n    }};\n"
                    ));
                } else {
                    let sub_key = format!("subscribe_{}", os.channel);
                    let sse_path = format!("/api/stream/{}", os.channel);
                    let mut stream_ef = format!(
                        "    const onStreamEvent = ({binding}: unknown) => {{\n{body}    }};\n"
                    );
                    if needs_client_ns {
                        stream_ef.push_str(&format!(
                            "    const subFn = (__voxClient as Record<string, unknown>)[{sub_key:?}];\n    if (typeof subFn === \"function\") {{\n      const unsub = (subFn as (cb: (payload: unknown) => void) => unknown)(onStreamEvent);\n      return () => {{\n        if (typeof unsub === \"function\") (unsub as () => void)();\n      }};\n    }}\n"
                        ));
                    }
                    stream_ef.push_str(&format!(
                        "    if (typeof EventSource !== \"undefined\") {{\n      const es = new EventSource({sse_path:?});\n      es.onmessage = (ev: MessageEvent) => {{\n        let parsed: unknown;\n        try {{\n          parsed = JSON.parse(String(ev.data));\n        }} catch {{\n          return;\n        }}\n        onStreamEvent(parsed);\n      }};\n      return () => {{\n        es.close();\n      }};\n    }}\n    return undefined;\n"
                    ));
                    effect_blocks.push(stream_ef);
                }
            }
            HirReactiveMember::Stmt(st) => {
                let rendered = emit_hir_stmt(st, &ctx, 1);
                for line in rendered.lines() {
                    script.push_str(&format!("  {line}\n"));
                }
            }
        }
    }

    if !mount_blocks.is_empty() || !cleanup_blocks.is_empty() {
        script.push_str("  onMount(() => {\n");
        for m in &mount_blocks {
            script.push_str(m);
            if !m.ends_with('\n') {
                script.push('\n');
            }
        }
        if !cleanup_blocks.is_empty() {
            script.push_str("    return () => {\n");
            for c in &cleanup_blocks {
                script.push_str(c);
                if !c.ends_with('\n') {
                    script.push('\n');
                }
            }
            script.push_str("    };\n");
        }
        script.push_str("  });\n");
    }

    for ef in &effect_blocks {
        script.push_str("  $effect(() => {\n");
        script.push_str(ef);
        if !ef.ends_with('\n') {
            script.push('\n');
        }
        script.push_str("  });\n");
    }

    let component_params: HashMap<&str, Vec<&str>> = hir
        .components
        .iter()
        .map(|c| {
            (
                c.name.as_str(),
                c.params.iter().map(|p| p.name.as_str()).collect(),
            )
        })
        .collect();

    let markup_env = MarkupEnv {
        ctx: &ctx,
        handler_ctx: &handler_ctx,
        fragments: &fragment_map,
        known_components,
        extern_comp_modules,
        component_params,
    };

    // Also include top-level module functions / snippets helper when fragments exist in module.
    let mut markup = String::new();
    for frag_name in &used_fragments {
        if let Some(frag) = fragment_map.get(frag_name.as_str()) {
            let params: Vec<String> = frag
                .params
                .iter()
                .map(|p| {
                    let ty = p
                        .type_ann
                        .as_ref()
                        .map_or_else(|| "unknown".to_string(), map_hir_type_to_ts);
                    format!("{}: {ty}", p.name)
                })
                .collect();
            markup.push_str(&format!(
                "{{#snippet {}({})}}\n",
                frag.name,
                params.join(", ")
            ));
            markup.push_str(&emit_markup_expr(&frag.body, &markup_env, 1));
            markup.push_str("{/snippet}\n\n");
        }
    }

    if let Some(view) = &rc.view {
        markup.push_str(&emit_markup_expr(view, &markup_env, 0));
    } else {
        markup.push_str("{@render children?.()}\n");
    }

    let mut style = String::new();
    if markup.contains("vox-col") {
        style.push_str(
            "  .vox-col { display: flex; flex-direction: column; gap: var(--vox-gap-md, 0.75rem); }\n",
        );
    }
    if markup.contains("vox-row") {
        style.push_str(
            "  .vox-row { display: flex; flex-direction: row; flex-wrap: wrap; gap: var(--vox-gap-md, 0.75rem); align-items: center; }\n",
        );
    }
    if markup.contains("vox-grid") {
        style.push_str("  .vox-grid { display: grid; gap: var(--vox-gap-md, 0.75rem); }\n");
    }
    if markup.contains("vox-card") {
        style.push_str(
            "  .vox-card { border-radius: var(--vox-radius-md, 0.75rem); padding: var(--vox-space-4, 1rem); }\n",
        );
    }
    for sb in &rc.styles {
        style.push_str(&format!("  {} {{\n", sb.selector));
        for (prop, val) in &sb.properties {
            style.push_str(&format!("    {prop}: {val};\n"));
        }
        style.push_str("  }\n");
    }

    let content = if style.is_empty() {
        format!("<script lang=\"ts\">\n{script}</script>\n\n{markup}")
    } else {
        format!("<script lang=\"ts\">\n{script}</script>\n\n{markup}\n<style>\n{style}</style>\n")
    };
    (format!("{}.svelte", rc.name), content)
}

fn imported_externs_list(
    extern_names: &BTreeSet<String>,
    extern_comp_modules: &HashMap<String, String>,
) -> Vec<String> {
    extern_names
        .iter()
        .filter_map(|name| {
            let spec = extern_comp_modules.get(name)?;
            if spec.ends_with(".svelte") {
                Some(format!("  import {name} from {spec:?};\n"))
            } else {
                Some(format!("  import {{ {name} }} from {spec:?};\n"))
            }
        })
        .collect()
}

fn collect_es_imports(imports: &[HirImport], used_idents: &HashSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for imp in imports {
        if let Some(spec) = &imp.es_module_specifier
            && used_idents.contains(&imp.item)
        {
            out.push(format!("import {{ {} }} from {spec:?};", imp.item));
        }
    }
    out
}

fn default_for_ts(ts: &str) -> String {
    match ts {
        "number" => "0".to_string(),
        "boolean" => "false".to_string(),
        "string" => "\"\"".to_string(),
        _ if ts.starts_with("readonly ") || ts.ends_with("[]") => "[]".to_string(),
        _ => "undefined as never".to_string(),
    }
}

fn collect_bound_names(expr: &HirExpr) -> HashSet<String> {
    let mut out = HashSet::new();
    fn walk(e: &HirExpr, out: &mut HashSet<String>) {
        match e {
            HirExpr::Jsx(el) => {
                for a in &el.attributes {
                    if a.name == "bind"
                        && let HirExpr::Ident(n, _) = &a.value
                    {
                        out.insert(n.clone());
                    }
                    walk(&a.value, out);
                }
                for c in &el.children {
                    walk(c, out);
                }
            }
            HirExpr::JsxSelfClosing(el) => {
                for a in &el.attributes {
                    if a.name == "bind"
                        && let HirExpr::Ident(n, _) = &a.value
                    {
                        out.insert(n.clone());
                    }
                    walk(&a.value, out);
                }
            }
            HirExpr::JsxFragment(children, _) => {
                for c in children {
                    walk(c, out);
                }
            }
            HirExpr::For(_, _, iter, body, _, _) => {
                walk(iter, out);
                walk(body, out);
            }
            HirExpr::If(c, t, e, _) => {
                walk(c, out);
                for s in t {
                    if let HirStmt::Expr { expr, .. } = s {
                        walk(expr, out);
                    }
                }
                if let Some(eb) = e {
                    for s in eb {
                        if let HirStmt::Expr { expr, .. } = s {
                            walk(expr, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    walk(expr, &mut out);
    out
}

fn collect_component_idents(rc: &HirReactiveComponent) -> HashSet<String> {
    let mut out = HashSet::new();
    fn walk_expr(e: &HirExpr, out: &mut HashSet<String>) {
        match e {
            HirExpr::Ident(n, _) => {
                out.insert(n.clone());
            }
            HirExpr::Call(callee, args, _, _) => {
                walk_expr(callee, out);
                for a in args {
                    walk_expr(&a.value, out);
                }
            }
            HirExpr::MethodCall(obj, _, args, _, _) => {
                walk_expr(obj, out);
                for a in args {
                    walk_expr(&a.value, out);
                }
            }
            HirExpr::FieldAccess(o, _, _) => walk_expr(o, out),
            HirExpr::Binary(_, l, r, _) => {
                walk_expr(l, out);
                walk_expr(r, out);
            }
            HirExpr::Unary(_, x, _) => walk_expr(x, out),
            HirExpr::ObjectLit(flds, _) => {
                for (_, v) in flds {
                    walk_expr(v, out);
                }
            }
            HirExpr::ListLit(items, _) | HirExpr::TupleLit(items, _) => {
                for i in items {
                    walk_expr(i, out);
                }
            }
            HirExpr::Jsx(el) => {
                out.insert(el.tag.clone());
                for a in &el.attributes {
                    walk_expr(&a.value, out);
                }
                for c in &el.children {
                    walk_expr(c, out);
                }
            }
            HirExpr::JsxSelfClosing(el) => {
                out.insert(el.tag.clone());
                for a in &el.attributes {
                    walk_expr(&a.value, out);
                }
            }
            HirExpr::JsxFragment(children, _) => {
                for c in children {
                    walk_expr(c, out);
                }
            }
            HirExpr::Lambda(_, _, b, _, _) | HirExpr::Spawn(b, _) => walk_expr(b, out),
            HirExpr::For(_, _, iter, body, key, _) => {
                walk_expr(iter, out);
                walk_expr(body, out);
                if let Some(k) = key {
                    walk_expr(k, out);
                }
            }
            HirExpr::If(c, t, e, _) => {
                walk_expr(c, out);
                for s in t {
                    walk_stmt(s, out);
                }
                if let Some(eb) = e {
                    for s in eb {
                        walk_stmt(s, out);
                    }
                }
            }
            HirExpr::Block(stmts, _) => {
                for s in stmts {
                    walk_stmt(s, out);
                }
            }
            _ => {}
        }
    }
    fn walk_stmt(s: &HirStmt, out: &mut HashSet<String>) {
        match s {
            HirStmt::Let { value, .. } => walk_expr(value, out),
            HirStmt::Assign { target, value, .. } => {
                walk_expr(target, out);
                walk_expr(value, out);
            }
            HirStmt::Return { value: Some(v), .. } => walk_expr(v, out),
            HirStmt::Expr { expr, .. } => walk_expr(expr, out),
            HirStmt::While {
                condition, body, ..
            } => {
                walk_expr(condition, out);
                for st in body {
                    walk_stmt(st, out);
                }
            }
            HirStmt::Loop { body, .. } => {
                for st in body {
                    walk_stmt(st, out);
                }
            }
            _ => {}
        }
    }
    for m in &rc.members {
        match m {
            HirReactiveMember::State(s) => walk_expr(&s.init, &mut out),
            HirReactiveMember::Derived(d) => walk_expr(&d.expr, &mut out),
            HirReactiveMember::Effect(e) => walk_expr(&e.body, &mut out),
            HirReactiveMember::OnMount(o) => walk_expr(&o.body, &mut out),
            HirReactiveMember::OnCleanup(o) => walk_expr(&o.body, &mut out),
            HirReactiveMember::OnStream(o) => walk_expr(&o.body, &mut out),
            HirReactiveMember::Stmt(s) => walk_stmt(s, &mut out),
        }
    }
    if let Some(v) = &rc.view {
        walk_expr(v, &mut out);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn collect_view_refs(
    expr: &HirExpr,
    self_name: &str,
    known_components: &HashSet<String>,
    extern_comp_modules: &HashMap<String, String>,
    fragments: &HashMap<&str, &HirFragmentDecl>,
    comps: &mut BTreeSet<String>,
    externs: &mut BTreeSet<String>,
    used_frags: &mut BTreeSet<String>,
) {
    match expr {
        HirExpr::Jsx(el) => {
            if el.tag == "RenderFragment" {
                if let Some(of_attr) = el.attributes.iter().find(|a| a.name == "of")
                    && let HirExpr::Ident(frag_name, _) = &of_attr.value
                {
                    used_frags.insert(frag_name.clone());
                }
            } else if fragments.contains_key(el.tag.as_str()) {
                used_frags.insert(el.tag.clone());
            } else if extern_comp_modules.contains_key(&el.tag) {
                externs.insert(el.tag.clone());
            } else if known_components.contains(&el.tag) && el.tag != self_name {
                comps.insert(el.tag.clone());
            }
            for c in &el.children {
                collect_view_refs(
                    c,
                    self_name,
                    known_components,
                    extern_comp_modules,
                    fragments,
                    comps,
                    externs,
                    used_frags,
                );
            }
        }
        HirExpr::JsxSelfClosing(el) => {
            if el.tag == "RenderFragment" {
                if let Some(of_attr) = el.attributes.iter().find(|a| a.name == "of")
                    && let HirExpr::Ident(frag_name, _) = &of_attr.value
                {
                    used_frags.insert(frag_name.clone());
                }
            } else if fragments.contains_key(el.tag.as_str()) {
                used_frags.insert(el.tag.clone());
            } else if extern_comp_modules.contains_key(&el.tag) {
                externs.insert(el.tag.clone());
            } else if known_components.contains(&el.tag) && el.tag != self_name {
                comps.insert(el.tag.clone());
            }
        }
        HirExpr::JsxFragment(children, _) => {
            for c in children {
                collect_view_refs(
                    c,
                    self_name,
                    known_components,
                    extern_comp_modules,
                    fragments,
                    comps,
                    externs,
                    used_frags,
                );
            }
        }
        HirExpr::For(_, _, _, body, _, _) => {
            collect_view_refs(
                body,
                self_name,
                known_components,
                extern_comp_modules,
                fragments,
                comps,
                externs,
                used_frags,
            );
        }
        HirExpr::If(_, t, e, _) => {
            for s in t {
                if let HirStmt::Expr { expr, .. } = s {
                    collect_view_refs(
                        expr,
                        self_name,
                        known_components,
                        extern_comp_modules,
                        fragments,
                        comps,
                        externs,
                        used_frags,
                    );
                }
            }
            if let Some(eb) = e {
                for s in eb {
                    if let HirStmt::Expr { expr, .. } = s {
                        collect_view_refs(
                            expr,
                            self_name,
                            known_components,
                            extern_comp_modules,
                            fragments,
                            comps,
                            externs,
                            used_frags,
                        );
                    }
                }
            }
        }
        HirExpr::Block(stmts, _) => {
            for s in stmts {
                if let HirStmt::Expr { expr, .. }
                | HirStmt::Return {
                    value: Some(expr), ..
                } = s
                {
                    collect_view_refs(
                        expr,
                        self_name,
                        known_components,
                        extern_comp_modules,
                        fragments,
                        comps,
                        externs,
                        used_frags,
                    );
                }
            }
        }
        HirExpr::Call(callee, args, _, _) => {
            if let HirExpr::Ident(tag, _) = callee.as_ref() {
                if fragments.contains_key(tag.as_str()) {
                    used_frags.insert(tag.clone());
                } else if extern_comp_modules.contains_key(tag) {
                    externs.insert(tag.clone());
                } else if known_components.contains(tag) && tag != self_name {
                    comps.insert(tag.clone());
                }
            }
            for a in args {
                collect_view_refs(
                    &a.value,
                    self_name,
                    known_components,
                    extern_comp_modules,
                    fragments,
                    comps,
                    externs,
                    used_frags,
                );
            }
        }
        _ => {}
    }
}

fn emit_markup_expr(expr: &HirExpr, env: &MarkupEnv<'_>, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    match expr {
        HirExpr::Jsx(el) => {
            if el.tag == "RenderFragment" {
                let frag = el
                    .attributes
                    .iter()
                    .find(|a| a.name == "of")
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .unwrap_or_else(|| "children".to_string());
                let args = el
                    .attributes
                    .iter()
                    .find(|a| a.name == "args")
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .unwrap_or_default();
                return format!("{pad}{{@render {frag}({args})}}\n");
            }
            if env.fragments.contains_key(el.tag.as_str()) {
                let args = el
                    .attributes
                    .iter()
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("{pad}{{@render {}({args})}}\n", el.tag);
            }
            let is_comp = env.is_component(&el.tag);
            let (html_tag, default_class, extra_attrs) = if is_comp {
                (el.tag.as_str(), None, None)
            } else {
                map_svelte_tag(&el.tag)
            };
            let attrs = format_svelte_attrs(
                &el.tag,
                &el.attributes,
                default_class,
                extra_attrs,
                is_comp,
                env.ctx,
                env.handler_ctx,
            );
            if el.children.is_empty() && (is_void_html_tag(html_tag) || is_comp) {
                return format!("{pad}<{html_tag}{attrs} />\n");
            }
            let mut out = format!("{pad}<{html_tag}{attrs}>\n");
            for ch in &el.children {
                out.push_str(&emit_markup_expr(ch, env, indent + 1));
            }
            out.push_str(&format!("{pad}</{html_tag}>\n"));
            out
        }
        HirExpr::JsxSelfClosing(el) => {
            if el.tag == "RenderFragment" {
                let frag = el
                    .attributes
                    .iter()
                    .find(|a| a.name == "of")
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .unwrap_or_else(|| "children".to_string());
                return format!("{pad}{{@render {frag}()}}\n");
            }
            if env.fragments.contains_key(el.tag.as_str()) {
                let args = el
                    .attributes
                    .iter()
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("{pad}{{@render {}({args})}}\n", el.tag);
            }
            let is_comp = env.is_component(&el.tag);
            let (html_tag, default_class, extra_attrs) = if is_comp {
                (el.tag.as_str(), None, None)
            } else {
                map_svelte_tag(&el.tag)
            };
            let attrs = format_svelte_attrs(
                &el.tag,
                &el.attributes,
                default_class,
                extra_attrs,
                is_comp,
                env.ctx,
                env.handler_ctx,
            );
            if is_void_html_tag(html_tag)
                || is_comp
                || html_tag.chars().next().is_some_and(char::is_uppercase)
            {
                format!("{pad}<{html_tag}{attrs} />\n")
            } else {
                format!("{pad}<{html_tag}{attrs}></{html_tag}>\n")
            }
        }
        HirExpr::JsxFragment(children, _) => {
            let mut out = String::new();
            for ch in children {
                out.push_str(&emit_markup_expr(ch, env, indent));
            }
            out
        }
        HirExpr::StringLit(text, _) => format!("{pad}{}\n", escape_svelte_text(text)),
        HirExpr::For(var_name, opt_idx, iter, body, opt_key, _) => {
            let iter_ts = emit_hir_expr(iter, env.ctx);
            let idx_part = opt_idx
                .as_ref()
                .map(|i| format!(", {i}"))
                .unwrap_or_default();
            let key_part = opt_key
                .as_ref()
                .map(|k| format!(" ({})", emit_hir_expr(k, env.ctx)))
                .unwrap_or_default();
            let mut out = format!("{pad}{{#each {iter_ts} as {var_name}{idx_part}{key_part}}}\n");
            out.push_str(&emit_markup_expr(body, env, indent + 1));
            out.push_str(&format!("{pad}{{/each}}\n"));
            out
        }
        HirExpr::If(cond, then_stmts, else_stmts, _) => {
            let cond_ts = emit_hir_expr(cond, env.ctx);
            let mut out = format!("{pad}{{#if {cond_ts}}}\n");
            out.push_str(&emit_stmt_markup_branch(then_stmts, env, indent + 1));
            if let Some(eb) = else_stmts {
                out.push_str(&format!("{pad}{{:else}}\n"));
                out.push_str(&emit_stmt_markup_branch(eb, env, indent + 1));
            }
            out.push_str(&format!("{pad}{{/if}}\n"));
            out
        }
        HirExpr::AsyncView(av) => {
            let src = emit_hir_expr(&av.source, env.ctx);
            let mut out = format!("{pad}{{#if ({src})._tag === \"fetching\"}}\n");
            if let Some(f) = &av.fetching_arm {
                out.push_str(&emit_markup_expr(f, env, indent + 1));
            }
            out.push_str(&format!("{pad}{{:else if ({src})._tag === \"empty\"}}\n"));
            if let Some(em) = &av.empty_arm {
                out.push_str(&emit_markup_expr(em, env, indent + 1));
            }
            out.push_str(&format!("{pad}{{:else if ({src})._tag === \"error\"}}\n"));
            if let Some(er) = &av.error_arm {
                out.push_str(&emit_markup_expr(er, env, indent + 1));
            }
            out.push_str(&format!("{pad}{{:else if ({src})._tag === \"ok\"}}\n"));
            if let Some(ok) = &av.ok_arm {
                out.push_str(&emit_markup_expr(ok, env, indent + 1));
            }
            out.push_str(&format!("{pad}{{/if}}\n"));
            out
        }
        HirExpr::Block(stmts, _) => emit_stmt_markup_branch(stmts, env, indent),
        HirExpr::Call(callee, args, _, _)
            if matches!(
                callee.as_ref(),
                HirExpr::Ident(tag, _)
                    if env.fragments.contains_key(tag.as_str())
                        || env.is_component(tag)
                        || is_known_svelte_view_call(tag)
            ) =>
        {
            let HirExpr::Ident(tag, _) = callee.as_ref() else {
                unreachable!();
            };
            if env.fragments.contains_key(tag.as_str()) {
                let arg_list = args
                    .iter()
                    .map(|a| emit_hir_expr(&a.value, env.ctx))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("{pad}{{@render {tag}({arg_list})}}\n");
            }
            if env.is_component(tag) {
                let declared_params = env.component_params.get(tag.as_str());
                let mut attrs = Vec::new();
                let mut child_exprs = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    if a.name.as_deref() == Some("children") {
                        child_exprs.push(&a.value);
                        continue;
                    }
                    let resolved_name = a
                        .name
                        .clone()
                        .or_else(|| {
                            declared_params
                                .and_then(|ps| ps.get(i))
                                .map(|s| (*s).to_string())
                        })
                        .unwrap_or_else(|| format!("arg{i}"));
                    attrs.push(HirJsxAttr {
                        name: resolved_name,
                        value: a.value.clone(),
                    });
                }
                let attrs_str =
                    format_svelte_attrs(tag, &attrs, None, None, true, env.ctx, env.handler_ctx);
                if child_exprs.is_empty() {
                    return format!("{pad}<{tag}{attrs_str} />\n");
                }
                let mut out = format!("{pad}<{tag}{attrs_str}>\n");
                for ch in child_exprs {
                    out.push_str(&emit_markup_expr(ch, env, indent + 1));
                }
                out.push_str(&format!("{pad}</{tag}>\n"));
                return out;
            }
            let attrs: Vec<HirJsxAttr> = args
                .iter()
                .enumerate()
                .map(|(i, a)| HirJsxAttr {
                    name: a.name.clone().unwrap_or_else(|| format!("arg{i}")),
                    value: a.value.clone(),
                })
                .collect();
            let (html_tag, default_class, extra_attrs) = map_svelte_tag(tag);
            let attrs_str = format_svelte_attrs(
                tag,
                &attrs,
                default_class,
                extra_attrs,
                false,
                env.ctx,
                env.handler_ctx,
            );
            if is_void_html_tag(html_tag) {
                format!("{pad}<{html_tag}{attrs_str} />\n")
            } else {
                format!("{pad}<{html_tag}{attrs_str}></{html_tag}>\n")
            }
        }
        other => {
            let expr_ts = emit_hir_expr(other, env.ctx);
            format!("{pad}{{{expr_ts}}}\n")
        }
    }
}

fn is_known_svelte_view_call(tag: &str) -> bool {
    let (mapped, dc, ex) = map_svelte_tag(tag);
    mapped != tag
        || dc.is_some()
        || ex.is_some()
        || matches!(
            tag,
            "spinner"
                | "progress"
                | "divider"
                | "input"
                | "textarea"
                | "select"
                | "button"
                | "text"
                | "heading"
                | "link"
                | "image"
                | "table"
                | "tabs"
                | "form"
                | "app_shell"
                | "dock_shell"
                | "bento_grid"
                | "bento_card"
                | "stat_kpi"
                | "rotary_knob"
                | "sparkline"
                | "area_chart"
                | "terminal_well"
                | "dropdown_menu"
                | "tab"
                | "icon"
        )
}

fn emit_stmt_markup_branch(stmts: &[HirStmt], env: &MarkupEnv<'_>, indent: usize) -> String {
    let mut out = String::new();
    for st in stmts {
        match st {
            HirStmt::Expr { expr, .. }
            | HirStmt::Return {
                value: Some(expr), ..
            } => {
                out.push_str(&emit_markup_expr(expr, env, indent));
            }
            _ => {}
        }
    }
    out
}

fn map_svelte_tag(tag: &str) -> (&str, Option<&'static str>, Option<&'static str>) {
    match tag {
        "column" | "vstack" => ("div", Some("vox-col"), None),
        "row" | "hstack" => ("div", Some("vox-row"), None),
        "grid" => ("div", Some("vox-grid"), None),
        "text" => ("p", None, None),
        "heading" => ("h2", None, None),
        "button" => ("button", None, Some("type=\"button\"")),
        "input" => ("input", None, None),
        "textarea" => ("textarea", None, None),
        "select" => ("select", None, None),
        "checkbox" => ("input", None, Some("type=\"checkbox\"")),
        "radio" => ("input", None, Some("type=\"radio\"")),
        "switch" => ("button", None, Some("type=\"button\" role=\"switch\"")),
        "slider" => ("input", None, Some("type=\"range\"")),
        "form" => ("form", None, None),
        "card" => ("section", Some("vox-card"), None),
        "panel" => ("div", Some("vox-panel"), None),
        "modal" | "dialog" => ("dialog", Some("vox-modal"), None),
        "drawer" => ("aside", Some("vox-drawer"), None),
        "tooltip" => ("div", None, Some("role=\"tooltip\"")),
        "toast" => ("div", None, Some("role=\"status\"")),
        "badge" => ("span", Some("vox-badge"), None),
        "avatar" => ("div", Some("vox-avatar"), None),
        "skeleton" => ("div", Some("vox-skeleton"), Some("aria-busy=\"true\"")),
        "progress" => ("progress", None, None),
        "spinner" => ("div", None, Some("role=\"status\" aria-label=\"Loading\"")),
        "tabs" => ("div", None, Some("role=\"tablist\"")),
        "tab" => (
            "button",
            Some("vox-tab"),
            Some("type=\"button\" role=\"tab\""),
        ),
        "table" => ("table", None, None),
        "code_block" => ("pre", None, None),
        "link" => ("a", None, None),
        "image" => ("img", None, None),
        "icon" => ("span", Some("vox-icon"), None),
        "divider" => ("hr", None, None),
        "spacer" => ("div", Some("vox-spacer"), Some("aria-hidden=\"true\"")),
        "menu" => ("div", None, Some("role=\"menu\"")),
        "dropdown_menu" => ("div", Some("vox-dropdown-menu"), Some("role=\"menu\"")),
        "listbox" => ("div", None, Some("role=\"listbox\"")),
        "combobox" => ("div", None, Some("role=\"combobox\"")),
        "overlay_host" => ("div", Some("vox-overlay-host"), None),
        "chrome" => ("div", Some("vox-chrome"), None),
        "viewport" => ("main", Some("vox-viewport"), None),
        "safe_area" => ("div", Some("vox-safe-area"), None),
        "app_shell" => ("div", Some("vox-app-shell"), None),
        "dock_shell" => ("div", Some("vox-dock-shell"), None),
        "bento_grid" => ("div", Some("vox-bento-grid"), None),
        "bento_card" => ("div", Some("vox-bento-card"), Some("role=\"region\"")),
        "surface_header" => ("header", Some("vox-surface-header"), None),
        "toolbar" => ("div", Some("vox-toolbar"), Some("role=\"toolbar\"")),
        "status_bar" => ("footer", Some("vox-status-bar"), None),
        "split_pane" => ("div", Some("vox-split-pane"), None),
        "scroll_area" => ("div", Some("vox-scroll-area"), None),
        "empty_state" => ("section", Some("vox-empty-state"), None),
        "stat_card" => ("section", Some("vox-stat-card"), None),
        "stat_kpi" => ("div", Some("vox-stat-kpi"), Some("role=\"region\"")),
        "rotary_knob" => ("div", Some("vox-rotary-knob"), Some("role=\"slider\"")),
        "sparkline" => ("div", Some("vox-sparkline"), None),
        "area_chart" => ("div", Some("vox-area-chart"), None),
        "terminal_well" => ("div", Some("vox-terminal-well"), Some("role=\"region\"")),
        "breadcrumb" => (
            "nav",
            Some("vox-breadcrumb"),
            Some("aria-label=\"Breadcrumb\""),
        ),
        "sidebar_nav" => ("nav", Some("vox-sidebar-nav"), None),
        "bottom_nav" => ("nav", Some("vox-bottom-nav"), None),
        "command_palette" => ("dialog", Some("vox-command-palette"), None),
        "sheet" => ("aside", Some("vox-sheet"), None),
        "popover" => ("div", Some("vox-popover"), None),
        "accordion" => ("details", Some("vox-accordion"), None),
        "callout" => ("aside", Some("vox-callout"), None),
        "data_table" => ("table", Some("vox-data-table"), None),
        "chart" => ("figure", Some("vox-chart"), None),
        other => (other, None, None),
    }
}

fn is_void_html_tag(tag: &str) -> bool {
    matches!(tag, "input" | "img" | "hr" | "br")
}

enum ClassFragment {
    Static(String),
    Dynamic(String),
}

fn escape_svelte_static_attr(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_js_template_static(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    let mut chars = val.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '`' => out.push_str("\\`"),
            '$' if chars.peek() == Some(&'{') => out.push_str("\\$"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_svelte_attrs(
    orig_tag: &str,
    attrs: &[HirJsxAttr],
    default_class: Option<&str>,
    extra_attrs: Option<&str>,
    is_component: bool,
    ctx: &EmitCtx<'_>,
    handler_ctx: &EmitCtx<'_>,
) -> String {
    let mut parts = Vec::new();
    let mut class_fragments = Vec::new();
    if let Some(dc) = default_class
        && !dc.is_empty()
    {
        class_fragments.push(ClassFragment::Static(dc.to_string()));
    }
    if let Some(ex) = extra_attrs {
        parts.push(ex.to_string());
    }

    for attr in attrs {
        match attr.name.as_str() {
            "raw_class" | "class" | "className" => {
                if let HirExpr::StringLit(s, _) = &attr.value {
                    if !s.is_empty() {
                        class_fragments.push(ClassFragment::Static(s.clone()));
                    }
                } else {
                    let expr_ts = emit_hir_expr(&attr.value, ctx);
                    class_fragments.push(ClassFragment::Dynamic(expr_ts));
                }
            }
            "bind" => {
                let target = emit_hir_expr(&attr.value, ctx);
                if !is_component && matches!(orig_tag, "checkbox" | "switch") {
                    parts.push(format!("bind:checked={{{target}}}"));
                } else {
                    parts.push(format!("bind:value={{{target}}}"));
                }
            }
            "to" if !is_component && orig_tag == "link" => {
                if let HirExpr::StringLit(s, _) = &attr.value {
                    parts.push(format!("href=\"{}\"", escape_svelte_static_attr(s)));
                } else {
                    parts.push(format!("href={{{}}}", emit_hir_expr(&attr.value, ctx)));
                }
            }
            "search" if !is_component && orig_tag == "link" => {
                // Search params typed at compile time; keep valid data attribute in DOM.
                parts.push(format!(
                    "data-vox-search={{JSON.stringify({})}}",
                    emit_hir_expr(&attr.value, ctx)
                ));
            }
            name if name.starts_with("on_")
                || (name.starts_with("on")
                    && name.len() > 2
                    && name.as_bytes()[2].is_ascii_uppercase()) =>
            {
                let svelte_ev = if is_component {
                    name.to_string()
                } else {
                    map_svelte_event_attr(name)
                };
                let val_ts = emit_handler_expr(&attr.value, handler_ctx);
                parts.push(format!("{svelte_ev}={{{val_ts}}}"));
            }
            name => {
                if let HirExpr::StringLit(s, _) = &attr.value {
                    parts.push(format!("{name}=\"{}\"", escape_svelte_static_attr(s)));
                } else {
                    parts.push(format!("{name}={{{}}}", emit_hir_expr(&attr.value, ctx)));
                }
            }
        }
    }

    if !class_fragments.is_empty() {
        let has_dynamic = class_fragments
            .iter()
            .any(|f| matches!(f, ClassFragment::Dynamic(_)));
        if has_dynamic {
            let tpl_body = class_fragments
                .iter()
                .map(|f| match f {
                    ClassFragment::Static(s) => escape_js_template_static(s),
                    ClassFragment::Dynamic(e) => format!("${{{e}}}"),
                })
                .collect::<Vec<_>>()
                .join(" ");
            parts.insert(0, format!("class={{`{tpl_body}`}}"));
        } else {
            let static_joined = class_fragments
                .iter()
                .filter_map(|f| match f {
                    ClassFragment::Static(s) => Some(s.as_str()),
                    ClassFragment::Dynamic(_) => None,
                })
                .collect::<Vec<_>>()
                .join(" ");
            parts.insert(
                0,
                format!("class=\"{}\"", escape_svelte_static_attr(&static_joined)),
            );
        }
    }

    if parts.is_empty() {
        String::new()
    } else {
        format!(" {}", parts.join(" "))
    }
}

fn map_svelte_event_attr(name: &str) -> String {
    match name {
        "on_click" | "onClick" => "onclick".to_string(),
        "on_change" | "onChange" => "onchange".to_string(),
        "on_input" | "onInput" => "oninput".to_string(),
        "on_submit" | "onSubmit" => "onsubmit".to_string(),
        "on_key_down" | "onKeyDown" => "onkeydown".to_string(),
        "on_key_up" | "onKeyUp" => "onkeyup".to_string(),
        "on_focus" | "onFocus" => "onfocus".to_string(),
        "on_blur" | "onBlur" => "onblur".to_string(),
        other => other.replace('_', "").to_ascii_lowercase(),
    }
}

fn svelte_map_type(ty: &vox_compiler::hir::HirType) -> String {
    let raw = map_hir_type_to_ts(ty);
    // `map_hir_type_to_ts` preserves lowercase `list<T>` for Vox `list[T]`; convert to valid TS `Array<T>`.
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw.as_str();
    while let Some(pos) = rest.find("list<") {
        let before = &rest[..pos];
        let at_word_boundary = before
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        out.push_str(before);
        if at_word_boundary {
            out.push_str("Array<");
        } else {
            out.push_str("list<");
        }
        rest = &rest[pos + "list<".len()..];
    }
    out.push_str(rest);
    out
}

fn escape_svelte_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            _ => out.push(ch),
        }
    }
    out
}

fn emit_handler_expr(expr: &HirExpr, handler_ctx: &EmitCtx<'_>) -> String {
    match expr {
        HirExpr::Lambda(params, _, body, _, _) => {
            let param_list = params
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            match body.as_ref() {
                HirExpr::Block(_, _) => format!(
                    "async ({param_list}) => {{\n{}  }}",
                    emit_block_stmts(body, handler_ctx, 2)
                ),
                other => format!(
                    "async ({param_list}) => ({})",
                    emit_hir_expr(other, handler_ctx)
                ),
            }
        }
        HirExpr::Block(_, _) => format!(
            "async () => {{\n{}  }}",
            emit_block_stmts(expr, handler_ctx, 2)
        ),
        other => format!("() => ({})", emit_hir_expr(other, handler_ctx)),
    }
}
