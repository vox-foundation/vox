---
phase: 639
status: reviewed
reviewed: 2026-12-09T05:55:00Z
depth: deep
critical_count: 7
warning_count: 13
info_count: 5
files_reviewed: 35
files_reviewed_list:
  - crates/vox-config/src/timeouts.rs
  - crates/vox-config/src/inference.rs
  - crates/vox-config/src/resolve_egress.rs
  - crates/vox-llm-egress/src/thinking_budget.rs
  - crates/vox-llm-egress/src/lib.rs
  - crates/vox-llm-egress/src/wire.rs
  - crates/vox-actor-runtime/src/llm/chat.rs
  - crates/vox-actor-runtime/src/llm/stream.rs
  - crates/vox-db/src/store/ops_agents.rs
  - crates/vox-gamify/src/ai/constants.rs
  - crates/vox-gamify/src/ai/client/transport.rs
  - crates/vox-orchestrator/src/socrates_verdict.rs
  - crates/vox-orchestrator/src/registry_model_resolve.rs
  - crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs
  - crates/vox-orchestrator/src/orchestrator/core/telemetry.rs
  - crates/vox-orchestrator/src/models/tombstone.rs
  - crates/vox-orchestrator/src/models/capability_override.rs
  - crates/vox-orchestrator/src/models/intelligence_bundle.rs
  - crates/vox-orchestrator/src/models/mode_select.rs
  - crates/vox-orchestrator/src/models/prompt_profiles.rs
  - crates/vox-orchestrator/src/models/ranking.rs
  - crates/vox-orchestrator/src/models/select.rs
  - crates/vox-orchestrator/src/models/registry.rs
  - crates/vox-orchestrator/src/models/registry/catalog_seed.rs
  - crates/vox-orchestrator/src/models/registry/selection_queries.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/provider_endpoints.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/models.rs
  - crates/vox-cli/src/telemetry_sink.rs
  - crates/vox-cli-research/src/chat.rs
  - crates/vox-cli-research/src/model/bench/mod.rs
  - crates/vox-cli-research/src/model/explain.rs
findings:
  critical: 7
  warning: 13
  info: 5
  total: 25
---

# Phase 639: Code Review Report (Milestone v11.1 + v11.3 E2E Audit)

**Reviewed:** 2026-12-09T05:55:00Z
**Depth:** Deep (cross-file correctness, concurrency/locking, edge cases, error handling, telemetry loops/double-counting, maintainability)
**Files Reviewed:** 35
**Status:** Issues Found (`7 Critical`, `13 Warning`, `5 Info`)

## Summary

All 35 Milestone `v11.1` + `v11.3` files across `vox-config`, `vox-llm-egress`, `vox-actor-runtime`, `vox-db`, `vox-gamify`, `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-cli`, and `vox-cli-research` were audited end-to-end against call sites on disk.

**Verified Clean Boundaries:**
- **Clavis & Crypto SSOT:** Secret resolution across `resolve_egress.rs`, `infer.rs`, `probe.rs`, and `intelligence_bundle.rs` routes cleanly through `vox_secrets::resolve_secret(...)`; `EgressRequest` redacts `api_key` in `Debug`; `intelligence_bundle.rs` uses `vox_crypto` (`blake3`, `ed25519`) exclusively with no banned direct crypto imports.
- **Zero-defect modules:** `crates/vox-config/src/timeouts.rs`, `crates/vox-config/src/resolve_egress.rs`, `crates/vox-llm-egress/src/lib.rs`, `crates/vox-orchestrator/src/socrates_verdict.rs`, `crates/vox-orchestrator/src/models/mode_select.rs`, and `crates/vox-orchestrator-mcp/src/llm_bridge/provider_endpoints.rs`.

**High-Priority Cross-Cutting Themes:**
1. **Provider slug & wire bugs (`CR-01`, `WR-03`):** `GoogleDirect` MCP and Gamify sanitizers reject `"google-direct/*"` and `"models/*"` slugs (silently rewriting every routed Gemini call to retired `"gemini-2.0-flash"`), mislabel static catalog estimates as `"provider_reported"` cost telemetry, fail on multi-chunk Gemini stream responses, and bypass dialect thinking-budget boosts.
2. **Telemetry suppression, phantom emission & feedback loops (`CR-02`, `WR-04`, `WR-05`, `WR-06`, `WR-07`):** `infer_with_retry` suppresses all `TelemetryEvent::ModelCall` OTLP events while ignoring caller `telemetry_skip_interaction`; GUI read-only polling spools phantom `SelectionDecisionEvent`s; `vox model bench` writes synthetic `"bench"` rows into production `model_scoreboard`; repeated `apply_community_intelligence_bundle` calls ratchet past the `±15%` Empirical Bayes clamp.
3. **Routing & ledger invariants (`CR-03`, `CR-06`, `CR-07`, `WR-01`, `WR-02`, `WR-08`):** Tombstoned (`Outage`) models remain selectable via `rank_pass`, `best_for*`, `cheapest*`, and `resolve_model_with_registry_fallbacks`; `HashMap` iteration order makes direct-provider peer pricing enrichment non-deterministic (~50% skip rate) and leaves `is_free = true` on paid enriched models; `vox chat` ignores `--budget-usd > 0.0` and drops `ClutchProfile` on SOTA requests.
4. **Daemon wiring, locking & memory leaks (`CR-04`, `CR-05`, `WR-09`, `WR-12`):** `autonomic_worker.rs` is unwired in production and `AutonomicLeaseLock` has a dual-leader TOCTOU race; `mcp_infer_tool_completion` leaks multi-MB base64 image strings via `Box::leak` on every retry hop; `enqueue_telemetry_outbox` mutates under a read lock.

---

## Critical Issues

### CR-01: `GoogleDirect` MCP & Gamify dispatch silently rewrite `google-direct/*` and `models/*` slugs to retired `gemini-2.0-flash`, corrupt `"provider_reported"` cost telemetry, and fail on multi-chunk Gemini streams

**File:** `crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs:21,84-95,132-169,172-183`, `crates/vox-gamify/src/ai/client/transport.rs:348-374,744-755`, `crates/vox-gamify/src/ai/constants.rs:13`

**Issue:**
1. `GoogleDirectAdapter` (`provider_adapter.rs:99-101`) passes `&model.id` — which `ModelRegistry` registers as `"google-direct/<slug>"` — into `http_gemini_with_metadata`. Both `sanitize_gemini_model_id` (`gemini.rs:173`) and `sanitize_google_model_id` (`transport.rs:745`) only call `.strip_prefix("google/")`, omitting `"google-direct/"` and `"models/"`. Because `"google-direct/gemini-flash-latest"` retains `'/'`, the character allowlist (`is_ascii_alphanumeric() || '-' || '_' || '.'`) rejects it and silently falls back to hardcoded `"gemini-2.0-flash"`! Meanwhile `vox-gamify/src/ai/constants.rs:13` pins `GEMINI_DEFAULT_MODEL = "gemini-2.5-flash"` (deprecated 404).
2. `http_gemini_with_metadata` (`gemini.rs:156-168`) computes a local estimate from `spec.cost_per_1k_input` / `spec.cost_per_1k_output` (yielding `0.0` if only blended `spec.cost_per_1k` is populated) and returns `provider_reported_cost_usd: Some(estimated_usd)`. Downstream `infer.rs:608-611` records `cost_source = "provider_reported"`, feeding static catalog numbers back into the `PricingSource::Telemetry` calibration loop.
3. `http_gemini_with_metadata` (`gemini.rs:90-95, 132-143`) bypasses `vox_llm_egress::apply_dialect_thinking_budget` (starving `< 1024` `max_tokens` calls on Gemini 2.5/3.x/4.x thinking models) and concatenates all `GeminiPart.text` segments without filtering out `thought: Some(true)` reasoning parts.
4. `FreeAiClient::stream_gemini` (`transport.rs:337-374`) calls `:streamGenerateContent` without `?alt=sse`, omits `!resp.status().is_success()`, runs `serde_json::from_slice(&chunk)` per raw TCP chunk (failing with `AiError::Json` whenever a response spans multiple packets), and indexes `json["candidates"]` on a top-level JSON array `[...]` (which always evaluates to `Null`).

**Fix:**
- Strip `"google-direct/"`, `"google/"`, and `"models/"` (delegating to `vox_config::inference::native_model_id` at `inference.rs:249`) and change the fallback + `constants.rs:13` to `"gemini-flash-latest"`.
- Return `provider_reported_cost_usd: None` in `gemini.rs:165` so `infer.rs` classifies cost as `"estimated"` using `estimate_turn_cost_usd`.
- Apply the `+1024` (cap `4096`) `maxOutputTokens` floor on thinking-capable Gemini slugs when `max_tokens < 1024`, deserialize `#[serde(default)] thought: Option<bool>` on `GeminiPart`, and skip `part.thought == Some(true)` when assembling answer text.
- In `transport.rs:337-374`, append `&alt=sse` to `:streamGenerateContent`, check `!resp.status().is_success()`, and parse `data:` lines through `Utf8LineBuffer` (matching `stream_openrouter`).

---

### CR-02: `infer_with_retry` suppresses all `TelemetryEvent::ModelCall` OTLP events and clobbers caller `telemetry_skip_interaction`

**File:** `crates/vox-actor-runtime/src/llm/chat.rs:326-375,414-459,611-675`

**Issue:**
`infer_with_retry` sets `candidate.telemetry_skip_interaction = true` on every candidate (`line 615`) before invoking `llm_chat`. Inside `llm_chat`, `if !config.telemetry_skip_interaction` gates **both** `vox_telemetry::record_event!(TelemetryEvent::ModelCall(...))` (`lines 328, 417`) and `record_telemetry_outcome` (`llm_interactions` + `model_scoreboard`). When `infer_with_retry` finishes (`lines 623, 659`), it only calls `record_telemetry_outcome` and **never emits `TelemetryEvent::ModelCall`**. Consequently, every subsystem routed through `infer_with_retry` or `cascade.rs` (`research_dispatch`, `vox-scientia`, `vox-effort-audit`, `vox-effort-route`, `mermaid_repair`, `harness_issue_judge`, `gui_ops/harness`) produces zero OTLP `ModelCall` spool events. Conversely, overwriting `candidate.telemetry_skip_interaction = true` destroys the caller's original flag, so callers explicitly passing `telemetry_skip_interaction: true` still persist interactions to SQLite at lines 623 and 659.

**Fix:**
Capture `let caller_skip = candidate.telemetry_skip_interaction;` before mutating `candidate.telemetry_skip_interaction = true;`. On terminal success (`line 623`) and terminal failure (`line 659`), guard both `record_telemetry_outcome` and a terminal `vox_telemetry::record_event!(TelemetryEvent::ModelCall(...))` (using actual `attempt_number`, latency, token counts, estimated/reported cost, and normalized `error_class`) behind `if !caller_skip`.

---

### CR-03: Tombstoned (`Outage`) models remain selectable across `rank_pass`, `best_for*`, `explain_selection`, `best_free_for*`, `cheapest*`, and `resolve_model_with_registry_fallbacks`

**File:** `crates/vox-orchestrator/src/models/ranking.rs:180-201`, `crates/vox-orchestrator/src/models/registry/selection_queries.rs:225-269,310-400`, `crates/vox-orchestrator/src/registry_model_resolve.rs:67-104,129-156,211-263`

**Issue:**
`ModelRegistry::apply_tombstone_ledger` and `record_404_tombstone` (`registry.rs:308-350`) retain 404-tombstoned models in `self.models` while marking `self.operational_status` as `ModelOperationalStatus::Outage` (`!is_routable()`). While `decide_inner` (`select.rs:193`) and `mode_select.rs:70` check `is_routable()`, `rank_pass` (`ranking.rs:180-201`), `explain_selection` (`selection_queries.rs:225`), `best_free_for*` (`310-336`), `cheapest*` (`348-400`), and `resolve_model_with_registry_fallbacks` (`registry_model_resolve.rs:67-104, 261`) **never check `self.operational_status(&m.id).is_routable()`**. Every caller of `best_for*`, `rank_candidates*`, `cheapest*`, `vox model explain`, and `resolve_model_with_registry_fallbacks` continues dispatching to known-dead 404 models. Furthermore, the final fallback `models.cheapest()` at `registry_model_resolve.rs:261` bypasses `inference_predicate`, leaking cloud models even when `privacy_requires_local` is active.

**Fix:**
1. Add `if !self.operational_status(&m.id).is_routable() { return Some(Exclusion::Filtered); }` at the top of `rank_pass`'s exclusion match in `ranking.rs:181`.
2. Require `self.operational_status(&m.id).is_routable()` in `explain_selection`, `best_free_for_with_filter`, `free_models`, `cheapest`, and `cheapest_with_filter` in `selection_queries.rs`, and in `resolve_override_entry` (`registry_model_resolve.rs:67-104`, except explicit hard-pin override if intended).
3. Replace `models.cheapest().cloned()` at `registry_model_resolve.rs:261` with `models.cheapest_with_filter(&mut registry_pred).cloned()`.

---

### CR-04: Autonomic daemon worker (`DAEMON-01..03`) is unwired in production, `run_autonomic_maintenance_tick` never drains the telemetry spool or runs canaries, and `AutonomicLeaseLock` has a dual-leader TOCTOU race

**File:** `crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs:88-145,190-201,241-270,293-359`

**Issue:**
1. **Unwired production loop:** Workspace-wide call-graph verification confirms zero callers outside `autonomic_worker.rs`'s unit tests ever invoke `run_autonomic_maintenance_tick`, `should_drain_spool`, `plan_micro_shadow_canary`, or `AutonomicLeaseLock`.
2. **Incomplete maintenance tick:** Even inside `run_autonomic_maintenance_tick` (`lines 241-270`), only `should_sync_intelligence_bundle` is checked. `should_drain_spool` (`line 190`) and `plan_micro_shadow_canary` (`line 298`) are never called, leaving `state.last_spool_drain_unix` dead and background OTLP spool draining unimplemented.
3. **Dual-leader TOCTOU race in `AutonomicLeaseLock::try_acquire` (`lines 88-142`):** `OpenOptions::create_new(true)` creates an empty 0-byte file before `f.write_all(&bytes)` (`line 94`). A second process hitting `AlreadyExists` immediately opens the file (`line 103`), reads `""`, fails `serde_json::from_str` (`line 107`), falls through to `std::fs::remove_file(&lock_path)` (`line 121`), unlinks Process A's active lock file, and succeeds at `create_new(true)` (`line 126`) — granting two concurrent leaders! When Process A drops its guard, `Drop` (`line 149`) unlinks Process B's lock file. The same race occurs when two contenders simultaneously evict an expired lease at `line 121`.

**Fix:**
1. Write the JSON lease payload + `sync_all()` to a unique sibling temp file (`autonomic-worker.lock.tmp.<pid>.<nanos>`), then atomically claim `lock_path` via `std::fs::hard_link(&tmp_path, &lock_path)` (always unlinking `tmp_path`). Before unlinking a corrupt/empty lock file, require `metadata.modified()` age `>= 5s`, and in `Drop` verify the on-disk file still contains `self.payload` (pid + acquired_at) before calling `remove_file`.
2. Integrate `should_drain_spool` (invoking `vox_telemetry::telemetry_spool::drain` when upload is enabled and updating `state.last_spool_drain_unix`) and canary scheduling inside `run_autonomic_maintenance_tick`, and spawn the periodic maintenance loop in the orchestrator daemon / MCP server runtime.

---

### CR-05: Unbounded multi-megabyte heap memory leak (`Box::leak`) on every image attachment turn and retry hop in `mcp_infer_tool_completion`

**File:** `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs:516-539`

**Issue:**
Inside the per-attempt retry `loop` (`line 370`), every `image/*` attachment loaded from CAS is base64-encoded into `data:<mime>;base64,...` and leaked onto the process heap forever via `Box::leak(url.into_boxed_str())` (`line 527`) solely to satisfy `vox_openai::ImageUrl { url: &'a str }`'s borrow lifetime. In the long-running `vox-orchestrator-mcp` server — particularly under Vox Axis VUV/Playwright screenshot verification or multi-hop model retries — each turn permanently leaks multiple megabytes of RSS until OOM.

**Fix:**
Pre-encode CAS attachments once before `loop { ... }` into an owned `Vec<(String, String)>` (or keep `let encoded_urls: Vec<String>` in an outer local binding that outlives `user_parts` and `infer_via_provider_adapter(...).await`), and borrow `url.as_str()` into `vox_openai::ImageUrl { url: url.as_str() }` with zero `Box::leak`.

---

### CR-06: Non-deterministic `HashMap` peer selection and `is_free` corruption in `enrich_direct_specs_from_cached_peers`, plus `LiteLLM`-empty skip

**File:** `crates/vox-orchestrator/src/models/registry/catalog_seed.rs:189-209,484-510,560-602`

**Issue:**
1. `enrich_direct_specs_from_cached_peers` iterates `self.models.values()` (randomized `HashMap` order) and populates `peer_by_slug` with `.or_insert_with(...)` (`line 507`) without filtering or ranking by `pricing_source`. Because `self.models` holds both bootstrap unpriced specs (`PricingSource::Bootstrap` / `Unknown`) and live OpenRouter/LiteLLM specs that normalize to the same `(vendor, bare)` key (e.g. `("google", "gemini-2.5-pro")`), roughly 50% of process runs insert the bootstrap spec first; `peer_has_live_pricing` (`lines 568-572`) then sees `PricingSource::Bootstrap`, evaluates `false`, and silently skips enriching `google-direct/*` / `openai/*` / `anthropic/*` pricing!
2. When an unpriced direct model (`cost == 0.0`, `is_free == true` from `/v1/models` discovery) is enriched with non-zero paid pricing (`lines 575-600`), `spec.is_free` is never cleared to `false`. The paid direct model still has `spec.is_free == true`, allowing it to pass `is_strictly_zero_cost` / `!m.is_free` filters in `Free` clutch mode and incur real spend.
3. In `maybe_refresh_catalogs` (`line 189`), `tmp.enrich_direct_specs_from_cached_peers()` is nested inside `if !litellm_entries.is_empty()`, skipping peer enrichment in the persisted `model-catalog.v1.json` whenever LiteLLM is unreachable even though OpenRouter succeeded.

**Fix:**
1. Replace `.or_insert_with(...)` in `peer_by_slug` construction with deterministic best-peer selection ranked by pricing trust (`Telemetry > OpenRouter > LiteLLM > Bootstrap > Unknown`, tie-breaking by `spec.id`).
2. Whenever live peer pricing updates `spec.cost_per_1k*` (`lines 575-599`), recompute `spec.is_free = spec.cost_per_1k == 0.0 && spec.cost_per_1k_input == 0.0 && spec.cost_per_1k_output == 0.0;`.
3. Call `tmp.enrich_direct_specs_from_cached_peers()` unconditionally before serializing `model-catalog.v1.json` in `maybe_refresh_catalogs`.

---

### CR-07: `vox chat` discards positive `--budget-usd` caps and omits `ClutchProfile` on `build_sota_selection_request`, breaking `Free`, `Efficiency`, and `Balanced` clutch enforcement

**File:** `crates/vox-cli-research/src/chat.rs:237-252,380-425,486-557`, `crates/vox-orchestrator/src/models/select.rs:177-191`

**Issue:**
1. `args.budget_usd` (`chat.rs:237-252`) only checks `if cap <= 0.0` (forcing `"free"`). Any positive cap (e.g. `--budget-usd 0.02`) or `NaN` is silently ignored: `intent.max_cost_usd_per_call` is hardcoded to `None` in every branch of `build_sota_selection_request` (`lines 505, 518, 533, 550`), and the `.vox` compiler self-repair loop (`lines 381-424`) executes up to 2 extra paid turns without checking cumulative spend (also reporting only the last retry's tokens/cost in `TurnCostReceipt` at `lines 429-440`).
2. `build_sota_selection_request` (`chat.rs:486-557`) returns `ModelSelectionRequest::from_intent(intent)` with `clutch: None` and `force_free_pool: false` (and maps `SotaMode::Free` to `SelectionAxes::COST_FIRST` instead of `SelectionAxes::FREE`). Consequently, inside `decide_inner` (`select.rs:177-191`), `is_free_clutch`, `is_efficiency_clutch`, and `is_balanced_clutch` all evaluate to **`false`**. Under `vox chat --model free`, paid models with `PricingSource::Unknown` (`cost_per_1k == 0.0, is_free == false`) bypass `is_strictly_zero_cost`, and `Efficiency`/`Balanced` tier shaping is completely inactive.

**Fix:**
Validate `cap.is_finite() && cap >= 0.0` on `args.budget_usd`; thread `max_cost_usd_per_call: args.budget_usd.filter(|&c| c > 0.0)` into `TaskIntent`, accumulate tokens and USD cost across self-repair retries (aborting repair if remaining budget is exhausted), and attach `.with_clutch(Some(...))` + matching `SelectionAxes::{FREE, EFFICIENCY, BALANCED, QUALITY_FIRST}` in `build_sota_selection_request`.

---

## Warnings

### WR-01: Cross-provider collateral poisoning and non-atomic disk writes in `ModelTombstoneLedgerV1` and `ModelCapabilityOverrideLedgerV1`

**File:** `crates/vox-orchestrator/src/models/tombstone.rs:40-47,97-104,131-138`, `crates/vox-orchestrator/src/models/capability_override.rs:65-71,312-319,368-378,397-407`, `crates/vox-orchestrator/src/models/intelligence_bundle.rs:497-504`

**Issue:**
`canonical_tombstone_key` strips everything up to the last `'/'`, and `ledger_entry_key` keys overrides solely by `<bare_slug>:<capability>`, ignoring `provider`. An HTTP 404 or unsupported-parameter 400 on one provider (e.g. `google-direct/gemma-3-27b-it` rejecting `tools` on AI Studio, or Groq sunsetting a slug) tombstones or strips capabilities from the same model on OpenRouter, Ollama, and oMLX (and collides distinct vendors sharing a bare slug). Additionally, `save_to_cache_path` in both ledgers and `sync_community_intelligence_from_remote` use non-atomic `std::fs::write`, risking half-written JSON reads and lost updates across concurrent CLI/MCP processes.

**Fix:**
Key both ledgers by `(normalized_provider_key, canonical_vendor_slug)` (matching against `spec.provider_type` during `apply_to_spec` / `apply_tombstone_ledger`), and write cache files atomically via sibling temp file + `std::fs::rename`.

---

### WR-02: False-positive capability poisoning on non-capability HTTP 400 errors mentioning `"reasoning"`, `"thinking"`, or `"function"`

**File:** `crates/vox-orchestrator/src/models/capability_override.rs:131-147,240-289`

**Issue:**
`is_non_capability_sampling_param` defines 12 non-capability sampling knobs (`stop`, `max_tokens`, `max_completion_tokens`, `logit_bias`, `n`, `user`, etc.), yet the plain-text guard loop (`lines 241-257`) only checks 6 (`temperature`, `top_p`, `top_k`, `seed`, `presence_penalty`, `frequency_penalty`). An upstream HTTP 400 lacking structured `error.param` such as `"'stop' is not supported with reasoning models"` or `"'max_tokens' is not supported on o3 reasoning models"` bypasses the 6-knob guard and matches `contains_param_token(&lower, "reasoning")` (`line 285`), falsely downgrading `SupportsReasoning = false` for 24 hours! Similarly, `contains_param_token(&lower, "function")` (`line 274`) matches English prose (`"This endpoint does not support this function"`), falsely disabling `SupportsToolUse`.

**Fix:**
Include all 12 `is_non_capability_sampling_param` names in the plain-text exclusion guard, and restrict `"function"` matching to `"functions"`, `"function_call"`, `"function calling"`, or explicitly quoted `'function'` / `"function"`.

---

### WR-03: Dialect thinking-budget gaps for Anthropic OpenAI-compat, OpenRouter reasoning caps, custom proxy URLs, and Gemini 2.5/3.5 Flash slugs

**File:** `crates/vox-llm-egress/src/thinking_budget.rs:53-130`, `crates/vox-llm-egress/src/wire.rs:891-977`

**Issue:**
1. `OpenAiChatRequest` (`wire.rs:863-889`) never emits a `"thinking"` field (it emits `"reasoning"` only for `openrouter` and `"reasoning_effort"` via `T3WireOptions`), making the `api.anthropic.com` `body.get("thinking")` clamp in `thinking_budget.rs:86-104` unreachable from `build_request*`, while `openrouter.ai` payloads with `max_tokens <= reasoning.max_tokens` get no headroom boost (causing upstream HTTP 400).
2. `apply_dialect_thinking_budget` checks `url_lower.contains(...)` instead of host parsing + `req.throttle_key`, missing custom proxy URLs (`VOX_OPENAI_BASE_URL`, `VOX_ANTHROPIC_CHAT_COMPLETIONS_URL`) and OpenRouter-routed Gemini/o-series models with small `max_tokens`.
3. `THINKING_MARKERS` (`lines 53-63`) omits `"2.5-flash"` and `"3.5-flash"` (Gemini 2.5/3.5 Flash enable thinking by default).

**Fix:**
Pass `throttle_key` (or parsed host/provider) into `apply_dialect_thinking_budget`; ensure `max_tokens >= reasoning.max_tokens + 512` whenever `body["reasoning"]["max_tokens"]` is set (OpenRouter) and enforce minimum completion headroom when `reasoning_effort` is present on Anthropic/OpenRouter; add `"2.5-flash"` and `"3.5-flash"` to `THINKING_MARKERS`.

---

### WR-04: Scoreboard injection overwrites multi-category rows by last-row-wins, and `vox model bench` pollutes production `model_scoreboard`

**File:** `crates/vox-orchestrator/src/orchestrator/core/telemetry.rs:110-135`, `crates/vox-orchestrator/src/models/registry.rs:447-449,508-515,607-632`, `crates/vox-cli-research/src/model/bench/mod.rs:766-794`, `crates/vox-db/src/store/ops_agents.rs:436-459`

**Issue:**
1. `model_scoreboard` has composite primary key `(model_id, task_category, strength_tag, window_days)`, yet `telemetry.rs:113-120`, `registry.rs:510-514`, `gui_ops/models.rs:368-377`, and `explain.rs:468-471` insert rows into `HashMap<String, ModelScore>` keyed by `row.model_id` alone — a 1-call secondary-category row overwrites a 500-call primary row, and `inject_scoreboard` replaces the entire `HashMap` (wiping `response_quality_ema` and `benchmark_prior`). Furthermore, `Orchestrator::refresh_model_scoreboard` (`telemetry.rs:107-218`) never reloads `ModelTombstoneLedgerV1` or `ModelCapabilityOverrideLedgerV1`.
2. `bench/mod.rs:772-792` calls `db.upsert_model_scoreboard` directly with `task_category: "bench"`, bypassing `VoxDb::is_synthetic_benchmark_or_canary` (`ops_agents.rs:347, 427`), polluting production `model_scoreboard` and double-counting benchmark runs alongside `model_benchmark_results`.
3. In `ops_agents.rs:438, 445-446`, `COALESCE(?7, 1.0)` initializes `quality_score = 1.0` on ungraded (`NULL`) calls while incrementing `n_calls`, weighting the synthetic `1.0` default by `n_calls` once a real graded call arrives.

**Fix:**
Aggregate multiple `ModelScoreboardRow`s per `model_id` using `n_calls`-weighted averages (filtering out `VoxDb::is_synthetic_benchmark_or_canary(&row.task_category, "")` and preserving existing `response_quality_ema` / `benchmark_prior`); remove the direct `db.upsert_model_scoreboard` call in `bench/mod.rs:766-793`; reload tombstone and capability-override ledgers in `Orchestrator::refresh_model_scoreboard`.

---

### WR-05: Repeated `apply_community_intelligence_bundle` calls ratchet past the `±15%` Empirical Bayes clamp, fabricate `n_calls = 1` on cold models, and accept `NaN` rates

**File:** `crates/vox-orchestrator/src/models/registry/selection_queries.rs:502-590`, `crates/vox-orchestrator/src/models/intelligence_bundle.rs:252-292,328-333`, `crates/vox-cli-research/src/model/explain.rs:422-475`, `crates/vox-orchestrator/src/models/select.rs:691-697`

**Issue:**
On cold models (`entry.n_calls == 0`), `apply_community_intelligence_bundle` shifts `0.50 -> 0.65` (`+0.15` cap) and sets `entry.n_calls = 1` (`line 579`). When invoked a second time without a non-empty DB overwrite — which occurs on every cold-DB run of `vox model explain` (`explain.rs:437` via `from_cache()` and again at `explain.rs:474`) — `entry.n_calls > 0` causes it to blend from `0.65 -> 0.80` (`+0.30` shift, breaching the `±15%` safety clamp!). Setting `n_calls = 1` also tricks `select.rs:694` (`s.n_calls > 0`) into treating cold models as locally observed, dropping `Genius` `alias_weight` from `0.35` to `0.08`. Additionally, `verify_bundle_signature_with_allowlist` does not reject `NaN`/`Inf` float fields (`NaN.clamp` returns `NaN`).

**Fix:**
Add `community_prior_applied: bool` (or keep `n_calls = 0` for purely community-seeded entries so `n_calls` strictly counts local observations and re-application is idempotent), weight multi-category bundle priors by `total_events`, and validate `rate.is_finite() && (0.0..=1.0).contains(&rate)` inside `verify_bundle_signature_with_allowlist`.

---

### WR-06: GUI read-only endpoints `/models/routing-summary` and `/models/snapshot` emit phantom `SelectionDecision` telemetry on every poll, and `registry_with_scoreboard` drops bundle priors, bench evidence, and arm stats

**File:** `crates/vox-orchestrator-mcp/src/gui_ops/models.rs:361-384,481-518,646-663,701-724`

**Issue:**
`routing_summary` (`line 485`) calls `decide(&registry, &req)` (`emit_telemetry = true`) instead of `decide_with_telemetry(&registry, &req, false)`, spooling synthetic `SelectionDecisionEvent` files on every Vox Axis GUI poll of `/models/routing-summary` and `/models/snapshot`. Furthermore, `registry_with_scoreboard` (`lines 361-384`) calls `reg.inject_scoreboard(scores)` — wiping out `CommunityIntelligenceBundleV1` priors — and omits `bench_evidence` and `arm_stats` (unlike `reg.inject_evidence_from_db(db)`), causing GUI previews to diverge from real dispatch. `get_models_snapshot` also reconstructs `ModelRegistry::from_cache()` 3 times per HTTP request.

**Fix:**
Switch `routing_summary` (`line 485`) to `decide_with_telemetry(&registry, &req, false)`, delegate `registry_with_scoreboard` to `reg.inject_evidence_from_db(db).await`, and reuse one hydrated `ModelRegistry` within `get_models_snapshot` and `get_routing_summary_gui`.

---

### WR-07: `vox-actor-runtime` streaming functions (`llm_stream`, `llm_stream_events`, `llm_stream_measured`) have inconsistent error prefixes, connect-only telemetry, and retry double-emission

**File:** `crates/vox-actor-runtime/src/llm/stream.rs:14-19,64-152,190-266,286-341,345-396`

**Issue:**
1. `llm_stream` emits `ModelCallEvent` at HTTP header arrival (`lines 81-105`) with `prompt_tokens: 0, completion_tokens: 0`, connect-only `latency_ms`, and `cost_usd: 0.0` under `cost_source: "estimated"` (contradicting its module doc at `line 15`: `"no retry, no telemetry"`).
2. When wrapped by `llm_stream_activity` (`lines 286-341`), every failed retry attempt emits both `ModelCallEvent` inside `llm_stream` (`line 111`) and `ErrorEvent` (`line 318`) with `retry_attempt` hardcoded to `0`.
3. `llm_stream` (`lines 136-148`) discards `RATE_LIMITED_PREFIX` and `CONTEXT_EXCEEDED_PREFIX` despite calling `map_egress_error` at line 108, while `llm_stream_measured` (`line 265`) and `llm_stream_events` (`line 393`) emit **none** of `MODEL_NOT_FOUND_PREFIX`, `RATE_LIMITED_PREFIX`, or `CONTEXT_EXCEEDED_PREFIX` (breaking caller failover classification on single-pass tool streams) and `llm_stream_events` emits zero telemetry.

**Fix:**
Map errors uniformly via `super::chat::map_egress_error(&e).0` in `llm_stream`, `llm_stream_measured`, and `llm_stream_events`; suppress inner per-attempt `ModelCall` inside `llm_stream_activity` until terminal outcome (recording actual `attempt`).

---

### WR-08: `vox model bench` `supports_tools` ignores `spec.capabilities.supports_tool_use`, re-enabling tool payloads after `ModelCapabilityOverrideLedgerV1` strips `"tools"`

**File:** `crates/vox-cli-research/src/model/bench/mod.rs:332-335`, `crates/vox-orchestrator/src/models/capability_override.rs:417-425`

**Issue:**
`supports_tools` (`bench/mod.rs:332-334`) evaluates `spec.supported_parameters.is_empty() || spec.supported_parameters.iter().any(|p| p == "tools")` without checking `spec.capabilities.supports_tool_use`. When `ModelCapabilityOverrideLedgerV1::apply_to_spec` downgrades `SupportsToolUse`, it sets `spec.capabilities.supports_tool_use = false` and strips `"tools"` and `"tool_choice"` from `spec.supported_parameters`. Whenever those were the only two entries in `supported_parameters`, the vector becomes empty and `supports_tools` flips back to `true`! Additionally, `bench/mod.rs` and `chat.rs` never call `record_http_400_body` on HTTP 400 responses.

**Fix:**
Gate `supports_tools` on `spec.capabilities.supports_tool_use && (spec.supported_parameters.is_empty() || spec.supported_parameters.iter().any(|p| p == "tools"))`, and wire HTTP 400 capability-override recording into `vox-actor-runtime` / `bench` / `chat` alongside 404 tombstones.

---

### WR-09: `Orchestrator::enqueue_telemetry_outbox` has a concurrent read-modify-write lost-update race and unbounded queue growth

**File:** `crates/vox-orchestrator/src/orchestrator/core/telemetry.rs:59-103`

**Issue:**
`enqueue_telemetry_outbox` acquires only a shared read guard (`rw_read(&*self.context_store)` at `line 72`), deserializes the JSON array at `PERSISTENCE_OUTBOX_KEY`, pushes one entry, and writes it back with `store.set(...)`. Concurrent telemetry write failures read the same snapshot and clobber each other's outbox entries; `queue` also grows without bound during prolonged DB unavailability.

**Fix:**
Protect the outbox read-modify-write under an exclusive lock (`rw_write(&*self.context_store)` or a dedicated `Mutex<VecDeque<...>>`) and cap queue length (e.g. retain newest `1_000` entries).

---

### WR-10: `registry_model_resolve.rs` silently falls through on unknown `VoxRoutingHardPinModel`, mislabels `SelectionDecisionEvent`, and over-triggers `requires_web_search` on `"latest "`

**File:** `crates/vox-orchestrator/src/registry_model_resolve.rs:13-38,142-159,284-315`

**Issue:**
1. If `SecretId::VoxRoutingHardPinModel` is configured to a slug missing from `ModelRegistry` (`lines 142-156`), `resolve_model_with_registry_fallbacks` silently falls through to scored selection instead of failing fast (unlike strict hard-pin enforcement in `resolve.rs:276`), while `emit_legacy_decision_event` (`lines 290-296`) still logs `reason = "hard_pin_secret"` because it only tests `!p.trim().is_empty()`.
2. `emit_legacy_decision_event` (`line 300`) computes `axes` from `cfg.quality.to_cost_preference()`, ignoring `cost_preference_override` (`line 158`).
3. `infer_prompt_capability_hints` (`line 33`) sets `requires_web_search = true` on any prompt containing `"latest "` (e.g. `"fix latest commit"` or `"gemini-flash-latest config"`), excluding local/non-web models unnecessarily.

**Fix:**
Return `Err` when `VoxRoutingHardPinModel` is set to an unknown/unroutable model; pass the effective `CostPreference` and actual resolution reason into `emit_legacy_decision_event`; require stronger web-intent phrasing than bare `"latest "` before setting `requires_web_search = true`.

---

### WR-11: `ModelPromptRegistry` duplicates profiles on repeated `populate_from_db`, fails to persist `Confirmed -> Deprecated` demotions to SQLite, and accepts `NaN` in `record_outcome`

**File:** `crates/vox-orchestrator/src/models/prompt_profiles.rs:108-193`

**Issue:**
1. `populate_from_db` (`lines 108-116`) pushes rows onto `map.entry(...).or_default()` without clearing `map` first, duplicating profiles on repeated hydrations.
2. `publish` (`lines 146-153`) demotes prior `Confirmed` variants to `Deprecated` in memory only without persisting those demoted variants to `VoxDb`; after restart, multiple rows remain `Confirmed` in SQLite and `active_profile` (`line 123`) returns the stale first variant.
3. `record_outcome` (`line 168`) calls `quality_signal.clamp(-1.0, 1.0)` without `if !quality_signal.is_finite() { return None; }`, allowing `NaN` to poison `quality_delta`.

**Fix:**
Build a fresh `HashMap` and assign `*map = fresh` in `populate_from_db`; persist demoted `Deprecated` variants to `VoxDb` inside `publish`; reject `!quality_signal.is_finite()` in `record_outcome`.

---

### WR-12: `SpoolSink::record` performs synchronous `fs::write` + full-directory `prune` scans under `ModelRegistry` locks on Tokio worker threads, contradicting its docs and tests

**File:** `crates/vox-cli/src/telemetry_sink.rs:14-16,27-49,92-109`, `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs:392,567,677`

**Issue:**
`SpoolSink::record` invokes `telemetry_spool::enqueue` synchronously (`fs::create_dir_all` + `fs::write` + `prune` walking every pending `.json` file and calling `fs::metadata`) on every `record_event!`. Hot paths such as `resolve_mcp_chat_model_sync_inner` (`resolve.rs:392, 677`) call `decide()` while holding `rw_read(&*models_handle)` inside async Tokio handlers, blocking worker threads and extending lock hold times when hundreds of spool files accumulate. Meanwhile `telemetry_sink.rs:14` and test `record_spawns_inside_tokio_runtime` (`lines 92-109`) falsely document/claim async task spawning.

**Fix:**
Amortize `prune` in `telemetry_spool::enqueue` (e.g. run every 64th enqueue via `AtomicUsize`), emit `SelectionDecisionEvent` after dropping the `ModelRegistry` read guard where feasible, and align `telemetry_sink.rs` doc comments and test names with synchronous execution.

---

### WR-13: `vox chat` discards extracted 404 `replacement_hint`, disables `voxlocal` telemetry, misreports `:11434` vs `:11435`, and hardcodes a churning `:free` slug

**File:** `crates/vox-cli-research/src/chat.rs:275-276,319-323,339-363,612-620,730,752`

**Issue:**
1. On 404 (`lines 339-363`), `vox chat` extracts `hint` from `record_404_tombstone`, prints it, and discards it instead of trying `registry.get(&hint)` first in `find_404_failover_candidate`.
2. `resolve_chat_config_with_auto_pick` (`line 752`) hardcodes `telemetry_skip_interaction: true` for all `voxlocal` / `mens/*` turns, blinding local MENS telemetry, while `line 276` prints `"http://127.0.0.1:11434"` on failure even when `resolve_vox_local_base_url()` (`line 730`) targeted `:11435`.
3. `route_sota_mode` (`line 613`) hardcodes `"qwen/qwen3-coder:free"` instead of reading `vox_config::OPENROUTER_FREE_FALLBACK_MODELS`.

**Fix:**
Pass `hint.as_deref()` into `find_404_failover_candidate` as priority candidate #1 (when routable and budget-compatible); set `telemetry_skip_interaction: false` at `chat.rs:752`; format connection failures with `vox_config::inference::resolve_vox_local_base_url()`; source `:free` fallback slugs from `vox_config::OPENROUTER_FREE_FALLBACK_MODELS`.

---

## Info

### IN-01: Cold `VoxLocal` `/generate` fallback defaults to `:11434` instead of conflict-free `:11435`
**File:** `crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs:35-51`, `crates/vox-gamify/src/ai/client/transport.rs:79-96`
**Issue:** When the in-process probe cache is cold, `vox_local_generate_base_url()` falls back to `candidates.first()` (`http://127.0.0.1:11434`, Ollama's default port) rather than `vox_config::inference::resolve_vox_local_base_url()` (`:11435`), and `vox-gamify`'s `store_probe_winner` (`transport.rs:66-75`) does not call `vox_config::inference::record_vox_local_health_snapshot`.
**Fix:** Fall back to `vox_config::inference::resolve_vox_local_base_url()` on cold cache and update `record_vox_local_health_snapshot` from `vox-gamify` probes.

### IN-02: `sanitize_base_url` shares a single `std::sync::Once` across all config keys, and `"gemini"` lacks a direct URL env override
**File:** `crates/vox-config/src/inference.rs:93-107,239`
**Issue:** `static WARNED: Once` inside `sanitize_base_url` fires once per process globally rather than once per `key`, silencing warnings if a second env var is also malformed; `direct_chat_completions_url("gemini")` (`line 239`) also lacks a `VOX_GEMINI_CHAT_COMPLETIONS_URL` override unlike the other 6 direct providers.
**Fix:** Track warned keys in a `OnceLock<Mutex<HashSet<&'static str>>>` and support `VOX_GEMINI_CHAT_COMPLETIONS_URL` via `sanitize_base_url`.

### IN-03: `vox-gamify` `stream_ollama` and `call_ollama_static` omit HTTP status checks
**File:** `crates/vox-gamify/src/ai/client/transport.rs:202-211,608-624`
**Issue:** Non-429 HTTP errors (404/500) bypass `!resp.status().is_success()` and fall into JSON body parsing, surfacing misleading `AiError::EmptyResponse` or `AiError::Json` errors instead of `AiError::ProviderStatus`.
**Fix:** Check `if !resp.status().is_success()` immediately after the 429 check in both functions.

### IN-04: `infer.rs` prices `cache_creation_input_tokens` at discounted `cache_read_cost_per_1k` instead of `cache_creation_cost_per_1k`
**File:** `crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs:78-103,603-607`
**Issue:** `cached_for_cost` sums `cache_read_input_tokens + cache_creation_input_tokens` and bills both at `model.cache_read_cost_per_1k` (~0.1x input), under-estimating Anthropic prompt-cache write turns (~1.25x input) when `model.cache_creation_cost_per_1k > 0.0`.
**Fix:** Pass `cache_read_input_tokens` and `cache_creation_input_tokens` separately into `estimate_turn_cost_usd` and price writes with `model.cache_creation_cost_per_1k` (falling back to regular input rate when `0.0`).

### IN-05: Duplicate `db.get_model_scoreboard(7)` query in `vox model explain`
**File:** `crates/vox-cli-research/src/model/explain.rs:444-466`
**Issue:** `explain::run` queries `db.get_model_scoreboard(7)` at `line 445` for `db_scores_count` and immediately re-queries it inside `registry.inject_evidence_from_db(db)` at `line 465`.
**Fix:** Compute `db_scores_count` from `registry.scoreboard_len()` after `inject_evidence_from_db(db)` (or return telemetry counts from `inject_evidence_from_db`).

---

_Reviewed: 2026-12-09T05:55:00Z_
_Reviewer: Antigravity (gsd-code-reviewer)_
_Depth: Deep_
