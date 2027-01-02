# Research & Deep Codebase Audit — Milestone `v14.0`

**Workstream:** `sovereign-browser-turso-v140`  
**Phase Range:** `780–789`  
**Date:** 2027-01-01  
**Companion KB Docs:**
- `docs/src/architecture/browser-deployment-beyond-dual-delegation-research-2026.md`
- `docs/src/architecture/sovereign-browser-execution-roadmap-2026.md`

---

## 1. Live Codebase Forensics & Hidden Factors Uncovered

A fresh-context adversarial audit against `/Users/brbrainerd/dev/vox` uncovered concrete structural gaps and hidden couplings that would break a naive dual-delegation rewrite:

### 1.1 `vox check` Currently Bypasses All 35 VUV v2 & `EmissionProfile` Checks
- `crates/vox-cli/src/commands/check.rs:86-156` and `crates/vox-cli-research/src/pipeline.rs:331-385` invoke only `vox-compiler`.
- `EmissionProfile::web_ir_as_diagnostics` (`crates/vox-codegen/src/emission_profile.rs:82`) currently has **zero production callers** (only unit tests at lines 297–320).
- `vox check <FILE>` does not load `Vox.toml` deployment topology or `vox.tokens.json` (`TokenRegistry`), so palette, contrast, overlay, touch-target, handler-totality, and browser-capability invariants are skipped until late codegen/build steps.
- **Architectural fix (`Phase 780`):** Wire `project_bundle_from_hir` + `TokenRegistry` + `Vox.toml` + `EmissionProfile::web_ir_as_diagnostics` directly into `vox check`, `vox check --for-llm`, and `vox-lsp` (`vox-cli` already depends on `vox-codegen`).

### 1.2 `WebIrModule` Is Currently a Pre-Flattened String Projection, Not a Semantic Reactive IR
- In `crates/vox-codegen/src/web_ir/mod.rs:178-295` and `crates/vox-codegen/src/web_ir/lower.rs:12-42`:
  - `StateDecl.initial`, `DerivedDecl.expr`, `EffectDecl.body`, and `DomNode::Conditional.predicate` store pre-rendered TypeScript/React strings via `codegen_ts::hir_emit`, erasing reactive signal read/write boundaries (`count` vs `count.get()` / `count.set(...)`).
  - Unsupported view expressions drop into opaque `DomNode::Expr { ts: String }` raw JSX leaves (`mod.rs:244,394`).
  - Element attributes are pre-rewritten to React spellings (`className`, `onClick` via `map_jsx_attr_name` at `lower.rs:13,42`), which are inert in HTML `<template>` nodes.
  - `behavior_nodes` (`mod.rs:184`) is a flat module-wide `Vec<BehaviorNode>` lacking owning component `DefId` and `HirParam` prop lists — forcing `crates/vox-codegen-svelte/src/component.rs:38-80` to bypass `WebIrModule` completely.
- **Architectural fix (`Phase 781`):** Upgrade to **WebIR v2** with `DefId`-keyed `BehaviorNode`, typed `WebIrParam`, structured `WebIrExpr` (`SignalRead`, `SignalWrite`, `SignalUpdate`, `ComputeCall`, `EndpointCall`, etc.), canonical HTML/DOM attributes, and zero raw-JSX `DomNode::Expr` fallbacks.

### 1.3 `vox-rn-codegen` Coupling & Non-Cyclic Target Matrix Consolidation
- `crates/vox-rn-codegen/src/lib.rs:39,95,177` and `component.rs:415-447,501,2003,2102,2165-2169` directly invoke `vox_codegen::codegen_ts::{hir_emit, reactive, screen_inset, mobile_emit, state_machine_emit, zod_emit}`.
- `apps/interop/marquee_app/src/main.tsx:3-7` requires runtime `zod_emit` schemas on `globalThis`, not just `types.d.ts` and `openapi.json`.
- Because `vox-rn-codegen` depends on `vox-codegen`, adding `vox-codegen -> vox-rn-codegen` would trip `vox-arch-check` Rule 17 Tarjan cycle detection and `vox ci crate-edges`.
- Deleting `crates/vox-codegen-svelte/` and `crates/vox-codegen-ts/` breaks 6+ repo gates unless updated atomically: `Cargo.toml:10-11`, `docs/src/architecture/layers.toml:406-418`, `contracts/mens/spoke-scope-policy.v1.yaml:54-97` (`spoke_policy_guard.rs:304` checks path existence on disk!), `crates/vox-compiler/tests/static_contracts/parity_grep_gate.rs:31`, `crates/vox-cli-research/src/ci_helpers/guards.rs:1190`, and `contracts/toestub/{weak-test-baseline,silent-drop-baseline}.v1.json`.
- `Target::RustAxum`'s wire ID `"rust-axum"` (`crates/vox-compiler/src/target.rs:51`) is pinned in `contracts/pipeline/canonical-ladder.v1.yaml` and MENS corpora; keep `"rust-axum"` unchanged.
- **Architectural fix (`Phase 780` & `Phase 787`):** Extract `vox_codegen::codegen_shared` and `vox_codegen::contract_emit` (including `zod_emit`, `openapi_emit`, `types.d.ts`, typed RPC/Tauri client) before removing `vox-codegen-svelte` and legacy `vox-codegen-ts` React app emitters; dispatch `Target::MobileRn` from `vox-cli` (or fold `vox-rn-codegen` inside `vox-codegen`) so zero reverse edge exists.

### 1.4 Two-Tier Toolchain Reality (Zero-Node Pure `.vox` vs JS-Interop Lane)
- `oxc` does not exist in `Cargo.toml` (`oxc-minify` appears only as a Node NAPI dep in `crates/vox-gui/ui/pnpm-lock.yaml:911`).
- `[workspace.dependencies]` (`Cargo.toml:392-395`) carries parser-only `swc_ecma_parser = "41"`, `swc_ecma_ast = "25"`, `swc_ecma_visit = "25"`, and `swc_common = "23"` (no codegen, minifier, JSX transform, or bundler; bumping `swc_common` alone breaks `vox-drift-check` per PR #894).
- Upstream `react`, `react-dom`, `react-dom/client`, and `scheduler` npm packages publish **CommonJS** (`module.exports`), crashing bare browser `<script type="importmap">` with `ReferenceError: module is not defined`.
- Live Vox `extern component` imports (`crates/vox-gui/vox_src/PoliciesView.vox:1-2`, `CommandCatalogForm.vox:1-2`, `GsdStudioView.vox:1-2`) use extensionless `.tsx` paths.
- `swc_ecma_parser` cannot evaluate recursive TS utility types (`ComponentPropsWithoutRef<'button'>`, `Omit<...>`, `PropsWithChildren<T>`) across `node_modules/@types/react`.
- **Architectural fix (`Phases 782–783`):** Make the toolchain contract explicit and honest:
  - **Pure `.vox` Lane (`0` npm `extern component` imports):** **100% Zero-Node / Zero-pnpm.** Pure-Rust ES2024 module emission + embedded `~3 KB` `@vox/web-signals` + `importmap` dev server (`< 50 ms`) + pure-Rust ES module concatenator/tree-shaker over Vox's own emitted AST (zero CJS, zero JSX, zero new Cargo deps).
  - **JS-Interop Lane (`extern component` / `npm:` imports):** Uses `Node + pnpm` (permitted by `AGENTS.md` clean-clone policy). `vox import-types` invokes the TypeScript Compiler API (`ts.createProgram`) to flatten complex `.d.ts` graphs into offline `.vox.types.json` contracts with **zero `any`** (keeping pure-Rust `swc_ecma_parser` for self-contained `.d.ts`/`.tsx` files), and pre-bundles CJS npm deps into `.vox/cache/esm/` once per lockfile hash so dev reloads remain `< 50 ms`.

### 1.5 Canonical WASM Compute Plane (`Placement` Lattice & `vox-crypto` SSOT)
- `seed_fn` (`crates/vox-compiler/src/typeck/placement.rs:46-61`) marks every unannotated pure function `Placement::Shared`. Forcing all `Shared` functions into WASM penalizes trivial UI formatters; turning `Compute` into an incompatible specialization triggers `PLACEMENT_CONFLICT` inside GUI callers (`placement.rs:102-120,384-396`).
- `crates/vox-crypto/Cargo.toml:14-24` pulls `aead/std`, `rand/std_rng`, `ed25519-dalek/rand_core`, and `facades.rs` calls `OsRng`/`rand::thread_rng()`/`std::fmt`; `Cargo.toml:329` enables `rust_decimal` `db-diesel-postgres`.
- Reimplementing crypto/Decimal in direct `HIR -> Core WASM` opcodes would violate `AGENTS.md` §Application crypto (*"All hashing/signing/AEAD/KDF MUST call `vox-crypto`"*).
- `wasm:js-string` builtins are unavailable on older WebKit/`WKWebView`, and `WebAssembly.instantiateStreaming` is async while signal initializers run synchronously.
- **Architectural fix (`Phase 784`):** Keep `Placement::{Shared, Native, Gui}` valid for callers and add orthogonal **`ComputeLowering::{InlineEsm, WasmExport}`** cost/annotation lowering; make `vox-crypto` (host-injected `@uses(random)` entropy via `crypto.getRandomValues`) and `rust_decimal` (gating `db-diesel-postgres` out) compile cleanly to `wasm32-unknown-unknown`; use universal `TextEncoder`/`TextDecoder` + TypedArray linear-memory views (`wasm:js-string` progressive opt-in); run `await __voxWasmReady` pre-mount before creating the root `Target::Web` signal tree; check `rustup target add wasm32-unknown-unknown` in `vox doctor --compile-target web`.

---

## 2. TursoDB Everywhere vs Raw SQLite / `sqlite-wasm` Evaluation

Per milestone directive, **TursoDB (`tursodatabase/turso`) stays unified across native and browser** unless proven strictly worse than abandoning Turso entirely.

### 2.1 Honest Engine Comparison

| Criterion | Unified TursoDB (`turso` + `@tursodatabase/database-wasm` + `sync-wasm`) | Raw C `sqlite-wasm` + `rusqlite` Split |
| :--- | :--- | :--- |
| **Native Single-Conn Raw Write Throughput** | `38,399` writes/s (`GuardedConnection`, 128 tasks, measured `2026-09-22`) | ~2.1× faster raw single-conn mutex writes (`sqlite-shared`) |
| **Native Pool / MVCC Status** | `VoxDbPool`: `-71%` (`11,042` writes/s) & `~50%` `:memory:` B-tree corruption; MVCC fails on `127` `AUTOINCREMENT` defs | Mature WAL readers/writers, no Turso MVCC limit |
| **Language & Toolchain Unity** | **100% Rust** core engine; single SQL dialect/migration path across `vox-db`, `vox-sql`, Axum, Tauri, and Web | Dual C/Rust engine divergence (`rusqlite` vs `turso`) |
| **Built-In Vector Search (`vector32`)** | **Native** in engine across server + browser | Requires separate `sqlite-vec` C extension build |
| **Built-In Incremental Cloud Sync** | **Native** `@tursodatabase/sync-wasm` + `EmbeddedReplica` `push()`/`pull()` to `VOX_DB_URL`/`VOX_DB_TOKEN` | Requires third-party sync framework (PowerSync/Electric/CRDT) |
| **Browser COOP/COEP Reality** | `@tursodatabase/database-wasm` expects `SharedArrayBuffer` for OPFS VFS (fails WebKit `COEP: credentialless` without explicit Tier-B fallback) | `opfs-sahpool` works without COOP/COEP headers |
| **FTS5 (`SearchIndex`) Support** | Missing in `turso 0.6` (`not(target_family = "wasm")` Tantivy) | Built into C amalgamation |

**Verdict:** **Keep & unify on TursoDB** (do not abandon Turso). The 2.1× raw single-connection write delta on native microbenchmarks is outweighed by eliminating dual-engine split-brain, preserving native `vector32` + incremental Cloud Sync (`VOX_DB_URL`/`VOX_DB_TOKEN`), and shipping one Rust-aligned database across desktop, server, and browser — **provided every measured Turso trap is explicitly engineered out in `Phase 785`**:

1. **Native `GuardedConnection` Retained:** Do NOT migrate production stores onto `VoxDbPool` or `BEGIN CONCURRENT` MVCC until upstream Turso fixes `:memory:` pool corruption and `AUTOINCREMENT` support (`127` declarations across 21 schema files in `crates/vox-db/src/schema/`).
2. **`INSERT ... RETURNING` Migration:** Eliminate the real `last_insert_rowid()` concurrency race across 45+ call sites (22 files) by switching `.execute(...)` -> `.query("INSERT ... RETURNING id")` (handling `INSERT OR IGNORE` zero-row conflicts with explicit `ON CONFLICT ... DO UPDATE` or fallback `SELECT`, per `crates/vox-db/src/lib.rs:34-36`), plus a regex `[[forbidden_pattern]]` ban in `vox-arch-check`.
3. **Mandatory Shutdown Flush:** Add explicit `db.push().await` on graceful shutdown for `EmbeddedReplica`/`Remote` (fixing 100% unsynced-write loss on exit).
4. **Browser Dedicated Web Worker + Dual Storage Tier Negotiation (Safari/`WKWebView` Safe):**
   - **Never** force `COEP: require-corp` onto `voxlang.org` `/` (breaks cross-origin images/iframes/OAuth popups) and **never** use Service-Worker reload header injection (breaks `LCP <= 350 ms` and Incognito/iframes).
   - **Tier A (`crossOriginIsolated == true`, opt-in `[deploy.headers] isolation = "require-corp"` on dedicated PWA routes):** TursoDB WASM OPFS + `SharedArrayBuffer` + `@tursodatabase/sync-wasm` incremental sync.
   - **Tier B (`crossOriginIsolated == false`, Safari, iOS, macOS/iOS Tauri `WKWebView`, embedded iframes, `<VoxPlayground />`):** TursoDB WASM Worker in-memory VFS + **atomic two-slot generation-tagged IndexedDB snapshot persistence** (`COMMIT` resolves **only after** IndexedDB `transaction.oncomplete`, verified by Worker-termination crash-injection tests) + `@tursodatabase/sync-wasm` Turso Cloud sync (with honest `storage_tier: "idb-snapshot" | "opfs-sab" | "ephemeral"` runtime telemetry — zero silent crashes or acknowledged-write loss).
   - **Short-leased multi-tab coordination:** Per-transaction `navigator.locks` + `BroadcastChannel` lease release so background tabs never starve foreground tabs (no Android-unsupported `SharedWorker` dependency).
5. **Offline Vendoring, `SearchIndex` Guard & `VoxJournalStore`:**
   - Vendor SHA-256-pinned Turso WASM runtime artifacts in Vox's offline asset cache (`VOX_OFFLINE=1` compliant, zero mandatory npm fetch for pure `.vox` apps).
   - Statically flag `SearchIndex` on `Target::Web` (`browser-autonomous`) in `feature_matrix.rs` unless backed by Turso `vector32` or Vox's pure-Rust WASM BM25 micro-index.
   - Introduce a pure-Rust `VoxJournalStore` trait (`FsJournal` native, `TursoWorkerJournal` browser WASM) so `vox-journal`'s `std::fs::File::sync_data()` / `gix` / `openssl-sys` chain is never compiled to `wasm32`.

---

## 3. Bidirectional React 19 Ecosystem Interop

- **Failure mode eliminated:** Separate `createRoot(hostEl)` per `@vox/react-island` severs React Context (`QueryClientProvider`, `RouterProvider`, `TooltipProvider`), breaks `useId()` uniqueness, breaks Radix `FocusScope`, and triggers React 19 synchronous `root.unmount()` errors during render commits.
- **Reconciled architecture (`Phase 783`):**
  1. **Inside React hosts (`vox-gui` 33 views / 7+ self-hosted `.vox` surfaces, `marquee_app`):** `<VoxMount>` registers each child `extern component` DOM slot into parent React state and renders it via **`ReactDOM.createPortal(<ExternComp {...props} />, slotEl)` inside the SAME parent React Fiber tree**. Context, hooks, portals (`RomanTooltip`), focus restoration, and `gui_vuv_sync.rs` single-`.tsx` surface parity (`contracts/frontend/surface-ownership.v1.yaml`) stay 100% intact.
  2. **Inside standalone pure-Vox apps importing React islands:** A single hidden top-level React root (`__voxSharedReactRoot`, mounting `<VoxReactProviders>` with configurable Context providers and unmounting via `queueMicrotask`) portals every React island into its Vox DOM slot.
  3. **VUV v2 External Box Contracts:** Require `intrinsic_min_w`/`min_h` or `@vuv_audited` metadata on every `extern component` so VUV v2's `44pt` touch-target and `900x600` layout solvers never go blind (explicitly flagging or waiving `RomanBrassGauge` `24px` height in `RomanTooltip.tsx:314`).
  4. **Type Importer (`vox import-types`):** Pure-Rust `swc_ecma_parser` for self-contained `.d.ts`/`.tsx`; Node TypeScript Compiler API helper in JS-Interop Lane to flatten recursive npm `.d.ts` utility types into offline `.vox.types.json` with **zero `any`**.

---

## 4. First-Class 3-Lane Python AI Library Engine

- **Live gaps found:** `std.tensor` (`crates/vox-compiler/src/typeck/builtins.rs:1990-2016`) only loads `.pt2`; `std.array` (`contracts/python/ecosystem-support.yaml:1-15`) mandates `Array[f64]`, which WebGPU WGSL rejects (`shader-f64` missing on Apple Silicon Metal / mobile); `std.plot` terminates in `.save(png_path)`; `Ty::Array` (`crates/vox-compiler/src/typeck/ty.rs:16`) carries zero rank/dtype slots; synchronous `.vox.pyi` stubs cannot block a browser main thread on async Pyodide (`Atomics.wait` throws); `vox-python-bridge` already pins `arrow-array`/`arrow-ipc = "=60.1.0"` over `stdio` pipes (raw `mmap` risks `SIGBUS` UB on worker crash).
- **Reconciled 3-lane architecture (`Phase 786`):**
  1. **Lane 1 — Browser-Native WebGPU / ONNX Runtime Web (Zero Python Runtime):** `std.tensor.load_safetensors` & `load_onnx` (keeping `pickle`/`torch.load` permanently banned), static `E-WEBGPU-F64-UNSUPPORTED` compile-time error when `f64` hits `@uses(webgpu)` (requiring explicit `.astype(f32)`), and `std.plot.to_svg()` / `<PlotView>` DOM rendering.
  2. **Lane 2 — Opt-In Async Pyodide Worker (`[python.browser] runtime = "pyodide"`):** Lazy-loaded only on routes declaring `@uses(python)`, SRI-pinned, strictly typed as async `Result[T, PyError]` / `Stream[T]` off-main-thread (zero `Atomics.wait` stalls).
  3. **Lane 3 — Native / GPU Host Streaming Bridge (`vox-python-bridge`):** Curated `.vox.pyi` sidecars (`safetensors`, `onnxruntime`, `transformers`, `tokenizers`, `sentence_transformers` + existing `numpy`/`pandas`/`polars`/`scipy`/`torch`/`matplotlib`) with decidable `Tensor[DType, Rank]` checking (literal constant dim checks + generated entry-boundary dynamic assertions) and safe length-prefixed `arrow-ipc = "=60.1.0"` streaming (eliminating double JSON re-encoding without `unsafe` `mmap` `SIGBUS` risks).

---

## 5. `<VoxPlayground />` WASM Feature-Gating, Origin Isolation & CI Tiering

- `vox-compiler/Cargo.toml:8-50` declares only `default = []` and unconditionally links `vox-secrets` (`keyring`), `vox-config` (`gix`), `vox-python-bridge`, `reqwest/blocking`, `tokio`, `rayon`, `which`, `syn`, and `prettyplease`; `vox-codegen/Cargo.toml:12-39` similarly unconditionally links C-FFI `bzip2`/`zstd`, `vox-secrets`, `vox-config`, `syn`, and `prettyplease`.
- **Fix (`Phase 789`):** First refactor those native-only deps to `optional = true` behind `default = ["native"]` with `#[cfg(feature = "native")]` guards, *then* compile the pure-Rust `wasm-playground` feature profile (`--no-default-features`, verified via `cargo tree -e features --target wasm32-unknown-unknown`) targeting `< 600 KB` Brotli `.wasm`.
- **Frontpage perf (`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts:384-388`):** Ship pre-rendered static outputs in HTML (`0` eager WASM bytes on `/`, preserving `10 Mbps LCP <= 350 ms`, `eagerTotalBytes < 500_000`, `CLS === 0`); fetch `vox-playground-compiler.wasm` lazily on first edit / Run click.
- **Sandbox security:** Run live user previews on a dedicated isolated sandbox origin (`sandbox.voxlang.org` / `eval.voxlang.org`, never `allow-same-origin` on `voxlang.org`) using TursoDB WASM in-memory mode inside the preview iframe.
- **12-Dimension CI Tiering (`Phase 788`):**
  - **Tier 1 (PR CI, `<= 5 min`, deterministic, offline, `\$0` egress):** Syntax-K & BPE token ratchets, static defect catch ratio (`examples/forbidden/` + 35 VUV v2 checks), bundle byte ceilings, Criterion micro-latency guards, deterministic React `.d.ts` fixture type-import tests, and Python `.vox.pyi` substrate/rank/ban tests.
  - **Tier 2 (Nightly / Release Gate, `<= 180 min`, `VOX_LIVE_SPEND_CAP_USD` breaker):** `N >= 100` multi-model `Pass@k` & 1-turn repair paired McNemar test, 20-package real `pnpm` React 19 E2E suite, 15-workflow real Python AI + WebGPU/Pyodide E2E suite, Krausest DOM + WASM compute ratio + TursoDB OPFS/IDB/sync benchmarks, and `interp` vs `compile`/`dev`/`build`/`publish` wall-clock report -> `contracts/reports/v14-sovereign-web-benchmarks.v1.json`.
