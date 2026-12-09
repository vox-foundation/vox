# Phase 630: Unified `decide()` Multi-Mode Clutch Router (`free` / `efficiency` / `balanced` / `genius`) & `RiskPosture` Decoupling - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (autonomous smart-discuss via `/gsd-autonomous`)

<domain>
## Phase Boundary

Consolidate all model routing onto `decide()` so `free`, `efficiency`, `balanced`, and `genius` select the right tier across every task category and risk posture — eliminating the `mens/qwen3.5-0.8b` `Balanced` misroute, `RiskPosture::Low -> Genius` override bug, and `Genius` static-alias blindness (`MODE-01..04`).

</domain>

<decisions>
## Implementation Decisions

### Locked Milestone & Architectural Decisions
- Add `CostPreference::Balanced` (`QualityLevel::Balanced => CostPreference::Balanced`, `ClutchProfile::Balanced => CostPreference::Balanced`) so `Balanced` (`[33,33,34]`) no longer inherits `Economy`'s `+15` cost skew and `+0.10` zero-cost bonus on complex tasks (`MODE-03`).
- Decouple `RiskPosture` from `ClutchProfile` in `effective_axes(clutch, risk)` (`crates/vox-orchestrator/src/mode.rs`) and `runtime.rs`: `RiskPosture::Low` enforces strict grounding + Socrates verification without overriding `free`, `efficiency`, or `balanced` model cost/tier selection (`MODE-02`).
- Populate `param_count_b` and gate status in `MensCatalog::refresh()` (`adapter_card.json` / directory rung `0.8b..27b`), break ties by larger `param_count_b`, and gate unpinned `VoxLocal` cloud-competing routing on actual local endpoint reachability while preserving `verify_full_flywheel_routing_and_spoke_ratchet` (`prefer_local = true`) (`MODE-03`).
- Extend `ModelSelectionRequest` with `clutch`, `risk`, `force_free_pool`, and `dispatch_gate`; enforce `free` (`$0.00` `is_free` only), `efficiency` (exclude `Elite` & `<2B` on `complexity >= 4`, pick `Fast` / `flash-lite`), `balanced` (exclude `Elite`, prefer `Pro` / `flash` or gate-passed `>= 9B` local over `Fast` / `< 9B` when `complexity >= 4`), and `genius` (score `Elite` + reasoning + empirical `scoreboard_feedback_boost` + `CommunityIntelligenceBundleV1` instead of short-circuiting `select_via_premium_alias` pre-scorer), emitting `SelectionDecisionEvent` on every `decide()` exit path (`MODE-01`, `MODE-03`).
- Delegate `mode_select.rs`, MCP `resolve.rs`, and `vox model explain` (`--clutch` / `--risk`) through `decide()`, and verify all 4 clutches live under a bounded `--max-usd` cap (`MODE-01`, `MODE-04`).

### the agent's Discretion
Exact tie-break bonus (`<= 0.02`) for healthy `premium_*` aliases inside `select_via_scorer`.

</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-orchestrator/src/models/select.rs`: `ModelSelectionRequest`, `decide()`, `select_inner()`.
- `crates/vox-orchestrator/src/mode.rs`: `effective_axes`.
- `crates/vox-orchestrator-types/src/{routing_values.rs,clutch.rs}`: `CostPreference`, `ClutchProfile`.
- `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs`: MCP chat route policy.

</code_context>

<specifics>
## Specific Ideas

- Keep `verify_full_flywheel_routing_and_spoke_ratchet` (`60/60` cells when `prefer_local = true`) passing 100%.

</specifics>

<deferred>
## Deferred Ideas

None.

</deferred>
