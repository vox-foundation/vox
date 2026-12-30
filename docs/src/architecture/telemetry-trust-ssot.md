---
title: "Telemetry Trust (SSoT)"
description: "Canonical boundaries and trust policies for Vox telemetry."
category: "Architecture SSOTs"
sort_order: 10
status: "current"
---

# Telemetry Trust Policy (SSoT)

> **Note**: Comprehensive research and historical blueprinting for the Vox telemetry architecture were finalized in Q1 2026. The full corpus of design documents is preserved in `docs/src/archive/research-2026-q1/`.

## Core Policy

1. **Surface-Activated Default-On Anonymous Telemetry (Hermetic in Tests/CI)**: End-user surfaces (`vox-cli`, `Vox Axis`, `vox-orchestrator-d`) automatically collect and upload anonymous, taxonomy-allowlisted telemetry when `ConsentState` is `Unset`. Library consumers, `cargo test`, `NEXTEST_RUN_ID`, and `CI` stay completely silent with zero spool writes. `vox` remains 100% offline-capable at all times.
2. **Instant 1-Switch Hard-Off Opt-Out**: Users and operators can immediately halt all spooling and egress via any single switch evaluated identically by `is_remote_upload_active()`:
   - `vox telemetry consent deny`
   - Vox Axis Settings -> Telemetry (`Off` or `Local`)
   - `~/.config/vox/config.toml` `[telemetry] enabled = false` or `remote_upload = false`
   - `VOX_TELEMETRY=off|0|false|no`
   - `VOX_OFFLINE=1`
   - `DO_NOT_TRACK=1`
   - `/etc/vox/telemetry-policy.toml` (`enabled = false` or `remote_upload = false`)
3. **Pre-Spool Projection & Redaction**: Only allowlisted `enum|int|bool|hash` scalar fields from `contracts/telemetry/collection-taxonomy.v1.json` enter the local spool. Built-in public catalog IDs hash deterministically via domain-separated unsalted BLAKE3 (`vox-telemetry:v1:<kind>:<canonical_id>`); local paths and private identifiers are salted or dropped. No source code, file paths, secrets, prompts, raw IPs, or PII ever enter payloads.
4. **Transparent Local Inspection (`vox telemetry preview`)**: Users can inspect the exact OTLP JSON batch or tabular summary queued on disk via `vox telemetry preview [--format json|table]` completely offline before upload.
5. **Keychain-Free Batched OTLP/HTTP Egress**: Background drains pack atomic spool records into `<= 252 KiB` `ExportLogsServiceRequest` batches and POST to `https://telemetry.voxlang.org/v1/logs` (with `sslip.io` fallback / `VOX_TELEMETRY_UPLOAD_URL` override) with zero macOS Keychain prompts. Anonymous batches persist as `trust_tier = 'anonymous_client'`; bearer-authenticated operator batches persist as `trust_tier = 'operator_verified'`. Poison-pill HTTP 400/413/422 and corrupt files are isolated into `quarantine/`.
6. **Repository Boundary (`vox` vs. Private `vox-ops`)**: The public `vox` repository contains only client-side telemetry emission, redaction, atomic spooling, and preview/upload; centralized PostgreSQL ingest (`telemetry_ingest.*`) lives in the private `vox-ops` repository.

## Account-Linked Pseudonymous Attribution

1. **Single Consent SSOT**: Axis GUI `gui.telemetry` (`off` / `local` / `cloud`) and CLI `vox telemetry consent grant`, `vox telemetry consent deny`, and `vox telemetry consent status` read and write the same `vox_telemetry::config::ConsentState`.
2. **Strict Per-Account Opt-In & Non-Derivable Pseudonym**: Each Vox account defaults to `telemetry_attribution_enabled = false`. Only when explicitly opted in (`vox telemetry account opt-in` or GUI Settings -> Telemetry) does `vox-account` assign a random CSPRNG UUIDv4-backed `tsub_<32hex>` subject ID conforming to `contracts/telemetry/account-subject.v1.schema.json`.
3. **Mandatory Full Spool Purge on Revocation or Rotation**: Calling `vox telemetry consent deny`, `vox telemetry account opt-out`, `vox telemetry account rotate-id`, or toggling Axis to `Off`/`Local` immediately deletes `pending/*.json`, `pending/.tmp-*`, `quarantine/*.json`, and `.spool-state.json` across `~/.vox/telemetry-upload-queue/`, legacy workspace `.vox/telemetry-upload-queue/`, and per-account spools.

For implementation details and configuration, see:
- [`docs/src/architecture/centralized-postgres-telemetry-vox-ops-ssot-2026.md`](centralized-postgres-telemetry-vox-ops-ssot-2026.md)
- [`docs/src/adr/023-optional-telemetry-remote-upload.md`](../adr/023-optional-telemetry-remote-upload.md)
- `vox telemetry --help`
