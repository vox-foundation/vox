//! Schema and additive migration contract tests for `vox.trace_event.v1` (`TRACE-01`).

use serde_json::{Value, json};
use std::collections::BTreeMap;
use vox_db::{DbConfig, TraceEventWrite, VoxDb};

fn schema_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/telemetry/trace-event.v1.schema.json")
}

#[test]
fn trace_event_schema_declares_additive_contract_and_expected_events() {
    let raw = std::fs::read_to_string(schema_path()).expect("read trace-event.v1.schema.json");
    let schema: Value = serde_json::from_str(&raw).expect("valid schema JSON");

    assert_eq!(schema["additionalProperties"], json!(true));
    assert_eq!(
        schema["properties"]["payload"]["additionalProperties"],
        json!(true)
    );

    let events = schema["properties"]["event_type"]["enum"]
        .as_array()
        .expect("event_type enum");
    for expected in [
        "user_msg",
        "llm_request",
        "llm_response",
        "tool_call",
        "tool_result",
        "harness_intervention",
        "compacted",
        "label",
        "turn_end",
    ] {
        assert!(
            events.iter().any(|v| v.as_str() == Some(expected)),
            "missing event_type '{expected}' in schema: {events:?}"
        );
    }

    let props = schema["properties"].as_object().expect("properties object");
    for col in [
        "turn_id",
        "trace_id",
        "seq",
        "schema_version",
        "redaction_version",
        "consent_tier",
        "actor",
        "parent_event_id",
    ] {
        assert!(props.contains_key(col), "schema missing column '{col}'");
    }
}

#[tokio::test]
async fn agent_session_events_and_operations_add_only_nullable_columns() {
    let db = VoxDb::connect(DbConfig::Memory).await.expect("connect");

    let mut cols: BTreeMap<String, i64> = BTreeMap::new();
    let mut rows = db
        .connection()
        .query("PRAGMA table_info(agent_session_events)", ())
        .await
        .expect("pragma");
    while let Some(row) = rows.next().await.expect("next row") {
        let name: String = row.get(1).expect("col name");
        let notnull: i64 = row.get(3).expect("notnull");
        cols.insert(name, notnull);
    }

    for added in [
        "turn_id",
        "trace_id",
        "seq",
        "schema_version",
        "redaction_version",
        "consent_tier",
        "actor",
        "parent_event_id",
    ] {
        let nn = cols
            .get(added)
            .unwrap_or_else(|| panic!("missing column agent_session_events.{added}"));
        assert_eq!(*nn, 0, "added column '{added}' must be nullable");
    }

    let mut op_cols: BTreeMap<String, i64> = BTreeMap::new();
    let mut op_rows = db
        .connection()
        .query("PRAGMA table_info(agent_operations)", ())
        .await
        .expect("pragma ops");
    while let Some(row) = op_rows.next().await.expect("next row") {
        let name: String = row.get(1).expect("col name");
        let notnull: i64 = row.get(3).expect("notnull");
        op_cols.insert(name, notnull);
    }
    for added in ["turn_id", "tool_call_id"] {
        let nn = op_cols
            .get(added)
            .unwrap_or_else(|| panic!("missing column agent_operations.{added}"));
        assert_eq!(*nn, 0, "added column '{added}' must be nullable");
    }
}

#[tokio::test]
async fn unknown_payload_keys_round_trip_and_delete_clears_session() {
    let db = VoxDb::connect(DbConfig::Memory).await.expect("connect");
    let unknown_payload = json!({
        "prompt": "hello",
        "future_unknown_field": { "nested": [1, "two", true] },
        "extra_tag": "preserve-me"
    })
    .to_string();

    let id = db
        .append_trace_event(&TraceEventWrite {
            session_id: "sess-rt-1",
            event_type: "user_msg",
            payload_json: &unknown_payload,
            turn_id: Some("turn-1"),
            trace_id: Some("trace-1"),
            seq: Some(0),
            schema_version: Some("vox.trace_event.v1"),
            redaction_version: Some("vox-redact-v2"),
            consent_tier: Some("S2_local_training_opt_in"),
            actor: Some("user"),
            parent_event_id: None,
        })
        .await
        .expect("append trace event");

    let op_id = db
        .record_operation_linked(
            Some("sess-rt-1"),
            Some("0"),
            "vox_git_status",
            "{}",
            Some("ok"),
            5,
            false,
            Some("turn-1"),
            Some("call-1"),
        )
        .await
        .expect("record linked op");
    assert!(op_id > 0);

    let loaded = db
        .load_trace_events_for_session("sess-rt-1")
        .await
        .expect("load events");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].id, id);
    assert_eq!(loaded[0].turn_id.as_deref(), Some("turn-1"));
    assert_eq!(loaded[0].trace_id.as_deref(), Some("trace-1"));
    assert_eq!(loaded[0].seq, Some(0));
    assert_eq!(
        loaded[0].schema_version.as_deref(),
        Some("vox.trace_event.v1")
    );
    let parsed: Value = serde_json::from_str(&loaded[0].payload_json).expect("parse payload");
    assert_eq!(parsed["future_unknown_field"]["nested"][1], json!("two"));
    assert_eq!(parsed["extra_tag"], json!("preserve-me"));

    let (ev_del, op_del) = db
        .delete_trace_events_for_session("sess-rt-1")
        .await
        .expect("delete session");
    assert_eq!(ev_del, 1);
    assert_eq!(op_del, 1);
    assert!(
        db.load_trace_events_for_session("sess-rt-1")
            .await
            .expect("empty")
            .is_empty()
    );
}

#[tokio::test]
async fn pre_v100_database_upgrades_additively_without_data_loss() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("legacy_v99.db");
    let db_path_str = db_path.to_string_lossy().to_string();

    {
        let db = VoxDb::connect(DbConfig::local(db_path_str.clone()))
            .await
            .expect("init db");
        db.connection()
            .execute_batch(
                "DROP INDEX IF EXISTS idx_agent_session_events_turn;
                 DROP TABLE agent_session_events;
                 CREATE TABLE agent_session_events (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     session_id TEXT NOT NULL,
                     event_type TEXT NOT NULL,
                     payload_json TEXT NOT NULL,
                     created_at_ms INTEGER NOT NULL
                 );
                 INSERT INTO agent_session_events (session_id, event_type, payload_json, created_at_ms)
                 VALUES ('legacy-s', 'compacted', '{\"ok\":true}', 12345);
                 DROP TABLE agent_operations;
                 CREATE TABLE agent_operations (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     ts_ms INTEGER NOT NULL,
                     session_id TEXT,
                     agent_id TEXT,
                     tool_name TEXT NOT NULL,
                     args_redacted TEXT NOT NULL,
                     result_redacted TEXT,
                     duration_ms INTEGER,
                     is_error INTEGER NOT NULL DEFAULT 0
                 );
                 UPDATE schema_version SET version = 99;",
            )
            .await
            .expect("seed legacy v99 tables");
    }

    let upgraded = VoxDb::connect(DbConfig::local(db_path_str))
        .await
        .expect("upgrade to v100 must succeed");
    let loaded = upgraded
        .load_trace_events_for_session("legacy-s")
        .await
        .expect("legacy row preserved");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].event_type, "compacted");
    assert_eq!(loaded[0].turn_id, None);
    assert_eq!(loaded[0].schema_version, None);
}
