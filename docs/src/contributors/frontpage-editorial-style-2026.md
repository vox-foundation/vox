---
title: "Frontpage and README Editorial Style (2026)"
description: "Writing register, SINGLE-DEMO-01 deduplication contract, COPY-GATE-v114 anti-slop rubric, and the README-versus-frontpage split for voxlang.org and the 3 public repositories."
category: "Contributors"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---

# Frontpage and README Editorial Style (2026)

<!-- kb:summary -->
Defines the writing register, Single-Demonstration Contract (`SINGLE-DEMO-01`), banned wording rubric (`COPY-GATE-v114`), and surface ownership split between `voxlang.org` (`docs/src/index.mdx`) and the three public repository READMEs (`README.md`, `crates/vox-gui/README.md`, and `docs-astro/README.md`). Enforces third-person news-report prose, strict four-grade maturity labels (`Working`, `Prototype`, `Research`, `Not started`), retirement of the legacy `why_vox` frontpage clone lock, and `BLAKE3`-verified authentic Playwright captures.
<!-- /kb:summary -->

## Register

Write like a careful news report about the system.

- State what a mechanism does, why it avoids a specific failure mode, and what operational constraint applies today. Keep those three statements distinct.
- Prefer a reproducible count or contract link to an adjective. When a figure comes from an author-run benchmark, name the task count, test statistic, and distribution limit next to the claim.
- Use third person, present tense, and concrete subject-verb-object sentences (`<= 24` words median sentence length). Gloss internal domain names on first mention.
- Use strictly four maturity grades across all status tables: `Working`, `Prototype`, `Research`, and `Not started`. Never use `Stable`, `Production`, `GA`, or `Complete` as a maturity grade.
- Cap punctuation noise to at most **1 em-dash (`—`) per paragraph or card** (`<= 8` across rendered frontpage prose), zero raw emojis, and zero bracketed button labels.

## Single-Demonstration Contract (`SINGLE-DEMO-01`) and `why_vox` Clone Retirement

Each flagship concept has one canonical home per surface:

1. **Multi-target compiler projection is demonstrated once on `voxlang.org` `/`:**
   - `<VoxPlayground />` under `## What the compiler produces` (`#try-it`) is the sole frontpage demonstration of compiling one `.vox` declaration across runtime evaluation, SQLite/Turso DDL, Rust/Axum or Tauri 2 IPC, Svelte 5 runes or React 19 UI, TypeScript client bindings, and signed MCP tool schemas.
   - Milestone `v11.4` retires the legacy `why_vox` 1:1 frontpage sync lock (`SYNCED_BLOCKS = &[]` in `crates/vox-doc-pipeline/src/pipeline/lint.rs`) and removes `## Why Vox` and `schema-fragmentation.webp` from `docs/src/index.mdx`.
   - Because GitHub Markdown cannot mount Astro islands, `README.md` demonstrates execution and projection once in `## Code & Execution Lanes` (`vox_two_lanes_architecture.webp`), while `README.md`'s `## Why Vox` explains why the verification language, capability sandbox, signed multi-agent harness, quarantined 3-layer HippoRAG KB, and local pure-Rust QLoRA trainer operate in one closed loop (without a second projection diagram).
2. **Central desktop tour & live CV repair (`## Vox Axis, the desktop app`):**
   - `<VoxGuiTourCarousel />` (collapsed single `<= 190`-char architectural caption + metadata/CLI/`BLAKE3` pill bar) and `<VoxCvBeforeAfterLoupe />` (`#in-chat-visual-self-repair`) share one Roman frame directly beneath `<VoxPlayground />`.
3. **Six-pillar deep subsystem breadth (`## What is inside`):**
   - `<VoxInsideCodex />` replaces the retired 12-tab `<VoxSubsystemsCarousel />` with a 2×3 Classical Roman Domain Tablet Bento (`I`–`VI`) driving a shared Obsidian Basalt Scriptorium Proof Well across Vox's `134` Cargo crates and `8` runtime skill packages without re-pitching multi-target CRUD projection.
4. **Empirical benchmark (`82.0% vs. 68.0%`, `N = 100`, McNemar `p = 0.0031`):**
   - Stated **once** on `/` in `## Empirical benchmark, tradeoffs & documentation` (and at most twice in `README.md`) with its author-run single-suite caveat and methodology link (`/architecture/vox-vs-ts-empirical-benchmark-2026/`).

## Wording and formatting gates (`COPY-GATE-v114`)

1. **Banned promotional and AI-slop lexicon (`0` matches in `suite-portal-showcase.spec.ts`):**
   Do not use: `revolutionary`, `seamless`, `seamlessly`, `blazing`, `blazingly`, `cutting-edge`, `game-changing`, `supercharge`, `unlock`, `effortless`, `effortlessly`, `next-generation`, `next-gen`, `world-class`, `best-in-class`, `magical`, `turnkey`, `zero drift`, `zero-drift`, `10x`, `unleash`, `empower`, `elevate`, `streamline`, `paradigm shift`, `battle-tested`, `production-ready`, `enterprise-grade`, `industrial-strength`, `bulletproof`, `future-proof`, `hyperscale`, `synergy`, `holistic`, `delve`, `tapestry`, `testament to`, rhetorical `"it's not just ... it's"`, or bare `"100%"` guarantees outside measured pass ratios (such as `48/48` or `12/12`).
2. **Zero raw backticks (`rawBacktickCount === 0`):**
   CommonMark and MDX do not parse inline backticks inside raw HTML (`<div align="center">`, `<p>`, `<details>`, or JSX tags). Always use `<code>...</code>` inside HTML/JSX blocks, and render carousel slide strings through an inline `<code>` tokenizer rather than raw `textContent`.
3. **Qualified MENS spoke identifiers (`vox audit docs --check-drift`):**
   Because **vox-lang** is registered as a retired crate alias for `vox-compiler` (`RETIRED_CRATE_REPLACEMENTS`), never wrap the bare spoke name in backticks when referring to the active MENS training spoke; always qualify it inside the code span as `` `spoke:vox-lang` `` or `` `--spoke=vox-lang` ``.
4. **Standard Markdown links in the Diátaxis footer (`docs_orphan_pages`):**
   `build_inbound_link_graph` indexes standard Markdown `[Label](/route/)` links and ignores raw HTML `<a>` JSX anchor tags. Always keep the frontpage Diátaxis directory in standard Markdown table syntax.

## Which page owns what

| Content | Frontpage (`docs/src/index.mdx`) | Core README (`README.md`) | Satellite READMEs (`vox-gui`, `docs-astro`) |
| :--- | :--- | :--- | :--- |
| **Audience** | Visitor evaluating the language, compiler output, and workbench | Contributor building, auditing, or extending the Cargo workspace | Operator of **Vox Axis** or maintainer of **`voxlang.org`** |
| **Owns** | Hero, `## Three ways in` (`1 minute:` / `5 minutes:` / `15 minutes:`), `<VoxPlayground />`, `<VoxGuiTourCarousel />` + `<VoxCvBeforeAfterLoupe />`, `<VoxInsideCodex />`, single benchmark citation, compact tradeoffs/status drawers, Diátaxis Markdown link map | Closed-loop `## Why Vox` thesis, `## Code & Execution Lanes` (`vox_two_lanes_architecture.webp`), 6-pillar architecture table, 60-row status matrix, changelog, `## The CLI` (`vox commands --recommended`), Cargo install steps, academic references | `crates/vox-gui/README.md`: all 33 `SURFACE_REGISTRY` views & dual transport; `docs-astro/README.md`: Astro/Starlight pipeline, `BLAKE3` auto-tour, and `eval.voxlang.org` |
| **Excludes** | `## Why Vox` clone, `schema-fragmentation.webp`, animated `.webp` loops, 60-row matrix, changelog | Second projection diagram (`schema-fragmentation.webp`), interactive Astro islands | Language grammar tables, 60-row compiler status matrix, duplicate tour animations |

## Graphics and Live-GUI Provenance

- Every GUI screenshot and Pass-1 / Pass-2 CV comparison on `voxlang.org` must render from the live `crates/vox-gui/ui` application via Playwright (`frontpage-tour-capture.spec.ts` at `2880×1800` physical pixels, Sharp-encoded to `1280w` and `2560w` Light & Dark `.webp` files and `BLAKE3`-verified against `docs-astro/src/data/tour-manifest.v1.json`). Synthetic HTML mockups are forbidden.
- Never embed `.svg`, `<source>`, or `srcset` attributes in `README.md` or raw `docs/src/index.mdx` (`vox ci readme-assets`).
- Keep above-the-fold eager image transfer on `/` (the hero is live HTML now, so only `nathaniel_hawthorne_bust.webp`) within the `<= 120 KiB` WAN budget (`<= 85 KiB` target, `CLS === 0`, `LCP <= 350 ms` at `10 Mbps`), and disclose whenever workbench captures display seeded harness data.
