use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

static TAXONOMY: &str = include_str!("../../../contracts/telemetry/collection-taxonomy.v1.json");

/// A single redacted telemetry observation ready for OTLP encoding.
#[derive(Debug, Serialize)]
pub struct RedactedRecord {
    pub event_name: String,
    pub attrs: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone)]
struct FieldRule {
    is_enum: bool,
    allowed: Option<HashSet<String>>,
}

fn normalize_enum_alias(category: &str, field_name: &str, raw: &str) -> String {
    match (category, field_name, raw) {
        (_, "provider", "gemini" | "google_direct" | "google-direct") => "google".to_string(),
        (_, "provider", "vox_local" | "vox-local" | "vox" | "mens") => "voxlocal".to_string(),
        (_, "provider", "populimesh" | "populi_mesh") => "populi".to_string(),
        ("default_decision", "chosen", "medium_8") => "8".to_string(),
        ("default_decision", "chosen", "moderate_4") => "4".to_string(),
        ("default_decision", "chosen", "8k_tokens") => "le8192".to_string(),
        ("default_decision", "chosen", "2_secs") => "le2s".to_string(),
        ("default_decision", "chosen", "30_secs") => "le30s".to_string(),
        ("default_decision", "chosen", "high_80pct") => "70_to_90pct".to_string(),
        ("default_decision", "chosen", "very_high_90pct") => "80_to_90pct".to_string(),
        ("default_decision", "chosen", "5_cents_usd") => "lt25c".to_string(),
        ("default_decision", "chosen", "50_cents_usd") => "25c_to_50c".to_string(),
        ("default_decision", "chosen", "2_usd") => "1_to_2usd".to_string(),
        ("default_decision", "outcome", "default" | "ok") => "comfortable".to_string(),
        ("command_usage", "verb", "graph") => "graphify".to_string(),
        (
            "command_usage",
            "verb",
            "search" | "mesh" | "approvals" | "tasks" | "status" | "kb" | "doctor" | "term"
            | "import_ui" | "import_types" | "l10n",
        ) => "extras".to_string(),
        ("harness_usage", "tool_call_kind", "exec") => "run".to_string(),
        ("harness_usage", "tool_call_kind", "orchestration") => "agent_dispatch".to_string(),
        ("harness_usage", "tool_call_kind", "other") => "unknown".to_string(),
        ("harness_usage", "mode", "agent") => "auto".to_string(),
        ("edit_pattern", "op_type", "write" | "generate") => "create".to_string(),
        ("edit_pattern", "op_type", "structured_edit") => "replace".to_string(),
        ("edit_pattern", "op_type", "other") => "unknown".to_string(),
        ("edit_pattern", "file_kind", "html" | "css" | "no_ext" | "unknown") => "other".to_string(),
        ("edit_pattern", "size_bucket", "lt512b") => "lt10_lines".to_string(),
        ("edit_pattern", "size_bucket", "512b_to_4k") => "10_to_50_lines".to_string(),
        ("edit_pattern", "size_bucket", "4k_to_32k") => "50_to_200_lines".to_string(),
        ("edit_pattern", "size_bucket", "32k_to_256k" | "gt256k") => "gt200_lines".to_string(),
        ("error_surface" | "errors", "error_class", "permission") => "auth_error".to_string(),
        ("error_surface" | "errors", "error_class", "invalid_input") => "validation".to_string(),
        ("error_surface" | "errors", "error_class", "tool_envelope_error") => {
            "internal".to_string()
        }
        ("error_surface" | "errors", "subsystem", "exec" | "file_ops" | "vcs" | "mcp" | "chat") => {
            "tool_dispatch".to_string()
        }
        ("error_surface" | "errors", "subsystem", "orchestration") => "task_lifecycle".to_string(),
        (_, _, other) => other.to_string(),
    }
}

fn allowlist() -> &'static HashMap<String, (String, HashMap<String, FieldRule>)> {
    static CELL: OnceLock<HashMap<String, (String, HashMap<String, FieldRule>)>> = OnceLock::new();
    CELL.get_or_init(|| {
        // NEVER panic on the telemetry hot path (spec §3.6). On any parse problem,
        // degrade to an EMPTY allowlist → redact_event returns None → nothing uploads.
        let mut m = HashMap::new();
        let Ok(v) = serde_json::from_str::<Value>(TAXONOMY) else {
            return m;
        };
        let Some(cats) = v["categories"].as_array() else {
            return m;
        };
        for cat in cats {
            let (Some(name), Some(ev), Some(fields)) = (
                cat["name"].as_str(),
                cat["otlp_event_name"].as_str(),
                cat["fields"].as_array(),
            ) else {
                continue;
            };
            let mut field_map = HashMap::new();
            for f in fields {
                if let Some(fname) = f["name"].as_str() {
                    let is_enum = f["type"].as_str() == Some("enum");
                    let allowed = f["allowed"].as_array().map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect::<HashSet<String>>()
                    });
                    field_map.insert(fname.to_string(), FieldRule { is_enum, allowed });
                }
            }
            m.insert(name.to_string(), (ev.to_string(), field_map));
        }
        m
    })
}

/// Second-layer guard: keep ONLY taxonomy-allowlisted scalar fields for `category`.
///
/// Returns `None` for unknown categories (fail-closed). Drops object/array values
/// (they are free-form nested structures, prohibited by spec §3.2).
///
/// For enum fields with a non-empty `allowed` set:
/// - Normalizes known provider aliases (e.g. `google_direct` -> `google`).
/// - Drops (omits) the field if the normalized string value is not in `allowed`.
pub fn redact_event(
    category: &str,
    flat: &serde_json::Map<String, Value>,
) -> Option<RedactedRecord> {
    let (event_name, rules) = allowlist().get(category)?;
    let mut attrs = serde_json::Map::new();
    for (k, val) in flat {
        if val.is_object() || val.is_array() {
            continue;
        }
        let Some(rule) = rules.get(k) else {
            continue;
        };

        if rule.is_enum {
            let Some(raw_s) = val.as_str() else {
                // Enum field with non-string value violates taxonomy
                continue;
            };
            let normalized = normalize_enum_alias(category, k, raw_s);
            if let Some(allowed) = &rule.allowed
                && !allowed.is_empty()
                && !allowed.contains(&normalized)
            {
                // Out-of-taxonomy string -> omit field
                continue;
            }
            attrs.insert(k.clone(), Value::String(normalized));
        } else {
            attrs.insert(k.clone(), val.clone());
        }
    }
    Some(RedactedRecord {
        event_name: event_name.clone(),
        attrs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_redact_event_normalizes_provider_aliases() {
        let mut map = serde_json::Map::new();
        map.insert("provider".into(), json!("google_direct"));
        map.insert("duration_bucket".into(), json!("lt1s"));

        let rec = redact_event("model_calls", &map).expect("model_calls should be known");
        assert_eq!(
            rec.attrs.get("provider").and_then(Value::as_str),
            Some("google")
        );
        assert_eq!(
            rec.attrs.get("duration_bucket").and_then(Value::as_str),
            Some("lt1s")
        );

        let mut map2 = serde_json::Map::new();
        map2.insert("provider".into(), json!("mens"));
        let rec2 = redact_event("model_calls", &map2).unwrap();
        assert_eq!(
            rec2.attrs.get("provider").and_then(Value::as_str),
            Some("voxlocal")
        );
    }

    #[test]
    fn test_redact_event_drops_unallowed_enum_value() {
        let mut map = serde_json::Map::new();
        map.insert("provider".into(), json!("unknown_sketchy_provider"));
        map.insert("duration_bucket".into(), json!("lt1s"));

        let rec = redact_event("model_calls", &map).expect("model_calls should be known");
        // Unknown provider omitted
        assert!(rec.attrs.get("provider").is_none());
        // Duration bucket preserved
        assert_eq!(
            rec.attrs.get("duration_bucket").and_then(Value::as_str),
            Some("lt1s")
        );
    }

    #[test]
    fn test_redact_event_normalizes_legacy_emit_site_enums() {
        let mut dd = serde_json::Map::new();
        dd.insert("decision_id".into(), json!("llm_max_concurrent"));
        dd.insert("chosen".into(), json!("medium_8"));
        dd.insert("outcome".into(), json!("default"));
        let dd_rec = redact_event("default_decision", &dd).expect("default_decision");
        assert_eq!(
            dd_rec.attrs.get("chosen").and_then(Value::as_str),
            Some("8")
        );
        assert_eq!(
            dd_rec.attrs.get("outcome").and_then(Value::as_str),
            Some("comfortable")
        );

        let mut cmd = serde_json::Map::new();
        cmd.insert("verb".into(), json!("doctor"));
        cmd.insert("exit_class".into(), json!("success"));
        cmd.insert("duration_bucket".into(), json!("lt1s"));
        let cmd_rec = redact_event("command_usage", &cmd).expect("command_usage");
        assert_eq!(
            cmd_rec.attrs.get("verb").and_then(Value::as_str),
            Some("extras")
        );

        let mut har = serde_json::Map::new();
        har.insert("tool_call_kind".into(), json!("exec"));
        har.insert("mode".into(), json!("agent"));
        let har_rec = redact_event("harness_usage", &har).expect("harness_usage");
        assert_eq!(
            har_rec.attrs.get("tool_call_kind").and_then(Value::as_str),
            Some("run")
        );
        assert_eq!(
            har_rec.attrs.get("mode").and_then(Value::as_str),
            Some("auto")
        );

        let mut ed = serde_json::Map::new();
        ed.insert("op_type".into(), json!("structured_edit"));
        ed.insert("file_kind".into(), json!("html"));
        ed.insert("size_bucket".into(), json!("512b_to_4k"));
        let ed_rec = redact_event("edit_pattern", &ed).expect("edit_pattern");
        assert_eq!(
            ed_rec.attrs.get("op_type").and_then(Value::as_str),
            Some("replace")
        );
        assert_eq!(
            ed_rec.attrs.get("file_kind").and_then(Value::as_str),
            Some("other")
        );
        assert_eq!(
            ed_rec.attrs.get("size_bucket").and_then(Value::as_str),
            Some("10_to_50_lines")
        );

        let mut es = serde_json::Map::new();
        es.insert("error_class".into(), json!("tool_envelope_error"));
        es.insert("subsystem".into(), json!("mcp"));
        es.insert("recoverable".into(), json!(false));
        let es_rec = redact_event("error_surface", &es).expect("error_surface");
        assert_eq!(
            es_rec.attrs.get("error_class").and_then(Value::as_str),
            Some("internal")
        );
        assert_eq!(
            es_rec.attrs.get("subsystem").and_then(Value::as_str),
            Some("tool_dispatch")
        );
    }
}
