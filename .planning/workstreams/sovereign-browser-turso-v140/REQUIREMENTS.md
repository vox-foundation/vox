# Requirements — Milestone `v14.0` (Path A Lean)

**Milestone:** Path A Lean Sovereign Browser Architecture, Canonical WASM Compute, Unified TursoDB & 2-Lane Python AI  
**Workstream:** `sovereign-browser-turso-v140`  
**Phase Range:** `780–786` (`7` phases, `28` requirements)

---

### Phase 780 — Delete `vox-codegen-svelte` & Wire VUV v2 + Topology Guards into `vox check`
- [x] **P780-01**: Remove `Target::SvelteTs` from `vox-compiler/src/target.rs` (`Target::ALL.len() == 4`), alias `"web"` -> `Target::TypeScript` in `Target::from_id`, and remove `svelte_ts` from all 135 entries in `feature_matrix.rs`.
- [x] **P780-02**: Remove `crates/vox-codegen-svelte/`, `codegen_svelte` module re-export, `codegen_svelte5_test.rs`, and `BuildTargetArg::SvelteTs` (replaced by `BuildTargetArg::Web` / `--target=web` alias `react`); update `Cargo.toml`, `spoke-scope-policy.v1.yaml`, `_frozen.md`, and `syntax_k.rs`/`canonical_ladder.rs`/`frontend_backend.rs`/`emission_profile.rs`.
- [x] **P780-03**: Wire `project_bundle_from_hir`, optional ancestor `vox.tokens.json` (`TokenRegistry`), and `EmissionProfile::for_target(Target::TypeScript).web_ir_as_diagnostics` into `vox-cli-research/src/pipeline.rs` (`vox check`, `vox check --for-llm` JSON & compact).
- [x] **P780-04**: Load ancestor `Vox.toml` `[deploy] topology` during `vox check` and emit compile-time `E-WORKFLOW-SERVER-ONLY` on `@durable`/`workflow` and `E-PLACE-BROWSER-CAP` on `@uses(process)` / server vault secret usage under browser-only topologies (`local-first`, `ephemeral`).

### Phase 781 — Unified React 19 + Fine-Grained Signals, `@vuv_audited` Guards & 20-Pkg Interop
- [x] **P781-01**: Emit `vox-signals.ts` (`useVoxSignal`, `useVoxComputed`, `voxBatch` via React 19 `useSyncExternalStore` + optional `@preact/signals-react` binding) from `vox-codegen-ts`.
- [x] **P781-02**: Upgrade `vox-codegen/src/type_importer.rs` to unwrap React 19 utility types (`PropsWithChildren`, `FC`, `FunctionComponent`, `MemoExoticComponent`, `ForwardRefExoticComponent`, `Readonly`, `Partial`, `Pick`, `Omit`, `ReactNode`, `JSX.Element`, literal unions, callbacks) with zero `any` fallback.
- [x] **P781-03**: Add `validate_extern_component_contracts` in `web_ir` supporting `@vuv_audited` / `intrinsic_min_w` / `intrinsic_min_h` touch-target checks.
- [x] **P781-04**: Ship `crates/vox-codegen/tests/react19_ecosystem_interop_test.rs` passing all 20 canonical React 19 ecosystem packages end-to-end (`type_importer` -> `.vox` -> VUV v2 -> TSX).

### Phase 782 — Canonical WASM Compute Plane (`@place(compute)`)
- [x] **P782-01**: Add `PlacementHint::Compute` in `vox-ast`, parse `@place(compute)`, map it to `Placement::Shared` compatibility in `placement.rs`, and reject native capabilities / `@reactive` with `PLACEMENT_UNSAT`.
- [x] **P782-02**: Ship `crates/vox-codegen/src/wasm_compute/mod.rs` emitting standalone `wasm-compute/` Rust `cdylib` (`wasm32-unknown-unknown`, `libm`, lossless `i64`, `Decimal`, `vox-crypto` facade calls) + `vox-wasm-compute.ts` pre-mount loader (`initVoxWasmCompute()`, `BigInt64Array`/`Float64Array`/`TextEncoder`/`TextDecoder`).
- [x] **P782-03**: Pass `crates/vox-codegen/tests/wasm_compute_differential_test.rs` verifying bit identity for `i64 > 2^53`, `Decimal`, nested ADT `match`, BLAKE3/SHA-3, and fixed-nonce vectors, plus decrypt/auth round-trip & tamper rejection for randomized `OsRng`-nonce AEAD (`CDX-02`).
- [x] **P782-04**: Add adjacent unit tests for every new `pub fn` in `wasm_compute` and `placement.rs`.

### Phase 783 — Unified TursoDB Data Plane (`INSERT ... RETURNING`, `flush_sync` & 3 Browser Topologies)
- [x] **P783-01**: Migrate all production `last_insert_rowid` sites across `crates/vox-db/src/` to atomic `INSERT ... RETURNING <id_or_rowid>` (handling `INSERT OR IGNORE` conflict `SELECT` safely inside transactions) and update `crates/vox-db/src/lib.rs` doc comments.
- [x] **P783-02**: Add `VoxDb::flush_sync` (`db.push().await?` when `sync_db` is present) and `VoxDb::close` in `crates/vox-db/src/store/open.rs` with unit tests.
- [x] **P783-03**: Add mutation-tested `crates/vox-db/tests/no_last_insert_rowid_contract.rs` banning `last_insert_rowid` in production `crates/vox-db/src/**/*.rs`.
- [x] **P783-04**: Ship `crates/vox-codegen/src/turso_web/mod.rs` generating `local-first` (OPFS + `@tursodatabase/sync-wasm` Dedicated Worker + `navigator.locks` + `_headers`), `client-server` (typed RPC), and `ephemeral` (`:memory:`) artifacts plus static `SearchIndex` FTS5 warning/guard.

### Phase 784 — First-Class 2-Lane Python AI Engine
- [x] **P784-01**: Author 7 curated zero-`any` AI `.vox.pyi` sidecars under `contracts/python/sidecars/` (`safetensors.torch`, `onnxruntime`, `tokenizers`, `transformers`, `sentence_transformers`, `numpy`, `polars`).
- [x] **P784-02**: Add `std.tensor.load_safetensors` & `std.tensor.load_onnx` alongside `.pt2` (keeping `pickle`/`torch.load` permanently denied), validating extensions in `eval/tensor_model.rs`.
- [x] **P784-03**: Add `std.array` `.astype_f32()` and compile-time `E-WEBGPU-F64-UNSUPPORTED` rejection when `Array[f64]` is passed to a WebGPU model; add `PlotPlan::to_svg()` deterministic SVG renderer (`std.plot.to_svg()`).
- [x] **P784-04**: Ship `crates/vox-compiler/tests/python_ai_two_lane_test.rs` passing all 15 canonical Python AI/data workflows.

### Phase 785 — 12-Dimension Empirical Benchmark Harness
- [x] **P785-01**: Implement `crates/vox-codegen/src/v14_benchmarks.rs` (with unit tests) measuring all 12 dimensions (`syntax_k`, `bpe_token_efficiency`, `compile_time_catch_ratio`, `llm_efficacy_contract`, `compiled_output_bytes`, `ui_reactivity_profile`, `wasm_compute_plane`, `tursodb_data_plane`, `interp_mode_latency_ms`, `compile_and_bundle_latency_ms`, `react19_ecosystem_interop`, `python_ai_interop`).
- [x] **P785-02**: Generate and validate `contracts/reports/v14-sovereign-web-benchmarks.v1.json` via `crates/vox-codegen/tests/v14_sovereign_benchmarks_test.rs`.
- [x] **P785-03**: Confirm `100%` `compile_time_catch_ratio`, `20/20` React 19 interop, `15/15` Python AI interop, `0` TursoDB `Misuse`/rowid errors, and positive `Syntax-K`/token savings.
- [x] **P785-04**: Document exact benchmark environment, schema version, and reproducible run command in the report JSON.

### Phase 786 — Docs, `voxlang.org`, Federated READMEs, Codex Audit & Closure
- [x] **P786-01**: Update `browser-deployment-beyond-dual-delegation-research-2026.md`, `sovereign-browser-execution-roadmap-2026.md`, `where-things-live.md`, and shared memory with Path A shipped architecture and measured 12-dimension report values.
- [x] **P786-02**: Update `docs-astro/src/data/inside-codex.ts`, `presets.json`, `VoxPlayground.astro`, `runtime.txt`, `README.md`, `crates/vox-gui/README.md`, and `docs-astro/README.md` (replacing retired Svelte/`svelte-ts` references with unified `--target=web` while keeping `eval.voxlang.org` and `.webp` asset links intact).
- [x] **P786-03**: Execute Doubt-Driven Development Cycle 3 live code adversarial review via OpenAI Codex CLI (`codex exec --sandbox read-only --ephemeral`), reconcile and fix all `Valid + actionable` findings in `REVIEWS.md` and `DOUBT-RECONCILIATION.md`.
- [x] **P786-04**: Pass all targeted `nextest`, `clippy -D warnings`, `vox-arch-check`, `retired-symbol-check`, `check-links`, and `vox-doc-pipeline --lint-only` gates; write `v14.0-MILESTONE-AUDIT.md` (`status: passed`, `28/28`).

---

## Traceability

| Requirement | Phase | Status |
| :--- | :--- | :--- |
| `P780-01..04` | Phase `780` | Complete |
| `P781-01..04` | Phase `781` | Complete |
| `P782-01..04` | Phase `782` | Complete |
| `P783-01..04` | Phase `783` | Complete |
| `P784-01..04` | Phase `784` | Complete |
| `P785-01..04` | Phase `785` | Complete |
| `P786-01..04` | Phase `786` | Complete |
