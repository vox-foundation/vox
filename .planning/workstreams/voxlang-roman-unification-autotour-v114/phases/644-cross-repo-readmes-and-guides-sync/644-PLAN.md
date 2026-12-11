# Phase 644: Cross-Repo READMEs, Flagship Tutorials & How-To Guide Deep Synchronization — Execution Plan

**Workstream:** `voxlang-roman-unification-autotour-v114`
**Requirements:** `UNIFY-03`, `UNIFY-04`, `UNIFY-05`, `CODEX-05`
**Coordinated Frontpage Scope (Phase 643 Wave 2):** `TOUR-01`, `TOUR-02`, `TOUR-04`, `CODEX-01`, `CODEX-03`, `CODEX-04`

## Steps

1. **Frontpage Narrative Unification & `SINGLE-DEMO-01` Deduplication (`docs/src/index.mdx`):**
   - Import `VoxPlayground`, `VoxGuiTourCarousel`, `VoxCvBeforeAfterLoupe`, `VoxInsideCodex`, and `ThemedPictures` under valid YAML frontmatter (`sort_order: 0`, `category: "Getting Started"`, `status: "current"`, `training_eligible: true`, `vox_hero_banner.webp` preload; no manual `last_updated`).
   - Preserve `"## Three ways in"` with `"1 minute:"`, `"5 minutes:"`, and `"15 minutes:"` entry tablets and 3 single-row hero CTAs (`<= 22` characters each) without repeating multi-target fan-out claims.
   - Establish `<VoxPlayground />` under `## What the compiler produces` (with a direct Markdown `<p>` intro for `reader-layout.spec.ts`) as the sole demonstration of multi-target compilation (`SINGLE-DEMO-01`), removing `## Why Vox`, `{/* SYNC-FROM-README: why_vox */}`, and `schema-fragmentation.webp`.
   - Group `<VoxGuiTourCarousel />` and `<a id="in-chat-visual-self-repair"></a>` + `<VoxCvBeforeAfterLoupe />` inside `<div class="vox-axis-showcase-suite">` under `## Vox Axis, the desktop app`, followed by `<a id="what-is-inside"></a>` `## What is inside` mounting `<VoxInsideCodex />`.
   - Present the `82.0% vs. 68.0%` (`N = 100`, McNemar `p = 0.0031`) benchmark once with methodology caveats, honest `Working`/`Prototype` `<details class="vox-details-card">` drawers (`VoxDb v100`, `VOX_REPO_ROOT` caveat), 4-repo summary, and a standard Markdown `[Label](/route/)` Diátaxis link table (`0` `docs_orphan_pages`).

2. **Root & Satellite Repository README Unification (`README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`):**
   - Remove `<!-- ANCHOR: why_vox -->` and `schema-fragmentation.webp` from `README.md` so `## Code & Execution Lanes` (`vox_two_lanes_architecture.webp`) is the single projection diagram; re-author `## Why Vox` around closed-loop verification across compiler, capability sandbox, signed harness, quarantined HippoRAG KB, and local pure-Rust QLoRA.
   - Surface all 6 deep capability pillars (`134` Cargo crates + `8` runtime skill packages across `L0–L5`, `1,444` ops / `424` MCP tools, `VoxDb v100`, `@pure`/`@uses` → Tauri 2 ACLs, `--caps` + counting allocator, `Option`/`Result`/phantom `Id[T]`, `-63.7%` `Syntax-K`, 35-check VUV v2, `vox import-ui`/`import-types`, 57-rule ISO EBNF/`XGrammar-2`, `202` `VoxDiagram` SVGs, `VoxDbTracker` ordinal replay, `#seq` + `traceparent` Concilium & Iroh QUIC Populi, `ADR-025` hopper leases, `ADR-029` `BLAKE3` receipts, 3-breakpoint KV caching, 3-layer HippoRAG PageRank/Leiden KB + 4 fail-closed trust tiers + 7-language `vox graph` + 2-tier AST self-healing OpenWiki, Socrates 3-tier NLI → 7-stage `arXiv.org` `.tar.gz`, pure-Rust Candle QLoRA `0.8B–27B` + 64-perm Tabulation MinHash + `W-BFD` + 16-suite `HeldoutFirewall` + McNemar `p = 0.0031` + `oMLX` `1.56×` prefix-KV speedup, Polars/Arrow `std.frame`, sub-ms 5-shell `OSC 633` PTY `!nu`, multi-account `Clavis` + `vox-crypto`).
   - Restore literal `vox commands --recommended` inside `## The CLI` (`validators.rs:193`), eliminate all raw backticks inside HTML blocks (`<code>` only), qualify all spoke IDs (`spoke:vox-lang` / `--spoke=vox-lang`), and synchronize `crates/vox-gui/README.md` and `docs-astro/README.md` (`<VoxInsideCodex />`, `BLAKE3` `tour-manifest.v1.json`, `why_vox` clone retirement).

3. **Editorial Governance, How-To Guides & Tutorial Sync (`frontpage-editorial-style-2026.md`, `how-to-axis-workbench.md`, `how-to-author-views.md`, `tut-ui-integration.md`):**
   - Update `docs/src/contributors/frontpage-editorial-style-2026.md` to codify `SINGLE-DEMO-01`, the retirement of the `why_vox` frontpage clone lock, the `<VoxInsideCodex />` 6-pillar structure, and `COPY-GATE-v114`.
   - Update `docs/src/how-to/how-to-axis-workbench.md` with HD `/assets/axis/hd/*-1280.webp` captures, `MENS & oMLX` local serving + `spoke-scope-policy.v1.yaml`, the `BLAKE3` live-GUI auto-tour pipeline (`tour-manifest.v1.json`), and authentic live `#view=harness-health` Pass-1 → Pass-2 Stage-1 CV repair.
   - Update `docs/src/how-to/how-to-author-views.md` and `docs/src/tutorials/tut-ui-integration.md` to cross-link the 6 Codex pillars, demonstrate `@uses` → Tauri 2 capability ACL projection + Svelte 5 runes, remove promotional wording (`Turnkey`), and ensure every fenced `vox` block compiles cleanly.

4. **Verification & Summary (`644-SUMMARY.md`):**
   - Compile `README.md`'s `.vox` snippet via `cargo run -p vox-cli -- check` on the scratch file, run scoped `vox-doc-pipeline --lint-only`, `vox ci readme-assets`, `vox ci command-compliance`, `docs_production_audit_e2e`, and mechanical `COPY-GATE-v114` / backtick / `vox-lang` checks, and record raw verification outputs in `644-SUMMARY.md`.
