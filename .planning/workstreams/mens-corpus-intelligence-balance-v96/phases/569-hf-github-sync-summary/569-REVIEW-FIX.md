---
phase: 569-hf-github-sync-summary
workstream: mens-corpus-intelligence-balance-v96
milestone: v9.6
remediated_at: 2026-11-30T12:32:00Z
status: remediated
critical_fixed: 5
warnings_fixed: 8
info_fixed: 2
info_deferred: 1
---

# Phase 569: Code Review Remediation Report (`569-REVIEW-FIX.md`)

All **5 Critical (`CR-01..05`)**, **8 Warning (`WR-01..08`)**, and **2 Info (`IN-02..03`)** findings from `569-REVIEW.md` have been remediated and verified across all 12 CI/unit/doc gates (`IN-01` recorded below as a deferred post-release refactor). All modified Rust files were formatted with `rustfmt --edition 2024`.

---

## Remediations Applied

### Critical (`FIX-CR-01` .. `FIX-CR-05`)

- **`FIX-CR-01` — Hardcoded vendor model IDs removed from `distill_gaps.rs`:**
  - Updated `candidate_allowlisted_models` in `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs` to source permissive teacher slugs from `vox_config::model_defaults::all()` (`role == "distill_teacher"`, defined in `contracts/orchestration/model-defaults.v1.yaml` and shared with `v94_teacher_distill.rs`).
  - Rewrote `verify_mit_or_apache_teacher` to normalize `~` aliases and split `(provider, family)` via `split_once('/')`, matching provider and family prefixes cleanly with zero `"vendor/model"` or `"gpt-4"`/`"gpt-5"` literals in Rust source.
- **`FIX-CR-02` — Resolved all 5 `vox-arch-check` `forbidden_pattern` errors:**
  - Replaced literal `"/usr/bin"` and `"/usr/local/bin"` candidates in `crates/vox-cli-research/src/gui/launch.rs` and `crates/voxup/src/desktop.rs` with `std::env::var_os("PATH")` (`std::env::split_paths`) discovery on Unix.
  - Updated `#[cfg(target_os = "windows")] fn install_windows_start_menu` in `crates/voxup/src/desktop.rs` to resolve PowerShell via `SystemRoot` (`System32\WindowsPowerShell\v1.0\powershell.exe`) or `PATH` lookup with `// vox-arch-check: allow shell-spawn`.
- **`FIX-CR-03` — Resolved all 10 `cargo clippy -- -D warnings` errors:**
  - Added `#[allow(dead_code)]` + cross-platform unit tests for library-exported OS launcher helpers in `crates/voxup/src/desktop.rs`.
  - Collapsed nested `if` blocks with let-chains in `crates/voxup/src/install.rs` and `crates/vox-corpus/src/corpus/v7/ingest.rs`.
  - Removed redundant `.into_iter()` in `crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs`.
  - Replaced default-then-mutate with struct update syntax (`BuildV7Config { enforce_floors: false, ..Default::default() }`) in `crates/vox-ml-cli/src/commands/corpus/build_v7.rs`.
  - Simplified identical conditional arms in `crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/fsm_extra_seeds.rs` and `.filter(...).map(...)` in `grid_seeds.rs`.
- **`FIX-CR-04` — Persistent same-volume `.hf-stage` staging + zero-copy hard-link weights staging:**
  - Added `scratch_for_run` in `crates/vox-populi/src/mens/hub_cards_push.rs` honoring `VOX_MENS_HF_STAGE_DIR` when set, else `<run_parent>/.hf-stage` (`vox-mens-hf-stage-...` with `0700` Unix permissions and automatic `TempDir` drop cleanup), falling back to `std::env::temp_dir()` only if creation fails. Wired `publish_adapter_run_dir_with_spoke`, `sync_all_sizes_with_spoke`, `ensure_ladder_repos`, `sync_cards_only`, `sync_diverged_cards_in_place`, and `push_one` to `scratch_for_run`.
  - Added `stage_immutable_blob` (`std::fs::hard_link` with `std::fs::copy` cross-device fallback) in `crates/vox-populi/src/mens/hub_sync.rs` (`stage_publish_bundle` and `stage_publish_bundle_spoke`) for `.safetensors` and `tokenizer.json` blobs, plus unit test `stage_publish_bundle_hardlinks_weights_and_cleans_up_hf_stage_dir`.
- **`FIX-CR-05` — macOS `universal-apple-darwin` fallback in `voxup` + flat `dist-release/` upload in `release-gui.yml`:**
  - Added `desktop_asset_candidates` and `select_desktop_asset_name` in `crates/voxup/src/desktop.rs` (wired into `crates/voxup/src/install.rs`) so `aarch64-apple-darwin` and `x86_64-apple-darwin` prefer arch-specific archives and seamlessly fall back to `axis-<tag>-universal-apple-darwin.tar.gz` (updating `archive_name` prior to SHA-256 verification against `axis-checksums.txt`), covered by `macos_desktop_asset_falls_back_to_universal_apple_darwin`.
  - Updated `.github/workflows/release-gui.yml` (`publish` job) to stage only flat distributable release files (`.tar.gz`, `.zip`, `.dmg`, `.msi`, `-setup.exe`, `.deb`, `.AppImage`, and merged `axis-checksums.txt`) into `dist-release/` (excluding `*.app/*` directory entries and `axis-checksums-*.txt` fragments) and pass `files: dist-release/*` with `fail_on_unmatched_files: true`.

### Warnings (`FIX-WR-01` .. `FIX-WR-08`)

- **`FIX-WR-01` — Window-bounded checkpoint cursor across `WindowBfdPacker` batches (Metal & CUDA):**
  - Computed `window_min_idx` and `window_max_idx` per flushed `scaled_bins` batch in both `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs` and `crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs` (and `checkpoint_mid.rs`), recording `pair_offset = window_min_idx` on mid-window pause/OOM so unprocessed bins are never skipped, and `pair_offset = window_max_idx + 1` at end-of-window pause/periodic checkpoints.
- **`FIX-WR-02` — Symlink & file-permission preservation for macOS `.app` bundles:**
  - Updated `copy_file` and `copy_dir_recursive` in `crates/voxup/src/desktop.rs` to inspect `entry.file_type()?`, recreate symbolic links via `std::os::unix::fs::symlink`, and preserve source file modes (`0o644` on `.plist`/resources vs `0o755` on binaries) so `codesign` seals remain valid.
- **`FIX-WR-03` — Shortcut name sanitization, env-passed PowerShell args, and dangling-symlink uninstall:**
  - Added `validate_shortcut_display_name` rejecting path separators/`:`/`..`/control chars, passed `VOX_LNK_PATH`/`VOX_GUI_PATH`/`VOX_WORK_DIR` via `Command::env` to a static PowerShell script string, switched `uninstall_desktop` to `fs::symlink_metadata`, and canonicalized parent ancestors (without dereferencing final owned symlinks) in `is_under_home`. Covered by unit tests in `crates/voxup/src/desktop.rs`.
- **`FIX-WR-04` — UTF-8 char-boundary safety in teacher traces & Hub size filters:**
  - Used `steps.floor_char_boundary(steps.len().saturating_sub(120))` in `crates/vox-ml-cli/src/commands/corpus/distill_gaps_worker.rs` and `want.get(..prefix.len())` in `crates/vox-populi/src/mens/hub_sync.rs::size_in_scope` (covered by `size_in_scope_handles_multibyte_utf8_without_panicking`).
- **`FIX-WR-05` — `DedupGuard` output seeding, live construct-floor deficits, and pre-spawn spend reservation:**
  - Added `ConstructFloorPolicy::evaluate` (`crates/vox-corpus/src/corpus/v7/ingest.rs`) to initialize `construct_deficits` from live `deduped` floor deficits, added `DedupGuard::seed_existing_output_row` to seed existing `args.output` rows, and added `try_reserve_call_budget` + `SpendReservationGuard` (`Drop`) so concurrent tasks cannot overshoot `--max-spend-usd`. Covered by `dedup_guard_seeds_existing_rows_and_caps_concurrent_spend_reservation`.
- **`FIX-WR-06` — Fail-closed 6-suite canonical held-out audit in `eval-gate`:**
  - Updated `check_leakage_precondition_for_run` (`crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs`) to fail closed (`passed: false, block: true`) if any of the 6 canonical suites under `mens/data/` is missing or empty when anchored at `mens/data/heldout_bench/manifest.json`, while preserving standalone custom synthetic bench manifests in tests. Added `check_leakage_precondition_fails_closed_when_secondary_canonical_suite_missing` in `eval_gate/tests.rs`.
- **`FIX-WR-07` — Documentation & satellite README alignment:**
  - Removed the stale `"has 404'd"` warning in `docs/src/reference/installation.md` (reflecting live `HTTP/2 200` on `https://voxlang.org/voxup`), aligned `crates/vox-gui/README.md` and `docs-astro/README.md` to `33` `SURFACE_REGISTRY` views / `60`-row suite matrix / `VoxDb` v`99`, and updated `docs/src/reference/mens-models.md` to document the 6-source `dogfood_v7` mix in `mens/config/mix.yaml` while preserving all heading anchors.
- **`FIX-WR-08` — Lexer-backed `has_balanced_braces` & precision `"line"` stripping in `extract_diagnostic_kind`:**
  - Re-implemented `has_balanced_braces` (`crates/vox-corpus/src/corpus/v7/ingest.rs`) using block-comment stripping outside string literals + `vox_compiler::lexer::lex` `Token::LBrace`/`Token::RBrace` balance, and tightened `extract_diagnostic_kind` (`crates/vox-corpus/src/corpus/v7/structural_dedup.rs`) so words like `"linear"` and `"lines"` are preserved while line-number tokens (`"line"`, `"line14"`, `"line:14:2"`) are stripped.

### Info (`FIX-IN-02`, `FIX-IN-03`, and Deferred `IN-01`)

- **`FIX-IN-02` — Per-source MIT / Apache-2.0 license inference in `vox mens hub dataset`:**
  - Added `infer_source_license_from_path` and `parse_dataset_source_arg` (`path[::rel][@license]`) in `crates/vox-ml-cli/src/commands/mens/hub.rs` and multi-source YAML `license:` / manifest attribution in `crates/vox-populi/src/mens/hub_dataset.rs`, covered by `infer_source_license_detects_mit_and_mixed_teacher_provenance`.
- **`FIX-IN-03` — Exact `v6_prompt_response_chars` clean-checkout fallback (`3_852_902`):**
  - Updated `measure_v6_baseline` in `crates/vox-ml-cli/src/commands/corpus/build_v7_output.rs:224` from `3_830_000` to `3_852_902` to match `contracts/reports/mens-corpus-v7-provenance.json` (`37.23%` reduction).
- **Deferred `IN-01` — Cross-crate deduplication of ~1,000-line `run_training_loop` across Metal & CUDA plugins:**
  - Deferred to post-`v9.6` architectural cleanup to avoid high-risk cross-backend trait churn across `vox-plugin-mens-candle-metal` and `vox-plugin-mens-candle-cuda` immediately prior to milestone release archival; `FIX-WR-01` was applied identically in both backend loops and verified via `clippy` (Metal) and `cargo check` (CUDA).

---

## Verification Gates Summary

| # | Gate Command | Exit Code | Result |
|---|---|---:|---|
| 1 | `timeout 120s ./target/debug/vox-arch-check` | `0` | `0` `forbidden_pattern` errors |
| 2 | `timeout 120s cargo test -p vox-config --test model_defaults_test` | `0` | `4 passed; 0 failed` |
| 3 | `timeout 300s cargo clippy -p voxup -p vox-cli-research -p vox-corpus -p vox-ml-cli -p vox-populi -p vox-plugin-mens-candle-core -p vox-plugin-mens-candle-metal --features vox-populi/mens-hf-hub --all-targets -- -D warnings` | `0` | `0` warnings / `0` errors across all 7 crates & test targets |
| 4 | `timeout 180s cargo check -p vox-plugin-mens-candle-cuda --lib` | `0` | Clean type/syntax check |
| 5 | `timeout 180s cargo test -p voxup` | `0` | `135 passed; 0 failed` (`40` lib + `79` bin + `16` integration) |
| 6 | `timeout 180s cargo test -p vox-corpus --lib corpus::v7` | `0` | `10 passed; 0 failed` |
| 7 | `timeout 180s cargo test -p vox-ml-cli --lib commands::corpus` | `0` | `45 passed; 0 failed` |
| 8 | `timeout 180s cargo test -p vox-ml-cli --lib commands::mens::eval_gate` (+ `commands::mens::hub`) | `0` | `80 passed; 0 failed` (+ `6 passed; 0 failed` in `mens::hub`) |
| 9 | `timeout 180s cargo test -p vox-plugin-mens-candle-core --lib` | `0` | `98 passed; 0 failed` |
| 10 | `timeout 180s cargo test -p vox-populi --features mens-hf-hub --lib mens::` | `0` | `435 passed; 0 failed` |
| 11 | `env VOX_HUB_CARDS_DIR=/Users/brbrainerd/dev/vox/mens/runs/hub_cards timeout 60s cargo test -p vox-populi --features mens-hf-hub --lib lints_hold_on_rendered_cards_dir -- --ignored` | `0` | `1 passed; 0 failed` |
| 12 | `timeout 120s ./target/debug/vox-doc-pipeline --lint-only --paths reference/mens-models.md reference/installation.md architecture/mens-v96-corpus-intelligence-balance-research-2026.md` | `0` | `vox-doc-pipeline lint complete — no hard errors` |
