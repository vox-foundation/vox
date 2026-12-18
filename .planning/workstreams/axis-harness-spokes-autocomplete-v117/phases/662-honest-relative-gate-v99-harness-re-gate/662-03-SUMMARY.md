---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 03
subsystem: mens-eval-gate
tags: [mens, eval-gate, relative-gate, mcnemar, non-inferiority, holm, policy-lint]
status: complete
requires:
  - phase: "662-01"
    provides: "relative_gate tracer (judge, design_power, pair_items), v2 policies, frozen 4B base"
  - phase: "662-02"
    provides: "GateState::Inconclusive, gate_state_bound"
provides:
  - "vox_eval::relative_gate::judge with the full pre-registered precedence"
  - "SuiteResult.holm_regression and SuiteResult.ni"
  - "vox_ml_cli eval_gate::policy_lint::{lint_policy_value, lint_receipt, base_rates_from_index}"
affects: [662-04, 662-05, 662-06, 662-08]
tech-stack:
  added: []
  patterns:
    - "FAIL outranks INCONCLUSIVE outranks PASS; every reason is recorded"
    - "runs are never paired across a prompt layout, decode or scorer difference"
key-files:
  created:
    - crates/vox-eval/src/relative_gate_tests.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/policy_lint.rs
  modified:
    - crates/vox-eval/src/relative_gate.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/mod.rs
key-decisions:
  - "a suite whose tags differ is left unpaired (counts None), so it can make a run INCONCLUSIVE but never FAIL it"
  - "an unpaired side suite enters the Holm family with p = 1, so the family size stays the policy's"
  - "the lint also rejects a relative receipt with no timestamp_unix"
requirements-completed: []
actuals:
  tokens: 11234
  tasks: 2
  commits: 4
plan_head_before: 902ca346066636717cf4b0bdaf773d1c3c539755
plan_head_after: b703596cf92c39426fafd10ad0e74e0a7f4ce53c
completed: 2026-12-11
---

# Phase 662 Plan 03: Full verdict precedence and the policy linter Summary

`judge` now applies the whole pre-registered rule. The 27B-shaped fixture FAILs on the
agent_episodes regression, the 4B shape PASSes, the same significance at n=40 and any run at the
rust suite's 80 items read INCONCLUSIVE, and a base-vs-base null control is INCONCLUSIVE with
0 gains, 0 losses and p = 1. The linter rejects every bad policy fixture and passes the committed
ones.

## Commits

| Task | Commit | Content |
|------|--------|---------|
| 1 (RED) | aea209127 | oracle, precedence, fixture and null-control tests |
| 1 (GREEN) | 3b2319b9e | `judge`, `SuiteResult.holm_regression` and `.ni` |
| 1 | 5782fba91 | receipt rows for side suites follow the verdict (see Deviations) |
| 2 | b703596cf | `policy_lint.rs`, wired in `eval_gate/mod.rs` |

## Verification

| Command | Result |
|---------|--------|
| `cargo nextest run -p vox-eval relative_gate` | 21/21 |
| `cargo nextest run -p vox-ml-cli -E 'test(check_relative) \| test(gate_status) \| test(policy_lint)'` | 13/13 (real 4B data still PASS, 31/13) |
| `cargo nextest run -p vox-ml-cli -E 'test(eval_gate)'` | 90/95; the 5 failures share one cause, see Deferred |

RED: the test build failed (`holm_regression`, `ni` missing, `paired_difference_ci` not imported).

Power oracle: n = 30, 40, 72, 200 at effect 0.12, discordance 0.25 match
0.141389450074 / 0.220567874086 / 0.457078566208 / 0.921733005307 within 1e-9; design power at
n = 200, discordance 0.30 is 0.861. The 27B agent_episodes interval (44, 3, 21, 4) is -0.368 to
-0.126 within 1e-3. Rust at n = 80: `design_power < 0.80`; v113 shape (30/80 vs 32/80, 6 gains /
8 losses) INCONCLUSIVE; 20 gains / 2 losses INCONCLUSIVE naming design power; 2 / 20 FAIL.

### Mutation proofs

Each mutation was confirmed present by `grep -c` before and after its run, then reverted and
confirmed gone.

| Mutation | Result |
|----------|--------|
| Holm regression clause disabled (`if false && rejected && ...`) | 20 pass, 1 fails: `v99_27b_shape_fails_on_the_agent_episodes_regression` |
| design-power clause disabled | 18 pass, 3 fail: `rust_at_eighty_items_can_fail_but_never_passes` (20/2 reads Pass), `significant_gain_without_design_power_is_inconclusive`, `a_worse_primary_fails_even_without_design_power` |
| lint floor-below-base rule disabled (`if false && floor < base`) | 6 pass, 1 fails: `a_floor_below_the_frozen_base_is_rejected` |

After each, the suite returned to 21/21 and 7/7.

## Deviations from Plan

**1. [Rule 1] Side-suite receipt rows in `check_relative.rs` follow the verdict.** That file is
not in this plan's list. Once `judge` can fail a side suite, a row labelled "(reported only)" whose
`passed` used the raw p-value against `holm_alpha` would disagree with the verdict (a suite with
raw p < 0.05 that Holm does not reject read as failed). `gate_row` now takes `holm_regression` and
`ni` from `SuiteResult`, drops its `holm_alpha` argument, and notes the reason in the message.
Row `block` is unchanged. Commit 5782fba91.

**2. Task 2 tests and code share one commit.** The linter lives in one file with inline tests, so
there is no separate RED commit; the mutation proof stands in for it.

**3. The `0.0` floor check also covers `min_group_pass_rate`.** Cheap, same rule.

## Deferred

- Beyond `run_gate::tests::receipt_v2`, four more tests fail on this branch for the same cause (the
  held-out firewall cannot read `mens/data/vuv_v2_bench/items.v1.jsonl`, which is on `origin/main`):
  `check_run_always_includes_a_leakage_gate`,
  `check_run_catches_planted_vox_think_and_gsm8k_leaks_and_passes_dogfood_v6`,
  `check_run_fails_closed_on_planted_v2_leak_inside_300_token_think_via_training_manifest`,
  `run_eval_gate_writes_gate_receipt_json_on_pass`. Appended to `deferred-items.md`.

## Carry-overs for later plans

- `lint_receipt` requires `policy_commit` and `policy_commit_unix`; the current `check_relative`
  writes neither, so every receipt it writes today fails the lint. Plan 05 adds them; plan 08 must
  apply `lint_receipt` to the tracked receipts.
- Plan 05 must call `lint_policy_value` at gate time (with `base_rates_from_index`).
- `gate_state_bound` is still called by no production caller; plan 04's `spoke_gate_rows` rewrite
  is where bound staleness becomes effective.
- The per-size `eval-gates-harness-v99-*.yaml` policies would fail the lint (the 4B one has
  `condense` `min_pass_rate: 0.0` and `max_mcnemar_p: 1.01`; the others were not checked). They
  are deleted in plan 05 and no `eval_gate` key names them.

## Self-Check: PASSED

The four task commits, `relative_gate_tests.rs` and `policy_lint.rs` exist.
