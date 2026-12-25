# Execution Handoff — Carbon → Neon / Helium (`v12.4` Multi-Repo Project-Tab Harness, `jj-lib 0.48` & Pity-Timer Mesh Scheduler)

**Workstream:** `project-tabs-jj-pity-mesh-v124`  
**Milestone:** `v12.4` (`Phases 701–705`, `10` execution plans in `702–705` + completed Phase `701`, `36` requirements)  
**Planned in:** Gemini Carbon (with cross-model Doubt-Driven Development via OpenAI Codex CLI)  
**Execute in:** Gemini Neon (logic, `jj-lib`, TDD/DDD contention suites, UI components) and Gemini Helium (L0 contracts, persistence, CLI migration, MCP wiring, shell integration), escalating to Gemini Carbon for Wave 1 `Cargo.toml`/TLS gate, Wave 5 final Chaos/CV Gate, and any 2-strike stops.

---

## 5-Wave Parallel Execution DAG & Disjointness Matrix

| Wave | Plan | Parallelism | Model | Requirements | Owned Files / Crates (Disjoint Within Wave) |
|---|---|---|---|---|---|
| **0 (Done)** | `701-01-SUMMARY.md` | Complete | **Carbon** | `RES-01..04` | `.github/dependabot.yml`, `.planning/research/*.md`, `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` |
| **1** | `702-01-PLAN.md` | Sequential root | **Carbon → Neon** | `JJ-01..04` | `Cargo.toml`, `crates/vox-vcs/{Cargo.toml,src/{types,ignore_rules,backend,jj_backend,jj_actor,lib}.rs,tests/{jj_backend_it,jj_readonly_and_bounds_ddd}.rs}` |
| **2** | `702-02-PLAN.md` | 3-way parallel | **Neon** | `JJ-05..07` | `crates/vox-vcs/{src/{workspace_key,types,backend,jj_backend,jj_actor,lib}.rs,tests/jj_multi_workspace_curation_ddd.rs}` |
| **2** | `703-01-PLAN.md` | 3-way parallel | **Helium** | `CAPSULE-01..02`, `COORD-02` | `crates/vox-orchestrator-types/src/{project_capsule,pity_types,lib}.rs`, `crates/vox-repository/src/{project_capsule_store,ephemeral_env,lib}.rs` |
| **2** | `704-01-PLAN.md` | 3-way parallel | **Neon** | `COORD-01,03`, `SCHED-02..03` | `crates/vox-orchestrator-queue/src/{intent_registry,dedup_bus,pity_queue,lib}.rs` |
| **3** | `703-02-PLAN.md` | 2-way parallel | **Neon** | `CAPSULE-03..04`, `COORD-04..05` | `crates/vox-orchestrator/src/{cross_repo_stack,conflict_workflow,project_coordinator,vcs_bridge,lib}.rs` |
| **3** | `705-01-PLAN.md` | 2-way parallel | **Neon** | `GUI-01..04` | `crates/vox-gui/ui/src/{transport/projectTabsRpc.ts,components/project-tabs/*}` (incl. `ProjectTabContext.tsx`) |
| **4** | `702-03-PLAN.md` | 3-way parallel | **Helium** | `JJ-08` | `crates/vox-vcs/{src/{backend,jj_backend,jj_actor}.rs,tests/jj_colocated_git_import_ddd.rs}`, `crates/vox-cli/src/commands/vcs.rs` (`depends_on: 702-02, 703-02`) |
| **4** | `704-02-PLAN.md` | 3-way parallel | **Neon + Helium** | `SCHED-01,04..06` | `crates/vox-orchestrator/src/{pity_dispatcher,lib}.rs`, `crates/vox-orchestrator-mcp/src/{project_jj_scheduler_tools,dispatch_domains/vcs_jj,input_schemas/vcs_and_workspace,permission_modes,lib}.rs`, `contracts/orchestration/permission-modes.v2.yaml`, `contracts/operations/catalog.v1.yaml` (+ sync outputs), `dev-advertised-tools.default-features.txt` |
| **4** | `705-02-PLAN.md` | 3-way parallel | **Helium** | `GUI-01..05` | `crates/vox-gui/ui/src/components/{layout/AppShell.tsx,surfaces/Repository/{RepositoryProbeGrid,RepositoryView}.tsx}`, `crates/vox-gui/ui/e2e/project-tabs-command-center.spec.ts` |
| **5** | `705-03-PLAN.md` | Final Gate | **Carbon** | `DDD-01..04` | `crates/vox-orchestrator/tests/project_tabs_jj_pity_chaos.rs`, `crates/vox-gui/ui/e2e/review/v124-project-command-center-cv.spec.ts`, `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` |

> **File-disjointness guarantee:** Zero two plans scheduled inside the same wave modify the same file. Wait for the full prior wave to return green before launching the next wave.

---

## Mandatory Executor Rules (Neon & Helium)

1. **TDD RED → GREEN → REFACTOR:** Every behavioral requirement starts with a failing test written and executed first (`RED`), followed by minimal implementation (`GREEN`), refactor, and verification.
2. **Doubt-Driven Development (DDD):** Never weaken a Doubt Hypothesis test (`DDD-P1..P12`) to make it pass. If contention reproduces a race or stale state, fix the invariant at root cause.
3. **Hard repo guardrails:**
   - **Zero new workspace crate edges** (`contracts/ci/crate-edges.allow.v1.json` is USER-AUTHORIZED-ONLY).
   - **Zero `layers.toml` or `transport-providers.v1.json` edits** without explicit owner authorization.
   - All `jj_lib::` imports stay strictly inside `crates/vox-vcs/src/jj_backend.rs` (baseline: **483** non-blank non-comment production lines). Extract all non-`jj_lib::` helpers out first; if new APIs push production lines past `500` (`arch/god_object`), **STOP** and request user authorization to expand `docs/src/architecture/layers.toml` `jj-lib-confined` `exempt_files` to `crates/vox-vcs/src/jj_*.rs`.
   - Never run `cargo fmt --all`; run `rustfmt --edition 2024 <changed .rs files>`.
   - Never run `--workspace` tests locally; scope builds/tests with `-p <crate>` wrapped in `timeout 900s` (or `~/dev/bin/run-watched`).
   - Targeted sorted edits only in `contracts/operations/catalog.v1.yaml` (never rewrite the whole file), followed by `vox ci operations-sync --target all --write`.
   - Zero raw `invoke`/`listen` outside `transport.ts`, zero raw emojis/BMP dingbats in UI code, WCAG 2.5.3 `aria-label` containment.
4. **Two-strike circuit breaker:** If the same compile/test/lint failure occurs twice, **STOP** immediately and escalate back to Gemini Carbon with the raw log tail.
5. **No git destructive ops / explicit-path staging only:** Never run `git checkout`, `git reset`, `git clean`, `git stash`, or `git add -A`.
