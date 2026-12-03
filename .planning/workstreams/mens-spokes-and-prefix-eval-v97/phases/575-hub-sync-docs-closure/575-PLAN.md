---
phase: 575
plan: 575-01..575-04
status: in_progress
requirements: [SYNC-01, SYNC-02, SYNC-03, SYNC-04]
---

# Phase 575 Plan: Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure

## Wave 1 (`[PARALLEL-SAFE]`, 100% File-Disjoint)
- **575-01 (`SYNC-01`):** Repair `crates/vox-ml-cli/src/commands/mens/hub_sync.rs` (`stage_publish_bundle_spoke` & `pull`) for non-clobbering `spokes/<spoke>/` staging, fix `"populi_train_record.json"` -> `"train-record.json"`, enforce `distribute_merged = false` and `spoke-<sp>-v<N>` tags, support challenger slugs (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`), and emit MIT `NOTICE.md` when `attribution_required == true`.
- **575-02 (`SYNC-03`):** Update `docs/src/reference/mens-models.md`, `docs/src/reference/mens-training-data-contract.md`, and `docs/src/architecture/mens-v97-spokes-and-prefix-eval-research-2026.md` with all measured `v9.7` results and verify `vox-doc-pipeline --lint-only`.

## Wave 2 (`[SEQUENTIAL]`, Live HF Hub Verification, Flywheel Summary & Code Review)
- **575-03 (`SYNC-02` & `SYNC-04`):** Rebuild release `vox-ml-cli`, verify `vox-ml-cli mens hub sync --namespace brbrainerd` reports `100%` `in_sync` & `passed` across all 5 hub rungs (noting zero regressed spoke adapters pushed — blocking gates enforced!), verify `lints_hold_on_rendered_cards_dir` (`0` errors), write `contracts/reports/mens-v97-flywheel-summary.json`, and run `/gsd-code-review` + `vox-arch-check` + `vox ci cross-repo-parity`.
- **575-04 (PR, Green CI & Live Confirmation):** Push `feat/v9.7-mens-spokes-and-prefix-eval`, open PR to `main`, verify 100% green CI, squash-merge, confirm live `voxlang.org` & HF sync, create local annotated tag `v9.7`, and archive/close Milestone `v9.7`.
