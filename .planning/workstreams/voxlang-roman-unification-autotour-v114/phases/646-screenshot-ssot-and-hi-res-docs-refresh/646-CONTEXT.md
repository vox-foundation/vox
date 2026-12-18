# Phase 646: Screenshot SSOT and hi-res docs refresh — Context

**Gathered:** 2026-12-18 (autonomous; discuss-phase questions answered by defaults below)

## Goal
One deduplicated screenshot manifest, covering every `SURFACE_REGISTRY` surface, generates every Vox Axis screenshot used in docs and READMEs at 2560px. Low-res images are replaced (hero first), stale tutorials updated, regeneration runs unattended, and a drift check fails on a doc reference that is missing from the manifest or narrower than 2560px.

## Decisions (defaulted, with reasons)
- **D-01 Extend, don't fork.** The manifest is `docs-astro/src/data/tour-manifest.v1.json` (schema bumped to v2 in place, file name kept so `gui-tour-parity` and `encode-axis-tour.mjs` keep their paths). Capture stays in `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`; the check stays inside `vox ci gui-tour-parity`. Reason: phase goal says extend v11.4; a second manifest is the split-brain this phase removes.
- **D-02 One canonical file per (surface, theme, width).** Path `docs/src/assets/axis/hd/<slug>-<light|dark>-<1280|2560>.webp`. Legacy names (`*-arcane.webp`, `*-slate.webp`, `crates/vox-gui/assets/screens/*.png`) are repointed then deleted. Reason: 10 assets are byte-identical copies under two names today.
- **D-03 Docs embed the 2560 variant** (or a `srcset` whose largest candidate is 2560). 1280 stays as the carousel's small candidate only. Reason: requirement says 2560; the carousel already does srcset.
- **D-04 Drift check scope = Vox Axis screenshots only**: refs under `assets/axis/` or `crates/vox-gui/assets/screens/`. Diagrams, concept art, mobile-emulator proofs and illustrations are out of scope (listed in RESEARCH as "not screenshots"). Reason: requiring 2560 diagrams/phone captures is not the phase goal and would force fake upscales.
- **D-05 Hero.** `vox_hero_banner.webp` (1376x459, an illustration, not a screenshot) is re-exported at 2560 wide from the 2560 captures by `encode-axis-tour.mjs` (crop + overlay), and registered in the manifest; `axis_hero_tour.webp` (animated, 1280) is re-encoded at 2560 wide, staying under the existing byte cap (cap raised only if a 2560 5-frame tour cannot meet it; record measured size). Reason: home page is the first-named target; generating from captures keeps it reproducible.
- **D-06 Surfaces with no live nav view** (registry entries with `viewKey: null` / `tier: none`) are listed in the manifest as `capture: "skip"` with a reason, so "covers all surfaces" is checkable without inventing screens.
- **D-07 Autonomy.** Add `schedule:` (weekly cron) and keep the existing `paths:` GUI-change trigger in `docs-deploy.yml`; the refresh opens a PR (not a push to main), per repo PR-only rule. Reason: hosted CI is the gate; main is PR-only.
- **D-08 Missing-file refs** (20, mostly in architecture research docs) that point at Axis screenshots are repointed to manifest assets; non-screenshot missing refs are removed or turned into text, not regenerated.
- **D-09 Cross-repo (revised 2026-12-18: user brought `../vox-axis/README.md` into scope).** Sync its screenshots to the 2560 manifest images on branch `docs/axis-hd-screenshots` (local commit only). Blocked in this run: no `/Users/brbrainerd/dev/vox-axis` checkout exists. The drift check covers this repo only so a standalone checkout never needs a sibling; the sibling README sync stays a manual step.

## Deferred
- Diagram/illustration resolution policy (separate concern).
- vox-axis repo README refresh (follow-up via phase 644 process).

## Revision after plan-check (iteration 1)
- **D-07a** Refresh moves to its own workflow `axis-screenshot-refresh.yml` (schedule + GUI-change push + dispatch, `contents`/`pull-requests: write`), because the docs-deploy refresh step is dispatch-gated and read-only. Job sized from the refresh duration measured in 646-01.
