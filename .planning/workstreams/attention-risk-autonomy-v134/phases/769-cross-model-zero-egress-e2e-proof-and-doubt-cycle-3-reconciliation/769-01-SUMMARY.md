---
phase: 769-cross-model-zero-egress-e2e-proof-and-doubt-cycle-3-reconciliation
plan: "01"
subsystem: orchestrator
one-liner: "Functional attention budgeting, live oversight/risk enforcement, and automatic anti-pester continuation replies verified across streaming and unary model shapes plus orchestrator agents."
requirements-completed:
  - OVR-LIVE-01
  - OVR-LIVE-02
  - OVR-LIVE-03
  - OVR-LIVE-04
  - ATTN-GATE-01
  - ATTN-GATE-02
  - ATTN-GATE-03
  - ATTN-GATE-04
  - PESTER-AUTO-01
  - PESTER-AUTO-02
  - PESTER-AUTO-03
  - PESTER-AUTO-04
  - PESTER-AUTO-05
  - CALIB-01
  - CALIB-02
  - PROOF-DDD-01
  - PROOF-DDD-02
  - PROOF-DDD-03
key-files:
  created:
    - crates/vox-orchestrator/src/attention/interruption_policy.rs
    - crates/vox-orchestrator-mcp/tests/attention_risk_cross_model_e2e.rs
  modified:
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
---

# Phase 769 Summary — Milestone `v13.4` Closeout

Closed the loop across `vox-orchestrator` and `vox-orchestrator-mcp` so `AttentionBudget`, `OversightLevel`, `RiskPosture`, `AttentionInbox`/`FeedbackStore`, `QARouter`, and automatic anti-pester continuation replies actively govern chat models (streaming and unary) and background orchestrator agents without weakening `FLOOR-04` safety floors or breaking `CONT-04` day-stable static system prompts.

## Key Outcomes
- Wired live `oversight_registry`, self-aging bounded `AttentionInbox` (15m window, 256 cap), bounded `FeedbackStore` (512 cap), single-lock `QARouter` (128 resolved ring), and `BudgetGate::allow_inference_without_attention_abort`.
- Implemented pure `classify_pester_reply` and `evaluate_pester_gate` covering `NotPestering`, `PermissionPester`, `ClarificationPester`, and `HighRiskConfirmation` (with word-bounded hazard checks and `Cautious` permission-pester evaluation).
- Enforced `FLOOR-04` human provenance across `chat_message`, `submit_task`, `chat_tools/plan.rs`, and `REV-<task_id>` resolution; wired `plan_gate_for_dispatch` for live edit tools and `BG-02b` for floor-lifted background tasks.
- Reconciled Doubt Cycles 1–3 in [`../../DOUBT-RECONCILIATION.md`](../../DOUBT-RECONCILIATION.md).
- Verified end-to-end via `crates/vox-orchestrator-mcp/tests/attention_risk_cross_model_e2e.rs` with zero egress.
