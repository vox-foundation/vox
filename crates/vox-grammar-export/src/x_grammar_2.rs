//! XGrammar-2 emitter and backend selection for `vox-grammar-export`.
//!
//! Produces a JSON-serialized PDA/Earley grammar spec for high-performance
//! constrained inference backends, and routes schemas with recursive `$ref`
//! cycles or array length bounds (`minItems` / `maxItems` > 0) to `llguidance`
//! Lark.

use std::collections::HashSet;

use serde_json::Value;

use crate::grammar_ir::Grammar;

/// Selected constrained-decoding backend for a schema or grammar target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstrainedBackendChoice {
    /// Use XGrammar-2 with the serialized grammar specification.
    XGrammar2(String),
    /// Fall back to `llguidance` Lark when schema features exceed XGrammar-2 safety bounds.
    LlguidanceLarkFallback { lark: String, reason: String },
}

/// Emit an XGrammar-2 compatible JSON specification of the Vox grammar.
#[must_use]
pub fn emit_x_grammar_2() -> String {
    let ebnf = crate::ebnf::emit_ebnf();
    let grammar = Grammar::from_ebnf(&ebnf)
        .expect("Authoritative EBNF must be valid for internal grammar parser");

    serde_json::to_string_pretty(&grammar).unwrap_or_else(|e| {
        format!(
            "{{ \"error\": \"Failed to serialize grammar to XGrammar-2 JSON: {}\" }}",
            e
        )
    })
}

/// Choose between XGrammar-2 and `llguidance` Lark fallback for a JSON Schema.
///
/// Detects recursive `$ref` cycles (direct or mutual) and positive `minItems` /
/// `maxItems` array bounds, falling back cleanly to `llguidance` Lark.
#[must_use]
pub fn select_constrained_grammar_backend(json_schema: Option<&Value>) -> ConstrainedBackendChoice {
    let Some(schema) = json_schema else {
        return ConstrainedBackendChoice::XGrammar2(emit_x_grammar_2());
    };

    let reason = find_positive_item_bounds(schema).or_else(|| find_recursive_ref_cycle(schema));
    let Some(mut reason) = reason else {
        // XGrammar-2 compiles JSON Schema natively: hand it the canonical schema.
        return ConstrainedBackendChoice::XGrammar2(
            crate::json_schema::canonicalize_discriminator_first_schema(schema),
        );
    };
    // Compile the caller's schema; one the compiler rejects must not silently become the
    // unrelated static Vox grammar, so say so in `reason`.
    let lark = crate::schema_compile::compile_json_schema_to_lark(schema).unwrap_or_else(|e| {
        reason = format!("{reason}; schema compile failed ({e}), using static Vox Lark");
        crate::lark::emit_lark()
    });
    ConstrainedBackendChoice::LlguidanceLarkFallback { lark, reason }
}

fn find_positive_item_bounds(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            for key in ["minItems", "maxItems"] {
                if let Some(v) = map.get(key)
                    && (v.as_u64().is_some_and(|n| n > 0) || v.as_i64().is_some_and(|n| n > 0))
                {
                    return Some(format!(
                        "schema uses {key}={v} (> 0); falling back to llguidance Lark"
                    ));
                }
            }
            for child in map.values() {
                if let Some(reason) = find_positive_item_bounds(child) {
                    return Some(reason);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_positive_item_bounds),
        _ => None,
    }
}

fn find_recursive_ref_cycle(schema: &Value) -> Option<String> {
    let mut visiting = HashSet::new();
    let mut visited = HashSet::new();
    dfs_schema_cycle("#", schema, schema, &mut visiting, &mut visited).map(|cycle_node| {
        format!("recursive $ref cycle detected at `{cycle_node}`; falling back to llguidance Lark")
    })
}

fn escape_json_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn resolve_local_pointer<'a>(root: &'a Value, ref_str: &str) -> Option<(String, &'a Value)> {
    if ref_str == "#" {
        return Some(("#".to_string(), root));
    }
    let ptr = ref_str.strip_prefix('#')?;
    if !ptr.starts_with('/') {
        return None;
    }
    root.pointer(ptr)
        .map(|target| (ref_str.to_string(), target))
}

fn dfs_schema_cycle(
    node_ptr: &str,
    node_val: &Value,
    root: &Value,
    visiting: &mut HashSet<String>,
    visited: &mut HashSet<String>,
) -> Option<String> {
    if visiting.contains(node_ptr) {
        return Some(node_ptr.to_string());
    }
    if visited.contains(node_ptr) {
        return None;
    }
    visiting.insert(node_ptr.to_string());

    match node_val {
        Value::Object(map) => {
            if let Some(ref_str) = map.get("$ref").and_then(Value::as_str)
                && let Some((target_ptr, target_val)) = resolve_local_pointer(root, ref_str)
                && let Some(hit) =
                    dfs_schema_cycle(&target_ptr, target_val, root, visiting, visited)
            {
                return Some(hit);
            }
            for (k, v) in map {
                let child_ptr = format!("{node_ptr}/{}", escape_json_pointer_token(k));
                if let Some(hit) = dfs_schema_cycle(&child_ptr, v, root, visiting, visited) {
                    return Some(hit);
                }
            }
        }
        Value::Array(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                let child_ptr = format!("{node_ptr}/{idx}");
                if let Some(hit) = dfs_schema_cycle(&child_ptr, item, root, visiting, visited) {
                    return Some(hit);
                }
            }
        }
        _ => {}
    }

    visiting.remove(node_ptr);
    visited.insert(node_ptr.to_string());
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn none_schema_selects_xgrammar2() {
        let choice = select_constrained_grammar_backend(None);
        assert!(matches!(choice, ConstrainedBackendChoice::XGrammar2(_)));
    }

    #[test]
    fn acyclic_schema_without_item_bounds_selects_xgrammar2() {
        let schema = json!({
            "type": "object",
            "properties": {
                "kind": { "const": "Ping" },
                "tags": { "type": "array", "items": { "type": "string" }, "minItems": 0 }
            }
        });
        let choice = select_constrained_grammar_backend(Some(&schema));
        assert!(matches!(choice, ConstrainedBackendChoice::XGrammar2(_)));
    }

    #[test]
    fn positive_min_items_or_max_items_falls_back_to_llguidance_lark() {
        let min_schema = json!({
            "type": "array",
            "items": { "type": "string" },
            "minItems": 1
        });
        match select_constrained_grammar_backend(Some(&min_schema)) {
            ConstrainedBackendChoice::LlguidanceLarkFallback { lark, reason } => {
                assert!(lark.contains("Compiled from caller JSON Schema"));
                assert!(!lark.contains("start: module"));
                assert!(reason.contains("minItems"));
            }
            other => panic!("expected LlguidanceLarkFallback, got {other:?}"),
        }

        let max_schema = json!({
            "type": "object",
            "properties": {
                "items": { "type": "array", "maxItems": 4 }
            }
        });
        match select_constrained_grammar_backend(Some(&max_schema)) {
            ConstrainedBackendChoice::LlguidanceLarkFallback { reason, .. } => {
                assert!(reason.contains("maxItems"));
            }
            other => panic!("expected LlguidanceLarkFallback, got {other:?}"),
        }
    }

    #[test]
    fn recursive_ref_cycle_falls_back_to_llguidance_lark() {
        let recursive_schema = json!({
            "$ref": "#/$defs/Expr",
            "$defs": {
                "Expr": {
                    "type": "object",
                    "properties": {
                        "child": { "$ref": "#/$defs/Expr" }
                    }
                }
            }
        });
        match select_constrained_grammar_backend(Some(&recursive_schema)) {
            ConstrainedBackendChoice::LlguidanceLarkFallback { lark, reason } => {
                assert!(lark.contains("start: ref_0") && lark.contains("ref_0:"));
                assert!(reason.contains("recursive $ref cycle"));
            }
            other => panic!("expected LlguidanceLarkFallback, got {other:?}"),
        }

        // Also verify the emitted Vox AST JSON Schema (which is mutually recursive) routes to Lark fallback
        let ast_schema: Value = serde_json::from_str(&crate::json_schema::emit_json_schema())
            .expect("valid Vox AST schema");
        assert!(matches!(
            select_constrained_grammar_backend(Some(&ast_schema)),
            ConstrainedBackendChoice::LlguidanceLarkFallback { .. }
        ));
    }

    #[test]
    fn non_defs_and_indirect_json_pointer_cycles_fall_back_to_llguidance_lark() {
        // Direct non-$defs cycle at `#/properties/node`
        let prop_cycle = json!({
            "type": "object",
            "properties": {
                "node": {
                    "type": "object",
                    "properties": {
                        "next": { "$ref": "#/properties/node" }
                    }
                }
            }
        });
        assert!(matches!(
            select_constrained_grammar_backend(Some(&prop_cycle)),
            ConstrainedBackendChoice::LlguidanceLarkFallback { ref reason, .. }
            if reason.contains("#/properties/node")
        ));

        // Indirect cycle through `additionalProperties`
        let additional_props_cycle = json!({
            "type": "object",
            "properties": {
                "a": { "$ref": "#/additionalProperties" }
            },
            "additionalProperties": {
                "type": "object",
                "properties": {
                    "back": { "$ref": "#/properties/a" }
                }
            }
        });
        assert!(matches!(
            select_constrained_grammar_backend(Some(&additional_props_cycle)),
            ConstrainedBackendChoice::LlguidanceLarkFallback { ref reason, .. }
            if reason.contains("recursive $ref cycle")
        ));

        // RFC 6901 `~1` / `~0` escaped key cycle
        let escaped_cycle = json!({
            "type": "object",
            "properties": {
                "a/b~c": {
                    "type": "array",
                    "items": { "$ref": "#/properties/a~1b~0c" }
                }
            }
        });
        assert!(matches!(
            select_constrained_grammar_backend(Some(&escaped_cycle)),
            ConstrainedBackendChoice::LlguidanceLarkFallback { .. }
        ));

        // Root `#` cycle via `items`
        let root_cycle = json!({
            "type": "array",
            "items": { "$ref": "#" }
        });
        assert!(matches!(
            select_constrained_grammar_backend(Some(&root_cycle)),
            ConstrainedBackendChoice::LlguidanceLarkFallback { .. }
        ));

        // Diamond DAG (shared $defs without cycle) must stay on XGrammar2
        let diamond_dag = json!({
            "type": "object",
            "properties": {
                "left": { "$ref": "#/$defs/Leaf" },
                "right": { "$ref": "#/$defs/Leaf" }
            },
            "$defs": {
                "Leaf": { "type": "string" }
            }
        });
        assert!(matches!(
            select_constrained_grammar_backend(Some(&diamond_dag)),
            ConstrainedBackendChoice::XGrammar2(_)
        ));
    }
}
