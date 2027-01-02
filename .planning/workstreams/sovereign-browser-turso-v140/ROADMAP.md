# Roadmap — Milestone `v14.0` (Path A Lean)

**Milestone:** Path A Lean Sovereign Browser Architecture, Canonical WASM Compute, Unified TursoDB & 2-Lane Python AI  
**Workstream:** `sovereign-browser-turso-v140`  
**Phase Range:** `780–786` (`7` phases, `28/28` requirements mapped)  
**Target Isolation:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140`

## Phase Summary

| Phase | Mode | Status | Goal | Requirements |
| :---: | :---: | :---: | :--- | :--- |
| **780** | `[SEQUENTIAL]` | Complete | Delete `vox-codegen-svelte` (`Target::SvelteTs`), alias `--target=web` -> React 19, and wire full 35-check VUV v2 + `Vox.toml` topology guards into `vox check` / `--for-llm` | `P780-01..04` |
| **781** | `[SEQUENTIAL]` | Complete | Emit `vox-signals.ts`, upgrade `type_importer.rs` utility types (zero `any`), add `@vuv_audited` box guards, and pass 20-package React 19 interop test suite | `P781-01..04` |
| **782** | `[SEQUENTIAL]` | Complete | Add `@place(compute)` (`PlacementHint::Compute`), `wasm_compute` `cdylib` + loader emitter, and 4-way differential equivalence suite (`CDX-02` compliant) | `P782-01..04` |
| **783** | `[SEQUENTIAL]` | Complete | Migrate `vox-db` production `last_insert_rowid` sites to `INSERT ... RETURNING`, add `flush_sync`/`close`, ban regression, and ship `turso_web` 3-topology codegen | `P783-01..04` |
| **784** | `[SEQUENTIAL]` | Complete | Add 7 curated AI `.vox.pyi` sidecars, `std.tensor.load_safetensors`/`load_onnx`, `E-WEBGPU-F64-UNSUPPORTED`, `std.plot.to_svg()`, and 15-workflow test suite | `P784-01..04` |
| **785** | `[SEQUENTIAL]` | Complete | Build 12-dimension empirical benchmark harness and generate `contracts/reports/v14-sovereign-web-benchmarks.v1.json` | `P785-01..04` |
| **786** | `[SEQUENTIAL]` | Complete | Update KB docs, `voxlang.org`, `where-things-live.md`, 3 READMEs, run Codex Cycle 3 live code review, pass all verification gates, write `v14.0-MILESTONE-AUDIT.md` | `P786-01..04` |
