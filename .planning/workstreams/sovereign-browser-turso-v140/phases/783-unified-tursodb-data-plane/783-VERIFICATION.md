---
phase: 783
status: passed
verified_from: contracts/reports/v14-sovereign-web-benchmarks.v1.json
requirements: [P783-01, P783-02, P783-03, P783-04]
---

# Phase 783 Verification

**Status:** `passed`

## Evidence

| Requirement | Status | Evidence |
| :--- | :---: | :--- |
| `P783-01` | passed | `tursodb_data_plane.production_last_insert_rowid_sites: 0`; live concurrent probe `256/256` unique IDs, `0` misuse errors (`471.84 writes/s`). |
| `P783-02` | passed | `flush_sync_verified: true`, `close_verified: true`. |
| `P783-03` | passed | `no_last_insert_rowid_contract.rs` enforces zero production sites. |
| `P783-04` | passed | `topologies_verified: ["local-first", "client-server", "ephemeral"]`; `fts5_browser_schema_guard_verified: true` (`W-TURSO-WASM-NO-FTS5`); `client-server` `0` WASM bytes. |
