# Roadmap — Milestone `v12.9` (DDD-Audited Antigravity Plan)

**Milestone:** Vox Mesh GUI: End-to-End Live Node Management, Multi-Phase CV Flywheel & 1-Click Computer Addition
**Workstream:** `vox-mesh-gui-live-cv-v129`
**Phase Range:** `730–734` (5 phases, hardened by 3 parallel adversarial research audits)
**Master Execution Plan:** [`docs/superpowers/plans/2026-12-27-v129-vox-mesh-gui-antigravity-plan.md`](../../../docs/superpowers/plans/2026-12-27-v129-vox-mesh-gui-antigravity-plan.md)
**DDD Reconciliation Audit:** [`DOUBT-AUDIT.md`](DOUBT-AUDIT.md)

## Model Routing & Wave Topology

| Wave / Phase | Owner | Mode | Disjoint Ownership | Key DDD Guardrails |
|---|---|---|---|---|
| **Wave 0 (Phase 730)** | `Carbon` | `[SEQUENTIAL]` | `MESH_GUI_REALITY_AUDIT.md`, `docs/src/architecture/mesh-gui-reality-audit-2026.md`, baseline screenshots (`1440x900`, `1280x800`, `900x600`) | No edits to `vox-gui/Cargo.toml` or `e2e/review/states.ts`. |
| **Wave 1A (Phase 731/733)** | `Neon` | `[PARALLEL-SAFE]` | `vox-mesh-transport/src/directory.rs`, `vox-populi-types/src/node_record.rs`, `vox-populi/src/transport/**` (`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1a`) | Real `Instant::now()` RTT, distinct `paused` vs `maintenance`, persisted overrides, BLAKE3-hashed enrollment tokens (`vox-crypto`). |
| **Wave 1B (Phase 733)** | `Neon` | `[PARALLEL-SAFE]` | `vox-orchestrator/src/{pity_dispatcher.rs,orchestrator/core/mod.rs}` (`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1b`) | Live `PityDispatcher` snapshot replacing `items: Vec::new()` stub. |
| **Wave 1C (Phase 731)** | `Helium` | `[PARALLEL-SAFE]` | `vox-gui/src/commands/mesh.rs`, `SettingsView.tsx` (`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v129-w1c`) | Keep `class: host, surfaces: [settings]`; fix Base64 `endpoint_id`, empty `addrs`, and `VOX_HOME` bug. |
| **Wave 2 (Phase 731/733)** | `Neon` | `[SEQUENTIAL]` | `vox-orchestrator-mcp/**`, `contracts/operations/catalog.v1.yaml` + generators, `meshManagerRpc.ts` | Atomic catalog + dispatch + schema + `operations-sync`/`capability-sync`/`capability-index`; 1.5s Tailscale timeout; self-node lifecycle guard; zero hardcoded `12`/`18ms`. |
| **Wave 3A (Phase 732)** | `Neon` | `[PARALLEL-SAFE]` | New `MeshTopKpiStrip.tsx`, `MeshTopologyMatrixCard.tsx` (+ tests) | CSS tokens only (`arcane` + `void`), SVG (`data-cv-chart="true"`), zero emojis/dingbats, `"Routing Mode"` (not `"Clutch"`). |
| **Wave 3B (Phase 732)** | `Helium` | `[PARALLEL-SAFE]` | New `MeshConnectComputerCard.tsx` (+ tests) | Canonical `https://voxlang.org/voxup`, CI-valid `vox mesh join <ticket>`, zero `<pre>` tags, honest `aarch64 Linux` note. |
| **Wave 3C (Phase 732/733)** | `Helium` | `[PARALLEL-SAFE]` | New `MeshPoolFilterBar.tsx`, `MeshNodeStatusQueuePanel.tsx` (+ tests) | `<VoxSelect>`, `Detailed`/`Compact` 10+ node toggle, self-node disabled controls, 1s Pity-Timer ticker when non-empty. |
| **Wave 4A (Phase 732/733)** | `Helium` | `[SEQUENTIAL]` | `PopuliTopologyView.tsx`, `usePopuliTopologyData.ts`, `tauriMock.ts`, `tauriMockRich.ts`, `tauriMockVariants.ts` | Preserves all existing headings/`data-testid`s/ARIA labels; `@container/surface` collapse; `.toString()`-safe mocks. |
| **Wave 4B (Phase 734)** | `Carbon` | `[SEQUENTIAL]` | `e2e/mesh-manager-cv-flywheel.spec.ts`, `CV-DELTA-REPORT.md`, `tour-manifest.v1.json` (generated) | Phases A/B/C across `1440x900`/`1280x800`/`900x600`/`768x1024`, `axeViolations: 0`, `outerOverflowPx: 0`, `vox ci gui-tour-parity --write-fingerprint`, `axis-remote.spec.ts` + `live-controls-v74.spec.ts` + `crate-edges` + `secret-env-guard`. |
