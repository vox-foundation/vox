---
phase: 703-multi-repo-project-capsule-and-coord-bus
plan: "01"
status: complete
completed: 2026-12-25
---

# 703-01 Summary — L0 Contracts, Capsule Store & Ephemeral Env Allocator

## Built
- `vox-orchestrator-types`: [project_capsule.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-types/src/project_capsule.rs) (`ProjectId`, `validate_project_slug`, `ProjectPriorityTier`, `AgentSourceKind`, `CapsuleRepoMode`, `ProjectRepoBinding`, `ProjectCapsuleV1`, `IntentScopeKind`, `IntentLeaseSpec`) and [pity_types.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-types/src/pity_types.rs) (`DispatchTargetKind`, `PitySchedulePolicy`, `PityScoreBreakdown`), exported from [lib.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-types/src/lib.rs).
- `vox-repository`: [project_capsule_store.rs](file:///Users/brbrainerd/dev/vox/crates/vox-repository/src/project_capsule_store.rs) (`ProjectCapsuleStore`, `CapsuleManifestRecord`, `RepoBindingRecord`, `discover_repo_context_files`) and [ephemeral_env.rs](file:///Users/brbrainerd/dev/vox/crates/vox-repository/src/ephemeral_env.rs) (`EphemeralEnvAllocator`, `EphemeralSlotKey`, `SlotLease`), exported from [lib.rs](file:///Users/brbrainerd/dev/vox/crates/vox-repository/src/lib.rs). Zero new Cargo edges.

## Verification
- `cargo test -p vox-orchestrator-types --lib`: **65 passed; 0 failed** (`0.02s`).
- `cargo test -p vox-repository --lib`: **63 passed; 0 failed** (`0.06s`), incl. `ddd_p8_disjoint_ports_db_and_slot_reclamation`.
