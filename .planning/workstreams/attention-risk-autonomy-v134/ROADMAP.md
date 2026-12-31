# Roadmap — Milestone `v13.4`

**Milestone:** Functional Attention Budgeting, Unified Oversight/Risk Enforcement & Automatic Anti-Pester Agent Continuation  
**Workstream:** `attention-risk-autonomy-v134`  
**Phase Range:** `765–769` (`5` phases, `18/18` requirements mapped)

| Phase | Name | Requirements | Key Success Criteria |
|---|---|---|---|
| **765** | Core Oversight Registry, Self-Aging Inbox, `QARouter` & `BudgetGate` | `OVR-LIVE-01`, `OVR-LIVE-04`, `ATTN-GATE-01`, `ATTN-GATE-03` | `Orchestrator` owns `oversight_registry` and self-aging `attention_inbox`; `FeedbackStore` bounded; `QARouter` stores answers under one lock; `BudgetGate::allow_inference_without_attention_abort` preserves quota checks; `BG-02b` blocks self-attested floor-lifted completions. |
| **766** | Shared Pure Anti-Pester Engine & Deterministic Channel Calibrator | `PESTER-AUTO-02`, `CALIB-01`, `CALIB-02` | `classify_pester_reply` & `evaluate_pester_gate` cover all 4 classes & hard short-circuits; `calibrator.rs` pools deterministically across surfaces with suppression damping & `chat_clarification_gain_offset_bits`. |
| **767** | `vox-orchestrator-mcp` Provenance, Edit Gate, Governance Rider & Stream-Safe Loop | `OVR-LIVE-02`, `OVR-LIVE-03`, `ATTN-GATE-02`, `ATTN-GATE-04`, `PESTER-AUTO-01`, `PESTER-AUTO-03` | `FLOOR-04` blocks non-human posture lowering; `plan_gate_for_dispatch` gates live edit tools; `REV-<id>` resolvable; `build_volatile_turn_governance_rider` fixes inverted wording while preserving `CONT-04`; `run_agent_turn` auto-continues pester stops with RAII SSE stream finalization & single-debit accounting. |
| **768** | Orchestrator `AiTaskProcessor`, `vox_ask_agent` & `a2a_send` Auto-Replies | `PESTER-AUTO-04`, `PESTER-AUTO-05` | `vox_ask_agent(0)` and `a2a_send(->0)` auto-reply when suppressed and keep peer-to-peer intact; `AiTaskProcessor` passes `dispatch_permission_mode` and retries pestered `Act`/`Verify` once. |
| **769** | Cross-Model Zero-Egress E2E Proof & Doubt Cycle 3 Reconciliation | `PROOF-DDD-01`, `PROOF-DDD-02`, `PROOF-DDD-03` | All `vox-orchestrator` and `vox-orchestrator-mcp` targeted suites + clippy pass; Doubt Cycle 3 reconciled; inline Before/After summary presented. |

### Phase 765: Core Oversight Registry, Self-Aging Inbox, `QARouter` & `BudgetGate`
- **Goal:** Equip `Orchestrator` with live `oversight_registry`, self-aging bounded `attention_inbox`, bounded `FeedbackStore`, single-lock `QARouter`, `BudgetGate::allow_inference_without_attention_abort`, and `BG-02b` completion gate enforcement.
- **Requirements:** `OVR-LIVE-01`, `OVR-LIVE-04`, `ATTN-GATE-01`, `ATTN-GATE-03`
- **Plans:** 1/1 complete

### Phase 766: Shared Pure Anti-Pester Engine & Deterministic Channel Calibrator
- **Goal:** Implement pure `classify_pester_reply` / `evaluate_pester_gate` covering all 4 pester classes and hard short-circuits, plus deterministic per-channel calibration pooling with suppression damping and `chat_clarification_gain_offset_bits`.
- **Requirements:** `PESTER-AUTO-02`, `CALIB-01`, `CALIB-02`
- **Plans:** 1/1 complete

### Phase 767: `vox-orchestrator-mcp` Provenance, Edit Gate, Governance Rider & Stream-Safe Loop
- **Goal:** Enforce `FLOOR-04` human provenance, live file-edit gating via `plan_gate_for_dispatch`, `REV-<task_id>` approval resolution, exhaustive `build_volatile_turn_governance_rider` preserving `CONT-04`, and stream-safe anti-pester continuation replies with RAII SSE finalization and single-debit accounting.
- **Requirements:** `OVR-LIVE-02`, `OVR-LIVE-03`, `ATTN-GATE-02`, `ATTN-GATE-04`, `PESTER-AUTO-01`, `PESTER-AUTO-03`
- **Plans:** 1/1 complete

### Phase 768: Orchestrator `AiTaskProcessor`, `vox_ask_agent` & `a2a_send` Auto-Replies
- **Goal:** Wire `vox_ask_agent(0)` and `a2a_send(->0)` pilot attention gating with automatic `AgentId(0)` replies (leaving peer-to-peer calls untouched), and wire `dispatch_permission_mode` + 1-shot `Act`/`Verify` anti-pester retry in `AiTaskProcessor`.
- **Requirements:** `PESTER-AUTO-04`, `PESTER-AUTO-05`
- **Plans:** 1/1 complete

### Phase 769: Cross-Model Zero-Egress E2E Proof & Doubt Cycle 3 Reconciliation
- **Goal:** Prove end-to-end attention budgeting, oversight/risk enforcement, and automatic anti-pester continuation across streaming and unary chat model shapes plus orchestrator agents with zero egress, reconcile Doubt Cycle 3, and prepare review/ship artifacts.
- **Requirements:** `PROOF-DDD-01`, `PROOF-DDD-02`, `PROOF-DDD-03`
- **Plans:** 1/1 complete
