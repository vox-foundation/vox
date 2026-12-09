use crate::redact::RedactedRecord;
use serde_json::{Value, json};
use vox_crypto::{hex_encode, secure_hash};

fn is_64_lower_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn normalize_install_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if is_64_lower_hex(trimmed) {
        trimmed.to_string()
    } else {
        hex_encode(&secure_hash(trimmed.as_bytes()))
    }
}

/// Encode a `RedactedRecord` into an OTLP/HTTP logs JSON envelope.
///
/// The envelope is a minimal `resourceLogs` wrapper compatible with the OTLP/HTTP
/// logs JSON framing (`Content-Type: application/json`). No `opentelemetry` SDK
/// is used — we hand-encode the stable format with `serde_json` to avoid pulling
/// the `logs` feature into the workspace-wide 0.29 otel pin.
///
/// `install_id` is normalized to 64 lowercase hex chars and added to `resource.attributes`
/// so the server can group events by installation.
pub fn to_otlp_log(rec: &RedactedRecord, install_id: &str) -> Value {
    let norm_install_id = normalize_install_id(install_id);
    // Build attribute key-value pairs from the redacted record.
    let attrs: Vec<Value> = rec
        .attrs
        .iter()
        .map(|(k, v)| {
            json!({
                "key": k,
                "value": scalar_to_any_value(v),
            })
        })
        .collect();

    json!({
        "resourceLogs": [{
            "resource": {
                "attributes": [
                    { "key": "vox.install_id", "value": { "stringValue": norm_install_id } }
                ]
            },
            "scopeLogs": [{
                "scope": { "name": "vox-telemetry-otlp" },
                "logRecords": [{
                    "body": { "stringValue": rec.event_name },
                    "attributes": attrs,
                    "severityText": "INFO",
                    "severityNumber": 9
                }]
            }]
        }]
    })
}

fn scalar_to_any_value(v: &Value) -> Value {
    match v {
        Value::String(s) => json!({ "stringValue": s }),
        Value::Bool(b) => json!({ "boolValue": b }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                json!({ "intValue": i.to_string() })
            } else if let Some(f) = n.as_f64() {
                json!({ "doubleValue": f })
            } else {
                json!({ "stringValue": n.to_string() })
            }
        }
        // Arrays and objects must not reach here (filtered by redact_event).
        _ => json!({ "stringValue": v.to_string() }),
    }
}

/// Merge multiple OTLP/HTTP log envelopes (or individual `logRecords`) into a single batched
/// `resourceLogs` envelope (up to `batch.len()` records) so the uploader sends at most 1 HTTP POST
/// per batch instead of `N` sequential requests (`TELEM-03`).
pub fn merge_otlp_log_batch(envelopes: &[Value]) -> Value {
    let mut install_id = "anonymous".to_string();
    let mut merged_records: Vec<Value> = Vec::new();

    for env in envelopes {
        if let Some(res_logs) = env.get("resourceLogs").and_then(Value::as_array) {
            for rl in res_logs {
                if let Some(attrs) = rl.pointer("/resource/attributes").and_then(Value::as_array) {
                    for attr in attrs {
                        if attr.get("key").and_then(Value::as_str) == Some("vox.install_id")
                            && let Some(id) =
                                attr.pointer("/value/stringValue").and_then(Value::as_str)
                        {
                            install_id = normalize_install_id(id);
                        }
                    }
                }
                if let Some(scope_logs) = rl.get("scopeLogs").and_then(Value::as_array) {
                    for sl in scope_logs {
                        if let Some(records) = sl.get("logRecords").and_then(Value::as_array) {
                            merged_records.extend(records.iter().cloned());
                        }
                    }
                }
            }
        } else {
            merged_records.push(env.clone());
        }
    }

    let final_install_id = normalize_install_id(&install_id);

    json!({
        "resourceLogs": [{
            "resource": {
                "attributes": [
                    { "key": "vox.install_id", "value": { "stringValue": final_install_id } }
                ]
            },
            "scopeLogs": [{
                "scope": { "name": "vox-telemetry-otlp" },
                "logRecords": merged_records
            }]
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_install_id_normalized_in_to_otlp_log() {
        let rec = RedactedRecord {
            event_name: "vox.test".into(),
            attrs: serde_json::Map::new(),
        };
        // UUID input (36 chars)
        let uuid = "123e4567-e89b-12d3-a456-426614174000";
        let log = to_otlp_log(&rec, uuid);
        let id_val = log
            .pointer("/resourceLogs/0/resource/attributes/0/value/stringValue")
            .unwrap()
            .as_str()
            .unwrap();
        assert_eq!(id_val.len(), 64);
        assert!(is_64_lower_hex(id_val));

        // Already 64 lower hex
        let hex64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let log2 = to_otlp_log(&rec, hex64);
        let id_val2 = log2
            .pointer("/resourceLogs/0/resource/attributes/0/value/stringValue")
            .unwrap()
            .as_str()
            .unwrap();
        assert_eq!(id_val2, hex64);
    }

    #[test]
    fn test_merge_otlp_log_batch_rewrites_legacy_uuid() {
        let uuid = "550e8400-e29b-41d4-a716-446655440000";
        let legacy_env = json!({
            "resourceLogs": [{
                "resource": {
                    "attributes": [
                        { "key": "vox.install_id", "value": { "stringValue": uuid } }
                    ]
                },
                "scopeLogs": [{
                    "scope": { "name": "vox-telemetry-otlp" },
                    "logRecords": [{
                        "body": { "stringValue": "vox.legacy" },
                        "attributes": [],
                        "severityText": "INFO",
                        "severityNumber": 9
                    }]
                }]
            }]
        });

        let merged = merge_otlp_log_batch(&[legacy_env]);
        let id_val = merged
            .pointer("/resourceLogs/0/resource/attributes/0/value/stringValue")
            .unwrap()
            .as_str()
            .unwrap();
        assert_eq!(id_val.len(), 64);
        assert!(is_64_lower_hex(id_val));
        assert_ne!(id_val, uuid);
    }
}
