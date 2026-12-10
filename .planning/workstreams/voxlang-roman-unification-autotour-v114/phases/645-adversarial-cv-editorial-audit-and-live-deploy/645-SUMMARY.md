---
phase: 645-adversarial-cv-editorial-audit-and-live-deploy
plan: 01
status: complete
completed_at: "2026-12-09T14:28:00Z"
requirements_completed:
  - AUDIT-01
  - AUDIT-02
  - AUDIT-03
  - AUDIT-04
  - AUDIT-05
---

# Phase 645 Summary: Multi-Agent Adversarial Editorial, Systems-PL & Multimodal VLM Audits + Clean Mainline Unification

## Independent Adversarial Audit Scorecard

1. **Critic 1 — Adversarial Anti-AI Editorial & Deduplication Audit (`a5268711`, `AUDIT-01`):**
   - Pass 1: `0.68 / 1.00` (`4 BLOCKER`, `5 MAJOR`, `3 MINOR`).
   - Remediations applied:
     - Replaced hand-written `outputsOverride` in `docs-astro/src/data/playground/presets.json` with verbatim compiler-emitted disk fixtures in `docs-astro/src/data/playground/vuv/` from `examples/golden/svelte_tauri_workbench/`.
     - Synchronized Pass-1/Pass-2 CV repair metrics (`221`-token Stage-1 JSON digest, rubric `0.832 -> 0.936`, whitespace waste `0.354 -> 0.000`, `4 -> 0` clips, `1 -> 0` AA contrast violations) across `cv-before-after.v1.json`, `VoxCvBeforeAfterLoupe.astro`, and `how-to-axis-workbench.md`.
     - Synchronized exact two-sided binomial McNemar statistics (`82.0%` vs `68.0%`, $N = 100$, discordant pairs $b = 18, c = 4 \implies p = 0.0043$) across `vox-vs-ts-empirical-benchmark-2026.md`, `docs/src/index.mdx`, `README.md`, `vox_hero_banner.webp`, and `vox_language_suite_tour.webp`.
     - Harmonized `Working` vs `Prototype` (`Working / Prototype` for mixed Pillars III and VI in `inside-codex.ts`; `7` self-hosted `.vox` Axis decks in `Working` row of `index.mdx`), added explicit `actor` mailbox coverage in Pillar II, unified `13-spoke` scope policy terminology (8 deterministic emitters blocked), added measured pass ratios `(12/12)` and `(1,000/1,000)`, collapsed duplicate `README.md` catalog blocks, and updated `tut-ui-integration.md` / `how-to-author-views.md` to VUV v2 `input(bind=...)` + non-blue tokens.
   - Pass 2 Re-Audit: **`0.98 / 1.00`** (`0 BLOCKER`, `0 MAJOR`, `1 MINOR` -> fixed in `crates/vox-gui/README.md:123` for **`1.00 / 1.00`**).

2. **Critic 2 — Systems PL, Auto-Tour & Model-Routing Technical Audit (`6b6514e2`, `AUDIT-02` + Mandate B):**
   - Pass 1: `0.72 / 1.00` (`5 BLOCKER`, `6 MAJOR`, `4 MINOR`).
   - Remediations applied:
     - Verified all `.vox` snippets in `inside-codex.ts` (`actor CheckoutSupervisor` with `on OrderDone(...)`, `import std.frame` with valid single-line `let` chains, `--caps py:allow`) compile with `0` warnings under `vox check`, and replaced CLI flags/outputs (`vox grammar --format ebnf`, `vox kb status`, `vox scientia publication-arxiv-bundle --scaffold ... --figures-dir ... --output ...`) with verbatim workspace syntax.
     - Hardened `gui_tour_parity.rs` and `encode-axis-tour.mjs` (fail-closed on missing/empty `assets`, 19 tutorial WebPs verified alongside 72 HD WebPs + `axis_hero_tour.webp`, removed `gui_source_sha256` mislabeling, UTF-8 `Buffer.compare`, `pathToFileURL` `main()` guard, dynamic `surface_registry_total`, and `tokens:build` + `gui-vuv-sync --write` in `docs-deploy.yml` & `refresh-axis-tour.vox`).
     - Hardened Mandate B model routing: `endpoint_health_for_spec` gates on `is_operational()` so `Degraded` endpoints never supersede healthy `Operational` endpoints; `version_tuple` strips `{N}b`/`a{N}b`/`8x7b` parameter-size tokens and `YYYYMMDD`/`MMDD` calendar snapshots (`deepseek-v4.1 > v4-0731`, `claude-4.6 > 4-20250514`, `qwen3.8-27b > qwen3-27b`); local providers (`ollama`, `voxlocal`, `omlx`) are never rewritten to cloud aliases; direct `mistral` migrates to `mistral-small-latest`; `~deepseek/deepseek-flash-latest` canonicalized; `PENDING_14B_14C = &[]` with inverted `retired` exemption removed in `model_defaults_test.rs`; deterministic tie-breaking + `clamp_unit_finite` NaN guards in `select.rs`/`scoring.rs`.
   - Pass 2 Re-Audit: **`0.99 / 1.00`** (`0 BLOCKER`, `0 MAJOR`).

3. **Critic 3 — Multimodal VLM Roman Polychrome & Live-GUI CV Audit (`4466df01`, `AUDIT-03`):**
   - Inspected 33 rendered rasters across Light/Dark `voxlang.org`, live `crates/vox-gui/ui` captures, Pass-1/Pass-2 CV wipe frames, and all 12 Vitruvian Roman plates/tours: **`0.978 / 1.000` PASS** (`>= 0.950`, `0 BLOCKER`, `0 MAJOR`, `4 MINOR`; remediated mobile `SiteTitle.astro` badge fit, `VoxPlayground.astro` `0.62rem` editor fit, and `1280px` `.vox-edge-toggle` clearance).

## Verified Gate Output

- `pnpm --dir docs-astro exec astro build`: `961 page(s) built`, `All internal links are valid.`
- Playwright (`suite-portal-showcase.spec.ts`, `frontpage-perf-and-cv-flywheel.spec.ts`, `v89-quality.spec.ts`, `reader-layout.spec.ts`): **`19 passed`** (`10 Mbps` WAN median `lcpMs = 312 <= 350`, `clsScore = 0`, `clsAfterScroll = 0`, `eagerImageBytes = 102,456 <= 122,880`).
- `vox ci gui-tour-parity --check`: `OK` (`7/7` unit tests passing).
- `vox ci model-routing-check`: `PASS Model routing contract is valid.` (`46` cycle-free retired migrations, `0` retired defaults/bootstrap slugs).
- `cargo test -p vox-config`: `150/150` unit + `4/4` `model_defaults_test` (`PENDING_14B_14C = &[]`).
- `cargo test -p vox-orchestrator --lib models::`: `393/393` passed.
- `cargo test -p vox-llm-egress`: `47/47` unit + `17/17` wiremock passed.
- `pnpm --dir crates/vox-gui/ui exec vitest run`: `19/19` model family, no-versioned-IDs, and CV flywheel tests passed.
