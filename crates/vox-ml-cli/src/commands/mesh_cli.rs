//! `vox mesh …` — pairing and trust for the iroh transport (ADR-047).
//!
//! One verb does pairing in both directions. `vox mesh join` with no argument
//! prints this node's ticket and waits; `vox mesh join <ticket>` consumes one.
//! The user never learns the word `vox-orchestrator-d`.
//!
//! **Consuming a ticket is the highest-privilege action in the system** — it is
//! what admits a peer — so it decodes the ticket, shows the `EndpointId` it is
//! about to trust, and requires a yes. `--yes` exists for scripts and CI, not as
//! the normal path.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use clap::Subcommand;
use iroh::EndpointId;
use iroh_tickets::endpoint::EndpointTicket;
use vox_mesh_transport::{MeshTrust, TrustLevel, identity};

#[derive(Subcommand)]
pub enum MeshCli {
    /// Pair with a peer. With no ticket: print ours and wait. With a ticket: trust that peer.
    Join {
        /// A `vox mesh join` ticket printed by the other machine. Omit to print ours.
        ticket: Option<String>,
        /// Skip the confirmation prompt. For scripts; consuming a ticket admits a peer.
        #[arg(long)]
        yes: bool,
        /// Human-readable label recorded beside the peer, e.g. the machine's name.
        #[arg(long)]
        label: Option<String>,
        /// Fixed UDP listener port when waiting for peers (defaults to `VOX_MESH_PORT` or 41920).
        #[arg(long)]
        port: Option<u16>,
    },
    /// Execute a local `.vox` script on a trusted peer over QUIC (`InterpExecutor`).
    Exec {
        /// Peer label or `EndpointId` prefix from `vox mesh list`.
        peer: String,
        /// Path to the `.vox` script file to execute remotely.
        script: PathBuf,
    },
    /// Print this node's `EndpointId` and ticket without waiting.
    Id,
    /// List trusted peers and the level each is trusted at.
    List,
    /// Remove a peer from the allowlist and close any live connection to it.
    Untrust {
        /// The peer's `EndpointId`, as shown by `vox mesh list`.
        endpoint_id: String,
    },
    /// Replace this node's identity. Prints the new ticket and who must re-pair.
    Rotate {
        /// Rotating orphans every peer that trusted the old key. Required.
        #[arg(long)]
        yes: bool,
    },
    /// Probe live host CPU/GPU/VRAM telemetry, local model residency, reachable trusted peers, and redacted cloud key presence.
    VerifyLive {
        /// Report redacted Clavis cloud API key readiness (never prints key values).
        #[arg(long)]
        probe_cloud: bool,
    },
}

/// `~/.vox/mesh.key` — the persisted mesh identity.
fn key_path() -> PathBuf {
    vox_config::paths::dot_vox_user_dir().join("mesh.key")
}

/// `~/.vox/mesh_trust.json` — the `EndpointId` allowlist.
///
/// Deliberately NOT `trusted_nodes.json`, which is keyed by `node_id` from a
/// different keyspace; see `vox_mesh_transport::trust`.
fn trust_path() -> PathBuf {
    vox_config::paths::dot_vox_user_dir().join("mesh_trust.json")
}

/// `~/.vox/mesh_inbox/` — durably accepted A2A messages, one file per message
/// under a directory per sending peer. Beside `mesh.key` and the trust store
/// because it is the same piece of state: what this node's mesh identity has
/// agreed to hold.
fn inbox_path() -> PathBuf {
    vox_config::paths::dot_vox_user_dir().join("mesh_inbox")
}

/// Decode a ticket to the `EndpointId` it would admit, so the user is shown the
/// identity **before** being asked to approve it.
fn peer_of(ticket: &str) -> Result<(EndpointTicket, EndpointId)> {
    let t: EndpointTicket = ticket
        .trim()
        .parse()
        .context("that does not look like a `vox mesh join` ticket")?;
    let id = t.endpoint_addr().id;
    Ok((t, id))
}

pub async fn run(cmd: MeshCli, json: bool) -> Result<()> {
    match cmd {
        MeshCli::Id => {
            let sk = identity::load_or_create(&key_path())?;
            let ep = vox_mesh_transport::endpoint::bind(sk).await?;
            let ticket = EndpointTicket::new(ep.addr());
            if json {
                println!(
                    "{}",
                    serde_json::json!({ "endpoint_id": ep.id().to_string(), "ticket": ticket.to_string() })
                );
            } else {
                println!("endpoint-id: {}", ep.id());
                println!("ticket:      {ticket}");
            }
            // Short-lived commands must close the endpoint. Dropping it logs
            // "Endpoint dropped without calling `Endpoint::close`. Aborting
            // ungracefully." and tears the socket down mid-flight.
            ep.close().await;
            Ok(())
        }

        MeshCli::List => {
            let trust = MeshTrust::at(&trust_path());
            let rows = trust.rows();
            if json {
                println!("{}", serde_json::to_string(&rows)?);
            } else if rows.is_empty() {
                println!("No trusted peers. Run `vox mesh join` on both machines to pair.");
            } else {
                for r in &rows {
                    let level = match r.level {
                        TrustLevel::Sandboxed => "sandboxed",
                        TrustLevel::Native => "NATIVE",
                    };
                    let reach = if r.addrs.is_empty() {
                        " (no address — re-pair; not reachable)"
                    } else {
                        ""
                    };
                    println!(
                        "{}  {:<10}  {}{}",
                        r.endpoint_id,
                        level,
                        r.label.as_deref().unwrap_or(""),
                        reach
                    );
                }
            }
            Ok(())
        }

        MeshCli::Untrust { endpoint_id } => {
            let id: EndpointId = endpoint_id
                .trim()
                .parse()
                .context("not a valid endpoint id — copy one from `vox mesh list`")?;
            let trust = MeshTrust::at(&trust_path());
            trust.untrust(&id)?;
            println!("Removed {id} and closed any live connection to it.");
            Ok(())
        }

        MeshCli::Rotate { yes } => {
            let trust = MeshTrust::at(&trust_path());
            let peers = trust.rows();
            if !yes {
                println!("Rotating this node's identity orphans every peer that trusted it.");
                if peers.is_empty() {
                    println!("No peers currently trust this node.");
                } else {
                    println!("These {} peer(s) would have to pair again:", peers.len());
                    for r in &peers {
                        println!("  {}  {}", r.endpoint_id, r.label.as_deref().unwrap_or(""));
                    }
                }
                anyhow::bail!("re-run with --yes to rotate");
            }
            let path = key_path();
            if path.exists() {
                std::fs::remove_file(&path)
                    .with_context(|| format!("removing {}", path.display()))?;
            }
            let sk = identity::load_or_create(&path)?;
            let ep = vox_mesh_transport::endpoint::bind(sk).await?;
            println!("New identity: {}", ep.id());
            println!("New ticket:   {}", EndpointTicket::new(ep.addr()));
            if !peers.is_empty() {
                println!("\nRe-pair with these peers — they still trust the old key:");
                for r in &peers {
                    println!("  {}  {}", r.endpoint_id, r.label.as_deref().unwrap_or(""));
                }
            }
            ep.close().await;
            Ok(())
        }

        MeshCli::Join {
            ticket,
            yes,
            label,
            port,
        } => match ticket {
            None => {
                let sk = identity::load_or_create(&key_path())?;
                let target_port = resolve_listener_port(port);
                let ep = match vox_mesh_transport::bind_on_port(sk.clone(), Some(target_port)).await
                {
                    Ok(ep) => ep,
                    Err(e) => {
                        tracing::warn!(
                            port = target_port,
                            error = %e,
                            "could not bind fixed mesh listener port; falling back to ephemeral port"
                        );
                        vox_mesh_transport::endpoint::bind(sk).await?
                    }
                };
                println!("Your ticket — paste it on the other machine:\n");
                println!("  vox mesh join {}\n", EndpointTicket::new(ep.addr()));
                println!("endpoint-id: {}", ep.id());
                // Surfaced here because this is the exact moment it bites: this
                // node is about to wait for INBOUND connections, which is what
                // Windows drops by default.
                if let Some(advice) = std::env::current_exe()
                    .ok()
                    .and_then(|exe| vox_mesh_transport::endpoint::inbound_firewall_advice(&exe))
                {
                    println!("\n! {advice}");
                }
                println!(
                    "\nThis node now executes Vox received over the mesh \
                     (interpreter, sandboxed). Waiting for the peer to pair. Ctrl-C to stop."
                );
                let trust = std::sync::Arc::new(MeshTrust::at(&trust_path()));
                let vox_bin = std::env::current_exe()
                    .ok()
                    .and_then(|p| {
                        p.parent()
                            .map(|d| d.join(if cfg!(windows) { "vox.exe" } else { "vox" }))
                    })
                    .filter(|p| p.exists())
                    .unwrap_or_else(|| std::path::PathBuf::from("vox"));
                match std::process::Command::new(&vox_bin)
                    .arg("--version")
                    .output()
                {
                    Ok(out) => {
                        let version = String::from_utf8_lossy(&out.stdout);
                        let version = version.trim();
                        tracing::info!(
                            vox_bin = %vox_bin.display(),
                            version,
                            "mesh join executor"
                        );
                        if !version.contains(env!("CARGO_PKG_VERSION")) {
                            tracing::warn!(
                                binary_version = version,
                                crate_version = env!("CARGO_PKG_VERSION"),
                                "vox --version does not match this crate; mesh jobs may disagree with the CLI"
                            );
                        }
                    }
                    Err(e) => tracing::warn!(
                        vox_bin = %vox_bin.display(),
                        error = %e,
                        "could not run vox --version at executor construction"
                    ),
                }
                let exec = std::sync::Arc::new(vox_mesh_transport::InterpExecutor::new(
                    trust.clone(),
                    vox_bin,
                    vox_mesh_transport::protocol::JobLimits::default(),
                ));
                let inbox = std::sync::Arc::new(vox_mesh_transport::Inbox::at(&inbox_path()));
                vox_mesh_transport::endpoint::serve(ep, trust, exec, Some(inbox)).await;
                Ok(())
            }
            Some(t) => {
                let (ticket, peer) = peer_of(&t)?;
                if !yes {
                    println!("This ticket admits:\n");
                    println!("  {peer}\n");
                    println!(
                        "Pairing lets that peer send this machine work. This node now executes\n\
                         Vox received over the mesh (interpreter). Pairing never grants native execution."
                    );
                    let ok = dialoguer::Confirm::new()
                        .with_prompt("Trust this peer?")
                        .default(false)
                        .interact()
                        .unwrap_or(false);
                    if !ok {
                        anyhow::bail!("not paired");
                    }
                }
                let trust = MeshTrust::at(&trust_path());
                // Capture the ticket's addresses. Pairing is the only moment they
                // are known, and without them the peer directory can never reach
                // this peer -- mDNS does not announce, so an EndpointId alone is
                // not dialable.
                let addrs: Vec<std::net::SocketAddr> =
                    ticket.endpoint_addr().ip_addrs().copied().collect();
                trust.trust_with_addrs(&peer, label.as_deref(), &addrs)?;
                println!("Trusted {peer} (sandboxed).");

                let sk = identity::load_or_create(&key_path())?;
                let ep = vox_mesh_transport::endpoint::bind(sk).await?;
                let conn = ep
                    .connect(ticket.endpoint_addr().clone(), vox_mesh_transport::ALPN)
                    .await
                    .context("paired, but could not reach the peer — is it still running `vox mesh join`?")?;
                println!("Reachable: connected to {}.", conn.remote_id());
                println!("\nReciprocate on the other machine so it trusts you too:");
                println!("  vox mesh join {}", EndpointTicket::new(ep.addr()));
                conn.close(0u32.into(), b"paired");
                ep.close().await;
                Ok(())
            }
        },
        MeshCli::Exec { peer, script } => {
            let trust = MeshTrust::at(&trust_path());
            let rows = trust.rows();
            let target = resolve_trusted_peer(&rows, &peer)?.clone();
            let target_id: EndpointId = target
                .endpoint_id
                .parse()
                .context("stored peer endpoint_id is invalid")?;
            let addrs: Vec<std::net::SocketAddr> =
                target.addrs.iter().filter_map(|a| a.parse().ok()).collect();
            if addrs.is_empty() {
                anyhow::bail!(
                    "trusted peer '{}' has no stored socket addresses; re-pair with `vox mesh join <ticket>`",
                    target.label.as_deref().unwrap_or(&target.endpoint_id)
                );
            }
            let payload = std::fs::read(&script)
                .with_context(|| format!("failed to read script {}", script.display()))?;
            let mut addr = iroh::EndpointAddr::new(target_id);
            for a in addrs {
                addr = addr.with_ip_addr(a);
            }
            let sk = identity::load_or_create(&key_path())?;
            let ep = vox_mesh_transport::endpoint::bind(sk).await?;
            let resp_res: Result<vox_mesh_transport::JobResponse> = async {
                let conn = ep
                    .connect(addr, vox_mesh_transport::ALPN)
                    .await
                    .with_context(|| format!("could not connect to peer '{}'", peer))?;
                let (mut send, mut recv) = conn.open_bi().await?;
                let job_id = vox_mesh_transport::JobId(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(1),
                );
                vox_mesh_transport::protocol::write_frame(
                    &mut send,
                    &vox_mesh_transport::Hello::current(),
                )
                .await?;
                vox_mesh_transport::protocol::write_frame(
                    &mut send,
                    &vox_mesh_transport::JobRequest::Run {
                        job_id,
                        kind: vox_mesh_transport::TaskKind::VoxScript,
                        payload_bytes: payload.len() as u64,
                    },
                )
                .await?;
                vox_mesh_transport::protocol::write_frame(&mut send, &payload).await?;
                send.finish()?;
                let max_resp = vox_mesh_transport::JobLimits::default()
                    .max_output_bytes
                    .saturating_add(1024);
                let resp: vox_mesh_transport::JobResponse =
                    vox_mesh_transport::protocol::read_frame(&mut recv, max_resp).await?;
                conn.close(0u32.into(), b"exec");
                Ok(resp)
            }
            .await;
            ep.close().await;
            let resp = resp_res?;
            match resp {
                vox_mesh_transport::JobResponse::Output(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "peer": target.endpoint_id,
                                "ok": true,
                                "output": text,
                            })
                        );
                    } else {
                        print!("{text}");
                    }
                    Ok(())
                }
                vox_mesh_transport::JobResponse::Failed(msg) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "peer": target.endpoint_id,
                                "ok": false,
                                "output": msg,
                            })
                        );
                    }
                    anyhow::bail!("remote execution failed on {}: {msg}", target.endpoint_id);
                }
                other => {
                    anyhow::bail!("unexpected mesh response: {other:?}");
                }
            }
        }
        MeshCli::VerifyLive { probe_cloud } => {
            let report = collect_verify_live_report(probe_cloud).await;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "node_id: {}",
                    report["node_id"].as_str().unwrap_or("unknown")
                );
                println!(
                    "gpu_model: {}",
                    report["gpu_model_name"].as_str().unwrap_or("none")
                );
                println!("accelerator_free_mb: {}", report["accelerator_free_mb"]);
                println!("loaded_llm_models: {}", report["loaded_llm_models"]);
                println!("reachable_peers: {}", report["reachable_peers_count"]);
                if probe_cloud {
                    println!(
                        "openrouter_key_configured: {}",
                        report["openrouter_key_configured"]
                    );
                }
            }
            Ok(())
        }
    }
}

fn resolve_listener_port(cli_port: Option<u16>) -> u16 {
    resolve_listener_port_with_env(cli_port, std::env::var("VOX_MESH_PORT").ok().as_deref())
}

fn resolve_listener_port_with_env(cli_port: Option<u16>, env_val: Option<&str>) -> u16 {
    cli_port
        .or_else(|| env_val.and_then(|v| v.trim().parse::<u16>().ok()))
        .unwrap_or(vox_mesh_transport::DEFAULT_LISTENER_PORT)
}

fn resolve_trusted_peer<'a>(
    rows: &'a [vox_mesh_transport::TrustedEndpoint],
    query: &str,
) -> Result<&'a vox_mesh_transport::TrustedEndpoint> {
    let q = query.trim();
    if q.is_empty() {
        anyhow::bail!("peer label or endpoint_id prefix cannot be empty");
    }
    if let Some(exact) = rows.iter().find(|r| r.label.as_deref() == Some(q)) {
        return Ok(exact);
    }
    let matches: Vec<&vox_mesh_transport::TrustedEndpoint> = rows
        .iter()
        .filter(|r| r.endpoint_id.starts_with(q))
        .collect();
    match matches.as_slice() {
        [only] => Ok(*only),
        [] => anyhow::bail!("no trusted peer matches '{q}'"),
        _ => anyhow::bail!("ambiguous peer prefix '{q}'; supply more characters"),
    }
}

async fn sample_live_host_cpu_and_memory() -> (f32, u64) {
    let mut sys = sysinfo::System::new();
    sys.refresh_cpu_usage();
    tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL).await;
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    (sys.global_cpu_usage(), sys.available_memory())
}

async fn collect_verify_live_report(probe_cloud: bool) -> serde_json::Value {
    let mut rec = vox_populi::node_record_for_current_process("verify-live".into(), None);
    let (cpu_pct, mem_free) = sample_live_host_cpu_and_memory().await;
    rec.cpu_usage_pct = Some(cpu_pct);
    rec.memory_free_bytes = Some(mem_free);
    let loaded_llm_models = vox_populi::transport::probe_local_inference_residency(
        vox_populi::transport::DEFAULT_LOCAL_INFERENCE_ENDPOINTS,
    )
    .await;
    let reachable_peers = match identity::load_or_create(&key_path()) {
        Ok(sk) => match vox_mesh_transport::endpoint::bind(sk).await {
            Ok(ep) => {
                let trust = std::sync::Arc::new(MeshTrust::at(&trust_path()));
                let peers = vox_mesh_transport::directory(&ep, &trust).await;
                ep.close().await;
                peers
                    .into_iter()
                    .map(|p| p.endpoint_id.to_string())
                    .collect::<Vec<_>>()
            }
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    let openrouter_key_configured = if probe_cloud {
        serde_json::json!(
            vox_secrets::resolve_secret(vox_secrets::SecretId::OpenRouterApiKey).is_present()
        )
    } else {
        serde_json::Value::Null
    };
    serde_json::json!({
        "node_id": rec.id,
        "host_triple": rec.host_triple,
        "gpu_total_count": rec.gpu_total_count,
        "gpu_model_name": rec.gpu_model_name,
        "gpu_vram_total_mb": rec.gpu_vram_total_mb,
        "accelerator_free_mb": rec.accelerator_free_mb,
        "cpu_usage_pct": rec.cpu_usage_pct,
        "memory_free_bytes": rec.memory_free_bytes,
        "loaded_llm_models": loaded_llm_models,
        "reachable_peers_count": reachable_peers.len(),
        "reachable_peers": reachable_peers,
        "openrouter_key_configured": openrouter_key_configured,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_lives_under_the_user_dot_vox_dir_not_the_repo() {
        // A repo-relative path would mint mesh identities per checkout and make
        // pairing depend on which directory `vox` was run from.
        let k = key_path();
        let t = trust_path();
        assert!(k.ends_with("mesh.key"), "{}", k.display());
        assert!(t.ends_with("mesh_trust.json"), "{}", t.display());
        assert_eq!(k.parent(), t.parent(), "both live in the same ~/.vox dir");
    }

    #[test]
    fn the_trust_store_is_not_trusted_nodes_json() {
        // Different keyspace; overloading that file makes `untrust` ambiguous.
        assert!(!trust_path().ends_with("trusted_nodes.json"));
    }

    #[test]
    fn a_ticket_is_decoded_to_the_peer_it_would_admit_before_any_prompt() {
        // The confirmation is worth nothing if it cannot name who is being let in.
        let sk = iroh::SecretKey::from_bytes(&[3u8; 32]);
        let addr = iroh::EndpointAddr::from(sk.public());
        let ticket = EndpointTicket::new(addr);
        let (_t, peer) = peer_of(&ticket.to_string()).expect("round-trips");
        assert_eq!(peer, sk.public());
    }

    #[test]
    fn garbage_is_refused_with_a_message_naming_what_was_expected() {
        let e = peer_of("not-a-ticket").unwrap_err().to_string();
        assert!(e.contains("ticket"), "{e}");
    }

    #[test]
    fn verify_live_cli_variant_exists_with_probe_cloud_flag() {
        let _ = MeshCli::VerifyLive { probe_cloud: true };
    }

    #[tokio::test]
    async fn sample_live_host_cpu_and_memory_returns_real_values() {
        let (cpu_pct, mem_free) = sample_live_host_cpu_and_memory().await;
        assert!(
            (0.0..=100.0).contains(&cpu_pct),
            "unexpected cpu_pct: {cpu_pct}"
        );
        assert!(mem_free > 0, "expected non-zero available system memory");
    }

    #[test]
    fn resolve_listener_port_prefers_cli_then_env_then_default() {
        assert_eq!(
            resolve_listener_port_with_env(Some(42000), Some("43000")),
            42000
        );
        assert_eq!(resolve_listener_port_with_env(None, Some("43000")), 43000);
        assert_eq!(
            resolve_listener_port_with_env(None, Some("not-a-port")),
            vox_mesh_transport::DEFAULT_LISTENER_PORT
        );
        assert_eq!(
            resolve_listener_port_with_env(None, None),
            vox_mesh_transport::DEFAULT_LISTENER_PORT
        );
    }

    #[test]
    fn resolve_trusted_peer_matches_label_and_endpoint_prefix() {
        let rows = vec![
            vox_mesh_transport::TrustedEndpoint {
                endpoint_id: "ab5b4ea7c490ab4d".into(),
                label: Some("win-cpu".into()),
                level: TrustLevel::Sandboxed,
                addrs: vec!["192.168.1.2:41920".into()],
            },
            vox_mesh_transport::TrustedEndpoint {
                endpoint_id: "ab99001122334455".into(),
                label: Some("linux-gpu".into()),
                level: TrustLevel::Sandboxed,
                addrs: vec![],
            },
        ];
        assert_eq!(
            resolve_trusted_peer(&rows, "win-cpu").unwrap().endpoint_id,
            "ab5b4ea7c490ab4d"
        );
        assert_eq!(
            resolve_trusted_peer(&rows, "ab5b").unwrap().endpoint_id,
            "ab5b4ea7c490ab4d"
        );
        assert!(resolve_trusted_peer(&rows, "").is_err());
        assert!(resolve_trusted_peer(&rows, "ab").is_err());
        assert!(resolve_trusted_peer(&rows, "missing").is_err());
    }
}
