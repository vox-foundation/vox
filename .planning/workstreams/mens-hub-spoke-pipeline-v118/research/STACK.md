# Milestone `v11.8` (`mens-hub-spoke-pipeline-v118`) — Stack & Deployment Architecture

**Scope:** Verified December 2026 model ladder, edge-complement encoders, six destination serving/distribution hubs (with CVE floors & memory guards), constrained decoding emitters, and `v11.5` Candle QLoRA training parameters for the Vox MENS hub-and-spoke pipeline.

---

## 1. Base Model Ladder (`qwen3_5_code`) & Compatibility Anchor

Configured in [`mens/config/gpu-specs.yaml`](mens/config/gpu-specs.yaml) under `train_bases.qwen3_5_code` (all rungs Apache-2.0, `methods: [qlora]`, `floor_measured: true`, measured on `silicon-gpu-metal`):

| Rung | Pinned HF Revision (`mens/config/gpu-specs.yaml`) | `floor_mb` | Measured Peak / Notes |
|---|---|---:|---|
| **0.8B** | `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17` | `17,000` | `16,393 MiB` measured Metal peak (`seq_len = 1024`) |
| **2B** | `Qwen/Qwen3.5-2B@15852e8c16360a2fea060d615a32b45270f8a8fc` | `19,500` | `18,740 MiB` measured Metal peak (`seq_len = 1024`) |
| **4B** | `Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a` | `34,000` | `33,090 MiB` measured Metal peak (`seq_len = 1024`) |
| **9B** | `Qwen/Qwen3.5-9B@c202236235762e1c871ad0ccb60c8ee5ba337b9a` | `36,000` | `33,648 MiB` measured Metal peak (`seq_len = 1024`, untied 248k head) |
| **27B** | `Qwen/Qwen3.8-27B@37561816e66b5b9153b1b64c10968c18c1e6f4a0` | `74,000` | `73,503 MiB` QLoRA uncheckpointed floor; **`28,492 MiB`** under `W-BFD` v9.6 + chunked `lm_head` / `--lora-exclude-lm-head` |

- **Legacy Contract Compatibility:** Retain `DEFAULT_MODEL_ID = "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218"` in `crates/vox-populi/src/mens/mod.rs` so existing contract tests (`size_select.rs`, `training_selection.rs`, `reasoning_compare/detect.rs`) stay green while `mens/config/domain-profiles.yaml` targets `qwen3_5_code`.

---

## 2. Specialized Tier-1 / Tier-2 Edge Complements

| Component | Version / Pin | Role in Hub-Spoke Pipeline | Footprint & Constraints |
|---|---|---|---|
| **Qwen3-Embedding-0.6B** | `Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3` (`mens/config/domain-profiles.yaml`) | Scientia RRF hybrid retrieval, semantic decontamination against held-out suites, and session-monotonic MCP tool shortlisting | Dedicated bi-encoder (`hub.embedder`); never fine-tuned |
| **GLiNER2.5-Decide** | Fastino 340M DeBERTa-v3-large | Single-pass typed decision & intent routing encoder + OOS abstention (`ECE < 0.06` calibrated) | Runs Tier-1 routing/abstention off-GPU without consuming LLM KV cache slots |
| **LFM3-1.7B** | Liquid AI 1.73B tri-hybrid | Long-log triage and trace condensation on constrained 8–16 GB hosts | `~1 GB` weights (`Q4_0`) + `1.6 GB` KV cache at `128K` context |
| **macOS `SystemLanguageModel`** | Apple Foundation Models (`LanguageModelSession`) | Zero-VRAM prose formatting & summary offload on macOS hosts | Zero Metal VRAM allocation; keeps unified memory clear for QLoRA/oMLX |

---

## 3. Six Destination Hubs — Pinned Versions, CVE Floors & Guards

### 3.1 Hugging Face Hub (`crates/vox-populi/src/mens/hub_sync.rs`)
- **Immutable Pinning:** Every base and adapter reference resolves to a full 40-char Git `--revision` SHA (placeholder guard via `ensure_not_placeholder()` in `spoke_base_resolver.rs`).
- **Integrity & Manifest:** `hf_sync_manifest.json` (`HF_SYNC_MANIFEST_FILENAME`) hashes bundle artifacts with `BLAKE3` via `vox_crypto::hash_fast_hex` for idempotent hash-skip and pull verification.
- **Credentials & Security:** Token resolution exclusively via Clavis `SecretId::HuggingFaceToken` (`vox_secrets::resolve_secret` in `require_clavis_hf_token()`), paired with pre-publish backdoor trigger scanning.
- **VRAM Separation:** Model cards and manifests report measured **serving** VRAM separately from **training** peak VRAM (`peak_mb` in `gpu-specs.yaml`).

### 3.2 `oMLX` / `mlx-local-server` (`http://127.0.0.1:8000/v1`, `VOX_OMLX_BASE_URL`)
- **Pinned Floors:** `mlx >= 0.32.5` and `mlx-lm >= 0.32.2`; **hard-ban yanked `0.31.0`**.
- **2-Step Quantization & Fusion Pipeline:** Export Candle LoRA via `crates/vox-plugin-mens-candle-core/src/mlx_export.rs` (`export_candle_qlora_to_mlx`), then run `16-bit dequantize + fuse -> 4-bit/8-bit affine` (`q_group_size = 64`). **Hard-ban `mxfp4` fusion.**
- **Apple Silicon Memory Guard:** Dynamic `vm_stat` reclaimable-memory budget combined with a strict **1-Metal-job mutex** (`preflight_omlx_metal_residency` in `crates/vox-ml-cli/src/commands/mens/preflight.rs`) so Candle QLoRA training never contends with resident `oMLX` Metal models.

### 3.3 `vLLM` (`crates/vox-populi/src/mens/serving/vllm_lora.rs`)
- **Minimum Version / CVE Floor:** **`vLLM >= 0.35.0`** — mandatory patch floor for **`CVE-2026-114053`** (RCE) and **`CVE-2026-151508`** (MRV1 grammar + speculative decoding `-1` DoS).
- **Serving Flags:** `--max-loras 4`, exact `--max-lora-rank` (`16` or `32` matching adapter rank), and FP8 KV cache (`--kv-cache-dtype fp8`).
- **Adapter Compatibility & Phase-2 aLoRA:** **Hard-ban serving unmerged NF4-trained LoRA directly onto a BF16 base** (causes a `-33 pp` exact-match cliff); merge or export to target precision first. Phase-2 uses late-prompted **aLoRA** with $t_{\text{invoke}}$ prefix block-hash KV masking (`VllmLoraClient` tracks LRU residency and `AdapterCard::is_compatible_with` provenance).

### 3.4 `SGLang` + Rust `sglang-router` + `SGLang-Omni`
- **Minimum Versions:** **`SGLang >= 1.0.0`** paired with Rust **`sglang-router`** and **`SGLang-Omni >= 0.2.0`**.
- **Runtime Architecture:** RadixAttention prefix-KV sharing + **HiCache** host-DRAM KV tier; **Triton LoRA** kernel path benchmarked directly against `csgmv`; **`llguidance`** structured-output grammar backend.

### 3.5 `llama.cpp` + `crates/vox-quantize/src/policy.rs`
- **Minimum Version / CVE Floor:** **`llama.cpp` > commit `55abc39`** (incorporating **PR `#18993`** grammar stack bounds and 2026 server/grammar security advisories).
- **Quantization Policy (`crates/vox-quantize/src/policy.rs`):** 16-bit adapter merge -> **`Q8_0`** or **`Q4_K_M`** (`QuantMixture::Q4KM` upgrades `TensorRole::DownProj`, `VProj`, `Embedding`, and `Output` to `GgmlDType::Q6K`, while `TensorRole::KeepF32` norms/biases/rotary/state-space params remain `F32`; `resolve_dtype` enforces 256-elem k-quant block alignment).
- **Hard Bans:** **Ban `Q3_*` and `Q2_*`** (`Q2K`, `Q3K`) across all Vox MENS exports to prevent refusal-alignment collapse.

### 3.6 Native Candle + `PopuliMesh` (+ Ollama Fallback)
- **Native Candle Inference:** `vox mens serve --port 11435` (`DEFAULT_INFERENCE_PORT`), serving verified bit-exact **`nf4_base_plus_lora_arm v2`** (`CURRENT_ADAPTER_SERVING` in `crates/vox-populi/src/mens/hub_card/facts.rs` and `ADAPTER_SERVING` in `crates/vox-ml-cli/src/commands/mens/item_checkpoint.rs`).
- **Mesh Transport (`PopuliMesh`):** `iroh = "1.1"` QUIC transport (`features = ["tls-ring", "fast-apple-datapath"]` in `Cargo.toml`) with `iroh-mdns-address-lookup = "=0.5.0"`.
- **Offline & Privacy Boundary:** `--offline` loopback-only socket guard + `GET /v1/privacy/ledger` audit endpoint (`privacy_class` tagging in `crates/vox-populi/src/transport/`).
- **Ollama (`127.0.0.1:11434`):** **Fallback-only** target for local GGUF smoke runs; never primary MENS serving path.

---

## 4. Constrained Decoding & `v11.5` Training Stack

### 4.1 Constrained Decoding (`crates/vox-grammar-export/`)
- **Emitters:** `llguidance` Lark/CFG (`lark.rs`, `ebnf.rs`), `x_grammar_2.rs`, `json_schema.rs`, and full-module GBNF replacing the current 33-line expression-only stub in `crates/vox-grammar-export/src/gbnf.rs` (currently gated off in `lib.rs` due to `CVE-2026-2069` until migrated to bounded recursion / `llama.cpp > 55abc39` PR `#18993`).
- **Decoding Protocol:**
  - Leave the `<think>...</think>` reasoning prefix **unconstrained** before engaging CFG/JSON constraints on the post-think code or payload span.
  - Structure JSON schemas **discriminator-first** with exact `": "` separator tokens (e.g., `"required": ["kind", ...]` with `"kind": { "const": "..." }` in `json_schema.rs`) to maximize grammar fast-forwarding and minimize mask-eval overhead.

### 4.2 `v11.5` Candle QLoRA Training Stack
- **Packing & Memory:** Windowed Best-Fit Decreasing (`W-BFD`, `W_BFD_WINDOW_SIZE = 64` in `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/packing.rs`) with `--lora-exclude-lm-head` (`training_config.rs`, `calibration.rs`) and `effective_batch_seqs <= 16`.
- **LoRA Scaling & Targets:** `all-linear` adapter coverage with standard **$\alpha / r = 2.0$** scaling for ranks **$r \in \{16, 32\}$** (`lora_alpha = 32.0` at $r=16$, `64.0` at $r=32$).
- **Loss & Corpus Controls:**
  - `--kl-beta` (`kl_beta` in `training_config.rs`, `finetune_contract.rs`) for chunked full-vocab KL anchoring.
  - `--dpo-beta` (`dpo_beta`, paired with `orpo_lambda > 0.0`) for preference optimization.
  - `SyntaxSpan` causal-shifted token weighting (`ce_mask_align.rs`, `forward.rs`).
  - `--diff-focus-weight` (`compute_post_think_diff_spans`) and `--max-anchor-ratio` (`crates/vox-ml-cli/src/commands/corpus/rust_spoke_mix.rs`) for corrective preference mixing.
