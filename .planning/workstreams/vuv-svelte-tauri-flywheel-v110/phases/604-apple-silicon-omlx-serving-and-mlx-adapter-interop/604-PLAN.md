# Phase 604 Plan — Apple Silicon `oMLX` Serving & MLX Adapter Interop (`OMLX-01..04`)

1. **`OMLX-01` (`ProviderType::OmlxLocal`, Clavis, Egress, & Prefix KV Cache):**
   - `crates/vox-secrets/src/spec/{ids.rs,registry/llm.rs}` + `docs/src/reference/secrets-ssot.md`: `VoxOmlxBaseUrl` (`VOX_OMLX_BASE_URL`), `VoxOmlxApiKey` (`VOX_OMLX_API_KEY`), synced via `vox ci secrets-contracts` + `secrets-parity` + `secret-env-guard`.
   - `contracts/orchestration/providers.v1.yaml` + `crates/vox-orchestrator-types/{build.rs,src/lib.rs}` + `crates/vox-config/src/resolve_egress.rs` + `crates/vox-orchestrator/` + `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/context_and_memo.rs`: register `ProviderType::OmlxLocal`, `ChatRouteBackend::OmlxLocal`, `127.0.0.1:8000/v1` default egress resolution, zero-spend local routing, and `provider_uses_prefix_kv_cache = true`.
2. **`OMLX-02` (Deterministic Candle QLoRA -> MLX LoRA Exporter):**
   - `crates/vox-hf-layout/src/` + `crates/vox-plugin-mens-candle-core/src/`: deterministic export of Candle `candle_qlora_adapter.safetensors` + `adapter_manifest.json` -> MLX LoRA `adapter_config.json` + `adapters.safetensors` verified by tensor shape, dtype, and key-mapping tests.
3. **`OMLX-03` (`EnginePool` Multi-Spoke Adapter Routing & `vox-ml-cli` Metal Residency Preflight):**
   - `vox-orchestrator`: route multi-spoke (`vox-lang`, `harness`, `vox-arch`, `oratio`) adapter IDs dynamically through `oMLX` `EnginePool` (`ProviderType::OmlxLocal`).
   - `vox-ml-cli`: preflight active `oMLX` Metal residency before launching Candle Metal training/eval (`1` Metal GPU job at a time).
4. **`OMLX-04` (`oMLX` VLM `TaskCategory::Visus` + `/v1/embeddings` + `/v1/rerank` + Offline Fallback):**
   - `vox_llm_egress`, `vox_actor_runtime::llm`, and `vox-search`: multimodal VLM support (`TaskCategory::Visus`), `/v1/embeddings` + `/v1/rerank` support, and graceful fallback when `oMLX` is offline.
