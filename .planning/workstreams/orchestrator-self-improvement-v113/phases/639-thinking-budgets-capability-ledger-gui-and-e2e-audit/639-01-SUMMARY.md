---
phase: 639-thinking-budgets-capability-ledger-gui-and-e2e-audit
plan: "01"
subsystem: orchestrator-self-improvement
tags: [thinking-budgets, capability-ledger, gui-observability, e2e-proof, helios, cross-catalog]
requires: [635-dogfood-and-wire-correctness, 636-single-selection-funnel-and-socrates-unification, 637-universal-facade-telemetry-and-runtime-failover, 638-single-leader-daemon-autonomic-worker]
provides:
  - "Offline cross-catalog peer enrichment (`ModelRegistry::enrich_direct_specs_from_cached_peers`) updating direct specs with canonical slug pricing and context limits"
  - "Dialect-aware thinking budget policy in `vox-llm-egress` ensuring reasoning tokens do not starve short max_tokens turns"
  - "`ModelCapabilityOverrideLedgerV1` (`~/.vox/cache/model-capability-overrides.v1.json`, 24h TTL) with strict anti-poisoning `detect_explicit_unsupported_parameter` for runtime capability downgrades"
  - "`RoutingIntelligenceDiagnosticsDto` and `/api/v2/models/intelligence-diagnostics` for Vox Axis GUI observability"
  - "Live end-to-end verification of >30s `.vox/` review dogfood, 1-hop 404 failover, Helios OTLP event uploads, and signed bundle sync"
affects:
  - crates/vox-orchestrator/src/models/registry/catalog_seed.rs
  - crates/vox-orchestrator/src/models/capability_override.rs
  - crates/vox-llm-egress/src/thinking_budget.rs
  - crates/vox-llm-egress/src/lib.rs
  - crates/vox-llm-egress/src/wire.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/models.rs
tech-stack:
  added: []
  patterns:
    - "Offline cross-catalog spec enrichment matching canonical slugs to backfill missing provider pricing/context without runtime network I/O"
    - "Dialect-aware thinking budget adjustment matching provider wire schemas (Anthropic, Gemini, OpenAI) to prevent thought-token starvation"
    - "Scoped runtime capability override ledger with TTL and explicit HTTP 400 error payload validation to prevent ledger poisoning"
    - "Unified routing intelligence DTO exposing active tombstones, capability overrides, signed bundle health, and clutch winners"
key-files:
  created:
    - crates/vox-orchestrator/src/models/capability_override.rs
    - crates/vox-llm-egress/src/thinking_budget.rs
  modified:
    - crates/vox-orchestrator/src/models/registry/catalog_seed.rs
    - crates/vox-llm-egress/src/lib.rs
    - crates/vox-llm-egress/src/wire.rs
    - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
    - crates/vox-orchestrator-mcp/src/gui_ops/models.rs
key-decisions:
  - "Direct specs (e.g. GoogleDirect, AnthropicDirect) enrich pricing ($0.00375 / 1k tokens) and context bounds offline from cached OpenRouter peer specs via canonical_slug."
  - "Thinking budget policy clamps thinking tokens to max(min_budget, min(configured, max_tokens - headroom)) to eliminate thought starvation on short answers while respecting provider dialects."
  - "Capability downgrades in ModelCapabilityOverrideLedgerV1 require explicit upstream 'unsupported_parameter' payload matches, preventing transient timeouts or 500s from degrading model capabilities."
  - "Exposed additive routing intelligence diagnostics across /models/snapshot, /models/routing-summary, /models/routing-health, and dedicated /models/intelligence-diagnostics for Vox Axis GUI."
requirements-completed: [INTEL-01, INTEL-02, INTEL-03]
completed: 2026-12-09
---

# Phase 639 Summary: Thinking Budgets, Capability Ledger, GUI Observability & Live E2E Closure

## Overview
Phase 639 completes the `v11.3` milestone (`orchestrator-self-improvement-v113`) by implementing offline cross-catalog peer enrichment, dialect-aware thinking budget management, scoped capability override tracking, GUI routing intelligence diagnostics, and comprehensive live end-to-end verification.

## Delivered Requirements

### INTEL-01: Offline Cross-Catalog Pricing Enrichment & Dialect Thinking Budgets
- **Cross-Catalog Peer Enrichment:**
  - Implemented `ModelRegistry::enrich_direct_specs_from_cached_peers` in `crates/vox-orchestrator/src/models/registry/catalog_seed.rs`.
  - Enriches `GoogleDirect` and `AnthropicDirect` specs with pricing and context limits from cached peer entries matching `canonical_slug` offline with zero additional network requests.
  - Live verified via `vox model explain --clutch balanced`, confirming `google-direct/gemini-flash-latest` enriched to `cost_per_1k=$0.00375`.
- **Dialect-Aware Thinking Budget Policy:**
  - Added thinking budget management in `crates/vox-llm-egress/src/{thinking_budget.rs,lib.rs,wire.rs}`.
  - Formulates provider-specific thinking budgets across Anthropic, Gemini, and OpenAI wire protocols, preventing thought tokens from exhausting short `max_tokens` reply limits.
  - Passed all `46/46` unit tests in `vox-llm-egress`.
  - Live verified via `vox model bench --suites chat`, where `google-direct/gemini-4-carbon` and `google-direct/gemini-flash-latest` each achieved `2/2` (100% pass rate, 0% error rate, $0.0012 total spend) without thought-token starvation.

### INTEL-02: Scoped Model Capability Override Ledger
- **Capability Override Ledger (`ModelCapabilityOverrideLedgerV1`):**
  - Implemented in `crates/vox-orchestrator/src/models/capability_override.rs`, persisting overrides to `~/.vox/cache/model-capability-overrides.v1.json` with a 24-hour TTL.
  - Strict anti-poisoning validation via `detect_explicit_unsupported_parameter` ensures capability flags (`supports_json`, `supports_tool_use`, `supports_reasoning`) are only downgraded on explicit HTTP 400 `unsupported_parameter` upstream payloads.
  - Wired into `ModelRegistry` catalog loading (`catalog_seed.rs`) and runtime HTTP 400 handling in `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs`.
  - Validated with all `377/377` `models::` tests passing in `vox-orchestrator`.

### INTEL-03: GUI Observability & Live End-to-End Audit
- **Routing Intelligence Diagnostics DTO:**
  - Implemented `RoutingIntelligenceDiagnosticsDto` in `crates/vox-orchestrator-mcp/src/gui_ops/models.rs`, exposing `active_tombstones_count`, `tombstoned_models`, `active_capability_overrides_count`, `intelligence_bundle_status`, and `clutch_winners_preview`.
  - Added `GET /api/v2/models/intelligence-diagnostics` and additive `intelligence_diagnostics` fields to `/models/routing-summary`, `/models/snapshot`, and `/models/routing-health`.
  - All `19/19` `gui_ops::models` tests passed.
- **Live E2E Verification & Audit (`contracts/reports/v113-orchestrator-self-improvement-proof.v1.json`):**
  - **Dogfood Review:** `88.77s` execution of `anthropic/claude-sonnet-4.6` reviewing `.vox/` files with 3,922 completion tokens, zero mid-JSON truncation, zero `.vox/` compiler hijack, and automatic facade OTLP `ModelCall` spooling.
  - **Runtime 1-Hop 404 Failover:** Tested `google-direct/gemini-2.5-flash` producing 404 -> recorded tombstone -> extracted replacement hint -> re-routed to `google-direct/gemini-3.5-flash-lite` -> returned "OK" in 1 hop ($0.00028).
  - **Helios Telemetry & Bundle Closure:** 35 OTLP events uploaded to `https://vox-telemetry.178-156-212-19.sslip.io`, and signed `OperatorFleet` bundle `2026.12.09.1` verified with 20 routing priors and 12 bench spoke priors.
  - **CI & Architectural Governance:** Passed `secret-env-guard`, `secrets-parity`, `cross-repo-parity` (4/4 repos, 58 shared contracts), `vox-doc-pipeline --lint-only` (0 errors), and `vox audit arch` (0 violations, 0 fan-in deltas).
