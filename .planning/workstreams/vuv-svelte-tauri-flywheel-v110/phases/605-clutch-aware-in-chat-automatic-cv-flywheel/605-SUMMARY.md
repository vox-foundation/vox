# Phase 605 Summary: Clutch-Aware In-Chat Automatic CV Flywheel (`CVCHAT-01..06`)

- **Workstream:** `vuv-svelte-tauri-flywheel-v110` (`v11.0`)
- **Status:** Complete
- **Requirements Completed:** `CVCHAT-01`, `CVCHAT-02`, `CVCHAT-03`, `CVCHAT-04`, `CVCHAT-05`, `CVCHAT-06`

## Changes Implemented

1. **End-to-End CV Mode & Max-Pass Knobs (`CVCHAT-01`):**
   - Extended `contracts/gui/drive-console.v1.yaml` and `crates/vox-orchestrator/src/control/mod.rs` with `cv_mode` (`off | auto | dom | vlm | deep_audit`) and `cv_max_passes` (`0..=5`) + YAML parity verification.
   - Extended `contracts/gui/axis-drive.v1.yaml` and `crates/vox-gui/src/drive/protocol.rs` (`ALLOWED_SET_KEYS`, `DriveSet`, `DriveKnobs`, `apply_set` clamping `0..=5` and enum validation).
   - Propagated `cv_mode` and `cv_max_passes` through `crates/vox-gui/src/commands/{context_budget.rs,chat_turn.rs}`, `crates/vox-orchestrator-mcp/src/chat_tools/{params.rs,mod.rs,chat/history.rs,chat/message.rs,chat/message/posture_and_routing.rs}`, `crates/vox-gui/ui/src/lib/{driveConsole.ts,axisDrive.ts,useDriveBus.ts,buildChatTurn.ts}`, `transport.ts`, `types/tauri.ts`, and `Loquela.tsx` (`VoxSelect` + `Slider` inside Execution Posture & Routing).

2. **Clutch-Aware 3-Stage CV Pipeline & Auto-DPO (`CVCHAT-02`, `CVCHAT-03`, `CVCHAT-04`, `CVCHAT-06`):**
   - Implemented `crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs` (`resolve_cv_flywheel_policy`, `compute_rgba_frame_cv_metrics`, `extract_ui_write_target`, `run_stage0_vuv_gate`, `run_stage1_dom_rgba_gate` emitting `<= 250`-token `cv_digest` JSON without vision spend, `select_stage2_visus_config`, `run_cv_flywheel_post_write_pass` using `visus_review::decide_status` SHA-256 cache + `TaskCategory::Visus`, and `harvest_cv_flywheel_auto_dpo` with cached `HeldoutFirewall` decontamination + `emit_trace_label_seq` `"cv_flywheel_auto_dpo"`).
   - Exposed `pub mod visus_review;` cleanly under `crates/vox-orchestrator-mcp/src/lib.rs` so `cv_flywheel` compiles under default crate features as well as `gui-visual-review`.
   - Wired `run_agent_turn_with_cv` and `try_run_agent_turn_with_cv` into `agent_loop.rs`, `message/try_agent_turn.rs`, and `message.rs`.

3. **Turn Event Contract & `<ChatCvFlywheelReceipt>` UI (`CVCHAT-05`):**
   - Added `cv_flywheel_pass` and `cv_flywheel_verdict` to `contracts/gui/turn-event-kinds.v1.json`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/turn_events.rs`, `crates/vox-gui/ui/src/lib/{turnEvents.ts,turnTrace.ts}`.
   - Created `crates/vox-gui/ui/src/components/surfaces/Chat/ChatCvFlywheelReceipt.tsx` (+ unit tests) with pass badges, interactive Before/After wipe loupe `<Slider>`, `+1 CV Pass`, and `Promote Baseline`, wired into `ChatTurnEventRow.tsx` and `ChatExecutionRail.tsx`.
