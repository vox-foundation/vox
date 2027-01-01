# Roadmap — Milestone `v13.5`

**Milestone:** Vox Axis Attention Inbox, Live Oversight/Calibrator Loop, `REV-<task_id>` Review UX & `v13.4` Hardening  
**Workstream:** `axis-attention-oversight-gui-v135`  
**Phase Range:** `770–773` (`4` phases, `15/15` requirements mapped, zero collision with `v13.0` `735–744`, `v13.1` `745–750`, `v13.2` `751–756`, `v13.3` `757–764`, or `v13.4` `765–769`)  
**Base:** `origin/main` (`ea99a1be3411aa67df7ab8a334df5194c5ea62c1`)  
**Target Isolation:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=axis-attention-oversight-gui-v135`

## Phase Dependency DAG

- `770` (`[SEQUENTIAL]` backend provenance, calibrator answer delivery, residuals & `pester_auto_steered` event contract) -> unlocks `771` and `772`
- `771` (`NeedsYou/` + `transport.ts` feedback row parsing) and `772` (`Approvals/` + `Chat/` + `AttentionBudgetMeter.tsx`) are `[PARALLEL-SAFE]` across disjoint UI directories
- `771` + `772` -> unlock `773` (`[SEQUENTIAL]` cross-stack E2E, Playwright spec, adversarial Doubt/Code Review, `clippy -D warnings`)

## Phase Summary

| Phase | Mode | Status | Goal | Requirements | Success Criteria |
|---|---|---|---|---|---|
| **770** | `[SEQUENTIAL]` | `[x]` Complete | Close `v13.4` provenance (`C3-2`), calibrator answer delivery, `IN-01..05`, `C3-12`, and emit `pester_auto_steered` | `HARDEN-01..05` | 4/4 |
| **771** | `[PARALLEL-SAFE]` w/ `772` | `[x]` Complete | Remove `NeedsYouSurface` demo data and ship suppressed-pester teaching cards + inline answer input | `INBOX-UI-01..03` | 3/3 |
| **772** | `[PARALLEL-SAFE]` w/ `771` | `[x]` Complete | Classify `REV-<task_id>` review gates in `ApprovalsView`, render `pester_auto_steered` in Chat, surface `withheldCount`, verify `Loquela` oversight sync | `CHAT-UI-01..04` | 4/4 |
| **773** | `[SEQUENTIAL]` | `[x]` Complete | Prove end-to-end Rust + GUI + Playwright flows and close fresh-context adversarial review to `0 Critical / 0 Warning` | `PROOF-01..03` | 3/3 |

## Phase Details

### Phase 770: `v13.4` Provenance, Calibrator Answer Delivery & Backend Residual Hardening
**Goal:** Close every residual `v13.4` security/correctness item without adding new MCP tool names (`catalog.v1.yaml` / `dispatch.rs` untouched), wire human feedback answers back to `steered_prompts`/`qa_router` + calibrator, and emit `pester_auto_steered` turn events.  
**Depends on:** None  
**Requirements:** `HARDEN-01`, `HARDEN-02`, `HARDEN-03`, `HARDEN-04`, `HARDEN-05`  
**Primary Files:**
- `crates/vox-orchestrator-mcp/src/daemon_extra.rs`
- `crates/vox-orchestrator-mcp/src/floor_gate.rs`
- `crates/vox-orchestrator-mcp/src/feedback_tools.rs`
- `crates/vox-orchestrator-mcp/src/a2a_tools.rs`
- `crates/vox-orchestrator-mcp/src/qa_tools.rs`
- `crates/vox-orchestrator-mcp/src/chat_tools/plan.rs`
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/turn_events.rs`
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs`
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs`
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs`
- `crates/vox-orchestrator/src/oversight/resolver.rs`
- `crates/vox-orchestrator/src/attention/interruption_policy.rs`
- `crates/vox-orchestrator/src/orchestrator/task_dispatch/complete/success/gates.rs`
- `crates/vox-orchestrator/src/runtime.rs`
- `contracts/gui/turn-event-kinds.v1.json`

**Success Criteria:**
1. Non-human callers are refused by `refuse_agent_floor_resolution`, `vox_resolve_feedback`, and `vox_user_pref_set` (`gui.chat_posture*`); authenticated TCP human calls (`!agent_origin`) lower `Strict -> Relaxed/Standard` immediately inside `oversight_registry`.
2. Resolving a `Surface::Withheld` feedback item with `Answer` delivers text to `steered_prompts` / `qa_router`, shifts the originating `InterruptionChannel` upward, and `IN-01..03` / `IN-05` pass targeted unit tests in `vox-orchestrator` and `vox-orchestrator-mcp`.
3. Unary fallback after continuation reset populates `resumable_streams` (`IN-04`), and `redact_and_truncate_preview` preserves `"task-123456789"` / `"attention-risk-"` while scrubbing `"sk-proj-..."` / `"sk-ant-..."` (`C3-12`).
4. `pester_auto_steered` validates against `contracts/gui/turn-event-kinds.v1.json` with `golden_turn` unchanged and is emitted whenever `PesterAutoAction::InjectContinuation` fires.

### Phase 771: Honest `NeedsYou` Attention Inbox & Suppressed-Pester Calibrator Teaching UI
**Goal:** Eliminate fake demo state from `NeedsYouSurface`, parse rich feedback metadata, and let operators teach the `AttentionCalibrator` or answer inline directly from `NeedsYou` / `Withheld` cards.  
**Depends on:** Phase 770  
**Requirements:** `INBOX-UI-01`, `INBOX-UI-02`, `INBOX-UI-03`  
**Primary Files:**
- `crates/vox-gui/ui/src/transport.ts`
- `crates/vox-gui/ui/src/components/surfaces/NeedsYou/NeedsYouSurface.tsx`
- `crates/vox-gui/ui/src/components/surfaces/NeedsYou/FeedbackCard.tsx`
- `crates/vox-gui/ui/src/components/surfaces/NeedsYou/__tests__/NeedsYouSurface.test.tsx`
- `crates/vox-gui/ui/src/components/surfaces/NeedsYou/__tests__/FeedbackCard.test.tsx`

**Success Criteria:**
1. `NeedsYouSurface.tsx` contains zero hardcoded `LIVE_TOPOLOGY_NODES`, `'3 Running'`/`'100% Healthy'` strings, or fake `PolicyGuard::strict_with_audit()` diffs and passes `honestyScan`.
2. `withheld` cards display `[Auto-Steered]` channel/info-gain metadata and expose 1-click **"Should have asked — Answer…"** and **"Good auto-steer (Keep suppressing)"** actions wired to `vox_resolve_feedback`.
3. Clicking `"Answer…"` opens an inline free-text input that submits `{ action: 'answer', option: null, text }` while preserving `"Open context"` separately.

### Phase 772: `REV-<task_id>` Task Review Approvals UX & Inline Chat Anti-Pester Visibility
**Goal:** Surface `REV-<task_id>` review approvals distinctly in `ApprovalsView`, render `pester_auto_steered` events inline in Chat, show `withheldCount` in `AttentionBudgetMeter`, and verify `Loquela` 5-level oversight round-trip sync.  
**Depends on:** Phase 770  
**Requirements:** `CHAT-UI-01`, `CHAT-UI-02`, `CHAT-UI-03`, `CHAT-UI-04`  
**Primary Files:**
- `crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsInspectorPane.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsView.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Approvals/ApprovalsView.test.tsx`
- `crates/vox-gui/ui/src/lib/turnEvents.ts`
- `crates/vox-gui/ui/src/components/surfaces/Chat/ChatTurnEventRow.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Chat/ChatTurnEventRow.test.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Chat/turnEventContract.test.tsx`
- `crates/vox-gui/ui/src/components/surfaces/AttentionBudgetMeter.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx`
- `crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.test.tsx`

**Success Criteria:**
1. `REV-<task_id>` / `task_review_gate` entries classify as `'task_review'` (`REVIEW GATE`), hide the repository allowlist checkbox, appear under the new `'reviews'` filter, and load working-tree diffs via `getTaskDiff()`.
2. `ChatTurnEventRow` renders `pester_auto_steered` chips with a `"Review in Needs You"` jump action and matches `contracts/gui/turn-event-kinds.v1.json`.
3. `AttentionBudgetMeter` displays live `withheldCount` alongside `waitingQuestions` and `blockedTasks` with click-through to `NeedsYou`.
4. Targeted Vitest suites and `pnpm --dir crates/vox-gui/ui typecheck` pass cleanly including `Loquela` 5-level `OversightLevel` round-trip sync.

### Phase 773: Cross-Stack E2E Proof, Playwright Verification & Adversarial Doubt Reconciliation
**Goal:** Prove every `v13.5` behavior deterministically across Rust E2E tests and Playwright Chromium UI tests, clear fresh-context Doubt/Code Review to `0 Critical / 0 Warning`, and verify clean `clippy -D warnings`.  
**Depends on:** Phase 771, Phase 772  
**Requirements:** `PROOF-01`, `PROOF-02`, `PROOF-03`  
**Primary Files:**
- `crates/vox-orchestrator-mcp/tests/attention_risk_cross_model_e2e.rs`
- `crates/vox-gui/ui/e2e/` (targeted `v13.5` attention/oversight/review spec)

**Success Criteria:**
1. `attention_risk_cross_model_e2e` passes deterministically covering human lowering vs agent `FLOOR-04` refusal, `pester_auto_steered`, feedback answer -> `steered_prompts` + calibrator shift, `Strict` `REV-<id>` self-attestation block, and `"sk-"` word-boundary redaction.
2. Targeted Playwright spec, Vitest tests, `honestyScan`, and `pnpm --dir crates/vox-gui/ui typecheck` pass.
3. Fresh-context Doubt/Code Review closes all `Critical`/`Warning` findings (`0 open`) and `cargo clippy --broker-run-timeout 900 -p vox-orchestrator -p vox-orchestrator-mcp -p vox-gui --all-targets --locked -- -D warnings` exits `0`.
