# Requirements: Multi-Repo Project-Tab Harness, Jujutsu (`jj`) Workspace Engine, Cross-Tab Coordinator & Pity-Timer Mesh Scheduler

**Milestone:** `v12.4` (`--ws project-tabs-jj-pity-mesh-v124`)  
**Phases:** `701–705`  
**Created:** `2026-12-24`  
**Methodology:** Doubt-Driven Development (DDD) — every workspace isolation, conflict rebase, dedup hash, and pity-timer fairness claim requires live contention proof.

---

## v12.4 Requirements

### Phase 701 — Research Briefs, Pitfall Matrix, Dependabot & Architecture SSOT (`RES`)

- [x] **RES-01**: Live web research brief synthesizes Anthropic Claude Projects & Claude Code multi-repo UX, high-signal adoptions, and friction points in `.planning/research/ANTHROPIC_PROJECTS_AND_HARNESS_UX.md` (mirrored in workstream `research/`).
- [x] **RES-02**: Engineering brief verifies `jj 0.48.0` CLI and `jj-lib 0.48.0` APIs (`Workspace`, `rewrite`, `absorb`, `git`, `op_walk`, `--ignore-working-copy`, `SnapshotOptions`, `watchman`) against `crates/vox-vcs` in `.planning/research/JJ_MULTI_AGENT_VCS_PATTERNS.md`.
- [x] **RES-03**: 12-pitfall catalog maps every multi-agent/multi-repo failure mode (`P1..P12`) to an explicit architectural invariant and automated DDD contention test in `.planning/research/MULTI_AGENT_MULTIREPO_PITFALLS.md`.
- [x] **RES-04**: Formal Architecture SSOT published at `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` with valid KB facets, `vox-diagram` fences, and Dependabot `jujutsu` Cargo group configured in `.github/dependabot.yml` (`major`/`minor`/`patch`, `open-pull-requests-limit: 15`).

### Phase 702 — Colocated Jujutsu (`jj-lib 0.48`) Workspace Engine (`JJ`)

- [x] **JJ-01**: Upgrade `jj-lib` in `Cargo.toml` from `0.42` to `0.48`, align workspace MSRV (`rust-version = "1.97.1"` or `"1.98"`), and verify `transport-providers.v1.json` remains compliant with zero unauthorized edits.
- [x] **JJ-02**: Replace `DefaultHasher`-based `op_hex_to_change_id` with strict three-part identity (`JjChangeId`, `JjCommitId`, `JjOperationId`) stable across rebases, amends, and splits.
- [x] **JJ-03**: Fix `SnapshotOptions` to load `.gitignore` + `.voxignore` ignore chains with configurable `max_new_file_size` ceiling (eliminating `GitIgnoreFile::empty()` and `u64::MAX`), plus optional `watchman` feature flag.
- [x] **JJ-04**: Provide lock-free read-only repo access (`RepoLoader::load_at_head`, equivalent to `--ignore-working-copy`) for telemetry, DAG queries, diffs, conflicts, and KB indexing without taking WC mutation locks or touching `.git/HEAD`.
- [x] **JJ-05**: Replace hardcoded `WorkspaceName::DEFAULT` with keyed multi-workspace management (`ws-<project>-<repo>-<slot>`): `add`, `forget`, `list`, `WorkingCopyFreshness::check_stale`, and safe `update-stale` / recovery commit checkout.
- [x] **JJ-06**: Enforce `BookmarkFirewall` preventing iterative agent writes from advancing named Git bookmarks (`main`, `proj/<slug>/integration`) until compile, test, conflict-free, and fencing gates pass.
- [x] **JJ-07**: Implement headless non-interactive curation primitives (`rebase`, `split`, `squash`, `absorb`, `abandon`) and transactional `op log` / `op restore` checkpoints purely in-process via `jj-lib` with `OP_TIMEOUT` bounds.
- [x] **JJ-08**: Implement colocated raw-Git drift reconciliation (`jj_lib::git::import_head` + `import_refs`) and migrate `crates/vox-cli/src/commands/vcs.rs` (`annotate`, `merge`/`rebase`) off raw `Command::new("jj")` onto `vox-vcs`.

### Phase 703 — Multi-Repo Project Capsule, Cross-Tab Intent/Dedup Bus & Conflict Workflow (`CAPSULE`, `COORD`)

- [x] **CAPSULE-01**: Define L0 `ProjectCapsuleV1` and `ProjectRepoBinding` (`1 Tab = 1 Project = 1..N Repos`) with persistent scoped instructions, `WorkspaceTargetProfile`, and `ReadOnly` / `WorkspaceIsolated` modes.
- [x] **CAPSULE-02**: Persist and manage Project Capsules in `vox-repository` / `VoxDb` with dynamic repo mount/unmount (evolving `/add-dir` without manual restarts) and automatic per-repo `AGENTS.md` / `.vox/skills/` discovery.
- [x] **CAPSULE-03**: Auto-sync scoped Project KB shards (`(project_id, repository_id, corpus_tier)`) using read-only `jj` revision views so sibling threads inside a Project share live discoveries without stale static uploads.
- [x] **CAPSULE-04**: Implement `CrossRepoChangeStack` coordinating multi-repo Change-ID stacks with per-repo `JjOperationId` checkpoints and atomic all-or-nothing Bookmark Firewall promotion / coordinated `op restore` rollback.
- [x] **COORD-01**: Implement `CrossTabIntentRegistry` tracking active `(repository_id, File | Symbol | Contract, jj_change_id, holder_project_id, agent_source, fencing_epoch)` leases with overlap warnings and proactive sequencing.
- [x] **COORD-02**: Implement `EphemeralEnvAllocator` leasing disjoint preview/test ports, isolated `VOX_DB_PATH` overlays, and bounded `target/ws-slot-<k>` build slots (`sccache` + `vox-cargo-shim` target-first queuing).
- [x] **COORD-03**: Implement `SingleFlightDedupBus` keyed by `vox_crypto` BLAKE3 over `(repository_id, jj_tree_id, task_kind, canonical_payload)` coalescing concurrent identical indexing, build, test, and research runs across Tabs and CLI/MCP agents.
- [x] **COORD-04**: Auto-rebase sibling in-flight `jj` workspace stacks when another Project Tab lands a revision in a shared repository, running safe `WorkingCopyFreshness` stale recovery.
- [x] **COORD-05**: Materialize algebraic `MergedTree` conflicts as structured data and automatically spawn high-priority `ConflictResolutionTask`s carrying intent context from both conflicting Project Tabs.

### Phase 704 — Pity-Timer + Model-Affinity Mesh & Cloud Matrix Scheduler (`SCHED`)

- [x] **SCHED-01**: Unify agent registration from all sources (`UiTab`, `Cli`, `Mcp`, `Cron`, `SubAgent` / `Carbon`–`Neon`–`Helium` trees) onto one Orchestrator lease bus, `jj` op ledger, and scheduler queue.
- [x] **SCHED-02**: Implement pure L2 `PityFairQueue` state machine supporting `ForegroundInteractive > ActiveBackground > ScheduledBatch` tiers with configurable grace window `T_grace`, aging curve `(alpha, gamma)`, and hard starvation ceiling `T_ceiling`.
- [x] **SCHED-03**: Enforce rolling foreground monopoly cap (`<= 75%` when lower-tier work is waiting past `T_grace`) and Pity-Override Band preemption on ceiling expiry.
- [x] **SCHED-04**: Integrate bounded GPU VRAM model-affinity batching (`B_affinity`) and swap penalty (`P_vram_swap`) with `LocalModelSupervisor` and `vox-populi` mesh node residency telemetry.
- [x] **SCHED-05**: Route overflow and ceiling-triggered dispatches across `LocalGpu`, `LanMeshPeer`, and Clutch-governed `CloudBurst` (OpenRouter via `vox_actor_runtime::llm` + `vox_secrets::resolve_secret`).
- [x] **SCHED-06**: Expose inspectable `PityScoreBreakdown` telemetry DTOs and MCP/IPC tools (`vox_project_*`, `vox_jj_*`, `vox_scheduler_*`) synced in `contracts/operations/catalog.v1.yaml`.

### Phase 705 — Single-Tab-Per-Project Command Center GUI & 4-Scenario DDD Contention Gate (`GUI`, `DDD`)

- [x] **GUI-01**: Ship `ProjectTabsBar` (`1 Tab = 1 Logical Project`) with atomic switching of scoped instructions, KB shards, attached repos, `jj` workspaces, and preview ports (zero nested file-tab sprawl).
- [x] **GUI-02**: Ship calm 4-zone bento `ProjectCommandCenterView`: Scoped Knowledge/Instructions, Unified Cross-Repo Task & `jj` Change-ID DAG (`JjChangeGraphPanel`), Managed Per-Repo `jj` Workspace Matrix (`WorkspaceMatrixCard` with 1-click `op restore`), and Live Pity-Timer Telemetry (`PitySchedulerTelemetryStrip`).
- [x] **GUI-03**: Enforce anti-slop GUI laws (`rawEmojiCount === 0`, crisp `<VoxIcon strokeWidth={1.5} />`, zero button clouds, zero stranded menus) and pass `pnpm --dir crates/vox-gui/ui typecheck` + `VUV v2` checks.
- [x] **GUI-04**: Add accessible progressive-disclosure **What & Why** tooltips on all VCS, Bookmark Firewall, lease, dedup, and pity-timer controls.
- [x] **GUI-05**: Wire Playwright E2E specs (`crates/vox-gui/ui/e2e/`) verifying tab switching, Change-ID/conflict badges, 1-click `op restore`, and live pity-timer telemetry updates.
- [x] **DDD-01 (Scenario A)**: Multi-repo atomic cross-change stack (`>= 2` colocated `jj` repos) proves synchronized Change-ID tracking, Bookmark Firewall promotion only when green, and full atomic `op restore` rollback on injected failure.
- [x] **DDD-02 (Scenario B)**: Shared-repo concurrent contention across 2 Project Tabs + external CLI agent proves (1) single-flight dedup execution count `== 1`, (2) seamless auto-rebase + `update-stale` on non-overlapping edits, and (3) algebraic conflict materialization → orchestrated resolution with zero lost lines or corrupt `.git`/`.jj`.
- [x] **DDD-03 (Scenario C)**: Pity-timer starvation prevention under continuous Foreground Tab 1 load proves via timestamped telemetry that waiting Tabs 2 & 3 dispatch within bounded `T_ceiling` SLA across local/LAN/cloud targets.
- [x] **DDD-04 (Scenario D)**: Live GUI + CV visual verification captures active multi-repo `jj` workspaces, runs CV layout critique with zero critical layout/contrast/icon defects, and archives inline visual + CLI transcript proofs.

---

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `RES-01..04` | Phase 701 | Complete |
| `JJ-01..08` | Phase 702 | Complete |
| `CAPSULE-01..04` | Phase 703 | Complete |
| `COORD-01..05` | Phase 703 | Complete |
| `SCHED-01..06` | Phase 704 | Complete |
| `GUI-01..05` | Phase 705 | Complete |
| `DDD-01..04` | Phase 705 | Complete |

**Coverage:** `36/36` requirements mapped (`100%`).
