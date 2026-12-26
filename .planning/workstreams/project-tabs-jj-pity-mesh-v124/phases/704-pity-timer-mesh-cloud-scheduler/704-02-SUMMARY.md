---
phase: 704-pity-timer-mesh-cloud-scheduler
plan: "02"
status: complete
completed: 2026-12-25
---

# 704-02 Summary — Unified PityDispatcher & Typed Project/`jj`/Scheduler MCP Tools

## Built
- `vox-orchestrator::pity_dispatcher` (`703-02` commit `eae7c7b1c`): 5-source unified queue (`UiTab`, `Cli`, `Mcp`, `Cron`, `SubAgent`), VRAM warm-affinity routing, and Clutch privacy-safe target selection.
- [project_jj_scheduler_tools.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs): 5 typed MCP handlers (`vox_project_capsule_list`, `vox_project_capsule_upsert`, `vox_jj_workspace_status`, `vox_jj_op_restore`, `vox_scheduler_queue_status`) wired in `lib.rs`, `dispatch_domains/vcs_jj.rs`, `input_schemas.rs`, `input_schemas/vcs_and_workspace.rs`, and `dev-advertised-tools.default-features.txt`.
- Risk/guard policy (`CDX-03`): registered `vox_project_capsule_upsert` (`mutating`, `reversible: true`, `always_requires_approval: false`) and `vox_jj_op_restore` (`destructive`, `reversible: false`, `always_requires_approval: true`) in both `contracts/orchestration/permission-modes.v2.yaml` and `crates/vox-orchestrator-mcp/src/permission_modes.rs::RISK_CLASSES`.
- Targeted sorted rows added to `contracts/operations/catalog.v1.yaml` (`+105/-0` ours; sibling `l10n` rows left unstaged) and synced via `VOX_SKIP_FRESHNESS_CHECK=1 vox ci operations-sync --target all --write` (exit `0`, `tool-registry.canonical.yaml` `+35/-0`).

## Verification
- `cargo test -p vox-orchestrator --lib pity_dispatcher`: **4 passed; 0 failed**.
- `cargo test -p vox-orchestrator-mcp --lib -- project_jj_scheduler_tools vcs_jj`: **6 passed; 0 failed** (`0.00s`).
- `risk_classes_yaml_matches_rust_table` (`--test it`): compile blocked solely by unrelated sibling error in `crates/vox-orchestrator-mcp/tests/it/autonomous_chat_research_test.rs:9` (`ChatMessageParams` missing `spoke_policy` and `target_profile`). Exact 1:1 lockstep parity verified via `git diff -- contracts/orchestration/permission-modes.v2.yaml crates/vox-orchestrator-mcp/src/permission_modes.rs`.
