---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 01
subsystem: mens-eval-gate
tags: [mens, eval-gate, relative-gate, mcnemar, frozen-baselines]
status: complete
requires:
  - phase: "v9.9 harness runs"
    provides: "per-item suite reports for the 4B base and adapter"
provides:
  - "pre-registered relative_v2 policies for harness and rust"
  - "vox_eval::relative_gate (judge, design_power, pair_items)"
  - "vox_populi::mens::frozen_baselines (tracked 4B base, bound input hashes)"
  - "vox mens eval-gate --spoke <name> and vox mens gate-status"
affects: [662-02, 662-03, 662-04, 662-05, 662-06, 662-08]
tech-stack:
  added: []
  patterns:
    - "relative verdicts go to gate_receipt.<spoke>.json only; the root receipt is never written"
    - "the control is always the tracked frozen report, refused when its digest differs"
key-files:
  created:
    - mens/config/eval-gates-harness.v2.yaml
    - mens/config/eval-gates-rust.v2.yaml
    - contracts/mens/frozen-baselines.v1.json
    - contracts/mens/frozen-baselines/qwen35_4b/
    - contracts/reports/mens/v99-regate/qwen35_4b/
    - crates/vox-eval/src/relative_gate.rs
    - crates/vox-populi/src/mens/frozen_baselines.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative_tests.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/gate_status.rs
  modified:
    - mens/config/domain-profiles.yaml
    - crates/vox-populi/src/mens/gate_policy.rs
    - crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs
    - crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs
    - contracts/operations/catalog.v1.yaml
    - contracts/cli/command-registry.yaml
    - contracts/capability/capability-registry.yaml
    - docs/src/reference/cli.md
key-decisions:
  - "inputs.grader of a relative receipt is the rule id relative_v2"
  - "eval-gate --spoke conflicts with --policy and --five-spokes, so a passed policy is never silently ignored"
  - "load_base_report refuses a tracked base whose bytes differ from the index digest"
requirements-completed: []
actuals:
  tokens: 45852
  tasks: 2
  commits: 3
plan_head_before: e12c7ac70f77edb6e765ddf99625e315147582f6
plan_head_after: 81845855bc3307719acc93e224eab8856a2dd237
completed: 2026-12-11
---

# Phase 662 Plan 01: Relative gate tracer for the v99 4B harness adapter Summary

The v99 4B harness adapter is re-judged from its saved answers against the tracked frozen 4B base
through `vox mens eval-gate --spoke harness`: PASS, 31 gains / 13 losses over 200 items,
two-sided p = 0.0096, design power 0.861 (observed-discordance power 0.953, information only).
These figures match the research.

## Commits

| Task | Commit | Content |
|------|--------|---------|
| 1, step 0 | 5153769fd | the two v2 policies, alone |
| 1 | f95150c5e | gate math, frozen base, receipt writer, gate-status, CLI wiring |
| 2 | 81845855b | operations catalog, command and capability registries, CLI reference |

## Verification

| Command | Result |
|---------|--------|
| `cargo nextest run -p vox-eval relative_gate` | 6/6 |
| `cargo nextest run -p vox-populi --features mens-hf-hub -E 'test(frozen_baselines) \| test(gate_policy)'` | 9/9 |
| `cargo nextest run -p vox-ml-cli -E 'test(check_relative) \| test(gate_status) \| test(run_gate)'` | 10/11 (see below) |
| `cargo check -p vox-ml-cli`, `cargo check -p vox-populi --features mens-hf-hub` | ok |
| real CLI on a scratch copy of the 4B run: `eval-gate --spoke harness --no-hf-sync`, `gate-status` | PASS, row `passed` |
| `vox ci command-compliance` | OK only with the generated CLI surface page refreshed (see Notes) |

The one failure is `run_gate::tests::receipt_v2`. Its leakage gate cannot read
`mens/data/vuv_v2_bench/items.v1.jsonl`, which this branch does not have (it is on `origin/main`;
the branch is 19 commits behind). See `deferred-items.md`.

Tracer verified end-to-end before the expansion task.

### Mutation proofs

All four were applied, confirmed present with grep, run, reverted and confirmed gone.

| Mutation | Test that failed |
|----------|------------------|
| unmatched-id check removed from `pair_items` | `pair_items_rejects_duplicate_and_unmatched_ids` |
| design-power clause disabled in `judge` | `significant_gain_without_design_power_is_inconclusive` |
| digest check disabled in `load_base_report` | `a_changed_base_report_is_refused` |
| harness v2 `design_discordance` 0.30 -> 0.25 | `preregistered_policies_are_pinned` |

## Deviations from Plan

**1. [Rule 2] `--spoke` conflicts with `--policy` and `--five-spokes`.** Without it a given
`--policy` was silently ignored. Commit f95150c5e.

**2. [Rule 2] The tracked base report is refused when its digest differs from the index.** Commit
f95150c5e.

**3. [Rule 3] Task 2 also changed the capability registry and the operations inventory count.**
`command-compliance` requires them; both diffs hold only the new `gate-status` operation.

**4. Requirements GATE-02, 03, 05 and 06 are not marked complete.** This tracer delivers part of
each; plans 02 to 07 finish them.

Expectation changes in existing tests (plan step 5): only
`sub_spoke_receipt_surfaces_state_without_marking_root_applying`, which now hashes its receipt
under the v2 harness policy. The multi-spoke `run_gate` test passes unchanged.

## Known gaps the next plans must close

- `judge` gates on the primary suite only. Side-suite regressions, guard non-inferiority, tag
  mismatches (prompt layout, decode, scorer) and the combined-equals-union check do not affect the
  verdict yet (plan 03). Until then do not trust a `--spoke` PASS for a new run, in particular one
  scored under a different prompt layout.
- An INCONCLUSIVE receipt reads `failed` in gate-status: there is no `inconclusive` state yet
  (plan 02).
- Staleness compares only the policy and adapter hashes; the bound suite, base, item, decode and
  scorer hashes are recorded and not yet compared (plan 02).
- `gate_state` needs two substantive rows. A rust receipt has one, so a future rust PASS (after the
  suite grows) would read `not_run`. Its FAIL reads `failed` correctly.
- Plain `eval-gate` (no `--spoke`) still writes `gate_receipt.harness.json` and
  `gate_receipt.rust.json` from the legacy `TRAINED_SPOKE_POLICIES`, overwriting a relative receipt.
  The row then reads `needs_re_gate`, so it fails closed (plan 05).
- Because `spoke_gate_rows` now reads the v2 paths, every older harness or rust receipt reads
  `needs_re_gate`, which also blocks its Hub publish until re-gated.
- `eval-gate --spoke rust` errors until the rust base is frozen (plan 04).

## Notes

- `docs/src/reference/cli-command-surface.generated.md` is stale until `ssot-autoregen` runs; the
  plan says not to commit it. Compliance passed with it refreshed locally, then restored.
- The digests in the index and the two policy pins were filled from the first failing test run.
- Commits are on the assigned feature branch `feat/v117-harness-gates`, not an `agent-*` branch.
- `gate-status` finds the workspace from the current directory, so it judges receipts against the
  policies of the checkout it is run in.

## Self-Check: PASSED

The three task commits and the created files listed above were found.
