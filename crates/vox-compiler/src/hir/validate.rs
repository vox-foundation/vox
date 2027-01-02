//! HIR structural validation — invariants that should hold after lowering.
//!
//! Emits [`HirValidationError`] values; the CLI pipeline maps these to
//! [`crate::typeck::diagnostics::Diagnostic`] with category [`crate::typeck::diagnostics::DiagnosticCategory::HirInvariant`].

use crate::ast::span::Span;
use crate::hir::*;

/// A HIR validation diagnostic (span + message).
#[derive(Debug)]
pub struct HirValidationError {
    pub message: String,
    pub span: Span,
    pub correction_hint: Option<String>,
}

/// Structured repair card derived from a [`HirValidationError`] for self-healing loops.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HirRepairCard {
    pub invariant_code: &'static str,
    pub message: String,
    pub correction_hint: String,
}

impl HirValidationError {
    /// Convert this validation error into a machine-readable [`HirRepairCard`].
    #[must_use]
    pub fn to_repair_card(&self) -> HirRepairCard {
        let invariant_code = classify_invariant_code(&self.message);
        let correction_hint = self
            .correction_hint
            .clone()
            .filter(|h| !h.trim().is_empty())
            .unwrap_or_else(|| {
                "Inspect the flagged declaration and provide a valid non-empty identifier or field."
                    .to_string()
            });
        HirRepairCard {
            invariant_code,
            message: self.message.clone(),
            correction_hint,
        }
    }
}

fn classify_invariant_code(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains("duplicate") {
        "vox/hir/duplicate-name"
    } else if lower.contains("route_path") || lower.contains("route path") {
        "vox/hir/empty-route-path"
    } else if lower.contains("empty") {
        "vox/hir/empty-identifier"
    } else if lower.contains("parameter") {
        "vox/hir/invalid-params"
    } else if lower.contains("no states")
        || lower.contains("no columns")
        || lower.contains("iterations")
    {
        "vox/hir/invalid-shape"
    } else {
        "vox/hir/invariant-violation"
    }
}

/// Validate structural invariants of a [`HirModule`].
/// Returns a list of validation errors (empty = no structural violations reported here).
#[must_use]
#[inline(never)]
pub fn validate_module(module: &HirModule) -> Vec<HirValidationError> {
    let mut errors = Vec::new();

    for imp in &module.imports {
        if imp.module_path.is_empty()
            && imp.item.trim().is_empty()
            && imp.local_file_path.is_none()
            && imp.es_module_specifier.is_none()
        {
            errors.push(HirValidationError {
                message: "import declaration has no target module, item, or file path".into(),
                span: imp.span,
                correction_hint: Some(
                    "Specify a module path or file path, e.g. import std.http or import \"./util.vox\""
                        .into(),
                ),
            });
        }
        if let Some(es) = &imp.es_module_specifier
            && es.trim().is_empty()
        {
            errors.push(HirValidationError {
                message: "ES import module specifier is empty".into(),
                span: imp.span,
                correction_hint: Some(
                    "Provide a non-empty package or module specifier string in from \"...\"".into(),
                ),
            });
        }
        if let Some(local) = &imp.local_file_path
            && local.trim().is_empty()
        {
            errors.push(HirValidationError {
                message: "local file import path is empty".into(),
                span: imp.span,
                correction_hint: Some(
                    "Provide a non-empty relative path to a .vox file, e.g. import \"./helper.vox\""
                        .into(),
                ),
            });
        }
    }

    for pi in &module.py_imports {
        if pi.alias.trim().is_empty() {
            errors.push(HirValidationError {
                message: format!("python import alias is empty for module '{}'", pi.module),
                span: pi.span,
                correction_hint: Some(
                    "Provide a local alias binding, e.g. import py np from \"numpy\"".into(),
                ),
            });
        }
        if pi.module.trim().is_empty() {
            errors.push(HirValidationError {
                message: format!(
                    "python import module path is empty for alias '{}'",
                    pi.alias
                ),
                span: pi.span,
                correction_hint: Some(
                    "Specify a non-empty Python module path string after `from`".into(),
                ),
            });
        }
    }

    for f in &module.functions {
        let kind = f.durability.map(|d| d.label()).unwrap_or("function");
        validate_fn(f, kind, &mut errors);
        for sf in &f.actor_state_fields {
            if sf.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty actor state field name in '{}'", f.name),
                    span: sf.span,
                    correction_hint: Some(
                        "All actor state fields must have a non-empty identifier name".into(),
                    ),
                });
            }
        }
    }
    for f in &module.tests {
        validate_fn(f, "test", &mut errors);
    }
    for f in &module.examples {
        validate_fn(f, "example", &mut errors);
    }
    for fa in &module.foralls {
        if fa.iterations == 0 {
            errors.push(HirValidationError {
                message: format!(
                    "@forall '{}' iterations must be greater than zero",
                    fa.func.name
                ),
                span: fa.func.span,
                correction_hint: Some(
                    "Set @forall iterations to at least 1 so the property runs".into(),
                ),
            });
        }
        validate_fn(&fa.func, "forall", &mut errors);
    }

    for s in &module.endpoint_fns {
        let label = match s.kind {
            crate::hir::HirEndpointKind::Server => "server fn",
            crate::hir::HirEndpointKind::Query => "query fn",
            crate::hir::HirEndpointKind::Mutation => "mutation fn",
        };
        validate_name_and_params(&s.name, &s.params, s.span, label, &mut errors);
        if s.route_path.is_empty() {
            let (hint, kind_str) = match s.kind {
                crate::hir::HirEndpointKind::Server => (
                    "route_path is synthesized during lowering; this indicates an internal lowering bug",
                    "server fn",
                ),
                crate::hir::HirEndpointKind::Query => (
                    "route_path is synthesized during lowering; this indicates an internal lowering bug",
                    "query fn",
                ),
                crate::hir::HirEndpointKind::Mutation => (
                    "route_path is synthesized during lowering; this indicates an internal lowering bug",
                    "mutation fn",
                ),
            };
            errors.push(HirValidationError {
                message: format!("{kind_str} route_path is empty"),
                span: s.span,
                correction_hint: Some(hint.into()),
            });
        }
    }
    for m in &module.mcp_tools {
        validate_fn(&m.func, "mcp tool", &mut errors);
    }
    let mut seen_resource_uris = std::collections::HashSet::<&str>::new();
    for m in &module.mcp_resources {
        validate_fn(&m.func, "mcp resource", &mut errors);
        if m.uri.trim().is_empty() {
            errors.push(HirValidationError {
                message: "mcp resource URI must not be empty".into(),
                span: m.func.span,
                correction_hint: Some(
                    "@mcp.resource requires a URI, e.g. @mcp.resource(\"mcp://my-resource\")"
                        .into(),
                ),
            });
        }
        if !seen_resource_uris.insert(m.uri.as_str()) {
            errors.push(HirValidationError {
                message: format!("duplicate @mcp.resource URI: {}", m.uri),
                span: m.func.span,
                correction_hint: Some(format!(
                    "Use a unique URI for each @mcp.resource; '{}' is already declared elsewhere",
                    m.uri
                )),
            });
        }
        if !m.func.params.is_empty() {
            errors.push(HirValidationError {
                message: "mcp resource function must take no parameters (MCP resources/read supplies only `uri`)".into(),
                span: m.func.span,
                correction_hint: Some("Remove parameters from the @mcp.resource function; the URI is the only identifier".into()),
            });
        }
    }

    for c in &module.components {
        validate_name_and_params(
            &c.name,
            &c.params,
            c.span,
            "reactive component",
            &mut errors,
        );
        for member in &c.members {
            match member {
                HirReactiveMember::State(st) if st.name.trim().is_empty() => {
                    errors.push(HirValidationError {
                        message: format!("Empty state name in component '{}'", c.name),
                        span: st.span,
                        correction_hint: Some(
                            "Provide a non-empty identifier for the `state` declaration".into(),
                        ),
                    });
                }
                HirReactiveMember::Derived(dr) if dr.name.trim().is_empty() => {
                    errors.push(HirValidationError {
                        message: format!("Empty derived name in component '{}'", c.name),
                        span: dr.span,
                        correction_hint: Some(
                            "Provide a non-empty identifier for the `derived` declaration".into(),
                        ),
                    });
                }
                _ => {}
            }
        }
    }

    for table in &module.tables {
        if table.name.is_empty() {
            errors.push(HirValidationError {
                message: "Table name is empty".into(),
                span: table.span,
                correction_hint: Some(
                    "Define a name for the table, e.g. table User { ... }".into(),
                ),
            });
        }
        if let Some(pk) = &table.primary_key
            && pk.trim().is_empty()
        {
            errors.push(HirValidationError {
                message: format!("Empty primary_key field in table '{}'", table.name),
                span: table.span,
                correction_hint: Some(
                    "Specify a non-empty column name for `@table(pk: ...)`".into(),
                ),
            });
        }
        for field in &table.fields {
            if field.name.is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty field name in table '{}'", table.name),
                    span: field.span,
                    correction_hint: Some("All table fields must have a name".into()),
                });
            }
        }
    }

    for t in &module.types {
        if t.name.is_empty() {
            errors.push(HirValidationError {
                message: "Type name is empty".into(),
                span: t.span,
                correction_hint: Some("Define a name for the type, e.g. type MyType = ...".into()),
            });
        }
        for (fname, _) in &t.fields {
            if fname.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty struct field name in type '{}'", t.name),
                    span: t.span,
                    correction_hint: Some("All struct fields in a type must have a name".into()),
                });
            }
        }
        for v in &t.variants {
            if v.name.is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty variant name in type '{}'", t.name),
                    span: v.span,
                    correction_hint: Some("All variants in an ADT must have a name".into()),
                });
            }
            for (fname, _) in &v.fields {
                if fname.is_empty() {
                    errors.push(HirValidationError {
                        message: format!(
                            "Empty field name in variant '{}' of type '{}'",
                            v.name, t.name
                        ),
                        span: v.span,
                        correction_hint: Some("All variant fields must have a name".into()),
                    });
                }
            }
        }
    }

    for idx in &module.indexes {
        if idx.table_name.is_empty() {
            errors.push(HirValidationError {
                message: "index table_name is empty".into(),
                span: idx.span,
                correction_hint: Some(
                    "Specify the table for the index, e.g. index MyTable.idx_name on (field)"
                        .into(),
                ),
            });
        }
        if idx.index_name.is_empty() {
            errors.push(HirValidationError {
                message: format!("index name is empty (table '{}')", idx.table_name),
                span: idx.span,
                correction_hint: Some(
                    "Provide a name for the index, e.g. MyTable.my_index_name".into(),
                ),
            });
        }
        if idx.columns.is_empty() {
            errors.push(HirValidationError {
                message: format!(
                    "index '{}.{}' specifies no columns",
                    idx.table_name, idx.index_name
                ),
                span: idx.span,
                correction_hint: Some(
                    "List at least one column in `on (col1, ...)` for the index".into(),
                ),
            });
        }
    }

    for c in &module.collections {
        if c.name.is_empty() {
            errors.push(HirValidationError {
                message: "collection name is empty".into(),
                span: c.span,
                correction_hint: Some(
                    "Define a name for the collection, e.g. collection MyCollection { ... }".into(),
                ),
            });
        }
        for field in &c.fields {
            if field.name.is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty field name in collection '{}'", c.name),
                    span: field.span,
                    correction_hint: Some("All collection fields must have a name".into()),
                });
            }
        }
    }

    for v in &module.vector_indexes {
        if v.table_name.is_empty() {
            errors.push(HirValidationError {
                message: "vector index table_name is empty".into(),
                span: v.span,
                correction_hint: Some("Specify the table for the vector index".into()),
            });
        }
        if v.index_name.is_empty() {
            errors.push(HirValidationError {
                message: format!("vector index name is empty (table '{}')", v.table_name),
                span: v.span,
                correction_hint: Some("Provide a name for the vector index".into()),
            });
        }
        if v.column.is_empty() {
            errors.push(HirValidationError {
                message: format!("vector index column is empty ('{}')", v.index_name),
                span: v.span,
                correction_hint: Some("Specify the column to index for vector search".into()),
            });
        }
    }

    for s in &module.search_indexes {
        if s.table_name.is_empty() {
            errors.push(HirValidationError {
                message: "search index table_name is empty".into(),
                span: s.span,
                correction_hint: Some("Specify the table for the search index".into()),
            });
        }
        if s.index_name.is_empty() {
            errors.push(HirValidationError {
                message: format!("search index name is empty (table '{}')", s.table_name),
                span: s.span,
                correction_hint: Some("Provide a name for the search index".into()),
            });
        }
        if s.search_field.is_empty() {
            errors.push(HirValidationError {
                message: format!("search index field is empty ('{}')", s.index_name),
                span: s.span,
                correction_hint: Some("Specify the field to index for full-text search".into()),
            });
        }
    }

    for ri in &module.rust_imports {
        if ri.crate_name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "rust import crate name is empty".into(),
                span: ri.span,
                correction_hint: Some("Specify the crate name, e.g. import rust:tokio".into()),
            });
        }
        if ri.alias.trim().is_empty() {
            errors.push(HirValidationError {
                message: format!("rust import alias is empty for crate '{}'", ri.crate_name),
                span: ri.span,
                correction_hint: Some("Provide an alias for the rust import".into()),
            });
        }
        if ri.path.is_some() && ri.git.is_some() {
            errors.push(HirValidationError {
                message: format!(
                    "rust import '{}' has both path and git source configured",
                    ri.crate_name
                ),
                span: ri.span,
                correction_hint: Some(
                    "Use either 'path' or 'git', not both for a single import".into(),
                ),
            });
        }
    }

    let mut seen_agent_names = std::collections::HashSet::<&str>::new();
    for agent in &module.agents {
        if agent.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "agent name is empty".into(),
                span: agent.span,
                correction_hint: Some(
                    "Provide a non-empty identifier name for the agent, e.g. agent Worker { ... }"
                        .into(),
                ),
            });
        } else if !seen_agent_names.insert(agent.name.as_str()) {
            errors.push(HirValidationError {
                message: format!("duplicate agent name '{}'", agent.name),
                span: agent.span,
                correction_hint: Some(format!(
                    "Rename agent '{}' so every agent declaration in the module has a unique name",
                    agent.name
                )),
            });
        }
        for sf in &agent.state_fields {
            if sf.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty state field name in agent '{}'", agent.name),
                    span: sf.span,
                    correction_hint: Some(
                        "All agent state fields must have a non-empty name".into(),
                    ),
                });
            }
        }
        for handler in &agent.handlers {
            if handler.event_name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty handler event name in agent '{}'", agent.name),
                    span: handler.span,
                    correction_hint: Some(
                        "Specify an event name for `on <event>(...)` inside the agent".into(),
                    ),
                });
            }
            for p in &handler.params {
                if p.name.trim().is_empty() {
                    errors.push(HirValidationError {
                        message: format!(
                            "Empty parameter name in agent '{}' handler '{}'",
                            agent.name, handler.event_name
                        ),
                        span: p.span,
                        correction_hint: Some(
                            "All agent handler parameters must have a valid identifier name".into(),
                        ),
                    });
                }
            }
        }
        for mig in &agent.migrations {
            if mig.from_version.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty migration from_version in agent '{}'", agent.name),
                    span: mig.span,
                    correction_hint: Some(
                        "Specify a non-empty source version string for the agent migration rule"
                            .into(),
                    ),
                });
            }
        }
    }

    for env in &module.environments {
        if env.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "environment name is empty".into(),
                span: env.span,
                correction_hint: Some(
                    "Provide a name for the environment block, e.g. environment prod { ... }"
                        .into(),
                ),
            });
        }
    }

    for form in &module.forms {
        if form.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "form name is empty".into(),
                span: form.span,
                correction_hint: Some("Provide a non-empty name for the @form declaration".into()),
            });
        }
        for field in &form.fields {
            if field.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty field name in form '{}'", form.name),
                    span: field.span,
                    correction_hint: Some("All @form fields must have a non-empty name".into()),
                });
            }
        }
    }

    for u in &module.url_decls {
        if u.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "url declaration name is empty".into(),
                span: u.span,
                correction_hint: Some(
                    "Provide a name for the `url` declaration, e.g. url AppPath { ... }".into(),
                ),
            });
        }
        for v in &u.variants {
            if v.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty variant name in url '{}'", u.name),
                    span: v.span,
                    correction_hint: Some("All `url` variants must have a non-empty name".into()),
                });
            }
            for arg in &v.args {
                if arg.name.trim().is_empty() {
                    errors.push(HirValidationError {
                        message: format!(
                            "Empty argument name in url '{}' variant '{}'",
                            u.name, v.name
                        ),
                        span: arg.span,
                        correction_hint: Some(
                            "All `url` variant arguments must have a name".into(),
                        ),
                    });
                }
            }
        }
    }

    for c in &module.consts {
        if c.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "const binding name is empty".into(),
                span: c.span,
                correction_hint: Some(
                    "Provide a non-empty identifier for the `const` declaration".into(),
                ),
            });
        }
    }

    for cfg in &module.configs {
        if cfg.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "config block name is empty".into(),
                span: cfg.span,
                correction_hint: Some("Provide a non-empty name for `@config Name`".into()),
            });
        }
        for field in &cfg.fields {
            if field.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty field name in config '{}'", cfg.name),
                    span: field.span,
                    correction_hint: Some("All @config fields must have a non-empty name".into()),
                });
            }
        }
    }

    for th in &module.themes {
        if th.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "theme name is empty".into(),
                span: th.span,
                correction_hint: Some("Provide a non-empty name for `@theme Name`".into()),
            });
        }
    }

    for msg in &module.messages {
        if msg.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "message declaration name is empty".into(),
                span: msg.span,
                correction_hint: Some("Provide a name for the `message` declaration".into()),
            });
        }
        for (fname, _) in &msg.fields {
            if fname.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty field name in message '{}'", msg.name),
                    span: msg.span,
                    correction_hint: Some("All message fields must have a non-empty name".into()),
                });
            }
        }
    }

    for sk in &module.skills {
        if sk.fn_name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "skill function name is empty".into(),
                span: sk.span,
                correction_hint: Some("Provide a function name for `@skill fn ...`".into()),
            });
        }
    }

    for ad in &module.agent_defs {
        if ad.fn_name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "agent_def function name is empty".into(),
                span: ad.span,
                correction_hint: Some("Provide a function name for `@agent_def fn ...`".into()),
            });
        }
    }

    for frag in &module.fragments {
        validate_name_and_params(&frag.name, &frag.params, frag.span, "fragment", &mut errors);
    }

    for sm in &module.state_machines {
        if sm.name.trim().is_empty() {
            errors.push(HirValidationError {
                message: "state_machine name is empty".into(),
                span: sm.span,
                correction_hint: Some("Provide a name for `state_machine Name { ... }`".into()),
            });
        }
        if !sm.is_partial && sm.states.is_empty() {
            errors.push(HirValidationError {
                message: format!("state_machine '{}' declares no states", sm.name),
                span: sm.span,
                correction_hint: Some(
                    "Declare at least one `state` inside the state_machine".into(),
                ),
            });
        }
        let mut seen_states = std::collections::HashSet::<&str>::new();
        for st in &sm.states {
            if st.name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty state name in state_machine '{}'", sm.name),
                    span: st.span,
                    correction_hint: Some("Provide a non-empty identifier for each state".into()),
                });
            } else if !seen_states.insert(st.name.as_str()) {
                errors.push(HirValidationError {
                    message: format!(
                        "duplicate state '{}' in state_machine '{}'",
                        st.name, sm.name
                    ),
                    span: st.span,
                    correction_hint: Some(format!(
                        "Remove or rename the duplicate state '{}' in state_machine '{}'",
                        st.name, sm.name
                    )),
                });
            }
            for fld in &st.fields {
                if fld.name.trim().is_empty() {
                    errors.push(HirValidationError {
                        message: format!(
                            "Empty field name in state '{}' of state_machine '{}'",
                            st.name, sm.name
                        ),
                        span: fld.span,
                        correction_hint: Some(
                            "All state payload fields must have a non-empty name".into(),
                        ),
                    });
                }
            }
        }
        for tr in &sm.transitions {
            if tr.event_name.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!("Empty transition event name in state_machine '{}'", sm.name),
                    span: tr.span,
                    correction_hint: Some(
                        "Specify an event name in `on Event from State -> Target`".into(),
                    ),
                });
            }
            if let HirSmFrom::Named(from_state) = &tr.from
                && from_state.trim().is_empty()
            {
                errors.push(HirValidationError {
                    message: format!(
                        "Empty transition source state in state_machine '{}'",
                        sm.name
                    ),
                    span: tr.span,
                    correction_hint: Some(
                        "Specify a source state name or `_` after `from` in the transition rule"
                            .into(),
                    ),
                });
            }
            if tr.to_state.trim().is_empty() {
                errors.push(HirValidationError {
                    message: format!(
                        "Empty transition target state in state_machine '{}'",
                        sm.name
                    ),
                    span: tr.span,
                    correction_hint: Some(
                        "Specify a target state after `->` in the transition rule".into(),
                    ),
                });
            } else if !sm.is_partial
                && !sm.states.is_empty()
                && !seen_states.contains(tr.to_state.as_str())
            {
                errors.push(HirValidationError {
                    message: format!(
                        "transition target state '{}' is not declared in state_machine '{}'",
                        tr.to_state, sm.name
                    ),
                    span: tr.span,
                    correction_hint: Some(format!(
                        "Declare `state {}` or target an existing state in state_machine '{}'",
                        tr.to_state, sm.name
                    )),
                });
            }
        }
    }

    for cr in &module.client_routes {
        for entry in &cr.entries {
            validate_route_entry(entry, &mut errors);
        }
    }

    if let Some(bb) = &module.back_button
        && bb.on_press.trim().is_empty()
    {
        errors.push(HirValidationError {
            message: "@back_button on_press handler name is empty".into(),
            span: bb.span,
            correction_hint: Some(
                "Specify a valid handler function name for `@back_button`".into(),
            ),
        });
    }
    if let Some(dl) = &module.deep_link {
        if dl.scheme.trim().is_empty() {
            errors.push(HirValidationError {
                message: "@deep_link URL scheme is empty".into(),
                span: dl.span,
                correction_hint: Some("Provide a non-empty URL scheme for `@deep_link`".into()),
            });
        }
        if dl.on_link.trim().is_empty() {
            errors.push(HirValidationError {
                message: "@deep_link on_link handler name is empty".into(),
                span: dl.span,
                correction_hint: Some(
                    "Specify a non-empty handler function name for `@deep_link`".into(),
                ),
            });
        }
    }

    errors.extend(crate::hir::llm_dispatch::validate_llm_dispatch(module));
    errors
}

fn validate_route_entry(
    entry: &crate::ast::decl::RouteEntry,
    errors: &mut Vec<HirValidationError>,
) {
    if entry.path.trim().is_empty() {
        errors.push(HirValidationError {
            message: "client route entry path is empty".into(),
            span: entry.span,
            correction_hint: Some(
                "Provide a non-empty URL path string, e.g. \"/\" or \"/users/:id\"".into(),
            ),
        });
    }
    if entry.component_name.trim().is_empty() && entry.redirect.is_none() {
        errors.push(HirValidationError {
            message: format!(
                "client route '{}' is missing a target component or redirect",
                entry.path
            ),
            span: entry.span,
            correction_hint: Some(
                "Specify a component name (`\"/path\" to MyComponent`) or a redirect target".into(),
            ),
        });
    }
    for child in &entry.children {
        validate_route_entry(child, errors);
    }
}

fn validate_fn(f: &HirFn, kind: &str, errors: &mut Vec<HirValidationError>) {
    validate_name_and_params(&f.name, &f.params, f.span, kind, errors);
    if let Some(iv) = &f.schedule_interval
        && iv.trim().is_empty()
    {
        errors.push(HirValidationError {
            message: format!(
                "{kind} `{}`: @scheduled interval must be a non-empty string",
                f.name
            ),
            span: f.span,
            correction_hint: Some(r#"use @scheduled("1h") or a cron-like string"#.into()),
        });
    }
}

fn validate_name_and_params(
    name: &str,
    params: &[HirParam],
    span: Span,
    kind: &str,
    errors: &mut Vec<HirValidationError>,
) {
    if name.is_empty() {
        errors.push(HirValidationError {
            message: format!("{kind} name is empty"),
            span,
            correction_hint: Some(format!("Provide a name for this {kind}")),
        });
    }
    for p in params {
        if p.name.is_empty() {
            errors.push(HirValidationError {
                message: format!("Empty parameter name in {kind} '{name}'"),
                span: p.span,
                correction_hint: Some("All parameters must have a valid identifier name".into()),
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Adversarial tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod semcov_wave12_tests {
    use super::*;
    use crate::hir::HirModule;
    use crate::hir::nodes::form::{HirForm, HirFormField};
    use crate::hir::{
        DefId, HirMcpResource, HirParam, HirRustImport, HirTable, HirTableField, HirType,
        HirVectorIndex,
    };

    // -----------------------------------------------------------------------
    // Helper: zero span
    // -----------------------------------------------------------------------

    fn zspan() -> Span {
        Span { start: 0, end: 0 }
    }

    // -----------------------------------------------------------------------
    // Helper: minimal valid HirFn (named, no params)
    // -----------------------------------------------------------------------

    fn named_fn(name: &str) -> crate::hir::HirFn {
        crate::hir::HirFn {
            id: DefId(0),
            name: name.to_string(),
            generics: vec![],
            params: vec![],
            return_type: None,
            body: vec![],
            is_async: false,
            is_pub: false,
            is_mobile_native: false,
            is_pure: false,
            is_reactive: false,
            is_versioned: false,
            capabilities: vec![],
            is_remote: false,
            is_llm: false,
            is_traced: false,
            llm_model: None,
            ai_structured_output: None,
            ai_fixture: None,
            embed: None,
            is_deprecated: false,
            deprecated_reason: None,
            schedule_interval: None,
            durability: None,
            actor_state_fields: vec![],
            postconditions: vec![],
            ts_extern_module: None,
            generated_hash: None,
            span: zspan(),
            inference_model: None,
            training_step: false,
            distributed_train: None,
            placement_override: None,
        }
    }

    // -----------------------------------------------------------------------
    // Error-path: empty-named function triggers fn-name diagnostic
    // -----------------------------------------------------------------------

    #[test]
    fn empty_fn_name_produces_error() {
        // Catches: validate_name_and_params skipping the name check when the
        // kind string is "function", causing anonymous functions to slip through.
        let mut m = HirModule::default();
        m.functions.push(named_fn(""));
        let errs = validate_module(&m);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("function name is empty")),
            "expected 'function name is empty' diagnostic, got: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Error-path: empty param name in a named function
    // -----------------------------------------------------------------------

    #[test]
    fn empty_param_name_in_named_fn_produces_error() {
        // Catches: the param loop in validate_name_and_params only firing when
        // the fn name is also empty (incorrect && vs || condition).
        let mut f = named_fn("my_fn");
        f.params.push(HirParam {
            id: DefId(1),
            name: "".to_string(),
            type_ann: None,
            default: None,
            span: zspan(),
        });
        let mut m = HirModule::default();
        m.functions.push(f);
        let errs = validate_module(&m);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("Empty parameter name")),
            "expected 'Empty parameter name' diagnostic, got: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Error-path: mcp resource with params must be rejected
    // -----------------------------------------------------------------------

    #[test]
    fn mcp_resource_with_params_is_rejected() {
        // Catches: the !m.func.params.is_empty() guard in validate_module being
        // accidentally inverted (params forbidden but no error emitted).
        let mut f = named_fn("get_resource");
        f.params.push(HirParam {
            id: DefId(2),
            name: "extra".to_string(),
            type_ann: None,
            default: None,
            span: zspan(),
        });
        let mut m = HirModule::default();
        m.mcp_resources.push(HirMcpResource {
            uri: "mcp://my-resource".to_string(),
            description: "test".to_string(),
            func: f,
        });
        let errs = validate_module(&m);
        assert!(
            errs.iter().any(|e| e
                .message
                .contains("mcp resource function must take no parameters")),
            "mcp resource with params should error, got: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Error-path: duplicate mcp resource URIs must both be reported
    // -----------------------------------------------------------------------

    #[test]
    fn duplicate_mcp_resource_uri_produces_error() {
        // Catches: seen_resource_uris dedup check only inserting without ever
        // checking the return value, so duplicates pass silently.
        let mut m = HirModule::default();
        for i in 0..2 {
            m.mcp_resources.push(HirMcpResource {
                uri: "mcp://same-uri".to_string(),
                description: format!("resource {i}"),
                func: named_fn(&format!("handler_{i}")),
            });
        }
        let errs = validate_module(&m);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("duplicate @mcp.resource URI")),
            "expected duplicate URI diagnostic, got: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Invariant: validate_module is idempotent (pure, no mutation)
    // -----------------------------------------------------------------------

    #[test]
    fn validate_module_is_idempotent() {
        // Catches: validate_module accumulating state across calls (e.g. mutating
        // the module or a thread-local, so error counts differ on re-runs).
        let mut m = HirModule::default();
        m.functions.push(named_fn("")); // triggers a function-name error
        m.tables.push(HirTable {
            id: DefId(0),
            name: "".to_string(),
            fields: vec![],
            primary_key: None,
            is_extern: false,
            source: None,
            is_pub: false,
            is_deprecated: false,
            span: zspan(),
        });
        let first = validate_module(&m).len();
        let second = validate_module(&m).len();
        assert_eq!(
            first, second,
            "validate_module must be pure: first={first}, second={second}"
        );
    }

    // -----------------------------------------------------------------------
    // State: rust import with both path and git simultaneously is rejected
    // -----------------------------------------------------------------------

    #[test]
    fn rust_import_with_path_and_git_produces_error() {
        // Catches: the path+git mutual-exclusion check being guarded by an `&&`
        // that also requires crate_name to be empty, making the check unreachable
        // for well-named imports.
        let mut m = HirModule::default();
        m.rust_imports.push(HirRustImport {
            crate_name: "tokio".to_string(),
            alias: "tokio".to_string(),
            version: None,
            path: Some("../tokio".to_string()),
            git: Some("https://github.com/tokio-rs/tokio".to_string()),
            rev: None,
            span: zspan(),
        });
        let errs = validate_module(&m);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("both path and git source configured")),
            "expected path+git conflict diagnostic, got: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Boundary: empty table field name inside a named table
    // -----------------------------------------------------------------------

    fn dummy_hir_type() -> HirType {
        HirType::Named("String".to_string())
    }

    #[test]
    fn empty_table_field_name_in_named_table() {
        // Catches: the field-name loop iterating over the wrong slice or
        // short-circuiting after the first error so subsequent empty fields
        // are silently ignored.
        let mut m = HirModule::default();
        m.tables.push(HirTable {
            id: DefId(0),
            name: "Users".to_string(),
            fields: vec![
                HirTableField {
                    name: "id".to_string(),
                    type_ann: dummy_hir_type(),
                    span: zspan(),
                },
                HirTableField {
                    name: "".to_string(),
                    type_ann: dummy_hir_type(),
                    span: zspan(),
                },
                HirTableField {
                    name: "".to_string(),
                    type_ann: dummy_hir_type(),
                    span: zspan(),
                },
            ],
            primary_key: None,
            is_extern: false,
            source: None,
            is_pub: false,
            is_deprecated: false,
            span: zspan(),
        });
        let errs = validate_module(&m);
        let field_errs = errs
            .iter()
            .filter(|e| e.message.contains("Empty field name in table"))
            .count();
        assert_eq!(
            field_errs, 2,
            "expected 2 empty-field-name diagnostics, got {field_errs}: {errs:?}"
        );
    }

    // -----------------------------------------------------------------------
    // Boundary: vector index with all three required fields empty
    // -----------------------------------------------------------------------

    #[test]
    fn vector_index_all_fields_empty_produces_three_errors() {
        // Catches: the three-check sequence for vector indexes short-circuiting
        // after the first error so callers never see a complete error list.
        let mut m = HirModule::default();
        m.vector_indexes.push(HirVectorIndex {
            table_name: "".to_string(),
            index_name: "".to_string(),
            column: "".to_string(),
            dimensions: 0,
            filter_fields: vec![],
            span: zspan(),
        });
        let errs = validate_module(&m);
        let vi_errs = errs
            .iter()
            .filter(|e| {
                e.message.contains("vector index table_name is empty")
                    || e.message.contains("vector index name is empty")
                    || e.message.contains("vector index column is empty")
            })
            .count();
        assert_eq!(
            vi_errs, 3,
            "all three vector-index fields empty should produce 3 diagnostics, got {vi_errs}: {errs:?}"
        );
    }

    #[test]
    fn triage02_triggers_at_least_31_distinct_validation_errors_with_hints_and_repair_cards() {
        let mut m = HirModule::default();

        // 1-3: imports (no target, empty es specifier, empty local path)
        m.imports.push(HirImport {
            module_path: vec![],
            item: String::new(),
            es_module_specifier: None,
            es_import_kind: None,
            local_file_path: None,
            local_file_alias: None,
            span: zspan(),
        });
        m.imports.push(HirImport {
            module_path: vec![],
            item: "x".into(),
            es_module_specifier: Some("   ".into()),
            es_import_kind: Some(EsImportKind::Default),
            local_file_path: None,
            local_file_alias: None,
            span: zspan(),
        });
        m.imports.push(HirImport {
            module_path: vec![],
            item: String::new(),
            es_module_specifier: None,
            es_import_kind: None,
            local_file_path: Some(" ".into()),
            local_file_alias: None,
            span: zspan(),
        });

        // 4-5: py_imports (empty alias, empty module)
        m.py_imports.push(HirPyImport {
            alias: "".into(),
            module: "".into(),
            span: zspan(),
        });

        // 6-8: functions (empty name, empty schedule interval, empty actor state field)
        let mut bad_fn = named_fn("");
        bad_fn.schedule_interval = Some("  ".into());
        bad_fn.actor_state_fields.push(HirTableField {
            name: "".into(),
            type_ann: dummy_hir_type(),
            span: zspan(),
        });
        m.functions.push(bad_fn);

        // 9-10: examples + foralls
        m.examples.push(named_fn(""));
        m.foralls.push(HirForall {
            label: "prop".into(),
            iterations: 0,
            func: named_fn(""),
        });

        // 11-12: endpoint_fns (empty name + empty route_path)
        m.endpoint_fns.push(HirEndpointFn {
            kind: HirEndpointKind::Query,
            id: DefId(10),
            name: "".into(),
            params: vec![],
            return_type: None,
            body: vec![],
            route_path: "".into(),
            is_pure: false,
            effects: vec![],
            webhook: None,
            cors: None,
            rate_limit: None,
            pii: None,
            layer: None,
            auth: None,
            invalidates: vec![],
            optimistic_fn: None,
            is_live: false,
            cache_policy: None,
            span: zspan(),
        });

        // 13-14: components (empty state + empty derived)
        m.components.push(HirReactiveComponent {
            id: DefId(11),
            name: "BadComp".into(),
            params: vec![],
            members: vec![
                HirReactiveMember::State(HirState {
                    id: DefId(12),
                    name: "".into(),
                    ty: None,
                    init: HirExpr::IntLit(0, zspan()),
                    span: zspan(),
                }),
                HirReactiveMember::Derived(HirDerived {
                    id: DefId(13),
                    name: "".into(),
                    ty: None,
                    expr: HirExpr::IntLit(1, zspan()),
                    span: zspan(),
                }),
            ],
            view: None,
            styles: vec![],
            layer: None,
            extern_module: None,
            vuv_audited: false,
            intrinsic_min_w: None,
            intrinsic_min_h: None,
            span: zspan(),
        });

        // 15-16: tables (empty primary_key) + types (empty struct field)
        m.tables.push(HirTable {
            id: DefId(14),
            name: "T".into(),
            fields: vec![],
            primary_key: Some(" ".into()),
            is_extern: false,
            source: None,
            is_pub: false,
            is_deprecated: false,
            span: zspan(),
        });
        m.types.push(HirTypeDef {
            id: DefId(15),
            name: "S".into(),
            variants: vec![],
            fields: vec![("".into(), dummy_hir_type())],
            is_pub: false,
            span: zspan(),
        });

        // 17: index empty columns
        m.indexes.push(HirIndex {
            table_name: "T".into(),
            index_name: "idx".into(),
            columns: vec![],
            span: zspan(),
        });

        // 18-23: agents (empty name, duplicate name, empty state field, empty handler event, empty handler param, empty migration from_version)
        m.agents.push(HirAgent {
            id: DefId(16),
            name: "".into(),
            version: None,
            state_fields: vec![HirTableField {
                name: "".into(),
                type_ann: dummy_hir_type(),
                span: zspan(),
            }],
            handlers: vec![HirAgentHandler {
                event_name: "".into(),
                params: vec![HirParam {
                    id: DefId(17),
                    name: "".into(),
                    type_ann: None,
                    default: None,
                    span: zspan(),
                }],
                return_type: None,
                body: vec![],
                is_traced: false,
                span: zspan(),
            }],
            migrations: vec![HirMigrationRule {
                from_version: "".into(),
                body: vec![],
                span: zspan(),
            }],
            is_deprecated: false,
            span: zspan(),
        });
        for _ in 0..2 {
            m.agents.push(HirAgent {
                id: DefId(18),
                name: "DupAgent".into(),
                version: None,
                state_fields: vec![],
                handlers: vec![],
                migrations: vec![],
                is_deprecated: false,
                span: zspan(),
            });
        }

        // 24: environments
        m.environments.push(HirEnvironment {
            name: "".into(),
            base_image: None,
            packages: vec![],
            env_vars: vec![],
            exposed_ports: vec![],
            volumes: vec![],
            workdir: None,
            cmd: vec![],
            copy_instructions: vec![],
            run_commands: vec![],
            is_deprecated: false,
            span: zspan(),
        });

        // 25-26: forms
        m.forms.push(HirForm {
            name: "".into(),
            fields: vec![HirFormField {
                name: "".into(),
                ty: dummy_hir_type(),
                label: None,
                required: false,
                hidden: false,
                default: None,
                constraints: vec![],
                span: zspan(),
            }],
            on_submit: None,
            success_redirect: None,
            error_message: None,
            span: zspan(),
        });

        // 27-29: url_decls
        m.url_decls.push(HirUrlDecl {
            id: DefId(19),
            name: "".into(),
            variants: vec![HirUrlVariant {
                name: "".into(),
                args: vec![HirUrlArg {
                    name: "".into(),
                    optional: false,
                    ty: dummy_hir_type(),
                    span: zspan(),
                }],
                span: zspan(),
            }],
            is_pub: false,
            span: zspan(),
        });

        // 30: consts
        m.consts.push(HirConst {
            name: "".into(),
            value: HirExpr::IntLit(1, zspan()),
            type_ann: None,
            is_pub: false,
            is_deprecated: false,
            is_build_const: false,
            span: zspan(),
        });

        // 31-32: configs
        m.configs.push(HirConfig {
            name: "".into(),
            fields: vec![HirTableField {
                name: "".into(),
                type_ann: dummy_hir_type(),
                span: zspan(),
            }],
            is_deprecated: false,
            span: zspan(),
        });

        // 33: themes
        m.themes.push(HirTheme {
            name: "".into(),
            light: vec![],
            dark: vec![],
            span: zspan(),
        });

        // 34-35: messages
        m.messages.push(HirMessage {
            name: "".into(),
            fields: vec![("".into(), dummy_hir_type())],
            is_deprecated: false,
            span: zspan(),
        });

        // 36-38: skills, agent_defs, fragments
        m.skills.push(HirSkill {
            fn_name: "".into(),
            span: zspan(),
        });
        m.agent_defs.push(HirAgentDef {
            fn_name: "".into(),
            span: zspan(),
        });
        m.fragments.push(HirFragmentDecl {
            name: "".into(),
            params: vec![],
            body: HirExpr::IntLit(0, zspan()),
            span: zspan(),
        });

        // 39-45: state_machines (empty name, empty states; and second SM with empty/dup states + empty transitions)
        m.state_machines.push(HirStateMachineDecl {
            id: DefId(20),
            name: "".into(),
            states: vec![],
            transitions: vec![],
            is_partial: false,
            is_pub: false,
            span: zspan(),
        });
        m.state_machines.push(HirStateMachineDecl {
            id: DefId(21),
            name: "WorkflowSm".into(),
            states: vec![
                HirSmState {
                    name: "".into(),
                    fields: vec![HirSmField {
                        name: "".into(),
                        ty: None,
                        span: zspan(),
                    }],
                    is_terminal: false,
                    span: zspan(),
                },
                HirSmState {
                    name: "Idle".into(),
                    fields: vec![],
                    is_terminal: false,
                    span: zspan(),
                },
                HirSmState {
                    name: "Idle".into(),
                    fields: vec![],
                    is_terminal: false,
                    span: zspan(),
                },
            ],
            transitions: vec![HirSmTransition {
                event_name: "".into(),
                event_params: vec![],
                from: HirSmFrom::Any,
                to_state: "".into(),
                span: zspan(),
            }],
            is_partial: false,
            is_pub: false,
            span: zspan(),
        });

        // 46-47: client_routes
        m.client_routes.push(crate::ast::decl::RoutesDecl {
            entries: vec![crate::ast::decl::RouteEntry {
                path: "".into(),
                component_name: "".into(),
                children: vec![],
                redirect: None,
                is_wildcard: false,
                loader_name: None,
                pending_component_name: None,
                error_component_name: None,
                search_params: vec![],
                span: zspan(),
            }],
            not_found_component: None,
            error_component: None,
            span: zspan(),
        });

        // 48-50: back_button + deep_link
        m.back_button = Some(HirBackButton {
            on_press: "".into(),
            fallback: None,
            span: zspan(),
        });
        m.deep_link = Some(HirDeepLink {
            scheme: "".into(),
            universal_link: None,
            on_link: "".into(),
            span: zspan(),
        });

        let errs = validate_module(&m);
        let distinct_messages: std::collections::HashSet<&str> =
            errs.iter().map(|e| e.message.as_str()).collect();
        assert!(
            distinct_messages.len() >= 31,
            "expected >= 31 distinct validation errors across HirModule, got {}: {errs:?}",
            distinct_messages.len()
        );
        for err in &errs {
            let hint = err
                .correction_hint
                .as_deref()
                .expect("every HirValidationError must have correction_hint");
            assert!(
                !hint.trim().is_empty(),
                "correction_hint must be non-empty for: {}",
                err.message
            );
            let card = err.to_repair_card();
            assert!(!card.invariant_code.is_empty());
            assert_eq!(card.message, err.message);
            assert_eq!(card.correction_hint, hint);
        }
    }

    #[test]
    fn partial_state_machine_skips_empty_states_and_undeclared_target_checks() {
        let mut m = HirModule::default();
        m.state_machines.push(HirStateMachineDecl {
            id: DefId(100),
            name: "PartialEmpty".into(),
            states: vec![],
            transitions: vec![],
            is_partial: true,
            is_pub: false,
            span: zspan(),
        });
        m.state_machines.push(HirStateMachineDecl {
            id: DefId(101),
            name: "PartialWithGhost".into(),
            states: vec![HirSmState {
                name: "Start".into(),
                fields: vec![],
                is_terminal: false,
                span: zspan(),
            }],
            transitions: vec![HirSmTransition {
                event_name: "Go".into(),
                event_params: vec![],
                from: HirSmFrom::Named("Start".into()),
                to_state: "FutureState".into(),
                span: zspan(),
            }],
            is_partial: true,
            is_pub: false,
            span: zspan(),
        });
        let errs = validate_module(&m);
        assert!(
            errs.is_empty(),
            "partial state_machine should allow empty states and external target states, got: {errs:?}"
        );
    }

    #[test]
    fn state_machine_flags_empty_from_state_and_undeclared_to_state() {
        let mut m = HirModule::default();
        m.state_machines.push(HirStateMachineDecl {
            id: DefId(102),
            name: "StrictSm".into(),
            states: vec![HirSmState {
                name: "Idle".into(),
                fields: vec![],
                is_terminal: false,
                span: zspan(),
            }],
            transitions: vec![HirSmTransition {
                event_name: "Advance".into(),
                event_params: vec![],
                from: HirSmFrom::Named("   ".into()),
                to_state: "MissingState".into(),
                span: zspan(),
            }],
            is_partial: false,
            is_pub: false,
            span: zspan(),
        });
        let errs = validate_module(&m);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("Empty transition source state")),
            "expected empty transition source state error, got: {errs:?}"
        );
        assert!(
            errs.iter().any(|e| e
                .message
                .contains("transition target state 'MissingState' is not declared")),
            "expected undeclared target state error, got: {errs:?}"
        );
    }
}
