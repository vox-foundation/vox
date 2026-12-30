---
title: "Dynamic voxlang.org Live GUI Auto-Tour & Inline CV Flywheel Capture Pipeline SSOT (2026)"
description: "Specifies the automated CI/build pipeline that regenerates dual-theme VoxAxis GUI captures, animated WebP tours, and interactive CV Flywheel before/after inline wipe slides on voxlang.org whenever crates/vox-gui changes."
category: "Architecture SSOTs"
status: "roadmap"
domain: "gui"
topic: "desktop-app"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
---

# Dynamic `voxlang.org` Live GUI Auto-Tour & Inline CV Flywheel Capture Pipeline SSOT (2026)

<!-- kb:summary -->
This architecture specification eliminates visual drift between the VoxAxis Tauri 2 desktop GUI and its public showcase on voxlang.org. Whenever source files under crates/vox-gui, contracts/gui, or crates/vox-gui/vox_src change, an automated Playwright Chromium capture and computer-vision flywheel job renders live dual-theme 2880x1800 frames, validates zero Axe and zero overflow invariants, encodes responsive 1280w and 2560w WebP slides plus animated tour reels, emits signed provenance manifests, and embeds an interactive before-and-after CV Flywheel clip-path wipe loupe inline inside the Astro Starlight site.
<!-- /kb:summary -->

## Problem Statement: Static Screenshots Rot Whenever `crates/vox-gui` Evolves

Previously, `.github/workflows/docs-deploy.yml` only triggered on `docs/**`, `docs-astro/**`, `crates/vox-doc-pipeline/**`, `crates/vox-diagram/**`, and `examples/**`. Consequently:

1. **Path-Filter Blind Spot:** Merging UI overhauls in `crates/vox-gui/**` (`v10.1` external-booking-app drag-snap sidebar, `v10.4` Aurora polychrome, `v10.5` Living Polychrome Rome, `v11.0` VUV v2 `.vox` self-hosted decks and `<ChatCvFlywheelReceipt>`) never triggered `docs-deploy.yml` and left November static `.webp` captures on `voxlang.org`.
2. **Manual Tour Synthesis:** `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` required manual `VOX_TOUR_CAPTURE=1` execution and out-of-band Sharp/WebP resizing into `docs/src/assets/axis/hd/` and `docs-astro/public/assets/axis/hd/`.
3. **No Public Before/After CV Flywheel Proof:** While VoxAxis Chat renders `<ChatCvFlywheelReceipt>` with an interactive `clip-path` Before/After wipe loupe, `voxlang.org` (`VoxCarousel.astro`) only rendered single static screenshots with no inline visual proof of multi-pass CV Flywheel self-repair.

## Target Architecture (`Milestone v11.1`)

```vox-diagram
graph {
    direction: right
    node gui_src: "crates/vox-gui/**\n(.vox VUV v2 + React TSX + contracts/gui)"
    node pw_tour: "Playwright Auto-Tour & CV Harness\n(2880x1800 Light/Dark + Pass-1 vs Pass-2 Repair Pair)"
    node encoder: "Deterministic WebP & Manifest Emitter\n(1280w/2560w + axis_hero_tour.webp + tour-manifest.v1.json)"
    node astro: "Astro 7.4 + Starlight 0.42\n(VoxCarousel + VoxCvBeforeAfterLoupe.astro)"
    node cf: "Cloudflare Pages (voxlang.org)\n+ Live Playwright Smoke Gate"
    gui_src -> pw_tour
    pw_tour -> encoder
    encoder -> astro
    astro -> cf
}
```

### 1. Source-Hash Triggered Auto-Capture Pipeline (`AUTO-TOUR-01..03`)

- **Trigger Expansion in `.github/workflows/docs-deploy.yml`:** Add `crates/vox-gui/ui/src/**`, `crates/vox-gui/vox_src/**`, `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`, and `contracts/gui/**` to `docs-deploy.yml` `on.push.paths`.
- **Deterministic Source Fingerprint (`tour-manifest.v1.json`):** Compute a BLAKE3 tree digest over `crates/vox-gui/vox_src/`, `crates/vox-gui/ui/src/`, and `contracts/gui/`. During `build-docs`, if the computed BLAKE3 digest differs from `docs-astro/src/data/tour-manifest.v1.json` (or when `crates/vox-gui/**` changed in the push), `build-docs` runs headless Chromium Playwright `frontpage-tour-capture.spec.ts` at `1440×900` (`deviceScaleFactor: 2` → `2880×1800`) before `pnpm --dir docs-astro build`.
- **Dual-Mirror WebP Synthesis (`1280w`, `2560w`, & Animated `axis_hero_tour.webp`):** A `.vox` / Node Sharp encoder pipeline downscales every verified capture to `*-light-1280.webp`, `*-light-2560.webp`, `*-dark-1280.webp`, `*-dark-2560.webp`, and re-encodes the animated multi-frame `axis_hero_tour.webp` (`<= 450 KiB` budget) into both `docs/src/assets/axis/` and `docs-astro/public/assets/axis/`, updating `tour-manifest.v1.json` with exact commit SHA, capture timestamp, and per-slide CV scores (`vlmOverallScore`, `axeViolations: 0`, `outerOverflowPx: 0`).

### 2. Inline Interactive CV Flywheel Before/After Wipe Capture (`CV-INLINE-01..03`)

- **Real Seeded Pass-1 -> Pass-2 Capture Pair:** `frontpage-tour-capture.spec.ts` renders a deterministic seeded Pass-1 defect state (e.g., historical low-contrast digital-hue / unframed whitespace / clipped toolbar defect caught by Stage 1 `audits.ts` + `cv_digest.rs`) alongside the Pass-2 VUV v2 / CV-converged state at identical `2880×1800` geometry in both `light` (`arcane`) and `dark` (`slate`) themes, recording the real `<250`-token Stage 1 JSON repair digest and before/after `GuiDomAuditMetrics` deltas (`contrast`, `whitespaceWasteRatio`, `vlmOverallScore`).
- **`<VoxCvBeforeAfterLoupe />` Astro Island (`docs-astro/src/components/VoxCvBeforeAfterLoupe.astro`):**
  - Uses pure `clip-path: inset(0 calc(100% - var(--wipe-pct)) 0 0)` overlay alignment (zero horizontal image squishing, matching the hardened `<ChatCvFlywheelReceipt>` implementation).
  - Supports pointer drag, `<input type="range">` keyboard scrubbing (`ArrowLeft`/`ArrowRight`, `Home`/`End`, WAI-ARIA labels), Light/Dark theme sync with `<VoxCarousel />`, and an inline telemetry strip showing Pass 1 (`FAILED Stage 1`) → Stage 1 JSON Digest (`<= 250 tokens, $0 VLM spend`) → Pass 2 (`CONVERGED >= 0.95`).
  - Zero eager network regression: uses `loading="lazy"` + `decoding="async"` below the hero fold so `10 Mbps` WAN `LCP` (`<= 350 ms`) and `CLS = 0` budgets from Milestone `v9.0` hold strictly.

### 3. Cross-Repo Federation & Drift Guard (`TOUR-SYNC-01..02`)

- **Cross-Repo Sync (`vox-foundation/voxlang.org` & `vox-foundation/vox-axis`):** Extend `vox ci cross-repo-parity` / `docs-deploy.yml` so generated `tour-manifest.v1.json` and HD WebP tour assets stay synchronized across `vox` and `voxlang.org` without manual copy-paste.
- **Live Post-Deploy Smoke Verification (`docs-astro/tests/smoke.spec.ts`):** Verify on `https://voxlang.org` after Cloudflare Pages propagation that `#vox-axis-workbench` loads valid `naturalWidth > 0` WebP frames, exposes the current `tour-manifest.v1.json` GUI fingerprint badge, and operates the interactive CV Flywheel Before/After wipe slider with `0` console/page errors.

## Screenshot SSOT (manifest v2)

Phase 646 made `docs-astro/src/data/tour-manifest.v1.json` (`schema_version: 2`) the single list of every Axis screenshot: what exists, where it is shown, and how sharp it is. The README and the website show the same captures; nothing keeps a second name list.

**Authored keys** (edit these by hand):

- `capture`: the viewport (1440x900) and device scale factor (2) every master is shot at, so masters are 2880x1800.
- `shots[]`: one entry per surface, with `id`, `view`, `state`, `themes`, `outputs` (widths such as 1280 and 2560), an optional `crop`, `readme_mirror_themes` (themes copied as WebP into `crates/vox-gui/assets/screens/`, light as `{id}.webp`, others as `{id}-{theme}.webp`) and `pending_consumer` (a stated reason that waives the orphan rule for a shot whose capture is not shown yet; no shot carries one now that the `flow` layout bug is fixed).
- `animated_tours[]` and `non_shots[]`: animated reels, diagrams and site tours that are not Axis captures. Both are exempt from the 2x rule; each non-shot states why.

**Generated keys** (never edit; `vox ci gui-tour-parity --write-fingerprint` writes them): `assets{}` with header-measured width and height, BLAKE3 and `consumers` (every README, doc page, component or data file that references the asset), plus `gui_source_blake3` and capture metadata.

### Add or refresh a surface

1. Add a `shots[]` entry. If its state is not `default`, add a `SHOT_CHOREOGRAPHY` entry in `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` (default-state shots use the generic surface walk).
2. Run `vox run scripts/docs/refresh-axis-tour.vox -- --only <id>` (comma-separate several ids). It recaptures, encodes without ever upscaling, byte-copies README mirrors and restamps the manifest.
3. Reference the files from a page or README with real alt text and an absolute `/assets/...` path, then run `vox ci gui-tour-parity --check`.

### What `vox ci gui-tour-parity --check` fails on

```text
asset dimension drift        manifest width/height differs from the file header
resolution below declared    an output is narrower than its declared width or -N suffix (no upscaling)
unlisted / orphan file       an image in a screenshot dir that no shot, tour or non-shot declares
orphan shot theme            a captured (shot, theme) that no page or README shows
duplicate shot               two shots with the same bytes
missing alt / relative path  a screenshot reference with empty alt, or not an absolute site path
mirror drift / missing       a README mirror absent or not byte-equal to its 1280 source
unused mirror                a declared mirror that no README image shows
surface coverage             a registered GUI view with no shot
consumer drift               assets{}.consumers differs from what the repo references
fingerprint / Merkle         pixel tampering, or an empty or missing capture
```

Freshness is the one advisory check. When `gui_source_blake3` no longer matches `crates/vox-gui/vox_src`, `crates/vox-gui/ui/src` and `contracts/gui`, pre-push prints a `warning:` line (`--advisory-freshness`) and carries on, because a human recapture costs 15 to 25 minutes and 70 to 100 binary changes per GUI PR. Every other check above still blocks. The bot below and `refresh-axis-tour.vox` use the strict check.

### Resolution test

`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts` (tag `@shot-resolution`, run by the `Screenshot resolution checks` step in `docs-quality.yml`) opens `/` and every docs page the manifest lists as a consumer, at 1440x900 and DPR 2, in light and dark. Each visible SSOT screenshot must decode to at least 1.98 times its CSS width, and every route must check at least one screenshot so a broken filter cannot pass. The test decodes the file the browser chose (`currentSrc` into `createImageBitmap`) instead of reading `naturalWidth`, because for a `srcset` candidate the browser divides `naturalWidth` by the density descriptor, so it can never prove a 2x file.

### Freshness bot

`.github/workflows/axis-tour-refresh.yml` (`Axis Tour Refresh`, daily plus manual dispatch) runs strict `gui-tour-parity --check`; only when the GUI source moved does it recapture with `refresh-axis-tour.vox`. It opens a draft PR on `bot/axis-tour-refresh` and never merges. It fails if the working tree changed anything outside its allowlist: `docs/src/assets/axis/`, `crates/vox-gui/assets/screens/`, `crates/vox-gui/assets/tours/`, `tour-manifest.v1.json` and `cv-before-after.v1.json`. `docs-deploy.yml` no longer regenerates captures at deploy time.

### Known follow-ups

- `non_shots[]` still holds two raster diagrams (`federated-kb-openwiki-arch.webp`, `scientia-research-arxiv-flywheel.webp`) that render at about 1.76x; they need a generator or a wider master.
- Low-resolution images outside the screenshot directories are out of scope here: `docs/src/assets/vox_architecture_prism.png` and `durable_essentialist_loop.webp`.
- The public `vox-foundation/vox-axis` README and `assets/screens/` copy is synced by hand (see the 646-05 summary), and the `Axis Tour Refresh` bot has not yet run on a hosted runner.
