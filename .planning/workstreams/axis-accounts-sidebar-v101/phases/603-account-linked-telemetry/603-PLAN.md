---
phase: 603-account-linked-telemetry
plan: "01"
type: implementation
requirements: [TELEM-01, TELEM-02, TELEM-03, TELEM-04, OPS-01, OPS-02]
---

# Phase 603 Plan: Account-Linked Telemetry

## Tasks
1. Define `contracts/telemetry/account-subject.v1.schema.json`.
2. Add per-account pseudonymous `tsub_<32hex>` attribution, opt-in toggle (default off), ID rotation, and pending-spool purge to `vox-account` (`model.rs`, `manager.rs`, `lib.rs`, `tests/account_telemetry.rs`).
3. Add `purge_pending` & `preview_pending_json` in `crates/vox-cli/src/telemetry_spool.rs`, plus `vox telemetry account` & revoke spool purge in `crates/vox-cli/src/commands/telemetry.rs`.
4. Wire `vox-telemetry` into `crates/vox-gui` (`Cargo.toml`, `commands/preferences.rs`, new `commands/telemetry.rs`, `main.rs`, `transport.ts`, `TelemetryAccountCard.tsx`, `SettingsView.tsx`, Vitest + E2E mocks).
5. Update `docs/src/architecture/telemetry-trust-ssot.md` and `centralized-postgres-telemetry-vox-ops-ssot-2026.md`; update `~/dev/vox-ops` ingest validator (`account_subject_id`), Postgres SQL (`sql/001_telemetry_fenced_postgres.sql`), and compose (`docker/vox-telemetry.compose.yml`).
6. Sync & verify `vox ci cross-repo-parity`, `vox ci standalone-sovereignty`, `vox-doc-pipeline --lint-only`, all Rust & Vitest suites, then commit path-scoped changes in both repos.
