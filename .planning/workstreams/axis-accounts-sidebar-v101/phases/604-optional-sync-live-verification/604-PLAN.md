---
phase: 604-optional-sync-live-verification
plan: "01"
type: implementation
requirements: [OPS-03, E2E-04]
---

# Phase 604 Plan: Optional Sync & Live Verification

## Tasks
1. Author `contracts/accounts/sync.v1.schema.json` and mirror byte-for-byte into `~/dev/vox-ops/contracts/accounts/sync.v1.schema.json`.
2. Add `vox-crypto` + `base64` to `crates/vox-account`, implement `sync.rs` + `AccountManager` opt-in encrypted outbox queue & flush (`set_account_sync_enabled`, `enqueue_encrypted_sync`, `flush_sync_outbox`), and cover in `tests/encrypted_sync.rs`.
3. Add Postgres DDL `~/dev/vox-ops/sql/002_account_sync_blobs.sql` and encrypted sync receiver (`POST /v1/sync/outbox`, `GET /v1/sync/blobs`) in `~/dev/vox-ops/crates/vox-ops-auth-relay`.
4. Author & lint `docs/src/how-to/axis-accounts-and-telemetry-live-verification.md` (`E2E-04`) and execute a live loopback run against the built `vox-ops-auth-relay` server.
5. Run full verification gates (`vox-account`, `vox-ops --offline`, `vox-doc-pipeline --lint-only`, `cross-repo-parity`, `standalone-sovereignty`, Playwright E2E), commit Phase 604 in both repos, and complete `v10.1-MILESTONE-AUDIT.md` + milestone closure.
