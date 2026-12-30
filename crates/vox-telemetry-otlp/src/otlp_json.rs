use crate::redact::RedactedRecord;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;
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

fn normalize_os(raw: &str) -> String {
    match raw {
        "macos" => "macos".into(),
        "linux" => "linux".into(),
        "windows" => "windows".into(),
        _ => "other".into(),
    }
}

fn normalize_arch(raw: &str) -> String {
    match raw {
        "aarch64" => "aarch64".into(),
        "x86_64" => "x86_64".into(),
        _ => "other".into(),
    }
}

fn normalize_surface(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "cli" => "cli".into(),
        "axis_gui" | "gui" | "axis" => "axis_gui".into(),
        "daemon" | "orchestrator-d" => "daemon".into(),
        "mcp" => "mcp".into(),
        "ci" => "ci".into(),
        _ => "unknown".into(),
    }
}

fn detect_version_channel() -> String {
    if std::env::var_os("CI").is_some() {
        "ci".into()
    } else if cfg!(debug_assertions) {
        "dev".into()
    } else {
        "release".into()
    }
}

/// Validated cohort resource envelope stamped onto every spooled OTLP event (`WIRE-03`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryResourceContext {
    pub install_id: String,
    pub surface: String,
    pub os: String,
    pub arch: String,
    pub version: String,
    pub version_channel: String,
    pub account_subject_id: Option<String>,
}

impl TelemetryResourceContext {
    #[must_use]
    pub fn detect(install_id: &str, surface: &str, account_subject_id: Option<String>) -> Self {
        let sub = account_subject_id
            .map(|s| s.trim().to_string())
            .filter(|s| {
                s.len() == 37
                    && s.starts_with("tsub_")
                    && s[5..]
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            });
        Self {
            install_id: normalize_install_id(install_id),
            surface: normalize_surface(surface),
            os: normalize_os(std::env::consts::OS),
            arch: normalize_arch(std::env::consts::ARCH),
            version: env!("CARGO_PKG_VERSION").to_string(),
            version_channel: detect_version_channel(),
            account_subject_id: sub,
        }
    }

    fn to_attributes_json(&self) -> Vec<Value> {
        let mut attrs = vec![
            json!({ "key": "service.name", "value": { "stringValue": "vox" } }),
            json!({ "key": "vox.install_id", "value": { "stringValue": self.install_id } }),
            json!({ "key": "vox.surface", "value": { "stringValue": self.surface } }),
            json!({ "key": "vox.os", "value": { "stringValue": self.os } }),
            json!({ "key": "vox.arch", "value": { "stringValue": self.arch } }),
            json!({ "key": "vox.version", "value": { "stringValue": self.version } }),
            json!({ "key": "vox.version_channel", "value": { "stringValue": self.version_channel } }),
        ];
        if let Some(ref sub) = self.account_subject_id {
            attrs.push(json!({ "key": "vox.account_subject_id", "value": { "stringValue": sub } }));
        }
        attrs
    }
}

/// Encode a `RedactedRecord` with full cohort resource envelope and unique `vox.record_id`.
pub fn to_otlp_log_with_resource(
    rec: &RedactedRecord,
    ctx: &TelemetryResourceContext,
    record_id: Option<Uuid>,
) -> Value {
    let mut attrs: Vec<Value> = rec
        .attrs
        .iter()
        .map(|(k, v)| {
            json!({
                "key": k,
                "value": scalar_to_any_value(v),
            })
        })
        .collect();
    let rid = record_id.unwrap_or_else(Uuid::new_v4);
    attrs.push(json!({
        "key": "vox.record_id",
        "value": { "stringValue": rid.to_string() },
    }));

    json!({
        "resourceLogs": [{
            "resource": {
                "attributes": ctx.to_attributes_json()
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

/// Encode a `RedactedRecord` into an OTLP/HTTP logs JSON envelope using default CLI resource metadata.
pub fn to_otlp_log(rec: &RedactedRecord, install_id: &str) -> Value {
    let ctx = TelemetryResourceContext::detect(install_id, "cli", None);
    to_otlp_log_with_resource(rec, &ctx, None)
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

fn extract_canonical_resource_attrs(rl: &Value) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(attrs) = rl.pointer("/resource/attributes").and_then(Value::as_array) {
        for attr in attrs {
            let Some(k) = attr.get("key").and_then(Value::as_str) else {
                continue;
            };
            let Some(val) = attr.pointer("/value/stringValue").and_then(Value::as_str) else {
                continue;
            };
            if k == "vox.install_id" {
                map.insert(k.to_string(), normalize_install_id(val));
            } else {
                map.insert(k.to_string(), val.to_string());
            }
        }
    }
    map
}

/// Merge multiple OTLP/HTTP log envelopes into batched `resourceLogs`, grouping records by
/// their exact canonical `resource.attributes` tuple so cohort attributes (`vox.surface`,
/// `vox.os`, `vox.arch`, `vox.version`, `vox.version_channel`, `vox.account_subject_id`) are
/// never stripped or conflated across surfaces or accounts (`WIRE-03`).
pub fn merge_otlp_log_batch(envelopes: &[Value]) -> Value {
    let mut groups: BTreeMap<BTreeMap<String, String>, Vec<Value>> = BTreeMap::new();

    for env in envelopes {
        if let Some(res_logs) = env.get("resourceLogs").and_then(Value::as_array) {
            for rl in res_logs {
                let mut res_attrs = extract_canonical_resource_attrs(rl);
                res_attrs
                    .entry("vox.install_id".to_string())
                    .or_insert_with(|| normalize_install_id("anonymous"));
                let entry = groups.entry(res_attrs).or_default();
                if let Some(scope_logs) = rl.get("scopeLogs").and_then(Value::as_array) {
                    for sl in scope_logs {
                        if let Some(records) = sl.get("logRecords").and_then(Value::as_array) {
                            entry.extend(records.iter().cloned());
                        }
                    }
                }
            }
        } else {
            let mut default_attrs = BTreeMap::new();
            default_attrs.insert(
                "vox.install_id".to_string(),
                normalize_install_id("anonymous"),
            );
            groups.entry(default_attrs).or_default().push(env.clone());
        }
    }

    let resource_logs: Vec<Value> = groups
        .into_iter()
        .map(|(res_attrs, records)| {
            let attrs_json: Vec<Value> = res_attrs
                .into_iter()
                .map(|(k, v)| json!({ "key": k, "value": { "stringValue": v } }))
                .collect();
            json!({
                "resource": {
                    "attributes": attrs_json
                },
                "scopeLogs": [{
                    "scope": { "name": "vox-telemetry-otlp" },
                    "logRecords": records
                }]
            })
        })
        .collect();

    json!({
        "resourceLogs": resource_logs
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_attr<'a>(attrs: &'a [Value], key: &str) -> Option<&'a str> {
        attrs
            .iter()
            .find(|a| a.get("key").and_then(Value::as_str) == Some(key))
            .and_then(|a| a.pointer("/value/stringValue"))
            .and_then(Value::as_str)
    }

    #[test]
    fn test_install_id_normalized_in_to_otlp_log() {
        let rec = RedactedRecord {
            event_name: "vox.test".into(),
            attrs: serde_json::Map::new(),
        };
        let uuid = "123e4567-e89b-12d3-a456-426614174000";
        let log = to_otlp_log(&rec, uuid);
        let attrs = log
            .pointer("/resourceLogs/0/resource/attributes")
            .and_then(Value::as_array)
            .unwrap();
        let id_val = find_attr(attrs, "vox.install_id").unwrap();
        assert_eq!(id_val.len(), 64);
        assert!(is_64_lower_hex(id_val));
        assert_eq!(find_attr(attrs, "vox.surface"), Some("cli"));
        assert!(find_attr(attrs, "vox.os").is_some());
        assert!(find_attr(attrs, "vox.arch").is_some());
        assert!(find_attr(attrs, "vox.version").is_some());
        assert!(find_attr(attrs, "vox.version_channel").is_some());

        let log_attrs = log
            .pointer("/resourceLogs/0/scopeLogs/0/logRecords/0/attributes")
            .and_then(Value::as_array)
            .unwrap();
        let record_id = find_attr(log_attrs, "vox.record_id").unwrap();
        assert!(Uuid::parse_str(record_id).is_ok());

        let hex64 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let log2 = to_otlp_log(&rec, hex64);
        let attrs2 = log2
            .pointer("/resourceLogs/0/resource/attributes")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(find_attr(attrs2, "vox.install_id"), Some(hex64));
    }

    #[test]
    fn test_merge_otlp_log_batch_groups_by_resource_and_preserves_attrs() {
        let rec_a = RedactedRecord {
            event_name: "vox.command".into(),
            attrs: serde_json::Map::new(),
        };
        let rec_b = RedactedRecord {
            event_name: "vox.axis_usage".into(),
            attrs: serde_json::Map::new(),
        };
        let ctx_cli = TelemetryResourceContext::detect(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "cli",
            None,
        );
        let ctx_axis = TelemetryResourceContext::detect(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "axis_gui",
            Some("tsub_0123456789abcdef0123456789abcdef".into()),
        );
        let env1 = to_otlp_log_with_resource(&rec_a, &ctx_cli, None);
        let env2 = to_otlp_log_with_resource(&rec_b, &ctx_axis, None);
        let env3 = to_otlp_log_with_resource(&rec_a, &ctx_cli, None);

        let merged = merge_otlp_log_batch(&[env1, env2, env3]);
        let rls = merged["resourceLogs"].as_array().unwrap();
        assert_eq!(
            rls.len(),
            2,
            "must emit separate resourceLogs per distinct surface/account"
        );

        let mut saw_cli = false;
        let mut saw_axis = false;
        for rl in rls {
            let attrs = rl
                .pointer("/resource/attributes")
                .and_then(Value::as_array)
                .unwrap();
            let count = rl
                .pointer("/scopeLogs/0/logRecords")
                .and_then(Value::as_array)
                .unwrap()
                .len();
            match find_attr(attrs, "vox.surface") {
                Some("cli") => {
                    assert_eq!(count, 2);
                    assert!(find_attr(attrs, "vox.account_subject_id").is_none());
                    saw_cli = true;
                }
                Some("axis_gui") => {
                    assert_eq!(count, 1);
                    assert_eq!(
                        find_attr(attrs, "vox.account_subject_id"),
                        Some("tsub_0123456789abcdef0123456789abcdef")
                    );
                    saw_axis = true;
                }
                other => panic!("unexpected surface: {other:?}"),
            }
        }
        assert!(saw_cli && saw_axis);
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
        let attrs = merged
            .pointer("/resourceLogs/0/resource/attributes")
            .and_then(Value::as_array)
            .unwrap();
        let id_val = find_attr(attrs, "vox.install_id").unwrap();
        assert_eq!(id_val.len(), 64);
        assert!(is_64_lower_hex(id_val));
        assert_ne!(id_val, uuid);
    }
}
