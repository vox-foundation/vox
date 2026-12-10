# Phase 460: Unified Multi-Factor Auto Model Scorer, Live Cloud Catalog/Credit Signals & Candidate Score Breakdowns - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Reconcile Milestone `v7.8`'s multi-factor auto-scoring requirements against `v11.3`'s shipped four-clutch `decide()` funnel (`orchestrator-self-improvement-v113`) without duplicating or breaking `v11.3`, while closing every remaining pre-scorer hijack (`VOX_LOCAL_PREFERRED_TASKS`), inference-vs-training VRAM sizing defect (`122.8 GB` QLoRA floor), per-task scoreboard flattening, cloud cache/HF Router/credit/rate-limit blind spot, and `/api/v2/models/routing-explain` split-brain. Covers `SCORE-01`, `SCORE-02`, `SCORE-03`, `SCORE-04`.

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Preserve 100% of `v11.3`'s already-shipped `decide()` invariants in `crates/vox-orchestrator/src/models/select.rs` and `registry.rs`: four-clutch profiles (`Free`, `Efficiency`, `Balanced`, `Genius`), `RiskPosture` cost independence (`mode::effective_axes`), `Genius` empirical scorer (`premium_alias` as tie-breaker only, not static hijack), `:11435` 30s `VoxLocal` reachability guard, `GoogleDirectCatalog`, `ModelTombstoneLedgerV1`, non-destructive `response_quality_ema`/`benchmark_prior` merge (`registry.rs:457-471`), `CommunityIntelligenceBundleV1` Empirical Bayes hydration, and `arm_stats` bandit bonus (`ranking.rs:242-249`).
- **D-02:** Eliminate the remaining pre-`decide()` bypass in `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs:198, 463-466, 627-649` (`VOX_LOCAL_PREFERRED_TASKS` fast-path), routing unpinned MCP/Chat turns exclusively through `decide()` so local models win on merit (zero cost, low latency, measured spoke quality, locality) rather than blind short-circuiting.
- **D-03:** Separate inference memory floors (`serve_floor_mb`) from `122,876 MB` QLoRA training floors in `crates/vox-orchestrator/src/models/auto_select.rs`, and upgrade `crates/vox-orchestrator/src/models/vram.rs` to account for quantization/dtype bytes-per-parameter (`Q4 ~0.55`, `Q8 ~1.05`, `BF16/FP16 ~2.0`) plus Apple Silicon Metal (`vox_populi::mens::tensor::size_select::read_free_memory`) fallback when no NVML plugin is registered.
- **D-04:** Retain per-`(model_id, TaskCategory)` scoreboard rows alongside the global `model_id` aggregate in `ModelRegistry` (`registry.rs`), fold tool-call refusal/repair rates into `scoreboard_feedback_boost` (`scoring.rs`), and hydrate `AutonomicScoringOverlay` in `ModelRegistry::from_cache()`.
- **D-05:** Parse native OpenRouter `input_cache_read` / `input_cache_write` pricing in `OpenRouterCatalog` (`catalog.rs:302-304`), replace the 3-model stub in `HuggingFaceCatalog` (`catalog.rs:840-870`) with live HF Router `/v1/models` discovery (falling back cleanly to the 3 curated defaults offline/keyless), poll OpenRouter `GET /api/v1/auth/key` into `ProviderCreditSnapshot` -> `RemainingBudget` hints passed into `ranking.rs:233`, and enforce `Retry-After` expiring `429` cooldowns (`credit_health.rs`) instead of 24h UTC lockouts.
- **D-06:** Attach compact top-N ranked candidates (`ScoreParts`) and grouped `Exclusion` summaries directly onto `ModelSelectionDecision` (`select.rs:40-49`), and rewire `crates/vox-orchestrator-mcp/src/gui_ops/dto/routing_explain.rs:208-258` from `best_for_task_under_gate` onto `models::select::decide_with_telemetry(..., false)` so `/api/v2/models/routing-explain` and live Chat share one 100% identical pipeline.

</decisions>
