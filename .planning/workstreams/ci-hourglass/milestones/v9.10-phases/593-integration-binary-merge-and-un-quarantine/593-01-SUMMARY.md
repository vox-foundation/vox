# Phase 593 Summary — Integration Binary Merge & Un-Quarantine

**Completed:** 2026-12-05
**Commit:** `fa608c5d0` (integration consolidation & flake fixes) & `7d415e25c` (un-quarantine + CI artifact sharing)
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `HARNESS-04`

## What Changed

1. **Unified `tests/it/main.rs` Harnesses Across 16 Crates:**
   - Consolidated `466` fragmented standalone `crates/*/tests/*.rs` integration binaries into unified `tests/it/main.rs` entrypoints across `16` crates (`vox-cli`, `vox-codegen`, `vox-compiler`, `vox-config`, `vox-db`, `vox-diagram`, `vox-graph-reader`, `vox-integration-tests`, `vox-orchestrator-mcp`, `vox-orchestrator`, `vox-plugin-api`, `vox-publisher`, `vox-research-shim`, `vox-search`, `vox-terminal-core`, `vox-workflow-runtime`), reducing total standalone Rust test binaries from `746` to `247` (`-66.9%`, consolidated binaries `4 -> 25`).
2. **Root-Cause Flake Fixes & `golden_behavioral_gate` Un-Quarantine:**
   - Fixed `crates/vox-corpus/src/corpus/rust_bench.rs` timeout flake and `crates/vox-populi/tests/metal_optimization_probe_test.rs` Apple Silicon host memory invariant check (`110101` vs `98304`).
   - Removed `golden_behavioral_gate` exclusion from `[profile.ci-gate]` in `.config/nextest.toml` and wired `vox-cli-bin` artifact sharing in `.github/workflows/ci.yml` so `tests` shards receive `target/debug/vox`.
