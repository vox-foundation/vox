---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 02
subsystem: docs-screenshots
tags: [screenshots, manifest, shots, ssot, playwright, sharp, gui-tour-parity, readme]
requires: [646-01]
provides:
  - tour-manifest.v1.json `shots[]` (18 shots) and `animated_tours[]` as the only screenshot list
  - registry_view_keys() in crates/vox-cli-ci/src/gui_tour_parity.rs (reused by 646-04)
  - SHOT_CHOREOGRAPHY table + VOX_TOUR_ONLY filter in the capture spec
  - `vox run scripts/docs/refresh-axis-tour.vox -- --only <ids>`
  - fresh 2x hd/*.webp set (76 files) and a re-cut README hero (880/1760)
affects: [646-03, 646-04, 646-05, 646-06, 646-07]
tech-stack:
  added: []
  patterns: [manifest-driven capture, header-measured gate, masters outside Playwright outputDir]
key-files:
  modified:
    - docs-astro/src/data/tour-manifest.v1.json
    - docs-astro/scripts/encode-axis-tour.mjs
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts
    - scripts/docs/refresh-axis-tour.vox
    - docs/src/how-to/how-to-axis-workbench.md
    - docs-astro/tests/suite-portal-showcase.spec.ts
    - docs-astro/tests/unit/encode-axis-tour.test.mjs
    - README.md
    - .gitignore
decisions:
  - "Masters moved to crates/vox-gui/ui/tour-captures/ (gitignored): Playwright wipes test-results/ every run, which made --only erase all other masters."
  - "Hero crop re-picked to the whole main harness column, 1208x560 CSS px (2.16:1), outputs 880/1760, README width 880."
  - "The Pass-1 seeded frame is excluded from cv-report.json and the zero-axe assertions (it is defective on purpose), as before."
metrics:
  duration: "about 4 h wall, mostly waiting on the shared cargo build broker"
  completed: 2026-12-18
status: complete
actuals:
  tokens: 60000
  tasks: 3
  commits: 4
plan_head_before: 090d4a855
plan_head_after: d52f55fbd55016905deeb9b84f4aac01d948ff26
---

# Phase 646 Plan 02: One SSOT list of shots, `--only` refresh, full true-2x recapture Summary

Every Axis screenshot now exists once, in `tour-manifest.v1.json` `shots[]`; the capture spec, the encoder and the Rust gate derive from it, one surface refreshes with `--only`, and the full HD set was recaptured and header-verified at 2x.

## Commits

- 74d7f8ef4 refactor(646): read every screenshot from manifest shots[] only (Task 1)
- 7768344f0 feat(646): drive the capture spec from manifest shots[] with --only (Task 2)
- 3a72bf7fb fix(646): keep capture masters outside Playwright's wiped output dir (Task 2 fix)
- d52f55fbd docs(646): recapture every Axis shot at true 2x and re-cut the README hero (Task 3, binaries + manifest + hero, separate from code)

## What changed

- Deleted lists: spec `PRIMARY_TOUR_SLIDES`/`EXTRA_TOUR_SLIDES`, encoder `TOUR_SLIDES`/`EXTRA_SLIDES`/`CV_SLIDES`/`HERO_ANIMATED_STOPS`/`TUTORIAL_WEBP_REFRESH_MAP` and its loop, Rust `TUTORIAL_WEBP_REL_PATHS`/`expected_hd_asset_rel_paths`/`parse_string_list`, manifest `tour_slides`/`extra_slides`. Gate non-test lines went from 937 to 925.
- Gate: derives the HD set from `shots[]`; rejects a view not in `surfaceRegistry.generated.ts`, two shots with the same (view, state, theme, crop) naming both ids, legacy `tour_slides`/`extra_slides`, carousel `image.base` that is not a shot id, animated-tour stops that are not shots, non-byte-identical `paths`, and tours over `max_bytes`. `shots[]` is required. `pub fn registry_view_keys(root)` has its own test.
- Encoder: HD loop is `for shot of manifest.shots`; `encodeAnimatedTour` builds from `animated_tours[]` (new test); `--only` also rebuilds any tour whose stops it touched and copies the CV loupe JSON only when both Pass frames are in the run; `surface_registry_total` counts `viewKey: '<key>'` in the generated TS (was a dead regex).
- Spec: one `SHOT_CHOREOGRAPHY` entry per shot (verbatim blocks, each self-contained), one test; unknown `VOX_TOUR_ONLY` ids, missing choreography and orphan choreography all fail the run; filtered runs merge into `cv-report.json`; timeout scales with shot count; Pass-2 copy calls gone (the Pass-2 frame is the `harness-health` capture). `refresh-axis-tour.vox` takes `--only` (env `VOX_TOUR_ONLY` + encoder `--only`); `VOX_TOUR_DSF` gone.
- Dedup: `cv-flywheel-after-*` (4 files) removed; `cv-before-after.v1.json`, how-to line ~236 and the portal loupe Playwright test point at `harness-health-*`.

## Hero (extra task from the orchestrator)

The 646-01 crop (232,52,752x250) cut the Tier 2 card mid-word and a panel corner. New crop `x 226, y 46, 1208x560` CSS px = the whole main column of the harness workbench: metrics strip, three tier cards, pipeline stage gates, the Aquae Caput cascade with its sluice-gate controls, with a margin on all four sides and every panel border visible. Outputs 880/1760 (the 1x width is 880 so UI text is about 73% of native size; 752 would have been 62%). README references `hero-light-1760.webp` at `width="880"` (GitHub column max is about 888). Aspect is 2.16:1, slightly under the requested 2.5-3:1: the only 2.5-3:1 crops either cut through the cascade picture panel (a panel cut) or drop the cascade, so I kept complete panels. Rendered check at 1440x900 DPR 2: `/private/tmp/claude-501/s/740569608775/scratchpad/p646-02-readme-top.png` shows no cut word or panel. If you prefer a taller-than-wide look, the alternative is a `y` window that ends inside the picture; change `shots[0].crop` and run `node docs-astro/scripts/encode-axis-tour.mjs --only hero`.

## Verification evidence

- `cargo nextest run -p vox-cli-ci gui_tour_parity image_dims`: 22 run, 22 passed.
- Mutation proofs: disabling the unknown-view check and the duplicate-shot check made exactly `shot_view_missing_from_the_registry_fails` and `two_shots_capturing_the_same_view_state_theme_crop_fail_naming_both` fail (2 of 17), restored and 22/22 green; disabling the tour budget check in the encoder failed the new animated-tour test (1 of 6), restored.
- `node --test docs-astro/tests/unit/encode-axis-tour.test.mjs docs-astro/tests/unit/readme-hero.test.mjs`: 7 pass, 0 fail.
- Spec: `playwright test ... --list` shows exactly one test; the file typechecks clean with strict tsc (spec-only invocation); `vox check scripts/docs/refresh-axis-tour.vox`: passed.
- Full capture: 1 test passed (3.8 min), 38 masters + 2 JSON. Full `vox run --mode script scripts/docs/refresh-axis-tour.vox` capture+encode took about 4 min wall (plan estimated 15-25). `--only harness` end to end: capture 11 s, encode, restamp, `gui-tour-parity --check OK`; the 36-record CV report and the other masters survived.
- `gui-tour-parity --check OK`; header scan of `hd/`: 76 files, every width exactly equals its suffix (min ratio 1.0). `vox ci readme-assets: ok`.
- Binary churn: the fresh capture reproduced 64 of the 72 old hd files byte-for-byte (harness and mens re-encoded differently) (already true 2x, consistent with 646-01). Last commit touches 29 files: 8 added (4 hero, 4 theme-travertine/high-contrast), 8 deleted (4 cv-flywheel-after, 4 old hero 752/1504), 13 modified (harness 4, mens 4, two tours, manifest, cv json, README). 26 binary files (18 added or deleted, 8 re-encoded hd, plus 2 tours counted among the 13 modified).

## Deviations from Plan

1. **[Rule 1 - Bug] Playwright wipes `test-results/`**: an `--only` capture deleted every other master, so the encoder could not rebuild the tour (and a stale-merge of cv-report silently lost records). Masters moved to `crates/vox-gui/ui/tour-captures/` and gitignored (`3a72bf7fb`).
2. **[Rule 1 - Bug] Pass-1 frame vs. the zero-axe assertions**: folding all shots into one loop made the seeded defective frame trip the axe assertion and the encoder's no-defect refusal; it is excluded from the report and that loop, as it always was.
3. **[Scope] Website test + docs**: `docs-astro/tests/suite-portal-showcase.spec.ts` (loupe src regex) and two docs lines that named `VOX_TOUR_DSF`/`cv-flywheel-after` were updated, not in the plan's file list but required by dropping the duplicate. The Playwright website spec itself was not run (no website build).
4. **[Environment] `vox run` needs `--mode script`** (the .vox declares no service; default lane tried to bundle a frontend and failed) and `VOX_SKIP_FRESHNESS_CHECK=1` because the vox binary lags HEAD by non-gate commits. Both are environment notes, no code change.
5. **Hero outputs 880/1760, not 752/1504** and README width 880 (see above); `readme-hero.test.mjs` reads the manifest so needed no change.
6. A first version of the binary commit swept my staged deletions into the fix commit; I reset the two local commits and recommitted them separately (nothing was pushed).
7. STATE.md / ROADMAP.md / REQUIREMENTS.md were not updated (no `gsd` tooling in this worktree shell, same as 646-01); the orchestrator should advance them. SHOT-01 and SHOT-03 (SSOT half) are met by this plan.

## Known Stubs

None. Legacy `docs/src/assets/axis/*.webp` tutorial files are no longer produced or tracked by the gate (plan scope); 646-03 deletes or repoints them.

## Needs a human

Nothing blocks. Optional taste call: the hero aspect is 2.16:1 (see Hero section); no other action required. PR size: this branch touches well under 100 files so far (29 in the binary commit); the public `vox-foundation/vox-axis` repo was not touched.

## Self-Check: PASSED

Commits 74d7f8ef4, 7768344f0, 3a72bf7fb, d52f55fbd exist on `docs/646-screenshot-ssot-plans`; `git log 090d4a855..HEAD` count was 4 and matches `commits: 4`. All four hero files, the new theme files, and this SUMMARY exist; no `cv-flywheel-after*` remains.
