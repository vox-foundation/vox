---
title: "Mesh, Orchestrator & Clutch Reality-vs.-Fantasy Forensic Audit (2026)"
description: "Evidence-backed call-graph audit classifying Vox mesh transport, hardware telemetry, orchestrator loops, lease fencing, and Clutch hybrid routing as live, fragile, stubbed, or doc-only."
category: "architecture"
topic: "mesh-orchestrator-audit"
domain: "mesh"
status: "current"
authorship: "ai-assisted"
authorship_model: "Gemini"
training_eligible: true
training_rationale: "Forensic architecture audit of Vox distributed mesh, orchestrator, and Clutch routing."
---

# Mesh, Orchestrator & Clutch Reality-vs.-Fantasy Forensic Audit (2026)

<!-- kb:summary -->
This document records the 2026-12-24 forensic Reality-vs.-Fantasy audit of Vox's distributed mesh (`vox-mesh-transport`, `vox-populi`, `vox-plugin-populi-mesh`), orchestrator runtime (`vox-orchestrator`, `vox-orchestrator-d`), lease fencing/idempotency primitives, and Clutch hybrid local-plus-cloud routing (`vox-actor-runtime::llm`, `vox-orchestrator-mcp`). Every classification cites live Rust call-graph lines rather than comments, READMEs, or mock unit tests. It exposes critical gaps—including a dummy QUIC loopback echo, unwired `CloudFallbackPolicy` cascade, missing result-commit fencing epochs, ignored remote cancellations, and unpopulated `loaded_llm_models`—and defines the conflict-free parallel crate ownership matrix used to close them under strict TDD and Doubt-Driven Development.
<!-- /kb:summary -->

## Target Unified Architecture

```vox-diagram
graph {
    node Client: "CLI / GUI / Agent Request"
    node Clutch: "Unified Clutch Policy Engine"
    node Orch: "Orchestrator (Timeouts, Crons, Fencing)"
    node Idemp: "BLAKE3 Idempotency & Epoch Ledger"
    node Balancer: "Capacity-Aware Balancer (CPU/RAM/VRAM/Models)"
    node Mesh: "Canonical Mesh Transport (iroh QUIC / HTTP)"
    node LocalPeers: "LAN / Tailscale Worker Nodes"
    node CloudAPI: "OpenRouter / Cloud API (Clavis Secrets)"
    Client -> Clutch
    Clutch -> Orch
    Orch -> Idemp
    Idemp -> Balancer
    Balancer -> Mesh
    Mesh -> LocalPeers
    Clutch -> CloudAPI
}
```

## Classification Matrix

| Area | Sub-Component | Classification | Primary Evidence |
|---|---|---|---|
| Transport | `vox-mesh-transport` iroh QUIC & `InterpExecutor` (`VoxScript`) | `VERIFIED_LIVE` | `crates/vox-mesh-transport/src/endpoint.rs:138-261`, `interp_executor.rs:455-505` |
| Transport | `vox-mesh-transport` mDNS auto-discovery | `PAPER_CODE_STUB` | `crates/vox-mesh-transport/src/directory.rs:146-153` |
| Transport | `vox-actor-runtime::llm::mesh_quic` streaming | `PAPER_CODE_STUB` | `crates/vox-actor-runtime/src/llm/mesh_quic.rs:253-276` (`run_default_mesh_loopback`) |
| Transport | `vox-populi::transport` Axum HTTP control plane | `WIRED_BUT_FRAGILE` | `crates/vox-populi/Cargo.toml:19` (marked deprecated, still live) |
| Transport | `vox-plugin-populi-mesh` HTTP plugin copy | `PAPER_CODE_STUB` | Zero workspace consumers; drifted `select_best_node` |
| Transport | `remote_worker.rs` `no-exec` / `echo_result` | `WIRED_BUT_FRAGILE` | `crates/vox-orchestrator/src/a2a/remote_worker.rs:92-104, 187-189, 511` |
| Transport | Heterogeneous multi-node batch sharding | `DESIGN_DOC_FANTASY` | `dispatch.rs:16-120` (single-node forward only) |
| Telemetry | macOS Metal probe (`macos_metal.rs`) | `VERIFIED_LIVE` | `crates/vox-populi/src/mens/hardware/macos_metal.rs:31-37, 182-207` |
| Telemetry | Linux DRM & Windows fallback probes | `PAPER_CODE_STUB` | `linux_drm.rs:38,57`, `windows_fallback.rs:43-50`, `mod.rs:34-61` |
| Telemetry | `node_record_for_current_process` & heartbeats | `WIRED_BUT_FRAGILE` | `crates/vox-populi/src/lib.rs:276, 300, 301`; `populi_cli.rs:1480-1486` |
| Telemetry | Local model residency (`loaded_llm_models`) | `DESIGN_DOC_FANTASY` | Never populated outside `dispatch.rs:493` unit test |
| Telemetry | Scheduler `select_best_node` | `WIRED_BUT_FRAGILE` | `dispatch.rs:197-215` (ignores `accelerator_free_mb`, zero locality) |
| Orchestrator | `vox-orchestrator-d` boot pollers (`AgentFleet::run`) | `VERIFIED_LIVE` | `crates/vox-orchestrator-d/src/daemon_steps/run.rs:202-285` |
| Orchestrator | `Orchestrator::spawn_background_tasks` | `PAPER_CODE_STUB` | `core/mod.rs:286-309` (never called by daemon) |
| Orchestrator | `observer_loop.rs` tickers & idle handling | `WIRED_BUT_FRAGILE` | `observer_loop.rs:16-18, 64-88` (Burst + idle spam) |
| Orchestrator | `HeartbeatMonitor` + `scaling.rs` timeouts | `WIRED_BUT_FRAGILE` | `scaling.rs:241-298`, `heartbeat.rs:230-260` (flat timeout, 10s escalation) |
| Orchestrator | `models/autonomic.rs` nightly cron | `PAPER_CODE_STUB` | `models/autonomic.rs:202-222, 297-339` (no cron/spawn) |
| Orchestrator | `CancellationToken` graceful shutdown | `DESIGN_DOC_FANTASY` | 0 uses (`interrupt.rs:33`) |
| Fencing | `leases.rs` atomic grant/renew/release | `VERIFIED_LIVE` | `leases.rs:50-175` (`409 Conflict` on held `scope_key`) |
| Fencing | `lease_gate.rs` (`check_before_local_fallback`) | `PAPER_CODE_STUB` | `lease_gate.rs:22`, `mesh.rs:24` (0 prod callers) |
| Fencing | `fencing_epoch` check on `RemoteTaskResult` commit | `DESIGN_DOC_FANTASY` | `envelope.rs:241-254`; bypassed in `mesh.rs:324-340` when `delegate` is `None` |
| Fencing | Remote task cancellation (`RemoteTaskCancel`) | `PAPER_CODE_STUB` | `lifecycle_ops.rs:167-230`; ignored at `remote_worker.rs:641` |
| Fencing | Content-addressed idempotency keys | `WIRED_BUT_FRAGILE` | `task_submit.rs:614` (`orch-remote-{task_id}-{now}`) |
| Clutch | `ClutchProfile` & `InferencePrivacyMode` | `VERIFIED_LIVE` | `clutch.rs:64-129`, `select.rs:169-231` |
| Clutch | `CloudFallbackPolicy` + `execute_pre_first_token_cascade` | `PAPER_CODE_STUB` | `cascade.rs:91-214` (0 prod callers) |
| Clutch | Clavis (`vox_secrets::resolve_secret`) compliance | `VERIFIED_LIVE` | `resolve_egress.rs:51`, `routing_policy.rs:146-163` |
| Clutch | Single `vox_actor_runtime::llm` boundary | `WIRED_BUT_FRAGILE` | Bypassed by raw `reqwest::Client` in `vox-orchestrator-mcp/src/llm_bridge/` |
| Clutch | Busy-LAN queue hold & mid-stream drop recovery | `DESIGN_DOC_FANTASY` | Unwired in `select.rs` and `cascade.rs:196-204` |

## Design-Doc Reconciliation

| Document | Verdict | Key Finding |
|---|---|---|
| `docs/src/reference/populi.md` | `PARTIALLY_STALE` | Omits `vox-mesh-transport` (`iroh` QUIC) shift. |
| `docs/src/architecture/mesh-and-language-distribution-ssot-2026.md` | `NEEDS_RECONCILIATION` | Aspirational 7-phase spine not yet shipped. |
| `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md` | `PARTIALLY_STALE` | Cascade remains unwired and MCP raw `reqwest` funnel persists. |
| `docs/src/architecture/populi-mesh-north-star-2026.md` | `PARTIALLY_STALE` | Needs ADR-017 flag and ADR-047 `iroh` status refresh. |
| `docs/src/architecture/populi-mesh-a2a-durability-spec-2026.md` | `ACCURATE` | Self-marked deprecated (`VoxDb` replaced `mesh.db`). |
| `docs/src/adr/017-populi-lease-remote-execution.md` | `ACCURATE` | Flag-gated lease remote execution (default off). |
| `docs/src/adr/018-populi-gpu-truth-layering.md` | `ACCURATE` | Design intent; off-macOS defaults rely on operator flags. |
| `docs/src/adr/020-populi-mesh-scaling-transport-default.md` | `ACCURATE` | Self-marked superseded by ADR-047. |

## Conflict-Free Parallel Crate Ownership Matrix

- **Slice 1 (Foundation — `Carbon`):** `vox-mesh-types`, `vox-populi-types`, `vox-orchestrator-types` + Tier-1 real-socket multi-process test harness.
- **Slice 2 Track A (`Neon`):** `vox-mesh-transport`, `vox-populi/src/transport/handlers/{a2a,leases}.rs`, `vox-actor-runtime/src/llm/mesh_quic.rs`.
- **Slice 2 Track B (`Helium`):** `vox-populi/src/mens/hardware/**`, `vox-populi/src/lib.rs`, `vox-populi/src/transport/handlers/{nodes,dispatch}.rs`.
- **Slice 3 Track C (`Neon`):** `vox-orchestrator/src/a2a/**`, `vox-orchestrator/src/orchestrator/{observer_loop,scaling,agent/lifecycle_ops,core/mod}.rs`, `vox-orchestrator-d/src/daemon_steps/run.rs`.
- **Slice 3 Track D (`Helium`):** `vox-orchestrator/src/models/select.rs`, `vox-actor-runtime/src/llm/{cascade,chat}.rs`, `vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs`.
- **Slice 4 (Gate — `Carbon`):** 6-scenario chaos suite, Clavis-redacted `vox mesh verify-live`, and `docs/src/` SSOT sync.

## Post-Implementation Remediation Status

| Subsystem | Before | After Remediation |
|---|---|---|
| `mesh_quic` LLM streaming | `PAPER_CODE_STUB` | Fail-closed `MeshWireFrame::Failed(...)` when no live handler is registered. |
| Lease fencing & idempotency | `DESIGN_DOC_FANTASY` | `FencingEpoch`, `IdempotencyLedger`, BLAKE3 `content_idempotency_key`, `409 Conflict` stale renew. |
| Zombie result hijack | `DESIGN_DOC_FANTASY` | Unconditional ack+drop when `populi_remote_delegate` is `None`; `fencing_epoch`/`lease_id`/`worker_node_id` fields added. |
| Remote task cancellation | `PAPER_CODE_STUB` | `REMOTE_TASK_CANCEL_TYPE` parsed, acked, and skipped in worker inbox loop. |
| Local model residency | `DESIGN_DOC_FANTASY` | `probe_local_inference_residency()` queries `VoxLocal`, `Ollama`, `oMLX`, and `LM Studio` over `.no_proxy()` loopback. |
| Capacity balancer & TTL | `WIRED_BUT_FRAGILE` | 30s heartbeat TTL decay + live `accelerator_free_mb` floor and scoring bonus. |
| Observer loop & crons | `WIRED_BUT_FRAGILE` | `MissedTickBehavior::Skip`, `watch` shutdown, edge-triggered notifications. |
| Hybrid Clutch busy-LAN policy | `DESIGN_DOC_FANTASY` | `HybridClutchMode` + `ClutchRoutingPolicy::should_burst_to_cloud` hold/burst thresholds. |
| Tier-2 live smoke probe | Missing | `vox mesh verify-live [--json]` probes host telemetry, local residency, trusted `iroh` peers, and Clavis OpenRouter key presence (strictly redacted). |

Run live hardware/peer verification across physical LAN/Tailscale machines with:

```text
vox mesh verify-live --json
```

## Live 2-Machine Mac ↔ Windows Doubt-Driven Verification (2026-12-27)

Real `iroh` QUIC pairing and telemetry probes were executed between `aarch64-apple-darwin` (`f62d35ba...`, `mac-gpu`) and `x86_64-pc-windows-msvc` (`ab5b4ea7...`, `win-cpu`):

- **Mac live probe (against active Windows listener):** `Apple Silicon GPU` (`110101` MB total / `53817` MB free), `65.03%` CPU, `~95.0 GiB` free RAM (`101976817664` B), `4` loaded local LLMs (`gemma4:31b-it-q8_0`, `qwen3-vl:8b`, `qwen3.8:27b`, `qwen4:35b-a3b-q4_K_M`), `openrouter_key_configured: true`, **`reachable_peers_count: 1`** (`ab5b4ea7c490ab4d77420a70321ab0c066558833790396041de185b7d6453f6b`).
- **Windows live probe (against active Mac listener):** `Intel(R) UHD Graphics 630` (`0` MB dedicated / `3462` MB shared), `4.39%` CPU, `~6.77 GiB` free RAM (`7267016704` B), `loaded_llm_models: []`, `openrouter_key_configured: true`, **`reachable_peers_count: 1`** (`f62d35ba3fa6245b39df9e5d44ab2d40be1c55420ff94b33c2eab0fbd69b8702`).
- **Dead-peer drop detection:** Stopping the Mac listener (`task-705`) immediately dropped Windows `verify-live` from `reachable_peers_count: 1` → `0` (`reachable_peers: []`, zero stale peer caching).
- **Doubt-driven live findings:**
  1. **Ephemeral UDP port drift:** Each `mesh join` run binds a fresh ephemeral UDP port while `swarm_discovery::sender` logs `no addresses for peer, not announcing`. Probing a restarted listener returns `reachable_peers_count: 0` until the active ticket is re-consumed.
  2. **No direct `vox mesh exec` CLI verb + missing `vox` on Windows `PATH`:** Windows `mesh join` logged `vox_bin=vox error=program not found`; `mesh_cli.rs` exposes pairing/trust/`verify-live` only, while `.vox` job dispatch lives at the `vox-mesh-transport` library/orchestrator layer.
  3. **Feature-flag drift:** `./target/release/vox-ml-cli` (`1f274a4d4`) lacked `--features populi`; live probes required `/Users/brbrainerd/.cargo/bin/vox-ml-cli` (`65f2dbdb1`).
- **Automated transport gate (`cargo test --broker-run-timeout 900 -p vox-mesh-transport`):** `92 passed; 0 failed; 11 ignored` (`59` lib, `3` `interp_executor`, `7` `mailbox`, `23` `security`, `exit 0` in `6m14s`).
- **Fixed listener port & `vox mesh exec` follow-ups (2026-12-27):** Added `DEFAULT_LISTENER_PORT = 41920` / `bind_on_port` (`--port` / `VOX_MESH_PORT` on `mesh join`) and direct `vox-ml-cli mesh exec <peer> <script.vox>` (`bind_on_port_reuses_fixed_udp_port_across_restarts`: `1/1`, `mesh_cli`: `8/8`). Live Mac → Windows `mesh exec win-cpu mesh_ping.vox --json` verified both fail-closed error propagation before Windows installed `vox.exe` (`{"ok":false,"output":"spawn vox: program not found"}`, `exit 1`) and full sandboxed remote execution after Windows installed `vox 0.7.0+build.7340 (e961c9902)` (`{"peer":"ab5b4ea7c490ab4d77420a70321ab0c066558833790396041de185b7d6453f6b","ok":true,"output":"mesh-exec-ok\n"}`, `exit 0`).

See [`.planning/mesh-audit/MESH_REALITY_VS_FANTASY.md`](../../../.planning/mesh-audit/MESH_REALITY_VS_FANTASY.md) for the full line-level forensic report.
