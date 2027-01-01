# Requirements — Milestone `v13.5`

**Milestone:** Vox Axis Attention Inbox, Live Oversight/Calibrator Loop, `REV-<task_id>` Review UX & `v13.4` Hardening  
**Workstream:** `axis-attention-oversight-gui-v135`  
**Phase Range:** `770–773` (`4` phases, `15` requirements)  
**Base:** `origin/main` (`ea99a1be3411aa67df7ab8a334df5194c5ea62c1`, post-PR `#1022` `v13.4`)

## `v13.5` Requirements

### Backend Hardening & Provenance Closure (`Phase 770`)

- [x] **HARDEN-01**: Bearer-authenticated TCP `orch.tool_call` and `RESOLVE_APPROVAL` requests with `!agent_origin` run inside `with_human_remote_operator(...)` in `crates/vox-orchestrator-mcp/src/daemon_extra.rs` (single-tenant daemon bearer token boundary: callers holding the bearer token that omit `agent_origin` are trusted as the human remote operator), `refuse_agent_floor_resolution` (`C3-2`) rejects every caller where `!CallerOrigin::resolve(in_agent_origin()).is_authenticated_human()`, and `vox_gui_preference_set` writes to `gui.chat_posture*` require `is_authenticated_human()` and immediately sync `oversight_registry.set_session_level(...)` so human `Strict -> Relaxed/Standard` lowering takes effect immediately.
- [x] **HARDEN-02**: `vox_resolve_feedback` enforces `is_authenticated_human()`; producers record originating `InterruptionChannel`, `pester_kind`, `auto_steered`, and `correlation_id` in `FeedbackRequest.meta` across `agent_loop.rs`, `runtime.rs`, `a2a_tools.rs`, `qa_tools.rs`, and `feedback_tools.rs` (`chat_tools/plan.rs` emits `record_attention_event` directly without `feedback().register`); `FeedbackAction::Answer { option, text }` delivers back to `state.steered_prompts` (for `session_id`) and `state.orchestrator.qa_router()` (for `correlation_id`, plus A2A forwarding when `agent_id != 0`); answering a `Surface::Withheld` item calibrates its originating channel upward while `Skip` calibrates downward; and `feedback_tools.rs` normalizes `expected_user_cost` (`[0.0, 1.0]`) and `effective_complexity` (`[0.0, 10.0]`) (`IN-01`).
- [x] **HARDEN-03**: `AttentionInbox::push_bounded` evicts the oldest non-`hard_floor` entry before falling back to `pop_front()` (`IN-02`), `AdmissionCandidate::item_id` includes `agent_id_label` plus a monotonic `AtomicU64` sequence to prevent same-millisecond collisions (`IN-03`), and `check_approval_gate` enforces `human_inbox_resolved` (`REV-<task_id>`) when `stamp.is_floor_lifted || stamp.stamped_level == OversightLevel::Strict` (`IN-05`).
- [x] **HARDEN-04**: Unary fallback replies after continuation stream reset clear partial failed stream chunks and append a `TextDelta` with `resp.content` into `resumable_streams` and `resumable_stream_registry` (`IN-04`), and `redact_and_truncate_preview` enforces a non-ASCII-alphanumeric left token boundary before `"sk-"` (`C3-12`) so identifiers like `"task-123456789"` and `"attention-risk-"` are preserved while `"sk-proj-..."` and `"sk-ant-..."` are redacted.
- [x] **HARDEN-05**: `contracts/gui/turn-event-kinds.v1.json` defines `"pester_auto_steered"` (`required: ["pester_kind", "oversight_level", "suppressed_count"]`, `optional: ["feedback_id", "channel", "reason"]`, keeping `golden_turn` unchanged), and `chat_tools/chat/turn_events.rs` + `agent_loop.rs` emit `pester_auto_steered_event` whenever `AutoReplyAndContinue` fires.

### Honest `NeedsYou` Inbox & Suppressed-Pester Calibrator Teaching UI (`Phase 771`)

- [x] **INBOX-UI-01**: `crates/vox-gui/ui/src/components/surfaces/NeedsYou/NeedsYouSurface.tsx` removes all hardcoded demo data (`LIVE_TOPOLOGY_NODES` fake models/velocities, static `'3 Running'` / `'100% Healthy'` KPI strings, and the fake `PolicyGuard::strict_with_audit()` fallback diff), deriving KPIs and diff/empty states strictly from live `useAttentionInbox` and `getTaskDiff` responses and passing `honestyScan`.
- [x] **INBOX-UI-02**: `crates/vox-gui/ui/src/transport.ts` parses `costMs`, `sessionId`, `createdAtMs`, and `meta` (`channel`, `pesterKind`, `autoSteered`, `policyReason`) on `FeedbackRow`, and `withheld` cards in `FeedbackCard.tsx` and `NeedsYouSurface.tsx` display `[Auto-Steered]` channel/info-gain badges plus 1-click **"Should have asked — Answer…"** and **"Good auto-steer (Keep suppressing)"** calibrator teaching actions.
- [x] **INBOX-UI-03**: The `"Answer…"` button in `crates/vox-gui/ui/src/components/surfaces/NeedsYou/FeedbackCard.tsx` opens an inline free-text answer input with `Send Answer` (`{ action: 'answer', option: null, text }`) while keeping `"Open context"` as a distinct action.

### `REV-<task_id>` Review Approvals & Inline Chat Anti-Pester Visibility (`Phase 772`)

- [x] **CHAT-UI-01**: `ApprovalsInspectorPane.tsx` and `ApprovalsView.tsx` classify `REV-<task_id>` / `tool === 'orchestrator.task_review'` (and legacy `'task_review_gate'`) as `'task_review'` (`REVIEW GATE` badge, never `'read_only' / AUTO`), hide the repository tool-allowlist checkbox for `REV-*` entries, add a `'reviews'` queue filter alongside `'all'` and `'shell'`, and support on-demand working-tree diff preview via `getTaskDiff()` labeled as the shared repo working-tree diff.
- [x] **CHAT-UI-02**: `crates/vox-gui/ui/src/lib/turnEvents.ts`, `ChatTurnEventRow.tsx`, and `turnEventContract.test.tsx` render `pester_auto_steered` inline in the chat transcript (`auto-steered · <kind> suppressed · continued`) with a `"Review in Needs You"` navigation button.
- [x] **CHAT-UI-03**: `AttentionBudgetMeter.tsx` and `ChatSurface.tsx` surface live `withheldCount` alongside `waitingQuestions` and `blockedTasks` (including `REV-*` review gates) with click-through navigation to `NeedsYou`.
- [x] **CHAT-UI-04**: `Loquela` 5-level `OversightLevel` (`relaxed`..`strict`) round-trips posture sync (`set_session_chat_posture` -> `vox_gui_preference_set` -> daemon `oversight_registry`, without overwriting `gui.chat_posture.default` for per-session saves) and passes targeted Vitest (`Loquela.test.tsx`, `ChatTurnEventRow.test.tsx`, `ApprovalsView.test.tsx`, `NeedsYouSurface.test.tsx`, `AttentionBudgetMeter.counts.test.tsx`) plus `pnpm --dir crates/vox-gui/ui typecheck`.

### Cross-Stack E2E Proof & Adversarial Close-Out (`Phase 773`)

- [x] **PROOF-01**: `crates/vox-orchestrator-mcp/tests/attention_risk_cross_model_e2e.rs` deterministically proves daemon human `Strict -> Relaxed` lowering vs agent `FLOOR-04` refusal, `pester_auto_steered` turn event emission, `vox_resolve_feedback(Skip)` downward + `vox_resolve_feedback(Answer)` -> `steered_prompts` delivery + upward `AttentionCalibrator` gain shift, explicit `Strict` `REV-<id>` self-attestation block, and `"sk-"` word-boundary redaction.
- [x] **PROOF-02**: Targeted Playwright E2E spec (`crates/vox-gui/ui/e2e/attention-oversight-v135.spec.ts`), targeted Vitest suites, `honestyScan`, and `pnpm --dir crates/vox-gui/ui typecheck` pass covering `NeedsYouSurface` (`NeedsYou` + `Withheld` teaching loop), `ApprovalsView` (`REV-42` `task_review`), and `ChatTurnEventRow` (`pester_auto_steered`).
- [x] **PROOF-03**: Fresh-context adversarial Doubt/Code Review over the full `v13.5` diff against `origin/main` resolves all `Critical`/`Warning` findings to `0 open`, and `cargo clippy --broker-run-timeout 1800 -p vox-orchestrator -p vox-orchestrator-mcp -p vox-gui --all-targets --locked -- -D warnings` exits `0`.

## Future Requirements

- Clean mainline transplant of stranded `v13.1` (`effective_repo` confinement, `CapsuleRepoMode::ReadOnly`, project-scoped allowlists) and `v13.3` (live `Hopper -> AgentFleet`, `TaskInspectorDrawer`, `PromptEnvelopeInspectorModal`, zero-mock `SubAgentsView`, live-daemon Playwright harness) after `v13.2` dispatch/catalog waves land (`v13.6`).
- Clean mainline transplant of stranded `v12.3 + v12.9` Populi mesh fencing, `HybridClutchMode`, and 3-column Axis Mesh Manager UI.
- MENS autonomous session-trace learner (`TrainingRecordV2` from `vox.trace_event.v1`) and `rust`/`harness` QLoRA spoke promotion (`p < 0.05` McNemar gate).

## Out of Scope

- Adding new MCP tool names to `contracts/operations/catalog.v1.yaml` or `crates/vox-orchestrator-mcp/src/dispatch.rs` — deferred to avoid colliding with active `v13.2` (`skills-mcp-reality-v132`) worktrees.
- Transplanting `v13.1`/`v13.3` or `v12.3`/`v12.9` code from diverged `wip/v104`-based branches during `v13.5`.
- Modifying `golden_turn` in `contracts/gui/turn-event-kinds.v1.json`.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `HARDEN-01` | Phase 770 | Complete (Verified) |
| `HARDEN-02` | Phase 770 | Complete (Verified) |
| `HARDEN-03` | Phase 770 | Complete (Verified) |
| `HARDEN-04` | Phase 770 | Complete (Verified) |
| `HARDEN-05` | Phase 770 | Complete (Verified) |
| `INBOX-UI-01` | Phase 771 | Complete (Verified) |
| `INBOX-UI-02` | Phase 771 | Complete (Verified) |
| `INBOX-UI-03` | Phase 771 | Complete (Verified) |
| `CHAT-UI-01` | Phase 772 | Complete (Verified) |
| `CHAT-UI-02` | Phase 772 | Complete (Verified) |
| `CHAT-UI-03` | Phase 772 | Complete (Verified) |
| `CHAT-UI-04` | Phase 772 | Complete (Verified) |
| `PROOF-01` | Phase 773 | Complete (Verified) |
| `PROOF-02` | Phase 773 | Complete (Verified) |
| `PROOF-03` | Phase 773 | Complete (Verified) |
