# Roadmap: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

## Overview

Milestone `v11.0` transforms Vox into a compile-time-verified, low-K authoring language for Claude Design / `v0.dev`-quality desktop, web, and mobile applications while closing the loop between VoxAxis, Svelte 5 + Tauri 2 full-stack generation, Apple Silicon `oMLX` local inference, a configurable clutch-aware In-Chat CV Flywheel, and strictly governed MENS spoke training. Every phase follows strict **Test-Driven Development (RED → GREEN → REFACTOR)**, **Doubt-Driven Mutation Verification** (proving injected defects fail compile/tests), and **Zero-Paper-Code** enforcement (`zero_paper_and_ratchet`).

## Global Hardware & Workspace Invariants

- **Test-First & Doubt-Driven Always:** Every implementation task writes failing tests or `examples/forbidden/` fixtures first (observing real RED output), implements production wiring with zero stub bodies, and verifies mutation/negative cases fail.
- **Zero Duplicate CV Flywheels:** Phase 605 reuses `cvFlywheel.ts`, `audits.ts`, `vlmVisionFlywheel.ts`, `visus_review`, `AxisDrive`, and `agent_loop.rs`.
- **Spoke Boundary Enforced:** No training work touches `forbidden` spokes in `contracts/mens/spoke-scope-policy.v1.yaml`.
- **Held-Out Freeze Before Data:** Phase 606 freezes `vuv_v2_bench`, `vox_arch_rust_bench`, and `polyglot_ui_interop_bench` in `HeldoutFirewall` BEFORE Phase 607 builds corpora or trains adapters.
- **Apple Silicon 1-GPU Metal Discipline:** Only ONE Metal GPU workload (`vox-ml-cli` QLoRA/eval OR `oMLX` inference) runs at a time; Phase 607 preflights `oMLX` before every Metal job.
- **Wave Isolation:** Non-overlapping CPU crates/files run `[PARALLEL-SAFE]`; shared compiler/emitter wiring and all Metal GPU jobs run `[SEQUENTIAL]`.

---

## Phases (`599–608`)

- [x] **Phase 599: VUV v2 Compile-Time Guarantee Engine & Historical VoxAxis Forbidden Corpus** (`VUV2-01..06`)
- [x] **Phase 600: Claude/v0-Grade 30-Primitive Design Vocabulary, Mobile Parity & `vox import-ui` Lifter** (`DESIGN-01..05`)
- [x] **Phase 601: Best-of-Frameworks Language Upgrades (Typed Search URLs, Loaders, `@live` Streams & Pure `@cache`)** (`FMWK-01..05`) — **Complete** (`601-SUMMARY.md`, `601-VERIFICATION.md`)
- [x] **Phase 602: First-Class `Target::SvelteTs` (Svelte 5/6 Runes, Snippets, `.vox.ui` Stores & `svelte-check` Gate)** (`SVELTE-01..05`) — **Complete** (`602-SUMMARY.md`, `602-VERIFICATION.md`)
- [x] **Phase 603: Turnkey Tauri 2 Typed Commands, `Channel<T>` IPC, Auto-Capabilities & Token-Saving Barrels** (`TAURI2-01..05`, `TOK-01..04`) — **Complete** (`603-SUMMARY.md`, `603-VERIFICATION.md`)
- [x] **Phase 604: Apple Silicon `oMLX` Provider, Tiered KV-Cache Alignment, MLX LoRA Exporter & Local VLM/Embed Wiring** (`OMLX-01..04`) — **Complete** (`604-SUMMARY.md`, `604-VERIFICATION.md`)
- [x] **Phase 605: Clutch-Aware In-Chat Automatic CV Flywheel, Multi-Pass Escalation & `<ChatCvFlywheelReceipt>` UI** (`CVCHAT-01..06`) — **Complete** (`605-SUMMARY.md`, `605-VERIFICATION.md`)
- [x] **Phase 606: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks (`vuv_v2`, `vox_arch`, `polyglot_ui_interop`)** (`SPOKE-01..02`) — **Complete** (`606-SUMMARY.md`, `606-VERIFICATION.md`)
- [x] **Phase 607: Sequential Metal/oMLX Training & McNemar `p < 0.05` Gates (`vox-lang` VUV v2, `vox-arch` Rust, `ui-interop` Bake-Off)** (`SPOKE-03..04`) — **Pre-GPU Complete** (`607-SUMMARY.md`, `607-VERIFICATION.md`; multi-hour Metal QLoRA training deferred to overnight `/goal` per `A4`)
- [x] **Phase 608: VoxAxis (`.vox` VUV v2) In-Place Surface Self-Hosting, Standalone Svelte 5 + Tauri 2 Flagship Proof & Full CV Convergence** (`AXIS-01..04`) — **Complete** (`608-SUMMARY.md`, `608-VERIFICATION.md`)

---

## Phase Details

### Phase 599: VUV v2 Compile-Time Guarantee Engine & Historical VoxAxis Forbidden Corpus
**Goal:** Turn every historical VoxAxis runtime defect in `audits.ts` (`GuiDomAuditMetrics`) into a blocking compile-time WebIR guarantee across desktop and mobile targets.
**Depends on:** Milestone `v10.0` baseline (`audits.ts` 35 metrics)
**GPU Discipline:** 100% CPU. Wave 1 `[PARALLEL-SAFE]`: `validate_palette_matrix` + `validate_typography`, `validate_layout` box solver, `validate_totality`, portal/`validate_overlay` hardening. Wave 2 `[SEQUENTIAL]`: `EmissionProfile` wiring + 25+ `examples/forbidden/` fixtures + cross-target parity tests.
**Requirements:** `VUV2-01`, `VUV2-02`, `VUV2-03`, `VUV2-04`, `VUV2-05`, `VUV2-06`
**Success Criteria:**
  1. Writing raw digital hues (`#38bdf8`, `sky.400`), cream-on-white light-theme leaks, duplicate overlay `z`/`position`, or nested `surface_header` inside embedded panes refuses compile cleanly.
  2. Non-wrapping rows exceeding `900x600` (desktop) or `375x812` (mobile), `< 44pt` mobile touch targets, empty `button`/`switch` handlers, raw `invoke(...)` strings, pictographic emojis, raw backtick labels, `> 2` font families, `< 5px` bevels, and unbounded `skeleton` nodes all emit deterministic `web_ir_validate.*` / `vox/vuv/*` compile errors.
  3. All `>= 25` new `examples/forbidden/*.vox` cases pass `forbidden_corpus_test.rs` identically across `Target::TypeScript`, `Target::SvelteTs` (pre-stubbed or wired in 602), and `vox-rn-codegen`.

### Phase 600: Claude/v0-Grade 30-Primitive Design Vocabulary, Mobile Parity & `vox import-ui` Lifter
**Goal:** Equip `.vox` with a rich 30-primitive design system, fluid mobile/desktop parity, typed bidirectional `extern component` interop, and a structural `vox import-ui` lifter for TSX/Svelte/HTML artifacts.
**Depends on:** Phase 599
**GPU Discipline:** 100% CPU. Wave 1 `[PARALLEL-SAFE]`: 30 primitives in `web_ir/primitives/mod.rs` + mobile RN parity (`vox-rn-codegen`). Wave 2 `[SEQUENTIAL]`: `vox import-ui` structural lifter + `extern component` type-bridge (`vox import-types`).
**Requirements:** `DESIGN-01`, `DESIGN-02`, `DESIGN-03`, `DESIGN-04`, `DESIGN-05`
**Success Criteria:**
  1. All 30 semantic primitives lower cleanly with typed `@container` collapse priority, `motion`, `fill_parent` chart sizing, and closed prop signatures across web/desktop and React Native mobile (`safe_area`, `@back_button`, `@deep_link`, `@push`).
  2. `vox import-ui` lifts real `v0.dev` / Claude Design TSX and Svelte 5 components into compiling `.vox` VUV v2 components with token kwargs and zero raw Tailwind class strings, failing compile immediately on any contrast/overflow/paper-control violation.
  3. `extern component` prop mismatches against `.vox.types.json` / `.d.ts` signatures are caught by `vox check`.

### Phase 601: Best-of-Frameworks Language Upgrades (`FMWK-01..05`)
**Goal:** Integrate the highest-leverage ergonomics from TanStack Start, SvelteKit 3, and Next.js 16 into Vox's type checker and Contract IR without runtime traps.
**Depends on:** Phase 599
**GPU Discipline:** 100% CPU. Wave 1 `[PARALLEL-SAFE]`: `routes` `search:` schema + `loader -> component` type-flow, `@cache(ttl, tags)` `@uses` purity checker. Wave 2 `[SEQUENTIAL]`: `mutation` `invalidates:` + `@live` stream lowering across `AppContractModule` & `ContractIr`.
**Requirements:** `FMWK-01`, `FMWK-02`, `FMWK-03`, `FMWK-04`, `FMWK-05`
**Success Criteria:**
  1. Invalid route search param types/names in `link(...)` and mismatched `loader` -> `component` prop types fail `vox check`.
  2. `@cache` functions reading session/auth/headers without `vary: [...]` fail compile via `effect_check.rs`.
  3. `@live` queries and `mutation(invalidates: [...])` round-trip through `AppContractModule` and `ContractIr` snapshots cleanly.

### Phase 602: First-Class `Target::SvelteTs` (Svelte 5/6 Runes, Snippets, `.vox.ui` Stores & `svelte-check` Gate)
**Goal:** Add `Target::SvelteTs` as a peer first-class frontend emitter generating clean Svelte 5/6 runes, `{#snippet}`s, `.svelte.ts` stores, and SvelteKit `adapter-static` apps.
**Depends on:** Phases 600, 601
**GPU Discipline:** 100% CPU. Wave 1 `[SEQUENTIAL]`: `Target::SvelteTs` + `feature_matrix.rs` + `vox-codegen-svelte` crate skeleton (`layers.toml` compliant). Wave 2 `[PARALLEL-SAFE]`: `.svelte` rune/snippet/primitive emitters + `.vox.ui` -> `.svelte.ts` + SvelteKit `adapter-static` scaffold. Wave 3 `[SEQUENTIAL]`: real `svelte-check` + `vite build` + Playwright E2E gate.
**Requirements:** `SVELTE-01`, `SVELTE-02`, `SVELTE-03`, `SVELTE-04`, `SVELTE-05`
**Success Criteria:**
  1. `Target::SvelteTs` compiles exhaustively across `target.rs`, `feature_matrix.rs`, `emission_profile.rs`, and `frontend_backend.rs`.
  2. Generated `.svelte` and `.svelte.ts` files use Svelte 5 runes (`$props`, `$state`, `$derived`, `$effect`, `$bindable`, `{#snippet}`) with zero Svelte 4 legacy constructs and pass `svelte-check` + `vite build` with 0 errors.

### Phase 603: Turnkey Tauri 2 Typed Commands, `Channel<T>` IPC, Auto-Capabilities & Token-Saving Barrels
**Goal:** Make `.vox` -> Svelte 5 + Tauri 2 full-stack desktop compilation completely type-safe from Rust to WebView while locking in `Syntax-K` token reductions.
**Depends on:** Phase 602
**GPU Discipline:** 100% CPU. Wave 1 `[PARALLEL-SAFE]`: typed `#[tauri::command]` + `Channel<T>` emit (`codegen_rust/emit`), `commands.ts` + `vox-api.ts`/`vox-runtime.ts` barrels, `vox-tauri-codegen` `capabilities/default.json` auto-merge, `--for-llm` compact diagnostics. Wave 2 `[SEQUENTIAL]`: `Syntax-K` baseline ratchet (`vox ci syntax-k-check`) + standalone `examples/golden/svelte_tauri_workbench/` build & E2E verification.
**Requirements:** `TAURI2-01`, `TAURI2-02`, `TAURI2-03`, `TAURI2-04`, `TAURI2-05`, `TOK-01`, `TOK-02`, `TOK-03`, `TOK-04`
**Success Criteria:**
  1. Generated `src-tauri/src/main.rs` contains zero untyped `request["..."]` indexing, exposes typed commands + `Channel<T>` streams, and emits least-privilege `capabilities/default.json` from `@uses`.
  2. `vox ci syntax-k-check` verifies `>= 45%` source token reduction and `>= 55%` Svelte output token reduction on canonical fixtures; `--for-llm` produces single-line span-patch diagnostics.
  3. `examples/golden/svelte_tauri_workbench/` builds `src-tauri` + Svelte 5 frontend and passes real E2E invocation and `Channel<T>` streaming tests.

### Phase 604: Apple Silicon `oMLX` Provider, Tiered KV-Cache Alignment, MLX LoRA Exporter & Local VLM/Embed Wiring
**Goal:** Integrate Apple Silicon `oMLX` as a first-class local inference, multi-LoRA, VLM, and embedding/rerank backend with Candle->MLX adapter export.
**Depends on:** Phase 599 (`v10.0` / `v9.8` orchestrator baseline)
**GPU Discipline:** CPU code/unit tests `[PARALLEL-SAFE]`; optional live `oMLX` Metal smoke test runs `[SEQUENTIAL]` (`1` Metal job at a time).
**Requirements:** `OMLX-01`, `OMLX-02`, `OMLX-03`, `OMLX-04`
**Success Criteria:**
  1. `ProviderType::OmlxLocal` dispatches chat, VLM (`TaskCategory::Visus`), and embeddings/rerank via `vox-llm-egress` with `provider_uses_prefix_kv_cache = true` and falls back cleanly when offline.
  2. Candle QLoRA -> MLX LoRA exporter emits valid `adapter_config.json` + `adapters.safetensors` verified by tensor-layout parity tests.
  3. `vox-ml-cli` preflights `oMLX` GPU residency before starting any Candle Metal training or eval run.

### Phase 605: Clutch-Aware In-Chat Automatic CV Flywheel, Multi-Pass Escalation & `<ChatCvFlywheelReceipt>` UI
**Goal:** Embed the configurable 3-stage CV Flywheel into `agent_loop.rs` and `Loquela.tsx`, scaling passes, viewports, themes, and VLM routes by active clutch/mode/risk.
**Depends on:** Phases 599, 604
**GPU Discipline:** 100% CPU + headless Chromium (local `oMLX` VLM smoke `[SEQUENTIAL]`). Wave 1 `[PARALLEL-SAFE]`: `drive-console.v1.yaml`/`axis-drive.v1.yaml`/`buildChatTurn.ts` knobs + `resolve_cv_flywheel_policy`, `turn-event-kinds.v1.json` + `<ChatCvFlywheelReceipt>` UI. Wave 2 `[SEQUENTIAL]`: `agent_loop.rs` Stage 0/1/2 + `<250`-token DOM digest + `visus_review` cache + `TRACE-04` Auto-DPO labeler + live E2E multi-pass test.
**Requirements:** `CVCHAT-01`, `CVCHAT-02`, `CVCHAT-03`, `CVCHAT-04`, `CVCHAT-05`, `CVCHAT-06`
**Success Criteria:**
  1. Stage 0 VUV errors and Stage 1 DOM/Axe/RGBA failures inject `<250`-token repair directives without making any VLM call (`0` vision spend verified by mock/wire test).
  2. `free` clutch spends `0` paid vision tokens; `efficiency`/`balanced`/`genius` scale passes (`1..5`), viewports (`1..5`), themes (`1..3`), animation-liveness/tab sweeps, and Haiku/Flash -> Sonnet/Opus escalation identically to `drive-console.v1.yaml`.
  3. Chat displays `<ChatCvFlywheelReceipt>` with Before/After wipe loupe, `+1 CV Pass`, `Promote Baseline`, and logs `TRACE-04` `label` events on converged multi-pass repairs.

### Phase 606: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks
**Goal:** Lock down MENS spoke boundaries in CI and freeze all `v11.0` held-out evaluation suites before any corpus extraction or training begins.
**Depends on:** Phases 600, 601, 602, 603
**GPU Discipline:** 100% CPU (`0` Metal jobs).
**Requirements:** `SPOKE-01`, `SPOKE-02`
**Success Criteria:**
  1. `vox ci spoke-policy-guard` parses `contracts/mens/spoke-scope-policy.v1.yaml` and fails if any training preset or corpus builder targets a `forbidden` spoke.
  2. `vuv_v2_bench` (>= 60 tasks), `vox_arch_rust_bench` (>= 60 workspace/Tauri Rust tasks), and `polyglot_ui_interop_bench` (>= 60 Svelte 5/Tauri 2/.mjs/TSX->VUV tasks) are oracle-verified and committed to `contracts/eval/heldout-digests.v1.json` (`HeldoutFirewall`).

### Phase 607: Sequential Metal/oMLX Training & McNemar `p < 0.05` Gates
**Goal:** Build exec-verified corpora, train `vox-lang` (VUV v2) and `vox-arch` (Rust) sequentially on Apple Silicon Metal, run the empirical `ui-interop` Arm A vs Arm B bake-off, export MLX adapters, and ship only `p < 0.05` winners.
**Depends on:** Phases 604, 605, 606
**GPU Discipline:** Strictly `[SEQUENTIAL]` — `1` Metal GPU job at a time (`oMLX` preflighted off before each Candle QLoRA train/eval job, then MLX adapters loaded into `oMLX` `EnginePool` for serving tests).
**Requirements:** `SPOKE-03`, `SPOKE-04`
**Success Criteria:**
  1. 100% of `vox-lang`, `vox-arch`, and `ui-interop` corpus rows pass compiler/oracle checks with 0 held-out overlap.
  2. `vox-lang` and `vox-arch` adapters beat pinned baselines at McNemar `p < 0.05` in `contracts/reports/mens-v11-spoke-summary.json` and load cleanly into `oMLX` `EnginePool`.
  3. `ui-interop` is promoted to `vox-foundation/*` only if Arm B beats Arm A (compiler + `vox import-ui` + base model) at `p < 0.05` with zero collateral loss; otherwise its negative verdict is recorded honestly.

### Phase 608: VoxAxis (`.vox` VUV v2) In-Place Surface Self-Hosting, Standalone Svelte 5 + Tauri 2 Flagship Proof & Full CV Convergence
**Goal:** Prove end-to-end self-hosting with zero paper code by porting real VoxAxis studio surfaces into `.vox` VUV v2 under `vox-vuv-hybrid` and verifying both VoxAxis and the standalone Svelte 5 + Tauri 2 workbench through Playwright + CV Flywheel convergence.
**Depends on:** Phases 603, 605, 607
**GPU Discipline:** CPU + headless Chromium Playwright + `oMLX`/VLM review (`[SEQUENTIAL]` CV sweep).
**Requirements:** `AXIS-01`, `AXIS-02`, `AXIS-03`, `AXIS-04`
**Success Criteria:**
  1. `contracts/frontend/surface-ownership.v1.yaml` tracks `vox-vuv-hybrid` surfaces and `vox ci gui-vuv-sync --check` proves generated `.tsx` outputs match `.vox` sources byte-for-byte.
  2. Wave 1 (`PoliciesView`, `ApprovalsView`, `ModelsView`, `SkillsPluginsView`, `CommandCatalogForm`) + Tier 2 (`HarnessHealthView`, `GsdStudioView`) compile cleanly from `.vox` VUV v2, preserve all live Tauri RPCs, and pass `zero_paper_and_ratchet` + mutation checks.
  3. Dual-theme (`arcane` + `slate`) Playwright + CV Flywheel (`900x600`, `1280x800`, `1440x900`) passes across all migrated VoxAxis views and the standalone Svelte 5 + Tauri 2 workbench (`vlmOverallScore >= 0.945`, `0` axe serious/critical violations, `0` overflow/overlap/emoji defects).
