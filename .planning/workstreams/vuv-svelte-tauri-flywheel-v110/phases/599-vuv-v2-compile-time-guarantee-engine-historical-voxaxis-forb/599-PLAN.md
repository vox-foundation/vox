# Phase 599: VUV v2 Compile-Time Guarantee Engine & Historical VoxAxis Forbidden Corpus — Execution Plan

**Requirements:** VUV2-01, VUV2-02, VUV2-03, VUV2-04, VUV2-05, VUV2-06

## Steps
1. Register all 18 new VUV v2 diagnostic codes in `ALL_COMPILER_DIAGNOSTIC_CODES` (`vox-compiler`) and `WEB_IR_VALIDATE_REGISTERED_CODES` (`vox-codegen`), mirror VUV v2 analysis shadow attrs in `web_ir/lower.rs`, strip them in `emit_tsx.rs`, and update `ref_syntax.vox` + `ref-syntax.md`.
2. Write failing RED tests first (`forbidden_corpus_test` + module unit tests), then implement:
   - `VUV2-01`: Multi-theme palette matrix (`arcane`, `slate`, `glacier`, `high-contrast`), digital-hue brass clash guard, and `terminal_well` isolation (`tokens/mod.rs` + `validate_palette.rs`).
   - `VUV2-02`: Blocking `duplicate_z` & `position_conflict`, expanded `LayerTier::default_for_primitive` portals, and `vox/layer/nested-surface-header` (`validate.rs`, `validate_layer.rs`, `layer.rs`, `lower.rs`).
   - `VUV2-03`: Static intrinsic box solver (`900x600` desktop / `375x812` mobile), toolbar `collapse_priority`, and `< 44pt` touch-target validator (`validate_layout.rs`).
   - `VUV2-04`: Interactive totality, hollow handlers, untyped IPC, unbounded `skeleton`, fixed chart sizing, and raw native `<select>` (`validate_totality.rs`).
   - `VUV2-05`: Banned pictographic emojis, backtick/`[Bracketed]` labels, font/size budget (`<= 2` families, `<= 5` sizes), `>= 11px` floor, and bevel guard (`validate_typography.rs`).
3. Add 26 `examples/forbidden/vuv2_*.vox` fixtures (`>= 25` required), ratchet `forbidden_corpus_test.rs` + cross-target `EmissionProfile` + `vox-rn-codegen` parity, verify doubt-driven negative/mutation cases, and run all scoped tests + `vox-arch-check`.
