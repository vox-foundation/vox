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
    /// Import third-party Claude Code / Antigravity transcripts (prompts, tool calls/results, and
    /// oracle outcomes only; vendor completions discarded) into local VoxDb `agent_session_events`.
    Import {
        /// Claude Code JSONL file or projects directory (`~/.claude/projects`).
        #[arg(long)]
        claude_code: Option<PathBuf>,
        /// Antigravity `transcript.jsonl` file or brain directory (`~/.gemini/antigravity/brain`).
        #[arg(long)]
        antigravity: Option<PathBuf>,
        /// Optional maximum transcript files per source directory.
        #[arg(long)]
        max_files: Option<usize>,
    },
    /// Run the pure deterministic session-log learner (`LEARN-01`..`LEARN-04`), enforce fail-closed
    /// firewalls, and seal a `TrainingRecordV2` snapshot in VoxDb.
    Run {
        /// Optional path to a versioned labeling policy YAML (defaults to contracts/mens/learner-labeling-policy.v1.yaml).
        #[arg(long)]
        policy: Option<PathBuf>,
        /// Optional JSONL trace file from `vox learner export` (defaults to all VoxDb `vox.trace_event.v1` rows).
        #[arg(long)]
        trace_jsonl: Option<PathBuf>,
        /// Workspace root used to load fail-closed held-out & salvage firewalls (defaults to `.`).
        #[arg(long)]
        repo_root: Option<PathBuf>,
        /// Optional output directory for `train_records_v2.jsonl`, `dpo_pairs.jsonl`, `eval_holdout.jsonl`, `snapshot.json`, and `admission_report.json`.
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// Optional logical snapshot identifier bound in VoxDb.
        #[arg(long)]
        snapshot_id: Option<String>,
    },
}

/// Entrypoint for `vox learner`.
pub async fn run(cmd: LearnerCmd) -> anyhow::Result<()> {
    let db = crate::workspace_db::connect_cli_workspace_voxdb().await?;
    run_with_db(&db, cmd).await
}

async fn resolve_payload_cas_refs(db: &vox_db::VoxDb, val: &mut serde_json::Value) {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(cas_hash) = map
                .get("cas_ref")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                && let Ok(bytes) = db.get(&cas_hash).await
                && let Ok(text) = String::from_utf8(bytes)
            {
                *val = serde_json::Value::String(text);
                return;
            }
            for v in map.values_mut() {
                Box::pin(resolve_payload_cas_refs(db, v)).await;
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                Box::pin(resolve_payload_cas_refs(db, v)).await;
            }
        }
        _ => {}
    }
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
        LearnerCmd::Import {
            claude_code,
            antigravity,
            max_files,
        } => {
            anyhow::ensure!(
                claude_code.is_some() || antigravity.is_some(),
                "specify at least one of --claude-code or --antigravity"
            );
            let mut events = Vec::new();
            let mut claude_code_events = 0usize;
            if let Some(cc_path) = claude_code.as_deref() {
                let cc = vox_corpus::corpus::learner::import_claude_code_path(cc_path, max_files)?;
                claude_code_events = cc.len();
                events.extend(cc);
            }
            let mut antigravity_events = 0usize;
            if let Some(ag_path) = antigravity.as_deref() {
                let ag = vox_corpus::corpus::learner::import_antigravity_path(ag_path, max_files)?;
                antigravity_events = ag.len();
                events.extend(ag);
            }
            let mut inserted = 0usize;
            for evt in &events {
                let payload_json = serde_json::to_string(&evt.payload)?;
                let write = vox_db::TraceEventWrite {
                    session_id: &evt.session_id,
                    event_type: &evt.event_type,
                    payload_json: &payload_json,
                    turn_id: evt.turn_id.as_deref(),
                    trace_id: evt.trace_id.as_deref(),
                    seq: evt.seq,
                    schema_version: evt.schema_version.as_deref(),
                    redaction_version: evt.redaction_version.as_deref(),
                    consent_tier: evt.consent_tier.as_deref(),
                    actor: evt.actor.as_deref(),
                    parent_event_id: evt.parent_event_id,
                };
                db.append_trace_event(&write).await?;
                inserted += 1;
            }
            println!(
                "{}",
                serde_json::json!({
                    "imported": inserted,
                    "claude_code_events": claude_code_events,
                    "antigravity_events": antigravity_events,
                })
            );
        }
        LearnerCmd::Run {
            policy,
            trace_jsonl,
            repo_root,
            out_dir,
            snapshot_id,
        } => {
            let labeling_policy = match policy.as_deref() {
                Some(p) => vox_corpus::corpus::learner::LearnerLabelingPolicy::load_from_yaml(p)?,
                None => vox_corpus::corpus::learner::LearnerLabelingPolicy::default(),
            };
            let mut events = match trace_jsonl.as_deref() {
                Some(path) => vox_corpus::corpus::learner::load_trace_events_jsonl(path)?,
                None => db
                    .load_all_trace_events()
                    .await?
                    .into_iter()
                    .map(vox_corpus::corpus::learner::RawTraceEvent::from)
                    .collect(),
            };
            for evt in &mut events {
                resolve_payload_cas_refs(db, &mut evt.payload).await;
            }

            let snap_id = snapshot_id.unwrap_or_else(|| {
                format!("vox_learner_{}", chrono::Utc::now().format("%Y%m%d_%H%M%S"))
            });
            let admission_cfg = vox_corpus::corpus::learner::AdmissionConfig {
                repo_root: repo_root.unwrap_or_else(|| PathBuf::from(".")),
                snapshot_id: snap_id.clone(),
                split: vox_corpus::dataset_snapshot::SplitPolicy {
                    train_fraction: 1.0 - labeling_policy.eval_rules.holdout_session_fraction,
                    eval_fraction: labeling_policy.eval_rules.holdout_session_fraction,
                    seed: 42,
                },
            };

            let out = vox_corpus::corpus::learner::run_learner_pipeline(
                &events,
                &labeling_policy,
                &admission_cfg,
            )?;

            let persisted_snapshot = vox_corpus::dataset_snapshot::persist_snapshot_to_db(
                db,
                &snap_id,
                &out.sealed.records,
                admission_cfg.split,
            )
            .await?;

            if let Some(dir) = out_dir.as_deref() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("creating learner out_dir {}", dir.display()))?;
                write_records_jsonl(&dir.join("train_records_v2.jsonl"), &out.sealed.records)?;
                write_records_jsonl(&dir.join("dpo_pairs.jsonl"), &out.sealed.dpo_records)?;
                write_records_jsonl(&dir.join("eval_holdout.jsonl"), &out.sealed.eval_records)?;
                std::fs::write(
                    dir.join("snapshot.json"),
                    serde_json::to_string_pretty(&persisted_snapshot)?,
                )?;
                std::fs::write(
                    dir.join("admission_report.json"),
                    serde_json::to_string_pretty(&out.sealed.report)?,
                )?;
            }

            println!(
                "{}",
                serde_json::json!({
                    "snapshot_id": persisted_snapshot.snapshot_id,
                    "trusty_uri": persisted_snapshot.trusty_uri,
                    "policy_version": labeling_policy.policy_version,
                    "episodes": out.episode_build.episodes.len(),
                    "episodes_digest": out.episode_build.episodes_digest,
                    "admitted_sft": out.sealed.report.admitted_sft,
                    "admitted_dpo": out.sealed.report.admitted_dpo,
                    "admitted_eval": out.sealed.report.admitted_eval,
                })
            );
        }
    }
    Ok(())
}

fn write_records_jsonl(
    path: &std::path::Path,
    records: &[vox_corpus::training::TrainingRecordV2],
) -> anyhow::Result<()> {
    let mut file = std::io::BufWriter::new(
        std::fs::File::create(path)
            .with_context(|| format!("failed to create {}", path.display()))?,
    );
    for rec in records {
        serde_json::to_writer(&mut file, rec)?;
        file.write_all(b"\n")?;
    }
    file.flush()?;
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

    #[tokio::test]
    async fn import_and_run_seals_snapshot_in_db_and_excludes_vendor_completions() {
        let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root")
            .to_path_buf();
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .expect("open in-memory db");

        let tmp = tempfile::tempdir().expect("tempdir");
        let cc_path = tmp.path().join("cc.jsonl");
        let canary = "VENDOR_COMPLETION_CANARY_XYZ";
        std::fs::write(
            &cc_path,
            format!(
                "{}\n{}\n{}\n",
                serde_json::json!({"type":"user","sessionId":"cc-cli-nonholdout-1","timestamp":"2026-12-01T10:00:00Z","message":{"role":"user","content":"Inspect unread A2A messages via vox_a2a_inbox"}}),
                serde_json::json!({"type":"assistant","sessionId":"cc-cli-nonholdout-1","timestamp":"2026-12-01T10:00:01Z","message":{"role":"assistant","content":[{"type":"text","text":canary},{"type":"tool_use","id":"tu_1","name":"vox_a2a_inbox","input":{}}]}}),
                serde_json::json!({"type":"user","sessionId":"cc-cli-nonholdout-1","timestamp":"2026-12-01T10:00:02Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu_1","is_error":false,"content":"test result: ok."}]}}),
            ),
        )
        .expect("write cc jsonl");

        run_with_db(
            &db,
            LearnerCmd::Import {
                claude_code: Some(cc_path),
                antigravity: None,
                max_files: Some(1),
            },
        )
        .await
        .expect("import claude code");

        let out_dir = tmp.path().join("learner_out");
        run_with_db(
            &db,
            LearnerCmd::Run {
                policy: None,
                trace_jsonl: None,
                repo_root: Some(repo_root),
                out_dir: Some(out_dir.clone()),
                snapshot_id: Some("cli_learner_snap_v1".to_string()),
            },
        )
        .await
        .expect("run learner");

        let (snap, recs) =
            vox_corpus::dataset_snapshot::load_snapshot_from_db(&db, "cli_learner_snap_v1")
                .await
                .expect("reload sealed snapshot from db");
        assert_eq!(snap.snapshot_id, "cli_learner_snap_v1");
        assert!(!recs.is_empty(), "expected >= 1 sealed TrainingRecordV2");
        for r in &recs {
            assert_eq!(r.provenance.origin, "live_session");
            assert!(!r.source_event_ids.is_empty());
            assert_eq!(r.policy_version.as_deref(), Some("2026-12-03.v1"));
            assert!(!r.response.contains(canary));
            assert!(!r.prompt.contains(canary));
        }
        assert!(out_dir.join("train_records_v2.jsonl").is_file());
        assert!(out_dir.join("admission_report.json").is_file());
    }
}
