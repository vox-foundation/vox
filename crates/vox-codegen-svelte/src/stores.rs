//! Svelte 5 `.svelte.ts` universal reactive stores (`.vox.ui`) and `state_machine` emitters (`SVELTE-03`).

use std::collections::{BTreeSet, HashMap, HashSet};

use vox_compiler::hir::{
    HirExpr, HirModule, HirReactiveMember, HirReactiveModule, HirSmFrom, HirStateMachineDecl,
    HirStmt, HirType,
};

use crate::codegen_ts::hir_emit::{
    EmitCtx, emit_block_stmts, emit_hir_expr, emit_hir_stmt, map_hir_type_to_ts,
};

/// Emit `<Name>.svelte.ts` universal stores for `.vox.ui` modules and `state_machine` declarations.
#[must_use]
pub fn emit_svelte_stores(hir: &HirModule) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (idx, rm) in hir.reactive_modules.iter().enumerate() {
        let pascal = pascalize_name(rm.name.as_str(), idx);
        files.push((
            format!("{pascal}.svelte.ts"),
            emit_reactive_module_store(&pascal, rm, hir),
        ));
    }
    if !hir.state_machines.is_empty() {
        files.push((
            "state-machines.svelte.ts".to_string(),
            emit_state_machines_svelte_ts(&hir.state_machines),
        ));
    }
    files
}

fn pascalize_name(raw: &str, fallback_idx: usize) -> String {
    if raw.trim().is_empty() {
        return format!("ReactiveStore{fallback_idx}");
    }
    let mut out = String::new();
    let mut next_upper = true;
    for ch in raw.chars() {
        if ch == '_' || ch == '-' || ch == '.' {
            next_upper = true;
            continue;
        }
        if next_upper {
            out.extend(ch.to_uppercase());
            next_upper = false;
        } else {
            out.push(ch);
        }
    }
    if out.is_empty() {
        format!("ReactiveStore{fallback_idx}")
    } else {
        out
    }
}

fn collect_member_names(members: &[HirReactiveMember]) -> HashSet<String> {
    members
        .iter()
        .filter_map(|m| match m {
            HirReactiveMember::State(s) => Some(s.name.clone()),
            HirReactiveMember::Derived(d) => Some(d.name.clone()),
            _ => None,
        })
        .collect()
}

fn collect_store_idents(rm: &HirReactiveModule) -> HashSet<String> {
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
            HirExpr::FieldAccess(o, _, _) | HirExpr::Unary(_, o, _) => walk_expr(o, out),
            HirExpr::Binary(_, l, r, _) => {
                walk_expr(l, out);
                walk_expr(r, out);
            }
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
            HirExpr::Lambda(_, _, b, _, _) | HirExpr::Spawn(b, _) => walk_expr(b, out),
            HirExpr::If(c, t, eb, _) => {
                walk_expr(c, out);
                for s in t {
                    walk_stmt(s, out);
                }
                if let Some(els) = eb {
                    for s in els {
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
            HirStmt::Let { value, .. } | HirStmt::Expr { expr: value, .. } => walk_expr(value, out),
            HirStmt::Assign { target, value, .. } => {
                walk_expr(target, out);
                walk_expr(value, out);
            }
            HirStmt::Return { value: Some(v), .. } => walk_expr(v, out),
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
    for m in &rm.members {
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
    out
}

fn is_valid_ts_ident(s: &str) -> bool {
    let mut chs = s.chars();
    let Some(first) = chs.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn emit_reactive_module_store(pascal: &str, rm: &HirReactiveModule, hir: &HirModule) -> String {
    let member_names = collect_member_names(&rm.members);
    let empty_states = HashSet::new();
    let async_fn_names: HashSet<String> = hir.endpoint_fns.iter().map(|e| e.name.clone()).collect();
    let endpoint_params: HashMap<String, Vec<String>> = hir
        .endpoint_fns
        .iter()
        .map(|e| {
            (
                e.name.clone(),
                e.params.iter().map(|p| p.name.clone()).collect(),
            )
        })
        .collect();
    let mut ctx = EmitCtx::new(&empty_states);
    ctx.async_fn_names = &async_fn_names;
    ctx.endpoint_params = &endpoint_params;

    let used_idents = collect_store_idents(rm);
    let live_endpoints: HashMap<&str, usize> = hir
        .endpoint_fns
        .iter()
        .filter(|e| e.is_live)
        .map(|e| (e.name.as_str(), e.params.len()))
        .collect();
    let stream_channels: HashSet<&str> = rm
        .members
        .iter()
        .filter_map(|m| match m {
            HirReactiveMember::OnStream(os) => Some(os.channel.as_str()),
            _ => None,
        })
        .collect();

    let mut out = String::from(
        "// Generated by vox-codegen-svelte — universal Svelte 5 reactive store (.svelte.ts).\n\n",
    );

    let mut named_client_imports = BTreeSet::new();
    for e in &hir.endpoint_fns {
        if used_idents.contains(&e.name) {
            named_client_imports.insert(e.name.clone());
        }
        let sub_name = format!("subscribe_{}", e.name);
        if e.is_live
            && (stream_channels.contains(e.name.as_str()) || used_idents.contains(&sub_name))
        {
            named_client_imports.insert(sub_name);
        }
    }
    let needs_client_ns = !hir.endpoint_fns.is_empty()
        && stream_channels
            .iter()
            .any(|ch| !live_endpoints.contains_key(ch));
    if !named_client_imports.is_empty() {
        let joined = named_client_imports
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("import {{ {joined} }} from \"./vox-client\";\n"));
    }
    if needs_client_ns {
        out.push_str("import * as __voxClient from \"./vox-client\";\n");
    }
    if out.ends_with("\";\n") {
        out.push('\n');
    }

    out.push_str(&format!("export class {pascal}Store {{\n"));

    for member in &rm.members {
        match member {
            HirReactiveMember::State(s) => {
                let init = emit_hir_expr(&s.init, &ctx);
                let ty_ann =
                    s.ty.as_ref()
                        .map(|t| format!("<{}>", map_hir_type_to_ts(t)))
                        .unwrap_or_default();
                out.push_str(&format!("  {} = $state{ty_ann}({init});\n", s.name));
            }
            HirReactiveMember::Derived(d) => {
                let expr = emit_hir_expr(&d.expr, &ctx);
                let qualified = qualify_this_reads(&expr, &member_names);
                out.push_str(&format!("  {} = $derived({qualified});\n", d.name));
            }
            HirReactiveMember::Stmt(st) => {
                let rendered = emit_hir_stmt(st, &ctx, 1);
                for line in rendered.lines() {
                    out.push_str(&format!("  {line}\n"));
                }
            }
            HirReactiveMember::Effect(_)
            | HirReactiveMember::OnMount(_)
            | HirReactiveMember::OnCleanup(_)
            | HirReactiveMember::OnStream(_) => {}
        }
    }

    let has_effects = rm.members.iter().any(|m| {
        matches!(
            m,
            HirReactiveMember::Effect(_)
                | HirReactiveMember::OnMount(_)
                | HirReactiveMember::OnCleanup(_)
                | HirReactiveMember::OnStream(_)
        )
    });
    if has_effects {
        out.push_str("\n  connect(): () => void {\n");
        out.push_str("    return $effect.root(() => {\n");
        for member in &rm.members {
            match member {
                HirReactiveMember::OnMount(om) => {
                    let body = emit_block_stmts(&om.body, &ctx, 4);
                    let qualified = qualify_this_reads(&body, &member_names);
                    out.push_str(&format!("      $effect(() => {{\n{qualified}      }});\n"));
                }
                HirReactiveMember::Effect(ef) => {
                    let body = emit_block_stmts(&ef.body, &ctx, 4);
                    let qualified = qualify_this_reads(&body, &member_names);
                    out.push_str(&format!("      $effect(() => {{\n{qualified}      }});\n"));
                }
                HirReactiveMember::OnCleanup(oc) => {
                    let body = emit_block_stmts(&oc.body, &ctx, 4);
                    let qualified = qualify_this_reads(&body, &member_names);
                    out.push_str(&format!(
                        "      $effect(() => () => {{\n{qualified}      }});\n"
                    ));
                }
                HirReactiveMember::OnStream(os) => {
                    let mut scoped_members = member_names.clone();
                    scoped_members.remove(&os.binding);
                    let raw_body = emit_block_stmts(&os.body, &ctx, 5);
                    let qualified = qualify_this_reads(&raw_body, &scoped_members);
                    let binding = &os.binding;
                    if let Some(&param_count) = live_endpoints.get(os.channel.as_str())
                        && is_valid_ts_ident(&os.channel)
                    {
                        let sub_fn = format!("subscribe_{}", os.channel);
                        if param_count == 0 {
                            out.push_str(&format!(
                                "      $effect(() => {{\n        const unsub = {sub_fn}(({binding}) => {{\n{qualified}        }});\n        return () => {{\n          if (typeof unsub === \"function\") unsub();\n        }};\n      }});\n"
                            ));
                        } else {
                            out.push_str(&format!(
                                "      $effect(() => {{\n        const unsub = {sub_fn}({{}} as unknown as Parameters<typeof {sub_fn}>[0], ({binding}) => {{\n{qualified}        }});\n        return () => {{\n          if (typeof unsub === \"function\") unsub();\n        }};\n      }});\n"
                            ));
                        }
                    } else {
                        let sub_key = format!("subscribe_{}", os.channel);
                        let sse_path = format!("/api/stream/{}", os.channel);
                        out.push_str("      $effect(() => {\n");
                        out.push_str(&format!(
                            "        const onStreamEvent = ({binding}: unknown) => {{\n{qualified}        }};\n"
                        ));
                        if needs_client_ns {
                            out.push_str(&format!(
                                "        const subFn = (__voxClient as Record<string, unknown>)[{sub_key:?}];\n        if (typeof subFn === \"function\") {{\n          const unsub = (subFn as (cb: (payload: unknown) => void) => unknown)(onStreamEvent);\n          return () => {{\n            if (typeof unsub === \"function\") (unsub as () => void)();\n          }};\n        }}\n"
                            ));
                        }
                        out.push_str(&format!(
                            "        if (typeof EventSource !== \"undefined\") {{\n          const es = new EventSource({sse_path:?});\n          es.onmessage = (ev: MessageEvent) => {{\n            let parsed: unknown;\n            try {{\n              parsed = JSON.parse(String(ev.data));\n            }} catch {{\n              return;\n            }}\n            onStreamEvent(parsed);\n          }};\n          return () => {{\n            es.close();\n          }};\n        }}\n        return undefined;\n      }});\n"
                        ));
                    }
                }
                _ => {}
            }
        }
        out.push_str("    });\n  }\n");
    }

    let lower_inst = pascal
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if i == 0 {
                c.to_lowercase().to_string()
            } else {
                c.to_string()
            }
        })
        .collect::<String>();
    out.push_str(&format!(
        "}}\n\nexport const {lower_inst}Store = new {pascal}Store();\n"
    ));
    out
}

fn is_js_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn is_js_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn prev_non_ws_char(s: &str, byte_idx: usize) -> Option<char> {
    s[..byte_idx].chars().rev().find(|c| !c.is_whitespace())
}

fn prev_ident_word(s: &str, byte_idx: usize) -> Option<&str> {
    let trimmed = s[..byte_idx].trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let start = trimmed
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_js_ident_continue(c))
        .last()
        .map(|(idx, _)| idx)?;
    Some(&trimmed[start..])
}

fn next_non_ws_index_and_char(s: &str, byte_idx: usize) -> Option<(usize, char)> {
    s[byte_idx..]
        .char_indices()
        .find(|&(_, c)| !c.is_whitespace())
        .map(|(off, c)| (byte_idx + off, c))
}

/// Qualify bare reads/writes of store `State` and `Derived` members with `this.<name>`,
/// skipping string/template literal text (`"..."`, `'...'`, `` `...` ``), comments,
/// property accesses after `.` (`foo.count`, `this.count`), and object-literal keys /
/// typed declarations followed by `:`.
pub(crate) fn qualify_this_reads(expr: &str, member_names: &HashSet<String>) -> String {
    if member_names.is_empty() || expr.is_empty() {
        return expr.to_string();
    }
    qualify_js_segment(expr, member_names)
}

fn qualify_js_segment(src: &str, member_names: &HashSet<String>) -> String {
    let mut out = String::with_capacity(src.len() + 16);
    let len = src.len();
    let mut i = 0;

    while i < len {
        let rest = &src[i..];
        let Some(ch) = rest.chars().next() else {
            break;
        };

        // Line comment: `// ... \n`
        if rest.starts_with("//") {
            if let Some(nl) = rest.find('\n') {
                out.push_str(&rest[..=nl]);
                i += nl + 1;
            } else {
                out.push_str(rest);
                break;
            }
            continue;
        }

        // Block comment: `/* ... */`
        if let Some(after_open) = rest.strip_prefix("/*") {
            if let Some(end_rel) = after_open.find("*/") {
                let end = 2 + end_rel + 2;
                out.push_str(&rest[..end]);
                i += end;
            } else {
                out.push_str(rest);
                break;
            }
            continue;
        }

        // Double- or single-quoted string literal
        if ch == '"' || ch == '\'' {
            let quote = ch;
            out.push(quote);
            i += quote.len_utf8();
            while i < len {
                let Some(c) = src[i..].chars().next() else {
                    break;
                };
                out.push(c);
                i += c.len_utf8();
                if c == '\\' && i < len {
                    if let Some(escaped) = src[i..].chars().next() {
                        out.push(escaped);
                        i += escaped.len_utf8();
                    }
                } else if c == quote {
                    break;
                }
            }
            continue;
        }

        // Template literal `` `...` `` (raw template text skipped; `${...}` expressions qualified)
        if ch == '`' {
            out.push('`');
            i += 1;
            while i < len {
                let tpl_rest = &src[i..];
                let Some(c) = tpl_rest.chars().next() else {
                    break;
                };
                if c == '\\' {
                    out.push('\\');
                    i += 1;
                    if let Some(escaped) = src[i..].chars().next() {
                        out.push(escaped);
                        i += escaped.len_utf8();
                    }
                    continue;
                }
                if c == '`' {
                    out.push('`');
                    i += 1;
                    break;
                }
                if tpl_rest.starts_with("${") {
                    out.push_str("${");
                    i += 2;
                    let expr_start = i;
                    let expr_end = scan_balanced_template_expr(src, expr_start);
                    let qualified_inner =
                        qualify_js_segment(&src[expr_start..expr_end], member_names);
                    out.push_str(&qualified_inner);
                    i = expr_end;
                    if i < len && src.as_bytes()[i] == b'}' {
                        out.push('}');
                        i += 1;
                    }
                    continue;
                }
                out.push(c);
                i += c.len_utf8();
            }
            continue;
        }

        // Identifier token
        if is_js_ident_start(ch) {
            let start = i;
            i += ch.len_utf8();
            while i < len {
                let Some(c) = src[i..].chars().next() else {
                    break;
                };
                if is_js_ident_continue(c) {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            let ident = &src[start..i];
            if member_names.contains(ident) && should_qualify_ident(src, start, i) {
                out.push_str("this.");
            }
            out.push_str(ident);
            continue;
        }

        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn scan_balanced_template_expr(src: &str, start: usize) -> usize {
    let len = src.len();
    let mut i = start;
    let mut depth = 1usize;
    while i < len {
        let rest = &src[i..];
        let Some(c) = rest.chars().next() else {
            break;
        };
        if rest.starts_with("//") {
            if let Some(nl) = rest.find('\n') {
                i += nl + 1;
            } else {
                return len;
            }
            continue;
        }
        if let Some(after_open) = rest.strip_prefix("/*") {
            if let Some(end_rel) = after_open.find("*/") {
                i += 2 + end_rel + 2;
            } else {
                return len;
            }
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let quote = c;
            i += quote.len_utf8();
            while i < len {
                let Some(qc) = src[i..].chars().next() else {
                    break;
                };
                i += qc.len_utf8();
                if qc == '\\' && i < len {
                    if let Some(esc) = src[i..].chars().next() {
                        i += esc.len_utf8();
                    }
                } else if qc == quote {
                    break;
                }
            }
            continue;
        }
        if c == '{' {
            depth += 1;
            i += 1;
            continue;
        }
        if c == '}' {
            depth -= 1;
            if depth == 0 {
                return i;
            }
            i += 1;
            continue;
        }
        i += c.len_utf8();
    }
    len
}

fn should_qualify_ident(src: &str, start: usize, end: usize) -> bool {
    let prev = prev_non_ws_char(src, start);
    // Property access (`foo.count`, `this.count`, `foo?.count`)
    if prev == Some('.') {
        return false;
    }
    // Local variable / function declaration (`const count = ...`, `let count = ...`)
    if matches!(
        prev_ident_word(src, start),
        Some("let" | "const" | "var" | "function")
    ) {
        return false;
    }
    // Object-literal key (`{ count: 1 }`), param type (`(count: number)`), or label (`count: ...`),
    // while still qualifying ternary branches (`cond ? count : 0` where `prev` is `?`).
    if let Some((next_idx, next_ch)) = next_non_ws_index_and_char(src, end) {
        let followed_by_colon = if next_ch == ':' {
            !src[next_idx + 1..].starts_with(':')
        } else if next_ch == '?' {
            next_non_ws_index_and_char(src, next_idx + 1).is_some_and(|(_, c)| c == ':')
        } else {
            false
        };
        if followed_by_colon && matches!(prev, None | Some('{') | Some(',') | Some('(') | Some(';'))
        {
            return false;
        }
    }
    true
}

fn emit_state_machines_svelte_ts(machines: &[HirStateMachineDecl]) -> String {
    let mut out = String::from(
        "// Generated by vox-codegen-svelte — Svelte 5 universal reactive state machines.\n\n",
    );
    for sm in machines {
        let name = &sm.name;
        out.push_str(&format!("export type {name}State =\n"));
        for (i, st) in sm.states.iter().enumerate() {
            let semi = if i + 1 == sm.states.len() { ";" } else { "" };
            if st.fields.is_empty() {
                out.push_str(&format!("  | {{ readonly _tag: \"{}\" }}{semi}\n", st.name));
            } else {
                let flds: Vec<String> = st
                    .fields
                    .iter()
                    .map(|f| {
                        let ty =
                            f.ty.as_ref()
                                .map_or_else(|| "unknown".to_string(), hir_ty_ts);
                        format!("readonly {}: {ty}", f.name)
                    })
                    .collect();
                out.push_str(&format!(
                    "  | {{ readonly _tag: \"{}\"; {} }}{semi}\n",
                    st.name,
                    flds.join("; ")
                ));
            }
        }

        let mut seen_events = HashSet::new();
        let mut ev_variants = Vec::new();
        for tr in &sm.transitions {
            if !seen_events.insert(tr.event_name.clone()) {
                continue;
            }
            if tr.event_params.is_empty() {
                ev_variants.push(format!("  | {{ readonly type: \"{}\" }}", tr.event_name));
            } else {
                let p_strs: Vec<String> = tr
                    .event_params
                    .iter()
                    .map(|p| format!("readonly {p}: unknown"))
                    .collect();
                ev_variants.push(format!(
                    "  | {{ readonly type: \"{}\"; {} }}",
                    tr.event_name,
                    p_strs.join("; ")
                ));
            }
        }
        if ev_variants.is_empty() {
            out.push_str(&format!("export type {name}Event = never;\n\n"));
        } else {
            out.push_str(&format!(
                "export type {name}Event =\n{};\n\n",
                ev_variants.join("\n")
            ));
        }

        let initial_tag = sm
            .states
            .first()
            .map(|s| s.name.as_str())
            .unwrap_or("Initial");
        out.push_str(&format!(
            "export class {name}Machine {{\n  current = $state<{name}State>({{ _tag: \"{initial_tag}\" }} as {name}State);\n\n  constructor(initial?: {name}State) {{\n    if (initial) this.current = initial;\n  }}\n\n  send(event: {name}Event): void {{\n    switch (event.type) {{\n"
        ));

        let mut grouped: Vec<(&str, Vec<_>)> = Vec::new();
        for tr in &sm.transitions {
            if let Some((_, list)) = grouped.iter_mut().find(|(n, _)| *n == tr.event_name) {
                list.push(tr);
            } else {
                grouped.push((tr.event_name.as_str(), vec![tr]));
            }
        }
        for (ev, trs) in grouped {
            out.push_str(&format!("      case \"{ev}\": {{\n"));
            for tr in trs {
                let target_fields: String = sm
                    .states
                    .iter()
                    .find(|s| s.name == tr.to_state)
                    .map(|s| {
                        s.fields
                            .iter()
                            .filter(|f| tr.event_params.contains(&f.name))
                            .map(|f| format!(", {}: event.{}", f.name, f.name))
                            .collect::<String>()
                    })
                    .unwrap_or_default();
                let next_obj = format!(
                    "{{ _tag: \"{}\"{target_fields} }} as {name}State",
                    tr.to_state
                );
                match &tr.from {
                    HirSmFrom::Any => {
                        out.push_str(&format!(
                            "        this.current = {next_obj};\n        return;\n"
                        ));
                    }
                    HirSmFrom::Named(src) => {
                        out.push_str(&format!(
                            "        if (this.current._tag === \"{src}\") {{ this.current = {next_obj}; return; }}\n"
                        ));
                    }
                }
            }
            out.push_str("        return;\n      }\n");
        }
        out.push_str("    }\n  }\n}\n\n");
    }
    out
}

fn hir_ty_ts(t: &HirType) -> String {
    map_hir_type_to_ts(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualify_this_reads_tokenizes_ident_boundaries_and_skips_literals_and_keys() {
        let members: HashSet<String> = ["count", "is_ready"]
            .into_iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            qualify_this_reads("count * 2 + (is_ready ? count : 0)", &members),
            "this.count * 2 + (this.is_ready ? this.count : 0)"
        );
        assert_eq!(
            qualify_this_reads(
                "{ count: count + 1, other: foo.count, already: this.count }",
                &members
            ),
            "{ count: this.count + 1, other: foo.count, already: this.count }"
        );
        assert_eq!(
            qualify_this_reads(
                "\"count is_ready\" + 'count' + `raw count ${count}` + my_count + count_2",
                &members
            ),
            "\"count is_ready\" + 'count' + `raw count ${this.count}` + my_count + count_2"
        );
    }
}
