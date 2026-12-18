# Phase 646 Research: Screenshot SSOT and hi-res docs refresh

**Researched:** 2026-12-18 · worktree `docs/screenshot-ssot-phase`

## Existing pipeline (v11.4, phases 641/645)
- Manifest: `docs-astro/src/data/tour-manifest.v1.json` — `surface_registry_total: 33`, 10 `tour_slides` + 6 `extra_slides`, an `assets` map (bytes/width/height/blake3), `gui_source_blake3` Merkle over GUI source.
- Capture: `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` — viewport 1440x900 / tour viewport with `deviceScaleFactor: TOUR_DSF` (2x), writes 1280w+2560w light/dark per slide.
- Encode: `docs-astro/scripts/encode-axis-tour.mjs` (Sharp); orchestrated by `scripts/docs/refresh-axis-tour.vox` (`--if-needed`, `--encode-only`, `--check`).
- Check: `crates/vox-cli-ci/src/gui_tour_parity.rs` (`vox ci gui-tour-parity`, 1076 lines, has tests) — validates `hd/<slug>-<theme>-<1280|2560>.webp` for manifest slides, carousel bases in `docs-astro/src/data/carousels.ts`, `cv-before-after.v1.json`, hero tour byte cap.
- Automation: `docs-deploy.yml` runs `refresh-axis-tour.vox -- --if-needed` on a `paths:` trigger (GUI source + capture spec). No `schedule:`. `docs-drift-refresh.yml` has a weekly cron (`23 4 * * 0`) to copy as precedent.
- Second, parallel capture path: `crates/vox-gui/ui/e2e/screenshots.spec.ts` writes full-page PNGs to `e2e/screens/<view>.png`; 62 files sit in `crates/vox-gui/assets/screens/` (1440x900 PNG), used only by `crates/vox-gui/README.md`. This is the duplicate pipeline to fold into the manifest.

## Coverage today
- 2560 assets exist for 18 slugs x 2 themes = 36 files in `docs/src/assets/axis/hd/`: chat-multidock, cv-flywheel-before/after, discovery, doc-reader, gsd, harness, harness-health, memory, mens, models, publications, research, scientia, theme, urbs-civilization, urbs-imperium-inspector, vox-search.
- **No doc references any 2560 asset.** Every Axis screenshot reference resolves to a 1280 or 1440 file.
- Registry surfaces with no 2560 capture yet (from `crates/vox-gui/assets/screens` list): dashboard, tasks, sub-agents, flow, mesh, runs, needs-you, approvals, policies, mercatus, console, catalog, skills, repository, browser, coderabbit, activity, populi, oratio, settings, explorer, gamify, plus palette/sidebar chrome shots.
- Tutorials showing Axis: `tut-getting-started.md`, `tut-knowledgebase-and-openwiki.mdx`, `tut-deep-research-and-scientia.mdx` (all 1280 `*-arcane`/`*-slate` legacy names). No tutorial references the retired Axum dashboard; "stale pre-Axis" content is the arcane/slate-theme captures and concept-art PNGs (`one-file-three-layers.png`, `collaborative-task-list.png`, 1776w, not screenshots).

## Inventory summary
Method: grep of `docs/src` (archive excluded), `docs-astro/src`, `crates/vox-gui/README.md`, `README.md` for raster refs; width/height via Sharp metadata; duplicates via sha256 and same-filename copies. Generated `*.generated.*` and the hd srcset templates (`-light-1280.webp` fragments in carousels) excluded.

- **114 distinct referenced images. 94 exist and are under 2560px. 0 referenced images are at 2560. 20 references point at files not in the repo.**
- Worst offenders: `icon.png` 256 (app icon, not a screenshot), `nathaniel_hawthorne_bust.webp` 331 (home page portrait, decorative), `durable_essentialist_loop.webp` 960, `vox_architecture_prism.png` 1024, the hero tour `axis_hero_tour.webp` 1280 (8 refs), 25 `docs/src/assets/axis/*-arcane|slate.webp` at 1280, 47 `crates/vox-gui/assets/screens/*.png` at 1440.
- **Hero:** `docs/src/index.mdx` uses `vox_hero_banner.webp` at **1376x459** (also preloaded, also in README.md) and links the 1280 animated `axis_hero_tour.webp`. Both below bar.
- **Duplicates:** 10 assets share a content hash with another name (5 pairs: `urbs-civilization.webp`=`hd/urbs-civilization-light-1280`, `doc-reader-arcane`=`hd/doc-reader-light-1280`, `memory-arcane`=`hd/memory-light-1280`, `research-arcane`=`hd/research-light-1280`, `discovery-arcane`=`hd/discovery-light-1280`); 4 filenames exist in more than one directory (`icon.png` x3, `axis_dual_mode_architecture.webp` x2, `axis_five_lanes_diagram.webp` x2, plus urbs-civilization in both .png and .webp form). Same-surface-captured-twice (different pipelines): every surface in `crates/vox-gui/assets/screens` that also has an `hd/` capture — chat/chat-multidock, harness, harness-health, gsd, models, mens, memory, research, scientia, publications, vox-search, activity/discovery, urbs-civilization, urbs-imperium-inspector, theme-* = ~16 surface duplicates.

## Full inventory
| Asset | Repo path | Width | Height | Referenced from | Duplicate? |
|---|---|---|---|---|---|
| schema-fragmentation.webp | (not in repo) | MISSING | MISSING | docs/src/contributors/frontpage-editorial-style-2026.md | no |
| urbs-photorealistic-v50-prod.png | (not in repo) | MISSING | MISSING | docs/src/architecture/urbs-hydraulic-plumbing-and-detailed-architecture-spec-2026.md | no |
| photo.png | (not in repo) | MISSING | MISSING | docs/src/architecture/mens-m4-live-demo-2026-09-12.md | no |
| research-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| memory-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| scientia-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| publications-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| scientia-claims-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| vox-search-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| activity-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| doc-reader-arcane-after.png | (not in repo) | MISSING | MISSING | docs/src/architecture/research-click-tax-observability-and-control-ssot-2026.md | no |
| splash.png | (not in repo) | MISSING | MISSING | docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | no |
| screen.png | (not in repo) | MISSING | MISSING | docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | no |
| chat-trust-receipts.png | (not in repo) | MISSING | MISSING | docs/src/architecture/chat-surface-design-critique-2026-09-28.md | no |
| chat-trust-claims.png | (not in repo) | MISSING | MISSING | docs/src/architecture/chat-surface-design-critique-2026-09-28.md | no |
| research-debugger-stepper.png | (not in repo) | MISSING | MISSING | docs/src/architecture/chat-surface-design-critique-2026-09-28.md | no |
| v61_concept_compute_and_market_1794141010387.jpg | (not in repo) | MISSING | MISSING | docs/src/architecture/romanesque-white-marble-pillars-animation-ui-spec-2026.md | no |
| v61_concept_workspace_and_commands_1794141011579.jpg | (not in repo) | MISSING | MISSING | docs/src/architecture/romanesque-white-marble-pillars-animation-ui-spec-2026.md | no |
| v61_concept_knowledge_explorer_urbs_refined_1794141055158.jpg | (not in repo) | MISSING | MISSING | docs/src/architecture/romanesque-white-marble-pillars-animation-ui-spec-2026.md | no |
| banner.jpg | (not in repo) | MISSING | MISSING | docs/src/reference/mens-models.md | no |
| icon.png | crates/vox-gui/icons/icon.png | 256 | 256 | docs/src/architecture/v1-release-criteria.md<br>docs/src/architecture/v1-foundation-criteria-research-2026.md<br>docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | 3 copies of filename |
| nathaniel_hawthorne_bust.webp | docs/src/assets/nathaniel_hawthorne_bust.webp | 331 | 480 | docs/src/index.mdx<br>docs/src/contributors/frontpage-editorial-style-2026.md<br>README.md | no |
| durable_essentialist_loop.webp | docs-astro/public/media/durable_essentialist_loop.webp | 960 | 960 | docs/src/explanation/expl-architecture.md | no |
| vox_architecture_prism.png | docs/src/assets/vox_architecture_prism.png | 1024 | 1024 | docs/src/explanation/expl-architecture.md | no |
| home-screen.png | docs/src/assets/mobile-proof-2026/home-screen.png | 1080 | 2400 | docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | no |
| home-counter-3.png | docs/src/assets/mobile-proof-2026/home-counter-3.png | 1080 | 2400 | docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | no |
| timeline-screen.png | docs/src/assets/mobile-proof-2026/timeline-screen.png | 1080 | 2400 | docs/src/architecture/mobile-eas-ci-and-emulator-run-2026.md | no |
| axis_hero_tour.webp | docs/src/assets/axis/axis_hero_tour.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md<br>docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>docs/src/architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md<br>crates/vox-gui/README.md | 2 copies of filename |
| urbs-civilization-light-1280.webp | docs/src/assets/axis/hd/urbs-civilization-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | same hash as urbs-civilization.webp |
| urbs-imperium-inspector-light-1280.webp | docs/src/assets/axis/hd/urbs-imperium-inspector-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | no |
| theme-light-1280.webp | docs/src/assets/axis/hd/theme-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | no |
| theme-dark-1280.webp | docs/src/assets/axis/hd/theme-dark-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | no |
| doc-reader-light-1280.webp | docs/src/assets/axis/hd/doc-reader-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | same hash as doc-reader-arcane.webp |
| memory-light-1280.webp | docs/src/assets/axis/hd/memory-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | same hash as memory-arcane.webp |
| research-light-1280.webp | docs/src/assets/axis/hd/research-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | same hash as research-arcane.webp |
| discovery-light-1280.webp | docs/src/assets/axis/hd/discovery-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | same hash as discovery-arcane.webp |
| cv-flywheel-before-light-1280.webp | docs/src/assets/axis/hd/cv-flywheel-before-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | no |
| cv-flywheel-after-light-1280.webp | docs/src/assets/axis/hd/cv-flywheel-after-light-1280.webp | 1280 | 800 | docs/src/how-to/how-to-axis-workbench.md | no |
| publications-arcane.webp | docs/src/assets/axis/publications-arcane.webp | 1280 | 800 | docs/src/how-to/how-to-scientia-publication.md<br>docs/src/tutorials/tut-deep-research-and-scientia.mdx | no |
| scientia-arcane.webp | docs/src/assets/axis/scientia-arcane.webp | 1280 | 800 | docs/src/how-to/how-to-scientia-publication.md<br>docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>docs/src/tutorials/tut-deep-research-and-scientia.mdx | no |
| vox_language_suite_tour.webp | docs/src/assets/vox_language_suite_tour.webp | 1280 | 800 | docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>README.md | no |
| vox-search-arcane.webp | docs/src/assets/axis/vox-search-arcane.webp | 1280 | 800 | docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | no |
| discovery-arcane.webp | docs/src/assets/axis/discovery-arcane.webp | 1280 | 800 | docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | same hash as discovery-light-1280.webp |
| urbs-civilization.webp | docs/src/assets/axis/urbs-civilization.webp | 1280 | 800 | docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md | same hash as urbs-civilization-light-1280.webp |
| research-arcane.webp | docs/src/assets/axis/research-arcane.webp | 1280 | 800 | docs/src/tutorials/tut-deep-research-and-scientia.mdx | same hash as research-light-1280.webp |
| research-slate.webp | docs/src/assets/axis/research-slate.webp | 1280 | 800 | docs/src/tutorials/tut-deep-research-and-scientia.mdx | no |
| doc-reader-arcane.webp | docs/src/assets/axis/doc-reader-arcane.webp | 1280 | 800 | docs/src/tutorials/tut-getting-started.md<br>docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | same hash as doc-reader-light-1280.webp |
| memory-arcane.webp | docs/src/assets/axis/memory-arcane.webp | 1280 | 800 | docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | same hash as memory-light-1280.webp |
| memory-slate.webp | docs/src/assets/axis/memory-slate.webp | 1280 | 800 | docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | no |
| doc-reader-slate.webp | docs/src/assets/axis/doc-reader-slate.webp | 1280 | 800 | docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx | no |
| vox_hero_banner.webp | docs/src/assets/vox_hero_banner.webp | 1376 | 459 | docs/src/index.mdx<br>docs/src/contributors/frontpage-editorial-style-2026.md<br>docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>README.md | no |
| axis-v4-chat-composer-concept.jpg | crates/vox-gui/ui/artifacts/cv-flywheel/concept-art-v4/axis-v4-chat-composer-concept.jpg | 1376 | 768 | docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md | no |
| axis-v4-workbench-concept.jpg | crates/vox-gui/ui/artifacts/cv-flywheel/concept-art-v4/axis-v4-workbench-concept.jpg | 1376 | 768 | docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md | no |
| marble-frieze-banner.jpg | crates/vox-gui/ui/public/assets/romanesque/marble-frieze-banner.jpg | 1376 | 768 | docs/src/architecture/romanesque-white-marble-pillars-animation-ui-spec-2026.md | no |
| white-marble-frieze-banner.jpg | crates/vox-gui/ui/public/assets/romanesque/white-marble-frieze-banner.jpg | 1376 | 768 | docs/src/architecture/romanesque-white-marble-pillars-animation-ui-spec-2026.md | no |
| overview.jpg | crates/vox-populi/assets/hub/overview.jpg | 1376 | 768 | docs/src/reference/mens-models.md | no |
| scientia-research-arxiv-flywheel.webp | docs/src/assets/axis/scientia-research-arxiv-flywheel.webp | 1400 | 875 | docs/src/tutorials/tut-deep-research-and-scientia.mdx<br>README.md | no |
| federated-kb-openwiki-arch.webp | docs/src/assets/axis/federated-kb-openwiki-arch.webp | 1400 | 875 | docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx<br>README.md | no |
| voxlang-frontpage-loadtime-before-after.webp | docs/src/assets/voxlang-frontpage-loadtime-before-after.webp | 1440 | 860 | docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md | no |
| chat-default-after.png | crates/vox-gui/ui/artifacts/cv-flywheel/chat-default-after.png | 1440 | 900 | docs/src/architecture/chat-default-surfaces-cv-code-audit-findings-2026.md | no |
| loquela-knobs-after.png | crates/vox-gui/ui/artifacts/cv-flywheel/loquela-knobs-after.png | 1440 | 900 | docs/src/architecture/chat-default-surfaces-cv-code-audit-findings-2026.md | no |
| chat-dock-multi-after.png | crates/vox-gui/ui/artifacts/cv-flywheel/chat-dock-multi-after.png | 1440 | 900 | docs/src/architecture/chat-default-surfaces-cv-code-audit-findings-2026.md | no |
| urbs-civilization-after.png | crates/vox-gui/ui/artifacts/cv-flywheel/urbs-civilization-after.png | 1440 | 900 | docs/src/architecture/urbs-visual-semiotics-and-architecture-blueprint.md<br>docs/src/architecture/urbs-photorealistic-edge-softening-and-cv-maximization-spec-2026.md | no |
| console-before.png | crates/vox-gui/ui/artifacts/cv-flywheel/surfaces/console-before.png | 1440 | 900 | docs/src/architecture/warp-roman-terminal-v75-research-2026.md | no |
| urbs-civilization.png | crates/vox-gui/assets/screens/urbs-civilization.png | 1440 | 900 | crates/vox-gui/README.md | no |
| urbs-imperium-inspector.png | crates/vox-gui/assets/screens/urbs-imperium-inspector.png | 1440 | 900 | crates/vox-gui/README.md | no |
| chat-multidock.png | crates/vox-gui/assets/screens/chat-multidock.png | 1440 | 900 | crates/vox-gui/README.md | no |
| harness.png | crates/vox-gui/assets/screens/harness.png | 1440 | 900 | crates/vox-gui/README.md | no |
| theme-arcane.png | crates/vox-gui/assets/screens/theme-arcane.png | 1440 | 900 | crates/vox-gui/README.md | no |
| theme-slate.png | crates/vox-gui/assets/screens/theme-slate.png | 1440 | 900 | crates/vox-gui/README.md | no |
| theme-glacier.png | crates/vox-gui/assets/screens/theme-glacier.png | 1440 | 900 | crates/vox-gui/README.md | no |
| theme-high-contrast.png | crates/vox-gui/assets/screens/theme-high-contrast.png | 1440 | 900 | crates/vox-gui/README.md | no |
| _command-palette.png | crates/vox-gui/assets/screens/_command-palette.png | 1440 | 900 | crates/vox-gui/README.md | no |
| _sidebar-wide.png | crates/vox-gui/assets/screens/_sidebar-wide.png | 1440 | 900 | crates/vox-gui/README.md | no |
| dashboard.png | crates/vox-gui/assets/screens/dashboard.png | 1440 | 900 | crates/vox-gui/README.md | no |
| chat.png | crates/vox-gui/assets/screens/chat.png | 1440 | 900 | crates/vox-gui/README.md | no |
| tasks.png | crates/vox-gui/assets/screens/tasks.png | 1440 | 900 | crates/vox-gui/README.md | no |
| sub-agents.png | crates/vox-gui/assets/screens/sub-agents.png | 1440 | 900 | crates/vox-gui/README.md | no |
| flow.png | crates/vox-gui/assets/screens/flow.png | 1440 | 900 | crates/vox-gui/README.md | no |
| mesh.png | crates/vox-gui/assets/screens/mesh.png | 1440 | 900 | crates/vox-gui/README.md | no |
| runs.png | crates/vox-gui/assets/screens/runs.png | 1440 | 900 | crates/vox-gui/README.md | no |
| needs-you.png | crates/vox-gui/assets/screens/needs-you.png | 1440 | 900 | crates/vox-gui/README.md | no |
| approvals.png | crates/vox-gui/assets/screens/approvals.png | 1440 | 900 | crates/vox-gui/README.md | no |
| policies.png | crates/vox-gui/assets/screens/policies.png | 1440 | 900 | crates/vox-gui/README.md | no |
| mercatus.png | crates/vox-gui/assets/screens/mercatus.png | 1440 | 900 | crates/vox-gui/README.md | no |
| gsd.png | crates/vox-gui/assets/screens/gsd.png | 1440 | 900 | crates/vox-gui/README.md | no |
| console.png | crates/vox-gui/assets/screens/console.png | 1440 | 900 | crates/vox-gui/README.md | no |
| catalog.png | crates/vox-gui/assets/screens/catalog.png | 1440 | 900 | crates/vox-gui/README.md | no |
| skills.png | crates/vox-gui/assets/screens/skills.png | 1440 | 900 | crates/vox-gui/README.md | no |
| harness-health.png | crates/vox-gui/assets/screens/harness-health.png | 1440 | 900 | crates/vox-gui/README.md | no |
| repository.png | crates/vox-gui/assets/screens/repository.png | 1440 | 900 | crates/vox-gui/README.md | no |
| browser.png | crates/vox-gui/assets/screens/browser.png | 1440 | 900 | crates/vox-gui/README.md | no |
| coderabbit.png | crates/vox-gui/assets/screens/coderabbit.png | 1440 | 900 | crates/vox-gui/README.md | no |
| vox-search.png | crates/vox-gui/assets/screens/vox-search.png | 1440 | 900 | crates/vox-gui/README.md | no |
| memory.png | crates/vox-gui/assets/screens/memory.png | 1440 | 900 | crates/vox-gui/README.md | no |
| activity.png | crates/vox-gui/assets/screens/activity.png | 1440 | 900 | crates/vox-gui/README.md | no |
| research.png | crates/vox-gui/assets/screens/research.png | 1440 | 900 | crates/vox-gui/README.md | no |
| scientia.png | crates/vox-gui/assets/screens/scientia.png | 1440 | 900 | crates/vox-gui/README.md | no |
| publications.png | crates/vox-gui/assets/screens/publications.png | 1440 | 900 | crates/vox-gui/README.md | no |
| mens.png | crates/vox-gui/assets/screens/mens.png | 1440 | 900 | crates/vox-gui/README.md | no |
| models.png | crates/vox-gui/assets/screens/models.png | 1440 | 900 | crates/vox-gui/README.md | no |
| populi.png | crates/vox-gui/assets/screens/populi.png | 1440 | 900 | crates/vox-gui/README.md | no |
| oratio.png | crates/vox-gui/assets/screens/oratio.png | 1440 | 900 | crates/vox-gui/README.md | no |
| settings.png | crates/vox-gui/assets/screens/settings.png | 1440 | 900 | crates/vox-gui/README.md | no |
| explorer.png | crates/vox-gui/assets/screens/explorer.png | 1440 | 900 | crates/vox-gui/README.md | no |
| gamify.png | crates/vox-gui/assets/screens/gamify.png | 1440 | 900 | crates/vox-gui/README.md | no |
| axis_dual_mode_architecture.webp | docs/src/assets/axis/axis_dual_mode_architecture.webp | 1600 | 760 | docs/src/how-to/how-to-axis-workbench.md<br>crates/vox-gui/README.md | 2 copies of filename |
| vox_two_lanes_architecture.webp | docs/src/assets/vox_two_lanes_architecture.webp | 1600 | 720 | docs/src/contributors/frontpage-editorial-style-2026.md<br>docs/src/architecture/voxlang-frontpage-perf-and-gui-tour-cv-ssot-2026.md<br>README.md | no |
| non-modal-doc-studio-formats.webp | docs/src/assets/axis/non-modal-doc-studio-formats.webp | 1600 | 900 | docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx<br>docs/src/reference/gui-navigation.md | no |
| axis_hero_banner.webp | crates/vox-gui/assets/diagrams/axis_hero_banner.webp | 1600 | 533 | crates/vox-gui/README.md | no |
| axis_five_lanes_diagram.webp | crates/vox-gui/assets/diagrams/axis_five_lanes_diagram.webp | 1600 | 900 | crates/vox-gui/README.md | 2 copies of filename |
| axis_trust_tiers_diagram.webp | crates/vox-gui/assets/diagrams/axis_trust_tiers_diagram.webp | 1600 | 760 | crates/vox-gui/README.md | no |
| one-file-three-layers.png | docs/src/assets/one-file-three-layers.png | 1776 | 896 | docs/src/tutorials/tut-getting-started.md | no |
| collaborative-task-list.png | docs/src/assets/collaborative-task-list.png | 1776 | 896 | docs/src/tutorials/tut-first-app.md | no |

## Classification for the drift check (D-04)
- **In scope (Axis screenshots):** everything under `docs/src/assets/axis/` except `*_architecture.webp` / `*-arch.webp` / `*flywheel.webp` diagrams, plus all `crates/vox-gui/assets/screens/*`, `crates/vox-gui/ui/artifacts/cv-flywheel/*` when referenced from docs, `axis_hero_tour.webp`, `vox_language_suite_tour.webp`, and the hero banner (D-05).
- **Out of scope:** diagrams (`assets/diagrams/*`, `*_architecture*`, `*_diagram*`), concept art (`concept-art-v4`, `romanesque/*`, `v61_concept_*`), mobile emulator proofs (`mobile-proof-2026/*`), decorative portraits/icons.

## Risks
- Animated 2560 hero tour may break the existing hero byte cap in `gui_tour_parity.rs` — measure, raise cap only with recorded number.
- Capturing 22 more surfaces with mock IPC: some views (populi, oratio, mercatus) may render empty states; the spec must seed via `installTauriMockRich` and the CV audit (axe=0, overflow=0) must hold.
- Deleting `crates/vox-gui/assets/screens` touches `../vox-axis` mirror expectations (phase 644); kept out of scope (D-09) but note in SUMMARY.
