---
phase: 696
plan: "01"
subsystem: mesh-orchestrator-audit
status: complete
completed: 2026-12-24
requirements:
  - AUDIT-01
  - AUDIT-02
  - AUDIT-03
artifacts:
  - .planning/mesh-audit/MESH_REALITY_VS_FANTASY.md
  - docs/src/architecture/mesh-orchestrator-reality-audit-2026.md
---

# Phase 696 Summary: Reality-vs.-Fantasy Forensic Audit & Parallel Crate Plan

Completed the read-only forensic call-graph audit across `vox-mesh-transport`, `vox-populi`, `vox-plugin-populi-mesh`, `vox-actor-runtime`, `vox-orchestrator`, `vox-orchestrator-d`, `vox-orchestrator-mcp`, and 8 non-archive `docs/src/` design docs (`archive/` never read).

## Key Verified Findings
- **Transport split-brain & fake loopback:** `run_default_mesh_loopback()` (`mesh_quic.rs:253-276`) fakes LLM output with `12`/`8` tokens because 0 prod callers invoke `register_mesh_quic_handler`. `vox-plugin-populi-mesh` is an orphaned diverged fork of `vox-populi::transport`.
- **Telemetry blind spots:** `loaded_llm_models` is never populated outside unit tests; Linux DRM & Windows fallback hardcode `vram_mb: 0`; `HardwareRegistry::monitor()` returns `None` off macOS.
- **Fencing & cancellation holes:** `RemoteTaskResult` lacks `lease_id`/`fencing_epoch`; `drain_populi_remote_task_results` (`mesh.rs:324-340`) skips `idempotency_key` verification when `delegate` is `None` after local fallback; `remote_worker.rs:641` drops all non-`REMOTE_TASK_ENVELOPE_TYPE` inbox rows (ignoring `RemoteTaskCancel`).
- **Orchestrator loops & crons:** `vox-orchestrator-d` never calls `spawn_background_tasks()`; zero `CancellationToken` uses exist; `observer_loop.rs` uses `MissedTickBehavior::Burst` and spams `SocratesResearchRequest` every idle tick; `models/autonomic.rs` has no cron scheduler.
- **Clutch & cascade:** `CloudFallbackPolicy` + `execute_pre_first_token_cascade` (`cascade.rs:91-214`) have 0 production callers; MCP `llm_bridge` bypasses `vox_actor_runtime::llm` with raw `reqwest::Client`.

## Next Phase
Phase 697 (`Slice 1 — Carbon` Foundation): shared wire contracts (`fencing_epoch: u64`, BLAKE3 `idempotency_key`, `TaskResourceProfile`), lease fencing enforcement, idempotency ledger, and Tier-1 real-socket multi-process + OpenRouter fault HTTP harness.
