# Phase 459: Lifecycle/Fallback Config Contract, Daemon Lease Supervisor & Progressive MENS Readiness - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Establish strongly-typed lifecycle, privacy, and fallback operator configuration in `vox-llm-config` and `vox-config`, centralize client harness lease tracking (`LeaseRegistry`) and local model supervision (`LocalModelSupervisor`: `vox mens serve`, Ollama VRAM eviction, and `v11.0` `oMLX` residency coordination) inside `vox-orchestrator-d`, verify shipped `ai/serve` directory resolution (`LADDER-01`), add graceful `/v1/admin/shutdown` teardown, and wire gate-classified multi-family MENS discovery (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`) with live `mens/runs/` readiness auto-promotion. Covers `LIFE-01`, `LIFE-02`, `LIFE-03`, `LIFE-04`, `LADDER-01`, `LADDER-02`, `LADDER-03`.

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Preserve `LADDER-01` as a fast verification-only step because `crates/vox-ml-cli/src/commands/ai/serve/mod.rs:76-95, 111-170, 181-205` already implements `resolve_serve_run_dir_for_path`, `validate_serve_checkpoint`, `derive_served_model_name`, and `serve_fit_note` with passing unit tests at `L381-535`; only add graceful shutdown (`POST /v1/admin/shutdown` + `with_graceful_shutdown`) and multi-family `size_select` compatibility.
- **D-02:** Register `VOX_LOCAL_ENDPOINT`, `VOX_LOCAL_AUTO_LOAD` (`true`), `VOX_LOCAL_KEEP_ALIVE` (`"0"`, `"5m"`, `"30m"`, `"forever"`), `VOX_LOCAL_PREFERRED_BACKEND` (`auto | mens_serve | ollama | omlx`, honoring `v11.0`'s `OmlxLocal`), `VOX_INFERENCE_PRIVACY` (`local_only | mesh_only | any`), and `VOX_CLOUD_FALLBACK_POLICY` (`auto | free_cloud_first | ask_before_cloud | never`) in `crates/vox-llm-config/src/keys.rs` and `crates/vox-config/src/operator_registry.rs`, and reload `~/.vox/config.toml` + `Vox.toml` live on `orch.reload_config` (`0` new raw `std::env::var` reads in consumers).
- **D-03:** Keep `AutonomicLeaseLock` (`crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs`) untouched for background worker single-leader locking (`DAEMON-01`), and build a separate in-memory `LeaseRegistry` (`crates/vox-orchestrator/src/orch_daemon/lease_registry.rs`) tracking client harness leases (`orch.lease.acquire`, `orch.lease.heartbeat`, `orch.lease.release`, plus automatic release on TCP connection close).
- **D-04:** Place shared `LocalModelSupervisor` at L3 (`crates/vox-orchestrator-mcp/src/local_supervisor.rs`) driven by `vox-orchestrator-d` (L5) so `0 -> 1` active leases warms the best fitting `ServeablePassed` local model (when `VOX_LOCAL_AUTO_LOAD=true`), `1 -> 0` leases (after grace window) or `SIGINT`/`SIGTERM` calls `/v1/admin/shutdown` (zero `SIGKILL` unless graceful timeout expires) and evicts Vox-loaded Ollama VRAM models (`GET /api/ps` + `POST /api/generate` `keep_alive: 0`) unless `VOX_LOCAL_KEEP_ALIVE` retains residency, and `vox-gui` forwards `mens_serve_*` + exit lease release through daemon RPCs (including for adopted daemons).
- **D-05:** `LocalModelSupervisor::hot_swap` serializes transitions (drain in-flight -> unload `vox mens serve` / evict Ollama VRAM -> check `oMLX` residency -> verify `read_free_memory()` rebound -> load target) and resolves `:11434`/`:11435` port conflicts while updating `vox_config::inference::record_vox_local_health_snapshot` (`v11.3`).
- **D-06:** Classify MENS runs into `MensCheckpointReadiness` (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`); register ONLY `ServeablePassed` (`GateState::Passed` + `collateral_damage == pass`) in `MensCatalog::refresh`, remove the 6 unconditional phantom specs in `crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs:5-61`, prefer `"qwen3_5_code"` with `"qwen3_code"` fallback in `size_select::{select_size, recheck_before_load}`, and run a periodic `mens/runs/` readiness tick in `LocalModelSupervisor` to auto-promote `Qwen3.5-2B/4B/9B` and `Qwen3.8-27B` upon gate pass.

</decisions>
