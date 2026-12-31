---
status: issues_found
depth: standard
phase: "734"
date: "2026-12-27"
files_reviewed_list:
  - crates/vox-crypto/src/facades.rs
  - crates/vox-populi/src/http_auth.rs
  - crates/vox-populi/src/transport/auth.rs
  - crates/vox-populi/src/transport/mod.rs
  - crates/vox-populi/src/transport/handlers/nodes.rs
  - crates/vox-populi/src/transport/handlers/a2a.rs
  - crates/vox-populi/src/transport/handlers/dispatch.rs
  - crates/vox-populi/src/transport/result_attestation.rs
  - crates/vox-identity/src/trust.rs
  - crates/vox-gui/src/commands/mesh.rs
  - crates/vox-orchestrator-mcp/src/populi_tools.rs
  - crates/vox-orchestrator-mcp/src/input_schemas/mens_and_ops.rs
  - contracts/populi/control-plane.openapi.yaml
  - crates/vox-gui/ui/src/transport/meshManagerRpc.ts
  - crates/vox-gui/ui/src/components/surfaces/Mesh/MeshView.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/MeshConnectComputerCard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/MeshNodeStatusQueuePanel.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/MeshTopologyMatrixCard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/MeshPoolFilterBar.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/PopuliDispatchWorkbench.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts
  - crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx
---

# Phase 734 — Code Review (`standard` depth, fresh-context `code-reviewer`)

**Reviewer:** Independent read-only `code-reviewer` subagent (`07f12544`)
**Date:** 2026-12-27

## Critical Findings

1. **`CR-734-01`** (`crates/vox-populi/src/transport/handlers/nodes.rs` / `http_auth.rs`): Enrollment token exchanged for full-admin `VOX_MESH_TOKEN` instead of least-privilege `VOX_MESH_WORKER_TOKEN`.
2. **`CR-734-02`** (`crates/vox-populi/src/transport/handlers/nodes.rs`): Missing `PopuliAuthContext::NodeSignature` identity binding on `join_node`, `heartbeat`, and `leave_node` (peer B could spoof or evict peer A).
3. **`CR-734-03`** (`crates/vox-populi/src/transport/mod.rs`, `vox-identity/src/trust.rs`, `vox-gui/src/commands/mesh.rs`): Fixed `.json.tmp` path race + `reload_if_persisted()` outside write lock risked torn writes, permission reuse, and single-use token replay.
4. **`CR-734-04`** (`crates/vox-gui/src/commands/mesh.rs`): `untrust_mesh_node` left peers trusted in `mesh_trust.json` when `label != node_id`.
5. **`CR-734-05`** (`MeshConnectComputerCard.tsx`, `usePopuliTopologyData.ts`): Unquoted token interpolated into copied shell commands.

## High-Impact Warning Findings Fixed

- **`CR-734-06`** (`a2a.rs`): `a2a_lease_renew` did not block paused claimers.
- **`CR-734-07`** (`dispatch.rs`): `dispatch_script` skipped `paused`/`quarantined`/`maintenance` checks when `req.node_id` was explicitly set.
- **`CR-734-08`** (`populi_tools.rs`): `mesh_dispatch` sent raw `.vox` source without base64 encoding or `source_blake3_hex`.
- **`CR-734-09`** (`usePopuliTopologyData.ts`): `handleTogglePeerTrust` read `node.trust_tier` instead of `list_trusted_nodes`; single-use token reused across consecutive peers; fire-and-forget clipboard writes; `handleBatchLifecycle` ignored `control_plane_error`; `handleBroadcastBits` claimed `64B` packet instead of directory refresh.
- **`CR-734-10`** (`MeshConnectComputerCard.tsx`): `handleQuickPairSubmit` did not sanitize Base64 `/` characters when deriving `nodeId`; fire-and-forget `copyTextWithFallback`.
- **`CR-734-11`** (`MeshNodeStatusQueuePanel.tsx`): Detailed card grid hardcoded `compact`, hiding text labels and `Self-node guard` tooltip.
- **`CR-734-12`** (`PopuliTopologyView.tsx`, `MeshTopologyMatrixCard.tsx`): `inferTopologyStatus` collapsed `quarantined` into `degraded`.
- **`CR-734-13`** (`SettingsView.tsx`): `MeshPeersSection` omitted `listen_addr` when calling `trust_mesh_node`.
- **`CR-734-14`** (`nodes.rs`): `bootstrap_exchange` returned `410` for wrong tokens when legacy bootstrap token was expired (state oracle).
- **`CR-734-15`** (`commands/mesh.rs`): Corrupt `mesh_trust.json` silently reset to empty via `.unwrap_or_default()`.

## Clean Checks

- Zero direct banned crypto crate imports (`vox-crypto` only).
- Zero `<pre>` tags in `Populi/`.
- Zero retired `"Clutch"` labels across all reviewed files.
- Zero raw hex literals in `Mesh/`, `Populi/`, or `SettingsView.tsx` `MeshPeersSection`.
- MCP schema parity matches `validate_lifecycle_target` and `MeshNodeLifecycleAction`.
- `auth_allows_admin_route` rejects `Worker`, `Submitter`, and `NodeSignature`.
