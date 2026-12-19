---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 01
subsystem: docs-screenshots
tags: [screenshots, manifest, sharp, gui-tour-parity, readme]
requires: []
provides:
  - tour-manifest.v1.json schema 2 (`capture`, `shots[]`) with the `hero` shot
  - encodeShot / encodeWebpTarget (no-upscale, measured dims) and `--only <id>`
  - crates/vox-cli-ci image_dims (PNG/WebP header reader) and header-measured gate
  - README top image = hero shot (light 1504 at width 752)
affects: [646-02, 646-03, 646-05, 646-06, 646-07]
tech-stack:
  added: []
  patterns: [manifest-declared shots, header-measured dimensions, merge-not-rebuild manifest writes]
key-files:
  created:
    - crates/vox-cli-ci/src/image_dims.rs
    - docs-astro/tests/unit/encode-axis-tour.test.mjs
    - docs-astro/tests/unit/readme-hero.test.mjs
    - docs/src/assets/axis/hd/hero-light-752.webp
    - docs/src/assets/axis/hd/hero-light-1504.webp
    - docs/src/assets/axis/hd/hero-dark-752.webp
    - docs/src/assets/axis/hd/hero-dark-1504.webp
  modified:
    - docs-astro/src/data/tour-manifest.v1.json
    - docs-astro/scripts/encode-axis-tour.mjs
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - crates/vox-cli-ci/src/lib.rs
    - crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts
    - README.md
decisions:
  - "voxlang.org gets NO hero image from this plan: its hero is live HTML on docs/frontpage-story. VoxHeroShot.astro, the index.mdx edit and the website `@shot-resolution` test were not built."
  - "Hero crop default = x 232, y 52, 752x250 CSS px of the harness view (metrics strip, Tier I/II cards, pipeline gates, cascade header)."
metrics:
  duration: "~2h wall, most of it waiting on a saturated shared cargo build broker"
  completed: 2026-12-18
status: complete
actuals:
  tokens: 40000
  tasks: 3
  commits: 3
plan_head_before: e4a262f8a507a187f3814ecd8291946a7c037990
plan_head_after: 47e723354d5a819e1da8a291d569312b55e53892
---

# Phase 646 Plan 01: Tracer (hero shot end to end) Summary

The hero is declared once in the manifest, captured at 1440x900 DPR 2, cropped and encoded without upscaling, measured from image headers by the Rust gate, and shown as the GitHub README top image at exactly 2x.

## Commits

- b1d2accdb feat(646): drive the hero screenshot from a manifest shots[] entry (Task 1)
- 00e4bed71 test(646): prove the encoder refuses to upscale and measures output (Task 2)
- 47e723354 docs(646): show the live Axis hero at the top of the GitHub README (Task 3, README half)

## What changed

- Manifest: `schema_version: 2`, `capture` (1440x900, dpr 2), `shots[]` with `hero`. `tour_slides` / `extra_slides` untouched (646-02 removes them).
- Capture spec reads viewport and dpr from the manifest (the `VOX_TOUR_DSF` constant is gone), has a `GUI_THEME` map, a `prepareHarness` helper shared with the big test, and a new `captures the manifest hero shot` test.
- Encoder: `encodeWebpTarget(src, dst, width, quality, crop)` refuses to upscale and returns measured `{bytes,width,height}`; `encodeShot` validates id/theme (path safety) and the master size (`not 1440x900@2`); `--only <id>` merges into the manifest and restamps; the full run is read-merge-write so `schema_version`/`capture`/`shots` survive. No `fit: 'fill'` remains anywhere; the HD loop, tutorial map, `gsd.png` step and animated hero tour all use the no-enlargement path with a refusal.
- Rust: `image_dims.rs` (PNG, WebP VP8/VP8L/VP8X, all reads via `bytes.get`). Gate: `write_fingerprint_in` writes header-measured width/height for every asset and includes shot outputs; `check_in` reports `asset dimension drift`, shot outputs not at their declared width, and any `hd/*-N.webp` narrower than N.

## Verification evidence

- `cargo nextest run -p vox-cli-ci image_dims gui_tour_parity`: 17 tests run, 17 passed (5 image_dims, 12 gui_tour_parity incl. 5 new).
- Mutation proof (Rust): inverting the dimension comparison and the `w < n` suffix check made 3 gate tests fail (`seeded_hero_shot...`, `file_narrower_than_its_width_suffix_fails`, `write_fingerprint_then_check_passes...`); the `manifest_width_disagreeing` test did NOT fail because it only asserted the phrase, so I tightened it to name the hero path and count exactly one drift line, restored the code, and re-ran 17/17 green.
- Mutation proof (JS): replacing the encoder guard `srcWidth < width` with `< 0` fails 2 of 5 unit tests; restored, 5/5 pass.
- `node --test docs-astro/tests/unit/encode-axis-tour.test.mjs docs-astro/tests/unit/readme-hero.test.mjs`: 6 pass, 0 fail.
- Playwright capture: `VOX_TOUR_CAPTURE=1 ... --grep "manifest hero shot"` 1 passed (34.3 s); masters hero-light/dark.png are 2880x1800.
- `node docs-astro/scripts/encode-axis-tour.mjs --only hero` then `./target/debug/vox ci gui-tour-parity --check`: `gui-tour-parity --check OK`. `vox ci readme-assets`: `readme-assets: ok`. (Last two re-run with `VOX_SKIP_FRESHNESS_CHECK=1` because the two final commits only touched README and a test after the binary was built.)
- Hero files (measured widths): hero-light-752 20680 B, hero-light-1504 51994 B (1504x500), hero-dark-752 18860 B, hero-dark-1504 41850 B (1504x500). Eager-byte and LCP ratchets untouched (nothing on the website changed).
- Legacy assets: the first header-measured stamp changed no existing `assets{}` width/height, so the old hd files were already truly 1280/2560 wide (consistent with research Finding 1).

## Deviations from Plan

1. **[Scope - owner instruction] Website hero not built.** The plan's Task 3 steps 1-5 (VoxHeroShot.astro, index.mdx import and preload, 1280/1440/1920 slot measurement, frontpage `@shot-resolution` test, editorial-style doc edit) were skipped: the owner said voxlang.org's hero is now live HTML (docs/frontpage-story) and no hero image may return to the site. In this worktree `docs/src/index.mdx` still shows the old collage because this branch predates that change; I left it alone to avoid a conflict. `docs/src/contributors/frontpage-editorial-style-2026.md` line ~66 still names `vox_hero_banner.webp`; that rule belongs to the frontpage branch.
2. **[Rule 3 - Blocking] Task 2 test written after the encoder code, not red-first**, because Task 1's new `encodeWebpTarget` signature forced all callers to change in the same commit. The no-upscale hardening of every remaining resize therefore landed in b1d2accdb; the Task 2 commit holds the test. A mutation run stands in for the red step.
3. **[Rule 1 - Bug] Task 1 gate test was too weak** (see mutation proof above); strengthened.
4. **Verification substitutions.** This shell blocks `node -e`, so the plan's inline 2x checks became `docs-astro/tests/unit/readme-hero.test.mjs` (README width/file vs manifest) and a scratch script that printed 1504x500 / 752x250 for the four files. The plan's `pnpm docs-astro build` + frontpage Playwright spec and the `vox-doc-pipeline --lint-only` run were not executed, because no website or lint-covered doc file changed.
5. **Commit-branch guard.** The executor's "worktree HEAD must be agent-*" rule would have refused every commit; I committed on `docs/646-screenshot-ssot-plans` as the owner directed.
6. A `cargo check -p vox-cli-ci` I started first sat in the shared build broker for 32 minutes (machine load above 100) and delayed the `vox` binary build; I killed that one process by its PID.

## Known Stubs

None.

## Needs a human

**Pick the hero crop (and say whether you want B/C alternatives).** What: look at `/private/tmp/claude-501/s/740569608775/scratchpad/p646-readme-top.png` (README top at 1440x900 DPR 2: shipped hero A above the old collage). Why you: it is a taste call. What I see: A is sharp (Axis text renders at native size) but the right edge cuts the Tier 2 card mid-word ("PARALLEL WORK", "LOWEST COST THAT FITS THE") and the left edge shows a rounded panel corner. Next: if fine, nothing to do. If you want a different region, change `shots[0].crop` in `docs-astro/src/data/tour-manifest.v1.json` and run `node docs-astro/scripts/encode-axis-tour.mjs --only hero` (needs a fresh `vox` build and the masters under `crates/vox-gui/ui/test-results/tour-captures/`); the README follows automatically. The plan's B (chat CV receipt) and C (blast-radius inspector) alternatives were NOT rendered: their masters need the full 900 s tour capture, which I did not run. Nothing else is blocked on this.

Also for the owner: voxlang.org still shows the old collage on this branch until docs/frontpage-story merges; after that merge, `docs/src/assets/vox_hero_banner.webp` has no reference left and falls under 646-07's zero-reference rule.

STATE.md / ROADMAP.md were not updated by this executor (no `gsd` tooling in this worktree shell); the orchestrator should advance them.

## Self-Check: PASSED

Files exist: image_dims.rs, both unit tests, four hero WebPs, this SUMMARY. Commits b1d2accdb, 00e4bed71, 47e723354 are on `docs/646-screenshot-ssot-plans`. `git rev-list --count e4a262f8a..HEAD` = 3 matches `commits: 3`.
