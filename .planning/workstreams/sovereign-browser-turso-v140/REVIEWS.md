# External Cross-Model Adversarial Reviews — Milestone `v14.0`

**Workstream:** `sovereign-browser-turso-v140`  
**Phase Range:** `780–789`

---

## Cycle 2 — OpenAI Codex CLI (`codex exec --sandbox read-only --ephemeral`)

- **CLI Version:** `OpenAI Codex v0.175.0`
- **Model:** `gpt-6-luna`
- **Session ID:** `01a2d52d-2691-7f63-b306-6c875ec619cf`
- **Duration:** `1m20s` | **Tokens Used:** `71,057` | **Exit Code:** `0`
- **Input Protocol:** `ARTIFACT + CONTRACT` only (no `CLAIM`, no Cycle 1 reasoning leaked; read-only sandbox against live `/Users/brbrainerd/dev/vox`).

### Verbatim Review Output

1. **CDX-01 — Critical** — The proposed `wasm-playground` profile cannot exclude the native dependencies it names. The requirement says to exclude `reqwest`, `tokio`, `vox-secrets`, `vox-config`, `vox-python-bridge`, `syn`/`prettyplease`, `bzip2`, and `zstd` (`REQUIREMENTS.md:74`). But `vox-compiler` declares those as unconditional dependencies and has no opt-in feature definitions beyond `default = []` (`crates/vox-compiler/Cargo.toml:8-50`); `vox-codegen` likewise has no feature-gated dependency path for its unconditional `vox-compiler`, `bzip2`, `zstd`, `vox-secrets`, `vox-config`, `syn`, and `prettyplease` dependencies (`crates/vox-codegen/Cargo.toml:12-39`). A profile cannot remove unconditional Cargo dependencies, so the stated pure-Rust WASM build is not achievable as specified. **Fix:** first make native-only dependencies optional and gate their code paths, then define and verify the playground feature graph, including target-specific dependency checks.

2. **CDX-02 — Warning** — The 4-way *bit-identity* gate includes randomized AEAD output, so it will fail for correct implementations. The roadmap requires bit identity across Interpreter, RustAxum, ESM, and WASM for `vox-crypto` hashes/AEAD (`ROADMAP.md:103`). The current AEAD function generates a fresh `OsRng` nonce for every encryption and prefixes it to the ciphertext (`crates/vox-crypto/src/facades.rs:145-155`). Equivalent encryptions therefore need not have identical bytes, regardless of backend correctness. **Fix:** keep byte-for-byte differential checks for deterministic operations and fixed crypto test vectors; for AEAD, verify successful decryption and authentication, or use a test-only injected deterministic nonce source.

3. **CDX-03 — Warning** — The Tier-B durability gate does not exercise the failure mode that can lose acknowledged writes. Tier B is specified as an in-memory VFS persisted through IndexedDB snapshots (`ROADMAP.md:115-116`), while the contract requires zero silent data loss. Its exit gate tests persistence across reload and multi-tab transactions, but does not require abrupt Worker termination or browser shutdown between a committed transaction and snapshot persistence (`ROADMAP.md:118`). The spec also does not define when a write is acknowledged as durable relative to that snapshot. **Fix:** define the durability acknowledgment boundary and add crash-injection tests that terminate the Worker at each persistence boundary, verifying recovery or an explicit failure before acknowledging the write.

---

## Wave 4 — Internal Fresh-Context Adversarial Code Review (`Gemini Neon (High)`)

- **Workflow Agent:** `2f4d3eb8-346d-4d38-88b0-5224f107a0b9` (`safe=False`, `findings=13`)
- **Input Protocol:** `ARTIFACT + CONTRACT` only against live working tree across Phases `780–786`.
- **Summary of 13 Findings (all 12 actionable items fixed in Wave 5 / Wave 5b; item 13 preserved shared-worktree boundary):**
  1. `[critical]` `crates/vox-cli-research/src/ci_helpers/syntax_k.rs:263-309` — stale Svelte 5 `>= 55%` emitted-savings gate.
  2. `[critical]` `crates/vox-codegen/src/turso_web/mod.rs:422-552` — Tier-B IndexedDB snapshot fallback lacked startup restore, `initPromise` dedup, non-empty export guard, and `close` lease/flush.
  3. `[critical]` `crates/vox-codegen/src/wasm_compute/mod.rs:204-555` — silent `0_i64` stubs, `Decimal` scale-6 bug, 1-byte aligned `vox_wasm_alloc`, poisoned `wasmInitPromise`.
  4. `[critical]` `crates/vox-cli/src/commands/build.rs:412-436` — `BuildTargetArg::Web` collapsed to `Fullstack` without emitting `vox-signals.ts`, `wasm-compute/`, or `turso-worker.ts`.
  5. `[high]` `crates/vox-compiler/src/typeck/checker/expr.rs:695-760` — `load_safetensors`/`load_onnx` capability check, variable-tracked `to_device("webgpu")`, `eval/` wiring, data-driven `PlotPlan::to_svg()`.
  6. `[high]` `crates/vox-cli-research/src/pipeline.rs:335-476,836-893` — `E-PLACE-BROWSER-CAP` omitted `Fs`/`Env`/`Python`; double-parse in `format_check_for_llm_{json,compact}`.
  7. `[high]` `crates/vox-codegen/src/v14_benchmarks.rs:774-797,1020-1085` — proxy topology guard check and unverified `ledger_kernel` lowering.
  8. `[high]` `docs-astro/src/data/playground/vuv/ui.tsx:1-62` — stale Svelte 5 `.svelte` content inside React 19 playground preset 4.
  9. `[medium]` `crates/vox-codegen-ts/src/vox_signals_emit.rs:207-237,350-379` — diamond glitch in `createVoxComputed` and impure `getSnapshot` in `useVoxComputed`.
  10. `[medium]` `docs/src/how-to/how-to-author-views.md:284-372` (+ `vox-web-stack.md`, `tut-ui-integration.md`, `vuv-v2-ssot`, `cli_args.rs:62`, `README.md`) — stale deleted Svelte target references.
  11. `[medium]` `docs/src/architecture/{browser-deployment-beyond-dual-delegation-research-2026,sovereign-browser-execution-roadmap-2026}.md` — pre-v14.0 trap tense, unshipped Path B ESM/Portal/Pyodide claims, `@uses(webgpu)` -> `@uses(gpu_compute)`, `on_click={...}` syntax.
  12. `[medium]` `crates/vox-codegen/src/web_ir/validate_extern_box.rs:352` — `@vuv_audited`/`intrinsic_min_w`/`intrinsic_min_h` unreachable from `.vox` source.
  13. `[low]` `docs/src/api/vox-orchestrator-mcp.generated.md` & root stray files — unrelated shared-worktree files (untouched per no-revert/no-delete rules).

---

## Cycle 3 — Post-Implementation Live Code & Benchmark Audit (OpenAI Codex CLI)

- **CLI Version:** `OpenAI Codex v0.175.0`
- **Model:** `gpt-6-luna`
- **Session ID:** `01a2d5ec-df50-7701-b4bf-5542b766cf05`
- **Duration:** `2m47s` | **Tokens Used:** `137,100` | **Exit Code:** `0`
- **Input Protocol:** `ARTIFACT + CONTRACT` only (no `CLAIM`, read-only sandbox against live `/Users/brbrainerd/dev/vox`, scoped to `v14.0` Path A files).

### Verbatim Review Output

- **High** — The advertised IndexedDB fallback cannot preserve or restore database state. [turso_web/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/turso_web/mod.rs:468) opens `:memory:` when `crossOriginIsolated` is false; [turso_web/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/turso_web/mod.rs:428) writes an empty snapshot when `exportSnapshot` is absent, and initialization never reads a saved slot or imports a snapshot. A reload therefore loses local data while the generated code and docs describe a persistent snapshot fallback. Implement snapshot restore with a required supported export/import API, or report this tier as ephemeral.

- **High** — Unsupported compute functions are emitted as runtime panics instead of being rejected. [wasm_compute/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/wasm_compute/mod.rs:289) substitutes `unimplemented!` when lowering fails; [wasm_compute/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/wasm_compute/mod.rs:509) has no `Match` lowering. This directly contradicts P782-03’s nested ADT `match` support. The differential test checks interpreter results and generated signatures, but does not execute the emitted code ([wasm_compute_differential_test.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/tests/wasm_compute_differential_test.rs:153)). Reject unsupported HIR at compile time or implement lowering, then test the generated function’s behavior.

- **High** — Decimal values can silently change during WASM boundary conversion. [wasm_compute/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/wasm_compute/mod.rs:283) decodes every Decimal parameter at scale 6, and [wasm_compute/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/wasm_compute/mod.rs:319) truncates outputs to that scale and maps failed `i64` conversion to zero. Preserve the Decimal representation across the ABI or reject out-of-range/precision-losing conversions with an error; add tests that exercise generated output.

- **High** — The report’s “20/20 React 19 packages” is based on hand-written declarations, not those packages’ actual type definitions. The benchmark defines simplified inline fixtures at [v14_benchmarks.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/v14_benchmarks.rs:1516) and counts extraction success at [v14_benchmarks.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/v14_benchmarks.rs:1628). The test likewise passes fixture strings into the importer ([react19_ecosystem_interop_test.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/tests/react19_ecosystem_interop_test.rs:464)). The JSON and docs claim package-level end-to-end verification. Use pinned real package `.d.ts` inputs and compile the generated wrappers with TypeScript, or label these as synthetic fixtures.

- **High** — The benchmark labels interpreter-versus-native timing as WASM compute performance without running WASM. [v14_benchmarks.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/v14_benchmarks.rs:1099) times `native_i64_ledger_kernel` against the Vox interpreter; it never builds or executes the emitted module. The reported `emitted_wasm_bundle_bytes` is the sum of generated text artifacts, including Cargo.toml and TypeScript ([v14_benchmarks.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/v14_benchmarks.rs:1068)). Rename these measurements to match what they measure, or build and run the WASM binary and report its actual size and timing.

- **Medium** — The generated `local-first` worker does not coordinate transactions when `navigator.locks` is unavailable. It broadcasts a `"lease-request"` but immediately runs the operation ([turso_web/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/turso_web/mod.rs:405), [turso_web/mod.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/turso_web/mod.rs:419)); no receiver waits for or grants a lease. Multiple workers can then mutate the fallback database concurrently. Implement a real fallback lock protocol or fail clearly when the required lock API is absent.

- **Medium** — The emitted benchmark’s `llm_efficacy_contract` presents unmeasured contract values as results. [v14_benchmarks.rs](/Users/brbrainerd/dev/vox/crates/vox-codegen/src/v14_benchmarks.rs:924) derives coverage from the small static catch fixture set and hard-codes `paired_mcnemar_min_tasks`, pass-at-k targets, repair turns, and test name at lines 927–932; it does not run the claimed paired task evaluation. Mark these as targets/configuration rather than measured results, or run and record the evaluation.

- **Low** — P783-02 asks for unit tests for `flush_sync` and `close`, but the new unit-test module in [open.rs](/Users/brbrainerd/dev/vox/crates/vox-db/src/store/open.rs:694) contains no such tests. The benchmark integration test exercises them, but does not cover sync-backed push behavior or close’s error propagation. Add focused unit tests for local and sync-backed stores.

There are **no production `last_insert_rowid` call sites** in `crates/vox-db/src/`; the remaining executable call is inside a `#[cfg(test)]` module at [pool.rs](/Users/brbrainerd/dev/vox/crates/vox-db/src/pool.rs:140). I found **no stale deleted Svelte target references in the listed v14-owned surfaces**; the roadmap mentions the removed crate only while describing its removal. I found no `mermaid` fences or `vox:skip` markers in the listed documentation.
