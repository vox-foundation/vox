---
phase: 705-project-command-center-gui-and-chaos-gate
milestone: v12.4
workstream: project-tabs-jj-pity-mesh-v124
audited_at: 2026-12-25T12:29:00Z
threats_total: 17
threats_mitigated: 17
threats_open: 0
status: passed
---

# Phase 705 Security Gate Report — Milestone v12.4

**Open Threats:** `0`  
**Audit Basis:** Independent `security-auditor` review consolidated in [705-REVIEW.md](705-REVIEW.md), remediated in commits `4c926cfa6` and `5be5d5c27` ([705-REVIEW-FIX.md](705-REVIEW-FIX.md)).

## Closed STRIDE Threat Register

| Threat ID | Category | Surface | Mitigation / Evidence | Status |
|---|---|---|---|---|
| `STRIDE-01` | Elevation of Privilege | `vox_jj_op_restore` agent self-approval | Added to `HISTORY_REWRITE_TOOLS` (`floor.rs`) and `floor: history_rewrite` (`permission-modes.v2.yaml`); verified by `oversight::floor` & `risk_classes_yaml_matches_rust_table`. | Mitigated (`4c926cfa6`) |
| `STRIDE-02` | Tampering | `restore_checkpoint` / `undo` silently losing rollback on reload | Commits transaction with `set_view(target_repo.view().store_view().clone())` onto `op_heads_store`; swaps handle after `check_out`. | Mitigated (`4c926cfa6`) |
| `STRIDE-03` | Tampering | `BookmarkFirewallPolicy` glob/case/ref-prefix bypass | Normalizes bookmark (rejects empty/whitespace/control, strips `refs/heads/`, ASCII lowercase), segment-aware multi-wildcard match, overlap guard, target commit `!has_conflict()`. | Mitigated (`4c926cfa6`) |
| `STRIDE-04` | Tampering | `vox_jj_op_restore` missing `repository_id` validation | Handler checks optional `repository_id` matches active repo; MCP schema validates `op_id` even-length hex (`^[0-9a-fA-F]{2,128}$`). | Mitigated (`4c926cfa6`) |
| `STRIDE-05` | Information Disclosure | `PityDispatcher` `task_id` privacy overwrite leaking `LocalOnly` to `CloudBurst` | Keyed internal privacy/model state by monotonic `seq` in `VecDeque`; blocks `CloudBurst` on non-finite utilization; `peek_queue` passes actual `requested_model`. | Mitigated (`4c926cfa6`) |
| `STRIDE-06` | Spoofing | `CrossTabIntentRegistry` cross-source lease hijack | Included `agent_source` in `same_holder`, enforced `expires_at_ms > now_ms` on `renew`, pruned expired entries on `acquire`. | Mitigated (`4c926cfa6`) |
| `STRIDE-07` | Tampering | `WorkspaceKey` delimiter collision & unvalidated `Deserialize` | Collision-free name `ws-<p>-<r>-<s>-<plen>x<rlen>`, `#[serde(try_from = ...)]` on `WorkspaceKey` and `ProjectId`, `validate()` on `add_workspace`/`forget_workspace`, rollback on `check_out` failure. | Mitigated (`5be5d5c27`) |
| `STRIDE-08` | Tampering | `ProjectCapsuleStore` temp-file race & symlink/corrupt-file DoS | PID + atomic `TMP_SEQ` `create_new(true)` + `sync_all()`; skips symlinks and corrupt entries; validates `rec.slug == stem` and `mount_repo` inputs. | Mitigated (`4c926cfa6`) |
| `STRIDE-09` | Tampering | `SingleFlightDedupBus` NUL-delimiter hash collision | Length-prefixed every field prior to `vox_crypto::secure_hash` and evicted expired entries on insert. | Mitigated (`4c926cfa6`) |
| `STRIDE-10` | Denial of Service | `SingleFlightDedupBus` lost-wakeup deadlock | Registered `notified_owned().enable()` while holding mutex before dropping lock. | Mitigated (`4c926cfa6`) |
| `STRIDE-11` | Denial of Service | `ProjectCapsule` / MCP unbounded instructions & missing schema patterns | 64 KiB `scoped_instructions` cap, duplicate-repo rejection, retained `"main"` in `protected_bookmarks`, tightened JSON schema patterns & `maxLength`. | Mitigated (`4c926cfa6`) |
| `STRIDE-12` | Denial of Service | `PityFairQueue` starvation via monopoly-cap off-by-one / NaN score | Fixed evicted-entry accounting, ceiling-expired oldest-first tiebreak, `window.min(4)`, finite `pity_bonus` clamp. | Mitigated (`4c926cfa6`) |
| `STRIDE-13` | Tampering | `EphemeralEnvAllocator` port overlap / `u16` truncation | Rejects `ports_per_slot == 0` and uses `u16::try_from(slot_index)`. | Mitigated (`4c926cfa6`) |
| `STRIDE-14` | Tampering | `CrossRepoChangeStack` partial promotion without checkpoint/proof match | Phase 1 enforces unique `repository_id`, `checkpoint_op.is_some()`, and `proof.commit_id == entry.revision.commit_id`; `promote_bookmark` enforces `!has_conflict()`. | Mitigated (`4c926cfa6`) |
| `STRIDE-15` | Tampering | `vox vcs merge --push` mutating repo before bailing | Moved `if push { bail!(...); }` ahead of `rebase_onto`. | Mitigated (`4c926cfa6`) |
| `STRIDE-16` | Repudiation | `open_named_workspace` ignoring requested workspace name | Fails closed if loaded workspace name does not match requested `ws_name`. | Mitigated (`4c926cfa6`) |
| `STRIDE-17` | Tampering | GUI swallowed restore errors & stale async tab overwrites | `reqSeqRef` guard in `ProjectCommandCenterPanel.tsx`; rethrows restore errors and renders inline error keeping confirmation dialog open. | Mitigated (`4c926cfa6`) |

## Residual Accepted Info Notes
- `IN-04`: `scheduler_queue_status` returns static empty stub until wired to live daemon `PityDispatcher` (no sensitive data exposed).
- `IN-05`: `reconcile_colocated_git` performs local-only `git` import (`import_head` + `import_refs`) with zero remote push.
- `IN-06`: Pre-existing direct crypto crate edges in older manifests lie outside `v12.4`; all `v12.4` code routes exclusively through `vox_crypto::secure_hash`.
- `WR-02` note: `CrossRepoChangeStack::verify_and_promote_with_fault` remains `pub` for Scenario A integration test `project_tabs_jj_pity_chaos.rs` (local deterministic fault-injection parameter, never exposed over MCP/CLI/IPC).
