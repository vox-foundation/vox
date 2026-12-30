# Requirements — Milestone `v13.1` (DDD-Reconciled)

**Milestone:** Vox Axis Chat DDD Hardening — Visible & Editable Controls, Unified Task Management, Multi-Repo Capsules, Strict Tab Isolation & Live Orchestrator Observability  
**Workstream:** `axis-chat-ddd-isolation-v131` (`Phases 745–750`, deconflicted from sibling `v13.0` `Phases 735–744`)  
**DDD Audit:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md) | **Forensic Doc:** [`docs/src/architecture/axis-chat-ddd-reality-audit-2026.md`](../../../docs/src/architecture/axis-chat-ddd-reality-audit-2026.md)

## Security & DDD Disproof Baseline (`SEC-DDD-01..05`)

- [x] **SEC-DDD-01**: User can store and manage `ProjectCapsuleV1` manifests under `<dot_vox_user_dir>/projects/<slug>.json` (`ProjectCapsuleStore::for_user_projects_dir`, no double `.vox/.vox`, `VOX_HOME` passed through `daemon.rs:353-413`) with immutable `project_id`/`slug`, mutable `display_name`, `archived: bool`, validated canonical `.git`/`.jj` `repo_bindings` (`len >= 1`, system/secret dirs denylisted), and authenticated `CallerOrigin`-gated `PolicyGrant` protection (replacing task-local `with_agent_origin` reliance per `CDX-01`).
- [x] **SEC-DDD-02**: Every file, structured-edit (`vox_apply_structured_edit`), plan (`vox_plan` `write_to_disk`), and git (`git_diff`/`git_blame` `--`) MCP tool enforces `EffectiveRepoContext` containment with TOCTOU-safe re-verified/anchored no-follow opens (`CDX-03`), `CapsuleRepoMode::ReadOnly`, `RISK_CLASSES`/`scope_guard::WRITE_TOOLS`/`lock_guard`, and sync-turn `dry_run: true` / `mode == "plan"` write blocking.
- [x] **SEC-DDD-03**: Failing-first (RED -> GREEN) Rust, Vitest, and stateful Playwright harnesses eliminate stateless `tauriMock` `{ ok: true }` / `backendAvailable()` false-greens and isolate test Vite/daemon ports (`VOX_E2E_PORT` + ephemeral loopback socket + tempdir `VOX_HOME`, per `CDX-05`). *(Closed in Phase 750 via `VOX_E2E_PORT`, `tauriMockStateful.ts`, `axis-chat-ddd-isolation.spec.ts`, and `multi_repo_chaos.rs`.)*
- [x] **SEC-DDD-04**: All changes pass `vox ci crate-edges` (zero unauthorized edges on `vox-gui`/`vox-db`/`vox-repository`, `vox-secrets` `max_dependents = 36`), `vox ci gui-vuv-sync`, and atomic `catalog.v1.yaml` / `operations-sync` lockstep.
- [x] **SEC-DDD-05**: Two-cycle DDD audit (`DOUBT-RECONCILIATION.md`) reconciles 3 fresh-context subagents + OpenAI Codex CLI (`gpt-6-luna`) read-only review to zero unresolved blockers.

## Simultaneous Multi-Repo Execution (`REPO-01..05`)

- [x] **REPO-01**: Every chat turn, plan, task submission, file/search/edit tool, `@file` picker (`list_repo_files`), diff query (`get_task_diff`), and `t3_wave3_tools::resolve_repo_root` enforces a centrally dispatched per-request `EffectiveRepoContext` (`project_id`, `repository_id`, `repo_root`, `access_mode`, `scoped_instructions`, `pinned_kb_shards`), backed by a static/unit test rejecting unscoped `state.repository.root` reads across repo-sensitive tool modules (`CDX-02`).
- [x] **REPO-02**: `vox_jj_workspace_status` iterates registered capsule `repo_bindings` and returns typed `JjWorkspaceSlotDto[]` matching `projectTabsRpc.ts`, and `vox_jj_op_restore` validates target `repository_id` against authorized capsule bindings.
- [x] **REPO-03**: `FileLockManager` (`(repository_id, canonical_rel_path)`), `ServerState` caches (`mention_path_cache`, `catalog_cache`, `graph_cache`), `quarantined_paths`, `approval_allowlist`, `KB_REINDEX_LOCK` (per-`repository_id` `Mutex`), intra-turn `read_tool_memo`, and RAM transcript cache (`chat_history:{project_id}:{session_id}`) + DB conversation lookup are partitioned so concurrent Repo A and Repo B turns never collide or cross-contaminate.
- [x] **REPO-04**: Terminal PTY sessions bind strictly to `(project_id, chat_thread_id)` rooted at `EffectiveRepoContext.repo_root` (`OpenSpec` optional validated `cwd` + `project_id`), removing the `live.first()` hijack fallback in `server_state.rs::bind_or_resolve_terminal_session`.
- [x] **REPO-05**: `RepoSwitcherPill` and composer active-repo selection update tab/session target repo state without mutating the race-prone global `.vox/active-repository.json`.

## Strict Per-Tab Isolation (`TAB-01..05`)

- [x] **TAB-01**: `ProjectTabProvider` lifts above `App` (preserving an internal fallback provider inside `AppShell` for standalone `AppShell.test.tsx`), so switching Project Tabs isolates `activeSessionId`, project-filtered `chatSessions`, and active target repo.
- [x] **TAB-02**: Composer draft, prompt history, file/terminal chips, `activeSkill`, `skillExclusions`, `modelOverride`, scoped `window` custom events, AND backend dispatch `active_skill_id` (`CDX-04`, removing global `ServerState.active_skill_id` mutation on tab switch) are partitioned per `(project_id, session_id)`.
- [x] **TAB-03**: `taskLedgerSync.ts` (`Map<scopeKey, LedgerState>`), `ChatExecutionRail` & `PlanPanel` local maps, `taskStickyRegistry`, and `terminalBridge.ts` (`Map<projectId, TerminalBridgeSlot>`) are partitioned by `(project_id, session_id)` with zero bleed on tab switch.
- [x] **TAB-04**: Context pins unify `{ id, label, kind, value, scope }` across `context_budget.rs` and `preamble_and_retrieval.rs:514-534` (accepting empty `[]` on switch in `ChatExecutionRail.tsx:545`), compaction strategy persists per session (`gui.context_budget.strategy.<session_id>`), `Loquela` passes real `sessionId` (plus `samplingTemp`/`groundingFloor`) to posture RPCs without overwriting `"gui.chat_posture.default"`, and `steerChatQueue` receives real `sessionId` instead of `'default'`.
- [x] **TAB-05**: Background tasks and `/spawn` runs correlate to `(project_id, chat_session_id)` without orphaned `bg-...` buckets; `agentToTask` clears on cancel/interrupt/timeout; `hydrate` reconciles DB messages even when in-memory messages exist; and `SecretaryToast` filters to the active tab/session.

## Unified Task List & Management (`TASK-01..05`)

- [x] **TASK-01**: Daemon implements `vox_hopper_rename`, persistent `vox_hopper_reopen` / non-terminal status transition, `vox_plan_node_status`, and `vox_plan_node_delete`, plus `project_id`/`repository_id`/`session_id`/`priority` fields across Hopper, Orchestrator (`AgentTask` / `TaskRowDto`), and Plan DAG DTOs in one atomic `catalog.v1.yaml` + `input_schemas` + `dispatch.rs` + `http-read-role-governance.yaml` + `operations-sync` wave.
- [x] **TASK-02**: `ChatExecutionRail.tsx`, `PlanPanel.tsx`, `TaskCockpit.tsx`, and `TasksView.tsx` use canonical origin-qualified handles (`hopper:<item_id>` | `orch:<task_id>` | `plan:<plan_session_id>:<version>:<node_id>`), await real backend IDs on creation (zero fake `task-${Date.now()}` IDs), and surface failures via `sanitizeErrorForToast` (zero `.catch(() => {})` swallows).
- [x] **TASK-03**: Completed and cancelled tasks stay accessible via an explicit visibility filter toggle in `ChatExecutionRail` and `TasksView`, linked Hopper/Orchestrator rows deduplicate via real ID links (not `stable_hash`), `groupBy` separates `cancelled`/`failed`, and `TasksView` resolves real session titles from `chat_list_sessions`.
- [x] **TASK-04**: `TaskCockpit` task splits and inline edits persist to the daemon task store across reloads.
- [x] **TASK-05**: `formatTaskLedgerDeltaBlock` and `acknowledgeTaskLedgerDeltas` wire into `chat_turn` dispatch/completion for live bi-directional `<task_ledger_delta>` synchronization.

## Everything Visible & Editable UX (`VIS-01..05`)

- [x] **VIS-01**: User can create (`+ New Project`), rename (`display_name`, preserving `slug`), change priority tier (`<VoxSelect>`), and archive/unarchive Project Tabs via sibling controls outside `<button role="tab">` (WCAG 2.5.3 / Axe `nested-interactive` clean).
- [x] **VIS-02**: User can open a compact Project & Repo Popover to add/edit/remove `1..N` repo bindings, switch the active target repo from Chat composer/header, and inline-edit `scoped_instructions` and `pinned_kb_shards`.
- [x] **VIS-03**: User can view and inline-edit session title, context pins, compaction strategy, routing posture, scoped instructions, plan steps, and all task fields (title, status, priority, target repo) with immediate persisted feedback.
- [x] **VIS-04**: `compaction_audit` and `posture_audit` persist on assistant turns and render live in `ChatExecutionRail`, replacing fake hardcoded verification strings/SVG (`ChatExecutionRail.tsx:1084-1127`) with honest live state.
- [x] **VIS-05**: Layout preserves `headerChromeHeightPx <= 56`, `composerToolbarRowCount === 1`, zero `duplicateControlGroupCount` between `kb-context-inspector-toggle` and `execution-rail-context-pins`, `>= 11px` fonts, `arcane` + `slate`/`void` CSS tokens, `<VoxSelect>`/`<Slider>`, zero emojis/dingbats, zero retired `"Clutch"`/`"Loquela"`/`"Secretary"`/`"grounding"` copy, and `<= 480` non-blank LOC per `src/transport/*.ts` file.

## Orchestrator Activity Observability & Control (`OBS-01..05`)

- [x] **OBS-01**: Synchronous `vox_chat_message` (`agent_loop`) and background turns emit live intra-turn tool-call start/end and sub-agent events to `event_bus`.
- [x] **OBS-02**: `GuiAgentSummary` carries `project_id`, `repository_id`, `session_id`, `task_id`, and `parent_agent_id`; live `Orchestrator::pity_dispatcher` tracks real queue metrics; and `SAFETY_LOCKS` / Chat expose both `FileLockManager` file locks and resource lock holders.
- [x] **OBS-03**: User can pause, resume (scoped to the matching session/agent), cancel, reprioritize, doubt, force-verify, and resolve HITL approvals directly from Chat (intentionally updating legacy negative assertions in `ChatExecutionRail.test.tsx`, `ChatSurface.test.tsx`, and `Loquela.test.tsx`).
- [x] **OBS-04**: `mapAgentEvent.ts` and `sessionChatStore.ts` normalize `replay_frame_value` (`{ replay: true, op_id, kind: <OperationKind> }`) and close the DB-to-`event_bus` subscription gap with zero `"UNKNOWN"` rows, duplicate keys, or 90s stranded bubbles.
- [x] **OBS-05**: Remote Axis enables `chat` (decoupling optional `host`-only `mic`/`oratio`/`models_host`/local-git `harness` peripherals while preserving `remote-gate-mesh-console.json`), streams live `orch-status` and offset-resumable `agent-events` over `/v1/ws`, adds Axis Chat/Hopper/Project/Plan/Approval tools to `http_gateway` `DEFAULT_ALLOWED_TOOLS`, authenticates remote human operator `vox_resolve_approval` calls (`CallerOrigin::HumanRemoteOperator`), and passes stateful Playwright + real 2-repo chaos E2E (`VOX_E2E_PORT` + ephemeral daemon socket, `vox ci gui-tour-parity --write-fingerprint`, `vox ci pre-push`).

## Future Requirements

- Cross-machine distributed `ProjectCapsuleV1` replication across Populi LAN/Tailscale peers.
- Multi-user RBAC & concurrent collaborative editing on shared project capsules.

## Out of Scope

- Adding new crate edges on `vox-gui`, `vox-db`, or `vox-repository` (hard policy boundary; zero exceptions proposed).
- Hand-editing `crates/vox-gui/ui/src/generated/vuv/*.tsx` (edit `.vox` sources under `crates/vox-gui/vox_src/` only when VUV decks need changes).
- Overlapping with sibling Milestone `v13.0` (`reality-and-ddd-closure-v130`, Phases `735–744`) repository-wide scanner/compiler/MENS/docs scopes.

## Traceability

| Phase | Requirements | Count |
|---|---|---|
| **745** — DDD Disproof Harness & Multi-Repo Security Confinement | `SEC-DDD-01..05` | 5 |
| **746** — Per-Turn Multi-Repo Execution, Scoped Locks/Caches & PTY Isolation | `REPO-01..05` | 5 |
| **747** — Unified Persistent Task Management | `TASK-01..05` | 5 |
| **748** — Strict Project-Tab State Isolation & Session Scoping | `TAB-01..05` | 5 |
| **749** — "Everything Visible & Editable" Chat/Tab UX & VUV Guard Compliance | `VIS-01..05` | 5 |
| **750** — Live Orchestrator Observability (Local + Remote Axis) & Chaos E2E Gate | `OBS-01..05` | 5 |
| **Total** | **30 requirements mapped (`100%` coverage)** | **30** |
