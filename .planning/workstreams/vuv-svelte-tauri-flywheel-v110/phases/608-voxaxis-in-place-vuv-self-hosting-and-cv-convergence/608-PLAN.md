# Phase 608 Plan: VoxAxis `.vox` Self-Hosting, Zero-Paper Closure & Full CV Convergence

## Wave 1: VUV v2 Lowering Polish & `AXIS-01` Ownership + `vox ci gui-vuv-sync`
- [x] Seal Phase 607 pre-GPU deliverables & `contracts/reports/mens-v11-spoke-summary.json` per operator `A4` decision.
- [ ] Add `Unit`/`unit` -> `void`, `attr_type`/`data_terminal_well`/`data_terminal_mono`/`data_testid`, `terminal_well` DOM markers + `.vox-terminal-well` class, CSS custom var TSX types, and `--vox-surface-*` CSS aliases.
- [ ] Update `contracts/frontend/surface-ownership.v1.yaml` (`vox-vuv-hybrid` + 7 `vuv_hybrid_surfaces`), implement `crates/vox-codegen/src/gui_vuv_sync.rs`, and wire `vox ci gui-vuv-sync --check/--write`.

## Wave 2: `AXIS-02` & `AXIS-03` Self-Hosted Surfaces, Host Wiring & Zero-Paper/Mutation Proofs
- [ ] Author 7 canonical `.vox` surfaces under `crates/vox-gui/vox_src/`, generate `crates/vox-gui/ui/src/generated/vuv/*.tsx`, and wire all 7 live into VoxAxis hosts (fixing `PoliciesView.tsx` contrast/radius defects).
- [ ] Verify `gui-vuv-sync --check`, `operations-verify`, UI `tsc --noEmit`, and all 7 Vitest view suites.
- [ ] Verify `v11_axis_self_host_mutation_test` (7 historical defects fail compile) and `zero_paper_and_ratchet`.

## Wave 3: `AXIS-04` Dual-Theme Multi-Viewport Playwright CV Flywheel & Milestone Closure
- [ ] Run `v110-vox-axis-vuv-flywheel.spec.ts` (`7` VoxAxis views + standalone Svelte 5 + Tauri 2 workbench x `2` themes x `3` viewports = `48` captures, `vlmOverallScore >= 0.945`, `0` defects).
- [ ] Run `svelte_tauri_workbench_e2e_test` + final CI guards and seal `608-SUMMARY.md`, `608-VERIFICATION.md`, `REQUIREMENTS.md`, `ROADMAP.md`, and `STATE.md`.
