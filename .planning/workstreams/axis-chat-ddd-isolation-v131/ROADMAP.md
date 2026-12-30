# Roadmap — Milestone `v13.1` (DDD-Reconciled)

**Milestone:** Vox Axis Chat DDD Hardening — Visible & Editable Controls, Unified Task Management, Multi-Repo Capsules, Strict Tab Isolation & Live Orchestrator Observability  
**Workstream:** `axis-chat-ddd-isolation-v131`  
**Phase Range:** `745–750` (`6` phases, `30/30` requirements mapped, deconflicted from sibling `v13.0` `Phases 735–744`)  
**Target Isolation Slug:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=axis-chat-ddd-isolation-v131`  
**DDD Audit:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md) | **Requirements:** [`REQUIREMENTS.md`](REQUIREMENTS.md)

## Phase Dependency DAG

- `745` -> `746` and `747` (parallel-safe backend waves after security & capsule primitives lock)
- `746` + `747` -> `748` (frontend tab isolation consumes multi-repo & unified task contracts)
- `748` -> `749` (editable UX mounts on top of isolated tab/session state)
- `746` + `747` + `749` -> `750` (live observability, Remote Axis parity, chaos & CV Flywheel gate)

## Antigravity Parallel / Sequential Wave Topology

| Phase | Mode | Disjoint Primary Ownership | Exit Gate / Key Guards |
|---|---|---|---|
| **745** — DDD Disproof Harness & Multi-Repo Security Confinement | `[SEQUENTIAL]` | `vox-repository/src/project_capsule_store.rs`, `vox-orchestrator-types/src/project_capsule.rs`, `vox-orchestrator-mcp/src/{floor_gate.rs,permission_modes.rs,workspace_path.rs,compiler_tools.rs,git_tools.rs,dispatch.rs}`, `vox-gui/src/commands/daemon.rs`, `contracts/orchestration/permission-modes.v2.yaml` | RED -> GREEN disproof tests for `CallerOrigin` (`CDX-01`), TOCTOU-safe opens (`CDX-03`), `VOX_HOME` passthrough, `git --`, `vox ci crate-edges`, `cargo nextest run -p vox-orchestrator-mcp -p vox-repository` |
| **746** — Per-Turn Multi-Repo Execution, Scoped Locks/Caches & PTY Isolation | `[PARALLEL-SAFE]` w/ 747 (disjoint crate files; coordinate `dispatch.rs` sequentially) | `vox-orchestrator-mcp/src/{server_state.rs,project_jj_scheduler_tools.rs,t3_wave3_tools.rs,chat_tools/**}`, `vox-orchestrator-queue/src/locks/**`, `vox-terminal-core`, `vox-gui/src/commands/{chat_turn,pty,harness}.rs`, `RepoSwitcherPill.tsx` | Unscoped `state.repository.root` audit test (`CDX-02`), 2-repo concurrent lock/cache/PTY integration tests, `JjWorkspaceSlotDto[]` contract match |
| **747** — Unified Persistent Task Management | `[SEQUENTIAL]` for catalog/sync wave | `vox-orchestrator/src/hopper/**`, `vox-orchestrator-mcp/src/{gui_ops/orchestrator.rs,dispatch_domains/browser_gui_ops.rs,input_schemas/**}`, `contracts/operations/catalog.v1.yaml`, `contracts/mcp/http-read-role-governance.yaml`, `vox-gui/src/commands/{hopper,plan_panel,control_plane}.rs`, `ChatExecutionRail.tsx`, `PlanPanel.tsx`, `TaskCockpit.tsx`, `TasksView.tsx`, `taskLedgerSync.ts` | Atomic `vox ci operations-sync --target all --write` + `capability-sync`, real `vox_hopper_rename`/`plan_node_*` round-trip tests, zero fake IDs, wired `<task_ledger_delta>` |
| **748** — Strict Project-Tab State Isolation & Session Scoping | `[SEQUENTIAL]` (shared `App.tsx`, `Loquela.tsx`, `ChatSurface.tsx`) | `ProjectTabContext.tsx`, `App.tsx`, `AppShell.tsx`, `Loquela.tsx`, `ChatSurface.tsx`, `sessionChatStore.ts`, `terminalBridge.ts`, `vox-gui/src/commands/context_budget.rs`, `dispatch.rs` (`active_skill_id` `CDX-04`) | Zero cross-tab bleed Vitest matrix, `SessionContextPinDto` `{ kind, value }` round-trip + `[]` switch, per-session posture/compaction/`active_skill_id`, `AppShell.test.tsx` green |
| **749** — "Everything Visible & Editable" Chat/Tab UX & VUV Guard Compliance | `[PARALLEL-SAFE]` subcomponents -> `[SEQUENTIAL]` shell mount | `ProjectTabsBar.tsx`, `ProjectCommandCenterPanel.tsx`, new `ProjectRepoPopover.tsx`, `ChatExecutionRail.tsx`, `ChatSurface.tsx`, `src/transport/projectTabsRpc.ts` (`<= 480` LOC) | `pnpm --dir crates/vox-gui/ui typecheck`, targeted Vitest + all UI guards (`chatTypeScale`, `statusColorTokens`, `chatContrast`, `englishVocabulary`, `zeroEmojiAndDingbat`, `noRawNativeControlsGuard`, `ipcBoundaries`, `noPaperFallbackGuard`), `headerChromeHeightPx <= 56`, `composerToolbarRowCount === 1` |
| **750** — Live Orchestrator Observability (Local + Remote Axis) & Chaos E2E Gate | `[SEQUENTIAL]` (owns `VOX_E2E_PORT` + ephemeral daemon socket `CDX-05`) | `vox-orchestrator/src/orchestrator/core/mod.rs`, `vox-orchestrator-mcp/src/http_gateway/**`, `vox-gui/src/{commands/orchestrator.rs,remote/manifest.rs}`, `contracts/gui/command-backends.v1.yaml`, `mapAgentEvent.ts`, `e2e/lib/tauriMock*.ts`, new `e2e/axis-chat-ddd-isolation.spec.ts` | Live 2-repo daemon MCP chaos test, stateful Playwright multi-tab/multi-repo + Remote Axis (`remote-gate-mesh-console.json` intact), `vox ci gui-tour-parity --write-fingerprint`, `vox ci gui-vuv-sync --check`, `vox ci pre-push` |

## Per-Phase Observable Success Criteria

### Phase 745: DDD Disproof Harness & Multi-Repo Security Confinement (`SEC-DDD-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Lock failing-first disproof tests, user-scoped `ProjectCapsuleStore` (`VOX_HOME` parity), authenticated `CallerOrigin` `PolicyGrant` capsule gating, and TOCTOU-safe path/option confinement across all edit/plan/git tools.
**Depends on:** None
**Requirements:** `SEC-DDD-01`, `SEC-DDD-02`, `SEC-DDD-03`, `SEC-DDD-04`, `SEC-DDD-05`
**Success Criteria:**
1. `ProjectCapsuleStore::for_user_projects_dir` persists capsules at `<dot_vox_user_dir>/projects/<slug>.json` honoring `VOX_HOME` in both `vox-gui` and spawned `vox-orchestrator-d`.
2. Unauthenticated/external MCP and in-process LLM tool-loop calls attempting `vox_project_capsule_upsert`/`archive` are refused unless authenticated as `CallerOrigin::HumanLocalTauri | HumanRemoteOperator` or explicitly human-approved (`CDX-01`).
3. `vox_apply_structured_edit`, `workspace_path` new-file writes, `vox_plan` (`write_to_disk`), and `git_diff`/`git_blame` fail closed on traversal, symlink/TOCTOU swaps (`CDX-03`), `CapsuleRepoMode::ReadOnly`, `dry_run: true`, `mode == "plan"`, and `-`-prefixed git options.
4. RED -> GREEN disproof suites compile and pass with zero unauthorized crate edges.

### Phase 746: Per-Turn Multi-Repo Execution, Scoped Locks/Caches & PTY Isolation (`REPO-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Enforce central dispatch `EffectiveRepoContext` across chat/plan/task/jj/file tools, partition locks/caches/transcripts by `(project_id, repository_id)`, and eliminate cross-tab PTY hijacking & global repo-file races.
**Depends on:** Phase 745
**Requirements:** `REPO-01`, `REPO-02`, `REPO-03`, `REPO-04`, `REPO-05`
**Success Criteria:**
1. Two simultaneous Project Tabs bound to separate disk repos (Repo A and Repo B) run chat turns, file edits, searches, diffs, and `jj` probes concurrently with zero cross-repo path escapes or collisions.
2. Static/unit dispatch audit verifies repo-sensitive MCP tools resolve `EffectiveRepoContext` rather than singleton `ServerState.repository.root` (`CDX-02`).
3. Editing `src/lib.rs` in Repo A does not trigger lock conflict on `src/lib.rs` in Repo B; alternating repos never leak `read_tool_memo`, `mention_path_cache`, or `KB_REINDEX_LOCK`.
4. Agent shell calls in Tab B never attach to Tab A's live PTY; `RepoSwitcherPill` never overwrites a global `.vox/active-repository.json`.

### Phase 747: Unified Persistent Task Management (`TASK-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Ship `vox_hopper_rename` and missing task/plan lifecycle RPCs in one atomic catalog wave, unify origin-qualified task handles (`hopper:`/`orch:`/`plan:`), keep completed/cancelled items toggleable, and wire live `<task_ledger_delta>` turn sync.
**Depends on:** Phase 745
**Requirements:** `TASK-01`, `TASK-02`, `TASK-03`, `TASK-04`, `TASK-05`
**Success Criteria:**
1. `vox_hopper_rename`, `vox_hopper_reopen`, `vox_plan_node_status`, and `vox_plan_node_delete` round-trip against the real daemon and match `catalog.v1.yaml` / `operations-sync`.
2. Creating, renaming, reprioritizing, toggling done/reopened, splitting, and cancelling tasks in `ChatExecutionRail`, `PlanPanel`, `TaskCockpit`, and `TasksView` use real origin-qualified IDs and surface backend errors visibly.
3. Completed and cancelled tasks remain viewable via filter toggle, linked Hopper/Orchestrator items never duplicate, and `TasksView` renders real session titles.
4. Human task edits emit `<task_ledger_delta>` into the next `chat_turn` and acknowledge cleanly on reply.

### Phase 748: Strict Project-Tab State Isolation & Session Scoping (`TAB-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Lift `ProjectTabProvider` above `App`, auto-seed default editable tab when empty, partition sessions/drafts/ledgers/pins/compaction/posture/terminal bridges and backend `active_skill_id` per `(project_id, session_id)`, fix `{ id, label, kind, value, scope }` pin retrieval, and correlate background runs without bleed.
**Depends on:** Phase 746, Phase 747
**Requirements:** `TAB-01`, `TAB-02`, `TAB-03`, `TAB-04`, `TAB-05`
**Success Criteria:**
1. Switching tabs switches isolated `activeSessionId`, project-filtered `chatSessions`, target repo, drafts, chips, `activeSkill` (including backend dispatch `active_skill_id`, `CDX-04`), `taskLedgerSync`, `PlanPanel`, `taskStickyRegistry`, and `terminalBridge`.
2. User context pins reach Rust retrieval via `{ id, label, kind, value, scope }`, and switching to a pin-less session clears the UI pin list cleanly.
3. Compaction strategy, session posture (`samplingTemp`, `groundingFloor`), and `steerChatQueue` persist strictly per `session_id` without overwriting global defaults.
4. Background tasks and `/spawn` turns stay attached to their originating tab/session, clear `agentToTask` on termination, and reconcile on `hydrate`.

### Phase 749: "Everything Visible & Editable" Chat/Tab UX & VUV Guard Compliance (`VIS-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Ship full Project Tab CRUD, compact `ProjectRepoPopover` multi-repo switcher, inline editors for instructions/pins/posture/tasks, and real audit/verification receipts within `<= 56px` header, single-row composer, and all Vitest/Axe/theme guards.
**Depends on:** Phase 748
**Requirements:** `VIS-01`, `VIS-02`, `VIS-03`, `VIS-04`, `VIS-05`
**Success Criteria:**
1. Users can create (`+ New Project`), rename, change tier, archive/unarchive tabs, and CRUD `1..N` repo bindings, `scoped_instructions`, and `pinned_kb_shards` inline without nested interactive ARIA defects.
2. Active target repo, session title, pins, compaction strategy, posture, plan steps, and all task fields are visibly displayed and inline-editable with persisted feedback.
3. `compaction_audit` and `posture_audit` render live in `ChatExecutionRail`; all hardcoded fake verification strings/SVG are removed.
4. Header height (`<= 56px`), single-row composer (`=== 1`), `arcane` + `slate`/`void` tokens, typography (`>= 11px`), and all static Vitest guards pass.

### Phase 750: Live Orchestrator Observability (Local + Remote Axis) & Chaos E2E Gate (`OBS-01..05`) — **Complete** (`2026-12-30`)
**Goal:** Stream live sync/async tool calls, attributed agents, real Pity-Timer & file-lock holders, reconnect replay, and Remote Axis parity; prove via concurrent 2-repo chaos tests, stateful Playwright E2E/CV Flywheel (`VOX_E2E_PORT`), `gui-tour-parity`, and `pre-push`.
**Depends on:** Phase 746, Phase 747, Phase 749
**Requirements:** `OBS-01`, `OBS-02`, `OBS-03`, `OBS-04`, `OBS-05`
**Success Criteria:**
1. Sync and background turns stream live tool-call start/end and sub-agent events into Chat with `project_id`/`repository_id`/`session_id`/`task_id` attribution.
2. Real `PityDispatcher` queue breakdowns and both `FileLockManager` file locks + resource lock holders are inspectable and controllable (pause/resume/cancel/reprioritize/doubt/verify/approve) from Chat.
3. Daemon reconnect `replay_frame_value` replays cleanly without `"UNKNOWN"` rows, duplicate keys, or 90s stranded bubbles.
4. Remote Axis supports Chat (preserving `remote-gate-mesh-console.json`), live `/v1/ws` status/event streams, gateway allowlisted Axis tools, and authenticated human HITL approval resolution.
5. Stateful Playwright E2E + CV Flywheel (using `VOX_E2E_PORT` and ephemeral daemon sockets, `CDX-05`) and real 2-repo chaos tests pass alongside `vox ci gui-tour-parity --write-fingerprint` and `vox ci pre-push`.

## Operational & Hygiene Rules

- **No shared-tree git mutations during subagent drives:** Execution agents never run `git add`/`commit`/`checkout`/`stash`/`reset`.
- **Evidence asset rule:** Scratch Playwright screenshots go to `<Artifact Directory Path>/cv-flywheel/` (never commit PNGs outside `crates/vox-gui/ui/artifacts/cv-flywheel/**`).
- **Single post-wave fingerprint update:** Run `vox ci gui-tour-parity --write-fingerprint` once after merging UI waves, never in parallel subagents.
- **`BLOCKED_EXTERNAL` rule:** If a live external LLM provider or remote host is unreachable during verification, record `BLOCKED_EXTERNAL` honestly in the phase verification report instead of substituting mocks or hardcoded green flags.
