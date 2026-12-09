---
title: "VoxAxis Self-Hosting & Dogfooding Roadmap (2026)"
description: "Defines the strangler-fig migration of VoxAxis surfaces into VUV v2 .vox modules, zero-paper verification bar, and standalone Svelte 5 + Tauri 2 reference workbench."
category: "Architecture SSOTs"
status: "current"
domain: "gui"
topic: "desktop-app"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
---

# VoxAxis Self-Hosting & Dogfooding Roadmap (2026)

<!-- kb:summary -->
This roadmap specifies the strangler-fig migration of VoxAxis from hand-authored React TSX into self-hosted Vox VUV v2 source code. It introduces a vox-vuv-hybrid authoring track in contracts/frontend/surface-ownership.v1.yaml, partitions all thirty-three SURFACE_REGISTRY views across three migration waves preserving WebGL2 terminal and canvas engines through typed extern component bridges, and establishes a zero-paper-code verification bar combining VUV v2 compile totality, mutation testing against historical VoxAxis regressions, and dual-theme Playwright computer-vision flywheel convergence alongside a standalone Svelte 5 and Tauri 2 reference workbench.
<!-- /kb:summary -->

## Strategic Goal: Dogfooding Without Big-Bang Regression

In `v1.0`–`v10.0`, VoxAxis (`crates/vox-gui/ui/`) was maintained as `authoring_track: react-hand-authored` (`contracts/frontend/surface-ownership.v1.yaml`), while earlier `vox-dashboard` `.vox` tabs (`app.vox`, `forge.vox`, `speak.vox`) were retired alongside `vox-dashboard` in `ADR 045`. As a result, Vox's own 33-surface flagship GUI could not benefit from VUV's compile-time contrast, z-tier, overflow, and handler-totality guarantees, forcing 10+ milestones of Playwright CV Flywheel remediation.

Milestone `v11.0` bridges that gap cleanly through a **hybrid strangler-fig migration (`vox-vuv-hybrid`)** plus a **100% `.vox`-authored Svelte 5 + Tauri 2 full-stack reference workbench**, proving both incremental migration of an existing complex Tauri 2 app and greenfield full-stack self-hosting.

```vox-diagram
graph {
    direction: right
    node Ownership: "surface-ownership.v1.yaml (vox-vuv-hybrid)"
    node Wave1: "Wave 1: Data & Control Surfaces (Policies, Approvals, Models)"
    node Wave2: "Wave 2: Multi-Pane Workbenches (Repository, Harness, GSD, Memory)"
    node Wave3: "Wave 3: Studio Shells + extern component (Chat, Console, Urbs)"
    node Build: "vox-gui build.rs / vite codegen emit + tsc"
    node Verify: "VUV v2 + zero_paper + Playwright Dual-Theme CV Flywheel"
    Ownership -> Wave1
    Wave1 -> Wave2
    Wave2 -> Wave3
    Wave1 -> Build
    Wave2 -> Build
    Wave3 -> Build
    Build -> Verify
}
```

---

## Governance & Build Integration (`surface-ownership.v1.yaml`)

1. **New Track (`vox-vuv-hybrid`):** `contracts/frontend/surface-ownership.v1.yaml` distinguishes:
   - `react-hand-authored`: Legacy/unmigrated host shell and bespoke WebGL2/Canvas2D engines (`xterm.js` wrapper, `worldRenderer.ts`, `riverCanvasRenderer.ts`).
   - `vox-vuv-hybrid`: Surfaces whose `.vox` VUV v2 module under `crates/vox-gui/vox_src/` is the canonical source of truth, compiled via `vox-codegen-ts` into `crates/vox-gui/ui/src/generated/surfaces/` and wired into `surfaceComponents.tsx`.
   - `vox-vuv-canonical`: Greenfield `.vox` apps (such as the `v11.0` Svelte 5 + Tauri 2 reference workbench under `examples/golden/svelte_tauri_workbench/`).
2. **Deterministic Build Seam:** `crates/vox-gui/ui/package.json` prebuild (and a `vox ci gui-vuv-sync --check` drift gate) verifies that every emitted `.tsx` surface matches its `.vox` source hash—preventing hand-edits to generated files (`AGENTS.md §Auto-generated documentation files`).

---

## Three-Wave VoxAxis Migration Plan

### Wave 1 — Tier 1 Control & Data Surfaces (Low Canvas Risk, High Form/Theme Leverage)
- **Surfaces:** `PoliciesView`, `ApprovalsView`, `ModelsView`, `SkillsPluginsView`, `CommandCatalogForm` (5 surfaces).
- **Why First:** Heavy usage of `<BentoGrid>`, `<DataTable>`, `<RomanSurfaceHeader>`, `switch`, `select`, `button`, and `voxTransport` RPCs—the exact controls that previously suffered dead handlers, contrast leaks across `arcane`/`slate`, and unstyled `<select>` regressions.
- **External Bridges:** Reuses `RomanSurfaceHeader`, `RomanBrassGauge`, and `voxTransport` via typed `extern component` / `extern fn` declarations.

### Wave 2 — Tier 2 Multi-Pane & Research Workbenches
- **Surfaces:** `RepositoryView`, `HarnessHealthView`, `MemoryView`, `ResearchView`, `PublicationsView`, `GsdStudioView` (6 surfaces).
- **Why Second:** Exercises `split_pane`, `tabs`, `terminal_well` (`.vox` runner output), TanStack-style typed `search:` URL parameters, `@live` stream updates, and `EmbeddedSurface` automatic header elision.

### Wave 3 — Tier 3 Real-Time Studios (`extern component` Canvas & PTY Shells)
- **Surfaces:** `ChatSurface` / `Loquela` composer shell (hosting `<ChatCvFlywheelReceipt>`), `Console` shell (wrapping WebGL2 `@xterm` via `extern component TerminalWell`), `LudusSandbox` shell (wrapping `worldRenderer.ts` Canvas2D via `extern component`), and `HarnessRiverPanel` shell.
- **Principle:** Never rewrite low-level WebGL2/Canvas2D particle renderers in `.vox` unnecessarily; wrap them behind strongly typed `extern component` boundaries while `.vox` VUV v2 owns layout, theme tokens, toolbars, portals, and typed backend RPC state.

---

## Zero-Paper-Code, Test-Driven & Doubt-Driven Verification Bar

Every migrated VoxAxis surface and the standalone Svelte 5 + Tauri 2 workbench must clear four non-negotiable gates before completion:

1. **Compile-Time VUV v2 Gate (`0` Errors, `0` Warnings):** `vox check` runs all 5 VUV v2 passes (`validate_palette_matrix`, `validate_layer`/`validate_overlay`, `validate_layout`, `validate_totality`, `validate_typography`).
2. **Zero-Paper-Code Gate:** `zero_paper_and_ratchet::audit_zero_paper_and_laziness` confirms zero hollow functions, zero stub markers, and zero test-only production helpers across both `.vox` and generated Rust/TS/Svelte outputs.
3. **Doubt-Driven Mutation Proof:** For each migrated surface family, verify at least one historical VoxAxis bug variant (`#38bdf8` sky-blue leak, missing accessible label, `900x600` row overflow, duplicate `z`, dead `on_click`) fails compile in `examples/forbidden/` before passing on the fixed `.vox` surface.
4. **Live Dual-Theme Playwright & CV Flywheel Convergence:** Run `cv-flywheel.spec.ts` on `arcane` and `slate` across `900x600` and `1440x900` against the real `vox-gui` UI and the standalone Svelte 5 + Tauri 2 workbench, requiring `vlmOverallScore >= 0.945`, `axeViolations == 0`, `outerOverflowPx == 0`, `overlappingControlPairs == 0`, and live interactive backend round-trips.
