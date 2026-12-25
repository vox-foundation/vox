# Roadmap: Multi-Repo Project-Tab Harness, Jujutsu (`jj`) Workspace Engine, Cross-Tab Coordinator & Pity-Timer Mesh Scheduler

**Milestone:** `v12.4`  
**Workstream:** `project-tabs-jj-pity-mesh-v124`  
**Phase Numbering:** Continuing cleanly after `v12.3` (`Phases 696–700`) → `Phases 701–705`

## Overview

Replace file-tab and terminal-tab sprawl with a **One-Tab-Per-Project Multi-Repo Agent Harness** backed by an upgraded in-process **`jj-lib 0.48`** colocated workspace engine (monitored by Dependabot), a global **Cross-Tab Intent/Dedup Bus** with algebraic conflict smoothing, and a **Pity-Timer + Model-Affinity Mesh & Cloud Scheduler**—executed under strict **Doubt-Driven Development (DDD)**.

## Phases

- [x] **Phase 701 (`Carbon`): Research Briefs, Pitfall→Invariant Matrix, Dependabot `jj-lib` Hardening & Formal Architecture SSOT** — `RES-01..04`
- [x] **Phase 702 (`Neon` / `Helium`): Colocated Jujutsu (`jj-lib 0.48`) Workspace Engine, Bookmark Firewall & Non-Interactive Curation** — `JJ-01..08`
- [x] **Phase 703 (`Neon` / `Helium`): Multi-Repo Project Capsule, Global Cross-Tab Intent/Dedup Bus & Algebraic Conflict Workflow** — `CAPSULE-01..04`, `COORD-01..05`
- [x] **Phase 704 (`Neon` / `Helium`): Pity-Timer + Model-Affinity Mesh & Cloud Matrix Scheduler (Multi-Source Agent Bus)** — `SCHED-01..06`
- [x] **Phase 705 (`Carbon` Gate): Single-Tab-Per-Project Command Center GUI, 4-Scenario Multi-Agent `jj` Contention Suite & CV Visual Verification** — `GUI-01..05`, `DDD-01..04`

## Phase Details

### Phase 701: Research Briefs, Pitfall→Invariant Matrix, Dependabot `jj-lib` Hardening & Formal Architecture SSOT

**Goal:** Complete live web research, catalog 12 multi-agent/multi-repo pitfalls mapped to invariants and DDD tests, configure Dependabot to monitor all `jj-lib` releases (`major`/`minor`/`patch`), and publish the formal Architecture SSOT before touching runtime code.  
**Model Routing:** `Carbon`  
**Depends on:** Nothing  
**Requirements:** `RES-01`, `RES-02`, `RES-03`, `RES-04`  
**Success Criteria:**
1. All three research briefs exist under both `.planning/research/` and `.planning/workstreams/project-tabs-jj-pity-mesh-v124/research/`.
2. `.github/dependabot.yml` tracks `jj-lib*` and `jj-*` in a dedicated `jujutsu` group across `major`/`minor`/`patch` updates with `open-pull-requests-limit: 15`.
3. `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` carries valid KB facets, `vox-diagram` fences passing `vox --json diagram check`, and formal schemas/equations.

### Phase 702: Colocated Jujutsu (`jj-lib 0.48`) Workspace Engine, Bookmark Firewall & Non-Interactive Curation

**Goal:** Upgrade `vox-vcs` from `jj-lib 0.42` to `0.48`, fix the 5 structural defects found in Phase 701, add keyed multi-workspace management + Bookmark Firewall + non-interactive curation, and migrate `vox vcs` CLI off raw `Command::new("jj")`.  
**Model Routing:** `Neon` (core `jj-lib 0.48` engine in `crates/vox-vcs/src/jj_backend.rs`) + `Helium` (disjoint CLI migration & DDD tests in `crates/vox-cli/src/commands/vcs.rs` and `crates/vox-vcs/tests/`)  
**Depends on:** Phase 701  
**Doubt Hypotheses:**
- Concurrent `jj` reads without `--ignore-working-copy` (`RepoLoader::load_at_head`) race active writes and mutate `.git/HEAD`.
- Unbounded `SnapshotOptions` (`GitIgnoreFile::empty()`, `u64::MAX`) will snapshot multi-GB build outputs.
- Raw `git commit` / `git checkout` in a colocated repo desyncs `.jj` unless `import_head` + `import_refs` runs pre-mutation.
- Interactive editor prompts hang headless agents on `split`/`squash` unless driven purely via `jj-lib` matchers.  
**Requirements:** `JJ-01`, `JJ-02`, `JJ-03`, `JJ-04`, `JJ-05`, `JJ-06`, `JJ-07`, `JJ-08`  
**Success Criteria:**
1. `Cargo.toml` pins `jj-lib = "0.48"` with MSRV `1.97.1`/`1.98` aligned; `cargo test -p vox-vcs` and `cargo run -p vox-arch-check` pass with zero unauthorized `layers.toml` / `transport-providers.v1.json` edits.
2. Dual-identity separation (`JjChangeId`, `JjCommitId`, `JjOperationId`) keeps `JjChangeId` invariant across 3 consecutive rebases/amends.
3. Multi-workspace `add`/`forget`/`check_stale`/`update-stale`, Bookmark Firewall, non-interactive `split`/`squash`/`absorb`/`abandon`, `op restore`, and colocated raw-Git import pass DDD tests `DDD-P1..P6` under strict `5s` timeouts (`EDITOR=false`).

### Phase 703: Multi-Repo Project Capsule, Global Cross-Tab Intent/Dedup Bus & Algebraic Conflict Workflow

**Goal:** Implement the `1 Tab = 1 Project = 1..N Repos` capsule model, ephemeral port/DB/target-slot allocator, global cross-tab intent lease & BLAKE3 single-flight dedup bus, and automatic sibling rebase + algebraic `jj` conflict-resolution task workflow.  
**Model Routing:** `Neon` (`vox-orchestrator-types` + `vox-repository` + `vox-orchestrator-queue`) & `Helium` (`vox-orchestrator` conflict/rebase orchestration + `vox-orchestrator-mcp` tools)  
**Depends on:** Phase 702  
**Doubt Hypotheses:**
- Partial cross-repo failure leaves backend bookmark ahead of frontend consumer without coordinated `op restore`.
- Duplicate work from UI/CLI/MCP agents burns tokens/compute without a content- and tree-addressed single-flight dedup key.
- Hardcoded dev/test ports or shared SQLite files collide across concurrent workspace slots.  
**Requirements:** `CAPSULE-01..04`, `COORD-01..05`  
**Success Criteria:**
1. `ProjectCapsuleV1` mounts `1..N` repos dynamically, auto-loads `AGENTS.md`/`.vox/skills/`, and shares scoped `kb_findings` across sibling threads.
2. `EphemeralEnvAllocator` passes `DDD-P7`/`DDD-P8` with disjoint ports, isolated DB paths, and bounded `target/ws-slot-<k>` slots.
3. `SingleFlightDedupBus` coalesces 3 simultaneous identical requests (`execution_count == 1`), and overlapping edits across two Project Tabs materialize a first-class `jj` conflict triggering a two-tab `ConflictResolutionTask`.

### Phase 704: Pity-Timer + Model-Affinity Mesh & Cloud Matrix Scheduler (Multi-Source Agent Bus)

**Goal:** Route all compute/inference requests from every Project Tab and external agent source (`UI`, `CLI`, `MCP`, `Cron`, `Carbon`/`Neon`/`Helium` worker trees) through one unified pity-timer + GPU VRAM model-affinity scheduler spanning local GPU, LAN mesh peers, and Clutch-governed Cloud burst.  
**Model Routing:** `Neon` (`vox-orchestrator-queue` `PityFairQueue` + `vox-orchestrator-types` telemetry DTOs) & `Helium` (`vox-orchestrator` / `vox-populi` / `vox-orchestrator-mcp` integration & `catalog.v1.yaml`)  
**Depends on:** Phase 703 (integrates cleanly with `v12.3` `vox-mesh-types` fencing/capacity contracts)  
**Doubt Hypotheses:**
- Continuous foreground Tab 1 bursts starve background Tabs 2 & 3 unless monotonic aging + hard `T_ceiling` override + `<= 75%` monopoly cap are enforced.
- Alternating two large models across Tabs triggers 10× local GPU VRAM weight-swap thrashing without affinity batching hysteresis.  
**Requirements:** `SCHED-01..06`  
**Success Criteria:**
1. Deterministic `PityFairQueue` unit + property tests prove monotonic aging, `<= 75%` foreground share cap, and ceiling preemption.
2. Interleaved dual-model load tests prove VRAM affinity batching reduces swaps strictly below unbatched FIFO baseline (`DDD-P12`).
3. Live `PityScoreBreakdown` DTOs flow cleanly through `vox_project_*`, `vox_jj_*`, and `vox_scheduler_*` MCP/IPC endpoints registered in `contracts/operations/catalog.v1.yaml`.

### Phase 705: Single-Tab-Per-Project Command Center GUI, 4-Scenario Multi-Agent `jj` Contention Suite & CV Visual Verification

**Goal:** Deliver the calm, anti-tab-sprawl Single-Tab-Per-Project Command Center UI and pass all 4 mandatory live DDD Chaos Acceptance Scenarios (`A`, `B`, `C`, `D`) including Playwright E2E + CV layout critique.  
**Model Routing:** `Carbon` Gate (integrating `Neon`/`Helium` GUI component slices + running full live Chaos Suite & CV audit)  
**Depends on:** Phases 702, 703, 704  
**Requirements:** `GUI-01..05`, `DDD-01..04`  
**Success Criteria:**
1. **Scenario A:** Multi-repo (`>= 2` colocated `jj` repos) atomic Change-ID stack verifies Bookmark Firewall promotion and full `op restore` rollback on injected failure.
2. **Scenario B:** Shared-repo concurrent contention across 2 Project Tabs + external CLI agent verifies dedup (`1` execution), auto-rebase (`update-stale`), and conflict resolution with zero lost lines or corrupt `.git`/`.jj`.
3. **Scenario C:** Timestamped load telemetry proves pity-timer starvation prevention across Foreground Tab 1 vs. Background Tabs 2 & 3 over local/LAN/cloud resources.
4. **Scenario D:** `pnpm --dir crates/vox-gui/ui typecheck`, targeted Vitest, Playwright E2E, and CV layout critique pass with zero emoji slop, zero button clouds, accessible **What & Why** tooltips, and inline screenshot + CLI transcript proofs.

## Progress

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 701. Research Briefs, Pitfall Matrix, Dependabot & Architecture SSOT | 1/1 | Complete | 2026-12-24 |
| 702. Colocated `jj-lib 0.48` Workspace Engine & Bookmark Firewall | 3/3 | Complete | 2026-12-25 |
| 703. Multi-Repo Project Capsule, Cross-Tab Bus & Conflict Workflow | 2/2 | Complete | 2026-12-25 |
| 704. Pity-Timer + Model-Affinity Mesh & Cloud Scheduler | 2/2 | Complete | 2026-12-25 |
| 705. Command Center GUI, 4-Scenario Chaos Suite & CV Gate | 3/3 | Complete | 2026-12-25 |

**Coverage:** `36/36` requirements mapped (`100%`) across `10` execution plans (`702-01..03`, `703-01..02`, `704-01..02`, `705-01..03`) + completed `701-01-SUMMARY.md`. Codex DDD cycle 1 complete (`8/8` findings reconciled in `DOUBT-RECONCILIATION.md`, `702-03` scheduled in Wave 4 after `703-02` exports `vcs_bridge`). See `HANDOFF-carbon-neon-helium-v124.md` for the 5-wave parallel dispatch DAG.

---
*Roadmap created: 2026-12-24*
