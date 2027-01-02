---
phase: 783
slug: unified-tursodb-data-plane
workstream: sovereign-browser-turso-v140
milestone: v14.0
status: passed
---

# Phase 783 Context — Unified TursoDB Data Plane

## Goal

Eliminate all production `last_insert_rowid` sites in `crates/vox-db/src/` in favor of atomic `INSERT ... RETURNING`, add `VoxDb::flush_sync` and `VoxDb::close`, enforce a regression contract test, and emit browser TursoDB artifacts across all 3 topologies (`local-first`, `client-server`, `ephemeral`).

## Requirements Covered

- `P783-01`: Migrate all production `last_insert_rowid` sites in `crates/vox-db/src/` to atomic `INSERT ... RETURNING <id_or_rowid>`.
- `P783-02`: Add `VoxDb::flush_sync` and `VoxDb::close` in `crates/vox-db/src/store/open.rs`.
- `P783-03`: Add `crates/vox-db/tests/no_last_insert_rowid_contract.rs` banning `last_insert_rowid` in production `crates/vox-db/src/**/*.rs`.
- `P783-04`: Ship `crates/vox-codegen/src/turso_web/mod.rs` generating `local-first`, `client-server`, and `ephemeral` artifacts plus static `SearchIndex` FTS5 warning/guard (`W-TURSO-WASM-NO-FTS5`).
