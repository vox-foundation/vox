---
phase: 463-workbench-lifecycle-controls-and-cli-mcp-parity
plan: 01
type: execute
wave: 1
depends_on: [459-01, 460-01, 461-01, 462-01]
files_modified:
  - crates/vox-cli-research/src/model/local.rs
  - crates/vox-cli-research/src/model/mod.rs
  - crates/vox-orchestrator-mcp/src/local_model_tools.rs
  - crates/vox-orchestrator-mcp/src/models_tools.rs
  - crates/vox-orchestrator-mcp/src/registry.rs
  - crates/vox-orchestrator-mcp/src/dispatch.rs
  - contracts/operations/catalog.v1.yaml
  - crates/vox-gui/ui/src/transport.ts
  - crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx
  - crates/vox-gui/ui/src/components/layout/BottomStatusBar.tsx
  - crates/vox-gui/ui/src/components/layout/BottomStatusBarRoutingPopover.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/MensServePanel.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/RoutingExplainer.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.test.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/HybridComputeNodeCard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts
  - crates/vox-gui/ui/src/components/surfaces/Populi/PopuliMeshBentoView.test.tsx
autonomous: true
requirements:
  - LADDER-04
  - PROV-04
---

# Phase 463: Cross-Surface Local/Mesh/Cloud Workbench Controls & CLI/MCP Parity

## Objective
Ship `vox model local {status, up, down, swap, pull}` and `vox_local_model_{status,up,down,swap,pull}` MCP tools synced in `contracts/operations/catalog.v1.yaml` (D-01, `LADDER-04`), and wire 1-click daemon-backed local model lifecycle controls, readiness badges, accurate tier cost labels, interactive status-bar routing/lease/credit popover, empirical spoke badges, and Populi Mesh peer probe/pin actions across Axis GUI surfaces (D-02..D-04, `PROV-04`).

## Global Constraints
- Never hand-edit `crates/vox-gui/ui/src/generated/vuv/ModelsVuvDeck.tsx` (`vox ci gui-vuv-sync --check` enforced).
- Add rows to `contracts/operations/catalog.v1.yaml` with targeted sorted edits only; never re-serialize or re-sort the file (`git diff --numstat -- contracts/operations/catalog.v1.yaml` must show tens of lines, not thousands).
- `0` raw `<select>` or `<input type="range">` controls (use `VoxSelect` / `Switch`), `0` raw emojis, `0` direct `invoke`/`listen` outside `transport.ts`, and `< 400` LoC for every newly created `.rs`/`.tsx` module.

---

## Tasks

<task type="auto">
  <name>Task 1: CLI `vox model local` & MCP `vox_local_model_*` Operations Catalog Parity [PARALLEL-SAFE — Wave C3]</name>
  <files>
    crates/vox-cli-research/src/model/local.rs
    crates/vox-cli-research/src/model/mod.rs
    crates/vox-orchestrator-mcp/src/local_model_tools.rs
    crates/vox-orchestrator-mcp/src/models_tools.rs
    crates/vox-orchestrator-mcp/src/registry.rs
    crates/vox-orchestrator-mcp/src/dispatch.rs
    contracts/operations/catalog.v1.yaml
  </files>
  <action>
    Implement D-01 (`LADDER-04`):
    1. Create `crates/vox-orchestrator-mcp/src/local_model_tools.rs` (`< 320` LoC) exposing typed `JsonSchema` params and handlers for:
       - `vox_local_model_status`: returns active backend (`mens_serve | ollama | omlx | offline`), loaded model slug, port, active harness lease count, free/used VRAM MB, lifecycle config (`auto_load`, `keep_alive`, `preferred_backend`), and `MensCatalog::inspect_readiness()` ladder statuses (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`).
       - `vox_local_model_up`: warms explicit `model_id` or best-fitting `ServeablePassed` model via `LocalModelSupervisor`.
       - `vox_local_model_down`: drains and gracefully unloads `vox mens serve` (`/v1/admin/shutdown`) and evicts Vox-loaded Ollama VRAM (`keep_alive: 0`).
       - `vox_local_model_swap`: invokes `LocalModelSupervisor::hot_swap(target_model, backend)`.
       - `vox_local_model_pull`: pulls a gated `vox-foundation/vox-mens-*` checkpoint from Hugging Face Hub (`vox-populi::mens::hub`) when no local weights exist yet.
       Wire all 5 tools into `crates/vox-orchestrator-mcp/src/{registry.rs,dispatch.rs}`.
    2. Create `crates/vox-cli-research/src/model/local.rs` (`< 280` LoC) and wire `ModelSubcommand::Local` (`status`, `up`, `down`, `swap`, `pull`, supporting `--json`) in `crates/vox-cli-research/src/model/mod.rs`, talking to `vox-orchestrator-d` when running or executing directly against `LocalModelSupervisor` / Hub pull.
    3. Insert the 5 `vox_local_model_*` entries at their sorted positions in `contracts/operations/catalog.v1.yaml` and run `cargo run -p vox-cli -- ci operations-sync --write` + verify `git diff --numstat -- contracts/operations/catalog.v1.yaml` is compact.
  </action>
  <verify>
    timeout 600s cargo nextest run -p vox-orchestrator-mcp local_model_tools
    timeout 600s cargo nextest run -p vox-cli-research local
    timeout 600s cargo run -p vox-cli -- ci operations-verify
  </verify>
  <done>
    All 5 `vox model local` subcommands and `vox_local_model_*` MCP tools pass unit tests, `operations-verify` exits `0`, and `HubPullablePassed` checkpoints can be pulled cleanly when local `mens/runs/` has no weights.
  </done>
</task>

<task type="auto">
  <name>Task 2: `Loquela` Tier/Cost Preview, `BottomStatusBar` Routing/Lease Popover & `ChatExecutionRail` Empirical Spoke Binding [PARALLEL-SAFE — Wave D1]</name>
  <files>
    crates/vox-gui/ui/src/transport.ts
    crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx
    crates/vox-gui/ui/src/components/layout/BottomStatusBar.tsx
    crates/vox-gui/ui/src/components/layout/BottomStatusBarRoutingPopover.tsx
    crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx
  </files>
  <action>
    Implement D-03 and the Chat/Shell portion of D-04 (`PROV-04`):
    1. In `crates/vox-gui/ui/src/transport.ts`, add typed wrappers `localModelStatus`, `localModelUp`, `localModelDown`, `localModelSwap`, `localModelPull`, and `probeMeshPeer` calling the daemon/MCP tools (`0` direct `@tauri-apps/api` calls in components).
    2. In `crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`:
       - Preview the live `decide()` auto-resolved target model & tier before send.
       - Fix `L1697-1703` so `$0.000` cost estimates render truthful tier labels: `$0.000 (Local · 0% markup)` ONLY for `local` (`VoxLocal | Ollama | OmlxLocal`), `$0.000 (Mesh · 0% markup)` for `PopuliMesh`, `$0.000 (Free Cloud · 0% markup)` for zero-cost cloud endpoints, and `~$X.XXX (Cloud · 0% markup)` for metered cloud.
    3. Create `crates/vox-gui/ui/src/components/layout/BottomStatusBarRoutingPopover.tsx` (`< 240` LoC) and wire it to `active_model` in `BottomStatusBar.tsx:240-265` (`openPanel === 'routing'`, keyboard `Escape` + outside-click dismissal, `z-(--z-popover)`), displaying active local model/VRAM/active lease count, trusted mesh peer count, OpenRouter remaining credit snapshot, `VOX_INFERENCE_PRIVACY` / `VOX_CLOUD_FALLBACK_POLICY`, and a `"Open Models & Routing"` link.
    4. In `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx:941-955`:
       - Delete the hardcoded `runningTitle.includes(...) -> '... · Qwen3-8B'` string heuristic and bind empirical `postureAudit?.classified_spoke` + active local/resolved model label (`spoke:vox-lang`, `harness`, `vox-arch`, `oratio`, or `general`), plus clear last-turn vs next-turn route provenance.
  </action>
  <verify>
    timeout 300s pnpm --dir crates/vox-gui/ui test src/components/surfaces/Loquela/Loquela.test.tsx src/components/layout/BottomStatusBar.test.tsx src/components/surfaces/Chat/ChatExecutionRail.test.tsx src/test/ipcBoundaries.test.ts
  </verify>
  <done>
    `Loquela` never mislabels Free Cloud or Mesh as `(Local)`, `BottomStatusBar` opens `<BottomStatusBarRoutingPopover>` with lease/VRAM/credit/policy telemetry, `ChatExecutionRail` renders empirical spoke data with zero hardcoded `Qwen3-8B` literals, and `ipcBoundaries.test.ts` passes with `0` leaks.
  </done>
</task>

<task type="auto">
  <name>Task 3: `ModelsView` & `MensServePanel` 1-Click Lifecycle, Config Toggles & Progressive Ladder Badges [PARALLEL-SAFE — Wave D2]</name>
  <files>
    crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.tsx
    crates/vox-gui/ui/src/components/surfaces/Models/MensServePanel.tsx
    crates/vox-gui/ui/src/components/surfaces/Models/RoutingExplainer.tsx
    crates/vox-gui/ui/src/components/surfaces/Models/ModelsView.test.tsx
  </files>
  <action>
    Implement D-02 (`LADDER-04`, `PROV-04`):
    1. Keep `crates/vox-gui/ui/src/generated/vuv/ModelsVuvDeck.tsx` untouched (`vox ci gui-vuv-sync --check` clean).
    2. Upgrade `crates/vox-gui/ui/src/components/surfaces/Models/MensServePanel.tsx` (`< 340` LoC) to consume `localModelStatus` / `localModelUp` / `localModelDown` / `localModelSwap` / `localModelPull` from `transport.ts`:
       - Render 1-click `Warm Best Local`, `Unload VRAM`, `Hot-Swap` (`VoxSelect` over `ServeablePassed` MENS + installed Ollama + `oMLX` models), and `Pull from HF Hub` (for `HubPullablePassed` rungs).
       - Render `VOX_LOCAL_AUTO_LOAD` (`Switch`) and `VOX_LOCAL_KEEP_ALIVE` (`VoxSelect`: `0 (Unload on exit)`, `5m`, `30m`, `forever`) controls writing user config and triggering `orch.reload_config`.
       - Render multi-family MENS ladder readiness pills (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`) so operators see `Qwen3-0.6B..32B` live today alongside `Qwen3.5-2B/4B/9B` and `Qwen3.8-27B` gate/training progress.
    3. Ensure `ModelsView.tsx` and `RoutingExplainer.tsx` surface unified `decide()` candidate `ScoreParts` (`QualityDto`, `PartsDto`, `ExclusionGroupDto`) and provider credit/cooldown badges cleanly.
  </action>
  <verify>
    timeout 300s pnpm --dir crates/vox-gui/ui test src/components/surfaces/Models/ModelsView.test.tsx src/test/noRawNativeControlsGuard.test.ts
  </verify>
  <done>
    `MensServePanel` drives daemon `up`/`down`/`swap`/`pull` + `auto_load`/`keep_alive` toggles using `Switch` and `VoxSelect` (`0` raw `<select>`), displays all 4 MENS ladder readiness states truthfully, and `ModelsVuvDeck.tsx` remains 100% VUV-synced.
  </done>
</task>

<task type="auto">
  <name>Task 4: `PopuliMeshBentoView` Live Peer Probe, Atomic Trust Toggle & Model Pin Actions [PARALLEL-SAFE — Wave D3]</name>
  <files>
    crates/vox-gui/ui/src/components/surfaces/Populi/PopuliTopologyView.tsx
    crates/vox-gui/ui/src/components/surfaces/Populi/HybridComputeNodeCard.tsx
    crates/vox-gui/ui/src/components/surfaces/Populi/usePopuliTopologyData.ts
    crates/vox-gui/ui/src/components/surfaces/Populi/PopuliMeshBentoView.test.tsx
  </files>
  <action>
    Implement the Populi Mesh workbench portion of D-04 (`PROV-04`):
    1. In `usePopuliTopologyData.ts`, `HybridComputeNodeCard.tsx`, and `PopuliTopologyView.tsx`:
       - Hydrate peer `MeshInferenceInventory` fields (`models`, `param_count_b`, `quantization`, `warm_resident`, `accelerator_free_mb`, `active_queue_depth`, QUIC RTT ms).
       - Wire actionable `Probe Peer` (`probeMeshPeer`), `Trust / Revoke` (`trust_mesh_node` / `untrust_mesh_node` via `transport.ts`, reflecting atomic `MeshTrust` status), and `Pin Peer Model` (`set_active_model` with `mesh/<peer>/<model>`) buttons on `HybridComputeNodeCard` (`0` paper/inert buttons).
  </action>
  <verify>
    timeout 300s pnpm --dir crates/vox-gui/ui test src/components/surfaces/Populi/PopuliMeshBentoView.test.tsx src/components/surfaces/Populi/PopuliTopologyView.test.tsx src/test/noPaperFallbackGuard.test.ts
  </verify>
  <done>
    Peer cards render live QUIC RTT, free VRAM, warm models, and queue depth, and `Probe Peer`, `Trust / Revoke`, and `Pin Peer Model` invoke real `transport.ts` handlers verified in Vitest with `0` paper controls.
  </done>
</task>
