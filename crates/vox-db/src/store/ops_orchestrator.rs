//! Orchestrator CRUD for [`crate::VoxDb`] (Arca / Turso).
//! Contains methods for distributed locks and heartbeats.

use turso::params;

use crate::store::types::StoreError;

impl crate::VoxDb {
    // ── Distributed Locks (distributed_locks) ────────────────────────────────

    /// Acquire or refresh a distributed lease lock.
    ///
    /// Uses a single upsert with a `WHERE` guard on the conflict branch so an active foreign holder
    /// cannot be overwritten. After the upsert, ownership is verified by reading the live row.
    /// `fence_token` is monotonic per `(lock_key, repository_id)` (max + 1), including refreshes
    /// by the same node.
    ///
    /// Returns `Ok(Ok(fence_token))` when this node holds a non-expired lease, `Ok(Err(holder))`
    /// when another node holds it, or `Err` on database failure.
    ///
    /// When [`crate::DbCircuitBreaker`] is enabled and open, returns [`StoreError::CircuitBreaker`].
    pub async fn acquire_distributed_lock(
        &self,
        lock_key: &str,
        node_id: &str,
        agent_id: &str,
        ttl_secs: i64,
        repository_id: &str,
    ) -> Result<Result<i64, String>, StoreError> {
        let lock_key = lock_key.to_string();
        let node_id = node_id.to_string();
        let agent_id = agent_id.to_string();
        let repository_id = repository_id.to_string();
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        breaker
            .call(|| {
                let lock_key = lock_key.clone();
                let node_id = node_id.clone();
                let agent_id = agent_id.clone();
                let repository_id = repository_id.clone();
                async move {
                    let mut rows = conn
                        .query(
                            "SELECT COALESCE(MAX(fence_token), 0) + 1 AS n
                 FROM distributed_locks
                 WHERE lock_key = ?1 AND repository_id = ?2",
                            params![lock_key.as_str(), repository_id.as_str()],
                        )
                        .await?;

                    let next_fence: i64 = if let Some(row) = rows.next().await? {
                        row.get(0)?
                    } else {
                        1
                    };
                    drop(rows);

                    conn
                        .execute(
                            "INSERT INTO distributed_locks (lock_key, holder_node, holder_agent, fence_token, expires_at, repository_id)
                 VALUES (?1, ?2, ?3, ?4, datetime('now', '+' || ?5 || ' seconds'), ?6)
                 ON CONFLICT(lock_key, repository_id) DO UPDATE SET
                    holder_node = excluded.holder_node,
                    holder_agent = excluded.holder_agent,
                    fence_token = excluded.fence_token,
                    acquired_at = datetime('now'),
                    expires_at = excluded.expires_at
                 WHERE distributed_locks.expires_at <= datetime('now')
                    OR distributed_locks.holder_node = excluded.holder_node",
                            params![
                                lock_key.as_str(),
                                node_id.as_str(),
                                agent_id.as_str(),
                                next_fence,
                                ttl_secs,
                                repository_id.as_str()
                            ],
                        )
                        .await?;

                    let mut rows = conn
                        .query(
                            "SELECT holder_node, fence_token FROM distributed_locks
                 WHERE lock_key = ?1 AND repository_id = ?2 AND expires_at > datetime('now')",
                            params![lock_key.as_str(), repository_id.as_str()],
                        )
                        .await?;

                    let Some(row) = rows.next().await? else {
                        return Ok(Err("_missing_lock_row".to_string()));
                    };
                    let holder: String = row.get(0)?;
                    let fence: i64 = row.get(1)?;
                    if holder != node_id {
                        return Ok(Err(holder));
                    }
                    if fence != next_fence {
                        return Ok(Err("_contended".to_string()));
                    }
                    Ok(Ok(fence))
                }
            })
            .await
    }

    /// Release a distributed lock.
    pub async fn release_distributed_lock(
        &self,
        lock_key: &str,
        node_id: &str,
        repository_id: &str,
    ) -> Result<(), StoreError> {
        let lock_key = lock_key.to_string();
        let node_id = node_id.to_string();
        let repository_id = repository_id.to_string();
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        breaker
            .call(|| {
                let lock_key = lock_key.clone();
                let node_id = node_id.clone();
                let repository_id = repository_id.clone();
                async move {
                    conn.execute(
                        "DELETE FROM distributed_locks WHERE lock_key = ?1 AND holder_node = ?2 AND repository_id = ?3",
                        params![lock_key.as_str(), node_id.as_str(), repository_id.as_str()],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Prune all expired distributed locks.
    pub async fn prune_stale_distributed_locks(&self) -> Result<u64, StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        breaker
            .call(|| async move {
                let rows_affected = conn
                    .execute(
                        "DELETE FROM distributed_locks WHERE expires_at <= datetime('now')",
                        (),
                    )
                    .await?;
                Ok(rows_affected)
            })
            .await
    }

    // ── Heartbeats (mesh_heartbeats) ─────────────────────────────────────────

    /// Upsert a node heartbeat.
    pub async fn upsert_mesh_heartbeat(
        &self,
        node_id: &str,
        agent_id: &str,
        activity: &str,
        now_ms: i64,
        repository_id: &str,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let node_id = node_id.to_string();
        let agent_id = agent_id.to_string();
        let activity = activity.to_string();
        let repository_id = repository_id.to_string();
        breaker
            .call(|| {
                let node_id = node_id.clone();
                let agent_id = agent_id.clone();
                let activity = activity.clone();
                let repository_id = repository_id.clone();
                async move {
                    conn.execute(
                        "INSERT INTO mesh_heartbeats (node_id, agent_id, last_seen_ms, activity, repository_id)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(node_id, repository_id) DO UPDATE SET
                agent_id = excluded.agent_id,
                last_seen_ms = excluded.last_seen_ms,
                activity = excluded.activity",
                        params![
                            node_id.as_str(),
                            agent_id.as_str(),
                            now_ms,
                            activity.as_str(),
                            repository_id.as_str()
                        ],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Get live nodes (heartbeats after min_seen).
    pub async fn list_live_nodes(
        &self,
        min_seen_ms: i64,
        repository_id: &str,
    ) -> Result<Vec<Vec<String>>, StoreError> {
        let mut rows = self
            .conn
            .query(
                "SELECT node_id, agent_id, activity, CAST(last_seen_ms AS TEXT)
             FROM mesh_heartbeats
             WHERE last_seen_ms >= ?1 AND repository_id = ?2",
                params![min_seen_ms, repository_id],
            )
            .await?;

        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            let cols = vec![
                row.get::<String>(0)?,
                row.get::<String>(1)?,
                row.get::<String>(2)?,
                row.get::<String>(3)?,
            ];
            out.push(cols);
        }
        Ok(out)
    }

    /// Remove heartbeats older than threshold.
    pub async fn evict_dead_heartbeats(&self, min_seen_ms: i64) -> Result<u64, StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        breaker
            .call(|| async move {
                let affected = conn
                    .execute(
                        "DELETE FROM mesh_heartbeats WHERE last_seen_ms < ?1",
                        params![min_seen_ms],
                    )
                    .await?;
                Ok(affected)
            })
            .await
    }
}

#[derive(Debug, Clone)]
pub struct HopperInboxRow {
    pub item_id: String,
    pub intent: String,
    pub affinity_json: String,
    pub priority: i64,
    pub source: String,
    pub session_id: Option<String>,
    pub resource_id: Option<String>,
    pub state: String,
    pub submitted_at: i64,
    pub project_id: Option<String>,
    pub repository_id: Option<String>,
    pub orch_task_id: Option<u64>,
}

fn row_to_hopper_inbox_row(row: &turso::Row) -> Result<HopperInboxRow, StoreError> {
    let orch_task_id_i64: Option<i64> = row.get(11)?;
    Ok(HopperInboxRow {
        item_id: row.get(0)?,
        intent: row.get(1)?,
        affinity_json: row.get(2)?,
        priority: row.get(3)?,
        source: row.get(4)?,
        session_id: row.get(5)?,
        resource_id: row.get(6)?,
        state: row.get(7)?,
        submitted_at: row.get(8)?,
        project_id: row.get(9)?,
        repository_id: row.get(10)?,
        orch_task_id: orch_task_id_i64.and_then(|v| match u64::try_from(v) {
            Ok(id) => Some(id),
            Err(_) => {
                tracing::warn!(
                    value = v,
                    "hopper_inbox.orch_task_id out of u64 range; coercing to None"
                );
                None
            }
        }),
    })
}

impl crate::VoxDb {
    /// Submit a new hopper item or idempotently insert it.
    pub async fn hopper_submit(
        &self,
        item_id: &str,
        intent: &str,
        affinity_json: &str,
        priority: i64,
        source: &str,
        session_id: Option<&str>,
        resource_id: Option<&str>,
        state: &str,
        submitted_at: i64,
    ) -> Result<(), StoreError> {
        self.hopper_submit_scoped(
            item_id,
            intent,
            affinity_json,
            priority,
            source,
            session_id,
            resource_id,
            state,
            submitted_at,
            None,
            None,
            None,
        )
        .await
    }

    /// Submit a new hopper item carrying optional `project_id`, `repository_id`, and `orch_task_id`.
    #[allow(clippy::too_many_arguments)]
    pub async fn hopper_submit_scoped(
        &self,
        item_id: &str,
        intent: &str,
        affinity_json: &str,
        priority: i64,
        source: &str,
        session_id: Option<&str>,
        resource_id: Option<&str>,
        state: &str,
        submitted_at: i64,
        project_id: Option<&str>,
        repository_id: Option<&str>,
        orch_task_id: Option<u64>,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        let intent = intent.to_string();
        let affinity_json = affinity_json.to_string();
        let source = source.to_string();
        let session_id = session_id.map(String::from);
        let resource_id = resource_id.map(String::from);
        let state = state.to_string();
        let project_id = project_id.map(String::from);
        let repository_id = repository_id.map(String::from);
        let orch_task_id_i64 = match orch_task_id {
            Some(v) => Some(i64::try_from(v).map_err(|_| {
                StoreError::Serialization(format!(
                    "hopper_inbox.orch_task_id {v} exceeds SQLite i64::MAX"
                ))
            })?),
            None => None,
        };
        breaker
            .call(move || {
                let item_id = item_id.clone();
                let intent = intent.clone();
                let affinity_json = affinity_json.clone();
                let source = source.clone();
                let session_id = session_id.clone();
                let resource_id = resource_id.clone();
                let state = state.clone();
                let project_id = project_id.clone();
                let repository_id = repository_id.clone();
                async move {
                    conn.execute(
                        "INSERT INTO hopper_inbox (item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                         ON CONFLICT(item_id) DO NOTHING",
                        params![item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id_i64],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Read all hopper items in Inbox state.
    pub async fn hopper_inbox_list(&self) -> Result<Vec<HopperInboxRow>, StoreError> {
        let mut rows = self.conn.query(
            "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
             FROM hopper_inbox
             WHERE state = '\"inbox\"'
             ORDER BY submitted_at ASC",
            (),
        ).await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            out.push(row_to_hopper_inbox_row(&row)?);
        }
        Ok(out)
    }

    /// Read all hopper items in Assigned state.
    pub async fn hopper_assigned_list(&self) -> Result<Vec<HopperInboxRow>, StoreError> {
        let mut rows = self.conn.query(
            "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
             FROM hopper_inbox
             WHERE state LIKE '{\"assigned\":%'
             ORDER BY submitted_at ASC",
            (),
        ).await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            out.push(row_to_hopper_inbox_row(&row)?);
        }
        Ok(out)
    }

    /// Read all hopper items in terminal states (Done | Overridden | Cancelled).
    pub async fn hopper_history_list(&self) -> Result<Vec<HopperInboxRow>, StoreError> {
        let mut rows = self.conn.query(
            "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
             FROM hopper_inbox
             WHERE state IN ('\"done\"', '\"overridden\"', '\"cancelled\"')
             ORDER BY submitted_at ASC",
            (),
        ).await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            out.push(row_to_hopper_inbox_row(&row)?);
        }
        Ok(out)
    }

    /// Most-recent `limit` hopper items in terminal states, newest first.
    /// Bounded companion to [`Self::hopper_history_list`] for hot read paths
    /// (the GUI Tasks surface re-polls on every tasks-changed event).
    pub async fn hopper_history_list_recent(
        &self,
        limit: u32,
    ) -> Result<Vec<HopperInboxRow>, StoreError> {
        // Only `done` — the sole caller (hopper_list) filters to Done anyway,
        // and sharing this LIMIT with overridden/cancelled rows could starve
        // genuinely completed items out of the window entirely if those
        // states churn faster than completions (see F7 follow-up).
        let mut rows = self.conn.query(
            "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
             FROM hopper_inbox
             WHERE state = '\"done\"'
             ORDER BY submitted_at DESC LIMIT ?1",
            turso::params![limit],
        ).await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            out.push(row_to_hopper_inbox_row(&row)?);
        }
        Ok(out)
    }

    /// Read one hopper item by primary key, regardless of state.
    pub async fn hopper_get_by_id(
        &self,
        item_id: &str,
    ) -> Result<Option<HopperInboxRow>, StoreError> {
        let mut rows = self
            .conn
            .query(
                "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
                 FROM hopper_inbox
                 WHERE item_id = ?1",
                params![item_id],
            )
            .await?;
        let Some(row) = rows.next().await? else {
            return Ok(None);
        };
        Ok(Some(row_to_hopper_inbox_row(&row)?))
    }

    /// Most-recent `limit` hopper items in `"done"` or `"cancelled"` states, newest first.
    pub async fn hopper_history_list_recent_terminal(
        &self,
        limit: u32,
    ) -> Result<Vec<HopperInboxRow>, StoreError> {
        let mut rows = self
            .conn
            .query(
                "SELECT item_id, intent, affinity_json, priority, source, session_id, resource_id, state, submitted_at, project_id, repository_id, orch_task_id
                 FROM hopper_inbox
                 WHERE state IN ('\"done\"', '\"cancelled\"')
                 ORDER BY submitted_at DESC LIMIT ?1",
                turso::params![limit],
            )
            .await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            out.push(row_to_hopper_inbox_row(&row)?);
        }
        Ok(out)
    }

    /// Update the intent text of a hopper item.
    pub async fn hopper_update_intent(
        &self,
        item_id: &str,
        new_intent: &str,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        let new_intent = new_intent.to_string();
        breaker
            .call(move || {
                let item_id = item_id.clone();
                let new_intent = new_intent.clone();
                async move {
                    conn.execute(
                        "UPDATE hopper_inbox SET intent = ?2 WHERE item_id = ?1",
                        params![item_id, new_intent],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Update the state of a hopper item.
    pub async fn hopper_update_state(
        &self,
        item_id: &str,
        new_state: &str,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        let new_state = new_state.to_string();
        breaker
            .call(move || {
                let item_id = item_id.clone();
                let new_state = new_state.clone();
                async move {
                    conn.execute(
                        "UPDATE hopper_inbox SET state = ?2 WHERE item_id = ?1",
                        params![item_id, new_state],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Update the priority of a hopper item.
    pub async fn hopper_update_priority(
        &self,
        item_id: &str,
        new_priority: i64,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        breaker
            .call(move || {
                let item_id = item_id.clone();
                async move {
                    conn.execute(
                        "UPDATE hopper_inbox SET priority = ?2 WHERE item_id = ?1",
                        params![item_id, new_priority],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Update the target `repository_id` of a hopper item (`None` clears it to `NULL`).
    pub async fn hopper_update_repository(
        &self,
        item_id: &str,
        repository_id: Option<&str>,
    ) -> Result<(), StoreError> {
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        let repository_id = repository_id.map(String::from);
        breaker
            .call(move || {
                let item_id = item_id.clone();
                let repository_id = repository_id.clone();
                async move {
                    conn.execute(
                        "UPDATE hopper_inbox SET repository_id = ?2 WHERE item_id = ?1",
                        params![item_id, repository_id],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    /// Link (or clear) the real orchestrator `orch_task_id` on a hopper item.
    pub async fn hopper_set_orch_task_id(
        &self,
        item_id: &str,
        orch_task_id: Option<u64>,
    ) -> Result<(), StoreError> {
        let orch_task_id_i64 = match orch_task_id {
            Some(v) => Some(i64::try_from(v).map_err(|_| {
                StoreError::Serialization(format!(
                    "hopper_inbox.orch_task_id {v} exceeds SQLite i64::MAX"
                ))
            })?),
            None => None,
        };
        let breaker = self.breaker.clone();
        let conn = self.conn.clone();
        let item_id = item_id.to_string();
        breaker
            .call(move || {
                let item_id = item_id.clone();
                async move {
                    conn.execute(
                        "UPDATE hopper_inbox SET orch_task_id = ?2 WHERE item_id = ?1",
                        params![item_id, orch_task_id_i64],
                    )
                    .await?;
                    Ok(())
                }
            })
            .await
    }

    // ── Activity log (activity_log) ──────────────────────────────────────────

    /// Insert one row into `activity_log`. Best-effort persistence for the
    /// orchestrator activity sink — keeps direct SQL inside vox-db rather than
    /// the orchestrator (query-all / turso-import SSOT boundary). `agent_id` and
    /// `session_id` are nullable; `None` stores SQL NULL.
    pub async fn insert_activity_log_row(
        &self,
        ts_ms: i64,
        agent_id: Option<&str>,
        session_id: Option<&str>,
        kind: &str,
        summary: &str,
        detail_json: &str,
    ) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT INTO activity_log (ts_ms, agent_id, session_id, kind, summary, detail_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![ts_ms, agent_id, session_id, kind, summary, detail_json],
            )
            .await
            .map_err(StoreError::Turso)?;
        Ok(())
    }
}

#[cfg(test)]
mod hopper_resource_tests {
    use crate::{DbConfig, VoxDb};

    #[tokio::test]
    async fn hopper_rows_round_trip_the_resource_id() {
        let db = VoxDb::connect(DbConfig::Memory).await.expect("memory db");
        // `state` is stored JSON-quoted (`"inbox"`), matching what SqliteHopper writes.
        db.hopper_submit(
            "a",
            "with resource",
            "[]",
            1,
            "developer",
            Some("chat-s1"),
            Some("db://orders/1"),
            "\"inbox\"",
            10,
        )
        .await
        .expect("submit a");
        db.hopper_submit(
            "b",
            "without resource",
            "[]",
            1,
            "developer",
            None,
            None,
            "\"inbox\"",
            11,
        )
        .await
        .expect("submit b");
        let rows = db.hopper_inbox_list().await.expect("inbox");
        let a = rows.iter().find(|r| r.item_id == "a").expect("row a");
        let b = rows.iter().find(|r| r.item_id == "b").expect("row b");
        assert_eq!(a.resource_id.as_deref(), Some("db://orders/1"));
        assert_eq!(a.session_id.as_deref(), Some("chat-s1"));
        assert_eq!(
            b.resource_id, None,
            "an absent resource stays NULL, not an empty string"
        );
    }

    #[tokio::test]
    async fn hopper_get_update_intent_and_recent_terminal_round_trip() {
        let db = VoxDb::connect(DbConfig::Memory).await.expect("memory db");
        assert!(
            db.hopper_get_by_id("missing")
                .await
                .expect("get missing")
                .is_none()
        );
        db.hopper_submit(
            "t1",
            "initial",
            "[]",
            1,
            "\"developer\"",
            None,
            None,
            "\"inbox\"",
            10,
        )
        .await
        .expect("submit t1");
        db.hopper_submit(
            "t2",
            "cancelled item",
            "[]",
            1,
            "\"developer\"",
            None,
            None,
            "\"cancelled\"",
            20,
        )
        .await
        .expect("submit t2");
        db.hopper_submit(
            "t3",
            "overridden item",
            "[]",
            1,
            "\"developer\"",
            None,
            None,
            "\"overridden\"",
            30,
        )
        .await
        .expect("submit t3");
        db.hopper_update_intent("t1", "renamed")
            .await
            .expect("update intent");
        let got = db
            .hopper_get_by_id("t1")
            .await
            .expect("get t1")
            .expect("t1 exists");
        assert_eq!(got.intent, "renamed");

        db.hopper_update_state("t1", "\"done\"")
            .await
            .expect("mark done");
        let recent = db
            .hopper_history_list_recent_terminal(10)
            .await
            .expect("recent terminal");
        let ids: Vec<&str> = recent.iter().map(|r| r.item_id.as_str()).collect();
        assert_eq!(ids, vec!["t2", "t1"]);
        let bounded = db
            .hopper_history_list_recent_terminal(1)
            .await
            .expect("bounded terminal");
        assert_eq!(bounded.len(), 1);
        assert_eq!(bounded[0].item_id, "t2");
    }
}

impl crate::VoxDb {
    /// Scan every user SQLite table's columns as text and return `"table:<table>"` entries
    /// where any column contains any needle in `needles` (used by test canary sweeps).
    pub async fn find_tables_containing_any(
        &self,
        needles: &[&str],
    ) -> Result<Vec<String>, StoreError> {
        if needles.is_empty() {
            return Ok(Vec::new());
        }
        let mut hits = Vec::new();
        let mut tables = Vec::new();
        let mut rows = self
            .conn
            .query(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                (),
            )
            .await?;
        while let Some(r) = rows.next().await? {
            tables.push(r.get::<String>(0)?);
        }
        drop(rows);
        for table in tables {
            let quoted_table = format!("\"{}\"", table.replace('"', "\"\""));
            let mut cols = Vec::new();
            let mut info = self
                .conn
                .query(format!("PRAGMA table_info({quoted_table})"), ())
                .await?;
            while let Some(r) = info.next().await? {
                cols.push(r.get::<String>(1)?);
            }
            drop(info);
            if cols.is_empty() {
                continue;
            }
            let select = cols
                .iter()
                .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(", ");
            let mut data = self
                .conn
                .query(format!("SELECT {select} FROM {quoted_table}"), ())
                .await?;
            'table: while let Some(r) = data.next().await? {
                for i in 0..cols.len() {
                    let cell = match r.get_value(i) {
                        Ok(turso::Value::Null) => String::new(),
                        Ok(turso::Value::Text(s)) => s,
                        Ok(turso::Value::Integer(n)) => n.to_string(),
                        Ok(turso::Value::Real(f)) => f.to_string(),
                        Ok(turso::Value::Blob(bytes)) => {
                            String::from_utf8_lossy(&bytes).into_owned()
                        }
                        Err(_) => match r.get::<Option<Vec<u8>>>(i) {
                            Ok(Some(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
                            Ok(None) => String::new(),
                            Err(_) => r
                                .get::<Option<String>>(i)
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        },
                    };
                    if needles.iter().any(|n| cell.contains(n)) {
                        hits.push(format!("table:{table}"));
                        break 'table;
                    }
                }
            }
        }
        Ok(hits)
    }
}

#[cfg(test)]
mod canary_sweep_tests {
    use crate::{DbConfig, VoxDb};

    #[tokio::test]
    async fn find_tables_containing_any_handles_empty_needles_and_non_utf8_blobs() {
        let db = VoxDb::connect(DbConfig::Memory).await.expect("memory db");
        assert!(
            db.find_tables_containing_any(&[])
                .await
                .expect("empty needles")
                .is_empty()
        );
        db.conn
            .execute(
                "CREATE TABLE blob_canary_test (id INTEGER PRIMARY KEY, payload BLOB, note TEXT)",
                (),
            )
            .await
            .expect("create table");
        db.conn
            .execute(
                "INSERT INTO blob_canary_test (id, payload, note) VALUES (1, X'FFFE00', 'ok'), (2, X'FFFE5A51584E4545444C45', NULL)",
                (),
            )
            .await
            .expect("insert blobs");

        let hits = db
            .find_tables_containing_any(&["ZQXNEEDLE"])
            .await
            .expect("sweep with non-utf8 blobs");
        assert_eq!(hits, vec!["table:blob_canary_test".to_string()]);
    }

    #[tokio::test]
    async fn hopper_submit_scoped_roundtrips_scope_and_rejects_overflow() {
        let db = VoxDb::connect(DbConfig::Memory).await.expect("memory db");
        db.hopper_submit_scoped(
            "h-scoped-1",
            "scoped task",
            "[]",
            1,
            "\"Developer\"",
            Some("sess-1"),
            None,
            "\"inbox\"",
            100,
            Some("proj-a"),
            Some("repo-b"),
            Some(42),
        )
        .await
        .expect("submit scoped");

        let rows = db.hopper_inbox_list().await.expect("list inbox");
        let row = rows
            .into_iter()
            .find(|r| r.item_id == "h-scoped-1")
            .expect("inserted row");
        assert_eq!(row.project_id.as_deref(), Some("proj-a"));
        assert_eq!(row.repository_id.as_deref(), Some("repo-b"));
        assert_eq!(row.orch_task_id, Some(42));

        db.hopper_update_repository("h-scoped-1", Some("repo-c"))
            .await
            .expect("update repository");
        let updated = db
            .hopper_inbox_list()
            .await
            .expect("list inbox after update")
            .into_iter()
            .find(|r| r.item_id == "h-scoped-1")
            .expect("updated row");
        assert_eq!(updated.repository_id.as_deref(), Some("repo-c"));

        db.hopper_update_repository("h-scoped-1", None)
            .await
            .expect("clear repository");
        let cleared = db
            .hopper_inbox_list()
            .await
            .expect("list inbox after clear")
            .into_iter()
            .find(|r| r.item_id == "h-scoped-1")
            .expect("cleared row");
        assert_eq!(cleared.repository_id, None);

        let err = db
            .hopper_submit_scoped(
                "h-overflow",
                "overflow task",
                "[]",
                1,
                "\"Developer\"",
                None,
                None,
                "\"inbox\"",
                100,
                None,
                None,
                Some(u64::MAX),
            )
            .await
            .expect_err("u64::MAX must fail closed");
        assert!(err.to_string().contains("i64::MAX"), "got: {err}");
    }
}
