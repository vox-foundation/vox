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

fn normalize_enum_alias(field_name: &str, raw: &str) -> String {
    if field_name == "provider" {
        match raw {
            "gemini" | "google_direct" | "google-direct" => "google".to_string(),
            "vox_local" | "vox-local" | "vox" | "mens" => "voxlocal".to_string(),
            "populimesh" | "populi_mesh" => "populi".to_string(),
            other => other.to_string(),
        }
    } else {
        raw.to_string()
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
            let normalized = normalize_enum_alias(k, raw_s);
            if let Some(allowed) = &rule.allowed {
                if !allowed.is_empty() && !allowed.contains(&normalized) {
                    // Out-of-taxonomy string -> omit field
                    continue;
                }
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
}
