//! Local training trace lifecycle CLI (`vox learner`).
//!
//! Covers `TRACE-05`: export and delete per-session `vox.trace_event.v1` rows
//! from local VoxDb storage without ever uploading trace payloads.

use std::io::Write;
use std::path::PathBuf;

use anyhow::Context;

/// Subcommands for `vox learner`.
#[derive(clap::Subcommand, Debug)]
pub enum LearnerCmd {
    /// Export redacted `vox.trace_event.v1` trace events for a session as JSONL.
    Export {
        /// Chat/orchestrator session identifier to export.
        #[arg(long)]
        session: String,
        /// Output JSONL file path (prints to stdout when omitted).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Delete all `vox.trace_event.v1` trace events for a session from local VoxDb.
    Delete {
        /// Chat/orchestrator session identifier to purge.
        #[arg(long)]
        session: String,
    },
}

/// Entrypoint for `vox learner`.
pub async fn run(cmd: LearnerCmd) -> anyhow::Result<()> {
    let db = crate::workspace_db::connect_cli_workspace_voxdb().await?;
    run_with_db(&db, cmd).await
}

async fn run_with_db(db: &vox_db::VoxDb, cmd: LearnerCmd) -> anyhow::Result<()> {
    match cmd {
        LearnerCmd::Export { session, out } => {
            let rows = db.load_trace_events_for_session(&session).await?;
            match out {
                Some(path) => {
                    if let Some(parent) = path.parent()
                        && !parent.as_os_str().is_empty()
                    {
                        std::fs::create_dir_all(parent).with_context(|| {
                            format!("failed to create parent directory {}", parent.display())
                        })?;
                    }
                    let mut file = std::fs::File::create(&path)
                        .with_context(|| format!("failed to create {}", path.display()))?;
                    write_trace_rows_jsonl(&rows, &mut file)?;
                    println!(
                        "{}",
                        serde_json::json!({
                            "session": session,
                            "exported": rows.len(),
                            "out": path.display().to_string(),
                        })
                    );
                }
                None => {
                    let stdout = std::io::stdout();
                    let mut lock = stdout.lock();
                    write_trace_rows_jsonl(&rows, &mut lock)?;
                }
            }
        }
        LearnerCmd::Delete { session } => {
            let deleted = db.delete_trace_events_for_session(&session).await?;
            println!(
                "{}",
                serde_json::json!({
                    "session": session,
                    "deleted": deleted,
                })
            );
        }
    }
    Ok(())
}

fn write_trace_rows_jsonl<W: Write>(
    rows: &[vox_db::TraceEventRow],
    writer: &mut W,
) -> anyhow::Result<()> {
    for row in rows {
        let payload = serde_json::from_str::<serde_json::Value>(&row.payload_json)
            .unwrap_or_else(|_| serde_json::Value::String(row.payload_json.clone()));
        let record = serde_json::json!({
            "id": row.id,
            "session_id": row.session_id,
            "event_type": row.event_type,
            "turn_id": row.turn_id,
            "trace_id": row.trace_id,
            "seq": row.seq,
            "schema_version": row.schema_version,
            "redaction_version": row.redaction_version,
            "consent_tier": row.consent_tier,
            "actor": row.actor,
            "parent_event_id": row.parent_event_id,
            "created_at_ms": row.created_at_ms,
            "payload": payload,
        });
        serde_json::to_writer(&mut *writer, &record)?;
        writer.write_all(b"\n")?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn export_writes_jsonl_and_delete_removes_only_target_session() {
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("open in-memory db");

        let e1 = db
            .append_trace_event(&vox_db::TraceEventWrite {
                session_id: "sess-a",
                event_type: "user_msg",
                payload_json: r#"{"content":"hello"}"#,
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
            .expect("append sess-a event 1");
        let _ = db
            .append_trace_event(&vox_db::TraceEventWrite {
                session_id: "sess-a",
                event_type: "turn_end",
                payload_json: r#"{"hit_iteration_limit":false}"#,
                turn_id: Some("turn-1"),
                trace_id: Some("trace-1"),
                seq: Some(1),
                schema_version: Some("vox.trace_event.v1"),
                redaction_version: Some("vox-redact-v2"),
                consent_tier: Some("S2_local_training_opt_in"),
                actor: Some("harness"),
                parent_event_id: Some(e1),
            })
            .await
            .expect("append sess-a event 2");
        let _ = db
            .append_trace_event(&vox_db::TraceEventWrite {
                session_id: "sess-b",
                event_type: "user_msg",
                payload_json: r#"{"content":"keep me"}"#,
                turn_id: Some("turn-2"),
                trace_id: Some("trace-2"),
                seq: Some(0),
                schema_version: Some("vox.trace_event.v1"),
                redaction_version: Some("vox-redact-v2"),
                consent_tier: Some("S2_local_training_opt_in"),
                actor: Some("user"),
                parent_event_id: None,
            })
            .await
            .expect("append sess-b event");

        let unique_out = std::env::temp_dir().join(format!(
            "vox_learner_export_test_{}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&unique_out);

        run_with_db(
            &db,
            LearnerCmd::Export {
                session: "sess-a".to_string(),
                out: Some(unique_out.clone()),
            },
        )
        .await
        .expect("export sess-a");

        let raw = std::fs::read_to_string(&unique_out).expect("read exported jsonl");
        let _ = std::fs::remove_file(&unique_out);

        let lines: Vec<&str> = raw.lines().collect();
        assert_eq!(lines.len(), 2, "expected 2 exported lines: {raw}");
        let row0: serde_json::Value = serde_json::from_str(lines[0]).expect("parse line 0");
        assert_eq!(row0["session_id"], "sess-a");
        assert_eq!(row0["event_type"], "user_msg");
        assert_eq!(row0["turn_id"], "turn-1");
        assert_eq!(row0["seq"], 0);
        assert_eq!(row0["schema_version"], "vox.trace_event.v1");
        assert_eq!(row0["payload"]["content"], "hello");

        run_with_db(
            &db,
            LearnerCmd::Delete {
                session: "sess-a".to_string(),
            },
        )
        .await
        .expect("delete sess-a");

        let remaining_a = db
            .load_trace_events_for_session("sess-a")
            .await
            .expect("load sess-a");
        assert!(
            remaining_a.is_empty(),
            "sess-a should have 0 remaining rows"
        );

        let remaining_b = db
            .load_trace_events_for_session("sess-b")
            .await
            .expect("load sess-b");
        assert_eq!(remaining_b.len(), 1, "sess-b must remain untouched");
    }
}
