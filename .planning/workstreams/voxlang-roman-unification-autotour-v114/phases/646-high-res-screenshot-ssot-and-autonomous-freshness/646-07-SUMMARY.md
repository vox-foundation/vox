---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 07
subsystem: docs-screenshots
tags: [screenshots, playwright, docs-quality, ssot, orphan-cleanup]
requires: [646-03, 646-05, 646-06]
provides:
  - "@shot-resolution Playwright test: manifest-driven, decoded-pixel >= 2x check on 7 routes x 2 themes"
  - "docs-quality.yml step `Screenshot resolution checks` (hosted CI)"
  - "Screenshot SSOT (manifest v2) section in the pipeline doc + where-things-live row"
  - "23 unreferenced images under docs/src/assets deleted with zero-reference proof"
affects: []
key-files:
  modified:
    - docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts
    - docs-astro/src/components/VoxCarousel.astro
    - .github/workflows/docs-quality.yml
    - docs/src/architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md
    - docs/src/architecture/where-things-live.md
    - docs/src/tutorials/tut-getting-started.md
  deleted:
    - "docs/src/assets/*.png|jpeg (19 files) and docs/src/assets/mobile-proof-2026/*.png (4 files), 13,600,869 B"
decisions:
  - "The plan said to extend a 646-01 hero test, but 646-01 never built it (owner made the voxlang.org hero live HTML). The @shot-resolution describe block is therefore created here from scratch."
  - "Test decodes currentSrc via createImageBitmap, never naturalWidth (646-RESEARCH Pitfall 1)."
  - "vox_hero_banner.webp is NOT deleted here: docs/src/index.mdx (not editable in this worktree) still shows it."
metrics:
  completed: 2026-12-18
status: complete
actuals:
  tokens: 14000
  tasks: 3
  commits: 4
plan_head_before: 6923e1a940611b50e61f907dcd285e59624c20c0
plan_head_after: 6f5f7b311a5e83e8a6bb35b6b9756d599e7a7eea
---

# Phase 646 Plan 07: Resolution test in CI, SSOT docs, orphan cleanup Summary

One manifest-driven Playwright test now proves every Axis screenshot on `/` and on each consumer page decodes to at least 3.2x its CSS width (needs 2x) in both themes, hosted CI runs it, the SSOT is documented where contributors look, and 23 unreferenced images (13.6 MB) are gone.

## Commits

- 63ad88c89 test(646): assert every SSOT screenshot renders at 2x on its pages (Task 1: spec + carousel `sizes`)
- cb725ee51 ci(646): run the screenshot resolution test and document the SSOT (Task 2)
- 5c3f841f0 docs(646): show the getting-started capture with an img tag (Rule 1 fix, see deviations)
- 6f5f7b311 chore(646): delete 23 unreferenced images under docs/src/assets (Task 3, on its own)

## Task 1: the test

Routes come from `assets{}.consumers` (docs/src pages mapped to `/slug/`, components, `carousels.ts` and `cv-before-after.v1.json` to `/`, README skipped), exemptions from `non_shots[].path` and `animated_tours[].paths`. Each route runs in light and dark at 1440x900, DPR 2: set `starlight-theme` and `data-theme`, click the carousel's own theme toggle for dark, scroll every `main img` into view, decode it, fetch `currentSrc` into `createImageBitmap` for the real width, require intrinsic / rendered >= 1.98, and require at least one checked screenshot per route (the failure message lists skipped images).

Routes checked and lowest ratio (real run, `14 passed`):

| Route | Screenshots checked (light / dark) | Lowest ratio |
|---|---|---|
| `/` | 3 / 3 | 3.35 |
| `/how-to/how-to-axis-workbench/` | 11 / 11 | 3.22 |
| `/how-to/how-to-scientia-publication/` | 2 / 2 | 3.31 |
| `/reference/gui-navigation/` | 1 / 1 | 3.22 |
| `/tutorials/tut-deep-research-and-scientia/` | 4 / 4 | 3.31 |
| `/tutorials/tut-getting-started/` | 1 / 1 | 3.22 |
| `/tutorials/tut-knowledgebase-and-openwiki/` | 7 / 7 | 3.31 |

Lowest overall: 3.22 (2560 file shown at 794 CSS px). On tutorial pages the dark run shows the same light captures (pages use fixed light `<img>`), so the dark pass only differs on `/` where the carousel toggle swaps the frame; I did not claim more than that.

Mutation proof: raising the threshold to 3.5 failed the tests with messages naming route, theme, file and ratio (for example `/reference/gui-navigation/ (light): ...doc-reader-light-2560.webp is 2560px wide shown at 794 CSS px (ratio 3.22 ...)`); restored from a saved copy, 14/14 pass again.

Carousel `sizes`: measured stage width 659 px at 1024, 763 at 1440, 1243 at 1920 (also 703 at 768, 735 at 1100, 603 at 1280). Replaced `(min-width: 1100px) 900px, 100vw` with `(min-width: 1800px) 1250px, (min-width: 1000px) 760px, calc(100vw - 64px)`. At DPR 2 the browser still picks the 2560 file (the `/` ratio of 3.35 confirms); DPR 1.5 laptops at 1440 now need ~1145 px and take the 1280 file.

Server note: Playwright's default `reuseExistingServer` attached to a dev server on port 4321 that belongs to another checkout (it served `/_image?href=/@fs/.../dev/vox/...`), which made the first run fail. I ran my own `pnpm preview --port 4399` from this worktree and passed `BASE_URL=http://localhost:4399`, and stopped it afterwards. Hosted CI has no such server.

## Task 2: CI and docs

- docs-quality.yml: `Screenshot resolution checks` (`id: shot_resolution`) after the reader-layout step, same `playwright_install` guard; the existing Check summary step turns its failure red automatically. Not run live (needs a hosted run).
- Pipeline doc: new `## Screenshot SSOT (manifest v2)` section (authored vs generated keys, add/refresh recipe, gate failures, advisory freshness, resolution test, bot and allowlist, follow-ups). Frontmatter untouched, no `last_updated`. where-things-live.md: one row with an anchor link to the section.
- `vox-doc-pipeline --lint-only --paths architecture/... architecture/where-things-live.md`: `lint complete - no hard errors` (the plan's `docs/src/...` prefix is wrong; `--paths` is relative to `docs/src`).
- `VOX_SKIP_FRESHNESS_CHECK=1 vox ci pre-push` (fast profile, binary 6 commits stale): first run FAILED `check-links` on `tut-getting-started.md` (see deviation 1); second run `all checks passed in 154437ms`, exit 0. `gui-tour-parity --check OK`, `readme-assets: ok`, `evidence-asset-ban: ok` before and after Task 3.

## Task 3: deletions with zero-reference proof

Rule: `git grep -I -l -F -- <basename>` over tracked files excluding `:!.planning` and `:!docs/src/archive`; delete only on no hit. Proof output is in `/private/tmp/claude-501/s/740569608775/scratchpad/zeroref7-a.txt`. Stem checks (`badge_pillar`, `hero_bg`, `old_internet_knot`, `legacy_internet_knot`, `vox_node_mesh`, `vox_new_internet`, `vox_logo_modern`, `vox_language_pipeline`, `vox_durable_state_diagram`, `vox_architecture_diagram`, `vox-foundation-avatar`) also returned nothing.

Deleted (ZERO hits each): `badge_pillar_1..5.png`, `hero_bg.png`, `legacy_internet_knot.png`, `old_internet_knot.png`, `old_internet_knot_abstract.png`, `vox-foundation-avatar.png`, `vox-suite-pillars.png` (the stem appears only as a dead CSS attribute selector `img[src*='vox-suite-pillars']` in `docs-astro/src/styles/reader-layout.css:965`, not a file reference; left alone), `vox_architecture_diagram.png`, `vox_durable_state_diagram.png`, `vox_hero_banner.png`, `vox_hero_banner.jpeg` (the `vox_hero_banner` stem hits only name the `.webp`), `vox_language_pipeline.png`, `vox_logo_modern.png`, `vox_new_internet.png`, `vox_node_mesh.png`, and `mobile-proof-2026/{cross-relaunch-durable-events-3,home-row-wrap-fixed,mood-persisted-events-stored-2,nav-wrap-and-padding-fixed}.png`. Total 23 files, 13,600,869 B, one commit; post-commit deletion check lists exactly these 23.

Kept, with the referencing file:
- `node_portal.png`, `node_vault.png`, `node_worker.png`, `node_workflow.png`: `apps/build-tools/render-durable-animation/render.js` bakes them into `template_durable.html` (path built from `docs/src/assets`).
- `logo.png`: the basename hits only unrelated `logo.png` strings in other crates' tests and docs (`crates/vox-cli/src/v0_validate.rs`, `crates/vox-search/src/crawler.rs`, `contracts/kb/redteam/cases.v1.jsonl`, and others); no path-qualified reference to `docs/src/assets/logo.png` exists. The basename rule cannot clear a name this generic, so it stays; the owner can delete it by hand.
- `vox_hero_banner.webp`: `docs/src/index.mdx` (lines 13, 49), plus prose in `docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md` and `docs/src/contributors/frontpage-editorial-style-2026.md`, and a `vox_hero_banner` check in the frontpage perf spec.
- `mobile-proof-2026/home-counter-3.png`, `home-screen.png`, `timeline-screen.png`: `docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md` and the generated docs-freshness reports.
- `one-file-three-layers.png` (tut-getting-started.md), `collaborative-task-list.png` (tut-first-app.md), `vox_architecture_prism.png` (`docs/src/explanation/expl-architecture.md` and the pipeline doc): in use; `vox_architecture_prism.png` is also the out-of-scope low-res follow-up.

Verification after deleting: `pnpm build` 968 pages built, 0 `ImageNotFound` / `Could not resolve`, internal links valid; `readme-assets: ok`, `gui-tour-parity --check OK`, `evidence-asset-ban: ok`; `@shot-resolution` 14/14 again on the rebuilt site.

## vox_hero_banner.webp after PR #827 merges

Today it is still the live homepage image through `docs/src/index.mdx`, which I did not edit. Once docs/frontpage-story (PR #827) is merged here, the `index.mdx` references vanish and the file falls under the zero-reference rule. To finish: run `git grep -I -l -F vox_hero_banner.webp -- . ':!.planning' ':!docs/src/archive'`; the remaining hits should be only the two architecture/contributor prose docs, the frontpage perf spec check and `readme-hero.test.mjs`; reword or drop those mentions, then `git rm docs/src/assets/vox_hero_banner.webp`, `pnpm --dir docs-astro build`, `vox ci readme-assets` and `vox ci gui-tour-parity --check`, and run `pnpm --dir docs-astro exec playwright test tests/frontpage-perf-and-cv-flywheel.spec.ts --grep @shot-resolution` (the `/` route must still check at least one screenshot from the carousel).

## Deviations from Plan

1. **[Rule 1/3 - Bug] `tut-getting-started.md` image broke pre-push.** 646-03 had written the capture as markdown `![](/assets/axis/hd/...)`; `vox ci check-links` resolves that root-relative path against the repo root and reports it missing, failing the plan's own `vox ci pre-push` verify. Converted to the `<img ... width="1280" height="800" loading="lazy">` form the other tutorials use (commit 5c3f841f0); the site path and result are unchanged (the test checks it at ratio 3.22).
2. **Hero test not "kept as is"**: there was none (see decisions). Website hero is out of scope by owner decision.
3. **Pre-push side effects reverted.** The stale binary rewrote `docs/src/api/vox-cli-ci.generated.md` and `docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md`; I restored both with `git checkout -- <file>` rather than commit regenerated output (CI `ssot-autoregen` owns it).
4. **Verification substitutions.** The binary was 6 commits stale, so pre-push, `gui-tour-parity` and `readme-assets` ran with `VOX_SKIP_FRESHNESS_CHECK=1`. The full frontpage spec's Phase-533 WAN LCP budget failed once (`LCP <= 350ms`) while the host load average was 30-37, and passed on the immediate rerun at 348 ms (2 ms margin); it is not part of docs-quality CI and is untouched by this plan's changes (the carousel is below the fold). Treat that budget as flaky on a loaded laptop.
5. STATE.md, ROADMAP.md and REQUIREMENTS.md not updated (no gsd tooling in this worktree shell, as in 646-01..06); the orchestrator should mark SHOT-01..05.

## Known Stubs

None added. (`flow` README row remains the deliberate 646-05 stub.)

## Threat Flags

None. T-646-17: each route must check at least one screenshot (proved by the skipped-image diagnostic on the first run, which caught the wrong-server case). T-646-20: deletions only on zero hits, one commit, site rebuilt.

## Self-Check: PASSED

Commits 63ad88c89, cb725ee51, 5c3f841f0, 6f5f7b311 are ancestors of HEAD; `git rev-list --count 6923e1a94..HEAD` = 4 before this SUMMARY, matching `commits: 4`. Spec, workflow, doc and carousel edits exist; the 23 deleted paths are absent and the kept ones present.
