# Phase 463 Summary — Cross-Surface Local/Mesh/Cloud Workbench Controls & CLI/MCP Parity

- Added `crates/vox-orchestrator-mcp/src/local_model_tools.rs` (`vox_local_model_{status,up,down,swap,pull}` backed by `ServerState.local_supervisor`, shared with `vox-orchestrator-d`) and registered operations in `contracts/operations/catalog.v1.yaml` + synced projections.
- Added `crates/vox-cli-research/src/model/local.rs` (`vox model local {status,up,down,swap,pull}`) and `transport.ts` typed wrappers.
- Updated `Loquela.tsx` (`local · $0`), created `BottomStatusBarRoutingPopover.tsx` wired into `BottomStatusBar.tsx`, bound `postureAudit?.classified_spoke` in `ChatExecutionRail.tsx`, added readiness badges + Swap/Pull to `MensServePanel.tsx`, and added `Probe Peer` / `Trust Peer` / `Pin Model` in `Populi`.
