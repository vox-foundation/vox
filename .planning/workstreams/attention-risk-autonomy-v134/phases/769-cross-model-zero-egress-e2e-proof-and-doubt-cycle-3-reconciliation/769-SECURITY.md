---
phase: 769-cross-model-zero-egress-e2e-proof-and-doubt-cycle-3-reconciliation
milestone: v13.4
stream: attention-risk-autonomy-v134
status: passed
threats_open: 0
reviewed: "2026-12-30"
---

# Phase 769 Security Verification — Milestone `v13.4`

## Threat Register & Mitigations

| ID | Threat | Mitigation | Status |
|---|---|---|---|
| `T-769-01` | Non-human agent callers lowering `OversightLevel`, loosening `RiskPosture`, or persisting `gui.chat_posture.*` | Enforced `FLOOR-04` provenance via `CallerOrigin::resolve(in_agent_origin()).is_authenticated_human()` in `chat_message`, `submit_task`, and `chat_tools/plan.rs`; 4-arg `OversightSessionRegistry::set_session_level` rejects non-human lowerings while permitting escalations. | Closed |
| `T-769-02` | Self-approval bypass of floor-lifted background tasks or spoofed `REV-<task_id>` resolution | `floor_gate::refuse_agent_floor_resolution` refuses `REV-<tid>` from agent callers; `Orchestrator::resolve_task_review_approval` gates strictly on `TaskStatus::BlockedOnApproval`; `tasks_core` and `daemon_extra` gate DB resolve + `ApprovalResolved` oplog on `if resolved`; `BG-02b` enforces `human_inbox_resolved`. | Closed |
| `T-769-03` | Anti-pester auto-continuation overriding `plan`, `dry_run`, `ReadOnly` repo mode, or terminal hard-guard rejections | `read_only_turn_permission_mode_for_repo` checks `CapsuleRepoMode::ReadOnly`; `resolve_dispatch_permission_mode` checks `Cautious\|Strict\|Low` before `Relaxed\|Trusted\|High`; `run_agent_turn` and `AiTaskProcessor` short-circuit on `is_read_only_or_plan` and `had_terminal_guard_or_rejection`. | Closed |
| `T-769-04` | Unbounded memory growth or lock-ordering deadlocks across attention/feedback/QA stores | `AttentionInbox` prunes idle keys and caps deques at `256` with 15m sliding windows; `FeedbackStore` bounds items at `512`; `QARouter` uses a single lock with a `128`-entry resolved ring; `populate_task_attention_fields` reads locks sequentially; `record_clarification_interrupt` drops write guard before `record_attention_event`. | Closed |
| `T-769-05` | Destructive confirmation prompts suppressed silently by attention budgeting | `PesterKind::HighRiskConfirmation` sets `is_hard_floor: true, is_blocking: true` prior to utility suppression, using word-bounded hazard matching (`contains_word_bounded(lower_reply, "delete")`). | Closed |

## Residual Tracked Hardening (Non-Blocking)
- As noted in `DOUBT-RECONCILIATION.md` (C3-2), tightening `daemon_extra.rs` `RESOLVE_APPROVAL` to require explicit authenticated-human caller role even when `agent_origin == false` is tracked for a follow-up once every local test daemon sets `VOX_MCP_CALLER_ROLE`. Stdio MCP sets `agent_origin: true`, and HTTP gateway wraps untrusted external callers in `with_untrusted_external_mcp`.
