---
phase: 604-optional-sync-live-verification
plan: "01"
subsystem: encrypted-sync-and-live-verification
tags: [encrypted-sync, vox-crypto, chacha20poly1305, vox-ops, live-verification, e2e-04]
requires: [601-direct-oauth-google-github, 602-email-auth-relay, 603-account-linked-telemetry]
provides:
  - "Vox-owned encrypted sync contract `contracts/accounts/sync.v1.schema.json` mirrored to `~/dev/vox-ops` and checked by `cross-repo-parity`"
  - "Opt-in client-side AEAD encrypted sync outbox (`vox-account/src/sync.rs` + `AccountManager::{set_account_sync_enabled, enqueue_encrypted_sync, flush_sync_outbox}`)"
  - "Private `~/dev/vox-ops` encrypted sync endpoints (`POST /v1/sync/outbox`, `GET /v1/sync/blobs`) and Postgres DDL `sql/002_account_sync_blobs.sql`"
  - "Live verification runbook `docs/src/how-to/axis-accounts-and-telemetry-live-verification.md` + executed live `vox-ops-auth-relay` loopback probes"
affects:
  - Cargo.lock
  - contracts/accounts/sync.v1.schema.json
  - crates/vox-account/Cargo.toml
  - crates/vox-account/src/{model.rs,sync.rs,manager.rs,lib.rs}
  - crates/vox-account/tests/encrypted_sync.rs
  - docs/src/how-to/axis-accounts-and-telemetry-live-verification.md
  - /Users/brbrainerd/dev/vox-ops/
requirements-completed: [OPS-03, E2E-04]
completed: 2026-12-06
---

# Phase 604 Summary: Optional Sync & Live Verification

## What Was Built
1. **Opt-In Client-Side Encrypted Sync (`OPS-03`):**
   - Defined `contracts/accounts/sync.v1.schema.json` (`SyncOutboxEnvelopeV1`, `SyncIngestReceiptV1`, `SyncBlobListResponseV1`) and mirrored byte-for-byte into `~/dev/vox-ops`.
   - Added `vox-crypto` + `base64` to `crates/vox-account` and implemented `crates/vox-account/src/sync.rs` (`seal_sync_envelope`, `unseal_sync_envelope` using ChaCha20-Poly1305 AEAD + BLAKE3).
   - Added `sync_enabled` (default `false`) and `sync_endpoint_url` to `AccountRecord`, with `AccountManager::{set_account_sync_enabled, enqueue_encrypted_sync, flush_sync_outbox}`. Turning sync off returns `stopped_because_disabled = true` with zero outbound HTTP calls.
2. **Private `vox-ops` Receiver & DDL (`OPS-03`):**
   - Created `~/dev/vox-ops/sql/002_account_sync_blobs.sql` (`account_sync.encrypted_blobs`, ciphertext-only).
   - Implemented `~/dev/vox-ops/crates/vox-ops-auth-relay/src/sync.rs` (`POST /v1/sync/outbox`, `GET /v1/sync/blobs`), strictly rejecting non-AEAD payloads.
3. **Live Verification Runbook & Cross-Repo Loopback Execution (`E2E-04`):**
   - Wrote `docs/src/how-to/axis-accounts-and-telemetry-live-verification.md` (linted via `vox-doc-pipeline --lint-only`).
   - Built `vox-ops-auth-relay` binary and verified live HTTP responses on `127.0.0.1:18788` for `/healthz`, `/v1/auth/email/start`, and `/v1/sync/outbox`.
