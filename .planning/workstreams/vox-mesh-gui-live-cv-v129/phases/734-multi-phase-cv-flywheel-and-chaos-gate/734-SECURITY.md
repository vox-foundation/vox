---
status: passed
phase: "734"
threats_open: 0
date: "2026-12-27"
---

# Phase 734 — Security Verification (`734-SECURITY.md`)

All security findings identified during Milestone `v12.9` implementation and the fresh-context `/gsd-code-review` pass (`734-REVIEW.md` / `734-REVIEW-FIX.md`) are mitigated and verified. **`threats_open: 0`**.

| Threat / Finding | Severity | Mitigation & Verification |
|---|---|---|
| Peer `NodeSignature` privilege escalation (`auth_allows_admin_route`) | Critical | Removed `NodeSignature` from `auth_allows_admin_route` in `crates/vox-populi/src/transport/auth.rs`; covered by `node_signature_cannot_access_admin_routes`. |
| Enrollment token exchanging for full-admin `VOX_MESH_TOKEN` (`CR-734-01`) | Critical | Added `enrollment_bootstrap_bearer_string()` in `crates/vox-populi/src/http_auth.rs` returning least-privilege `VOX_MESH_WORKER_TOKEN` when configured. |
| Cross-peer identity spoofing / eviction (`CR-734-02`) | Critical | Bound `PopuliAuthContext::NodeSignature { node_id, .. }` to `node.id` / `req.id` in `join_node`, `heartbeat`, and `leave_node` (`403 Forbidden` on mismatch); covered by `node_signature_cannot_spoof_or_evict_another_node`. |
| Weak token entropy, plaintext storage, & `.json.tmp` races (`CR-734-03`) | Critical | Used 256-bit OS CSPRNG via `vox_crypto::random_bytes_32()`, BLAKE3-only storage via `vox_crypto::secure_hash()`, constant-time `bearer_token_eq()`, bounded pruning (`>1024`), unique PID+CSPRNG `create_new(true)` `0o600` temp files, and `reload_if_persisted_locked` inside the `RwLock` write guard. |
| Stale peer left in `mesh_trust.json` on untrust (`CR-734-04`) | Critical | `untrust_mesh_node` resolves `TrustedNode.pubkey_hex` before removing from `trusted_nodes.json` and passes it to `sync_mesh_trust_remove_at`. |
| Shell injection in copied join/1-step commands (`CR-734-05`) | Critical | Added `sanitizeLabel`, `formatSafeTicketArg`, and POSIX (`'\''`) / PowerShell (`''`) single-quote escaping in `MeshConnectComputerCard.tsx` and `usePopuliTopologyData.ts`. |
| Direct banned crypto crate imports in transport | Warning | Replaced `blake3::hash` and `ed25519_dalek` in `dispatch.rs` and `result_attestation.rs` with `vox_crypto` facades (`secret-env-guard OK`). |
| Paused node claiming or receiving explicit dispatch (`CR-734-06`, `CR-734-07`) | Warning | Enforced `!is_paused()` in `a2a_inbox`, `a2a_lease_renew`, `require_claimer_worker_gate`, `aggregate_resources`, and explicit-node `dispatch_script`. |
| Unverified `.vox` source dispatch (`CR-734-08`) | Warning | `mesh_dispatch` base64-encodes `.vox` source and attaches `source_blake3_hex` via `vox_crypto::secure_hash()`. |
| Permissive or corrupt trust stores (`CR-734-15`) | Warning | `TrustedNodeRegistry::save` and `commands/mesh.rs` enforce `0o600` owner-only permissions on Unix; `sync_mesh_trust_add_at` fails closed on corrupt JSON; `validate_identifier` rejects traversal/control chars and `validate_socket_addrs` enforces valid `SocketAddr`. |
| Bootstrap token 410 state oracle (`CR-734-14`) | Warning | `bootstrap_exchange` returns `410` only when the presented token matches an expired, revoked, or consumed token. |
