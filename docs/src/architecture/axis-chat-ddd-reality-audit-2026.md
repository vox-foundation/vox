---
title: "Vox Axis Chat Core Functionality & Tab-Isolation Forensic Audit (2026)"
description: "Two-cycle Doubt-Driven Development forensic audit of Vox Axis Chat across visibility/editability, task management, multi-repo execution, tab isolation, and orchestrator observability, paired with the Milestone v13.1 closure roadmap."
category: "Architecture SSOTs"
status: "research"
topic: "code-audit"
domain: "platform"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: false
---

# Vox Axis Chat Core Functionality & Tab-Isolation Forensic Audit (2026)

<!-- kb:summary -->
This forensic audit captures a two-cycle Doubt-Driven Development evaluation of Vox Axis Chat across five core requirements: making state visible and editable, reliable unified task management, simultaneous multi-repository execution, strict per-tab isolation, and real-time orchestrator observability. Three fresh-context adversarial reviewers and a read-only OpenAI Codex CLI second opinion uncovered critical defects across project capsules, path confinement, four-way task ID split-brain, global React and backend singletons, dropped context pins, fake verification strings, and Remote Axis stream blackouts. It pairs every verified file-level defect with the reconciled six-phase Milestone v13.1 closure roadmap covering Phases 745 through 750.
<!-- /kb:summary -->

## Remediation Dependency Graph (`v13.1`, Phases `745–750`)

```vox-diagram
graph {
    node SecConfinement: "745: Security & Capsule Store"
    node MultiRepo: "746: Multi-Repo Backend & PTY"
    node UnifiedTasks: "747: Unified Task Store & CAS"
    node TabIsolation: "748: Strict Tab State Isolation"
    node EditableUx: "749: Visible & Editable UX"
    node LiveObs: "750: Live Observability & Chaos"
    SecConfinement -> MultiRepo
    SecConfinement -> UnifiedTasks
    MultiRepo -> TabIsolation
    UnifiedTasks -> TabIsolation
    TabIsolation -> EditableUx
    MultiRepo -> LiveObs
    UnifiedTasks -> LiveObs
    EditableUx -> LiveObs
}
```

## Five-Pillar Verified `HEAD` Findings

### 1. Visibility & Editability Failures

- **Disabled tab creation and read-only capsules:** `AppShell.tsx:185` renders `<ProjectTabsBar />` without `onNewProject`, leaving `+ New Project` permanently disabled (`ProjectTabsBar.tsx:125-128`). `ProjectCommandCenterPanel.tsx:118-167` renders `display_name`, `repo_bindings`, `scoped_instructions`, and `pinned_kb_shards` as static text with zero edit or archive RPCs.
- **Permission-mode deadlocks and missing archive support:** `vox_project_capsule_upsert` parks user clicks in HITL approvals under default `PermissionMode::Ask` (`project_jj_scheduler_tools.rs:6-8, 211-220`; `transport.ts:436`). Neither `ProjectCapsuleV1` nor `CapsuleManifestRecord` has an `archived` field, and `ProjectCapsuleStore::delete` is unexposed over MCP/IPC.
- **Silent no-op user controls:** Context pins persist `{ id, label, scope }` (`context_budget.rs:29-35`), whereas `preamble_and_retrieval.rs:514-534` reads `{ kind, value }` — 100% of user pins never reach the LLM. `samplingTemp` and `groundingFloor` in `Loquela.tsx:439-440`, `mode`/`dry_run` on sync turns (`chat_tools/params.rs:119-135`), and `compaction_audit`/`posture_audit` receipts are dropped or un-enforced.
- **Fabricated verification telemetry:** `ChatExecutionRail.tsx:1084-1127` hardcodes `"All checks passing"`, `".vox Hooks: 3 active"`, `"Oracle: Ready"`, `"100% pass rate"`, and a static SVG curve.

### 2. Four-Way Task List & Management Split-Brain

- **Phantom `vox_hopper_rename` tool:** `crates/vox-gui/src/commands/hopper.rs:16, 46-57` and `crates/vox-cli/src/commands/tasks.rs:101` invoke `"vox_hopper_rename"`, which does not exist in `vox-orchestrator-mcp`, `SqliteHopper`, or `contracts/operations/catalog.v1.yaml` (stubbed only in mocks).
- **Incompatible ID spaces & swallowed rejections:** `useChatExecutionData.ts:74-84` loads numeric `u64` Orchestrator tasks (and filters out `lifecycle === 'completed'`, making completed items vanish). `ChatExecutionRail.tsx` mints fake `"task-${Date.now()}"` IDs (discarding `hopperSubmit`'s returned `item_id`, which also lacks `session_id`/`project_id`) and sends numeric Orchestrator IDs to `hopper_*` RPCs and `"task-..."` IDs to `u64` Orchestrator RPCs while swallowing errors via `.catch(() => {})`.
- **Plan DAG and TaskCockpit persistence holes:** `PlanPanel.tsx` sends `"n-..."` DAG node IDs to `hopperMarkDone`/`hopperCancel` with no backend `plan_nodes` status or delete RPC; `TaskCockpit.tsx` splits tasks only in ephemeral React state.
- **Non-deduplicated `TasksView` & dead session labels:** `hopper_item_to_dto` (`gui_ops/orchestrator.rs:78`) fabricates `task_id` via `stable_hash(&item.item_id.0)` instead of linking real Orchestrator IDs. `TasksView.tsx:21-30` reads dead `localStorage.getItem('vox_chat_sessions')`, and `groupBy` lumps `cancelled`/`failed` under `'Queued'`.
- **Theatrical CAS sync badge:** `formatTaskLedgerDeltaBlock` and `acknowledgeTaskLedgerDeltas` (`taskLedgerSync.ts:88-112`) have zero production callers.

### 3. Multi-Repo Confinement, Security & Simultaneous Execution Blockers

- **Single immutable `ServerState.repository`:** `workspace_path.rs:67-83` and `t3_wave3_tools.rs:146-176` reject any path outside `state.repository.root`. `project_jj_scheduler_tools.rs:119-143` ignores `project_id`, returns a flat struct (causing `projectTabsRpc.ts:349-368` to throw `"malformed payload"`), and rejects foreign `repository_id`s on restore.
- **Cross-repo lock, cache, and PTY collisions:** `FileLockManager` keys locks by uncanonicalized `PathBuf` under one repo; `read_tool_memo` omits `repository_id`; `KB_REINDEX_LOCK` fails concurrent indexing; `RepoSwitcherPill.tsx` mutates one global `.vox/active-repository.json`; and `server_state.rs:307-335` (`bind_or_resolve_terminal_session`) falls back to `live.first()`, hijacking Tab A's PTY from Tab B. `term_session_open` (`commands/pty.rs:124-135`) lacks `cwd`/`project_id`.
- **P0 security gaps:** `vox_project_capsule_upsert` auto-approves under `AcceptEdits` with unvalidated `root_path` (agent self-grant to `/etc` or `~/.ssh`); `vox_apply_structured_edit` (`compiler_tools.rs:921, 978`) joins raw `file_path` without confinement or `RISK_CLASSES` gating and performs path-based TOCTOU open/write; `git_diff`/`git_blame` (`git_tools.rs:42-48, 86-93`) omit `--` before `path`.
- **Environment & caller-identity defects (Cycle 2 Codex verified):** `daemon.rs:353-413` omits `VOX_HOME` from child daemon env passthrough; `floor_gate.rs:8-12` uses a `tokio::task_local!` `AGENT_ORIGIN` marker that does not cross `tokio::spawn` and does not authenticate external MCP callers (`dispatch.rs:25-30`); and `server_state.rs:132` stores a single global `active_skill_id` checked during dispatch (`dispatch.rs:292-298`).

### 4. Strict Per-Tab State Isolation Failures

- **Provider inversion:** `ProjectTabProvider` mounts in `AppShell.tsx` *below* `App.tsx`, and `useProjectTabs()` has zero call sites in `App.tsx`, `ChatSurface.tsx`, `Loquela.tsx`, `ChatExecutionRail.tsx`, or `TasksView.tsx`.
- **Global & unreset state bleed:** `taskLedgerSync.ts`, `terminalBridge.ts`, `STRATEGY_PREF_KEY` (`context_budget.rs:18` ignores `session_id` on write), `"gui.chat_posture.default"` (`Loquela.tsx` passes `sessionId: null`), `steerChatQueue` (`'default'`), composer drafts/chips/skills/model overrides, `ChatExecutionRail` optimistic maps, `PlanPanel` overrides, `taskStickyRegistry`, empty-pin hydration (`pins.length > 0` check), and unscoped `chat_history:{session_id}` RAM cache bleed across tabs and sessions.
- **Orphaned background turns & replay gaps:** `/spawn` and background tasks mint throwaway `bg-...` session IDs that detach bubbles from `activeSessionId` and leak stale `agentToTask` streams. `hydrate` short-circuits when `messages.length > 0`, blocking DB reconciliation on tab return.

### 5. Orchestrator Observability, Remote Axis & Test-Harness Traps

- **Missing live telemetry & replay defects:** Sync `vox_chat_message` turns emit zero intra-turn tool start/end events to `event_bus`. `GuiAgentSummary` lacks `project_id`, `repository_id`, `session_id`, `task_id`, and `parent_agent_id`. `Orchestrator::pity_scheduler_snapshot` reads an unused `PityDispatcher`. `SAFETY_LOCKS` omits `FileLockManager` file locks and holders. Reconnect `replay_frame_value` (`{ replay: true, op_id }`) renders `"UNKNOWN"` / duplicate React key `"undefined"` and strands pending bubbles until the 90s timeout.
- **Remote Axis blackout:** `commands/orchestrator.rs:64-66, 148-150` drops all streams when `backend.is_remote()`. `remote/manifest.rs:159-167` blocks Remote `chat` with `NeedsLocalMachine` due to four `host`-class modules (`harness`, `mic`, `models_host`, `oratio`). `http_gateway` `DEFAULT_ALLOWED_TOOLS` omits Axis Chat/Hopper/Project/Plan/Approval tools, and `rpc_tools.rs:158-162` wraps every gateway call in `with_agent_origin`, blocking remote human HITL approval resolution.
- **False-green mocks & fixed local ports:** `tauriMock.ts` falls through to `{ ok: true }` on unmocked MCP tools and drops mutations on reload; `backendAvailable()` latches on first call; `playwright.config.ts` launches bare Vite on fixed port `1420` (`vite.config.ts:4, 34-35`, `strictPort: true`), and `daemon.rs:38` defaults to `127.0.0.1:9745`.

## Milestone `v13.1` Reconciled Execution Plan

All 30 requirements (`SEC-DDD-01..05`, `REPO-01..05`, `TAB-01..05`, `TASK-01..05`, `VIS-01..05`, `OBS-01..05`) execute across six phases (`Phases 745–750`) in `.planning/workstreams/axis-chat-ddd-isolation-v131/`, honoring zero new unauthorized crate edges (`vox-gui`, `vox-db`, `vox-repository`), `vox-secrets` fan-in (`36`), `remote-gate-mesh-console.json`, VUV `.vox` codegen boundaries, `480`-line transport / `500`-line Rust caps, and Cycle-2 Codex remediations (`CDX-01..05`).
