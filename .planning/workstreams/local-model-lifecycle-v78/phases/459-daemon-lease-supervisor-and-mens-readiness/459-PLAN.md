---
phase: 459-daemon-lease-supervisor-and-mens-readiness
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/vox-llm-config/src/keys.rs
  - crates/vox-config/src/operator_registry.rs
  - crates/vox-config/src/inference.rs
  - crates/vox-orchestrator/src/route_policy.rs
  - crates/vox-ml-cli/src/commands/ai/serve/mod.rs
  - crates/vox-ml-cli/src/commands/ai/serve/handlers.rs
  - crates/vox-populi/src/mens/tensor/size_select.rs
  - crates/vox-orchestrator/src/catalog.rs
  - crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs
  - crates/vox-orchestrator/src/orch_daemon/lease_registry.rs
  - crates/vox-orchestrator/src/orch_daemon/mod.rs
  - crates/vox-orchestrator-mcp/src/local_supervisor.rs
  - crates/vox-orchestrator-mcp/src/lib.rs
  - crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs
  - crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs
  - crates/vox-gui/src/commands/mens_serve.rs
  - crates/vox-gui/src/commands/daemon.rs
autonomous: true
requirements:
  - LIFE-01
  - LIFE-02
  - LIFE-03
  - LIFE-04
  - LADDER-01
  - LADDER-02
  - LADDER-03
---

# Phase 459: Lifecycle/Fallback Config Contract, Daemon Lease Supervisor & Progressive MENS Readiness

## Objective
Deliver typed local-lifecycle/privacy/fallback config keys (`LIFE-01`, D-02), verify shipped `ai/serve` directory resolution (`LADDER-01`, D-01) while adding graceful `/v1/admin/shutdown` (`LIFE-03`) and multi-family `size_select` (`LADDER-03`), filter `MensCatalog` to `ServeablePassed` checkpoints with phantom-seed removal and live readiness promotion (`LADDER-02`, `LADDER-03`, D-06), and centralize lease-counted local model supervision + Ollama VRAM eviction + hot-swap inside `vox-orchestrator-d` (`LIFE-02..04`, D-03..D-05).

## Global Constraints
- Zero new crates or dependencies in `Cargo.toml` / `Cargo.lock`.
- Full `docs/src/architecture/layers.toml` compliance (`vox-llm-config` L0, `vox-config` L2, `vox-orchestrator` / `vox-orchestrator-mcp` / `vox-populi` L3, `vox-gui` / `vox-orchestrator-d` L5).
- Keep every newly created `.rs` module `< 400` non-blank LoC.
- Do NOT modify or regress `v11.3`'s `AutonomicLeaseLock` (`autonomic_worker.rs`) or `cached_vox_local_health_snapshot` (`inference.rs:388-420`).
- Run `rustfmt --edition 2024 <file>` on every touched `.rs` file; never run `cargo fmt` or `git commit`.

---

## Tasks

<task type="auto">
  <name>Task 1: Typed Lifecycle, Privacy & Cloud Fallback Config Keys [PARALLEL-SAFE — Wave A1]</name>
  <files>
    crates/vox-llm-config/src/keys.rs
    crates/vox-config/src/operator_registry.rs
    crates/vox-config/src/inference.rs
    crates/vox-orchestrator/src/route_policy.rs
  </files>
  <action>
    Implement D-02 (`LIFE-01`, plus the 3-tier `InferencePrivacy` type needed by `MESH-03` consumers):
    1. In `crates/vox-llm-config/src/keys.rs`, register `LlmConfigKey` entries in `LLM_CONFIG_KEYS` (`Persistence::FlatToml`) for:
       - `VOX_LOCAL_ENDPOINT` (`Kind::Url`, default `""`, hint `"Explicit loopback or LAN URL for vox mens serve; empty probes :11434 then :11435"`),
       - `VOX_LOCAL_AUTO_LOAD` (`Kind::Bool`, default `"true"`),
       - `VOX_LOCAL_KEEP_ALIVE` (`Kind::String`, default `"0"`, hint `"0 (unload on last harness lease), duration (5m, 30m), or forever"`),
       - `VOX_LOCAL_PREFERRED_BACKEND` (`Kind::Enum`, default `"auto"`, options `&["auto", "mens_serve", "ollama", "omlx"]`),
       - `VOX_INFERENCE_PRIVACY` (`Kind::Enum`, default `"any"`, options `&["any", "mesh_only", "local_only"]`),
       - `VOX_CLOUD_FALLBACK_POLICY` (`Kind::Enum`, default `"auto"`, options `&["auto", "free_cloud_first", "ask_before_cloud", "never"]`).
    2. In `crates/vox-config/src/operator_registry.rs` and `crates/vox-config/src/inference.rs`, expose strongly-typed enums and readers (`LocalKeepAlivePolicy`, `LocalPreferredBackend`, `InferencePrivacyMode::{Any, MeshOnly, LocalOnly}`, `CloudFallbackPolicy::{Auto, FreeCloudFirst, AskBeforeCloud, Never}`) resolving precedence `env/Clavis override -> ~/.vox/config.toml & Vox.toml -> default`, plus `reload_flat_user_llm_config()` so `vox_local_endpoint_probe_candidates()` and policy readers refresh without raw `std::env::var` bypasses.
    3. In `crates/vox-orchestrator/src/route_policy.rs`, add `InferencePrivacyMode` support (`inference_privacy_mode()`, `is_loopback_local_provider` = `Ollama | VoxLocal | OmlxLocal`, `privacy_allows_model(m, mode)` where `LocalOnly` allows ONLY loopback providers and excludes `PopuliMesh`, `MeshOnly` allows loopback + `PopuliMesh`, and `Any` allows all). Update `privacy_allows_model_for_mode(m, local_only)` so `local_only == true` delegates to `InferencePrivacyMode::LocalOnly`, updating unit tests at `route_policy.rs:150-200`.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-llm-config -p vox-config
    timeout 600s cargo nextest run -p vox-orchestrator route_policy
  </verify>
  <done>
    All 6 keys resolve from `~/.vox/config.toml` and `Vox.toml` with typed enums, `LocalKeepAlivePolicy` parses `"0"`, `"5m"`, `"30m"`, `"forever"`, and `InferencePrivacyMode::LocalOnly` excludes `ProviderType::PopuliMesh` while `MeshOnly` permits loopback + `PopuliMesh` and blocks cloud.
  </done>
</task>

<task type="auto">
  <name>Task 2: Verify LADDER-01, Add `ai/serve` Graceful Shutdown & Multi-Family `size_select` [PARALLEL-SAFE — Wave A2]</name>
  <files>
    crates/vox-ml-cli/src/commands/ai/serve/mod.rs
    crates/vox-ml-cli/src/commands/ai/serve/handlers.rs
    crates/vox-populi/src/mens/tensor/size_select.rs
  </files>
  <action>
    Implement D-01, `LIFE-03` (`vox-ml-cli` side), and `LADDER-03` (`size_select` side):
    1. **Fast Verification (`LADDER-01`, D-01):** Confirm `resolve_serve_run_dir_for_path`, `validate_serve_checkpoint`, `derive_served_model_name`, and `serve_fit_note` in `crates/vox-ml-cli/src/commands/ai/serve/mod.rs:111-205, 467-535` remain intact and pass their unit tests (`validate_serve_checkpoint_reads_manifest_from_directory_and_accepts_hf_base`, `derive_served_model_name_preserves_dots_and_hf_repo_names`). Do NOT rewrite them.
    2. **Graceful Shutdown (`LIFE-03`):** In `crates/vox-ml-cli/src/commands/ai/serve/{mod.rs,handlers.rs}`, add a `tokio::sync::Notify` shutdown handle on `handlers::AppState`, mount loopback-checked `POST /v1/admin/shutdown` (`ConnectInfo<SocketAddr>` or loopback header/bind guard) that triggers the shutdown notify and closes the worker `mpsc::Sender` cleanly so GPU handles drop without `SIGKILL`, and pass `with_graceful_shutdown` (combining `tokio::signal::ctrl_c()` / Unix `SIGTERM` and `/v1/admin/shutdown`) to `axum::serve(listener, app)` at `ai/serve/mod.rs:240`.
    3. **Multi-Family Ladder Fallback (`LADDER-03`):** In `crates/vox-populi/src/mens/tensor/size_select.rs:192-252`, update `select_size` and `recheck_before_load` to try `"qwen3_5_code"` when present in `overlay` (covering `0.8B/2B/4B/9B/27B`) and fall back cleanly to `"qwen3_code"` (`0.6B/1.7B/4B/8B/14B/32B`) when `"qwen3_5_code"` is absent or explicit pin belongs to `qwen3_code`, preserving all existing `qwen3_code` pin tests.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-ml-cli --features execution-api serve
    timeout 600s cargo nextest run -p vox-populi --features mens-train size_select
  </verify>
  <done>
    Existing `LADDER-01` unit tests pass, `POST /v1/admin/shutdown` gracefully terminates `axum::serve` and drops the worker channel in unit tests without `SIGKILL`, and `size_select` resolves both `qwen3_5_code` (`Qwen3.5-*` / `Qwen3.8-27B`) and `qwen3_code` (`Qwen3-*`) rungs.
  </done>
</task>

<task type="auto">
  <name>Task 3: Gate-Classified `MensCatalog` Readiness & Phantom Local Seed Removal [PARALLEL-SAFE — Wave B1a]</name>
  <files>
    crates/vox-orchestrator/src/catalog.rs
    crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs
  </files>
  <action>
    Implement D-06 (`LADDER-02`):
    1. In `crates/vox-orchestrator/src/catalog.rs`, add `MensCheckpointReadiness` (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`) and `MensCatalog::inspect_readiness(&self) -> Result<Vec<MensRunStatusEntry>, anyhow::Error>`:
       - `ServeablePassed`: `mens_run_dir_is_listable(&path)` is true AND (`gate_receipt.json` `overall_passed == true` OR `spoke_gates.json` `spoke_gates_overall_pass`) AND (`collateral_damage_report.json` passed or not failed when present).
       - `TrainedUngated`: `mens_run_dir_is_listable(&path)` is true, but passing gate receipt has not landed yet (e.g., `qwen3.5-2b/4b/9b` before gate evaluation).
       - `TrainingInProgress`: directory exists under `mens/runs/` with `training_manifest.json` or `checkpoint-*` / active `train_log.jsonl` without finalized `candle_qlora_adapter.safetensors` + gate pass (e.g., `qwen3.8-27b` mid-run).
       - `HubPullablePassed`: listed as passed in `ladder_index.json` / `hub_repo` (`SIZES` + `LEGACY_SIZES`) when not yet present under local `mens/runs/`.
    2. Update `MensCatalog::refresh(&self)` (`catalog.rs:1379-1451`) so ONLY `MensCheckpointReadiness::ServeablePassed` checkpoints are emitted into live `ModelRegistry` routing (`QualitySource::Measured` from `read_intelligence_index_from_dir`), preventing ungated checkpoints from failing `vox mens serve` at boot while keeping `inspect_readiness()` available for CLI/MCP/GUI status DTOs.
    3. In `crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs:5-61`, turn `register_mens_local_candidates` into a no-op (or remove the 6 hardcoded phantom `mens/runs/qwen3_27b_metal_check/*` and `vox-mens-8b-v0.6` entries so only real gate-passed or calibrated `register_calibrated_mens_adapter` specs enter `ModelRegistry`), updating affected tests.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator mens
  </verify>
  <done>
    `MensCatalog::refresh` emits only `ServeablePassed` checkpoints, `inspect_readiness` classifies all 4 states accurately in tempdir tests (including simulated promotion from `TrainedUngated` to `ServeablePassed` when `gate_receipt.json` lands), and zero phantom `qwen3_27b_metal_check` entries are seeded into `ModelRegistry`.
  </done>
</task>

<task type="auto">
  <name>Task 4: Daemon `LeaseRegistry`, `LocalModelSupervisor`, Ollama VRAM Eviction, Hot-Swap & Readiness Watcher [PARALLEL-SAFE — Wave B2]</name>
  <files>
    crates/vox-orchestrator/src/orch_daemon/lease_registry.rs
    crates/vox-orchestrator/src/orch_daemon/mod.rs
    crates/vox-orchestrator-mcp/src/local_supervisor.rs
    crates/vox-orchestrator-mcp/src/lib.rs
    crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs
    crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs
    crates/vox-gui/src/commands/mens_serve.rs
    crates/vox-gui/src/commands/daemon.rs
  </files>
  <action>
    Implement D-02 (`orch.reload_config`), D-03, D-04, D-05, and D-06 watcher (`LIFE-02`, `LIFE-03`, `LIFE-04`, `LADDER-03`):
    1. Create `crates/vox-orchestrator/src/orch_daemon/lease_registry.rs` (`< 250` LoC): thread-safe `LeaseRegistry` tracking `(lease_id, client_kind, pid, expires_at)` with `acquire`, `heartbeat`, `release`, `release_conn_leases(conn_id)`, and transition hooks (`Transition::FirstLeaseAcquired`, `Transition::LastLeaseReleased`). Wire JSON-RPC methods `orch.lease.acquire`, `orch.lease.heartbeat`, `orch.lease.release`, and `orch.lease.list` + TCP disconnect cleanup and live `~/.vox/config.toml` reload on `orch.reload_config` in `crates/vox-orchestrator/src/orch_daemon/mod.rs`.
    2. In `crates/vox-orchestrator-mcp/src/llm_bridge/providers/probe.rs`, add `probe_ollama_ps(client, base_url)` (`GET /api/ps`) and `evict_ollama_model(client, base_url, model_tag)` (`POST /api/generate` with `{"model": tag, "keep_alive": 0}`).
    3. Create `crates/vox-orchestrator-mcp/src/local_supervisor.rs` (`< 380` LoC): `LocalModelSupervisor` managing staged `vox-ml-cli mens serve` (`resolve_managed_binary_path`), tracking Vox-warmed Ollama models, updating `vox_config::inference::record_vox_local_health_snapshot`, and providing:
       - `on_first_lease()`: warms configured or best-fitting `ServeablePassed` model when `VOX_LOCAL_AUTO_LOAD == true` (resolving `:11434` vs `:11435` conflict automatically and respecting `oMLX` residency).
       - `on_last_lease_or_shutdown(immediate)`: honors `VOX_LOCAL_KEEP_ALIVE` (`0` = grace window unload; duration = timer; `forever` = retain unless `immediate` daemon shutdown), calling `POST /v1/admin/shutdown` on `vox mens serve` (waiting gracefully before fallback terminate) and `evict_ollama_model` (`keep_alive: 0`) on Vox-loaded Ollama tags.
       - `hot_swap(target_model, backend)`: serializes under an async mutex: drain active turn counter -> unload/evict current runtime -> poll `read_free_memory()` rebound -> start target runtime.
       - `poll_mens_runs_promotion()`: periodic tick scanning `MensCatalog::inspect_readiness()`; when a `Qwen3.5-2B/4B/9B` or `Qwen3.8-27B` directory transitions to `ServeablePassed`, registers it into `Orchestrator::models_handle()` immediately with zero restart.
    4. Wire `LocalModelSupervisor` + `SIGINT`/`SIGTERM` graceful shutdown into `crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs`, and update `crates/vox-gui/src/commands/{daemon.rs,mens_serve.rs}` so Axis GUI acquires a daemon lease on startup, releases its lease on `RunEvent::Exit` (even when attached to an adopted daemon!), and routes `mens_serve_{status,start,stop}` through the daemon supervisor when connected.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator orch_daemon
    timeout 600s cargo nextest run -p vox-orchestrator-mcp local_supervisor
    timeout 600s cargo nextest run -p vox-gui mens_serve
  </verify>
  <done>
    `0 -> 1` lease auto-warms when enabled, `1 -> 0` lease or daemon shutdown calls `/v1/admin/shutdown` and Ollama `keep_alive: 0` eviction (unless `VOX_LOCAL_KEEP_ALIVE` retains residency), `hot_swap` serializes unload -> memory rebound -> load without double-VRAM spikes, `orch.reload_config` updates live policy, and `poll_mens_runs_promotion` promotes newly gated runs into `ModelRegistry`.
  </done>
</task>
