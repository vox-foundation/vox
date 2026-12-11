# Phase 604 Context — Apple Silicon `oMLX` Serving & MLX Adapter Interop (`OMLX-01..04`)

- **Goal:** Integrate Apple Silicon `oMLX` (`127.0.0.1:8000/v1`, SSD+RAM tiered prefix KV cache) across Clavis (`VOX_OMLX_BASE_URL`, `VOX_OMLX_API_KEY`), `ProviderType::OmlxLocal`, `vox-llm-egress`, `vox-orchestrator`, Candle QLoRA -> MLX LoRA adapter export (`adapter_config.json` + `adapters.safetensors`), `vox-ml-cli` 1-GPU Metal preflight, and `oMLX` VLM (`TaskCategory::Visus`) + `/v1/embeddings` + `/v1/rerank` with graceful offline fallback.
- **Constraints:**
  - `A1..A4` active: 0 third-party `Cargo.lock` additions, 0 git mutations, strictly `1` Metal GPU workload at a time.
  - All secret access goes through Clavis (`vox_secrets::resolve_secret`), verified by `vox ci secret-env-guard` & `vox ci secrets-parity`.
  - All LLM/VLM calls stay behind `vox_actor_runtime::llm` / `vox_config::resolve_egress`.
