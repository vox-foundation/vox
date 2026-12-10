# Phase 600: Claude/v0-Grade 30-Primitive Design Vocabulary, Mobile Parity & `vox import-ui` Lifter - Context

**Gathered:** 2026-12-07
**Status:** Ready for execution
**Workstream:** `vuv-svelte-tauri-flywheel-v110`

<domain>
## Phase Boundary

Expand VUV to the full 30-primitive design vocabulary across desktop/web and React Native mobile, add typed bidirectional `extern component` interop (`vox check` prop validation + `vox import-types`), and deliver structural TSX/Svelte/HTML → `.vox` VUV v2 lifting (`vox import-ui`). Covers `DESIGN-01` through `DESIGN-05`.

</domain>

<decisions>
## Implementation Decisions

### Sign-offs (auto-accepted per SSOT + A1/A3)
- Reference SSOT: `docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md` & `docs/src/architecture/svelte5-tauri2-fullstack-codegen-research-2026.md`.
- Keep all 4 primitive registries (`vox_compiler::lowering_shared::primitive_tags`, `vox_rename_registry::primitive_tags`, `contracts/gui/component-registry.v1.json`, `vox_codegen::web_ir::primitives`) in exact 1:1 lockstep (`component_registry_sync` + `rename_consistency_test`).
- Reuse `ReactiveComponentDecl.extern_module` / `HirReactiveComponent.extern_module` pattern (mirroring `extern fn` `ts_extern_module`) so `Decl` feature-matrix parity stays clean with zero third-party `Cargo.lock` additions.
- Zero paper code: `vox import-ui` and `vox import-types` are structural AST/token walkers feeding `validate_web_ir` directly; zero new external parser crates.
- No git commits/adds during execution (`00-core.md` Rule 6).

</decisions>
