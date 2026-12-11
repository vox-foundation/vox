---
phase: 640-mainline-convergence-and-doc-gates
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/vox-doc-pipeline/src/pipeline/lint.rs
  - crates/vox-doc-pipeline/src/pipeline/mod.rs
  - crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs
  - crates/vox-cli-ci/src/gui_tour_parity.rs
  - crates/vox-cli-ci/src/lib.rs
  - crates/vox-cli-ci/src/cmd_enums.rs
  - crates/vox-cli/src/commands/ci/run_body.rs
  - scripts/docs/refresh-axis-tour.vox
  - .github/workflows/docs-deploy.yml
autonomous: true
requirements:
  - UNIFY-01
  - UNIFY-02
  - CAPTURE-04
  - CAPTURE-05
must_haves:
  truths:
    - "vox-doc-pipeline no longer forces docs/src/index.mdx to clone README.md's why_vox prose block (SYNCED_BLOCKS = &[])."
    - "vox ci gui-tour-parity computes a canonical BLAKE3 Merkle digest via vox_crypto::secure_hash across all GUI sources, tokens, Romanesque plates, and GUI contracts, and fails closed on source drift, missing/tampered WebPs, oversized axis_hero_tour.webp (>491,520 B), stage1_digest_tokens > 250, after.axe_violations != 0, stale captured_at (< 2026-12-09), or unlisted carousels.ts image.base slugs."
    - "scripts/docs/refresh-axis-tour.vox type-checks cleanly under vox check and orchestrates tokens:build, Playwright 2880x1800 tour capture, Sharp WebP encoding, and BLAKE3 manifest stamping."
    - ".github/workflows/docs-deploy.yml triggers on all GUI/token/plate/contract paths, builds vox-cli alongside vox-doc-pipeline, runs vox ci gui-tour-parity --check, and self-heals stale captures via headless Chromium + Sharp before building Starlight."
---

# Phase 640 Plan 01: Rust Doc-Gate Alignment & BLAKE3 GUI Tour Parity Infrastructure

## Objective

Retire the legacy `why_vox` 1:1 README-to-frontpage clone lock in `vox-doc-pipeline` (`UNIFY-02`), align `docs_production_audit_e2e.rs` with the live onboarding card copy, ship the fail-closed `vox ci gui-tour-parity` BLAKE3 Merkle verifier/stamper (`CAPTURE-04`), and wire VoxLang-first `scripts/docs/refresh-axis-tour.vox` + `.github/workflows/docs-deploy.yml` self-healing capture automation (`CAPTURE-05`).

## Tasks

### 1. Retire `why_vox` Clone Lock & Align Frontpage E2E Gate (`UNIFY-02`)
- **Files:** `crates/vox-doc-pipeline/src/pipeline/lint.rs`, `crates/vox-doc-pipeline/src/pipeline/mod.rs`, `crates/vox-doc-pipeline/tests/docs_production_audit_e2e.rs`
- **Action:**
  - Set `const SYNCED_BLOCKS: &[&str] = &[];` in `lint.rs:556` while preserving explicit `&["demo"]` unit tests in `lint.rs`.
  - Update `lint_in_reads_readme_sync_under_root_not_cwd` and `write_readme_sync_fixture` in `pipeline/mod.rs` to verify root-scoped `README.md` / `docs/src/index.mdx` existence checks without requiring `why_vox` sync markers.
  - Update `docs_production_audit_e2e.rs` to accept `"## Three ways in"` or `"## Pick your starting point"` and `"1 minute:"`/`"5 minutes:"`/`"15 minutes:"` or `"1 min:"`/`"5 min:"`/`"15 min:"` while keeping all 6 `<VoxPlayground />` target assertions intact.
- **Verify:** `/opt/homebrew/bin/timeout 600s cargo test -p vox-doc-pipeline`

### 2. Implement `vox ci gui-tour-parity` via `vox_crypto` (`CAPTURE-04`)
- **Files:** `crates/vox-cli-ci/src/gui_tour_parity.rs`, `crates/vox-cli-ci/src/lib.rs`, `crates/vox-cli-ci/src/cmd_enums.rs`, `crates/vox-cli/src/commands/ci/run_body.rs`
- **Action:**
  - Compute canonical `BLAKE3` Merkle root (`vox_crypto::hex_encode(&vox_crypto::secure_hash(...))`) over sorted `(repo_rel_path, byte_len, file_blake3)` entries across `crates/vox-gui/vox_src/**`, `crates/vox-gui/ui/src/**`, `crates/vox-gui/ui/tokens/**`, `crates/vox-gui/ui/public/assets/romanesque/**`, `contracts/gui/**`, and `contracts/frontend/surface-ownership.v1.yaml` (skipping `node_modules`, `dist`, `.DS_Store`).
  - Support `--write-fingerprint` (updating `gui_source_blake3`, `gui_source_sha256`, `gui_source_file_count`, and sorted `assets[rel_path].{blake3, bytes}` in `docs-astro/src/data/tour-manifest.v1.json`) and `--check` (default fail-closed parity, WebP matrix, `<= 491,520` B `axis_hero_tour.webp`, `stage1_digest_tokens <= 250`, `after.axe_violations == 0`, `captured_at >= "2026-12-09"`, and `carousels.ts` `image.base` coverage).
  - Author `tempfile::TempDir` positive + negative mutation unit tests without mutating the live `tour-manifest.v1.json`.
- **Verify:** `/opt/homebrew/bin/timeout 600s cargo test -p vox-cli-ci gui_tour_parity` and `/opt/homebrew/bin/timeout 600s cargo check -p vox-cli`

### 3. Author `scripts/docs/refresh-axis-tour.vox` & Upgrade `docs-deploy.yml` (`CAPTURE-05`)
- **Files:** `scripts/docs/refresh-axis-tour.vox`, `.github/workflows/docs-deploy.yml`
- **Action:**
  - Author `scripts/docs/refresh-axis-tour.vox` orchestrating `tokens:build`, headless Chromium `2880x1800` Playwright capture, `node docs-astro/scripts/encode-axis-tour.mjs`, `gui-tour-parity --write-fingerprint`, and `gui-tour-parity --check`.
  - Expand `.github/workflows/docs-deploy.yml` `on.push.paths`, build `vox-cli` alongside `vox-doc-pipeline` under `--profile ci`, and replace the `fs.existsSync` check with `./target/ci/vox ci gui-tour-parity --check` + automatic Playwright/Sharp self-healing.
- **Verify:** `/opt/homebrew/bin/timeout 600s cargo run -p vox-cli -- check scripts/docs/refresh-axis-tour.vox`
