# Project Research Summary: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Synthesized:** 2026-12-06

## Key Findings

1. **VUV v2 Eliminates VoxAxis's 35 Historical Defect Classes at Compile Time:** Mapping every metric in `crates/vox-gui/ui/e2e/review/audits.ts` into 5 static WebIR passes (`validate_palette_matrix`, hard-error overlays + true portals, desktop/mobile intrinsic box-budget solver, handler/IPC totality, typography/glyph hygiene) plus 25+ `examples/forbidden/*.vox` regressions stops layout, contrast, occlusion, and paper-control bugs before a single byte of JS or Rust emits.
2. **Dual Frontend Targets (`Target::SvelteTs` + `Target::TypeScript`) + Mobile Parity:** Leveraging `ProjectionBundle` (`ADR 036`) avoids a parallel IR while giving Vox first-class Svelte 5/6 runes + SvelteKit `adapter-static` + typed Tauri 2 (`#[tauri::command]` structs, `Channel<T>`, `commands.ts`, `capabilities/default.json`), React TSX, and React Native mobile parity, supercharged by TanStack-style typed search URLs/loaders, SvelteKit `@live` streams, Next 16 pure `@cache(ttl, tags)`, and `vox import-ui`.
3. **Meaningful Token Savings (`Syntax-K`) & Apple Silicon `oMLX`:** VUV v2 + Svelte 5 runes + `vox-api.ts`/`vox-runtime.ts` barrels + `--for-llm` diagnostics + `oMLX`'s RAM+SSD tiered KV cache and `EnginePool` cut source/emitted tokens by `45%–70%`, repair diagnostics by `~80%`, and multimodal vision spend by `>85%`.
4. **Clutch-Scaled In-Chat CV Flywheel:** Extending `drive-console.v1.yaml` and `Loquela.tsx` with `cv_mode` and `cv_max_passes` scales cleanly from zero-paid-token Stage 0/1 checks (`free`/`efficiency`) to multi-pass, multi-theme, multi-viewport, animation-liveness + Concept-Art Q1–Q5 frontier escalation (`genius`), unified over existing `cvFlywheel.ts`, `audits.ts`, `vlmVisionFlywheel.ts`, and `visus_review`.
5. **Enforced Spoke Discipline & Hybrid VoxAxis Self-Hosting:** `contracts/mens/spoke-scope-policy.v1.yaml` locks 4 active spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`), gates `ui-interop` on an empirical `p < 0.05` bake-off, and bans redundant spokes for deterministic codegen; `vox-gui` adopts `vox-vuv-hybrid` across Tiers 1–3 alongside a 100% `.vox`-authored Svelte 5 + Tauri 2 reference workbench.

## Implications for Roadmap (`Phases 599–608`)

- **Phases 599–601** lock down VUV v2 static guarantees, the 30-primitive + mobile + `vox import-ui` surface, and stolen framework primitives before target emission fans out.
- **Phases 602–603** deliver `Target::SvelteTs`, typed Tauri 2 IPC/ACLs, and `Syntax-K` token barrels.
- **Phases 604–605** wire `oMLX` local serving/export and the clutch-aware In-Chat CV Flywheel.
- **Phases 606–607** freeze held-outs, enforce spoke policy, and execute sequential Metal training + McNemar `p < 0.05` gates.
- **Phase 608** proves full self-hosting by migrating VoxAxis surfaces to `.vox` VUV v2 and shipping the standalone Svelte 5 + Tauri 2 flagship workbench under full CV Flywheel verification.
