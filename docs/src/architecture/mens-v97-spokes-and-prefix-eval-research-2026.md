---
title: "MENS v9.7 Hybrid Prefix-KV Eval Acceleration & Multi-Spoke QLoRA Architecture Research (2026)"
description: "Codebase audit and architectural specification for Gated-DeltaNet + full-attention prefix-KV snapshot caching, 3-axis truthful lane stamping, XML/JSON tool-call parity, curated rust and harness spoke training, and non-clobbering Hugging Face spoke publishing."
category: "Architecture SSOTs"
status: "research"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "google-deepmind-agent"
training_eligible: false
---

# MENS v9.7 Hybrid Prefix-KV Eval Acceleration & Multi-Spoke QLoRA Architecture Research (2026)

<!-- kb:summary -->
Milestone `v9.6` completed the five-rung Vox language QLoRA ladder (`0.8B v4` through `27B v1` at `81.9%` on `166`-task `heldout_bench_v2`), leaving `rust`, `tool-selection`, and `argument-generation` spokes untrained (`not_run` in `spoke_gates.json`) and evaluation bottlenecked by per-item `model.empty_cache()` resets across static system prompts. Milestone `v9.7` specifies zero-new-dependency hybrid `FullKvCache` plus `LinearStateCache` prefix snapshotting (`DELTANET_CHUNK_SIZE = 64` alignment and rectangular offset causal masks), post-`</think>` schema-coerced XML/JSON tool-call grading, curated `rust` (`3.5k–5.5k` rows) and `harness` (`2k–3.5k` rows) `W-BFD` corpora, live `72`-episode and `>= 40`-item `rust_bench` gates, and root-safe `spokes/<spoke>/` Hugging Face distribution.
<!-- /kb:summary -->

Builds on [mens-v96-corpus-intelligence-balance-research-2026](mens-v96-corpus-intelligence-balance-research-2026.md), [mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20](mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md), and [mens-models](../reference/mens-models.md). Detailed milestone research files live under `.planning/workstreams/mens-spokes-and-prefix-eval-v97/research/`.

## 1. Hybrid `qwen3_5_text` Prefix-KV + DeltaNet State Caching

Both `crates/vox-plugin-mens-candle-metal/src/inference.rs` (`line 945`) and `crates/vox-plugin-mens-candle-cuda/src/inference.rs` (`line 612`) call `model.empty_cache()` at the start of every `generate()` invocation, recomputing ~1.1k static system-prompt tokens across all `166` `heldout_bench_v2` tasks (`~181.5K` redundant prefill tokens at `n = 1`) because `batch_decode.rs` rejects `uses_linear_attention()` models.

Three invariants unlock bit-exact prefix reuse while keeping `MlBackend` at `ML_BACKEND_REVISION = 4` and leaving `ItemCheckpoint` hash inputs (`checkpoint_inputs`, `reasoning_inputs`, `ADAPTER_SERVING`) untouched:

| Invariant | Root Cause in Current Kernel | `v9.7` Specification |
|---|---|---|
| **1. Rectangular Offset Causal Mask** | `attend_projected` errors when `seq_len > 1 && cache_len > 0` because `causal_mask(seq_len)` is square `(1, 1, s_q, s_q)` | Add `causal_mask_with_offset(q_len, kv_len, device)` (`(1, 1, q_len, prefix_len + q_len)`) and route offset multi-token suffix prefill (`pos = prefix_len`) cleanly |
| **2. Isolated Metal `FullKvCache` Restore** | Metal `FullKvCache` mutates `k`/`v` in-place via `slice_set`, whereas `Tensor::clone()` shares `Arc<Storage>` (`MTLBuffer`) | Store narrowed contiguous `[1, n_kv_heads, snap_len, head_dim]` prefix tensors in `FrozenPrefixSnapshot` and copy into fresh per-request working decode buffers alongside cloned `LinearStateCache` (`conv_state` + `recurrent_state`) |
| **3. `DELTANET_CHUNK_SIZE = 64` Alignment** | Splitting inside a 64-token Gated-DeltaNet chunk alters blockwise WY recurrence FP32 association; `lcp == prompt_len` leaves `0` suffix tokens for logit emission | Clamp `snap_len = (lcp_len.min(prompt_len - 1) / 64) * 64` on `uses_linear_attention()` models and enforce a token-identical greedy parity test against `pos = 0` prefill |

`generate_from_json` emits optional `#[serde(default)]` telemetry (`completion_tokens`, `prefill_ms`, `decode_ms`, `total_ms`, `prefill_tok_s`, `decode_tok_s`, `stop_reason`, `kv_prefix_cache_hit_tokens`), separating `cached_items` from `generated_items`, paired with a 7-stage mutually exclusive failure funnel and `--sequential` `3×32` inner-loop collateral screening.

## 2. Spoke Corpora, Tool-Call Dialect Parity & Live Behavioral Gates

1. **XML/JSON Tool-Call Parity (`vox-eval` & `vox-orchestrator-mcp`):**
   - `Qwen3.5`, `Qwen3.8`, and `MiMo-V2.6-Distill-Qwen-9B` natively emit `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>`.
   - Extraction must slice `answer_region` (post-`</think>`) first so reasoning deliberations never trigger false out-of-scope tool penalties, and apply JSON-Schema-guided scalar coercion so unquoted XML integers/booleans (`<parameter=task_id>309</parameter>`) validate cleanly against `"type": "string"` schemas.
2. **`harness` Mono vs. Decomposed (`tool-selection` + `argument-generation`) Bake-Off:**
   - Curate `2,000–3,500` secret-redacted, schema-validated workspace tool, GSD workflow, and error-recovery trajectories (`build-harness-v97`), zero-leakage verified against `mens/data/agent_episodes/episodes.v1.jsonl` (`72` multi-turn episodes across `11` tools).
   - Wire live `MlBackend` inference (`<|im_start|>user\n<tool_response>...` ChatML turns) into `vox-ml-cli mens eval-spoke`, flip `eval-gates-agents.yaml` to `block: true`, compare mono `harness` vs. decomposed `tool-selection` + `argument-generation` on `Qwen3.5-4B` first, then benchmark `Qwen3.5-9B`, `FrogNano-4B-2609` (Apache-2.0), and `MiMo-V2.6-Distill-Qwen-9B` (MIT + attribution), and wire `Qwen3-Embedding-0.6B` over `vox mens serve` `/v1/embeddings`.
3. **`rust` Authoring Spoke (`build-rust-v97` & Expanded `rust_bench`):**
   - Prune `train_mixed_rust.jsonl` from `25,440` un-deduplicated rows down to `3,500–5,500` `syn::parse_file`-verified, `16×4` MinHash + FPS cluster-capped, `<= 1,850`-token rows (`vox_rust_review` excluded; ~15–20% reasoning replay included; 7-suite decontaminated).
   - Expand `mens/data/rust_bench/items.v1.jsonl` from `12` to `>= 40` self-contained `rustc --edition 2024` tasks registered in `HeldoutFirewall`, flip `eval-gates-rust.yaml` to `block: true`, and train/gate `Qwen3.5-4B` and `Qwen3.5-9B` `rust` adapters sequentially (`W-BFD W=64`, `seq_len = 2048`).

## 3. Truthful 3-Axis Stamping & Non-Clobbering Hugging Face Hub Layout

- **3-Axis Run Stamping:** Stamp `backend`, `spoke`, `spokes`, `data_slice_histogram`, `verification_histogram`, `truncated_rows`, and `prompt_trimmed_rows` across both `TrainingManifest` structs (`vox-populi` + `vox-plugin-mens-candle-core`), `train-record.json`, and `adapter_card.json`, retaining `hub-cards.yaml`'s legacy fallback only for pre-3-axis runs and retiring `mix-agents.yaml`.
- **Root-Safe `spokes/<spoke>/` Publishing (`hub_sync.rs`):** Repair `stage_publish_bundle_spoke` so non-root spokes stage exclusively under `<ns>/vox-mens-<slug>/spokes/<spoke>/` (`candle_qlora_adapter.safetensors`, `peft/`, `adapter_manifest.json`, `train-record.json`, `gate_receipt.<spoke>.json`, `spoke_gates.json`, `suite_report.*.json`, `distribute_merged = false`, `spoke-<sp>-v<N>` tags) without touching root merged shards or `v<N>` tags, support specialist challenger slugs (`vox-foundation/vox-mens-mimo-v2.6-9b`, `vox-foundation/vox-mens-frognano-4b`) with automatic MIT `NOTICE.md` generation when `attribution_required == true`, and render a backward-compatible `sizes[]` + `spokes[]` matrix in `vox-mens-index`.

## 4. Measured Execution Outcomes (`v9.7` Shipped)

All Phase `570–575` deliverables were verified on `candle-metal` and recorded under `contracts/reports/`:

- **Phase 570 — Hybrid Prefix-KV + DeltaNet Caching (`contracts/reports/mens-prefix-kv-benchmark-v97.json`):** On `Qwen3.5-4B` (`qwen3_5_text`, `DELTANET_CHUNK_SIZE = 64`, `12` items, `temperature = 0.0`, `max_tokens = 256`), warm prefix-KV snapshots achieved **`12/12` bit-exact greedy parity** (`pass@1 = 7/12` cold and warm, `0.0%` truncation), cutting p50 item latency by **`-35.89%`** (`1,822 ms -> 1,168 ms`, `1.56x` speedup) and total wall time by `-18.93%` (`50,566 ms -> 40,992 ms`, `7,680` prefix tokens reused), with `12/12` checkpoint-resume hits (`0` regenerated).
- **Phase 571 — Blocking Spoke Gates, 8-Suite `HeldoutFirewall` & 4-Base Baselines (`contracts/reports/mens-v97-spoke-baselines.json`):** Offline `salvage` passed `22/22` (`100%`), `HeldoutFirewall` expanded to `8` suites (`21` files: `6` `v9.6` suites + `40`-item `rust_bench` + `72`-episode `agent_episodes`), and unadapted `candle-metal` baselines established:
  - `Qwen/Qwen3.5-4B`: `54/72` (`75.0%`) `agent_episodes`, `20/40` (`50.0%`) `rust_bench`
  - `microsoft/FrogNano-4B-2609`: `55/72` (`76.4%`) `agent_episodes`, `22/40` (`55.0%`) `rust_bench`
  - `Qwen/Qwen3.5-9B`: `61/72` (`84.7%`) `agent_episodes`, `30/40` (`75.0%`) `rust_bench`
  - `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`: `26/72` (`36.1%`) `agent_episodes`, `17/40` (`42.5%`) `rust_bench` (disqualified, `-48.6 pp` behind `Qwen3.5-9B` on agents)
- **Phase 572 — Curated `v97` Spoke Corpora (`contracts/reports/mens-rust-corpus-v97-provenance.json`, `contracts/reports/mens-harness-corpus-v97-provenance.json`):** `build-rust-v97` distilled `50,880 -> 5,500` rows (`4,510` `rust_authoring_v97` + `990` `rust_reasoning_replay_v97` = `18.0%` reasoning replay, `0` decontaminated). `build-harness-v97` produced `3,500` mono rows (`1,004` `tool_selection`, `756` `argument_generation`, `778` `gsd_workflow`, `472` `error_recovery`, `490` `out_of_scope_refusal`; `8` secrets redacted, `3` decontaminated, `588` deduped).
- **Phase 573 — `harness` Bake-Off & Embedding Retrieval (`contracts/reports/mens-v97-harness-bakeoff.json`):** `mono` beat decomposed `tool-selection` (`28/72 = 38.9%`, `-36.11 pp`) and `argument-generation` (`44/72 = 61.1%`, `-13.89 pp`), retiring both decomposed topologies to `retrieval_only`. `Qwen3.5-4B` mono v2 (`+refusal`) reached `55/72` (`76.4%`, `+1.39 pp`) with `+9.4 pp` GSM8K and `+3.1 pp` MATH-500 collateral lift, held by blocking McNemar (`gains = 8`, `losses = 7`, `p = 0.500 >= 0.05`). `FrogNano-4B-2609` (`52/72`, `-4.17 pp`) and `Qwen3.5-9B` (`57/72`, `-5.56 pp`) regressed and were blocked. `Qwen/Qwen3-Embedding-0.6B` shipped on `POST /v1/embeddings` with `vox-search` `ToolRetriever` (`>= 0.85` top-5 recall, `vox_search_candle_edge: false`).
- **Phase 574 — `rust` Spoke Blocking Gate Receipts (`contracts/reports/mens-v97-rust-spoke-summary.json`):** Workspace-mined Rust SFT regressed both `Qwen3.5-4B` (`16/40 = 40.0%`, `-10.0 pp`, `gains = 1 / losses = 5`, `p = 0.984`) and `Qwen3.5-9B` (`23/40 = 57.5%`, `-17.5 pp`, `gains = 2 / losses = 9`, `p = 0.994`); blocking gates prevented shipping regressions, leaving unadapted `Qwen3.5-9B` (`75.0%`) and `FrogNano-4B-2609` (`55.0%`) as production Rust leaders until exec-verified standalone Rust SFT clears `p < 0.05`.
- **Phase 575 — Clean-Checkout Mix Parity, Hub Sync & Docs Parity:** Added `is_declared_generated_mix_source`, workspace-relative `*.mix_report.json` normalization, root-safe `spokes/<spoke>/` publishing, and reference/architecture documentation parity across `mens-models.md`, `mens-training-data-contract.md`, and this SSOT.
