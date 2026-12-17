# Phase 461: Authenticated Populi Mesh LLM Dispatch (`iroh` QUIC) & 3-Tier Pre-First-Token Failover Cascade - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Unify peer trust synchronization between Axis GUI / CLI (`TrustedNodeRegistry`) and `iroh` QUIC (`MeshTrust`), bump the Populi QUIC wire protocol (`PROTO = 3`) with `MeshInferenceInventory` probing and streaming `JobRequest::InferChat` (`ChatMessage` + tool schemas -> delta chunks + usage/TTFT/TPOT) routed cleanly through `vox_actor_runtime::llm`, enforce 3-tier `VOX_INFERENCE_PRIVACY` (`local_only | mesh_only | any`), and execute deterministic pre-first-token (`ttft_ms.is_none()`) candidate failover governed by `VOX_CLOUD_FALLBACK_POLICY`. Covers `MESH-01`, `MESH-02`, `MESH-03`, `MESH-04` (plus the `resolve.rs` `VOX_LOCAL_PREFERRED_TASKS` bypass removal for `SCORE-01`).

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Trusting or revoking a peer via GUI (`crates/vox-gui/src/commands/mesh.rs`) or CLI (`vox auth trust` / `untrust`) must atomically synchronize `vox_identity::TrustedNodeRegistry` (`~/.vox/trusted_nodes.json`) and `vox_mesh_transport::MeshTrust` (`~/.vox/mesh_trust.json`), and revoking a peer immediately closes any active `iroh` QUIC connections/streams for that peer endpoint ID.
- **D-02:** Bump `vox_mesh_transport::protocol::PROTO` from `2` to `3`: extend `JobResponse::Probed` with `inference: Option<MeshInferenceInventory>` (`models: Vec<ModelAdvertisement>` carrying `model_id`, `param_count_b`, `quantization`, `warm_resident: bool`, plus `accelerator_free_mb`, `active_queue_depth`), and add `JobRequest::InferChat` + `JobResponse::InferDelta` / `JobResponse::InferDone` postcard frames over authenticated `iroh` QUIC bi-streams.
- **D-03:** Route `ProviderType::PopuliMesh` exclusively through the model-agnostic facade `vox_actor_runtime::llm` (`mesh_quic.rs`), registering discovered trusted peer models into `PopuliMeshCatalog` / `ModelRegistry` with peer latency, VRAM headroom, and warm residency signals.
- **D-04:** Enforce `InferencePrivacyMode` across `decide()`, `ranking.rs`, `resolve.rs`, and pre-first-token failover: `LocalOnly` allows ONLY loopback (`VoxLocal`, `Ollama`, `OmlxLocal` — `0` mesh or cloud packets), `MeshOnly` allows loopback + authenticated `PopuliMesh` (`0` cloud packets), and `Any` allows all tiers.
- **D-05:** Pre-first-token (`ttft_ms.is_none()`) failures (`unreachable`, `timeout`, `429` — recording `Retry-After` cooldown — `5xx`, OOM/saturation) cascade across `decide()`'s ranked top-N candidates (`Local <-> Trusted Mesh <-> Free Cloud <-> Paid Cloud`) via `vox_actor_runtime::llm` and `try_agent_turn.rs`, honoring `CloudFallbackPolicy` (`auto`, `free_cloud_first` sorting free cloud ahead of paid cloud on fallback, `ask_before_cloud` pausing for HITL approval before cloud/paid egress, `never` halting before cloud egress) and recording structured `FallbackHopDto` entries; once `ttft_ms.is_some()` (tokens already streamed), never silently splice mid-sentence.

</decisions>
