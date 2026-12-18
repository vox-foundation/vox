# Phase 646 Summary: High-res screenshot SSOT and autonomous freshness

Branch `docs/646-screenshot-ssot-plans` (worktree `/Users/brbrainerd/dev/vox-wt-646`), plans 646-01 to 646-07, nothing pushed. Per-plan detail: `646-0N-SUMMARY.md`.

## Delivered against the requirements

| Req | What shipped | Status |
|---|---|---|
| SHOT-01 true-resolution assets, encoder never upscales | Capture at 1440x900 DPR 2 (2880x1800 masters) from `capture` in the manifest; `encodeWebpTarget` refuses to upscale; the Rust gate measures dimensions from file headers (`image_dims.rs`) and fails any `hd/*-N.webp` narrower than N (646-01, 02). Full set of `hd/` files re-encoded. | Verified: Rust tests 17/17 then 38/38, JS unit tests, mutation proofs, real-repo gate OK |
| SHOT-02 sharp live Axis hero at >= 2x | README top image is the manifest `hero` shot (1504 px at 752). The voxlang.org hero is now live HTML (owner decision, PR #827), so no website hero image was built. | README half verified (static, unit test); website half moot by owner decision |
| SHOT-03 one manifest, CI gate for unlisted, orphan, duplicate, under-resolution | `tour-manifest.v1.json` v2: authored `capture`, `shots[]` (38, all 33 registry views), `animated_tours[]`, `non_shots[]`; generated `assets{}` with consumers. `vox ci gui-tour-parity` fails on dimension drift, below-declared resolution, unlisted/orphan files and themes, duplicates, missing alt, relative paths, mirror drift/unused, surface coverage, consumer drift (646-02..05). | Verified locally (gate OK, mutation-proved tests) |
| SHOT-04 tutorials/how-tos on current captures with alt text; stale images removed | Six docs pages moved to `hd/` captures with rewritten alt (646-03); 62 stale README PNGs (46 MB) replaced by 37 hash-locked WebP mirrors (646-05); 23 unreferenced images (13.6 MB) deleted under `docs/src/assets` with zero-reference proof (646-07). | Verified; `logo.png`, `node_*.png`, `vox_hero_banner.webp` kept with reasons |
| SHOT-05 autonomous refresh and runtime 2x assertion | `Axis Tour Refresh` workflow opens a draft PR on GUI drift; freshness is advisory on PRs, everything else blocking (646-06). `@shot-resolution` test decodes real pixels on 7 routes x 2 themes (lowest ratio 3.22) and runs in docs-quality CI (646-07). | Test verified locally (14/14, mutation-proved); workflow and CI step NOT run on a hosted runner |

## Verified vs not

Verified here: targeted Rust tests (`gui_tour_parity`, `screenshot_consumers`, `image_dims`), JS unit tests, a real Playwright capture of the hero, `vox ci gui-tour-parity --check`, `readme-assets`, `evidence-asset-ban`, fast `vox ci pre-push` (exit 0, with a stale-binary skip flag), a full docs site build (968 pages, no missing images), and the resolution test on the built site.

Not verified: any hosted CI run; the `Axis Tour Refresh` bot has never run live (first run needs `workflow_dispatch`, and its ubuntu font rendering may differ from the committed shots); the `Screenshot resolution checks` step has not run on GitHub; the Phase-533 WAN LCP budget is borderline (348 of 350 ms) and flaked once under host load; B/C hero crop alternatives were never rendered.

## Owner follow-ups

1. Sync the public `vox-foundation/vox-axis` repo by hand with the commands in `646-05-SUMMARY.md` (62 PNG deletions, 37 WebP additions, README). Not done by design.
2. Fix the GUI `flow` (Concilium) layout bug, recapture with `refresh-axis-tour.vox -- --only flow`, add `readme_mirror_themes: ["light"]`, restore the README image and delete the `pending_consumer` reason (`646-05-SUMMARY.md`).
3. Run the `Axis Tour Refresh` workflow once by dispatch after merge and eyeball its draft PR for font differences. Set `SSOT_AUTOREGEN_TOKEN` if you want its PR checks to start by themselves.
4. After PR #827 (frontpage story) merges, `docs/src/assets/vox_hero_banner.webp` has no page reference: follow the steps in `646-07-SUMMARY.md` ("vox_hero_banner.webp after PR #827 merges"), and `docs/src/contributors/frontpage-editorial-style-2026.md` line ~66 needs rewording.
5. Look at the README hero crop (`646-01-SUMMARY.md`, "Needs a human"); it cuts a card mid-word at the right edge. Change `shots[0].crop` and re-encode `--only hero` if you want another region.
6. Out of scope, still low-res: `vox_architecture_prism.png`, `durable_essentialist_loop.webp`, and the two raster diagrams in `non_shots[]` (about 1.76x). `docs/src/assets/logo.png` looks unreferenced but was kept (generic basename).
7. Orchestrator: STATE.md, ROADMAP.md and REQUIREMENTS.md were never updated by any 646 executor; mark SHOT-01..05 and the phase.
