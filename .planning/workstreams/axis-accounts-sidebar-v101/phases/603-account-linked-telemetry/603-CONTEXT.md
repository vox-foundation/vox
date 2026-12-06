---
phase: 603-account-linked-telemetry
status: ready
requirements: [TELEM-01, TELEM-02, TELEM-03, TELEM-04, OPS-01, OPS-02]
---

# Phase 603 Context: Account-Linked Telemetry

## Locked Constraints
- **Single consent SSOT across GUI and CLI (`TELEM-01`).** `gui.telemetry` (`off | local | cloud`) in `crates/vox-gui/src/commands/preferences.rs` and `SettingsView.tsx` maps directly to `vox_telemetry::config::ConsentState` (`cloud -> Granted`, `off | local -> Denied`) so GUI and `vox telemetry consent` share the same source of truth with zero split-brain.
- **Per-account opt-in rotatable pseudonymous ID (`TELEM-02`).** Each `AccountRecord` stores `telemetry_attribution_enabled: bool` (default `false`) and `telemetry_subject_id: Option<String>` matching `tsub_<32hex>` generated from CSPRNG UUIDv4 (`Uuid::new_v4()`). Never derived from email, handle, or `provider_subject`.
- **Mandatory spool purge on revoke or rotation (`TELEM-03`).** Revoking consent (`ConsentAction::Deny` / GUI `off|local` / account telemetry opt-out) OR rotating the account telemetry ID deletes all pending `.json` payloads in the pending telemetry spool for that account/root.
- **SSOT docs & offline preview (`TELEM-04`).** Document the account-pseudonym policy in `docs/src/architecture/telemetry-trust-ssot.md`, and support exact offline inspection via `vox telemetry preview` and GUI Settings → Telemetry (`preview_telemetry_spool`).
- **Private `vox-ops` ingest + Postgres SSOT reconciliation (`OPS-01`, `OPS-02`).** Validate optional `account_subject_id` (`^tsub_[0-9a-f]{32}$`) in `vox-ops-telemetry-ingest`, reconcile `vox-ops` Postgres SQL (`sql/001_telemetry_fenced_postgres.sql`) and compose (`docker/vox-telemetry.compose.yml`) with `centralized-postgres-telemetry-vox-ops-ssot-2026.md`, and verify `vox ci cross-repo-parity`.
