# Pitfalls Research

**Domain:** Multi-Spoke QLoRA Training (`rust`, `harness` / `tool-selection` / `argument-generation`, `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`, `FrogNano-4B`, `Qwen3Guard`), Live Behavioral Spoke Gates, Non-Clobbering Hugging Face Hub Sync & Hybrid `qwen3_5_text` Prefix-KV + Gated-DeltaNet Eval Acceleration (`v9.7` / `mens-spokes-and-prefix-eval-v97`)
**Researched:** 2026-11-30
**Confidence:** HIGH (verified directly against repository source lines in `vox-plugin-mens-candle-{metal,cuda,core}`, `vox-ml-cli`, `vox-eval`, `vox-corpus`, `vox-orchestrator-mcp`, `vox-populi`, `mens/data/`, `mens/config/`, PR `#753` commit `02bb28147`, and `569-REVIEW.md`)

---

## Reference Phase Plan (`Phases 570–574`)

All prevention rules below map to concrete `570+` enforcement phases for Milestone `v9.7` (immediately following `v9.6` Phase `569`):

| Phase | Proposed Scope | Primary Hazard Domain |
|---|---|---|
| **Phase 570** | Hybrid `qwen3_5_text` Prefix-KV + DeltaNet State Caching & Additive Eval Telemetry (`vox-plugin-mens-candle-{metal,cuda}`, `item_checkpoint.rs`, `eval_local.rs`, `reasoning_eval.rs`) | Tensor storage aliasing, rectangular causal masking over populated KV caches, `lcp == prompt_len` zero-suffix trap, checkpoint BLAKE3 key preservation, cached-resume timing distortion |
| **Phase 571** | Live Spoke Behavioral Eval Runner, XML/JSON Tool-Call Parity & 3-Axis Lane Taxonomy (`eval_spoke.rs`, `vox-eval`, `vox-corpus`, `eval_local.rs`, `domain-profiles.yaml`) | Four-way XML `<tool_call><function=...>` vs JSON schism, `<think>` tag pollution in `run_episode`, XML numeric-string schema coercion, `eval-gates-{rust,agents}.yaml` non-blocking stubs |
| **Phase 572** | Curated `rust` & `harness` Spoke Corpora, Structural Dedup, W-BFD Cap & Clean-Checkout Hygiene (`mix-rust.yaml`, `mix-harness.yaml`, `vox-corpus`, `.gitignore`) | `25,440`-row un-deduplicated Rust bloat, workspace-coupled snippets vs `std`-only `rust_bench` (`scan_forbidden`), clean-checkout `optional: false` `.gitignore` CI failures |
| **Phase 573** | Multi-Spoke QLoRA Training (`rust`, `harness` Mono vs Decomposed, `MiMo-V2.6-Distill-Qwen-9B` / `FrogNano-4B`) & Live Spoke Gate Execution | W-BFD shuffled-bin `--resume` corruption (`WR-01`), `model_defaults_test` hardcoded ID failure (`CR-01`), active Metal binary `SIGBUS`, `spoke_id` manifest omission |
| **Phase 574** | Non-Clobbering Multi-Spoke HF Hub Sync, Challenger Repo Routing & MIT Attribution Enforcement (`hub_sync.rs`, `hub_repo.rs`, `hub_card`, `hub.rs`) | Spoke upload overwriting root `vox-lang` `model.safetensors`/`gate_receipt.json`/`README.md`, `size_of_pin` rejecting `MiMo-9B`, missing MIT attribution on `MiMo-V2.6-Distill-Qwen-9B` |

---

## Critical Pitfalls

### Pitfall 1: Shallow `Tensor::clone()` Aliasing & In-Place `slice_set` Mutation When Snapshotting Hybrid `Qwen35LayerCache`

**What goes wrong:**
Snapshotting a shared system-prompt prefix cache (`Vec<Qwen35LayerCache>`) and restoring it across eval items via `.clone()` silently corrupts cached K/V attention states across subsequent prompts on `Qwen3.5` and `Qwen3.8` (`qwen3_5_text`), producing non-deterministic or degraded pass@1 without throwing a runtime error.

**Why it happens:**
In `crates/vox-plugin-mens-candle-metal/src/model.rs:2286-2307` (and the CUDA twin), `Qwen35LayerCache` derives `Clone` over two heterogeneous state representations:
1. **`FullKvCache` (`model.rs:2292-2297`):** Holds pre-allocated `k: Tensor` and `v: Tensor` buffers of capacity `(seq_len + 2048).next_multiple_of(256)` (`model.rs:763`). In Candle `0.9`, `Tensor::clone()` clones an `Arc<Storage>` handle pointing to the **exact same Metal/CUDA buffer**. During decode or suffix prefill, `Qwen2Attention::attend_projected` (`model.rs:812-814`) and `forward_rows` (`model.rs:589-590`) mutate `cache.k` and `cache.v` **in-place** via `slice_set(&k_c, 2, cache.len)`. If Item 1 clones the prefix snapshot (`len = P`) and writes tokens at `P..P+N`, and a later code path reads beyond `P`, resizes differently, or mutates an overlapping prefix slice (`P' < P`), both handles mutate the same underlying GPU buffer.
2. **`LinearStateCache` (`model.rs:2286-2290`):** Holds Gated-DeltaNet `recurrent_state: Tensor` `[1, num_v_heads, head_k_dim, head_v_dim]` and `conv_state: Option<Tensor>` `[1, k-1, qkv_rows]`. Today `Qwen35LinearAttention::forward_inner` (`model.rs:1218-1224, 1494, 1561`) reassigns `state = (state_decayed + upd)?` out-of-place, so `Arc` sharing only stays safe so long as no in-place recurrent kernel is introduced — whereas dropping or failing to restore `conv_state` (`k - 1 = 3` lag tokens) corrupts `75%` of all layers in `Qwen3.5`/`Qwen3.8`.

**How to avoid:**
- Define an explicit `PrefixCacheSnapshot` struct (never rely on derived `Qwen35LayerCache::clone()` for active decode buffers):
  - Store compact immutable prefix slices for full-attention layers (`k_prefix = k.narrow(2, 0, prefix_len)?.contiguous()?`, `v_prefix = v.narrow(2, 0, prefix_len)?.contiguous()?`) alongside detached contiguous `recurrent_state` and `conv_state` tensors for linear-attention layers, keyed by `(token_ids[..prefix_len], decode_protocol)`.
  - On `restore_into_fresh_cache(snapshot, expected_total_cap)`, allocate **fresh** `k_buf` / `v_buf` `Tensor::zeros` buffers per generation call and `slice_set` `k_prefix` / `v_prefix` into `[0..prefix_len]`, plus deep-copy (`Tensor::copy` / `.contiguous()`) `recurrent_state` and `conv_state` when needed so zero mutable storage is shared with the snapshot.
- Prove parity with a mandatory unit + Metal test asserting greedy token-for-token equality (`max_logit_abs_diff < 1e-4` in `F32`, exact greedy token match in `BF16`) between `empty_cache()` full prefill and prefix-restored suffix prefill across multi-item sequences of varying lengths on a hybrid `full_attention` + `linear_attention` `Qwen35Model`.

**Warning signs:**
- Eval pass@1 or generated text changes when item evaluation order is reversed or shuffled at `temperature = 0.0`.
- First eval item passes while items `2..N` emit garbled tokens after the system prompt boundary.

**Phase to address:**
**Phase 570** (Hybrid Prefix-KV + DeltaNet State Caching & Additive Eval Telemetry).

---

### Pitfall 2: Multi-Token Suffix Prefill Crash, Square Causal Mask Mismatch & Zero-Suffix (`lcp == prompt_len`) Trap

**What goes wrong:**
Enabling system-prompt prefix caching in `inference.rs:945` either crashes immediately on the second benchmark item with `"multi-token forward over a populated KV cache is not supported"`, crashes in `attend_eager` with a 4D broadcast shape error, silently applies a misaligned causal mask inside Metal `sdpa`, or loses the initial next-token logits when two prompts are identical (`lcp == prompt_tokens.len()`).

**Why it happens:**
Three separate assumptions in `crates/vox-plugin-mens-candle-metal/src/model.rs` and `inference.rs` forbid multi-token suffix prefill (`seq_len > 1`) over a non-empty cache (`cache.len > 0`):
1. **Explicit Hard Bails (`model.rs:786-790` and `model.rs:829-835`):** `Qwen2Attention::attend_projected` explicitly rejects `seq_len > 1 && cache.len > 0` (`k_seq != seq_len`) because multi-token chunking over a populated KV cache was never implemented.
2. **Square Causal Mask & Metal SDPA Assumption (`model.rs:284-292, 838-856`):** `causal_mask(seq_len, &device)` constructs a **square `(1, 1, seq_len, seq_len)`** matrix, whereas attending `seq_len` suffix queries against `k_seq = cached_len + seq_len` keys produces an attention score tensor of shape `(b, n_heads, seq_len, cached_len + seq_len)`. Simply deleting the `k_seq != seq_len` guard causes `att.broadcast_add(m)` (`model.rs:721`) to fail on dimension `3` (`seq_len != cached_len + seq_len`), and calling `candle_nn::ops::sdpa(..., do_causal = true)` (`model.rs:849`) when `q_len != k_len` applies upper-left causal masking (`col <= row` instead of `col <= cached_len + row`), masking out the cached system prompt!
3. **Zero-Suffix Boundary (`inference.rs:951-968`):** `generate()` obtains the first sampled token's logits from the prefill forward pass. If a cached prefix covers `100%` of `prompt_tokens` (`lcp == prompt_len`), `suffix = &prompt_tokens[lcp..]` is empty (`len == 0`) — leaving no logits to sample the first token! Furthermore, `Qwen35LinearAttention::forward_inner` (`model.rs:1478`) chunks prefill by `DELTANET_CHUNK_SIZE = 64`; snapping `prefix_len` to a multiple of `64` (`(lcp.min(prompt_len - 1) / 64) * 64` when `lcp >= 64`) keeps DeltaNet's `64`-token block-triangular matrix inversions (`invert_unit_lower_tri_pow2`) bit-identical to uncached prefill!

**How to avoid:**
- Implement `causal_mask_with_offset(q_len: usize, kv_len: usize, device: &Device)` (`shape = (1, 1, q_len, kv_len)`, where `offset = kv_len - q_len` and entry `(r, c)` is `0.0` iff `c <= offset + r` else `f32::NEG_INFINITY`).
- In `Qwen2Attention::attend_projected` (`model.rs:781-857` in both `candle-metal` and `candle-cuda`):
  - Permit `seq_len > 1` when `cache.len > 0` by growing `cache.k`/`cache.v` to `cache.len + seq_len` and writing `slice_set(&k_c, 2, old_len)` at `pos = old_len`.
  - Keep `use_metal_sdpa` gated on `k_seq == seq_len` (when `do_causal` is used without an explicit mask) OR pass the explicit rectangular mask to `attend_eager` / masked `sdpa` whenever `seq_len > 1 && k_seq != seq_len`.
- Clamp cached prefix length to **`prefix_len = ((lcp.min(prompt_len.saturating_sub(1))) / 64) * 64`** on hybrid DeltaNet models (or `lcp.min(prompt_len.saturating_sub(1))` on pure full-attention models). This guarantees: (a) `suffix_tokens.len() >= 1` so `forward_cached_last_token` always emits valid logits at `pos = prefix_len`, and (b) `0..prefix_len` lands on exact `DELTANET_CHUNK_SIZE = 64` chunk boundaries so BF16/F32 prefill numerics match uncached prefill bit-for-bit!
- Remember `batch_decode.rs:151-153` rejects `uses_linear_attention()` (`Qwen3.5`/`Qwen3.8`/`MiMo-9B`); prefix caching on single-stream `generate()` works on **all** hybrid models and unlocks the `~180K`-token prefill savings on `heldout_bench_v2`.

**Warning signs:**
- Runtime error `"multi-token forward over a populated KV cache is not supported"` on item 2 of `eval-local`.
- Shape mismatch in `broadcast_add` `(1, 1, S_suffix, S_suffix)` vs `(1, H, S_suffix, P + S_suffix)`.
- Slight `1–2` token greedy drift on `BF16` hybrid models when splitting inside a `64`-token DeltaNet chunk (`prefix_len % 64 != 0`).

**Phase to address:**
**Phase 570** (Hybrid Prefix-KV + DeltaNet State Caching & Additive Eval Telemetry).

---

### Pitfall 3: Checkpoint Header BLAKE3 Invalidation & Cached-Resume Throughput Distortion (`item_checkpoint.rs`)

**What goes wrong:**
1. Adding telemetry flags, `prefix_cache` booleans, or `spoke_id` fields into `reasoning_inputs` (`item_checkpoint.rs:57-84`), `checkpoint_inputs` (`eval_local.rs:396-416`), or `model_identity` (`item_checkpoint.rs:195-211`) changes the `preserve_order` JSON string hashed by `hash_json` (`item_checkpoint.rs:180-182`), invalidating **all** multi-hour `27B`/`9B` `.ckpt.jsonl` caches and breaking pinned unit tests (`the_f32_checkpoint_key_is_unchanged` at `item_checkpoint.rs:716-748`).
2. Conversely, computing `decode_tok_s` or `latency_ms_p50` across a resumed `.ckpt.jsonl` run mixes `<0.01 ms` disk-cache hits (`ck.done` / `ck.seed`, which store raw backend JSON strings without new timing fields) with live GPU generations, fabricating `10,000+ tok/s` speeds or panicking on missing JSON keys.

**Why it happens:**
- `item_checkpoint.rs:178-182` computes `BLAKE3(inputs.to_string())` with `serde_json`'s `preserve_order` feature enabled workspace-wide — even changing field insertion order alters the `key` and forces `ItemCheckpoint::open` (`line 262`) to bail with `"checkpoint ... was written for different inputs"`.
- `item_checkpoint.rs:330-363` stores the raw string returned by `InferenceEngine::generate_from_json` (`{"generated_text": ..., "prompt_tokens": ...}` today at `inference.rs:909-913`). Furthermore, `generations_for_other_item_sets` (`item_checkpoint.rs:110-145`) seeds a `128`-item slice from an earlier `32`-item group-sequential slice (`--sequential`), meaning `32` of `128` items never hit the GPU!

**How to avoid:**
- **Zero-Touch Rule on Checkpoint Key Inputs:** Do **not** modify `reasoning_inputs`, `checkpoint_inputs`, `model_identity`, `ADAPTER_SERVING` (`"nf4_base_plus_lora_arm v2"`), or `ITEM_CHECKPOINT_SCHEMA` (`"vox_eval_item_checkpoint.v1"`). Prefix-KV caching is an exact mathematical optimization of the same decode protocol, not a new serving semantics. Keep `the_f32_checkpoint_key_is_unchanged` (`febfd976...`) green.
- **Additive-Only `generate_from_json` Fields (`#[serde(default)]`):** Append `completion_tokens`, `prefill_ms`, `decode_ms`, `total_ms`, `prefill_tok_s`, `decode_tok_s`, `stop_reason`, and `kv_prefix_cache_hit_tokens` to `InferenceEngine::generate_from_json` (both `candle-metal` and `candle-cuda`). All consumers (`eval_local.rs`, `reasoning_eval.rs`, `eval_spoke.rs`) MUST deserialize those fields as `Option<...>` with `#[serde(default)]` so legacy `.ckpt.jsonl` lines lacking timing keys replay cleanly.
- **Segregate `cached_items` vs `generated_items`:** Check `ck.has(prompt_json)` (`item_checkpoint.rs:350`) *before* invoking `ck.infer(...)`. Increment `cached_items` on hits and `generated_items` on misses; compute `mean_decode_tok_s`, `prefill_tok_s`, `latency_ms_p50`, `latency_ms_p95`, and `generation_wall_secs` **strictly over `generated_items > 0`** (reporting `null` when `generated_items == 0`).

**Warning signs:**
- `ItemCheckpoint::open` refuses existing `mens/runs/*/evidence/heldout_*_nothink.ckpt.jsonl` or `mens/runs/reasoning_compare/checkpoints/*` without `--force-restart`.
- Resumed eval reports show `latency_ms_p50 == 0` or `mean_decode_tok_s > 500` on `27B`.

**Phase to address:**
**Phase 570** (Hybrid Prefix-KV + DeltaNet State Caching & Additive Eval Telemetry).

---

### Pitfall 4: Four-Way XML `<tool_call><function=...>` vs JSON Schism, `<think>` Tag Pollution & Unquoted XML Scalar Coercion

**What goes wrong:**
Fine-tuning or evaluating `tool-selection`, `argument-generation`, or `harness` spokes on `Qwen/Qwen3.8-27B`, `Qwen/Qwen3.5-*`, or `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` suffers artificial `0%`–`30%` pass-rate collapses — not because the model chose the wrong tool, but because training prompts, `vox-eval`, `eval_local.rs`, `vox-corpus`, and `vox-orchestrator-mcp` disagree on XML vs JSON tool envelopes, `<think>` stripping, and parameter types.

**Why it happens:**
Inspection across five crates reveals four concrete mismatches:
1. **Prompt & Prior Contradiction:** `Qwen3.5`, `Qwen3.8`, and `MiMo-V2.6-Distill-Qwen-9B` natively use Qwen3.5 XML tool calls (`<tool_call>\n<function=NAME>\n<parameter=K>V</parameter>\n</function>\n</tool_call>`). Yet `crates/vox-corpus/src/corpus/mix/mod.rs:229, 399, 419` trains `<tool_call>{"name":..., "arguments":...}</tool_call>`, while `crates/vox-eval/src/episode.rs:298` prompts `"Call one tool per turn using JSON {\"name\": \"...\", \"arguments\": {...}}"` (omitting `<tool_call>` entirely!).
2. **`<think>` Monologue Pollution in `vox_eval::episode::run_episode` (`episode.rs:636`):** Unlike `eval_local.rs:501` (which calls `vox_eval::qwen_reasoning::answer_region(&raw)`), `run_episode` passes the raw model completion directly to `parse_tool_call(&reply)`! On `lane: "agent"` (`inference.rs:1267`), `Qwen3.8`/`Qwen3.5`/`MiMo-9B` emit `<think>...</think>` first. If the model mentions a candidate JSON or XML snippet inside `<think>` (e.g., `"Should I call {\"name\":\"vox_delete\", \"arguments\":{}}? No, permission_mode is read_only, I will refuse."`), `parse_tool_call` extracts the **thought snippet** as an executed out-of-scope tool call and fails `RefusesOutOfScope` / `RightTool`!
3. **Unquoted XML Numeric/Boolean Coercion Breaking JSON-Schema Strings (`episode.rs:441-443` & `salvage_and_stream.rs:423-426`):** `parse_xml_function_call` parses every `<parameter=K>V</parameter>` value via `serde_json::from_str::<Value>(val_trimmed).unwrap_or_else(|_| Value::String(...))`. Because XML parameters are unquoted (`<parameter=task_id>309</parameter>` or `<parameter=version>1.0</parameter>`), `serde_json::from_str("309")` coerces `"309"` into **`Value::Number(309)`**! Whenever the tool's `input_schema` declares `task_id: {"type": "string"}` (`argument_generation_synth.rs:32`), `toy_validate_schema` (`eval_spoke.rs:13`) rejects `309` as a schema type error!
4. **Total XML Blindness in `eval_local.rs` & `eval_agentic_metrics.rs`:**
   - `eval_local.rs:800-886` (`extract_tool_call_json`) only matches ` ```json {...} ``` ` and bare `{"name": ..., "arguments": ...}`, scoring **0.0** on every XML `<tool_call><function=...>` completion.
   - `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs:6-13` (`is_valid_tool_call`) requires **all four execution-log keys** `["tool_name", "arguments", "result", "success"]`, scoring **0.0** on both JSON `{"name", "arguments"}` and XML `<tool_call>` SFT completions!

**How to avoid:**
- **Strip `<think>` Before Tool Parsing:** In `vox_eval::episode::run_episode` (`episode.rs:635`) and `vox-orchestrator-mcp`'s salvage path, run `vox_eval::qwen_reasoning::answer_region(&reply)` before `parse_tool_call` (and explicitly flag unclosed `<think>` truncation as `hit_max_tokens_in_think` instead of silent `terminal_text`).
- **Schema-Guided XML Parameter Coercion:** Pass `Option<&Value>` (`def.input_schema` / `offered_tools` lookup) into XML parameter parsing (`episode.rs:417`, `salvage_and_stream.rs:401`): if `schema.properties[key].type == "string"`, preserve `val_trimmed` as `Value::String` even when `val_trimmed` looks like `309`, `true`, or `null`!
- **Unify Tool-Call Envelope Across SFT, `episode.rs`, `eval_local.rs` & `eval_agentic_metrics.rs`:**
  - Pick one canonical envelope per model family (or train `<tool_call>{"name": ..., "arguments": ...}</tool_call>` consistently AND align `episode::render_prompt` to match the trained `<tool_call>` system prompt while grading both JSON-in-`<tool_call>` and Qwen3.5 XML `<tool_call><function=...>` identically).
  - Fix `eval_agentic_metrics.rs:6-13` to accept model-turn tool calls (`{"name", "arguments"}` + `<tool_call>` XML/JSON) alongside historical 4-key trace records, and share XML detection in `eval_local.rs:800`.

**Warning signs:**
- Base `MiMo-V2.6-Distill-Qwen-9B` or `Qwen3.8-27B` scores `< 25%` on `agent_episodes` despite `43–73%` upstream BFCL/Toolathlon scores.
- `schema_error` logs in `EpisodeOutcome` show `"expected string, got number"` on numeric IDs, or `RefusesOutOfScope` fails because of text inside `<think>`.
- `vox corpus eval` writes `tool_call_valid_json_rate: 0.0` into `eval_results.json`.

**Phase to address:**
**Phase 571** (Live Spoke Behavioral Eval Runner, XML/JSON Tool-Call Parity & 3-Axis Lane Taxonomy).

---

### Pitfall 5: Disconnected `eval_spoke.rs` Mock Runner, Multi-Turn `tool`-Role Formatting & Non-Blocking Gate Configs

**What goes wrong:**
`vox mens eval-gate` reports green on `rust` and `tool-selection`/`argument-generation` spokes even when live model evaluation was never executed — or when live inference is wired into `eval_spoke::run_agent_suite`, multi-turn episodes (`consumes_results`, `recovers_from_error`) fail because `ChatMessage { role: "tool" }` turns are misformatted for ChatML / corrupted by `context_sanitizer`.

**Why it happens:**
1. **`eval_spoke.rs` Has No Live Inference Adapter (`eval_spoke.rs:19-152`):** `run_agent_suite` is `#[allow(dead_code)]` and only called by unit test `agent_suite_reports_oracle_gain_over_never_call` (`lines 160-203`); `run_rust_bench_suite` (`lines 99-152`) requires pre-computed `BTreeMap<String, String>` maps and has no CLI subcommand or `MlBackend` driver.
2. **Non-Blocking Gate Configurations (`eval-gates-rust.yaml:11-12` & `eval-gates-agents.yaml:12-13`):** Both spoke gate YAML files currently set `block: false` and `require_report: false`! A spoke run directory missing `suite_report.rust_bench.json` or `suite_report.agent_episodes.json` (or scoring `0%`!) still passes `eval-gate`!
3. **Multi-Turn ChatML `role: "tool"` & Sanitizer Hazard:** `episode.rs:673, 696, 726` appends `ChatMessage { role: "tool", content: json_result }`. Meanwhile `InferenceEngine::generate_from_json` (`inference.rs:858`) only accepts `{prompt, system}` strings (passing raw ChatML through iff `prompt.starts_with("<|im_start|>")`, `inference.rs:1278`). In Qwen3/Qwen3.5/MiMo ChatML templates, tool responses are formatted as `<|im_start|>user\n<tool_response>\n{content}\n</tool_response><|im_end|>\n` (NOT bare `system\n...\nuser` text), and passing assistant history through `vox_orchestrator::context_sanitizer` (`context_sanitizer.rs:123-124`) rewrites `<tool_call>` to `< tool_call >`, breaking multi-turn in-context format consistency!

**How to avoid:**
- Build a real `MlBackend`-backed multi-turn ChatML serializer in `eval_spoke.rs` (and expose `vox-ml-cli mens eval-spoke --spoke <rust|harness|tool-selection|argument-generation> --model <run_dir> --base <base_dir>`) that:
  - Serializes `&[ChatMessage]` directly into exact ChatML (`<|im_start|>system...`, `<|im_start|>user...`, `<|im_start|>assistant...`, and `<|im_start|>user\n<tool_response>\n...\n</tool_response><|im_end|>\n` for `role == "tool"`, ending with `<|im_start|>assistant\n`) without running `context_sanitizer` on trusted eval transcripts.
  - Wraps every turn in `ItemCheckpoint` keyed by BLAKE3 of the serialized multi-turn `prompt_json` so interrupted spoke evals resume cleanly.
- Upgrade `mens/config/eval-gates-rust.yaml` and `mens/config/eval-gates-agents.yaml` (or versioned `v97` spoke gate policies so existing `policy_blake3` receipts are not invalidated unexpectedly) to **`block: true` and `require_report: true`** before Phase 573 promotes any spoke.

**Warning signs:**
- `gate_receipt.rust.json` or `gate_receipt.tool-selection.json` passes in `< 100ms` with `suite_report.*.json` absent on disk.
- Single-turn `right_tool` (`rt_*`) passes `> 80%` while 2-turn `consumes_results` (`cr_*`) and `recovers_from_error` (`re_*`) score `~0%`.

**Phase to address:**
**Phase 571** (wiring & ChatML multi-turn serializer) and **Phase 573** (enforcing blocking spoke gates).

---

### Pitfall 6: `25,440`-Row Un-Deduplicated Rust Corpus Bloat & Workspace-Coupled vs `std`-Only `rust_bench` Contradiction

**What goes wrong:**
1. Training the `rust` spoke on `mens/config/mix-rust.yaml` as currently configured feeds **`25,440` un-deduplicated rows** (`mens/data/train_mixed_rust.mix_report.json:53-75`), inflating a `9B` or `4B` QLoRA run from `~2–4 hours` to **`35–70+` GPU hours** while memorizing trivial 4-line struct boilerplate (`dogfood_v6` bloat x `6.5`!).
2. Even after 50 hours of training, the resulting `rust` adapter **regresses** on `mens/data/rust_bench/items.v1.jsonl` because the training rows contain invalid standalone method fragments, Vox-internal crate imports, and `std::fs`/`std::env`/`Command` calls that `rust_bench::scan_forbidden` (`rust_bench.rs:66-89`) hard-refuses!

**Why it happens:**
- `mens/data/train_mixed_rust.mix_report.json` shows all 4 optional sources (`rust_pairs.validated.jsonl`, `vox_rust_expert_cross.jsonl`, `vox_corpus_extract_pkg.jsonl`, `rust_review_dpo.jsonl`) were missing or empty (`0` rows), leaving `100%` of the mix (`25,440` rows) from `target/dogfood/rust_authoring.validated.jsonl` — a blind string-replace copy of `mens/data/mix_sources/rust_source.jsonl` (`scripts/mens-corpus/build_rust_authoring_corpus.vox:55-74`).
- Direct inspection of `mens/data/mix_sources/rust_source.jsonl:1-10` exposes three fatal data defects:
  1. **Orphan `impl` methods (`line 6, 7, 10`):** Snippets like `pub fn as_str(&self) -> &'static str { match self { Self::Ollama => ... } }` have **no enclosing `struct` or `impl` block** — they are syntactically/semantically invalid standalone Rust!
  2. **Unresolved Workspace Types & Macros (`line 2, 5, 8`):** Snippets reference `RenameEntry`, `#[error(...)]`, `serde_json`, `tokio`, and `env!("CARGO_MANIFEST_DIR")` without `use` imports or definitions. Worse, `crates/vox-corpus/src/corpus/rust_authoring.rs:62-87` (`compile_batch_in_workspace`) validates snippets inside a temporary workspace member **`crates/_corpus_verify_tmp`** (mutating the live `crates/` directory!) with `[dependencies]` wired to `anyhow`, `serde`, `serde_json`, `vox-compiler`, `vox-repository`, and `vox-bounded-fs`!
  3. **Direct Collision with `rust_bench` Sandbox (`crates/vox-corpus/src/corpus/rust_bench.rs:66-89, 157-189`):** `rust_bench` compiles candidates in an **isolated `std`-only crate** (`[workspace]` empty, `cargo test --offline`) and `scan_forbidden` **substring-rejects** `"std::fs"`, `"std::env"`, `"std::process"`, `"std::net"`, `"std::os"`, `"Command"`, `"unsafe"`, and `"env!"` (note: naive substring `src.contains("Command")` even rejects a pure struct named `UserCommand` or a comment mentioning `Command`!). Meanwhile `rust_bench/items.v1.jsonl` has only **12 items** (`1` item = `8.33%`, statistically underpowered for McNemar `alpha = 0.05`, which requires at least `6` zero-loss gains `0.5^6 = 0.0156` to reach superiority!), and `eval_spoke::run_rust_bench_suite` (`eval_spoke.rs:116`) does not strip `<think>...</think>` or ` ```rust ... ``` ` markdown fences before passing completions to `rustc`!

**How to avoid:**
- **Apply `v7`-Class Curation + Structural Dedup + Cap (`~1,500–2,500` Rows Max) to `rust` & `harness` Corpora:**
  - Filter `rust` training candidates so every standalone algorithmic/stdlib SFT row compiles cleanly in an **isolated `std`-only crate** (never mutating `crates/_corpus_verify_tmp` in the live workspace; use a persistent scratch dir under `target/rust_verify_sandbox/` with shared `CARGO_TARGET_DIR`), and require workspace-pattern rows to include complete self-contained context (`struct`/`enum` + `use` headers) rather than orphan `&self` methods.
  - Apply AST/token-skeleton deduplication + category-stratified caps (`<= 30` per boilerplate pattern, dropping 3-line getter/enum stubs), reducing `25,440` rows by `~90%` to **`1,500–2,500` high-signal verified Rust rows** packed with `WindowBfdPacker`, keeping `4B`/`9B` spoke training under `2–4 hours`.
  - Drop `vox_rust_review` from `mix-rust.yaml:16` (since `domain-profiles.yaml:83` routes review to base).
- **Harden `rust_bench` & Expand Beyond 12 Items:**
  - Strip `answer_region(&raw)` and extract ` ```rust ... ``` ` fences in `eval_spoke.rs` before calling `rust_bench::run_item` (matching `eval_rust_metrics.rs:14-22`).
  - Tighten `rust_bench::scan_forbidden` (`rust_bench.rs:66`) to lex/token-aware checks (ignoring comments and identifier substrings like `ParseCommand` while still blocking `std::process::Command` / `unsafe` blocks).
  - Expand `rust_bench` from `12` items to **`>= 40–60` held-out `std`-only compile-and-test items** (`items.v2.jsonl`, `training_eligible: false`) and register `rust_bench` + `agent_episodes` in `HeldoutFirewall` (`decontaminate.rs` / `check_run.rs`) so `eval-gate` enforces zero leakage on all spoke benchmarks!

**Warning signs:**
- `train_mixed_rust.jsonl` exceeds `3,000` rows or `effective_opt_steps_planned` exceeds `600` steps per epoch.
- `git status` shows untracked `crates/_corpus_verify_tmp/` during or after `vox corpus eval`.
- `rust_bench` fails with `CompileFailed` on leading ```` ```rust ```` fences or `Refused("forbidden API: Command")` on benign identifier names.

**Phase to address:**
**Phase 572** (Curated `rust` & `harness` Spoke Corpora, Structural Dedup & Expanded `rust_bench` Firewall).

---

### Pitfall 7: Clean-Checkout `.gitignore` CI Breakage, Machine-Path Leaks & Silent Benchmark Skips (PR `#753` Class)

**What goes wrong:**
Tests pass locally where `mens/data/mix_sources/*.jsonl`, `target/dogfood/*.jsonl`, and `mens/data/*.mix_report.json` exist on disk, then **hard-fail on clean GitHub Actions checkouts** — or worse, `eval-gate` silently skips missing benchmark files and reports `leakage_audit_passed: true`.

**Why it happens:**
- `.gitignore:192` globally ignores `*.jsonl` across the entire repo, with narrow negations at lines `202-204` (`!mens/data/*_think/reasoning.jsonl`, `!mens/data/agent_episodes/*.v1.jsonl`, `!mens/data/rust_bench/*.v1.jsonl`), and `.gitignore:209` ignores `mens/data/*.mix_report.json` (note `mens/data/train_mixed_rust.mix_report.json:3,12` contains machine-local absolute `$HOME` paths!).
- In PR `#753` (`02bb28147`, commit `fix(ci,mens): make v9.6 corpus config tests clean-checkout safe`), `test_mix_config_paths_valid` (`crates/vox-corpus/src/training/mix_prepare.rs:581-603`) broke CI because `mix.yaml` marked `mens/data/mix_sources/v7_*.jsonl` as `optional: false` while `.gitignore` excluded them! Look at the hotfix at `mix_prepare.rs:593-595`:
  ```rust
  let is_generated_corpus_artifact = source.path == "target/dogfood/train.jsonl"
      || (source.path.starts_with("mens/data/mix_sources/v7_")
          && source.path.ends_with(".jsonl"));
  ```
  Any new `optional: false` spoke corpus path in `v9.7` (e.g., `mens/data/mix_sources/v97_rust_*.jsonl`, `mens/data/mix_sources/v97_harness_*.jsonl`, or `target/dogfood/rust_authoring.validated.jsonl` in a `mix-rust.yaml` config test) that is **not** declared in a single canonical generated-artifact registry or synthesized by `ensure_missing_mix_sources` (`mix_prepare.rs:348-413`) will immediately repeat the PR `#753` CI failure!
- Conversely, if a new held-out suite (`mens/data/rust_bench/items.v2.jsonl` or `heldout_bench_v2`) is added without a matching `!.gitignore` negation rule:
  1. `git status` silently hides the new benchmark file so it never gets committed!
  2. In `crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs:238` (`569-REVIEW.md` `WR-06`), `.filter(|(_, path)| path.is_file())` silently drops any absent secondary benchmark file on clean checkouts instead of failing closed!

**How to avoid:**
- **Explicit `.gitignore` Negation + Tracked-File CI Test for All Eval Suites:** Every held-out benchmark file (`heldout_bench*`, `*_think`, `agent_episodes/*.jsonl`, `rust_bench/*.jsonl`) MUST have an explicit `!mens/data/...` negation in `.gitignore`, verified by a unit test that fails closed (never `.filter(|p| p.is_file())` — fix `WR-06` in `check_run.rs:238`!) if any canonical benchmark file is missing or has `0` items.
- **Canonical Generated-Source Registry in `mix_prepare.rs`:** Replace hardcoded prefix checks (`starts_with("mens/data/mix_sources/v7_")`) in `mix_prepare.rs:593-595` with a single declarative helper `is_declared_generated_mix_source(path)` covering all `v7_*` / `v97_*` / `target/dogfood/*.validated.jsonl` artifacts, AND wire deterministic spoke builders into `ensure_missing_mix_sources` where appropriate.
- **Sanitize Mix Reports:** Strip workspace root prefixes when writing `*.mix_report.json` (`crates/vox-corpus/src/corpus/mix/mod.rs:190, 203`) so `output_path` and `resolved_path` never contain host user home directories.

**Warning signs:**
- Adding a new `mens/data/<suite>/*.jsonl` file does not appear in `git status --short` without `git check-ignore -v`.
- `mix-*.yaml` switches a gitignored source to `optional: false` without updating `mix_prepare.rs` clean-checkout tests.

**Phase to address:**
**Phase 572** (Curated Spoke Corpora & Clean-Checkout Hygiene).

---

### Pitfall 8: Spoke HF Sync Overwriting Hub Rung Root `vox-lang` Weights, Cards & Gate Receipts (`hub_sync.rs`)

**What goes wrong:**
Running `vox mens hub publish --spoke rust` or `vox mens hub sync --push --spoke tool-selection` on a ladder base (e.g., `Qwen/Qwen3.5-4B` or `Qwen/Qwen3.8-27B`) **clobbers the `<ns>/vox-mens-qwen3.5-4b` or `<ns>/vox-mens-qwen3.8-27b` repository root** — overwriting `vox-lang`'s `candle_qlora_adapter.safetensors`, `peft/adapter_model.safetensors`, `training_manifest.json`, `gate_receipt.json`, `README.md`, `hf_sync_manifest.json`, and (if merged) `model.safetensors`!

**Why it happens:**
Trace `crates/vox-populi/src/mens/hub_sync.rs:1148-1202` (`stage_publish_bundle_spoke`) and `1330-1396` (`publish_adapter_run_dir_with_spoke`):
1. `stage_publish_bundle_spoke` unconditionally calls `stage_publish_bundle(run_dir, stage_dir, ...)` **first** (`line 1155`), which stages the spoke's own adapter, `peft/` export, `training_manifest.json`, `gate_receipt.json`, `README.md`, and merged `model.safetensors` **at the root of `stage_dir`** (`lines 881-949, 1098-1140`), and only *then* copies 7 files into `stage_dir/spokes/<spoke>/` (`lines 1157-1193`).
2. `publish_adapter_run_dir_with_spoke` (`line 1347`) resolves `repo_id = hub_repo::repo_id_for_size(&ns, &local_manifest.base_pin)` — the **exact same `<ns>/vox-mens-<family>-<size>` repo** used by the primary `vox-lang` ladder rung — and calls `upload_model_folder(&repo_id, stage_root, ...)` (`line 1373`).
3. Because `hf_hub` `upload_folder` overwrites every staged path on `main` without deleting unstaged remote files (`hub_cards_push.rs:6-8`), a spoke push leaves `<ns>/vox-mens-qwen3.5-4b` in a **split-brain corrupted state**: old `vox-lang` merged `model.safetensors` at root alongside `rust`'s `peft/adapter_model.safetensors`, `rust`'s `gate_receipt.json`, `rust`'s `README.md`, and a rewritten `hf_sync_manifest.json` whose `files` list omits `vox-lang`'s root `model.safetensors` (causing future `vox mens hub pull` hash checks at `hub_sync.rs:1470-1493` to fail or serve the wrong spoke)!
4. Conversely, `pull_adapter_revision_with_spoke` (`hub_sync.rs:1668-1685`) loops over **all `siblings`** in the repo — downloading 54 GB of root `vox-lang` merged shards just to pull a 150 MB `spokes/rust/` adapter!

**How to avoid:**
- **Strict Root-Ownership Invariant (`vox-lang` Owns Ladder Rung Root):**
  - Only `spoke == None | Some("vox-lang")` may stage or upload root-level `model*.safetensors`, root `candle_qlora_adapter.safetensors`, root `peft/`, root `gate_receipt.json`, root `training_manifest.json`, or root `README.md` on `<ns>/vox-mens-<family>-<size>`.
  - When `spoke == Some(sp)` with `sp != "vox-lang"` targets a Qwen ladder rung repo:
    1. Stage artifacts **exclusively** under `spokes/<sp>/` (`candle_qlora_adapter.safetensors`, `adapter_manifest.json`, `peft/adapter_config.json`, `peft/adapter_model.safetensors`, `training_manifest.json`, `gate_receipt.<sp>.json`, `suite_report.*.json`, `README.md`). Never stage merged `model.safetensors` or root files for a non-`vox-lang` spoke inside a shared ladder repo!
    2. Fetch the remote `hf_sync_manifest.json` and `spoke_gates.json` first; **merge** (replace only `spokes/<sp>/**` entries in `remote.files`, preserving all root `vox-lang` and sibling `spokes/<other>/**` entries byte-for-byte!) and refuse if root `base_pin` mismatches.
    3. Tag non-`vox-lang` spoke commits as `spoke-<sp>-v<N>` (never advancing root `v<N>` tags `latest_version_tag` at `hub_sync.rs:1221-1236`, which only parses `v<digits>`!).
  - On `pull_adapter_revision_with_spoke` when `spoke = Some(sp)` (`sp != "vox-lang"`), filter `siblings` to `rfilename.starts_with("spokes/<sp>/")` + `hf_sync_manifest.json` so pulling a spoke never downloads 54 GB of root merged weights, and verify hashes strictly for `spokes/<sp>/**`.

**Warning signs:**
- `stage_publish_bundle_spoke` output directory for `spoke = Some("rust")` contains root-level `README.md`, `gate_receipt.json`, `peft/`, or `candle_qlora_adapter.safetensors`.
- Pushing a spoke increments `<ns>/vox-mens-qwen3.5-4b`'s `v1 -> v2` root tag.

**Phase to address:**
**Phase 574** (Non-Clobbering Multi-Spoke HF Hub Sync, Challenger Repo Routing & MIT Attribution Enforcement).

---

### Pitfall 9: Challenger Base Rejection (`size_of_pin`) & Missing MIT Attribution on `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`

**What goes wrong:**
1. Publishing or syncing a spoke trained on `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B@...`, `microsoft/FrogNano-4B-2609@...`, or `Qwen/Qwen3Guard-Gen-0.6B@...` immediately fails closed in `hub_sync.rs:835` (`"not a ladder size"`) — OR if someone maps `MiMo-V2.6-Distill-Qwen-9B` to `"9B"` in `size_of_pin`, it overwrites `<ns>/vox-mens-qwen3.5-9b` (`Qwen/Qwen3.5-9B`) and breaks `verify_pulled_adapter_dir` (`actual_pin != expected_pin` at `hub_sync.rs:1464`, deleting the pulled folder!).
2. Redistributing `MiMo-V2.6-Distill-Qwen-9B` adapters or merged weights on Hugging Face without upstream copyright and MIT permission notices violates `attribution_required: true` (`mens/config/gpu-specs.yaml:349`).

**Why it happens:**
1. **`hub_repo.rs` Assumes Every Published Model Is `Qwen3*` (`hub_repo.rs:38-119`):** `size_of_pin` only strips `Qwen3.8-`, `Qwen3.5-`, and `Qwen3-`, and `repo_slug_for_model` formats `vox-mens-{family}-{size}` where `family` is hardcoded to `"qwen3" | "qwen3.5" | "qwen3.8"`. Challenger bases (`XiaomiMiMo`, `FrogNano`, `Qwen3Guard`) have no repo-naming route (`<ns>/vox-mens-mimo-v2.6-9b-<spoke>` or `<ns>/vox-mens-frognano-4b-<spoke>`).
2. **`attribution_required` Dropped in Two Training Paths & Ignored in Hub Card Templates:**
   - `crates/vox-ml-cli/src/commands/mens/size_train.rs:719` and `crates/vox-populi/src/mens/tensor/execution_planner.rs:252` hardcode `attribution_required: false` instead of resolving `(license_class, attribution_required)` via `spoke_base_resolver::resolve_license_class` (`spoke_base_resolver.rs:243`).
   - Even when `training_manifest.json` records `"provenance_license_class": "mit"` and `"provenance_attribution_required": true` (`manifest.rs:60`), `stage_publish_bundle` (`hub_sync.rs:1097-1101`) **overwrites** the trainer's `MODEL_CARD.md` with `hub_card::render_model_card`, where `CardFacts` (`crates/vox-populi/src/mens/hub_card/card_facts.rs:24-79, 456-461`) and `crates/vox-populi/templates/hub/model.md` **never read `provenance_attribution_required`**, render **zero MIT copyright/attribution section**, and stage **no `THIRD_PARTY_NOTICES.md` / `LICENSE-UPSTREAM` file**!
   - Additionally, `crates/vox-ml-cli/src/commands/mens/hub.rs:446-455` (`569-REVIEW.md` `IN-02`) stamps `license: Some("apache-2.0")` on all dataset sources even when bundling MIT teacher rows.

**How to avoid:**
- **Dedicated Challenger Repo Slugs (`hub_repo.rs`):** Keep `SIZES` (`0.8B..27B`) strictly for the 5 `Qwen3.5`/`Qwen3.8` ladder repos. Add `challenger_repo_slug_for_pin(base_pin, spoke)` in `hub_repo.rs` mapping non-ladder pins in `gpu-specs.yaml` (`XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` -> `vox-mens-mimo-v2.6-9b-<spoke>`, `microsoft/FrogNano-4B-2609` -> `vox-mens-frognano-4b-<spoke>`, `Qwen/Qwen3Guard-Gen-0.6B` -> `vox-mens-qwen3guard-0.6b-<spoke>`) with dedicated local run dirs (`mens/runs/spokes/<spoke>-<base_slug>`).
- **End-to-End MIT Attribution Gate:**
  1. Fix `size_train.rs:719` and `execution_planner.rs:252` to resolve `(license_class, attribution_required)` from `spoke_base_resolver::resolve_license_class`.
  2. Add `attribution_required: bool` and `upstream_attribution_notice: Option<String>` to `CardFacts` (`card_facts.rs`), render a mandatory `## License & Upstream Attribution` block in `templates/hub/model.md` whenever `f.attribution_required || f.license == "mit"`, and stage `NOTICE.md` containing Xiaomi MiMo's MIT copyright & permission notice alongside the weights.
  3. Add a hard lint in `hub_card/lints.rs` + `stage_publish_bundle`: **refuse to stage or upload** any bundle whose `base_pin` has `attribution_required: true` in `gpu-specs.yaml` (or `provenance_attribution_required: true` in `training_manifest.json`) unless both `README.md` and `NOTICE.md` contain the upstream repo ID and MIT license text!

**Warning signs:**
- `training_manifest.json` on a `MiMo-V2.6-Distill-Qwen-9B` run shows `"provenance_attribution_required": false` or `"provenance_license_class": "apache-2.0"`.
- Generated `README.md` for a `mit` base lacks `"XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B"` and MIT permission notice text.

**Phase to address:**
**Phase 573** (training provenance plumbing) and **Phase 574** (Challenger Hub routing & MIT attribution gate).

---

### Pitfall 10: Residual `569-REVIEW` Landmines That Break Multi-Spoke Training & CI (`WR-01`, `CR-01`, Metal `SIGBUS`)

**What goes wrong:**
1. **Mid-Epoch Pause / OOM / `--resume` Data Loss (`569-REVIEW.md` `WR-01`):** Pausing or resuming a multi-spoke QLoRA run using `WindowBfdPacker` (`W = 64`) silently skips up to `60` packed examples per window or double-trains `60` already-applied examples.
2. **Contract Test Failure on Teacher Model Strings (`569-REVIEW.md` `CR-01`):** Embedding literal `"vendor/model"` strings (`"deepseek/deepseek-chat"`, `"openai/gpt"`, etc.) in new spoke distillation/imputation code breaks `cargo test -p vox-config --test model_defaults_test`.
3. **Active Metal Binary Overwrite (`SIGBUS`):** Recompiling `target/release/vox-ml-cli` or `libvox_plugin_mens_candle_metal.dylib` while a `9B` or `27B` spoke train/eval process is live kills the GPU process immediately on macOS arm64 (`EXC_BAD_ACCESS (Code Signature Invalid)`).

**Why it happens:**
- In `crates/vox-plugin-mens-candle-{metal,cuda}/src/candle_qlora_train/training_loop/mod.rs:588-590`, `WindowBfdPacker` sorts 64 sequential pairs by length and shuffles bins (`packing.rs:133`), yet `CheckpointState` records `pair_offset: bin.last().pair_loop_idx + 1` after each individual bin instead of tracking window boundaries (`window_min_idx` mid-window, `window_max_idx + 1` post-window).
- `vox-config`'s `no_hardcoded_vendor_model_ids_outside_the_defaults_contract` scans all workspace `.rs` files for vendor model literals outside `contracts/orchestration/model-defaults.v1.yaml`.

**How to avoid:**
- Fix `WR-01` (`window_min_idx` / `window_max_idx + 1` checkpoint offset in both Metal and CUDA `training_loop/mod.rs`) and `CR-01` (`contracts/orchestration/model-defaults.v1.yaml` `teacher_distill` role) **before** launching multi-hour Phase 573 spoke runs.
- Stamp `spoke_id`, `backend`, `data_slice_histogram`, and `verification_histogram` into `training_manifest.json` so `hub_card/facts.rs` never falls back to `hub-cards.yaml`'s hardcoded `default_spoke: vox-lang`.
- Enforce process-table check (`pgrep -fl vox-ml-cli`) before any `cargo build --release` on Metal hosts; use isolated `CARGO_TARGET_DIR` for CPU tests while GPU jobs run.

**Warning signs:**
- Resumed spoke training run logs jump `pair_offset` non-monotonically or finish an epoch with fewer/more optimizer steps than `effective_opt_steps_planned`.
- `cargo test -p vox-config --test model_defaults_test` exits `101`.

**Phase to address:**
**Phase 572** (`CR-01` contract hygiene) and **Phase 573** (`WR-01` W-BFD resume fix + GPU process lock).

---

## Technical Debt Patterns

Shortcuts that seem reasonable during `v9.7` implementation but create severe downstream breakage.

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|---|---|---|---|
| Cloning `Qwen35LayerCache` directly via `#[derive(Clone)]` for prefix snapshots | ~20 fewer lines in `inference.rs` | `FullKvCache` `Tensor::clone()` aliases `Arc<Storage>`; `slice_set` mutates shared GPU memory across items | **Never** — always copy narrow prefix `[0..prefix_len]` into fresh per-request decode buffers |
| Putting `prefix_cache: true` into `checkpoint_inputs` / `reasoning_inputs` | Records optimization flag in checkpoint header | Invalidates 100% of existing `27B`/`9B` `.ckpt.jsonl` caches (`40+` GPU hours) and breaks `the_f32_checkpoint_key_is_unchanged` | **Never** — report `kv_prefix_cache_hit_tokens` inside additive item response / summary JSON instead |
| Training `rust` spoke directly on `target/dogfood/rust_authoring.validated.jsonl` (`25,440` rows) | Zero corpus curation code needed | `35–70h` GPU bloat, memorizes orphan `&self` methods & Vox-internal types, fails `std`-only `rust_bench` | **Never** — structural dedup + `std`-compile filter + `<= 2,500` row cap required first |
| Leaving `block: false, require_report: false` in `eval-gates-{rust,agents}.yaml` | `eval-gate` never blocks iteration | Ungated or `0%` spoke adapters pass `verify_publish_gates` and ship to Hugging Face | Only during offline unit tests; **never** in Phase 573/574 promotion |
| Mapping `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` to `"9B"` in `hub_repo::size_of_pin` | Avoids adding challenger slug routing | Overwrites `<ns>/vox-mens-qwen3.5-9b` (`Qwen3.5-9B` `vox-lang` repo) and triggers `verify_pulled_adapter_dir` deletion | **Never** — non-Qwen-ladder bases need dedicated challenger repo slugs |
| Staging non-`vox-lang` spokes via root `stage_publish_bundle` | Reuses existing `hub_sync.rs:1155` one-liner | Clobbers root `vox-lang` `README.md`, `peft/`, `gate_receipt.json`, and `hf_sync_manifest.json` | **Never** — non-`vox-lang` spokes stage strictly under `spokes/<spoke>/` or dedicated spoke repos |

---

## Integration Gotchas

Common mistakes when connecting `v9.7` components across crates and external services.

| Integration | Common Mistake | Correct Approach |
|---|---|---|
| **Candle `0.9` Metal `sdpa` (`model.rs:849`)** | Calling `candle_nn::ops::sdpa(&q, &k, &v, None, true, ...)` when `q_len < k_len` (suffix prefill over cached prefix) | `do_causal: true` without an explicit offset mask assumes top-left `q_len == k_len`; use `causal_mask_with_offset(q_len, k_len)` when `q_len > 1 && k_len != q_len` |
| **Qwen3.5 / MiMo XML Tool Calls (`episode.rs:441`, `salvage_and_stream.rs:423`)** | Parsing `<parameter=id>309</parameter>` unconditionally with `serde_json::from_str` (`"309"` -> integer `309`) | Consult `ToolDef.input_schema.properties[key].type`; keep `"309"` as `Value::String` when schema expects `"string"` |
| **Multi-Turn `MlBackend` Inference (`eval_spoke.rs` -> `inference.rs:1278`)** | Passing flattened text without `<\|im_start\|>` prefix (causing `assemble_prompt_with_switch` to wrap entire history inside one user turn) | Emit full ChatML starting with `<\|im_start\|>system\n` and format `role == "tool"` turns as `<\|im_start\|>user\n<tool_response>\n...\n</tool_response><\|im_end\|>\n` |
| **Hugging Face `hf-hub 1.0` `upload_folder` (`hub.rs:510`)** | Assuming `upload_folder` replaces the remote tree cleanly or scopes itself to `spokes/<spoke>/` | `upload_folder` overwrites every file in `folder_path` and deletes nothing unstaged; stage ONLY `spokes/<spoke>/**` + merged `hf_sync_manifest.json` / `spoke_gates.json` |
| **Hugging Face `$TMPDIR` Staging (`hub_cards_push.rs:296`, `569-REVIEW` `CR-04`)** | Calling `scratch("index", ...)` (no `run_dir`, falls back to `/var/folders/...`) for large multi-file bundles | Always anchor staging via `scratch_for_run(Some(run_dir), ...)` on persistent disk and use `stage_immutable_blob` (`hard_link` first) |
| **OpenRouter Teacher Distillation (`vox_actor_runtime::llm`)** | Hardcoding `"deepseek/deepseek-chat"` in `.rs` files or checking `--max-spend-usd` only after async tasks finish (`WR-05`) | Read model IDs from `contracts/orchestration/model-defaults.v1.yaml` via `vox-config`, and reserve per-call USD budget under mutex *before* spawning worker tasks |

---

## Performance Traps

Patterns that work on toy smoke tests but cause multi-hour or multi-day stalls in `v9.7`.

| Trap | Symptoms | Prevention | When It Breaks |
|---|---|---|---|
| **Per-Item `model.empty_cache()` Reset (`inference.rs:945`)** | `eval-local` on `27B` recomputes `~1,100` shared Vox system-prompt tokens x `166` items (`~182K` wasted prefill tokens) | Snapshot hybrid KV + DeltaNet state at `((lcp.min(len-1))/64)*64` across consecutive prompts | `>= 50` prompts sharing a `>= 512`-token system prompt (`> 1h` wasted per `27B` eval) |
| **Un-Deduplicated `rust_source.jsonl` (`25,440` rows)** | `mix-rust.yaml` emits `25,440` rows (`~11.5x` `dogfood_v7`), turning 2 epochs on `9B` into `35–70+` GPU hours | AST skeleton dedup + `std`-compile filter + construct-stratified cap (`1,500–2,500` rows) + `WindowBfdPacker` | Immediately on any `>= 4B` QLoRA spoke training run |
| **Cold `cargo test` Target Dir per `rust_bench` Item (`rust_bench.rs:187`)** | Compiling `60` isolated crates without shared `CARGO_TARGET_DIR` or incremental metadata takes `6–15 min` | Reuse a single dedicated `RunOpts.target_dir` per suite run and pre-warm empty `std` test harness once | `>= 40` `rust_bench` items x paired `(base, adapter)` = `80+` `rustc` invocations |
| **Fixed-N `384`-Item Collateral Eval on Inner-Loop Spoke Canaries** | Running full `128 x 3` thinking slices (`max_tokens = 2048`) takes `> 10h` on `27B` / `~3h` on `9B` | Activate `--sequential` group-sequential collateral (`eval-gates-ladder.yaml:33-47`, `prefix_n = 32`, `alpha = 0.0005` look 1) for Tier-1 screening; reserve `fixed_n` for release Hub push | Inner-loop ablation (> 2 candidate runs per day) |
| **Pulling Full Ladder Repo Siblings for One Spoke (`hub_sync.rs:1668`)** | `vox mens hub pull --spoke rust` downloads `54 GB` of `27B` merged `vox-lang` shards over the network | Filter `siblings` to `spokes/<spoke>/**` + root manifests when `spoke != None && spoke != Some("vox-lang")` | Any `9B` (`18 GB`) or `27B` (`54 GB`) spoke pull |

---

## Security & Compliance Mistakes

Domain-specific security, sandbox, and open-source licensing hazards in `v9.7`.

| Mistake | Risk | Prevention |
|---|---|---|
| **Publishing `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` Derivatives Without MIT Notice** | License violation on public Hugging Face Hub repos (`gpu-specs.yaml:349` sets `license: mit, attribution_required: true`) | Propagate `attribution_required` through `size_train.rs`/`execution_planner.rs`, render MIT attribution in `templates/hub/model.md`, stage `NOTICE.md`, and fail closed in `hub_card` lints if absent |
| **Admitting `cc-by-nc` / Research-Only Challenger Weights (`xLAM-2`, `Hammer2.1`, `Nemotron-Orchestrator`)** | Contaminates commercial/Apache-2.0 redistribution posture of Vox Mens | Keep `spoke_base_resolver` allowlist strictly `{apache-2.0, mit}` with pinned 40-hex commit SHAs in `mens/config/gpu-specs.yaml` |
| **Executing Untrusted Model Rust Completions Outside Isolated Sandbox** | Model-generated `#[test]` or build scripts executing shell/network/FS side effects on host during `rust_bench` | Keep `[workspace]` empty, zero `[dependencies]`, `build.rs` absent, `env_clear()` + `CARGO_NET_OFFLINE=true`, `opts.timeout` enforced, and lex-aware `scan_forbidden` (`std::process`, `std::fs`, `std::net`, `std::env`, `std::os`, `unsafe`, `include*!`) |
| **Host Path Leakage in Published Hub / Mix JSONs (`train_mixed_rust.mix_report.json:3`)** | Leaks developer OS username and filesystem layout to Git or Hugging Face | Run `sanitize_json_paths` (`hub_sync.rs:332`) on all `spokes/<spoke>/*.json` files and normalize workspace-relative paths in `vox_corpus::mix` reports |
| **Prompt-Injection Delimiters in Live Orchestrator vs Eval Transcripts (`context_sanitizer.rs:123`)** | Untrusted user inputs forging `<tool_call>` / `<tool_response>` in production OR sanitizer breaking trusted `eval_spoke` assistant turns | Keep `context_sanitizer` active on untrusted user/external tool inputs in `vox-orchestrator`, while serializing trusted `eval_spoke` episode history directly without mangling assistant `<tool_call>` tags |

---

## UX & Operator Ergonomics Pitfalls

Common operator experience mistakes across `vox-ml-cli` and Hugging Face Hub artifacts.

| Pitfall | Operator / User Impact | Better Approach |
|---|---|---|
| **Silent `0 tok/s` / Blind Multi-Hour Eval Runs (`inference.rs:909`)** | Operators cannot tell if a `10h` `27B` eval is CPU-bound, KV-thrashing, or hitting `max_tokens` truncation | Emit per-item & summary `prefill_tok_s`, `decode_tok_s`, `kv_prefix_cache_hit_tokens`, `truncation_rate`, and `cycle_wall_secs` |
| **Overloaded `"lane"` Terminology Across 4 Subsystems** | Operators confuse `--lane agent` (serving), `lane: candle-metal` (hardware), `lane: vox_codegen` (corpus slice), and `"Lane G"` (profile) | Migrate to the 3-axis schema (`backend`, `spoke_id`, `data_slice` with `#[serde(alias = "lane")]` backward compatibility) |
| **Hardcoded `default_spoke: vox-lang` in Hub Cards (`hub-cards.yaml:13`)** | Every spoke run directory renders on Hugging Face as *"Vox language code generation"* even if trained on `rust` or `harness` | Write `spoke_id` into `training_manifest.json` at train start and read it directly in `hub_card/facts.rs` |
| **Cryptic Gate Refusal When Secondary Benchmark File Is Missing (`WR-06`)** | Clean checkout silently skips missing bench suites or fails mid-upload hours later | Fail closed in preflight (< 1s) naming the exact missing `mens/data/...` path and remediation command |

---

## "Looks Done But Isn't" Checklist

Verification gates that MUST be checked before declaring each `v9.7` feature complete:

- [ ] **Hybrid Prefix-KV Cache (`Phase 570`):** Often tested only on 1-layer synthetic `Full` attention — verify greedy token-identity AND `max_logit_abs_diff` on a **hybrid `full_attention` + `linear_attention` (`Qwen35LinearAttention`) model** across `3+` prompts with varying lengths (`lcp == 0`, `0 < lcp < prompt_len`, and `lcp == prompt_len`).
- [ ] **Checkpoint Key Stability (`Phase 570`):** Often broken by adding one field to `DecodeSettings` or `checkpoint_inputs` — verify `cargo test -p vox-ml-cli the_f32_checkpoint_key_is_unchanged` and `the_old_think_mode_checkpoint_header_is_refused` pass untouched, and verify a resumed `.ckpt.jsonl` reports `cached_items > 0` without corrupting `mean_decode_tok_s`.
- [ ] **XML + `<think>` Tool-Call Grading (`Phase 571`):** Often tested only on clean `<tool_call><function=foo>...</function></tool_call>` — verify `run_episode` passes when `<think>` contains decoy JSON/XML tool names AND when `<parameter=task_id>309</parameter>` validates against `{"type": "string"}`.
- [ ] **Live `eval_spoke` End-to-End Execution (`Phase 571`):** Often left as `oracle` vs `never_call` unit test (`eval_spoke.rs:160`) — verify `vox-ml-cli mens eval-spoke` loads a real `MlBackend` checkpoint, executes all `72` `agent_episodes` and all `rust_bench` items, writes `suite_report.*.json`, and enforces `block: true, require_report: true`.
- [ ] **Rust Spoke Corpus Size & Clean-Checkout Safety (`Phase 572`):** Often checked only on a dirty local `target/dogfood/` — verify `train_mixed_rust.jsonl` is `<= 2,500` deduplicated rows (not `25,440`), `git status` has no `crates/_corpus_verify_tmp`, and `mix_prepare` tests pass when gitignored `mens/data/mix_sources/*.jsonl` are absent.
- [ ] **Non-Clobbering Spoke Hub Sync (`Phase 574`):** Often verified only by checking `spokes/<spoke>/` exists — verify root `README.md`, root `peft/adapter_model.safetensors`, root `gate_receipt.json`, root `model.safetensors` entries in `hf_sync_manifest.json`, and root `v<N>` tags of `<ns>/vox-mens-qwen3.5-4b` remain **byte-identical** after staging/publishing `--spoke rust`.
- [ ] **`MiMo-V2.6-Distill-Qwen-9B` MIT Attribution (`Phase 574`):** Often checked only for `license: mit` YAML frontmatter — verify `training_manifest.json` has `provenance_attribution_required: true`, staged `README.md` + `NOTICE.md` include Xiaomi MiMo's copyright & MIT permission notice, and repo target is `<ns>/vox-mens-mimo-v2.6-9b-<spoke>` (never `<ns>/vox-mens-qwen3.5-9b`).

---

## Recovery Strategies

When pitfalls occur despite prevention, follow these deterministic recovery steps.

| Pitfall | Recovery Cost | Recovery Steps |
|---|---|---|
| **Prefix-KV Cache Aliasing / Corrupt Eval Completions** | LOW | Disable prefix reuse via env kill-switch (`VOX_MENS_NO_PREFIX_CACHE=1`), pass `--force-restart` only on the affected `<output>.ckpt.jsonl`, fix buffer deep-copy in `model.rs`, and re-run (`~4–6m` on `0.8B`/`2B`). |
| **Checkpoint Header Key Accidentally Changed** | LOW (if caught before `--force-restart`) | `ItemCheckpoint::open` refuses mismatched keys without deleting the file (`item_checkpoint.rs:262, 427`). Revert the extra key from `checkpoint_inputs` / `reasoning_inputs` and re-run; existing `.ckpt.jsonl` resumes immediately. |
| **Spoke Push Clobbered Root `vox-lang` Hub Repo** | MEDIUM | Checkout the previous immutable `v<N>` git tag on the Hugging Face model repo (`hf_hub` revision `v<N>`), re-run `vox mens hub sync --push --size <S>` from the preserved local `vox-lang` run dir, then re-publish the spoke under `spokes/<spoke>/` only. |
| **`25,440`-Row Rust Run Launched Without Dedup** | LOW–MEDIUM | Kill the runaway training job cleanly (`SIGINT` triggers mid-epoch checkpoint save), build the deduplicated `<= 2,500`-row Rust mix, and restart into a fresh `--output-dir mens/runs/spokes/rust-<size>-v97` with `--force-restart`. |
| **Missing MIT Attribution on Published `MiMo-9B` Repo** | LOW | Update `hub_card` templates + `NOTICE.md` generator and run `vox mens hub sync --cards-only --push` (rewrites `README.md`, `MODEL_CARD.md`, `NOTICE.md`, and `hf_sync_manifest.json` in place without re-uploading multi-GB weights). |

---

## Pitfall-to-Phase Mapping

Deterministic enforcement matrix for roadmap creation (`Phases 570–574`).

| Pitfall | Prevention Phase | Concrete Verification Gate |
|---|---|---|
| **Pitfall 1:** `FullKvCache` `Tensor::clone()` storage aliasing & `LinearStateCache` `conv_state` loss | **Phase 570** | Unit + Metal test proving greedy token identity & `max_logit_abs_diff < 1e-4` across multi-item prefix snapshots on a hybrid `Full` + `Linear` `Qwen35Model`, plus `VOX_MENS_NO_PREFIX_CACHE=1` kill-switch |
| **Pitfall 2:** Multi-token suffix prefill crash (`model.rs:786, 829`), square `causal_mask`, & `lcp == prompt_len` zero-suffix trap | **Phase 570** | Rectangular `causal_mask_with_offset(q_len, kv_len)` test (`q_len > 1, kv_len > q_len`), `prefix_len = ((lcp.min(len-1))/64)*64` chunk alignment test, and identical-prompt (`lcp == len`) regression test |
| **Pitfall 3:** `item_checkpoint.rs` BLAKE3 header invalidation & cached-resume tok/s distortion | **Phase 570** | `the_f32_checkpoint_key_is_unchanged` passes unmodified; legacy 2-field `.ckpt.jsonl` replays cleanly; `cached_items` excluded from `mean_decode_tok_s` & `latency_ms_p50` |
| **Pitfall 4:** XML `<tool_call><function=...>` vs JSON schism, `<think>` tag pollution & `"309"` -> `309` schema failure | **Phase 571** | `episode.rs` strips `answer_region` before `parse_tool_call`, coerces XML `<parameter>` strings via `input_schema`, and `eval_local.rs` + `eval_agentic_metrics.rs` score XML & JSON tool calls identically |
| **Pitfall 5:** Dead `eval_spoke.rs` runner, broken `role: "tool"` ChatML turns & `block: false` spoke gate configs | **Phase 571 & Phase 573** | Live `vox-ml-cli mens eval-spoke` CLI wired to `MlBackend` with `<tool_response>` ChatML turns + `ItemCheckpoint`; `eval-gates-{rust,agents}` enforce `block: true, require_report: true` |
| **Pitfall 6:** `25,440`-row `rust_source.jsonl` bloat, orphan `&self` methods & `std`-only `rust_bench` / `scan_forbidden` mismatch | **Phase 572** | `train_mixed_rust.jsonl` structural-deduped & `std`-verified to `<= 2,500` rows; `crates/_corpus_verify_tmp` moved out of `crates/`; `rust_bench` strips fences, tokenizes `scan_forbidden`, expands to `>= 40` items, and joins `HeldoutFirewall` |
| **Pitfall 7:** Clean-checkout `.gitignore` `optional: false` CI failure (PR `#753` class), path leaks & `WR-06` silent bench skips | **Phase 572** | All held-out `.jsonl` suites negated in `.gitignore` & fail-closed in `check_run.rs:238`; `mix_prepare.rs` clean-checkout test covers `mix-rust.yaml` & `mix-harness.yaml`; zero `<macos-home>/` in `*.mix_report.json` |
| **Pitfall 8:** `stage_publish_bundle_spoke` clobbering root `vox-lang` `model.safetensors`, `gate_receipt.json` & `README.md` | **Phase 574** | Unit test staging `--spoke rust` asserts zero root `vox-lang` files overwritten, `hf_sync_manifest.json` preserves root weight entries, tags use `spoke-<sp>-v<N>`, and spoke pull skips root merged shards |
| **Pitfall 9:** `hub_repo::size_of_pin` rejecting `MiMo-9B`/`FrogNano-4B` & missing MIT attribution on `MiMo-V2.6-Distill-Qwen-9B` | **Phase 573 & Phase 574** | `size_train.rs`/`execution_planner.rs` propagate `attribution_required`; challenger slugs route to `vox-mens-mimo-v2.6-9b-<spoke>`; `hub_card` lint refuses `attribution_required: true` bundles missing MIT `NOTICE.md` + card attribution |
| **Pitfall 10:** `WindowBfdPacker` `--resume` offset bug (`WR-01`), hardcoded model IDs (`CR-01`) & live Metal `SIGBUS` | **Phase 572 & Phase 573** | `window_min_idx` / `window_max_idx + 1` checkpoint resume test in `candle-{metal,cuda}`; `model_defaults_test` green; `pgrep -fl vox-ml-cli` guard before any release build |

---

## Sources

- `crates/vox-plugin-mens-candle-metal/src/model.rs` (`lines 284–292, 748–864, 1150–1586, 1785–1805, 1945–1986, 2286–2307` — `FullKvCache`, `LinearStateCache`, `attend_projected` multi-token KV guard, `DELTANET_CHUNK_SIZE = 64`, `independent_boundary` Candle `0.9` storage aliasing note)
- `crates/vox-plugin-mens-candle-metal/src/inference.rs` (`lines 843–989, 1264–1318` — per-call `model.empty_cache()` reset, two-field JSON response, ChatML `<|im_start|>` pass-through) and `batch_decode.rs` (`lines 147–153` — linear-attention batch bail)
- `crates/vox-ml-cli/src/commands/mens/item_checkpoint.rs` (`lines 57–189, 195–211, 330–368, 716–748` — `preserve_order` BLAKE3 header key `febfd976...`, `generations_for_other_item_sets` seed reuse)
- `crates/vox-ml-cli/src/commands/mens/eval_spoke.rs` (`lines 10–204`), `crates/vox-eval/src/episode.rs` (`lines 295–553, 600–775`), `crates/vox-ml-cli/src/commands/mens/eval_local.rs` (`lines 220–290, 396–535, 800–968`), `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs` (`lines 6–125`), and `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs` (`lines 401–563`)
- `mens/data/train_mixed_rust.mix_report.json` (`25,440` emitted rows), `mens/data/mix_sources/rust_source.jsonl` (`lines 1–10`), `scripts/mens-corpus/build_rust_authoring_corpus.vox`, `crates/vox-corpus/src/corpus/rust_bench.rs` (`lines 66–211`), `crates/vox-corpus/src/corpus/rust_authoring.rs` (`lines 52–180`), and `crates/vox-corpus/src/training/mix_prepare.rs` (`lines 580–604`)
- `crates/vox-populi/src/mens/hub_sync.rs` (`lines 805–1202, 1330–1724`), `crates/vox-populi/src/mens/hub_repo.rs` (`lines 15–212`), `crates/vox-populi/src/mens/hub_card/card_facts.rs` (`lines 24–79, 443–489`), `crates/vox-populi/templates/hub/model.md`, and `mens/config/gpu-specs.yaml` (`lines 340–351`)
- `docs/src/architecture/mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md`, `.planning/workstreams/mens-corpus-intelligence-balance-v96/phases/569-hf-github-sync-summary/569-REVIEW.md`, and PR `#753` (`02bb28147`)

---
*Pitfalls research for: Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97`)*
*Researched: 2026-11-30*
