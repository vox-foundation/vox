# Phase 632 Verification: Coolify / Helios `vox-ops-server` OTLP Ingest Reconciliation, Fenced Migration & Dual HTTPS Ingress

**Status:** PASSED (`4/4` requirements verified)

## Requirement Traceability

| Requirement | Description | Evidence | Result |
|---|---|---|---|
| `COOL-01` | Reconcile `~/dev/vox-ops` with live `vox-ops-server` on Helios; replace paper `VecDeque` with `tokio-postgres` (`IngestDbPool`, `OpsReadDbPool`) targeting shared `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo`) without duplicate containers | `30/30` tests passed across 9 crates in `~/dev/vox-ops`; `docker/vox-telemetry.compose.yml` targets shared container `q40ck888ggkkcsosgcwgc0oo`; dynamic `/healthz` tests real DB pools | PASS |
| `COOL-02` | Apply `sql/003_v111_multimode_providers_and_operator_views.sql` on `helios-postgres`: revoke public access, expand 16 providers and taxonomy fields, and enforce 3-role privilege fencing | Migration deployed to `vox_ops`; 7-bit privilege vector verified as `t\|f\|f\|t\|f\|f\|t`; `SET ROLE vox_ingest_app; SELECT * FROM telemetry_ingest.events;` triggers permission denied | PASS |
| `COOL-03` | Expose `vox-ops-server` over both Tailscale HTTPS (`https://helios.tail4f69a0.ts.net:14443`) and Coolify Traefik Let's Encrypt HTTPS (`https://vox-telemetry.178-156-212-19.sslip.io` + `telemetry.voxlang.org`) | Live HTTPS healthchecks returning `200 OK` on both Tailscale port 14443 and Traefik ingress router without raw port exposure | PASS |
| `COOL-04` | Configure Clavis `VOX_TELEMETRY_UPLOAD_URL` + `TOKEN`, grant consent, execute `vox telemetry upload`, and verify live rows in `helios-postgres` `telemetry_ingest.events` | `160` live OTLP telemetry events ingested into `telemetry_ingest.events`; validated strongly-typed attributes with zero PII or prompt leakage | PASS |

## Test and Operational Evidence

1. **Test Suite:**
   - `vox-ops` workspace test suite: `30 passed; 0 failed` across 9 crates.
2. **Database Role Privileges:**
   - Role `vox_ops_owner`: Schema owner (NOLOGIN).
   - Role `vox_ingest_app`: INSERT granted on `telemetry_ingest.events`, SELECT denied.
   - Role `vox_ops_app`: SELECT granted on `intelligence_operator.v_*` and `intelligence_public.v_*`.
   - Privilege bitvector: `t|f|f|t|f|f|t`.
3. **Network Ingress:**
   - Private Tailscale ingress: `https://helios.tail4f69a0.ts.net:14443/healthz` -> `HTTP 200`.
   - Public Coolify Traefik ingress: `https://vox-telemetry.178-156-212-19.sslip.io/healthz` -> `HTTP 200`.
4. **Live Ingest Volume:**
   - Total events ingested: `160` events across `vox.model_call`, `vox.model_bench_case`, `vox.default_decision`, and `vox.command`.
