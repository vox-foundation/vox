---
phase: 705-project-command-center-gui-and-chaos-gate
fixed_at: 2026-12-25T12:28:30Z
review_path: .planning/workstreams/project-tabs-jj-pity-mesh-v124/phases/705-project-command-center-gui-and-chaos-gate/705-REVIEW.md
iteration: 1
findings_in_scope: 24
fixed: 24
skipped: 0
status: all_fixed
---

# Phase 705: Code Review Fix Report (Milestone v12.4)

All 24 in-scope findings (`CR-01..08`, `WR-01..16`) plus 3 opportunistic info cleanups (`IN-01..03`) from [705-REVIEW.md](705-REVIEW.md) were resolved and verified green across two atomic commits:

- **`4c926cfa6`** — `fix(705): resolve CR-01..08, WR-01..04, WR-06..16 & IN-01..03 review findings` (25 files, `+615/-199`)
- **`5be5d5c27`** — `fix(705): resolve WR-05 WorkspaceKey collision, Deserialize validation & add_workspace cleanup` (3 files, `+89/-6`)

## Resolution Table

| ID | Severity | Commit | Resolution Summary |
|---|---|---|---|
| `CR-01` | Critical | `4c926cfa6` | Added `vox_jj_op_restore` to `HISTORY_REWRITE_TOOLS` (`floor.rs`) and set `floor: history_rewrite` + `floor_categories.history_rewrite.tools` (`permission-modes.v2.yaml`) with regression test. |
| `CR-02` | Critical | `4c926cfa6` | `restore_checkpoint` and `undo` commit a new transaction calling `set_view(target_repo.view().store_view().clone())` onto `op_heads_store`, return the newly committed op hex, and swap `st.repo` after `check_out`. |
| `CR-03` | Critical | `4c926cfa6` | Registered `notified_owned().enable()` while holding the mutex in `SingleFlightDedupBus::execute_once` to eliminate lost wakeups. |
| `CR-04` | Critical | `4c926cfa6` | Replaced `task_id`-keyed privacy map with `VecDeque<(seq, privacy, model)>` in `PityDispatcher`, blocked `CloudBurst` on non-finite utilization, and passed actual `requested_model` in `peek_queue`. |
| `CR-05` | Critical | `4c926cfa6` | Added feature-independent `vcs_bridge::probe_workspace_status` and removed the dead `#[cfg(feature = "jj")]` branch in `project_jj_scheduler_tools.rs` (zero `unexpected_cfgs` warnings). |
| `CR-06` | Critical | `4c926cfa6` | Aligned `projectTabsRpc.ts` payloads with MCP handlers/schemas and validated optional `repository_id` in `jj_op_restore`. |
| `CR-07` | Critical | `4c926cfa6` | Matched `WorkingCopyFreshness` variants cleanly in `check_freshness`/`update_stale`, calling `finish(op.id().clone())` on `Updated(op)` without spurious recovery commits. |
| `CR-08` | Critical | `4c926cfa6` | Hoisted `useLabel('repo-harness')` above `if (condensed)` in `RepositoryView.tsx`. |
| `WR-01` | Warning | `4c926cfa6` | Hardened `BookmarkFirewallPolicy::is_protected` with segment-aware multi-wildcard matching, case-folding, `refs/heads/` stripping, overlap guards, and target-commit conflict checks in `promote_bookmark`. |
| `WR-02` | Warning | `4c926cfa6` | Phase 1 in `cross_repo_stack.rs` validates unique `repository_id`s, `checkpoint_op.is_some()`, and `proof.commit_id == entry.revision.commit_id`; `promote_bookmark` enforces `!target_commit.has_conflict()`. **Honest note:** `verify_and_promote_with_fault` remains `pub` because external integration test `crates/vox-orchestrator/tests/project_tabs_jj_pity_chaos.rs` invokes it to exercise Scenario A fault injection. |
| `WR-03` | Warning | `4c926cfa6` | Added duplicate-repo checks, 64 KiB `scoped_instructions` cap, retained `"main"` in `protected_bookmarks`, and tightened MCP JSON schema patterns/items/`maxLength`. |
| `WR-04` | Warning | `4c926cfa6` | Used unique PID + monotonic `TMP_SEQ` `create_new(true)` + `sync_all()` temp files in `ProjectCapsuleStore::save`, skipped symlinks/corrupt JSON with `rec.slug == stem` in `list()`, and validated `mount_repo` inputs. |
| `WR-05` | Warning | `5be5d5c27` | Made `WorkspaceKey::jj_workspace_name()` collision-free (`ws-<p>-<r>-<s>-<plen>x<rlen>`), enforced `#[serde(try_from = ...)]` validation on both `WorkspaceKey` and `ProjectId`, re-validated keys in `add_workspace`/`forget_workspace`, and added best-effort `remove_workspace` rollback when `check_out` fails. |
| `WR-06` | Warning | `4c926cfa6` | Replaced hardcoded `WorkspaceName::DEFAULT` calls in `jj_backend.rs` with `st.workspace.workspace_name().to_owned()`. |
| `WR-07` | Warning | `4c926cfa6` | `open_named_workspace` asserts loaded workspace name matches requested `ws_name`. |
| `WR-08` | Warning | `4c926cfa6` | Length-prefixed dedup key fields before `vox_crypto::secure_hash` and evicted expired entries on insert in `dedup_bus.rs`. |
| `WR-09` | Warning | `4c926cfa6` | Fixed `PityFairQueue` monopoly cap eviction off-by-one, ceiling-expired oldest-first tiebreak, `window.min(4)`, and finite `pity_bonus` clamp. |
| `WR-10` | Warning | `4c926cfa6` | Included `agent_source` in `CrossTabIntentRegistry::same_holder`, rejected expired leases in `renew`, and pruned expired leases on `acquire`. |
| `WR-11` | Warning | `4c926cfa6` | Reordered `conflict_workflow.rs` to call `update_stale()` before `rebase_onto()`. |
| `WR-12` | Warning | `4c926cfa6` | Selected lexicographically smallest `agent_slot` in `ProjectCoordinator::sync_scoped_kb_shards`. |
| `WR-13` | Warning | `4c926cfa6` | Rejected `ports_per_slot == 0` and replaced truncating cast with `u16::try_from(slot_index)` in `ephemeral_env.rs`. |
| `WR-14` | Warning | `4c926cfa6` | Moved `if push { bail!(...); }` ahead of `rebase_onto` in `crates/vox-cli/src/commands/vcs.rs`. |
| `WR-15` | Warning | `4c926cfa6` | Added `reqSeqRef` stale-response guard in `ProjectCommandCenterPanel.tsx`, rethrew restore errors, and showed inline errors keeping dialog open in `WorkspaceMatrixCard.tsx`. |
| `WR-16` | Warning | `4c926cfa6` | Added roving `tabIndex` and ArrowLeft/ArrowRight/Home/End keyboard handling in `ProjectTabsBar.tsx`. |
| `IN-01` | Info | `4c926cfa6` | Removed dead `_prefix_matcher_check` helper and unused `PrefixMatcher` import in `jj_curation.rs`. |
| `IN-02` | Info | `4c926cfa6` | Formatted `pity_bonus` and `total_score` with `.toFixed(1)` in `PitySchedulerTelemetryStrip.tsx`. |
| `IN-03` | Info | `4c926cfa6` | Tightened `validate_op_hex` and MCP schema pattern to even-length hex (`^[0-9a-fA-F]{2,128}$`). |

## Deferred Info Items (Outside Fix Scope)
- `IN-04`: `scheduler_queue_status` returns static empty stub awaiting live daemon `PityDispatcher` wiring.
- `IN-05`: `reconcile_colocated_git` imports raw local `git` refs silently (zero remote push).
- `IN-06`: Pre-existing direct crypto deps in older manifests; all `v12.4` code exclusively uses `vox_crypto::secure_hash`.

## Verification Evidence
- `cargo test -p vox-orchestrator-types --lib -- project_capsule`: **4/4 passed** (`0.01s`)
- `cargo test -p vox-vcs`: **61/61 passed** (`lib` 47, `jj_backend_it` 6, `jj_colocated_git_import_ddd` 2, `jj_multi_workspace_curation_ddd` 3, `jj_readonly_and_bounds_ddd` 3)
- `cargo test -p vox-orchestrator-queue --lib`: **102/102 passed**
- `cargo test -p vox-repository --lib`: **all passed**
- `cargo test -p vox-orchestrator --lib -- cross_repo_stack conflict_workflow project_coordinator pity_dispatcher vcs_bridge oversight::floor`: **25/25 passed** (`1.93s`)
- `cargo test -p vox-orchestrator --test project_tabs_jj_pity_chaos`: **3/3 passed** (`1.25s`, re-verified after `WR-05`)
- `cargo test -p vox-orchestrator-mcp --lib -- project_jj_scheduler_tools vcs_jj`: **6/6 passed** (`0.02s`, zero `unexpected_cfgs` warnings)
- `cargo test -p vox-orchestrator-mcp --test it -- risk_classes_yaml_matches_rust_table`: **1/1 passed** (`0.02s`)
- `vitest run src/components/project-tabs/ProjectCommandCenter.test.tsx src/components/surfaces/Repository/RepositoryView.test.tsx`: **10/10 passed**
- `playwright test e2e/review/v124-project-command-center-cv.spec.ts e2e/project-tabs-command-center.spec.ts`: **2/2 passed** (`16.2s`)
