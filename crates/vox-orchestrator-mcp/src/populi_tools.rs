//! Populi (Vox Populi distributed mesh) introspection & operator MCP tools.
//!
//! - `mesh_local_status` — `vox_populi_local_status` (legacy; local registry + env dump).
//! - `mesh_nodes` — `vox_mesh_nodes`: node list (control plane preferred, local-registry fallback).
//! - `mesh_queue_stats` — `vox_mesh_queue_stats`: queue stats (control plane preferred, local fallback).
//! - `mesh_dispatch` — `vox_mesh_dispatch`: dispatch a script (control-plane only; clear error otherwise).
//! - `mesh_mint_token` — `vox_mesh_mint_token`: mint a single-use, TTL-bounded enrollment token.
//! - `mesh_revoke_token` — `vox_mesh_revoke_token`: revoke an enrollment token by id.
//! - `mesh_discover_peers` — `vox_mesh_discover_peers`: probe Tailscale peers (read-only, honest `needs_ticket: true`).
//! - `mesh_node_lifecycle` — `vox_mesh_node_lifecycle`: pause/resume/drain/remove remote mesh nodes with self-node guard.
//!
//! The control plane is the `vox-populi` HTTP API (`GET /v1/populi/nodes`,
//! `GET /v1/populi/queue/stats`, `POST /v1/populi/dispatch`). Its base URL is resolved from
//! [`crate::server_state::ServerState`]'s `populi_control_url` config, falling back to the
//! `VOX_ORCHESTRATOR_MESH_CONTROL_URL` / `VOX_MESH_CONTROL_ADDR` secrets (same precedent as
//! `vox-orchestrator::catalog::discover_populi_mesh_models`). Bearer auth is picked up from
//! `VOX_MESH_TOKEN` via `with_env_token`.

use serde_json::{Value, json};

use crate::server_state::ServerState;

/// Return mens environment + on-disk registry as JSON text.
pub fn mesh_local_status(args: Value) -> anyhow::Result<String> {
    let path = args
        .get("registry_path")
        .and_then(|v| v.as_str())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(vox_populi::local_registry_path);
    let reg = vox_populi::LocalRegistry::new(path.clone());
    let file = reg.load()?;
    let env = vox_populi::populi_env();
    let out = json!({
        "populi_env": env,
        "registry_path": reg.path().display().to_string(),
        "registry": file,
    });
    Ok(out.to_string())
}

/// Resolve the configured populi control-plane base URL, if any.
///
/// Order: orchestrator config `populi_control_url`, then the
/// `VOX_ORCHESTRATOR_MESH_CONTROL_URL` secret, then `VOX_MESH_CONTROL_ADDR`.
/// Returns a normalized (trimmed, non-empty) base URL.
#[allow(dead_code)]
fn resolve_control_url(state: &ServerState) -> Option<String> {
    if let Some(u) = state
        .orchestrator_config
        .populi_control_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(u.to_string());
    }
    let from_secret = |id| {
        vox_secrets::resolve_secret(id)
            .expose()
            .map(|s: &str| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    from_secret(vox_secrets::SecretId::VoxOrchestratorMeshControlUrl)
        .or_else(|| from_secret(vox_secrets::SecretId::VoxMeshControlAddr))
}

/// Build a bearer-authenticated control-plane client for `base`.
#[cfg(feature = "populi-transport")]
fn control_client(base: &str) -> vox_populi::http_client::PopuliHttpClient {
    vox_populi::http_client::PopuliHttpClient::new(base)
        .with_env_token()
        .with_privacy_ledger(vox_populi::transport::process_ledger())
}

fn local_host_node_id() -> String {
    static LOCAL_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LOCAL_ID
        .get_or_init(|| {
            vox_populi::populi_env()
                .node_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| vox_populi::populi_registration_record_for_process().id)
        })
        .clone()
}

fn enrollment_token_store() -> &'static vox_populi::transport::EnrollmentTokenStore {
    static STORE: std::sync::OnceLock<vox_populi::transport::EnrollmentTokenStore> =
        std::sync::OnceLock::new();
    STORE.get_or_init(|| {
        vox_populi::transport::EnrollmentTokenStore::load_or_new(
            vox_populi::transport::EnrollmentTokenStore::default_path(),
        )
    })
}

fn node_override_store() -> &'static vox_populi::transport::NodeOverrideStore {
    static STORE: std::sync::OnceLock<vox_populi::transport::NodeOverrideStore> =
        std::sync::OnceLock::new();
    STORE.get_or_init(|| {
        vox_populi::transport::NodeOverrideStore::load_or_new(
            vox_populi::transport::NodeOverrideStore::default_path(),
        )
    })
}

fn is_local_host_target(node_id: &str, local_host_id: &str) -> bool {
    let trimmed = node_id.trim();
    trimmed == local_host_id
        || trimmed.eq_ignore_ascii_case("local")
        || trimmed.eq_ignore_ascii_case("self")
}

fn validate_lifecycle_target(
    node_id: &str,
    local_host_id: &str,
    action: &str,
) -> Result<(), &'static str> {
    if !matches!(
        action,
        "pause" | "resume" | "drain" | "quarantine" | "unquarantine" | "remove" | "readmit"
    ) {
        return Err(
            "invalid lifecycle action; expected one of: pause, resume, drain, quarantine, unquarantine, remove, readmit",
        );
    }
    if is_local_host_target(node_id, local_host_id)
        && matches!(action, "pause" | "drain" | "quarantine" | "remove")
    {
        return Err("cannot pause, drain, quarantine, or remove the local orchestrator host");
    }
    Ok(())
}

/// Condense a [`vox_populi::NodeRecord`] into a compact, GUI-friendly JSON row.
fn summarize_node_with_host(n: &vox_populi::NodeRecord, local_host_id: &str) -> Value {
    let is_local_host = !local_host_id.is_empty() && n.id == local_host_id;
    let paused = n.paused.unwrap_or(false);
    let maintenance = n.maintenance.unwrap_or(false);
    let quarantined = n.quarantined.unwrap_or(false);

    // Derived status: quarantine > maintenance > paused > online.
    let status = if quarantined {
        "quarantined"
    } else if maintenance {
        "maintenance"
    } else if paused {
        "paused"
    } else {
        "online"
    };

    let gpu_summary = match (n.gpu_total_count, n.gpu_allocatable_count) {
        (Some(total), Some(alloc)) => format!("{alloc}/{total} GPU"),
        (Some(total), None) => format!("{total} GPU"),
        _ => n.gpu_model_name.clone().unwrap_or_else(|| "—".to_string()),
    };

    let advertised_models: Vec<String> = n
        .advertised_models
        .as_ref()
        .map(|ms| ms.iter().map(|m| m.model_id.clone()).collect())
        .unwrap_or_default();

    let loaded_llm_models: Vec<String> = n.loaded_llm_models.clone().unwrap_or_default();
    let rtt_ms: Option<u64> = if is_local_host { Some(0) } else { None };

    json!({
        "id": n.id,
        "status": status,
        "host_triple": n.host_triple,
        "gpu_summary": gpu_summary,
        "gpu_model_name": n.gpu_model_name,
        "gpu_vram_total_mb": n.gpu_vram_total_mb,
        "accelerator_free_mb": n.accelerator_free_mb,
        "gpu_total_count": n.gpu_total_count,
        "gpu_allocatable_count": n.gpu_allocatable_count,
        "gpu_truth_layer": n.gpu_truth_layer,
        "cpu_usage_pct": n.cpu_usage_pct,
        "memory_free_bytes": n.memory_free_bytes,
        "disk_free_mb": n.disk_free_mb,
        "packet_loss_pct": n.packet_loss_pct,
        "paused": paused,
        "maintenance": maintenance,
        "quarantined": quarantined,
        "loaded_llm_models": loaded_llm_models,
        "pool_id": n.pool_id,
        "rtt_ms": rtt_ms,
        "is_local_host": is_local_host,
        "trust_tier": n.trust_tier,
        "ed25519_pub_key_b64": n.ed25519_pub_key_b64,
        "advertised_models": advertised_models,
        "last_seen_unix_ms": n.last_seen_unix_ms,
        "version": n.version,
        "listen_addr": n.listen_addr,
    })
}

fn registry_to_nodes_json_filtered(
    file: &vox_populi::PopuliRegistryFile,
    node_id_filter: Option<&str>,
    local_host_id: &str,
    overrides: &vox_populi::transport::NodeOverrideStore,
) -> Vec<Value> {
    file.nodes
        .iter()
        .filter(|n| node_id_filter.is_none_or(|target| n.id == target))
        .filter_map(|n| {
            let mut merged = n.clone();
            if let Some(ov) = overrides.get(&n.id) {
                if ov.removed {
                    return None;
                }
                if ov.paused.is_some() {
                    merged.paused = ov.paused;
                }
                if ov.maintenance.is_some() {
                    merged.maintenance = ov.maintenance;
                }
                if ov.quarantined.is_some() {
                    merged.quarantined = ov.quarantined;
                }
            }
            Some(summarize_node_with_host(&merged, local_host_id))
        })
        .collect()
}

/// `vox_mesh_nodes` — node list with status.
///
/// Prefers the control plane (`GET /v1/populi/nodes`) when a control URL is configured and
/// reachable; otherwise falls back to the on-disk [`vox_populi::LocalRegistry`] (the same source
/// `vox_populi_local_status` reads). The `source` field is always one of `control_plane` or
/// `local_registry`; a `control_plane_error` field is present when a configured control plane
/// could not be reached (so the fallback is observable, not silent).
#[cfg_attr(not(feature = "populi-transport"), allow(unused_variables))]
pub async fn mesh_nodes(state: &ServerState, args: Value) -> anyhow::Result<String> {
    let node_id_filter = args
        .get("node_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let local_host_id = local_host_node_id();
    let overrides = node_override_store();

    #[cfg(feature = "populi-transport")]
    if let Some(base) = resolve_control_url(state) {
        match control_client(&base).list_nodes().await {
            Ok(file) => {
                let nodes = registry_to_nodes_json_filtered(
                    &file,
                    node_id_filter,
                    &local_host_id,
                    overrides,
                );
                return Ok(json!({
                    "source": "control_plane",
                    "control_url": base,
                    "node_count": nodes.len(),
                    "nodes": nodes,
                    "queue_depth": file.queue_depth,
                })
                .to_string());
            }
            Err(e) => {
                // Fall through to the local registry, but make the failure visible.
                let path = vox_populi::local_registry_path();
                let reg = vox_populi::LocalRegistry::new(path.clone());
                let file = reg.load()?;
                let nodes = registry_to_nodes_json_filtered(
                    &file,
                    node_id_filter,
                    &local_host_id,
                    overrides,
                );
                return Ok(json!({
                    "source": "local_registry",
                    "control_plane_error": format!("{e}"),
                    "control_url": base,
                    "registry_path": reg.path().display().to_string(),
                    "node_count": nodes.len(),
                    "nodes": nodes,
                    "queue_depth": file.queue_depth,
                })
                .to_string());
            }
        }
    }

    let path = vox_populi::local_registry_path();
    let reg = vox_populi::LocalRegistry::new(path.clone());
    let file = reg.load()?;
    let nodes = registry_to_nodes_json_filtered(&file, node_id_filter, &local_host_id, overrides);
    Ok(json!({
        "source": "local_registry",
        "registry_path": reg.path().display().to_string(),
        "node_count": nodes.len(),
        "nodes": nodes,
        "queue_depth": file.queue_depth,
    })
    .to_string())
}

/// `vox_mesh_queue_stats` — pending queue depth / breakdown.
///
/// Order: the **mesh** first (plan Task 3.3 — trusted peers probed just now),
/// then the control plane (`GET /v1/populi/queue/stats`, retained until Phase 6
/// deletes it), then the local registry's `queue_depth`.
///
/// The mesh is preferred because its numbers come from peers that answered,
/// not from a list a control plane was told about. They are still
/// *peer-asserted*: `peers_answered` is reported alongside so a reader can see
/// how many machines the total is made of. When no peer answers, the mesh is
/// skipped entirely rather than reporting a depth of zero over a real queue.
#[cfg_attr(not(feature = "populi-transport"), allow(unused_variables))]
pub async fn mesh_queue_stats(state: &ServerState, _args: Value) -> anyhow::Result<String> {
    #[cfg(feature = "populi-transport")]
    {
        let mesh = vox_orchestrator::models::mesh_directory::queue_stats().await;
        if mesh.peers_answered > 0 {
            let by_kind: serde_json::Map<String, Value> = mesh
                .pending_by_kind
                .iter()
                .map(|(k, n)| (k.as_str().to_string(), json!(n)))
                .collect();
            let by_priority: serde_json::Map<String, Value> = mesh
                .pending_by_priority
                .iter()
                .map(|(p, n)| (p.to_string(), json!(n)))
                .collect();
            return Ok(json!({
                "source": "mesh",
                "peers_answered": mesh.peers_answered,
                "pending_count": mesh.pending_count,
                "pending_by_kind": by_kind,
                "pending_by_priority": by_priority,
            })
            .to_string());
        }
    }

    #[cfg(feature = "populi-transport")]
    if let Some(base) = resolve_control_url(state) {
        match control_client(&base).queue_stats().await {
            Ok(stats) => {
                return Ok(json!({
                    "source": "control_plane",
                    "control_url": base,
                    "pending_count": stats.pending_count,
                    "pending_by_kind": stats.pending_by_kind,
                    "pending_by_priority": stats.pending_by_priority,
                })
                .to_string());
            }
            Err(e) => {
                let path = vox_populi::local_registry_path();
                let file = vox_populi::LocalRegistry::new(path).load()?;
                return Ok(json!({
                    "source": "local_registry",
                    "control_plane_error": format!("{e}"),
                    "control_url": base,
                    "pending_count": file.queue_depth,
                })
                .to_string());
            }
        }
    }

    let path = vox_populi::local_registry_path();
    let file = vox_populi::LocalRegistry::new(path).load()?;
    Ok(json!({
        "source": "local_registry",
        "pending_count": file.queue_depth,
    })
    .to_string())
}

/// `vox_mesh_dispatch` — submit a script to the control plane for remote execution.
///
/// Requires a configured control URL: dispatch is a *write* against live mesh workers, so when no
/// control plane is configured this returns a clear `is_error` envelope rather than faking success.
/// Args: `source`/`script` (required), optional `node_id`, `task_kind`, `min_vram_mb`.
#[cfg(not(feature = "populi-transport"))]
pub async fn mesh_dispatch(_state: &ServerState, _args: Value) -> anyhow::Result<String> {
    Ok(crate::params::ToolResult::<()>::err(
        "Mesh dispatch is unavailable: this build was compiled without the `populi-transport` \
         feature, so no control-plane HTTP client is linked. Rebuild with \
         `--features populi-transport` and configure a control URL to dispatch.",
    )
    .to_json_compact())
}

#[cfg(feature = "populi-transport")]
pub async fn mesh_dispatch(state: &ServerState, args: Value) -> anyhow::Result<String> {
    let Some(base) = resolve_control_url(state) else {
        return Ok(crate::params::ToolResult::<()>::err(
            "Mesh dispatch is not configured: no populi control URL set. \
             Set `populi_control_url` (TOML `[orchestrator].populi_control_url` / `[mens].control_url`) \
             or the VOX_ORCHESTRATOR_MESH_CONTROL_URL env var, then retry.",
        )
        .to_json_compact());
    };

    let source = args
        .get("source")
        .or_else(|| args.get("script"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(source) = source else {
        return Ok(crate::params::ToolResult::<()>::err(
            "Mesh dispatch requires a non-empty `source` (or `script`) field with .vox source code.",
        )
        .to_json_compact());
    };

    let node_id = args
        .get("node_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let task_kind = args
        .get("task_kind")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let min_vram_mb = args
        .get("min_vram_mb")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);

    use base64::Engine as _;
    let source_b64 = base64::engine::general_purpose::STANDARD.encode(source.as_bytes());
    let source_blake3_hex = vox_crypto::hex_encode(&vox_crypto::secure_hash(source.as_bytes()));

    let req = vox_populi::transport::DispatchRequest {
        source: source_b64,
        node_id,
        timeout_secs: 30,
        is_bundle: false,
        source_blake3_hex: Some(source_blake3_hex),
        required_labels: None,
        is_detached: false,
        priority: 128,
        task_kind,
        model_id: None,
        min_vram_mb,
    };

    match control_client(&base).dispatch(&req).await {
        Ok(resp) => Ok(crate::params::ToolResult::ok(json!({
            "control_url": base,
            "success": resp.success,
            "output": resp.output,
            "is_truncated": resp.is_truncated,
            "duration_ms": resp.duration_ms,
            "exit_code": resp.exit_code,
            "error": resp.error,
            "node_id": resp.node_id,
        }))
        .to_json_compact()),
        Err(e) => Ok(crate::params::ToolResult::<()>::err(format!(
            "Mesh dispatch to {base} failed: {e}"
        ))
        .to_json_compact()),
    }
}

/// `vox_mesh_mint_token` — mint a time-bounded, single-use enrollment token.
///
/// Only the BLAKE3 digest (via `vox_crypto::secure_hash` inside
/// [`vox_populi::transport::EnrollmentTokenStore`]) is retained in memory.
pub async fn mesh_mint_token(_state: &ServerState, args: Value) -> anyhow::Result<String> {
    let ttl_secs = args
        .get("ttl_secs")
        .and_then(|v| v.as_u64())
        .unwrap_or(900)
        .clamp(60, 86_400);
    let label = args
        .get("label")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let (token, record) = enrollment_token_store().mint(ttl_secs, label);
    Ok(crate::params::ToolResult::ok(json!({
        "token_id": record.token_id,
        "token": token,
        "expires_at_ms": record.expires_unix_ms,
        "label": record.label,
    }))
    .to_json_compact())
}

/// `vox_mesh_revoke_token` — revoke an enrollment token by `token_id`.
pub async fn mesh_revoke_token(_state: &ServerState, args: Value) -> anyhow::Result<String> {
    let Some(token_id) = args
        .get("token_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(
            crate::params::ToolResult::<()>::err("`token_id` must be a non-empty string")
                .to_json_compact(),
        );
    };
    let revoked = enrollment_token_store().revoke(token_id);
    Ok(crate::params::ToolResult::ok(json!({
        "token_id": token_id,
        "revoked": revoked,
    }))
    .to_json_compact())
}

#[cfg(target_os = "macos")]
const TAILSCALE_CANDIDATES: &[&str] = &[
    "tailscale",
    // vox-arch-check: allow abs-path
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
    // vox-arch-check: allow abs-path
    "/opt/homebrew/bin/tailscale",
    // vox-arch-check: allow abs-path
    "/usr/local/bin/tailscale",
];

#[cfg(target_os = "windows")]
const TAILSCALE_CANDIDATES: &[&str] = &[
    "tailscale",
    // vox-arch-check: allow abs-path
    r"C:\Program Files\Tailscale\tailscale.exe",
];

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const TAILSCALE_CANDIDATES: &[&str] = &[
    "tailscale",
    // vox-arch-check: allow abs-path
    "/usr/bin/tailscale",
    // vox-arch-check: allow abs-path
    "/usr/local/bin/tailscale",
];

fn parse_tailscale_peers(stdout: &[u8]) -> Result<Vec<Value>, String> {
    let parsed: Value =
        serde_json::from_slice(stdout).map_err(|e| format!("invalid tailscale JSON: {e}"))?;
    let mut peers = Vec::new();
    if let Some(map) = parsed.get("Peer").and_then(|v| v.as_object()) {
        for (key, peer) in map {
            let id = peer
                .get("ID")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(key.as_str())
                .to_string();
            let host_name = peer
                .get("HostName")
                .and_then(|v| v.as_str())
                .or_else(|| peer.get("DNSName").and_then(|v| v.as_str()))
                .unwrap_or(&id)
                .trim_end_matches('.')
                .to_string();
            let address = peer
                .get("TailscaleIPs")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let os_label = peer
                .get("OS")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            peers.push(json!({
                "id": id,
                "host_name": host_name,
                "address": address,
                "source": "tailscale",
                "needs_ticket": true,
                "os_label": os_label,
            }));
        }
    }
    Ok(peers)
}

async fn discover_peers_with_candidates(
    candidates: &[&str],
    probe_timeout: std::time::Duration,
) -> Value {
    let mut last_error: Option<String> = None;
    for bin in candidates {
        let mut cmd = tokio::process::Command::new(bin);
        cmd.args(["status", "--json"]);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        match tokio::time::timeout(probe_timeout, cmd.output()).await {
            Ok(Ok(output)) if output.status.success() => {
                match parse_tailscale_peers(&output.stdout) {
                    Ok(peers) => {
                        return json!({
                            "peers": peers,
                            "tailscale_available": true,
                            "error": Value::Null,
                        });
                    }
                    Err(e) => {
                        return json!({
                            "peers": [],
                            "tailscale_available": true,
                            "error": e,
                        });
                    }
                }
            }
            Ok(Ok(output)) => {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                last_error = Some(if stderr.is_empty() {
                    format!("tailscale exited with status {}", output.status)
                } else {
                    stderr
                });
                break;
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                last_error = Some("tailscale CLI not found".to_string());
                continue;
            }
            Ok(Err(e)) => {
                last_error = Some(format!("tailscale probe failed: {e}"));
                break;
            }
            Err(_) => {
                last_error = Some(format!(
                    "tailscale status timed out after {}ms",
                    probe_timeout.as_millis()
                ));
                break;
            }
        }
    }
    json!({
        "peers": [],
        "tailscale_available": false,
        "error": last_error.unwrap_or_else(|| "tailscale CLI not found".to_string()),
    })
}

/// `vox_mesh_discover_peers` — read-only discovery of Tailscale peers.
///
/// Every Tailscale peer carries `needs_ticket: true` because a Tailscale IP is
/// not a Vox `EndpointId` enrollment credential.
pub async fn mesh_discover_peers(_state: &ServerState, _args: Value) -> anyhow::Result<String> {
    let payload = discover_peers_with_candidates(
        TAILSCALE_CANDIDATES,
        std::time::Duration::from_millis(1500),
    )
    .await;
    Ok(crate::params::ToolResult::ok(payload).to_json_compact())
}

/// `vox_mesh_node_lifecycle` — pause, resume, drain, or remove a remote mesh node.
///
/// Enforces a mandatory self-node guard rejecting `pause`/`drain`/`remove` against
/// the local orchestrator host. Always persists the override in [`vox_populi::transport::NodeOverrideStore`].
pub async fn mesh_node_lifecycle(state: &ServerState, args: Value) -> anyhow::Result<String> {
    let Some(node_id) = args
        .get("node_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(
            crate::params::ToolResult::<()>::err("`node_id` must be a non-empty string")
                .to_json_compact(),
        );
    };
    let Some(action) = args
        .get("action")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(
            crate::params::ToolResult::<()>::err("`action` must be a non-empty string")
                .to_json_compact(),
        );
    };

    let local_host_id = local_host_node_id();
    if let Err(msg) = validate_lifecycle_target(node_id, &local_host_id, action) {
        return Ok(crate::params::ToolResult::<()>::err(msg).to_json_compact());
    }

    let overrides = node_override_store();
    match action {
        "pause" => overrides.set_paused(node_id, true),
        "resume" => {
            overrides.set_paused(node_id, false);
            overrides.set_maintenance(node_id, false);
            overrides.set_quarantined(node_id, false);
        }
        "drain" => overrides.set_maintenance(node_id, true),
        "quarantine" => overrides.set_quarantined(node_id, true),
        "unquarantine" => overrides.set_quarantined(node_id, false),
        "remove" => overrides.mark_removed(node_id),
        "readmit" => overrides.clear_removed(node_id),
        _ => {}
    }

    let mut control_plane_applied = false;
    let mut control_plane_error: Option<String> = None;

    if let Some(base) = resolve_control_url(state) {
        let client = vox_populi::http_client::PopuliHttpClient::new(&base)
            .with_env_token()
            .with_privacy_ledger(vox_populi::transport::process_ledger());
        let remote_res: Result<(), vox_populi::PopuliRegistryError> = match action {
            "pause" => client.admin_pause(node_id, true).await,
            "resume" => {
                let r1 = client.admin_pause(node_id, false).await;
                let r2 = client
                    .admin_maintenance(&vox_populi::transport::AdminMaintenanceRequest {
                        node_id: node_id.to_string(),
                        maintenance: false,
                        maintenance_until_unix_ms: None,
                        maintenance_for_ms: None,
                    })
                    .await;
                let r3 = client
                    .admin_quarantine(&vox_populi::transport::AdminQuarantineRequest {
                        node_id: node_id.to_string(),
                        quarantined: false,
                    })
                    .await;
                r1.and(r2).and(r3)
            }
            "drain" => {
                client
                    .admin_maintenance(&vox_populi::transport::AdminMaintenanceRequest {
                        node_id: node_id.to_string(),
                        maintenance: true,
                        maintenance_until_unix_ms: None,
                        maintenance_for_ms: None,
                    })
                    .await
            }
            "quarantine" => {
                client
                    .admin_quarantine(&vox_populi::transport::AdminQuarantineRequest {
                        node_id: node_id.to_string(),
                        quarantined: true,
                    })
                    .await
            }
            "unquarantine" => {
                client
                    .admin_quarantine(&vox_populi::transport::AdminQuarantineRequest {
                        node_id: node_id.to_string(),
                        quarantined: false,
                    })
                    .await
            }
            "remove" => client.leave(node_id).await.map(|_| ()),
            "readmit" => Ok(()),
            _ => Ok(()),
        };
        match remote_res {
            Ok(()) => control_plane_applied = true,
            Err(e) => control_plane_error = Some(e.to_string()),
        }
    }

    Ok(crate::params::ToolResult::ok(json!({
        "node_id": node_id,
        "action": action,
        "override_persisted": true,
        "control_plane_applied": control_plane_applied,
        "control_plane_error": control_plane_error,
    }))
    .to_json_compact())
}

#[cfg(test)]
mod summarize_node_tests {
    use super::*;

    #[test]
    fn exposes_cpu_and_free_memory_for_resource_card() {
        let mut n: vox_populi::NodeRecord = serde_json::from_value(serde_json::json!({
            "id": "node-a",
            "capabilities": {},
            "version": "test",
            "last_seen_unix_ms": 0,
        }))
        .expect("minimal NodeRecord");
        n.cpu_usage_pct = Some(42.5);
        n.memory_free_bytes = Some(8 * 1024 * 1024 * 1024);
        n.gpu_model_name = Some("RTX 4090".to_string());
        n.gpu_vram_total_mb = Some(24576);
        n.accelerator_free_mb = Some(16384);
        n.disk_free_mb = Some(512_000);
        n.packet_loss_pct = Some(0.25);
        n.paused = Some(true);
        n.pool_id = Some("lan-gpu".to_string());
        n.loaded_llm_models = Some(vec!["qwen3-32b".to_string()]);
        let v = summarize_node_with_host(&n, "node-a");
        assert_eq!(v["cpu_usage_pct"].as_f64(), Some(42.5));
        assert_eq!(
            v["memory_free_bytes"].as_u64(),
            Some(8 * 1024 * 1024 * 1024)
        );
        assert_eq!(v["gpu_model_name"].as_str(), Some("RTX 4090"));
        assert_eq!(v["gpu_vram_total_mb"].as_u64(), Some(24576));
        assert_eq!(v["accelerator_free_mb"].as_u64(), Some(16384));
        assert_eq!(v["disk_free_mb"].as_u64(), Some(512_000));
        assert_eq!(v["packet_loss_pct"].as_f64(), Some(0.25));
        assert_eq!(v["paused"].as_bool(), Some(true));
        assert_eq!(v["status"].as_str(), Some("paused"));
        assert_eq!(v["pool_id"].as_str(), Some("lan-gpu"));
        assert_eq!(v["rtt_ms"].as_u64(), Some(0));
        assert_eq!(v["is_local_host"].as_bool(), Some(true));
    }

    #[test]
    fn registry_filter_respects_node_id_and_overrides() {
        let n1: vox_populi::NodeRecord = serde_json::from_value(serde_json::json!({
            "id": "node-1",
            "capabilities": {},
            "version": "test",
            "last_seen_unix_ms": 1,
            "gpu_model_name": "RTX 4080",
            "gpu_vram_total_mb": 16384,
            "paused": false,
        }))
        .expect("n1");
        let n2: vox_populi::NodeRecord = serde_json::from_value(serde_json::json!({
            "id": "node-2",
            "capabilities": {},
            "version": "test",
            "last_seen_unix_ms": 2,
            "gpu_model_name": "M3 Max",
            "gpu_vram_total_mb": 65536,
            "paused": false,
        }))
        .expect("n2");
        let file = vox_populi::PopuliRegistryFile {
            schema_version: 1,
            nodes: vec![n1, n2],
            queue_depth: Some(0),
        };
        let overrides = vox_populi::transport::NodeOverrideStore::in_memory();
        overrides.set_paused("node-2", true);

        let filtered = registry_to_nodes_json_filtered(&file, Some("node-2"), "node-1", &overrides);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["id"].as_str(), Some("node-2"));
        assert_eq!(filtered[0]["gpu_model_name"].as_str(), Some("M3 Max"));
        assert_eq!(filtered[0]["gpu_vram_total_mb"].as_u64(), Some(65536));
        assert_eq!(filtered[0]["paused"].as_bool(), Some(true));
        assert_eq!(filtered[0]["is_local_host"].as_bool(), Some(false));
        assert!(filtered[0]["rtt_ms"].is_null());
    }

    #[tokio::test]
    async fn self_node_lifecycle_guard_rejects_local_host_mutations() {
        let state = ServerState::new_test().await;
        let local_id = local_host_node_id();
        for action in ["pause", "drain", "quarantine", "remove"] {
            let raw = mesh_node_lifecycle(&state, json!({ "node_id": local_id, "action": action }))
                .await
                .expect("lifecycle call");
            let v: Value = serde_json::from_str(&raw).expect("json");
            assert_eq!(v["success"].as_bool(), Some(false));
            assert!(
                v["error"].as_str().unwrap_or("").contains(
                    "cannot pause, drain, quarantine, or remove the local orchestrator host"
                ),
                "expected self-node guard error for {action}, got: {v}"
            );
        }
    }

    #[tokio::test]
    async fn remote_quarantine_unquarantine_and_readmit_actions_succeed() {
        let state = ServerState::new_test().await;
        let node_id = format!("remote-test-{}", uuid::Uuid::new_v4().simple());
        for action in ["quarantine", "unquarantine", "remove", "readmit"] {
            let raw = mesh_node_lifecycle(&state, json!({ "node_id": node_id, "action": action }))
                .await
                .expect("lifecycle call");
            let v: Value = serde_json::from_str(&raw).expect("json");
            assert_eq!(
                v["success"].as_bool(),
                Some(true),
                "action {action} failed: {v}"
            );
        }
        assert!(
            !node_override_store()
                .get(&node_id)
                .is_some_and(|o| o.removed),
            "readmit must clear removed tombstone"
        );
    }

    #[tokio::test]
    async fn mint_and_revoke_enrollment_token_round_trip() {
        let state = ServerState::new_test().await;
        let minted_raw = mesh_mint_token(&state, json!({ "ttl_secs": 300, "label": "gpu-box" }))
            .await
            .expect("mint");
        let minted: Value = serde_json::from_str(&minted_raw).expect("mint json");
        assert_eq!(minted["success"].as_bool(), Some(true));
        let token_id = minted["data"]["token_id"].as_str().expect("token_id");
        assert!(minted["data"]["token"].as_str().is_some());
        assert_eq!(minted["data"]["label"].as_str(), Some("gpu-box"));

        let revoked_raw = mesh_revoke_token(&state, json!({ "token_id": token_id }))
            .await
            .expect("revoke");
        let revoked: Value = serde_json::from_str(&revoked_raw).expect("revoke json");
        assert_eq!(revoked["success"].as_bool(), Some(true));
        assert_eq!(revoked["data"]["revoked"].as_bool(), Some(true));
    }

    #[tokio::test]
    async fn discover_peers_degrades_gracefully_when_tailscale_unavailable() {
        let payload = discover_peers_with_candidates(
            &["__vox_nonexistent_tailscale_binary__"],
            std::time::Duration::from_millis(200),
        )
        .await;
        assert_eq!(payload["tailscale_available"].as_bool(), Some(false));
        assert_eq!(payload["peers"].as_array().map(Vec::len), Some(0));
        assert!(payload["error"].as_str().is_some());

        let state = ServerState::new_test().await;
        let raw = mesh_discover_peers(&state, json!({}))
            .await
            .expect("discover");
        let v: Value = serde_json::from_str(&raw).expect("json");
        assert_eq!(v["success"].as_bool(), Some(true));
        assert!(v["data"]["peers"].is_array());
    }
}
