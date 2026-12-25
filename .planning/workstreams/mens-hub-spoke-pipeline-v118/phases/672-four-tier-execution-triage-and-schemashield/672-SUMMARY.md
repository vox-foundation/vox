# Phase 672 Summary

**Status:** Complete (2026-12-17). Requirements: `TRIAGE-01`, `TRIAGE-02`, `TRIAGE-03`, `TRIAGE-04`, `TRIAGE-05`, `TRIAGE-06`.

## Delivered
- `TRIAGE-01` (`crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/lifecycle_hooks.rs`): `prune_cli_stdout_rtk` + `RtkPruneResult` stripping ANSI/progress/passing-test noise while archiving raw logs to `.vox/cache/tee/` (`< 25 ms`).
- `TRIAGE-02` (`crates/vox-compiler/src/{hir/validate.rs, typeck/diagnostics.rs}`): Extended `validate_module` to >= 31 structural invariants all emitting non-empty `correction_hint`, added `HirRepairCard` + `VoxCompilerDiagnosticPayload::to_schemashield_error_card`.
- `TRIAGE-03` & `TRIAGE-06` (`crates/vox-orchestrator/src/models/tier1_calibrated_router.rs`): Implemented `PlattCalibrator` (`ECE < 0.06`), `Tier1RouterDecision` OOS abstention, and `EdgeBackboneTarget` (`LFM3-1.7B` Q4_0 + macOS `SystemLanguageModel` prose offload).
- `TRIAGE-04` (`crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs`): Added `SessionMonotonicToolShortlist` (<= 6 immutable core + <= 4 append-only overflow tools) and `select_tools_for_turn_kv_monotonic`.
- `TRIAGE-05` (`crates/vox-orchestrator-mcp/src/{schema_shield.rs, lib.rs, dispatch.rs}`): Implemented `SchemaShield-Lite` pre-call validation + strict 1-shot constrained repair (`repair_attempt == 0`) with opt-in dispatch enforcement.
