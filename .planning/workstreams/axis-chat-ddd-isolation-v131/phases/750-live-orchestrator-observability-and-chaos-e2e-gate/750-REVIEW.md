# Phase 750 — Fresh-Context Adversarial DDD Review (`750-REVIEW.md`)

**Reviewer:** `Phase 750 Stage 3 Adversarial DDD Reviewer` (`9f0603ea-80e1-4592-b3c6-2913490b167a`, read-only)  
**Scope:** All 18 Phase 750 Stage-1 files (`OBS-01..05`, `SEC-DDD-03`, `749 C1`) plus callers (`ChatSurface.tsx`, `App.tsx`, `events.rs`, `axis_remote.rs`, `ws.rs`, `dispatch.rs`, `tasks_core.rs`).  
**Remediation:** Parallel Stage-4 `/workflows` pipeline (`v131_phase750_stage4.py`).

## Findings Table

| ID | Severity | File:Line | Concrete Failure Scenario | Disposition |
|---|---|---|---|---|
| **C1** | Critical | `orch_daemon/mod.rs:401-490`; `commands/orchestrator.rs:137-143` | Disjoint `EventId` vs DB `OperationId` collision drops unrelated live events after restart and skips durable ops on reconnect when `extract_offset` mixes `id` and `op_id`. | Remediating in Stage 4 |
| **C2** | Critical | `ChatSurface.tsx:915-929`; `ChatExecutionRail.tsx:217-227,358-363` | `Live Activity & Locks` deck is unwired in production (`App.tsx` -> `surfaceComponents.tsx` -> `ChatSurface.tsx` -> `ChatExecutionRail.tsx`). | Remediating in Stage 4 |
| **H1** | High | `orch_daemon/mod.rs:274-294`; `ChatExecutionRail.tsx:167-177,1588-1616` | Wire-shape mismatch: daemon emits `holder: u64` & flattened `path`; UI expects `agent_id` & `repository_id`. | Remediating in Stage 4 |
| **H2** | High | `orch_daemon/mod.rs:212-304` | `status_snapshot_json` omits `project_id` and `PityDispatcher` snapshot metrics. | Remediating in Stage 4 |
| **H3** | High | `commands/orchestrator.rs:605-631` | On-demand `get_orchestrator_status` / `get_orchestrator_status_bin` ignore `backend.is_remote()`. | Remediating in Stage 4 |
| **H4** | High | `App.tsx:1181-1198` | `listenAgentEvents` passes raw unnormalized replay frames to `resolveSessionForEvent`. | Remediating in Stage 4 |
| **H5** | High | `sessionChatStore.ts:36-62,263-266` | `seenReplayOpIds` is global across repos/daemons and relies on numeric-string `Object.keys` order. | Remediating in Stage 4 |
| **H6** | High | `http_gateway/ws.rs:212-227` | WS `event_bus` branch drops `Lagged` and busy-spins at 100% CPU on `Closed`. | Remediating in Stage 4 |
| **H7** | High | `axis-chat-ddd-isolation.spec.ts:165-169`; `tauriMockStateful.ts:435-443` | E2E didn't assert `Aquila`, Pause/Resume persistence, or `file_locks`/`resource_locks`. | Remediating in Stage 4 |
| **M1** | Medium | `batch_and_eval_gate.rs:251-289`; `mapAgentEvent.ts` | Intra-turn `MessageSent` tool lifecycle events aren't parsed/routed by frontend. | Remediating in Stage 4 |
| **M2** | Medium | `http_gateway/rpc_tools.rs:163-171`; `floor_origin_tests.rs` | Missing HTTP bearer-token `Read` vs `Write` vs unauth test coverage. | Adding test in Stage 4 (root allowlist noted as follow-up) |
| **M3** | Medium | `mapAgentEvent.ts:138-157,214` | Missing `op_id` collapses to `'0'`; `Number("") === 0`; `id` cast `as unknown as number`. | Remediating in Stage 4 |
| **M4** | Medium | `sessionChatStore.ts:73-81,154-160` | `task_submitted` missing from `resolveSessionForEvent`; redundant re-normalization in `bufferPending`. | Remediating in Stage 4 |
| **M5** | Medium | `commands/orchestrator.rs:41-59`; `commands/axis_remote.rs:61-80` | Fixed 2s remote poll without backoff; silent `Lagged` drop in `axis_remote`. | Backoff in Stage 4 |
| **M6** | Medium | `tests/multi_repo_chaos.rs:188-231` | 16-task chaos loop is read-only; add concurrent acquire/release contention + `ReadOnly` rejection. | Remediating in Stage 4 |
| **M7** | Medium | `tauriMockStateful.ts:109,346-352` | Mock ignores `outcome` on `vox_resolve_approval` and omits top-level `compaction_audit`/`posture_audit` projection. | Remediating in Stage 4 |
| **L1** | Low | `gui_ops/dto/chat.rs:166-202` | `reply_metadata_json` lacks optional audit params (kept untouched to avoid cross-crate churn). | Deferred |
| **L2** | Low | `playwright.config.ts:42-45` | `reuseExistingServer` can reuse stale `1420` server when `VOX_E2E_PORT` is set. | Remediating in Stage 4 |
