---
phase: 464-live-prod-verification-and-cv-flywheel-closure
plan: 01
type: execute
wave: 2
depends_on: [459-01, 460-01, 461-01, 462-01, 463-01]
files_modified:
  - crates/vox-gui/ui/public/assets/romanesque/v78-concept-chat-provenance-carrara.webp
  - crates/vox-gui/ui/public/assets/romanesque/v78-concept-chat-provenance-slate.webp
  - crates/vox-gui/ui/public/assets/romanesque/v78-concept-routing-lifecycle-carrara.webp
  - crates/vox-gui/ui/public/assets/romanesque/v78-concept-routing-lifecycle-slate.webp
  - crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts
  - crates/vox-gui/ui/e2e/v78-provenance-and-routing-cv.spec.ts
  - crates/vox-integration-tests/tests/v78_live_routing_and_lifecycle.rs
  - contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json
  - docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md
autonomous: true
requirements:
  - CV-01
  - CV-02
  - CV-03
  - CV-04
---

# Phase 464: Live Production Model Verification, Dual-Theme Concept-Art Plates & 4-Theme CV Flywheel Convergence

## Objective
Generate dual-theme `v78-concept-*` Romanesque reference plates and pass all static UI contract guards (D-02, `CV-02`), prove real production local/cloud auto-scoring, lease warm/unload, Ollama `keep_alive: 0` VRAM eviction, failover, and progressive `Qwen3.5`/`Qwen3.8-27B` watcher auto-promotion (D-01, `CV-01`), converge modified surfaces and open hover portals across 4 themes × 5 viewports in the CV Flywheel (D-03, `CV-03`), and close all workspace architecture, audit, operations, VUV, and documentation gates (D-04, `CV-04`).

## Global Constraints
- Never run two Metal GPU workloads simultaneously during Task 2 (`[SEQUENTIAL]`).
- Never use `Model: "pro"` when invoking any subagent (`flash` = Neon, `image-generator` for Concept-Art plates).
- Bound heavy commands with `/opt/homebrew/bin/timeout` (`timeout 600s ...`) and keep test runs diff-scoped (no unrequested `--workspace` test runs).

---

## Tasks

<task type="auto">
  <name>Task 1: Dual-Theme `v78-concept-*` Plates & Static UI Guard Verification [PARALLEL-SAFE — Wave E1]</name>
  <files>
    crates/vox-gui/ui/public/assets/romanesque/v78-concept-chat-provenance-carrara.webp
    crates/vox-gui/ui/public/assets/romanesque/v78-concept-chat-provenance-slate.webp
    crates/vox-gui/ui/public/assets/romanesque/v78-concept-routing-lifecycle-carrara.webp
    crates/vox-gui/ui/public/assets/romanesque/v78-concept-routing-lifecycle-slate.webp
    crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts
  </files>
  <action>
    Implement D-02 (`CV-02`):
    1. Generate 4 Romanesque Concept-Art reference plates via `image-generator` (warm Carrara travertine + brushed brass light variant, obsidian Slate + antique bronze dark variant, zero digital cyan/violet neon, zero baked-in gibberish text):
       - `crates/vox-gui/ui/public/assets/romanesque/v78-concept-chat-provenance-{carrara,slate}.webp`
       - `crates/vox-gui/ui/public/assets/romanesque/v78-concept-routing-lifecycle-{carrara,slate}.webp`
    2. Update `conceptArtPlateForSurface` in `crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts:46-62` so `provenance` / `chat-provenance` surfaces resolve `v78-concept-chat-provenance-${variant}.webp` and `routing-lifecycle` / `models-routing` surfaces resolve `v78-concept-routing-lifecycle-${variant}.webp` without breaking existing `v104-*` surface mappings.
    3. Run the 5 static UI contract Vitest suites (`themeContract.test.ts`, `zeroEmojiAndDingbat.test.ts`, `noRawNativeControlsGuard.test.ts`, `noPaperFallbackGuard.test.ts`, `ipcBoundaries.test.ts`) and verify every new `.rs`/`.tsx` file created in `v7.8` is `< 400` non-blank LoC.
  </action>
  <verify>
    timeout 300s pnpm --dir crates/vox-gui/ui test src/test/themeContract.test.ts src/test/zeroEmojiAndDingbat.test.ts src/test/noRawNativeControlsGuard.test.ts src/test/noPaperFallbackGuard.test.ts src/test/ipcBoundaries.test.ts
  </verify>
  <done>
    All 4 `v78-concept-*` plates exist on disk and decode cleanly in `vlmVisionFlywheel.ts`, all 5 static UI contract guard suites pass with `0` violations, and all new modules are `< 400` LoC.
  </done>
</task>

<task type="auto">
  <name>Task 2: Live Production Model Routing, Lease Warm/Unload, Failover & Progressive Promotion Proof [SEQUENTIAL — Wave E2]</name>
  <files>
    crates/vox-integration-tests/tests/v78_live_routing_and_lifecycle.rs
    contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json
  </files>
  <action>
    Implement D-01 (`CV-01`, serialized single-GPU execution):
    1. Author `crates/vox-integration-tests/tests/v78_live_routing_and_lifecycle.rs` (`< 360` LoC) verifying:
       - Lease `0 -> 1` auto-warm of a gate-passed local MENS (`Qwen3` rung) / Ollama / `oMLX` runtime and real chat completion + TTFT/TPOT receipt capture, followed by `1 -> 0` graceful `/v1/admin/shutdown` and Ollama `GET /api/ps` -> `keep_alive: 0` VRAM eviction (`read_free_memory()` rebound recorded).
       - Real multi-factor `decide()` comparisons across `Free`, `Efficiency`, `Balanced`, and `Genius` clutches against currently available local + live cloud endpoints (when Clavis keys are present), plus pre-first-token failover when the primary local/mesh candidate is offline or returns `429`/`503`.
       - Deterministic watcher promotion test: create a staged `mens/runs/` tempdir containing `qwen3.5-2b`, `qwen3.5-4b`, `qwen3.5-9b`, and `qwen3.8-27b` initially in `TrainedUngated` / `TrainingInProgress` (asserting `0` premature routing registrations), write passing `gate_receipt.json` + `collateral_damage_report.json`, trigger `LocalModelSupervisor::poll_mens_runs_promotion()`, and assert immediate automatic registration into `ModelRegistry` as `ServeablePassed`.
    2. Write the structured verification receipt to `contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-integration-tests --test v78_live_routing_and_lifecycle
  </verify>
  <done>
    `v78_live_routing_and_lifecycle` passes end-to-end and writes `contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json` documenting live local/cloud turns, lease warm/evict VRAM rebound, pre-first-token cascade hops, and automatic `Qwen3.5`/`Qwen3.8-27B` promotion.
  </done>
</task>

<task type="auto">
  <name>Task 3: 4-Theme × 5-Viewport Playwright + VLM CV Flywheel Convergence [SEQUENTIAL — Wave E3]</name>
  <files>
    crates/vox-gui/ui/e2e/v78-provenance-and-routing-cv.spec.ts
  </files>
  <action>
    Implement D-03 (`CV-03`):
    1. Author `crates/vox-gui/ui/e2e/v78-provenance-and-routing-cv.spec.ts` (`< 340` LoC) auditing:
       - Chat Sanctuary with `<TurnProvenancePill>`, open `<ProvenanceHoverPopover>` portal (`data-slot="provenance-popover"`), and progressive-disclosure `DropdownMenu` (`⋯`);
       - `Loquela` composer tier/cost preview + `<BottomStatusBarRoutingPopover>` open portal + `ChatExecutionRail` spoke telemetry;
       - `ModelsView` (`MensServePanel` lifecycle controls + ladder readiness badges + unified `RoutingExplainer`);
       - `PopuliMeshBentoView` peer cards with `MeshInferenceInventory` + probe/trust/pin controls.
    2. Sweep viewports `900x600`, `1100x720`, `1280x800`, `1440x900`, `1920x1080` across all 4 themes (`arcane`, `glacier`, `slate`, `high-contrast`) with `--disable-partial-raster` and `Image.decode()` synchronization, fixing any contrast, clipping, overlap, or digital-color leak until every capture achieves `visualAfterScore >= 0.92`, `axeViolations === 0`, `clippedInteractiveCount === 0`, `overlappingControlPairs === 0`, `digitalColorLeakCount === 0`, and `rawEmojiCount === 0`.
  </action>
  <verify>
    timeout 600s pnpm --dir crates/vox-gui/ui exec playwright test e2e/v78-provenance-and-routing-cv.spec.ts
  </verify>
  <done>
    All 4 themes × 5 viewports (including open `<ProvenanceHoverPopover>` and `<BottomStatusBarRoutingPopover>` Radix portals) pass Playwright + `@ngi/platform-ssot` + VLM CV Flywheel thresholds (`visualAfterScore >= 0.92`, `0` axe/clip/overlap/color/emoji defects).
  </done>
</task>

<task type="auto">
  <name>Task 4: Workspace Architecture, Code-Audit, Operations, VUV Sync & Doc-Pipeline Closure [SEQUENTIAL — Wave E4]</name>
  <files>
    docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md
  </files>
  <action>
    Implement D-04 (`CV-04`):
    1. Update `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md` frontmatter from `status: "research"` to `status: "current"`, adding a concise reconciliation note recording `v11.0` `oMLX` + `v11.3` `decide()` integration (avoid bare backticked retired crate names).
    2. Run workspace verification gates:
       - `cargo run -p vox-arch-check`
       - `cargo run -p vox-cli -- audit code`
       - `cargo run -p vox-cli -- ci operations-verify`
       - `cargo run -p vox-cli -- ci gui-vuv-sync --check`
       - `cargo run -p vox-doc-pipeline -- --lint-only --paths architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md`
  </action>
  <verify>
    timeout 600s cargo run -p vox-arch-check
    timeout 600s cargo run -p vox-cli -- ci operations-verify
    timeout 600s cargo run -p vox-cli -- ci gui-vuv-sync --check
    timeout 600s cargo run -p vox-doc-pipeline -- --lint-only --paths architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md
  </verify>
  <done>
    `vox-arch-check`, `vox audit code`, `operations-verify`, `gui-vuv-sync --check`, and `vox-doc-pipeline --lint-only` all exit `0` with zero errors or regressions.
  </done>
</task>
