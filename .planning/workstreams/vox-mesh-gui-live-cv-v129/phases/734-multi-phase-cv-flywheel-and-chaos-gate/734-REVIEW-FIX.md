---
status: all_fixed
phase: "734"
iteration: 1
findings_in_scope: 15
fixed: 15
skipped: 0
date: "2026-12-27"
---

# Phase 734 — Code Review Fix Report (`734-REVIEW-FIX.md`)

All 5 Critical findings and 10 targeted Warning findings from [`734-REVIEW.md`](734-REVIEW.md) were fixed directly and verified.

| ID | Resolution |
|---|---|
| `CR-734-01` | Added `enrollment_bootstrap_bearer_string()` in `crates/vox-populi/src/http_auth.rs` preferring `VOX_MESH_WORKER_TOKEN` (least-privilege `Worker` role), falling back to `VOX_MESH_TOKEN` only in single-token mode. |
| `CR-734-02` | Bound `PopuliAuthContext::NodeSignature { node_id, .. }` to target `node.id` / `req.id` in `join_node`, `heartbeat`, and `leave_node` (`403 Forbidden` on mismatch). Covered by `node_signature_cannot_spoof_or_evict_another_node`. |
| `CR-734-03` | Replaced fixed `.json.tmp` with unique PID+CSPRNG `create_new(true)` + `0o600` temp files in `vox-populi/src/transport/mod.rs`, `vox-identity/src/trust.rs`, and `vox-gui/src/commands/mesh.rs`; moved `reload_if_persisted_locked` inside the `RwLock` write guard in `EnrollmentTokenStore`. |
| `CR-734-04` | `untrust_mesh_node` resolves `TrustedNode.pubkey_hex` before removing from `trusted_nodes.json` and passes it to `sync_mesh_trust_remove_at` so peers whose `label != node_id` are cleanly removed from `mesh_trust.json`. |
| `CR-734-05` | Added `formatSafeTicketArg` and single-quote escaping (`'\''` POSIX / `''` PowerShell) in `MeshConnectComputerCard.tsx` and `usePopuliTopologyData.ts`. |
| `CR-734-06` | `a2a_lease_renew` rejects `worker.is_paused()` with `403 Forbidden`. |
| `CR-734-07` | `dispatch_script` enforces `quarantined`/`paused`/`maintenance` eligibility even when `req.node_id` is explicitly specified (`409 Conflict`). |
| `CR-734-08` | `mesh_dispatch` base64-encodes `.vox` source and attaches `source_blake3_hex` via `vox_crypto::secure_hash`. |
| `CR-734-09` | `usePopuliTopologyData.ts` loads `list_trusted_nodes`, mints a fresh single-use token per peer/1-step copy, awaits clipboard writes honestly, tracks `control_plane_error` + `busyNodeId` in batch lifecycle actions, and reports `0B` directory refresh honestly in `handleBroadcastBits`. |
| `CR-734-10` | `handleQuickPairSubmit` sanitizes derived `nodeId` via `sanitizeLabel`; `handleCopy` awaits `copyTextWithFallback`. |
| `CR-734-11` | Detailed cards in `MeshNodeStatusQueuePanel.tsx` render full labeled buttons + `Self-node guard` tooltip (`compact` mode stays icon-only). |
| `CR-734-12` | Added `'quarantined'` status variant to `TopologyMatrixNode` and HUD `Unquarantine` action. |
| `CR-734-13` | `SettingsView.tsx` `MeshPeersSection` forwards `listen_addr` into `trust_mesh_node`. |
| `CR-734-14` | `bootstrap_exchange` returns `410` only when the presented token actually matches an expired/revoked/consumed token. |
| `CR-734-15` | `sync_mesh_trust_add_at` returns an error (fails closed) when `mesh_trust.json` is unparseable instead of wiping existing rows. |
