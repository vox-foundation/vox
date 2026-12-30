---
title: "ADR 023: Optional telemetry remote upload"
description: "Surface-activated default-on anonymous telemetry with instant 1-switch opt-out, full spool purge, and opt-in account attribution."
category: "Architecture Decisions (ADRs)"
training_eligible: true

schema_type: "TechArticle"
---

# ADR 023: Optional telemetry remote upload

## Status

Accepted — updated 2026-12-29 for Milestone `v1.0` surface-activated default-on anonymous telemetry with instant 1-switch opt-out and full spool purge (see [`telemetry-trust-ssot`](../architecture/telemetry-trust-ssot.md)).

## Context

Vox records privacy-preserving (`enum|int|bool|hash`-only) product diagnostics and model-routing metrics to guide compiler, Vox Axis, MENS, and routing improvements. End-user surface binaries (`vox-cli`, `vox-gui`, `vox-orchestrator-d`) must automatically collect anonymous signals by default while keeping libraries, automated tests, and CI completely silent, preserving 100% offline operation, and giving every user an instant single-switch opt-out that purges queued data.

## Decision

1. **Surface-activated default-on anonymous telemetry.** `vox-cli`, `vox-gui` (`Vox Axis`), and `vox-orchestrator-d` call `vox_telemetry::config::activate_surface_telemetry(surface)` from `main()` when consent is `Unset`. Library crates, `cargo test`, `nextest` (`NEXTEST_RUN_ID`), and `CI` never activate remote spooling or egress.
2. **Instant 1-switch hard-off opt-out & full purge.** Any of the following disables spooling and egress identically via `is_remote_upload_active()`:
   - `vox telemetry consent deny`
   - Vox Axis Settings -> Telemetry (`Off` or `Local`)
   - `~/.config/vox/config.toml` `[telemetry] enabled = false` or `remote_upload = false`
   - `VOX_TELEMETRY=off|0|false|no`
   - `VOX_OFFLINE=1`
   - `DO_NOT_TRACK=1`
   - `/etc/vox/telemetry-policy.toml` (`enabled = false` or `remote_upload = false`)
   Opting out, opting an account out of attribution, or rotating a pseudonym immediately purges `pending/*.json`, `pending/.tmp-*`, `quarantine/*.json`, and `.spool-state.json` across both `~/.vox/telemetry-upload-queue/` and legacy workspace `.vox/telemetry-upload-queue/`.
3. **Atomic pre-redacted spool first.** Pending envelopes are projected, redacted against `contracts/telemetry/collection-taxonomy.v1.json`, and written atomically via temp-file + `sync_data` + `fs::rename` by `vox_telemetry_otlp::spool::SpoolSink`. Users inspect queued envelopes offline via `vox telemetry preview [--format json|table]`.
4. **Keychain-free anonymous public ingest.** Background drains POST batches (`<= 252 KiB`) with zero Clavis/Keychain prompts to the public ingest endpoint (`https://telemetry.voxlang.org/v1/logs`, fallback `https://vox-telemetry.178-156-212-19.sslip.io/v1/logs`, override `VOX_TELEMETRY_UPLOAD_URL`), persisted as `trust_tier = 'anonymous_client'`. Operator-verified ingest uses explicit `VOX_OPS_INGEST_TOKEN` / `VOX_TELEMETRY_UPLOAD_TOKEN` bearer auth (`trust_tier = 'operator_verified'`).
5. **Account-linked attribution stays strictly opt-in.** Pseudonymous `tsub_<32hex>` attribution defaults to `false` on every account and is stamped onto envelopes only when explicitly enabled.

## Consequences

- CLI surface: `vox telemetry doctor|consent|status|export|preview|enqueue|upload|account|intelligence`.
- `vox-telemetry-otlp` remains strictly an L3 surface dependency (`vox-cli`, `vox-gui`, `vox-orchestrator-d`); `vox-orchestrator` triggers drains via an injected `SpoolDrainer` trait handle.
- Zero raw source code, paths, prompts, emails, or IP addresses ever enter the spool or central PostgreSQL database (`telemetry_ingest.events`).

## See also

- [Telemetry trust SSOT](../architecture/telemetry-trust-ssot.md)
- [Environment variables (SSOT)](../reference/env-vars.md)
