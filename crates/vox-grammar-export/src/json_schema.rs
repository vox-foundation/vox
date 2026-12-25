//! JSON Schema emitter for Vox AST nodes (Wave 1 Tasks 36-37).
//!
//! Recursively defines all core Vox AST node types as a JSON Schema draft-2020-12 document.
//! Used by constrained inference tools and MCP clients for structured output generation.

use serde_json::{Value, json};

/// Emit the Vox AST as a JSON Schema (draft-2020-12) document.
///
/// Returns a fully self-contained schema string. All `$defs` are in-lined under
/// `"$defs"` so callers can reference them via `"$ref": "#/$defs/<NodeName>"`.
/// Discriminator `"kind"` is placed first in every `properties` and `required`
/// block with `": "` BPE-aligned key-value spacing.
pub fn emit_json_schema() -> String {
    let schema = build_schema();
    canonicalize_discriminator_first_schema(&schema)
}

/// Canonicalize a JSON Schema so discriminator keys (`"type"`, `"kind"`) appear
/// first in every `"properties"` map and `"required"` array, followed by
/// `"reasoning"` / `"thought"` before `"verified"` / `"answer"`, serialized with
/// `": "` spacing for BPE alignment.
#[must_use]
pub fn canonicalize_discriminator_first_schema(schema: &Value) -> String {
    let mut out = String::with_capacity(4096);
    write_canonical_value(schema, &mut out, 0, false);
    out
}

fn field_priority(name: &str) -> (u8, &str) {
    match name {
        "type" => (0, name),
        "kind" => (1, name),
        "reasoning" => (2, name),
        "thought" => (3, name),
        "verified" => (5, name),
        "answer" => (6, name),
        _ => (4, name),
    }
}

fn write_canonical_value(val: &Value, out: &mut String, indent: usize, sort_required_array: bool) {
    match val {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => {
            out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string()));
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            let ordered: Vec<&Value> = if sort_required_array {
                let mut indexed: Vec<(u8, usize, &Value)> = items
                    .iter()
                    .enumerate()
                    .map(|(idx, item)| {
                        let tier = item.as_str().map(|s| field_priority(s).0).unwrap_or(4);
                        (tier, idx, item)
                    })
                    .collect();
                indexed.sort_by_key(|(tier, idx, _)| (*tier, *idx));
                indexed.into_iter().map(|(_, _, item)| item).collect()
            } else {
                items.iter().collect()
            };

            let all_scalars = ordered.iter().all(|v| {
                matches!(
                    v,
                    Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
                )
            });
            if all_scalars {
                out.push('[');
                for (i, item) in ordered.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_canonical_value(item, out, indent, false);
                }
                out.push(']');
            } else {
                out.push_str("[\n");
                for (i, item) in ordered.iter().enumerate() {
                    push_indent(out, indent + 2);
                    write_canonical_value(item, out, indent + 2, false);
                    if i + 1 < ordered.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                push_indent(out, indent);
                out.push(']');
            }
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            let entries: Vec<(&String, &Value)> = map.iter().collect();
            out.push_str("{\n");
            for (i, (k, v)) in entries.iter().enumerate() {
                push_indent(out, indent + 2);
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".to_string()));
                out.push_str(": ");
                if k.as_str() == "properties"
                    && let Value::Object(props_map) = v
                {
                    write_canonical_properties(props_map, out, indent + 2);
                } else {
                    let is_required = k.as_str() == "required";
                    write_canonical_value(v, out, indent + 2, is_required);
                }
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(out, indent);
            out.push('}');
        }
    }
}

fn write_canonical_properties(
    props: &serde_json::Map<String, Value>,
    out: &mut String,
    indent: usize,
) {
    if props.is_empty() {
        out.push_str("{}");
        return;
    }
    let mut entries: Vec<(usize, &String, &Value)> = props
        .iter()
        .enumerate()
        .map(|(idx, (k, v))| (idx, k, v))
        .collect();
    entries.sort_by_key(|(idx, k, _)| (field_priority(k.as_str()).0, *idx));
    out.push_str("{\n");
    for (i, (_, k, v)) in entries.iter().enumerate() {
        push_indent(out, indent + 2);
        out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".to_string()));
        out.push_str(": ");
        write_canonical_value(v, out, indent + 2, false);
        if i + 1 < entries.len() {
            out.push(',');
        }
        out.push('\n');
    }
    push_indent(out, indent);
    out.push('}');
}

fn push_indent(out: &mut String, spaces: usize) {
    for _ in 0..spaces {
        out.push(' ');
    }
}

fn build_schema() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://voxlang.org/schemas/ast.v1.json",
        "title": "VoxAstNode",
        "description": "Root union of all Vox AST nodes (auto-generated by vox-grammar-export).",
        "$ref": "#/$defs/Module",
        "$defs": {
            "Module": {
                "type": "object",
                "description": "Top-level Vox module (file).",
                "required": ["kind", "decls"],
                "properties": {
                    "kind": { "const": "Module" },
                    "decls": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Decl" }
                    }
                }
            },
            "Decl": {
                "description": "A top-level declaration.",
                "oneOf": [
                    { "$ref": "#/$defs/FnDecl" },
                    { "$ref": "#/$defs/LetDecl" },
                    { "$ref": "#/$defs/TypeDecl" }
                ]
            },
            "FnDecl": {
                "type": "object",
                "required": ["kind", "name", "params", "body"],
                "properties": {
                    "kind": { "const": "FnDecl" },
                    "name": { "type": "string" },
                    "params": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Param" }
                    },
                    "return_type": { "$ref": "#/$defs/TypeExpr" },
                    "body": { "$ref": "#/$defs/Block" }
                }
            },
            "Param": {
                "type": "object",
                "required": ["kind", "name", "ty"],
                "properties": {
                    "kind": { "const": "Param" },
                    "name": { "type": "string" },
                    "ty": { "$ref": "#/$defs/TypeExpr" }
                }
            },
            "LetDecl": {
                "type": "object",
                "required": ["kind", "name", "value"],
                "properties": {
                    "kind": { "const": "LetDecl" },
                    "name": { "type": "string" },
                    "ty": { "$ref": "#/$defs/TypeExpr" },
                    "value": { "$ref": "#/$defs/Expr" }
                }
            },
            "TypeDecl": {
                "type": "object",
                "required": ["kind", "name", "ty"],
                "properties": {
                    "kind": { "const": "TypeDecl" },
                    "name": { "type": "string" },
                    "ty": { "$ref": "#/$defs/TypeExpr" }
                }
            },
            "TypeExpr": {
                "description": "A type expression.",
                "oneOf": [
                    {
                        "type": "object",
                        "required": ["kind", "name"],
                        "properties": {
                            "kind": { "const": "NamedType" },
                            "name": { "type": "string" }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "base", "args"],
                        "properties": {
                            "kind": { "const": "GenericType" },
                            "base": { "type": "string" },
                            "args": {
                                "type": "array",
                                "items": { "$ref": "#/$defs/TypeExpr" }
                            }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "fields"],
                        "properties": {
                            "kind": { "const": "TupleType" },
                            "fields": {
                                "type": "array",
                                "items": { "$ref": "#/$defs/TypeExpr" }
                            }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "fields"],
                        "properties": {
                            "kind": { "const": "RecordType" },
                            "fields": {
                                "type": "array",
                                "items": { "$ref": "#/$defs/TypeField" }
                            }
                        }
                    }
                ]
            },
            "TypeField": {
                "type": "object",
                "required": ["kind", "name", "ty"],
                "properties": {
                    "kind": { "const": "TypeField" },
                    "name": { "type": "string" },
                    "ty": { "$ref": "#/$defs/TypeExpr" }
                }
            },
            "Block": {
                "type": "object",
                "required": ["kind", "stmts"],
                "properties": {
                    "kind": { "const": "Block" },
                    "stmts": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Stmt" }
                    },
                    "tail_expr": { "$ref": "#/$defs/Expr" }
                }
            },
            "Stmt": {
                "description": "A statement inside a block.",
                "oneOf": [
                    { "$ref": "#/$defs/LetDecl" },
                    { "$ref": "#/$defs/Expr" }
                ]
            },
            "Expr": {
                "description": "An expression.",
                "oneOf": [
                    { "$ref": "#/$defs/Literal" },
                    { "$ref": "#/$defs/RecordLit" },
                    { "$ref": "#/$defs/TupleLit" },
                    { "$ref": "#/$defs/ArrayLit" },
                    {
                        "type": "object",
                        "required": ["kind", "name"],
                        "properties": {
                            "kind": { "const": "Ident" },
                            "name": { "type": "string" }
                        }
                    },
                    { "$ref": "#/$defs/CallExpr" },
                    { "$ref": "#/$defs/FieldAccess" },
                    { "$ref": "#/$defs/BinaryExpr" },
                    { "$ref": "#/$defs/IfExpr" },
                    { "$ref": "#/$defs/Block" }
                ]
            },
            "Literal": {
                "oneOf": [
                    {
                        "type": "object",
                        "required": ["kind", "value"],
                        "properties": {
                            "kind": { "const": "IntLit" },
                            "value": { "type": "integer" }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "value"],
                        "properties": {
                            "kind": { "const": "FloatLit" },
                            "value": { "type": "number" }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "value"],
                        "properties": {
                            "kind": { "const": "StringLit" },
                            "value": { "type": "string" }
                        }
                    },
                    {
                        "type": "object",
                        "required": ["kind", "value"],
                        "properties": {
                            "kind": { "const": "BoolLit" },
                            "value": { "type": "boolean" }
                        }
                    }
                ]
            },
            "RecordLit": {
                "type": "object",
                "required": ["kind", "fields"],
                "properties": {
                    "kind": { "const": "RecordLit" },
                    "fields": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/FieldInit" }
                    }
                }
            },
            "FieldInit": {
                "type": "object",
                "required": ["kind", "name", "value"],
                "properties": {
                    "kind": { "const": "FieldInit" },
                    "name": { "type": "string" },
                    "value": { "$ref": "#/$defs/Expr" }
                }
            },
            "TupleLit": {
                "type": "object",
                "required": ["kind", "elements"],
                "properties": {
                    "kind": { "const": "TupleLit" },
                    "elements": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Expr" }
                    }
                }
            },
            "ArrayLit": {
                "type": "object",
                "required": ["kind", "elements"],
                "properties": {
                    "kind": { "const": "ArrayLit" },
                    "elements": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Expr" }
                    }
                }
            },
            "CallExpr": {
                "type": "object",
                "required": ["kind", "callee", "args"],
                "properties": {
                    "kind": { "const": "CallExpr" },
                    "callee": { "$ref": "#/$defs/Expr" },
                    "args": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/Expr" }
                    }
                }
            },
            "FieldAccess": {
                "type": "object",
                "required": ["kind", "base", "field"],
                "properties": {
                    "kind": { "const": "FieldAccess" },
                    "base": { "$ref": "#/$defs/Expr" },
                    "field": { "type": "string" }
                }
            },
            "BinaryExpr": {
                "type": "object",
                "required": ["kind", "left", "op", "right"],
                "properties": {
                    "kind": { "const": "BinaryExpr" },
                    "left": { "$ref": "#/$defs/Expr" },
                    "op": {
                        "type": "string",
                        "enum": ["+", "-", "*", "/", "==", "!=", "<", ">", "<=", ">="]
                    },
                    "right": { "$ref": "#/$defs/Expr" }
                }
            },
            "IfExpr": {
                "type": "object",
                "required": ["kind", "condition", "then_block"],
                "properties": {
                    "kind": { "const": "IfExpr" },
                    "condition": { "$ref": "#/$defs/Expr" },
                    "then_block": { "$ref": "#/$defs/Block" },
                    "else_block": { "$ref": "#/$defs/Block" }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitted_schema_places_kind_first_in_all_properties_and_required() {
        let raw = emit_json_schema();
        let parsed: Value = serde_json::from_str(&raw).expect("valid JSON schema");
        assert!(
            parsed["$defs"]["TypeField"]["required"]
                .as_array()
                .unwrap()
                .first()
                .and_then(Value::as_str)
                == Some("kind")
        );

        // Verify raw serialized text has `"kind":` as the first property inside every `"properties": {`
        let mut search_from = 0usize;
        while let Some(pos) = raw[search_from..].find("\"properties\": {") {
            let start = search_from + pos + "\"properties\": {".len();
            let rest = raw[start..].trim_start();
            assert!(
                rest.starts_with("\"kind\": "),
                "expected `\"kind\": ` first in properties block near: {}",
                &rest[..rest.len().min(60)]
            );
            search_from = start;
        }
    }

    #[test]
    fn canonicalize_discriminator_first_orders_reasoning_before_answer_with_colon_space() {
        let input = json!({
            "type": "object",
            "required": ["answer", "verified", "reasoning", "type"],
            "properties": {
                "answer": { "type": "string" },
                "verified": { "type": "boolean" },
                "extra": { "type": "integer" },
                "reasoning": { "type": "string" },
                "type": { "const": "Verdict" }
            }
        });
        let out = canonicalize_discriminator_first_schema(&input);
        let parsed: Value = serde_json::from_str(&out).expect("must remain valid JSON");
        assert_eq!(parsed["properties"]["type"]["const"], "Verdict");

        // Verify BPE `: ` spacing and key ordering
        assert!(out.contains("\"required\": [\"type\", \"reasoning\", \"verified\", \"answer\"]"));
        let type_idx = out.find("\"type\": {").unwrap();
        let reasoning_idx = out.find("\"reasoning\": {").unwrap();
        let extra_idx = out.find("\"extra\": {").unwrap();
        let verified_idx = out.find("\"verified\": {").unwrap();
        let answer_idx = out.find("\"answer\": {").unwrap();
        assert!(type_idx < reasoning_idx);
        assert!(reasoning_idx < extra_idx);
        assert!(extra_idx < verified_idx);
        assert!(verified_idx < answer_idx);
    }

    #[test]
    fn canonicalize_keeps_required_and_properties_consistent_with_kind_type_reasoning_before_verified()
     {
        let input = json!({
            "type": "object",
            "required": ["verified", "z_field", "a_field", "reasoning", "kind", "type"],
            "properties": {
                "verified": { "type": "boolean" },
                "z_field": { "type": "string" },
                "a_field": { "type": "integer" },
                "reasoning": { "type": "string" },
                "kind": { "const": "Decision" },
                "type": { "const": "Envelope" }
            }
        });
        let out = canonicalize_discriminator_first_schema(&input);
        assert!(out.contains(
            "\"required\": [\"type\", \"kind\", \"reasoning\", \"z_field\", \"a_field\", \"verified\"]"
        ));

        let type_idx = out.find("\"type\": {").unwrap();
        let kind_idx = out.find("\"kind\": {").unwrap();
        let reasoning_idx = out.find("\"reasoning\": {").unwrap();
        let z_idx = out.find("\"z_field\": {").unwrap();
        let a_idx = out.find("\"a_field\": {").unwrap();
        let verified_idx = out.find("\"verified\": {").unwrap();
        assert!(type_idx < kind_idx);
        assert!(kind_idx < reasoning_idx);
        assert!(reasoning_idx < z_idx);
        assert!(z_idx < a_idx);
        assert!(a_idx < verified_idx);
    }
}
