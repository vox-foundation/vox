# Doubt-Driven Development (DDD) Reconciliation Ledger — Milestone `v13.1`

**Workstream:** `axis-chat-ddd-isolation-v131` (`Phases 745–750`, deconflicted from sibling `v13.0` `reality-and-ddd-closure-v130` Phases `735–744`)  
**Date:** 2026-12-29  
**Protocol:** Two independent adversarial fresh-context cycles given `ARTIFACT + CONTRACT` only (`CLAIM` and prior reasoning strictly withheld). Every finding verified against live repository files before classification (`1. Contract misread` -> `2. Valid + actionable` -> `3. Valid trade-off` -> `4. Noise`).

---

## Cycle 1 — Three Parallel Fresh-Context Adversarial Reviews

| Auditor | Conversation ID | Scope | Verified Output |
|---|---|---|---|
| **Frontend Chat, Tab Isolation & Task UX Auditor** | [`dbf69581`](conversation://dbf69581-c461-452e-be7e-4992438237c5) | `App.tsx`, `AppShell.tsx`, `ProjectTab*`, `ChatSurface`, `ChatExecutionRail`, `PlanPanel`, `TaskCockpit`, `TasksView`, `Loquela`, `taskLedgerSync`, `terminalBridge`, UI guards, VUV | Provider inversion, disabled `+ New Project`, silent no-op pins/posture, 4-way task ID split-brain, fake rail telemetry, guard & height-budget traps |
| **Backend Multi-Repo & Orchestrator Auditor** | [`dadda9df`](conversation://dadda9df-9c15-47e2-872d-7dc65951905a) | `workspace_path.rs`, `project_jj_scheduler_tools.rs`, `compiler_tools.rs`, `hopper.rs`, `control_plane.rs`, `orchestrator.rs`, `server_state.rs`, `remote/`, `permission_modes.rs`, `layers.toml` | Self-grant capsule exploit, `vox_apply_structured_edit` escape, phantom `vox_hopper_rename`, PTY `live.first()` hijack, Remote Axis `chat` block & `FLOOR_SELF_APPROVAL_REFUSED`, SchemaShield & crate-edge traps |
| **E2E, Seam & Concurrency Disproof Auditor** | [`3c0ccd51`](conversation://3c0ccd51-67b1-4d28-b300-941ad45eb8da) | `playwright.config.ts`, `tauriMock*`, `realBackendServer.ts`, `project_tabs_jj_pity_chaos.rs`, `gui_tour_parity.rs`, `evidence_asset_ban.rs`, `vox-build-queue` | Stateless `{ ok: true }` mocks, `backendAvailable()` latch, `bg-...` orphan turns, `replay_frame_value` drop, `gui-tour-parity` Merkle conflicts, fixed Vite/daemon ports |

### Cycle-1 Reconciliation Matrix (`CRIT-01..16`)

| ID | Classification | Live Evidence | Plan Fix Folded Into `v13.1` |
|---|---|---|---|
| `CRIT-01` | Valid + actionable | `AppShell.tsx:185` omits `onNewProject`; `ProjectCommandCenterPanel.tsx:118-167` is read-only; no archive RPC | Phase 749 (`VIS-01..02`) + Phase 745 (`SEC-DDD-01` `archived: bool` & immutable `project_id`/`slug`) |
| `CRIT-02` | Valid + actionable | `vox_project_capsule_upsert` auto-approves under `AcceptEdits` (`project_jj_scheduler_tools.rs:219-227`) with unvalidated `root_path` | Phase 745 (`SEC-DDD-01`): `PolicyGrant` floor, `.git`/`.jj` validation, denylist (upgraded by `CDX-01` & `CDX-03`) |
| `CRIT-03` | Valid + actionable | `compiler_tools.rs:921` joins raw `file_path`; omitted from `RISK_CLASSES`; `git_tools.rs:42-48, 86-93` omits `--` | Phase 745 (`SEC-DDD-02`): strict confinement, `RISK_CLASSES`/`WRITE_TOOLS`/`lock_guard`, `dry_run`/`mode == "plan"` write block, `--` args |
| `CRIT-04` | Valid + actionable | `daemon.rs:353-413` omits `VOX_HOME`; `for_workspace_root(dot_vox_user_dir())` double-nests `.vox/.vox` | Phase 745 (`SEC-DDD-01`): `VOX_HOME` passthrough + `ProjectCapsuleStore::for_user_projects_dir` |
| `CRIT-05` | Valid + actionable | `workspace_path.rs:67-83`, `t3_wave3_tools.rs:146-176`, `project_jj_scheduler_tools.rs:119-143` pin to single `state.repository` | Phase 746 (`REPO-01..02`): `EffectiveRepoContext` + typed `JjWorkspaceSlotDto[]` (upgraded by `CDX-02`) |
| `CRIT-06` | Valid + actionable | `FileLockManager`, `read_tool_memo`, `KB_REINDEX_LOCK`, `mention_path_cache`, `chat_history:{session_id}` unscoped by repo | Phase 746 (`REPO-03`): partition all locks/caches/RAM transcripts by canonical `(project_id, repository_id)` |
| `CRIT-07` | Valid + actionable | `server_state.rs:307-335` falls back to `live.first()` PTY; `commands/pty.rs:124-135` lacks `cwd`/`project_id` | Phase 746 (`REPO-04`): remove `live.first()`, bind PTY per `(project_id, chat_thread_id)` with validated `cwd` |
| `CRIT-08` | Valid + actionable | `RepoSwitcherPill.tsx:117-120` mutates global `.vox/active-repository.json` | Phase 746 (`REPO-05`): switch active target repo strictly per tab/session |
| `CRIT-09` | Valid + actionable | `vox_hopper_rename` missing (`hopper.rs:16`); `plan_nodes` lacks status/delete; `stable_hash` loses task linkage | Phase 747 (`TASK-01..03`): atomic catalog wave + origin-qualified handles + linked ID dedup + `sanitizeErrorForToast` |
| `CRIT-10` | Valid + actionable | `useChatExecutionData.ts:78` drops `completed`; `TaskCockpit` splits ephemeral; `taskLedgerSync` unused in prod | Phase 747 (`TASK-03..05`): toggleable completed/cancelled filter, persisted splits, wired `<task_ledger_delta>` |
| `CRIT-11` | Valid + actionable | `ProjectTabProvider` below `App.tsx`; `useProjectTabs` has 0 Chat callers | Phase 748 (`TAB-01`): lift `ProjectTabProvider` above `App` with standalone fallback in `AppShell` |
| `CRIT-12` | Valid + actionable | `taskLedgerSync`, `terminalBridge`, `STRATEGY_PREF_KEY`, `"gui.chat_posture.default"`, `Loquela` drafts/chips, `SecretaryToast` bleed | Phase 748 (`TAB-02..04`): scope all UI/backend stores & events by `(project_id, session_id)` (upgraded by `CDX-04`) |
| `CRIT-13` | Valid + actionable | `SessionContextPinDto` `{ id, label, scope }` vs `{ kind, value }` (`preamble_and_retrieval.rs:514-534`); `pins.length > 0` check | Phase 748 (`TAB-04`): unify pin DTO schema & accept empty `[]` on switch |
| `CRIT-14` | Valid + actionable | `bg-...` orphan turns, stale `agentToTask`, `hydrate` lock-out, dropped `compaction_audit`/`posture_audit`, fake rail SVG | Phase 748 (`TAB-05`) + Phase 749 (`VIS-04`) |
| `CRIT-15` | Valid + actionable | Sync turns lack live tool events; `GuiAgentSummary` unattributed; `pity_scheduler_snapshot` empty; `replay_frame_value` broken | Phase 750 (`OBS-01..04`): emit live events, attribute agents/locks, wire `PityDispatcher`, normalize replay frames |
| `CRIT-16` | Valid + actionable | Remote Axis blocks `chat` (`manifest.rs:159-167`), drops streams (`orchestrator.rs:64-66, 148-150`), blocks human approvals (`rpc_tools.rs:158-162`) | Phase 750 (`OBS-05`): decouple optional host peripherals, bridge `/v1/ws` streams, update `DEFAULT_ALLOWED_TOOLS`, authenticate human approval origin |

---

## Cycle 2 — Cross-Model Second Opinion (OpenAI Codex CLI)

**Reviewer:** OpenAI Codex CLI (`codex-cli 0.175.0`, model `gpt-6-luna`, `--sandbox read-only --ephemeral`)  
**Session ID:** `01a2c559-dec7-7380-957b-790f66c68afc` (`56,738` tokens, `1m5s`, exit `0`)  
**Result:** **5 concrete findings** (`CDX-01..05`) — **5/5 Valid + actionable**, every citation verified directly against live source before updating `REQUIREMENTS.md` and `ROADMAP.md`.

| ID | Classification | Verified Live Evidence | Plan Adjustment Applied |
|---|---|---|---|
| `CDX-01` | Valid + actionable | `floor_gate.rs:8-12` uses `tokio::task_local!` `AGENT_ORIGIN` (set only by two in-process dispatchers, not inherited across `tokio::spawn`, external MCP clients unauthenticated); `dispatch.rs:25-30` defaults `handle_tool_call` to `permission_mode: None`. | Updated `SEC-DDD-01` & `OBS-05`: replace reliance on `with_agent_origin` with an explicit unspoofable `CallerOrigin` enum (`HumanLocalTauri \| HumanRemoteOperator \| AgentToolLoop \| ExternalMcp`) passed from the authenticated transport layer (never JSON `args`), defaulting missing/external callers to fail-closed `AgentOrExternal`. |
| `CDX-02` | Valid + actionable | `compiler_tools.rs:921`, `project_jj_scheduler_tools.rs:115`, and `server_state.rs:60,64` still expose/read singleton `ServerState.repository` even if entry points thread `EffectiveRepoContext`. | Updated `REPO-01`: enforce `EffectiveRepoContext` centrally at the MCP dispatch execution context layer (validated against capsule bindings) and add a static/unit audit test rejecting un-scoped `state.repository.root` reads across repo-sensitive tool modules. |
| `CDX-03` | Valid + actionable | `compiler_tools.rs:921,978` uses path-based `tokio::fs::read_to_string` / `write` after validation, leaving a symlink/directory-swap TOCTOU window between capsule save-time check and open. | Updated `SEC-DDD-02`: require re-verified containment + anchored no-follow/dirfd (`O_NOFOLLOW` / `openat` or temp-file-in-opened-dir atomic rename, zero new unauthorized crate edges) at every read/write boundary, not save-time validation alone. |
| `CDX-04` | Valid + actionable | `server_state.rs:132` holds a single global `active_skill_id: Arc<parking_lot::RwLock<Option<String>>>` checked by `dispatch.rs:292-298` (`skill_permissions::check_skill_tool_permission`), so switching tabs mutates tool allowlists globally. | Updated `TAB-02`: pass `active_skill_id` per request in the dispatch execution context (keyed per `(project_id, session_id)` on the backend), never mutating a global `ServerState.active_skill_id` slot on tab switch. |
| `CDX-05` | Valid + actionable | `vite.config.ts:4,34-35` pins `TAURI_DEV_PORT = 1420` (`strictPort: true`), and `daemon.rs:38` pins `DEFAULT_DAEMON_ADDR = "127.0.0.1:9745"`, while `VOX_ISOLATED_TARGET=1` isolates only `CARGO_TARGET_DIR`. | Updated `SEC-DDD-03`, `OBS-05`, & `ROADMAP.md`: parameterize Vite/Playwright port via `VOX_E2E_PORT` (with `reuseExistingServer: false` for isolated runs) and use ephemeral loopback daemon sockets + isolated `VOX_HOME` tempdirs in real-backend chaos tests, keeping live GUI/E2E waves `[SEQUENTIAL]`. |

---

## Accepted Valid Trade-Offs

- **Zero unauthorized new crate edges:** Keep `vox-gui`, `vox-db` (`forbidden = ["vox-repository"]`), and `vox-repository` (no `vox-crypto`) edge-unchanged; keep `vox-secrets` within `max_dependents = 36`. Any cryptographic hashing in new code executes in crates that already depend on `vox-crypto`.
- **Byte-pinned Remote Axis fixture:** Preserve `crates/vox-gui/ui/e2e/fixtures/remote-gate-mesh-console.json` (`remote_gate_fixture_matches_real_gate` in `manifest.rs:369-388`) when adjusting `chat` peripheral surface gating.
- **VUV `.vox` codegen boundary:** Never hand-edit `crates/vox-gui/ui/src/generated/vuv/*.tsx`; any approval/model/GSD header updates edit `crates/vox-gui/vox_src/*.vox` and regenerate via `vox ci gui-vuv-sync`.
- **Single-file god-object & transport limits:** Keep every `src/transport/*.ts` file `<= 480` non-blank lines (`noPaperFallbackGuard.test.ts`) and split new Rust modules below `500` non-blank lines (`arch/god_object`).
