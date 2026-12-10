---
phase: 645-adversarial-cv-editorial-audit-and-live-deploy
plan: 01
type: execute
wave: 3
depends_on:
  - 640-01
  - 641-01
  - 642-01
  - 643-01
  - 644-01
files_modified:
  - docs-astro/src/data/inside-codex.ts
  - docs-astro/src/data/playground/presets.json
  - docs-astro/src/data/playground/vuv/source.vox
  - docs-astro/src/data/playground/vuv/ui.tsx
  - docs-astro/src/data/playground/vuv/client.ts
  - docs-astro/src/data/playground/vuv/rust.rs
  - docs-astro/src/data/playground/vuv/runtime.txt
  - docs-astro/src/data/playground/vuv/contract.json
  - docs-astro/src/components/SiteTitle.astro
  - docs-astro/src/components/VoxPlayground.astro
  - docs-astro/src/components/VoxInsideCodex.astro
  - docs-astro/src/components/VoxCvBeforeAfterLoupe.astro
  - docs-astro/src/styles/reader-layout.css
  - docs-astro/scripts/encode-axis-tour.mjs
  - crates/vox-cli-ci/src/gui_tour_parity.rs
  - scripts/docs/refresh-axis-tour.vox
  - .github/workflows/docs-deploy.yml
  - README.md
  - crates/vox-gui/README.md
  - docs-astro/README.md
  - docs/src/index.mdx
  - docs/src/how-to/how-to-axis-workbench.md
  - docs/src/how-to/how-to-author-views.md
  - docs/src/tutorials/tut-ui-integration.md
  - docs/src/architecture/vox-vs-ts-empirical-benchmark-2026.md
  - contracts/orchestration/model-pins.v1.yaml
  - contracts/orchestration/model-defaults.v1.yaml
  - contracts/orchestration/model-routing.v1.yaml
  - contracts/orchestration/model-catalog.bootstrap.v1.json
  - contracts/orchestration/platform-ssot.v1.yaml
  - crates/vox-config/src/model_routing.rs
  - crates/vox-orchestrator/src/models/family.rs
  - crates/vox-orchestrator/src/models/scoring.rs
  - crates/vox-orchestrator/src/models/ranking.rs
  - crates/vox-orchestrator/src/models/select.rs
autonomous: true
requirements:
  - AUDIT-01
  - AUDIT-02
  - AUDIT-03
  - AUDIT-04
  - AUDIT-05
must_haves:
  truths:
    - "Three independent adversarial critics (Editorial/Deduplication, Systems PL & Model-Routing, Multimodal VLM Roman CV) audit all written copy, code, contracts, and rendered visuals, and every BLOCKER and MAJOR finding is remediated and re-verified."
    - "All 19 Playwright tests pass (`10 Mbps` WAN `LCP <= 350 ms`, `CLS === 0`, `eagerImageBytes <= 122,880 B`, WCAG `>= 4.5:1` contrast, `<= 2px` alignment, zero raw backticks, `SINGLE-DEMO-01`, `COPY-GATE-v114`)."
    - "Zero retired model mappings remain in active routing, `PENDING_14B_14C = &[]`, `Degraded` operational endpoints cannot supersede healthy `Operational` endpoints, `version_tuple` ignores snapshot dates and parameter-size tokens, and `vox ci model-routing-check` + `vox ci gui-tour-parity --check` pass."
    - "Clean `origin/main` strata transplant ships via green CI merge and live `https://voxlang.org/` deployment verification."
---

# Phase 645 Plan: Adversarial Editorial, Systems-PL & Multimodal VLM Audits + Live Deployment

## Objective
Run three independent adversarial audits across prose/deduplication (`AUDIT-01`), `.vox`/compiler/auto-tour/model-routing technical accuracy (`AUDIT-02`), and multimodal Roman Polychrome + live-GUI visual quality (`AUDIT-03`), close every `BLOCKER` and `MAJOR` finding to convergence, and ship onto `origin/main` through green CI and live `https://voxlang.org/` smoke verification (`AUDIT-04`, `AUDIT-05`).

## Tasks
1. **Task 1 (`AUDIT-01`, `AUDIT-03`)**: Execute and remediate Adversarial Editorial/Deduplication Critic (`a5268711`) and Multimodal VLM Roman Visual Critic (`4466df01`).
2. **Task 2 (`AUDIT-02` + Mandate B)**: Execute and remediate Systems PL, Auto-Tour & Model-Routing Critic (`6b6514e2`) across `inside-codex.ts`, `gui_tour_parity.rs`, `encode-axis-tour.mjs`, `docs-deploy.yml`, `vox-config`, and `vox-orchestrator`.
3. **Task 3 (`AUDIT-04`, `AUDIT-05`)**: Verify full local gate suite (`19/19` Playwright, `gui-tour-parity --check`, `model-routing-check`, `doctest-md --strict`, `vox-doc-pipeline --lint-only`, Rust unit/integration suites) and execute clean `origin/main` transplant PR + live `https://voxlang.org/` verification.
