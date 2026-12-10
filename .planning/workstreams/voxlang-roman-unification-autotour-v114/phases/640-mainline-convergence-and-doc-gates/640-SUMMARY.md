---
phase: 640-mainline-convergence-and-doc-gates
plan: 01
subsystem: doc-gates-and-gui-tour-parity
tags: [blake3, vox-doc-pipeline, vox-cli-ci, gui-tour-parity, docs-deploy]
requires: []
provides:
  - "why_vox clone lock retired in vox-doc-pipeline (SYNCED_BLOCKS = &[])"
  - "vox ci gui-tour-parity (--check, --write-fingerprint) using vox_crypto::secure_hash BLAKE3 Merkle provenance"
  - "scripts/docs/refresh-axis-tour.vox VoxLang-first auto-tour capture/encode/stamp pipeline"
  - ".github/workflows/docs-deploy.yml BLAKE3 check + automatic headless Playwright & Sharp self-healing"
affects: [phase-641, phase-643, phase-644]
key-files:
  created:
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - scripts/docs/refresh-axis-tour.vox
    - .planning/workstreams/voxlang-roman-unification-autotour-v114/phases/640-mainline-convergence-and-doc-gates/640-PLAN.md
    - .planning/workstreams/voxlang-roman-unification-autotour-v114/phases/640-mainline-convergence-and-doc-gates/640-SUMMARY.md
  modified:
    - crates/vox-doc-pipeline/src/pipeline/lint.rs
    - crates/vox-doc-pipeline/src/pipeline/mod.rs
    - crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs
    - crates/vox-cli-ci/src/lib.rs
    - crates/vox-cli-ci/src/cmd_enums.rs
    - crates/vox-cli/src/commands/ci/run_body.rs
    - .github/workflows/docs-deploy.yml
requirements-completed: [UNIFY-02, CAPTURE-04, CAPTURE-05]
completed: 2026-12-09
---

# Phase 640 Plan 01 Summary: Rust Doc-Gates & BLAKE3 GUI Tour Parity

## Completed Deliverables

1. **Frontpage `why_vox` Clone Lock Retired (`UNIFY-02`):**
   - Set `const SYNCED_BLOCKS: &[&str] = &[];` in `crates/vox-doc-pipeline/src/pipeline/lint.rs` while keeping explicit `&["demo"]` sync unit tests passing.
   - Updated `crates/vox-doc-pipeline/src/pipeline/mod.rs` root-scoped fixture tests so `lint_in` still enforces root `README.md` / `docs/src/index.mdx` presence without forcing `why_vox` prose duplication.
   - Updated `crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs` onboarding checks to accept `"## Three ways in"` or `"## Pick your starting point"` and `"1 minute:"`/`"5 minutes:"`/`"15 minutes:"` or `"1 min:"`/`"5 min:"`/`"15 min:"`, preserving all 6 `<VoxPlayground />` target assertions.

2. **`vox ci gui-tour-parity` BLAKE3 Merkle Verifier & Stamper (`CAPTURE-04`):**
   - Added `crates/vox-cli-ci/src/gui_tour_parity.rs` and wired `CiCmd::GuiTourParity { check, write_fingerprint }` in `crates/vox-cli-ci/src/{lib,cmd_enums}.rs` and `crates/vox-cli/src/commands/ci/run_body.rs` using zero new crate dependencies (`vox_crypto::secure_hash` + `vox_crypto::hex_encode`).
   - Computes canonical BLAKE3 Merkle root (`vox-gui-tour-merkle-v1`) over sorted `(repo_rel_path, byte_len, file_blake3)` entries across `crates/vox-gui/vox_src/**`, `crates/vox-gui/ui/src/**`, `crates/vox-gui/ui/tokens/**`, `crates/vox-gui/ui/public/assets/romanesque/**`, `contracts/gui/**`, and `contracts/frontend/surface-ownership.v1.yaml` (excluding `node_modules`, `dist`, `.DS_Store`).
   - `--write-fingerprint` stamps `gui_source_blake3`, `gui_source_sha256`, `gui_source_file_count`, and per-asset `blake3` & `bytes` inside `assets` in `docs-astro/src/data/tour-manifest.v1.json`.
   - `--check` (default) fails closed on GUI source BLAKE3 drift, `surface_registry_total < 33`, `captured_at < "2026-12-09"`, missing/0-byte/hash-drifted `docs/src/assets/axis/hd/<slug>-{light,dark}-{1280,2560}.webp` across `tour_slides` ∪ `extra_slides` ∪ `["cv-flywheel-before", "cv-flywheel-after"]`, missing or `> 491,520`-byte `docs/src/assets/axis/axis_hero_tour.webp`, `stage1_digest_tokens > 250`, `after.axe_violations != 0`, or any `carousels.ts` `image.base` absent from `tour_slides` ∪ `extra_slides`.

3. **VoxLang-First `refresh-axis-tour.vox` & Self-Healing `docs-deploy.yml` (`CAPTURE-05`):**
   - Created `scripts/docs/refresh-axis-tour.vox` (`Check passed with 0 warning(s)` under `vox check`) supporting default full refresh, `--if-needed`, `--encode-only`, and `--check`.
   - Upgraded `.github/workflows/docs-deploy.yml` with expanded `on.push.paths`, `cargo build -p vox-doc-pipeline -p vox-cli --profile ci`, and automatic headless Playwright + Sharp self-healing + BLAKE3 re-verification whenever `./target/ci/vox ci gui-tour-parity --check` detects drift.

## Verification Evidence

- `/opt/homebrew/bin/timeout 600s cargo test -p vox-doc-pipeline` → `178 passed; 0 failed` (`167` lib + `4` `docs_production_audit_e2e` + `1` `fence_issues_public` + `1` `frontmatter_governance_parity` + `5` `openwiki_e2e_integration`).
- `/opt/homebrew/bin/timeout 600s cargo test -p vox-cli-ci gui_tour_parity` → `6 passed; 0 failed` (positive round-trip + excluded-noise invariance + negative mutation tests for GUI source edit, missing/tampered `.webp`, `> 491,520` B hero WebP, `stage1_digest_tokens > 250` / `after.axe_violations > 0`, and stale `2026-11-19` `captured_at` / unlisted `carousels.ts` `image.base`).
- `/opt/homebrew/bin/timeout 600s cargo check -p vox-cli` → `Finished dev profile` (`exit 0`, `0` errors).
- `./target/debug/vox check scripts/docs/refresh-axis-tour.vox` → `Check passed with 0 warning(s)`.
- `rustfmt --check --edition 2024` across all 7 modified `.rs` files → `exit 0`.

## Wave-2 Integration Notes for Orchestrator

- When running Wave-2 SSOT generators after Agent 2 lands `encode-axis-tour.mjs` and fresh `.webp` captures:
  1. Run `vox ci gui-tour-parity --write-fingerprint` followed by `vox ci gui-tour-parity --check`.
  2. Refresh CLI catalog baseline (`UPDATE_CLI_CATALOG_BASELINE=1 cargo test -p vox-cli --test command_catalog_paths_baseline` + `vox ci command-sync --write`) for the new `ci/gui-tour-parity` path, and add `scripts/encode-axis-tour.mjs` to `docs/agents/workflow-script-allowlist.txt` (`check_workflow_scripts` scans workflow YAML with unanchored `r"scripts/[A-Za-z0-9_./-]+"`).
