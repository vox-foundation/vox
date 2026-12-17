---
phase: 461-populi-mesh-quic-dispatch-and-failover-cascade
plan: 01
type: execute
wave: 1
depends_on: [459-01, 460-01]
files_modified:
  - crates/vox-mesh-transport/src/protocol.rs
  - crates/vox-mesh-transport/src/trust.rs
  - crates/vox-mesh-transport/src/endpoint.rs
  - crates/vox-gui/src/commands/mesh.rs
  - crates/vox-actor-runtime/src/llm/mesh_quic.rs
  - crates/vox-actor-runtime/src/llm/cascade.rs
  - crates/vox-actor-runtime/src/llm/stream.rs
  - crates/vox-actor-runtime/src/llm/chat.rs
  - crates/vox-actor-runtime/src/llm/mod.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs
  - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs
autonomous: true
requirements:
  - MESH-01
  - MESH-02
  - MESH-03
  - MESH-04
---

# Phase 461: Authenticated Populi Mesh LLM Dispatch (`iroh` QUIC) & 3-Tier Pre-First-Token Failover Cascade

## Objective
Synchronize `TrustedNodeRegistry` and `MeshTrust` atomically with immediate QUIC revocation (D-01, `MESH-01`), extend `iroh` QUIC `PROTO = 3` with `MeshInferenceInventory` and streaming `JobRequest::InferChat` wired through `vox_actor_runtime::llm` (D-02, D-03, `MESH-02`), enforce 3-level `VOX_INFERENCE_PRIVACY` across routing and failover (D-04, `MESH-03`), and ship deterministic pre-first-token candidate failover governed by `VOX_CLOUD_FALLBACK_POLICY` with recorded `fallback_hops` (D-05, `MESH-04`).

## Global Constraints
- Zero unauthenticated LAN HTTP exposure for `PopuliMesh`; all peer LLM traffic runs over `MeshTrust`-verified `iroh` QUIC bi-streams.
- Zero direct vendor HTTP calls outside `vox_actor_runtime::llm` / `vox-llm-egress`.
- Keep new `mesh_quic.rs` `< 350` non-blank LoC.
- Run `rustfmt --edition 2024 <file>` on every touched `.rs` file.

---

## Tasks

<task type="auto">
  <name>Task 1: Atomic `TrustedNodeRegistry` + `MeshTrust` Sync & `iroh` QUIC `PROTO=3` `InferChat` Wire [PARALLEL-SAFE — Wave A4]</name>
  <files>
    crates/vox-mesh-transport/src/protocol.rs
    crates/vox-mesh-transport/src/trust.rs
    crates/vox-mesh-transport/src/endpoint.rs
    crates/vox-gui/src/commands/mesh.rs
  </files>
  <action>
    Implement D-01 and the L1 transport wire of D-02 (`MESH-01`, `MESH-02`):
    1. In `crates/vox-mesh-transport/src/trust.rs` and `crates/vox-mesh-transport/src/endpoint.rs`:
       - Add `sync_from_trusted_nodes(&TrustedNodeRegistry)` / `upsert_trusted_peer(node_id, pubkey_hex)` and `revoke_trusted_peer(node_id_or_pubkey)` writing `~/.vox/mesh_trust.json` atomically (`tmp + rename`), plus `MeshEndpoint::disconnect_revoked_peer(pubkey)` closing active QUIC connections immediately on revocation.
    2. In `crates/vox-gui/src/commands/mesh.rs`:
       - Update `trust_mesh_node` and `untrust_mesh_node` (`L56-80`) so mutating `TrustedNodeRegistry` atomically updates `vox_mesh_transport::MeshTrust` in the same call and notifies any active mesh endpoint to drop revoked peer streams.
    3. In `crates/vox-mesh-transport/src/protocol.rs`:
       - Bump `pub const PROTO: u16 = 3;` (`L16`).
       - Define `ModelAdvertisement` (`model_id`, `param_count_b: Option<f32>`, `quantization: Option<String>`, `max_context: u32`, `warm_resident: bool`) and `MeshInferenceInventory` (`models: Vec<ModelAdvertisement>`, `accelerator_free_mb: Option<u64>`, `active_queue_depth: u32`), adding `inference: Option<MeshInferenceInventory>` to `JobResponse::Probed`.
       - Add `JobRequest::InferChat { job_id: JobId, request_json: Vec<u8> }` (carrying serialized OpenAI-compatible `messages`, `model`, `tools`, `temperature`, `max_tokens`, `stream`) and streaming `JobResponse::InferDelta { seq: u32, delta_json: Vec<u8> }` + terminal `JobResponse::InferDone { usage_json: Vec<u8>, ttft_ms: Option<u64>, tpot_ms: Option<f64> }` handled over one authenticated `iroh` bi-stream.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-mesh-transport
    timeout 600s cargo nextest run -p vox-gui mesh
  </verify>
  <done>
    Trusting/untrusting a node updates both `trusted_nodes.json` and `mesh_trust.json` atomically, untrusting closes active `iroh` peer connections in endpoint tests, and `PROTO = 3` postcard round-trips `MeshInferenceInventory` and multi-chunk `InferChat` -> `InferDelta` -> `InferDone` streams cleanly.
  </done>
</task>

<task type="auto">
  <name>Task 2: `vox-actor-runtime::llm` Populi QUIC Streaming Dispatch & Pre-First-Token Failover Engine [PARALLEL-SAFE — Wave B4]</name>
  <files>
    crates/vox-actor-runtime/src/llm/mesh_quic.rs
    crates/vox-actor-runtime/src/llm/cascade.rs
    crates/vox-actor-runtime/src/llm/stream.rs
    crates/vox-actor-runtime/src/llm/chat.rs
    crates/vox-actor-runtime/src/llm/mod.rs
  </files>
  <action>
    Implement D-03 and the L3 runtime failover engine of D-04/D-05 (`MESH-02`, `MESH-03`, `MESH-04`):
    1. Create `crates/vox-actor-runtime/src/llm/mesh_quic.rs` (`< 320` LoC):
       - Implement `mesh_quic_chat` and `mesh_quic_stream` dispatching `LlmConfig` (`provider == "populi_mesh"`, `base_url` encoding `iroh://<peer_id>` or resolved trusted peer endpoint) over `vox_mesh_transport` `JobRequest::InferChat`, converting `InferDelta` frames into `SseDeltaEvent` / `LlmResponse` (preserving `tool_calls`, `prompt_tokens`, `completion_tokens`, `ttft_ms`, `tpot_ms`).
       - Wire `provider == "populi_mesh"` into `llm_chat` (`chat.rs`) and `llm_stream` (`stream.rs`).
    2. In `crates/vox-actor-runtime/src/llm/cascade.rs` and `mod.rs`:
       - Define `FallbackHop` (`from_model`, `from_tier`, `to_model`, `to_tier`, `reason`, `http_status: Option<u16>`, `elapsed_ms: u64`) and `CascadeExecutionOutcome<T>` (`response: T`, `final_config: LlmConfig`, `fallback_hops: Vec<FallbackHop>`, `cloud_consent_required: Option<String>`).
       - Implement `execute_pre_first_token_cascade` enforcing `vox_config::InferencePrivacyMode` (`LocalOnly` strips any non-loopback candidate; `MeshOnly` strips any cloud candidate) and `vox_config::CloudFallbackPolicy`:
         - `Never`: refuses transitions from Local/Mesh to Cloud;
         - `FreeCloudFirst`: reorders fallback cloud candidates so `is_free` cloud models run before metered cloud models;
         - `AskBeforeCloud`: returns `CloudConsentRequired` before dispatching a cloud/paid fallback candidate unless `cloud_consent_granted == true`;
         - `Auto`: cascades directly in ranked score order.
       - Guarantee failover triggers ONLY while `ttft_ms.is_none()` (zero partial tokens emitted to caller).
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-actor-runtime llm
  </verify>
  <done>
    `llm_chat` and `llm_stream` execute `populi_mesh` turns over in-process `iroh` loopback peers with tool calls and streaming deltas, `LocalOnly` and `MeshOnly` block unauthorized egress with `0` packets, and `execute_pre_first_token_cascade` fails over across pre-first-token `429`/`5xx`/timeout/unreachable errors while halting mid-stream if `ttft_ms.is_some()`.
  </done>
</task>

<task type="auto">
  <name>Task 3: Remove `VOX_LOCAL_PREFERRED_TASKS` Hijack & Wire Ranked Pre-First-Token Cascade + `ask_before_cloud` HITL into Chat Loop [PARALLEL-SAFE — Wave C1a]</name>
  <files>
    crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs
    crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs
    crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs
  </files>
  <action>
    Implement `SCORE-01` (`resolve.rs` hijack removal) and `MESH-04` (`try_agent_turn.rs` / `salvage_and_stream.rs`; co-scheduled in Wave C1 with Phase 462 Task 2a):
    1. In `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs`:
       - Remove `VOX_LOCAL_PREFERRED_TASKS` (`L198, 463-466`) and the pre-`decide()` `if vox_local_route_preferred { ... return Ok(...) }` short-circuit (`L627-649`) so ALL unpinned turns pass through `decide(&req, &registry)`.
       - Extend `McpModelChoice` to carry `decision: Option<ModelSelectionDecision>` (including ranked `top_candidates` and `exclusions`) so `try_agent_turn` receives the turn's ranked fallback list `[#1, #2, #3, ...]`.
    2. In `crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs` and `salvage_and_stream.rs`:
       - Build ranked `LlmConfig` candidates from `decision.top_candidates` (filtered by `InferencePrivacyMode` and `CloudFallbackPolicy`).
       - Execute pre-first-token failover via `execute_pre_first_token_cascade`: on `429`, record `Retry-After` cooldown on `ModelRegistry::record_rate_limit_429`; on `CloudConsentRequired` (`VOX_CLOUD_FALLBACK_POLICY=ask_before_cloud`), emit a structured HITL approval prompt (`pending_approvals`) before dispatching any cloud/paid model; record all `fallback_hops` onto `AgentTurnResult`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator-mcp model_route_policy
    timeout 600s cargo nextest run -p vox-orchestrator-mcp try_agent_turn
  </verify>
  <done>
    `VOX_LOCAL_PREFERRED_TASKS` short-circuit is gone, unpinned `CodeGen` turns score through `decide()`, pre-first-token failures cascade across ranked candidates recording `fallback_hops` and `429` cooldowns, and `ask_before_cloud` gates cloud egress behind HITL confirmation.
  </done>
</task>
