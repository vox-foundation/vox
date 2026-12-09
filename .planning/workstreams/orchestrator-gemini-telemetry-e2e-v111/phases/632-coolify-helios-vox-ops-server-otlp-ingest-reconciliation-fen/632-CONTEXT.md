# Phase 632: Coolify / Helios `vox-ops-server` OTLP Ingest Reconciliation, Fenced Postgres Migration & Dual HTTPS Ingress - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase via `/gsd-autonomous`)

<domain>
## Phase Boundary

Reconcile `~/dev/vox-ops` with `/opt/vox-ops` running on Helios, migrate fenced `helios-postgres` (`vox_ops.telemetry_ingest.events`), expose HTTPS ingress on Tailscale (`:14443`) + Coolify Traefik (`telemetry.voxlang.org`), configure local Clavis upload credentials + consent, and verify live telemetry ingestion (`COOL-01..04`).

</domain>

<decisions>
## Implementation Decisions

- Sync & reconcile the 6-crate `/opt/vox-ops` server stack (`vox-ops-db`, `vox-ops-ingest`, `vox-ops-intelligence`, `vox-ops-ludus`, `vox-ops-syndication`, `vox-ops-server`) with `~/dev/vox-ops`, keeping `vox-telemetry.compose.yml` bound to shared `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo`, zero duplicate Postgres container).
- Replace hardcoded `[7u8; 32]` Ed25519 key in `vox-ops-server` with an env-loaded random 32-byte Ed25519 key (`VOX_OPS_BUNDLE_SIGNING_KEY_HEX`) generated securely on Helios.
- Migrate `vox_ops.telemetry_ingest.events` (`events_provider_check` across all 16 providers, `account_subject_id`, `clutch`, `ttft_bucket`, `tpot_bucket`), alias `/v1/intelligence/bundle.json` <-> `/v1/intelligence/bundle.v1.json`, expose `tailscale serve --bg --https=14443 http://127.0.0.1:8420` + `/data/coolify/proxy/dynamic/vox-telemetry.yaml` (`telemetry.voxlang.org`), store `VOX_TELEMETRY_UPLOAD_URL` + `VOX_TELEMETRY_UPLOAD_TOKEN` in local Clavis, grant consent, and upload live batches.

</decisions>
