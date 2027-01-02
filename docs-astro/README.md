<!--
  README-SYNC-MAP (Satellite Maintainer Contract — vox-foundation/voxlang.org):
  1. Separation of Concerns:
     - `vox-foundation/voxlang.org` (this file, mirrored at `vox/docs-astro/README.md`) owns ONLY the
       public Astro 7.4 + Starlight 0.42 documentation engine, Classical Roman Polychrome theme & self-hosted fonts,
       `vox-doc-pipeline` verification gates, `<VoxPlayground />` (`SINGLE-DEMO-01`), the BLAKE3-verified VoxAxis auto-tour
       (`tour-manifest.v1.json`) & live CV Before/After loupe, `<VoxInsideCodex />`, `/voxup` bootstrap scripts,
       and the Coolify `eval.voxlang.org/v1/eval` deterministic sandbox.
     - Language grammar, compiler internals, and the 60-row status matrix live in `vox-foundation/vox/README.md`.
     - The 33-view Tauri 2 desktop workbench lives in `vox-foundation/vox-axis/README.md`.
  2. Mirror Parity:
     - Keep `voxlang.org/README.md`, `voxlang.org/docs-astro/README.md`, and `vox/docs-astro/README.md` byte-identical.
  3. Anti-Rot Rules:
     - Never hardcode machine-local paths (`/Users/...`); use `${VOX_ROOT:-../vox}`.
     - Never hand-copy CLI or MCP tables (`*.generated.md` emit from Rust clap & YAML contracts).
-->
<div align="center">
  <img src="assets/diagrams/voxlang_hero_banner.webp" alt="voxlang.org: Classical Roman Polychrome Documentation Engine, BLAKE3-Verified VoxAxis Auto-Tour & CV Wipe Loupe, 6-Pillar Roman Codex, and Deterministic /v1/eval Sandbox" width="100%" />

  <p>
    <strong>Compiler-checked documentation engine, dynamic VoxAxis auto-tour showcase, and deterministic eval sandbox for Vox</strong><br />
    <em>Astro 7.4 + Starlight 0.42 · Classical Roman Polychrome (<code>Cinzel</code> &amp; <code>EB Garamond</code>) · Executable <code>.vox</code> doctests (<code>vox-doc-pipeline</code>) · <code>BLAKE3</code> GUI auto-tour &amp; live CV wipe loupe · 6-pillar <code>&lt;VoxInsideCodex /&gt;</code> · Coolify <code>eval.voxlang.org/v1/eval</code></em>
  </p>

  <p>
    <sub>Led by <strong>Bertrand Reyna-Brainerd</strong> · Stewarded by the <strong>Vox Foundation</strong> (in formation) · Apache-2.0 · <strong>Pre-1.0 Research Prototype (<code>v0.6.0</code> Workspace)</strong></sub>
  </p>

  <p>
    <a href="https://voxlang.org"><strong>voxlang.org</strong></a> &nbsp;·&nbsp;
    <a href="https://eval.voxlang.org/health"><strong>eval.voxlang.org</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/vox-foundation/vox"><strong>vox-foundation/vox (Compiler)</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/vox-foundation/vox-axis"><strong>vox-foundation/vox-axis (Desktop GUI)</strong></a> &nbsp;·&nbsp;
    <a href="https://huggingface.co/vox-foundation/vox-mens-index"><strong>Vox Mens (Hugging Face)</strong></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/status-research%20prototype-red?style=flat-square" alt="Status: research prototype" />&nbsp;
    <a href="https://github.com/vox-foundation/voxlang.org/commits/main"><img src="https://img.shields.io/github/last-commit/vox-foundation/voxlang.org?style=flat-square&label=updated" alt="Last Updated" /></a>&nbsp;
    <a href="https://github.com/vox-foundation/voxlang.org/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-green?style=flat-square" alt="License" /></a>
  </p>
</div>

> [!WARNING]
> **Last reviewed: 2026-12-09 (`v11.4` / `0.6.0` workspace).** Every page under [`docs/src/`](https://github.com/vox-foundation/vox/tree/main/docs/src) clears `vox-doc-pipeline` before Astro 7.4.5 + Starlight 0.42.9 deploys static assets to **Cloudflare Pages** (`voxlang.org`). Pushes touching `crates/vox-gui/**` recompute `BLAKE3` source and frame digests in `.github/workflows/docs-deploy.yml` so the frontpage **Vox Axis** tour and **live `#view=harness-health` Pass-1/Pass-2 CV wipe loupe** never drift behind workbench source.

---

## Five-Stop Publishing & Auto-Tour Walkthrough (33.5s Loop · 6.5s–7.5s per Stop)

<div align="center">
  <img src="assets/tours/voxlang_site_tour.webp" alt="Five-stop paced tour of voxlang.org (6.5s per stop): (1) vox-doc-pipeline doctest and W3C SKOS gate, (2) 6-target compiler inspector and /v1/eval sandbox, (3) BLAKE3-verified VoxAxis auto-tour, (4) Live CV Before/After wipe loupe and 6-pillar VoxInsideCodex, and (5) Sub-350ms WAN load budget and Playwright WCAG AA gate" width="94%" />
  <p>
    <em>Five paced stops (<code>6.5s–7.5s</code> per stop): Doctest &amp; SKOS Gate → Compiler Inspector &amp; <code>/v1/eval</code> → <code>BLAKE3</code> VoxAxis Auto-Tour → Live CV Wipe Loupe &amp; <code>&lt;VoxInsideCodex /&gt;</code> → Sub-350ms WAN &amp; WCAG AA Gates.</em>
  </p>
</div>

---

## Architecture & Subsystem Roles

<div align="center">
  <img src="assets/diagrams/voxlang_pipeline_diagram.webp" alt="End-to-end voxlang.org pipeline from docs/src and crates/vox-gui through vox-doc-pipeline and Playwright tour capture to Astro Starlight, Cloudflare Pages, and Coolify eval.voxlang.org" width="92%" />
</div>

| Subsystem | How It Prevents Documentation & Showcase Drift | Key Files & CI Gates |
|:---|:---|:---|
| **1. `vox-doc-pipeline` Gate** | Compiles every fenced ```` ```vox ```` block with `vox check` (rejecting `// vox:skip` on reader tutorials), validates Diátaxis[^1] + W3C SKOS `topic`/`domain` prefLabels[^2] + 40–120 word Nanopublication `kb:summary` blocks[^3], and enforces `SINGLE-DEMO-01` frontpage deduplication (`SYNCED_BLOCKS = &[]`, retiring the legacy `why_vox` clone lock). | `crates/vox-doc-pipeline/`, `kb-taxonomy.v1.yaml`, `kb-facet-backlog.v1.yaml` |
| **2. `BLAKE3` Live-GUI Auto-Tour & CV Wipe Loupe** | Hashes `crates/vox-gui/{ui/src,vox_src}/**` and per-frame WebP outputs into `tour-manifest.v1.json` (`10` frontpage tour stops + `6` extra showcase views = `16` captured views × Light/Dark = `32` `.webp` pairs), renders collapsed single-caption `1280w`/`2560w` captures in `<VoxGuiTourCarousel />` (`rawBacktickCount === 0`), and pairs seeded `#view=harness-health` Pass-1 vs. Pass-2 frames (`221`-token Stage-1 repair digest) in `<VoxCvBeforeAfterLoupe />`. | `src/components/{VoxCarousel,VoxGuiTourCarousel,VoxCvBeforeAfterLoupe}.astro`, `src/data/{tour-manifest,cv-before-after}.v1.json`, `.github/workflows/docs-deploy.yml` |
| **3. `<VoxPlayground />` (`SINGLE-DEMO-01`) & `<VoxInsideCodex />`** | `<VoxPlayground />` serves as the sole frontpage demonstration of single-source multi-target projection (unified React 19 + Signals `--target=web`, WASM compute, TursoDB, Axum, and Tauri 2) backed by stateless `POST https://eval.voxlang.org/v1/eval` (`vox run --interp --caps deterministic`)[^4], while `<VoxInsideCodex />` presents Vox's 6 deep pillars (`134` Cargo crates + `6` skill packages) in a 2×3 Roman Bento Grid + shared Obsidian Basalt Scriptorium Proof Well. | `src/components/{VoxPlayground,VoxInsideCodex}.astro`, `vox-eval.compose.yml`, `vox ci coolify-eval` |
| **4. Classical Roman Polychrome, Astro 7.4 & Edge Gates** | Self-hosts `Cinzel-SemiBold.woff2` (`24 KiB`) & `EBGaramond-Italic.woff2` (`18 KiB`) across Imperial Carrara (`light`) and Obsidian Basalt (`dark`) tokens, pre-renders `202` `VoxDiagram` SVGs, publishes [`/.well-known/llms.txt`](https://voxlang.org/.well-known/llms.txt)[^5] & `/voxup`, and gates merges on `10 Mbps` WAN `LCP <= 350 ms`, `CLS === 0`, `<= 120 KiB` eager images, WCAG `>= 4.5:1` contrast, `<= 2px` row alignment, and `COPY-GATE-v114`. | `src/styles/reader-layout.css`, `tests/suite-portal-showcase.spec.ts`, `tests/frontpage-perf-and-cv-flywheel.spec.ts`, `tests/smoke.spec.ts` |

---

## Single-Source Ownership (`Zero Hand-Copy Rule`)

| Content Surface | Canonical Source | Automated Delivery |
|:---|:---|:---|
| **Multi-target compiler projection (`SINGLE-DEMO-01`)** | Compiler-captured outputs in `src/data/playground/` | Demonstrated once on `/` in `<VoxPlayground />` (`why_vox` prose clone retired in `v11.4`). |
| **CLI, MCP, env-var, config & plugin pages** | Rust `clap` + YAML contracts in `vox` (`1,444` ops / `424` MCP tools) | Generated into `docs/src/reference/*.generated.md` by `vox ci command-sync` & `ssot-autoregen`. |
| **VoxAxis GUI tour & CV Before/After frames** | `crates/vox-gui/{ui/src,vox_src}/**` | Captured live at `2880×1800` by `frontpage-tour-capture.spec.ts`, Sharp-encoded to `1280w`/`2560w` WebP, and `BLAKE3`-verified against `tour-manifest.v1.json`. |
| **Sidebar hierarchy & crate API docs** | Frontmatter (`category`, `sort_order`) & Rustdoc JSON | Built dynamically by `src/utils/sidebar.mjs` and `docs/src/api/*.generated.md`. |

---

## Status & Local Verification

| Subsystem | State | Checked | Notes |
|:---|:---|:---|:---|
| **Astro 7.4.5 / Starlight 0.42.9 + `vox-doc-pipeline`** | Working | 2026-12-09 | `0` lint errors, `0` orphan pages (`docs_orphan_pages`), `0` broken internal links, and Classical Roman Polychrome dual-theme contrast verified. |
| **`BLAKE3` GUI Auto-Tour, `<VoxCvBeforeAfterLoupe />` & `<VoxInsideCodex />`** | Working | 2026-12-09 | Live Light/Dark HD slides, seeded `#view=harness-health` Pass-1/Pass-2 `clip-path` wipe loupe, and 6-pillar Roman Codex (`<= 2px` row alignment, `rawBacktickCount === 0`). |
| **Cloudflare Pages (`voxlang.org`) & Coolify (`eval.voxlang.org`)** | Working | 2026-12-09 | Edge deploy + `10 Mbps` WAN `LCP <= 350 ms` / `CLS === 0` + stateless `--caps deterministic` `/v1/eval` container; `VoxLeaderboardArena.astro` (`Ed25519` snapshots) is `Prototype`. |

```bash
VOX_ROOT="${VOX_ROOT:-../vox}"
cargo run --manifest-path "$VOX_ROOT/Cargo.toml" -p vox-doc-pipeline -- --lint-only
pnpm --dir docs-astro build
CI=1 pnpm --dir docs-astro exec playwright test tests/suite-portal-showcase.spec.ts
```

---

## Prior Art & References

[^1]: **Diátaxis:** Daniele Procida ([diataxis.fr](https://diataxis.fr/)).
[^2]: **SKOS Controlled Vocabulary:** Alistair Miles & Sean Bechhofer, W3C Recommendation, 2009.
[^3]: **Nanopublication Provenance:** Paul Groth, Andrew Gibson, & Jan Velterop, *Information Services & Use* 30(1–2), 2010.
[^4]: **Object-Capability Sandboxing (`eval.voxlang.org`):** Jack B. Dennis & Earl C. Van Horn (*CACM* 1966), Mark S. Miller (*2006*), and [WASI](https://wasi.dev/).
[^5]: **LLM Discovery (`llms.txt`):** Jeremy Howard ([llmstxt.org](https://llmstxt.org/), 2024).
