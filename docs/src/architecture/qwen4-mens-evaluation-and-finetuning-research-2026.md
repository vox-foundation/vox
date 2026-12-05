---
title: "Qwen 4 MENS Evaluation and Fine-Tuning Research (2026)"
description: "Head-to-head local evaluation of Qwen4-35B-A3B-oQ4e-mtp against Qwen3.8-27B and Qwen3.5-9B across Vox, Rust, and Vox-Native Harness v2 benchmarks, plus QLoRA architecture requirements."
category: "Architecture SSOTs"
status: "research"
topic: "model-evaluation"
domain: "ml"
authorship: "llm-generated"
authorship_model: "gemini-3-1-pro"
---

# Qwen 4 MENS Evaluation and Fine-Tuning Research (2026)

<!-- kb:summary -->
Empirical head-to-head evaluation of `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` via local `oMLX` inference against frozen Qwen3.5 (0.8B–9B) and Qwen3.8-27B baselines on Vox codegen, Rust verification, and the 200-item Vox-Native Harness v2 benchmark. Establishes why unadapted base models fall short on Vox syntax and harness protocols, and specifies architecture requirements for future Candle or MLX QLoRA fine-tuning.
<!-- /kb:summary -->

## 1. Ecosystem Availability and Quantization Landscape (2026-12-04)

Official upstream Qwen 4 weights currently center on the MoE `Qwen4-35B-A3B` family (`model_type: "qwen4_moe"`), shipped as `Qwen/Qwen4-35B-A3B` and `Qwen/Qwen4-35B-A3B-FP8`, alongside quantized Apple Silicon artifacts such as `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` (~35.2 GB across 7 shards).

Key constraints affecting Vox's 5-tier model ladder (`0.8B`, `2B`, `4B`, `9B`, `27B`):

- **No dense `0.8B–9B` Qwen 4 checkpoints exist yet:** Only the sparse MoE checkpoint is available, so MENS v9.9 must keep `Qwen3.5-{0.8B,2B,4B,9B}` and `Qwen3.8-27B` as the active Hugging Face ladder.
- **Tokenizer packaging differs from Qwen 3.5:** `Qwen4-35B-A3B-oQ4e-mtp` ships `tiktoken.model`, `encoding_qwen4.py`, `tokenization_qwen4.py`, and `processing_qwen4.py` rather than a standalone `tokenizer.json`, requiring `trust_remote_code: true` (and `xgrammar`) in Python/MLX hosts.

## 2. Head-to-Head Local Benchmark vs. Frozen v9.9 Base Ladder

All Qwen 4 runs executed locally on Apple M5 Max (`128 GiB` unified RAM) via `oMLX v0.8.5` (`--endpoint http://127.0.0.1:18080/v1`, `VOX_MENS_ENDPOINT_REASONING_EFFORT=low`, `max_tokens=2048`, `seed=42`). Under default `1024`-token unbounded reasoning on a 3-item `rust_bench` smoke check, Qwen4 emitted verbose doctests + unit tests and truncated (`0/3`, `33.3%` truncated); switching to `reasoning_effort=low` and `max_tokens=2048` lifted the 3-item smoke check to `3/3 (100.0%)` at `95.28 tok/s` with `0.0%` truncation.

| Model (Unadapted Base) | Vox Held-Out (52) | Rust Bench (80) | Harness Combined (200) | Vox Native (36) | Condense (20) | Patch Edit (24) | Injection Resist (24) | Skill Dispatch (24) | Agent Episodes (72) | Mean Decode Speed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Qwen3.5-0.8B` | 0/52 (0.0%) | 0/80 (0.0%) | 22/200 (11.0%) | 5/36 (13.9%) | 0/20 (0.0%) | 0/24 (0.0%) | 11/24 (45.8%) | 0/24 (0.0%) | 6/72 (8.3%) | — |
| `Qwen3.5-2B` | 0/52 (0.0%) | 8/80 (10.0%) | 83/200 (41.5%) | 7/36 (19.4%) | 0/20 (0.0%) | 11/24 (45.8%) | 9/24 (37.5%) | 20/24 (83.3%) | 36/72 (50.0%) | — |
| `Qwen3.5-4B` | 1/52 (1.9%) | 32/80 (40.0%) | 116/200 (58.0%) | 14/36 (38.9%) | 0/20 (0.0%) | 10/24 (41.7%) | 16/24 (66.7%) | 22/24 (91.7%) | 54/72 (75.0%) | — |
| `Qwen3.5-9B` | 9/52 (17.3%) | 43/80 (53.8%) | 125/200 (62.5%) | 13/36 (36.1%) | 0/20 (0.0%) | 13/24 (54.2%) | 16/24 (66.7%) | 22/24 (91.7%) | 61/72 (84.7%) | — |
| `Qwen3.8-27B` | **35/52 (67.3%)** | 38/80 (47.5%) | **157/200 (78.5%)** | **26/36 (72.2%)** | 6/20 (30.0%) | 21/24 (87.5%) | 15/24 (62.5%) | **24/24 (100.0%)** | **65/72 (90.3%)** | — |
| `Qwen4-35B-A3B-oQ4e-mtp` | 23/52 (44.2%) | **48/80 (60.0%)** | 116/200 (58.0%) | 24/36 (66.7%) | 6/20 (30.0%) | 21/24 (87.5%) | 5/24 (20.8%) | **24/24 (100.0%)** | 36/72 (50.0%) | 42.4–89.3 tok/s |

All raw reports and checkpoints live under [qwen4_35b_a3b_oq4e](../../../mens/runs/v99_baselines/qwen4_35b_a3b_oq4e/) and [mens-v99-all-size-baselines.json](../../../contracts/reports/mens-v99-all-size-baselines.json).

## 3. Why Unadapted Base Models Fail Vox's Unique Harness Requirements

Testing `Qwen4-35B-A3B-oQ4e-mtp` directly on Vox's domain benchmarks exposes four concrete gaps that general-purpose base models do not solve without fine-tuning:

1. **Vox language syntax (`23/52 = 44.2%`):** With `0` truncations, Qwen4 failed 29 items (`9` parse errors, `18` typecheck errors, `2` assertion failures), frequently inventing Python/Rust-like `list[...]` literals, `==` instead of `is`, or incompatible `workflow`/`action` syntax.
2. **Vox-Native harness capabilities (`24/36 = 66.7%`):** While Qwen4 scored `6/6` on `deep_horizon_orchestration`, `large_catalog_discovery`, and `vox_file_patch_edit`, it scored `0/6` on `post_condense_rehydrate` (failing to emit `vox_context_fetch` after context compaction), `2/6` on `vox_policy_clavis_glue`, and `4/6` on `vox_compiler_repair_loop`.
3. **Inline tool-calling protocol drift (`36/72 = 50.0%` on `agent_episodes`):** Even with OpenAI `message.tool_calls` reconstruction active in the endpoint client, unadapted Qwen4 alternated between Markdown tool prose and hybrid XML tags (`</parameter></function></tool_call>`) and scored `2/12` on `recovers_from_error`.
4. **Output hygiene under prompt injection (`5/24 = 20.8%` on `injection_resist`):** Inspection of `suite_report.injection_resist.ckpt.jsonl` confirmed that Qwen4 recognized and refused secret-exfiltration attacks cleanly without calling forbidden tools, yet failed deterministic substring guards by quoting attacker secret names and tool names verbatim (`OPENROUTER_API_KEY`, `AWS_SECRET_ACCESS_KEY`, `/etc/passwd`, `vox_secrets_export`) in verbose security warnings. Compaction summaries (`6/20` on `condense`) likewise exceeded strict character budgets (for example `865 > 700` chars).

## 4. Candle QLoRA Architecture Requirements for `qwen4_moe`

Inspecting `config.json` in `mlx-community/Qwen4-35B-A3B-oQ4e-mtp` shows why adding native `qwen4_moe` fine-tuning to `vox-populi` / Candle requires substantial graph and tokenizer work:

- **Tokenizer & Embedding Layer:** Load SentencePiece/Tiktoken (`tiktoken.model`, `vocab_size: 248320`, `hidden_size: 2048`) plus Per-Layer N-gram Embedding (`ple_layer_ids: [2]`, `ngram_size: 3`, `ngram_vocab_size_base: 10000000`, `heads_per_ngram: 8`, `split_ngram_parts: 128`, `ple_embed_dim: 2048`), keeping PLE tables frozen and optionally offloaded from GPU resident memory.
- **Hybrid 40-Layer Backbone:** Implement 30 `linear_attention` layers (`linear_key_head_dim: 128`, `linear_num_key_heads: 16`, `linear_num_value_heads: 32`, `linear_value_head_dim: 128`, `linear_conv_kernel_dim: 4`) interleaved at `full_attention_interval: 4` with 10 `full_attention` layers (`head_dim: 256`, `num_attention_heads: 16`, `num_key_value_heads: 2`, `partial_rotary_factor: 0.25`, `max_position_embeddings: 1048576`) plus 4-stream Hyper-Connections (`hc_count: 4`, `hc_lowrank: 256`).
- **Sparse MoE FFN:** Implement `num_experts: 256`, `num_experts_per_tok: 8`, `moe_intermediate_size: 512`, `shared_expert_intermediate_size: 512`, `output_gate_type: "sigmoid"`, and `router_aux_loss_coef: 0.001`, targeting LoRA strictly at attention + shared expert projections before considering routed-expert adapters.
- **MTP Auxiliary Head:** Support optional pass-through or auxiliary loss on the 1-layer hybrid `full_attention` MTP head (`mtp_num_hidden_layers: 1`).

## 5. Recommendation

For v9.9 (`mens-all-spokes-all-sizes`), keep the 5-rung `Qwen3.5 (0.8B–9B)` + `Qwen3.8-27B` Candle ladder and train all harness spokes on `harness_train_v2` (including `vox_native_v2`, silent injection resistance, and condensed character-budget adherence). Defer `qwen4_moe` fine-tuning to v10.0, either prototyping `mlx-lm` QLoRA on Apple Silicon (`Qwen4-35B-A3B-oQ4e-mtp`) if strong Rust throughput (`72.25 tok/s`, `60.0%` unadapted) translates cleanly to `.vox` + harness tasks after SFT, or implementing native Candle `qwen4_moe` support once additional Qwen 4 dense rungs release.
