# Phase 608 Context: VoxAxis (`.vox` VUV v2) Self-Hosting, Standalone Svelte 5 + Tauri 2 Flagship Proof & Full CV Convergence

- **Workstream:** `vuv-svelte-tauri-flywheel-v110` (`v11.0`)
- **Requirements:** `AXIS-01`, `AXIS-02`, `AXIS-03`, `AXIS-04`
- **Dependencies:** Phases 603, 605, 607 (`SPOKE-03/04` pre-GPU verified / GPU deferred to `/goal` per `A4`)
- **GPU Discipline:** CPU + headless Chromium Playwright (`oMLX`/VLM optional; zero parallel Metal jobs)

## Locked Decisions & Scope

1. **`AXIS-01` (`vox-vuv-hybrid` Contract + Deterministic Sync Gate):**
   - `contracts/frontend/surface-ownership.v1.yaml` moves `vox-gui` from `react-hand-authored` to `vox-vuv-hybrid` and declares `vuv_hybrid_surfaces` mapping all 7 migrated VoxAxis surfaces (`policies`, `approvals`, `models`, `skills`, `catalog`, `harness-health`, `gsd`).
   - `crates/vox-codegen/src/gui_vuv_sync.rs` + `vox ci gui-vuv-sync --check/--write` compile every `.vox` source with strict zero-warning `typecheck_module`, WebIR `project_and_validate(Target::ReactTsx)`, and `codegen_ts::generate_with_options`, verifying byte-for-byte parity on disk and non-orphan host JSX consumption.
   - Wired into `crates/vox-cli-ci`, `crates/vox-cli` `run_body`/`pre_push`, `contracts/operations/catalog.v1.yaml`, `contracts/policy/policy-registry.v1.yaml`, `contracts/ci/check-targets.v1.yaml`, and `command_catalog_paths_baseline.txt`.

2. **`AXIS-02` (7 Live Self-Hosted VoxAxis `.vox` VUV v2 Surfaces):**
   - Author 7 `.vox` surfaces under `crates/vox-gui/vox_src/` (`PoliciesView.vox`, `ApprovalsView.vox`, `ModelsView.vox`, `SkillsPluginsView.vox`, `CommandCatalogForm.vox`, `HarnessHealthView.vox`, `GsdStudioView.vox`) bridging `RomanSurfaceHeader`/`RomanBrassGauge`/`CommandWorkspaceNav` via typed `extern component` declarations (zero `any`) and rendering live surface telemetry/filter gauges plus VUV `terminal_well` CLI parity output.
   - Wire all 7 generated `*VuvDeck.tsx` modules live into their TypeScript host views without regressing Vitest suites or breaking concurrent `v10.5` surfaces.

3. **`AXIS-03` (`zero_paper_and_ratchet` + Historical Defect Mutation Proofs):**
   - Integration test `crates/vox-codegen/tests/v11_axis_self_host_mutation_test.rs` proves all 7 `.vox` surfaces compile cleanly and 7 injected historical VoxAxis defects fail compile.
   - Unit test in `zero_paper_and_ratchet.rs` audits all 7 `.vox`, generated `.tsx`, host `.tsx`, and `svelte_tauri_workbench` files with `0` hollow functions, `0` paper symbols, and `0` stubs.

4. **`AXIS-04` (Dual-Theme Playwright + CV Flywheel Across VoxAxis & Standalone Workbench):**
   - Playwright spec `v110-vox-axis-vuv-flywheel.spec.ts` verifies all 7 VoxAxis views + offline Vite-built `examples/golden/svelte_tauri_workbench` across `arcane` & `slate` themes and `900x600`, `1280x800`, `1440x900` viewports (`48` captures total) with `vlmOverallScore >= 0.945`, `axeViolations == 0`, `outerOverflowPx == 0`, `overlappingControlPairs == 0`, and `rawEmojiCount == 0`.
