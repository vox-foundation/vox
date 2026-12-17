# Phase 464: Live Production Model Verification, Dual-Theme Concept-Art Plates & 4-Theme CV Flywheel Convergence - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Execute live end-to-end verification against real local MENS (`Qwen3` gated rungs / `oMLX` / Ollama) and live cloud models (auto-scoring, `0 -> 1 -> 0` lease warm/unload, Ollama `keep_alive: 0` VRAM eviction, pre-first-token failover, and deterministic watcher promotion of `Qwen3.5-2B/4B/9B` & `Qwen3.8-27B`), generate dual-theme `v78-concept-*` reference plates wired into `vlmVisionFlywheel.ts`, converge all modified Axis surfaces and open hover portals across 4 themes × 5 viewports in the Computer-Vision Flywheel, and pass all workspace architecture/audit/doc gates. Covers `CV-01`, `CV-02`, `CV-03`, `CV-04`.

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Enforce strict **1-Metal-GPU-workload-at-a-time** serialization during live production model verification (`CV-01`) on Apple Silicon (`[SEQUENTIAL]`): check `preflight_omlx_metal_residency` / active `vox-ml-cli` processes first, run live `0 -> 1 -> 0` lease auto-warm/unload + Ollama `keep_alive: 0` eviction + real auto-scored turns + pre-first-token failover sequentially, verify deterministic watcher promotion when `Qwen3.5-2B/4B/9B` and `Qwen3.8-27B` passing `gate_receipt.json` + `collateral_damage_report.json` fixtures land in a watched `mens/runs/` directory, and emit `contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json`.
- **D-02:** Generate dual-theme Romanesque Concept-Art reference plates `v78-concept-chat-provenance-{carrara,slate}.webp` and `v78-concept-routing-lifecycle-{carrara,slate}.webp` under `crates/vox-gui/ui/public/assets/romanesque/` via `image-generator` and map Chat-provenance / Models-routing-lifecycle capture IDs in `crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts:46-62` (`inferPlateMimeType` already supports `.webp` and `.jpg`).
- **D-03:** In Playwright CV Flywheel runs (`CV-03`), pass `--disable-partial-raster`, await `Image.decode()` on background/canvas plates, and capture open `<ProvenanceHoverPopover>` and `<BottomStatusBarRoutingPopover>` portals in-document across `900x600`, `1100x720`, `1280x800`, `1440x900`, and `1920x1080` across all 4 themes (`arcane`, `glacier`, `slate`, `high-contrast`), requiring `visualAfterScore >= 0.92`, `axeViolations === 0`, `clippedInteractiveCount === 0`, `overlappingControlPairs === 0`, `digitalColorLeakCount === 0`, and `rawEmojiCount === 0`.
- **D-04:** Promote `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md` frontmatter from `status: "research"` to `status: "current"` (avoiding bare backticked retired-crate names per `vox-doc-pipeline` drift rules) and run scoped `vox-arch-check`, `vox audit code`, `vox ci operations-verify`, `vox ci gui-vuv-sync --check`, `vox-doc-pipeline --lint-only`, and diff-scoped Rust/Vitest verification (`CV-04`).

</decisions>
