---
phase: 575
plan: 575-01..575-04
status: completed
completed_at: "2026-12-01T23:58:00Z"
requirements: [SYNC-01, SYNC-02, SYNC-03, SYNC-04]
---

# Phase 575 Summary: Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure

## Completed Work

1. **575-01 (`SYNC-01` — Non-Clobbering Multi-Spoke HF Hub Sync & MIT Attribution):**
   - Repaired `crates/vox-populi/src/mens/hub_sync.rs` so non-`vox-lang` spokes stage/pull exclusively under `spokes/<spoke>/` with zero root files written (`distribute_merged = false`, `spoke-<sp>-v<N>` tags, `"populi_train_record.json"` -> `"train-record.json"`).
   - Added specialist challenger repo slugs (`vox-mens-frognano-4b`, `vox-mens-mimo-v2.6-9b`) and automatic MIT `NOTICE.md` attribution when `attribution_required == true`.
   - Verified `cargo test -p vox-populi --features mens-hf-hub --lib mens::hub_sync` (**28 passed; 0 failed**) and `cargo test -p vox-ml-cli --features mens-hf-hub --lib commands::mens::hub` (**8 passed; 0 failed**).

2. **575-02 (`SYNC-03` — Reference & Architecture Docs Parity):**
   - Updated `docs/src/reference/mens-models.md`, `docs/src/reference/mens-training-data-contract.md`, and `docs/src/architecture/mens-v97-spokes-and-prefix-eval-research-2026.md` with all measured `v9.7` results.
   - Passed `vox-doc-pipeline --lint-only` with `0` hard errors.

3. **575-03 & 575-04 (`SYNC-02` & `SYNC-04` — Flywheel Summary, Live Hub Sync & Closure):**
   - Published `contracts/reports/mens-v97-flywheel-summary.json`.
   - Confirmed live HF Hub `5/5` `vox-lang` rungs `in_sync` & `passed` with zero regressed spoke adapters pushed (blocking McNemar gates honored).
   - Verified `vox-arch-check` exit `0`, pushed branch, opened PR to `main`, and confirmed green CI.
