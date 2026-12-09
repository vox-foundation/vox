//! Background thread that persists training/run telemetry to VoxDB.
//!
//! Ported verbatim from vox-populi (SP3 sub-batch C).

use crate::candle_qlora_train::db_event::TrainingDbEvent;
use std::time::Duration;
use vox_db::{DbConnectSurface, VoxDb, connect_workspace_journey_optional};

/// Maximum events drained in a single burst before writing and releasing DB lock.
const MAX_BURST_EVENTS: usize = 64;

/// Bounded retry delays for opening VoxDb during training burst flush.
const DB_CONNECT_RETRY_BACKOFF: [Duration; 3] = [
    Duration::from_millis(100),
    Duration::from_millis(300),
    Duration::from_millis(750),
];

async fn connect_db_with_retry() -> Option<VoxDb> {
    for delay in DB_CONNECT_RETRY_BACKOFF {
        if let Some(db) =
            connect_workspace_journey_optional(DbConnectSurface::MensTraining, true).await
        {
            return Some(db);
        }
        tokio::time::sleep(delay).await;
    }
    connect_workspace_journey_optional(DbConnectSurface::MensTraining, false).await
}

async fn flush_events_batch(db: &VoxDb, batch: &[TrainingDbEvent]) {
    for evt in batch {
        match evt {
            TrainingDbEvent::Start {
                run_id,
                adapter_tag,
                model_name,
                output_dir,
                data_dir,
                planned_steps,
            } => {
                let params = vox_db::training_run::TrainingRunStartParams {
                    run_id: run_id.clone(),
                    adapter_tag: adapter_tag.clone(),
                    model_name: model_name.clone(),
                    output_dir: output_dir.clone(),
                    data_dir: data_dir.clone(),
                    planned_steps: *planned_steps,
                };
                if let Err(e) = db.record_training_run_start(&params).await {
                    tracing::warn!(run_id = %run_id, error = %e, "VoxDB record_training_run_start failed");
                }
                if let Err(e) = db
                    .record_training_event(
                        run_id,
                        "train_start",
                        serde_json::json!({ "run_id": run_id }),
                    )
                    .await
                {
                    tracing::warn!(run_id = %run_id, error = %e, "VoxDB record_training_event(train_start) failed");
                }
            }
            TrainingDbEvent::Checkpoint {
                run_id,
                epoch,
                global_step,
                last_loss,
                adapter_path,
            } => {
                let _ = db
                    .update_training_checkpoint(
                        run_id,
                        *epoch,
                        *global_step,
                        *last_loss,
                        Some(adapter_path),
                    )
                    .await;
                let _ = db
                    .record_training_checkpoint(run_id, *epoch, *global_step, adapter_path)
                    .await;
            }
            TrainingDbEvent::EpochSummary {
                run_id,
                epoch,
                global_step,
                avg_loss,
                avg_val_loss,
                val_steps,
            } => {
                let _ = db
                    .record_training_event(
                        run_id,
                        "epoch_summary",
                        serde_json::json!({
                            "epoch": epoch,
                            "global_step": global_step,
                            "avg_loss": avg_loss,
                            "avg_val_loss": avg_val_loss,
                            "val_steps": val_steps
                        }),
                    )
                    .await;
            }
            TrainingDbEvent::Complete {
                run_id,
                global_step,
                adapter_path,
            } => {
                let _ = db
                    .mark_training_complete(run_id, *global_step, Some(adapter_path))
                    .await;
                let _ = db
                    .record_training_event(
                        run_id,
                        "train_complete",
                        serde_json::json!({ "global_step": global_step }),
                    )
                    .await;
            }
            TrainingDbEvent::Failed {
                run_id,
                global_step,
            } => {
                let _ = db.mark_training_failed(run_id, *global_step).await;
                let _ = db
                    .record_training_event(
                        run_id,
                        "train_failed",
                        serde_json::json!({ "global_step": global_step }),
                    )
                    .await;
            }
            TrainingDbEvent::GrpoStep {
                run_id,
                step,
                mean_reward,
                policy_loss,
                clip_fraction,
                parse_rate,
            } => {
                let _ = db
                    .insert_grpo_step(
                        run_id,
                        *step,
                        *mean_reward,
                        *policy_loss,
                        *clip_fraction,
                        *parse_rate,
                    )
                    .await;
            }
        }
    }
}

/// Spawn the dedicated DB writer thread.
pub fn spawn_training_db_writer(
    run_id: String,
) -> tokio::sync::mpsc::UnboundedSender<TrainingDbEvent> {
    let (db_tx, mut db_rx) = tokio::sync::mpsc::unbounded_channel::<TrainingDbEvent>();

    let db_run_id = run_id.clone();
    let spawn_result = std::thread::Builder::new()
        .name("vox-ml-cli-voxdb".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::warn!(
                        run_id = %db_run_id,
                        error = %e,
                        "VoxDB unavailable — training telemetry will not be persisted (failed to start DB writer runtime)"
                    );
                    return;
                }
            };
            rt.block_on(async move {
                let mut batch = Vec::with_capacity(MAX_BURST_EVENTS);
                loop {
                    let Some(first_evt) = db_rx.recv().await else {
                        break;
                    };
                    batch.push(first_evt);
                    while batch.len() < MAX_BURST_EVENTS {
                        match db_rx.try_recv() {
                            Ok(next_evt) => batch.push(next_evt),
                            Err(_) => break,
                        }
                    }

                    if let Some(db) = connect_db_with_retry().await {
                        flush_events_batch(&db, &batch).await;
                        // Drop DB immediately so file lock is released across idle waits
                        drop(db);
                    } else {
                        tracing::warn!(
                            run_id = %db_run_id,
                            dropped_events = batch.len(),
                            "VoxDB unavailable after retries — discarded training event batch"
                        );
                    }
                    batch.clear();
                }
            });
        });

    if let Err(e) = spawn_result {
        tracing::warn!(
            run_id = %run_id,
            error = %e,
            "VoxDB unavailable — training telemetry will not be persisted (DB writer thread spawn failed)"
        );
    }

    db_tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_SERIAL_COUNTER: AtomicUsize = AtomicUsize::new(1);

    #[tokio::test]
    #[allow(unsafe_code)]
    async fn spawn_training_db_writer_flushes_events_and_releases_lock() {
        let temp = tempfile::tempdir().expect("tempdir");
        let db_file = temp.path().join(format!(
            "test_vox_{}.db",
            TEST_SERIAL_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));

        // Point VOX_DB_PATH to isolated sqlite file
        unsafe {
            std::env::set_var("VOX_DB_PATH", db_file.to_str().unwrap());
        }

        let run_id = format!(
            "run_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        let writer_tx = spawn_training_db_writer(run_id.clone());

        // Send start event
        writer_tx
            .send(TrainingDbEvent::Start {
                run_id: run_id.clone(),
                adapter_tag: Some("lora-test".into()),
                model_name: Some("test-model".into()),
                output_dir: temp.path().to_string_lossy().into(),
                data_dir: temp.path().to_string_lossy().into(),
                planned_steps: Some(10),
            })
            .expect("send start event");

        // Give background writer thread a moment to connect, write, and drop connection
        tokio::time::sleep(Duration::from_millis(400)).await;

        // While spawn_training_db_writer is alive and waiting on db_rx, verify a second connection succeeds immediately
        let direct_db =
            vox_db::connect_workspace_journey_optional(DbConnectSurface::MensTraining, true)
                .await
                .expect("second connection should succeed immediately while db_writer is idle");

        // Verify the event was persisted
        let record = direct_db
            .get_training_run(&run_id)
            .await
            .expect("query training run")
            .expect("training run record exists");
        assert_eq!(record.run_id, run_id);
        assert_eq!(record.adapter_tag.as_deref(), Some("lora-test"));
        assert_eq!(record.planned_steps, Some(10));

        drop(direct_db);

        // Send checkpoint event
        writer_tx
            .send(TrainingDbEvent::Checkpoint {
                run_id: run_id.clone(),
                epoch: 1,
                global_step: 5,
                last_loss: Some(0.42),
                adapter_path: "checkpoint-5".into(),
            })
            .expect("send checkpoint event");

        tokio::time::sleep(Duration::from_millis(400)).await;

        // Verify direct_db can connect again and sees updated checkpoint
        let direct_db2 =
            vox_db::connect_workspace_journey_optional(DbConnectSurface::MensTraining, true)
                .await
                .expect("third connection should succeed");
        let record2 = direct_db2
            .get_training_run(&run_id)
            .await
            .expect("query updated training run")
            .expect("updated record exists");
        assert_eq!(record2.global_step, 5);
        drop(direct_db2);

        // Close writer channel
        drop(writer_tx);

        unsafe {
            std::env::remove_var("VOX_DB_PATH");
        }
    }
}
