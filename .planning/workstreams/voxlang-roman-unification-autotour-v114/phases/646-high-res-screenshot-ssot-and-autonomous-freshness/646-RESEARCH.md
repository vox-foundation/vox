---
phase: 646
name: high-res-screenshot-ssot-and-autonomous-freshness
researched: 2026-12-18
domain: docs screenshots (Playwright capture -> sharp encode -> BLAKE3 manifest -> Astro/README consumers -> hosted-CI refresh)
confidence: HIGH (measurements taken this session against the worktree, origin/main and live voxlang.org)
worktree: /Users/brbrainerd/dev/vox-wt-frontpage (branch docs/frontpage-story, PR #827)
requirements: [SHOT-01, SHOT-02, SHOT-03, SHOT-04, SHOT-05]
---

# Phase 646: High-Resolution Screenshot SSOT & Autonomous Freshness - Research

## Summary

**The headline "fact" in the phase brief is a measurement artifact, not a real defect.** Every `docs/src/assets/axis/hd/*-2560.webp` is 2560x1600 on disk at HEAD, on `origin/main` (`0b714da3a`) and on live `https://voxlang.org` (fetched and decoded this session). The Playwright masters under `crates/vox-gui/ui/test-results/tour-captures/*.png` are a real 2880x1800 (49/49 measured). A 1:1 crop of `hd/harness-light-2560.webp` shows crisp 2x text. The "1024x640" number comes from `HTMLImageElement.naturalWidth` on a `srcset` image. The browser divides by the chosen density, so at a 1024 px viewport with DPR 1 it picks the 1280w file and reports `naturalWidth=1024, naturalHeight=640`, while the image actually renders at 659 CSS px. Reproduced live (see Pitfall 1). This matters most for SHOT-05: a frontpage assertion written as `img.naturalWidth >= 2 * renderedWidth` gives wrong answers for every `srcset` image.

The real problems are elsewhere:
1. **The hero `vox_hero_banner.webp`** (1376x459) renders at 752 CSS px on a 1440 viewport, which is a 1.83x ratio. It is a collage whose body text is about 7 CSS px.
2. **Below-2x images on pages:** `axis_hero_tour.webp` (1.61x on the workbench how-to), `doc-reader-arcane.webp` in `tut-getting-started` (1.61x), two diagrams at 1.76x, `vox_architecture_prism.png` (1.29x) and `durable_essentialist_loop.webp` (1.60x, 4.7 MB, 677 frames).
3. **Duplicates and lists that disagree:** 19 "tutorial" webps are byte-identical to `hd/*-1280` files. `cv-flywheel-after-*` is byte-identical to `harness-health-*`. The README diagrams and tour are copied between `docs/src/assets/axis` and `crates/vox-gui/assets`. The list of shots is hard-coded in four places (spec, encoder, Rust gate, carousels.ts).
4. **Nothing checks resolution.** The encoder writes the *requested* width into the manifest. Its only guard is `>= 1440x900`, so a DPR-1 master would be upscaled to 2560 with `fit:'fill'` without any error.
5. **The refresh never lands in git.** The `docs-deploy.yml` dispatch step regenerates captures inside the build workspace, deploys them, and commits nothing.

**Primary recommendation:**
- Make `docs-astro/src/data/tour-manifest.v1.json` the one screenshot SSOT (schema v2). The authored `shots[]` drives the capture spec, the encoder and the gate. The generated `assets{}` holds *measured* dimensions and BLAKE3 hashes.
- Extend `vox ci gui-tour-parity` to: read real image headers; scan every image reference in `docs/src` plus the 3 READMEs; fail on unlisted, orphan, duplicate-hash and under-2x images.
- Replace the hero with a 2x live Axis crop rendered by an Astro component that switches between light and dark.
- Move refresh into a scheduled job that copies the existing `docs-drift-refresh.yml` "bot branch + draft PR" pattern.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|---|---|---|---|
| Capturing the GUI at 1440x900@2 | Playwright e2e (`crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`) | Tauri mock IPC (`installTauriMockRich`) | Only the live React app with a mocked backend produces real Axis pixels |
| Encoding, resizing, refusing to upscale | Node build script (`docs-astro/scripts/encode-axis-tour.mjs`, sharp 0.35.4) | — | sharp is already installed; AGENTS.md crypto rules keep hashing out of JS |
| Screenshot SSOT (what exists and where it is shown) | Data contract (`docs-astro/src/data/tour-manifest.v1.json`) | `SURFACE_REGISTRY` (which surfaces can be shot) | A manifest already exists; extend it rather than adding a parallel list |
| Hashing, resolution, consumer and duplicate gate | Rust CI (`crates/vox-cli-ci/src/gui_tour_parity.rs`, via `vox-crypto`) | `pre_push.rs` changed-path trigger | Already wired into `vox ci pre-push --ci` and hashes through vox-crypto |
| Light/dark serving and srcset | Astro components (`VoxCarousel.astro`, a new hero component) | CSS `:root[data-theme]` | `readme-assets` bans `srcset` in `index.mdx`/`README.md`, so srcset must live in components |
| Runtime "sharp at 2x" proof | docs-astro Playwright (`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts`) | — | Already measures natural and rendered sizes plus the eager byte budget |
| Autonomous refresh | GitHub Actions scheduled job (draft PR on a `bot/*` branch) | `refresh-axis-tour.vox` | Hosted CI is the gate; the bot pattern already exists in `docs-drift-refresh.yml` |

## Project Constraints (from CLAUDE.md / AGENTS.md)

- **VoxLang-first glue:** orchestration stays in `scripts/docs/refresh-axis-tour.vox`. Add no `.sh` or `.py`. Shell in workflow `run:` blocks follows the existing `docs-drift-refresh.yml` style.
- **Crypto:** BLAKE3 hashing only through `vox-crypto` (as `blake3_hex` already does in `gui_tour_parity.rs:96-98`). Never import `blake3` in JS. Content-duplicate detection must reuse the gate's BLAKE3, not a JS hash.
- **Generated files:** do not hand-edit `tour-manifest.v1.json` `assets{}` or `cv-before-after.v1.json`. They come from the encoder plus `gui-tour-parity --write-fingerprint`.
- **Ratchets only shrink:** the frontpage spec budget `eagerImageBytes <= 122_880` (120 KiB) and `lcpMs <= 350` (`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts:384-386`) must not be loosened without the user. The hero redesign has to fit inside them.
- **CI contract:** push/PR jobs are capped at 30 min, scheduled jobs at 180 min. Every push/PR workflow needs `concurrency: cancel-in-progress: true`. `workflow-permissions` is strict. Rust caches are `main`-only. A job with `contents: write` pins actions to SHAs (as `ssot-autoregen` does in `ci.yml:465`).
- **PR hygiene:** keep PRs at or under 100 files where possible (CodeRabbit limit). A recapture PR touches about 90-110 binaries, so isolate the binary refresh in its own bot PR.
- **Evidence assets:** `review-bundle/**` must never be committed (`contracts/ci/evidence-asset-allowlist.v1.yaml`). Published screenshots live under `docs/src/assets/**` and `crates/vox-gui/assets/**`, which are not banned globs.
- **GUI visual policy:** screenshots must come from deterministic Playwright with mock IPC, a frozen clock and reduced motion. No real user data.
- **Cross-repo:** `crates/vox-gui/README.md` is mirrored to `vox-foundation/vox-axis` with repo-relative `assets/screens|tours|diagrams/...` paths. Any rename must keep those paths resolving in the satellite repo (AGENTS.md §Multi-Repository Federation).
- **Lean verification:** `cargo check -p vox-cli-ci` plus targeted `cargo nextest run -p vox-cli-ci gui_tour_parity`. No workspace-wide runs.
- **Worktree only:** never touch `/Users/brbrainerd/dev/vox` (another session is mid-merge there).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|---|---|---|
| SHOT-01 | `*-2560.webp` >= 2560 px wide from 1440x900@2; encoder refuses to upscale | Already 2560x1600 on disk and live (§Finding 1). The remaining work is hardening: a per-target `meta.width >= target` check plus sharp `withoutEnlargement: true`, measured (not requested) dimensions in the manifest, and a Rust header-width gate |
| SHOT-02 | Hero is a sharp live Axis capture (light/dark) at >= 2x display width | Hero renders at 752 CSS px on 1440 (measured), so it needs >= 1504 px natural width. It must fit the 120 KiB eager budget, so use a banner crop, not full 16:10. It must be a component because `readme-assets` bans srcset in `index.mdx` (§Pattern 3) |
| SHOT-03 | One SSOT manifest and a gate for unlisted, orphan, duplicate and under-resolution images | Extend `tour-manifest.v1.json` to v2 (`shots[]` + measured `assets{}`) and extend `gui_tour_parity::check_in` (§Pattern 1-2). The inventory below lists everything the gate will flag on day 1 |
| SHOT-04 | Tutorials and how-tos use current SSOT captures with alt text; stale ones removed | Repoint 19 duplicate legacy files to `hd/`, replace the synthetic `non-modal-doc-studio-formats.webp`, fix the stale `axis_hero_tour` alt (§Inventory C) |
| SHOT-05 | Autonomous refresh on GUI hash drift (scheduled job opens or updates a PR); frontpage spec asserts >= 2x | Copy the `docs-drift-refresh.yml:79-125` draft-PR pattern (§Pattern 4). The assertion must decode `currentSrc` intrinsic pixels, not `naturalWidth` (Pitfall 1) |
</phase_requirements>

## Findings

### Finding 1 — Why "the HD captures are 1024 px" (traced capture -> encode -> commit -> serve)

| Stage | File / evidence | Measured this session |
|---|---|---|
| Capture | `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts:22` `const TOUR_DSF = Number(process.env.VOX_TOUR_DSF ?? '2');` and `:1079-1081` `viewport: { width: 1440, height: 900 }, deviceScaleFactor: TOUR_DSF,` [VERIFIED: read] | Masters in worktree and main `test-results/tour-captures/*.png`: **49/49 are 2880x1800** [VERIFIED: sharp metadata] |
| Encode | `docs-astro/scripts/encode-axis-tour.mjs:128-140` `encodeWebpTarget` uses `.resize(width, height, { fit: 'fill', kernel: 'lanczos3' })`. The guard at `:236` is `meta.width < 1440 \|\| meta.height < 900`. `:251` hard-codes `2560, 1600` [VERIFIED: read] | A 1x 1440x900 master would pass the guard and be **silently upscaled 1.78x**. That is the real latent bug |
| Manifest | `encode-axis-tour.mjs:252-256` writes `width: 2560, height: 1600` from constants, not from the output | The manifest records intent, not measurement [VERIFIED: read] |
| Commit | `git log -- docs/src/assets/axis/hd/harness-light-2560.webp`: d4eb8e1f0, 77347841b, 83d930ea4, 365208a70, fcf644531 | **All 5 historical blobs are 2560x1600** [VERIFIED: git show + sharp] |
| Serve | `VoxCarousel.astro:31-32` srcset `…-1280.webp 1280w, …-2560.webp 2560w`. `:128` `sizes="(min-width: 1100px) 900px, 100vw"` [VERIFIED: read] | Live `voxlang.org/assets/axis/hd/harness-light-2560.webp` = 2560x1600 [VERIFIED: fetched + decoded] |
| Measure | Playwright on live `/` | 1024x768@1 gives `nw:1024, nh:640, cw:659, intrinsic:1280x800`. 1440x900@1 gives `nw:900, intrinsic:1280x800`. 1440x900@2 gives `nw:900, intrinsic:2560x1600` [VERIFIED: run] |

Conclusion: "1024x640" was `naturalWidth` from a srcset image at a 1024 px viewport. A side finding: `sizes` says `100vw` below 1100 px, but the image renders at 659 px, so `sizes` over-states the slot by about 55%. This wastes bytes but does not blur anything. Fix `sizes` to the real slot.

### Finding 2 — Live natural-vs-rendered ratios (1440x900 @2, voxlang.org, this session)

Ratio = intrinsic px / rendered CSS px. Below 2.0 looks soft on a retina screen.

| Page | Image | Intrinsic | Rendered CSS | Ratio | Shows Axis? | Verdict |
|---|---|---|---|---|---|---|
| `/` | `assets/vox_hero_banner.webp` | 1376x459 | 752 | **1.83** | collage incl. Axis tile | **LOW-RES + illegible text (SHOT-02)** |
| `/` | `hd/urbs-civilization-light-2560.webp` (carousel) | 2560x1600 | 763 | 3.35 | yes | OK |
| `/` | `hd/cv-flywheel-{before,after}-light-2560.webp` (loupe) | 2560x1600 | 763 | 3.35 | yes | OK (after = byte-dup of harness-health) |
| `/` | `nathaniel_hawthorne_bust.webp` | 331x480 | 66 | 5.0 | no | OK (oversized) |
| `/how-to/how-to-axis-workbench/` | `axis/axis_hero_tour.webp` (animated, 5 frames) | 1280x800 | 794 | **1.61** | yes | **LOW-RES; content duplicates the carousel; alt lists frames that are not in it** |
| same | `axis/axis_dual_mode_architecture.webp` | 1600x760 | 794 | 2.02 | diagram | borderline OK |
| same | 10x `hd/*-light-1280.webp` (2-col grid) | 1280x800 | 387 | 3.31 | yes | OK |
| `/tutorials/tut-getting-started/` | `doc-reader-arcane.webp` (via astro:assets → `/_astro/…webp`) | 1280 | 796 | **1.61** | yes | **LOW-RES; duplicate of hd/doc-reader-light-1280** |
| same | `one-file-three-layers.png` | 1776 | 796 | 2.23 | no | OK |
| `/tutorials/tut-knowledgebase-and-openwiki/` | `federated-kb-openwiki-arch.webp` | 1400 | 794 | **1.76** | diagram | low-res diagram |
| same | `memory-arcane`, `doc-reader-arcane`, `vox-search-arcane`, `memory-slate`, `doc-reader-slate`, `discovery-arcane` | 1280 | 365-387 | 3.3-3.5 | yes | res OK, **all byte-dups of hd/** |
| same | `non-modal-doc-studio-formats.webp` | 1600x900 | 750 | 2.13 | **no, synthetic HTML mockup** (Nov 19) | **STALE, replace with a live capture** |
| `/tutorials/tut-deep-research-and-scientia/` | `scientia-research-arxiv-flywheel.webp` | 1400 | 794 | **1.76** | diagram | low-res diagram |
| same | `research-arcane`, `research-slate`, `publications-arcane`, `scientia-arcane` | 1280 | 365-387 | 3.3-3.5 | yes | res OK, byte-dups |
| `/how-to/how-to-scientia-publication/` | `publications-arcane`, `scientia-arcane` | 1280 | 387 | 3.31 | yes | byte-dups |
| `/reference/gui-navigation/` | `non-modal-doc-studio-formats.webp` | 1600 | 794 | 2.02 | synthetic | STALE |
| `/tutorials/tut-first-app/` | `collaborative-task-list.png` | 1776 | 796 | 2.23 | no | OK |
| `/explanation/expl-architecture/` | `vox_architecture_prism.png` | 1024 | 796 | **1.29** | no | **LOW-RES diagram** |
| same | `/media/durable_essentialist_loop.webp` | 960x960, 677 frames, 4.7 MB | 600 | **1.60** | no | low-res and heavy (out of Axis scope; flag) |

[VERIFIED: Playwright 1.63 run against live site; intrinsic size via decode]

### Inventory A — Byte-identical duplicates (sha256 over committed files)

| Canonical (keep) | Duplicate(s) (delete + repoint) |
|---|---|
| `docs/src/assets/axis/hd/{slug}-light-1280.webp` | `docs/src/assets/axis/{urbs-civilization,urbs-imperium-inspector,chat-multidock,harness,research-arcane,memory-arcane,doc-reader-arcane,publications-arcane,theme-arcane,vox-search-arcane,discovery-arcane,scientia-arcane,mens}.webp` |
| `docs/src/assets/axis/hd/{slug}-dark-1280.webp` | `docs/src/assets/axis/{research-slate,memory-slate,doc-reader-slate,theme-slate}.webp` |
| `hd/harness-health-{light,dark}-{1280,2560}.webp` | `hd/cv-flywheel-after-{light,dark}-{1280,2560}.webp` (the spec does `copyFileSync(pass2Light.path, …'cv-flywheel-after-light.png')` at `frontpage-tour-capture.spec.ts:1328-1329`) |
| `crates/vox-gui/assets/diagrams/axis_{dual_mode_architecture,five_lanes_diagram}.webp` | `docs/src/assets/axis/axis_{dual_mode_architecture,five_lanes_diagram}.webp` |
| `docs/src/assets/axis/axis_hero_tour.webp` | `crates/vox-gui/assets/tours/axis_hero_tour.webp` (gate-enforced mirror at `gui_tour_parity.rs:642`) |

Not byte-dups but the same subject: `theme-glacier.webp` (from `theme-travertine.png`) and `theme-high-contrast.webp` have no `hd/` counterpart and should become SSOT shots `theme-travertine` and `theme-high-contrast`. `crates/vox-gui/assets/screens/*.png` (62 files, 1440x900 at **1x**, 61 committed on 2026-11-10 in `e8f7ec16f`) re-shoot surfaces that `hd/` already covers (harness, chat-multidock, urbs-*, theme-*, memory, research, mens, models, gsd, publications, scientia, vox-search, harness-health). Note: `docs-astro/public/assets/**` is a gitignored copy made by `docs-astro/scripts/setup-content.mjs:218-223`. It is not a duplicate to delete. The gate must ignore it.

The cross-repo READMEs need mirrored copies (the satellite repo cannot reach `docs/src/assets`). The SSOT should **declare** a mirror as a derived output and enforce it with a hash check, rather than treat it as an accidental duplicate.

### Inventory B — Orphans (no reference found in docs/src, docs-astro/src, astro.config, 3 READMEs, e2e, docs-astro/tests, vox-cli-ci, scripts, .github)

`docs/src/assets/`: `vox_hero_banner.png` (1024x340), `vox_hero_banner.jpeg` (3584x1184, 2.9 MB), `badge_pillar_{1..5}.png`, `vox_node_mesh.png`, `node_{workflow,vault,portal,worker}.png`, `vox_logo_modern.png`, `vox_language_pipeline.png`, `vox_durable_state_diagram.png`, `hero_bg.png`, `old_internet_knot{,_abstract}.png`, `legacy_internet_knot.png`, `logo.png`, `vox_architecture_diagram.png`, `vox-foundation-avatar.png`, `vox-suite-pillars.png`, `vox_new_internet.png`, `mobile-proof-2026/{nav-wrap-and-padding-fixed,home-row-wrap-fixed,mood-persisted-events-stored-2,cross-relaunch-durable-events-3}.png`.
`crates/vox-gui/assets/`: `tours/axis_{compute_system,knowledge_hitl,develop_lane,operate_lane}_tour.webp` (Nov 10, 1440x900), and `screens/` items `ludus-arena-quests, ludus-leaderboard, stage-{1..5}-*, capability-explorer-{default,explain-drawer}, loquela-knobs, chat-dock-tactical-grid, mens-corpus-inspector-wide, mens-crucible-wide, coverage, _sidebar-rail`.
**Confidence MEDIUM.** The search was by basename grep, so a dynamic or glob reference (or a sibling-repo reference) is possible. The new gate is the authoritative check; delete only what it confirms.
Broken references (inside prose/code, not real images): `docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md:49` (`splash.png`, inside a shell comment) and `romanesque-white-marble-pillars-animation-ui-spec-2026.md:46` (a CSS `url()` in a table). The gate must only match real image syntax (`<img src>`, `![](…)`, `srcset`) to avoid false positives.

### Inventory C — Pages showing Vox Axis and what changes (SHOT-04)

| Page | Current refs | Change |
|---|---|---|
| `docs/src/how-to/how-to-axis-workbench.md` | `axis_hero_tour.webp` (1.61x, alt names Doc Studio/Socrates/Themes frames that the 5 stops `urbs-civilization, chat-multidock, harness, research, gsd` do not contain), 10x `hd/*-light-1280` | Replace the animated tour with `<VoxGuiTourCarousel />` (already HD and theme-aware) or a 2x still. Keep the stills grid. Fix alt |
| `docs/src/tutorials/tut-getting-started.md` | `../assets/axis/doc-reader-arcane.webp` (1.61x at full width) | Point at an `hd/doc-reader-light-2560` source (full-width image, so it needs >= 1592 px) |
| `docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx` | 6 legacy dups + `non-modal-doc-studio-formats.webp` (synthetic) + `federated-kb-openwiki-arch.webp` (1.76x diagram) | Repoint to `hd/`. Replace the synthetic one with a live `doc-reader` docked-drawer shot. Diagram re-render is out of scope (flag) |
| `docs/src/tutorials/tut-deep-research-and-scientia.mdx` | 4 legacy dups + `scientia-research-arxiv-flywheel.webp` (1.76x diagram) | Repoint to `hd/` |
| `docs/src/how-to/how-to-scientia-publication.md` | `publications-arcane`, `scientia-arcane` | Repoint to `hd/` |
| `docs/src/reference/gui-navigation.md` | `non-modal-doc-studio-formats.webp` | Live capture |
| `docs/src/index.mdx` | `vox_hero_banner.webp` (line 13 preload + line 42 img) | New hero component (SHOT-02) |
| `README.md` | `docs/src/assets/vox_hero_banner.webp` (line 22), `vox_language_suite_tour.webp`, diagrams | Hero follows SHOT-02 decision (README can't use `<source>`/`srcset`, so a single light raster) |
| `crates/vox-gui/README.md` | `assets/screens/*.png` (1x, Nov 10), `assets/tours/axis_hero_tour.webp`, diagrams | Regenerate from the SSOT at 2x (webp). Paths must stay satellite-relative |
| `docs-astro/README.md` | `assets/tours/voxlang_site_tour.webp` (1280x800), diagrams | Out of Axis scope, but list it in the SSOT so the gate sees it |

All `<img>` in these pages currently carry non-empty `alt` [VERIFIED: grep]. The gate should keep requiring non-empty `alt` for content screenshots.

## Standard Stack

No new packages. Everything is already installed.

| Tool | Version | Purpose | Evidence |
|---|---|---|---|
| sharp | 0.35.4 | encode/resize; `withoutEnlargement` option exists (`node_modules/sharp/lib/index.d.ts:1595`) | [VERIFIED: docs-astro/node_modules] |
| @playwright/test | 1.63.0 | GUI capture plus docs-site resolution assertions | [VERIFIED: node_modules] |
| vox-crypto `secure_hash` | workspace | BLAKE3 (gate) | [VERIFIED: gui_tour_parity.rs:96-98] |
| Rust image crates | **none in Cargo.lock** (`image`, `imagesize`, `webp` absent) | — | [VERIFIED: grep Cargo.lock] |

**Image header reading in Rust:** there is no image crate in the workspace. Read the header bytes by hand in about 40 lines: PNG has width/height as big-endian u32 at offsets 16 and 20; WebP has VP8X canvas (24-bit at 24/27, +1), VP8 (14-bit at 26/28) and VP8L (packed 14-bit at 21). That is cheaper than adding a dependency, and it is format reading, not crypto. JPEGs only appear among orphans, so delete them rather than parse them.

## Package Legitimacy Audit

No external packages are installed by this phase. **Packages removed:** none. **Flagged:** none.

## Architecture Patterns

### System Architecture Diagram

```
 tour-manifest.v1.json  shots[] (authored: id, view, state, themes, crop, outputs, mirrors)
        │                                   ▲ assets{} (generated: measured w/h, bytes, blake3)
        ▼                                   │
 frontpage-tour-capture.spec.ts ──► test-results/tour-captures/{id}-{theme}.png (2880x1800)
   (1440x900 @ DSF 2, mock IPC,             │
    fixed clock; fails if a shot            ▼
    id has no choreography)       encode-axis-tour.mjs ── refuses if src.width < target ──► docs/src/assets/axis/hd/*.webp
                                            │                                              + declared mirrors (crates/vox-gui/assets/…)
                                            ▼
                         vox ci gui-tour-parity --write-fingerprint (vox-crypto BLAKE3, header-measured w/h)
                                            │
          ┌─────────────────────────────────┼───────────────────────────────────┐
          ▼                                 ▼                                   ▼
  PR gate: gui-tour-parity --check   Astro build: VoxCarousel / Hero      Scheduled refresh job:
  (scan docs/src + 3 READMEs:        component emit srcset 1x/2x          check → drift? → refresh-axis-tour.vox
   unlisted / orphan / dup-hash /    (light+dark)                         → commit allowed paths → push bot/axis-tour-refresh
   < 2x / missing alt)                      │                              → gh pr create --draft | update existing
                                            ▼
                              docs-astro Playwright: decode currentSrc → intrinsic ≥ 2 × rendered
```

### Recommended file touch-list

```
docs-astro/src/data/tour-manifest.v1.json           # schema_version 2: + shots[] (authored), assets{} measured
docs-astro/scripts/encode-axis-tour.mjs             # read shots[]; drop TOUR_SLIDES/EXTRA_SLIDES/CV_SLIDES/HERO_ANIMATED_STOPS/TUTORIAL_WEBP_REFRESH_MAP; per-target no-upscale; measure output
crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts  # import shot ids from manifest; assert each has choreography; drop PRIMARY_/EXTRA_TOUR_SLIDES; add hero crop + theme-travertine/high-contrast + doc-studio
crates/vox-cli-ci/src/gui_tour_parity.rs            # drop TUTORIAL_WEBP_REL_PATHS; header w/h; consumer scan; dup/orphan/≥2x/alt checks (+ unit tests)
docs-astro/src/components/VoxHeroShot.astro (new)   # or generalize VoxCarousel's srcsetFor into a tiny shared helper
docs/src/index.mdx                                   # hero component + preload imagesrcset
docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts      # intrinsic ≥ 2× rendered assertion
docs/src/{tutorials,how-to,reference}/*.md(x)        # repoint to hd/ ; replace synthetic
.github/workflows/docs-drift-refresh.yml (new job) or axis-tour-refresh.yml   # bot PR
.github/workflows/docs-deploy.yml                    # delete the deploy-only dispatch refresh step (lines 129-137)
```

### Pattern 1: One manifest, two sections (extend, don't add a parallel file)

**What:** `tour-manifest.v1.json` already holds `tour_slides`, `extra_slides`, `assets{}` (BLAKE3/bytes/width/height) and `gui_source_blake3`, and the gate already reads it (`gui_tour_parity.rs:41`). Change `tour_slides`/`extra_slides` (plain slug lists) into a richer authored `shots[]`. The encoder **preserves** `shots[]` and rewrites only the generated keys. Today it rebuilds the whole object at `encode-axis-tour.mjs:350-374`; change it to read, merge and write.
**Today the same list exists 4-5 times, and the copies already disagree:** spec `PRIMARY_TOUR_SLIDES`/`EXTRA_TOUR_SLIDES` (`frontpage-tour-capture.spec.ts:26,39`), encoder `TOUR_SLIDES`/`EXTRA_SLIDES`/`CV_SLIDES`/`HERO_ANIMATED_STOPS`/`TUTORIAL_WEBP_REFRESH_MAP` (`encode-axis-tour.mjs:60-120`), Rust `TUTORIAL_WEBP_REL_PATHS` (`gui_tour_parity.rs:211-231`) and `carousels.ts` `image.base`. Collapsing them into the manifest is a net deletion.
**Suggested shot shape** (field names are a proposal, [ASSUMED]):
```json
{ "id": "harness", "view": "harness", "themes": ["light", "dark"],
  "outputs": [1280, 2560], "crop": null,
  "mirrors": ["crates/vox-gui/assets/screens/harness.webp"] }
```
- `view` must be a `viewKey` in `crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts` (or `contracts/gui/surface-registry.v1.yaml` `view_key`). The gate checks this, which ties "all surfaces" to the registry without copying it.
- Do **not** store `consumers` by hand. The gate computes them by scanning pages, so they cannot drift.
- A "duplicate (same surface captured twice)" check is `(view, state, theme, crop)` uniqueness across `shots[]`, plus BLAKE3 uniqueness across `assets{}` unless a pair is a declared mirror or alias.

### Pattern 2: Gate = extend `gui_tour_parity::check_in`

Already run on changed GUI/docs-asset paths (`crates/vox-cli/src/commands/ci/pre_push.rs:620-635`). Add `docs/src/**/*.md*` and the README paths to that trigger list. New checks, each with a `#[cfg(test)]` case and a mutation proof:
1. Every image reference in `docs/src/**/*.{md,mdx}` (excluding `docs/src/archive/**`), `README.md`, `crates/vox-gui/README.md` and `docs-astro/README.md`, plus `image.base` in `carousels.ts`, resolves to a file listed in `assets{}` (unlisted → fail). Match only `<img … src=…>`, `srcset=` and `![…](…)`. Map `/assets/x` → `docs/src/assets/x` and `./assets/x`/`../assets/x` relative to the page.
2. Every `assets{}` entry has at least one consumer or is a declared mirror or source (orphan → fail).
3. Header-measured `width`/`height` equal the manifest values (catches the "requested not measured" gap).
4. Screenshot outputs: the largest variant is `>= 2 × slot` (a static per-shot `slot_css_px`, or a global floor: 2560 for full-width carousels and hero, >= 1600 for any single `<img>` shown at content width ~796 px).
5. Content screenshots have non-empty `alt`.
`vox ci readme-assets` (`crates/vox-cli-ci/src/readme_assets.rs`) stays as is. It is a different concern (no srcset/svg in README/index).

### Pattern 3: Hero as a component (srcset is banned in index.mdx)

`readme_assets.rs` fails on `srcset=` and `<source` in `docs/src/index.mdx` and `README.md` [VERIFIED: readme_assets.rs:12-25]. So the light/dark 1x/2x hero must be an Astro component, as `VoxCarousel.astro` already is. Reuse its `srcsetFor` (`VoxCarousel.astro:31-32`) by extracting it, not copying it. Swap light/dark with `:root[data-theme]` CSS, or a tiny script like the carousel's `img.srcset = dark ? …` at `:767`. Update the `head` preload at `index.mdx:10-15` to `imagesrcset`/`imagesizes`, or the preload will fetch the wrong file.

**Budget:** `eagerImageBytes <= 122_880` and `lcpMs <= 350` on 10 Mbps WAN (`frontpage-perf-and-cv-flywheel.spec.ts:384-386`). A full 16:10 2560 Axis frame is 124-271 KiB (measured `hd/*-2560` range). Use a **banner-aspect crop** (about 3:1, roughly 1504x500 px at 2x for a 752 CSS px slot), defined as a `crop` on the shot. 1x devices get a ~752 px variant. The encode quality loop (as in `encodeAnimatedHeroTour`) targets <= ~100 KiB for the 2x file. [ASSUMED: crop bytes; measure in Wave 1]

### Pattern 4: Autonomous refresh — copy the existing bot-PR job

Template: `.github/workflows/docs-drift-refresh.yml:24-125`. It has a weekly cron plus `workflow_dispatch`, job-level `contents: write` + `pull-requests: write`, `persist-credentials: false`, `GH_TOKEN: secrets.SSOT_AUTOREGEN_TOKEN || github.token`, an `allowed_paths` stage-and-assert, `bot/<name>` branch `--force-with-lease`, and `gh pr create --draft` or update of an existing PR. Never auto-merge. New job `axis-tour-refresh`:
1. Build `vox-cli` (debug, as docs-drift-refresh does) and run `vox ci gui-tour-parity --check`. If green, exit 0.
2. `pnpm --dir crates/vox-gui/ui install --frozen-lockfile`, then `playwright install chromium --with-deps`, then `vox run scripts/docs/refresh-axis-tour.vox` (the `--if-needed` logic already exists at `refresh-axis-tour.vox:105-121`).
3. Stage only `docs/src/assets/axis/**`, `docs-astro/src/data/{tour-manifest,cv-before-after}.v1.json` and the declared mirrors under `crates/vox-gui/assets/**`. Assert there are no other staged paths. Open or update draft PR `bot/axis-tour-refresh`.
Put it on a **schedule** (180-min cap), not on push (30-min cap): the spec alone allows `test.setTimeout(900_000)` and the vox-cli build comes on top. Delete the `docs-deploy.yml:129-137` dispatch step. It deploys regenerated pixels that never reach git, so the site and the repo diverge.

### Anti-Patterns to Avoid
- **A new `screenshots.v1.yaml` alongside `tour-manifest.v1.json`.** That would be a second SSOT. Extend the existing one.
- **Asserting `img.naturalWidth >= 2*rect.width`** on srcset images (Pitfall 1).
- **`fit: 'fill'` to fixed dimensions.** It silently stretches. Use `resize({ width, withoutEnlargement: true })` and throw if the source is too small.
- **Hand-maintaining `consumers`** in the manifest. Derive them in the gate.
- **Deleting the satellite mirrors** under `crates/vox-gui/assets/**`. Declare them as mirrors and hash-lock them instead.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---|---|---|---|
| BLAKE3 hashing | JS hashing or a `blake3` crate import | `vox_crypto::secure_hash` via existing `blake3_hex` | AGENTS.md crypto policy; detector `vox/crypto/banned-crate-import` |
| Draft-PR bot | new action or `peter-evans/create-pull-request` | existing `docs-drift-refresh.yml` shell pattern | Already reviewed; token fallback and path allowlist included |
| Registry-wide capture loop | new all-surfaces spec | `crates/vox-gui/ui/e2e/review/capture.spec.ts:24` (already iterates `SURFACE_REGISTRY`) / `nightly.yml:1809` | Exists; just needs DSF 2 + a publish path if README screens move to it |
| Resizing / encoding | canvas or ImageMagick | sharp 0.35.4 | Installed; deterministic |
| Light/dark srcset | per-page `<picture>` | Astro component (`VoxCarousel` helper) | `readme-assets` bans srcset/`<source>` in mdx/README |

## Common Pitfalls

### Pitfall 1: `naturalWidth` is density-corrected for srcset images
**What goes wrong:** the browser reports `naturalWidth = intrinsicWidth / selectedDensity`. Live: a 2560 px file at `sizes=900px` reports 900, and a 1280 px file at a 1024 viewport reports 1024x640. An "image >= 2x" test fails on good images, or passes on bad ones when `sizes` is wrong.
**How to avoid:** in the spec, `const bm = await createImageBitmap(await (await fetch(img.currentSrc)).blob()); bm.width >= 2 * rect.width` (verified working this session), or decode `new Image()` with `src = currentSrc` and no srcset.
**Warning signs:** a natural width that exactly equals a `sizes` value or the viewport width.

### Pitfall 2: The no-upscale guard is checked against the wrong number
The current guard (`>= 1440`) passes a 1x master and then stretches it to 2560. Compare against **each output target** (`src.width >= target`). Also set `withoutEnlargement: true` so even a bypass cannot upscale. Write the *measured* output dimensions into the manifest.

### Pitfall 3: A GUI PR trips the gate because `gui_source_blake3` changed
`check_in` fails on Merkle drift (`gui_tour_parity.rs:512-528`), and pre-push `--ci` runs it whenever `crates/vox-gui/**` changes (`pre_push.rs:620-635`). So today **every GUI source PR must recapture locally** (verified: no GUI commits since the manifest's last refresh `a152b7b5d`, and `vox ci gui-tour-parity --check` is OK now). A scheduled bot does not help those PRs. See Open Question 1.

### Pitfall 4: The 120 KiB eager budget vs. a 2x hero
A naïve 2560 hero breaks `eagerImageBytes <= 122_880`. Crop to banner aspect, and serve 1x/2x via srcset so 1x screens fetch about a third of the bytes.

### Pitfall 5: The preload points at the old file
`index.mdx` front-matter `head` preloads `./assets/vox_hero_banner.webp`. If it is not updated, there is a double fetch and LCP gets worse.

### Pitfall 6: Raster plates inside the GUI keep their own resolution
DSF 2 sharpens DOM text, but background plates (`crates/vox-gui/ui/public/assets/romanesque/*.webp`, part of the Merkle set at `gui_tour_parity.rs:33`) render at their native size. Use a text region for the hero crop, not a plate-heavy region.

### Pitfall 7: Encoder surface count regex is dead
`encode-axis-tour.mjs:344` matches `^\s*-\s+id:`, but `contracts/gui/surface-registry.v1.yaml` uses `- view_key:` (114 entries incl. nulls; 0 regex hits), so `surface_registry_total` always falls back to the literal `33`. Read `SURFACE_REGISTRY` (non-null `viewKey`) instead.

### Pitfall 8: Recapture PR size
About 72 hd files plus mirrors, the manifest and the CV JSON exceeds CodeRabbit's 100-file limit if mixed with code. Keep the binary refresh in its own bot PR, separate from the code PR.

## Code Examples

```js
// encoder: refuse to upscale (sharp 0.35.4; withoutEnlargement verified in lib/index.d.ts:1595)
async function encodeWebpTarget(src, dst, width, quality) {
  const meta = await getSharp()(src).metadata();
  if (meta.width < width) throw new Error(`${src} is ${meta.width}px; refusing to upscale to ${width}px`);
  const { data, info } = await getSharp()(src)
    .resize({ width, withoutEnlargement: true, kernel: 'lanczos3' })
    .webp({ quality, effort: 6, smartSubsample: true })
    .toBuffer({ resolveWithObject: true });
  writeFileSync(dst, data);
  return { bytes: data.length, width: info.width, height: info.height }; // measured, not requested
}
```

```ts
// docs-astro spec: intrinsic pixels of the chosen candidate (verified live this session)
const ratio = await img.evaluate(async (el: HTMLImageElement) => {
  await el.decode();
  const bm = await createImageBitmap(await (await fetch(el.currentSrc)).blob());
  return bm.width / el.getBoundingClientRect().width;
});
expect(ratio, 'content screenshot must be >= 2x its rendered width').toBeGreaterThanOrEqual(2);
```

## State of the Art

| Old | Current | Impact |
|---|---|---|
| Lists repeated in spec, encoder, Rust gate and carousels | One `shots[]` in the manifest | Removes 5 lists |
| `fit:'fill'` to fixed sizes | `withoutEnlargement` plus a throw | Upscaling becomes impossible |
| Manifest records requested sizes | Gate reads image headers | The manifest is evidence, not intent |
| Dispatch-only regenerate at deploy time | Scheduled draft-PR bot | Fixes land in git and are reviewed |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|---|---|---|
| A1 | `shots[]` field names/shape | Pattern 1 | Low; the planner may rename |
| A2 | A banner-crop 2x hero fits <= ~100 KiB at acceptable quality | Pattern 3 | If not, either the 120 KiB budget (user decision) or the hero design changes |
| A3 | Orphan list complete and safe to delete | Inventory B | A dynamic or sibling-repo reference breaks; mitigated by letting the gate confirm before deleting |
| A4 | Vox-cli debug build + capture fit a 180-min scheduled job | Pattern 4 | Low; docs-drift-refresh already builds vox-cli inside 30 min |
| A5 | `SSOT_AUTOREGEN_TOKEN` exists; without it the bot PR will not trigger required checks | Pattern 4 | Same caveat as today's docs-drift-refresh (it warns) |

## Open Questions (RESOLVED)

1. **Should `gui_source_blake3` drift keep blocking GUI PRs?**
   - Known: it fails closed today, so every GUI PR must run a ~15-minute local recapture.
   - Unclear: whether the user wants freshness enforced per PR or by the bot.
   - Recommendation: keep it blocking (it is a ratchet, and loosening it is the user's call). Ship the scheduled bot as a backstop and make local recapture one command (`vox run scripts/docs/refresh-axis-tour.vox`). Ask the user before making the Merkle check advisory.
   - RESOLVED: the user decides at the blocking `checkpoint:decision` in 646-06 Task 1 (`advisory-on-pr` or `strict-per-pr`). The bot ships either way; the gate is loosened only if the user picks `advisory-on-pr`.
2. **README hero (GitHub):** `README.md` shares `vox_hero_banner.webp` and cannot use `<picture>`/`srcset`. Option (a): the README gets the light 2x crop. Option (b): it keeps the illustrated banner. Recommend (a) for one SSOT.
   - RESOLVED: option (a), in 646-01 Task 3. `README.md` shows `hd/hero-light-<2x>.webp` with `width` set to the 1x output width, so the image is exactly 2x on DPR-2 screens. The hero is one SSOT shot used by both of this repo's surfaces (README and voxlang.org). The vox-axis README keeps its own hero.
3. **`crates/vox-gui/assets/screens/*.png` (62 files, 1x PNG, ~45 MB total):** regenerate them from SSOT shots as 2x WebP (smaller and sharper)? That changes paths in a README mirrored to vox-axis, so it needs a cross-repo sync. Recommend yes, but in a separate plan or wave.
   - RESOLVED: yes, as separate plans. 646-04 captures the views no shot covers yet. The format is the user's call at the blocking `checkpoint:decision` in 646-05 Task 1 (`webp-mirrors` or `png-same-names`). 646-05 then repoints the README and deletes the old PNGs. Nothing is pushed to vox-axis; the summary gives the sync commands.
4. **Diagrams under 2x** (`federated-kb-openwiki-arch`, `scientia-research-arxiv-flywheel`, `vox_architecture_prism`, `durable_essentialist_loop`): these are not screenshots. Bring them into the gate with an explicit per-asset exemption list that only shrinks, or re-render them? Recommend an exemption list for now.
   - RESOLVED: exemption list. 646-03 Task 3 declares the diagrams inside screenshot dirs in `non_shots[]`, each with a reason. 646-07 Task 2 documents the two outside them (`vox_architecture_prism.png`, `durable_essentialist_loop.webp`) as follow-ups. There is no generator for them in the repo, so re-rendering is out of scope for this phase.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|---|---|---|---|---|
| node | encoder, specs | yes | v26.15.0 | — |
| pnpm | capture, site | yes | 12.29.0 (CI pins 11) | — |
| Playwright chromium | capture + site spec | yes (ran this session) | 1.63.0 | — |
| sharp | encoder | yes | 0.35.4 | — |
| vox CLI | gate, refresh script | yes (`~/.cargo/bin/vox` 0.7.0+build.7491; `gui-tour-parity --check OK`) | — | `cargo run -p vox-cli` |
| Live master captures | encode-only runs | partial in worktree (11 PNGs from a 03:48 run today); full 40 in main checkout (do not touch) | — | full recapture |

## Validation Architecture

### Test Framework
| Property | Value |
|---|---|
| Rust | `cargo nextest` on `vox-cli-ci` (unit tests inline in `gui_tour_parity.rs`, `readme_assets.rs`) |
| Site | Playwright 1.63 (`docs-astro/playwright.config.ts`, `testDir: ./tests`) |
| Node unit | `node --test docs-astro/tests/unit/*.test.mjs` |
| Quick run | `cargo nextest run -p vox-cli-ci gui_tour_parity` |
| Gate run | `vox ci gui-tour-parity --check` |

### Phase Requirements → Test Map
| Req | Behavior | Type | Command | Exists? |
|---|---|---|---|---|
| SHOT-01 | Encoder throws on a 1440-wide master for a 2560 target; manifest dims = header dims | unit (Rust header parser + gate) + script | `cargo nextest run -p vox-cli-ci gui_tour_parity` | Wave 0: add tests |
| SHOT-02 | Hero intrinsic >= 2x rendered in light and dark; eager <= 120 KiB | e2e | `pnpm --dir docs-astro exec playwright test tests/frontpage-perf-and-cv-flywheel.spec.ts` | extend |
| SHOT-03 | Gate fails on unlisted, orphan, dup-hash, under-res, missing-alt (mutation-proved) | unit | `cargo nextest run -p vox-cli-ci gui_tour_parity` | Wave 0 |
| SHOT-04 | No page references a legacy `docs/src/assets/axis/*.webp` dup or the synthetic mockup | gate | `vox ci gui-tour-parity --check` | via SHOT-03 |
| SHOT-05 | Intrinsic >= 2x on `/` content images; bot job YAML passes workflow guards | e2e + `vox ci pre-push` (workflow-concurrency/permissions) | as above | extend |

### Sampling Rate
- Per task: `cargo check -p vox-cli-ci` + targeted nextest filter.
- Per wave: `vox ci gui-tour-parity --check` + `vox ci readme-assets`.
- Phase gate: docs-astro frontpage spec + one full `refresh-axis-tour.vox` run.

### Wave 0 Gaps
- [ ] Header-dims parser tests (PNG, VP8X, VP8, VP8L fixtures generated in tempdir).
- [ ] Consumer-scan fixtures (md `![]()`, mdx `<img>`, README relative paths, carousels `image.base`, archive excluded, prose `url()` ignored).

## Security Domain

| ASVS | Applies | Control |
|---|---|---|
| V4 Access Control | yes (bot write token) | Job-scoped `contents: write` / `pull-requests: write`; `persist-credentials: false`; SHA-pinned actions in the write job; draft PR only, never auto-merge |
| V5 Input Validation | yes | `allowed_paths` stage-assert, so the bot cannot commit outside the screenshot paths |
| V8 Data Protection | yes | Captures use mock IPC and a frozen clock. No secrets or real user data in pixels |
| V2/V3/V6 | no | — |

| Threat | STRIDE | Mitigation |
|---|---|---|
| Bot commits arbitrary files | Tampering | Path allowlist + `git diff --cached` assert (existing pattern) |
| Token leaked via `.git/config` | Info disclosure | `persist-credentials: false` + one-shot HTTPS push (existing pattern) |
| Unreviewed binary churn merged | Tampering | Draft PR, human review, BLAKE3 lock in the manifest |

## Sources

### Primary (HIGH, this session)
- Worktree files read: `encode-axis-tour.mjs`, `refresh-axis-tour.vox`, `frontpage-tour-capture.spec.ts` (lines 1-30, 1070-1095, 1328), `gui_tour_parity.rs` (29-44, 94-101, 205-260, 449-560), `readme_assets.rs`, `pre_push.rs:620-635`, `VoxCarousel.astro:20-140`, `docs-deploy.yml:100-160`, `docs-drift-refresh.yml`, `nightly.yml:1804-1850`, `capture.spec.ts:15-60`, `frontpage-perf-and-cv-flywheel.spec.ts:384-402`, `index.mdx`, `reader-layout.css:1200-1214`, `evidence-asset-allowlist.v1.yaml`.
- sharp 0.35.4 `lib/index.d.ts:1595` (`withoutEnlargement`).
- Measurements: sharp metadata over 347 images; sha256 duplicate scan; Playwright 1.63 against live voxlang.org (natural/intrinsic/rendered); `git show` dims over history; `vox ci gui-tour-parity --check` → OK.

## Metadata
- Standard stack: HIGH (no new deps; versions read from node_modules)
- Architecture: HIGH for the gate and bot pattern (existing code); MEDIUM for the hero crop budget (A2)
- Pitfalls: HIGH (Pitfall 1 reproduced live; Pitfall 3 read from code)
- Valid until: 2027-01-17 (re-measure if the carousel layout or the hero changes)
