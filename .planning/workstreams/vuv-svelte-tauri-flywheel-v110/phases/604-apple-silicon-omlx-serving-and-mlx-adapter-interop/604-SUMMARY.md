# Phase 604 Summary — Apple Silicon `oMLX` Serving & MLX Adapter Interop (`OMLX-01..04`)

## Outcome
Phase 604 is complete (`4/4` requirements verified green). Apple Silicon `oMLX` is integrated as a first-class zero-spend local provider (`ProviderType::OmlxLocal`, `ChatRouteBackend::OmlxLocal`), multi-spoke `EnginePool` adapter router, Metal residency conflict guard for Candle QLoRA training, deterministic Candle QLoRA -> MLX LoRA exporter, and multimodal VLM / `/v1/embeddings` / `/v1/rerank` client with offline fallback.

## Delivered Artifacts
- **`OMLX-01` (`ProviderType::OmlxLocal`, Clavis, Egress, & Prefix KV Cache):**
  - `crates/vox-secrets/src/spec/{ids.rs,registry/llm.rs}`, `docs/src/reference/secrets-ssot.md`: Registered `SecretId::VoxOmlxBaseUrl` (`VOX_OMLX_BASE_URL`) and `SecretId::VoxOmlxApiKey` (`VOX_OMLX_API_KEY`), passing `secrets-contracts`, `secrets-parity`, and `secret-env-guard`.
  - `contracts/orchestration/providers.v1.yaml`, `crates/vox-orchestrator-types/{build.rs,src/lib.rs}`: Added `ProviderType::OmlxLocal` and `ChatRouteBackend::OmlxLocal` (`("omlx", "local")`).
  - `crates/vox-config/src/{inference.rs,lib.rs,resolve_egress.rs}`: Added `OMLX_BASE_URL_DEFAULT` (`127.0.0.1:8000/v1`), `normalize_omlx_v1_base`, `omlx_base_url`, `omlx_chat_completions_url`, `omlx_anthropic_messages_url`, `omlx_embeddings_url`, `omlx_rerank_url`, and `"omlx" | "omlx_local"` egress resolution.
  - `crates/vox-orchestrator/src/...`, `crates/vox-orchestrator-mcp/src/...`, `crates/vox-cli-research/src/...`, `crates/vox-research-shim/src/...`: Propagated `ProviderType::OmlxLocal` / `ModelRouteBackend::OmlxLocal` across routing, privacy gates, scoring, MCP endpoints/auth, and `provider_uses_prefix_kv_cache` (`true` for `"omlx" | "omlx_local"`).
- **`OMLX-02` (Deterministic Candle QLoRA -> MLX LoRA Exporter):**
  - `crates/vox-hf-layout/src/lib.rs`: Added `MlxLoraParameters`, `MlxLoraAdapterConfig`, and `candle_weight_key_to_mlx_lora_pair` (preserving `model.layers.*` / `model.language_model.layers.*` and skipping vision/MTP keys).
  - `crates/vox-plugin-mens-candle-core/src/{lib.rs,mlx_export.rs}`: Added `export_candle_qlora_to_mlx` exporting `adapters.safetensors` (`BTreeMap`-ordered `[rank, in]`/`[out, rank]` -> `[in, rank]`/`[rank, out]` transpositions preserving `F32`/`BF16`/`F16`) and `adapter_config.json`, verified numerically (`< 1e-5`) and byte-for-byte deterministically across runs.
- **`OMLX-03` (`EnginePool` Multi-Spoke Adapter Routing & Metal Residency Preflight):**
  - `crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs`: Added `OmlxSpokeSlot`, `ModelRegistry::register_omlx_engine_pool_spokes`, and `ModelRegistry::select_omlx_engine_pool_adapter` covering `VoxLang`, `AgentHarness` (including `SelectionIntent::context_condense()`), `RustWorkspace`, `McpToolChain`, and multimodal `TaskCategory::Visus` slots.
  - `crates/vox-ml-cli/src/commands/mens/{preflight.rs,populi/train_arm.rs}`: Added `targets_apple_metal_gpu` and `preflight_omlx_metal_residency` (`GET {base}/models`, `.no_proxy()`, failing closed when `oMLX` has active Metal models loaded) before local Metal Candle training.
- **`OMLX-04` (`oMLX` VLM, `/v1/embeddings`, `/v1/rerank`, & Offline Fallback):**
  - `crates/vox-llm-egress/src/{wire.rs,lib.rs}`: Added `RerankScore`, `rerank_once` (`/v1/rerank` through `vox_http_client::client()` + AIMD `throttle`), and multimodal `image_url` + `/v1/rerank` wire mock tests.
  - `crates/vox-actor-runtime/src/llm/{embed.rs,mod.rs}`: Wired `"omlx" | "omlx_local"` `/v1/embeddings` and `llm_rerank` with warning-logged deterministic `local_embed_text` / `local_rerank_documents` fallback when `oMLX` is unreachable.
  - `crates/vox-search/src/embeddings.rs`: Added `EmbeddingService::rerank_passages` delegating to `vox_actor_runtime::llm::llm_rerank` with offline deterministic fallback test.
