# Vox Mesh, Orchestrator & Clutch Reality-vs.-Fantasy Forensic Audit

**Audit Date:** 2026-12-24
**Milestone:** `v12.3` (`--ws mesh-orchestrator-clutch-reality-v123`, Phase 696 / `Slice 0 — Carbon`)
**Method:** Direct inspection of live Rust call graphs, Tokio spawns, wire handlers, CLI entrypoints, hardware probes, config parsers, and non-archive `docs/src/` documents. No claims were accepted from comments, READMEs, or mock unit tests. `archive/` and `docs/src/archive/` were never read.
**Canonical Docs Mirror:** [`docs/src/architecture/mesh-orchestrator-reality-audit-2026.md`](../../docs/src/architecture/mesh-orchestrator-reality-audit-2026.md)

## Classification Legend

| Status | Meaning |
|---|---|
| **`VERIFIED_LIVE`** | Wired end-to-end to real runtime, sockets, hardware, or live enforcement path. |
| **`WIRED_BUT_FRAGILE`** | Wired on a live path, but carries critical missing fields, silent fallbacks, race conditions, or split-brain drift. |
| **`PAPER_CODE_STUB`** | Structs, functions, mocks, or tests exist, but are never called in production (or always return stub/error/echo responses). |
| **`DESIGN_DOC_FANTASY`** | Claimed or implied by specs/comments/field names, with no live implementation backing it. |

## Executive Summary

Vox has real foundations — `iroh` QUIC pairing and single-script `.vox` execution (`vox-mesh-transport`), macOS Metal memory probing (`macos_metal.rs`), atomic in-memory lease issuance (`leases.rs`), live `ClutchProfile` + `InferencePrivacyMode` filtering, and Clavis (`vox_secrets::resolve_secret`) compliance. However, **end-to-end distributed work division, live multi-OS GPU/residency balancing, zombie-fenced idempotency, graceful cron/poller shutdown, and Clutch-governed hybrid failover are NOT live today**. Key illusions include:

1. `mesh_quic.rs` silently falls back to `run_default_mesh_loopback()` echoing `"[mesh/<model>] <msg>"` with hardcoded `12`/`8` tokens because zero production callers invoke `register_mesh_quic_handler`.
2. `CloudFallbackPolicy` and `execute_pre_first_token_cascade` (`cascade.rs`) have **zero production callers** (test-only).
3. `RemoteTaskResult` carries **no `lease_id` or `fencing_epoch`**, and `drain_populi_remote_task_results` (`mesh.rs:324-340`) skips its `idempotency_key` check entirely when `populi_remote_delegate` is `None` after local fallback — enabling stale remote worker hijack!
4. `remote_worker.rs:641` drops all non-`REMOTE_TASK_ENVELOPE_TYPE` inbox rows, so `RemoteTaskCancel` is **never processed** even when `populi_remote_execute_experimental = true`.
5. `loaded_llm_models` is **never populated outside unit tests**, Linux DRM & Windows fallback hardcode `vram_mb: 0`, and `HardwareRegistry::monitor()` returns `None` off macOS.
6. `vox-orchestrator-d` never calls `Orchestrator::spawn_background_tasks()`, zero `CancellationToken` uses exist anywhere in orchestrator/daemon, and `observer_loop.rs` uses default `MissedTickBehavior::Burst` while spamming `SocratesResearchRequest` every idle tick.

## Master Reality-vs.-Fantasy Classification Matrix (Areas 1–5)

### Area 1: Multi-Node Work Division & Network Transport

| Sub-Component | Classification | Live Call-Graph Evidence |
|---|---|---|
| `vox-mesh-transport` iroh QUIC pairing & `InterpExecutor` (`VoxScript`) | **`VERIFIED_LIVE`** | `crates/vox-ml-cli/src/commands/mesh_cli.rs:180-282`, `crates/vox-mesh-transport/src/endpoint.rs:138-261`, `crates/vox-mesh-transport/src/interp_executor.rs:455-505` (executes `VoxScript` via `vox run --mode interp` over ALPN `vox/job/1`). |
| `vox-mesh-transport` mDNS auto-discovery | **`PAPER_CODE_STUB`** | `crates/vox-mesh-transport/src/directory.rs:146-153` explicitly notes mDNS does not announce; manual ticket IP exchange into `~/.vox/mesh_trust.json` is required. |
| `vox-actor-runtime::llm::mesh_quic` QUIC LLM streaming | **`PAPER_CODE_STUB`** | `crates/vox-actor-runtime/src/llm/mesh_quic.rs:25-39, 152-167, 253-276`: `register_mesh_quic_handler` has 0 production callers (only unit test `:327`); falls back to `run_default_mesh_loopback()` returning fake tokens (`12`/`8`, `ttft_ms: 15`, `tpot_ms: 3.5`). |
| `vox-populi::transport` Axum HTTP control/worker plane | **`WIRED_BUT_FRAGILE`** | `crates/vox-populi/Cargo.toml:19` marks HTTP transport `# DEPRECATED`, yet it remains the live HTTP plane in `populi_cli.rs:1160-1495`, `task_submit.rs`, `remote_worker.rs`, and `mesh_federation_poll.rs`. |
| `vox-plugin-populi-mesh` HTTP plugin copy | **`PAPER_CODE_STUB`** | Diverged fork of `vox-populi::transport` with 0 static workspace consumers; `select_best_node` (`crates/vox-plugin-populi-mesh/src/transport/handlers/dispatch.rs:163-195`) drifted to CPU-only sorting. |
| `remote_worker.rs` `no-exec` / `echo_result` fallback | **`WIRED_BUT_FRAGILE`** | `crates/vox-orchestrator/src/a2a/remote_worker.rs:92-104, 187-189, 511`: under `"no-exec"` policy returns `success: true` with `"remote worker accepted payload (N bytes)"` without executing work. |
| `InterpExecutor` non-`VoxScript` & `InferChat` | **`PAPER_CODE_STUB`** | `crates/vox-mesh-transport/src/interp_executor.rs:489-499`: rejects all non-`VoxScript` task kinds and `JobRequest::InferChat` with `"no engine installed"`. |
| Multi-part heterogeneous batch sharding coordinator | **`DESIGN_DOC_FANTASY`** | `dispatch_script` (`dispatch.rs:16-120`) forwards a single `DispatchRequest` to a single `select_best_node` target via `tokio::spawn` with no sharder, semaphore backpressure, or work-stealing retry on drop. |

### Area 2: CPU & GPU Resource Balancing

| Sub-Component | Classification | Live Call-Graph Evidence |
|---|---|---|
| macOS Metal probe (`macos_metal.rs`) | **`VERIFIED_LIVE`** | `crates/vox-populi/src/mens/hardware/macos_metal.rs:31-37, 182-207`: genuinely queries `MTLCreateSystemDefaultDevice().recommendedMaxWorkingSetSize()` and parses `vm_stat` pressure (`model_name` hardcoded `"Apple Silicon GPU"`, `gpu_count: 1`). |
| Linux DRM & Windows fallback probes | **`PAPER_CODE_STUB`** | `linux_drm.rs:38,57` hardcodes `vram_mb: 0` and `pci_bus_id: Some("0000:01:00.0")`; `windows_fallback.rs:43-50` hardcodes `vram_mb: 0` and `ComputeBackend::Cpu`; `mod.rs:34-61` `HardwareRegistry::monitor()` returns `None` off macOS. (`size_select.rs:69-78` separately calls `nvidia-smi` for free memory.) |
| `node_record_for_current_process` & worker heartbeats | **`WIRED_BUT_FRAGILE`** | `crates/vox-populi/src/lib.rs:276, 300, 301` hardcodes `cpu_usage_pct: None`, `memory_free_bytes: None`, `loaded_llm_models: None`. `populi_cli.rs:1480-1486` updates CPU/RAM via `sysinfo::System` on heartbeat ticks, but **never** refreshes `accelerator_free_mb` or `loaded_llm_models`. |
| Local inference residency (`loaded_llm_models`: Ollama / LM Studio / oMLX / VoxLocal) | **`DESIGN_DOC_FANTASY`** | Zero production code populates `NodeRecord.loaded_llm_models` (only unit test `crates/vox-populi/src/transport/handlers/dispatch.rs:493`). |
| Capacity-aware scheduler (`select_best_node`) | **`WIRED_BUT_FRAGILE`** | `vox-populi/src/transport/handlers/dispatch.rs:163-216` scores live CPU/RAM + startup GPU count, ignores `accelerator_free_mb`, and gets `0.0` locality bonus because `loaded_llm_models` is always `None`. `vox-plugin-populi-mesh` `dispatch.rs:186-195` sorts by CPU only (with test `select_best_node_ignores_accelerator_free_mb`). |

### Area 3: Orchestrator Timeouts, Monitoring Cycles & Crons

| Sub-Component | Classification | Live Call-Graph Evidence |
|---|---|---|
| `vox-orchestrator-d` boot pollers (`AgentFleet::run`, `tick()`) | **`VERIFIED_LIVE`** | `crates/vox-orchestrator-d/src/daemon_steps/run.rs:202-285` and `crates/vox-orchestrator/src/runtime.rs:1625-1649` spawn `AgentFleet::run()` ticking every `D_1S` plus federation/A2A/socrates/flywheel/attention pollers. Fragility: `step_a2a_result`, `step_a2a_worker`, and `step_clarification` pass throwaway `Arc::new(Mutex::new(None))` join handles (`run.rs:236, 243, 257`). |
| `Orchestrator::spawn_background_tasks` | **`PAPER_CODE_STUB`** | `crates/vox-orchestrator/src/orchestrator/core/mod.rs:286-309` spawns `observer_loop` + `catalog_refresh`, but `vox-orchestrator-d` **never calls it** (only `vox-cli-core/src/orchestrator_driver.rs:86-87` wraps it). |
| `observer_loop.rs` tickers & idle handling | **`WIRED_BUT_FRAGILE`** | `crates/vox-orchestrator/src/orchestrator/observer_loop.rs:16-18, 64-88`: uses default `MissedTickBehavior::Burst`, has no shutdown signal, does no opportunistic pickup when `queue_depth == 0`, and spams `A2AMessageType::SocratesResearchRequest` every tick while idle or `> 10`. |
| `HeartbeatMonitor` + `scaling.rs` timeouts | **`WIRED_BUT_FRAGILE`** | `scaling.rs:241-298` uses one flat global `task_timeout_ms` (no adaptive per-task timeouts). `heartbeat.rs:230-260` increments `miss_count` every 1s `tick()` once past `stale_threshold_ms`, escalating `Warn(1) -> Alert(3) -> Critical(5) -> Dead(10)` in 10 seconds instead of `10 * stale_threshold`. |
| `models/autonomic.rs` nightly cron | **`PAPER_CODE_STUB`** | `crates/vox-orchestrator/src/models/autonomic.rs:7-9, 202-222, 297-339`: zero Tokio spawns, zero cron schedulers, telemetry-only `record_classification`, literal `- [ ]` TODO checkboxes. |
| `CancellationToken` graceful shutdown | **`DESIGN_DOC_FANTASY`** | Zero uses of `tokio_util::sync::CancellationToken` in `vox-orchestrator` or `vox-orchestrator-d` (`interrupt.rs:33`). Loops run infinite `loop {}` bodies. |

### Area 4: Anti-Waste & Anti-Repeated-Work Guarantees

| Sub-Component | Classification | Live Call-Graph Evidence |
|---|---|---|
| `leases.rs` atomic grant/renew/release | **`VERIFIED_LIVE`** | `vox-populi` and `vox-plugin-populi-mesh` `transport/handlers/leases.rs:50-175`: uses `exec_lease_id_gen.fetch_add(1, Ordering::Relaxed)` under `st.exec_leases.write().await` and rejects conflicting `scope_key` grants with `409 Conflict`. |
| `lease_gate.rs` (`check_before_local_fallback`) | **`PAPER_CODE_STUB`** | `crates/vox-orchestrator/src/a2a/dispatch/lease_gate.rs:22-45` wrapped by `mesh.rs:24-50`: **0 production callers**. |
| Fencing token check on `RemoteTaskResult` commit | **`DESIGN_DOC_FANTASY`** | `crates/vox-orchestrator/src/a2a/envelope.rs:241-254` omits `lease_id`, `fencing_epoch`, and `worker_node_id`. `drain_populi_remote_task_results` (`mesh.rs:324-340`) checks `idempotency_key` ONLY when `delegate.is_some()`. If local fallback cleared `populi_remote_delegate`, Node A's late result bypasses the check and completes/fails the live local task! |
| Remote task cancellation (`RemoteTaskCancel`) | **`PAPER_CODE_STUB`** | `lifecycle_ops.rs:167-172` skips cancel entirely when `populi_remote_execute_experimental == false`. Even when `true`, `remote_worker.rs:641-643` drops every inbox row where `msg.message_type != REMOTE_TASK_ENVELOPE_TYPE`, ignoring `REMOTE_TASK_CANCEL_TYPE`. |
| Content-addressed idempotency keys | **`WIRED_BUT_FRAGILE`** | `task_submit.rs:614` builds `format!("orch-remote-{}-{}", task_id.0, now)` (timestamp-based, not BLAKE3 content hash). Resubmitting identical work generates a new key. |

### Area 5: Clutch Settings & Hybrid Local + Cloud (OpenRouter / API Key) Routing

| Sub-Component | Classification | Live Call-Graph Evidence |
|---|---|---|
| `ClutchProfile` (`Free \| Efficiency \| Balanced \| Genius`) & `InferencePrivacyMode` (`LocalOnly \| MeshOnly \| Any`) | **`VERIFIED_LIVE`** | `crates/vox-orchestrator-types/src/clutch.rs:64-129`, `crates/vox-orchestrator/src/models/select.rs:169-231, 386-520`, `crates/vox-orchestrator-mcp/src/llm_bridge/local_health.rs:116-123`. |
| `CloudFallbackPolicy` + `execute_pre_first_token_cascade` | **`PAPER_CODE_STUB`** | `crates/vox-config/src/operator_registry.rs:124-132`, `crates/vox-actor-runtime/src/llm/cascade.rs:91-214`: **0 production callers** across all crates (called only in unit tests `cascade.rs:1082-1221`). |
| Missing/rate-limited (`429`)/quota (`402`) handling | **`WIRED_BUT_FRAGILE`** | Missing keys filter candidates (`select.rs:224-227`, `cascade.rs:474`). `infer_with_retry` (`chat.rs:549-564`) skips to next candidate on `429`/`402` with no per-candidate backoff; `402` falls into generic `client-error` (`chat.rs:197-223`) without a dedicated quota-exhausted classification. |
| Clavis (`vox_secrets::resolve_secret`) compliance | **`VERIFIED_LIVE`** | All audited callers (`resolve_egress.rs:51`, `routing_policy.rs:146-163`, `llm_bridge/{provider_auth,provider_adapter,infer,resolve}.rs`) resolve API keys via Clavis. |
| Single `vox_actor_runtime::llm` boundary | **`WIRED_BUT_FRAGILE`** | `crates/vox-orchestrator-mcp/src/llm_bridge/` bypasses `vox_actor_runtime::llm` with a parallel raw `reqwest::Client` funnel (acknowledged in `crates/vox-actor-runtime/src/llm/chat.rs:55-57`). |
| Busy-vs-offline LAN peer queue/wait thresholds & mid-stream drop recovery | **`DESIGN_DOC_FANTASY`** | `select.rs` never gates on `mesh_directory::queue_stats()`; `execute_pre_first_token_cascade` (`cascade.rs:196-204`) halts mid-stream when `ttft_ms.is_some()` and is unwired in prod. |

## Non-Archive Design-Doc Reconciliation (`docs/src/`)

| Document | Verdict | Reality Delta |
|---|---|---|
| `docs/src/reference/populi.md` | `PARTIALLY_STALE` | Honest about HTTP plane limits, but omits `vox-mesh-transport` (`iroh` QUIC) shift. |
| `docs/src/architecture/mesh-and-language-distribution-ssot-2026.md` | `NEEDS_RECONCILIATION` | Aspirational 7-phase spine (`DurablePromise[T]`, CAS code mobility, op-fragments) not yet shipped. |
| `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md` | `PARTIALLY_STALE` | Some v7.8 gaps resolved (`ClutchProfile`, 3-way privacy split), but `execute_pre_first_token_cascade` remains unwired and MCP raw `reqwest` funnel persists. |
| `docs/src/architecture/populi-mesh-north-star-2026.md` | `PARTIALLY_STALE` | Candidly flags unshipped items; needs refresh for ADR-017 flag state and ADR-047 `iroh` QUIC status. |
| `docs/src/architecture/populi-mesh-a2a-durability-spec-2026.md` | `ACCURATE` | Self-marked `deprecated` / superseded (`VoxDb` replaced `mesh.db`). |
| `docs/src/adr/017-populi-lease-remote-execution.md` | `ACCURATE` | Correctly documents flag-gated lease remote execution (default off). |
| `docs/src/adr/018-populi-gpu-truth-layering.md` | `ACCURATE` | Correctly marked design intent; default builds still rely on operator flags off macOS. |
| `docs/src/adr/020-populi-mesh-scaling-transport-default.md` | `ACCURATE` | Correctly self-marked superseded by ADR-047 (`iroh` QUIC). |

## Conflict-Free Parallel Crate Ownership Matrix & Wire-Contract Blueprint

To maximize parallel `Neon`/`Helium` throughput with zero Cargo lock contention and zero new `layers.toml` / `crate-edges` violations, execute **package-scoped Cargo invocations** (`cargo check/nextest/clippy -p <crate>`) across disjoint ownership slices:

| Slice / Phase | Owner Model | Disjoint Crate & Module Ownership | Deliverables |
|---|---|---|---|
| **Slice 1 (Phase 697 — Foundation)** | `Carbon` | `crates/vox-mesh-types`, `crates/vox-populi-types`, `crates/vox-orchestrator-types` + Tier-1 test harness module | Monotonic `fencing_epoch: u64`, `vox-crypto` BLAKE3 `idempotency_key`, `TaskResourceProfile` (`CpuBound \| GpuInference \| GpuHeavy`), explicit `ExecutionOutcome` (remove fake echo/loopback), Tier-1 multi-process socket + OpenRouter fault HTTP server. |
| **Slice 2 Track A (Phase 698)** | `Neon` | `crates/vox-mesh-transport`, `crates/vox-populi/src/transport/handlers/{a2a,leases}.rs`, `crates/vox-actor-runtime/src/llm/mesh_quic.rs` | Canonical real-socket transport wiring (deprecate/quarantine duplicate `vox-plugin-populi-mesh`), multi-node batch sharding coordinator, `REMOTE_TASK_CANCEL_TYPE` handling, Ed25519 + BLAKE3 frame checks. |
| **Slice 2 Track B (Phase 698)** | `Helium` | `crates/vox-populi/src/mens/hardware/**`, `crates/vox-populi/src/lib.rs`, `crates/vox-populi/src/transport/handlers/{nodes,dispatch}.rs` | Live CPU/RAM/GPU/VRAM/unified-memory heartbeats, non-blocking loopback residency probes (`VoxLocal :11435`, `Ollama :11434`, `oMLX :8000`, `LM Studio :1234`), capacity-aware `select_best_node` + stale-heartbeat decay. |
| **Slice 3 Track C (Phase 699)** | `Neon` | `crates/vox-orchestrator/src/a2a/**`, `crates/vox-orchestrator/src/orchestrator/{observer_loop,scaling,agent/lifecycle_ops,core/mod}.rs`, `crates/vox-orchestrator-d/src/daemon_steps/run.rs` | Adaptive per-task timeouts, `CancellationToken` graceful shutdown, `MissedTickBehavior::Skip`/`Delay`, idle-capacity backpressure, `lease_gate` wiring, and `fencing_epoch` result-commit rejection (even when `delegate` is `None`). |
| **Slice 3 Track D (Phase 699)** | `Helium` | `crates/vox-orchestrator/src/models/select.rs`, `crates/vox-actor-runtime/src/llm/{cascade,chat}.rs`, `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs` | Unified Clutch hybrid policy table (`local-only`, `local-first/cloud-burst`, `balanced`, `cloud-priority`), busy-LAN queue/wait threshold hold, `CloudFallbackPolicy` live wiring, dedicated `402` quota classification, `FallbackHop` provenance. |
| **Slice 4 (Phase 700 — Gate)** | `Carbon` | Multi-process chaos integration tests, `crates/vox-ml-cli/src/commands/mesh_cli.rs` (+ `contracts/operations/catalog.v1.yaml`), `docs/src/**` | 5 live-socket chaos scenarios + inline telemetry report, Clavis-redacted `vox mesh verify-live` (`<= 64` tokens), doc SSOT sync, `vox-arch-check` + `vox ci secret-env-guard`. |

## Live 2-Machine Mac ↔ Windows Doubt-Driven Verification (2026-12-27)

### Hardware Telemetry & Mutual-Trust Pairing Proof

| Node | Host Triple | GPU / VRAM | CPU / Free RAM | Loaded Local LLMs | Cloud Key (Redacted) | Reachable Peers |
|---|---|---|---|---|---|---|
| **Mac (`f62d35ba...`, `mac-gpu`)** | `aarch64-apple-darwin` | `Apple Silicon GPU` (`110101` MB total / `53817` MB free) | `65.03%` / `101976817664` B (`~95.0 GiB`) | `gemma4:31b-it-q8_0`, `qwen3-vl:8b`, `qwen3.8:27b`, `qwen4:35b-a3b-q4_K_M` | `openrouter_key_configured: true` | **`1`** (`ab5b4ea7c490ab4d77420a70321ab0c066558833790396041de185b7d6453f6b`) |
| **Windows (`ab5b4ea7...`, `win-cpu`)** | `x86_64-pc-windows-msvc` | `Intel(R) UHD Graphics 630` (`0` MB dedicated / `3462` MB shared) | `4.39%` / `7267016704` B (`~6.77 GiB`) | `[]` | `openrouter_key_configured: true` | **`1`** (`f62d35ba3fa6245b39df9e5d44ab2d40be1c55420ff94b33c2eab0fbd69b8702`) |

Both nodes mutually trusted each other (`sandboxed`) via `vox-ml-cli mesh join <ticket> --yes --label <name>`, verified symmetric bidirectional reachability over real `iroh` QUIC (`Windows → Mac`: `reachable_peers_count: 1` for `f62d35ba...`; `Mac → Windows`: `reachable_peers_count: 1` for `ab5b4ea7...`), and verified **live dead-peer drop detection**: immediately after stopping the Mac listener (`task-705`), Windows `verify-live` dropped from `1` → `0` (`reachable_peers: []`, zero stale cached peer reporting).

### Doubt-Driven Findings Caught Live

1. **Ephemeral UDP port drift on `mesh join` restart (Live Bug / Fragility):** Each `vox-ml-cli mesh join` invocation binds a fresh ephemeral UDP port and `swarm_discovery::sender` logs `no addresses for peer, not announcing`. When Windows probed the Mac listener (`task-705`) using the older ticket's stored port, `verify-live` returned `reachable_peers_count: 0`; immediately after re-running `vox-ml-cli mesh join <active-mac-ticket> --yes --label mac-gpu`, `verify-live` returned `reachable_peers_count: 1`.
2. **No standalone `vox mesh exec` CLI verb + missing `vox` on Windows `PATH`:** Windows `mesh join` warned `vox_bin=vox error=program not found` at `InterpExecutor` construction (`vox-cli` is not installed on Windows `PATH`). Furthermore, `crates/vox-ml-cli/src/commands/mesh_cli.rs` exposes only `join`, `id`, `list`, `untrust`, `rotate`, and `verify-live` — live cross-machine `.vox` execution dispatch is currently library/orchestrator-level via `vox-mesh-transport`, not a direct CLI verb.
3. **Binary version drift caught during pairing:** `./target/release/vox-ml-cli` (`1f274a4d4`) lacked `--features populi` (`unrecognized subcommand 'mesh'`), requiring `/Users/brbrainerd/.cargo/bin/vox-ml-cli` (`65f2dbdb1`).

### Automated Transport Verification (`cargo test --broker-run-timeout 900 -p vox-mesh-transport`)

Executed on 2026-12-27 (`exit 0`, duration `6m14s`, **`92 passed; 0 failed; 11 ignored`**):

- **Unit (`lib`):** `59 passed; 0 failed` (including `mailbox::tests::independent_processes_cannot_overbook_inbox_capacity`).
- **`tests/interp_executor.rs`:** `3 passed; 0 failed; 11 ignored` (the 11 slow binary-spawning tests are ignored by default).
- **`tests/mailbox.rs`:** `7 passed; 0 failed` (untrusted sender rejection, redelivery dedup after lost ack, mid-connection trust revocation, offline peer queueing/delivery).
- **`tests/security.rs`:** `23 passed; 0 failed` (untrusted peer executor/queue isolation, dropped peer eviction, untrust/external store removal closing live connections, payload size-cap refusal before transfer).

### Live Cross-OS Remote `.vox` Execution Proof (`mesh exec`, 2026-12-27)

Added `DEFAULT_LISTENER_PORT = 41920` / `bind_on_port` (`vox-mesh-transport`, `--port` / `VOX_MESH_PORT` on `mesh join`) and the direct `vox-ml-cli mesh exec <peer> <script.vox>` verb (`vox-mesh-transport`: `bind_on_port_reuses_fixed_udp_port_across_restarts` **`1 passed; 0 failed`**; `vox-ml-cli --features populi --lib mesh_cli`: **`8 passed; 0 failed`**).

Executed `mesh_ping.vox` (`fn main() { print("mesh-exec-ok") }`) from Mac (`aarch64-apple-darwin`) to Windows (`win-cpu`, `ab5b4ea7...`) over real `iroh` QUIC (`vox/job/1`):

1. **Before `vox.exe` was installed on Windows (fail-closed DDD proof, `exit 1`):**
   ```json
   {"peer":"ab5b4ea7c490ab4d77420a70321ab0c066558833790396041de185b7d6453f6b","ok":false,"output":"spawn vox: program not found"}
   ```
2. **After `vox.exe` (`vox 0.7.0+build.7340 (e961c9902)`) was installed on Windows (`exit 0`):**
   ```json
   {"peer":"ab5b4ea7c490ab4d77420a70321ab0c066558833790396041de185b7d6453f6b","ok":true,"output":"mesh-exec-ok\n"}
   ```
