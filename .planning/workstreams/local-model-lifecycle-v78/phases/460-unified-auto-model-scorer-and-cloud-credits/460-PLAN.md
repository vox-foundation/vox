---
phase: 460-unified-auto-model-scorer-and-cloud-credits
plan: 01
type: execute
wave: 1
depends_on: [459-01]
files_modified:
  - crates/vox-orchestrator/src/models/vram.rs
  - crates/vox-orchestrator/src/models/auto_select.rs
  - crates/vox-orchestrator/src/models/credit_health.rs
  - crates/vox-orchestrator/src/models/mod.rs
  - crates/vox-orchestrator/src/catalog.rs
  - crates/vox-orchestrator/src/models/registry.rs
  - crates/vox-orchestrator/src/models/registry/catalog_seed.rs
  - crates/vox-orchestrator/src/models/select.rs
  - crates/vox-orchestrator/src/models/ranking.rs
  - crates/vox-orchestrator/src/models/scoring.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/dto/routing_explain.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs
autonomous: true
requirements:
  - SCORE-01
  - SCORE-02
  - SCORE-03
  - SCORE-04
---

# Phase 460: Unified Multi-Factor Auto Model Scorer, Live Cloud Catalog/Credit Signals & Candidate Score Breakdowns

## Objective
Build on `v11.3`'s shipped four-clutch `decide()` funnel (D-01) by removing the remaining `VOX_LOCAL_PREFERRED_TASKS` bypass (D-02), replacing QLoRA training VRAM floors with dtype-aware inference `serve_floor_mb` + Metal/NVML probing (D-03), adding per-`(model_id, TaskCategory)` scoreboard + tool-refusal feedback + `AutonomicScoringOverlay` cache hydration (D-04), integrating OpenRouter cache pricing, live HF Router catalog discovery, `/api/v1/auth/key` credit snapshots, and `Retry-After` `429` cooldowns (D-05), and unifying `ModelSelectionDecision` + `/api/v2/models/routing-explain` with top-N `ScoreParts` and `ExclusionGroupDto` payloads (D-06).

## Global Constraints
- Do NOT regress any `crates/vox-orchestrator/src/models/select_tests.rs` test shipped by `v11.3` (`RiskPosture` decoupling, `Balanced` Pareto weights, `Genius` empirical tie-breaker, `:11435` reachability guard, `CommunityIntelligenceBundleV1`, `ModelTombstoneLedgerV1`).
- Block live paid egress in unit tests (use `wiremock` / mock servers or cached fixtures; resolve keys strictly through `vox_secrets::resolve_secret`).
- Keep `credit_health.rs` `< 350` non-blank LoC.
- Run `rustfmt --edition 2024 <file>` on every modified `.rs` file.

---

## Tasks

<task type="auto">
  <name>Task 1: Inference VRAM Floors (`serve_floor_mb`), Dtype Fit & Provider Credit / `429` Cooldown Tracker [PARALLEL-SAFE — Wave A3]</name>
  <files>
    crates/vox-orchestrator/src/models/vram.rs
    crates/vox-orchestrator/src/models/auto_select.rs
    crates/vox-orchestrator/src/models/credit_health.rs
    crates/vox-orchestrator/src/models/mod.rs
  </files>
  <action>
    Implement D-03 and the credit/cooldown engine of D-05 (`SCORE-01`, `SCORE-03`):
    1. In `crates/vox-orchestrator/src/models/vram.rs`:
       - Extend `estimate_vram_fit` to infer bytes-per-parameter from model id / supported_parameters / quantization hints (`q2/q3 -> 0.40`, `q4/awq/mlx-4bit -> 0.55`, `q5/q6 -> 0.75`, `q8/8bit -> 1.05`, `bf16/fp16/merged_bf16 -> 2.05`; default `0.55`) plus context-scaled KV overhead.
       - Add `refresh_free_vram_mb_hint_from_host()` that reads `device_free_mb_from_probe()` first and falls back to `vox_populi::mens::tensor::size_select::read_free_memory()` (when `runtime` feature is active) so Apple Silicon Metal hosts populate `free_vram_mb_hint` instead of degrading to `Unknown`.
    2. In `crates/vox-orchestrator/src/models/auto_select.rs`:
       - Separate inference sizing (`select_for_free_memory` / `select_optimal_local_model_for_host`) from `122,876 MB` QLoRA training floors by computing dedicated inference `serve_floor_mb` (or reading optional `serve_floor_mb` from ladder config with `params_b`-derived inference floor fallback: e.g. `0.6B/0.8B ~ 1,200 MB`, `2B ~ 2,400 MB`, `4B ~ 4,200 MB`, `8B/9B ~ 7,800 MB`, `14B ~ 12,500 MB`, `27B/32B ~ 22,000 MB`), keeping training floor checks untouched in `vox-populi` training preflight.
    3. Create `crates/vox-orchestrator/src/models/credit_health.rs` (`< 320` LoC) and export from `models/mod.rs`:
       - `ProviderCreditSnapshot` (`provider`, `limit_usd`, `usage_usd`, `remaining_usd`, `is_free_tier`, `fetched_at_unix`) with `fetch_openrouter_credit_snapshot(client)` calling `GET {OPENROUTER_BASE_URL}/v1/auth/key` via `vox_secrets::resolve_secret(SecretId::OpenRouterApiKey)` and projecting into `crate::usage::RemainingBudget`.
       - `RateLimitCooldownTracker` storing per-`model_id` / per-provider `cooldown_until: Instant` parsed from HTTP `Retry-After` seconds (or bounded exponential backoff `15s -> 60s -> 300s`, max `15m` — never a sticky 24h UTC lockout) with automatic expiry when `Instant::now() >= cooldown_until`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator vram
    timeout 600s cargo nextest run -p vox-orchestrator auto_select
    timeout 600s cargo nextest run -p vox-orchestrator credit_health
  </verify>
  <done>
    `8B`/`9B` inference sizing fits on 16–32 GiB hosts (`serve_floor_mb` << `122,876 MB`), `estimate_vram_fit` distinguishes Q4 vs Q8 vs BF16 and populates Metal free memory, OpenRouter `/api/v1/auth/key` responses parse into `RemainingBudget`, and `429` `Retry-After` cooldowns expire deterministically.
  </done>
</task>

<task type="auto">
  <name>Task 2: Task-Scoped `VoxDb` Scoreboard, Tool-Refusal Penalty, OpenRouter Cache Pricing & Live HF Router Catalog [PARALLEL-SAFE — Wave B1b]</name>
  <files>
    crates/vox-orchestrator/src/catalog.rs
    crates/vox-orchestrator/src/models/registry.rs
    crates/vox-orchestrator/src/models/registry/catalog_seed.rs
  </files>
  <action>
    Implement D-04 and the catalog portion of D-05 (`SCORE-02`, `SCORE-03`; co-scheduled in Wave B1 alongside Phase 459 Task 3 on `catalog.rs`):
    1. In `crates/vox-orchestrator/src/catalog.rs`:
       - In `OpenRouterCatalog` (`L288-307`), parse native `pricing.input_cache_read` and `pricing.input_cache_write` (converting per-token USD strings to per-1K USD floats) into `cache_read_cost_per_1k`, `cache_creation_cost_per_1k`, and `supports_prompt_caching = cache_read_cost_per_1k > 0.0 || cache_creation_cost_per_1k > 0.0`.
       - In `HuggingFaceCatalog::refresh` (`L840-870`), query `https://router.huggingface.co/v1/models` (or derived base from `VOX_HF_ROUTER_CHAT_COMPLETIONS_URL`) using optional `SecretId::HuggingFaceToken`, mapping returned models into `ProviderType::HuggingFaceRouter` specs and falling back gracefully to the 3 curated default specs when offline or non-2xx.
    2. In `crates/vox-orchestrator/src/models/registry.rs` and `crates/vox-orchestrator/src/models/registry/catalog_seed.rs`:
       - Store `task_scoreboard: HashMap<(String, String), ModelScore>` alongside `scoreboard: HashMap<String, ModelScore>` in `ModelRegistry` so `score_for_task(&self, model_id: &str, task: TaskCategory) -> Option<&ModelScore>` returns the task-specific `(model_id, task_category)` slice when `n_calls > 0` and falls back to the aggregated `model_id` score while continuing to preserve `response_quality_ema` and `benchmark_prior` (`v11.3`).
       - Wire `RateLimitCooldownTracker` and `Vec<RemainingBudget>` credit snapshots onto `ModelRegistry` (`record_rate_limit_429`, `is_in_rate_limit_cooldown`, `set_credit_budget_hints`, `credit_budget_hints`).
       - In `ModelRegistry::from_cache()` (`catalog_seed.rs:327-330`), load cached `AutonomicScoringOverlay` and cached `ExternalBenchmarkPrior` rows if present on disk alongside `CommunityIntelligenceBundleV1`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator catalog
    timeout 600s cargo nextest run -p vox-orchestrator scoreboard
  </verify>
  <done>
    `OpenRouterCatalog` populates non-zero cache read/write pricing from OpenRouter payloads, `HuggingFaceCatalog` parses `/v1/models` responses with offline fallback, `score_for_task` preserves task-specific performance without wiping `response_quality_ema`/`benchmark_prior`, and `429` cooldowns temporarily gate `operational_status` until `Retry-After` elapses.
  </done>
</task>

<task type="auto">
  <name>Task 3: `decide()` Candidate `ScoreParts` + `Exclusion` Retention & `/api/v2/models/routing-explain` Unification [PARALLEL-SAFE — Wave B3]</name>
  <files>
    crates/vox-orchestrator/src/models/select.rs
    crates/vox-orchestrator/src/models/ranking.rs
    crates/vox-orchestrator/src/models/scoring.rs
    crates/vox-orchestrator-mcp/src/gui_ops/dto/routing_explain.rs
  </files>
  <action>
    Implement D-01, D-04 (`scoring.rs` tool-refusal boost), D-05 (`ranking.rs` budget hints), and D-06 (`SCORE-02`, `SCORE-03`, `SCORE-04`):
    1. In `crates/vox-orchestrator/src/models/scoring.rs`:
       - Align `efficiency_score` / `ScoreBreakdown` with cached prompt-read cost when `context_fill_ratio` indicates warm multi-turn prefix reuse (`supports_prompt_caching && cache_read_cost_per_1k > 0.0`), and incorporate tool-call refusal/repair penalty into `scoreboard_feedback_boost`.
    2. In `crates/vox-orchestrator/src/models/ranking.rs`:
       - Pass `self.credit_budget_hints()` (instead of `None` at `L233`) and `self.score_for_task(&m.id, task_type)` (instead of `scoreboard.get(&m.id)` at `L234`) into `auto_score_parts`, and exclude models currently in `self.is_in_rate_limit_cooldown(&m.id)` with a clear `Exclusion` variant (or `Outage` / `Penalized`).
    3. In `crates/vox-orchestrator/src/models/select.rs`:
       - Verify all `v11.3` `decide()` tests pass untouched, and add `top_candidates: Vec<super::ranking::RankedModel>` (capped to top 10, putting `selected` at index 0 with its computed `ScoreParts`) plus `exclusions: Vec<(String, super::ranking::Exclusion)>` onto `ModelSelectionDecision` (`L40-49`) so downstream provenance and explainers never discard `scored`.
    4. In `crates/vox-orchestrator-mcp/src/gui_ops/dto/routing_explain.rs:208-258`:
       - Rewire `explain(registry, clutch, task_category, complexity)` to build a `ModelSelectionRequest` with `.with_clutch(Some(clutch))` and invoke `vox_orchestrator::models::select::decide_with_telemetry(&req, registry, false)`, building `RouteExplanationDto` (`CandidateDto` + `ExclusionGroupDto`) directly from `decision.top_candidates` and `decision.exclusions` (falling back to `rank_task_with_filter` only when `decide_with_telemetry` returns `None` so zero-key diagnostic exclusions still render).
    5. Note: Removal of `VOX_LOCAL_PREFERRED_TASKS` in `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs:198, 463-466, 627-649` executes in **Wave C1** (`461-PLAN` Task 3) so `resolve.rs` has a single exclusive owner across waves; verify `SCORE-01` end-to-end there as well.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator select
    timeout 600s cargo nextest run -p vox-orchestrator ranking
    timeout 600s cargo nextest run -p vox-orchestrator-mcp routing_explain
  </verify>
  <done>
    100% of `v11.3` `select_tests` remain green, `ModelSelectionDecision` carries top-10 `RankedModel` (`ScoreParts`) and `exclusions`, `rank_pass` consumes live `RemainingBudget` hints and task-scoped scoreboard rows, and `/api/v2/models/routing-explain` returns the exact same `chosen` model and candidate scores as `decide()`.
  </done>
</task>
