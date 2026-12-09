---
phase: 639-thinking-budgets-capability-ledger-gui-and-e2e-audit
verified: 2026-12-09T05:35:00Z
status: passed
score: 3/3 success criteria verified
---

# Phase 639 Verification Report

## Scope & Requirements Checked
Requirements: `INTEL-01`, `INTEL-02`, `INTEL-03`.

## Executed Checks & Observed Outputs
| Requirement | Component / Verification Scope | Verification Method / Evidence Path | Observed Result | Status |
|---|---|---|---|---|
| `INTEL-01` | Cross-Catalog Pricing & Thinking Budgets | `crates/vox-orchestrator/src/models/registry/catalog_seed.rs`, `crates/vox-llm-egress/src/{thinking_budget.rs,lib.rs,wire.rs}` | Offline pricing enrichment verified (`google-direct/gemini-flash-latest` cost_per_1k=$0.00375); 46/46 `vox-llm-egress` tests passed; `vox model bench --suites chat` scored 2/2 (1.00) on both Gemini 4 Carbon and Flash Latest with 0% error and no thought starvation | Passed |
| `INTEL-02` | Capability Override Ledger & Anti-Poisoning | `crates/vox-orchestrator/src/models/capability_override.rs`, `catalog_seed.rs`, `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs` | 24h TTL ledger at `~/.vox/cache/model-capability-overrides.v1.json`; explicit `unsupported_parameter` error detector prevents false downgrades; 377/377 `vox-orchestrator` `models::` tests passed | Passed |
| `INTEL-03` | GUI Diagnostics & Live E2E Audit Proof | `crates/vox-orchestrator-mcp/src/gui_ops/models.rs`, `contracts/reports/v113-orchestrator-self-improvement-proof.v1.json` | `GET /api/v2/models/intelligence-diagnostics` + additive diagnostics fields on 3 endpoints (19/19 tests passed); 88.77s Sonnet 4.6 dogfood review; 1-hop 404 failover; 35 OTLP events uploaded to Helios; signed bundle 2026.12.09.1 synced; CI guards & arch audit passed | Passed |

## Evidence Details

### INTEL-01: Cross-Catalog Pricing Enrichment & Thinking Budgets
- **Implementation:** `ModelRegistry::enrich_direct_specs_from_cached_peers` in `crates/vox-orchestrator/src/models/registry/catalog_seed.rs`; dialect-aware thinking budget policy in `crates/vox-llm-egress/src/{thinking_budget.rs,lib.rs,wire.rs}`.
- **Unit Verification:** `46/46` unit tests in `vox-llm-egress` passing.
- **Live CLI Verification:**
  - `vox model explain --clutch balanced`: `google-direct/gemini-flash-latest` verified with offline enriched pricing `cost_per_1k=$0.00375`.
  - `vox model bench --suites chat`: `google-direct/gemini-4-carbon` (2/2, 100%) and `google-direct/gemini-flash-latest` (2/2, 100%), error rate 0.0%, total spend $0.0012 without thought-token starvation on short answers.

### INTEL-02: Scoped Model Capability Override Ledger
- **Implementation:** `ModelCapabilityOverrideLedgerV1` (`crates/vox-orchestrator/src/models/capability_override.rs`) cached at `~/.vox/cache/model-capability-overrides.v1.json` with a 24h TTL.
- **Anti-Poisoning:** `detect_explicit_unsupported_parameter` strictly inspects upstream HTTP 400 responses for explicit parameter mismatch strings before recording capability downgrades (`supports_json`, `supports_tool_use`, `supports_reasoning`).
- **Wiring & Integration:** Integrated into `ModelRegistry` catalog seeding and runtime error interception in MCP `llm_bridge/infer.rs`.
- **Test Suite:** `377/377` unit tests passed in `vox-orchestrator` under `models::`.

### INTEL-03: GUI Observability & Live End-to-End Audit
- **GUI Diagnostics DTO:** `RoutingIntelligenceDiagnosticsDto` in `crates/vox-orchestrator-mcp/src/gui_ops/models.rs` surfacing `active_tombstones_count`, `tombstoned_models`, `active_capability_overrides_count`, `intelligence_bundle_status`, and `clutch_winners_preview`. Exposed via `GET /api/v2/models/intelligence-diagnostics` and additively on `/models/{routing-summary,snapshot,routing-health}`. Passed `19/19` tests.
- **Live Dogfood Review:** `vox chat --model anthropic/claude-sonnet-4.6` ran for `88.77s`, processing 2,086 prompt tokens and producing 3,922 completion tokens ($0.06509). Verified: mid-JSON >30s timeout truncation prevented (`LLM_UNARY_REQUEST = 120s`), `.vox/` directory path skipped by script heuristic (no compiler repair hijack), and facade-level OTLP `ModelCall` spooled.
- **Runtime 1-Hop 404 Failover:** `vox chat --model google-direct/gemini-2.5-flash` received HTTP 404, recorded tombstone, extracted replacement hint, and performed single reroute hop to `google-direct/gemini-3.5-flash-lite`, returning "OK" ($0.00028).
- **Helios Telemetry & Bundle Closure:** Uploaded 35 OTLP events to `https://vox-telemetry.178-156-212-19.sslip.io`. Verified signed `OperatorFleet` bundle `2026.12.09.1` (20 routing priors, 12 bench priors).
- **CI & Architectural Governance:** `secret-env-guard` (OK), `secrets-parity` (OK), `cross-repo-parity` (4/4 repos, 58 shared contracts OK), `vox-doc-pipeline --lint-only` (0 errors), and `vox audit arch` (0 violations, 0 fan-in deltas).

## Verdict
All Phase 639 requirements (`INTEL-01`, `INTEL-02`, `INTEL-03`) have been thoroughly documented, tested, and verified.
