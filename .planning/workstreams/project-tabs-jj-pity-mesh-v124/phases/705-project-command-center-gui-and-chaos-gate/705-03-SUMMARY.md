---
phase: 705-project-command-center-gui-and-chaos-gate
plan: "03"
status: partial
completed: 2026-12-25
---

# 705-03 Summary — Chaos Scenarios A–C Verified Green; Scenario D Blocked by Unrelated Sibling

## Live Chaos Suite ([project_tabs_jj_pity_chaos.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/tests/project_tabs_jj_pity_chaos.rs))
Executed via `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=v124-project-tabs cargo test --broker-run-timeout 900 -p vox-orchestrator --test project_tabs_jj_pity_chaos -- --nocapture` — **3 passed; 0 failed (`0.85s`)**:

- **Scenario A (`scenario_a_multi_repo_atomic_change_stack`):**
  - `[Scenario A][preflight-rollback] failed=frontend reverted=[] rolled_back=["backend", "frontend"] errors=[]`
  - `[Scenario A][partial-promote-rollback] failed=frontend reverted=["backend"] rolled_back=["backend", "frontend"]`
  - `[Scenario A][promoted] repos=["backend", "frontend"] ops=[("backend", "5373969a..."), ("frontend", "782b282f...")]`
- **Scenario B (`scenario_b_shared_repo_dedup_autorebase_and_conflict_smoothing`):**
  - Caught & fixed 2 real DDD bugs in `vox-vcs`:
    1. `jj_workspace.rs::add_workspace` previously left new workspaces on the empty root commit instead of branching off the primary workspace's working-copy commit (caused spurious create-vs-create conflict on disjoint `beta.txt`).
    2. `jj_backend.rs::resolve` previously returned the stub `Err(VcsError::Unavailable("jj resolve: P2 Task 3"))`. Implemented `resolve_conflict_path` in `jj_curation.rs` and delegated `JjBackend::resolve` to it.
  - `[Scenario B][dedup] executions=1 outputs=["result-from-tab-a-#1", "result-from-tab-a-#1", "result-from-tab-a-#1"]`
  - `[Scenario B][disjoint-rebase] clean=1 conflicts=0 details=[]`
  - `[Scenario B][conflict-task] count=1 path=Some("shared.txt") change_id=okqyuovzwvzkzzsukuknzxqysqzqwpvo` (resolved cleanly via `ResolveStrategy::TakeRight`, 0 remaining conflicts, `reconcile_colocated_git()` clean).
- **Scenario C (`scenario_c_pity_timer_starvation_prevention_under_load`):**
  - `bg-tab-2` dispatched at `2000ms` (`pity=0.00`, ceiling `10000ms`)
  - `batch-tab-3` dispatched at `2500ms` (`pity=2.52`, ceiling `10000ms`)
  - Foreground share in first 8 dispatches: `6/8 = 0.75 <= 0.75`.

## Scenario D ([v124-project-command-center-cv.spec.ts](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/e2e/review/v124-project-command-center-cv.spec.ts))
- **Blocked by unrelated dirty sibling file:** `SyntaxError: The requested module '/src/transport.ts' does not provide an export named 'explainRouting'` (imported from `FreePoolRiskStrip.tsx`), preventing Vite app boot.
- Per hard scope constraints, neither `FreePoolRiskStrip.tsx` nor `transport.ts` was modified, and `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` remains at `status: "roadmap"` until Scenario D can render and pass CV visual inspection.

## Final Gates
- `VOX_SKIP_FRESHNESS_CHECK=1 vox ci secret-env-guard`: `secret-env-guard OK`.
- `vox-arch-check`: zero `v12.4` `jj-lib-confined` violations after replacing `jj_lib::` with `jj-lib` in 6 doc comments (`vox-vcs/src/{ignore_rules,workspace_key}.rs`, `vox-vcs/tests/*.rs`). Pre-existing unrelated findings remain (`vox-ml-cli` layer inversion, `raw-git-exec` in `vox-corpus` / `vox-ml-cli`).
- `vox-doc-pipeline --lint-only`: prebuilt binary not on PATH (skipping full rebuild).
- `risk_classes_yaml_matches_rust_table` (`--test it`): compile blocked solely by unrelated sibling error in `crates/vox-orchestrator-mcp/tests/it/autonomous_chat_research_test.rs:9` (`ChatMessageParams` missing `spoke_policy` and `target_profile`). Exact 1:1 parity verified via diff.
