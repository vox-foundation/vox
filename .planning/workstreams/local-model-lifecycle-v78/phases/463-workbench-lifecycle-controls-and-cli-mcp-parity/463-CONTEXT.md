# Phase 463: Cross-Surface Local/Mesh/Cloud Workbench Controls & CLI/MCP Parity - Context

**Gathered:** 2026-12-09
**Status:** Ready for execution

<domain>
## Phase Boundary

Expose 1-click local model startup, graceful unload, hot-swap, and guided Hugging Face Hub checkpoint pulls across `vox` CLI (`vox model local {status, up, down, swap, pull}`), MCP (`vox_local_model_{status,up,down,swap,pull}` registered in `contracts/operations/catalog.v1.yaml`), and Axis GUI (`ModelsView` / `MensServePanel`), while synchronizing live route/tier/cost/lease/spoke/peer observability across `Loquela`, `BottomStatusBar`, `ChatExecutionRail`, and `PopuliMeshBentoView`. Covers `LADDER-04`, `PROV-04`.

</domain>

<decisions>
## Implementation Decisions

- **D-01:** Implement `vox model local {status, up, down, swap, pull}` in `crates/vox-cli-research/src/model/local.rs` and MCP handlers `vox_local_model_{status,up,down,swap,pull}` in `crates/vox-orchestrator-mcp/src/local_model_tools.rs`, delegating to `vox-orchestrator-d`'s `LocalModelSupervisor` and `vox-populi` HF Hub pull helpers when no local `ServeablePassed` weights exist yet; register the 5 operations via targeted sorted insertions in `contracts/operations/catalog.v1.yaml` followed by `operations-sync --write` (never re-serializing or re-sorting the whole contract file).
- **D-02:** Honor `contracts/frontend/surface-ownership.v1.yaml` (`authoring_track: vox-vuv-hybrid`): `crates/vox-gui/vox_src/ModelsView.vox` generates `crates/vox-gui/ui/src/generated/vuv/ModelsVuvDeck.tsx`. Never hand-edit `ModelsVuvDeck.tsx`; keep lifecycle warm/unload/swap/pull controls, `VOX_LOCAL_AUTO_LOAD` (`VoxSwitch`) + `VOX_LOCAL_KEEP_ALIVE` (`VoxSelect`) controls (`0` raw `<select>` tags), and `ServeablePassed` / `TrainedUngated` / `TrainingInProgress` / `HubPullablePassed` ladder badges in `MensServePanel.tsx` and host `ModelsView.tsx` (or if `ModelsView.vox` is touched, run `vox ci gui-vuv-sync --write` and verify `vox ci gui-vuv-sync --check`).
- **D-03:** All GUI IPC wrappers live exclusively in `crates/vox-gui/ui/src/transport.ts` (`0` direct `invoke`/`listen` imports in components, `0` `VoxDb` handles in `vox-gui`).
- **D-04:** Fix `Loquela.tsx:1700` so `$0.000` cost labels distinguish `$0.000 (Local)` vs `$0.000 (Mesh)` vs `$0.000 (Free Cloud)` vs metered `~$X.XXX (Cloud)` alongside a live auto-selected route preview; upgrade `BottomStatusBar.tsx:240-265` (`active_model` segment) to open `<BottomStatusBarRoutingPopover>` (`z-(--z-popover)`) summarizing active local model/VRAM/leases, trusted mesh peers, cloud credits, and `VOX_CLOUD_FALLBACK_POLICY`; replace `ChatExecutionRail.tsx:941-955` hardcoded `Qwen3-8B` title heuristics with empirical `postureAudit.classified_spoke` + last-turn vs next-turn route provenance; and expose live peer RTT/VRAM/model probe, trust/revoke, and model-pin actions in `PopuliTopologyView.tsx` / `HybridComputeNodeCard.tsx`.

</decisions>
