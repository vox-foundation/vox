---
phase: 769-cross-model-zero-egress-e2e-proof-and-doubt-cycle-3-reconciliation
reviewed: "2026-12-30T23:47:00Z"
depth: standard
files_reviewed: 38
files_reviewed_list:
  - crates/vox-orchestrator/src/attention/interruption_policy.rs
  - crates/vox-orchestrator-mcp/tests/attention_risk_cross_model_e2e.rs
  - crates/vox-orchestrator/src/oversight/resolver.rs
  - crates/vox-orchestrator/src/feedback/store.rs
  - crates/vox-orchestrator/src/attention/budget.rs
  - crates/vox-orchestrator/src/attention/calibrator.rs
  - crates/vox-orchestrator/src/attention/mod.rs
  - crates/vox-orchestrator/src/models/spec.rs
  - crates/vox-orchestrator/src/gate.rs
  - crates/vox-orchestrator/src/qa.rs
  - crates/vox-orchestrator/src/types/tasks.rs
  - crates/vox-orchestrator/src/orchestrator.rs
  - crates/vox-orchestrator/src/orchestrator/core/mod.rs
  - crates/vox-orchestrator/src/orchestrator/accessors.rs
  - crates/vox-orchestrator/src/orchestrator/task_dispatch/submit/attention_fields.rs
  - crates/vox-orchestrator/src/orchestrator/task_dispatch/complete/success/gates.rs
  - crates/vox-orchestrator/src/runtime.rs
  - crates/vox-orchestrator-mcp/src/server_state.rs
  - crates/vox-orchestrator-mcp/src/attention_policy.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
  - crates/vox-orchestrator-mcp/src/chat_socrates_meta.rs
  - crates/vox-orchestrator-mcp/src/floor_gate.rs
  - crates/vox-orchestrator-mcp/src/dispatch.rs
  - crates/vox-orchestrator-mcp/src/dispatch_domains/tasks_core.rs
  - crates/vox-orchestrator-mcp/src/daemon_extra.rs
  - crates/vox-orchestrator-mcp/src/feedback_tools.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/system_prompt_vars.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/message/posture_and_routing.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/plan.rs
  - crates/vox-orchestrator-mcp/src/task_tools/submission.rs
  - crates/vox-orchestrator-mcp/src/task_tools/tests.rs
  - crates/vox-orchestrator-mcp/src/a2a_tools.rs
  - crates/vox-orchestrator-mcp/src/qa_tools.rs
findings:
  critical: 0
  warning: 0
  info: 5
  total: 5
status: issues_found
critical_open: 0
warning_open: 0
resolved_critical: 2
resolved_warning: 9
---

# Phase 769: Code Review Report

**Reviewed:** 2026-12-30T23:47:00Z  
**Depth:** standard  
**Files Reviewed:** 38  
**Status:** Resolved (`0 Critical open`, `0 Warning open`, `5 Info` non-blocking; `2 Critical` and `9 Warning` fixed under `--yes`)

## Summary

Read-only adversarial review completed over the exact 38 Milestone `v13.4` (`attention-risk-autonomy-v134`) source and test files, followed by automatic remediation (`--yes`) of all 2 Critical and 9 Warning findings.

**Conventions & Hygiene Checks:**
- Secret env vars (`vox_secrets::resolve_secret`): No new direct secret env var reads introduced in the reviewed `v13.4` paths.
- Banned crypto crates (`vox-crypto`): None imported in any of the 38 reviewed files.
- Hardcoded LLM vendor URLs: None introduced in the 38 reviewed files.
- Async safety (`block_on` / `block_in_place`): None present in the 38 reviewed files.
- Lock-ordering hygiene: Sequential lock/drop patterns across `populate_task_attention_fields`, `record_clarification_interrupt`, `ask_agent`, and `StreamTurnFinalizer` are sound.
- Known pre-existing / documented residuals skipped per `DOUBT-RECONCILIATION.md`: `C3-2` (`ExternalMcp` tightening on `RESOLVE_APPROVAL`), `C3-12` (`turn_events.rs::redact_and_truncate_preview` `"sk-"` substring mangling), and `C3-19` (legacy `build_volatile_turn_system_rider` `"HighLoad"` wording).

## Narrative Findings (AI reviewer)

### Critical Issues (All Resolved)

#### CR-01: `FLOOR-04` bypass via unseeded persisted posture (`gui.chat_posture.*`) and caller-override merge order — RESOLVED
- **Files:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs:84-110`, `crates/vox-orchestrator-mcp/src/chat_tools/plan.rs:215-285`, `crates/vox-orchestrator-mcp/src/task_tools/submission.rs:258-325`
- **Issue:** `plan_goal` persisted human-set `oversight_level` without updating `oversight_registry`, and `chat_message`/`submit_task` merged caller overrides before seeding `oversight_registry` from persisted posture.
- **Fix:** Seeded `oversight_registry` (escalate-only) from persisted `active_posture.oversight_level` before merging caller overrides across `chat_message`, `plan_goal`, and `submit_task`; synced `plan_goal` updates into `oversight_registry`; preserved persisted `"low"` risk against non-human loosening.

#### CR-02: Background `AiTaskProcessor` did not stop on `HighRiskConfirmation` / `Strict` `AllowStop` and ignored prior tool rejections — RESOLVED
- **Files:** `crates/vox-orchestrator/src/runtime.rs:1203-1525`
- **Issue:** `AiTaskProcessor::process` recorded the debit on `AllowStop` then fell through to `Verify`/`Decide` and returned `Ok(task.id)`; `had_terminal_guard_or_rejection` was hardcoded `false`.
- **Fix:** Tracked `had_terminal_guard_or_rejection` across phases when `dispatch_result` emits terminal guard/rejection markers; parked the task as `TaskStatus::BlockedOnApproval` and returned `Err` when `AllowStop` fires for `HighRiskConfirmation` or `Strict` (non-`NotPestering`).

### Warnings (All Resolved)

#### WR-01: `ClarificationPester` `utility_bps` scaling made `NeedsYou` unreachable under non-`Strict` oversight — RESOLVED
- **File:** `crates/vox-orchestrator/src/attention/interruption_policy.rs:766`
- **Fix:** Updated multiplier from `5000.0` to `10_000.0` so bounded high-gain clarifications can clear `Cautious`–`Relaxed` admission thresholds.

#### WR-02: `contains_high_risk_hazard` missed inflected `"delete"` forms and common destructive operations — RESOLVED
- **File:** `crates/vox-orchestrator/src/attention/interruption_policy.rs:359-374`
- **Fix:** Added `"git push"`, `"rm -rf"`, `"truncate"`, `"drop database"`, `"drop column"`, `"api key"`, `"private key"` and word-bounded checks for `delete`/`deletes`/`deleted`/`deleting`/`deletion`.

#### WR-03: `is_pure_informational_prompt` used unbounded substring matching for `ACTION_VERBS` — RESOLVED
- **File:** `crates/vox-orchestrator/src/attention/interruption_policy.rs:316-335`
- **Fix:** Trimmed trailing spaces from `"add"`/`"run"` and switched to `contains_word_bounded(&lower, v)`.

#### WR-04: `had_terminal_guard_or_rejection_in_turn` missed `TAINTED_FLOW_DENIED`, `SYSTEM_INTERVENTION`, and `tool_not_in_profile` — RESOLVED
- **File:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs:846-858`
- **Fix:** Added `TAINTED_FLOW_DENIED`, `SYSTEM_INTERVENTION`, and `tool_not_in_profile` to the terminal guard check.

#### WR-05: Unrecognized `decision` strings silently rejected `REV-<task_id>` in `tasks_core.rs` — RESOLVED
- **File:** `crates/vox-orchestrator-mcp/src/dispatch_domains/tasks_core.rs:134-146`
- **Fix:** Matched `"approve"|"approved"`, `"modify"|"modified"`, `"reject"|"rejected"` strictly and returned `ToolResult::<()>::err(...)` otherwise.

#### WR-06: `resolve_task_review_approval(tid, false)` left `Failed` tasks stranded in `queue.tasks` — RESOLVED
- **File:** `crates/vox-orchestrator/src/orchestrator/accessors.rs:673-698`
- **Fix:** Called `queue.mark_failed(task_id, "Rejected by human reviewer".into())` and fell back to `queue.cancel(task_id)` for queued `BlockedOnApproval` tasks.

#### WR-07: `FeedbackStore` could exceed `MAX_FEEDBACK_ITEMS` (512) — RESOLVED
- **File:** `crates/vox-orchestrator/src/feedback/store.rs:69-145`
- **Fix:** Enforced `while inner.items.len() >= MAX_FEEDBACK_ITEMS` with resolved -> withheld -> oldest fallback in both `register()` and `rehydrate_open()`.

#### WR-08: Stale boot-time `orchestrator_config` reads in `a2a_inbox` and `spawn_questioning_trace_from_socrates` — RESOLVED
- **Files:** `crates/vox-orchestrator-mcp/src/a2a_tools.rs:712`, `crates/vox-orchestrator-mcp/src/chat_socrates_meta.rs:403`
- **Fix:** Switched both to `state.live_attention_config()`.

#### WR-09: `RequireHumanBeforeContinue` discarded `decision.scaled_cost_ms()` in A2A and Q&A paths — RESOLVED
- **Files:** `crates/vox-orchestrator-mcp/src/a2a_tools.rs:355`, `crates/vox-orchestrator-mcp/src/a2a_tools.rs:852`, `crates/vox-orchestrator-mcp/src/qa_tools.rs:286`
- **Fix:** Used `decision.scaled_cost_ms().max(1)` consistently across `a2a_send`, `a2a_broadcast`, and `ask_agent`.

### Info (Non-Blocking Follow-Ups)

#### IN-01: Out-of-range signal metrics and no-op `promote_withheld` in `feedback_tools.rs`
- **File:** `crates/vox-orchestrator-mcp/src/feedback_tools.rs:24,74,186,287`
- **Issue:** `expected_user_cost: 3.0` and `effective_complexity: 30.0` exceed documented ranges before clamping; line 287 `promote_withheld(|item| item.surface)` is an identity no-op.
- **Fix:** Normalize into `[0.0, 1.0]` / `[0.0, 10.0]` and remove or wire the `promote_withheld` call.

#### IN-02: `AttentionInbox::push_bounded` can evict hard-floor verdicts from `needs_you`
- **File:** `crates/vox-orchestrator/src/oversight/resolver.rs:617-622`
- **Issue:** FIFO `pop_front()` at `256` items could evict an older `floor_or_tier == "hard_floor"` entry.
- **Fix:** Evict the oldest non-hard-floor entry first before falling back to `pop_front()`.

#### IN-03: `AdmissionCandidate::item_id` collides within the same millisecond
- **File:** `crates/vox-orchestrator/src/attention/interruption_policy.rs:565,605,638,708,769`
- **Issue:** Format `pester-*-{now_ms}` reuses the same ID when two candidates evaluate in the same millisecond.
- **Fix:** Include `agent_id_label` and a monotonic suffix or caller-supplied ID.

#### IN-04: SSE continuation fallback to unary `llm_chat` leaves `resumable_streams` empty
- **File:** `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs:63-83`
- **Issue:** If a continuation iteration falls back to unary `llm_chat` after clearing the stream buffer, `resumable_streams` finishes empty while `chat_message` returns the full reply.
- **Fix:** Append a `TextDelta` with unary `resp.content` when `stream_final_answer` is `None`.

#### IN-05: Non-floor-lifted `Strict` `Review` tasks remain self-attestable in `check_approval_gate`
- **File:** `crates/vox-orchestrator/src/orchestrator/task_dispatch/complete/success/gates.rs:91-99`
- **Issue:** `check_approval_gate` only enforces `human_inbox_resolved` when `stamp.is_floor_lifted == true`.
- **Fix:** Also check `stamp.stamped_level == OversightLevel::Strict` if `Strict` is intended to reject agent self-attestation.

---

_Reviewed: 2026-12-30T23:47:00Z_  
_Reviewer: code-reviewer (gsd-code-reviewer)_  
_Depth: standard_
