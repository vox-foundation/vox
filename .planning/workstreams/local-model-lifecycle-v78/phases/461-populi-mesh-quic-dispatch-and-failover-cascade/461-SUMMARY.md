# Phase 461 Summary — Authenticated Populi Mesh LLM Dispatch (`iroh` QUIC) & 3-Tier Pre-First-Token Failover Cascade

- Synced peer trust + QUIC inference dispatch (`JobRequest::Probe`, `JobRequest::InferChat`) across `vox-mesh-transport`, `vox-actor-runtime::llm`, and `vox-orchestrator-mcp` failover cascade respecting `VOX_INFERENCE_PRIVACY` and `VOX_CLOUD_FALLBACK_POLICY`.
