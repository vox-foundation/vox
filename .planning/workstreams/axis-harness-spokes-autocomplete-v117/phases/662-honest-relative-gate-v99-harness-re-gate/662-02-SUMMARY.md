---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 02
subsystem: mens-eval-gate
tags: [mens, eval-gate, gate-state, staleness, hub-card]
status: complete
requires:
  - phase: "662-01"
    provides: "relative receipt shape: verdict, verdict_reason, hashed inputs"
provides:
  - "vox_eval::gate_state::GateState::Inconclusive"
  - "vox_eval::gate_state::{gate_state_bound, first_bound_difference}"
  - "hub-card GateState::Inconclusive (label inconclusive, tag gate-inconclusive)"
affects: [662-04, 662-05, 662-06, 662-07]
tech-stack:
  added: []
  patterns:
    - "a receipt verdict decides before the row rules; staleness decides before the verdict"
key-files:
  created:
    - crates/vox-eval/src/gate_state_bound_tests.rs
  modified:
    - crates/vox-eval/src/gate_state.rs
    - crates/vox-populi/src/mens/hub_card/facts.rs
    - crates/vox-populi/src/mens/hub_card/index_facts.rs
    - crates/vox-populi/src/mens/hub_card/facts_tests.rs
key-decisions:
  - "a verdict key that is present but not pass/fail/inconclusive (including a non-string) reads needs_re_gate"
  - "an inconclusive ladder row is a blocking row on the hub card, as the plan specifies"
requirements-completed: []
actuals:
  tokens: 3328
  tasks: 2
  commits: 3
plan_head_before: 10af010767e7f05b07fb6f7ba3dfe500d4f51955
plan_head_after: 915d304081fa5480b654a854a072cf0cf490e13d
completed: 2026-12-11
---

# Phase 662 Plan 02: Tri-state gate state and bound-input staleness Summary

The shared gate reader now reads PASS / FAIL / INCONCLUSIVE from a receipt, and can require the
receipt to carry the current input hashes, naming the first one that changed. `CurrentGate` is
unchanged.

## Commits

| Task | Commit | Content |
|------|--------|---------|
| 1 (RED) | 697854050 | failing `bound_*` / `verdict_*` tests |
| 1 (GREEN) | c9db402cd | `Inconclusive`, `gate_state_bound`, `first_bound_difference` |
| 2 | 915d30408 | hub-card and ladder-index inconclusive state |

c9db402cd on its own does not build `vox-populi` (two matches gain their arm in 915d30408).

## Verification

| Command | Result |
|---------|--------|
| `cargo nextest run -p vox-eval gate_state` | 17/17 |
| `cargo nextest run -p vox-populi --features mens-hf-hub hub_card` | 123/123 |

RED: the test build failed on the three missing items.

Mutation proof (bound check replaced by `None::<&Value>`, present before and after the run by
`grep -c`): 15 passed, 2 failed (`bound_change_of_any_input_needs_re_gate_and_names_it`,
`bound_key_absent_from_the_receipt_needs_re_gate`). Restored: 17/17.

## Carry-over from 662-01 closed

A one-row (rust) receipt now reads `passed` / `failed` / `inconclusive` from its verdict instead of
`not_run` from the two-substantive-rows rule (`verdict_decides_a_one_row_receipt`). An
INCONCLUSIVE receipt now reads `inconclusive` in gate-status, not `failed`.

## Deviations from Plan

None in the code. The per-plan commit ledger file was not written (the shell guard refused the
`tee`); the base commit is recorded above and the count measured from it.

## Known gaps for later plans

- No production caller passes `bound` yet. Bound-input staleness takes effect when 662-04 rewrites
  `spoke_gate_rows` to call `gate_state_bound`.
- `hub_sync`'s root-receipt check still calls `gate_state` (unbound); it treats every state other
  than `Passed` as not passed, so `Inconclusive` is refused.

## Self-Check: PASSED

The three commits and `gate_state_bound_tests.rs` exist.
