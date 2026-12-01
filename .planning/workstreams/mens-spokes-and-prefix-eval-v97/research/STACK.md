# Stack Research

**Domain:** Native Rust/Candle Multi-Spoke QLoRA Training, Live Agent/Guard/Embedding Spoke Evaluation & Hybrid (`qwen3_5_text` Gated-DeltaNet + GQA) Prefix-KV Eval Acceleration (`v9.7`)
**Researched:** 2026-11-30
**Confidence:** HIGH

## Recommended Stack

> **Strict Vox Workspace Invariant:** Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97`) requires **zero new Cargo dependencies, zero `Cargo.lock` modifications, zero `contracts/architecture/crate-edges.allow.v1.json` exceptions, and zero `ML_BACKEND_REVISION` (`4`) ABI breaks**. Every capability in `v9.7`—multi-spoke QLoRA training, live `eval_spoke` inference gates, `Qwen3-Embedding-0.6B` neural retrieval, and hybrid Full-KV + Gated-DeltaNet prefix-state caching—composes directly from existing workspace crates and `[patch.crates-io]` forks.

### Core Technologies

| Technology | Version | Purpose | Why Recommended |
|------------|---------|---------|-----------------|
| **Rust Toolchain** | `1.96` (`edition = "2024"`) | Workspace compiler & type system | Pinned in root `Cargo.toml`; enforces memory safety across `cdylib` plugin boundaries and deterministic eval pipelines without Python runtime dependencies. |
| **`candle-core` + `candle-metal-kernels`** | `0.10.2` (`patches/candle-core-0.10.2`, `patches/candle-metal-kernels-0.10.2`) | Tensor autograd, Metal/CUDA storage, `slice_set`, `with_no_grad` | Vox's in-repo patches bound Metal's `private_buffers` pool with exact bucket reuse, fix `rank > 4` strided reduce indexing on Metal (required for GQA K/V QLoRA gradients), skip untracked frozen-weight grads, and provide `candle_core::with_no_grad` for segmented activation checkpointing and inference fast paths. |
| **`candle-nn`** | `0.10` | `RmsNorm`, fused Metal `sdpa`, `rotary_emb::rope`, `silu`/`sigmoid`/`softmax` | Powers `with_inference_fast_path` (`crates/vox-plugin-mens-candle-metal/src/model.rs:269-277`) on Apple Silicon (`head_dim` in `{32, 64, 72, 80, 96, 128, 256}`) while keeping training recomputation op-identical via `forward_diff`. |
| **`qlora-rs` + `peft-rs`** | `1.0.5` (`patches/qlora-rs-1.0.5`) + `1.0.3` (`patches/peft-rs-1.0.3`) | NF4 block-64 quantization, BF16 dequantized weight cache, width-invariant padded GEMM, rsLoRA | Patched in-tree to share the single `candle-core 0.10.2` instance, stabilize deep `o_proj` stacks, fix grad-accumulation scaling, and expose `forward_padded_gemm` + `forward_f32_head` for deterministic serving and 256-row chunked `lm_head` cross-entropy (`CAP-27B-01`). |
| **`vox-hf-layout`** | `0.6.0` (workspace) | SSOT `config.json` parser, VLM `text_config` extractor, MoE fail-closed guard | Extracts text-only `HfTransformerLayout` from both flat causal LMs (`model.layers`) and VLM-wrapped `Qwen3_5ForConditionalGeneration` checkpoints (`model.language_model.layers`), enforces `uses_zero_centered_rmsnorm()` and `effective_rope_dim()` (`partial_rotary_factor = 0.25`), and rejects sparse MoE (`qwen3_5_moe`, `qwen3_next`) before shard loading. |
| **`vox-plugin-mens-candle-{core,metal,cuda}`** | `0.6.0` (workspace `rlib` + `cdylib` plugins) | Unified `Qwen35Model` (`Qwen2Attention` + `Qwen35LinearAttention`) QLoRA trainer & `InferenceEngine` | Already implements both dense `qwen3` (all `full_attention` with per-head `q_norm`/`k_norm`) and hybrid `qwen3_5_text` (`3:1` Gated-DeltaNet `linear_attention` + `full_attention` with `attn_output_gate`) behind `MlBackend` (`abi_stable` `0.11`, `ML_BACKEND_REVISION = 4`). |
| **`vox-eval` + `vox-ml-cli`** | `0.6.0` (workspace) | Execution-verified Vox codegen (`heldout_bench_v2`), `agent_episodes`, collateral McNemar & group-sequential gates | Houses `episode::run_episode` (with dual JSON + Qwen3.5 XML `<tool_call><function=...>` parser), `suite_report::suite_verdict`, `ItemCheckpoint` (`vox_eval_item_checkpoint.v1`), and `eval_spoke` / `eval_local` / `reasoning_eval`. |

### Supporting Libraries

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| **`safetensors` + `memmap2`** | `0.7` + `0.9` | Zero-copy memory-mapped weight & LoRA delta loading | Always use `Mmap::map` + `SafeTensors::deserialize` in `InferenceEngine::load` and `resolve_weights`, skipping `model.visual.*` and `mtp.*` keys via `vox_hf_layout::is_vision_or_mtp_key`. |
| **`tokenizers`** | `0.21` (`fancy-regex`, `default-features = false`) | Hugging Face `tokenizer.json` encoding/decoding & `<\|im_end\|>` lookup | Prompt tokenization, LCP token-slice prefix matching (`&[u32]`) for prefix-KV caching, and EOS ID discovery across `151,936`-vocab (`qwen3`) and `248,320`-vocab (`qwen3_5`) families. |
| **`abi_stable`** | `0.11` | Stable C-ABI `MlBackend_TO` (`ML_BACKEND_REVISION = 4`) | Keep `MlBackend` trait signatures unchanged; pass new prefix-cache statistics, `stop_reason`, and `{"embed": [...]}` requests through `run_inference`'s JSON string protocol (`prompt_json` -> JSON string). |
| **`vox-jsonschema-util` (`jsonschema`)** | `0.6.0` (`0.46`) | Draft-compliant JSON Schema validation | Already a direct dependency of `vox-ml-cli`; use in `eval_spoke.rs` when full schema validation beyond `vox_eval::episode::toy_validate_schema` is needed without adding dependencies to `vox-eval`. |
| **`vox-crypto` (`blake3`) + `xxhash-rust`** | `0.6.0` (`1.x`) + `0.8` (`xxh3`) | Checkpoint header hashing (`hash_json`) & deterministic episode nonces | `vox-crypto::secure_hash` keys `.ckpt.jsonl` headers and `eval-gates-ladder.yaml` slice digests; `xxh3_64` seeds deterministic `${nonce}` values in `vox_eval::episode` and fast token-prefix cache keys. |
| **`serde_json` + `serde_yaml` (`serde_yaml_ng`)** | `1` + `0.10` | Config SSOT (`domain-profiles.yaml`, `gpu-specs.yaml`, `mix-*.yaml`, `eval-gates*.yaml`) & JSONL reports | Note `serde_json`'s workspace `preserve_order` feature: `item_checkpoint::hash_json` depends on deterministic key insertion order, so never alter existing `checkpoint_inputs` / `reasoning_inputs` field order. |
| **`vox-actor-runtime` (`llm`) + `vox-search` (`tantivy`)** | `0.6.0` + `0.22` | Model-agnostic LLM/embedding facade & hybrid lexical + RRF vector retrieval | Route all teacher data imputation (`<= $50` gated budget) through `vox_actor_runtime::llm::infer_with_retry` and wire `Qwen3-Embedding-0.6B` through `vox_actor_runtime::llm::llm_embed` -> local `vox mens serve` `/v1/embeddings` so `vox-search` never imports `candle-*`. |

### Development Tools

| Tool | Purpose | Notes |
|------|---------|-------|
| **`vox-ml-cli`** (`--features gpu,execution-api`) | CLI driver for `mens train`, `eval-local`, `eval-reasoning-compare`, `eval-collateral-damage`, `eval-gate`, `serve` | Build plugin dylibs (`vox-plugin-mens-candle-metal` on macOS, `vox-plugin-mens-candle-cuda` on Linux/Windows) into `VOX_PLUGINS_DIR` when isolating canary runs from live processes. |
| **`vox-compiler::eval`** | Sandboxed Vox typecheck + `--interp` execution verifier | Enforces `max_string_bytes = Some(1_048_576)` (`CAP-27B-02` OOM guard) and step caps during `heldout_bench_v2` (`166` tasks) and `heldout_bench_v2_canary` (`64` tasks) scoring. |
| **`vox-arch-check` & `vox-code-audit`** | Layer/crate-edge gate & `llm_provider_call` / `banned-crate-import` static checks | Enforces `layers.toml`, `crate-edges.allow.v1.json`, Clavis secret resolution, and `vox_actor_runtime::llm` vendor-neutrality. |
| **`vox run` (`.vox` scripts)** | Cross-platform repo glue & corpus/telemetry automation | Per `AGENTS.md §VoxLang-First Glue Code`, never introduce `.py`, `.sh`, or `.ps1` scripts for corpus transforms, spoke orchestration, or benchmark runners. |

## Installation

No external package installation is permitted or needed. All crates and patched forks are vendored or locked in the workspace:

```zsh
# Build ML CLI and Metal backend plugin on Apple Silicon (isolated plugin dir optional)
cargo build --release -p vox-ml-cli --features gpu,execution-api
cargo build --release -p vox-plugin-mens-candle-metal

# Build ML CLI and CUDA backend plugin on NVIDIA hosts
cargo build --release -p vox-ml-cli --features gpu,execution-api,mens-candle-cuda
cargo build --release -p vox-plugin-mens-candle-cuda --features cuda
```

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| **In-engine Hybrid Prefix Snapshot (`Qwen35LayerCache`: `FullKvCache` + `LinearStateCache`)** | Full continuous batched decode (`batch_decode.rs`) for `qwen3_5_text` | `batch_decode.rs:148-153` currently rejects `uses_linear_attention()` models because `Qwen35LinearAttention` has no batched `[B, 1]` per-row recurrent/conv state kernel. Single-slot prefix-state snapshotting eliminates `~182K` redundant system-prompt prefill tokens on `heldout_bench_v2` in `~120 LoC` across Metal + CUDA. Revisit batched linear decode only if `pass@k` (`n >= 5`) decode dominates after prefix caching lands. |
| **Extending `MlBackend::run_inference(prompt_json)` JSON envelope** | Adding new `#[sabi_trait]` methods to `MlBackend` (`ML_BACKEND_REVISION = 5`) | Only bump `ML_BACKEND_REVISION` if binary tensor zero-copy across host/plugin is proven necessary by profiling. JSON request dispatch (`{"embed": ...}`, `{"prefix_cache_clear": true}`) + additive response fields (`completion_tokens`, `prefill_ms`, `decode_ms`, `stop_reason`, `kv_prefix_cache_hit_tokens`) keep `ML_BACKEND_REVISION = 4` backward-compatible with zero `.ckpt.jsonl` invalidation. |
| **Reuse `Qwen35Model` (`qwen3` path) for `Qwen3-Embedding-0.6B` via `vox mens serve` `/v1/embeddings`** | Linking `candle-core` directly into `vox-search`, or adding `fastembed` / `ort` | Never link `candle-core` into `vox-search` (violates `crate-edges.allow.v1.json` and bloats `vox-cli` / `vox-orchestrator` builds). Serving `Qwen3-Embedding-0.6B` through `MlBackend` and calling it via `vox_actor_runtime::llm::llm_embed` preserves layer boundaries and replaces the 256-dim FNV-1a `local_embed_text` fallback cleanly. |
| **Dense `qwen3` & Hybrid `qwen3_5_text` Spoke Bases (`Qwen3.8-27B`, `MiMo-9B`, `FrogNano-4B`, `Qwen3Guard-0.6B`)** | Sparse MoE (`Qwen3.6-35B-A3B`, `Qwen3-Coder-Next-80B`) or `ibm-granite/granite-4.2-8b` | Sparse MoE was removed from scope (Phases `551–552`) because `Qwen3.8-27B` beats `Qwen3.6-35B-A3B` on coding (`61.7` vs `49.5` SWE-bench Pro; `90.3` vs `80.4` LiveCodeBench v6) without `1,500+` LoC of 3D `[E, out, in]` expert kernels. Defer `Granite-4.2` (`aLoRA` intrinsic switching, ~200 LoC) until post-`v9.7` dense flywheel stabilization. |
| **Group-Sequential Collateral Mode (`eval-gates-ladder.yaml` `looks_fraction: [0.25, 0.5, 0.75, 1.0]`)** | Fixed `128 x 3` (`384`-item) full thinking eval on every inner-loop ablation | Use `--sequential` (`prefix_n: 32` first look with `look_alpha: [0.0005, 0.002, 0.005, 0.04795]`) for `~4x` faster Tier-1 canary screening; reserve full `fixed_n` (`128 x 3`) for Tier-2 Hub release promotion. |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| **Any new crate in `Cargo.toml` (`ort`, `fastembed`, `candle-vllm`, `mistralrs`, `llama-cpp-2`, `tokenizers` bump)** | Violates the zero-`Cargo.lock`-churn / zero-new-dependency constraint, risks CMake/libclang build-toolchain invariant violations (`AGENTS.md §Build-toolchain invariant`), and conflicts with patched `candle-core 0.10.2`. | Existing `vox-plugin-mens-candle-{core,metal,cuda}`, `qlora-rs 1.0.5`, `tokenizers 0.21`, and `safetensors 0.7`. |
| **Unpatched upstream `candle-core` / `candle-metal-kernels`** | Breaks QLoRA GQA K/V backward strided reductions on Metal, leaks Metal private buffers on long training/eval runs, and removes `candle_core::with_no_grad`. | Workspace `[patch.crates-io]` forks under `patches/candle-core-0.10.2` and `patches/candle-metal-kernels-0.10.2`. |
| **Naive `.clone()` of Metal `FullKvCache` across requests without storage isolation** | On Metal, `FullKvCache` (`crates/vox-plugin-mens-candle-metal/src/model.rs:2293-2297`) mutates `k` and `v` **in-place** via `slice_set` (`model.rs:812-813`). Because `candle_core::Tensor::clone()` shares `Arc<Storage>` (`MTLBuffer`), mutating a cloned `FullKvCache` aliases the cached prefix buffer if a shorter prefix or concurrent slice overwrites `[0..prefix_len)`. | Store compact immutable prefix tensors `k_prefix = k.narrow(2, 0, prefix_len)?.contiguous()?` and `v_prefix` in the snapshot, and `slice_set` them at index `0` into a fresh or reusable per-request `FullKvCache` buffer (`~72 MB` on `27B` = `<0.2 ms` on Apple Silicon unified memory). |
| **Feeding multi-token suffix `[1, suffix_len]` over a populated KV cache without fixing the causal mask** | Both Metal (`metal/src/model.rs:784-790, 828-834`) and CUDA (`cuda/src/model.rs:357-363`) currently **hard-error** when `seq_len > 1 && cache_len > 0` because `causal_mask(seq_len)` is square `(1, 1, seq_len, seq_len)` and Metal's `sdpa(..., do_causal=true)` requires `k_seq == seq_len`. | Add an offset rectangular mask `causal_mask_with_offset(q_len, kv_len, device)` of shape `(1, 1, q_len, kv_len)` (`0.0` for `col <= (kv_len - q_len) + row`, `-inf` otherwise) and lift the `seq_len > 1` guard in both `metal/src/model.rs` and `cuda/src/model.rs`. |
| **Arbitrary non-chunk-aligned prefix split points on `qwen3_5_text` linear-attention layers** | `Qwen35LinearAttention::forward_inner` (`metal/src/model.rs:1138, 1478`) processes sequences in `DELTANET_CHUNK_SIZE = 64` blocks via `2x2` block triangular inversion (`invert_unit_lower_tri_pow2`). Splitting a `1,103`-token system prompt at `1,103` (`1103 % 64 = 15`) changes chunk boundaries relative to `pos = 0` full prefill, introducing FP32 reassociation drift across 48 linear layers. | For `uses_linear_attention()` models, snap `prefix_len = (lcp_len.min(prompt_len - 1) / 64) * 64` (e.g., `1,088` of `1,103` tokens: `98.6%` hit rate while keeping every `64`-token DeltaNet chunk boundary **100% identical** to uncached prefill and guaranteeing `suffix_len >= 1`). |
| **Training `lm_head` LoRA on tied-embedding checkpoints (`tie_word_embeddings: true`)** | Phase `550` (`CAP-27B-03`) proved that training LoRA on tied `embed_tokens` (`Qwen3.5-0.8B/2B/4B`, `FrogNano-4B`, `Qwen3Guard-0.6B`) corrupts input embeddings at `r=64` unless excluded or heavily down-scaled. | Always pass `--lora-exclude-lm-head` when `layout.tie_word_embeddings == true` (`Qwen3.5-2B`, `Qwen3.5-4B`, `FrogNano-4B`, `Qwen3Guard-0.6B`); include `lm_head` LoRA only on untied checkpoints (`Qwen3.8-27B`, `Qwen3.5-9B`, `MiMo-V2.6-Distill-Qwen-9B`) with `r=64, alpha=8` (`scale=1.0`). |
| **Mutating `checkpoint_inputs` or `reasoning_inputs` in `item_checkpoint.rs`** | Changing any input key or field order alters `hash_json` (`BLAKE3`), invalidating multi-hour `.ckpt.jsonl` generation caches on `27B`. | Add timing and cache-hit metrics strictly to `InferenceEngine`'s output JSON and eval summary headers (`eval_local.rs`, `reasoning_eval.rs`, `eval_spoke.rs`), leaving `item_checkpoint.rs` key derivation untouched. |
| **Direct vendor HTTP calls or Python/shell glue scripts** | Forbidden by `vox-code-audit` (`llm_provider_call`) and `AGENTS.md §VoxLang-First Glue Code`. | Use `vox_actor_runtime::llm` + Clavis (`vox_secrets::resolve_secret`) for teacher RFT/imputation and `.vox` scripts via `vox run` for automation. |

## Stack Patterns by Variant

**If accelerating `eval-local`, `eval-reasoning-compare`, or `eval-spoke` on hybrid `qwen3_5_text` models (`Qwen3.8-27B`, `MiMo-9B`, `FrogNano-4B`, `Qwen3.5-2B/4B/9B`):**
- Add an `Option<PrefixCacheSnapshot>` field inside `InferenceEngine` (`crates/vox-plugin-mens-candle-{metal,cuda}/src/inference.rs`) holding:
  - `token_ids: Vec<u32>` (the cached token prefix of length `prefix_len`), and
  - `layers: Vec<Qwen35LayerCache>` (for `Full` layers: compact `[1, n_kv_heads, prefix_len, head_dim]` `K`/`V` tensors; for `Linear` layers: `LinearStateCache { recurrent_state: [1, num_v_heads, head_k_dim, head_v_dim], conv_state: Option<[1, k-1, qkv_rows]> }`).
- On each `generate()` call:
  1. Compute `lcp = common_prefix_len(&snap.token_ids, &prompt_tokens)` capped at `prompt_tokens.len() - 1` (ensuring at least 1 suffix token is forwarded to produce `prompt_len - 1` logits), aligned down to a multiple of `64` (`DELTANET_CHUNK_SIZE`) when `model.uses_linear_attention()` is true.
  2. On a cache hit (`lcp == snap.token_ids.len() && lcp > 0`), materialize a fresh working `Vec<Qwen35LayerCache>` from `snap` (using `slice_set` into a fresh `FullKvCache` on Metal so `MTLBuffer` storage never aliases, and `.clone()` on `LinearStateCache` / CUDA `(Tensor, Tensor)`), set `pos = lcp`, and run `forward_cached_last_token(&prompt_tokens[lcp..], pos, &mut cache)` with the rectangular `(1, 1, suffix_len, lcp + suffix_len)` causal mask.
  3. On a cache miss where a reusable prefix exists (e.g., up to the end of `<|im_start|>system\n...<|im_end|>\n` aligned to `64` tokens, or LCP with the previous prompt when prompts are sorted lexicographically), prefill `0..prefix_cand`, snapshot `layers`, then prefill `prefix_cand..prompt_len`.
- Because `Qwen35LinearAttention::forward_inner` (`metal/src/model.rs:1358-1573`) **already** threads both `conv_state` (`causal_depthwise_conv_silu`) and `recurrent_state` across multi-token chunks (`seq_len >= 1`), only `Qwen2Attention` needs the rectangular offset causal mask (`q_len > 1 && kv_len > q_len`) to support multi-token suffix prefill.

**If evaluating dense `qwen3` spokes (`Qwen3Guard-Gen-0.6B`, `Qwen3-0.6B..32B`):**
- `model.uses_linear_attention()` is `false`, so both **prefix KV caching** (without the 64-token DeltaNet alignment constraint) AND **continuous batched decode** (`batch_decode.rs`, up to `MAX_FUSED_GEMV_BATCH = 16` in `F32` or `MAX_PADDED_GEMM_BATCH = 128` under `DecodeProtocol::Bf16`) work simultaneously.
- Ensure `vox_eval::qwen_reasoning::model_uses_no_think_user_switch` only appends `" /no_think"` in `Lane::Codegen` for `Qwen3.0` causal models—never on `qwen3_5*`, `qwen3_8*`, `MiMo`, `FrogNano`, or guardrail classification prompts.

**If wiring live model inference into `eval_spoke::run_agent_suite` (`tool-selection`, `argument-generation`, `harness-tools`, `Qwen3Guard`):**
- Reuse `reasoning_eval::with_backend(&model_dir, ...)` (`MlBackend::load_model` + `MlBackend::run_inference`) to construct a `BoxedPolicy` closure for `eval_spoke::run_agent_suite` (`crates/vox-ml-cli/src/commands/mens/eval_spoke.rs:19-94`).
- Render multi-turn messages from `vox_eval::episode::render_prompt` into ChatML (`Lane::Agent`), adapting the system prompt instruction for `qwen3_5` / `MiMo-V2.6-Distill-Qwen-9B` when testing native XML `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>` vs JSON tool calls (`vox_eval::episode::parse_tool_call` lines `417–478` already parses both).

**If wiring `Qwen/Qwen3-Embedding-0.6B` (`hub.embedder`) into `vox-search`:**
- Load `Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3` via `InferenceEngine::load` (`HfArchitecture::Qwen35`, dense `qwen3`, `lm_head_key_candidates` resolves tied `model.embed_tokens.weight` when `lm_head.weight` is absent).
- Handle `{"embed": ["..."], "dimensions": 1024}` in `InferenceEngine::generate_from_json` by calling `Qwen35Model::forward_hidden(&input_ids)` -> slicing the last non-pad token `[b, seq_len - 1, d_model]` -> applying final `rms_norm_f32(&model.norm, ...)` -> optional Matryoshka slice `..dimensions` (`32..=1024`) -> `vox_plugin_mens_candle_core::attn_math::l2norm_last_no_div`.
- Expose `/v1/embeddings` on `vox mens serve` (`axum` `0.8`, already in `vox-ml-cli`) so `vox_actor_runtime::llm::llm_embed` and `vox-search` consume real 1024-d embeddings over `VectorSpaceKey` with zero crate-graph changes.

## Version Compatibility

| Model / Component | HF Revision Pin (`mens/config/gpu-specs.yaml` / `domain-profiles.yaml`) | `vox-hf-layout` Classification & Geometry | License & Training / Serving Notes |
|-------------------|-------------------------------------------------------------------------|-------------------------------------------|------------------------------------|
| **`Qwen/Qwen3.8-27B`** | `37561816e66b5b9153b1b64c10968c18c1e6f4a0` | `HfArchitecture::Qwen35` (`Qwen3_5ForConditionalGeneration` + `text_config`), `64L` (`48` linear + `16` full), `hidden=5120`, `head_dim=256`, `rope=64` (`0.25`), `vocab=248320`, `zero_centered_rmsnorm=true`, `tie_word_embeddings=false` | `apache-2.0`. Primary `vox-lang` workstation hub (`73,503 MiB` measured Metal peak). Untied `lm_head.weight` safe for LoRA (`r=64, alpha=8, lr=2.0e-5, seq=2048`). |
| **`Qwen/Qwen3.5-9B`** | `c202236235762e1c871ad0ccb60c8ee5ba337b9a` | `HfArchitecture::Qwen35` (VLM + `text_config`), `32L` (`24` linear + `8` full), `hidden=4096`, `vocab=248320`, `zero_centered_rmsnorm=true`, `tie_word_embeddings=false` | `apache-2.0`. `33,648 MiB` measured Metal peak at `seq=1024`; untied `lm_head.weight`; `user_no_think_switch=false`. |
| **`XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`** | `1f09ddcc1a0ea45751ae0dfe2af20d533168c46f` | `HfArchitecture::Qwen35` (`qwen3_5` / `Qwen3.5-9B` geometry; `inference.rs:558-565` auto-falls back between `model.language_model.layers` and `model.layers`), `zero_centered_rmsnorm=true`, `tie_word_embeddings=false` | **`mit` (`attribution_required: true`)**. Drop-in 9B `tool-selection` / `argument-generation` / `harness-tools` spoke; emits compact `<think></think>` + XML `<tool_call>`. |
| **`Qwen/Qwen3.5-4B`** | `851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a` | `HfArchitecture::Qwen35` (VLM + `text_config`), `32L`, `vocab=248320`, `zero_centered_rmsnorm=true`, **`tie_word_embeddings=true`** | `apache-2.0`. `33,090 MiB` measured Metal peak; **requires `--lora-exclude-lm-head`** due to tied `248,320` embedding matrix. |
| **`microsoft/FrogNano-4B-2609`** | `1844d06083df631f634e417938b3b8feda5f9f48` | `HfArchitecture::Qwen35` (`Qwen3.5-4B` TaskPilot RL derivative; flat/nested namespace auto-resolved by `inference.rs:558-565`), `zero_centered_rmsnorm=true`, **`tie_word_embeddings=true`** | `apache-2.0`. Drop-in 4B CLI/SWE tool-loop spoke; **requires `--lora-exclude-lm-head`** when fine-tuning. |
| **`Qwen/Qwen3.5-2B`** | `15852e8c16360a2fea060d615a32b45270f8a8fc` | `HfArchitecture::Qwen35` (VLM + `text_config`), `24L`, `hidden=2048`, `vocab=248320`, `zero_centered_rmsnorm=true`, **`tie_word_embeddings=true`** | `apache-2.0`. Recommended Tier-1 fast canary (`18,740 MiB` Metal peak) replacing `0.8B`; **requires `--lora-exclude-lm-head`**. |
| **`Qwen/Qwen3Guard-Gen-0.6B`** | `fada3b2f655b89601929198343c94cd2f64d93cc` | `HfArchitecture::Qwen35` (dense `qwen3`, `Qwen3ForCausalLM`), `28L` (all `full_attention`, `q_norm`+`k_norm`), `namespace="model.layers"`, `vocab=151936`, `zero_centered_rmsnorm=false`, `tie_word_embeddings=true` | `apache-2.0`. Pre-tool safety / effort / loop-judge spoke; supports `batch_decode` (`uses_linear_attention() == false`). |
| **`Qwen/Qwen3-Embedding-0.6B`** | `97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3` | `HfArchitecture::Qwen35` (dense `qwen3` causal bi-encoder), `28L` (all `full_attention`, `q_norm`+`k_norm`), `hidden=1024`, `zero_centered_rmsnorm=false`, `tie_word_embeddings=true` | `apache-2.0`. Retrieval-only (`hub.embedder`); uses causal attention + **last-token pooling** after `model.norm` + L2 normalization (`32..1024` MRL dims). |

## Sources

- `docs/src/architecture/mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md` — Post-Phase `550` empirical baseline, 3-axis `backend`/`spoke`/`data_slice` taxonomy, timing schema, and gated `$50` imputation rules (HIGH confidence)
- `docs/src/architecture/mens-model-selection-nov-2026-research-2026-11-13.md` — Verified HF commit SHAs, licenses, benchmark tables, and `A1`–`A8` Candle parity audit (HIGH confidence)
- `crates/vox-hf-layout/src/lib.rs` (`lines 12–594, 706–1403`) — `HfTransformerLayout`, `uses_zero_centered_rmsnorm`, `effective_rope_dim`, VLM `text_config` extraction, and fail-closed MoE rejection (HIGH confidence)
- `crates/vox-plugin-mens-candle-metal/src/{inference.rs, model.rs, batch_decode.rs, backend.rs}` — Exact `FullKvCache` (`slice_set`), `LinearStateCache` (`recurrent_state` + `conv_state`, `DELTANET_CHUNK_SIZE = 64`), `empty_cache()` per-item reset (`inference.rs:945`), multi-token populated-cache guard (`model.rs:784, 829`), and `batch_decode.rs:150` linear-attention bail (HIGH confidence)
- `crates/vox-plugin-mens-candle-cuda/src/{inference.rs, model.rs, backend.rs}` — CUDA `(Tensor, Tensor)` KV tuple cache, `LinearStateCache`, per-item `empty_cache()` (`inference.rs:612`), and multi-token populated-cache guard (`model.rs:357`) (HIGH confidence)
- `crates/vox-plugin-api/src/extensions/ml_backend.rs` — `MlBackend` `#[sabi_trait]` (`ML_BACKEND_REVISION = 4`) JSON wire contract (HIGH confidence)
- `crates/vox-eval/src/episode.rs` (`lines 295–552`) & `crates/vox-ml-cli/src/commands/mens/{eval_spoke.rs, eval_local.rs, reasoning_eval.rs, item_checkpoint.rs}` — Dual JSON/XML `<tool_call>` parser, `run_agent_suite` policy seam, and `.ckpt.jsonl` BLAKE3 cache-key invariants (HIGH confidence)
- `Cargo.toml`, `mens/config/gpu-specs.yaml`, `mens/config/domain-profiles.yaml`, `mens/config/eval-gates-ladder.yaml` — Workspace crate versions, `[patch.crates-io]` forks, pinned HF model SHAs, and sequential gate parameters (HIGH confidence)

---
*Stack research for: Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97` — Multi-Spoke QLoRA Training, Live Spoke Gates & Hybrid Prefix-KV Eval Acceleration)*
*Researched: 2026-11-30*
