---
phase: 702-colocated-jj-workspace-engine
plan: "01"
status: complete
completed: 2026-12-25
---

# 702-01 Summary — `jj-lib 0.48` Bump, Bounded Snapshots, True Change IDs & Read-Only Probes

## Built
- Bumped `jj-lib` to `0.48` (`default-features = false`, `rust-version = "1.97.1"` in workspace `Cargo.toml`) with optional `watchman` feature and `gix-hash = "0.28.1"` (already in `Cargo.lock`, zero new crates). TLS transport graph verified: only `aws-lc-rs v1.18.1` and `ring v0.17.14`.
- Extended [types.rs](file:///Users/brbrainerd/dev/vox/crates/vox-vcs/src/types.rs) with `JjChangeId`, `JjCommitId`, `JjOperationId`, `JjRevisionMeta`, `SnapshotPolicy`, `BookmarkFirewallPolicy`, `PromotionGateProof`, `WorkspaceFreshnessStatus`, `CurationReport`, and `OpCheckpoint`.
- Added [ignore_rules.rs](file:///Users/brbrainerd/dev/vox/crates/vox-vcs/src/ignore_rules.rs) and [workspace_key.rs](file:///Users/brbrainerd/dev/vox/crates/vox-vcs/src/workspace_key.rs) (zero `jj_lib::` imports).
- Updated [jj_backend.rs](file:///Users/brbrainerd/dev/vox/crates/vox-vcs/src/jj_backend.rs) to `jj-lib 0.48.0` APIs (495 non-blank non-comment production lines) and added `current_revision`, `snapshot_with_policy`, `load_readonly_changes`, and `load_readonly_conflicts` in [jj_workspace.rs](file:///Users/brbrainerd/dev/vox/crates/vox-vcs/src/jj_workspace.rs) using `NothingMatcher` for `force_tracking_matcher`.

## Verification
- `cargo test -p vox-vcs --lib`: **45 passed; 0 failed** (`0.67s`).
- `cargo test -p vox-vcs --test jj_backend_it`: **6 passed; 0 failed** (`0.83s`).
- `cargo test -p vox-vcs --test jj_readonly_and_bounds_ddd`: **3 passed; 0 failed** (`0.39s`) — `DDD-P2`, `DDD-P3`, `DDD-P4` all green.
