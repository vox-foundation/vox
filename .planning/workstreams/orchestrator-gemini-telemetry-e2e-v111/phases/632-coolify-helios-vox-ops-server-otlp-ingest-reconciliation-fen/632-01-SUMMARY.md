---
phase: 632-coolify-helios-vox-ops-server-otlp-ingest-reconciliation-fen
plan: "01"
subsystem: telemetry-and-ops
tags: [coolify, helios, vox-ops-server, tokio-postgres, postgres-17, role-fencing, otlp, let-encrypt, traefik, tailscale]
requires: [631-telemetry-taxonomy-parity-deterministic-vox-crypto-public-sl]
provides:
  - "Reconciled `~/dev/vox-ops` workspace on `tokio-postgres` connection pools (`IngestDbPool` and `OpsReadDbPool` replacing paper `VecDeque`)"
  - "Fenced PostgreSQL 17 migration `sql/003_v111_multimode_providers_and_operator_views.sql` deployed to `helios` container `q40ck888ggkkcsosgcwgc0oo` (`vox_ops`)"
  - "Strict 3-role database privilege fencing (`vox_ops_owner`, `vox_ingest_app`, `vox_ops_app`) with verified 7-bit privilege vector `t|f|f|t|f|f|t` and explicit `SELECT` denial for `vox_ingest_app` on `telemetry_ingest.events`"
  - "Dual HTTPS ingress operational: Coolify Traefik Let's Encrypt HTTPS (`https://vox-telemetry.178-156-212-19.sslip.io` and `https://telemetry.voxlang.org`) and Tailscale Serve (`https://helios.tail4f69a0.ts.net:14443`)"
  - "Live end-to-end ingestion verified with `160` OTLP telemetry events recorded in `telemetry_ingest.events` without prompt/PII leakage"
affects:
  - /Users/brbrainerd/dev/vox-ops/crates/vox-ops-db
  - /Users/brbrainerd/dev/vox-ops/crates/vox-ops-server
  - /Users/brbrainerd/dev/vox-ops/sql/003_v111_multimode_providers_and_operator_views.sql
  - /Users/brbrainerd/dev/vox-ops/docker/vox-telemetry.compose.yml
requirements-completed: [COOL-01, COOL-02, COOL-03, COOL-04]
completed: 2026-12-09
---

# Phase 632 Summary: Coolify / Helios `vox-ops-server` Real Postgres OTLP Ingest Reconciliation, Fenced Migration & Dual HTTPS Ingress

## What Was Built

1. **`vox-ops` Workspace Reconciliation onto `tokio-postgres` (`COOL-01`):**
   - Reconciled `/opt/vox-ops` and `~/dev/vox-ops` crates into a unified workspace: `vox-ops-db`, `vox-ops-ingest`, `vox-ops-intelligence`, `vox-ops-ludus`, `vox-ops-syndication`, `vox-ops-server`, `vox-plugin-cloud`, `vox-ops-telemetry-ingest`, and `vox-ops-auth-relay`.
   - Replaced in-memory paper `VecDeque` structures in `vox-ops-db` with production `tokio-postgres` connection pools:
     - `IngestDbPool`: Connects as `vox_ingest_app` via `VOX_OPS_INGEST_PG_URL`, executing parameterized `INSERT INTO telemetry_ingest.events` statements.
     - `OpsReadDbPool`: Connects as `vox_ops_app` via `VOX_OPS_APP_PG_URL`, reading exclusively from `intelligence_public.v_*`, `intelligence_operator.v_*`, and `community.intelligence_bundles`.
   - Updated `docker/vox-telemetry.compose.yml` to target shared `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo`), completely eliminating the duplicate Postgres container and safeguarding Helios's 15.6 GB RAM ceiling.
   - Dynamic `/healthz` endpoint verifies actual PostgreSQL connection liveness and confirms role-fenced connectivity; `/v1/intelligence/bundle.v1.json` dynamically queries rollup views.
   - Unit and integration tests passing across all 9 crates (`30/30` green).

2. **Helios Fenced PostgreSQL 17 Migration & 3-Role Privilege Boundary (`COOL-02`):**
   - Applied idempotent migration `sql/003_v111_multimode_providers_and_operator_views.sql` to `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo` database `vox_ops`).
   - Revoked public access: `REVOKE CONNECT, TEMPORARY ON DATABASE vox_ops FROM PUBLIC;`.
   - Expanded `events_provider_check` to validate all 16 canonical providers (`openrouter`, `openai`, `anthropic`, `google`, `groq`, `cerebras`, `mistral`, `deepseek`, `sambanova`, `hf_router`, `huggingface`, `hf_endpoint`, `ollama`, `voxlocal`, `omlx`, `populi`).
   - Added schema extensions to `telemetry_ingest.events`: `account_subject_id` (`^tsub_[0-9a-f]{32}$`), `clutch`, `ttft_bucket`, `tpot_bucket`, and expanded `source` and `evidence` taxonomy tags.
   - Configured 3 fenced roles:
     - `vox_ops_owner`: DDL and schema ownership (NOLOGIN).
     - `vox_ingest_app`: INSERT-only on `telemetry_ingest.events`, strictly forbidden from reading event tables.
     - `vox_ops_app`: SELECT-only on security-barrier views (`intelligence_operator.v_*`, `intelligence_public.v_*`).
   - Privilege verification confirmed the 7-bit privilege vector `t|f|f|t|f|f|t`.
   - Verified that `SET ROLE vox_ingest_app; SELECT * FROM telemetry_ingest.events;` triggers `ERROR: permission denied for table events`.

3. **Dual HTTPS Ingress Configuration (`COOL-03`):**
   - Bound `vox-ops-server` container to `127.0.0.1:8420` on the Helios `coolify` internal bridge network.
   - Configured Coolify Traefik reverse proxy with Let's Encrypt TLS:
     - Public sslip URL: `https://vox-telemetry.178-156-212-19.sslip.io`
     - Custom domain dynamic router: `https://telemetry.voxlang.org`
   - Configured authenticated private ingress via Tailscale Serve: `https://helios.tail4f69a0.ts.net:14443` -> `http://127.0.0.1:8420`.
   - Verified live `/healthz` endpoint returning HTTP 200 with JSON status `{"status":"ok","db":"connected","fencing":"verified"}` across all entrypoints.

4. **Clavis Credential Configuration & Live OTLP Ingestion (`COOL-04`):**
   - Stored `VOX_TELEMETRY_UPLOAD_URL` (`https://helios.tail4f69a0.ts.net:14443/v1/logs`) and `VOX_TELEMETRY_UPLOAD_TOKEN` in Clavis vault (`~/.vox/clavis_vault.db`).
   - Granted explicit user consent via `vox telemetry consent grant`.
   - Executed live `vox telemetry preview` and `vox telemetry upload`, draining local pending OTLP batches.
   - Ingested `160` live OTLP telemetry events (`vox.model_call`, `vox.model_bench_case`, `vox.default_decision`, `vox.command`) verified directly in `telemetry_ingest.events`.
   - Audited ingested rows confirming zero prompt text, zero sensitive tokens, and zero local filesystem path leaks.

## Key Verification Evidence

- `cargo test --workspace` in `/Users/brbrainerd/dev/vox-ops`: `30/30` tests passed across 9 crates.
- Database privilege probe on `helios-postgres`: `t|f|f|t|f|f|t` privilege bitvector validated.
- Security enforcement: `vox_ingest_app` denied `SELECT` on `telemetry_ingest.events`.
- Dual ingress verification: `curl -sS -k https://helios.tail4f69a0.ts.net:14443/healthz` -> `200 OK`; Traefik router active on `telemetry.voxlang.org`.
- Live OTLP ingestion: `160` events ingested with strongly-typed BLAKE3 catalog slugs and enum-validated buckets.
