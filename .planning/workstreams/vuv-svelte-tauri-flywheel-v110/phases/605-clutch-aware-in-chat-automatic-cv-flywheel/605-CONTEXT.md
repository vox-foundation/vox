# Phase 605 Context — Clutch-Aware In-Chat Automatic CV Flywheel (`CVCHAT-01..06`)

## Scope
- Wire `cv_mode` (`off | auto | dom | vlm | deep_audit`) and `cv_max_passes` (`0..=5`) end-to-end across `drive-console.v1.yaml`, `axis-drive.v1.yaml`, `DriveSet`/`DriveKnobs`, `buildChatTurn.ts`, `Loquela.tsx`, `SessionChatPostureDto`, `ChatTurnInput`, `ChatMessageParams`, and `PersistedSessionChatPosture`.
- Implement `resolve_cv_flywheel_policy` mapping `(clutch, mode, risk, cv_mode, cv_max_passes)` deterministically so `free` clutch enforces zero paid VLM spend, `efficiency` runs 1 cached fast pass, `balanced` runs 2 dual-theme passes, and `genius` runs 3–5 4-viewport + mobile + animation-delta + tab-sweep passes.
- Reuse existing infrastructure (`vox_codegen::cv_digest`, `visus_review::decide_status`, `cvFlywheel.ts`, `audits.ts`, `vox_actor_runtime::llm`, and `trace_log.rs` `vox.trace_event.v1`) rather than introducing a duplicate CV pipeline.
- Respect concurrent `v10.5` edits in `crates/vox-gui/ui/` (`ChatExecutionRail.tsx`, `ChatSurface.tsx`, `ChatTranscript.tsx`) and never emit real versioned vendor model IDs in contract JSON or FE tests (`noVersionedModelIds.test.ts`).
