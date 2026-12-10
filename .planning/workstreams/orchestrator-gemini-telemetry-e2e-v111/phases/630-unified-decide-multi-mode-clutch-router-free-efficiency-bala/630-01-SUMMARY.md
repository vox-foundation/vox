---
phase: 630-unified-decide-multi-mode-clutch-router-free-efficiency-bala
plan: "01"
subsystem: orchestrator-routing
tags: [clutch-router, multi-mode, cost-preference, risk-decoupling, vox-orchestrator, decide-ssot]
requires: [628-outbound-tls-proxy-root-trust-2s-non-blocking-explain-canoni, 629-googledirectcatalog-live-auto-discovery-gemini-3-5-3-8-4-x-h]
provides:
  - "Unified 4-clutch `decide()` SSOT (`free`, `efficiency`, `balanced`, `genius`)"
  - "`CostPreference::Balanced` ([33, 33, 34]) eliminating low-complexity economy bias"
  - "`RiskPosture` cost decoupling: `RiskPosture::Low` enforces Socrates/grounding without overriding cost clutches to `Performance`/`Genius`"
  - "`VoxLocal` loopback reachability guard (:11435) preventing unserved local directory preemption"
  - "Empirical routing shifts verified against live benchmark scores and feedback priors"
affects:
  - crates/vox-orchestrator-types/src/routing_values.rs
  - crates/vox-orchestrator-types/src/clutch.rs
  - crates/vox-orchestrator/src/mode.rs
  - crates/vox-orchestrator/src/runtime.rs
  - crates/vox-orchestrator/src/catalog.rs
  - crates/vox-orchestrator/src/models/scoring.rs
  - crates/vox-orchestrator/src/models/ranking.rs
  - crates/vox-orchestrator/src/models/select.rs
  - crates/vox-orchestrator/src/models/mode_select.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs
  - crates/vox-orchestrator/src/models/policy.rs
  - crates/vox-cli-research/src/model/explain.rs
requirements-completed: [MODE-01, MODE-02, MODE-03, MODE-04]
completed: 2026-12-09
---

# Phase 630 Summary: Unified `decide()` Multi-Mode Clutch Router & `RiskPosture` Decoupling

## What Was Built

1. **`CostPreference::Balanced` & Multi-Axis Weighting (`MODE-02`):**
   - Added `CostPreference::Balanced` with balanced scoring weights (`[33, 33, 34]` across cost, latency, and quality).
   - Removed `Economy`'s `+15` cost bias and `+0.10` zero-cost override on `complexity >= 4` tasks when running under `Balanced`, allowing Pareto-optimal mid-tier models (e.g., `gemini-flash-latest` / `gemini-3.8-flash`) to win routing.

2. **`RiskPosture` Decoupling from Cost Policy (`MODE-03`):**
   - Updated `effective_axes` in `crates/vox-orchestrator/src/mode.rs` and `crates/vox-orchestrator/src/runtime.rs`.
   - Ensured `RiskPosture::Low` enables safety, review, and Socrates reasoning gates while preserving the operator's chosen cost clutch (`Free`, `Efficiency`, or `Balanced`), strictly preventing automatic clobbering into `Genius` / `(15, 15, 70)` / `Performance`.

3. **Unified 4-Clutch `decide()` SSOT (`MODE-01`, `MODE-04`):**
   - Consolidated model selection logic across CLI, MCP bridge, and daemon orchestrator into `vox_orchestrator::models::select::decide()`.
   - Enforced strict tier separation per clutch:
     - **Free:** strictly constrained to `$0.00` endpoints (`is_free = true`), e.g., `nvidia/nemotron-3.5-super-vl:free`.
     - **Efficiency:** optimized for low latency and high quality per dollar (`Fast` tier, e.g., `gemini-3.5-flash-lite`), excluding `<2B` parameter models when complexity `>= 4`.
     - **Balanced:** routes to capable pro models (`Pro` tier, e.g., `gemini-flash-latest`) and qualified `>= 9B` local models.
     - **Genius:** selects elite frontier models (`Elite` tier, e.g., `gemini-3.1-pro-preview` / `gemini-4-carbon`) based on empirical benchmark pass rates, reasoning capability, and feedback priors.
   - Added loopback reachability probe (`127.0.0.1:11435`) for `VoxLocal`, preventing unserved local model artifacts from preempting active cloud routing when `prefer_local == false`.

4. **Empirical Learning Integration & Shift Verification (`MODE-04`):**
   - Routed selection through real benchmark metrics from `v111-orchestrator-telemetry-learning-proof.v1.json`:
     - Efficiency shifted from `gemma-4-26b-a4b-it` (40% pass at 4551ms) to `gemini-3.5-flash-lite` (83%-100% pass at 501-558ms).
     - Balanced shifted from error-prone preview endpoints to `gemini-flash-latest` (0% error, 0.67 codegen score).
     - Genius shifted from failing candidate `gemini-4-hydrogen` to `gemini-3.1-pro-preview` / `gemini-4-carbon` (0.80 codegen, 1.00 JSON pass rate, 152 tok/s).

## Key Verification Evidence

- `vox-orchestrator`: `1501/1501` tests passed, including `mode_select`, `policy`, `ranking`, and `scoring`.
- `vox-orchestrator-mcp`: `58/58` tests passed, verifying direct Google routing and MCP policy resolution.
- `vox-cli-research`: `180/180` tests passed across explain and benchmark routines.
- Flywheel ratchet test: `verify_full_flywheel_routing_and_spoke_ratchet` passed 100% green.
- Live benchmark validation: completed 151 benchmark rows within $0.0353 total spend (well below $0.20 ceiling).
