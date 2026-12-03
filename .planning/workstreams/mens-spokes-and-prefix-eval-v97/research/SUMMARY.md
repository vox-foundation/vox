# Project Research Summary

**Project:** Vox (`Milestone v9.7` — `mens-spokes-and-prefix-eval-v97`)
**Domain:** Hybrid Linear/Full-Attention Prefix-KV Evaluation, Multi-Spoke QLoRA Training (`rust` & `harness`/Tools), Live Behavioral Gating & Non-Destructive Hugging Face Hub Distribution
**Researched:** 2026-11-30
**Confidence:** HIGH

## Executive Summary

Milestone `v9.6` completed the 5-rung `vox-lang` QLoRA ladder (`0.8B v4` → `27B v1` at `81.9%` on `166`-task `heldout_bench_v2` and `28.5 GB` Metal peak via `W-BFD` packing), leaving every non-`vox-lang` spoke (`rust`, `harness`, `tool-selection`, `argument-generation`) at `"state": "not_run"` in `spoke_gates.json` and leaving evaluation bottlenecked by per-item `model.empty_cache()` resets across ~1.1k static system-prompt tokens.

Direct inspection of `vox-plugin-mens-candle-{metal,cuda}`, `vox-ml-cli`, `vox-corpus`, `vox-eval`, and `vox-populi` confirmed that `v9.7` requires **zero new crate dependencies** (`ML_BACKEND_REVISION = 4` preserved via additive `#[serde(default)]` JSON fields). Unlocking prefix-cached evaluation on `Qwen3.5`/`Qwen3.8` (`qwen3_5_text`) requires three surgical kernel invariants: (1) rectangular `causal_mask_with_offset(q_len, kv_len)` lifting `attend_projected`'s `seq_len > 1 && cache_len > 0` guard, (2) narrowing and copying `FullKvCache` prefix slices into fresh per-item decode buffers (since Metal `slice_set` mutates `Arc<Storage>` in-place) alongside contiguous `LinearStateCache` (`conv_state` + `recurrent_state`) clones, and (3) snapping `prefix_len = (lcp_len.min(prompt_len - 1) / 64) * 64` to `DELTANET_CHUNK_SIZE = 64` for bit-exact greedy parity.

On the spoke side, research uncovered four critical blockers that must be resolved before GPU training and Hub sync: (1) `train_mixed_rust.jsonl` currently emits `25,440` un-deduplicated rows containing `std::fs`/`Command` tokens forbidden by `rust_bench`, requiring `v7`-style MinHash/FPS pruning (`3.5k–5.5k` rows) + expanding `rust_bench` from `12` to `>= 40` offline `std` tasks; (2) four-way XML `<tool_call><function=...>` vs JSON tool-call dialect drift (`answer_region` post-`</think>` scoping + JSON-Schema scalar coercion on unquoted XML parameters); (3) dead/unwired live inference in `eval_spoke.rs` and `block: false` in `eval-gates-{rust,agents}.yaml`; and (4) `hub_sync.rs:1155` (`stage_publish_bundle_spoke`) staging at the repo root before copying to `spokes/<spoke>/`, which would overwrite the hub rung's `vox-lang` weights and `v<N>` tags unless isolated to `spokes/<spoke>/` (`distribute_merged = false`).

## Key Findings

### Recommended Stack

See [`STACK.md`](STACK.md). All `v9.7` work stays strictly on locked workspace crates (`candle-core 0.10.2`, `candle-metal-kernels 0.10.2`, `qlora-rs 1.0.5`, `peft-rs 1.0.3`, `vox-hf-layout`, `vox-eval`, `vox-jsonschema-util`, `vox-actor-runtime::llm`) with zero `Cargo.lock` or `crate-edges.allow.v1.json` edits.

**Core technologies:**
- **Hybrid Prefix Snapshot Engine (`vox-plugin-mens-candle-{metal,cuda}`):** Rectangular offset causal masks + `DELTANET_CHUNK_SIZE = 64`-aligned `FullKvCache` + `LinearStateCache` snapshots — eliminates ~181.5K redundant system-prompt prefill tokens per `166`-item eval without invalidating `ItemCheckpoint` hashes.
- **Zero-Port `HfArchitecture::Qwen35` & `Qwen3` Bases (`vox-hf-layout`):** `Qwen3.5-4B`, `Qwen3.5-9B`, `FrogNano-4B-2609` (Apache-2.0), and `MiMo-V2.6-Distill-Qwen-9B` (MIT + attribution) all load directly under `qwen3_5_text`; `Qwen3-Embedding-0.6B` loads under `qwen3` and exposes neural embeddings over `vox mens serve` `/v1/embeddings` -> `vox_actor_runtime::llm::llm_embed`.
- **`vox-corpus` + `vox-eval` Multi-Spoke Oracles:** `syn::parse_file` + `rustc --edition 2024` for `rust`, and schema-coerced XML `<tool_call>` + JSON episode verification across `72` live `agent_episodes`.

### Expected Features

See [`FEATURES.md`](FEATURES.md).

**Must have (table stakes):**
- Bit-exact hybrid prefix-KV + DeltaNet eval cache, `prefill_ms`/`decode_ms`/`decode_tok_s` telemetry (`cached_items` vs `generated_items`), 7-stage failure funnel, and `--sequential` `3×32` inner-loop collateral screening.
- 3-axis truthful run stamping (`backend`, `spoke`, `data_slice_histogram`, `verification_histogram`) across both `TrainingManifest` structs, `train-record.json`, and `adapter_card.json`.
- Curated, 7-suite-decontaminated `rust` (`3.5k–5.5k` rows from `25,440`) and `harness`/tool (`2k–3.5k` trajectories) corpora + live `eval-spoke` (`>= 40` `rust_bench` tasks, `72` `agent_episodes`) with `block: true` gates.
- Head-to-head mono `harness` vs decomposed `tool-selection` + `argument-generation` bake-off and `4B`/`9B` `rust` spoke training, published non-destructively under `spokes/<spoke>/` + specialist challenger repos + `vox-mens-index`.

**Should have (competitive):**
- Challenger base evaluation (`FrogNano-4B-2609`, `MiMo-V2.6-Distill-Qwen-9B` with automatic MIT `NOTICE.md` attribution) against `Qwen3.5-4B`/`9B`.
- `Qwen3-Embedding-0.6B` `/v1/embeddings` wire-up verified on `agent_episodes` `tool-catalog.v1.json` top-$k$ retrieval recall.

**Defer (v2+):**
- `ibm-granite/granite-4.2-8b` `aLoRA` kernel port (~200 LoC) and sparse MoE (`Qwen3.6-35B-A3B`) Metal/CUDA kernels.
- Re-training `2B`/`4B` `vox-lang` rungs onto `dogfood_v7 (v2)` or `27B` `r=64` (`CAP-27B-04`).

### Architecture Approach

See [`ARCHITECTURE.md`](ARCHITECTURE.md). Keep `MlBackend` at `ML_BACKEND_REVISION = 4` by passing optional timing/cache metrics inside `run_inference`'s JSON envelope (`#[serde(default)]`) without touching `ItemCheckpoint` hash inputs. Generalize `eval_spoke.rs` and `eval_gate/run_gate.rs` to iterate over every trained spoke recorded in `training_manifest.json`, store spoke runs locally under `mens/runs/<slug>/spokes/<spoke>/`, and publish spoke LoRA + PEFT + gate receipts under `<ns>/vox-mens-<slug>/spokes/<spoke>/` (`distribute_merged = false`) plus specialist challenger repos (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`) indexed in `vox-mens-index`.

**Major components:**
1. **`vox-plugin-mens-candle-{metal,cuda}` (`model.rs`, `inference.rs`):** Offset causal mask, 64-aligned `FrozenPrefixSnapshot`, and per-call timing metrics.
2. **`vox-eval` & `vox-ml-cli` (`episode.rs`, `eval_spoke.rs`, `eval_gate/`):** Post-`</think>` XML/JSON tool-call parser with JSON-Schema scalar coercion, live multi-turn `agent_episodes` & `rust_bench` runners, 7-stage funnel, and multi-spoke gate enforcement.
3. **`vox-corpus` (`corpus/v7/`, `rust_authoring`, `tool_workflow_corpus`):** `build-rust-v97` and `build-harness-v97` deduplicated, 7-suite-decontaminated `W-BFD` mix builders.
4. **`vox-populi` (`hub_sync.rs`, `hub_card/`, `domain_profiles.rs`):** Root-safe `spokes/<spoke>/` staging, MIT `NOTICE.md` attribution rendering, `spoke_gates.json` router enforcement, and `vox-mens-index` multi-spoke matrix.

### Critical Pitfalls

See [`PITFALLS.md`](PITFALLS.md).

1. **Metal `FullKvCache` In-Place `slice_set` Aliasing (`Pitfall 1 & 2`):** Never use shallow `Tensor::clone()` to restore a prefix KV cache on Metal; narrow `[0..prefix_len]` contiguous slices into fresh decode buffers and snap `prefix_len` to `DELTANET_CHUNK_SIZE = 64` (`<= prompt_len - 1`).
2. **Checkpoint Hash Invalidation (`Pitfall 3`):** Never add keys to `checkpoint_inputs` / `reasoning_inputs` (`item_checkpoint.rs:180`); segregate `cached_items` from `generated_items` so resumed runs never report bogus `tok/s`.
3. **XML `<tool_call>` Scalar Type & `<think>` Bleed (`Pitfall 4`):** Strip `<think>...</think>` (`answer_region`) before tool extraction and coerce unquoted XML `<parameter=k>309</parameter>` strings against target JSON Schema property types.
4. **`25,440`-Row Rust Clone Bloat & `std`-Only Harness Mismatch (`Pitfall 6 & 7`):** Prune `train_mixed_rust.jsonl` to `3.5k–5.5k` `std`-compatible + workspace pairs before training, and keep `mix_prepare.rs` clean-checkout CI safe for `.gitignore`d `v97_*` JSONLs.
5. **Root Clobber in `stage_publish_bundle_spoke` (`Pitfall 8–10`):** Never call root `stage_publish_bundle` when staging a non-`vox-lang` spoke; write exclusively under `spokes/<spoke>/` with `spoke-<sp>-v<N>` tags and emit `NOTICE.md` when `attribution_required: true` (`MiMo-9B`).

## Implications for Roadmap

Continuing from `v9.6` (`Phase 569`), Milestone `v9.7` decomposes cleanly into 6 phases (`Phases 570–575`):

### Phase 570: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel
**Rationale:** Every baseline, spoke gate, and collateral check in Phases `572–574` benefits from ~3–5× faster system-prompt prefill, exact decode telemetry, and `--sequential` collateral screening.
**Delivers:** 64-aligned hybrid prefix-KV + `LinearStateCache` snapshot/restore on Metal & CUDA, bit-exact greedy sameness gate, additive timing JSON, 7-stage failure funnel, and `--sequential` `3×32` collateral screening.
**Addresses:** `CACHE-01..04` | **Avoids:** Pitfalls 1, 2, 3.

### Phase 571: Truthful 3-Axis Lane Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine
**Rationale:** Before generating corpora or baselines, run manifests must stamp `spoke`/`backend`/`data_slice`, XML `<tool_call>` grading must match `Qwen3.5`/`MiMo` output, and `eval-spoke` + `eval-gate` must execute live `MlBackend` runs fail-closed.
**Delivers:** 3-axis stamping, post-`</think>` schema-coerced XML/JSON parser (`>= 20` salvage cases), live `eval-spoke` (`72` `agent_episodes` + `>= 40` `rust_bench`), and `block: true` multi-spoke `eval-gate`.
**Addresses:** `SPOKE-01..04` | **Avoids:** Pitfalls 4, 5.

### Phase 572: Curated `rust` & `harness`/Tool Spoke Corpora & Unadapted Base Baselines
**Rationale:** Prevents `35–70h` training bloat on `25,440` raw Rust rows, guarantees 7-suite zero leakage, and locks paired unadapted `"before"` scores on `Qwen3.5-4B`/`9B`, `FrogNano-4B`, and `MiMo-9B` before any training run.
**Delivers:** `build-rust-v97` (`3.5k–5.5k` rows), `build-harness-v97` (`2k–3.5k` rows), clean-checkout CI mix tests, and `mens-v97-spoke-baselines.json`.
**Addresses:** `DATA-01..04` | **Avoids:** Pitfalls 6, 7.

### Phase 573: `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up
**Rationale:** Settles `mono` vs `decomposed` empirically on `4B` first (`~1.5–2h` with `W-BFD`), then evaluates `9B` + `FrogNano-4B` / `MiMo-9B` challengers and wires `Qwen3-Embedding-0.6B` tool retrieval.
**Delivers:** Gate-passed agentic spoke adapters (`4B` & `9B`/challenger), `mens-v97-harness-bakeoff.json`, pruned losing config in `domain-profiles.yaml`, and `/v1/embeddings` catalog recall verification.
**Addresses:** `HARN-01..04` | **Avoids:** Pitfalls 4, 5, 10.

### Phase 574: `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate
**Rationale:** Sequentially trains `rust` QLoRA adapters on `Qwen3.5-4B` and `Qwen3.5-9B` (`1` GPU job at a time) once the GPU lock frees from Phase `573`, gating on `>= 40`-item `rust_bench` + `3×128` collateral.
**Delivers:** Gate-passed `4B` & `9B` `rust` adapters, `gate_receipt.rust.json`, `spoke_gates.json` updates, updated `domain-profiles.yaml` `rust` base pointers, and `mens-v97-rust-spoke-summary.json`.
**Addresses:** `RUST-01..04` | **Avoids:** Pitfall 6.

### Phase 575: Non-Clobbering Multi-Spoke HF Hub Sync, Attribution, Docs Parity & Code Review
**Rationale:** Safely publishes all gate-passed spokes + datasets to Hugging Face without clobbering `vox-lang` root weights, updates `vox-mens-index` and `voxlang.org` docs, runs `/gsd-code-review --fix`, and merges green to `main`.
**Delivers:** Fixed `spokes/<spoke>/` staging + MIT `NOTICE.md` rendering, live HF spoke & dataset tags, `vox-mens-index` multi-spoke grid, `voxlang.org` + satellite README sync, `575-REVIEW-FIX.md`, and `mens-v97-flywheel-summary.json`.
**Addresses:** `SYNC-01..04` | **Avoids:** Pitfalls 8, 9, 10.

### Research Flags

- **Phases with complete surgical blueprints (skip `/gsd-research-phase`):** Phases `570`, `571`, `572`, `575` — exact file paths, line numbers, struct fields, and failure modes are already verified in `STACK.md`, `ARCHITECTURE.md`, and `PITFALLS.md`.
- **Phases with empirical runtime branching:** Phase `573` (`mono` vs `decomposed` winner selection and challenger comparison) and Phase `574` (`4B` vs `9B` `rust_bench` gain).

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Direct line-level audit of `candle-metal`, `candle-cuda`, `vox-hf-layout`, and `vox-eval`. |
| Features | HIGH | Verified against `mens/data/{agent_episodes,rust_bench}` and `*.mix_report.json`. |
| Architecture | HIGH | Exact wire contracts, struct definitions, and 3 `hub_sync.rs` bugs isolated. |
| Pitfalls | HIGH | Grounded in `v9.6` post-mortem (`569-REVIEW.md`, PR `#753`) and `model.rs` storage inspection. |

**Overall confidence:** HIGH

### Gaps to Address

- **Measured `prefix_len` hit rate on `agent_episodes` multi-turn:** Validate prefix hit ratio across multi-turn episode histories during Phase `572` baselines.
- **`MiMo-V2.6-Distill-Qwen-9B` local weight cache:** Downloaded on-demand via `vox-hf-layout` during Phase `572` baseline evaluation if not already cached locally.

## Sources

### Primary (HIGH confidence)
- `crates/vox-plugin-mens-candle-{metal,cuda}/src/{model.rs,inference.rs,batch_decode.rs}` — hybrid `FullKvCache` + `LinearStateCache` & `DELTANET_CHUNK_SIZE = 64`
- `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,eval_spoke.rs,item_checkpoint.rs,eval_gate/}` — checkpoint hashing & gate runner
- `crates/vox-populi/src/mens/{hub_sync.rs,hub_card/,tensor/domain_profiles.rs}` — multi-spoke Hub staging & profile routing
- `docs/src/architecture/mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md` — lane taxonomy & challenger benchmarks

---
*Research completed: 2026-11-30*
*Ready for roadmap: yes*
