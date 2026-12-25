---
title: "Multi-Repo Project-Tab Harness, Jujutsu Workspace Engine & Pity-Timer Mesh Scheduler (2026)"
description: "Architecture SSOT defining One-Tab-Per-Project multi-repo capsules, colocated jj-lib 0.48 anonymous workspaces with Bookmark Firewalls, cross-tab intent/dedup coordination, and pity-timer mesh scheduling."
category: "Architecture SSOTs"
status: "current"
topic: "version-control"
domain: "platform"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: false
training_rationale: "Architecture specification drafted by an LLM for milestone v12.4 prior to implementation."
---

# Multi-Repo Project-Tab Harness, Jujutsu Workspace Engine & Pity-Timer Mesh Scheduler

<!-- kb:summary -->
This architecture specification defines Vox milestone v12.4: a One-Tab-Per-Project multi-repo agent harness backed by an upgraded in-process Jujutsu (`jj-lib 0.48`) workspace engine, a global cross-tab intent and work-deduplication bus, and a pity-timer mesh and cloud scheduler. Each top-level tab encapsulates one logical project spanning one or more repositories with scoped instructions, pinned knowledge shards, ephemeral port and target-slot isolation, and anonymous Change-ID workspaces protected by a strict Bookmark Firewall. Concurrent agents across UI, CLI, MCP, crons, and sub-agent trees share one fairness-bounded queue that prevents foreground starvation and local GPU VRAM model-swap thrashing.
<!-- /kb:summary -->

## System Architecture

```vox-diagram
graph {
    node Tabs: "Project Tabs UI (1 Tab = 1 Project = 1..N Repos)"
    node Sources: "External Sources (CLI / MCP / Crons / Sub-Agents)"
    node Capsule: "ProjectCapsuleV1 (Instructions + Pinned KB Shards)"
    node Coord: "Cross-Tab Intent Lease & BLAKE3 Single-Flight Dedup Bus"
    node EnvAlloc: "Ephemeral Env, Port & Build-Slot Allocator"
    node JjEngine: "vox-vcs (jj-lib 0.48 Actor Pool, Anonymous Change IDs)"
    node Firewall: "Bookmark Firewall & Cross-Repo Atomic Rollback"
    node Scheduler: "Pity-Timer + Model-Affinity Mesh/Cloud Scheduler"
    node Compute: "Local GPU / LAN Mesh Peers / Cloud Burst (Clutch)"
    Tabs -> Capsule
    Capsule -> Coord
    Sources -> Coord
    Coord -> EnvAlloc
    Coord -> JjEngine
    JjEngine -> Firewall
    Coord -> Scheduler
    Scheduler -> Compute
}
```

## 1. Crate-Layer Placement (`docs/src/architecture/layers.toml`)

All additions conform strictly to existing layer ordering with zero new inversions or unauthorized crate-edge exceptions:

| Layer | Crates | Owned Responsibilities |
|---|---|---|
| **L0** | `vox-orchestrator-types`, `vox-mesh-types` | Pure data contracts: `ProjectId`, `ProjectCapsuleSpec`, `ProjectRepoBinding`, `AgentSourceKind`, `IntentLeaseSpec`, `WorkDedupKey`, `PitySchedulePolicy`, `PityScoreBreakdown`, `JjChangeId`, `JjCommitId`, `JjOperationId`. |
| **L2** | `vox-repository`, `vox-orchestrator-queue` | Multi-repo project manifest persistence, `EphemeralEnvAllocator` (port ranges, DB path, `target/ws-slot-<k>`), `CrossTabIntentRegistry`, `SingleFlightDedupBus`, and pure `PityFairQueue` state machine. |
| **L3** | `vox-vcs`, `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-populi` | `jj-lib 0.48` engine (`jj_backend.rs` sole `jj_lib::` boundary), multi-workspace `JjActorPool`, `BookmarkFirewall`, non-interactive `split`/`squash`/`absorb`/`abandon`, `op restore` checkpoints, `ConflictResolutionTask` orchestration, pity-timer mesh/cloud dispatch, and MCP tools (`vox_project_*`, `vox_jj_*`, `vox_scheduler_*`). |
| **L5** | `vox-cli`, `vox-gui` | In-process `vox-vcs` integration (retiring raw `Command::new("jj")` subprocess calls; `commands/vcs.rs` remains unwired until CLI surface exposure is promoted) and the calm 4-zone Project Command Center GUI (`ProjectTabsBar`, `ProjectCommandCenterView`, `JjChangeGraphPanel`, `WorkspaceMatrixCard`, `PitySchedulerTelemetryStrip`). |

## 2. Core Data Contracts

### 2.1 Multi-Repo Project Capsule (`ProjectCapsuleV1`)

```rust
// vox:skip — illustrative L0 contract schema for milestone v12.4 Phase 703
pub struct ProjectCapsuleV1 {
    pub project_id: ProjectId,
    pub slug: String,
    pub display_name: String,
    pub priority_tier: ProjectPriorityTier, // ForegroundInteractive | ActiveBackground | ScheduledBatch
    pub repo_bindings: Vec<ProjectRepoBinding>,
    pub scoped_instructions: String,
    pub pinned_kb_shards: Vec<String>,
    pub bookmark_policy: BookmarkFirewallPolicy,
    pub created_at_ms: u64,
}

pub struct ProjectRepoBinding {
    pub repository_id: String,
    pub root_path: PathBuf,
    pub access_mode: RepoAccessMode, // ReadOnly | WorkspaceIsolated
    pub integration_bookmark: String, // e.g. "main" or "proj/<slug>/integration"
    pub verification_cmd: Option<String>,
}
```

### 2.2 Dual-Identity Jujutsu (`jj-lib 0.48`) Handles & Bookmark Firewall

`vox-vcs` replaces `DefaultHasher`-hashed `OperationId` values with strict three-part identity:

- **`JjChangeId(String)`:** Canonical `commit.change_id().reverse_hex()` — stable across rebases, amends, splits, and conflict resolution.
- **`JjCommitId(String)`:** Immutable `commit.id().hex()` content-addressed snapshot.
- **`JjOperationId(String)`:** Immutable `repo.op_id().hex()` transaction checkpoint used by `op log` and `op restore`.

Workspace naming follows `ws-<project_slug>-<repo_slug>-<agent_slot>`. Every read-only probe (UI DAG refresh, KB indexing, telemetry) loads `ReadonlyRepo` via `RepoLoader::load_at_head()` without taking a working-copy mutation lock (`--ignore-working-copy` equivalent).

```vox-diagram
sequence {
    actor TabA: "Project Tab A"
    actor Bus: "Intent & Dedup Bus"
    actor Vcs: "vox-vcs (jj-lib 0.48)"
    actor Gate: "Compile/Test/DDD Gate"
    actor TabB: "Project Tab B"
    TabA -> Bus: "Acquire IntentLease (repo, scope, change_id)"
    Bus -> Vcs: "Checkpoint JjOperationId + Snapshot WC"
    Vcs -> Gate: "Verify CrossRepoChangeStack"
    Gate -> Vcs: "Pass -> BookmarkFirewall advance + export_refs"
    Vcs -> TabB: "Auto-rebase stack + WorkingCopyFreshness check"
    Vcs -> Bus: "Materialized FileConflict? Spawn ConflictResolutionTask"
}
```

### 2.3 Cross-Tab Intent Leases & Single-Flight Work Deduplication

- **`IntentLease`:** Keyed by `(repository_id, scope_kind: File | Symbol | Contract, normalized_scope)` holding `holder_project_id`, `agent_source` (`UiTab | Cli | Mcp | Cron | SubAgent`), `jj_change_id`, `ttl_ms`, and monotonic `fencing_epoch: u64`.
- **`WorkDedupKey`:** `vox_crypto` BLAKE3 digest over `(repository_id, jj_tree_id, task_kind, canonical_payload_bytes)`. Concurrent identical requests attach to the single in-flight execution; recent verified results satisfy late arrivals with zero duplicate compute or LLM spend.
- **Ephemeral Isolation (`EphemeralEnvAllocator`):** Each active workspace slot receives disjoint preview/test ports, isolated `VOX_DB_PATH` overrides, and a bounded Cargo target slot (`target/ws-slot-<k>`) backed by `sccache` and `vox-cargo-shim` target-first queuing.

## 3. Pity-Timer + Model-Affinity Mesh & Cloud Scheduler

All inference and heavy compute requests from every Project Tab and external agent source enter one unified `PityFairQueue` across local CPU/GPU, LAN/Tailscale mesh peers, and Clutch-governed Cloud/OpenRouter providers.

### 3.1 Scoring Formula

For a queued task $i$ targeting node $n$ with resident model state $M_n$, wait time $\Delta t_i = t - t_{\text{enqueue},i}$, base tier weight $W_{\text{tier}(i)}$ (`ForegroundInteractive > ActiveBackground > ScheduledBatch`), grace window $T_{\text{grace}}$, aging coefficient $\alpha > 0$, convexity exponent $\gamma \ge 1$, and hard starvation ceiling $T_{\text{ceiling}}$:

$$S(i, n, t) = W_{\text{tier}(i)} + \alpha \cdot \max(0, \Delta t_i - T_{\text{grace}})^{\gamma} + B_{\text{affinity}}(i, M_n) - P_{\text{vram\_swap}}(i, M_n)$$

- **Hard Starvation Ceiling:** Once $\Delta t_i \ge T_{\text{ceiling}}$, task $i$ enters the **Pity-Override Band** and preempts fresh arrivals on the best eligible local GPU, LAN mesh peer, or Clutch-permitted Cloud burst until drained.
- **Foreground Monopoly Cap:** Continuous foreground-only dispatches are capped (`<= 75%` rolling window share) whenever lower-tier tasks are waiting past `T_grace`.
- **VRAM Swap Hysteresis:** `B_affinity` and `P_vram_swap` batch warm-model requests together on local GPUs (`Ollama`, `oMLX`, `VoxLocal`) before allowing weight eviction, preventing thrashing across competing Project Tabs.

### 3.2 Live Telemetry Contract

Each Project Tab displays its own inspectable `PityScoreBreakdown`: `base_weight`, `wait_ms`, `grace_remaining_ms`, `pity_bonus`, `ceiling_remaining_ms`, `affinity_bonus`, `swap_penalty`, `queue_position`, and resolved `dispatch_target` (`LocalGpu | LanMeshPeer | CloudBurst`).

## 4. Doubt-Driven Development (DDD) Acceptance Scenarios

1. **Scenario A — Multi-Repo Atomic Cross-Change Stack:** One Project Tab spans at least two colocated `jj` repositories (backend contract + frontend consumer), verifying synchronized Change-ID stacks, Bookmark Firewall gating, and full coordinated `op restore` rollback on injected consumer failure.
2. **Scenario B — Shared-Repo Cross-Tab Contention, Dedup & Conflict Smoothing:** Two Project Tabs plus an external CLI agent target the same shared repository concurrently: identical work executes once (`SingleFlightDedupBus`), non-overlapping edits auto-rebase cleanly (`update-stale`), and overlapping edits materialize first-class `jj` conflicts that trigger an orchestrated two-tab `ConflictResolutionTask` with zero lost lines.
3. **Scenario C — Pity-Timer Starvation Prevention Under Load:** Foreground Tab 1 saturates the queue continuously while Tabs 2 and 3 submit lower-priority tasks; timestamped telemetry verifies bounded SLA dispatch via pity-timer elevation across local, LAN, and cloud resources.
4. **Scenario D — Live GUI & CV Verification:** Render the Single-Tab-Per-Project Command Center GUI with active multi-repo `jj` workspaces, inspect screenshots via CV critique (zero emoji slop, zero button clouds, clear Change-ID/conflict/pity-timer indicators), and capture CLI transcripts.
