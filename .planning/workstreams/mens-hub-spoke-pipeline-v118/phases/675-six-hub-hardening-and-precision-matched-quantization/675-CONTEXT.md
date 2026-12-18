# Phase 675 Context: Six-Hub Hardening, 2-Step Precision-Matched Quantization & Live-Endpoint Promotion

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `HUBS-01`, `HUBS-02`, `HUBS-03`, `HUBS-04`, `HUBS-05`, `HUBS-06`, `HUBS-07`

## Decisions & Constraints
1. **2-Step Precision-Matched Quantization (`HUBS-01`, `HUBS-02`):** Require 16-bit dequantize+fuse prior to `Q8_0`/`Q4_K_M`/`MLX-4bit affine (q_group_size=64)`, keep norms `KeepF32` and sensitive projections (`DownProj`/`VProj`/`Embedding`/`Output`) at `Q6K`, and hard-ban `Q3_*`, `Q2_*`, `Q1_*`, `IQ*`, `mxfp4`, and unmerged NF4-on-BF16 serving.
2. **CVE Engine Floors & Ollama Demotion (`HUBS-03`, `HUBS-07`):** Enforce `vLLM >= 0.35.0` (`max_loras <= 4`, `max_lora_rank == deployed_rank`), `SGLang >= 1.0.0`, `mlx >= 0.32.5` + `mlx-lm >= 0.32.2` (banning `0.31.0`), `llama.cpp > 55abc39`, Ollama zero-config fallback only, and 1-Metal-GPU mutual exclusion + `vm_stat` budget on macOS.
3. **Live-Endpoint Gate, OOS Refusal Parity & CSA Backdoor Probes (`HUBS-04`, `HUBS-05`):** Require a verified live-endpoint quantized `eval-gate` receipt, `FP16` vs. quantized OOS refusal parity (`<= 5.0 pp` drop), and CSA LoRA backdoor scan before publishing.
4. **Hub Pinning & VRAM Separation (`HUBS-06`):** Separate `serving_vram_mib` from `run_summary` training peak on `CardFacts`, and enforce immutable `--revision` SHA/tag pins on `vox mens hub pull`.
