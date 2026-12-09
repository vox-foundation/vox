---
phase: 639
status: fixed
review_source: "639-REVIEW.md + GSD Security Audit"
critical_fixed: 8
warning_fixed: 18
remaining_open: 0
---

# Phase 639 Code Review & Security Audit Remediation (`639-REVIEW-FIX.md`)

All **7 Critical** + **13 Warning** findings from `639-REVIEW.md` and all **6 Security Audit** findings (`1 Critical`, `3 High`, `1 Medium`, `1 Low`) have been remediated across 4 zero-overlap lanes.

## Critical Findings Remediated
- **`SEC-CR-01` (`crates/vox-gamify/src/ai/client/ctor.rs`):** `FreeAiClient::auto_discover()` now enforces `VOX_INFERENCE_PRIVACY=local_only`, restricting discovery strictly to local `Ollama` + `Deterministic` and excluding all remote cloud providers (`Pollinations`, `Gemini`, `OpenRouter`).
- **`CR-01` (`crates/vox-orchestrator-mcp/src/llm_bridge/providers/gemini.rs`, `crates/vox-gamify/src/ai/{constants.rs,client/transport.rs}`):** `sanitize_gemini_model_id` / `sanitize_google_model_id` now strip `"google-direct/"`, `"google/"`, and `"models/"` and fall back to `"gemini-flash-latest"`; `http_gemini_with_metadata` sets `provider_reported_cost_usd: None`, applies `+1024` thinking headroom (`<= 4096`), and skips `thought == true` parts; `stream_gemini` uses `?alt=sse` + `x-goog-api-key` header auth + status checks + `Utf8LineBuffer`.
- **`CR-02` (`crates/vox-actor-runtime/src/llm/chat.rs`):** `infer_with_retry` preserves `caller_skip = candidate.telemetry_skip_interaction` and emits one terminal `TelemetryEvent::ModelCall` + `record_telemetry_outcome` when `!caller_skip` with accurate `retry_attempt`.
- **`CR-03` (`crates/vox-orchestrator/src/models/{ranking.rs,registry/selection_queries.rs}`, `crates/vox-orchestrator/src/registry_model_resolve.rs`):** Filtered `!self.operational_status(&m.id).is_routable()` across `rank_pass`, `explain_selection`, `free_models`, `best_free_for*`, `cheapest*`, and `resolve_override_entry`, and replaced unguarded `models.cheapest()` fallback with predicate-filtered `models.cheapest_with_filter(&mut registry_pred)`.
- **`CR-04` + `SEC-04` (`crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs`, `crates/vox-orchestrator/src/orchestrator/core/telemetry.rs`):** Hardened `AutonomicLeaseLock` via `create_new` sibling temp file + `sync_all` + `std::fs::hard_link` (eliminating the 0-byte TOCTOU race), 5s grace window, and `pid`+`lease_nonce`-verified `Drop`; wired spool drain + canary planning into `run_autonomic_maintenance_tick` and hooked periodic ticks into `refresh_model_scoreboard`.
- **`CR-05` (`crates/vox-orchestrator-mcp/src/llm_bridge/infer.rs`):** Replaced `Box::leak(url.into_boxed_str())` on image attachments with stack-scoped `owned_image_urls: Vec<String>` outliving `infer_via_provider_adapter(...).await`.
- **`CR-06` (`crates/vox-orchestrator/src/models/registry/catalog_seed.rs`):** Made `enrich_direct_specs_from_cached_peers` deterministic (`Telemetry > UserConfig > OpenRouter > LiteLLM > Direct > Bootstrap > Unknown`, tie-broken by non-zero rate then `id`), recomputed `spec.is_free` on paid enrichment, and invoked enrichment unconditionally in `maybe_refresh_catalogs`.
- **`CR-07` (`crates/vox-cli-research/src/chat.rs`):** Validated finite `--budget-usd`, wired `intent.max_cost_usd_per_call` and cumulative self-repair spend capping, and attached explicit `ClutchProfile` + `SelectionAxes::{FREE, EFFICIENCY, BALANCED, QUALITY_FIRST}` in `build_sota_selection_request`.

## Warning & Security Findings Remediated
- **`SEC-02` (`crates/vox-gamify/src/ai/client/transport.rs`):** Replaced plaintext URL-path `GET` in `call_pollinations_static` with private JSON `POST`.
- **`SEC-03` + `SEC-06` + `WR-05` (`intelligence_bundle.rs`, `selection_queries.rs`):** Added finite `[0.0, 1.0]` rate validation, `inference_privacy_local_only_from_env()` air-gap guard in `sync_community_intelligence_from_remote`, wall-clock `!bundle.is_expired(now_ms)` enforcement, `total_events` weighting, and idempotent `n_calls == 0` cold-model hydration.
- **`SEC-05` + `WR-01` + `WR-02` (`tombstone.rs`, `capability_override.rs`, `intelligence_bundle.rs`):** Switched all cache writers to atomic sibling `create_new` temp-file + `std::fs::rename`, added provider-scoped ledger matching to prevent cross-provider poisoning, guarded all 14 non-capability sampling knobs in HTTP 400 plain-text detection, and dropped unquoted bare `function` token matching.
- **`WR-03` (`thinking_budget.rs`, `wire.rs`):** Added `throttle_key` + vendor-prefix dialect detection, `max_tokens >= reasoning.max_tokens + 512`, `reasoning_effort` headroom boost, `"2.5-flash"` / `"3.5-flash"` markers, and `serialize_chat_request_value` round-tripping through `serde_json::to_vec` so `f32` sampling params (`temperature`, `top_p`) retain exact shortest-decimal JSON representations (`0.8`, `0.9`).
- **`WR-04` (`registry.rs`, `orchestrator/core/telemetry.rs`, `bench/mod.rs`, `ops_agents.rs`):** Added `n_calls`-weighted multi-row scoreboard aggregation preserving `response_quality_ema` / `benchmark_prior`, live ledger reload in `refresh_model_scoreboard`, removed direct `upsert_model_scoreboard` from `bench/mod.rs`, and preserved neutral/prior quality on ungraded `NULL` turns in `ops_agents.rs`.
- **`WR-06` (`gui_ops/models.rs`):** Switched `routing_summary` to `decide_with_telemetry(..., false)`, hydrated full DB evidence + cached Helios bundle priors in `registry_with_scoreboard`, and shared one registry per GUI snapshot/summary request.
- **`WR-07` (`vox-actor-runtime/src/llm/stream.rs`):** Routed all 3 stream entrypoints through `map_egress_error` and emitted one terminal `ModelCall` on `llm_stream_activity`.
- **`WR-08` (`model/bench/mod.rs`):** Required `spec.capabilities.supports_tool_use` in `supports_tools`.
- **`WR-09` (`orchestrator/core/telemetry.rs`):** Serialized `enqueue_telemetry_outbox` under write lock with `MAX_TELEMETRY_OUTBOX_LEN = 1024`.
- **`WR-10` (`registry_model_resolve.rs`):** Made unknown `VoxRoutingHardPinModel` fail closed (`Err`), logged effective `CostPreference`, and narrowed `"latest "` web-search cue matching.
- **`WR-11` (`prompt_profiles.rs`):** Replaced map atomically in `populate_from_db`, persisted `Confirmed -> Deprecated` demotions in `publish`, and guarded `is_finite()` in `record_outcome`.
- **`WR-12` (`vox-cli/src/telemetry_sink.rs`):** Amortized `telemetry_spool::prune` to once every 64 enqueues via `AtomicU64`.
- **`WR-13` (`vox-cli-research/src/chat.rs`):** Honored 404 `replacement_hint` first in `find_404_failover_candidate_with_hint`, enabled `voxlocal` telemetry, used `resolve_vox_local_base_url()`, and read `OPENROUTER_FREE_FALLBACK_MODELS`.
