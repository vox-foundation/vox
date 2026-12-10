---
phase: 631-telemetry-taxonomy-parity-deterministic-vox-crypto-public-sl
plan: "01"
subsystem: telemetry-and-spool
tags: [telemetry, taxonomy, vox-crypto, blake3, spool-quarantine, batch-splitting]
requires: [628-outbound-tls-proxy-root-trust-2s-non-blocking-explain-canoni, 629-googledirectcatalog-live-auto-discovery-gemini-3-5-3-8-4-x-h, 630-unified-decide-multi-mode-clutch-router-free-efficiency-bala]
provides:
  - "Updated telemetry collection taxonomy with 16 canonical providers and normalized aliases"
  - "Deterministic `vox-crypto` BLAKE3 hashing: unsalted 64-hex for public slugs, salted for local paths"
  - "Normalized 64-hex lowercase `vox.install_id` ensuring compliance with server DDL constraints"
  - "Dynamic spool upload batching: `<= 100` items and `< 256 KiB` per request"
  - "Poison-pill quarantine isolation on HTTP 400/422 validation rejections"
  - "Synchronous non-dropping `SpoolSink` enqueue in `bench/mod.rs` for `ModelCall` and `ModelBenchCase` events"
affects:
  - contracts/telemetry/collection-taxonomy.v1.json
  - crates/vox-telemetry/src/types.rs
  - crates/vox-telemetry-otlp/Cargo.toml
  - crates/vox-telemetry-otlp/src/project.rs
  - crates/vox-telemetry-otlp/src/redact.rs
  - crates/vox-telemetry-otlp/src/otlp_json.rs
  - crates/vox-cli/src/telemetry_spool.rs
  - crates/vox-cli-research/src/model/bench/mod.rs
requirements-completed: [TELEM-01, TELEM-02, TELEM-03, TELEM-04]
completed: 2026-12-09
---

# Phase 631 Summary: Telemetry Taxonomy Parity, Deterministic `vox-crypto` Public-Slug Hashing & Poison-Pill Quarantine

## What Was Built

1. **Taxonomy Parity & Provider Alias Normalization (`TELEM-01`, `TELEM-03`):**
   - Expanded `contracts/telemetry/collection-taxonomy.v1.json` with all 16 canonical providers (`openrouter`, `openai`, `anthropic`, `google`, `groq`, `cerebras`, `mistral`, `deepseek`, `sambanova`, `hf_router`, `huggingface`, `hf_endpoint`, `ollama`, `voxlocal`, `omlx`, `populi`).
   - Added `google_direct`, `ollama`, `huggingface`, `omlx`, `mens_local` to valid discovery sources and `benchmark_verdict` to evidence types.
   - Enhanced `redact_event` in `crates/vox-telemetry-otlp/src/redact.rs` to validate enum values against allowed sets, normalizing common aliases (`gemini` -> `google`, `vox_local` -> `voxlocal`, `populimesh` -> `populi`) and filtering unvetted values.

2. **Deterministic `vox-crypto` BLAKE3 Hashing (`TELEM-02`):**
   - Replaced direct `sha2` usage in `crates/vox-telemetry-otlp` with `vox-crypto`, keeping `vox/crypto/banned-crate-import` clean.
   - Implemented deterministic public slug hashing: public identifiers (`vendor/slug` or bare model names) are hashed unsalted via `vox_crypto::secure_hash` into 64-hex strings, matching intelligence bundle IDs 1:1.
   - Local filesystem paths are hashed with `install_salt` + `vox_crypto::secure_hash`, preserving operator privacy.
   - Enforced 64-character lowercase hex normalization for `vox.install_id` in both `to_otlp_log` and `merge_otlp_log_batch`, ensuring compatibility with server-side `client_id ~ '^[0-9a-f]{64}$'` database constraints.

3. **Dynamic `< 256 KiB` Batch Splitting & Poison-Pill Isolation (`TELEM-04`):**
   - Upgraded `upload_pending_with_account` in `crates/vox-cli/src/telemetry_spool.rs` to pack and split batches dynamically: each outgoing payload is constrained to `<= 100` records and `< 256 KiB` (`262,144` bytes).
   - Added automatic quarantine routing: corrupt or unparseable JSON spool files are immediately isolated to `<spool_root>/quarantine/`.
   - Built resilient bisection retry on HTTP 400/422 responses: rather than wedging or retrying 100-file batches repeatedly, batches are unpacked so valid events upload cleanly and only rejected records are quarantined.

4. **Synchronous `SpoolSink` Enqueue & E2E Helios Ingestion:**
   - Updated `bench/mod.rs` to synchronously enqueue `ModelCall` and `ModelBenchCase` telemetry events into `SpoolSink` without dropping.
   - Verified live ingestion on Helios (`https://vox-telemetry.178-156-212-19.sslip.io`):
     - `vox.model_call`: 63
     - `vox.model_bench_case`: 63
     - `vox.default_decision`: 12
     - `vox.command`: 6
     - Total: 144 events ingested and verified in `vox_ops`.

## Key Verification Evidence

- `vox-telemetry-otlp`: `34/34` unit tests passed, verifying BLAKE3 hashing, taxonomy validation, and alias normalization.
- `vox-cli`: `telemetry_spool` `9/9` tests passed, verifying batch splitting under 256 KiB and quarantine isolation.
- Crypto policy: `vox audit code` passed with zero `banned-crate-import` violations.
- Live signed bundle: verified `ed25519` signature (`128` hex chars) from signer `da5d0516...` with community $k=20$ floor enforced.
