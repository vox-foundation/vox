<!--
  README-SYNC-MAP (Satellite Maintainer Contract — vox-foundation/voxlang.org):
  1. Separation of Concerns:
     - `vox-foundation/voxlang.org` (this file, mirrored at `vox/docs-astro/README.md`) owns ONLY the
       public Astro 7.4 + Starlight 0.42 documentation engine, `vox-doc-pipeline` verification gates,
       the dynamic VoxAxis auto-tour (`tour-manifest.v1.json`) & inline CV Before/After loupe,
       `/voxup` bootstrap scripts, and the Coolify `eval.voxlang.org/v1/eval` deterministic sandbox.
     - Language grammar, compiler internals, and the 60-row status matrix live in `vox-foundation/vox/README.md`.
     - The 33-view Tauri 2 desktop workbench lives in `vox-foundation/vox-axis/README.md`.
  2. Mirror Parity:
     - Keep `voxlang.org/README.md`, `voxlang.org/docs-astro/README.md`, and `vox/docs-astro/README.md` byte-identical.
  3. Anti-Rot Rules:
     - Never hardcode machine-local paths (`/Users/...`); use `${VOX_ROOT:-../vox}`.
     - Never hand-copy CLI or MCP tables (`*.generated.md` emit from Rust clap & YAML contracts).
-->
<div align="center">
  <img src="assets/diagrams/voxlang_hero_banner.webp" alt="voxlang.org — Compiler-Verified Docs, Dynamic VoxAxis Auto-Tour & CV Before/After Wipe Loupe, and Deterministic /v1/eval Sandbox" width="100%" />

  <p>
    <strong>Compiler-checked documentation engine, dynamic VoxAxis auto-tour showcase, and deterministic eval sandbox for Vox</strong><br />
    <em>Astro 7.4 + Starlight 0.42 · Executable <code>.vox</code> doctests (<code>vox-doc-pipeline</code>) · Diátaxis + W3C SKOS facets · Live GUI source-to-site auto-tour &amp; CV wipe loupe · Coolify <code>eval.voxlang.org/v1/eval</code></em>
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
> **Last reviewed: 2026-12-08 (`v11.0` / `0.6.0` workspace).** Every page under [`docs/src/`](https://github.com/vox-foundation/vox/tree/main/docs/src) clears `vox-doc-pipeline` before Astro 7.4.5 + Starlight 0.42.9 deploys static assets to **Cloudflare Pages** (`voxlang.org`). Pushes touching `crates/vox-gui/**` trigger `.github/workflows/docs-deploy.yml` so the frontpage **Vox Axis** tour and **CV Before/After wipe loupe** track the latest workbench source.

---

## Five-Stop Publishing & Auto-Tour Walkthrough (33.5s Loop · 6.5s–7.5s per Stop)

<div align="center">
  <img src="assets/tours/voxlang_site_tour.webp" alt="Five-stop paced tour of voxlang.org (6.5s per stop): (1) vox-doc-pipeline doctest and W3C SKOS gate, (2) 6-target compiler inspector and /v1/eval sandbox, (3) Dynamic VoxAxis source-hashed auto-tour, (4) Inline CV Before/After wipe loupe, and (5) Sub-350ms WAN load budget and Playwright WCAG AA gate" width="94%" />
  <p>
    <em>Five paced stops (`182.1 KiB` lossy WebP, `6.5s–7.5s` per stop): Doctest &amp; SKOS Gate → 6-Tab Compiler Inspector &amp; `/v1/eval` → Dynamic VoxAxis Auto-Tour → Inline CV Wipe Loupe → Sub-350ms Edge &amp; WCAG Gates.</em>
  </p>
</div>

---

## Architecture & Subsystem Roles

<div align="center">
  <img src="assets/diagrams/voxlang_pipeline_diagram.webp" alt="End-to-end voxlang.org pipeline from docs/src and crates/vox-gui through vox-doc-pipeline and Playwright tour capture to Astro Starlight, Cloudflare Pages, and Coolify eval.voxlang.org" width="92%" />
</div>

| Subsystem | How It Prevents Documentation & Showcase Drift | Key Files & CI Gates |
|:---|:---|:---|
| **1. `vox-doc-pipeline` Gate** | Compiles every fenced ```` ```vox ```` block with `vox check` (unless explicitly marked `// vox:skip <reason>`), validates Diátaxis[^1] + W3C SKOS `topic`/`domain` prefLabels[^2] + 40–120 word Nanopublication `kb:summary` blocks[^3], and enforces `README.md ↔ index.mdx` `why_vox` parity. | `crates/vox-doc-pipeline/`, `kb-taxonomy.v1.yaml`, `kb-facet-backlog.v1.yaml` |
| **2. Dynamic VoxAxis Auto-Tour & CV Wipe Loupe** | Hashes `crates/vox-gui/{ui/src,vox_src}/**` into `tour-manifest.v1.json`, serves `1280w`/`2560w` Light & Dark captures in `<VoxGuiTourCarousel />` (10 slides incl. `.vox`-self-hosted `gsd`), and pairs Pass-1 vs. Pass-2 frames with a `74`-token (`<= 250` budget) Stage-1 repair digest in `<VoxCvBeforeAfterLoupe />`. | `src/components/VoxCvBeforeAfterLoupe.astro`, `src/data/{tour-manifest,cv-before-after}.v1.json`, `.github/workflows/docs-deploy.yml` |
| **3. Captured Compiler Inspector vs. Live `/v1/eval` Sandbox** | `<VoxPlayground />` on `/` inspects real compiler-captured SQL, Axum, TS Client, React, and MCP outputs across 4 programs with zero client WASM bloat, while `POST https://eval.voxlang.org/v1/eval` executes arbitrary snippets via `vox run --interp --caps deterministic` inside a stateless Coolify container[^4]. | `src/components/VoxPlayground.astro`, `vox-eval.compose.yml`, `vox ci coolify-eval` |
| **4. Astro 7.4 + Starlight 0.42 & Edge Gates** | Derives navigation from frontmatter (`src/utils/sidebar.mjs` — no manual `SUMMARY.md`), pre-renders `VoxDiagram` SVGs, publishes [`/.well-known/llms.txt`](https://voxlang.org/.well-known/llms.txt)[^5] & `/voxup` installers, and gates merges on `< 200 KB` eager images, `CLS = 0`, WCAG `>= 4.5:1` contrast, `<= 2px` row alignment, and anti-slop copy rules. | `tests/suite-portal-showcase.spec.ts`, `tests/frontpage-perf-and-cv-flywheel.spec.ts`, `tests/smoke.spec.ts` |

---

## Single-Source Ownership (`Zero Hand-Copy Rule`)

| Content Surface | Canonical Source | Automated Delivery |
|:---|:---|:---|
| **`Why Vox` frontpage section** | `<!-- ANCHOR: why_vox -->` in `vox/README.md` | Lint-checked 1:1 against `{/* SYNC-FROM-README: why_vox */}` in `docs/src/index.mdx`. |
| **CLI, MCP, env-var, config & plugin pages** | Rust `clap` + YAML contracts in `vox` | Generated into `docs/src/reference/*.generated.md` by `vox ci command-sync` & `ssot-autoregen`. |
| **VoxAxis GUI tour & CV Before/After frames** | `crates/vox-gui/{ui/src,vox_src}/**` | Captured by `frontpage-tour-capture.spec.ts` and validated against `tour-manifest.v1.json` in `docs-deploy.yml`. |
| **Sidebar hierarchy & crate API docs** | Frontmatter (`category`, `sort_order`) & Rustdoc JSON | Built dynamically by `src/utils/sidebar.mjs` and `docs/src/api/*.generated.md`. |

---

## Status & Local Verification

| Subsystem | State | Checked | Notes |
|:---|:---|:---|:---|
| **Astro 7.4.5 / Starlight 0.42.9 + `vox-doc-pipeline`** | Working | 2026-12-08 | `0` lint errors, `0` broken internal links (`starlight-links-validator`), and `why_vox` parity verified. |
| **Dynamic GUI Auto-Tour & `<VoxCvBeforeAfterLoupe />`** | Working | 2026-12-08 | 10 Light/Dark HD slides + interactive `clip-path` Before/After loupe verified across `1440×900`, `1280×800`, and `390×844`. |
| **Cloudflare Pages (`voxlang.org`) & Coolify (`eval.voxlang.org`)** | Working | 2026-12-08 | Edge deploy + live `smoke.spec.ts` + stateless `--caps deterministic` `/v1/eval` container; `VoxLeaderboardArena.astro` (`Ed25519` snapshots) is `Prototype`. |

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
