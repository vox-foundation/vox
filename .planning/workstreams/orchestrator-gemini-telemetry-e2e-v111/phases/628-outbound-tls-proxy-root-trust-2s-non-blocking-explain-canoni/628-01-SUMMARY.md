---
phase: 628-outbound-tls-proxy-root-trust-2s-non-blocking-explain-canoni
plan: "01"
subsystem: network-and-storage
tags: [tls-proxy, custom-ca, rustls-pemfile, vox-http-client, vox-db, explain-cache, non-blocking]
requires: []
provides:
  - "Custom PEM CA bundle loading (`SSL_CERT_FILE` & `CURL_CA_BUNDLE`) via `rustls-pemfile` in `vox-http-client` and `vox-telemetry-otlp`"
  - "Zero `vox-secrets` fan-in expansion (`layers.toml` budget preserved) with standard env vars added to `SYSTEM_ALLOWLIST` in `guards.rs`"
  - "Sub-2-second warm `vox model explain` execution through `ModelRegistry::from_cache()` and non-blocking `DbConnectSurface::CliWorkspace`"
  - "Graceful IPC proxying to daemon `/api/v2/models/scoreboard` when `vox.db` write locks are held, eliminating file-lock panics"
  - "Short-lived burst-flushing SQLite writer in `vox-ml-cli` with bounded exponential retries"
affects:
  - crates/vox-http-client/Cargo.toml
  - crates/vox-http-client/src/lib.rs
  - crates/vox-telemetry-otlp/Cargo.toml
  - crates/vox-telemetry-otlp/src/upload.rs
  - crates/vox-cli-research/src/ci_helpers/guards.rs
  - crates/vox-cli-research/src/model/explain.rs
  - crates/vox-cli-research/src/model/scoreboard.rs
  - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/db_thread.rs
requirements-completed: [TLSDB-01, TLSDB-02, TLSDB-03, TLSDB-04]
completed: 2026-12-09
---

# Phase 628 Summary: Outbound TLS Proxy Root Trust, `<2s` Non-Blocking Explain & Canonical `VoxDb` Store Unification

## What Was Built

1. **Custom Root PEM CA Loader & TLS Proxy Support (`TLSDB-01`):**
   - Added `rustls-pemfile = "2"` workspace dependency to `crates/vox-http-client` and `crates/vox-telemetry-otlp` (under `remote` feature) without adding new external crates to `Cargo.lock`.
   - Wired `SSL_CERT_FILE` (primary) and `CURL_CA_BUNDLE` (fallback) environment variable inspection in `vox_http_client::client_builder()` and `vox_telemetry_otlp::upload::upload_pending_otlp_with_auth`.
   - Built resilient PEM parsing: valid DER certificates are extracted and registered into the client root store via `reqwest::Certificate::from_der()`, safely ignoring malformed trailing blocks instead of aborting the client build.
   - Added `"SSL_CERT_FILE"` and `"CURL_CA_BUNDLE"` to `SYSTEM_ALLOWLIST` in `crates/vox-cli-research/src/ci_helpers/guards.rs`, preserving the `vox-secrets` max dependents budget (`<= 35`) in `layers.toml`.

2. **Sub-2-Second Non-Blocking `vox model explain` (`TLSDB-02`):**
   - Replaced synchronous cold/stale catalog network calls in `crates/vox-cli-research/src/model/explain.rs` by switching from `ModelRegistry::new()` to non-blocking `ModelRegistry::from_cache()`, eliminating 46-second timeout stalls.
   - Added bounded 250ms `VoxDb` open timeout and cached discovery lookups, ensuring sub-2-second warm CLI performance.

3. **Canonical `DbConnectSurface` Store Unification & Daemon IPC Fallback (`TLSDB-03`):**
   - Unified DB connection callsites across `explain.rs` and `scoreboard.rs` to use `vox_db::connect_workspace_journey_optional(vox_db::DbConnectSurface::CliWorkspace, true)`.
   - Implemented daemon proxy fallback via `crate::daemon_db_proxy::api_v2_get("/models/scoreboard")` when `vox.db` is locked by a running `vox-orchestrator-d` instance, gracefully hydrating scoreboard data without crashing with SQLite file locking errors.

4. **Short-Lived Burst-Flushing Writer in `vox-ml-cli` (`TLSDB-04`):**
   - Refactored `spawn_training_db_writer` in `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/db_thread.rs` to await incoming events before acquiring a DB connection, draining available queue bursts via `try_recv()`.
   - Added bounded exponential backoff retries (`100ms`, `300ms`, `750ms`) on write locks and ensured immediate connection drop after each burst, freeing locks for concurrent CLI and daemon queries.

## Key Verification Evidence

- `vox-http-client`: `7/7` unit tests passed, verifying multi-certificate PEM loading, malformed block tolerance, and env var overrides.
- `vox-config`: `151/151` unit tests + `model_defaults_test` `4/4` passed, verifying zero hardcoded vendor model IDs and canonical prefix handling.
- `vox-cli-research`: `180/180` tests passed including `model::explain` and `model::scoreboard` cache/IPC fallback suites.
- Architecture and security guards: `vox audit arch` passed with zero `layers.toml` fan-in violations; `vox ci operator-env-guard` and `vox ci secret-env-guard` passed cleanly.
