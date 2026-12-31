# Roadmap — Milestone `v13.3`

**Milestone:** Vox Axis Deep Observability, Real Task/Sub-Agent Execution & Zero-Paper Full-Stack Proof  
**Workstream:** `axis-deep-observability-reality-v133`  
**Phase Range:** `757–764` (`8` phases, `48/48` requirements mapped, deconflicted from `v13.0` `735–744`, `v13.1` `745–750`, and `v13.2` `751–756`)  
**Target Isolation Slug:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=axis-deep-observability-reality-v133`  
**DDD Audit:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md) | **Requirements:** [`REQUIREMENTS.md`](REQUIREMENTS.md)

## Phase Dependency DAG

- `757` (`[SEQUENTIAL]` baseline seam & guard lock) -> unlocks `758`, `761`, and `762` (coordinate `catalog.v1.yaml` / `dispatch.rs` catalog additions atomically or sequentially; crate/UI implementation slices are `[PARALLEL-SAFE]`)
- `758` -> unlocks `759` (`TasksView` + `TaskInspectorDrawer` + `TaskDiffDialog`) and `760` (`SubAgents` + `Concilium` worktree batch execution) (`759` and `760` are `[PARALLEL-SAFE]` across disjoint `Tasks/` vs `SubAgents/`/`Concilium/` directories; coordinate `ChatExecutionRail.tsx` integration sequentially)
- `759` + `760` + `761` + `762` -> unlock `763` (scoped `Approvals`, `Activity`, `Runs`, `Flow` + unified cross-surface deep links + Remote Axis gateway parity)
- `763` -> unlocks `764` (`[SEQUENTIAL]` Zero-Mock Live-Daemon Playwright E2E + 2-Repo Agent-Loop Chaos + Fresh-Context Adversarial DDD Audit + SSOT/Tour Parity Close-Out)

## Antigravity Parallel / Sequential Wave Topology

| Phase | Mode | Disjoint Primary Ownership | Exit Gate / Key Guards |
|---|---|---|---|
| **757** — Residual Seam Closure, Transcript Edit/Branch & Terminal Isolation | `[SEQUENTIAL]` | `ChatTranscript.tsx`, `t3Wave3ChatSessionRpc.ts`, `terminalBridge.ts`, `ChatTurnEventRow.tsx`, `Console/`, `P2-8..P2-15` files, new static UI guard test | Targeted Vitest + `typecheck` + static guard rejecting `.catch(() => {})`, `'default'` session fallbacks, and unscoped `publishTerminalSnapshot` |
| **758** — Live Hopper-to-AgentFleet Execution & Task Lifecycle | `[PARALLEL-SAFE]` w/ `761`/`762` (serialize `catalog.v1.yaml` / `dispatch.rs`) | `vox-orchestrator/src/{hopper/**,runtime.rs,orchestrator/**,orch_daemon/**}`, `vox-orchestrator-mcp/src/{server_state.rs,gui_ops/orchestrator.rs}`, `contracts/operations/catalog.v1.yaml` | Single shared `hopper()`, `vox_hopper_dispatch`, `AgentFleet` lifecycle sync, `vox_task_{complete,retry,edit_spec}`, `EffectiveRepoContext`, `queue_reason`, `operations-sync` |
| **759** — Deep Unified Task Workbench & Per-Task Live Inspector | `[PARALLEL-SAFE]` w/ `760` (serialize `ChatExecutionRail.tsx`) | `Tasks/{TasksView,TaskComposer,tasksHelpers}.tsx`, new `TaskInspectorDrawer.tsx`, `Chat/TaskDiffDialog.tsx` | `useProjectTabs()` scoping, Plan DAG merge, inline edit, live task timeline, inline blocking approval, multi-file `vox_task_diff` viewer |
| **760** — Zero-Paper Sub-Agents, Worktree/JJ Isolation & Concilium Control | `[PARALLEL-SAFE]` w/ `759` (serialize `ChatExecutionRail.tsx`) | `SubAgents/{SubAgentsView,ParallelBatchConfirm,SubAgentTree}.tsx`, `Concilium/{ConciliumView,LiveAgentLens}.tsx`, `vox-orchestrator-mcp` `vox_subagent_batch_spawn`, `orch_daemon` steer/pause/resume/cancel | Zero `demoChildren` / mock fallbacks, real worktree/JJ batch spawn + lifecycle tracking, repo-scoped views, live prompt/tool/diff lens, inline `delegation_spawned` expansion |
| **761** — Deep Turn Trace, Tool I/O Inspector & Execution Receipts | `[PARALLEL-SAFE]` w/ `758`/`762` (serialize `catalog.v1.yaml` / `dispatch.rs`) | `agent_loop`, `turn_event_for_result`, `mapAgentEvent.ts`, `TurnTrace.tsx`, `ChatTurnEventRow.tsx`, `TurnProvenancePill.tsx`, `ProvenanceHoverPopover.tsx` | Clavis-redacted bounded tool I/O & `duration_ms` persistence, expandable Tool Call Inspector, in-flight tool timer, full provenance, expandable `receipt_claims` |
| **762** — Transparent & Editable Prompt Envelope & Compaction Inspector | `[PARALLEL-SAFE]` w/ `758`/`761` (serialize `catalog.v1.yaml` / `dispatch.rs`) | `preamble_and_retrieval.rs`, `compaction_condense.rs`, `ContextWindowMeter.tsx`, `ChatExecutionRail.tsx` (`Turn Audit`), new envelope inspector UI | `vox_chat_preview_context_envelope`, `context_envelope_receipt`, inline-editable slots, `vox_chat_compaction_{get,set}`, memory/KB pin/edit/exclude, VUV/LOC budgets |
| **763** — Scoped & Actionable Orchestration Surfaces & Cross-Entity Deep Links | `[SEQUENTIAL]` | `Approvals/ApprovalsView.tsx`, `Activity/ActivitySurface.tsx`, `Runs/RunsView.tsx`, `Flow/AgentFlow.tsx`, `http_gateway/**`, navigation helper | Per-project `permission_mode` in `VoxDb`, repo-scoped allowlist + revocation, structured `Activity` `cost_usd`, step-level `Runs` + Cancel/Retry, typed `vox_workflow_*`, deep links, `remote-gate-mesh-console.json` intact |
| **764** — Zero-Mock Live-Daemon Playwright E2E, 2-Repo Agent-Loop Chaos & Adversarial Close-Out | `[SEQUENTIAL]` (owns `VOX_E2E_PORT` + ephemeral daemon socket) | `vox-actor-runtime` scripted test provider, `vox-orchestrator-mcp/tests/`, `e2e/live-daemon/`, `e2e/axis-deep-observability-live.spec.ts` | Scripted zero-egress LLM provider, 2-repo full agent-loop + `AgentFleet` chaos suite, live Rust daemon Chromium E2E across reload & restart, fresh-context DDD audit (`0 Critical/Warning`), full CI/SSOT/tour gates |

## Per-Phase Observable Success Criteria

### Phase 757: Residual Seam Closure, Transcript Edit/Branch & Terminal Isolation (`SEAM-01..06`)
**Goal:** Close every residual `v13.1` seam across `ChatTranscript`, `t3Wave3ChatSessionRpc`, `terminalBridge`, and Pass-2 deferred notes (`P2-8..P2-15`), locked by a static UI swallow/fallback guard.  
**Depends on:** None  
**Requirements:** `SEAM-01`, `SEAM-02`, `SEAM-03`, `SEAM-04`, `SEAM-05`, `SEAM-06`  
**Success Criteria:**
1. Editing a message in-place or regenerating/rewinding/forking/compacting rejects empty `sessionId`, rolls back optimistic UI state with a visible toast on RPC failure, and persists across tab switch and reload.
2. `vox_chat_regenerate` and edit/branch calls forward `(project_id, repository_id, repo_root)` and support both **Edit in Place** (`edit_history`) and **Edit & Regenerate from Here** on user turns.
3. `publishTerminalSnapshot(projectId, patch)` prevents late async terminal polls from Tab A from mutating Tab B's terminal state.
4. All 8 Pass-2 `v13.1` notes (`P2-8..P2-15`) pass regression tests, and the new static UI guard fails on injected `.catch(() => {})`, `'default'` session fallbacks, or unscoped `publishTerminalSnapshot` calls.

### Phase 758: Live Hopper-to-AgentFleet Execution & Task Lifecycle (`TASK-EXEC-01..06`)
**Goal:** Replace inert SQLite Hopper inserts with a single shared runtime handle, explicit backlog-to-`AgentFleet` promotion, bidirectional lifecycle sync, full `orchestrator` task CRUD, strict `EffectiveRepoContext` execution, and structured `queue_reason` codes.  
**Depends on:** Phase 757  
**Requirements:** `TASK-EXEC-01`, `TASK-EXEC-02`, `TASK-EXEC-03`, `TASK-EXEC-04`, `TASK-EXEC-05`, `TASK-EXEC-06`  
**Success Criteria:**
1. `ServerState` and `gui_ops::orchestrator` share `state.orchestrator.hopper()` with zero throwaway `sqlite_hopper(state, db)` wrappers.
2. Submitting with `dispatch_mode: "run_now"` or calling `vox_hopper_dispatch` creates a live `AgentTask`, persists `orch_task_id`, and executes through `AgentFleet` without daemon restart.
3. `AgentFleet` transitions sync back into `hopper_inbox.state`, emit `vox://tasks-changed` + `/v1/ws` `agent-events`, enforce `(project_id, repository_id, repo_root)` `ReadOnly` rules, and expose structured `queue_reason` codes.
4. `vox_task_complete`, `vox_task_retry`, and `vox_task_edit_spec` land atomically in `catalog.v1.yaml` + `operations-sync`.

### Phase 759: Deep Unified Task Workbench & Per-Task Live Inspector (`TASK-OBS-01..06`)
**Goal:** Bring `TasksView`, `TaskInspectorDrawer`, and `TaskDiffDialog` to full project/repo-scoped, Plan-DAG-unified parity with live execution timelines, inline blocking approvals, and multi-file repo diffs.  
**Depends on:** Phase 758  
**Requirements:** `TASK-OBS-01`, `TASK-OBS-02`, `TASK-OBS-03`, `TASK-OBS-04`, `TASK-OBS-05`, `TASK-OBS-06`  
**Success Criteria:**
1. `TasksView` filters by `Active Project` / `Active Repo` / `All Projects`, session, and origin (`hopper | orchestrator | plan`), merges Plan DAG nodes, and defaults `TaskComposer` to active scope with `Backlog` vs `Run Now`.
2. Clicking any task across `TasksView`, `ChatExecutionRail`, `TaskCockpit`, or `PlanPanel` opens `TaskInspectorDrawer` with editable specs, linked IDs, live tool/lock/cost timeline, and `Dispatch Now / Pause / Resume / Retry / Split / Cancel` controls.
3. Blocked tasks expose exact `PendingApproval` payloads inline with working `Approve` / `Reject` actions.
4. `TaskDiffDialog` renders repo-scoped multi-file unified diff hunks and `+added/-deleted` counts from `vox_task_diff`.

### Phase 760: Zero-Paper Sub-Agents, Worktree/JJ Isolation & Concilium Control (`SUBAGENT-01..06`)
**Goal:** Eliminate hardcoded `demoChildren` and mock catch fallbacks, ship real worktree/JJ-isolated `vox_subagent_batch_spawn`, scope sub-agent/Concilium surfaces by project/repo/session, wire real operator controls, and expand `delegation_spawned` rows inline in Chat.  
**Depends on:** Phase 758  
**Requirements:** `SUBAGENT-01`, `SUBAGENT-02`, `SUBAGENT-03`, `SUBAGENT-04`, `SUBAGENT-05`, `SUBAGENT-06`  
**Success Criteria:**
1. `SubAgentsView` renders zero `demoChildren`, and `ConciliumView` rolls back and surfaces real errors when backend pilot actions fail.
2. `ParallelBatchConfirm` (`>= 11px` fonts) invokes `vox_subagent_batch_spawn`, creating real isolated git worktrees / JJ workspaces and reporting real child lifecycles.
3. Selecting any sub-agent shows delegated prompt, repo/worktree path, live tool calls, cost burn, modified files, and diff preview, with working `Pause / Resume / Steer / Cancel / Inspect Worktree Diff` controls.
4. `delegation_spawned` entries in `TurnTrace` expand inline and link directly into `SubAgentsView` with focus preserved.

### Phase 761: Deep Turn Trace, Tool I/O Inspector & Execution Receipts (`TURN-OBS-01..06`)
**Goal:** Replace opaque 1-line tool/claim chips with Clavis-redacted, DB-persisted, live-streaming structured tool I/O, full routing/token/latency provenance, and expandable claim-by-claim grounding verdicts.  
**Depends on:** Phase 757  
**Requirements:** `TURN-OBS-01`, `TURN-OBS-02`, `TURN-OBS-03`, `TURN-OBS-04`, `TURN-OBS-05`, `TURN-OBS-06`  
**Success Criteria:**
1. Backend tool receipts persist Clavis-redacted bounded `args_preview_json`, `result_preview_json` / `error_text`, `duration_ms`, `project_id`, `repository_id`, `repo_root`, and `file_paths`.
2. In-flight tool calls animate live with elapsed timers and transition seamlessly into expandable Tool Call Inspectors with `Open File` / `View Diff` / `Open in Console` actions.
3. `TurnProvenancePill` / `ProvenanceHoverPopover` display verified model/provider/tier/reason, cached & uncached tokens, `cost_usd`, phase latency breakdown, and `EffectiveRepoContext`.
4. `receipt_claims` expand per claim with verdict and receipt/citation links, persisting cleanly across reloads and Remote Axis.

### Phase 762: Transparent & Editable Prompt Envelope & Compaction Inspector (`PROMPT-OBS-01..06`)
**Goal:** Expose the exact Clavis-redacted assembled prompt envelope (pre-send draft and historical turns) with inline editors for every user-governed slot, editable/triggerable rolling compaction summaries, and controllable memory/KB passages within all UI/LOC budgets.  
**Depends on:** Phase 757  
**Requirements:** `PROMPT-OBS-01`, `PROMPT-OBS-02`, `PROMPT-OBS-03`, `PROMPT-OBS-04`, `PROMPT-OBS-05`, `PROMPT-OBS-06`  
**Success Criteria:**
1. `vox_chat_preview_context_envelope` and per-turn `context_envelope_receipt` expose all prompt sections and token/char budgets without leaking secrets.
2. Users inspect live draft and historical envelopes from `ContextWindowMeter` and `Turn Audit` and inline-edit `scoped_instructions`, skills, pins, `@file` chips, prompt overlay, and `<task_ledger_delta>`.
3. Rolling compaction summary text can be read, edited, reset, or manually triggered (`Compact Now`) via `vox_chat_compaction_{get,set}`.
4. Injected memory facts and KB passages support inline `Pin`, `Edit Fact`, and `Exclude from Session`, while honoring `headerChromeHeightPx <= 56`, `composerToolbarRowCount === 1`, `>= 11px` fonts, and LOC limits.

### Phase 763: Scoped & Actionable Orchestration Surfaces & Cross-Entity Deep Links (`ORCH-SURF-01..06`)
**Goal:** Scope `Approvals`, `Activity`, `Runs`, and `Flow` by `(project_id, repository_id, session_id, task_id)`, replace raw CLI dumps and regex cost parsing with typed RPCs, ship cross-surface deep links, and preserve Remote Axis gateway parity.  
**Depends on:** Phases 759, 760, 761, 762  
**Requirements:** `ORCH-SURF-01`, `ORCH-SURF-02`, `ORCH-SURF-03`, `ORCH-SURF-04`, `ORCH-SURF-05`, `ORCH-SURF-06`  
**Success Criteria:**
1. `ApprovalsView` persists permission mode per project in `VoxDb` (no global `localStorage` bleed), enforces revocable `(project_id, repository_id, tool)` allowlists, and shows attribution + args + write-diff previews.
2. `ActivitySurface` filters structured scope columns and numeric `cost_usd` with expandable `detail_json`; `RunsView` adds step-by-step timelines + `Cancel Run` / `Retry Failed Run`.
3. `AgentFlow` Durable Workflows uses typed `vox_workflow_{list,inspect,signal,drain}` RPCs scoped to `EffectiveRepoContext`.
4. `navigateToOrchestrationEntity` deep-links across all 8 surfaces, and Remote Axis exposes all new operations with authenticated `CallerOrigin`, `WsScopeFilter` parity, and byte-intact `remote-gate-mesh-console.json`.

### Phase 764: Zero-Mock Live-Daemon Playwright E2E, 2-Repo Agent-Loop Chaos & Adversarial Close-Out (`PROOF-LIVE-01..06`)
**Goal:** Prove every `v13.3` claim end-to-end against real SQLite `VoxDb`, two real `.git` repos, a deterministic scripted LLM provider, and a real Chromium browser talking to a spawned Rust daemon over HTTP + `/v1/ws` — closed by fresh-context adversarial DDD review and all workspace CI/SSOT gates.  
**Depends on:** Phase 763  
**Requirements:** `PROOF-LIVE-01`, `PROOF-LIVE-02`, `PROOF-LIVE-03`, `PROOF-LIVE-04`, `PROOF-LIVE-05`, `PROOF-LIVE-06`  
**Success Criteria:**
1. Deterministic scripted multi-turn LLM provider drives tool calls, sub-agent delegation, and HITL parks with zero external network or paid LLM egress.
2. Concurrent 2-repo Rust chaos test executes real `vox_chat_message` `agent_loop`, Hopper->`AgentFleet` dispatches, worktree sub-agents, PTY blocks, and HITL approvals against file-backed SQLite with zero cross-repo bleed.
3. Zero-mock Playwright harness spawns the real Rust daemon (`VOX_E2E_PORT` + isolated `VOX_HOME` + 2 `.git` repos), and `e2e/axis-deep-observability-live.spec.ts` passes across browser reload and daemon restart.
4. Fresh-context read-only Adversarial DDD Audit + `/gsd-code-review --fix` report `0 Critical`, `0 Warning`, and `0` paper-code findings, and all `vox ci` parity/edge/secret/tour gates exit `0`.

## Operational & Hygiene Rules

- **Milestone Status:** **SEALED (`8/8` phases verified, `48/48` requirements checked, 6 minor non-blocking follow-up notes documented in `REQUIREMENTS.md`).** See [`v13.3-MILESTONE-AUDIT.md`](v13.3-MILESTONE-AUDIT.md) and [`v13.3-SHIP-PR.md`](v13.3-SHIP-PR.md).
- **No shared-tree git mutations during subagent drives:** Execution agents never run `git add`/`commit`/`checkout`/`stash`/`reset`.
- **Evidence asset rule:** Scratch Playwright screenshots go to `<Artifact Directory Path>/cv-flywheel/` (never commit PNGs outside `crates/vox-gui/ui/artifacts/cv-flywheel/**`).
- **Single post-wave fingerprint update:** Run `vox ci gui-tour-parity --write-fingerprint` once after merging UI waves, never in parallel subagents.
- **`BLOCKED_EXTERNAL` rule:** Record external outages honestly instead of substituting mocks or hardcoded green flags.
