# Phase 675 Summary

**Status:** Complete (2026-12-17). Requirements: `HUBS-01`, `HUBS-02`, `HUBS-03`, `HUBS-04`, `HUBS-05`, `HUBS-06`, `HUBS-07`.

## Delivered
- `HUBS-01` & `HUBS-02` (`crates/vox-quantize/src/{policy.rs, lib.rs}`): Added `validate_quant_tier_allowed`, `TwoStepExportSpec`, and `validate_two_step_quant_export` requiring 16-bit dequantize+fuse before `Q8_0`/`Q4_K_M`/`mlx_4bit_affine (q_group_size=64)` and hard-banning `Q3_*`, `Q2_*`, `Q1_*`, `IQ*`, `mxfp4`, and unmerged NF4-on-BF16.
- `HUBS-03` & `HUBS-07` (`crates/vox-populi/src/mens/serving/vllm_lora.rs`, `hardware/macos_metal.rs`): Added `ServingEngineKind`, `ServingHubPolicy`, `validate_serving_hub_config` (pinning `vLLM >= 0.35.0`, `SGLang >= 1.0.0`, `mlx >= 0.32.5` + `mlx-lm >= 0.32.2 != 0.31.0`, `llama.cpp > 55abc39`, Ollama fallback-only), `compute_apple_live_budget_mb` (`< 11_000 MiB` fail-closed), and `validate_omlx_single_metal_gpu_mutex`.
- `HUBS-04` & `HUBS-05` (`crates/vox-ml-cli/src/commands/mens/eval_gate/live_promotion.rs`): Added `LiveEndpointQuantizedGateReceipt`, `require_live_endpoint_eval_before_publish`, `evaluate_oos_refusal_parity`, and `scan_adapter_outputs_for_backdoor_triggers`.
- `HUBS-06` (`crates/vox-populi/src/mens/{hub_sync.rs, hub_card/card_facts.rs}`, `crates/vox-ml-cli/src/commands/mens/hub.rs`): Added `serving_vram_mib` separated from training `peak` on `CardFacts`, `validate_bundle_export_precision`, and immutable `--revision` SHA/tag pin enforcement (`validate_hub_pull_revision_pin` + `validate_pull_revision_flag`).
