# Phase 672 Execution Plan

- **W2-A (`crates/vox-compiler/src/{hir/validate.rs, typeck/diagnostics.rs}`):** `TRIAGE-02` (`>= 31` HIR invariants with `correction_hint`, `HirRepairCard`, `to_schemashield_error_card`).
- **W2-B (`crates/vox-orchestrator/src/models/{tier1_calibrated_router.rs, mod.rs}`):** `TRIAGE-03`, `TRIAGE-06` (`PlattCalibrator`, `ECE < 0.06`, OOS abstention, `LFM3-1.7B` / Apple `SystemLanguageModel` edge routing).
- **W2-C (`crates/vox-orchestrator-mcp/src/...`):** `TRIAGE-01` (`prune_cli_stdout_rtk` in `lifecycle_hooks.rs`), `TRIAGE-04` (`SessionMonotonicToolShortlist` in `tool_selection.rs`), `TRIAGE-05` (`SchemaShield-Lite` in `schema_shield.rs` + `dispatch.rs`).
