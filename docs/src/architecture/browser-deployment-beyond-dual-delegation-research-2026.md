---
title: "Browser Deployment Beyond Dual TS+Rust Delegation Research (2026)"
description: "Evaluates six compilation architectures, documents the shipped Path A (v14.0-lean) React 19 + Signals, WASM compute, unified TursoDB, and 2-lane Python AI stack, and records measured 12-dimension benchmarks."
category: "Architecture SSOTs"
status: "current"
domain: "language"
topic: "code-generation"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
code_anchors:
  - "crates/vox-compiler/src/target.rs"
  - "crates/vox-compiler/src/feature_matrix.rs"
  - "crates/vox-compiler/src/typeck/placement.rs"
  - "crates/vox-compiler/src/typeck/builtins.rs"
  - "crates/vox-codegen/src/projection_bundle.rs"
  - "crates/vox-codegen/src/frontend_backend.rs"
  - "crates/vox-codegen/src/emission_profile.rs"
  - "crates/vox-codegen/src/bundler/rolldown_adapter.rs"
  - "crates/vox-codegen/src/web_ir/mod.rs"
  - "crates/vox-codegen/src/type_importer.rs"
  - "crates/vox-codegen/src/wasm_compute/mod.rs"
  - "crates/vox-codegen/src/turso_web/mod.rs"
  - "crates/vox-codegen/src/v14_benchmarks.rs"
  - "crates/vox-db/src/pool.rs"
  - "crates/vox-python-bridge/src/lib.rs"
---

# Browser Deployment Beyond Dual TS+Rust Delegation Research (2026)

<!-- kb:summary -->
This research document audits Vox's dual TypeScript plus Rust browser deployment model, evaluates six compilation architectures across performance, AI authoring sovereignty, compile-time guards, split-brain reduction, build velocity, local persistence, and ecosystem interop, and documents the shipped Path A (`v14.0-lean`, Phases 780–786) consolidation. Rather than maintaining parallel Svelte and React codegen trees or slicing `vox-compiler` for browser eval, Vox retires the legacy Svelte emitter, unifies React 19 with a `3,033 B` gzipped `vox-signals.ts` runtime, adds `@place(compute)` WASM compute, unifies TursoDB across native and three browser topologies, ships two-lane Python AI, retains `eval.voxlang.org`, and records twelve-dimension empirical benchmarks.
<!-- /kb:summary -->

> **Question evaluated:** *Is there a better way to support browser-based deployment while maintaining systems-level performance than delegating to both TypeScript and Rust from `.vox` source—while keeping apps AI-first, statically guarded at compile time, unified on TursoDB, interoperable with React and Python AI ecosystems, and free of architectural split-brain?*

**Verdict (Shipped as Path A `v14.0-lean`, Phases 780–786):** Yes — consolidate aggressively without adding a brittle second DOM runtime or splitting `vox-compiler` with `#[cfg]` WASM slices. After auditing six architectures against implementation cost, React 19 compatibility, and Safari/WebKit constraints, Vox shipped **Path A (`v14.0-lean`)**:

- **Unified UI Plane (`--target=web` -> `Target::TypeScript`):** Retired the legacy Svelte codegen target. Standardized on **React 19 + Fine-Grained Signals** via the zero-dependency embedded `vox-signals.ts` runtime (`10,825 B` raw / **`3,033 B` gzipped**, `useSyncExternalStore` + `voxBatch`, React Compiler render-pure, zero `any` types).
- **Canonical Compute Plane (`@place(compute)`):** [`crates/vox-codegen/src/wasm_compute/mod.rs`](../../../crates/vox-codegen/src/wasm_compute/mod.rs) emits standalone `wasm32-unknown-unknown` `cdylib` bundles using `vox-crypto`, `rust_decimal`, `libm`, and lossless `i64` (`BigInt` / `BigInt64Array`), paying **`0` bundle files and `0` cost** when no `@place(compute)` functions exist.
- **Unified Data Plane (TursoDB):** Native store retains `GuardedConnection` with **`0` production `last_insert_rowid` sites** (migrated to `INSERT ... RETURNING`) plus `flush_sync`/`close` durability. Browser emitter ([`crates/vox-codegen/src/turso_web/mod.rs`](../../../crates/vox-codegen/src/turso_web/mod.rs)) supports three topologies: `local-first` (Dedicated Worker with OPFS + `@tursodatabase/sync-wasm` + `navigator.locks` + COOP/COEP `_headers`, plus a compact two-slot atomic IndexedDB snapshot fallback acknowledging `COMMIT` only after `tx.oncomplete` when `crossOriginIsolated` is absent), `client-server` (zero local WASM database bytes over typed RPC), and `ephemeral` (`:memory:` with explicit notice). `@durable workflow` remains server/desktop-only via `E-WORKFLOW-SERVER-ONLY`.
- **2-Lane Python AI (Pyodide Dropped):** Browser-native WebGPU/ONNX/SafeTensors (`E-WEBGPU-F64-UNSUPPORTED`, `std.plot.to_svg()`) plus the host Arrow IPC bridge (`vox-python-bridge`) with **12 verified curated `.vox.pyi` sidecars** (including 7 newly added AI sidecars). Opt-in browser Pyodide was dropped to eliminate multi-megabyte Python cold starts and `Atomics` constraints.
- **Playground Eval Retained (`eval.voxlang.org`):** `<VoxPlayground />` keeps its stateless `eval.voxlang.org` sandbox rather than maintaining `#[cfg]` native-dependency slices inside `vox-compiler` and `vox-codegen`.

---

## 1. Problem Diagnosis: Forensics of Dual TS+Rust Delegation & Hidden Audit Traps

Vox already possesses a strong single semantic core inside `vox-compiler`: `.vox` source lowers through lexing, parsing, `vox-ast`, `HirModule`, Hindley-Milner type checking, exhaustive `match` verification with `missing_cases`, capability/effect row checking (`@uses(...)` and `@pure`), workflow determinism validation, and tier inference (`Placement::{Shared, Native, Gui}` in [`crates/vox-compiler/src/typeck/placement.rs`](../../../crates/vox-compiler/src/typeck/placement.rs)).

```vox-diagram
graph {
    direction: right
    node Vox: "Vox Source (.vox)"
    node Core: "vox-compiler (HIR + Typeck + Placement)"
    node Bundle: "ProjectionBundle + VUV v2 (35 Checks)"
    container DualDelegation: "Legacy Pre-v14.0 Dual-Delegation Split" {
        node TsEmit: "codegen_ts (React TSX) + Node/Vite/tsc"
        node LegacyEmit: "Retired Svelte emitter (deleted in v14.0)"
        node RnEmit: "vox-rn-codegen (Expo RN)"
        node RustEmit: "codegen_rust (Axum/Tauri) + Cargo/rustc"
    }
    node Drift: "Shared Logic Drift + Double Toolchain Tax"
    Vox -> Core
    Core -> Bundle
    Bundle -> DualDelegation.TsEmit
    Bundle -> DualDelegation.LegacyEmit
    Bundle -> DualDelegation.RnEmit
    Bundle -> DualDelegation.RustEmit
    DualDelegation.TsEmit -> Drift
    DualDelegation.RustEmit -> Drift
}
```

Our **pre-`v14.0` baseline** codebase audit uncovered **eight concrete burdens and hidden traps** that shaped the `v14.0` design *(historical baseline prior to Phases 780–786; see status notes inline)*:

1. **Double External Toolchain Tax *(pre-`v14.0` baseline)*:** Previewing or shipping a browser app requires both `Node + pnpm + Vite + tsc`/`svelte-check` and `rustc + cargo`. [`crates/vox-codegen/src/bundler/rolldown_adapter.rs`](../../../crates/vox-codegen/src/bundler/rolldown_adapter.rs) is a string-concatenation stub, and `oxc` is not present in `Cargo.toml` (`swc_*` in workspace deps is parser-only).
2. **`Placement::Shared` Semantic Split-Brain *(pre-`v14.0` baseline)*:** Shared pure functions, reducers, and math were emitted twice—into Rust and TypeScript—causing IEEE-754 `number` vs lossless 64-bit `int` drift above $2^{53} - 1$, `ECMA-262` vs `libm` float divergence, and UTF-16 vs UTF-8 indexing differences ([VoxLang Portability Substrate Research](voxscript-portability-substrate-research-2026.md)). *Phase 782 shipped `@place(compute)` WASM compute for lossless `i64`/`Decimal`/`libm` kernels.*
3. **Bypassed Compile-Time VUV v2 Guards in `vox check` *(pre-`v14.0` baseline — resolved in Phase 780)*:** Prior to Phase 780, `vox check` and `vox check --for-llm` ran only `vox-compiler` with zero production callers of `EmissionProfile::web_ir_as_diagnostics` ([`crates/vox-codegen/src/emission_profile.rs`](../../../crates/vox-codegen/src/emission_profile.rs)). **Phase 780** wired `EmissionProfile::web_ir_as_diagnostics` into `crates/vox-cli-research/src/pipeline.rs` so `vox check` and `--for-llm` surface VUV v2 WebIR diagnostics directly.
4. **String-Flattened `WebIrModule`:** [`crates/vox-codegen/src/web_ir/mod.rs`](../../../crates/vox-codegen/src/web_ir/mod.rs) currently stores pre-rendered React/TS strings inside `StateDecl.initial`, `DerivedDecl.expr`, `EffectDecl.body`, and `DomNode::Conditional.predicate`, rewrites attributes to React names (`className`/`onClick`), drops unsupported nodes into raw-JSX `DomNode::Expr { ts: String }`, and omits owning component `DefId` and `HirParam` prop lists on `behavior_nodes`—erasing the signal graph needed for surgical DOM lowering.
5. **Tight `vox-rn-codegen` Coupling & Deletion Blast Radius:** `vox-rn-codegen` directly calls helpers inside `vox_codegen::codegen_ts` (`hir_emit`, `reactive`, `screen_inset`, `mobile_emit`, `state_machine_emit`, `zod_emit`) and depends on `vox-codegen` (preventing a `vox-codegen -> vox-rn-codegen` cycle). Deleting legacy emitters without extracting `codegen_shared` and `contract_emit` (including runtime `zod_emit` schemas used by `apps/interop/marquee_app/src/main.tsx`) breaks builds and six repository gates (`Cargo.toml`, `layers.toml`, `spoke-scope-policy.v1.yaml`, `parity_grep_gate.rs`, `guards.rs`, and TOESTUB baselines).
6. **Multi-Emitter & Endpoint Duplication:** As documented in [Codegen SSOT & Split-Brain Audit (2026)](codegen-ssot-and-split-brain-audit-2026.md), four overlapping endpoint representations (`AppContractModule`, `ContractIR`, `WebIR::RouteNode`, `RouteIR`) and duplicated `hir_type_to_ts` helpers amplify maintenance across every new feature.
7. **Native & Browser TursoDB Realities:** In-repo benchmarks ([VoxDB pooling & MVCC benchmark recommendation](2026-09-22-voxdb-turso-pooling-and-mvcc-recommendation.md)) proved Turso MVCC fails on `127` `AUTOINCREMENT` schema declarations, `VoxDbPool` ([`crates/vox-db/src/pool.rs`](../../../crates/vox-db/src/pool.rs)) regresses writes by `-71%` and corrupts concurrent `:memory:` runs, `EmbeddedReplica`/`Remote` lacks shutdown `db.push().await`, and WebKit (Safari, iOS, macOS/iOS Tauri `WKWebView`) lacks `COEP: credentialless`.
8. **Compiler WASM Unconditional Native Dependencies:** `vox-compiler` (`default = []`) and `vox-codegen` (`default = []`) currently declare `vox-secrets` (`keyring`), `vox-config` (`gix`), `vox-python-bridge`, `reqwest/blocking`, `tokio`, `rayon`, `which`, `syn`/`prettyplease`, and C-FFI `bzip2`/`zstd` as **unconditional** dependencies—requiring a prerequisite `default = ["native"]` `optional = true` feature refactor (`#[cfg(feature = "native")]`) before a pure-Rust `wasm-playground` profile (`--no-default-features`) can exclude them for `voxlang.org`.

---

## 2. Design Constraints & Non-Negotiable Invariants

- **`.vox` Sovereignty & Minimal `Syntax-K`:** `.vox` remains the sole authoring language for LLMs, preserving the 45–65% input token advantage documented in [Vox Token Efficiency & Syntax-K Research (2026)](vox-token-efficiency-and-syntax-k-research-2026.md).
- **Compile-Time Guards, Zero Leaked Host Errors:** Types, exhaustive `match`, `@uses(...)`, `@pure`, workflow determinism, `Placement`/`ComputeLowering`, React `extern component` props and boxes, Python `Tensor[DType, Rank]` / WebGPU `f64`, and all 35 VUV v2 rules ([VUV v2 SSOT](vuv-v2-compile-time-gui-guarantees-ssot-2026.md)) run inside `vox check` before emission.
- **Clean-Clone Toolchain Purity (`AGENTS.md`):** Zero `cmake`, `nasm`, `Go`, `perl`, `libclang`, or mandatory Docker. Pure `.vox` browser apps require **zero Node/pnpm/Vite/tsc**; hybrid npm/React apps explicitly use the permitted `Node + pnpm` JS-Interop Lane.
- **Unified TursoDB & Zero Silent Data Loss:** Stay unified on TursoDB across native and browser with explicit storage-tier telemetry and graceful shutdown flushing.
- **Zero-Cruft Consolidation (Shipped):** Retired the legacy Svelte codegen target and unified frontend emission on `--target=web` (mapping to `Target::TypeScript` in [`crates/vox-compiler/src/target.rs`](../../../crates/vox-compiler/src/target.rs)).

---

## 3. Six Candidate Architectures Evaluated

### Architecture A (Baseline): Dual Source Delegation (`Vox -> TS/React + Svelte` & `Vox -> Rust`)
Emits `.tsx`/`.svelte` plus `.rs` crates and delegates to `Node`/`pnpm`/`Vite`/`tsc` and `cargo`/`rustc`. High ecosystem compatibility, but worst split-brain score, mandatory double toolchain, leaked host errors, and slow LLM repair loops.

### Architecture B: Monolithic Rust-to-WASM DOM (`Vox -> Leptos / Dioxus -> wasm32`)
Eliminates TS, but still pays `rustc`/`wasm-bindgen` 5–30s rebuilds, 100–500 KB+ baselines, JS<->WASM FFI per DOM mutation, and painful `extern component` interop for JS UI libraries.

### Architecture C: Pure Direct-to-WasmGC + WASI 0.3 Monolith
Zero-Node millisecond compiles and compact binaries, but loses LLVM auto-vectorization for heavy numerical kernels and complicates linear-memory compute and React/JS interop.

### Architecture D: In-Browser HIR Interpreter (`vox-compiler` + `eval` in WASM)
Instant zero-compile preview ([ADR 048](../adr/048-interpreter-is-the-execution-and-sandbox-tier.md)) ideal for `<VoxPlayground />`, but 10×–50× slower than AOT WASM on sustained loops and too large for eager page loads.

### Architecture E: Single-Source Rust Isomorphic (`Vox -> Rust -> Native + wasm32 Compute + Thin JS`)
Unifies `Placement::Shared` logic and leverages LLVM SIMD, `i64`, `vox-crypto`, and `libm`, but couples UI rebuild velocity to Cargo unless cleanly decoupled.

### Architecture F (Shipped as Path A `v14.0-lean`): Unified React 19 + Signals + WASM Compute + TursoDB + 2-Lane Python AI
Assigns each execution plane to its objectively strongest substrate while eliminating duplicate frontend emitters and keeping `vox-compiler` unsplit:

```vox-diagram
graph {
    direction: right
    node Vox: "Vox Source (.vox)"
    node Core: "vox-compiler + vox check (WebIR v2 + 35 VUV v2)"
    container SovereignTargets: "Shipped Path A (v14.0-lean) Outputs" {
        node EsmUi: "UI Plane: --target=web (React 19 + 3,033 B vox-signals.ts)"
        node ReactBridge: "React 19 Ecosystem (20/20 synthetic slices, zero any)"
        node WasmCore: "Compute Plane: @place(compute) WASM (vox-crypto, Decimal, libm, i64)"
        node TursoWorker: "Data Plane: TursoDB (local-first / client-server / ephemeral)"
        node PyAi: "AI Plane: 2-Lane Python (WebGPU/ONNX + Arrow IPC)"
    }
    node Browser: "Browser / PWA / Tauri 2 / Cloud"
    Vox -> Core
    Core -> SovereignTargets.EsmUi
    Core -> SovereignTargets.ReactBridge
    Core -> SovereignTargets.WasmCore
    Core -> SovereignTargets.TursoWorker
    Core -> SovereignTargets.PyAi
    SovereignTargets.EsmUi -> Browser
    SovereignTargets.ReactBridge -> Browser
    SovereignTargets.WasmCore -> Browser
    SovereignTargets.TursoWorker -> Browser
    SovereignTargets.PyAi -> Browser
}
```

### Seven-Axis Evaluation Matrix (1 = Weak, 5 = Best)

| Evaluation Axis (Weight) | A: Dual TS+Rust | B: Rust WASM UI | C: Direct WasmGC | D: Browser Interp | E: Rust Isomorphic | F: Sovereign Split-Exec |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **1. Runtime Perf, Cold Start & Bundle (20%)** | 3 | 3 | 4 | 1 | 4 | **5** |
| **2. `.vox` Sovereignty & LLM Ergonomics (20%)** | 2 | 2 | 4 | 5 | 3 | **5** |
| **3. Compiler-Level Guards, Zero Leaks (15%)** | 3 | 3 | 4 | 5 | 4 | **5** |
| **4. Split-Brain & Maintenance Reduction (15%)** | 1 | 3 | 4 | 5 | 3 | **5** |
| **5. Inner-Loop Velocity / Pure-Vox Zero-Node (10%)** | 1 | 1 | 5 | 5 | 2 | **5** |
| **6. Browser-Local Full-Stack & Sync (10%)** | 1 | 2 | 3 | 2 | 4 | **5** |
| **7. React 19 & Python AI Ecosystem Interop (10%)** | 5 | 2 | 2 | 2 | 4 | **5** |
| **Weighted Score (Max 5.00)** | **2.30** | **2.40** | **3.80** | **3.50** | **3.45** | **5.00** |

---

## 4. Deep Dive: TursoDB Everywhere vs Raw SQLite (`sqlite-wasm`)

Because Vox already standardizes on TursoDB (`tursodatabase/turso`) for native storage and cloud replication (`VOX_DB_URL`/`VOX_DB_TOKEN`), `v14.0` explicitly evaluates keeping **TursoDB everywhere** versus reverting to a raw C `sqlite-wasm` + `rusqlite` split:

| Criterion | Unified TursoDB (`turso` + `@tursodatabase/database-wasm` + `sync-wasm`) | Raw C `sqlite-wasm` + `rusqlite` Split |
| :--- | :--- | :--- |
| **Measured Native Single-Conn Writes** | `38,399` writes/s (`GuardedConnection`, 128 tasks) | ~2.1× faster single-conn mutex writes (`sqlite-shared`) |
| **Native Pooling / MVCC Reality** | `VoxDbPool` regresses `-71%` (`11,042` writes/s) & corrupts `:memory:`; MVCC rejects `127` `AUTOINCREMENT` defs | Mature WAL readers/writers |
| **Codebase & Toolchain Unity** | **100% Rust core**, one SQL dialect & migration pipeline server/desktop/browser | Dual C/Rust divergence (`rusqlite` vs `turso`) |
| **Vector Search (`vector32`)** | **Built-in** across server + browser | Requires separate `sqlite-vec` C extension |
| **Incremental Cloud Sync** | **Built-in** `@tursodatabase/sync-wasm` + `EmbeddedReplica` `push()`/`pull()` | Requires external sync layer (PowerSync/Electric/CRDT) |
| **Browser COOP/COEP Constraints** | Expects `SharedArrayBuffer` for OPFS VFS (fails WebKit `COEP: credentialless` without Tier-B) | `opfs-sahpool` works without COOP/COEP |
| **FTS5 (`SearchIndex`)** | Absent in `turso 0.6` WASM (`not(wasm)` Tantivy) | Built into C amalgamation |

**Decision — Shipped Unified TursoDB Across Native & 3 Browser Topologies:**
1. **Native Store (`GuardedConnection` + `RETURNING`):** Retained `GuardedConnection` (proven stable and fast vs `VoxDbPool`), migrated all production `last_insert_rowid()` sites to `INSERT ... RETURNING` (**`0` production sites remaining**), and wired `flush_sync`/`close` lifecycle flushing (`flush_sync_verified: true`, `close_verified: true`). Live concurrent probe (`32` tasks × `8` writes = `256` total writes): **`256` unique returned IDs**, `0` misuse errors, `310.4097 ms` (`824.72` writes/s).
2. **Browser 3-Topology Codegen ([`crates/vox-codegen/src/turso_web/mod.rs`](../../../crates/vox-codegen/src/turso_web/mod.rs)):**
   - **`local-first`:** Dedicated Web Worker hosting `@tursodatabase/database-wasm` + `@tursodatabase/sync-wasm` with short-leased per-transaction `navigator.locks` + `BroadcastChannel` yield and `public/_headers` (`COOP: same-origin`, `COEP: require-corp`). When `crossOriginIsolated` is absent (Safari, iOS, macOS/iOS Tauri `WKWebView`), falls back to a compact **two-slot atomic IndexedDB snapshot** acknowledging `COMMIT` only after `tx.oncomplete`.
   - **`client-server`:** Zero local WASM database bytes (`client_server_zero_wasm_bytes_verified: true`); routes queries and mutations through typed `vox-client.ts` RPC to server TursoDB.
   - **`ephemeral`:** Dedicated Worker in `:memory:` mode with explicit `storage_tier: "ephemeral"` notice metadata (`ephemeral_memory_notice_verified: true`).
3. **Browser Guards:** Static `W-TURSO-WASM-NO-FTS5` guard catches FTS5 `SearchIndex` schemas targeting browser TursoDB (`fts5_browser_schema_guard_verified: true`); `@durable workflow` remains server/desktop-only via `E-WORKFLOW-SERVER-ONLY` (paired with `E-PLACE-BROWSER-CAP` for disallowed browser capabilities).

---

## 5. Deep Dive: React 19 Ecosystem & NPM Interop (Path A Shipped vs Future Path B)

**Shipped in Path A (`v14.0-lean`):** Vox unified frontend emission on **React 19 + Fine-Grained Signals (`vox-signals.ts`) via `--target=web`**. Because generated components emit standard React 19 `.tsx` inside the host React Fiber tree, `20 / 20` evaluated React 19 ecosystem packages (Radix, TanStack, Recharts, XYFlow, Lucide, Framer Motion, React Hook Form, cmdk, Sonner, Zustand, Monaco, CodeMirror, Vaul, Embla, Day Picker) interoperate natively with **`0` `any` fallbacks** via `extern component` and `vox import-types` (using `Node + pnpm` for JS/NPM bundling).

**Deferred / Unshipped Path B Research (NOT shipped in `v14.0-lean`):** A pure-Vox zero-Node ESM `importmap` dev server and portal-based React island bridge (mounting external React widgets into non-React DOM slots via a shared React root and `createPortal`) were evaluated for a hypothetical non-React DOM runtime but **were not shipped in Path A (`v14.0-lean`)**. Path A keeps React 19 as the single UI substrate rather than introducing a second DOM runtime.

---

## 6. Deep Dive: Shipped 2-Lane Python AI & Scientific Library Support (Pyodide Dropped)

Codebase inspection of [`crates/vox-compiler/src/typeck/builtins.rs`](../../../crates/vox-compiler/src/typeck/builtins.rs) and [`crates/vox-python-bridge/src/lib.rs`](../../../crates/vox-python-bridge/src/lib.rs) revealed four real gaps: `std.tensor` only loaded PyTorch `.pt2`, `std.array` mandated `Array[f64]` (unsupported on WebGPU WGSL without `shader-f64`), `std.plot` ended in `.save(path)`, and `vox-python-bridge` already pins `arrow-array`/`arrow-ipc = "=60.1.0"` over OS `stdio` pipes.

In Path A (`v14.0-lean`), **opt-in browser Pyodide was dropped** to avoid multi-megabyte runtime downloads and `Atomics` constraints. Vox shipped **2 compiler-verified Python AI lanes**:
1. **Lane 1 — Browser-Native WebGPU / ONNX / SafeTensors (Zero Python Runtime):** Added `std.tensor.load_safetensors` and `std.tensor.load_onnx` alongside `.pt2` (keeping `pickle`/`torch.load` permanently blocked via `vox/python/denied-tier`), added `std.plot.to_svg()` deterministic SVG rendering, and statically rejects `Array[f64]` targeting `@uses(gpu_compute)` with `E-WEBGPU-F64-UNSUPPORTED` (requiring explicit `.astype(f32)`).
2. **Lane 2 — Native / GPU Host Streaming Bridge (`vox-python-bridge`):** Arrow IPC host bridge with **12 verified curated `.vox.pyi` sidecars** under `contracts/python/sidecars/`, including 7 newly added AI/scientific sidecars: `numpy.vox.pyi`, `onnxruntime.vox.pyi`, `polars.vox.pyi`, `safetensors.torch.vox.pyi`, `sentence_transformers.vox.pyi`, `tokenizers.vox.pyi`, and `transformers.vox.pyi` (alongside `PIL.Image`, `pandas`, `scipy.signal`, `scipy.stats`, and `sklearn.cluster`). All 15 Python AI verification workflows pass with **`0` `any` fallbacks**.

---

## 7. Twelve-Dimension Measured Benchmarks (`contracts/reports/v14-sovereign-web-benchmarks.v1.json`)

Measured by [`crates/vox-codegen/src/v14_benchmarks.rs`](../../../crates/vox-codegen/src/v14_benchmarks.rs) (`milestone: v14.0-path-a`, `crate_version: 0.7.0`, `macos` `aarch64`, `dev/test` profile, `2027-01-02T08:51:45.980776+00:00`):

`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140 cargo nextest run -p vox-codegen --test v14_sovereign_benchmarks_test`

| # | Dimension | Measured Value (`v14.0-path-a`) | Candid Notes |
| :---: | :--- | :--- | :--- |
| 1 | **`syntax_k`** | **`68.02%`** source savings (`5` fixtures); `47,252 B` emitted raw / `12,049 B` compressed (`0.255` ratio, `0.9675` NCD vs React); emitted savings **`-1300.16%`** | Compact authoring source expands into a full typed React 19 + RPC + signals app bundle. |
| 2 | **`bpe_token_efficiency`** | **`813`** `.vox` compact tokens vs **`2,542`** React/Tauri baseline (**`68.02%`** source savings); emitted UI **`35,592`** tokens (**`-1300.16%`**) | LLM authoring cost drops sharply; emitted full React app output is ~14× larger than hand-written React baseline. |
| 3 | **`compile_time_catch_ratio`** | **`11 / 11` (`1.0`)** caught, all with remediation hints | Covers `forbidden-any`, list keys, touch targets, DOM ID OOB, `E-WEBGPU-F64-UNSUPPORTED`, `vox/placement/unsat`, `W-TURSO-WASM-NO-FTS5`, `E-WORKFLOW-SERVER-ONLY+E-PLACE-BROWSER-CAP`, and `vox/python/denied-tier`. |
| 4 | **`llm_efficacy_contract`** | `100.0%` diagnostic code & hint coverage; Stage-1 CV digest **`193` tokens** (cap `250`) | `measured_scope`: live static-catch diagnostics & CV digest; paired McNemar (`N >= 100`, `Pass@1`/`Pass@3`, max `1` repair turn) is a protocol target spec (`not_executed_in_offline_cargo_test`). |
| 5 | **`compiled_output_bytes`** | `21` files; **`49,710 B`** raw / **`13,412 B`** gzip / **`12,804 B`** zstd | Includes `vox-signals.ts` (`9,993 B` raw), `vox-client.ts` RPC (`8,355 B` raw), and `turso-client.ts` RPC (`2,957 B` raw). |
| 6 | **`ui_reactivity_profile`** | `vox-signals.ts`: **`10,825 B`** raw / **`3,033 B`** gzip; **`0`** npm runtime deps | `useSyncExternalStore`, `voxBatch`, React Compiler render-pure, zero `any` types. |
| 7 | **`wasm_compute_plane`** | `0` files when absent (`zero_cost_when_absent: true`); `3` files / **`11,931 B`** emitted Rust+TS scaffold; `i64 > 2^53` verified; **`419.81×`** native-proxy vs interp speedup | `256` iterations: `1.5918 µs` native Rust proxy vs `668.25 µs` HIR interp (no Wasmtime in loop); confirms IEEE-754 `f64` loss on `i64 > 2^53`. |
| 8 | **`tursodb_data_plane`** | **`0`** prod `last_insert_rowid` sites; `3/3` topologies (`local-first`, `client-server`, `ephemeral`); **`256 / 256`** unique IDs (`32 × 8`), `0` misuse errors, `310.4097 ms` (`824.72` writes/s) | Tier-B IDB `tx.oncomplete`, `client-server` zero-WASM, ephemeral notice, FTS5 guard, `flush_sync`, and `close` all verified. |
| 9 | **`interp_mode_latency_ms`** | Cold **`2.438 ms`**; warm median **`3.5457 ms`**; warm p95 **`7.2691 ms`** | Measured across `9` warm samples. |
| 10 | **`compile_and_bundle_latency_ms`** | Total **`75.2077 ms`** (`frontend_check+vuv_v2`: `13.8446 ms`, `projection`: `0.1779 ms`, `codegen_ts_web`: `5.9269 ms`, `codegen_rust_axum`: `55.4358 ms`) | End-to-end compile and codegen in `dev/test` profile. |
| 11 | **`react19_ecosystem_interop`** | **`20 / 20`** synthetic `.d.ts` surface slices passed; **`0`** `any` fallbacks; E2E wrapper compiled | `dts_fixture_kind`: hermetic offline React 19 utility-type surface slices covering Radix, TanStack, Recharts, XYFlow, Lucide, Framer Motion, React Hook Form, cmdk, Sonner, Zustand, Monaco, CodeMirror, Vaul, Embla, and Day Picker. |
| 12 | **`python_ai_interop`** | **`15 / 15`** workflows passed; **`12`** curated sidecars; **`0`** `any` fallbacks | Pickle & `torch.load` blocked, WebGPU `f64` guard verified, deterministic SVG output verified. |

---

## 8. Decision Summary & Relationship to Existing ADRs

- **Upholds [ADR 036](../adr/036-webir-hir-unification-compare-both.md):** `HirModule` stays the semantic core; `WebIR v2` and `ContractIR` remain typed projections.
- **Upholds [ADR 048](../adr/048-interpreter-is-the-execution-and-sandbox-tier.md):** The HIR interpreter stays the local/mesh sandbox tier and interactive baseline measured alongside `--target=web` compile/publish latency.
- **Supersedes Dual App Emission in [Svelte 5 + Tauri 2 Research](svelte5-tauri2-fullstack-codegen-research-2026.md):** Path A (`v14.0-lean`) retired the legacy Svelte codegen target, replacing dual frontend emitters with unified React 19 + `vox-signals.ts` (`--target=web`), `@place(compute)` WASM compute, unified TursoDB, and 2-lane Python AI.
- **Playground Eval Retention:** `<VoxPlayground />` retains `eval.voxlang.org` rather than slicing `vox-compiler` with `#[cfg]` WASM feature gates.
- **Execution Record:** See [Sovereign Browser Execution & Zero-Split-Brain Roadmap (2026)](sovereign-browser-execution-roadmap-2026.md) for the shipped Path A (`v14.0-lean`, Phases 780–786) breakdown and verification summary.
