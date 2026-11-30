# Phase 552: HF & GitHub Release Versioning, Model Lifecycle & Cross-Surface Sync — Context

**Gathered:** 2026-11-25
**Status:** Ready for execution (post-Phase 551)
**Workstream:** `mens-eval-memory-scaling-v94`
**Requirements:** `VER-REL-01..04`

## Phase Boundary

Codify and automate Hugging Face Hub + federated GitHub (`vox-foundation/*`) release versioning, model/dataset lifecycle tagging, legacy `Qwen3` deprecation notices, and cross-surface synchronization across all HF model/dataset/Space/Collection surfaces and GitHub repositories.

## Audit Findings (Read-Only Snapshot: 2026-11-25)

### 1. GitHub Repositories (`vox-foundation/*`)
- **`vox-foundation/vox` (`README.md`)**: Lines 61, 212, 354, 360, 398, and 531 still describe MENS as `Qwen3 (0.6B–32B)` and link only legacy `vox-mens-qwen3-{0.6b,1.7b,4b}` + `vox-mens-index` (`Checked: 2026-11-10`). Missing links to the active `Qwen3.5`/`Qwen3.8` ladder (`0.8B`–`27B`), `vox-mens-playground` Space, `vox-mens-eval-vox-lang-bench`, `vox-mens-data-vox-lang`, and HF Collection. Latest GitHub release is `v9.0`.
- **`vox-foundation/vox` (`docs/src/reference/mens-models.md`)**: Missing the canonical HF versioning & lifecycle SSOT section (`main` = latest gated, immutable `vN` tags + 40-char commit SHAs, dataset `vN` tags, base-family repo rule, per-card changelog). Line 243 cites `vox-foundation/vox-mens-qwen3.5-4b:auto` instead of canonical namespace `brbrainerd` (`VOX_MENS_HF_NAMESPACE`).
- **`vox-foundation/voxlang.org` (`README.md`, mirrored at `vox/docs-astro/README.md`)**: Last reviewed `2026-11-10` (`v6.8`); contains zero links to `vox-mens-index`, `vox-mens-playground`, `vox-mens-eval-vox-lang-bench`, `vox-mens-data-vox-lang`, or `/reference/mens-models/`.
- **`vox-foundation/vox-axis` (`README.md`, mirrored at `vox/crates/vox-gui/README.md`)**: Last reviewed `2026-11-10` (`v6.8`); row 26 (`mens` — MENS Corpus & Pipeline Studio, line 248) still cites `Qwen3 (0.6B–32B)` and lacks links to `vox-mens-index`, `vox-mens-playground`, and the HF datasets/Collection.

### 2. Hugging Face Surfaces (`brbrainerd/*`)
- **6 Legacy `Qwen3` Repos** (`brbrainerd/vox-mens-qwen3-{0.6b,1.7b,4b,8b,14b,32b}`, `20,955` combined downloads): None carry deprecation or superseding banners; all still present themselves as current (`gate-passed`, `vox mens hub pull --size ...`) with no pointer to `vox-mens-index` or the active `Qwen3.5`/`Qwen3.8` ladder. Historical weights must be preserved (never deleted).
- **Active Model Repos & Tags**:
  - `vox-mens-qwen3.5-0.8b`: tags `v1` (`ae4173e4...`), `v2` (`6842003f...`); `main` (`7120f866...`) is ahead of `v2`.
  - `vox-mens-qwen3.5-2b`: tags `v1` (`8e397a65...`), `v2` (`c16e57dd...`); `main` (`4895eca0...`) is ahead of `v2`.
  - `vox-mens-qwen3.5-4b`: tag `v1` (`1fd99424...`); `main` (`69e5d1d6...`) is ahead of `v1`.
  - `vox-mens-qwen3.5-9b`: tag `v1` (`7c726f7e...`); `main` (`68e98c8e...`) is ahead of `v1`.
  - `vox-mens-qwen3.8-27b`: `0` tags (`main` `f0556436...`), still `not-trained` placeholder (awaiting Phase 550/551 promotion).
  - `vox-mens-index`: `0` tags (`main` `06ebf4e4...`); links Space and both datasets, omits `27B` until gated, and lacks immutable tag + 40-char commit SHA columns. Model cards lack a `## Changelog` section.
- **Dataset Repos (`RepoTypeDataset`)**: Both `brbrainerd/vox-mens-eval-vox-lang-bench` (`main` `636b565a...`) and `brbrainerd/vox-mens-data-vox-lang` (`main` `a29074fa...`) are live as of `2026-11-25`, but both have **0 Git tags** (need immutable `v1` tags and changelog entries).
- **HF Collection (`brbrainerd/voxmens-fine-tuned-qwen35-and-qwen38-coding-models-6afabbcd95c64cce971327dd`)**: Contains only 4 items (`0.8b`, `2b`, `4b`, `9b`). Missing `vox-mens-qwen3.8-27b` (model), `vox-mens-index` (model), `vox-mens-playground` (space), `vox-mens-eval-vox-lang-bench` (dataset), and `vox-mens-data-vox-lang` (dataset). `upload_ladder_index` in `crates/vox-populi/src/mens/hub_sync.rs` currently pushes models + index + space to `collection_items` but omits both dataset repos.
- **HF Playground Space (`brbrainerd/vox-mens-playground`)**: Live (`sdk: static`, frontmatter lists `vox-mens-index` + 5 active models); needs post-Phase 551 resync and dataset cross-links.

## Locked Versioning & Lifecycle Rules (`VER-REL-01`)

1. **`main` = Latest Gate-Passed Release:** Never push ungated weights to `main`; `main` always tracks the newest release that passed `eval-gates-ladder.yaml` + `heldout_bench_v2`.
2. **Immutable `vN` Tags + 40-Char Commit SHAs:** Every promoted model checkpoint (`v1`, `v2`, `v3`, ...) and dataset snapshot (`v1`, `v2`, ...) receives an immutable annotated Git tag on Hugging Face (`create_tag`), and its tag + 40-char commit SHA are recorded in `ladder_index.json`, `contracts/capability/model-manifest.generated.json`, and each card's `## Changelog`.
3. **New Repo Only on Base-Family Change:** Continuous retrains on the same base family stay in the same repo (`vox-mens-qwen3.5-*`, `vox-mens-qwen3.8-27b`); only a base-family change (e.g., `Qwen3` → `Qwen3.5`/`Qwen3.8`) mints new repos.
4. **Legacy Preservation with Explicit Superseding Notices:** Legacy `vox-mens-qwen3-{0.6b,1.7b,4b,8b,14b,32b}` repos remain public and intact for reproducibility, with a top-of-card deprecation/superseding banner pointing to `vox-mens-index` and the active `Qwen3.5`/`Qwen3.8` ladder.
5. **Single-Owner README Mirror Parity:** Keep `voxlang.org/README.md` byte-identical with `vox/docs-astro/README.md`, and `vox-axis/README.md` byte-identical with `vox/crates/vox-gui/README.md`.
