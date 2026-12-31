# Requirements — Milestone `v13.3`

**Milestone:** Vox Axis Deep Observability, Real Task/Sub-Agent Execution & Zero-Paper Full-Stack Proof  
**Workstream:** `axis-deep-observability-reality-v133` (`Phases 757–764`, deconflicted from `v13.0` `735–744`, `v13.1` `745–750`, and `v13.2` `751–756`)  
**DDD Audit:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md) | **Roadmap:** [`ROADMAP.md`](ROADMAP.md)

## Residual Seam Closure, Transcript Edit/Branch & Terminal Isolation (`SEAM-01..06`)

- [x] **SEAM-01**: In-place transcript message edit (`ChatTranscript.tsx` / `vox_chat_edit_message_in_place`) validates non-empty `sessionId`, rolls back optimistic `editedText` + `[Edited]` badge on backend failure, surfaces errors via `sanitizeErrorForToast`, and persists edits across tab switch and `hydrate` reload.
- [x] **SEAM-02**: `regenerateChatTurn`, `chatRewindToTurn`, `chatForkFromTurn`, and `compactChatUpTo` remove `.catch(() => {})` and `'default'` session fallbacks, thread `(project_id, repository_id, repo_root)` into `EffectiveRepoContext`, and reconcile `sessionChatStore` deterministically.
- [x] **SEAM-03**: Users can choose **Edit in Place** (non-destructive edit with persisted `edit_history` metadata) or **Edit & Regenerate from Here** (truncates downstream turns and re-runs `vox_chat_message` under active `EffectiveRepoContext`) on user turns in `ChatTranscript.tsx`.
- [x] **SEAM-04**: `terminalBridge.ts` scopes `publishTerminalSnapshot(projectId, patch)` and `getTerminalBridgeState(projectId?)` explicitly by `projectId`, updating `ChatTranscript.tsx`, `ChatTurnEventRow.tsx`, and `Console` callers so late async terminal polls never leak across Project Tabs.
- [x] **SEAM-05**: All 8 Pass-2 `v13.1` review notes (`P2-8..P2-15`) are resolved and regression-tested.
- [x] **SEAM-06**: Static UI guard test rejects new `.catch(() => {})` swallows, `sessionId ?? 'default'` fallbacks, and unscoped `publishTerminalSnapshot` calls across Chat, Tasks, SubAgents, Concilium, Approvals, Activity, Runs, and Flow surfaces.

## Live Hopper-to-AgentFleet Execution & Task Lifecycle (`TASK-EXEC-01..06`)

- [x] **TASK-EXEC-01**: `ServerState` and `gui_ops::orchestrator` use the single shared `state.orchestrator.hopper()` instance (removing per-call throwaway `sqlite_hopper(state, db)` wrappers) so Hopper mutations, `event_bus`, and `Orchestrator` share one runtime handle.
- [x] **TASK-EXEC-02**: `vox_hopper_submit` supports explicit `dispatch_mode: "backlog" | "run_now"` and `vox_hopper_dispatch` promotes any backlog `hopper:<item_id>` into a live `Orchestrator::submit_task` (`AgentTask`), persisting `hopper_inbox.orch_task_id` atomically.
- [x] **TASK-EXEC-03**: `Orchestrator` / `AgentFleet` (`AiTaskProcessor`) synchronizes `AgentTask` lifecycle transitions (`queued -> in_progress -> blocked -> completed | failed | cancelled`) back to linked `hopper_inbox.state` in SQLite and emits `vox://tasks-changed` + `/v1/ws` `agent-events`.
- [x] **TASK-EXEC-04**: `orchestrator`-origin tasks gain full lifecycle RPCs (`vox_task_complete`, `vox_task_retry`, `vox_task_edit_spec` covering `description`, `repository_id`, `priority`, `write_files`, `read_files`, `depends_on`) in one atomic `catalog.v1.yaml` + `operations-sync` wave.
- [x] **TASK-EXEC-05**: `AgentFleet` executes every `AgentTask` under its persisted `(project_id, repository_id, repo_root)` `EffectiveRepoContext`, failing closed if the binding is missing or violates `CapsuleRepoMode::ReadOnly` on write operations.
- [x] **TASK-EXEC-06**: `TaskRowDto` and `HopperTaskDto` expose structured `queue_reason` codes (`running`, `waiting_on_dependency`, `waiting_on_file_lock`, `waiting_on_approval`, `agent_paused`, `backlog_not_dispatched`, `no_fleet_worker`, `budget_capped`) explaining exact execution status.

## Deep Unified Task Workbench & Per-Task Live Inspector (`TASK-OBS-01..06`)

- [x] **TASK-OBS-01**: `TasksView.tsx` binds to `useProjectTabs()` with visible `Active Project` / `Active Repo` / `All Projects`, session, and origin (`hopper | orchestrator | plan`) filters; `TaskComposer` defaults to active `(project_id, repository_id, session_id)` with inline target-repo `<VoxSelect>` and `Backlog` vs `Run Now` toggle.
- [x] **TASK-OBS-02**: `TasksView.tsx` (`tasksHelpers.ts`) merges Plan DAG (`plan:`) nodes alongside deduplicated `hopper:` and `orch:` rows and supports inline title, status, priority, and target-repo editing with parity against `ChatExecutionRail`.
- [x] **TASK-OBS-03**: Clicking any task in `TasksView`, `ChatExecutionRail`, `TaskCockpit`, or `PlanPanel` opens `TaskInspectorDrawer.tsx` to view and inline-edit full description/prompt, linked handles (`hopper_id` <-> `orch_task_id` <-> `session_id`), `project_id`/`repository_id`, priority, `depends_on` edges, and `write_files`/`read_files`.
- [x] **TASK-OBS-04**: `TaskInspectorDrawer.tsx` streams the task's live execution timeline: assigned `agent_id` + child sub-agents, ordered expandable tool calls, runtime & token/cost burn, held/waited file & resource locks, and `queue_reason` + `Dispatch Now / Pause / Resume / Retry / Split / Cancel` controls.
- [x] **TASK-OBS-05**: Blocked tasks (`waiting_on_approval`) render the exact blocking `PendingApproval` payload (tool, JSON args, risk class, diff preview) inline in `TaskInspectorDrawer` and via clickable badges in `TasksView` / `ChatExecutionRail` with direct `Approve` / `Reject` actions.
- [x] **TASK-OBS-06**: `TaskDiffDialog.tsx` upgrades to a multi-file, `(project_id, repository_id, task_id)`-scoped unified diff viewer (`vox_task_diff`) showing per-file hunks and `+added/-deleted` counts from `TasksView`, `TaskInspectorDrawer`, and `ChatExecutionRail`.

## Zero-Paper Sub-Agents, Worktree/JJ Isolation & Concilium Control (`SUBAGENT-01..06`)

- [x] **SUBAGENT-01**: Remove hardcoded `demoChildren` from `SubAgentsView.tsx` and fake catch-block optimistic lane updates (`// Offline / mock fallback`) from `ConciliumView.tsx`, surfacing real errors via `sanitizeErrorForToast` with rollback.
- [x] **SUBAGENT-02**: `ParallelBatchConfirm.tsx` (`>= 11px` fonts, scoped by `(project_id, repository_id, session_id)`) calls a real backend batch spawner (`vox_subagent_batch_spawn`) that provisions/validates isolated git worktrees or JJ workspaces under `EffectiveRepoContext`, links child `AgentId`/`TaskId`s, and tracks real `pending -> spawning -> running -> succeeded | failed | cancelled` lifecycles.
- [x] **SUBAGENT-03**: `SubAgentsView`, `ConciliumView`, and `SubAgentTree` filter by `(project_id, repository_id, session_id)` (`Active Project` / `All Projects` toggle) and display attributed repo + worktree/branch badges on every node and swimlane.
- [x] **SUBAGENT-04**: Selecting any sub-agent in `SubAgentsView`, `ConciliumView` (`LiveAgentLens`), or `ChatExecutionRail` displays its exact delegated prompt, bound `repository_id` & worktree path, live tool-call stream, token/cost burn, modified files, and worktree diff preview.
- [x] **SUBAGENT-05**: Sub-agents support real end-to-end operator controls (`Pause`, `Resume`, `Steer / Inject Guidance`, `Cancel`, `Inspect Worktree Diff`) backed by `orch_daemon` handlers with persisted audit events.
- [x] **SUBAGENT-06**: `delegation_spawned` rows in `TurnTrace.tsx` / `ChatTurnEventRow.tsx` expand inline to show live sub-agent status/prompt/tool-calls/output and offer 1-click `Open in Sub-Agents` focus navigation.

## Deep Turn Trace, Tool I/O Inspector & Execution Receipts (`TURN-OBS-01..06`)

- [x] **TURN-OBS-01**: Backend tool execution (`agent_loop`, `turn_event_for_result`, `mapAgentEvent.ts`) emits and persists Clavis-redacted, size-bounded `args_preview_json`, `result_preview_json` / `error_text`, `duration_ms`, `project_id`, `repository_id`, `repo_root`, and `file_paths`.
- [x] **TURN-OBS-02**: Clicking any `tool_receipt` in `TurnTrace.tsx` / `ChatTurnEventRow.tsx` expands a structured **Tool Call Inspector** showing tool name, verification status, elapsed `ms`, `repository_id`, formatted JSON args, structured output/error, and `Open File` / `View Diff` / `Open in Console` actions.
- [x] **TURN-OBS-03**: In-flight tool calls render live in `TurnTrace.tsx` during active turns (`tool_call_started` spinner + elapsed timer + target repo/path -> seamless transition to settled `tool_receipt`).
- [x] **TURN-OBS-04**: `TurnProvenancePill.tsx` and `ProvenanceHoverPopover.tsx` display complete server-verified provenance: model & provider, routing tier/reason, `tokens_in`/`tokens_out`/cached tokens, `cost_usd`, phase latency breakdown (retrieval vs inference vs tools), and `EffectiveRepoContext`.
- [x] **TURN-OBS-05**: `receipt_claims` and grounding flags expand inline to show per-claim verdict (`valid | unverified | fabricated`), claim text, and supporting receipt/citation IDs.
- [x] **TURN-OBS-06**: Full `TurnEventDto[]` tool I/O and provenance payloads persist in `VoxDb` conversation message metadata and hydrate identically across tab switches, app restarts, and Remote Axis HTTP/WS sessions.

## Transparent & Editable Prompt Envelope & Compaction Inspector (`PROMPT-OBS-01..06`)

- [x] **PROMPT-OBS-01**: Backend `vox_chat_preview_context_envelope` RPC + persisted per-turn `context_envelope_receipt` expose Clavis-redacted assembled prompt sections (system rider, `scoped_instructions`, active skill bodies, pinned KB shards, `@file`/`@terminal` slices, `<task_ledger_delta>`, injected memory facts, compacted summary, message window) with per-section token/char counts.
- [x] **PROMPT-OBS-02**: Users can open the **Context & Prompt Envelope Inspector** from Chat composer (`ContextWindowMeter`) and `ChatExecutionRail` (`Turn Audit`) to inspect both the live pre-send draft envelope and any historical assistant turn's exact envelope.
- [x] **PROMPT-OBS-03**: Every user-governed envelope slot is inline-editable from the inspector with persisted round-trip feedback (`scoped_instructions`, active/excluded skills, context pins, `@file` chips, session prompt overlay, pending `<task_ledger_delta>`).
- [x] **PROMPT-OBS-04**: Session rolling compaction summary text is readable, inline-editable, resettable, and manually triggerable (`vox_chat_compaction_get` / `vox_chat_compaction_set` / `Compact Now`) directly from `Turn Audit`.
- [x] **PROMPT-OBS-05**: Retrieved `MemoryManager` facts and KB passages injected into a turn are listed with inline `Pin`, `Edit Fact`, and `Exclude from Session` controls.
- [x] **PROMPT-OBS-06**: All new inspector UI honors VUV & layout budgets (`headerChromeHeightPx <= 56`, `composerToolbarRowCount === 1`, `>= 11px` fonts, `<VoxSelect>`/`<Slider>`, zero emojis/dingbats, `<= 480` LOC per `src/transport/*.ts`, `<= 500` LOC per new Rust module).

## Scoped & Actionable Orchestration Surfaces & Cross-Entity Deep Links (`ORCH-SURF-01..06`)

- [x] **ORCH-SURF-01**: `ApprovalsView.tsx` persists permission mode per project (`gui.approvals.permission_mode.<project_id>` in `VoxDb`, removing global `localStorage` bleed), scopes allowlist rules by `(project_id, repository_id, tool)` with visible revocation UI, and displays project/repo/session/task/agent attribution + JSON args + write-diff preview on every pending approval.
- [x] **ORCH-SURF-02**: `ActivitySurface.tsx` (`activityQuery` + DB schema/projection) stores and filters structured `project_id`, `repository_id`, `session_id`, `task_id`, `agent_id`, and numeric `cost_usd` (removing regex `$cost` parsing), with expandable `detail_json` inspection.
- [x] **ORCH-SURF-03**: `RunsView.tsx` attributes runs to `(project_id, repository_id, session_id, task_id)`, renders a **Step-by-Step Run Execution Timeline** (per-step status, duration, tool/model, I/O, error), and provides live `Cancel Run` / `Retry Failed Run` controls.
- [x] **ORCH-SURF-04**: `AgentFlow.tsx` Durable Workflows replaces raw CLI `executeCommand(['workflow', 'ls'])` `<pre>` stdout with typed, `EffectiveRepoContext`-scoped workflow RPCs (`vox_workflow_list`, `vox_workflow_inspect`, `vox_workflow_signal`, `vox_workflow_drain`) and a structured step-progress view.
- [x] **ORCH-SURF-05**: Unified cross-surface navigation (`navigateToOrchestrationEntity`) deep-links any task, agent, approval, tool receipt, activity row, or run across Chat, Execution Rail, Tasks, Sub-Agents, Approvals, Activity, Runs, and Flow with target filters pre-applied.
- [x] **ORCH-SURF-06**: Remote Axis (`/api/v2/*`, `/v1/tools/call`, `/v1/ws`) exposes all new `v13.3` operations with authenticated `CallerOrigin` enforcement, `WsScopeFilter` parity, and byte-intact `remote-gate-mesh-console.json`.

## Zero-Mock Live-Daemon Playwright E2E, 2-Repo Agent-Loop Chaos & Adversarial Close-Out (`PROOF-LIVE-01..06`)

- [x] **PROOF-LIVE-01**: Deterministic scripted multi-turn LLM test provider in `vox_actor_runtime::llm` / test harness (zero external network/paid LLM egress) drives multi-step tool calls, sub-agent delegation, and HITL approval parks through real `vox_chat_message` `agent_loop` and `AgentFleet`.
- [x] **PROOF-LIVE-02**: Multi-threaded Rust 2-Repo Full Agent-Loop & `AgentFleet` Chaos Suite runs concurrent Repo A (`WorkspaceIsolated`) + Repo B (`ReadOnly` & second `WorkspaceIsolated`) chat turns, Hopper->`AgentFleet` dispatched tasks, worktree sub-agents, PTY blocks, and HITL approvals against file-backed SQLite `VoxDb` with zero cross-repo bleed.
- [x] **PROOF-LIVE-03**: Zero-Mock Live-Daemon Playwright Harness (`crates/vox-gui/ui/e2e/live-daemon/`) spawns the compiled Rust gateway/daemon binary on an ephemeral loopback port (`VOX_E2E_PORT` + isolated tempdir `VOX_HOME` + real SQLite `VoxDb` + 2 real `.git` repos), connecting real Chromium over live HTTP + `/v1/ws` with zero `tauriMock*` and zero Node fake HTTP server.
- [x] **PROOF-LIVE-04**: Chromium Live-Daemon E2E Spec (`e2e/axis-deep-observability-live.spec.ts`) passes end-to-end across browser reload and daemon restart covering Project Tabs, 2-repo isolation, live streaming tool I/O expansion, prompt-envelope & compaction editing, transcript edit & regenerate, Hopper->`AgentFleet` execution + `TaskInspectorDrawer` + multi-file diff, real sub-agent worktree batch launch + steer/pause/resume, scoped HITL approval resolution, and cross-surface deep links.
- [x] **PROOF-LIVE-05**: Fresh-context read-only Adversarial DDD Disproof Audit (given only `REQUIREMENTS.md` + live repo + live binaries) + `/gsd-code-review --fix` converge to `0 Critical`, `0 Warning`, and `0` paper-code findings.
- [x] **PROOF-LIVE-06**: All workspace CI & SSOT parity gates pass (`vox ci crate-edges`, `vox ci secret-env-guard`, `vox ci operations-verify`, `vox ci command-compliance`, `vox ci gui-cli-claims`, `vox ci gui-tour-parity --write-fingerprint`, `vox ci ssot-drift`).

## Closed Follow-Up & Code-Review Ledger (All 6/6 Follow-Ups + `764-REVIEW.md` Closed)

All 6 residual follow-ups and every Critical/Warning finding in [`764-REVIEW.md`](phases/764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout/764-REVIEW.md) (`5 Critical`, `11 Warning`) are resolved and verified (`0 Critical open`, `0 Warning open`):

1. **`TaskEnqueueHints.repo_root` & `AgentTask.repo_root`** (`crates/vox-orchestrator/src/types/tasks.rs`, `runtime.rs`, `planning/replan.rs`) — standalone `repo_root` scans non-archived capsules, fails closed on `repository_id` mismatch or `ReadOnly` write manifest (`READ_ONLY_REPO`), and preserves scope on replanned recovery nodes.
2. **Optional `task_id` filter on `vox_git_diff` / `get_task_diff`** (`vcs_and_workspace.rs`, `vcs_jj.rs`, `git_tools.rs`, `commands/harness.rs`, `TaskInspectorDrawer.tsx`, `liveDaemonHarness.ts`) — enforces cross-project `SCOPE_VIOLATION`, rejects non-numeric `task_id`, returns `""` when task resolves to no paths, forwards `repo_root`, and guards stale responses via `diffReqGenRef` + exact path-token slicing.
3. **Server-side `(project_id, repository_id)` scoping on `list_gui_runs`** (`gui_ops/dto/orchestrator.rs`, `gui_ops/orchestrator.rs`, `commands/runs.rs`, `RunsView.tsx`, `RunsView.test.tsx`, `liveDaemonHarness.ts`) — component-wise canonicalizing `norm_scope_path` (fixes macOS `/var` -> `/private/var` missing worktree descendants and rejects `..` traversal), dual-store capsule lookup, fail-closed on missing capsule, `RUNS_MAX_LIMIT = 500`, and `prevScopeKeyRef`/`refreshGenRef` in `RunsView.tsx`.
4. **Extracted `TaskComposer.tsx`** (`crates/vox-gui/ui/src/components/surfaces/Tasks/TaskComposer.tsx`, `TasksView.tsx`) — clean composer extraction preserving inline active-project/repo `<VoxSelect>` and `Backlog` vs `Run Now` controls.
5. **Inline `Edit Fact` in `PromptEnvelopeInspectorModal.tsx`** (`promptEnvelopeRpc.ts`, `PromptEnvelopeInspectorModal.tsx`, `PromptEnvelopeInspectorModal.test.tsx`, `memory_tools/{config,handlers_memory,tests}.rs`, `liveDaemonHarness.ts`) — adds per-project `<repo_root>/.vox/memory/` isolation, `{project_id}:{key}` namespacing, `unwrapMcpData` + 1-arg `toSanitizedRpcError`, scoped overlay/excluded RPC args, and state reset on scope change.
6. **Extended `turn_events.rs` scope & error fields** (`turn_events.rs`, `agent_loop.rs`, `ChatTurnEventRow.tsx`) — attaches `project_id`, `repo_root`, `file_paths`, and `error_text`, routes `redact_and_truncate_preview` through `vox_redact::redact_owned`, and forwards `projectId` from receipt `View Diff`.
7. **Code Review Closure ([`764-REVIEW.md`](phases/764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout/764-REVIEW.md))** — `5 Critical` and `11 Warning` findings fixed -> `0 Critical open`, `0 Warning open`.

## Future Requirements

- Multi-machine distributed task/sub-agent execution telemetry aggregation across Populi WAN peers.
- Collaborative shared-session prompt-envelope annotations and replayable time-travel session export bundles.

## Out of Scope

- Adding unauthorized crate edges on `vox-gui`, `vox-db`, or `vox-repository` (hard `vox ci crate-edges` boundary).
- Hand-editing `crates/vox-gui/ui/src/generated/vuv/*.tsx` (edit `.vox` sources under `crates/vox-gui/vox_src/` only).
- Paid external LLM API calls inside automated tests or CI gates.
- Overlapping with `v13.2` (`skills-mcp-reality-v132`, Phases `751–756`) external MCP registry/auth/marketplace installation scopes.

## Traceability

| Phase | Requirements | Count | Status |
|---|---|---|---|
| **757** — Residual Seam Closure, Transcript Edit/Branch & Terminal Isolation | `SEAM-01..06` | 6 | Verified |
| **758** — Live Hopper-to-AgentFleet Execution & Task Lifecycle | `TASK-EXEC-01..06` | 6 | Verified |
| **759** — Deep Unified Task Workbench & Per-Task Live Inspector | `TASK-OBS-01..06` | 6 | Verified |
| **760** — Zero-Paper Sub-Agents, Worktree/JJ Isolation & Concilium Control | `SUBAGENT-01..06` | 6 | Verified |
| **761** — Deep Turn Trace, Tool I/O Inspector & Execution Receipts | `TURN-OBS-01..06` | 6 | Verified |
| **762** — Transparent & Editable Prompt Envelope & Compaction Inspector | `PROMPT-OBS-01..06` | 6 | Verified |
| **763** — Scoped & Actionable Orchestration Surfaces & Cross-Entity Deep Links | `ORCH-SURF-01..06` | 6 | Verified |
| **764** — Zero-Mock Live-Daemon Playwright E2E, 2-Repo Agent-Loop Chaos & Adversarial Close-Out | `PROOF-LIVE-01..06` | 6 | Verified |
| **Total** | **48 requirements mapped (`100%` coverage)** | **48** | **48/48** |
