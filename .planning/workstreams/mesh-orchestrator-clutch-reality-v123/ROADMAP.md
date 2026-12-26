# Roadmap: Vox Mesh & Orchestrator Reality Audit, Clutch Hybrid Routing & True Multi-Node TDD/DDD Integration

**Workstream:** `mesh-orchestrator-clutch-reality-v123`

## Overview

Conduct an uncompromising Reality-vs.-Fantasy forensic audit of Vox's distributed mesh (`vox-populi`, `vox-mesh-transport`, `vox-mesh-types`, `vox-plugin-populi-mesh`), Orchestrator (`vox-orchestrator*`), Clutch hybrid routing, cron/monitoring loops, and non-archive design docs—then close every architectural and wiring gap via strict TDD + Doubt-Driven Development (DDD) until multi-node work division, live CPU/GPU/VRAM balancing, zombie-fenced idempotent deduplication, and seamless local-LAN/Tailscale ↔ Cloud/OpenRouter failover work end-to-end over real OS processes and real network sockets.

## Milestones

- 🚧 **v12.3 Vox Mesh & Orchestrator Reality Audit, Clutch Hybrid Routing & True Multi-Node TDD/DDD Integration** — Phases `696–700`

## Phases

**Phase Numbering:** Continuing cleanly after the previous milestone's Phase `695` (`Phases 696–700`).

- [x] **Phase 696: Reality-vs.-Fantasy Forensic Audit, Design-Doc Reconciliation & Conflict-Free Parallel Crate Plan** — `Slice 0` (`Carbon`): `AUDIT-01..03`
- [x] **Phase 697: Shared Wire Contracts, Monotonic Lease Fencing, Idempotency Ledger & Real-Socket Cluster Harness** — `Slice 1` (`Carbon` Foundation): `WIRE-01..04`
- [x] **Phase 698: Real Networked Node Discovery/Transport & Live CPU/GPU/VRAM Capacity-Aware Work Division** — `Slice 2` (`Neon` & `Helium` Parallel Tracks A & B): `MESH-01..04`, `TELEM-01..04`
- [x] **Phase 699: Orchestrator Adaptive Timeouts, Overlap-Safe Crons/Monitoring & Clutch Local/OpenRouter Seamless Failover** — `Slice 3` (`Neon` & `Helium` Parallel Tracks C & D): `ORCH-01..04`, `CLUTCH-01..04`
- [x] **Phase 700: Multi-Node Chaos Integration Suite, Guarded Live Hardware/Cloud Smoke Probe & Design-Doc SSOT Closure** — `Slice 4` (`Carbon` Gate): `CHAOS-01..06`, `LIVE-01..02`

## Phase Details

### Phase 696: Reality-vs.-Fantasy Forensic Audit, Design-Doc Reconciliation & Conflict-Free Parallel Crate Plan

**Goal:** Deliver an evidence-backed Reality-vs.-Fantasy audit of actual Rust call graphs and non-archive design docs, and lock disjoint crate/module ownership boundaries and wire specs before parallel implementation begins.
**Depends on:** Nothing
**Model Routing:** `Carbon` (Forensic Audit, Architecture & Wire-Contract Governance)
**Requirements:** `AUDIT-01`, `AUDIT-02`, `AUDIT-03`
**Success Criteria:**
1. `.planning/mesh-audit/MESH_REALITY_VS_FANTASY.md` and `docs/src/architecture/mesh-orchestrator-reality-audit-2026.md` classify every mesh, transport, telemetry, orchestrator timeout/cron, idempotency/lease, and Clutch subsystem as `VERIFIED_LIVE`, `WIRED_BUT_FRAGILE`, `PAPER_CODE_STUB`, or `DESIGN_DOC_FANTASY` with verified Rust call-graph file/line citations (`GAP-01..08` + full crate sweep).
2. Every non-archive mesh/populi/orchestrator/routing design document under `docs/src/` is diffed against live Rust code with explicit keep/update/deprecate verdicts (zero reads from `archive/` or `docs/src/archive/`).
3. Disjoint crate/module ownership boundaries and shared wire-contract signatures are locked for parallel `Neon` and `Helium` execution (`Track A`, `Track B`, `Track C`, `Track D`) with `cargo run -p vox-arch-check` verified clean (`0` errors, zero new `layers.toml` / `crate-edges` exceptions).
4. `docs/src/architecture/mesh-orchestrator-reality-audit-2026.md` carries valid YAML frontmatter, `<!-- kb:summary -->`, and `vox-diagram` fences passing `vox --json diagram check` and `vox-doc-pipeline --lint-only`.

### Phase 697: Shared Wire Contracts, Monotonic Lease Fencing, Idempotency Ledger & Real-Socket Cluster Harness

**Goal:** Land all prerequisite shared wire/protocol types, monotonic lease fencing, atomic idempotency deduplication, and the Tier-1 zero-mock multi-process real-socket test cluster + OpenRouter fault server before fanning out parallel tracks.
**Depends on:** Phase 696
**Model Routing:** `Carbon` (Prerequisite shared-types & zero-mock harness slice before parallel fan-out)
**Requirements:** `WIRE-01`, `WIRE-02`, `WIRE-03`, `WIRE-04`
**Success Criteria:**
1. `vox-mesh-types`, `vox-populi-types`, and `vox-orchestrator-types` compile cleanly with monotonic `fencing_epoch: u64` lease tokens, `vox-crypto` BLAKE3 content-addressed `idempotency_key`s, typed task resource profiles (`CpuBound`, `GpuInference`, `GpuHeavy`), and explicit execution failure states (removing fake `no-exec` `success: true` echoes and `run_default_mesh_loopback` fabricated LLM output).
2. TDD + DDD unit and socket tests prove stale `fencing_epoch` workers are deterministically rejected on lease renew and result commit (`409 Conflict` / fenced error) after lease expiry and takeover.
3. Content-addressed idempotency store deduplicates concurrent, retried, and failed-over submissions atomically, returning cached results without re-running tasks.
4. Tier-1 multi-process test cluster spawns `>= 3` real OS node processes bound to ephemeral loopback TCP/QUIC ports alongside a programmable local OpenRouter-compatible HTTP fault server (`429`, `503`, `Retry-After`, latency, mid-stream drop, token/cost headers) with zero transport mocks.

### Phase 698: Real Networked Node Discovery/Transport & Live CPU/GPU/VRAM Capacity-Aware Work Division

**Goal:** Unify cross-process transport with real authenticated socket streaming and heterogeneous batch sharding (`Track A`), paired with live host CPU/RAM/GPU/VRAM/unified-memory and local-model residency telemetry driving capacity-aware scheduling (`Track B`).
**Depends on:** Phase 697
**Model Routing:** `Neon` & `Helium` in parallel across disjoint crate boundaries (`Track A`: `vox-mesh-transport` / `vox-populi` transport & sharding; `Track B`: `vox-populi::mens::hardware` / residency probes & capacity balancer), package-scoped `cargo check/nextest/clippy -p <crate>` only.
**Requirements:** `MESH-01`, `MESH-02`, `MESH-03`, `MESH-04`, `TELEM-01`, `TELEM-02`, `TELEM-03`, `TELEM-04`
**Success Criteria:**
1. Split-brain between `vox-populi::transport`, `vox-plugin-populi-mesh`, and `vox_actor_runtime::llm::mesh_quic` is eliminated so distinct OS processes discover/connect, authenticate (`Ed25519`/token + `vox-crypto` BLAKE3 payload integrity), stream deltas, and return real execution/inference outputs over real sockets.
2. Multi-part batch coordinator divides heterogeneous workloads concurrently across `>= 2` live worker processes and propagates immediate bidirectional cancellation and dead-peer socket detection.
3. `node_record_for_current_process` and periodic node heartbeats populate real host CPU cores, live `cpu_usage_pct`, `memory_free_bytes`, and `accelerator_free_mb` (Metal unified-memory working-set/pressure on macOS, DRM/NVML on Linux, DXGI/NVML on Windows) instead of `None`.
4. Non-blocking loopback residency probes (`.no_proxy()`) detect loaded models and queue depth across `VoxLocal` (`:11435`), `Ollama` (`:11434`), `oMLX` (`:8000`), and `LM Studio` (`:1234`) into `loaded_llm_models`.
5. Capacity-aware scheduler and work-stealing balancer route CPU-bound vs. GPU/VRAM-heavy tasks to matching healthy nodes with sufficient free VRAM/RAM and warm model residency while evicting stale-heartbeat peers.

### Phase 699: Orchestrator Adaptive Timeouts, Overlap-Safe Crons/Monitoring & Clutch Local/OpenRouter Seamless Failover

**Goal:** Harden orchestrator timeouts, dead-node lease eviction, backpressure-safe crons, and zombie-write fencing (`Track C`), paired with unified Clutch hybrid routing and Clavis-backed seamless LAN ↔ OpenRouter/Cloud failover (`Track D`).
**Depends on:** Phase 697, Phase 698
**Model Routing:** `Neon` & `Helium` in parallel across disjoint module boundaries (`Track C`: `vox-orchestrator` / `vox-orchestrator-d` timeouts, lease eviction, backpressure crons & zombie fencing; `Track D`: `vox-orchestrator` / `vox-actor-runtime::llm` Clutch policy engine & Clavis-backed local/OpenRouter failover), package-scoped `cargo check/nextest/clippy -p <crate>` only.
**Requirements:** `ORCH-01`, `ORCH-02`, `ORCH-03`, `ORCH-04`, `CLUTCH-01`, `CLUTCH-02`, `CLUTCH-03`, `CLUTCH-04`
**Success Criteria:**
1. Adaptive per-task/per-hop timeouts detect hung or killed workers (`SIGKILL`), revoke expired leases, increment `fencing_epoch`, re-queue orphaned work, and fence any late zombie writes so side effects/API spends occur once.
2. All orchestrator/daemon monitoring loops and crons (`observer_loop`, federation/A2A pollers, autonomic workers) enforce `MissedTickBehavior::Skip`/`Delay`, `CancellationToken` clean shutdown, single-flight overlap locks, and backpressure-aware idle GPU/CPU pickup with zero duplicate jobs or message-bus spam.
3. Unified Clutch policy engine maps `local-only`, `local-first` (`cloud-burst`), `balanced`, and `cloud-priority` deterministically onto `ClutchProfile`, `InferencePrivacyMode`, and `CloudFallbackPolicy` with zero paid cloud leaks in `local-only`/`free`.
4. Under `local-first`/`cloud-burst`, reachable-but-busy LAN GPU nodes hold work within configured queue/wait thresholds before bursting to OpenRouter/Cloud, rather than treating transient local busyness as node failure.
5. All cloud/OpenRouter failover routes through `vox_actor_runtime::llm` + Clavis (`vox_secrets::resolve_secret`, passing `vox ci secret-env-guard`), gracefully handling missing keys, `401`/`402`/`429`/`503` responses, and mid-flight LAN worker drops with auditable `FallbackHop` receipts.

### Phase 700: Multi-Node Chaos Integration Suite, Guarded Live Hardware/Cloud Smoke Probe & Design-Doc SSOT Closure

**Goal:** Prove all 6 mandatory chaos/evidence acceptance scenarios live over real sockets, ship the Clavis-guarded `vox mesh verify-live` probe, and reconcile all architecture/reference docs to ground truth.
**Depends on:** Phase 698, Phase 699
**Model Routing:** `Carbon` (Final Chaos Verification Gate, Guarded Live Smoke Run & SSOT Closure)
**Requirements:** `CHAOS-01`, `CHAOS-02`, `CHAOS-03`, `CHAOS-04`, `CHAOS-05`, `CHAOS-06`, `LIVE-01`, `LIVE-02`
**Success Criteria:**
1. Automated multi-process chaos integration suite passes all 5 live-socket scenarios (`True Multi-Node Sharding`, `Mid-Flight SIGKILL & Timeout Recovery`, `Zero Duplicate Work / Zombie Fencing`, `Cron & Monitoring Backpressure`, `Clutch Matrix Live Switching`) over real OS processes and real TCP/QUIC/HTTP sockets with zero transport mocks.
2. `vox mesh verify-live` (and `vox populi verify-live` alias, synced in `contracts/operations/catalog.v1.yaml`) probes live host CPU/GPU telemetry, tests reachable LAN/Tailscale peers, and executes a Clavis-redacted (`<= 64`-token) live hybrid dispatch across Clutch modes when `OPENROUTER_API_KEY` / cloud keys are configured.
3. All affected `docs/src/` architecture/reference docs (`mesh-orchestrator-reality-audit-2026.md`, `mesh-and-language-distribution-ssot-2026.md`, `local-mesh-cloud-lifecycle-and-routing-research-2026.md`, `populi.md`) reflect verified ground truth and pass `vox --json diagram check`, `vox-doc-pipeline --lint-only`, `vox ci secret-env-guard`, and `cargo run -p vox-arch-check`.
4. Inline completion report delivers the before/after Reality-vs.-Fantasy audit matrix, exact `cargo nextest` / `cargo test` commands and passing multi-node execution transcripts, resource-balancing latency/telemetry snapshots, and physical LAN/Tailscale + OpenRouter verification instructions.

## Progress

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 696. Reality-vs.-Fantasy Forensic Audit & Crate Plan | 1/1 | Complete | 2026-12-24 |
| 697. Shared Wire Contracts, Fencing & Real-Socket Harness | 1/1 | Complete | 2026-12-25 |
| 698. Real Transport & Live CPU/GPU Capacity Balancer | 1/1 | Complete | 2026-12-25 |
| 699. Orchestrator Timeouts, Crons & Clutch Failover | 1/1 | Complete | 2026-12-25 |
| 700. Chaos Integration Suite, Live Probe & Doc Sync | 1/1 | Complete | 2026-12-25 |

**Coverage:** 31/31 requirements mapped (`100%`).

---
*Roadmap created: 2026-12-24*
