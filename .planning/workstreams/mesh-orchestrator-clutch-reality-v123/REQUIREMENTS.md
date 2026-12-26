# Requirements: Vox Mesh & Orchestrator Reality Audit, Clutch Hybrid Routing & True Multi-Node TDD/DDD Integration

**Defined:** 2026-12-24
**Milestone:** `v12.3`
**Workstream:** `mesh-orchestrator-clutch-reality-v123`
**Core Value:** Move every distributed mesh, telemetry, orchestrator timeout/cron, idempotency/lease-fencing, and Clutch hybrid local-LAN/Tailscale ↔ Cloud/OpenRouter capability from unverified claims or stubs to `VERIFIED_LIVE` over real OS processes and real network sockets, while preserving `vox-crypto`, Clavis (`vox_secrets::resolve_secret`), `vox_actor_runtime::llm`, and `vox-arch-check` invariants.

## Codebase Pre-Audit Context (`GAP-01..08`)

Initial code inspection identified 8 concrete distributed-systems gaps to verify exhaustively in Phase 696 and close across Phases 697–700:

- **`GAP-01` — Split-brain mesh transports & fake QUIC loopback:** `vox-mesh-transport` (`iroh` QUIC `MeshEndpoint` — minimal callers in orchestrator/CLI), `vox-populi::transport` (Axum HTTP control/worker plane), and `vox-plugin-populi-mesh::transport` (~4,990 LoC duplicated fork behind FFI) coexist. `crates/vox-actor-runtime/src/llm/mesh_quic.rs` falls back to `run_default_mesh_loopback()`, returning fabricated string `"[mesh/{model}] {prompt}"` with dummy `prompt_tokens: 12, completion_tokens: 8` when no handler is registered.
- **`GAP-02` — Missing live CPU/RAM & model residency probes on `NodeRecord`:** `crates/vox-populi/src/lib.rs` (`node_record_for_current_process`) leaves `cpu_usage_pct: None`, `memory_free_bytes: None`, and `loaded_llm_models: None`. `select_best_node` in `crates/vox-plugin-populi-mesh/src/transport/handlers/dispatch.rs` sorts by `cpu_usage_pct.unwrap_or(100.0)` and includes a test pinning `select_best_node_ignores_accelerator_free_mb`.
- **`GAP-03` — Zero monotonic fencing tokens on lease renew & result commit:** `crates/vox-plugin-populi-mesh/src/transport/handlers/leases.rs` (`RemoteExecLeaseRow`) uses string `lease_id` + wall-clock `expires_unix_ms`, and `crates/vox-orchestrator/src/a2a/remote_worker.rs` (`RemoteTaskResult`) carries only `(idempotency_key, task_id, success, result, error)`. No monotonic `fencing_epoch: u64` / generation check rejects late zombie completions after expiry/takeover.
- **`GAP-04` — Experimental-off defaults & silent echo stub:** `populi_remote_execute_experimental` defaults to `false` (skipping remote dispatch and remote cancellation), and `echo_result()` in `crates/vox-orchestrator/src/a2a/remote_worker.rs` returns `success: true` with `"remote worker accepted payload (N bytes)"` under `no-exec` policy without executing work.
- **`GAP-05` — Unbounded/uncancelled background tickers & observer spam:** `crates/vox-orchestrator/src/orchestrator/observer_loop.rs` uses `tokio::time::interval` (default `MissedTickBehavior::Burst`), lacks `CancellationToken` shutdown, and emits `SocratesResearchRequest` onto `message_bus` every tick while `queue_depth == 0` or `> 10` without overlap locks or deduplication. Several pollers in `crates/vox-orchestrator-d/src/daemon_steps/run.rs` pass `Arc::new(Mutex::new(None))` and drop handles.
- **`GAP-06` — Split Clutch policy enums & mid-stream drop halt:** Routing spans `ClutchProfile` (`Free | Efficiency | Balanced | Genius` in `crates/vox-orchestrator-types/src/clutch.rs`), `InferencePrivacyMode` (`LocalOnly | MeshOnly | Any`), and `CloudFallbackPolicy` (`Never | FreeCloudFirst | AskBeforeCloud | Auto`). `execute_pre_first_token_cascade` in `crates/vox-actor-runtime/src/llm/cascade.rs` halts failover once `ttft_ms.is_some()` and does not distinguish reachable-but-busy LAN peers from dead ones against Clutch queue/wait thresholds.
- **`GAP-07` — CLI entrypoint naming drift:** `Cli::Populi` exists in `vox-cli` while capability index entries reference `vox mesh ...`; `vox mesh verify-live` (with `vox populi verify-live` alias) requires `contracts/operations/catalog.v1.yaml` parity.
- **`GAP-08` — No heterogeneous batch sharding coordinator:** `dispatch_script` in `crates/vox-plugin-populi-mesh/src/transport/handlers/dispatch.rs` dispatches one `DispatchRequest` to one `select_best_node` target via `tokio::spawn` without semaphore backpressure, sharding across `>= 2` workers, or re-queueing orphaned work on worker drop.

## Active Requirements (`31` Total)

### Category 1: Forensic Reality Audit & Architecture Governance (`AUDIT` — Slice 0 / `Carbon`)

- [x] **AUDIT-01**: Operator gets an evidence-backed Reality-vs.-Fantasy forensic audit classifying every mesh, transport, telemetry, orchestrator timeout/cron, idempotency/lease, and Clutch subsystem as `VERIFIED_LIVE`, `WIRED_BUT_FRAGILE`, `PAPER_CODE_STUB`, or `DESIGN_DOC_FANTASY` with exact file/line call-graph citations in both `.planning/mesh-audit/MESH_REALITY_VS_FANTASY.md` and `docs/src/architecture/mesh-orchestrator-reality-audit-2026.md`.
- [x] **AUDIT-02**: Forensic audit reconciles all non-archive mesh/populi/orchestrator/routing design docs under `docs/src/` against live code, flagging every contradiction (including `vox-populi` vs `vox-plugin-populi-mesh` duplication and `iroh` QUIC vs Axum HTTP split-brain) without reading `archive/`.
- [x] **AUDIT-03**: `Carbon` publishes a conflict-free crate/module ownership matrix and shared wire-contract spec so `Neon` and `Helium` tracks execute in parallel using package-scoped `cargo check/nextest/clippy -p <crate>` with zero `layers.toml` or `crate-edges` violations.

### Category 2: Wire Contracts, Lease Fencing, Idempotency & Real-Socket Cluster Harness (`WIRE` — Slice 1 / `Carbon`)

- [ ] **WIRE-01**: Shared wire types (`vox-mesh-types`, `vox-populi-types`, `vox-orchestrator-types`) carry monotonic `fencing_epoch: u64` lease generation tokens, `vox-crypto` BLAKE3 content-addressed `idempotency_key`s, task resource profiles (`CpuBound`, `GpuInference`, `GpuHeavy`, `min_vram_mb`, `required_model`), and explicit execution outcomes (eliminating silent `no-exec` `success: true` fake completions and `run_default_mesh_loopback` fake LLM responses).
- [ ] **WIRE-02**: Lease grant, renewal, expiry sweep, and result commit enforce monotonic `fencing_epoch` comparison so stale/late workers cannot renew an expired lease, commit a result, or trigger downstream side effects after lease takeover.
- [ ] **WIRE-03**: Content-addressed idempotency ledger (`idempotency_key` + `fencing_epoch`) deduplicates in-flight and completed jobs atomically across concurrent submitters, cron retries, and failover re-dispatches, returning cached terminal results instead of re-executing or double-billing.
- [ ] **WIRE-04**: Tier-1 multi-process integration test harness spawns `>= 3` real OS worker/control processes bound to ephemeral loopback TCP/QUIC sockets with distinct probed/advertised CPU & GPU profiles, paired with a local OpenRouter-compatible HTTP test server supporting programmable `429`/`503` faults, `Retry-After` headers, token latency, mid-stream socket drops, and cost accounting (zero transport mocks).

### Category 3: Unified Multi-Node Transport & Work-Division Coordinator (`MESH` — Slice 2 Track A)

- [ ] **MESH-01**: Single canonical mesh transport path connects distinct OS processes across loopback, LAN, and Tailscale sockets (eliminating split-brain between `vox-populi`, `vox-plugin-populi-mesh`, and `vox_actor_runtime::llm::mesh_quic` by wiring real socket dispatch and removing silent fake-echo fallbacks).
- [ ] **MESH-02**: Multi-part batch coordinator partitions and streams heterogeneous workloads concurrently across `>= 2` connected worker nodes, streaming incremental progress/deltas and assembling deterministic final results.
- [ ] **MESH-03**: Active bidirectional cancellation and peer-drop detection propagate local task cancellation to remote workers immediately and detect `SIGKILL` / TCP reset / missed heartbeat within configured bounds without leaking orphaned tasks.
- [ ] **MESH-04**: Peer authentication and payload integrity enforce Ed25519/token verification and `vox-crypto` BLAKE3 digest validation on every cross-node task and result frame.

### Category 4: Live Host CPU/GPU/Unified-Memory Telemetry & Capacity-Aware Balancer (`TELEM` — Slice 2 Track B)

- [ ] **TELEM-01**: Node registration and periodic heartbeats populate *live* host CPU core count, real-time CPU load (`cpu_usage_pct`), available system RAM (`memory_free_bytes`), and GPU/accelerator free memory (`accelerator_free_mb`) across macOS (Metal `recommendedMaxWorkingSetSize` + Mach/`vm_stat` unified-memory pressure), Linux (DRM/sysfs/NVML), and Windows (DXGI/NVML).
- [ ] **TELEM-02**: Local inference residency probe detects active loaded models and endpoints across local runtimes (`VoxLocal` `:11435`, `Ollama` `:11434`, `oMLX` `:8000`, `LM Studio` `:1234`) with bounded non-blocking timeouts (`.no_proxy()` on loopback) and advertises `loaded_llm_models` + queue depth in node heartbeats.
- [ ] **TELEM-03**: Capacity-aware scheduler & work-stealing balancer places CPU-bound vs. GPU/VRAM-heavy tasks using live `cpu_usage_pct`, `memory_free_bytes`, `accelerator_free_mb`, active in-flight slot reservations, and warm model residency (`loaded_llm_models`) rather than static defaults or `unwrap_or(100.0)` blind spots.
- [ ] **TELEM-04**: Stale telemetry decay evicts or downgrades peers whose heartbeats exceed TTL bounds so work is never routed to dark or wedged machines.

### Category 5: Orchestrator Adaptive Timeouts, Overlap-Safe Crons & Zombie Fencing (`ORCH` — Slice 3 Track C)

- [ ] **ORCH-01**: Orchestrator enforces adaptive per-task and per-hop timeouts (scaled by workload class: fast probe, unary/streaming inference TTFT + inter-token stall, and long batch execution) that trigger deterministic lease revocation and re-queueing upon expiry.
- [ ] **ORCH-02**: All background monitoring loops, federation/A2A pollers, and scheduled crons (`observer_loop`, daemon pollers, autonomic workers) run on Tokio with `MissedTickBehavior::Skip` (or `Delay`), structured `CancellationToken` shutdown, and per-job single-flight overlap locks so saturated clusters never spawn overlapping duplicate ticks or runaway message-bus spam.
- [ ] **ORCH-03**: Backpressure-aware idle capacity utilization pauses opportunistic/cron background jobs when local/mesh queues are saturated and automatically resumes dispatching onto newly freed local GPU/CPU capacity when load drops.
- [ ] **ORCH-04**: Late-arriving completions from timed-out or dead-evicted workers are rejected at the lease-fencing gate (`fencing_epoch` mismatch) with structured audit telemetry, guaranteeing downstream side effects and cloud API spends execute at most once.

### Category 6: Clutch Hybrid Routing Policy & Seamless LAN ↔ OpenRouter/Cloud Failover (`CLUTCH` — Slice 3 Track D)

- [ ] **CLUTCH-01**: Unified Clutch hybrid routing contract reconciles operational Clutch modes (`local-only`, `local-first` / `cloud-burst`, `balanced`, `cloud-priority`) with Vox `ClutchProfile` (`free`, `efficiency`, `balanced`, `genius`), `InferencePrivacyMode`, and `CloudFallbackPolicy` in one deterministic policy table with zero silent paid cloud leaks.
- [ ] **CLUTCH-02**: Under `local-first` / `cloud-burst` (and `efficiency`), when a LAN GPU peer is *reachable and healthy* but temporarily busy within configured queue-depth / wait-timeout ceilings, the router queues/waits for local capacity rather than prematurely spilling to paid cloud APIs—and bursts to OpenRouter/Cloud only when queue/wait thresholds or VRAM ceilings are exceeded.
- [ ] **CLUTCH-03**: All external cloud/OpenRouter inference routes exclusively through `vox_actor_runtime::llm` resolving credentials via Clavis (`vox_secrets::resolve_secret`, zero raw `std::env::var` leaks, passing `vox ci secret-env-guard`), handling missing keys, `401`/`402` quota exhaustion, `429` rate limits, and `503` upstream faults by dynamically re-routing across surviving local/LAN nodes or alternate eligible providers without crashing or blind retry storms.
- [ ] **CLUTCH-04**: Mid-flight worker/socket drop recovery re-dispatches idempotent tasks cleanly when a LAN peer dies mid-execution (or before/during streaming according to idempotent replay safety), recording exact `FallbackHop` provenance (`from_tier`, `to_tier`, `reason`, `elapsed_ms`, `cost_usd`).

### Category 7: Chaos Acceptance Gate, Guarded Live Probe & Doc Sync (`CHAOS` & `LIVE` — Slice 4 / `Carbon`)

- [ ] **CHAOS-01**: Automated multi-process chaos test proves **Scenario 1 (True Multi-Node Sharding)**: heterogeneous CPU + GPU task batch shards concurrently across `>= 2` networked worker processes according to live resource telemetry.
- [ ] **CHAOS-02**: Automated multi-process chaos test proves **Scenario 2 (Mid-Flight Node Kill & Timeout Recovery)**: `SIGKILL` / socket kill of an active worker mid-task triggers heartbeat/timeout detection within configured bounds and re-queues the orphaned lease onto a surviving LAN peer or OpenRouter test server with zero lost tasks.
- [ ] **CHAOS-03**: Automated multi-process chaos test proves **Scenario 3 (Zero Duplicate Work / Zombie Fencing)**: delaying Node A past lease expiry while Node B (or cloud fallback) completes the job proves Node A's late write is fenced (`fencing_epoch` rejected) and side effects / simulated API spend execute exactly once.
- [ ] **CHAOS-04**: Automated multi-process chaos test proves **Scenario 4 (Cron & Monitoring Backpressure)**: rapid cron/monitoring ticks under saturated cluster load produce zero overlapping duplicate jobs, clean `CancellationToken` shutdown, and automatic pickup when local GPU capacity frees.
- [ ] **CHAOS-05**: Automated multi-process chaos test proves **Scenario 5 (Clutch Matrix Live Switching)**: live-toggling Clutch across `local-only`, `local-first`/`cloud-burst`, `balanced`, and `cloud-priority` under missing/rate-limited `OPENROUTER_API_KEY` and offline/recovering LAN GPU peers routes deterministically with zero crashes or wasted retries.
- [ ] **CHAOS-06**: `Carbon` produces **Scenario 6 (Live Evidence Report Inline)**: before/after Reality-vs.-Fantasy table, exact reproducible `cargo nextest` / `cargo test` commands and raw multi-node transcripts, latency/resource-balancing telemetry snapshots, and physical multi-machine LAN/Tailscale runbook instructions.
- [ ] **LIVE-01**: Repeatable CLI smoke command `vox mesh verify-live` (with `vox populi verify-live` alias + `contracts/operations/catalog.v1.yaml` sync) probes real host CPU/GPU/VRAM/unified-memory telemetry, discovers/pings any reachable LAN/Tailscale peers, and—when Clavis resolves `OPENROUTER_API_KEY` / cloud keys (including opt-in `.env` via Clavis env backend, strictly redacted in all stdout/JSON/logs and `.gitignore`-verified)—executes a bounded minimal-token (`<= 64` tokens) live hybrid dispatch across Clutch modes.
- [ ] **LIVE-02**: All updated/created architecture docs under `docs/src/` (including `mesh-orchestrator-reality-audit-2026.md`, `mesh-and-language-distribution-ssot-2026.md`, `local-mesh-cloud-lifecycle-and-routing-research-2026.md`, and `populi.md`) carry valid YAML frontmatter, `<!-- kb:summary -->`, and `vox-diagram` fences passing `vox --json diagram check` and `vox-doc-pipeline --lint-only`.

## Future Requirements (Deferred)

- **MESH-WAN-01**: Public untrusted WAN multi-tenant mesh marketplace, staking/kudos settlement, and TEE hardware attestation verification (deferred until single-owner LAN/Tailscale mesh is `VERIFIED_LIVE`).
- **MESH-GPU-02**: Distributed multi-node tensor/pipeline-parallel QLoRA training across heterogeneous LAN GPUs (covered separately from task/inference sharding).

## Out of Scope

| Feature | Reason |
|---------|--------|
| Reading or copying from `archive/` or `docs/src/archive/` | Prohibited by repo `AGENTS.md` archival LLM guard |
| Direct imports of `blake3`, `sha2`, `ed25519-dalek`, etc. | All hashing/signing must route through `vox-crypto` |
| Raw `std::env::var` secret reads for cloud API keys | Must use Clavis (`vox_secrets::resolve_secret`) and pass `vox ci secret-env-guard` |
| Hardcoded vendor HTTP URLs / provider SDKs outside `vox_actor_runtime::llm` | Enforced by `vox-code-audit` `llm_provider_call` |
| New workspace crate edges, `layers.toml` edits, or baseline relaxations | User-authorized only; design fixes within existing dependency layers |
| Full-workspace local builds/tests (`--workspace`, `FULL=1`) | Hosted CI owns workspace gates; local inner loops stay package-scoped (`-p <crate>`) |
| Unbounded cloud token spend during automated tests | Tier-1 uses local fault-injecting HTTP server; Tier-2 `verify-live` caps at `<= 64` tokens |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| AUDIT-01 | Phase 696 | Complete |
| AUDIT-02 | Phase 696 | Complete |
| AUDIT-03 | Phase 696 | Complete |
| WIRE-01 | Phase 697 | Pending |
| WIRE-02 | Phase 697 | Pending |
| WIRE-03 | Phase 697 | Pending |
| WIRE-04 | Phase 697 | Pending |
| MESH-01 | Phase 698 | Pending |
| MESH-02 | Phase 698 | Pending |
| MESH-03 | Phase 698 | Pending |
| MESH-04 | Phase 698 | Pending |
| TELEM-01 | Phase 698 | Pending |
| TELEM-02 | Phase 698 | Pending |
| TELEM-03 | Phase 698 | Pending |
| TELEM-04 | Phase 698 | Pending |
| ORCH-01 | Phase 699 | Pending |
| ORCH-02 | Phase 699 | Pending |
| ORCH-03 | Phase 699 | Pending |
| ORCH-04 | Phase 699 | Pending |
| CLUTCH-01 | Phase 699 | Pending |
| CLUTCH-02 | Phase 699 | Pending |
| CLUTCH-03 | Phase 699 | Pending |
| CLUTCH-04 | Phase 699 | Pending |
| CHAOS-01 | Phase 700 | Pending |
| CHAOS-02 | Phase 700 | Pending |
| CHAOS-03 | Phase 700 | Pending |
| CHAOS-04 | Phase 700 | Pending |
| CHAOS-05 | Phase 700 | Pending |
| CHAOS-06 | Phase 700 | Pending |
| LIVE-01 | Phase 700 | Pending |
| LIVE-02 | Phase 700 | Pending |

**Coverage:**
- Active requirements: 31 total
- Mapped to phases: 31
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-24*
*Last updated: 2026-12-24 after milestone initialization*
