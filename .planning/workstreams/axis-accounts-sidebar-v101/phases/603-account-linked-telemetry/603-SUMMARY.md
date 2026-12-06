---
phase: 603-account-linked-telemetry
plan: "01"
subsystem: telemetry-consent-pseudonym-vox-ops
tags: [telemetry, consent, pseudonymous-id, spool-purge, postgres-ssot, vox-ops]
requires: [599-account-core-keychain-spike, 600-account-surfaces-gui-cli]
provides:
  - "Single ConsentState SSOT linking GUI `gui.telemetry` and `vox telemetry consent` (`vox-gui/src/commands/preferences.rs`, `commands/telemetry.rs`)"
  - "Per-account default-off rotatable random `tsub_<32hex>` pseudonymous attribution (`vox-account`) + pending spool purge on revoke/rotation"
  - "`contracts/telemetry/account-subject.v1.schema.json` mirrored to `~/dev/vox-ops` and verified via `vox ci cross-repo-parity`"
  - "Offline upload preview (`vox telemetry preview` + GUI Settings `TelemetryAccountCard`)"
  - "Reconciled `~/dev/vox-ops` fenced Postgres DDL (`sql/001_telemetry_fenced_postgres.sql`), compose (`docker/vox-telemetry.compose.yml`), and `vox-ops-telemetry-ingest` validator"
affects:
  - contracts/telemetry/account-subject.v1.schema.json
  - crates/vox-account/src/{model.rs,manager.rs,lib.rs}
  - crates/vox-account/tests/account_telemetry.rs
  - crates/vox-cli/src/telemetry_spool.rs
  - crates/vox-cli/src/commands/telemetry.rs
  - crates/vox-gui/Cargo.toml
  - crates/vox-gui/src/commands/{preferences.rs,telemetry.rs,mod.rs}
  - crates/vox-gui/src/main.rs
  - crates/vox-gui/ui/src/
  - crates/vox-gui/ui/e2e/lib/
  - docs/src/architecture/{telemetry-trust-ssot.md,centralized-postgres-telemetry-vox-ops-ssot-2026.md}
  - /Users/brbrainerd/dev/vox-ops/
requirements-completed: [TELEM-01, TELEM-02, TELEM-03, TELEM-04, OPS-01, OPS-02]
completed: 2026-12-06
---

# Phase 603 Summary: Account-Linked Telemetry

## What Was Built
1. **Per-Account Pseudonymous Attribution & Spool Purge (`vox-account`, `TELEM-02`, `TELEM-03`):**
   - Added `telemetry_attribution_enabled` (default `false`) and `telemetry_subject_id` (`tsub_<32hex>` UUIDv4 token) to `AccountRecord`, with `set_account_telemetry_opt_in`, `rotate_account_telemetry_id`, and `purge_account_telemetry_spool`.
   - Added `contracts/telemetry/account-subject.v1.schema.json` and integration tests in `crates/vox-account/tests/account_telemetry.rs`.
2. **Unified GUI/CLI Consent & Offline Preview (`TELEM-01`, `TELEM-03`, `TELEM-04`):**
   - Wired `vox-telemetry` into `crates/vox-gui` so `gui.telemetry` (`off|local|cloud`) reads/writes canonical `vox_telemetry::config::ConsentState` and purges pending telemetry spools when consent transitions to `Denied`.
   - Added `vox telemetry account {status,opt-in,opt-out,rotate-id}`, spool purge on `vox telemetry consent deny`, `preview_pending_json`, and GUI `TelemetryAccountCard.tsx` inside Settings -> Telemetry.
3. **Trust Docs & `~/dev/vox-ops` Storage/Ingest Reconciliation (`TELEM-04`, `OPS-01`, `OPS-02`):**
   - Documented the account-pseudonym policy in `docs/src/architecture/telemetry-trust-ssot.md` and recorded reconciliation in `centralized-postgres-telemetry-vox-ops-ssot-2026.md`.
   - Added strict `tsub_<32hex>` validation in `vox-ops-telemetry-ingest`, provisioned `~/dev/vox-ops/sql/001_telemetry_fenced_postgres.sql` (`vox_ops_owner`, `vox_ingest_app`, `vox_ops_app`, `k >= 20` security-barrier view), and migrated `~/dev/vox-ops/docker/vox-telemetry.compose.yml` from ClickHouse to `pgvector/pgvector:pg17`.
