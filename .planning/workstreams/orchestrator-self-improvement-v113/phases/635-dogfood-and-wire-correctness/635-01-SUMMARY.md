# Phase 635 Plan 01 Summary: Dogfood & Wire Correctness

**Status:** Complete
**Completed:** 2026-12-09

## What Was Built

### Task 1: `FIX-01` & `FIX-03`
- **`FIX-01` ([`crates/vox-cli-research/src/chat.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-cli-research/src/chat.rs))**:
  - Implemented `has_vox_file_extension` ensuring prompt paths ending in `.vox/` or `.vox\` directory separators (e.g., `.vox/store.sqlite`, `~/.vox/clavis_vault.db`) are not treated as `.vox` script targets.
  - Added unfenced Markdown prose check in `vox-script-verify` to skip compiler-repair loops when no executable script file was requested.
  - Verified with `9/9` `vox-cli-research` `chat::` unit tests passing.
- **`FIX-03` ([`crates/vox-cli-research/src/model/explain.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-cli-research/src/model/explain.rs))**:
  - Updated `hydrate_scoreboard_preserving_bundle_priors` to inject local `VoxDb` scoreboard rows *before* applying cached `CommunityIntelligenceBundleV1` priors.
  - Guarantees synced Helios community priors are retained for locally unobserved models without local rows clobbering synced distributions.
  - Verified with `20/20` `model::explain::` tests passing.

### Task 2: `FIX-02`, `FIX-04`, `FIX-05`
- **`FIX-02` ([`crates/vox-config/src/timeouts.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-config/src/timeouts.rs), [`crates/vox-config/src/resolve_egress.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-config/src/resolve_egress.rs))**:
  - Defined `LLM_UNARY_REQUEST = D_120S` (`120s`) in `timeouts.rs`.
  - Wired `LLM_UNARY_REQUEST` as the default unary LLM completion timeout in `resolve_egress.rs`, ensuring long-form frontier model completions (>30s) are not truncated mid-JSON.
  - Verified with `148/148` `vox-config` unit tests and `5/5` `config_cross_module` tests passing.
- **`FIX-04` ([`crates/vox-config/src/inference.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-config/src/inference.rs), [`crates/vox-orchestrator/src/models/select.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/models/select.rs), [`crates/vox-orchestrator-mcp/src/llm_bridge/provider_endpoints.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-mcp/src/llm_bridge/provider_endpoints.rs), [`crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs))**:
  - Unified `VoxLocal` default base URL to `http://127.0.0.1:11435/v1/chat/completions` (conflict-free with Ollama on `:11434`) via `resolve_vox_local_base_url`.
  - Introduced `record_vox_local_health_snapshot` and `cached_vox_local_health_snapshot` in `vox-config::inference` for lock-free atomic health checks.
  - Ensured zero socket I/O inside `decide()` in `select.rs` and `telemetry.rs`.
  - Added endpoint and probe parity in MCP `llm_bridge::provider_endpoints` and `probe.rs`.
  - Verified with `111/111` MCP `llm_bridge::` tests passing.
- **`FIX-05` ([`crates/vox-gamify/src/ai/constants.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-gamify/src/ai/constants.rs), [`crates/vox-gamify/src/ai/client/transport.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-gamify/src/ai/client/transport.rs), [`crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs`](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs))**:
  - Replaced `?key=` URL query string credential leakage with `x-goog-api-key` HTTP header authentication across Gemini transports.
  - Verified with `24/24` `vox-gamify` `ai::` unit tests passing.
