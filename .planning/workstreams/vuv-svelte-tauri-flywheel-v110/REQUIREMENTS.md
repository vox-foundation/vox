# Requirements: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Defined:** 2026-12-06
**Core Value:** Make `.vox` + VUV v2 a compile-time-verified, low-K authoring destination for Claude Design / `v0.dev`-grade desktop, web, and mobile apps—emitting turnkey TypeScript + Svelte 5 + Tauri 2 (alongside React TSX and React Native), eliminating VoxAxis's 35 historical defect classes before runtime, unifying an automatic clutch-scaled CV Flywheel inside Chat, enforcing MENS spoke discipline + `oMLX` Apple Silicon serving, and self-hosting real VoxAxis surfaces in `.vox` with zero paper code.

## v1 Requirements (`48` Total)

### 1. VUV v2 Compile-Time Guarantee Engine (`VUV2`)

- [x] **VUV2-01**: `validate_palette_matrix` in `crates/vox-codegen/src/web_ir/validate_palette.rs` verifies WCAG 2.2 contrast (`>= 4.5:1` body, `>= 3.0:1` large) simultaneously across all declared active theme profiles (`arcane`, `slate`, `glacier`, `high-contrast`), rejects raw digital hues (`sky.*`, `cyan.*`, `indigo.*`, high-chroma `oklch()`) on warm-classic surfaces, and isolates `terminal_well` ANSI-16 contrast (`>= 4.5:1` AA / `7.0:1` AAA).
- [x] **VUV2-02**: `validate_overlay` and `validate_layer` promote `duplicate_z` and `position_conflict` from advisory warnings to blocking compile errors, lower `modal`/`drawer`/`toast`/`popover`/`sheet` through real DOM portals with opener-focus restoration, and auto-elide nested `surface_header` nodes inside `dock_shell`/`embedded` slots (`friezeHeaderCount <= 1`).
- [x] **VUV2-03**: A static intrinsic box-layout pass (`validate_layout.rs`) verifies non-wrapping rows and toolbars against desktop compact (`900x600`) and mobile (`375x812`) width budgets (`sum(child_min_w) + gaps <= container_min_w`), requires `collapse_priority` on `toolbar`/`status_bar` items (`composerToolbarRowCount == 1`), and enforces `>= 44pt` touch targets + `safe_area` on mobile targets.
- [x] **VUV2-04**: `validate_totality.rs` enforces interactive totality at compile time: interactive controls (`button`, `input`, `textarea`, `select`, `combobox`, `switch`, `slider`, `rotary_knob`) must bind to a reactive `state`, `state_machine.send`, validated `routes` target, or typed `@endpoint` RPC; empty lambda handlers (`vox/vuv/hollow-handler`) and raw `window.__TAURI__`/`invoke(...)`/`fetch(...)` string calls (`vox/vuv/untyped-ipc`) refuse compilation.
- [x] **VUV2-05**: `validate_typography.rs` rejects pictographic Unicode emojis/BMP dingbats (`vox/vuv/banned-glyph` requiring typed `icon(...)`), raw backticks and `[Bracketed]` placeholder copy in UI labels, `< 11px` body/control font tokens, `> 2` non-terminal font families or `> 5` size steps per surface, `< 5px` unbeveled control/card radii, raw `<select>` elements, and unbounded `skeleton` nodes without a loaded state branch.
- [x] **VUV2-06**: `examples/forbidden/` and `forbidden_corpus_test.rs` expand by `>= 25` regression fixtures (`// expect-error: <code>`) covering every historical VoxAxis defect class in `GuiDomAuditMetrics`, proving all `VUV2-01..05` errors trigger identically across `Target::SvelteTs`, `Target::TypeScript`, and `vox-rn-codegen` mobile validation.

### 2. Claude Design / `v0.dev`-Grade Primitives, Mobile & UI Importer (`DESIGN`)

- [x] **DESIGN-01**: `crates/vox-codegen/src/web_ir/primitives/mod.rs` expands from `14` to `30` semantic primitives (`app_shell`, `dock_shell`, `split_pane`, `bento_grid`, `bento_card`, `scroll_area`, `icon`, `badge`, `avatar`, `combobox`, `switch`, `slider`, `rotary_knob`, `tabs`, `command_palette`, `popover`, `dropdown_menu`, `dialog`, `sheet`, `data_table`, `stat_kpi`, `sparkline`, `area_chart`, `terminal_well`, `empty_state`, `skeleton` alongside core primitives) with closed typed prop signatures.
- [x] **DESIGN-02**: Primitives carry typed `@container/surface` responsive priority props, fluid transition tokens (`motion="subtle" | "reduced_safe"`), and full-bleed `fill_parent` chart sizing (`chartPanelFillRatio >= 0.85`).
- [x] **DESIGN-03**: `vox import-ui <path>` replaces regex-only `v0_validate.rs` warnings with a structural TSX / Svelte 5 / HTML AST lifter that maps utility classes and hook/rune state into canonical `.vox` VUV v2 components + token kwargs and immediately runs VUV v2 validation.
- [x] **DESIGN-04**: Bidirectional `extern component Name(...) = "./File.svelte|tsx"` + `.ts`/`.mjs` `extern fn` declarations type-check props and callbacks against extracted `.vox.types.json` / `.d.ts` signatures (`vox import-types`) with zero `any` fallback.
- [x] **DESIGN-05**: `vox-rn-codegen` lowers all applicable VUV v2 primitives, `safe_area`, `@back_button`, `@deep_link`, and `@push` cleanly to React Native + Expo (`vox-runtime-rn`) while sharing the same blocking `WebIrDiagnostic` checks.

### 3. Best-of-Frameworks Full-Stack Primitives (`FMWK`)

- [x] **FMWK-01**: `routes { }` supports TanStack-style schema-validated URL search parameters (`search:` typed fields with defaults and `loaderDeps` reactivity), with `link(to=...)` and `navigate(...)` type-checking both path and search args at compile time.
- [x] **FMWK-02**: Route entries binding `loader` -> `component` statically verify that the component's `data` prop type matches the loader's unwrapped return type and wire `pending` / `error` fallback views automatically.
- [x] **FMWK-03**: `@endpoint(kind: mutation, invalidates: [QueryFn, ...])` generates automatic client-side query invalidation and optional typed optimistic reducer updates across both React TanStack Query and Svelte 5 reactive stores.
- [x] **FMWK-04**: `@live` / `@endpoint(kind: query, live: true)` compiles to streaming updates (`tauri::ipc::Channel<T>` on `Target::RustTauri`, SSE/WS on `Target::RustAxum`) consumed directly as a reactive `Stream` in VUV views without polling loops.
- [x] **FMWK-05**: `@cache(ttl: "...", tags: [...])` + `invalidate_tag(...)` on queries/server functions enforces compile-time purity via `@uses` effect checking, forbidding un-keyed session/header/auth reads inside shared cache scopes unless explicitly listed in `vary: [...]`.

### 4. First-Class TypeScript + Svelte 5/6 Emit Target (`SVELTE`)

- [x] **SVELTE-01**: `Target::SvelteTs` (`"svelte-ts"`) is added to `crates/vox-compiler/src/target.rs`, `feature_matrix.rs`, `emission_profile.rs`, and `crates/vox-codegen/src/frontend_backend.rs` with exhaustive match coverage and VUV v2 validation parity.
- [x] **SVELTE-02**: `crates/vox-codegen-svelte/` emits idiomatic Svelte 5/6 `<script lang="ts">` runes (`$props()`, `$state()`, `$derived()`, `$effect()`), native `{#snippet}` / `{@render}` from `fragment`, `bind:value` / `$bindable()`, `{#if}` / `{#each ... (key)}`, and scoped `<style>` blocks with zero Svelte 4 legacy syntax (`export let`, `$:`, `<slot>`).
- [x] **SVELTE-03**: `.vox.ui` modules lower to `.svelte.ts` universal reactive store classes and `state_machine` declarations lower to Svelte 5 reactive class instances (`$state` + typed `send(event)`).
- [x] **SVELTE-04**: SvelteKit static adapter scaffold (`@sveltejs/adapter-static` with `fallback: 'index.html'`, `ssr = false`, Vite + Tailwind v4 `@tailwindcss/vite`, Bits-UI + Paneforge + Lucide-Svelte) emits cleanly for web and Tauri 2 desktop targets.
- [x] **SVELTE-05**: Integration tests run real `svelte-check --tsconfig ./tsconfig.json` and `vite build` over emitted Svelte 5 fixtures and assert zero type errors, zero rune compiler warnings, and working DOM interaction under Vitest/Playwright.

### 5. Turnkey Tauri 2 Typed Full-Stack & Token Efficiency (`TAURI2`, `TOK`)

- [x] **TAURI2-01**: `emit_tauri_command` in `crates/vox-codegen/src/codegen_rust/emit/mod.rs` replaces untyped `request: serde_json::Value` indexing with strongly typed Rust `#[derive(Deserialize)]` parameter structs and structured `#[derive(Serialize)]` `VoxCommandError` ADTs.
- [x] **TAURI2-02**: `@live` queries and `StreamSub` channels emit typed `tauri::ipc::Channel<T>` parameters in `src-tauri/src/main.rs` and streaming subscribers in generated frontend clients.
- [x] **TAURI2-03**: `ContractIr` emits `commands.ts` (end-to-end typed Tauri `invoke` + `Channel` wrappers) consumed transparently by `vox-api.ts` when running inside Tauri 2 WebView.
- [x] **TAURI2-04**: `vox-tauri-codegen` projects `RequiredRuntimeCapabilities` (`@uses`) from `contracts/capability/runtime-capabilities.v1.yaml` directly into `src-tauri/capabilities/default.json` and `src-tauri/Cargo.toml` plugin wiring (`fs`, `dialog`, `notification`, `http`, `shell`, `vox-tauri-stt`).
- [x] **TAURI2-05**: A real standalone Svelte 5 + Tauri 2 full-stack workbench (`examples/golden/svelte_tauri_workbench/`) generated 100% from `.vox` compiles cleanly (`cargo check` on `src-tauri` + `svelte-check` + `vite build`) and passes Playwright E2E + CV Flywheel with zero mocks.
- [x] **TOK-01**: `syntax_k.rs` baseline ratchets (`contracts/eval/syntax-k-v11-baseline.json` + `vox ci syntax-k-check`) prove `>= 45%` source token savings (`VUV v2` vs React+Tailwind+Tauri TSX) and `>= 55%` emitted token savings (`Target::SvelteTs` vs React TSX) across 5 canonical fixtures.
- [x] **TOK-02**: Emitted frontend artifacts consolidate client types, Zod schemas, URLs, REST/Tauri `commands.ts`, and query helpers behind `vox-api.ts` and shared runtime helpers behind `vox-runtime.ts` barrels.
- [x] **TOK-03**: `vox check --for-llm` emits compact single-line diagnostics carrying error code, byte span, and machine-applicable replacement text (`<= 80%` error-turn prompt tokens vs raw compiler dumps).
- [x] **TOK-04**: Stage 1 of the Chat CV Flywheel serializes deterministic DOM/Axe/RGBA failure reports as `<= 250`-token JSON repair digests without invoking vision models.

### 6. Apple Silicon `oMLX` Serving & MLX Adapter Interop (`OMLX`)

- [x] **OMLX-01**: `ProviderType::OmlxLocal` is registered across `vox-orchestrator-types`, `vox-orchestrator::models`, and `vox-llm-egress` (`127.0.0.1:8000/v1`, configurable via Clavis `VOX_OMLX_BASE_URL` / `VOX_OMLX_API_KEY`) with OpenAI/Anthropic wire support and `provider_uses_prefix_kv_cache = true`.
- [x] **OMLX-02**: `vox-hf-layout` + `vox-plugin-mens-candle-core` provide a deterministic Candle QLoRA -> MLX LoRA (`adapter_config.json` + `adapters.safetensors`) exporter verified by tensor-shape and key-mapping tests.
- [x] **OMLX-03**: `vox-orchestrator` routes multi-spoke local inference (`vox-lang`, `harness`, `vox-arch`, `oratio`) through `oMLX` `EnginePool` with dynamic adapter selection, and `vox-ml-cli` preflights `oMLX` Metal residency before launching Candle training (`1` Metal GPU job at a time).
- [x] **OMLX-04**: `oMLX` VLM (`TaskCategory::Visus`) and `/v1/embeddings` + `/v1/rerank` endpoints integrate seamlessly through `vox_actor_runtime::llm` / `vox-search` with graceful fallback when `oMLX` is offline.

### 7. Clutch-Aware In-Chat Automatic CV Flywheel (`CVCHAT`)

- [x] **CVCHAT-01**: `cv_mode` (`off | auto | dom | vlm | deep_audit`) and `cv_max_passes` (`0..=5`) are wired end-to-end across `contracts/gui/drive-console.v1.yaml`, `contracts/gui/axis-drive.v1.yaml`, `buildChatTurn.ts` (`CHAT_TURN_KEYS`), `Loquela.tsx`, and `get/set_session_chat_posture` Tauri/MCP RPCs.
- [x] **CVCHAT-02**: `resolve_cv_flywheel_policy` deterministically resolves `(clutch, mode, risk, cv_mode, cv_max_passes)` into viewport set, theme matrix, animation-delta/tab-sweep flags, pass cap, and VLM route (`free` = zero paid spend, `efficiency` = 1 pass cached fast VLM, `balanced` = 2 passes dual-theme + Sonnet escalation, `genius` = 3–5 passes 4-viewport + mobile + motion + Q1–Q5 frontier escalation).
- [x] **CVCHAT-03**: `agent_loop.rs` triggers Stage 0 (VUV v2 compile gate) and Stage 1 (headless browser / `AxisDrive` running `audits.ts` + Axe + `computeRgbaFrameCvMetrics`) on UI writes, short-circuiting Stage 2 with a `<250`-token repair directive on any deterministic failure.
- [x] **CVCHAT-04**: When Stage 0 and Stage 1 pass, Stage 2 runs `visus_review::decide_status` (`screenshot_sha256` + `model_id` + `prompt_version` cache), invokes `TaskCategory::Visus` (`oMLX` VLM -> Haiku/Flash -> Sonnet/Opus escalation), evaluates `runUniversalCvFlywheelPass` (`visualDelta`, `estimatedPsnrDb`), and loops up to `cv_max_passes` until `flywheelConverged`.
- [x] **CVCHAT-05**: `contracts/gui/turn-event-kinds.v1.json` adds `cv_flywheel_pass` and `cv_flywheel_verdict`; `ChatTurnEventRow.tsx` and `ChatExecutionRail.tsx` render `<ChatCvFlywheelReceipt>` with Before/After wipe loupe, pass badges, `+1 CV Pass`, and `Promote Baseline` controls.
- [x] **CVCHAT-06**: Multi-pass visual self-repairs emit `vox.trace_event.v1` `label` events (`TRACE-04`) linking flawed Pass 1 code + Stage 1/2 directive -> Pass 2 converged code for `HeldoutFirewall`-safe MENS Auto-DPO curation.

### 8. MENS Spoke Governance, Frozen Held-Outs & Sequential Training (`SPOKE`)

- [x] **SPOKE-01**: `vox ci spoke-policy-guard` enforces `contracts/mens/spoke-scope-policy.v1.yaml` in CI/pre-push, rejecting any training preset, corpus extractor, or HF manifest targeting a `forbidden` spoke (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`).
- [x] **SPOKE-02**: Three held-out benchmark suites (`vuv_v2_bench` >= 60 tasks, `vox_arch_rust_bench` >= 60 workspace/Tauri Rust tasks, and `polyglot_ui_interop_bench` >= 60 Svelte 5/Tauri 2/.mjs/TSX-to-VUV tasks) are built, oracle-verified, and frozen in `HeldoutFirewall` (`contracts/eval/heldout-digests.v1.json`) BEFORE any `v11.0` corpus build.
- [x] **SPOKE-03**: `vox-lang` (with VUV v2 + `examples/forbidden/` DPO) and `vox-arch` (workspace/Tauri 2 Rust) corpora are 100% compiler/test-verified, sequentially trained on `Qwen3.5-4B`/`9B` (1 Metal GPU at a time, `oMLX` preflighted), exported to both Candle and MLX formats, and gated by blocking McNemar `p < 0.05` (`contracts/reports/mens-v11-spoke-summary.json`). *(Pre-GPU complete & verified in `607-VERIFICATION.md`; multi-hour Metal QLoRA GPU run deferred to overnight `/goal` per operator decision `A4`.)*
- [x] **SPOKE-04**: `ui-interop` (`svelte5-tsx-tauri2-mjs`) runs a controlled Arm A (base + VUV v2 compiler + `vox import-ui`) vs Arm B (+ `ui-interop` QLoRA) bake-off on `polyglot_ui_interop_bench`; promoted to `vox-foundation/*` and `oMLX` `EnginePool` ONLY if Arm B beats Arm A at `p < 0.05` with zero collateral loss. *(Pre-GPU complete & verified in `607-VERIFICATION.md`; multi-hour Metal QLoRA GPU run deferred to overnight `/goal` per operator decision `A4`.)*

### 9. VoxAxis Self-Hosting & Zero-Paper Closure (`AXIS`)

- [x] **AXIS-01**: `contracts/frontend/surface-ownership.v1.yaml` adds `vox-vuv-hybrid`, and `crates/vox-gui` integrates deterministic `.vox` -> `.tsx` generation + `vox ci gui-vuv-sync --check` drift enforcement.
- [x] **AXIS-02**: Wave 1 (`PoliciesView`, `ApprovalsView`, `ModelsView`, `SkillsPluginsView`, `CommandCatalogForm`) and Tier 2 flagship workbenches (`HarnessHealthView`, `GsdStudioView`) are authored in `.vox` VUV v2 under `crates/vox-gui/vox_src/` using `extern component` bridges for `RomanSurfaceHeader`/`RomanBrassGauge`, passing `vox check` with zero warnings.
- [x] **AXIS-03**: Every self-hosted `.vox` surface and the standalone Svelte 5 + Tauri 2 reference workbench pass `zero_paper_and_ratchet::audit_zero_paper_and_laziness` (`0` hollow bodies, `0` test-only prod helpers) and doubt-driven mutation checks proving injected VoxAxis historical defects fail compile.
- [x] **AXIS-04**: Full dual-theme (`arcane` + `slate`) Playwright + CV Flywheel verification (`900x600`, `1280x800`, `1440x900`) passes across all self-hosted VoxAxis surfaces and the standalone Svelte 5 + Tauri 2 workbench (`vlmOverallScore >= 0.945`, `axeViolations == 0`, `outerOverflowPx == 0`, `overlappingControlPairs == 0`, `rawEmojiCount == 0`).

## v2 Requirements (Deferred)

- **NATIVE-WGPU-01**: Optional direct `wgpu` / native non-WebView backend behind `ProjectionBundle` (`Target::NativeWgpu`), deferred until Svelte 5 + Tauri 2 + RN mobile parity stabilizes.
- **AUTO-DESIGN-SYNTH-01**: Automated multi-variant layout exploration (`n=3` VUV candidates ranked via `cvFlywheel`) inside `genius` Chat turns.

## Out of Scope

| Feature | Reason |
|---|---|
| Training dedicated `css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, or `visus-vlm` spokes | Forbidden by `contracts/mens/spoke-scope-policy.v1.yaml`; deterministic emitters/validators own them at 0 tokens. |
| Single-file `<script>/<template>/<style>` syntax in `.vox` | Violates `AGENTS.md §Grammar Unification`; `.vox` stays unified VUV expressions lowering to `.svelte`/`.tsx`. |
| Rewriting `xterm.js` WebGL2 or Canvas2D `worldRenderer.ts`/`riverCanvasRenderer.ts` into `.vox` | Low-level imperative canvas/WebGL engines integrate cleanly via typed `extern component` bridges. |
| Parallel Metal GPU training/eval jobs on Apple Silicon | Enforced `1` Metal GPU process at a time (`oMLX` preflighted before Candle training). |
| Hand-editing generated `.tsx`/`.svelte`/`commands.ts` files | `.vox` source is canonical; verified by `vox ci gui-vuv-sync --check`. |

## Traceability (`48 / 48` Mapped)

| Requirement | Phase | Status |
|---|---|---|
| VUV2-01..06 | Phase 599 | Complete |
| DESIGN-01..05 | Phase 600 | Complete |
| FMWK-01..05 | Phase 601 | Complete (`601-VERIFICATION.md`) |
| SVELTE-01..05 | Phase 602 | Complete (`602-VERIFICATION.md`) |
| TAURI2-01..05, TOK-01..04 | Phase 603 | Complete (`603-VERIFICATION.md`) |
| OMLX-01..04 | Phase 604 | Complete (`604-VERIFICATION.md`) |
| CVCHAT-01..06 | Phase 605 | Complete (`605-VERIFICATION.md`) |
| SPOKE-01..02 | Phase 606 | Complete (`606-VERIFICATION.md`) |
| SPOKE-03..04 | Phase 607 | Pre-GPU Complete (`607-VERIFICATION.md`; Metal QLoRA GPU run deferred to overnight `/goal` per `A4`) |
| AXIS-01..04 | Phase 608 | Complete (`608-VERIFICATION.md`) |

**Coverage:**
- v1 requirements: `48` total
- Mapped to phases: `48` (`100%`)
- Unmapped: `0`
- Duplicates: `0`
