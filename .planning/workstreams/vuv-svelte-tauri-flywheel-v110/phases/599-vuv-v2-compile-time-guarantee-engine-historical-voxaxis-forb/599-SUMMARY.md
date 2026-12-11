# Phase 599: VUV v2 Compile-Time Guarantee Engine & Historical VoxAxis Forbidden Corpus — Summary

**Completed:** 2026-12-07
**Workstream:** `vuv-svelte-tauri-flywheel-v110`
**Requirements:** VUV2-01, VUV2-02, VUV2-03, VUV2-04, VUV2-05, VUV2-06

## What Changed

- **Diagnostic Registry & Analysis Marker Pipeline (`VUV2-01..06`):**
  - Registered all 18 new VUV v2 diagnostic codes plus missing `vox/layer/*` and style/overlay codes in `crates/vox-compiler/src/typeck/diagnostics.rs` (`ALL_COMPILER_DIAGNOSTIC_CODES`) and `crates/vox-codegen/src/web_ir/validate.rs` (`WEB_IR_VALIDATE_REGISTERED_CODES`).
  - Extended `crates/vox-codegen/src/web_ir/lower.rs` (`canonical_vuv_primitive`, `hir_expr_is_hollow` including empty `ObjectLit({})` lambdas/blocks, `hir_expr_has_untyped_ipc`, shadow `data-vox-*` markers) and stripped all analysis-only `data-vox-*` attrs in `crates/vox-codegen/src/web_ir/emit_tsx.rs` (`is_analysis_only_attr`) to preserve byte-identical TSX/snapshot output.
  - Updated `examples/golden/ref_syntax.vox` and `docs/src/reference/ref-syntax.md` `Button` signature (`on_press: fn() to unit`) and refreshed the two `@ref_syntax.snap` insta snapshots.
- **VUV v2 Compile-Time Validation Passes:**
  - `VUV2-01`: Added `TokenRegistry.theme_profiles` in `crates/vox-compiler/src/tokens/mod.rs` and `validate_palette_matrix` + `digital_hue_leak` + `terminal_well` ANSI isolation in `crates/vox-codegen/src/web_ir/validate_palette.rs`.
  - `VUV2-02`: Promoted `duplicate_z` and `position_conflict` to blocking errors in `validate.rs`, normalized `.trim_matches('"')` in `validate_overlay.rs`, expanded `LayerTier::default_for_primitive` (`layer.rs`) & `is_surface_tag` (`validate_layer.rs`), and added `vox/layer/nested-surface-header`.
  - `VUV2-03`: Implemented static intrinsic box-layout (`900x600` desktop / `375x812` mobile), toolbar `collapse_priority`, and `< 44px` touch-target validator in `crates/vox-codegen/src/web_ir/validate_layout.rs`.
  - `VUV2-04`: Implemented handler/binding totality, hollow-handler, untyped-IPC, conditional skeleton, responsive chart, and raw native `<select>` checks in `crates/vox-codegen/src/web_ir/validate_totality.rs`.
  - `VUV2-05`: Implemented pictographic emoji, raw backtick/`[Bracketed]` label, font/size budget (`<= 2` families, `<= 5` sizes), sub-`11px` floor, and unbeveled control checks in `crates/vox-codegen/src/web_ir/validate_typography.rs`.
- **Forbidden Corpus & Cross-Target Parity (`VUV2-06`):**
  - Authored `26` new `examples/forbidden/vuv2_*.vox` regression fixtures (ratcheting `forbidden_corpus_test.rs` to `checked >= 40` + `EmissionProfile` blocking error parity across `Target::TypeScript` and `Target::RustTauri`).
  - Wired `validate_web_ir` into `vox_rn_codegen::generate_rn` (`crates/vox-rn-codegen/src/lib.rs`) with `crates/vox-rn-codegen/tests/vuv2_parity_test.rs`.
