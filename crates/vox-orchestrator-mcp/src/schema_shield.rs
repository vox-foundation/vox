//! SchemaShield: pre-dispatch JSON argument validation and one-shot constrained repair (`TRIAGE-05`).
//!
//! Validates tool arguments against [`crate::input_schemas::tool_input_schema`], emits a
//! [`CanonicalToolCard`] error payload with Levenshtein-based drifted-key suggestions on the
//! first failed attempt (`repair_attempt == 0`) along with a strict JSON Schema for constrained
//! repair, and terminates (`TerminalReject`) when `repair_attempt >= 1`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use vox_mcp_registry::McpToolRegistryEntry;

/// Schema version tag emitted on [`CanonicalToolCard`] payloads (`TRIAGE-05`).
pub const SCHEMA_SHIELD_CARD_VERSION: &str = "schema_shield.v1";

/// Outcome of validating a tool invocation against SchemaShield (`TRIAGE-05`).
#[derive(Debug, Clone, PartialEq)]
pub enum SchemaShieldOutcome {
    /// Arguments satisfy the tool's schema (or the tool is an unknown pass-through tool).
    Valid,
    /// First-attempt (`repair_attempt == 0`) failure: return structured error card plus strict schema
    /// so the model can perform a single constrained repair turn.
    OneShotConstrainedRepair {
        error_card_json: Value,
        strict_json_schema: Value,
    },
    /// Exhausted repair budget (`repair_attempt >= 1`): fail closed with a terminal error card.
    TerminalReject { error_card_json: Value },
}

/// Structured per-field validation diagnostic inside [`CanonicalToolCard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaShieldFieldError {
    pub kind: String,
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    pub message: String,
}

/// Canonical repair/rejection card returned when SchemaShield catches invalid tool arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalToolCard {
    pub success: bool,
    pub schema_version: String,
    pub tool_name: String,
    pub description: String,
    pub product_lane: String,
    pub required_fields: Vec<String>,
    pub properties: Vec<String>,
    pub repair_attempt: u8,
    pub terminal: bool,
    pub errors: Vec<SchemaShieldFieldError>,
}

/// Compact Levenshtein edit distance helper for drifted-key / typo suggestions.
fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    if a_chars.is_empty() {
        return b_chars.len();
    }
    if b_chars.is_empty() {
        return a_chars.len();
    }
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];
    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

fn nearest_field<'a>(target: &str, candidates: &[&'a str], max_dist: usize) -> Option<&'a str> {
    let target_lower = target.to_ascii_lowercase();
    let mut best: Option<(usize, &'a str)> = None;
    for &cand in candidates {
        let dist = levenshtein_distance(&target_lower, &cand.to_ascii_lowercase());
        if dist <= max_dist && best.is_none_or(|(best_dist, _)| dist < best_dist) {
            best = Some((dist, cand));
        }
    }
    best.map(|(_, cand)| cand)
}

fn json_type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                "integer"
            } else {
                "number"
            }
        }
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn matches_single_json_type(v: &Value, expected: &str) -> bool {
    match expected {
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "integer" => v.as_i64().is_some() || v.as_u64().is_some(),
        "number" => v.is_number(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "null" => v.is_null(),
        _ => true,
    }
}

fn schema_allows_null(prop_schema: Option<&Value>) -> bool {
    let Some(schema) = prop_schema else {
        return false;
    };
    if let Some(t) = schema.get("type") {
        if t.as_str() == Some("null") {
            return true;
        }
        if let Some(arr) = t.as_array()
            && arr.iter().any(|x| x.as_str() == Some("null"))
        {
            return true;
        }
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        if let Some(arr) = schema.get(key).and_then(|v| v.as_array())
            && match key {
                "allOf" => !arr.is_empty() && arr.iter().all(|sub| schema_allows_null(Some(sub))),
                _ => arr.iter().any(|sub| schema_allows_null(Some(sub))),
            }
        {
            return true;
        }
    }
    false
}

fn number_ge_bound(val: &serde_json::Number, bound: &serde_json::Number) -> bool {
    if let (Some(a), Some(b)) = (val.as_i64(), bound.as_i64()) {
        return a >= b;
    }
    if let (Some(a), Some(b)) = (val.as_u64(), bound.as_u64()) {
        return a >= b;
    }
    if let (Some(a), Some(b)) = (val.as_i64(), bound.as_u64()) {
        return i128::from(a) >= i128::from(b);
    }
    if let (Some(a), Some(b)) = (val.as_u64(), bound.as_i64()) {
        return i128::from(a) >= i128::from(b);
    }
    match (val.as_f64(), bound.as_f64()) {
        (Some(a), Some(b)) => a >= b,
        _ => false,
    }
}

fn number_le_bound(val: &serde_json::Number, bound: &serde_json::Number) -> bool {
    if let (Some(a), Some(b)) = (val.as_i64(), bound.as_i64()) {
        return a <= b;
    }
    if let (Some(a), Some(b)) = (val.as_u64(), bound.as_u64()) {
        return a <= b;
    }
    if let (Some(a), Some(b)) = (val.as_i64(), bound.as_u64()) {
        return i128::from(a) <= i128::from(b);
    }
    if let (Some(a), Some(b)) = (val.as_u64(), bound.as_i64()) {
        return i128::from(a) <= i128::from(b);
    }
    match (val.as_f64(), bound.as_f64()) {
        (Some(a), Some(b)) => a <= b,
        _ => false,
    }
}

fn value_matches_schema(v: &Value, schema: &Value) -> bool {
    if let Some(b) = schema.as_bool() {
        return b;
    }
    if let Some(enum_vals) = schema.get("enum").and_then(|e| e.as_array())
        && !enum_vals.iter().any(|allowed| allowed == v)
    {
        return false;
    }
    if let Some(t) = schema.get("type") {
        if let Some(single) = t.as_str() {
            if !matches_single_json_type(v, single) {
                return false;
            }
        } else if let Some(arr) = t.as_array() {
            let type_strs: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
            if !type_strs.is_empty()
                && !type_strs
                    .iter()
                    .any(|expected| matches_single_json_type(v, expected))
            {
                return false;
            }
        }
    }
    if let Some(n) = v.as_number() {
        if let Some(min_bound) = schema.get("minimum").and_then(Value::as_number)
            && !number_ge_bound(n, min_bound)
        {
            return false;
        }
        if let Some(max_bound) = schema.get("maximum").and_then(Value::as_number)
            && !number_le_bound(n, max_bound)
        {
            return false;
        }
    }
    if let Some(s) = v.as_str() {
        let char_len = s.chars().count() as u64;
        if let Some(min_len) = schema.get("minLength").and_then(Value::as_u64)
            && char_len < min_len
        {
            return false;
        }
        if let Some(max_len) = schema.get("maxLength").and_then(Value::as_u64)
            && char_len > max_len
        {
            return false;
        }
    }
    if let Some(arr) = v.as_array() {
        let len = arr.len() as u64;
        if let Some(min_items) = schema.get("minItems").and_then(Value::as_u64)
            && len < min_items
        {
            return false;
        }
        if let Some(max_items) = schema.get("maxItems").and_then(Value::as_u64)
            && len > max_items
        {
            return false;
        }
        if let Some(items_schema) = schema.get("items") {
            match items_schema {
                Value::Bool(b) => {
                    if !*b && !arr.is_empty() {
                        return false;
                    }
                }
                Value::Array(tuple_schemas) => {
                    if !arr
                        .iter()
                        .zip(tuple_schemas.iter())
                        .all(|(elem, sub)| value_matches_schema(elem, sub))
                    {
                        return false;
                    }
                }
                Value::Object(_) => {
                    if !arr
                        .iter()
                        .all(|elem| value_matches_schema(elem, items_schema))
                    {
                        return false;
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(arr) = schema.get("allOf").and_then(|x| x.as_array())
        && !arr.iter().all(|sub| value_matches_schema(v, sub))
    {
        return false;
    }
    if let Some(arr) = schema.get("anyOf").and_then(|x| x.as_array())
        && !arr.is_empty()
        && !arr.iter().any(|sub| value_matches_schema(v, sub))
    {
        return false;
    }
    if let Some(arr) = schema.get("oneOf").and_then(|x| x.as_array())
        && !arr.is_empty()
        // Not exactly-one: this matcher does not check nested properties/const, so tagged-enum
        // variants all look alike; the typed deserializer downstream picks the real variant.
        && !arr.iter().any(|sub| value_matches_schema(v, sub))
    {
        return false;
    }
    true
}

fn expected_type_summary(schema: &Value) -> Option<String> {
    if let Some(enum_vals) = schema.get("enum").and_then(|e| e.as_array()) {
        let joined: Vec<String> = enum_vals.iter().map(|v| v.to_string()).collect();
        return Some(format!("enum({})", joined.join("|")));
    }
    if let Some(t) = schema.get("type") {
        if let Some(s) = t.as_str() {
            return Some(s.to_string());
        }
        if let Some(arr) = t.as_array() {
            let joined: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
            if !joined.is_empty() {
                return Some(joined.join("|"));
            }
        }
    }
    None
}

fn build_strict_schema(mut schema_map: Map<String, Value>) -> Value {
    schema_map
        .entry("type".to_string())
        .or_insert_with(|| Value::String("object".to_string()));
    schema_map.insert("additionalProperties".to_string(), Value::Bool(false));
    Value::Object(schema_map)
}

fn finalize_failure(
    card: CanonicalToolCard,
    strict_json_schema: Value,
    repair_attempt: u8,
) -> SchemaShieldOutcome {
    let mut error_card_json = serde_json::to_value(&card).unwrap_or_else(|_| {
        serde_json::json!({
            "success": false,
            "schema_version": SCHEMA_SHIELD_CARD_VERSION,
            "tool_name": card.tool_name,
            "terminal": repair_attempt >= 1,
        })
    });
    // Flat `error` summary so callers that read the usual envelope field see the cause too.
    let summary = error_card_json["errors"]
        .as_array()
        .map(|errs| {
            errs.iter()
                .filter_map(|e| e["message"].as_str())
                .collect::<Vec<_>>()
                .join("; ")
        })
        .filter(|m| !m.is_empty());
    if let (Some(m), Some(obj)) = (summary, error_card_json.as_object_mut()) {
        obj.insert("error".into(), Value::String(m));
    }
    if repair_attempt == 0 {
        SchemaShieldOutcome::OneShotConstrainedRepair {
            error_card_json,
            strict_json_schema,
        }
    } else {
        SchemaShieldOutcome::TerminalReject { error_card_json }
    }
}

/// Ambient keys that `dispatch` reads on every tool call (attribution / tracing / repo routing); never schema drift.
const DISPATCH_META_KEYS: [&str; 10] = [
    "agent_id",
    "session_id",
    "user_id",
    "trace_id",
    "correlation_id",
    "task_id",
    "parent_task_id",
    "project_id",
    "repository_id",
    "repo_root",
];

/// Validate `args` for `tool_name` against the registry + [`crate::input_schemas::tool_input_schema`],
/// returning a one-shot constrained-repair card on `repair_attempt == 0` or a terminal rejection on
/// `repair_attempt >= 1` (`TRIAGE-05`).
///
/// Unknown tools pass through as [`SchemaShieldOutcome::Valid`] unless `tool_name` is omitted/empty
/// or resolves closely to a candidate in `registry`.
#[must_use]
pub fn validate_or_build_one_shot_repair(
    tool_name: &str,
    args: &Value,
    registry: &[McpToolRegistryEntry],
    repair_attempt: u8,
) -> SchemaShieldOutcome {
    let trimmed = tool_name.trim();
    if trimmed.is_empty() {
        let card = CanonicalToolCard {
            success: false,
            schema_version: SCHEMA_SHIELD_CARD_VERSION.to_string(),
            tool_name: String::new(),
            description: String::new(),
            product_lane: String::new(),
            required_fields: Vec::new(),
            properties: Vec::new(),
            repair_attempt,
            terminal: repair_attempt >= 1,
            errors: vec![SchemaShieldFieldError {
                kind: "empty_tool_name".to_string(),
                field: "tool_name".to_string(),
                expected: Some("non-empty canonical MCP tool name".to_string()),
                actual: Some(String::new()),
                suggestion: registry.first().map(|e| e.name.to_string()),
                message: "Tool name was omitted or empty.".to_string(),
            }],
        };
        return finalize_failure(
            card,
            serde_json::json!({ "type": "object", "additionalProperties": false }),
            repair_attempt,
        );
    }

    let canonical = crate::tool_aliases::canonical_tool_name(trimmed);
    let entry = registry
        .iter()
        .find(|e| e.name == canonical || e.name == trimmed);

    let Some(entry) = entry else {
        if trimmed.len() >= 6 {
            let candidate_names: Vec<&str> = registry.iter().map(|e| e.name).collect();
            if let Some(suggested_name) = nearest_field(trimmed, &candidate_names, 2)
                && let Some(cand_entry) = registry.iter().find(|e| e.name == suggested_name)
            {
                let schema_map = crate::input_schemas::tool_input_schema(cand_entry.name);
                let required_fields = schema_map
                    .get("required")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(ToString::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let properties = schema_map
                    .get("properties")
                    .and_then(|v| v.as_object())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let card = CanonicalToolCard {
                    success: false,
                    schema_version: SCHEMA_SHIELD_CARD_VERSION.to_string(),
                    tool_name: trimmed.to_string(),
                    description: cand_entry.description.to_string(),
                    product_lane: cand_entry.product_lane.to_string(),
                    required_fields,
                    properties,
                    repair_attempt,
                    terminal: repair_attempt >= 1,
                    errors: vec![SchemaShieldFieldError {
                        kind: "unknown_tool".to_string(),
                        field: "tool_name".to_string(),
                        expected: Some(cand_entry.name.to_string()),
                        actual: Some(trimmed.to_string()),
                        suggestion: Some(cand_entry.name.to_string()),
                        message: format!(
                            "Unknown tool '{trimmed}'; did you mean '{}'?",
                            cand_entry.name
                        ),
                    }],
                };
                return finalize_failure(card, build_strict_schema(schema_map), repair_attempt);
            }
        }
        return SchemaShieldOutcome::Valid;
    };

    let schema_map = crate::input_schemas::tool_input_schema(entry.name);
    if schema_map.is_empty() {
        return SchemaShieldOutcome::Valid;
    }

    let required_fields: Vec<String> = schema_map
        .get("required")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let empty_props = Map::new();
    let props_map = schema_map
        .get("properties")
        .and_then(|v| v.as_object())
        .unwrap_or(&empty_props);
    let property_names: Vec<String> = props_map.keys().cloned().collect();
    let prop_name_refs: Vec<&str> = property_names.iter().map(String::as_str).collect();
    let allow_additional = schema_map
        .get("additionalProperties")
        .and_then(|v| v.as_bool())
        == Some(true);

    let mut errors: Vec<SchemaShieldFieldError> = Vec::new();

    match args.as_object() {
        None => {
            errors.push(SchemaShieldFieldError {
                kind: "invalid_args_type".to_string(),
                field: "$".to_string(),
                expected: Some("object".to_string()),
                actual: Some(json_type_name(args).to_string()),
                suggestion: None,
                message: format!(
                    "Tool '{}' expects a JSON object of arguments, got {}.",
                    entry.name,
                    json_type_name(args)
                ),
            });
        }
        Some(args_obj) => {
            let mut unknown_keys: Vec<&str> = Vec::new();

            for (key, val) in args_obj {
                if key == "__schemashield_enforce"
                    || key == "__schemashield_attempt"
                    || key == "__rule_of_2_session"
                {
                    continue;
                }
                if let Some(prop_schema) = props_map.get(key) {
                    if !value_matches_schema(val, prop_schema) {
                        let expected = expected_type_summary(prop_schema);
                        let actual = json_type_name(val).to_string();
                        let msg = format!(
                            "Field '{}' has invalid value/type (expected {}, got {}).",
                            key,
                            expected.as_deref().unwrap_or("schema-valid"),
                            actual
                        );
                        errors.push(SchemaShieldFieldError {
                            kind: "wrong_type".to_string(),
                            field: key.clone(),
                            expected,
                            actual: Some(actual),
                            suggestion: None,
                            message: msg,
                        });
                    }
                } else if DISPATCH_META_KEYS.contains(&key.as_str()) {
                    if matches!(key.as_str(), "project_id" | "repository_id" | "repo_root")
                        && !(val.is_string() || val.is_null())
                    {
                        let actual = json_type_name(val).to_string();
                        errors.push(SchemaShieldFieldError {
                            kind: "wrong_type".to_string(),
                            field: key.clone(),
                            expected: Some("string|null".to_string()),
                            actual: Some(actual.clone()),
                            suggestion: None,
                            message: format!(
                                "Field '{key}' has invalid value/type (expected string|null, got {actual})."
                            ),
                        });
                    }
                } else if !allow_additional {
                    unknown_keys.push(key.as_str());
                    let max_dist = (key.len() / 2).max(3);
                    let suggestion =
                        nearest_field(key, &prop_name_refs, max_dist).map(ToString::to_string);
                    let msg = match &suggestion {
                        Some(s) => format!(
                            "Unknown/drifted field '{key}' on tool '{}'; did you mean '{s}'?",
                            entry.name
                        ),
                        None => format!("Unknown/drifted field '{key}' on tool '{}'.", entry.name),
                    };
                    errors.push(SchemaShieldFieldError {
                        kind: "drifted_key".to_string(),
                        field: key.clone(),
                        expected: suggestion.clone(),
                        actual: Some(key.clone()),
                        suggestion,
                        message: msg,
                    });
                }
            }

            for req in &required_fields {
                let is_missing = match args_obj.get(req) {
                    None => true,
                    Some(Value::Null) => !schema_allows_null(props_map.get(req)),
                    Some(_) => false,
                };
                if is_missing {
                    let max_dist = (req.len() / 2).max(3);
                    let suggestion =
                        nearest_field(req, &unknown_keys, max_dist).map(ToString::to_string);
                    let expected = props_map.get(req).and_then(expected_type_summary);
                    let msg = match &suggestion {
                        Some(s) => format!(
                            "Missing required field '{req}' on tool '{}' (found drifted key '{s}').",
                            entry.name
                        ),
                        None => {
                            format!("Missing required field '{req}' on tool '{}'.", entry.name)
                        }
                    };
                    errors.push(SchemaShieldFieldError {
                        kind: "missing_required".to_string(),
                        field: req.clone(),
                        expected,
                        actual: None,
                        suggestion,
                        message: msg,
                    });
                }
            }
        }
    }

    if errors.is_empty() {
        return SchemaShieldOutcome::Valid;
    }

    let card = CanonicalToolCard {
        success: false,
        schema_version: SCHEMA_SHIELD_CARD_VERSION.to_string(),
        tool_name: entry.name.to_string(),
        description: entry.description.to_string(),
        product_lane: entry.product_lane.to_string(),
        required_fields,
        properties: property_names,
        repair_attempt,
        terminal: repair_attempt >= 1,
        errors,
    };
    finalize_failure(card, build_strict_schema(schema_map), repair_attempt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use vox_mcp_registry::TOOL_REGISTRY;

    #[test]
    fn valid_arguments_pass_schema_shield() {
        let out = validate_or_build_one_shot_repair(
            "vox_oratio_transcribe",
            &json!({ "path": "audio/sample.wav", "profile": "balanced" }),
            TOOL_REGISTRY,
            0,
        );
        assert_eq!(out, SchemaShieldOutcome::Valid);
    }

    #[test]
    fn unknown_non_matching_tool_passes_through_but_empty_tool_rejects() {
        let unknown = validate_or_build_one_shot_repair(
            "custom_workspace_extension_xyz",
            &json!({ "anything": 1 }),
            TOOL_REGISTRY,
            0,
        );
        assert_eq!(unknown, SchemaShieldOutcome::Valid);

        let empty = validate_or_build_one_shot_repair("   ", &json!({}), TOOL_REGISTRY, 0);
        assert!(matches!(
            empty,
            SchemaShieldOutcome::OneShotConstrainedRepair { .. }
        ));

        let empty_terminal = validate_or_build_one_shot_repair("", &json!({}), TOOL_REGISTRY, 1);
        assert!(matches!(
            empty_terminal,
            SchemaShieldOutcome::TerminalReject { .. }
        ));
    }

    #[test]
    fn missing_required_wrong_type_and_drifted_key_trigger_one_shot_then_terminal() {
        let drifted = validate_or_build_one_shot_repair(
            "vox_oratio_transcribe",
            &json!({ "peth": "audio/sample.wav", "debug_parser_payload": "not_a_bool" }),
            TOOL_REGISTRY,
            0,
        );
        match drifted {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json,
                strict_json_schema,
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize error card");
                assert!(!card.success);
                assert!(!card.terminal);
                assert_eq!(card.repair_attempt, 0);
                assert!(
                    card.errors
                        .iter()
                        .any(|e| e.kind == "drifted_key" && e.suggestion.as_deref() == Some("path"))
                );
                assert!(
                    card.errors
                        .iter()
                        .any(|e| e.kind == "missing_required" && e.field == "path")
                );
                assert!(
                    card.errors
                        .iter()
                        .any(|e| e.kind == "wrong_type" && e.field == "debug_parser_payload")
                );
                assert_eq!(strict_json_schema["additionalProperties"], json!(false));
            }
            other => panic!("expected OneShotConstrainedRepair, got {other:?}"),
        }

        let terminal = validate_or_build_one_shot_repair(
            "vox_oratio_transcribe",
            &json!({ "peth": "audio/sample.wav" }),
            TOOL_REGISTRY,
            1,
        );
        match terminal {
            SchemaShieldOutcome::TerminalReject { error_card_json } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize terminal card");
                assert!(!card.success);
                assert!(card.terminal);
                assert_eq!(card.repair_attempt, 1);
            }
            other => panic!("expected TerminalReject, got {other:?}"),
        }
    }

    #[test]
    fn close_tool_name_typo_resolves_candidate_suggestion() {
        let out = validate_or_build_one_shot_repair("vox_submt_task", &json!({}), TOOL_REGISTRY, 0);
        match out {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json, ..
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize card");
                assert!(card.errors.iter().any(|e| {
                    e.kind == "unknown_tool" && e.suggestion.as_deref() == Some("vox_submit_task")
                }));
            }
            other => panic!("expected OneShotConstrainedRepair, got {other:?}"),
        }
    }

    #[test]
    fn zero_arg_additional_properties_false_and_constraints_are_enforced() {
        // 0-arg tool with additionalProperties: false must reject bogus keys.
        let zero_arg_bogus = validate_or_build_one_shot_repair(
            "vox_skill_list",
            &json!({ "unexpected": 1 }),
            TOOL_REGISTRY,
            0,
        );
        match zero_arg_bogus {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json, ..
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize card");
                assert!(
                    card.errors
                        .iter()
                        .any(|e| e.kind == "drifted_key" && e.field == "unexpected")
                );
            }
            other => panic!("expected OneShotConstrainedRepair for bogus key, got {other:?}"),
        }

        // schema_allows_null(None) returns false.
        assert!(!schema_allows_null(None));
        assert!(schema_allows_null(Some(
            &json!({"type": ["string", "null"]})
        )));

        // Numeric bounds, string length bounds, array items/minItems/maxItems, and allOf.
        assert!(!value_matches_schema(
            &json!(0),
            &json!({"type": "integer", "minimum": 1, "maximum": 100})
        ));
        assert!(!value_matches_schema(
            &json!(101),
            &json!({"type": "integer", "minimum": 1, "maximum": 100})
        ));
        assert!(value_matches_schema(
            &json!(50),
            &json!({"type": "integer", "minimum": 1, "maximum": 100})
        ));
        assert!(!value_matches_schema(
            &json!(""),
            &json!({"type": "string", "minLength": 1})
        ));
        assert!(!value_matches_schema(
            &json!("abcd"),
            &json!({"type": "string", "maxLength": 3})
        ));
        assert!(!value_matches_schema(
            &json!([]),
            &json!({"type": "array", "minItems": 1, "items": {"type": "string"}})
        ));
        assert!(!value_matches_schema(
            &json!(["a", "b", "c"]),
            &json!({"type": "array", "maxItems": 2, "items": {"type": "string"}})
        ));
        assert!(!value_matches_schema(
            &json!(["ok", 42]),
            &json!({"type": "array", "items": {"type": "string"}})
        ));
        assert!(value_matches_schema(
            &json!(["ok", "yes"]),
            &json!({"type": "array", "minItems": 1, "maxItems": 2, "items": {"type": "string"}})
        ));
        assert!(!value_matches_schema(
            &json!(5),
            &json!({"allOf": [{"type": "integer", "minimum": 1}, {"maximum": 3}]})
        ));
        assert!(value_matches_schema(
            &json!(2),
            &json!({"allOf": [{"type": "integer", "minimum": 1}, {"maximum": 3}]})
        ));
    }

    #[test]
    fn dispatch_repo_meta_keys_validate_without_overriding_declared_schema() {
        // vox_plan does not declare project_id/repository_id/repo_root: strings and null pass.
        assert_eq!(
            validate_or_build_one_shot_repair(
                "vox_plan",
                &json!({
                    "goal": "audit",
                    "project_id": "alpha",
                    "repository_id": "repo-a",
                    "repo_root": null
                }),
                TOOL_REGISTRY,
                0,
            ),
            SchemaShieldOutcome::Valid
        );
        // Non-string/non-null repo meta key fails with wrong_type.
        match validate_or_build_one_shot_repair(
            "vox_plan",
            &json!({ "goal": "audit", "project_id": 42 }),
            TOOL_REGISTRY,
            0,
        ) {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json, ..
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize card");
                assert!(card.errors.iter().any(|e| {
                    e.kind == "wrong_type"
                        && e.field == "project_id"
                        && e.expected.as_deref() == Some("string|null")
                }));
            }
            other => panic!("expected OneShotConstrainedRepair, got {other:?}"),
        }

        // vox_git_diff allows string/null repo selectors and rejects wrong types.
        assert_eq!(
            validate_or_build_one_shot_repair(
                "vox_git_diff",
                &json!({ "path": "src/lib.rs", "repository_id": "repo-a", "repo_root": "/tmp/a" }),
                TOOL_REGISTRY,
                0,
            ),
            SchemaShieldOutcome::Valid
        );
        match validate_or_build_one_shot_repair(
            "vox_git_diff",
            &json!({ "repo_root": true }),
            TOOL_REGISTRY,
            0,
        ) {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json, ..
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize card");
                assert!(card.errors.iter().any(|e| {
                    e.kind == "wrong_type"
                        && e.field == "repo_root"
                        && e.expected.as_deref() == Some("string|null")
                }));
            }
            other => panic!("expected OneShotConstrainedRepair, got {other:?}"),
        }

        // vox_project_capsule_upsert declares project_id as non-null string: schema wins over meta rule.
        match validate_or_build_one_shot_repair(
            "vox_project_capsule_upsert",
            &json!({
                "project_id": null,
                "slug": "alpha",
                "display_name": "Alpha",
                "priority_tier": "foreground_interactive",
                "repo_bindings": [{
                    "repository_id": "repo-a",
                    "root_path": "/tmp/a",
                    "access_mode": "read_only",
                    "integration_bookmark": "main"
                }],
                "scoped_instructions": "",
                "pinned_kb_shards": [],
                "protected_bookmarks": [],
                "created_at_ms": 1
            }),
            TOOL_REGISTRY,
            0,
        ) {
            SchemaShieldOutcome::OneShotConstrainedRepair {
                error_card_json, ..
            } => {
                let card: CanonicalToolCard =
                    serde_json::from_value(error_card_json).expect("deserialize card");
                assert!(card.errors.iter().any(|e| {
                    e.kind == "wrong_type"
                        && e.field == "project_id"
                        && e.expected.as_deref() == Some("string")
                        && e.actual.as_deref() == Some("null")
                }));
            }
            other => panic!("expected OneShotConstrainedRepair, got {other:?}"),
        }
    }
}
