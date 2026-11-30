---
phase: 552-hf-github-release-versioning-model-lifecycle-cross-surface-s
plan: 01
type: execute
wave: 1
depends_on: [551]
files_modified:
  - docs/src/reference/mens-models.md
  - crates/vox-populi/src/mens/hub_sync.rs
  - crates/vox-populi/src/mens/hub_dataset.rs
  - crates/vox-populi/src/mens/hub_card/render.rs
  - crates/vox-populi/templates/hub/model.md
  - crates/vox-populi/templates/hub/index.md
  - README.md
  - docs-astro/README.md
  - crates/vox-gui/README.md
  - contracts/capability/model-manifest.generated.json
autonomous: true
requirements: [VER-REL-01, VER-REL-02, VER-REL-03, VER-REL-04]
---

# Plan 552-01: HF & GitHub Release Versioning, Model Lifecycle & Cross-Surface Sync

## Execution Checklist

1. **Task 1 (`VER-REL-01`) — Document & Enforce HF Versioning Policy:**
   - Add a `## Release versioning and lifecycle` section to `docs/src/reference/mens-models.md` codifying: `main` = latest gate-passed release, immutable `vN` Git tags + 40-char commit SHAs for `revision=` pinning, new repo only on base-family change, dataset `vN` tags, HF Collection grouping, and per-card `## Changelog` entries. Fix line 243 namespace reference (`brbrainerd/vox-mens-qwen3.5-4b:auto`).
   - Update `crates/vox-populi/templates/hub/model.md`, `crates/vox-populi/templates/hub/index.md`, and `hub_card`/`hub_sync.rs` so rendered model cards include a concise `## Changelog` (`vN`, commit SHA, corpus/eval summary) and `ladder_index.json` + `contracts/capability/model-manifest.generated.json` record each rung's active `vN` tag and 40-char commit SHA.
   - Verify with `cargo run -p vox-doc-pipeline -- --lint-only --paths docs/src/reference/mens-models.md` and `cargo test -p vox-populi hub_card`.

2. **Task 2 (`VER-REL-02`) — Tag Datasets & Sync Full HF Collection + Space:**
   - Extend `crates/vox-populi/src/mens/hub_dataset.rs` to create immutable `vN` Git tags on `RepoTypeDataset` uploads (`brbrainerd/vox-mens-eval-vox-lang-bench` and `brbrainerd/vox-mens-data-vox-lang`) and tag both current live dataset heads as `v1` (or `v2` after Phase 551 refresh).
   - Update `upload_ladder_index` in `crates/vox-populi/src/mens/hub_sync.rs` to include both `eval_dataset_repo_id` and `data_dataset_repo_id` (`"dataset"`) in `collection_items` passed to `ensure_mens_collection`.
   - Sync all 5 active model repos (`0.8B`, `2B`, `4B`, `9B`, `27B`), `vox-mens-index`, `vox-mens-playground` Space, both datasets, and the HF Collection; verify via HF API (`/api/collections`, `/refs`) that all 9 items are present in the Collection, every promoted model/dataset head has a matching `vN` tag, and zero 404 dataset/card links remain.

3. **Task 3 (`VER-REL-03`) — Add Legacy `Qwen3` Superseding Banners (Preserve Weights):**
   - Prepend a clear GitHub/HF blockquote deprecation & superseding notice banner to `README.md` (and add `deprecated`/`superseded` tags without removing weights or `gate-passed` historical evidence) on all 6 legacy Hub repos: `brbrainerd/vox-mens-qwen3-{0.6b,1.7b,4b,8b,14b,32b}`, linking directly to `brbrainerd/vox-mens-index` and the active `Qwen3.5`/`Qwen3.8` ladder (`0.8B`→`27B`).
   - Verify all 6 raw READMEs return HTTP 200 with the banner and intact weight files.

4. **Task 4 (`VER-REL-04`) — Sync Federated GitHub Repos (`vox-foundation/*`):**
   - **`vox-foundation/vox` (`README.md`)**: Update MENS references (lines 61, 212, 354, 360, 398, 531) from legacy `Qwen3 (0.6B–32B)` to the active `Qwen3.5`/`Qwen3.8` (`0.8B`–`27B`) ladder, linking `vox-mens-index`, `vox-mens-playground`, `vox-mens-eval-vox-lang-bench`, `vox-mens-data-vox-lang`, and the HF Collection; refresh the `Checked` date.
   - **`vox-foundation/voxlang.org` (`README.md` + mirror `vox/docs-astro/README.md`)**: Add canonical links to `/reference/mens-models/`, `vox-mens-index`, `vox-mens-playground`, and both HF datasets while preserving byte-identical mirror parity.
   - **`vox-foundation/vox-axis` (`README.md` + mirror `vox/crates/vox-gui/README.md`)**: Update row 26 (`mens`) from `Qwen3 (0.6B–32B)` to `Qwen3.5/Qwen3.8 (0.8B–27B)` with canonical links to `vox-mens-index`, `vox-mens-playground`, and the HF datasets while preserving byte-identical mirror parity.
   - Verify cross-repo parity (`vox ci cross-repo-parity`), `vox-doc-pipeline`, and live HTTP 200 checks across all linked HF + GitHub URLs, then write `552-SUMMARY.md` and `552-VERIFICATION.md`.
