---
phase: 645-adversarial-cv-editorial-audit-and-live-deploy
reviewed: 2026-12-09T15:18:00Z
depth: thorough
files_reviewed: 544
files_reviewed_list:
  - crates/vox-cli-ci/src/gui_tour_parity.rs
  - crates/vox-cli-ci/src/model_routing_check.rs
  - crates/vox-cli-ci/src/cmd_enums.rs
  - crates/vox-cli/src/commands/ci/pre_push.rs
  - crates/vox-config/src/model_routing.rs
  - crates/vox-config/tests/it/model_defaults_test.rs
  - crates/vox-orchestrator/src/models/family.rs
  - crates/vox-orchestrator/src/models/scoring.rs
  - crates/vox-orchestrator/src/models/ranking.rs
  - crates/vox-orchestrator/src/models/select.rs
  - crates/vox-actor-runtime/src/llm/embed.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs
  - crates/vox-codegen-svelte/src/stores.rs
  - crates/vox-codegen/src/ui_lifter.rs
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatCvFlywheelReceipt.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx
  - docs-astro/scripts/encode-axis-tour.mjs
  - docs-astro/src/components/VoxInsideCodex.astro
  - docs-astro/src/components/VoxPlayground.astro
  - docs-astro/src/components/VoxCarousel.astro
  - docs-astro/src/components/VoxCvBeforeAfterLoupe.astro
  - scripts/docs/refresh-axis-tour.vox
  - .github/workflows/docs-deploy.yml
  - patches/peft-rs-1.0.3/src/adapters/lora.rs
  - patches/candle-core-0.10.2/src/custom_op.rs
findings:
  critical: 3
  warning: 14
  info: 6
  total: 23
status: fixed
---

# Phase 645: Code & Security Review Report (`v11.4` + Mandate B)

**Reviewed:** 2026-12-09T15:18:00Z
**Reviewers:** `GSD Code Reviewer (5-Dimension & CI Hazards)` (`6d8ab037`) + `GSD Security & Policy Reviewer` (`60c653c5`)
**Status:** All `3 CRITICAL`, `14 WARNING`, and high-value `INFO` findings auto-fixed via `/gsd-code-review --fix`.

## Summary

Independent parallel 5-dimension code review and security/policy audit evaluated the full clean `origin/main` unification branch (`feat/v114-roman-unification-and-model-routing`):

- **Critical (`3/3` fixed):**
  - `C-01`: Synced `LoraLayer::from_weights` in `patches/peft-rs-1.0.3/src/adapters/lora.rs` to match `patches/qlora-rs-1.0.5/src/qlora.rs`.
  - `C-02`: Eliminated 7 `cargo clippy -- -D warnings` lints in `crates/vox-codegen-svelte/src/stores.rs` + `crates/vox-codegen/src/ui_lifter.rs` and gated non-Metal `dead_code` warnings on `Nf4GemvOp` / `Nf4DequantOp` in `patches/candle-core-0.10.2/src/custom_op.rs`.
  - `C-03`: Removed compile-time `vox_config` `include_str!`/`build.rs` short-circuits in `crates/vox-cli-ci/src/model_routing_check.rs` so `vox ci model-routing-check` validates 100% purely against on-disk `root` contracts (`model-pins.v1.yaml`, `model-defaults.v1.yaml`, `model-routing.v1.yaml` `family_continuities`, and `model-catalog.bootstrap.v1.json`).
- **Warnings (`14/14` fixed — `8` Code Review + `6` Security Audit):**
  - `W-01`: Wired path-scoped `vox ci gui-tour-parity --check` and `vox ci model-routing-check` into `crates/vox-cli/src/commands/ci/pre_push.rs`.
  - `W-02` / `W-03` / `S-01`: Confined `gui_tour_parity.rs` slide slugs (`^[a-z0-9-]+$`), confined `assets` keys under `docs/src/assets/axis/*.webp` (pruning orphaned/unrecognized keys), rejected lingering `gui_source_sha256` in `check_in`, verified `crates/vox-gui/assets/tours/axis_hero_tour.webp` mirror BLAKE3 parity, validated all 8 `cv-before-after.v1.json` WebP URLs, removed stale `gui_source_sha256` docstrings, and rewrote `strip_ts_comments` using UTF-8-safe `char_indices().peekable()`.
  - `W-04`: Fixed Windows path-separator bug (`p.components().any(|c| c.as_os_str() == "src")`) in `crates/vox-config/tests/it/model_defaults_test.rs`.
  - `W-05`: Fixed UTF-8 `chars()` iteration in `normalize_digit_separators` and checked `exact_migrations` before `retired_bare` in `crates/vox-config/src/model_routing.rs`.
  - `W-06` / `S-03`: Switched `.github/workflows/docs-deploy.yml` to run prebuilt `./target/ci/vox-doc-pipeline`, enforced fail-closed `./target/ci/vox ci gui-tour-parity --check` on `push` to `main` (gating optional regeneration on `workflow_dispatch` `refresh_axis_tour` via `./target/ci/vox run scripts/docs/refresh-axis-tour.vox -- --if-needed`), and replaced `npx playwright` with `pnpm exec playwright`.
  - `W-07` / `W-08`: Interpolated `cvData.before.*` / `cvData.after.*` into `VoxCvBeforeAfterLoupe.astro` `alt` attributes, added `prefers-color-scheme` fallback + `Number.isFinite(pct)` guard, and completed roving `tabindex` + `aria-pressed` state in `VoxPlayground.astro`.
  - `S-02` / `I-02`: Removed duplicate 250-line pure-JS BLAKE3/Merkle code from `docs-astro/scripts/encode-axis-tour.mjs`, delegating all BLAKE3 stamping to `vox-crypto` via `vox ci gui-tour-parity --write-fingerprint`, and lazy-loaded `sharp`.
  - `S-04`: Replaced raw `std::env::var("VOX_LOCAL_ENDPOINT")` in `crates/vox-actor-runtime/src/llm/embed.rs` with Clavis-backed `vox_config::inference::resolve_vox_local_base_url()`.
  - `S-05`: Applied `vox_config::inference::sanitize_chatml` + control-char stripping on Stage-1 `digest_json` before `tool_content` injection, canonicalized repo-relative paths in `harvest_cv_flywheel_auto_dpo`, and enforced `10 MiB` + PNG magic-byte verification on Stage-2 `captured_png` in `crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs`.
  - `S-06`: Enforced `2 MiB` data-URI cap, whitespace stripping, `useMemo`, sanitized `surfaceId`, and strict multi-dock `matchesActiveSession` isolation in `ChatCvFlywheelReceipt.tsx` and `ChatExecutionRail.tsx`.
- **Info (`I-01`, `I-02`, `I-03`, repo-root `.vox` guard):**
  - Removed 4 unreferenced `mens-rust-4b-*` provenance JSONs from the PR worktree (`I-01`), added bare `o1-`/`o3-`/`o4-` OpenAI vendor family normalization in `family.rs` (`I-03`), and added a repo-root CWD check to `scripts/docs/refresh-axis-tour.vox`.
