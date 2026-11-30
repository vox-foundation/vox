---
phase: 569-hf-github-sync-summary
reviewed: 2026-11-30T11:51:30Z
depth: deep
files_reviewed: 46
files_reviewed_list:
  - crates/vox-corpus/src/corpus/mod.rs
  - crates/vox-corpus/src/corpus/v7/mod.rs
  - crates/vox-corpus/src/corpus/v7/structural_dedup.rs
  - crates/vox-corpus/src/corpus/v7/ingest.rs
  - crates/vox-corpus/src/corpus/v7/decontaminate.rs
  - crates/vox-corpus/src/corpus/v7/harness_oracle.rs
  - crates/vox-ml-cli/src/commands/corpus/mod.rs
  - crates/vox-ml-cli/src/commands/corpus/build_v7.rs
  - crates/vox-ml-cli/src/commands/corpus/build_v7_output.rs
  - crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs
  - crates/vox-ml-cli/src/commands/corpus/distill_gaps_worker.rs
  - crates/vox-ml-cli/src/commands/corpus/gapfill_seeds.rs
  - crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/traces_math.rs
  - crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/algos_ds.rs
  - crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/adt_fsm_surfaces.rs
  - crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/strings_grid.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/mod.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/tests.rs
  - crates/vox-ml-cli/src/commands/mens/hub.rs
  - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/packing.rs
  - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/logic.rs
  - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/types.rs
  - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs
  - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs
  - crates/vox-populi/src/mens/hub.rs
  - crates/vox-populi/src/mens/hub_dataset.rs
  - crates/vox-populi/src/mens/hub_sync.rs
  - crates/vox-populi/src/mens/hub_card/lints_tests.rs
  - crates/vox-populi/src/mens/hub_card/tests/index_card.rs
  - crates/vox-populi/templates/hub/index.md
  - mens/config/mix.yaml
  - mens/config/mix-vox-lang.yaml
  - mens/config/eval-gates-v96-v2.yaml
  - docs/src/reference/mens-models.md
  - docs/src/architecture/mens-v96-corpus-intelligence-balance-research-2026.md
  - README.md
  - docs-astro/README.md
  - crates/vox-gui/README.md
  - crates/voxup/src/desktop.rs
  - crates/voxup/src/install.rs
  - crates/voxup/src/uninstall.rs
  - crates/vox-cli-research/src/gui/launch.rs
  - .github/workflows/release-gui.yml
  - docs/src/reference/installation.md
findings:
  critical: 5
  warning: 8
  info: 3
  total: 16
status: issues_found
---

# Phase 569: Code Review Report

## Summary

Deep read-only review across all 46 scoped files for Milestone `v9.6` (`mens-corpus-intelligence-balance-v96`, Phase 569) plus live execution of `vox-arch-check`, `cargo test -p vox-config --test model_defaults_test`, `vox-doc-pipeline --lint-only`, and `cargo clippy -- -D warnings`.

**Invariants verified clean:**
- **Clavis secret resolution (`AGENTS.md §Secret Management`):** Zero new raw `std::env::var` secret reads; Hugging Face token resolution routes through `vox_secrets::resolve_secret(SecretId::HuggingFaceToken)` (`crates/vox-populi/src/mens/hub.rs:823`) and OpenRouter teacher distillation routes through `vox_actor_runtime::llm::llm_chat` (`crates/vox-ml-cli/src/commands/corpus/distill_gaps_worker.rs:102`).
- **Model-agnostic LLM call boundary (`AGENTS.md §Model-Agnostic LLM Boundary`):** Zero hardcoded vendor hostnames (`api.openai.com`, `api.anthropic.com`, `openrouter.ai`, etc.) in workspace Rust code; teacher distillation calls `vox_actor_runtime::llm::llm_chat`.
- **Application cryptography boundary (`AGENTS.md §Cryptography Policy`):** All hashing in `v7` corpus curation, leakage auditing, and HF Hub manifests uses `vox_crypto::hash::blake3_hex` / `blake3_hash` (`crates/vox-corpus/src/corpus/v7/structural_dedup.rs:13`, `decontaminate.rs:18`, `leakage.rs:7`, `hub_dataset.rs:283`, `hub_sync.rs:804`); `voxup` SHA-256 release verification routes through `vox_crypto::sha256_hex`.
- **Machine-local path hygiene & doc frontmatter:** Zero `/Users/brbrainerd` leaks across all 46 files; `vox-doc-pipeline --lint-only` passed with zero hard errors on `mens-models.md`, `mens-v96-corpus-intelligence-balance-research-2026.md`, and `installation.md`.

**Blocking issues identified (`5` critical, `8` warnings, `3` info):**
Three distinct CI gates currently fail outright (`vox-config` `model_defaults_test`, `vox-arch-check`, and `cargo clippy -- -D warnings`), `hub_sync.rs` stages 50+ GB `27B` Xet upload bundles into reaped OS `$TMPDIR` (`os error 2`), and `.github/workflows/release-gui.yml` packages `universal-apple-darwin` while `voxup` queries `aarch64-apple-darwin`/`x86_64-apple-darwin` and fails closed on every Mac.

---

## Structural Findings (vox-arch-check)

1. **`target/debug/vox-arch-check` — 0 errors in MENS crates; 5 blocking `forbidden_pattern` errors in desktop installer/launcher files** (`forbidden_pattern = "error"` in `docs/src/architecture/layers.toml:99`):
   - `[no-hardcoded-abs-path]` `crates/vox-cli-research/src/gui/launch.rs:117` — `PathBuf::from("/usr/bin")`
   - `[no-hardcoded-abs-path]` `crates/vox-cli-research/src/gui/launch.rs:118` — `PathBuf::from("/usr/local/bin")`
   - `[no-hardcoded-shell-spawn]` `crates/voxup/src/desktop.rs:361` — `std::process::Command::new("powershell")`
   - `[no-hardcoded-abs-path]` `crates/voxup/src/desktop.rs:501` — `PathBuf::from("/usr/bin")`
   - `[no-hardcoded-abs-path]` `crates/voxup/src/desktop.rs:502` — `PathBuf::from("/usr/local/bin")`
2. **`cargo test -p vox-config --test model_defaults_test` — FAILED (exit 101)** on `no_hardcoded_vendor_model_ids_outside_the_defaults_contract`:
   - `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs:64` (`"openai/gpt"`), `:65` (`"gpt-4"`), `:66` (`"gpt-5"`), `:69` (`"google/gemini"`), `:114` (`"deepseek/deepseek-chat"`), `:115` (`"qwen/qwen3-coder"`), plus sibling `crates/vox-ml-cli/src/commands/mens/v94_teacher_distill.rs:99` (`"deepseek/deepseek-chat"`).
3. **`cargo clippy -- -D warnings` — FAILED (exit 101)** across `voxup` (4 errors), `vox-corpus` (1 error), and `vox-ml-cli` (5 errors) — detailed in **CR-03**.

---

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Hardcoded Vendor Model IDs Break `vox-config` `model_defaults_test` Contract Gate
- **File:** `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs:64-69, 113-117` (plus sibling `crates/vox-ml-cli/src/commands/mens/v94_teacher_distill.rs:99`)
- **Issue:** `cargo test -p vox-config --test model_defaults_test` fails with exit code `101` on `no_hardcoded_vendor_model_ids_outside_the_defaults_contract`. `verify_mit_or_apache_teacher` (`distill_gaps.rs:60-72`) embeds literal `"openai/gpt"`, `"gpt-4"`, `"gpt-5"`, and `"google/gemini"`, while `candidate_allowlisted_models` (`distill_gaps.rs:113-117`) hardcodes `"deepseek/deepseek-chat"`, `"qwen/qwen3-coder"`, and `"qwen/qwen-2.5-coder-32b-instruct"` directly in Rust source outside `contracts/orchestration/model-defaults.v1.yaml`.
- **Fix:** Register a `teacher_distill` role (primary + MIT/Apache-2.0 fallbacks) in `contracts/orchestration/model-defaults.v1.yaml`, expose the generated constants in `vox-config`, and read them in `candidate_allowlisted_models` (and `v94_teacher_distill.rs:99`). In `verify_mit_or_apache_teacher`, parse `(provider, family)` via `m.split_once('/')` and match provider/family tokens separately (`provider == "openai" || provider == "anthropic" || provider == "google" || family.starts_with("claude") || family.starts_with("gemini") || ...`) without embedding literal `"vendor/model"` strings, or move teacher license allowlist/denylist rules into a contract YAML file.

### CR-02: Blocking `vox-arch-check` `forbidden_pattern` Violations in `vox-cli-research` and `voxup`
- **File:** `crates/vox-cli-research/src/gui/launch.rs:117-118` and `crates/voxup/src/desktop.rs:361, 501-502`
- **Issue:** `vox-arch-check` fails CI with 5 errors under `docs/src/architecture/layers.toml:514-554`:
  1. `launch.rs:117-118` and `desktop.rs:501-502` construct `PathBuf::from("/usr/bin")` and `PathBuf::from("/usr/local/bin")`, matching `no-hardcoded-abs-path` (`"/(tmp|usr|etc|var|home|opt|bin|root)\b`).
  2. `desktop.rs:361` calls `std::process::Command::new("powershell")`, matching `no-hardcoded-shell-spawn` (`Command::new\(\s*"(cmd|cmd\.exe|powershell|pwsh|sh|bash)"`). Note `install_windows_start_menu` at `desktop.rs:340` is NOT `#[cfg(windows)]`-gated (it is called from `#[cfg(target_os = "windows")]` at line 206, or suppressed with `#[cfg(not(target_os = "windows"))] let _ = &spec;`? Actually `install_windows_start_menu` has no `#[cfg(target_os = "windows")]` attribute on the function itself!).
- **Fix:**
  1. Gate `install_windows_start_menu` with `#[cfg(target_os = "windows")]`, resolve `pwsh` / `powershell.exe` via `SystemRoot` (`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`) or `which`, and add `// vox-arch-check: allow shell-spawn` if keeping `Command::new` after gating per `layers.toml:525-526`.
  2. In `launch.rs:116-119` and `desktop.rs:500-503`, discover Unix system binaries via `std::env::var_os("PATH")` (`std::env::split_paths`) instead of hardcoding `"/usr/bin"` and `"/usr/local/bin"` (or join from `Path::new("/")` with explicit `#[cfg(unix)]` + `// vox-arch-check: allow abs-path` per `layers.toml:552` where OS bundle locations genuinely require POSIX FHS paths).

### CR-03: 10 Blocking `cargo clippy -- -D warnings` Errors Across `voxup`, `vox-corpus`, and `vox-ml-cli`
- **File:** `crates/voxup/src/desktop.rs:97, 102, 110`, `crates/voxup/src/install.rs:300`, `crates/vox-corpus/src/corpus/v7/ingest.rs:381`, `crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs:919`, `crates/vox-ml-cli/src/commands/corpus/build_v7.rs:364`, `crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/fsm_extra_seeds.rs:46, 102`, `crates/vox-ml-cli/src/commands/corpus/gapfill_seeds/grid_seeds.rs:369`
- **Issue:** Running `cargo clippy -- -D warnings` fails compilation in three crates:
  1. `voxup` (`desktop.rs:97, 102, 110`): `pub fn linux_applications_dir`, `pub fn linux_icons_root`, and `pub fn windows_start_menu_programs_dir` trigger `-D dead-code` on macOS (binary crate `voxup` only calls each helper inside `#[cfg(target_os = "linux")]` or `#[cfg(target_os = "windows")]` blocks and OS-gated tests).
  2. `voxup` (`install.rs:300-310`) & `vox-corpus` (`v7/ingest.rs:381-390`): nested `if ... { if let Some(...) = ... }` fails `-D clippy::collapsible-if`.
  3. `vox-ml-cli` (`eval_gate/leakage.rs:919`): `.zip(best.into_iter())` fails `-D clippy::useless-conversion`.
  4. `vox-ml-cli` (`corpus/build_v7.rs:363-364`): `let mut cfg = BuildV7Config::default(); cfg.enforce_floors = false;` fails `-D clippy::field-reassign-with-default`.
  5. `vox-ml-cli` (`gapfill_seeds/fsm_extra_seeds.rs:46-50, 102-106`): duplicate `else if` branches (`else if req == 0 || f <= 1 { 0 }` and `if delta >= 0 || code + delta >= 0 { code + delta } else { code + delta }`) fail `-D clippy::if-same-then-else`.
  6. `vox-ml-cli` (`gapfill_seeds/grid_seeds.rs:369`): `.filter_map(|(i, r)| (r.len() > i).then(...))` fails `-D clippy::filter-map-bool-then`.
- **Fix:** Gate OS-specific helpers in `voxup/src/desktop.rs` with `#[cfg(any(target_os = "linux", test))]` / `#[cfg(any(target_os = "windows", test))]` (and include unit tests for those pure path functions on all hosts), collapse the two nested `if`s with let-chains (`&& let Some(...)`), drop `.into_iter()` at `leakage.rs:919`, initialize `BuildV7Config { enforce_floors: false, ..Default::default() }` at `build_v7.rs:363`, simplify `fsm_extra_seeds.rs:46-50` (`else if req == 0 || f <= 1 { 0 }`) and `:101-106` (`if code >= 0 { code + delta }`), and use `.filter(...).map(...)` at `grid_seeds.rs:369`.

### CR-04: `$TMPDIR` Reaping (`os error 2`) & 50+ GB Root-Volume Copy Hazard During `27B` HF Xet Uploads
- **File:** `crates/vox-populi/src/mens/hub_sync.rs:867, 881, 1311-1318, 2023-2027` and `crates/vox-populi/src/mens/hub_cards_push.rs:245-256, 327`
- **Issue:**
  1. `publish_adapter_run_dir_with_spoke` (`hub_sync.rs:1311-1314`) creates its staging directory under `std::env::temp_dir()` (`/var/folders/.../T/vox-mens-hf-stage-...` on macOS), and `hub_cards_push::scratch` (`hub_cards_push.rs:245`) likewise allocates `tempfile::Builder::new().tempdir()` under `$TMPDIR`. During multi-hour `27B` Xet uploads (~54 GB BF16 `recombined_full/*.safetensors` + adapters), macOS `dirhelper` / Linux `systemd-tmpfiles-clean` reaps untouched small files (`README.md`, `config.json`, `hf_sync_manifest.json`) in `$TMPDIR` before inline regular-file commit runs at the end of the Xet upload, aborting the multi-hour upload at 99% with `ENOENT` (`os error 2`).
  2. `stage_publish_bundle` (`hub_sync.rs:867, 881`) performs full `std::fs::copy` of every `recombined_full/model-*.safetensors` shard even during metadata-only inspection passes (`sync_all_sizes_with_spoke` at `hub_sync.rs:2023-2027` and `sync_cards_only` at `hub_cards_push.rs:327`), copying 50+ GB per size into `$TMPDIR` just to read `hf_sync_manifest.json` and lint `README.md`.
- **Fix:**
  1. Create staging directories adjacent to `run_dir` on the same persistent filesystem (`let stage_parent = run_dir.parent().unwrap_or(run_dir).join(".hf-stage"); tempfile::Builder::new().prefix("vox-mens-hf-stage-").tempdir_in(&stage_parent)`), never under `std::env::temp_dir()`.
  2. Replace `std::fs::copy` for immutable `.safetensors` and `tokenizer.json` blobs in `stage_publish_bundle` (`hub_sync.rs:867, 881, 796, 845, 922`) with hard-link-first (`std::fs::hard_link(&src, &dst).or_else(|_| std::fs::copy(&src, &dst).map(|_| ()))`, matching `crates/vox-ml-cli/src/commands/mens/hub.rs:263`), turning 54 GB staging copies into instantaneous zero-byte metadata operations on the same volume.

### CR-05: macOS Target-Triple Mismatch & Nested Artifact Glob Between `release-gui.yml` and `voxup` Breaks `voxup install`
- **File:** `.github/workflows/release-gui.yml:38-39, 215, 264-268, 295`, `crates/voxup/src/desktop.rs:62-74`, and `crates/voxup/src/install.rs:281-296`
- **Issue:**
  1. `.github/workflows/release-gui.yml:38-39` builds macOS with `matrix.target = universal-apple-darwin`, producing `axis-<tag>-universal-apple-darwin.tar.gz` (line 215). However, `voxup::install::install_desktop_component` (`install.rs:281-296`) looks up `desktop_asset_name("axis", &release.tag, host_target_triple())`, where `host_target_triple()` (`desktop.rs:73`) returns `env!("TARGET")` (`"aarch64-apple-darwin"` or `"x86_64-apple-darwin"`). Because `install_desktop_component` fails closed when that exact archive is absent (`install.rs:288-295`), **`voxup install` (`default` and `full` tiers) will fail 100% of the time on every Apple Silicon and Intel Mac**.
  2. In `.github/workflows/release-gui.yml:264-268`, `actions/download-artifact@v8` with `pattern: ...` and `path: release-artifacts` (without `merge-multiple: true`) creates per-artifact subdirectories, including raw `axis-checksums-<target>.txt` fragments and macOS `Vox.app` directory trees inside `gui-bundle-universal-apple-darwin`. Passing `files: release-artifacts/**/*` (`release-gui.yml:295`) to `softprops/action-gh-release@v2` either fails on directory entries inside `Vox.app` or pollutes the release with internal bundle files (`Info.plist`, `PkgInfo`, checksum fragments).
- **Fix:**
  1. On macOS (`cfg!(target_os = "macos")` or `target_triple.ends_with("-apple-darwin")`), teach `voxup` (`install.rs:281-287`) to check `axis-<tag>-<arch>-apple-darwin.tar.gz` first and fall back to `axis-<tag>-universal-apple-darwin.tar.gz` (updating `archive_name` before SHA-256 verification).
  2. In `.github/workflows/release-gui.yml`, stage only flat distributable files (`.tar.gz`, `.zip`, `.dmg`, `.msi`, `-setup.exe`, `.deb`, `.AppImage`, and merged `axis-checksums.txt`) into a clean `dist-release/` upload directory, excluding unarchived `.app` directories and `axis-checksums-*.txt` fragments.

---

## Warnings

### WR-01: `WindowBfdPacker` Shuffled-Bin `pair_loop_idx` Corrupts `--resume` / Pause / OOM Checkpoint Offset
- **File:** `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs:82, 588-590, 870, 909`, `crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs:85, 588-590, 899, 938`, and `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/packing.rs:124-136`
- **Issue:** `WindowBfdPacker` (`W = 64`) accumulates 64 sequential examples (`pair_loop_idx = k..k+64`), sorts them descending by length, packs them into ~20–30 bins, and **shuffles the bins** (`packing.rs:133`). Inside the inner `for (bin, norm_scale) in scaled_bins` loop (`mod.rs:588-590`), both Metal and CUDA set `let pair_loop_idx = bin.last().expect("non-empty bin").pair_loop_idx;` and write `pair_offset: pair_loop_idx + 1` into `CheckpointState` on mid-epoch save, pause, or OOM (`metal/mod.rs:601, 675, 870, 909`). If bin 1 of 25 happens to contain item `k+63` and triggers a checkpoint or pause, resuming from `pair_offset = k+64` **permanently skips the remaining 24 bins (~60 examples)** in that window; conversely, if bin 24 ends on item `k+2`, resuming from `k+3` re-trains ~60 already-applied examples.
- **Fix:** Compute `let window_min_idx = scaled_bins.iter().flat_map(|(b, _)| b.iter().map(|it| it.pair_loop_idx)).min()` and `window_max_idx` per flushed window: save `window_min_idx` as `pair_offset` for mid-window pause/OOM checkpoints, and only advance `CheckpointState.pair_offset` to `window_max_idx + 1` after the final bin of `scaled_bins` finishes its step.

### WR-02: `copy_dir_recursive` Breaks macOS `.app` Code Signatures by Dereferencing Symlinks & `chmod 0755`ing All Files
- **File:** `crates/voxup/src/desktop.rs:442-456`
- **Issue:** `copy_dir_recursive` checks `if from.is_dir()` (which follows symlinks) instead of `entry.file_type()?.is_symlink()`, and calls `set_executable(&to)` (`0o755`) unconditionally on every copied regular file (`desktop.rs:452`). Standard macOS `.app` bundles rely on relative symlinks inside `Contents/Frameworks/*.framework/Versions/Current` and expect non-executable permissions on `Contents/Info.plist`, `Contents/Resources/*.icns`, and code-signature seal metadata (`Contents/_CodeSignature/CodeResources`). Dereferencing framework symlinks or mutating non-binary file modes invalidates Apple's `codesign` seal, causing macOS Gatekeeper to reject `~/Applications/Vox.app` as damaged.
- **Fix:** Inspect `let ft = entry.file_type()?;`: recreate symlinks on Unix via `std::os::unix::fs::symlink(std::fs::read_link(&from)?, &to)`, recurse only when `ft.is_dir()`, and preserve the source file's permissions (`std::fs::metadata(&from)?.permissions()`) instead of stamping `0o755` onto `.plist`, `.icns`, and `.png` files.

### WR-03: Unsanitized `display_name` Path Join in `install_windows_start_menu` and Broken-Symlink Handling in `uninstall_desktop`
- **File:** `crates/voxup/src/desktop.rs:340-364, 378-429`
- **Issue:**
  1. `install_windows_start_menu` (`desktop.rs:343`) joins `format!("{}.lnk", spec.display_name)` directly onto the Start Menu path without rejecting path separators (`/`, `\`, `..`) and interpolates file paths into a `-Command` PowerShell script string rather than passing paths via child environment variables.
  2. `uninstall_desktop` (`desktop.rs:389`) guards removal with `if !path.exists()`, which returns `false` for dangling symlinks, leaving orphaned symlinks behind; additionally, `is_under_home` (`desktop.rs:424-429`) compares `canonicalize_best_effort(path)` against `canonicalize_best_effort(home)`, which rejects legitimate owned symlinks inside `home` whose target resides outside `home`.
- **Fix:** Validate `spec.display_name` contains no path separators or `..`, pass `VOX_LNK_PATH` / `VOX_GUI_PATH` / `VOX_WORK_DIR` via `Command::env` to a static PowerShell script string (`$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:VOX_LNK_PATH); ...`), check `path.symlink_metadata().is_ok()` in `uninstall_desktop`, and canonicalize `path.parent()` (not the final symlink component) in `is_under_home`.

### WR-04: UTF-8 Byte-Offset Slicing Panics on Multi-Byte Unicode in Teacher Traces & Hub Size Filters
- **File:** `crates/vox-ml-cli/src/commands/corpus/distill_gaps_worker.rs:354` and `crates/vox-populi/src/mens/hub_sync.rs:1958`
- **Issue:**
  1. `distill_gaps_worker.rs:354` slices `&steps[steps.len().saturating_sub(120)..]` by raw byte index on LLM-generated `think_steps`, which frequently contains multi-byte UTF-8 characters (`→`, `—`, `≤`, `×`). Landing inside a multi-byte codepoint panics the worker task.
  2. `hub_sync.rs:1958` indexes `want[..prefix.len()]` (`prefix = "qwen3.5-"`) before checking ASCII boundaries; if a caller passes a non-ASCII `--size` argument whose byte 8 splits a multi-byte character, `size_matches` panics.
- **Fix:** In `distill_gaps_worker.rs:354`, find a valid char boundary (`let start = steps.floor_char_boundary(steps.len().saturating_sub(120)); &steps[start..]`). In `hub_sync.rs:1958`, replace `want.len() > prefix.len() && want[..prefix.len()].eq_ignore_ascii_case(prefix)` with `want.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix)) && want.len() > prefix.len()`.

### WR-05: `distill-gaps` Drops Loaded Output Rows Before `DedupGuard`, Hardcodes Deficits, and Overshoots `--max-spend-usd`
- **File:** `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs:289-294, 317-332, 360-365` and `crates/vox-ml-cli/src/commands/corpus/distill_gaps_worker.rs:129, 255`
- **Issue:**
  1. At `distill_gaps.rs:324-332`, `ingest_jsonl_file(&args.output, ...)` loads existing rows from `args.output` (`mens/data/mix_sources/v7_teacher_gapfill.jsonl` by default, which is NOT among the files scanned by `build_v7::collect_existing_candidates` at `build_v7.rs:171-189`), prints `prev.len()`, and immediately drops `prev` without inserting its AST skeletons/shingles into `guard` or decrementing `accepted` / `construct_deficits`! Re-running `distill-gaps` with default `-o` and empty `--mirror-output` re-generates duplicate skeletons.
  2. `distill_gaps.rs:289-294` hardcodes `state_machine: 75, actor: 24, workflow: 24` instead of computing live deficits from `ConstructFloorPolicy::default().evaluate(&deduped)`.
  3. `distill_gaps.rs:361` checks `g.spent_usd >= args.max_spend_usd` before spawning up to `concurrency` (`10`) concurrent teacher + repair calls that only record spend on completion (`distill_gaps_worker.rs:129`), allowing parallel workers to overshoot small `--max-spend-usd` caps.
- **Fix:** Seed `guard` (`skeletons`, `shingles`, and deficit counters) with every row in `prev` at `distill_gaps.rs:324-332`, derive initial `construct_deficits` from `ConstructFloorPolicy::default().evaluate(&deduped).deficits`, and reserve an estimated per-call cost budget under the `guard` mutex prior to dispatching each worker.

### WR-06: `check_leakage_precondition_for_run` Silently Skips Missing Held-Out Benchmark Files
- **File:** `crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs:234-240`
- **Issue:** While `HeldoutFirewall::load_all_six` (`crates/vox-corpus/src/corpus/v7/decontaminate.rs:156-174`) strictly fails closed if any of the 6 canonical held-out suites is missing, `check_leakage_precondition_for_run` (`check_run.rs:238`) applies `.filter(|(_, path)| path.is_file())` to the 5 secondary suites (`heldout_bench_v2`, `heldout_bench_v2_canary`, `vox_think`, `gsm8k_think`, `math500_think`). If any secondary benchmark file is moved or absent in a clean checkout, `eval-gate` silently evaluates fewer than 6 suites and reports `leakage_audit_passed = true`.
- **Fix:** Fail closed in `check_leakage_precondition_for_run` whenever any of the 6 required canonical suite files in `mens/data/` is missing or loads `0` items, matching `HeldoutFirewall::load_all_six`.

### WR-07: Contradictory `voxup` Bootstrap Docs and Stale Surface/Suite/Schema Counts Across READMEs & Reference Docs
- **File:** `docs/src/reference/installation.md:49-50`, `crates/vox-cli-research/src/gui/launch.rs:216`, `README.md:8, 56, 240, 337, 342`, `crates/vox-gui/README.md:6, 21, 43, 89, 97, 120`, `docs-astro/README.md:9-10, 92`, and `docs/src/reference/mens-models.md:56, 61`
- **Issue:**
  1. `docs/src/reference/installation.md:49-50` warns *"Do not pipe the live URL into a shell today — `https://voxlang.org/voxup` has 404'd"*, directly contradicting `README.md:342` (*"`/voxup` and `/voxup.ps1` bootstrap scripts are served and Playwright-tested on `voxlang.org`"*), `docs-astro/README.md:92`, and the runtime remediation message printed by `crates/vox-cli-research/src/gui/launch.rs:216` (`curl --proto '=https' --tlsv1.2 -sSf https://voxlang.org/voxup | sh`).
  2. `README.md` reports **33** `SURFACE_REGISTRY` views, a **60-row** suite status matrix, and `VoxDb` schema baseline **v`99`**, whereas `crates/vox-gui/README.md` (`lines 6, 21, 43, 89, 97, 120`) and `docs-astro/README.md` (`lines 9-10`) still cite **32** `SURFACE_REGISTRY` views, **48-row** suite status matrix, and `VoxDb` **v`97`**.
  3. `docs/src/reference/mens-models.md:56, 61` still states `train_mixed.jsonl` holds *"two lanes: `vox_codegen` and `vox_docs_qa`"* (whereas `mens/config/mix.yaml` mixes 6 `v7_*` sources across 4 domains) and refers to *"Phase 338 plan 06 replaces..."* in future tense.
- **Fix:** Reconcile `installation.md:46-55` with the live `voxlang.org/voxup` endpoint status (or update `launch.rs:216` if offline/unshipped), align `crates/vox-gui/README.md` and `docs-astro/README.md` to 33 `SURFACE_REGISTRY` views / 60-row matrix / `VoxDb` v`99`, and update `mens-models.md:55-64` to reflect the 6-lane `dogfood_v7` mix in `mens/config/mix.yaml`.

### WR-08: Byte-Scanned `has_balanced_braces` Misses Vox Block Comments/Template Strings & `extract_diagnostic_kind` Over-Strips `"line*"` Tokens
- **File:** `crates/vox-corpus/src/corpus/v7/ingest.rs:525-556` and `crates/vox-corpus/src/corpus/v7/structural_dedup.rs:357`
- **Issue:**
  1. `has_balanced_braces` (`ingest.rs:525-556`) manually scans bytes handling only `"` strings and `//` line comments, ignoring `/* ... */` block comments, raw strings, single-quoted literals, and template string interpolations — even though `vox_compiler::lexer::lex` is already imported in `ingest.rs:13`.
  2. `extract_diagnostic_kind` (`structural_dedup.rs:357`) skips any token with `tok.starts_with("line")`, dropping meaningful diagnostic words such as `"linear"` or `"lines"` when computing error-correction cluster keys.
- **Fix:** Implement `has_balanced_braces` over `vox_compiler::lexer::lex(code)` delimiter tokens (`LBrace`/`RBrace`, `LParen`/`RParen`, `LBracket`/`RBracket`), and tighten `structural_dedup.rs:357` to `tok == "line" || tok.strip_prefix("line").is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ':'))`.

---

## Info

### IN-01: Near-Identical ~1,000-Line `run_training_loop` Duplicated Across Metal and CUDA Candle Plugins
- **File:** `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs:1-1033` and `crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs:1-1056`
- **Issue:** Both backend training loops exceed 1,000 lines (`arch/god_object` threshold is 500 non-blank lines) and duplicate ~98% of the `WindowBfdPacker` streaming loop, `effective_opt_steps_planned`, `compute_pair_reward`, and checkpoint serialization logic verbatim.
- **Fix:** Extract the device-agnostic W-BFD batching, reward scoring, and checkpoint state machine into `vox-plugin-mens-candle-core::candle_qlora_train::training_loop`, parameterizing only backend VRAM telemetry and device barrier hooks (`synchronize` / `clear_KV`).

### IN-02: `HubAction::Dataset` Stamps `license: Some("apache-2.0")` on All Bundled Sources Regardless of MIT Provenance
- **File:** `crates/vox-ml-cli/src/commands/mens/hub.rs:446-455`
- **Issue:** Every `--source` passed to `vox mens hub dataset` receives `license: Some("apache-2.0".to_string())` in `DatasetSource`, even when bundling MIT-licensed teacher distillation files (`mit_teacher_gapfill_v96.jsonl`).
- **Fix:** Infer per-source license from row metadata (`teacher_license`) or accept `path[:license]` / companion provenance metadata when constructing `DatasetSource`.

### IN-03: Slightly Rounded Fallback `v6_prompt_response_chars` Constant When `target/dogfood_v6/train.jsonl` Is Absent
- **File:** `crates/vox-ml-cli/src/commands/corpus/build_v7_output.rs:222-225`
- **Issue:** `measure_v6_baseline` falls back to `(3933, 13_386_757, 3_830_000)` when `target/dogfood_v6/train.jsonl` is absent on clean checkouts, whereas the measured value recorded in `contracts/reports/mens-corpus-v7-provenance.json:123` is `3_852_902` chars.
- **Fix:** Update the fallback constant in `measure_v6_baseline` from `3_830_000` to `3_852_902` so clean-checkout `build-v7` runs emit bit-identical `vs_dogfood_v6.prompt_response_char_reduction_pct` (`37.23%`).
