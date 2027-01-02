---
title: "Sovereign Browser Execution & Zero-Split-Brain Roadmap (2026)"
description: "Documents the shipped Path A (v14.0-lean, Phases 780–786) architecture unifying React 19 + Signals, @place(compute) WASM compute, 3-topology TursoDB, 2-lane Python AI, and 12-dimension benchmarks."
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
  - "crates/vox-codegen/src/web_ir/mod.rs"
  - "crates/vox-codegen/src/projection_bundle.rs"
  - "crates/vox-codegen/src/emission_profile.rs"
  - "crates/vox-codegen/src/bundler/rolldown_adapter.rs"
  - "crates/vox-codegen/src/gui_vuv_sync.rs"
  - "crates/vox-codegen/src/type_importer.rs"
  - "crates/vox-codegen/src/wasm_compute/mod.rs"
  - "crates/vox-codegen/src/turso_web/mod.rs"
  - "crates/vox-codegen/src/v14_benchmarks.rs"
  - "crates/vox-db/src/pool.rs"
  - "crates/vox-python-bridge/src/lib.rs"
---

# Sovereign Browser Execution & Zero-Split-Brain Roadmap (2026)

<!-- kb:summary -->
This roadmap records the shipped Path A (`v14.0-lean`, Phases 780–786) architecture that replaced dual Svelte and React codegen with one unified `--target=web` execution stack. It documents retirement of the legacy Svelte emitter, the unified React 19 plus `vox-signals.ts` (`3,033 B` gzipped) runtime, canonical `@place(compute)` WASM compute, unified native and three-topology browser TursoDB (`local-first`, `client-server`, `ephemeral`) with Safari-safe atomic IndexedDB snapshots, two-lane Python AI without Pyodide, retention of `eval.voxlang.org`, and the twelve-dimension empirical benchmark results from `contracts/reports/v14-sovereign-web-benchmarks.v1.json` alongside remaining follow-up work.
<!-- /kb:summary -->

**Companion research:** [Browser Deployment Beyond Dual TS+Rust Delegation Research (2026)](browser-deployment-beyond-dual-delegation-research-2026.md).  
**GSD Milestone Workstream:** `.planning/workstreams/sovereign-browser-turso-v140/` (**Path A `v14.0-lean`, Phases 780–786 shipped**).  
**Status:** **Shipped (Path A `v14.0-lean`).** The legacy Svelte codegen target is retired. Current shipped targets in [`crates/vox-compiler/src/target.rs`](../../../crates/vox-compiler/src/target.rs) are `Interpreter`, `RustAxum`, `RustTauri`, and `TypeScript` (with `"web"` as the canonical alias for unified React 19 + Fine-Grained Signals).

---

## Shipped Path A (`v14.0-lean`) Phase Graph (Phases 780–786)

```vox-diagram
graph {
    direction: right
    node P780: "780: ContractIR + shared + vox check"
    node P781: "781: WebIR v2 + vox-signals.ts (3,033 B gz)"
    node P782: "782: @place(compute) WASM Compute"
    node P783: "783: Unified TursoDB (Native + 3 Web)"
    node P784: "784: 2-Lane Python AI (No Pyodide)"
    node P785: "785: 12-Dimension Benchmarks"
    node P786: "786: Delete Svelte + Docs/READMEs"
    P780 -> P781
    P781 -> P782
    P781 -> P783
    P781 -> P784
    P782 -> P785
    P783 -> P785
    P784 -> P785
    P785 -> P786
}
```

### Authoring Target: One `.vox` Program, Zero Host-Language Boilerplate

Today's `component` syntax already compiles cleanly with state, derived values, and view trees without React hook rules or Svelte rune annotations:

```vox
component Counter(initial: int) {
    state count: int = initial
    derived double = count * 2

    view: column(raw_class="counter") {
        heading(level=2) { "Count: {count}" }
        text() { "Doubled: {double}" }
        button(on_click=fn() { count = count + 1 }) { "Increment" }
    }
}
```

Shipped `@place(compute)` (`PlacementHint::Compute`, implemented in [`crates/vox-codegen/src/wasm_compute/mod.rs`](../../../crates/vox-codegen/src/wasm_compute/mod.rs)) compiles pure compute kernels into standalone `wasm32-unknown-unknown` `cdylib` bundles while leaving React 19 + `vox-signals.ts` (`--target=web`), TursoDB topologies (`crates/vox-codegen/src/turso_web/mod.rs`), and 2-lane Python AI unified:

```vox
@pure
@place(compute)
fn crc32_checksum(bytes: list[int]) to int {
    return 0
}
```

Illustrative future shorthand syntax (not yet implemented in shipped `voxc`; today use `extern component Name(...) = "pkg"` and `db.Note.all()`):

```text
// Future roadmap shorthand — not yet compiled by shipped voxc
@vuv_audited(intrinsic_min_w=120, intrinsic_min_h=44)
extern component RechartsLineChart(data: List[Point]) from "npm:recharts"

table Note {
    title: str
}

query list_notes() to List[Note] {
    return Note.all()
}
```

---

## Shipped Path A (`v14.0-lean`) Phase Summary (`Phases 780–786`)

| Phase | Deliverable | Verified Outcome |
| :---: | :--- | :--- |
| **780** | `ContractIR` + `codegen_shared` + `vox check` VUV v2 wiring | Single target contract; VUV v2 diagnostics run in `vox check` with `100%` code & remediation hint coverage. |
| **781** | Unified `--target=web` React 19 + Fine-Grained Signals (`vox-signals.ts`) | `Target::TypeScript` accepts `"web"` alias; `vox-signals.ts` is `10,825 B` raw / **`3,033 B` gzipped**, `0` external npm runtime deps, `useSyncExternalStore` + `voxBatch`, React Compiler render-pure, zero `any`. |
| **782** | Canonical `@place(compute)` WASM compute ([`crates/vox-codegen/src/wasm_compute/mod.rs`](../../../crates/vox-codegen/src/wasm_compute/mod.rs)) | Standalone `wasm32-unknown-unknown` `cdylib` (`vox-crypto`, `rust_decimal` lossless UTF-8 ABI, `libm`, ADT `match`, lossless `i64` `BigInt`/`BigInt64Array`). `0` files when absent; `3` files / `11,931 B` emitted Rust+TS scaffold; **`419.81×`** native-proxy vs interp speedup. |
| **783** | Unified TursoDB native + 3 browser topologies ([`crates/vox-codegen/src/turso_web/mod.rs`](../../../crates/vox-codegen/src/turso_web/mod.rs)) | Native `GuardedConnection`, `0` prod `last_insert_rowid` sites (`INSERT ... RETURNING`), `flush_sync`/`close`, `256/256` unique IDs (`0` misuse errors, `824.72` writes/s). Browser `local-first` (OPFS + `@tursodatabase/sync-wasm` + FIFO `leaseQueue` + required `navigator.locks` + COOP/COEP `_headers`, two-slot atomic IDB `tx.oncomplete` restore/persist fallback when not `crossOriginIsolated`), `client-server` (zero WASM bytes), `ephemeral` (`:memory:`). `@durable workflow` stays server/desktop-only via `E-WORKFLOW-SERVER-ONLY`. |
| **784** | 2-Lane Python AI (Pyodide dropped) | WebGPU/ONNX/SafeTensors (`E-WEBGPU-F64-UNSUPPORTED`, `std.plot.to_svg()`) + host Arrow IPC bridge (`vox-python-bridge`) with **`12` verified curated `.vox.pyi` sidecars** (7 new AI sidecars: `numpy`, `onnxruntime`, `polars`, `safetensors.torch`, `sentence_transformers`, `tokenizers`, `transformers`). `15/15` workflows passed; `pickle`/`torch.load` blocked. |
| **785** | 12-Dimension benchmark harness ([`crates/vox-codegen/src/v14_benchmarks.rs`](../../../crates/vox-codegen/src/v14_benchmarks.rs)) | Emitted [`contracts/reports/v14-sovereign-web-benchmarks.v1.json`](../../../contracts/reports/v14-sovereign-web-benchmarks.v1.json) (`milestone: v14.0-path-a`, `crate_version: 0.7.0`, `macos` `aarch64`). |
| **786** | Zero-cruft Svelte deletion, docs & README sync | Retired the legacy Svelte codegen target. Updated architecture docs, `where-things-live.md`, `inside-codex.ts`, `<VoxPlayground />` (retaining `eval.voxlang.org`, no `#[cfg]` slicing of `vox-compiler`), and federated READMEs. |

---

## Measured 12-Dimension Benchmarks (`contracts/reports/v14-sovereign-web-benchmarks.v1.json`)

Reproduce with: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140 cargo nextest run -p vox-codegen --test v14_sovereign_benchmarks_test` (`macos` `aarch64`, `dev/test`, `2027-01-02T10:39:53.101108+00:00`):

| # | Dimension | Measured Result | Notes |
| :---: | :--- | :--- | :--- |
| 1 | **`syntax_k`** | **`68.02%`** source savings (`5` fixtures); `0.255` compression ratio (`47,252 B` raw -> `12,049 B` compressed); NCD `0.9675` | Emitted app savings: **`-1300.16%`** (compact `.vox` source expands into full typed React 19 app code). |
| 2 | **`bpe_token_efficiency`** | **`813`** `.vox` vs **`2,542`** React/Tauri baseline (**`68.02%`** source savings) | Emitted UI compact tokens: **`35,592`** (**`-1300.16%`** expansion). |
| 3 | **`compile_time_catch_ratio`** | **`11 / 11` (`1.0`)** caught | `100%` with remediation hints (`E-WEBGPU-F64-UNSUPPORTED`, `W-TURSO-WASM-NO-FTS5`, `E-WORKFLOW-SERVER-ONLY+E-PLACE-BROWSER-CAP`, `vox/python/denied-tier`, VUV v2, `forbidden-any`). |
| 4 | **`llm_efficacy_contract`** | `100.0%` code & hint coverage; Stage-1 CV digest **`193` tokens** (cap `250`) | Paired McNemar (`N >= 100`, `Pass@1`/`Pass@3`, max `1` repair turn) is a protocol target spec (`not_executed_in_offline_cargo_test`). |
| 5 | **`compiled_output_bytes`** | `21` files; **`49,710 B`** raw / **`13,412 B`** gzip / **`12,804 B`** zstd | `vox-signals.ts` `9,993 B`, `vox-client.ts` `8,355 B`, `turso-client.ts` `2,957 B`. |
| 6 | **`ui_reactivity_profile`** | `vox-signals.ts`: **`3,033 B`** gzip (`10,825 B` raw); `0` npm deps | `useSyncExternalStore`, `voxBatch`, React Compiler render-pure, zero `any`. |
| 7 | **`wasm_compute_plane`** | `0` files absent; `3` files / **`11,931 B`** Rust+TS scaffold; **`419.81×`** native-proxy vs interp (`1.5918 µs` vs `668.25 µs`) | `256` iterations (no Wasmtime in loop); `i64 > 2^53` verified vs IEEE-754 `f64` loss. |
| 8 | **`tursodb_data_plane`** | **`0`** prod `last_insert_rowid` sites; `3/3` topologies; **`256/256`** unique IDs (`32 × 8`, `0` misuse, `310.4097 ms`, `824.72` writes/s) | Tier-B IDB `tx.oncomplete`, `client-server` zero-WASM, ephemeral notice, FTS5 guard, `flush_sync`, `close` verified. |
| 9 | **`interp_mode_latency_ms`** | Cold **`2.438 ms`**; warm median **`3.5457 ms`**; p95 **`7.2691 ms`** | `9` warm samples. |
| 10 | **`compile_and_bundle_latency_ms`** | Total **`75.2077 ms`** (`check+vuv`: `13.8446 ms`, `bundle`: `0.1779 ms`, `codegen_ts_web`: `5.9269 ms`, `codegen_rust_axum`: `55.4358 ms`) | `dev/test` build profile. |
| 11 | **`react19_ecosystem_interop`** | **`20 / 20`** synthetic `.d.ts` surface slices passed; **`0`** `any` fallbacks | Hermetic offline React 19 utility-type surface slices (E2E wrapper compiled). |
| 12 | **`python_ai_interop`** | **`15 / 15`** workflows passed; **`12`** curated sidecars; **`0`** `any` fallbacks | Pickle/`torch.load` blocked, WebGPU `f64` guard & deterministic SVG verified. |

---

## Deletion & Retention Inventory (`Path A v14.0-lean`)

- **Deleted completely:** The legacy Svelte codegen crate and target alias.
- **Retained intentionally:** `eval.voxlang.org` for `<VoxPlayground />` (no `#[cfg]` slicing of `vox-compiler` / `vox-codegen`), `vox_codegen::codegen_shared`, and `vox_codegen::codegen_ts` (unified React 19 + `vox-signals.ts` target behind `--target=web`).
- **Dropped from Path A scope:** Opt-in browser Pyodide runtime, separate non-React ES2024 DOM runtime, and `#[cfg]` WASM compiler feature slicing.
- **`USER-AUTHORIZED-ONLY` gates (never auto-edited by agents):** `docs/src/architecture/layers.toml`, `contracts/ci/crate-edges.allow.v1.json`, `contracts/ci/fan-in-snapshot.v1.json`, `contracts/crypto/transport-providers.v1.json`, and `contracts/documentation/kb-facet-backlog.v1.yaml`.

---

## Docs, `voxlang.org` & Federated README Sync (`Phase 786`)

| Surface | Path A (`v14.0-lean`) Update |
| :--- | :--- |
| **`voxlang.org` Playground** (`docs-astro/src/components/VoxPlayground.astro`, `presets.json`, `runtime.txt`) | Retains `eval.voxlang.org`; updates retired Svelte labels/commands to unified `--target=web` (React 19 + Fine-Grained Signals + WASM Compute + Tauri 2). |
| **`<VoxInsideCodex />`** (`docs-astro/src/data/inside-codex.ts`) | Removes `vox-codegen-svelte` crate pill; reflects unified `--target=web`, WASM compute, TursoDB, and 2-lane Python AI. |
| **Federated READMEs** (`README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`) | Surgical updates aligning commands and descriptions with `--target=web` while preserving every existing `.webp`/`.png` image path. |
| **Architecture Docs** | Updated `where-things-live.md` (removed `vox-codegen-svelte`, added `wasm_compute/`, `turso_web/`, and `v14_benchmarks.rs`), this roadmap, and the companion research doc. |

---

## Doubt-Driven Development & QA Protocol (Every Phase)

1. **TDD RED-before-GREEN + Mutation Testing:** Every new compiler diagnostic (`E-PLACE-BROWSER-CAP`, `E-WEBGPU-F64-UNSUPPORTED`), `vox-arch-check` rule (`last_insert_rowid` ban), and CI ratchet ships with a failing test first and a mutation test confirming the guard breaks when the defect is reintroduced.
2. **Fresh-Context Adversarial Review + Cross-Model Codex Escalation:** Each major phase undergoes `ARTIFACT + CONTRACT`-only review (no `CLAIM` leaked) with findings reconciled inside `.planning/workstreams/sovereign-browser-turso-v140/DOUBT-RECONCILIATION.md` (`Contract misread` / `Valid + actionable` / `Valid trade-off` / `Noise`), bounded to `<= 3` cycles.
3. **Dual-Engine Browser Matrix:** Run Playwright real-backend E2E on both **Chromium** (verifying Tier-A OPFS+SAB) and **WebKit/Safari** (verifying Tier-B IDB-snapshot + Cloud sync + zero `COEP: credentialless` crashes).
4. **STRIDE Security Closure:** Verify isolated sandbox origin (`voxlang.org` XSS-free), SRI pins on any external CDN assets, permanent `pickle`/`torch.load` ban, `@uses` capability enforcement, parameterized TursoDB queries, and `vox-crypto` SSOT compliance.

## Related Documents

- [Browser Deployment Beyond Dual TS+Rust Delegation Research (2026)](browser-deployment-beyond-dual-delegation-research-2026.md)
- [VoxDB pooling & MVCC benchmark recommendation](2026-09-22-voxdb-turso-pooling-and-mvcc-recommendation.md)
- [Vox Compiler Architecture (research)](vox-compiler-architecture-research-2026.md)
- [VUV v2 Compile-Time GUI Guarantees SSOT (2026)](vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [VoxLang Portability Substrate Research (2026)](voxscript-portability-substrate-research-2026.md)
- [Codegen SSOT & Split-Brain Audit (2026)](codegen-ssot-and-split-brain-audit-2026.md)
- [Vox Playground Architecture (research)](vox-playground-architecture-research-2026.md)
- [ADR 036 — WebIR vs HIR Unification](../adr/036-webir-hir-unification-compare-both.md)
- [ADR 048 — Interpreter Is the Execution and Sandbox Tier](../adr/048-interpreter-is-the-execution-and-sandbox-tier.md)
