---
phase: "734"
plan: "01"
one_liner: "Shipped the live 3-column Vox Axis Mesh Manager GUI with organic SVG topology, 1-step labeled enrollment & Quick Pair, persisted node lifecycle controls with 2-step removal/quarantine/batch actions, live Pity-Timer queue aging, and CR-734-01..15 security hardening."
date: "2026-12-27"
key-files:
  created:
    - ".planning/mesh-gui/MESH_GUI_REALITY_AUDIT.md"
    - "docs/src/architecture/mesh-gui-reality-audit-2026.md"
    - "docs/superpowers/plans/2026-12-27-v129-vox-mesh-gui-antigravity-plan.md"
    - "crates/vox-gui/ui/src/transport/meshManagerRpc.ts"
    - "crates/vox-gui/ui/src/components/surfaces/Onboarding/useMeshConnectBannerGate.ts"
    - "crates/vox-gui/ui/src/components/surfaces/Onboarding/useMeshConnectBannerGate.test.ts"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshConnectComputerCard.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshConnectComputerCard.test.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshNodeStatusQueuePanel.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshNodeStatusQueuePanel.test.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshPoolFilterBar.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshPoolFilterBar.test.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopKpiStrip.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopKpiStrip.test.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopologyMatrixCard.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopologyMatrixCard.test.tsx"
    - "crates/vox-gui/ui/e2e/mesh-manager-cv-flywheel.spec.ts"
  modified:
    - "contracts/capability/capability-registry.yaml"
    - "contracts/capability/model-manifest.generated.json"
    - "contracts/mcp/http-read-role-governance.yaml"
    - "contracts/mcp/tool-registry.canonical.yaml"
    - "contracts/operations/catalog.v1.yaml"
    - "contracts/populi/control-plane.openapi.yaml"
    - "crates/vox-crypto/src/facades.rs"
    - "crates/vox-identity/src/trust.rs"
    - "crates/vox-mesh-transport/src/directory.rs"
    - "crates/vox-populi-types/src/node_record.rs"
    - "crates/vox-populi/src/lib.rs"
    - "crates/vox-populi/src/http_auth.rs"
    - "crates/vox-populi/src/http_client.rs"
    - "crates/vox-populi/src/transport/auth.rs"
    - "crates/vox-populi/src/transport/mod.rs"
    - "crates/vox-populi/src/transport/router.rs"
    - "crates/vox-populi/src/transport/result_attestation.rs"
    - "crates/vox-populi/src/transport/handlers/mod.rs"
    - "crates/vox-populi/src/transport/handlers/nodes.rs"
    - "crates/vox-populi/src/transport/handlers/a2a.rs"
    - "crates/vox-populi/src/transport/handlers/dispatch.rs"
    - "crates/vox-populi/tests/openapi_paths.rs"
    - "crates/vox-orchestrator/src/orchestrator.rs"
    - "crates/vox-orchestrator/src/orchestrator/core/mod.rs"
    - "crates/vox-orchestrator/src/orchestrator/tests/populi_single_owner.rs"
    - "crates/vox-orchestrator/src/pity_dispatcher.rs"
    - "crates/vox-orchestrator-mcp/src/dispatch_domains/mens_populi.rs"
    - "crates/vox-orchestrator-mcp/src/http_gateway/concilium_api/placement.rs"
    - "crates/vox-orchestrator-mcp/src/input_schemas.rs"
    - "crates/vox-orchestrator-mcp/src/input_schemas/mens_and_ops.rs"
    - "crates/vox-orchestrator-mcp/src/populi_tools.rs"
    - "crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs"
    - "crates/vox-gui/src/commands/mesh.rs"
    - "crates/vox-gui/ui/src/components/surfaces/Mesh/MeshView.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/PopuliDispatchWorkbench.tsx"
    - "crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts"
    - "crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx"
    - "crates/vox-gui/ui/src/transport/projectTabsRpc.ts"
    - "crates/vox-gui/ui/e2e/lib/tauriMock.ts"
    - "crates/vox-gui/ui/e2e/lib/tauriMockRich.ts"
    - "crates/vox-gui/ui/e2e/lib/tauriMockVariants.ts"
---

# Phase 734 — Summary (`734-01-SUMMARY.md`)

Milestone `v12.9` replaces synthetic mesh UI placeholders with a live, hardened, 3-column-capable **Vox Axis Mesh Manager** backed by real telemetry, persisted operator overrides, least-privilege enrollment tokens, and multi-phase Playwright CV Flywheel verification (`23/24` UI review score, `0` open security threats).

## Key Highlights

- **Organic Interactive Mesh Topology (`MeshTopologyMatrixCard.tsx`, `PopuliTopologyView.tsx`):** Wide 8/12-column Bezier graph across `LOCAL`/`LAN`/`TAILSCALE`/`CLOUD` lanes with live RTT timing (`directory.rs`), honest `Option<u64>` metrics (`placement.rs`), inline VRAM bars, `<animateMotion>` packet-bit pulses, docked hover HUD with quick actions (`Pause`/`Resume`/`Unquarantine`, `Drain`, `Target Dispatch`), and `Send Test Bits` / `Broadcast Pulse`.
- **Streamlined Onboarding & Settings Consolidation (`MeshConnectComputerCard.tsx`, `useMeshConnectBannerGate.ts`, `SettingsView.tsx`):** Optional sanitized peer label, `Copy 1-Step Setup` minting a fresh single-use token with shell-safe single-quote escaping, stacked 2-row `Quick Pair` form (`Ed25519` key + optional `IP:port`), Tailscale/LAN auto-discovery (`Needs Ticket`), session `Hide` + persistent `Don't show again` restored inside `Settings → Onboarding`, and semantic token hygiene in `MeshPeersSection`.
- **Node Lifecycle & Anti-Waste Hardening (`NodeOverrideStore`, `PityDispatcher`, `MeshNodeStatusQueuePanel.tsx`, `MeshPoolFilterBar.tsx`):** Persisted `paused`/`maintenance`/`quarantined`/`removed` overrides surviving heartbeats/restarts, self-node guard on local host, 2-step inline `Remove` confirmation, `Quarantine`/`Unquarantine`/`Resume`, zero-scroll 3-column compact table, batch `Pause Remote`/`Resume Remote`, `degraded`/`quarantined` filters, and live `PityDispatcher` queue snapshot + 1s UI aging ticker.
- **Security Hardening (`CR-734-01..15`):** 256-bit OS CSPRNG tokens (`vox_crypto::random_bytes_32()`), BLAKE3-only digest storage, constant-time `bearer_token_eq()`, least-privilege `VOX_MESH_WORKER_TOKEN` bootstrap exchange, `NodeSignature` identity binding & removal from admin routes, unique PID+CSPRNG `0o600` atomic writes, fail-closed `mesh_trust.json` parsing + pubkey-based untrust cleanup, `vox_crypto` migration in `dispatch.rs`/`result_attestation.rs`, paused-node enforcement across `a2a_inbox`/`a2a_lease_renew`/explicit `dispatch_script`, and base64 + `source_blake3_hex` dispatch integrity.
- **Catalog & Governance Parity:** Added `mesh.discover.peers`, `mesh.mint.token`, `mesh.node.lifecycle`, and `mesh.revoke.token` to `contracts/operations/catalog.v1.yaml` and synced derived registries (`tool-registry.canonical.yaml`, `capability-registry.yaml`, `model-manifest.generated.json`, `http-read-role-governance.yaml`, `control-plane.openapi.yaml`) with zero new crate edges (`679 live in-tree edges within baseline`).
