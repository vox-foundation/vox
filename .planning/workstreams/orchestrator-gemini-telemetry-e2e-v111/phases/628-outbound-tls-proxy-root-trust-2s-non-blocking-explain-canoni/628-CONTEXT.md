# Phase 628: Outbound TLS Proxy Root Trust, `<2s` Non-Blocking Explain & Canonical `VoxDb` Store Unification - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase via `/gsd-autonomous`)

<domain>
## Phase Boundary

Make Vox's HTTP egress work reliably behind custom-CA TLS proxies/sandboxes (`SSL_CERT_FILE` / `CURL_CA_BUNDLE`), eliminate the 46-second `vox model explain` stall, and unify `VoxDb` store access + daemon IPC read proxying without `layers.toml` fan-in regressions (`TLSDB-01..04`).

</domain>

<decisions>
## Implementation Decisions

### Locked Milestone Decisions (`D1..D4`)
- Parse custom PEM CA bundles per-certificate via `rustls-pemfile` so a single malformed entry never drops valid proxy/enterprise root CAs (`TLSDB-01`).
- Keep `vox-secrets` `max_dependents <= 35` in `docs/src/architecture/layers.toml` (`TLSDB-01`).
- Bound local offline endpoint probes and eliminate synchronous catalog refresh stalls on read-only CLI model inspection so `vox model explain` and `vox model scoreboard` complete in `< 2.0s` warm (`TLSDB-02`).
- Unify canonical `DbConnectSurface` across CLI, `vox-orchestrator-d`, and `vox-orchestrator-mcp`, falling back to `vox-orchestrator-d` IPC on the same canonical store when write-locked (`TLSDB-03`).
- Scope `vox-ml-cli` `VoxDb` usage to short-lived write transactions and isolate automated tests with `VOX_SECRETS_VAULT_PATH` + `VOX_DATA_DIR` (`TLSDB-04`).

### the agent's Discretion
All internal module layout choices within `vox-http-client`, `vox-telemetry-otlp`, `vox-db`, `vox-cli-research`, and `vox-ml-cli` are at the agent's discretion within `layers.toml` and `secret-env-guard` rules.

</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-http-client/src/lib.rs`: `client_builder()` builds shared `reqwest::ClientBuilder`.
- `crates/vox-telemetry-otlp/src/upload.rs`: builds independent `reqwest::Client::builder()` (`drift-allow(reqwest-bypass)`).
- `crates/vox-cli-research/src/model/explain.rs`: `vox model explain` entrypoint (measured 46s cold/warm runtime due to synchronous catalog refresh/probes).
- `crates/vox-db/src/canonical_store.rs`: canonical DB path & surface resolution.

</code_context>

<specifics>
## Specific Ideas

- Never run blanket `git reset`/`checkout` or `cargo fmt --all`; format only touched `.rs` files with `rustfmt --edition 2024`.

</specifics>

<deferred>
## Deferred Ideas

None.

</deferred>
