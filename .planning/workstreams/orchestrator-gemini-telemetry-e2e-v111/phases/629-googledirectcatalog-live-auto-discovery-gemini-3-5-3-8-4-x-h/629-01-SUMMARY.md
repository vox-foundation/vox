---
phase: 629-googledirectcatalog-live-auto-discovery-gemini-3-5-3-8-4-x-h
plan: "01"
subsystem: orchestrator-catalog
tags: [google-direct, discovery, gemini, tombstone, litellm-pricing, header-auth]
requires: [628-outbound-tls-proxy-root-trust-2s-non-blocking-explain-canoni]
provides:
  - "Live `GoogleDirectCatalog` discovery with `x-goog-api-key` header authentication and pagination"
  - "Structural capability synthesis and specialty media exclusion (`lyria`, `tts`, `image`, `banana`, `robotics`, etc.)"
  - "Clean prefix normalization via `native_model_id(\"gemini\", ...)` and `PricingSource::GoogleDirect`"
  - "Dynamic model discovery caching: 453 live models cached across 4 catalog providers"
  - "Persistent `ModelTombstoneLedgerV1` tracking HTTP 404 / deprecated models (`confirmed -> deprecated`)"
affects:
  - crates/vox-orchestrator-types/src/pricing.rs
  - crates/vox-config/src/inference.rs
  - crates/vox-actor-runtime/src/llm/chat.rs
  - crates/vox-actor-runtime/src/llm/stream.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs
  - crates/vox-orchestrator/src/models/tombstone.rs
  - crates/vox-orchestrator/src/catalog.rs
  - crates/vox-orchestrator/src/models/mod.rs
  - crates/vox-orchestrator/src/models/discovery_pipeline.rs
  - crates/vox-orchestrator/src/models/registry.rs
  - crates/vox-orchestrator/src/orchestrator/catalog_refresh.rs
  - crates/vox-cli-research/src/model/discover.rs
  - crates/vox-cli-research/src/model/bench/mod.rs
requirements-completed: [DISC-01, DISC-02, DISC-03, DISC-04]
completed: 2026-12-09
---

# Phase 629 Summary: `GoogleDirectCatalog` Live Auto-Discovery, Header Auth & 404 Deprecation Tombstoning

## What Was Built

1. **Direct Google Egress & Header Authentication (`DISC-01`):**
   - Added `PricingSource::GoogleDirect` to `crates/vox-orchestrator-types/src/pricing.rs`.
   - Updated `native_model_id("gemini", ...)` in `crates/vox-config/src/inference.rs` to strip `google-direct/`, `google/`, and `models/` prefixes, outputting bare slug identifiers expected by `/v1beta/openai/chat/completions`.
   - Replaced URL query param API keys (`?key=...`) with standard `x-goog-api-key` headers in `crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs` and `crates/vox-orchestrator/src/catalog.rs`, eliminating credential exposure in access logs and proxy URIs.

2. **Live `GoogleDirectCatalog` Auto-Discovery & Filtering (`DISC-01`, `DISC-03`):**
   - Implemented `GoogleDirectCatalog::refresh()` with multi-page `nextPageToken` traversal against `https://generativelanguage.googleapis.com/v1beta/models?pageSize=200`.
   - Implemented structural classification and filtering that excludes specialty non-text media models (`lyria`, `tts`, `image`, `imagen`, `veo`, `audio`, `robotics`, `aqa`, `banana`, `transcribe`, `computer-use`) from standard text/code generation routing.
   - Synthesized generation traits, context limits, and tier metadata (`Fast`, `Pro`, `Elite`) using structural metadata without hardcoding versioned model ID strings, passing `model_defaults_test`.

3. **Multi-Source Catalog Consolidation & Calibration (`DISC-02`, `DISC-03`):**
   - Integrated `GoogleDirectCatalog` alongside OpenRouter, HuggingFace, and MENS in `run_unified_catalog_refresh()`.
   - Calibrated `MensCatalog` `param_count_b` rungs across local adapters, ensuring proper monotonic proxy quality scaling.
   - Live discovery execution (`vox model discover --force`) successfully registered and cached 453 models:
     - OpenRouter: 357
     - Google Direct: 53
     - MENS Local: 24
     - HuggingFace: 3

4. **HTTP 404 Deprecation & Tombstone Ledger (`DISC-04`):**
   - Created `crates/vox-orchestrator/src/models/tombstone.rs` with `ModelTombstoneLedgerV1` (`~/.vox/cache/model-tombstones.v1.json`).
   - Tagged upstream 404 / "no longer available" responses with `MODEL_NOT_FOUND_PREFIX` in `vox-actor-runtime`.
   - Verified tombstone transition on retired models: `google-direct/gemini-2.5-flash` transitioned from `confirmed` to `deprecated` with replacement hint `gemini-3.5-flash-lite`, preventing repetitive query failure loops.

## Key Verification Evidence

- `vox model discover --force`: 453 models discovered across 4 sources; verified 53 Google Direct models parsed with zero credential leaks.
- `GoogleModelsResponse` unit tests: verified correct handling of missing capability fields, pagination merging, and specialty media exclusion.
- `ModelTombstoneLedgerV1`: verified 404 detection and deprecation recording on `google-direct/gemini-2.5-flash`.
- Code policy: `vox audit code` clean, with zero forbidden LLM provider host hardcodes or banned crypto crates.
