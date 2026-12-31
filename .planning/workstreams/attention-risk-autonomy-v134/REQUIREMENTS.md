# Requirements — Milestone `v13.4`

**Milestone:** Functional Attention Budgeting, Unified Oversight/Risk Enforcement & Automatic Anti-Pester Agent Continuation  
**Workstream:** `attention-risk-autonomy-v134`  
**Phase Range:** `765–769`

## Oversight & Floor Enforcement (`OVR-LIVE`)
- [x] **OVR-LIVE-01**: `Orchestrator` holds `oversight_registry: Arc<RwLock<OversightSessionRegistry>>` and `attention_inbox: Arc<RwLock<AttentionInbox>>` initialized in `Orchestrator::new`, with `"guided"` accepted as an alias for `OversightLevel::Trusted` and `OversightLevel::to_legacy_risk_label()`.
- [x] **OVR-LIVE-02**: `chat_message` and `submit_task` enforce `FLOOR-04` provenance via `CallerOrigin::resolve(in_agent_origin()).is_authenticated_human()`: non-human callers cannot persist `gui.chat_posture.*` or lower `OversightLevel` / loosen `RiskPosture`.
- [x] **OVR-LIVE-03**: `floor_gate::plan_gate_for_dispatch` enforces agent-origin file-edit gating (`vox_apply_structured_edit`, `vox_generate_code`) when `raw_permission_mode` is `"oversight_ask"` (parks unless allowlisted) or `"accept_edits" | "accept_all"` (auto-approves), without weakening `classify_floor` or mutating `contracts/orchestration/permission-modes.v2.yaml` / `RISK_CLASSES`.
- [x] **OVR-LIVE-04**: Floor-lifted background tasks stamp `BackgroundTaskOversightStamp` and enforce `BG-02b` (`human_inbox_resolved`) in `check_approval_gate`; `"REV-<task_id>"` entries surface in `vox_pending_approvals` / `orch.list_pending_approvals` and resolve unspoofably via `vox_resolve_approval` / `orch.resolve_approval`.

## Attention Budget & Inbox (`ATTN-GATE`)
- [x] **ATTN-GATE-01**: `BudgetGate::allow_inference_without_attention_abort` removes false `AttentionExhausted` aborts on passive LLM inference while preserving token/cost caps and DB provider rate-limit / daily-quota checks.
- [x] **ATTN-GATE-02**: `submit_task`, `a2a_send`, and `a2a_broadcast` stop aborting early on `BudgetGate::check_attention_snapshot` and instead pass exhausted snapshots into `evaluate_with_state` so `ProceedAutonomously` vs `RequireHumanBeforeContinue` actually execute; `cautious`/`strict` oversight no longer bricks `submit_task` at enqueue.
- [x] **ATTN-GATE-03**: `AttentionInbox` self-ages 15-minute sliding-window quotas (`admit_at`) and caps deques at `256`; `FeedbackStore` bounds items at `512` (evicting oldest resolved, then oldest withheld); `pending_backlog_for_session_async` never calls `db.block_on` / `block_in_place`.
- [x] **ATTN-GATE-04**: `ServerState::live_attention_config()` reads live `(attention_enabled, attention_alert_threshold, attention_interrupt_cost_ms)` from `orchestrator.config_handle()`.

## Anti-Pester Stop Gate & Automatic Replies (`PESTER-AUTO`)
- [x] **PESTER-AUTO-01**: `build_volatile_turn_governance_rider` handles all 10 `BudgetSignal` variants, emits one unified non-contradictory autonomy directive, respects `plan`/`dry_run`, removes the inverted attention abort wording, and preserves `CONT-04` day-stable static `system_prompt`.
- [x] **PESTER-AUTO-02**: Pure `classify_pester_reply` and `evaluate_pester_gate` in `vox-orchestrator::attention` distinguish `NotPestering`, `PermissionPester`, `ClarificationPester`, and `HighRiskConfirmation`, short-circuiting on disabled attention, `plan`/`dry_run`, `json_mode`, terminal guards/rejections, pure Q&A prompts, and iteration/auto-reply caps.
- [x] **PESTER-AUTO-03**: `run_agent_turn` intercepts pestering tool-less stops, automatically sends `[AUTONOMOUS CONTINUATION ...]` back into the agent loop (bounded to 2 auto-replies), debits `0 ms` when suppressed, debits once (skipping `record_chat_attention`) when allowed to interrupt, and preserves RAII SSE stream finalization + buffer reset parity across streaming and unary (`VoxLocal`) models.
- [x] **PESTER-AUTO-04**: `vox_ask_agent(to_agent: 0)` and `a2a_send(receiver_id: 0, ...)` evaluate pilot attention gating, keep peer-to-peer calls untouched, persist answered text in `QARouter::lookup_answer`, send automatic `AgentId(0)` continuation replies into the sender's A2A inbox (and `steered_prompts` only when `agent_session_id` is mapped), and register admitted prompts in `FeedbackStore` (`Surface::NeedsYou`).
- [x] **PESTER-AUTO-05**: `AiTaskProcessor::process` passes resolved `dispatch_permission_mode` (`"plan"` / `"accept_edits"` / `"oversight_ask"`) to `ToolDispatcher::dispatch` and retries `Act`/`Verify` once with `[auto_steer]` on suppressed pestering output.

## Calibrator Parity (`CALIB`)
- [x] **CALIB-01**: `InterruptionCalibrationConfig` includes `chat_clarification_gain_offset_bits`; `try_interruption_channel_for_surface` maps real surfaces (ignoring unknown/legacy labels); `apply_learned_offsets` pools counts deterministically per channel before computing offsets.
- [x] **CALIB-02**: `channel_gain_offset` applies suppression-aware damping so `ChatClarification` cannot ratchet one-way positive; `feedback_tools` logs real channel/outcome semantics without double-debiting on `resolve_feedback`.

## Verification & Doubt-Driven Proof (`PROOF-DDD`)
- [x] **PROOF-DDD-01**: Targeted unit and runtime tests pass across `vox-orchestrator` (`oversight`, `attention`, `gate`, `qa`, `check_approval_gate`, `runtime`).
- [x] **PROOF-DDD-02**: Cross-model zero-egress E2E integration test (`attention_risk_cross_model_e2e`) proves streaming + unary models, `Strict` vs `Relaxed`, `HighRiskConfirmation`, `FLOOR-04` agent downgrade blocking, `vox_ask_agent(to_agent: 0)`, and `a2a_send(receiver_id: 0)` auto-reply.
- [x] **PROOF-DDD-03**: Fresh-context Doubt Cycle 3 review recorded in `DOUBT-RECONCILIATION.md` with actionable findings resolved, plus inline Before/After comparison reported.
