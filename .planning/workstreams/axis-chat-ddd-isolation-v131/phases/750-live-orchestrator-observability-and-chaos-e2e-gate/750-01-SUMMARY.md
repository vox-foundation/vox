---
phase: 750
plan: 01
status: complete
completed: 2026-12-30
requirements: [OBS-01, OBS-02, OBS-03, OBS-04, OBS-05, SEC-DDD-03]
---

# Phase 750 Plan 01 Summary: Live Orchestrator Observability (Local + Remote Axis) & Chaos E2E Gate

## Outcome
Completed Stage 1 parallel implementation (`v131_phase750.py`, 18 files, `3m 42s`), fresh-context Stage 3 Adversarial DDD Review (`750-REVIEW.md`, reviewer `9f0603ea-80e1-4592-b3c6-2913490b167a`, `C1..C2`, `H1..H7`, `M1..M7`, `L1..L2`), Stage 4 parallel remediation (`v131_phase750_stage4.py`, 15 files, `3m 52s`), and `floor_origin_tests.rs` `Value::String` assertion fix.

## Delivered
- **749 C1 (`ChatMessageDto` projection):** Projected `compaction_audit` and `posture_audit` from `payload_json` in `vox-orchestrator-mcp/src/gui_ops/dto/chat.rs::from_row` with round-trip unit tests.
- **OBS-01 (Intra-turn tool lifecycle events):** Emitted `tool_call_started` / `tool_call_completed` events around `handle_tool_call_with_receipt` in `batch_and_eval_gate.rs` and parsed/routed them in `mapAgentEvent.ts` & `sessionChatStore.ts`.
- **OBS-02 (Attributed agents, locks & pity metrics):** Enriched `orch_daemon/mod.rs::status_snapshot_json` and `GuiAgentSummary` with attribution fields, normalized `file_locks` (explicit `repository_id`, `path`, `holder`, `agent_id`) and `resource_locks`, and attached live `pity_queue`/`pity_metrics` from `orch.pity_scheduler_snapshot(now_ms)`.
- **OBS-03 (`Live Activity & Locks` deck):** Added collapsible `execution-rail-live-activity` deck with `execution-rail-transport-pill` (`Local Daemon` / `Remote Gateway` / `Replaying...`), inline Pause/Resume buttons, and lock holder rows — wired end-to-end from `App.tsx` -> `surfaceComponents.tsx` -> `ChatSurface.tsx` -> `ChatExecutionRail.tsx`.
- **OBS-04 (Replay gap closure & normalization):** Subscribed to `event_bus` before DB `from_offset` replay in `orch_daemon/mod.rs`, separated durable `op_id` from in-memory `EventId` in both `drain_and_dedup_buffered_events` and `commands/orchestrator.rs::extract_offset`, handled WS `Lagged`/`Closed` cleanly in `http_gateway/ws.rs`, and normalized `replay_frame_value` with FIFO namespaced `seenReplayOpIds` in `mapAgentEvent.ts` & `sessionChatStore.ts`.
- **OBS-05 (Remote Axis `chat` & auth):** Decoupled optional host-only peripherals (`mic`, `oratio`, `models_host`, `harness`) from blocking Remote `chat` (adding `predict` to `REMOTE_ROUTED_DAEMON_MODULES`), bridged remote `orch-status` in both streaming and on-demand commands with capped exponential backoff (2s..30s), allowlisted 21 registered Axis tools in `http_gateway` `DEFAULT_ALLOWED_TOOLS`, and gated authenticated Write-role `vox_resolve_approval`/`vox_project_capsule_upsert` via `CallerOrigin::HumanRemoteOperator` (denying unauthenticated and `Read` callers).
- **SEC-DDD-03 (Stateful E2E + 2-repo chaos):** Parameterized `VOX_E2E_PORT` (default `1420`) in `vite.config.ts` and `playwright.config.ts` (`reuseExistingServer: !process.env.CI && !process.env.VOX_E2E_PORT`), built stateful `e2e/lib/tauriMockStateful.ts`, passed Chromium `e2e/axis-chat-ddd-isolation.spec.ts` (tablist purity, multi-repo bindings, tab isolation, task CRUD reload persistence, `Aquila` + locks + `Pause -> reload -> Resume`), and passed real 2-repo concurrent contention test `crates/vox-orchestrator-mcp/tests/multi_repo_chaos.rs`.
