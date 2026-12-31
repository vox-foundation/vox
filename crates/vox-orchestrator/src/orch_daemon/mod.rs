//! JSON-line orchestrator daemon (ADR 022 Phase B): newline-delimited [`vox_foundation::protocol::DispatchRequest`].
//!
//! **Transport (`vox-orchestrator-d` process):** set **`VOX_ORCHESTRATOR_DAEMON_SOCKET`** to
//! `127.0.0.1:9745`, optional `tcp://` prefix, or **`stdio`** / **`-`** / **`stdin`** for one line in, one line out on stdio.
//! **`vox-mcp`** uses the same variable as a **TCP peer address** for `orch.ping` health checks (stdio skipped).

pub mod autonomic_worker;
mod client;
mod dei_dispatch;
pub mod lease_registry;

pub use client::{ORCH_CLIENT_READ_DEADLINE, OrchClientError, OrchDaemonClient};
pub use lease_registry::{LeaseEntry, LeaseRegistry, SharedLeaseRegistry, Transition};

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use vox_foundation::protocol::orch_daemon_method;
use vox_foundation::protocol::{DispatchPayload, DispatchRequest, DispatchResponse};

use crate::Orchestrator;
use crate::types::TaskId;
use crate::{CompletionAttestation, FileAffinity, TaskEnqueueHints, TaskPriority};

/// Global daemon lease registry singleton.
pub fn global_lease_registry() -> &'static SharedLeaseRegistry {
    static REGISTRY: OnceLock<SharedLeaseRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| Arc::new(LeaseRegistry::new()))
}

static NEXT_CONN_ID: AtomicU64 = AtomicU64::new(1);

fn next_connection_id() -> u64 {
    NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed)
}

fn ping_caller_role() -> &'static str {
    match std::env::var("VOX_MCP_CALLER_ROLE")
        .ok()
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("human") => "human",
        _ => "agent",
    }
}

/// Canonical capability-profile id this daemon serves (from `VOX_PROFILE`).
fn ping_profile() -> String {
    vox_mcp_registry::ActiveProfile::from_env()
        .map(|p| p.id_string())
        .unwrap_or_else(|e| e.to_string())
}

/// Strip optional `tcp://` prefix and whitespace.
#[must_use]
pub fn normalize_tcp_bind_addr(raw: &str) -> String {
    let s = raw.trim();
    s.strip_prefix("tcp://").unwrap_or(s).trim().to_string()
}

/// Is `addr` (a normalized `host:port` bind address) a loopback address?
/// Recognizes `127.0.0.1`, `localhost`, and `::1` (with or without a trailing
/// `:port`; `::1` may also appear bracketed as `[::1]:port`). Used to decide
/// whether `vox-orchestrator-d` may bind without an explicitly operator-set
/// `VOX_ORCHESTRATOR_DAEMON_TOKEN` (T0.2).
#[must_use]
pub fn is_loopback_bind_addr(addr: &str) -> bool {
    let s = addr.trim();
    // Bare unbracketed IPv6 loopback, with no `:port` suffix (ambiguous to
    // split on ':' otherwise, since the host itself contains colons).
    if s == "::1" {
        return true;
    }
    // Bracketed IPv6 host (`[::1]:9745` or bare `[::1]`).
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let host = &rest[..end];
            return host == "::1";
        }
        return false;
    }
    // Host portion is everything before the last `:port`, if present and the
    // remainder after it parses as a port number; otherwise treat the whole
    // string as the host (covers bare "localhost" / "127.0.0.1").
    let host = match s.rsplit_once(':') {
        Some((h, port)) if !h.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => s,
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Constant-time byte comparison to avoid a timing side channel on the daemon
/// auth token (T0.2). Mirrors the existing helper of the same name/shape in
/// `vox-orchestrator-mcp::http_gateway` and `vox-actor-runtime::auth` — kept
/// as a small local copy here rather than a shared dependency, matching how
/// those other crates each already define their own.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = (a.len() != b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        let ai = *a.get(i).unwrap_or(&0);
        let bi = *b.get(i).unwrap_or(&0);
        diff |= ai ^ bi;
    }
    diff == 0
}

#[cfg(test)]
mod constant_time_eq_tests {
    use super::*;

    #[test]
    fn equal_bytes_match() {
        assert!(constant_time_eq(b"same-token", b"same-token"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn different_bytes_do_not_match() {
        assert!(!constant_time_eq(b"correct-token", b"wrong-token-value"));
        assert!(!constant_time_eq(b"short", b"shorter-or-longer"));
        assert!(!constant_time_eq(b"a", b""));
        assert!(!constant_time_eq(b"", b"a"));
    }
}

#[cfg(test)]
mod loopback_bind_addr_tests {
    use super::*;

    #[test]
    fn loopback_addresses_recognized() {
        assert!(is_loopback_bind_addr("127.0.0.1:9745"));
        assert!(is_loopback_bind_addr("127.0.0.1"));
        assert!(is_loopback_bind_addr("localhost:9745"));
        assert!(is_loopback_bind_addr("localhost"));
        assert!(is_loopback_bind_addr("::1"));
        assert!(is_loopback_bind_addr("[::1]:9745"));
        assert!(is_loopback_bind_addr("[::1]"));
    }

    #[test]
    fn non_loopback_addresses_rejected() {
        assert!(!is_loopback_bind_addr("0.0.0.0:9745"));
        assert!(!is_loopback_bind_addr("0.0.0.0"));
        assert!(!is_loopback_bind_addr("192.168.1.5:9745"));
        assert!(!is_loopback_bind_addr("example.com:9745"));
        assert!(!is_loopback_bind_addr("[::]:9745"));
    }
}

/// Stdio transport for `vox-orchestrator-d` (not a TCP bind address).
#[must_use]
pub fn is_stdio_transport(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "stdio" | "-" | "stdin"
    )
}

#[must_use]
pub fn response_result(id: &str, value: serde_json::Value) -> DispatchResponse {
    DispatchResponse {
        id: id.to_string(),
        payload: DispatchPayload::Result { value },
    }
}

#[must_use]
pub fn response_err(id: impl Into<String>, msg: impl Into<String>) -> DispatchResponse {
    DispatchResponse {
        id: id.into(),
        payload: DispatchPayload::Error {
            message: msg.into(),
            code: 1,
        },
    }
}

/// How often [`stream_status_events`] re-samples orchestrator status while a
/// subscriber is connected. Frames are only emitted when the snapshot changes.
const SUBSCRIBE_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// Write one newline-delimited [`DispatchResponse`] frame and flush.
async fn write_frame<W: AsyncWriteExt + Unpin>(
    out: &mut W,
    resp: &DispatchResponse,
) -> anyhow::Result<()> {
    let mut line = serde_json::to_string(resp)?;
    line.push('\n');
    out.write_all(line.as_bytes()).await?;
    out.flush().await?;
    Ok(())
}

/// Push orchestrator status snapshots as [`DispatchPayload::Event`] frames until
/// the peer disconnects (a write error ends the stream). The daemon initiates
/// every frame; the subscriber never polls. An initial snapshot is sent
/// immediately, then a new frame is emitted on each change.
///
/// T1.3 note: `orch.subscribe` carries whole-status *snapshots*, not discrete
/// durably-ided operations — there is no `OperationId`-keyed history to replay
/// here the way `stream_agent_events` replays durable Tier-A ops. A
/// `from_offset` param would have nothing meaningful to do, so this function
/// intentionally does not accept one; a reconnecting client just gets the
/// current snapshot immediately (which is already always-fresh, unlike a
/// discrete event log).
/// Build the enriched daemon status JSON snapshot (`OBS-04`): serializes
/// `orch.status()`, attaches optional `repository_id`, `session_id`, `task_id`,
/// and `parent_agent_id` fields onto each agent entry when available, and adds
/// top-level `file_locks` and `resource_locks` arrays.
fn status_snapshot_json(orch: &Orchestrator, repository_id: Option<&str>) -> serde_json::Value {
    let mut value = serde_json::to_value(orch.status()).unwrap_or(serde_json::Value::Null);
    let Some(obj) = value.as_object_mut() else {
        return value;
    };
    let repo_id = repository_id.map(str::trim).filter(|s| !s.is_empty());
    let topology = orch.topology_snapshot();
    let node_by_id: std::collections::HashMap<u64, &crate::topology::AgentTopologyNode> =
        topology.nodes.iter().map(|n| (n.agent_id.0, n)).collect();
    let edge_by_child: std::collections::HashMap<u64, &crate::topology::DelegationEdge> = topology
        .delegation_edges
        .iter()
        .map(|e| (e.child_agent_id.0, e))
        .collect();
    if let Some(agents) = obj.get_mut("agents").and_then(|v| v.as_array_mut()) {
        for agent in agents {
            let Some(agent_obj) = agent.as_object_mut() else {
                continue;
            };
            let Some(aid) = agent_obj.get("id").and_then(|v| v.as_u64()) else {
                continue;
            };
            let queue_opt = orch.agent_queue(crate::AgentId(aid));
            let (current_task_id, current_session_id) = queue_opt
                .as_ref()
                .map(|q_lock| {
                    let q = crate::sync_lock::rw_read(q_lock);
                    let task = q.current_task();
                    let tid = task.map(|t| t.id.0);
                    let sid = task
                        .and_then(|t| t.chat_session_id.clone().or_else(|| t.session_id.clone()));
                    (tid, sid)
                })
                .unwrap_or((None, None));
            let topo_node = node_by_id.get(&aid).copied();
            let edge = edge_by_child.get(&aid).copied();
            let task_id =
                current_task_id.or_else(|| topo_node.and_then(|n| n.source_task_id.map(|t| t.0)));
            let session_id = agent_obj
                .get("agent_session_id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or(current_session_id)
                .or_else(|| edge.and_then(|e| e.chat_session_id.clone()));
            let parent_agent_id = topo_node.and_then(|n| n.parent_agent_id.map(|p| p.0));
            if let Some(rid) = repo_id {
                agent_obj.insert(
                    "repository_id".to_string(),
                    serde_json::Value::String(rid.to_string()),
                );
            }
            if let Some(sid) = session_id {
                agent_obj.insert("session_id".to_string(), serde_json::Value::String(sid));
            }
            if let Some(tid) = task_id {
                agent_obj.insert("task_id".to_string(), serde_json::json!(tid));
            }
            if let Some(pid) = parent_agent_id {
                agent_obj.insert("parent_agent_id".to_string(), serde_json::json!(pid));
            }
        }
    }
    let file_locks: Vec<serde_json::Value> = orch
        .lock_manager()
        .list_locks()
        .into_iter()
        .map(|(path, holder, exclusive)| {
            let raw = path.to_string_lossy();
            let (lock_repo_id, rel_path) = match raw.split_once("::") {
                Some((r, p)) if !r.is_empty() => (Some(r), p),
                _ => (repo_id, raw.as_ref()),
            };
            let mut entry = serde_json::json!({
                "path": rel_path,
                "holder": holder.0,
                "agent_id": holder.0,
                "exclusive": exclusive,
            });
            if let (Some(rid), Some(entry_obj)) = (lock_repo_id, entry.as_object_mut()) {
                entry_obj.insert(
                    "repository_id".to_string(),
                    serde_json::Value::String(rid.to_string()),
                );
            }
            entry
        })
        .collect();
    let resource_locks: Vec<serde_json::Value> = orch
        .resource_locks()
        .snapshot()
        .into_iter()
        .map(|lock| {
            serde_json::json!({
                "resource_id": lock.resource_id,
                "kind": lock.kind,
                "holder": lock.holder.0,
                "agent_id": lock.holder.0,
                "expires_ms": lock.expires_ms,
            })
        })
        .collect();
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let pity_snap = orch.pity_scheduler_snapshot(now_ms);
    let pity_queue = serde_json::to_value(&pity_snap).unwrap_or(serde_json::Value::Null);
    obj.insert(
        "file_locks".to_string(),
        serde_json::Value::Array(file_locks),
    );
    obj.insert(
        "resource_locks".to_string(),
        serde_json::Value::Array(resource_locks),
    );
    obj.insert("pity_queue".to_string(), pity_queue);
    obj.insert(
        "pity_metrics".to_string(),
        serde_json::json!({
            "pending_count": pity_snap.pending_count,
            "foreground_share_pct": pity_snap.foreground_share_pct,
            "active_local_model": pity_snap.active_local_model,
            "starvation_ceiling_ms": pity_snap.policy.starvation_ceiling_ms,
        }),
    );
    value
}

async fn stream_status_events<W: AsyncWriteExt + Unpin>(
    id: &str,
    orch: &Arc<Orchestrator>,
    out: &mut W,
) -> anyhow::Result<()> {
    let repo_id = crate::lineage::repository_id();
    let mut last = String::new();
    loop {
        let value = status_snapshot_json(orch, Some(repo_id.as_str()));
        let serialized = value.to_string();
        if serialized != last {
            last = serialized;
            let frame = DispatchResponse {
                id: id.to_string(),
                payload: DispatchPayload::Event { value },
            };
            // Propagates an error once the peer closes the connection, ending the stream.
            write_frame(out, &frame).await?;
        }
        tokio::time::sleep(SUBSCRIBE_POLL_INTERVAL).await;
    }
}

/// Push every `AgentEvent` from the orchestrator's broadcast event bus as a
/// [`DispatchPayload::Event`] frame until the peer disconnects (a write error
/// ends the stream). Fully push-driven — no polling. The bus has no replay, so
/// only events emitted after this subscription are delivered; broadcast lag
/// (slow consumer past the channel capacity) is skipped rather than fatal.
///
/// T1.2 note on Tier-B batching/coalescing: the plan language calls for the
/// daemon relay to batch/coalesce Tier-B frames (`TokenStreamed` etc.) so a
/// slow client lags on tokens, never on lifecycle. This was evaluated and
/// deliberately deferred rather than implemented here: the wire contract for
/// this stream (`OrchDaemonClient::subscribe_with_method`, see
/// `orch_daemon/client.rs`) forwards each `DispatchPayload::Event.value` to
/// callers as **one serialized `AgentEvent`** (`{id, timestamp_ms, kind}`);
/// existing consumers (dashboard SSE bridges, CLI subscribers) deserialize
/// each pushed value as a single event, not an array. Coalescing multiple
/// Tier-B events into one frame would require either (a) changing that wire
/// contract (a breaking change to every consumer, out of scope for a T1.2
/// reliability fix) or (b) a non-standard sentinel/array-vs-object framing
/// distinguished per-message (meaningfully more complex, and risks
/// destabilizing this already-working streaming path for a nice-to-have).
/// What *is* already true, and was verified rather than assumed: this loop
/// never blocks indefinitely on a slow client — `write_frame` bounds each
/// write to the size of one JSON line, and a genuinely stuck TCP write
/// eventually errors (peer closed / OS buffer semantics) rather than hanging
/// forever; and `RecvError::Lagged` already means a slow consumer skips
/// stale broadcast entries instead of blocking the sender. So the "never
/// lags on lifecycle" property holds today at the *broadcast* layer (Tier-A
/// events are never the ones silently dropped by `Lagged`, because Tier-A
/// callers durably record them independently of bus delivery — see
/// `events::is_tier_a`); it just isn't reinforced by frame-level batching in
/// this relay loop. Follow-up: introduce a versioned array/batch frame kind
/// in `vox_foundation::protocol::DispatchPayload` and update
/// `subscribe_with_method` to unwrap it, then reintroduce coalescing here.
/// One durable Tier-A op re-shaped as a replay frame value (T1.3). Deliberately
/// **not** disguised as an `AgentEvent` — reconstructing the original
/// `AgentEventKind` from a durable `OperationKind` would need a fragile
/// reverse-mapping (the two enums are not 1:1; several `AgentEventKind`
/// variants carry fields `OperationKind` never recorded). Instead this is an
/// honest, distinctly-shaped envelope a caller can tell apart from a live
/// `AgentEvent` frame (`replay: true`, `op_id` instead of live `id`). Existing
/// consumers (dashboard/GUI bridges) only forward `Value` verbatim today — see
/// `crates/vox-gui/src/commands/orchestrator.rs`'s `spawn_agent_event_stream`
/// — so this new shape does not break them; a caller that cares distinguishes
/// replay frames from live ones by checking for the `replay` key.
fn replay_frame_value(entry: &vox_orchestrator_queue::oplog::OperationEntry) -> serde_json::Value {
    serde_json::json!({
        "replay": true,
        "op_id": entry.id.0,
        "agent_id": entry.agent_id.0,
        "timestamp_ms": entry.timestamp_ms,
        "description": entry.description,
        "kind": serde_json::to_value(&entry.kind).unwrap_or(serde_json::Value::Null),
    })
}

/// Return true only when a serialized live event frame carries an explicit
/// durable `op_id` field that matches an entry already emitted during replay.
/// Never compares live `EventId` (`id`) against durable `OperationId` (`op_id`).
fn event_matches_seen_op_id(
    value: &serde_json::Value,
    seen_op_ids: &std::collections::HashSet<u64>,
) -> bool {
    value
        .get("op_id")
        .and_then(|x| x.as_u64())
        .is_some_and(|op_id| seen_op_ids.contains(&op_id))
}

/// Result of draining buffered live broadcast events after the DB replay phase (`OBS-02`).
enum ReplayDrainOutcome {
    Ready(Vec<serde_json::Value>),
    Lagged(u64),
    Closed,
}

/// Drain already-buffered live events from `rx`, dropping only frames that carry
/// an explicit durable `op_id` already emitted during the DB replay phase (`OBS-02`).
fn drain_and_dedup_buffered_events(
    rx: &mut tokio::sync::broadcast::Receiver<crate::events::AgentEvent>,
    seen_op_ids: &std::collections::HashSet<u64>,
) -> ReplayDrainOutcome {
    let mut out = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(event) => {
                let value = serde_json::to_value(&event).unwrap_or(serde_json::Value::Null);
                if !event_matches_seen_op_id(&value, seen_op_ids) {
                    out.push(value);
                }
            }
            Err(tokio::sync::broadcast::error::TryRecvError::Empty) => {
                return ReplayDrainOutcome::Ready(out);
            }
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(skipped)) => {
                return ReplayDrainOutcome::Lagged(skipped);
            }
            Err(tokio::sync::broadcast::error::TryRecvError::Closed) => {
                return ReplayDrainOutcome::Closed;
            }
        }
    }
}

/// [`stream_agent_events`], optionally preceded by a **replay phase** (T1.3 / `OBS-02`)
/// when `from_offset` is `Some`: subscribes to the live broadcast bus *before*
/// executing the DB replay query, emits every durable Tier-A op with `op_id >
/// from_offset` while recording seen `op_id`s, then drains and deduplicates any
/// buffered live frames whose explicit durable `op_id` matches a seen `op_id`
/// before entering the steady-state live-tail loop.
async fn stream_agent_events_from<W: AsyncWriteExt + Unpin>(
    id: &str,
    orch: &Arc<Orchestrator>,
    out: &mut W,
    from_offset: Option<u64>,
) -> anyhow::Result<()> {
    // Subscribe BEFORE running the DB replay query so no live event is dropped
    // in the replay-to-live handoff window (OBS-02).
    let mut rx = orch.event_bus().subscribe();
    let mut seen_op_ids: std::collections::HashSet<u64> = std::collections::HashSet::new();

    if let Some(since) = from_offset {
        if let Some(db) = orch.db() {
            let repo = crate::lineage::repository_id();
            match vox_orchestrator_queue::oplog::list_from_db_since(&db, repo.as_str(), since).await
            {
                Ok(entries) => {
                    for entry in &entries {
                        seen_op_ids.insert(entry.id.0);
                        let frame = DispatchResponse {
                            id: id.to_string(),
                            payload: DispatchPayload::Event {
                                value: replay_frame_value(entry),
                            },
                        };
                        write_frame(out, &frame).await?;
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        error = %e,
                        from_offset = since,
                        "orch.subscribe_events: replay query failed; proceeding to live-tail \
                         without replay (client may be missing durable history)"
                    );
                }
            }
        } else {
            tracing::warn!(
                from_offset = since,
                "orch.subscribe_events: from_offset requested but no DB attached; \
                 no durable history to replay, proceeding straight to live-tail"
            );
        }

        match drain_and_dedup_buffered_events(&mut rx, &seen_op_ids) {
            ReplayDrainOutcome::Ready(values) => {
                for value in values {
                    let frame = DispatchResponse {
                        id: id.to_string(),
                        payload: DispatchPayload::Event { value },
                    };
                    write_frame(out, &frame).await?;
                }
            }
            ReplayDrainOutcome::Lagged(skipped) => {
                tracing::warn!(
                    skipped,
                    offset_aware = true,
                    "orch.subscribe_events: broadcast receiver lagged during replay drain, skipped {skipped} events"
                );
                let frame = DispatchResponse {
                    id: id.to_string(),
                    payload: DispatchPayload::Error {
                        message: format!(
                            "lagged: skipped {skipped} live events; reconnect with a \
                             from_offset at or after the last op_id/event id you \
                             successfully received"
                        ),
                        code: 2,
                    },
                };
                let _ = write_frame(out, &frame).await;
                return Ok(());
            }
            ReplayDrainOutcome::Closed => return Ok(()),
        }
    }

    loop {
        match rx.recv().await {
            Ok(event) => {
                let value = serde_json::to_value(&event).unwrap_or(serde_json::Value::Null);
                if from_offset.is_some() && event_matches_seen_op_id(&value, &seen_op_ids) {
                    continue;
                }
                let frame = DispatchResponse {
                    id: id.to_string(),
                    payload: DispatchPayload::Event { value },
                };
                // Errors once the peer closes the connection, ending the stream.
                write_frame(out, &frame).await?;
            }
            // Slow consumer fell behind the broadcast capacity. Always log the
            // skip count (T1.3) — previously silent. Behavior then forks on
            // whether this subscriber is offset-aware:
            //   * offset-aware (`from_offset.is_some()`): end the stream with a
            //     structured error naming a reconnect offset, rather than
            //     silently continuing to lose events under an API the client
            //     has already opted into being able to recover via.
            //   * legacy (no `from_offset`): keep the existing `continue`
            //     behavior unchanged — an existing non-offset-aware caller has
            //     no way to ask for a resumable reconnect, so ending the
            //     stream here would just be a regression (stream dies with no
            //     recovery path) rather than an improvement.
            Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                tracing::warn!(
                    skipped,
                    offset_aware = from_offset.is_some(),
                    "orch.subscribe_events: broadcast receiver lagged, skipped {skipped} events"
                );
                if from_offset.is_some() {
                    let frame = DispatchResponse {
                        id: id.to_string(),
                        payload: DispatchPayload::Error {
                            message: format!(
                                "lagged: skipped {skipped} live events; reconnect with a \
                                 from_offset at or after the last op_id/event id you \
                                 successfully received"
                            ),
                            code: 2,
                        },
                    };
                    let _ = write_frame(out, &frame).await;
                    return Ok(());
                }
                continue;
            }
            // Sender (orchestrator) dropped — nothing more will arrive.
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return Ok(()),
        }
    }
}

/// Dispatch one parsed request against the live orchestrator.
pub async fn dispatch_request(
    repository_id: &str,
    orch: Arc<Orchestrator>,
    req: &DispatchRequest,
) -> DispatchResponse {
    if let Some(resp) = dei_dispatch::try_dispatch_dei(repository_id, Arc::clone(&orch), req).await
    {
        return resp;
    }
    match req.method.as_str() {
        orch_daemon_method::PING => response_result(
            &req.id,
            serde_json::json!({
                "ok": true,
                "repository_id": repository_id,
                "protocol": "vox.orchestrator_daemon/v1",
                "version": env!("CARGO_PKG_VERSION"),
                "caller_role": ping_caller_role(),
                "profile": ping_profile(),
                "db_attached": orch.db().is_some(),
            }),
        ),
        orch_daemon_method::WORKSPACE_JOURNEY => {
            let hint = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            let repo = vox_repository::discover_repository_or_fallback(&hint);
            let mut diag = vox_db::workspace_journey_diagnostics_json(&repo.root, repository_id);
            if let Some(obj) = diag.as_object_mut() {
                obj.insert(
                    "daemon_repository_id".to_string(),
                    serde_json::Value::String(repository_id.to_string()),
                );
                obj.insert(
                    "discovered_repository_id".to_string(),
                    serde_json::Value::String(repo.repository_id.clone()),
                );
            }
            response_result(&req.id, diag)
        }
        orch_daemon_method::RELOAD_CONFIG => {
            // Hot-reload orchestrator configuration from Vox.toml and ~/.vox/config.toml
            orch.reload_config();
            vox_config::inference::reload_flat_user_llm_config();
            response_result(&req.id, serde_json::json!({ "ok": true }))
        }
        "orch.lease.acquire" => {
            let client_kind = req
                .params
                .get("client_kind")
                .and_then(|x| x.as_str())
                .unwrap_or("unknown");
            let pid = req
                .params
                .get("pid")
                .and_then(|x| x.as_u64())
                .and_then(|p| u32::try_from(p).ok());
            let conn_id = req.params.get("conn_id").and_then(|x| x.as_u64());
            let ttl = req
                .params
                .get("ttl_secs")
                .and_then(|x| x.as_u64())
                .map(std::time::Duration::from_secs);
            let (lease_id, transition) =
                global_lease_registry().acquire(client_kind, pid, conn_id, ttl);
            response_result(
                &req.id,
                serde_json::json!({
                    "lease_id": lease_id,
                    "first_lease": transition == Some(Transition::FirstLeaseAcquired),
                }),
            )
        }
        "orch.lease.heartbeat" => {
            let Some(lease_id) = req.params.get("lease_id").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.lease_id (string) required");
            };
            let ok = global_lease_registry().heartbeat(lease_id);
            response_result(&req.id, serde_json::json!({ "ok": ok }))
        }
        "orch.lease.release" => {
            let Some(lease_id) = req.params.get("lease_id").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.lease_id (string) required");
            };
            let (released, transition) = global_lease_registry().release(lease_id);
            response_result(
                &req.id,
                serde_json::json!({
                    "released": released,
                    "last_lease_released": transition == Some(Transition::LastLeaseReleased),
                }),
            )
        }
        "orch.lease.list" => {
            let list = global_lease_registry().list();
            response_result(&req.id, serde_json::json!({ "leases": list }))
        }
        orch_daemon_method::UNDO_OPERATION => {
            let Some(op_id_str) = req.params.get("op_id").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.op_id (string) required");
            };
            let num_str = op_id_str.trim_start_matches("OP-");
            let Ok(num) = num_str.parse::<u64>() else {
                return response_err(
                    &req.id,
                    "params.op_id must be a valid OperationId (e.g. OP-000007)",
                );
            };
            match orch.undo_operation(crate::oplog::OperationId(num)).await {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::REDO_OPERATION => {
            let Some(op_id_str) = req.params.get("op_id").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.op_id (string) required");
            };
            let num_str = op_id_str.trim_start_matches("OP-");
            let Ok(num) = num_str.parse::<u64>() else {
                return response_err(
                    &req.id,
                    "params.op_id must be a valid OperationId (e.g. OP-000007)",
                );
            };
            match orch.redo_operation(crate::oplog::OperationId(num)).await {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::STATUS => {
            response_result(&req.id, status_snapshot_json(&orch, Some(repository_id)))
        }
        orch_daemon_method::TASK_STATUS => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.task_lifecycle_status_label(TaskId(task_id)) {
                Some(label) => response_result(&req.id, serde_json::json!({ "status": label })),
                None => response_err(&req.id, format!("task {task_id} not found")),
            }
        }
        orch_daemon_method::SPAWN_AGENT => {
            let Some(name) = req.params.get("name").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.name (string) required");
            };
            let name = name.trim();
            if name.is_empty() {
                return response_err(&req.id, "params.name must be non-empty");
            }
            match orch.spawn_agent(name) {
                Ok(id) => response_result(&req.id, serde_json::json!({ "agent_id": id.0 })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::AGENT_IDS => {
            let ids: Vec<u64> = orch.agent_ids().into_iter().map(|a| a.0).collect();
            response_result(&req.id, serde_json::json!({ "agent_ids": ids }))
        }
        orch_daemon_method::SUBAGENT_TREE => {
            // Phase D Task D2: the daemon RPC counterpart of `vox-gui`'s
            // `list_subagent_tree` Tauri command (crates/vox-gui/src/commands/mission_control.rs),
            // which has been calling this method since it was added but had no
            // handler here — every call previously fell through to the
            // catch-all `Method not found` arm below, so the GUI's SubAgents
            // surface always rendered empty. Field names/shapes here must match
            // `SubagentTreeNode`/`SubagentTreeEdge` on the Tauri and TS sides:
            // `task_id` mirrors those callers' existing 0-as-unset convention
            // for an absent `source_task_id` (see `record_lineage_event`'s own
            // `task_id.unwrap_or(0)` in orchestrator/core/lineage.rs).
            // `chat_session_id`/`origin_turn_id` (Phase D Task D1) ride along
            // as additional fields for D3 correlation surfaces to consume.
            let snapshot = orch.topology_snapshot();
            let tree: Vec<serde_json::Value> = snapshot
                .delegation_edges
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "task_id": e.source_task_id.map(|t| t.0).unwrap_or(0),
                        "agent_id": e.child_agent_id.0,
                        "parent_agent_id": e.parent_agent_id.0,
                        "source_task_id": e.source_task_id.map(|t| t.0),
                        "reason": e.reason,
                        "chat_session_id": e.chat_session_id,
                        "origin_turn_id": e.origin_turn_id,
                    })
                })
                .collect();
            response_result(&req.id, serde_json::json!({ "tree": tree }))
        }
        orch_daemon_method::SUBMIT_TASK => {
            let Some(description) = req.params.get("description").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.description (string) required");
            };
            // `.filter(|v| !v.is_null())` treats an explicit JSON `null` the
            // same as an omitted key — callers that always serialize an
            // `Option<T>` field (rather than skip it when `None`) send
            // `"field": null`, which is `Some(&Value::Null)` from `.get()`,
            // not `None`; without this, deserializing null into a non-Option
            // target type fails with a confusing "invalid type: null,
            // expected ..." error instead of using the default.
            let file_manifest = match req.params.get("file_manifest").filter(|v| !v.is_null()) {
                Some(v) => match serde_json::from_value::<Vec<FileAffinity>>(v.clone()) {
                    Ok(m) => m,
                    Err(e) => return response_err(&req.id, format!("invalid file_manifest: {e}")),
                },
                None => Vec::new(),
            };
            let priority = match req.params.get("priority").filter(|v| !v.is_null()) {
                Some(v) => match serde_json::from_value::<TaskPriority>(v.clone()) {
                    Ok(p) => Some(p),
                    Err(e) => return response_err(&req.id, format!("invalid priority: {e}")),
                },
                None => None,
            };
            let target_agent = req
                .params
                .get("target_agent")
                .and_then(|x| x.as_str())
                .map(ToString::to_string);
            let capability_requirements = match req.params.get("capability_requirements") {
                Some(v) => match serde_json::from_value::<crate::TaskCapabilityHints>(v.clone()) {
                    Ok(c) => Some(c),
                    Err(e) => {
                        return response_err(
                            &req.id,
                            format!("invalid capability_requirements: {e}"),
                        );
                    }
                },
                None => None,
            };
            let mut enqueue_hints = match req.params.get("enqueue_hints") {
                Some(v) => match serde_json::from_value::<TaskEnqueueHints>(v.clone()) {
                    Ok(h) => Some(h),
                    Err(e) => return response_err(&req.id, format!("invalid enqueue_hints: {e}")),
                },
                None => None,
            };
            // Explicit top-level `task_category` hint from the chat composer (or
            // any other caller). A typo/unknown value silently falls back to
            // `TaskCategory::General` via the generated `FromStr` impl rather
            // than erroring - safe-by-default here since it only affects
            // routing, never crashes or produces a wrong-but-plausible category.
            let task_category = req
                .params
                .get("task_category")
                .filter(|v| !v.is_null())
                .and_then(|x| x.as_str())
                .and_then(|s| s.parse::<crate::TaskCategory>().ok());
            if let Some(category) = task_category {
                enqueue_hints
                    .get_or_insert_with(TaskEnqueueHints::default)
                    .task_category = Some(category);
            }
            // Opt-in, per-session grounding-check toggle from the chat composer
            // (see docs/superpowers/plans/2026-07-20-chat-flow-docking-redesign.md
            // Phase D). Same null-safe idiom as `task_category` above.
            let grounding_check_enabled = req
                .params
                .get("grounding_check_enabled")
                .filter(|v| !v.is_null())
                .and_then(|v| v.as_bool());
            if let Some(enabled) = grounding_check_enabled {
                enqueue_hints
                    .get_or_insert_with(TaskEnqueueHints::default)
                    .grounding_check_enabled = Some(enabled);
            }
            // Phase D Task D1/D3: `vox-gui`'s `submit_task_params`
            // (crates/vox-gui/src/commands/control_plane.rs) has been sending
            // this top-level `chat_session_id` key since it was added, but
            // nothing here ever read it — every background `/spawn`/task-mode
            // dispatch silently lost its originating chat session before this
            // fix. Same null-safe idiom as `task_category`/`grounding_check_enabled`
            // above.
            let chat_session_id = req
                .params
                .get("chat_session_id")
                .filter(|v| !v.is_null())
                .and_then(|x| x.as_str())
                .map(str::to_string)
                .filter(|s| !s.trim().is_empty());
            if let Some(chat_session_id) = chat_session_id {
                enqueue_hints
                    .get_or_insert_with(TaskEnqueueHints::default)
                    .chat_session_id = Some(chat_session_id);
            }
            let project_id = req
                .params
                .get("project_id")
                .filter(|v| !v.is_null())
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(project_id) = project_id {
                enqueue_hints
                    .get_or_insert_with(TaskEnqueueHints::default)
                    .project_id = Some(project_id);
            }
            let repository_id = req
                .params
                .get("repository_id")
                .filter(|v| !v.is_null())
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(repository_id) = repository_id {
                enqueue_hints
                    .get_or_insert_with(TaskEnqueueHints::default)
                    .repository_id = Some(repository_id);
            }
            let session_id = req
                .params
                .get("session_id")
                .and_then(|x| x.as_str())
                .map(ToString::to_string);
            let tenant_id = req
                .params
                .get("tenant_id")
                .and_then(|x| x.as_str())
                .map(ToString::to_string);
            // Near-duplicate scan over live (queued + in-progress) tasks. When a
            // near-duplicate exists and the caller did not opt in, refuse and
            // report which task it matched so the GUI can offer merge/skip.
            let allow_duplicate = req
                .params
                .get("allow_duplicate")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            let duplicate_of = orch
                .all_tasks()
                .iter()
                .filter(|t| {
                    crate::services::similarity::jaccard(&t.description, description)
                        >= crate::services::similarity::NEAR_DUPLICATE_THRESHOLD
                })
                .map(|t| t.id.0)
                .next();
            if let Some(dup) = duplicate_of {
                if !allow_duplicate {
                    return response_result(
                        &req.id,
                        serde_json::json!({ "task_id": null, "duplicate_of": dup }),
                    );
                }
            }
            match orch
                .submit_task_with_agent(
                    description.to_string(),
                    file_manifest,
                    priority,
                    target_agent,
                    capability_requirements,
                    enqueue_hints,
                    session_id,
                    tenant_id,
                )
                .await
            {
                Ok(task_id) => response_result(
                    &req.id,
                    serde_json::json!({ "task_id": task_id.0, "duplicate_of": duplicate_of }),
                ),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::COMPLETE_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let attestation = match req.params.get("attestation") {
                Some(v) if v.is_null() => None,
                Some(v) => match serde_json::from_value::<CompletionAttestation>(v.clone()) {
                    Ok(a) => Some(a),
                    Err(e) => return response_err(&req.id, format!("invalid attestation: {e}")),
                },
                None => None,
            };
            match orch
                .complete_task_with_attestation(TaskId(task_id), attestation)
                .await
            {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::FAIL_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let reason = req
                .params
                .get("reason")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            match orch.fail_task(TaskId(task_id), reason).await {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::CANCEL_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.cancel_task(TaskId(task_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::INTERRUPT_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.interrupt_task(TaskId(task_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::REORDER_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let priority = match req.params.get("priority").and_then(|x| x.as_str()) {
                Some("urgent") => TaskPriority::Urgent,
                Some("background") => TaskPriority::Background,
                Some("normal") | None => TaskPriority::Normal,
                Some(other) => {
                    return response_err(
                        &req.id,
                        format!("invalid priority '{other}' (expected urgent|normal|background)"),
                    );
                }
            };
            match orch.reorder_task(TaskId(task_id), priority) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::LIST_TASKS => {
            let assignments = orch.task_assignments_copy();
            let tasks: Vec<serde_json::Value> = orch
                .all_tasks()
                .into_iter()
                .map(|t| {
                    let agent_id = assignments.get(&t.id).map(|a| a.0);
                    let lifecycle = orch
                        .task_lifecycle_status_label(t.id)
                        .unwrap_or_else(|| "unknown".to_string());
                    let write_files: Vec<String> = t
                        .file_manifest
                        .iter()
                        .filter(|f| matches!(f.access, crate::AccessKind::Write))
                        .map(|f| f.path.to_string_lossy().to_string())
                        .collect();
                    serde_json::json!({
                        "id": t.id.0,
                        "description": t.description,
                        "priority": t.priority,            // raw: "Urgent"|"Normal"|"Background"
                        "status": t.status,
                        "lifecycle": lifecycle,            // raw: "Completed"|"InProgress"|"Blocked"|"Queued"
                        "category": t.task_category,       // raw: "General"|"Chat"|... (TaskCategory)
                        "agent_id": agent_id,
                        "session_id": t.session_id,
                        "chat_session_id": t.chat_session_id,
                        "project_id": t.project_id,
                        "repository_id": t.repository_id,
                        "estimated_complexity": t.estimated_complexity,
                        "depends_on": t.depends_on.iter().map(|d| d.0).collect::<Vec<u64>>(),
                        "write_files": write_files,
                        // A2A remote delegation: the mesh node that claimed this
                        // task (null when executing locally).
                        "remote_node": t
                            .populi_remote_delegate
                            .as_ref()
                            .and_then(|d| d.claimer_node_id.clone()),
                    })
                })
                .collect();
            response_result(&req.id, serde_json::json!({ "tasks": tasks }))
        }
        orch_daemon_method::EDIT_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let description = match req.params.get("description") {
                None => None,
                Some(serde_json::Value::String(s)) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        return response_err(&req.id, "description must be non-empty");
                    }
                    Some(trimmed.to_string())
                }
                Some(_) => {
                    return response_err(&req.id, "params.description must be a string");
                }
            };
            let repo_update = match req.params.get("repository_id") {
                None => None,
                Some(serde_json::Value::Null) => Some(None),
                Some(serde_json::Value::String(s)) => {
                    let trimmed = s.trim().to_string();
                    Some(if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed)
                    })
                }
                Some(_) => {
                    return response_err(&req.id, "params.repository_id must be a string or null");
                }
            };
            let priority = match req.params.get("priority") {
                None => None,
                Some(v) => {
                    let Some(raw) = v.as_u64() else {
                        return response_err(
                            &req.id,
                            "params.priority must be an integer (0, 1, or 2)",
                        );
                    };
                    if raw > 2 {
                        return response_err(
                            &req.id,
                            format!("params.priority {raw} out of range (expected 0, 1, or 2)"),
                        );
                    }
                    Some(TaskPriority::from_u8(raw as u8))
                }
            };
            let parse_path_list = |field: &str| -> Result<Option<Vec<String>>, String> {
                match req.params.get(field) {
                    None => Ok(None),
                    Some(serde_json::Value::Array(arr)) => {
                        let mut out = Vec::with_capacity(arr.len());
                        for item in arr {
                            let Some(s) = item.as_str() else {
                                return Err(format!("params.{field} entries must be strings"));
                            };
                            let trimmed = s.trim();
                            if trimmed.is_empty() {
                                return Err(format!(
                                    "params.{field} entries must be non-empty strings"
                                ));
                            }
                            out.push(trimmed.to_string());
                        }
                        Ok(Some(out))
                    }
                    Some(_) => Err(format!("params.{field} must be an array of strings")),
                }
            };
            let write_files = match parse_path_list("write_files") {
                Ok(v) => v,
                Err(msg) => return response_err(&req.id, msg),
            };
            let read_files = match parse_path_list("read_files") {
                Ok(v) => v,
                Err(msg) => return response_err(&req.id, msg),
            };
            let depends_on = match req.params.get("depends_on") {
                None => None,
                Some(serde_json::Value::Array(arr)) => {
                    let mut out = Vec::with_capacity(arr.len());
                    for item in arr {
                        let Some(dep) = item.as_u64() else {
                            return response_err(
                                &req.id,
                                "params.depends_on entries must be unsigned integers",
                            );
                        };
                        if dep == task_id {
                            return response_err(
                                &req.id,
                                format!("task {task_id} cannot depend on itself"),
                            );
                        }
                        out.push(TaskId(dep));
                    }
                    Some(out)
                }
                Some(_) => {
                    return response_err(
                        &req.id,
                        "params.depends_on must be an array of unsigned integers",
                    );
                }
            };
            if description.is_none()
                && repo_update.is_none()
                && priority.is_none()
                && write_files.is_none()
                && read_files.is_none()
                && depends_on.is_none()
            {
                return response_err(
                    &req.id,
                    "at least one editable field (description, repository_id, priority, write_files, read_files, depends_on) required",
                );
            }
            let agents = crate::sync_lock::rw_read(&orch.agents);
            let mut found = false;
            for queue_lock in agents.values() {
                let mut queue = crate::sync_lock::rw_write(queue_lock);
                if let Some(task) = queue.all_tasks_mut().find(|t| t.id == TaskId(task_id)) {
                    if !matches!(task.status, crate::TaskStatus::Queued) {
                        return response_err(
                            &req.id,
                            format!("task {task_id} is {} and cannot be edited", task.status),
                        );
                    }
                    if let Some(desc) = description.clone() {
                        task.description = desc;
                    }
                    if let Some(repo) = repo_update.clone() {
                        task.repository_id = repo;
                    }
                    if let Some(ws) = write_files.clone() {
                        task.file_manifest
                            .retain(|f| !matches!(f.access, crate::AccessKind::Write));
                        for path in ws {
                            task.file_manifest.push(FileAffinity::write(path));
                        }
                    }
                    if let Some(rs) = read_files.clone() {
                        task.file_manifest
                            .retain(|f| !matches!(f.access, crate::AccessKind::Read));
                        for path in rs {
                            task.file_manifest.push(FileAffinity::read(path));
                        }
                    }
                    if let Some(deps) = depends_on.clone() {
                        task.depends_on = deps;
                    }
                    found = true;
                }
                if found {
                    if let Some(prio) = priority {
                        queue.reorder(TaskId(task_id), prio);
                    }
                    break;
                }
            }
            if !found {
                return response_err(&req.id, format!("task {task_id} not found in any queue"));
            }
            response_result(&req.id, serde_json::json!({ "ok": true }))
        }
        orch_daemon_method::SET_MESH_POLICY => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let Some(policy_val) = req.params.get("policy") else {
                return response_err(&req.id, "params.policy required");
            };
            let policy =
                match serde_json::from_value::<crate::types::MeshPolicy>(policy_val.clone()) {
                    Ok(p) => p,
                    Err(e) => return response_err(&req.id, format!("invalid policy: {e}")),
                };
            match orch.set_task_mesh_policy(TaskId(task_id), policy) {
                Ok(()) => {
                    response_result(&req.id, serde_json::json!({ "ok": true, "message": "ok" }))
                }
                Err(e) => response_err(&req.id, e),
            }
        }
        orch_daemon_method::DRAIN_AGENT => {
            let Some(agent_id) = req.params.get("agent_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.agent_id (u64) required");
            };
            match orch.drain_agent(crate::AgentId(agent_id)) {
                Ok(drained) => response_result(
                    &req.id,
                    serde_json::json!({ "drained_count": drained.len() }),
                ),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::REBALANCE => {
            let rebalanced = orch.rebalance();
            response_result(&req.id, serde_json::json!({ "rebalanced": rebalanced }))
        }
        orch_daemon_method::SPAWN_AGENT_EXT => {
            let Some(name) = req.params.get("name").and_then(|x| x.as_str()) else {
                return response_err(&req.id, "params.name (string) required");
            };
            let dynamic = req
                .params
                .get("dynamic")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let parent_agent_id = req
                .params
                .get("parent_agent_id")
                .and_then(|x| x.as_u64())
                .map(crate::AgentId);
            let source_task_id = req
                .params
                .get("source_task_id")
                .and_then(|x| x.as_u64())
                .map(TaskId);
            let delegation_reason = req.params.get("delegation_reason").and_then(|x| x.as_str());
            let chat_session_id = req
                .params
                .get("chat_session_id")
                .and_then(|x| x.as_str())
                .map(str::to_string);
            let origin_turn_id = req
                .params
                .get("origin_turn_id")
                .and_then(|x| x.as_str())
                .map(str::to_string);
            let res = if dynamic {
                orch.spawn_dynamic_agent_with_parent(
                    name,
                    parent_agent_id,
                    delegation_reason,
                    source_task_id,
                    None,
                    chat_session_id,
                    origin_turn_id,
                )
            } else {
                orch.spawn_agent(name)
            };
            match res {
                Ok(id) => response_result(&req.id, serde_json::json!({ "agent_id": id.0 })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::RETIRE_AGENT => {
            let Some(agent_id) = req.params.get("agent_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.agent_id (u64) required");
            };
            match orch.retire_agent(crate::AgentId(agent_id)).await {
                Ok(remaining) => response_result(
                    &req.id,
                    serde_json::json!({ "remaining_tasks": remaining.len() }),
                ),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::PAUSE_AGENT => {
            let Some(agent_id) = req.params.get("agent_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.agent_id (u64) required");
            };
            match orch.pause_agent(crate::AgentId(agent_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::RESUME_AGENT => {
            let Some(agent_id) = req.params.get("agent_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.agent_id (u64) required");
            };
            match orch.resume_agent(crate::AgentId(agent_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::DOUBT_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let reason = req
                .params
                .get("reason")
                .and_then(|x| x.as_str())
                .map(ToString::to_string);
            let assigned = orch.agent_assigned_to_task(TaskId(task_id));
            let reason_for_oplog = reason.clone();
            match orch.doubt_task(TaskId(task_id), reason) {
                Ok(outcome) => {
                    // T1.2: durable TaskDoubted BEFORE the bus broadcast, mirroring the MCP
                    // `doubt_task` tool's wiring (task_tools/lifecycle.rs) for this second
                    // (daemon RPC) call path into `Orchestrator::doubt_task`. `doubt_task`
                    // no longer emits on the event bus itself — we record durably first,
                    // then broadcast via `emit_doubt_events`.
                    orch.record_operation(
                        assigned.unwrap_or(crate::AgentId(0)),
                        crate::oplog::OperationKind::TaskDoubted {
                            task_id,
                            reason: reason_for_oplog,
                        },
                        format!("Task {task_id} doubted"),
                        None,
                        None,
                        None,
                        None,
                    )
                    .await;
                    // T1.1 follow-up: durable FeedbackRequested{kind:"doubt"} for the
                    // Doubt-kind feedback item, mirroring the MCP doubt_task tool's
                    // wiring (task_tools/lifecycle.rs) for this call path too.
                    orch.record_operation(
                        assigned.unwrap_or(crate::AgentId(0)),
                        crate::oplog::OperationKind::FeedbackRequested {
                            request_id: outcome.feedback_id.0.clone(),
                            task_id: Some(task_id),
                            kind: "doubt".into(),
                        },
                        format!("Feedback requested (doubt): {}", outcome.feedback_id.0),
                        None,
                        None,
                        None,
                        None,
                    )
                    .await;
                    orch.emit_doubt_events(TaskId(task_id), &outcome);
                    response_result(&req.id, serde_json::json!({ "ok": true }))
                }
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::OVERRULE_TASK => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            let reason = req
                .params
                .get("reason")
                .and_then(|x| x.as_str())
                .map(ToString::to_string);
            match orch.overrule_task(TaskId(task_id), reason) {
                Ok(outcome) => {
                    // T1.2 follow-up: durable TaskComplete BEFORE the bus broadcast,
                    // mirroring the MCP resolve-feedback overrule wiring in
                    // feedback_tools.rs for this call path too.
                    orch.record_operation(
                        outcome.agent_id,
                        crate::oplog::OperationKind::TaskComplete { task_id },
                        format!("Task {} overruled", task_id),
                        None,
                        None,
                        None,
                        None,
                    )
                    .await;
                    orch.emit_overrule_events(&outcome);
                    response_result(&req.id, serde_json::json!({ "ok": true }))
                }
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::APPROVE_PLAN => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.pav_advance_to_acting(TaskId(task_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::SKIP_VERIFY => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.pav_skip_verify(TaskId(task_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::FORCE_VERIFY => {
            let Some(task_id) = req.params.get("task_id").and_then(|x| x.as_u64()) else {
                return response_err(&req.id, "params.task_id (u64) required");
            };
            match orch.pav_force_verify(TaskId(task_id)) {
                Ok(()) => response_result(&req.id, serde_json::json!({ "ok": true })),
                Err(e) => response_err(&req.id, format!("{e}")),
            }
        }
        orch_daemon_method::VCS_ISOLATION_STATUS => {
            let v = crate::json_vcs_facade::isolation_status_json(&orch);
            response_result(&req.id, v)
        }
        orch_daemon_method::VCS_ISOLATION_SET_STRATEGY => {
            handle_vcs_isolation_set_strategy(&req.id, &orch, &req.params)
        }
        orch_daemon_method::SAFETY_BUDGET_SIGNALS => {
            let budget_manager = orch.budget_manager_handle();
            let bm = crate::sync_lock::rw_read(&*budget_manager);
            let status = orch.status();
            let agents: Vec<serde_json::Value> = status
                .agents
                .iter()
                .map(|a| {
                    let signal = bm.agent_budget_signal(a.id);
                    serde_json::json!({
                        "id": a.id.0,
                        "name": a.name,
                        "signal": signal,
                    })
                })
                .collect();
            response_result(&req.id, serde_json::json!({ "agents": agents }))
        }
        orch_daemon_method::SAFETY_LEDGER => {
            let filter_agent = req.params.get("agent_id").and_then(|x| x.as_u64());
            let ledger_handle = orch.tool_ledger_handle();
            let ledger = crate::sync_lock::rw_read(&ledger_handle);
            let snapshot = ledger.snapshot();
            let receipts: Vec<serde_json::Value> = snapshot
                .iter()
                .filter(|(_, (aid, _))| filter_agent.is_none_or(|target| aid.0 == target))
                .map(|(id, (aid, tool))| {
                    serde_json::json!({
                        "receipt_id": id,
                        "agent_id": aid.0,
                        "tool_name": tool,
                    })
                })
                .collect();
            response_result(&req.id, serde_json::json!({ "receipts": receipts }))
        }
        orch_daemon_method::SAFETY_LOCKS => {
            let snapshot = orch.resource_locks().snapshot();
            let locks: Vec<serde_json::Value> = snapshot
                .iter()
                .map(|lock| {
                    serde_json::json!({
                        "resource_id": lock.resource_id,
                        "kind": lock.kind,
                        "holder": lock.holder.0,
                        "expires_ms": lock.expires_ms,
                    })
                })
                .collect();
            response_result(&req.id, serde_json::json!({ "locks": locks }))
        }
        orch_daemon_method::ATTENTION_SNAPSHOT => {
            let budget_manager = orch.budget_manager_handle();
            let bm = crate::sync_lock::rw_read(&*budget_manager);
            let snap = bm.attention_snapshot();

            let config_handle = orch.config_handle();
            let config = crate::sync_lock::rw_read(&*config_handle);

            response_result(
                &req.id,
                serde_json::json!({
                    "snapshot": snap,
                    "config": {
                        "attention_enabled": config.attention_enabled,
                        "attention_budget_ms": config.attention_budget_ms,
                        "attention_alert_threshold": config.attention_alert_threshold,
                    },
                }),
            )
        }
        other => response_err(&req.id, format!("unknown method: {other}")),
    }
}

/// Apply the default and/or a per-agent isolation override against the live
/// `IsolationPlan`, then return the fresh status. Parity with
/// `POST /api/v2/vcs/isolation/strategy`: `strategy_default` sets the baseline;
/// an `agent_id` with `strategy` present sets/clears that agent's override
/// (`null` clears); at least one of the two must be supplied.
fn handle_vcs_isolation_set_strategy(
    id: &str,
    orch: &Arc<Orchestrator>,
    params: &serde_json::Value,
) -> DispatchResponse {
    use crate::isolation::IsolationStrategy;

    let parse_strategy = |v: &serde_json::Value| -> Result<IsolationStrategy, String> {
        serde_json::from_value::<IsolationStrategy>(v.clone())
            .map_err(|e| format!("invalid strategy: {e}"))
    };

    let default = match params.get("strategy_default") {
        None | Some(serde_json::Value::Null) => None,
        Some(v) => match parse_strategy(v) {
            Ok(s) => Some(s),
            Err(e) => return response_err(id, e),
        },
    };
    let agent_id = params.get("agent_id").and_then(|x| x.as_u64());

    if default.is_none() && agent_id.is_none() {
        return response_err(id, "supply strategy_default and/or agent_id (+ strategy)");
    }

    // `strategy` field: absent => leave overrides untouched; present (value or
    // null) => set/clear the override for `agent_id`.
    let override_change: Option<Option<IsolationStrategy>> = match params.get("strategy") {
        None => None,
        Some(serde_json::Value::Null) => Some(None),
        Some(v) => match parse_strategy(v) {
            Ok(s) => Some(Some(s)),
            Err(e) => return response_err(id, e),
        },
    };

    {
        let handle = orch.isolation_policy_handle();
        let mut plan = crate::sync_lock::rw_write(&handle);
        if let Some(d) = default {
            plan.default = d;
        }
        if let Some(agent_id) = agent_id {
            if let Some(change) = override_change {
                plan.set_override(crate::AgentId(agent_id), change);
            }
        }
    }

    let v = crate::json_vcs_facade::isolation_status_json(orch);
    response_result(id, v)
}

#[cfg(test)]
mod isolation_dispatch_tests {
    use super::*;
    use crate::config::OrchestratorConfig;

    fn req(method: &str, params: serde_json::Value) -> DispatchRequest {
        DispatchRequest {
            id: "1".to_string(),
            method: method.to_string(),
            params,
            auth_token: None,
            permission_mode: None,
        }
    }

    fn result_value(resp: &DispatchResponse) -> &serde_json::Value {
        match &resp.payload {
            DispatchPayload::Result { value } => value,
            other => panic!("expected Result payload, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn status_returns_default_and_empty_collections() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::VCS_ISOLATION_STATUS,
                serde_json::json!({}),
            ),
        )
        .await;
        let v = result_value(&resp);
        assert_eq!(v["strategy_default"], "shared_branch");
        assert_eq!(v["per_agent"].as_object().map(|m| m.len()), Some(0));
        assert_eq!(v["active_conflicts"].as_array().map(|a| a.len()), Some(0));
    }

    #[tokio::test]
    async fn set_strategy_default_persists_in_shared_orchestrator() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let set = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::VCS_ISOLATION_SET_STRATEGY,
                serde_json::json!({ "strategy_default": "separate_branches" }),
            ),
        )
        .await;
        assert_eq!(result_value(&set)["strategy_default"], "separate_branches");

        // A subsequent status call against the SAME orchestrator must observe it.
        let status = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::VCS_ISOLATION_STATUS,
                serde_json::json!({}),
            ),
        )
        .await;
        assert_eq!(
            result_value(&status)["strategy_default"],
            "separate_branches"
        );
    }

    #[tokio::test]
    async fn set_then_clear_per_agent_override() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let set = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::VCS_ISOLATION_SET_STRATEGY,
                serde_json::json!({ "agent_id": 7, "strategy": "split_changes" }),
            ),
        )
        .await;
        assert_eq!(result_value(&set)["per_agent"]["7"], "split_changes");

        let clear = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::VCS_ISOLATION_SET_STRATEGY,
                serde_json::json!({ "agent_id": 7, "strategy": serde_json::Value::Null }),
            ),
        )
        .await;
        assert_eq!(
            result_value(&clear)["per_agent"]
                .as_object()
                .map(|m| m.len()),
            Some(0)
        );
    }

    #[tokio::test]
    async fn set_with_no_fields_is_error() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::VCS_ISOLATION_SET_STRATEGY,
                serde_json::json!({}),
            ),
        )
        .await;
        assert!(matches!(resp.payload, DispatchPayload::Error { .. }));
    }

    #[tokio::test]
    async fn invalid_strategy_is_error() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::VCS_ISOLATION_SET_STRATEGY,
                serde_json::json!({ "strategy_default": "bogus" }),
            ),
        )
        .await;
        assert!(matches!(resp.payload, DispatchPayload::Error { .. }));
    }

    /// Phase D Task D2: `orch.subagent_tree` had no handler at all — every real
    /// call fell through to the catch-all "Method not found" arm, so
    /// `vox-gui`'s `list_subagent_tree` Tauri command always resolved an empty
    /// tree. This exercises the real `dispatch_request` RPC path (not the
    /// underlying topology-building logic in isolation): spawn a parent agent,
    /// spawn a dynamic child delegated from it (carrying the Phase D Task D1
    /// `chat_session_id`/`origin_turn_id` fields), then call
    /// `orch.subagent_tree` and confirm the edge comes back non-empty with
    /// those fields intact.
    #[tokio::test]
    async fn subagent_tree_returns_edge_after_spawn() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));

        let empty = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(orch_daemon_method::SUBAGENT_TREE, serde_json::json!({})),
        )
        .await;
        assert_eq!(
            result_value(&empty)["tree"].as_array().map(|a| a.len()),
            Some(0),
            "no spawns yet: tree must be empty, not an error or missing field"
        );

        let spawn_parent = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SPAWN_AGENT_EXT,
                serde_json::json!({ "name": "parent-agent", "dynamic": false }),
            ),
        )
        .await;
        let parent_id = result_value(&spawn_parent)["agent_id"]
            .as_u64()
            .expect("parent agent_id");

        let spawn_child = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SPAWN_AGENT_EXT,
                serde_json::json!({
                    "name": "delegated-child",
                    "dynamic": true,
                    "parent_agent_id": parent_id,
                    "delegation_reason": "test delegation",
                    "chat_session_id": "chat-session-d2",
                    "origin_turn_id": "call_d2_test",
                }),
            ),
        )
        .await;
        let child_id = result_value(&spawn_child)["agent_id"]
            .as_u64()
            .expect("child agent_id");

        let tree_resp = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::SUBAGENT_TREE, serde_json::json!({})),
        )
        .await;
        let tree = result_value(&tree_resp)["tree"]
            .as_array()
            .expect("tree is an array");
        assert_eq!(tree.len(), 1, "exactly one delegation edge after one spawn");
        let edge = &tree[0];
        assert_eq!(edge["agent_id"], child_id);
        assert_eq!(edge["parent_agent_id"], parent_id);
        assert_eq!(edge["reason"], "test delegation");
        assert_eq!(edge["chat_session_id"], "chat-session-d2");
        assert_eq!(edge["origin_turn_id"], "call_d2_test");
    }

    /// Phase D Task D1/D3: `vox-gui`'s `submit_task_params`
    /// (crates/vox-gui/src/commands/control_plane.rs) sends a top-level
    /// `chat_session_id` on every `orch.submit_task` call, but this RPC arm
    /// never read it before this fix — the value was silently discarded, so
    /// no submitted task (e.g. a `/spawn` background dispatch) ever carried
    /// its originating chat session for correlation. Confirms it now lands on
    /// `AgentTask::chat_session_id` via `TaskEnqueueHints`.
    #[tokio::test]
    async fn submit_task_chat_session_id_reaches_the_task() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "fix the login bug",
                    "chat_session_id": "chat-session-d1d3",
                }),
            ),
        )
        .await;
        let task_id = result_value(&resp)["task_id"].as_u64().expect("task_id");
        let task = orch
            .all_tasks()
            .into_iter()
            .find(|t| t.id.0 == task_id)
            .expect("submitted task is findable");
        assert_eq!(task.chat_session_id.as_deref(), Some("chat-session-d1d3"));
    }

    #[tokio::test]
    async fn ping_response_includes_the_running_binary_version() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::default()));
        let resp = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::PING, serde_json::json!({})),
        )
        .await;
        let value = result_value(&resp);
        assert_eq!(
            value.get("version").and_then(|v| v.as_str()),
            Some(env!("CARGO_PKG_VERSION")),
            "ping response must report the running daemon's own workspace version"
        );
        assert!(
            matches!(
                value.get("caller_role").and_then(|v| v.as_str()),
                Some("human") | Some("agent")
            ),
            "ping must report caller_role so the GUI can refuse a non-human adopt"
        );
        assert_eq!(
            value.get("profile").and_then(|v| v.as_str()),
            Some(super::ping_profile().as_str()),
            "ping must report the daemon's capability profile for adopt checks"
        );
    }

    #[test]
    fn ping_profile_is_the_canonical_env_profile() {
        let want = vox_mcp_registry::ActiveProfile::from_env()
            .map(|p| p.id_string())
            .unwrap_or_else(|e| e.to_string());
        assert_eq!(super::ping_profile(), want);
    }
}

#[cfg(test)]
mod task_dispatch_tests {
    use super::*;
    use crate::config::OrchestratorConfig;

    fn req(method: &str, params: serde_json::Value) -> DispatchRequest {
        DispatchRequest {
            id: "1".to_string(),
            method: method.to_string(),
            params,
            auth_token: None,
            permission_mode: None,
        }
    }

    fn result_value(resp: &DispatchResponse) -> &serde_json::Value {
        match &resp.payload {
            DispatchPayload::Result { value } => value,
            other => panic!("expected Result payload, got {other:?}"),
        }
    }

    async fn orch_with_one_task() -> (Arc<Orchestrator>, u64) {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        orch.spawn_agent("a1").unwrap();
        // NOTE: SUBMIT_TASK parses `priority` as the TaskPriority serde enum
        // (Capitalized "Normal"); omit it to default to Normal. Lowercase
        // priority strings are only accepted by REORDER_TASK.
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({ "description": "first task" }),
            ),
        )
        .await;
        let task_id = result_value(&resp)["task_id"].as_u64().unwrap();
        (orch, task_id)
    }

    #[tokio::test]
    async fn submit_task_treats_explicit_null_priority_and_file_manifest_as_omitted() {
        // Reproduces a live bug: a caller that always serializes optional
        // fields sends `"priority": null` / `"file_manifest": null` rather
        // than omitting the keys. Before the fix this returned "invalid
        // priority: invalid type: null, expected string or map" instead of
        // defaulting to Normal priority / an empty manifest.
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        orch.spawn_agent("a1").unwrap();
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "explicit null optional fields",
                    "priority": null,
                    "file_manifest": null,
                }),
            ),
        )
        .await;
        let task_id = result_value(&resp)["task_id"]
            .as_u64()
            .expect("submit succeeds instead of erroring on null priority/file_manifest");

        let list_resp = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let tasks = result_value(&list_resp)["tasks"].as_array().unwrap();
        let t = tasks
            .iter()
            .find(|t| t["id"].as_u64() == Some(task_id))
            .unwrap();
        assert_eq!(t["priority"].as_str(), Some("Normal"));
    }

    #[tokio::test]
    async fn submit_task_with_explicit_chat_category_routes_to_chat_processor_category() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        orch.spawn_agent("a1").unwrap();
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "hi there",
                    "task_category": "chat",
                }),
            ),
        )
        .await;
        let task_id = result_value(&resp)["task_id"].as_u64().unwrap();
        let list_resp = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let tasks = result_value(&list_resp)["tasks"].as_array().unwrap();
        let t = tasks
            .iter()
            .find(|t| t["id"].as_u64() == Some(task_id))
            .unwrap();
        assert_eq!(t["category"].as_str(), Some("chat"));
    }

    #[tokio::test]
    async fn list_tasks_returns_submitted_task_with_fields() {
        let (orch, task_id) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let v = result_value(&resp);
        let tasks = v["tasks"].as_array().expect("tasks array");
        assert_eq!(tasks.len(), 1);
        let t = &tasks[0];
        assert_eq!(t["id"].as_u64(), Some(task_id));
        assert_eq!(t["description"].as_str(), Some("first task"));
        assert!(t["priority"].is_string());
        assert!(t["lifecycle"].is_string());
        assert!(t.get("agent_id").is_some());
        assert!(t["write_files"].is_array());
        // remote_node key is always present (null for a locally-executing task).
        assert!(t.get("remote_node").is_some());
        assert!(t["remote_node"].is_null());
    }

    #[tokio::test]
    async fn edit_task_rewrites_description_of_queued_task() {
        let (orch, task_id) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::EDIT_TASK,
                serde_json::json!({ "task_id": task_id, "description": "rewritten" }),
            ),
        )
        .await;
        assert_eq!(result_value(&resp)["ok"], true);

        let list = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let tasks = result_value(&list)["tasks"].as_array().unwrap();
        assert_eq!(tasks[0]["description"].as_str(), Some("rewritten"));
    }

    #[tokio::test]
    async fn submit_edit_and_list_tasks_roundtrip_project_and_repository_id() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        let submit = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "scoped daemon task",
                    "project_id": "proj-d1",
                    "repository_id": "repo-d1"
                }),
            ),
        )
        .await;
        let task_id = result_value(&submit)["task_id"].as_u64().expect("task_id");

        let list1 = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let tasks1 = result_value(&list1)["tasks"].as_array().unwrap();
        let row1 = tasks1
            .iter()
            .find(|t| t["id"].as_u64() == Some(task_id))
            .expect("task row");
        assert_eq!(row1["project_id"].as_str(), Some("proj-d1"));
        assert_eq!(row1["repository_id"].as_str(), Some("repo-d1"));

        let edit = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::EDIT_TASK,
                serde_json::json!({ "task_id": task_id, "repository_id": "repo-d2" }),
            ),
        )
        .await;
        assert_eq!(result_value(&edit)["ok"], true);

        let clear = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::EDIT_TASK,
                serde_json::json!({ "task_id": task_id, "repository_id": null }),
            ),
        )
        .await;
        assert_eq!(result_value(&clear)["ok"], true);

        let list2 = dispatch_request(
            "rid",
            orch,
            &req(orch_daemon_method::LIST_TASKS, serde_json::json!({})),
        )
        .await;
        let tasks2 = result_value(&list2)["tasks"].as_array().unwrap();
        let row2 = tasks2
            .iter()
            .find(|t| t["id"].as_u64() == Some(task_id))
            .expect("task row after clear");
        assert!(row2["repository_id"].is_null());
    }

    #[tokio::test]
    async fn edit_task_unknown_id_is_error() {
        let (orch, _) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::EDIT_TASK,
                serde_json::json!({ "task_id": 999_999, "description": "x" }),
            ),
        )
        .await;
        assert!(matches!(resp.payload, DispatchPayload::Error { .. }));
    }

    #[tokio::test]
    async fn edit_task_empty_description_is_error() {
        let (orch, task_id) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::EDIT_TASK,
                serde_json::json!({ "task_id": task_id, "description": "  " }),
            ),
        )
        .await;
        assert!(matches!(resp.payload, DispatchPayload::Error { .. }));
    }

    #[tokio::test]
    async fn near_duplicate_blocked_when_not_allowed() {
        let (orch, first_id) = orch_with_one_task().await; // "first task"
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "first task",
                    "allow_duplicate": false,
                }),
            ),
        )
        .await;
        let v = result_value(&resp);
        assert_eq!(v["duplicate_of"].as_u64(), Some(first_id));
        assert!(v["task_id"].is_null());
        assert_eq!(orch.all_tasks().len(), 1);
    }

    #[tokio::test]
    async fn near_duplicate_enqueued_but_flagged_when_allowed() {
        let (orch, first_id) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({ "description": "first task" }), // allow_duplicate defaults true
            ),
        )
        .await;
        let v = result_value(&resp);
        assert!(v["task_id"].as_u64().is_some());
        assert_eq!(v["duplicate_of"].as_u64(), Some(first_id));
        assert_eq!(orch.all_tasks().len(), 2);
    }

    #[tokio::test]
    async fn distinct_task_has_no_duplicate_flag() {
        let (orch, _) = orch_with_one_task().await;
        let resp = dispatch_request(
            "rid",
            orch,
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({ "description": "completely unrelated migration work" }),
            ),
        )
        .await;
        assert!(result_value(&resp)["duplicate_of"].is_null());
    }

    #[tokio::test]
    async fn submit_with_enqueue_hints_carries_tier_and_mode() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        orch.spawn_agent("a1").unwrap();
        let resp = dispatch_request(
            "rid",
            Arc::clone(&orch),
            &req(
                orch_daemon_method::SUBMIT_TASK,
                serde_json::json!({
                    "description": "tiered task",
                    "enqueue_hints": { "model_preference": "mesh", "mode": "plan" }
                }),
            ),
        )
        .await;
        let task_id = result_value(&resp)["task_id"].as_u64().unwrap();
        let task = orch
            .all_tasks()
            .into_iter()
            .find(|t| t.id.0 == task_id)
            .unwrap();
        assert_eq!(task.model_preference.as_deref(), Some("mesh"));
        assert_eq!(task.mode.as_deref(), Some("plan"));
    }
}

/// Optional out-of-band dispatcher for methods that need state the core daemon
/// does not hold — e.g. an MCP `ServerState` for `orch.tool_call` /
/// `orch.resolve_approval` / `orch.list_pending_approvals`. The binary supplies
/// the impl; the library stays free of the heavy MCP layer (no dependency cycle).
#[async_trait::async_trait]
pub trait ExtraDispatch: Send + Sync {
    /// Return `Some(response)` to handle `req`; `None` to fall through to the
    /// built-in `orch.*` dispatch.
    async fn try_handle(&self, req: &DispatchRequest) -> Option<DispatchResponse>;

    /// Serve `req` as a long-lived push stream (e.g. `term.attach`). Return
    /// `Some(result)` to claim it: frames go out through `out` until the stream
    /// ends, then the connection closes (same as the built-in `SUBSCRIBE*`
    /// methods). `None` falls through to `try_handle` / built-in dispatch.
    /// Runs after the daemon auth gate, so a stream never starts unauthenticated.
    async fn try_stream(
        &self,
        _req: &DispatchRequest,
        _out: &mut dyn FrameSink,
    ) -> Option<anyhow::Result<()>> {
        None
    }
}

/// Where a streaming [`ExtraDispatch`] writes its frames (TCP or stdio peer).
#[async_trait::async_trait]
pub trait FrameSink: Send {
    async fn send(&mut self, resp: &DispatchResponse) -> anyhow::Result<()>;
}

struct WriteSink<'a, W>(&'a mut W);

#[async_trait::async_trait]
impl<W: AsyncWriteExt + Unpin + Send> FrameSink for WriteSink<'_, W> {
    async fn send(&mut self, resp: &DispatchResponse) -> anyhow::Result<()> {
        write_frame(&mut *self.0, resp).await
    }
}

/// Several [`ExtraDispatch`] hooks behind one: the first that claims a request wins.
pub struct ChainDispatch(pub Vec<Arc<dyn ExtraDispatch>>);

#[async_trait::async_trait]
impl ExtraDispatch for ChainDispatch {
    async fn try_handle(&self, req: &DispatchRequest) -> Option<DispatchResponse> {
        for ex in &self.0 {
            if let Some(resp) = ex.try_handle(req).await {
                return Some(resp);
            }
        }
        None
    }

    async fn try_stream(
        &self,
        req: &DispatchRequest,
        out: &mut dyn FrameSink,
    ) -> Option<anyhow::Result<()>> {
        for ex in &self.0 {
            if let Some(r) = ex.try_stream(req, out).await {
                return Some(r);
            }
        }
        None
    }
}

/// Run one non-subscribe request to a [`DispatchResponse`], catching panics
/// from ExtraDispatch / built-in handlers so the TCP peer always gets a frame.
async fn dispatch_one_framed(
    repository_id: String,
    orch: Arc<Orchestrator>,
    extra: Option<Arc<dyn ExtraDispatch>>,
    req: DispatchRequest,
) -> DispatchResponse {
    let id = req.id.clone();
    let join = tokio::spawn(async move {
        if let Some(ex) = extra.as_ref() {
            if let Some(resp) = ex.try_handle(&req).await {
                return resp;
            }
        }
        dispatch_request(&repository_id, orch, &req).await
    });
    match join.await {
        Ok(resp) => resp,
        Err(join_err) => {
            let msg = if join_err.is_panic() {
                "orchestrator handler panicked; see daemon stderr"
            } else {
                "orchestrator handler task cancelled"
            };
            tracing::error!(error = %join_err, %id, "{msg}");
            response_err(id, msg)
        }
    }
}

async fn handle_connection(
    mut socket: TcpStream,
    repository_id: String,
    orch: Arc<Orchestrator>,
    extra: Option<Arc<dyn ExtraDispatch>>,
    token: Option<Arc<str>>,
) -> anyhow::Result<()> {
    let conn_id = next_connection_id();
    let (read_half, mut write_half) = socket.split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    let res: anyhow::Result<()> = async {
        loop {
            line.clear();
            let n = reader.read_line(&mut line).await?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut req = match serde_json::from_str::<DispatchRequest>(trimmed) {
                Ok(req) => req,
                Err(e) => {
                    let resp = response_err("0", format!("invalid DispatchRequest JSON: {e}"));
                    write_frame(&mut write_half, &resp).await?;
                    continue;
                }
            };
            // Inject conn_id into lease acquire requests if not explicitly specified.
            if req.method == "orch.lease.acquire" {
                if let Some(obj) = req.params.as_object_mut() {
                    if !obj.contains_key("conn_id") {
                        obj.insert("conn_id".into(), serde_json::json!(conn_id));
                    }
                }
            }
            // Auth gate (T0.2): every method — including SUBSCRIBE/SUBSCRIBE_EVENTS
            // and the `extra` dispatch — must pass this check before being handled.
            // Only enforced when the daemon has a configured token; a wrong or
            // missing token gets a clear error response and the connection is left
            // open (matching the invalid-JSON-parse path) so a client can retry
            // with a corrected token on the same connection. The byte comparison
            // itself is constant-time (mirroring the HTTP gateway's bearer-token
            // check) to avoid a timing side channel on the secret; the `is_some()`
            // branch above is not secret-dependent, so it does not need to be.
            if let Some(expected) = token.as_deref() {
                let provided = req.auth_token.as_deref().unwrap_or("");
                if !constant_time_eq(provided.as_bytes(), expected.as_bytes()) {
                    let resp = response_err(
                        &req.id,
                        "unauthorized: missing or invalid daemon auth token",
                    );
                    write_frame(&mut write_half, &resp).await?;
                    continue;
                }
            }
            if req.method == orch_daemon_method::SUBSCRIBE {
                // Long-lived push stream; returns when the peer disconnects.
                stream_status_events(&req.id, &orch, &mut write_half).await?;
                break;
            }
            if req.method == orch_daemon_method::SUBSCRIBE_EVENTS {
                let from_offset = parse_from_offset(&req.params);
                stream_agent_events_from(&req.id, &orch, &mut write_half, from_offset).await?;
                break;
            }
            if let Some(ex) = extra.as_ref() {
                if let Some(r) = ex.try_stream(&req, &mut WriteSink(&mut write_half)).await {
                    r?;
                    break;
                }
            }
            let resp =
                dispatch_one_framed(repository_id.clone(), orch.clone(), extra.clone(), req).await;
            write_frame(&mut write_half, &resp).await?;
        }
        Ok(())
    }
    .await;

    // Disconnect cleanup: release all leases bound to this connection
    global_lease_registry().release_conn_leases(conn_id);

    res
}

/// Parse the optional `params.from_offset` (T1.3 replay cursor) from a
/// `SUBSCRIBE_EVENTS` request. Absent/non-numeric yields `None`, reproducing
/// today's live-tail-only behavior — this is intentionally lenient (no error
/// response for a malformed value) since a subscribe request has no normal
/// error-response path once streaming begins.
fn parse_from_offset(params: &serde_json::Value) -> Option<u64> {
    params.get("from_offset").and_then(|v| v.as_u64())
}

/// Accept connections until `listener` is dropped (runs forever on success).
pub async fn serve_listener(
    listener: TcpListener,
    bind_display: String,
    repository_id: String,
    orch: Arc<Orchestrator>,
) -> anyhow::Result<()> {
    serve_listener_with_extra(listener, bind_display, repository_id, orch, None, None).await
}

/// [`serve_listener`] with an optional [`ExtraDispatch`] hook (the daemon binary
/// wires one carrying its MCP `ServerState`) and an optional daemon auth
/// `token` (T0.2) — when `Some`, every connection must present a matching
/// `DispatchRequest.auth_token` or is rejected before any dispatch.
pub async fn serve_listener_with_extra(
    listener: TcpListener,
    bind_display: String,
    repository_id: String,
    orch: Arc<Orchestrator>,
    extra: Option<Arc<dyn ExtraDispatch>>,
    token: Option<Arc<str>>,
) -> anyhow::Result<()> {
    tracing::info!(bind = %bind_display, "vox-orchestrator-d listening");
    loop {
        let (socket, peer) = listener.accept().await?;
        tracing::debug!(%peer, "orch daemon accepted");
        let repo = repository_id.clone();
        let o = orch.clone();
        let ex = extra.clone();
        let tok = token.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, repo, o, ex, tok).await {
                tracing::debug!(error = %e, "orch daemon connection closed with error");
            }
        });
    }
}

/// Bind `bind` then [`serve_listener`].
pub async fn run_tcp_server(
    bind: &str,
    repository_id: String,
    orch: Arc<Orchestrator>,
) -> anyhow::Result<()> {
    run_tcp_server_with_extra(bind, repository_id, orch, None, None).await
}

/// [`run_tcp_server`] with an optional [`ExtraDispatch`] hook and an optional
/// daemon auth `token` (T0.2).
pub async fn run_tcp_server_with_extra(
    bind: &str,
    repository_id: String,
    orch: Arc<Orchestrator>,
    extra: Option<Arc<dyn ExtraDispatch>>,
    token: Option<Arc<str>>,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(bind).await?;
    serve_listener_with_extra(
        listener,
        bind.to_string(),
        repository_id,
        orch,
        extra,
        token,
    )
    .await
}

/// Read newline-delimited [`DispatchRequest`] from stdin; write [`DispatchResponse`] lines to stdout.
pub async fn run_stdio_server(
    repository_id: String,
    orch: Arc<Orchestrator>,
) -> anyhow::Result<()> {
    run_stdio_server_with_extra(repository_id, orch, None).await
}

/// [`run_stdio_server`] with an optional [`ExtraDispatch`] hook.
pub async fn run_stdio_server_with_extra(
    repository_id: String,
    orch: Arc<Orchestrator>,
    extra: Option<Arc<dyn ExtraDispatch>>,
) -> anyhow::Result<()> {
    tracing::info!("vox-orchestrator-d serving on stdio (line-delimited JSON)");
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin);
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req = match serde_json::from_str::<DispatchRequest>(trimmed) {
            Ok(req) => req,
            Err(e) => {
                let resp = response_err("0", format!("invalid DispatchRequest JSON: {e}"));
                write_frame(&mut stdout, &resp).await?;
                continue;
            }
        };
        if req.method == orch_daemon_method::SUBSCRIBE {
            stream_status_events(&req.id, &orch, &mut stdout).await?;
            break;
        }
        if req.method == orch_daemon_method::SUBSCRIBE_EVENTS {
            let from_offset = parse_from_offset(&req.params);
            stream_agent_events_from(&req.id, &orch, &mut stdout, from_offset).await?;
            break;
        }
        if let Some(ex) = extra.as_ref() {
            if let Some(r) = ex.try_stream(&req, &mut WriteSink(&mut stdout)).await {
                r?;
                break;
            }
        }
        let resp =
            dispatch_one_framed(repository_id.clone(), orch.clone(), extra.clone(), req).await;
        write_frame(&mut stdout, &resp).await?;
    }
    Ok(())
}

#[cfg(test)]
mod panic_frame_tests {
    use super::*;
    use crate::OrchestratorConfig;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    struct PanicExtra;

    #[async_trait::async_trait]
    impl ExtraDispatch for PanicExtra {
        async fn try_handle(&self, req: &DispatchRequest) -> Option<DispatchResponse> {
            if req.method == "test.panic" {
                panic!("intentional ExtraDispatch panic for framing test");
            }
            None
        }
    }

    #[tokio::test]
    async fn panicking_extra_dispatch_writes_error_frame_not_eof() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        let extra: Arc<dyn ExtraDispatch> = Arc::new(PanicExtra);
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.expect("accept");
            let _ = handle_connection(socket, "repo".into(), orch, Some(extra), None).await;
        });

        let mut stream = TcpStream::connect(addr).await.expect("connect");
        let (read_half, mut write_half) = stream.split();
        let req = DispatchRequest {
            id: "panic-1".into(),
            method: "test.panic".into(),
            params: serde_json::json!({}),
            auth_token: None,
            permission_mode: None,
        };
        let mut line = serde_json::to_string(&req).unwrap();
        line.push('\n');
        write_half.write_all(line.as_bytes()).await.unwrap();
        write_half.flush().await.unwrap();

        let mut reader = BufReader::new(read_half);
        let mut resp_line = String::new();
        let n = reader.read_line(&mut resp_line).await.expect("read");
        assert!(n > 0, "expected Error frame, got EOF");
        let resp: DispatchResponse = serde_json::from_str(resp_line.trim()).expect("json");
        match resp.payload {
            DispatchPayload::Error { message, .. } => {
                assert!(
                    message.contains("panicked"),
                    "unexpected message: {message}"
                );
            }
            other => panic!("expected Error payload, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    use crate::OrchestratorConfig;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    /// Streams two `Event` frames for `test.stream`; answers `test.ping2` as a plain request.
    struct StreamExtra {
        streamed: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl ExtraDispatch for StreamExtra {
        async fn try_handle(&self, req: &DispatchRequest) -> Option<DispatchResponse> {
            (req.method == "test.ping2")
                .then(|| response_result(&req.id, serde_json::json!("pong")))
        }

        async fn try_stream(
            &self,
            req: &DispatchRequest,
            out: &mut dyn FrameSink,
        ) -> Option<anyhow::Result<()>> {
            if req.method != "test.stream" {
                return None;
            }
            self.streamed.store(true, Ordering::SeqCst);
            for n in 1..=2 {
                let frame = DispatchResponse {
                    id: req.id.clone(),
                    payload: DispatchPayload::Event {
                        value: serde_json::json!({ "n": n }),
                    },
                };
                if let Err(e) = out.send(&frame).await {
                    return Some(Err(e));
                }
            }
            Some(Ok(()))
        }
    }

    struct Plain;

    #[async_trait::async_trait]
    impl ExtraDispatch for Plain {
        async fn try_handle(&self, req: &DispatchRequest) -> Option<DispatchResponse> {
            (req.method == "test.plain")
                .then(|| response_result(&req.id, serde_json::json!("plain")))
        }
    }

    fn req(method: &str, token: Option<&str>) -> String {
        let r = DispatchRequest {
            id: "1".into(),
            method: method.into(),
            params: serde_json::json!({}),
            auth_token: token.map(Into::into),
            permission_mode: None,
        };
        let mut l = serde_json::to_string(&r).unwrap();
        l.push('\n');
        l
    }

    /// Serve one connection with `extra`/`token`; send `lines`; return every frame read until EOF.
    async fn roundtrip(
        extra: Arc<dyn ExtraDispatch>,
        token: Option<&str>,
        lines: &[String],
    ) -> Vec<DispatchPayload> {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        let token: Option<Arc<str>> = token.map(Arc::from);
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.expect("accept");
            let _ = handle_connection(socket, "repo".into(), orch, Some(extra), token).await;
        });
        let mut stream = TcpStream::connect(addr).await.expect("connect");
        let (rd, mut wr) = stream.split();
        for l in lines {
            wr.write_all(l.as_bytes()).await.unwrap();
        }
        wr.flush().await.unwrap();
        let mut rd = BufReader::new(rd);
        let mut out = vec![];
        let mut buf = String::new();
        // A stream closes the connection when it ends; plain requests are ended by
        // the caller dropping the socket, so cap the number of frames we wait for.
        while out.len() < 8 {
            buf.clear();
            let read = tokio::time::timeout(
                // drift-allow(timeout-literal,duplicate-numeric-literal): local test socket drain bound
                std::time::Duration::from_millis(500),
                rd.read_line(&mut buf),
            )
            .await;
            match read {
                Ok(Ok(n)) if n > 0 => out.push(
                    serde_json::from_str::<DispatchResponse>(buf.trim())
                        .unwrap()
                        .payload,
                ),
                _ => break,
            }
        }
        out
    }

    #[tokio::test]
    async fn streaming_extra_pushes_frames_then_closes() {
        let streamed = Arc::new(AtomicBool::new(false));
        let extra = Arc::new(StreamExtra {
            streamed: streamed.clone(),
        });
        let frames = roundtrip(extra, None, &[req("test.stream", None)]).await;
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert!(matches!(&frames[1], DispatchPayload::Event { value } if value["n"] == 2));
        assert!(streamed.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn chain_routes_streams_and_plain_requests_to_the_right_extra() {
        let streamed = Arc::new(AtomicBool::new(false));
        let chain: Arc<dyn ExtraDispatch> = Arc::new(ChainDispatch(vec![
            Arc::new(Plain),
            Arc::new(StreamExtra { streamed }),
        ]));
        let plain = roundtrip(chain.clone(), None, &[req("test.plain", None)]).await;
        assert!(matches!(&plain[0], DispatchPayload::Result { value } if value == "plain"));
        let stream = roundtrip(chain, None, &[req("test.stream", None)]).await;
        assert_eq!(stream.len(), 2);
    }

    #[tokio::test]
    async fn stream_without_the_daemon_token_is_rejected_before_it_starts() {
        let streamed = Arc::new(AtomicBool::new(false));
        let extra = Arc::new(StreamExtra {
            streamed: streamed.clone(),
        });
        let frames = roundtrip(extra, Some("secret"), &[req("test.stream", None)]).await;
        assert!(
            matches!(&frames[0], DispatchPayload::Error { message, .. } if message.contains("unauthorized"))
        );
        assert!(
            !streamed.load(Ordering::SeqCst),
            "stream must not start unauthenticated"
        );
    }

    #[test]
    fn replay_before_live_dedups_only_explicit_op_id_not_event_id() {
        let bus = crate::events::EventBus::new(16);
        let mut rx = bus.subscribe();
        // Emit 5 live events so the fifth carries EventId(5) with no durable op_id.
        let mut emitted = Vec::new();
        for n in 1..=5u64 {
            emitted.push(bus.emit(crate::events::AgentEventKind::AgentIdle {
                agent_id: crate::AgentId(n),
            }));
        }
        assert_eq!(emitted[4].0, 5);

        let mut seen = std::collections::HashSet::new();
        seen.insert(5u64);

        // Live EventId(5) without an explicit op_id MUST be preserved even when seen_op_ids has 5.
        match drain_and_dedup_buffered_events(&mut rx, &seen) {
            ReplayDrainOutcome::Ready(events) => {
                assert_eq!(events.len(), 5);
                assert!(
                    events
                        .iter()
                        .any(|v| v.get("id").and_then(|x| x.as_u64()) == Some(5)),
                    "live event with EventId(5) and no op_id must be preserved: {events:?}"
                );
            }
            ReplayDrainOutcome::Lagged(n) => panic!("unexpected lag: {n}"),
            ReplayDrainOutcome::Closed => panic!("unexpected close"),
        }

        // An explicit durable op_id matching seen_op_ids IS deduplicated; others are kept.
        assert!(event_matches_seen_op_id(
            &serde_json::json!({ "id": 5, "op_id": 5 }),
            &seen
        ));
        assert!(!event_matches_seen_op_id(
            &serde_json::json!({ "id": 5 }),
            &seen
        ));
        assert!(!event_matches_seen_op_id(
            &serde_json::json!({ "id": 5, "op_id": 99 }),
            &seen
        ));
    }

    #[tokio::test]
    async fn status_snapshot_enriches_agents_and_includes_file_and_resource_locks() {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        let parent = orch.spawn_agent("parent-obs").expect("spawn parent");
        let child = orch
            .spawn_dynamic_agent_with_parent(
                "child-obs",
                Some(parent),
                Some("obs test"),
                None,
                None,
                Some("sess-obs-4".to_string()),
                Some("turn-obs-4".to_string()),
            )
            .expect("spawn child");
        orch.lock_manager()
            .try_acquire_in_repo(
                "repo-obs-4",
                Some(std::path::Path::new("/ws/repo-obs-4")),
                std::path::Path::new("src/lib.rs"),
                child,
                crate::locks::LockKind::Exclusive,
            )
            .expect("file lock");
        orch.resource_locks()
            .try_acquire(
                "db://obs/1",
                child,
                crate::locks::ResourceLockKind::Exclusive,
                60_000,
            )
            .expect("resource lock");

        let v = status_snapshot_json(&orch, Some("repo-obs-4"));
        let agents = v["agents"].as_array().expect("agents array");
        let child_entry = agents
            .iter()
            .find(|a| a["id"].as_u64() == Some(child.0))
            .expect("child agent present");
        assert_eq!(child_entry["repository_id"], "repo-obs-4");
        assert_eq!(child_entry["parent_agent_id"], parent.0);
        assert_eq!(child_entry["session_id"], "sess-obs-4");

        let file_locks = v["file_locks"].as_array().expect("file_locks array");
        assert_eq!(file_locks.len(), 1);
        assert_eq!(file_locks[0]["repository_id"], "repo-obs-4");
        assert_eq!(file_locks[0]["path"], "src/lib.rs");
        assert_eq!(file_locks[0]["holder"], child.0);
        assert_eq!(file_locks[0]["agent_id"], child.0);
        assert_eq!(file_locks[0]["exclusive"], true);

        let resource_locks = v["resource_locks"]
            .as_array()
            .expect("resource_locks array");
        assert_eq!(resource_locks.len(), 1);
        assert_eq!(resource_locks[0]["resource_id"], "db://obs/1");
        assert_eq!(resource_locks[0]["holder"], child.0);
        assert_eq!(resource_locks[0]["agent_id"], child.0);

        assert!(v["pity_queue"].is_object(), "pity_queue snapshot present");
        assert!(v["pity_queue"]["pending_count"].is_u64());
        assert!(
            v["pity_metrics"].is_object(),
            "pity_metrics snapshot present"
        );
        assert_eq!(
            v["pity_metrics"]["pending_count"],
            v["pity_queue"]["pending_count"]
        );
    }
}
