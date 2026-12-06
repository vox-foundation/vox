---
phase: 604-optional-sync-live-verification
status: ready
requirements: [OPS-03, E2E-04]
---

# Phase 604 Context: Optional Sync & Live Verification

## Locked Constraints
- **Sync is off by default (`OPS-03`).** `AccountRecord.sync_enabled` defaults to `false`. Enqueueing or flushing sync payloads while `sync_enabled == false` is a zero-egress no-op.
- **Strictly client-side AEAD encrypted via `vox-crypto` (`OPS-03`).** Payloads are sealed locally with `vox_crypto::encrypt` (ChaCha20-Poly1305) and fingerprinted with `vox_crypto::secure_hash` (BLAKE3) before entering `<data_dir>/accounts/<id>/sync-outbox/` or crossing HTTP `POST /v1/sync/outbox` per `contracts/accounts/sync.v1.schema.json`.
- **Disabling sync stops outbound delivery (`OPS-03`).** Calling `set_account_sync_enabled(id, false, None)` immediately halts `flush_sync_outbox` (`stopped_because_disabled = true`, zero HTTP calls).
- **One-way sovereignty preserved (`OPS-03`).** Zero `vox -> vox-ops` crate dependencies (`vox ci standalone-sovereignty` and `vox ci cross-repo-parity` remain green).
- **Live verification runbook + real binary loopback verification (`E2E-04`).** Document live Google/GitHub/Email + telemetry upload steps in `docs/src/how-to/axis-accounts-and-telemetry-live-verification.md` (`vox-doc-pipeline --lint-only` clean), and verify against a real built `vox-ops-auth-relay` server.
