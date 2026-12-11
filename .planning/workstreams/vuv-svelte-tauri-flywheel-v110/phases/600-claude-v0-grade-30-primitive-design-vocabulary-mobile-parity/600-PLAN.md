# Phase 600: Claude/v0-Grade 30-Primitive Design Vocabulary, Mobile Parity & `vox import-ui` Lifter — Execution Plan

**Requirements:** DESIGN-01, DESIGN-02, DESIGN-03, DESIGN-04, DESIGN-05

## Steps
1. **30-Primitive Vocabulary (`DESIGN-01`):** Write RED unit tests in `primitives/mod.rs`, then expand all 4 lockstep registries (`lowering_shared/primitive_tags.rs`, `vox-rename-registry/src/primitive_tags.rs`, `contracts/gui/component-registry.v1.json`, `web_ir/primitives/mod.rs` + `HIR_PRIMITIVE_CONSUMED_PROPS` / `PRIMITIVE_CONSUMED_PROPS`) and normalize `examples/forbidden/vuv2_*.vox` to canonical lowercase tags.
2. **Mobile Parity (`DESIGN-02`):** Write RED unit tests in `crates/vox-rn-codegen/`, then lower all 30 primitives + `safe_area` / `@back_button` / `@deep_link` / `@push` mobile lifecycle hooks.
3. **Typed `extern component` & `vox import-types` (`DESIGN-03`, `DESIGN-05`):** Parse `extern component Name(props) = "./Path.svelte|.tsx"`, lower into `HirReactiveComponent` + `WebIrModule::interop_nodes`, typecheck prop names/required args/types at call sites, emit TS imports without stub files, and add `type_importer.rs` + `vox import-types`.
4. **Structural `vox import-ui` Lifter (`DESIGN-04`):** Implement zero-new-dep recursive TSX/Svelte/HTML → VUV v2 `.vox` lifter in `crates/vox-codegen/src/ui_lifter.rs`, validate lifted output through VUV v2, wire `vox import-ui` + `vox import-types` in `vox-cli`, and update `command_catalog_paths_baseline.txt`.
5. **Verify:** Run `rustfmt --edition 2024`, `component_registry_sync`, `forbidden_corpus_test`, `rename_consistency_test`, `vox-compiler`, `vox-codegen`, `vox-codegen-ts`, `vox-rn-codegen`, `vox-cli` (`command_catalog_paths_baseline` + CLI import tests), and `vox-arch-check`.
