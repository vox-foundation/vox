# Features Research: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Researched:** 2026-12-06

## 1. Table Stakes (Required for Claude Design / `v0.dev` + Full-Stack Parity)

- **30-Primitive Semantic UI Set:** Beyond the 14 existing primitives, developers and LLMs expect `bento_grid`, `bento_card`, `split_pane`, `tabs`, `command_palette`, `combobox`, `popover`, `dropdown_menu`, `dialog`, `sheet`, `data_table`, `stat_kpi`, `sparkline`, `area_chart`, `icon`, `badge`, `avatar`, `switch`, `slider`, `rotary_knob`, `scroll_area`, `terminal_well`, `empty_state`, `skeleton`, `app_shell`, `dock_shell`, and `status_bar`.
- **Multi-Platform Compile-Time Guarantees:** Multi-theme WCAG contrast (`arcane`, `slate`, `glacier`, `high-contrast`), hard z-tier portal isolation, desktop (`900x600`) & mobile (`375x812`) overflow + `44pt` touch-target checks, zero paper/dead controls, zero raw emojis/backticks, and typography budgets.
- **First-Class Svelte 5 + Tauri 2 Emission:** Full `.svelte`, `.svelte.ts`, `adapter-static`, typed `#[tauri::command]`, `Channel<T>`, `commands.ts`, and `capabilities/default.json` generation.
- **Mobile Parity:** Same VUV v2 components & validators lowering cleanly to `vox-rn-codegen` (React Native + Expo + `vox-runtime-rn`) with `safe_area` and `@back_button`/`@deep_link`/`@push`.

## 2. Differentiators (Stealing the Best of Svelte, TanStack, & Next.js)

- **TanStack-Grade Typed Search Params & Loaders:** Schema-validated URL search params in `routes { }` + compile-time `loader` -> `component` prop type-flow (`0` undefined-on-mount bugs).
- **SvelteKit 3 `@live` Streams & Declarative `invalidates:`:** Queries marked `@live` lower to Tauri `Channel<T>` / Axum SSE; mutations declare `invalidates: [...]` for automatic reactive refresh.
- **Next.js 16 `@cache(ttl, tags)` with Compile-Time Purity:** Vox's `@uses` effect system statically forbids reading session/auth/headers inside shared `@cache` scopes unless explicitly listed in `vary: [...]`.
- **`vox import-ui` Structural Lifter:** Converts Claude Design / `v0.dev` TSX, Svelte, or HTML snippets into low-K `.vox` VUV v2 code with immediate compile-time validation.
- **Clutch-Aware Automatic In-Chat CV Flywheel:** Loquela `cv_mode` + `cv_max_passes` scales from `0`-token VUV/DOM short-circuits (`free`/`efficiency`) to multi-viewport, multi-theme, animation-liveness + Concept-Art Q1–Q5 frontier escalation (`genius`) and `TRACE-04` Auto-DPO labels.
- **`oMLX` Tiered KV Cache & `EnginePool`:** `<5s` repeat TTFT across long agent sessions and dynamic multi-spoke serving on Apple Silicon.

## 3. Anti-Features (Explicitly Rejected / Out of Scope)

- **Single-File `<script>/<template>/<style>` Parser Dialect in `.vox`:** Keep Vox's unified VUV expression syntax (`AGENTS.md §Grammar Unification`).
- **Training Spokes for Deterministic Emitters:** Banned by `contracts/mens/spoke-scope-policy.v1.yaml` (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`).
- **Rewriting WebGL2/Canvas2D Engines in `.vox`:** `xterm.js`, `worldRenderer.ts`, and `riverCanvasRenderer.ts` stay TypeScript/WebGL2 behind typed `extern component` bridges.
- **Duplicate CV Flywheel Engines:** Chat CV Flywheel must call existing `cvFlywheel.ts`, `audits.ts`, `vlmVisionFlywheel.ts`, and `visus_review`.
