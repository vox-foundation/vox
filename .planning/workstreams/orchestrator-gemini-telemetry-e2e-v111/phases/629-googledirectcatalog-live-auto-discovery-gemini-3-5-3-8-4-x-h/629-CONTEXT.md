# Phase 629: `GoogleDirectCatalog` Live Auto-Discovery (`Gemini 3.5 / 3.8 / 4.x`), Header Auth, Tier Pricing & 404 Deprecation Tombstoning - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase via `/gsd-autonomous`)

<domain>
## Phase Boundary

Keep Vox automatically synchronized with Google AI Studio's live endpoints using Clavis `GEMINI_API_KEY` without URL key leaks, deserialization crashes, suffix collisions, or `Shadowed` confidence blackholes, while automatically retiring dead `404` endpoints like `gemini-2.5-flash` and `gemini-4-argon` (`DISC-01..04`).

</domain>

<decisions>
## Implementation Decisions

### Locked Milestone & Architectural Decisions
- Send `GEMINI_API_KEY` via `x-goog-api-key` header on `https://generativelanguage.googleapis.com/v1beta/models?pageSize=200` (keeping `?pageSize=200` so `LlmProviderCallDetector` stays green) and paginate `nextPageToken`; also remove `?key=` from `crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs` (`DISC-01`).
- Use `#[serde(default)]` on all optional `GoogleModelData` fields (`description`, `inputTokenLimit`, `outputTokenLimit`, `supportedGenerationMethods`, `thinking`, `displayName`) and separate `generateContent` chat models from `embedContent`-only embedding models (`DISC-01`).
- Obey `model_defaults_test.rs`: zero hardcoded versioned vendor model-ID string literals (`"gemini-[0-9]..."`) outside `#[cfg(test)]`; classify structurally (`"flash-lite"`, `"flash"`, `"pro"`, `"-4-"`, `"gemma"`).
- Register `GoogleDirect` specs under collision-free `google-direct/<bare_slug>` (with `canonical_slug = "google/<bare_slug>"` and `native_model_id("gemini", ...)` stripping `"google-direct/"`, `"google/"`, `"models/"`), fix `apply_litellm_pricing` multi-provider bare-slug matching, add `PricingSource::GoogleDirect` + `DiscoverySource::GoogleDirect`, fix `model_spec_to_llm_config` in `turn_events.rs` to route `ProviderType::GoogleDirect` natively when `GeminiApiKey` is present, and promote `GoogleDirect` / `AnthropicDirect` / `quality_prior > 0.0` models to `ModelConfidence::Confirmed` (`DISC-02`, `DISC-03`).
- Persist 404/deprecation tombstones (`~/.vox/cache/model-tombstones.v1.json` + `VoxDb` `user_preferences`) with `7d` TTL and `>= 15m` (`900s`) refresh cooldown, intercepting `404` / `"no longer available"` in `vox-actor-runtime` (`MODEL_NOT_FOUND_PREFIX`), `vox model bench`, and orchestrator failover (`DISC-04`).

### the agent's Discretion
Internal helper placement (`models/tombstone.rs`, exact fallback per-1k tier constants) within `layers.toml` and `model_defaults_test.rs` invariants.

</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-orchestrator/src/catalog.rs`: `GoogleDirectCatalog` (`L1422-1508`).
- `crates/vox-orchestrator/src/orchestrator/catalog_refresh.rs`: `refresh_once`, `run_unified_catalog_refresh`.
- `crates/vox-orchestrator/src/models/discovery_pipeline.rs`: `resolve_eligibility_from_evidence` (`L82-105`).
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/turn_events.rs`: `model_spec_to_llm_config` (`L34-47`).

</code_context>

<specifics>
## Specific Ideas

- Preserve all uncommitted `v11.0` `ProviderType::OmlxLocal` and `mens_spoke_routing.rs` edits.

</specifics>

<deferred>
## Deferred Ideas

None.

</deferred>
