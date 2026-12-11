# Phase 605 Plan — Clutch-Aware In-Chat Automatic CV Flywheel (`CVCHAT-01..06`)

1. **Wave 1 (`CVCHAT-01` + `CVCHAT-02`):**
   - Contracts & parity: `contracts/gui/drive-console.v1.yaml`, `contracts/gui/axis-drive.v1.yaml`, `crates/vox-orchestrator/src/control/mod.rs`, `crates/vox-gui/src/drive/protocol.rs`.
   - Posture & turn wire: `SessionChatPostureDto`, `ChatTurnInput` (Rust + TS), `buildChatTurn.ts`, `ChatMessageParams`, `PersistedSessionChatPosture`, `axisDrive.ts`, `useDriveBus.ts`, `Loquela.tsx`, `tauriMock.ts`.
   - Deterministic policy resolver: `crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs` (`resolve_cv_flywheel_policy`) + matrix tests.
2. **Wave 2 (`CVCHAT-03`, `CVCHAT-04`, `CVCHAT-06`):**
   - Stage 0 VUV v2 compile gate + Stage 1 deterministic DOM/Axe/RGBA gate emitting `<= 250`-token `cv_digest` JSON without spending vision tokens.
   - Stage 2 `visus_review::decide_status` frame-SHA cache + `TaskCategory::Visus` multimodal `oMLX`-first escalation + `evaluate_cv_pass_convergence` loop + `TRACE-04` Auto-DPO `vox.trace_event.v1` `label` emission (`cv_flywheel_auto_dpo`), wired into `agent_loop.rs`.
3. **Wave 3 (`CVCHAT-05` + Verification):**
   - `contracts/gui/turn-event-kinds.v1.json`, `turn_events.rs`, `turnEvents.ts`: add `cv_flywheel_pass` & `cv_flywheel_verdict`.
   - Create `ChatCvFlywheelReceipt.tsx` with Before/After wipe loupe slider, pass badges, `+1 CV Pass`, and `Promote Baseline` controls; integrate into `ChatTurnEventRow.tsx` and `ChatExecutionRail.tsx`.
   - Verify all Rust unit/contract suites and Vitest suites (`0 failed`), then seal Phase 605.
