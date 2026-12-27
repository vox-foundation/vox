---
title: "Orchestrator Triggers, Wire Endpoints & Self-Improvement Audit (2026)"
description: "Comprehensive technical map of Vox orchestrator routing triggers, numeric thresholds, 15 provider wire endpoints, LoC hotspots, and doubt-driven self-improvement architecture."
category: "Architecture SSOTs"
topic: "model-routing"
domain: "orchestration"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
status: "research"
code_anchors:
  - "crates/vox-orchestrator/src/models/select.rs"
  - "crates/vox-orchestrator/src/models/autonomic.rs"
  - "crates/vox-orchestrator/src/circuit_breaker.rs"
  - "crates/vox-config/src/resolve_egress.rs"
  - "crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs"
  - "crates/vox-db/src/telemetry_sink.rs"
---

# Orchestrator Triggers, Wire Endpoints & Self-Improvement Audit (2026)

<!-- kb:summary -->
This research audit maps how the Vox orchestrator currently executes model selection, catalog discovery, autonomic confidence promotion, circuit breaking, Socrates confidence gating, wire egress across 15 LLM providers, and telemetry-driven learning. It documents five active split-brain routing funnels, exact numeric triggers and timers, 239k LoC maintainability concentrations across `vox-orchestrator` and `vox-orchestrator-mcp`, and a three-pillar improvement architecture stress-tested via fresh-context adversarial review.
<!-- /kb:summary -->

## 1. End-to-End Orchestrator Architecture & Selection Funnels

Today, model routing spans **five distinct selection entry points** across `vox-orchestrator`, `vox-orchestrator-mcp`, and `vox-research-shim`:

| Funnel | Source Anchor | Primary Callers | Behavior & Divergence |
| --- | --- | --- | --- |
| **`models::select::decide()`** *(Canonical)* | `crates/vox-orchestrator/src/models/select.rs` | `vox model explain`, `mode_select`, MCP `resolve.rs`, `cv_flywheel`, `mens_spoke_routing`, GUI `models.rs` | Full 4-clutch (`Free`, `Efficiency`, `Balanced`, `Genius`) × decoupled `RiskPosture` (`High`, `Moderate`, `Low`) pipeline: health/outage gate, specialty-media exclusion, scope/privacy/key gates, autonomic confidence filter, `:11435` `VoxLocal` reachability demotion, `rank_with_filter` + empirical `Genius` tie-breaker. |
| **`models::select::select()`** *(Legacy)* | `crates/vox-orchestrator/src/models/select.rs` | `compaction_condense.rs`, `models/policy.rs` | Skips `ClutchProfile`, `candidate_scope`, and confidence gating; honors `VOX_MODEL_FORCE` unconditionally and short-circuits blindly to `select_via_premium_alias` when `intelligence >= 50`. |
| **`best_for_task_with_filter()` / `rank_with_filter()`** | `crates/vox-orchestrator/src/models/ranking.rs` | `leaderboard::table`, internal registry queries | Two-pass penalty-aware scorer (`STRENGTH_OVERRIDE_MARGIN = 0.15`), complexity bump (`>= 2` tool hints → complexity `7`), structural family supersession (`family::is_superseded`). Does not apply key/privacy/confidence gates unless supplied by caller predicate. |
| **`FreeTierRouter`** | `crates/vox-research-shim/src/selection/free_tier.rs` | MCP `resolve.rs` (`free_tier_latency_critical`), `explain.rs --free-tier` | Separate `ModelScorer`; hardcodes FIM capability to `Mistral \| DeepSeek` and adds `+5.0` latency bonus to `ModelTier::Fast`. |
| **`ModelSelectionEngine`** *(Dormant)* | `crates/vox-orchestrator/src/routing/engine.rs` | Legacy `registry_model_resolve.rs` & unit tests only | Only path reading `arm_stats` Beta `(successes, failures)` via Thompson sampling (`sample_beta_thompson`); unwired from `decide()` and MCP. |

---

## 2. Exact Triggers, Numeric Thresholds & Timers

### 2.1 Catalog Discovery & HTTP 404 Tombstoning
- **Background refresh check (`maybe_refresh_catalogs`):** `crates/vox-orchestrator/src/models/registry/catalog_seed.rs` checks `~/.vox/cache/model-catalog.v1.json` mtime and `VoxDb` key `model_catalog_last_refresh`.
  - **TTL (`min_refresh_interval`):** `3,600s` (1 hour default, floor `30s`, `SecretId::VoxOpenRouterCatalogMinRefreshIntervalSecs`), optional jitter `0..=60,000ms` (`SecretId::VoxOpenRouterCatalogRefreshJitterMs`).
  - **Sources polled (`run_unified_catalog_refresh`):** `OpenRouterCatalog`, `GoogleDirectCatalog`, `AnthropicDirectCatalog`, `LiteLLMCatalog`, `HuggingFaceCatalog`, `Ollama` `/api/tags`, `PopuliMesh` trusted peers, and `MensCatalog` local adapter checkpoints.
- **404 Deprecation Tombstone Ledger (`ModelTombstoneLedgerV1`):** `~/.vox/cache/model-tombstones.v1.json` (`crates/vox-orchestrator/src/models/tombstone.rs`).
  - **Trigger:** `MODEL_NOT_FOUND:` / HTTP `404` / `"no longer available"` during `vox model bench`.
  - **TTL:** `604,800s` (7 days); **Refresh Cooldown:** `900s` (15 minutes). Marks matching slugs `ModelOperationalStatus::Outage` and `ModelConfidence::Deprecated`, recording extracted `replacement_hint`.

### 2.2 Autonomic Confidence Lifecycle (`Provisional → Shadowed → Confirmed → Deprecated`)
- **Initial seeding (`discovery_pipeline.rs`):**
  - `Confirmed`: `GoogleDirect`, `AnthropicDirect`, `Telemetry`, `UserConfig`, local HTTP providers, or entries with external `intelligence_index > 0.0`.
  - `Shadowed`: `OpenRouter`, `LiteLLM`, `Bootstrap` entries without external index.
  - `Provisional`: `PricingSource::Unknown`.
- **Query-time promotion triggers (`autonomic.rs`, `bench_evidence.rs`):**
  - `Provisional → Shadowed`: `classifier_confidence >= 0.70`.
  - `Shadowed → Confirmed` (traffic path): `successful_calls >= 30` AND `p50_latency_ms <= 2.0 * catalog_median_p50_ms`.
  - `Shadowed → Confirmed` (graded benchmark path): within `30`-day window and `cases >= 8` (`MIN_VERDICT_CASES`), 95% Wilson lower bound `lo >= 0.30` promotes to `Confirmed`; upper bound `hi < 0.30` holds in `Shadowed`.

### 2.3 Runtime Circuit Breakers, Socrates Gate & Tier Cascade
- **Agent Loop Circuit Breaker (`circuit_breaker.rs`, `entropy_scorer.rs`):**
  - `no-progress`: caution `1`, warning `2`, **trip `3` loops**
  - `same-error`: caution `2`, warning `3`, **trip `5` loops**
  - `tool-thrash`: caution `8`, warning `12`, **trip `15` calls**
  - `ngram-overlap`: **trip `0.85`** (85% token overlap)
  - `semantic-drift`: **trip `2.0` sigma**
- **Socrates Confidence Gate (`socrates_policy/confidence_policy.rs`, `socrates.rs`, `confidence_fusion.rs`):**
  - `score < 0.35` or `contradiction_ratio > 0.40` or fabricated tool claim → **`Abstain`**
  - `0.35 <= score < 0.55` → **`Ask`** (or `SpawnSocrates` at `>= 0.30`, `Retrieve` at `>= 0.50`, `Resample` at `>= 0.70`, `Ship` at `>= 0.85` in `ConfidenceFuser`)
  - Persistence floors: memory persist `>= 0.60`, MENS training pair `>= 0.75`, code review / prompt report `>= 80`.
- **Tier Cascade Escalation (`tier_cascade.rs`) & Session Spend Guard (`resolve.rs`):**
  - Complexity `<= 3` → `Economy`; `4..=7` → `Standard`; `> 7` → `Strong`.
  - `confidence < 0.55` → `+1` tier upgrade; circuit-breaker `alarm_level >= Warning` → `+1` tier upgrade.
  - `session_spend_usd >= max_spend_usd_per_session` or `budget_exhausted` → hard-clamps to `Free` / `Economy`.

---

## 3. Exact Model HTTP Endpoints & Wire Discrepancies

`crates/vox-config/src/resolve_egress.rs` resolves `EgressRequest` payloads for `vox-llm-egress`:

| Provider Key | Default Endpoint URL | Auth Header | Clavis `SecretId` |
| --- | --- | --- | --- |
| `openrouter` | `https://openrouter.ai/api/v1/chat/completions` (`/v1/models`, `/v1/embeddings`) | `Authorization: Bearer` + `HTTP-Referer`, `X-Title`, `X-OpenRouter-Provider-Preferences` | `OpenRouterApiKey` |
| `gemini` *(egress)* | `https://generativelanguage.googleapis.com/v1beta/openai/chat/completions` | `Authorization: Bearer` | `GeminiApiKey` |
| `gemini` *(MCP native & catalog)* | `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent` (`/v1beta/models`) | `x-goog-api-key` | `GeminiApiKey` |
| `anthropic` *(egress)* | `https://api.anthropic.com/v1/chat/completions` | `Authorization: Bearer` | `AnthropicApiKey` |
| `anthropic` *(MCP native)* | `https://api.anthropic.com/v1/messages` | `x-api-key` + `anthropic-version: 2023-06-01` | `AnthropicApiKey` |
| `openai` | `https://api.openai.com/v1/chat/completions` (`/v1/embeddings`) | `Authorization: Bearer` | `OpenaiApiKey` |
| `groq` | `https://api.groq.com/openai/v1/chat/completions` | `Authorization: Bearer` | `GroqApiKey` |
| `cerebras` | `https://api.cerebras.ai/v1/chat/completions` | `Authorization: Bearer` | `CerebrasApiKey` |
| `mistral` | `https://api.mistral.ai/v1/chat/completions` | `Authorization: Bearer` | `MistralApiKey` |
| `deepseek` | `https://api.deepseek.com/chat/completions` | `Authorization: Bearer` | `DeepSeekApiKey` |
| `sambanova` | `https://api.sambanova.ai/v1/chat/completions` | `Authorization: Bearer` | `SambaNovaApiKey` |
| `hf_router` / `huggingface` | `https://router.huggingface.co/v1/chat/completions` | `Authorization: Bearer` | `HuggingFaceToken` |
| `hf_endpoint` | `{VOX_HF_DEDICATED_CHAT_URL}` | `Authorization: Bearer` | `HuggingFaceToken` + `VoxHfDedicatedChatUrl` |
| `ollama` | `http://localhost:11434/v1/chat/completions` | None | `VoxPopuliLocalOllamaUrl` |
| `voxlocal` / `populi_local` | `http://127.0.0.1:11434/v1/chat/completions` *(see mismatch below)* | None | `VoxOrchestratorPopuliInferenceBaseUrl` |
| `omlx` / `omlx_local` | `http://127.0.0.1:8000/v1/chat/completions` (`/v1/messages`, `/v1/embeddings`, `/v1/rerank`) | `Authorization: Bearer` (optional) | `VoxOmlxApiKey` + `VoxOmlxBaseUrl` |
| `custom` | `{CUSTOM_OPENAI_BASE_URL}/chat/completions` | `Authorization: Bearer` | `CustomOpenaiApiKey` |

### Verified Wire & Learning Discrepancies
1. **`VoxLocal` 4-Way Port/Path Mismatch:** When `VOX_LOCAL_ENDPOINT` is unset, `select.rs` probes `:11435` TCP (the `:11435` Ollama-conflict alternate endpoint), `resolve_egress.rs` defaults to `http://127.0.0.1:11434/v1/chat/completions`, and MCP `provider_endpoints.rs` posts to `{url}/generate`.
2. **Query-String Key Leak in `vox-gamify`:** `crates/vox-gamify/src/ai/client/transport.rs` calls `:streamGenerateContent?key={}` instead of header auth through `vox_actor_runtime::llm`.
3. **Partial `ModelCallEvent` Coverage:** `vox_actor_runtime::llm::{llm_chat, llm_stream}` writes `llm_attempts`/`llm_interactions` when a `VoxDb` handle is attached, but only MCP `llm_bridge/infer.rs` and `vox model bench` emit `TelemetryEvent::ModelCall`.
4. **Dormant Learning Writers & Manual Sync:**
   - `vox telemetry upload` and `vox telemetry intelligence sync` have no background daemon scheduler (manual CLI only).
   - `arm_stats` bandit outcomes are written on task completion when enabled, but never read by `decide()`.
   - `record_arena_preference_outcome` (Bradley-Terry) and `model_prompt_profiles` mutations are currently test-only.
   - `explain.rs` calls `registry.inject_scoreboard(scores)` *after* `ModelRegistry::from_cache()`, overwriting `CommunityIntelligenceBundleV1` priors for models absent from local `model_scoreboard`.

---

## 4. Maintainability Hotspots & Vox Axis GUI Surfaces

- **Crate Size Concentration (`239,763 LoC` combined):**
  - `vox-orchestrator` (`117,763 LoC`): `models/` (`22.5k`), `orchestrator/` (`20.2k`); largest files `models/select.rs` (`3,469`), `catalog.rs` (`2,299`), `runtime.rs` (`2,292`), `orch_daemon/mod.rs` (`2,224`).
  - `vox-orchestrator-mcp` (`122,000 LoC`): `chat_tools/` (`30.6k`), `gui_ops/` (`14.9k`), `llm_bridge/` (`9.2k`); largest files `t3_wave3_tools.rs` (`2,682`), `cv_flywheel.rs` (`2,283`), `research_turn.rs` (`2,221`), `server_state.rs` (`1,226`, `40+` `Arc` fields).
- **Vox Axis GUI Surfaces (`crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts`):**
  - Live backend surfaces: `models` (`compute`), `mens` (`compute`), `dashboard`, `flow`, `mesh`, `runs` (renders `get_model_scoreboard`), `sub-agents`, `tasks`, `policies`, `gsd`, `settings` (`TelemetryAccountCard`), `harness-health`.
  - Curated decorators: `populi`, `oratio`, `scientia`, `research`.
  - Currently unpromoted (`generic_form` / `none`): `telemetry`, `policy`, `dispatch`, `llm`, `train`.

---

## 5. Reconciled Doubt-Driven Improvement Roadmap (v11.2 Blueprint)

Following `/doubt-driven-development` Steps 1–5 (including single-model fresh-context adversarial review and two live `vox chat` dogfooding failures uncovered during cross-model probing), every finding was classified against the codebase and folded into a layered, zero-regression roadmap:

### Reconciliation Ledger
1. **`layers.toml` & Fan-In Preservation (`Valid + actionable`):** Keep `vox-config` (`41/40`) free of HTTP dependencies; store only pure `VoxLocal` port constants (`:11435` primary for `vox mens serve`, `:11434` for `Ollama`) and an atomic snapshot slot updated by `vox-orchestrator` / `vox-actor-runtime` health refreshers. Keep 404 tombstoning in `~/.vox/cache/model-tombstones.v1.json` via typed `MODEL_NOT_FOUND:` error propagation handled at the orchestrator boundary (`max_reroute_hops = 1`). *(Note: reviewer claim that tombstones were in-memory-only was classified `Noise` after verifying `tombstone.rs:84` + `catalog_seed.rs:313` disk persistence.)*
2. **Zero-I/O `decide()` Hot Path (`Valid + actionable`):** Replace inline `15ms` TCP connect probes in `select.rs` with an atomic in-memory health cache refreshed out-of-band (`30s` TTL) verifying `/health` `{"service":"vox-ml-cli"}` on `:11435` without colliding with `Ollama` on `:11434`.
3. **Single-Leader Daemon Worker & Non-Polluting Telemetry (`Valid + actionable`):** Run periodic spool drain (`15m`), signed Helios bundle sync (`6h`), and micro-shadow canaries (`<= $0.02/day`, `0` in `Free`) under a single lease lock (`~/.vox/locks/autonomic-worker.lock`, owned by `orch_daemon`). Emit `TelemetryEvent::ModelCall` once in `vox_actor_runtime::llm` (removing duplicate MCP `infer.rs` emission), and tag synthetic runs `route_profile = "bench" | "canary"` so they feed `model_benchmark_results` (`BenchEvidence`) without double-counting or skewing production `model_scoreboard` latencies.
4. **Air-Gap (`VOX_INFERENCE_PRIVACY=local_only`) Guard (`Valid + actionable`):** Short-circuit background spool drain, Helios bundle sync, remote catalog refresh, and micro-shadow canaries whenever `inference_privacy_local_only_from_env()` is true, and cross-join direct-provider pricing strictly against already-cached catalog data.
5. **Dialect-Specific Thinking Budgets & Scoped Capability Overrides (`Valid + actionable`):** Translate thinking budgets per wire dialect in `vox-llm-egress` (`max_tokens > thinking.budget_tokens` on Anthropic `/v1/messages`, `reasoning_effort` + `max_completion_tokens` on OpenAI/OpenRouter, `thinkingConfig` / expanded `maxOutputTokens` on Gemini), and restrict capability-downgrade overrides (`24h` TTL) to explicit provider `unsupported_parameter` error payloads.
6. **Live `vox chat` Unary Timeout & `.vox/` Verifier Hijack (`Valid + actionable`):**
   - Raise default unary LLM egress ceiling from `HTTP_REQUEST` (`30s`) to `LLM_UNARY_REQUEST` (`120s`) in `resolve_egress.rs` and stream `vox chat` replies so frontier reasoning turns are never truncated mid-JSON at `30.1s`.
   - Tighten `is_vox_script_request` in `crates/vox-cli-research/src/chat.rs` so `.vox/` directory paths (`.vox/store.sqlite`, `~/.vox/clavis_vault.db`) never trigger the VoxLang compiler self-repair loop on plain Markdown prose.

### Prioritized Execution Phases
- **Phase A (Immediate Correctness & Dogfood Fixes):** Fix `chat.rs` `.vox/` false-positive hijack + `120s` `LLM_UNARY_REQUEST` timeout; fix `explain.rs` `inject_scoreboard` → `apply_community_intelligence_bundle` ordering; align `VoxLocal` `:11435` `/v1/chat/completions` across `select.rs`, `resolve_egress.rs`, and MCP `provider_endpoints.rs`; eliminate `?key=` URL query leak in `vox-gamify`.
- **Phase B (Single Selection & Egress Consolidation + File Decomposition):** Fold `select()` and `FreeTierRouter` FIM/latency hints into `decide()`; wire bounded `arm_stats` Thompson exploration (`±0.05`) into `ranking.rs` and retire `ModelSelectionEngine`; unify the 3 Socrates/cascade gates; split `select.rs` (`3.5k LoC`), `catalog.rs` (`2.3k LoC`), and `t3_wave3_tools.rs` (`2.7k LoC`) into crate-internal submodules.
- **Phase C (Autonomous Closed-Loop Daemon & Thinking/GUI Intelligence):** Single-leader `orch_daemon` spool drain + Helios bundle sync + `$0.02/day` 8-case Wilson-CI shadow canary; unified `vox_actor_runtime::llm` `ModelCallEvent` + 1-hop runtime 404 tombstoning; dialect-specific thinking budgets + cached cross-catalog pricing; live `telemetry` and `policy` observability cards in Vox Axis GUI.
