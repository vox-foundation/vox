# Doubt-Driven Development (DDD) Reconciliation Ledger — Milestone `v14.0`

**Workstream:** `sovereign-browser-turso-v140` (`Phases 780–789`)  
**Date:** 2027-01-01  
**Protocol:** Two independent adversarial fresh-context cycles given `ARTIFACT + CONTRACT` only (`CLAIM` and prior reasoning strictly withheld). Every finding verified against live repository files before classification (`1. Contract misread` -> `2. Valid + actionable` -> `3. Valid trade-off` -> `4. Noise`).

---

## Cycle 1 — Single-Model Fresh-Context Adversarial Review

**Reviewer:** `research` subagent (`Adversarial Architecture Auditor`, conversation `4a0125c6-4f2a-4d27-9caa-efe35548d964`)  
**Result:** 100% of substantive findings (`C1-1.1` through `C1-6.3`, grouped across 6 architectural areas) were verified against live source and reconciled directly into the Milestone `v14.0` specs prior to Cycle 2 Codex review.

| Area | IDs | Classification | Live Evidence Caught | Reconciled Plan Fix |
| :--- | :--- | :--- | :--- | :--- |
| **Target Matrix & Deletions** | `C1-1.1`..`1.4` | Valid + actionable | `vox-rn-codegen` (`lib.rs:39,95,177`, `component.rs:415-447`) and `web_ir/lower.rs:28-31` call `codegen_ts` internals; `marquee_app/src/main.tsx:3-7` needs runtime `zod_emit`; `vox-codegen -> vox-rn-codegen` creates Rule 17 cycle; 6+ gates check deleted crate paths; `Target::RustAxum` `"rust-axum"` ID pinned in `canonical-ladder.v1.yaml`. | **Phases `780` & `787`:** Extract `codegen_shared` + `contract_emit` (incl. `zod_emit`) first; keep `Target::MobileRn` non-cyclic; keep `"rust-axum"`; atomic gate cleanup in Phase `787`. |
| **`WebIR`, Bundler, `vox check` & React 19** | `C1-2.1`..`2.6` | Valid + actionable | `WebIrModule` (`web_ir/mod.rs:178-295`, `lower.rs:12-42`) pre-flattens strings, rewrites `className`/`onClick`, uses raw-JSX `DomNode::Expr`, and lacks `DefId` ownership; `oxc` absent from `Cargo.toml` (`swc_*` parser-only); npm `react` is CJS; `createRoot` per island severs Context/`useId`/FocusScope & breaks React 19 unmount; `EmissionProfile::web_ir_as_diagnostics` has `0` prod callers (`vox check` skips all 35 VUV v2 passes). | **Phases `780–783`:** Wire `EmissionProfile` + `TokenRegistry` + `Vox.toml` into `vox check`/`vox-lsp`; upgrade to **WebIR v2**; explicit Zero-Node pure-Vox lane vs JS-Interop Lane (`Node + pnpm`, TS Compiler API `.vox.types.json`, CJS->ESM pre-bundle); Fiber-preserving `ReactDOM.createPortal` `<VoxMount>` & `__voxSharedReactRoot`; mandatory `intrinsic_min_w`/`min_h` or `@vuv_audited`. |
| **WASM Compute Plane** | `C1-3.1`..`3.4` | Valid + actionable | Routing all `Placement::Shared` into WASM penalizes tiny helpers while `Compute` breaks GUI callers (`placement.rs:14-120,384-396`); `vox-crypto` uses `std`/`OsRng` and `rust_decimal` enables `db-diesel-postgres`; direct raw-opcode crypto violates `AGENTS.md`; `wasm:js-string` lacks full WebKit support; async WASM init races sync signals. | **Phase `784`:** Orthogonal `ComputeLowering::{InlineEsm, WasmExport}`; `wasm32`-clean `vox-crypto` (`@uses(random)` host entropy) + `rust_decimal` feature split; universal `TextEncoder`/`TextDecoder` baseline; pre-mount `await __voxWasmReady`. |
| **TursoDB Data Plane** | `C1-4.1`..`4.6` | Valid + actionable | Turso MVCC fails on `127` `AUTOINCREMENT` defs (`2026-09-22-voxdb-turso-pooling-and-mvcc-recommendation.md:45-50`); `VoxDbPool` drops writes `-71%` & corrupts `:memory:` (`pool.rs:58,155-159`); `RETURNING` fails on `.execute()` (`lib.rs:34-36`) & `INSERT OR IGNORE`; WebKit lacks `COEP: credentialless`; SW header reload breaks `LCP <= 350 ms`; `turso` lacks FTS5; `vox-journal` pulls `std::fs`/`gix`/`openssl-sys`. | **Phase `785`:** Retain `GuardedConnection` (honestly noting `sqlite-shared` ~2.1× raw single-conn write gap); migrate 45+ `last_insert_rowid()` sites to `.query("INSERT ... RETURNING id")` + ban; mandatory `db.push().await`; Worker Tier-A (opt-in `crossOriginIsolated` OPFS+SAB) / Tier-B (Safari/`WKWebView`/iframe IDB-snapshot+Sync); SHA-256 vendored WASM (`VOX_OFFLINE=1`); `SearchIndex` FTS5 static guard; `VoxJournalStore` trait. |
| **Python AI 3-Lane** | `C1-5.1`..`5.4` | Valid + actionable | `std.tensor` loads only `.pt2`; `std.array` `f64` unsupported on WebGPU WGSL; `std.plot` ends in `.save(path)`; general shapes undecidable; sync `.vox.pyi` cannot block main thread on Pyodide (`Atomics.wait` throws); `vox-python-bridge` already pins `arrow-ipc = "=60.1.0"` over `stdio` pipes (raw `mmap` risks `SIGBUS`). | **Phase `786`:** Add `load_safetensors`/`load_onnx` (pickle banned) + `std.plot.to_svg()`/`<PlotView>`; decidable `Tensor[DType, Rank]` + `E-WEBGPU-F64-UNSUPPORTED`; async `Result[T, PyError]`/`Stream[T]` opt-in SRI Pyodide Worker; safe length-prefixed Arrow IPC streaming. |
| **Playground & CI Tiering** | `C1-6.1`..`6.3` | Valid + actionable | `vox-compiler`/`vox-codegen` pull native/C deps (`keyring`, `gix`, `reqwest`, `tokio`, `bzip2`, `zstd`); `<VoxPlayground />` eager WASM blows `LCP <= 350 ms`/`eagerTotalBytes < 500_000`; opaque iframe breaks OPFS while `allow-same-origin` creates XSS; 12-metric PR CI blows 30-min cap & risks paid LLM egress. | **Phases `788–789`:** Pure-Rust `wasm-playground` feature gate (`< 600 KB` Brotli), lazy-load on first interaction (`0` eager bytes on `/`), isolated sandbox origin (`sandbox.voxlang.org`/`eval.voxlang.org` with in-memory TursoDB); Tier-1 PR CI (`<= 5 min`, `\$0`) vs Tier-2 Nightly (`<= 180 min`, `VOX_LIVE_SPEND_CAP_USD`). |

---

## Cycle 2 — Cross-Model Second Opinion (OpenAI Codex CLI)

**Reviewer:** OpenAI Codex CLI (`v0.175.0`, `gpt-6-luna`, `--sandbox read-only --ephemeral`, session `01a2d52d-2691-7f63-b306-6c875ec619cf`)  
**Full verbatim output:** `REVIEWS.md`  
**Result:** **3 findings (`CDX-01..03`) — 3/3 `Valid + actionable`**, verified directly against live files and patched across `REQUIREMENTS.md`, `ROADMAP.md`, `RESEARCH.md`, both `docs/src/architecture/*.md` pages, and `~/dev/memory/vox-sovereign-browser-execution-architecture.md`.

| ID | Severity | Classification | Live Evidence (Verified) | Plan & Doc Fix Applied |
| :--- | :--- | :--- | :--- | :--- |
| **`CDX-01`** | Critical | Valid + actionable | `crates/vox-compiler/Cargo.toml:8-50` and `crates/vox-codegen/Cargo.toml:12-39` both have only `default = []` and declare `reqwest`, `tokio`, `vox-secrets`, `vox-config`, `vox-python-bridge`, `syn`, `prettyplease`, `bzip2`, `zstd`, `which`, and `rayon` as **unconditional** dependencies. A Cargo feature/profile cannot drop unconditional deps. | Updated `DOCS-IMG-01`, `ROADMAP.md` Phase `789`, `RESEARCH.md`, and both KB docs to require **first refactoring native-only deps to `optional = true` behind `default = ["native"]`** and `#[cfg(feature = "native")]`-gating their call sites, *then* compiling `wasm-playground` with `--no-default-features` and verifying zero native/C crates via `cargo tree -e features --target wasm32-unknown-unknown`. |
| **`CDX-02`** | Warning | Valid + actionable | `crates/vox-crypto/src/facades.rs:145-155` generates a fresh `OsRng` 96-bit nonce per `encrypt(...)` call and prefixes it to ciphertext. Asserting 4-way *bit identity* on fresh randomized AEAD outputs fails on correct implementations. | Updated `WASM-04`, `ROADMAP.md` Phase `784`, `RESEARCH.md`, and both KB docs: keep byte-for-byte 4-way bit identity for deterministic ops (`i64`, `Decimal`, `libm`, ADT `match`, BLAKE3/SHA-3 hashes, and fixed-nonce crypto test vectors); verify randomized AEAD via cross-backend decrypt/auth round-trips + tamper rejection (or test-only deterministic nonce injection). |
| **`CDX-03`** | Warning | Valid + actionable | Tier-B browser TursoDB persistence (Worker in-memory VFS + IndexedDB snapshots) lacked an explicit **durability acknowledgment boundary** and **crash-injection tests** terminating the Worker between transaction commit and snapshot persistence. | Updated `TURSO-04`, `ROADMAP.md` Phase `785`, `RESEARCH.md`, and both KB docs: specify that Tier-B `COMMIT` resolves **only after** atomic two-slot generation-tagged IndexedDB snapshot `transaction.oncomplete` (rolling back partial writes to last complete generation), and require Playwright Worker-termination crash-injection tests at each persistence boundary verifying recovery or pre-ack failure (`0` silent acknowledged-write loss). |

---

## Wave 4 — Internal Fresh-Context Adversarial Code Review (`Gemini Neon (High)`)

**Reviewer:** `Gemini Neon (High)` (workflow agent `2f4d3eb8-346d-4d38-88b0-5224f107a0b9`)  
**Result:** 13 concrete live-code findings (`F1..F13`) surfaced; **12/12 actionable items fixed** in Wave 5 / Wave 5b (`F13` preserved shared-worktree boundary).

| ID | Severity | Classification | Fix Applied |
| :--- | :--- | :--- | :--- |
| **`F1`** | Critical | Valid + actionable | Updated `run_syntax_k_v11_check` (`crates/vox-cli-research/src/ci_helpers/syntax_k.rs`) and `contracts/eval/syntax-k-v11-baseline.json` to gate on `aggregate_source_savings_pct >= 45.0` and `svelte_emitted_tokens == 0`. |
| **`F2`** | Critical | Valid + actionable | Upgraded `emit_local_first_worker_ts` (`crates/vox-codegen/src/turso_web/mod.rs`) — further hardened in Cycle 3 (`CDX3-01` & `CDX3-06`). |
| **`F3`** | Critical | Valid + actionable | Fixed 8-byte aligned `vox_wasm_alloc`/`dealloc`, `while`/`loop`/`assign`/`if`/`block`/`crypto.*` lowering, and `wasmInitPromise = null` reset in `wasm_compute/mod.rs` — `Match` lowering, `compile_error!`, and lossless UTF-8 `Decimal` ABI completed in Cycle 3 (`CDX3-02` & `CDX3-03`). |
| **`F4`** | Critical | Valid + actionable | Added `BuildTarget::Web` (`vox-config`), mapped `BuildTargetArg::Web` (`cli_args.rs:38`), and wired `emit_signals`, `emit_wasm_compute_artifacts`, and `emit_turso_web_artifacts` into `commands/build.rs`. |
| **`F5`** | High | Valid + actionable | Enforced `@uses(python, fs)` on `load_safetensors`/`load_onnx`, tracked `to_device("webgpu")` across bindings, wired `eval/` runtime, and made `PlotPlan::to_svg()` data-driven (`python_ai_two_lane_test` **16/16** passed). |
| **`F6`** | High | Valid + actionable | Extended `E-PLACE-BROWSER-CAP` to `Fs`/`Env`/`Python`/`Spawn` and eliminated double-parse in `format_check_for_llm_{json,compact}` (`pipeline.rs`). |
| **`F7`** | High | Valid + actionable | Replaced proxy topology guard with temp `Vox.toml` + HIR check and added `while (i < steps)` lowering assertion in `v14_benchmarks.rs`. |
| **`F8`** | High | Valid + actionable | Replaced Svelte 5 `.svelte` contents in `docs-astro/src/data/playground/vuv/ui.tsx` with React 19 TSX + `vox-signals.ts` and updated `source.vox:41`. |
| **`F9`** | Medium | Valid + actionable | Added two-phase dirty propagation (diamond glitch freedom) + memoized pure `getSnapshot` in `vox_signals_emit.rs`. |
| **`F10`** | Medium | Valid + actionable | Updated stale `--target=svelte-ts` / `Target::SvelteTs` refs in `how-to-author-views.md`, `vox-web-stack.md`, `tut-ui-integration.md`, `vuv-v2-ssot`, `cli_args.rs`, and `README.md`. |
| **`F11`** | Medium | Valid + actionable | Corrected §1 audit tense, unshipped Path B claims, `@uses(webgpu)` -> `@uses(gpu_compute)`, `@place(compute)` status, and `on_click=fn() { ... }` syntax in both architecture docs. |
| **`F12`** | Medium | Valid + actionable | Wired `@vuv_audited`, `intrinsic_min_w`, `intrinsic_min_h` from `vox-ast` -> parser -> HIR -> `vox-codegen-ts` -> WebIR lowerer. |
| **`F13`** | Low | Valid trade-off (shared worktree) | Unrelated `docs/src/api/vox-orchestrator-mcp.generated.md`, `libnull.rlib`, and `nohup.out` left untouched per `.agents/rules/00-core.md` #6/#10. |

---

## Cycle 3 — Post-Implementation Live Code & Benchmark Audit (OpenAI Codex CLI)

**Reviewer:** OpenAI Codex CLI (`v0.175.0`, `gpt-6-luna`, `--sandbox read-only --ephemeral`, session `01a2d5ec-df50-7701-b4bf-5542b766cf05`)  
**Full verbatim output:** `REVIEWS.md`  
**Independently verified clean by Codex:** `0` production `last_insert_rowid` call sites in `crates/vox-db/src/`, `0` stale deleted Svelte target references in `v14.0`-owned surfaces, `0` `mermaid` fences, `0` `vox:skip` markers.

| ID | Severity | Classification | Live Evidence & Resolution |
| :--- | :--- | :--- | :--- |
| **`CDX3-01`** | High | Valid + actionable | `turso_web/mod.rs` Tier-B fallback now deduplicates init with `initPromise`, reads/restores highest-generation valid `slot_even`/`slot_odd` via `importSnapshot()`, and throws explicitly if `exportSnapshot`/`importSnapshot` are unavailable instead of writing `new Uint8Array(0)`. |
| **`CDX3-02`** | High | Valid + actionable | `wasm_compute/mod.rs` emits module ADT `enum`/`struct` defs + lowers `HirExpr::Match` & constructors; unsupported HIR pushes to `WasmComputeArtifacts::diagnostics` + emits `compile_error!` (never runtime `unimplemented!`), and `commands/build.rs` bails on non-empty diagnostics. |
| **`CDX3-03`** | High | Valid + actionable | Replaced scale-6 truncating `Decimal` ABI with exact UTF-8 linear-memory `(ptr << 32) \| len` packed `i64` transport (`__vox_wasm_pack_utf8` / `__vox_wasm_unpack_decimal` + `encodeDecimalToWasm` / `decodeDecimalFromWasm` with `vox_wasm_dealloc`). Zero precision loss across all 28 digits. |
| **`CDX3-04`** | High | Valid + actionable | Added `dts_fixture_kind: "hermetic_offline_react19_utility_type_surface_slices"` to `React19EcosystemInteropDimension` in `v14_benchmarks.rs` + synced candid labeling in both architecture docs and memory. |
| **`CDX3-05`** | High | Valid + actionable | Added `emitted_rust_and_ts_scaffold_bytes` and `timing_methodology: "compiled_native_rust_kernel_proxy_vs_hir_interpreter_no_wasmtime_in_loop"` to `WasmComputePlaneDimension` in `v14_benchmarks.rs` + synced candid labeling in docs and memory. |
| **`CDX3-06`** | Medium | Valid + actionable | Serialized `withShortTransactionLease` via an in-worker FIFO promise chain and required `navigator.locks.request` on `local-first` instead of uncoordinated fallthrough; wrapped `close` in lease + final snapshot persist. |
| **`CDX3-07`** | Medium | Valid + actionable | Added `measured_scope: "live_static_catch_diagnostics_and_stage1_cv_digest"` and `paired_eval_protocol_status: "protocol_target_spec_not_executed_in_offline_cargo_test"` to `LlmEfficacyContractDimension` in `v14_benchmarks.rs` + synced docs. |
| **`CDX3-08`** | Low | Noise | `crates/vox-db/src/store/open.rs:852-864` already defines unit tests `flush_sync_returns_false_on_memory_store` and `close_flushes_and_succeeds_on_memory_store` (reviewer stopped reading `mod tests` at line 740). |

---

## Stop Condition Met
- **Cycle 1 (`research` subagent):** 24 spec findings reconciled.
- **Cycle 2 (OpenAI Codex CLI):** 3 spec findings (`CDX-01..03`) reconciled.
- **Wave 4 (`Gemini Neon (High)`):** 13 live-code findings (`F1..F13`) fixed/reconciled.
- **Cycle 3 (OpenAI Codex CLI):** 8 live-code/benchmark findings (`CDX3-01..08`) reconciled (`7` fixed, `1` verified noise).
- Zero open `Critical` or `High` defects remain.

---

## Owner Authorization Gates Preserved (Never Auto-Edit)

Executors across Phases `780–789` must **STOP and propose** rather than auto-editing:
1. `docs/src/architecture/layers.toml`
2. `contracts/ci/crate-edges.allow.v1.json`
3. `contracts/ci/fan-in-snapshot.v1.json`
4. `contracts/crypto/transport-providers.v1.json`
5. `contracts/documentation/kb-facet-backlog.v1.yaml`
6. `human_attested_by` frontmatter / human-only attestations
7. `FULL=1` local test suites (remote CI owns full-suite gates unless explicitly requested)
