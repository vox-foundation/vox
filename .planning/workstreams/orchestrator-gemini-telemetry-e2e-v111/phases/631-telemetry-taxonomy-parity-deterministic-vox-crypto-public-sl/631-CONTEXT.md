# Phase 631: Telemetry Taxonomy Parity, Deterministic `vox-crypto` Public-Slug BLAKE3 Hashing & Poison-Pill Spool Quarantine - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase via `/gsd-autonomous`)

<domain>
## Phase Boundary

Align client telemetry emission, redaction, OTLP `vox.install_id` 64-hex formatting, and batch uploading with `vox-crypto` policy and `vox-ops` database constraints so public model performance aggregates cleanly across installs while malformed/legacy spool files quarantine safely (`TELEM-01..04`).

</domain>

<decisions>
## Implementation Decisions

### Locked Milestone & Architectural Decisions
- Expand `contracts/telemetry/collection-taxonomy.v1.json` (`provider` across all 16 canonical providers, `source` adding `google_direct`/`ollama`/`huggingface`/`omlx`/`mens_local`, `evidence` adding `benchmark_verdict`, plus `clutch`, `ttft_bucket`, `tpot_bucket`) and sync shared contracts to `../vox-ops` (`vox ci cross-repo-parity --sync`) (`TELEM-01`).
- Remove direct `sha2` dependency from `crates/vox-telemetry-otlp` (`AGENTS.md §Cryptography Policy`), hash `vox.install_id` to 64 lowercase hex characters via `vox_crypto` so it satisfies `vox-ops-ingest`'s `client_id ~ '^[0-9a-f]{64}$'` invariant (including normalizing UUID `vox.install_id` values during `merge_otlp_log_batch` so existing `17,702` pending spool files upload cleanly!), and hash public `vendor/slug` model IDs with deterministic `vox_crypto::secure_hash` (`model_id_blake3_hex`) matching `intelligence_bundle.rs` 1:1 while keeping local filesystem model paths per-install salted (`TELEM-02`, `TELEM-04`).
- Validate enum field values against `collection-taxonomy.v1.json` in `redact_event` before spooling (`TELEM-03`).
- Dynamically split merged OTLP upload batches under `256 KiB` (`<= 100` records) and bisect/quarantine HTTP-400 or unparseable poison-pill spool files into `.vox/telemetry-upload-queue/quarantine/` (`TELEM-04`).

### the agent's Discretion
Internal helper organization across `vox-crypto`, `vox-telemetry-otlp`, and `vox-cli::telemetry_spool` within `layers.toml` edges.

</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-telemetry-otlp/src/{project.rs,redact.rs,otlp_json.rs,upload.rs}`
- `crates/vox-cli/src/telemetry_spool.rs`
- `contracts/telemetry/collection-taxonomy.v1.json`

</code_context>

<specifics>
## Specific Ideas

- Existing `17,702` spool files in `.vox/telemetry-upload-queue/pending/` have UUID `vox.install_id` (`36` chars) while `vox-ops-ingest` checks `^[0-9a-f]{64}$`; deterministic BLAKE3 normalization in `merge_otlp_log_batch` + `to_otlp_log` rescues valid queued OTLP files while quarantining any schema-violating ones!

</specifics>

<deferred>
## Deferred Ideas

None.

</deferred>
