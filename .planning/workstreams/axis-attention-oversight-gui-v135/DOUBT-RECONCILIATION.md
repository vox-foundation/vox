# Doubt & Adversarial Code Review Reconciliation — Milestone `v13.5`

**Workstream:** `axis-attention-oversight-gui-v135`  
**Branch:** `feat/v13.5-axis-attention-oversight-gui`  
**Base:** `origin/main` (`ea99a1be3411aa67df7ab8a334df5194c5ea62c1`, post-PR `#1022` `v13.4`)  
**Reviewer:** Fresh-context `code-reviewer` (`cd811cc2-b9a0-4d05-b403-476ce62f33a3`, read-only 5-axis adversarial audit)  
**Final Status:** `0 Critical / 0 Warning` open (`16/16` findings reconciled or documented)

## Scope & Contract Boundaries

- **Zero new MCP tool names:** `contracts/operations/catalog.v1.yaml` and `crates/vox-orchestrator-mcp/src/dispatch.rs` have zero diff against `origin/main` (deconflicted from `v13.2` `skills-mcp-reality-v132`).
- **`golden_turn` preserved:** `contracts/gui/turn-event-kinds.v1.json` adds `"pester_auto_steered"` without altering `golden_turn`.
- **Single pre-existing lint cleanup:** Removed unused import `list_sessions_impl` from `crates/vox-gui/src/commands/chat_arena_branch.rs` (pre-existing from `#983`) so the full 3-crate `clippy -D warnings` gate exits `0`.

## `v13.4` Residuals Closed

| ID | Summary | Primary Implementation |
|---|---|---|
| `C3-2` | Tighten `refuse_agent_floor_resolution` to require `is_authenticated_human()` and wrap bearer-authenticated TCP `!agent_origin` calls in `with_human_remote_operator(...)` | `crates/vox-orchestrator-mcp/src/floor_gate.rs`, `daemon_extra.rs`, `gui_ops/prefs.rs`, `feedback_tools.rs` |
| `C3-12` | Left non-ASCII-alphanumeric token boundary before `"sk-"` in `redact_and_truncate_preview` so identifiers like `"task-123456789"` are preserved while `"sk-proj-..."` / `"sk-ant-..."` are scrubbed | `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs` |
| `IN-01` | Normalize `expected_user_cost` (`0.35`, `[0.0, 1.0]`) and `effective_complexity` (`3.0`, `[0.0, 10.0]`) in `feedback_tools.rs` | `crates/vox-orchestrator-mcp/src/feedback_tools.rs` |
| `IN-02` | `AttentionInbox::push_bounded` evicts oldest non-`"hard_floor"` entry before falling back to `pop_front()` | `crates/vox-orchestrator/src/oversight/resolver.rs` |
| `IN-03` | `AdmissionCandidate::item_id` uses `agent_id_label` + monotonic `AtomicU64` sequence to avoid same-ms collisions | `crates/vox-orchestrator/src/attention/interruption_policy.rs` |
| `IN-04` | Unary fallback after continuation reset clears partial stream chunks and hydrates `resumable_streams` + `resumable_stream_registry` | `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs` |
| `IN-05` | `can_complete_background_review` / `check_approval_gate` require `human_inbox_resolved` when `stamp.is_floor_lifted \|\| stamp.stamped_level == OversightLevel::Strict` | `crates/vox-orchestrator/src/oversight/resolver.rs`, `orchestrator/task_dispatch/complete/success/gates.rs` |

## Adversarial Code Review Findings (`16/16` Reconciled)

### Critical (`2/2` Fixed)
1. **`salvage_and_stream.rs` (`IN-04` compile mismatches)** — Updated `start_turn` to 2 arguments `(thread_id, run_id)`, switched `chunks_since` to `replay_after`, and changed `c.delta` to `c.payload`. Verified via `vox-orchestrator-mcp --lib` (`59/59`).
2. **`NeedsYouSurface.tsx` ("Bulk approve low-risk" blind approval)** — Restricted bulk approval strictly to entries where `!isTaskReviewApproval(a.approval_id, a.tool)`, `!a.summary.startsWith('[floor:')`, and `classifyApprovalRisk(a.tool, a.approval_id) === 'read_only'`. Verified via Vitest and Playwright E2E.

### Warning (`9/9` Fixed)
3. **`salvage_and_stream.rs` (partial chunk concatenation on unary fallback)** — Called `reset_resumable_stream_for_continuation` before hydrating the unary fallback text into `resumable_streams` and `resumable_stream_registry`.
4. **`ChatSurface.tsx` (`defaultCollapsed` ignored `withheldCount`)** — Added `!(attention?.withheld.length)` guard so auto-steered chips and `"Review inbox"` stay visible when withheld items exist.
5. **`Pill.tsx` / `AttentionBudgetMeter.tsx` (invalid `PhaseKind` `'Clarification'`)** — Added `'Clarification'` to `PhaseKind` and `PHASE_TONE`.
6. **`ApprovalsView.tsx` / `NeedsYouSurface.tsx` (`getTaskDiff()` repo-wide scope)** — Explicitly labeled the diff preview as the shared repo working-tree diff.
7. **`ApprovalsInspectorPane.tsx` (`orchestrator.task_review` vs `'task_review_gate'` drift)** — Updated `isTaskReviewApproval` to match `REV-` prefix, `'orchestrator.task_review'`, and legacy `'task_review_gate'`.
8. **`runtime.rs` / `agent_loop.rs` (`pester_kind` wire format drift)** — Added shared `PesterKind::as_wire_str(&self) -> &'static str` and used it consistently across producers.
9. **`context_budget.rs` / `prefs.rs` (per-session posture overwriting global default)** — Stopped `set_posture_impl` from writing `gui.chat_posture.default` on per-session saves; verified by `session_chat_posture_round_trips_and_syncs_default_and_strategy` (`vox-gui` `6/6`).
10. **`NeedsYouSurface.tsx` (Doubt Escalation card targeting non-doubts)** — Scoped count and `overrule` / `let_verify` actions strictly to `i.kind === 'doubt'`.
11. **`FeedbackCard.tsx` (inline answer cleared before async completion)** — Awaits `onResolve` and only clears/collapses on resolution success.

### Info (`5/5` Aligned / Documented)
12. **`daemon_extra.rs` single-tenant bearer boundary** — Documented in `REQUIREMENTS.md` (`HARDEN-01`): constant-time bearer auth gates `ExtraDispatch`; callers holding the bearer token that omit `agent_origin` are trusted as the human remote operator.
13. **`REQUIREMENTS.md` `HARDEN-02` wording drift** — Aligned to reflect `correlation_id` (no `question_id` field) and `chat_tools/plan.rs` emitting `record_attention_event` directly without `feedback().register`.
14. **`NeedsYouSurface.tsx` residual copy/typo** — Removed outdated `"and live execution DAG"` phrasing and fixed `"gate ·oversight"` spacing.
15. **`FeedbackCard.tsx` `pesterKind` & button label** — Rendered parsed `pesterKind` in withheld metadata and aligned button label (`"Good auto-steer (Keep suppressing)"`).
16. **Playwright `pester_auto_steered` note** — `e2e/attention-oversight-v135.spec.ts` verifies `ApprovalsView` (`REV-42`) and `NeedsYouSurface` (`FB-W42`); `ChatTurnEventRow` (`pester_auto_steered`) is covered by `ChatTurnEventRow.test.tsx` and `turnEventContract.test.tsx`.

## E2E Test Fixes During Phase 773 Verification
- **`attention_risk_cross_model_e2e.rs` (`rejected_write_hits`)** — Scoped Scenario 2's LLM hit counter to `REJECTED_WRITE_TEST` requests because detached `tokio::spawn(harness_issue_judge::judge(...))` calls raced global `MockLlmState::hits`.
- **`attention_risk_cross_model_e2e.rs` (bidirectional calibration proof)** — Verified both downward (`15` `Skip` resolutions driving `chat_clarification_gain_offset_bits < 0.0`) and upward (`60` `Answer` resolutions driving `chat_clarification_gain_offset_bits > 0.0`) live calibration after earlier Scenario 1/2 turns had saturated the offset at `+0.05`.

## Verification Evidence Matrix

| Gate | Scope | Result |
|---|---|---|
| `vox-orchestrator` lib tests | `oversight`, `attention`, `gate`, `qa`, `check_approval_gate`, `feedback`, `runtime`, `interruption_policy`, `calibrator`, `recalibrate` | `ok. 222 passed; 0 failed` |
| `vox-orchestrator-mcp` lib tests | `floor_gate`, `prefs`, `feedback_tools`, `turn_events`, `salvage_and_stream`, `daemon_extra`, `turn_trace` (incl. `golden_turn` contract tests) | `ok. 59 passed; 0 failed` |
| `vox-orchestrator-mcp` integration tests | `--test it -- floor_entry_points doubt_task_oplog daemon_extra` | `ok. 12 passed; 0 failed` |
| `vox-orchestrator-mcp` cross-model E2E | `--test attention_risk_cross_model_e2e` | `ok. 2 passed; 0 failed` |
| `vox-gui` unit tests | `context_budget` (incl. per-session posture non-overwrite assertion) | `ok. 6 passed; 0 failed` |
| `cargo clippy --all-targets --locked -- -D warnings` | `-p vox-orchestrator -p vox-orchestrator-mcp -p vox-gui` | `exit 0` (`0` warnings) |
| UI Vitest | `8/8` affected suites (`95/95`), `Loquela.test.tsx` (`51/51`), `surfaceHonesty.guard.test.ts`, `turnEventContract.test.tsx` | `passed` |
| UI TypeScript & build | `pnpm --dir crates/vox-gui/ui typecheck` + `build` | `exit 0` |
| Playwright Chromium E2E | `crates/vox-gui/ui/e2e/attention-oversight-v135.spec.ts` | `2 passed` |
| Contract hygiene | `contracts/operations/catalog.v1.yaml` & `crates/vox-orchestrator-mcp/src/dispatch.rs` | `0` diff vs `origin/main` |
| Privacy guard (`soc_guard`) | Host home-path scan on `.planning/workstreams/axis-attention-oversight-gui-v135` | `exit 1` (`0` matches) |
