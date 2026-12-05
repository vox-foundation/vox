# Phase 592 Summary — Static Source-Grep Consolidation

**Completed:** 2026-12-05
**Commit:** `fa608c5d0` (combined with Phase 593)
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `STATIC-04`

## What Changed

1. **Workspace & Crate-Level `static_contracts` Consolidation:**
   - Audited `crates/*/tests/*.rs` for standalone `include_str!` / `fs::read_to_string` static-grep binaries (`41` standalone files in baseline).
   - Consolidated workspace-wide architecture static-grep tests into `crates/vox-arch-check/tests/static_contracts/main.rs` (`compaction_ssot_gate.rs`, `criteria_format.rs`, `diagram_determinism_guard.rs`, `frontmatter_governance_parity.rs`, `orch_daemon_method_schema_parity.rs`, `plugin_toml_version_matches_crate.rs`, `publication_not_gated_on_gamify.rs`, `research_index_retirement_test.rs`, `taxonomy_ssot_parity.rs`, `tiered_writer_invariant.rs`, `wire_format_golden.rs`, `workspace_guardrails.rs`).
   - Consolidated per-crate static-grep tests into `tests/static_contracts/main.rs` (or `tests/static_contracts.rs`) across `vox-cli`, `vox-compiler`, `vox-config`, `vox-integration-tests`, `vox-orchestrator-mcp`, `vox-orchestrator`, `vox-populi`, and `voxup`.
   - Updated callers in `crates/vox-cli/src/commands/ci/docs_system_parity.rs`, `.github/workflows/nightly.yml`, and `.github/workflows/distribution-parity.yml` to preserve contract test target names.
