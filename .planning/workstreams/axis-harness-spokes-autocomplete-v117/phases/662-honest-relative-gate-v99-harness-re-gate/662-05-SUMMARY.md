---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 05
subsystem: mens-eval-gate
tags: [mens, eval-gate, relative-gate, receipts, schemas, null-control]
status: complete
requires:
  - phase: "662-03"
    provides: "judge, policy lint"
  - phase: "662-04"
    provides: "frozen bases, resolve_spoke_gate, gate_flag"
provides:
  - "eval-gate resolves every claimed spoke through one resolver; no pin means no receipt and exit 1"
  - "relative receipts that record policy_commit, policy_commit_unix, training_data_scanned, provenance and the 'old prompt layout' label, refused for a dirty/untracked/lint-failing policy or mismatched weights"
  - "legacy and root receipts bind report and item hashes and the scorer commit"
  - "tri-state schemas (inconclusive) and optional relative-receipt properties"
  - "null control on all five sizes, 27B FAIL, rust v113-shape never passes"
affects: [662-06, 662-07, 662-08]
tech-stack:
  added: []
  patterns:
    - "gate_spoke_with takes an injected PolicyCommit and leakage function so tests never depend on git state or the held-out suites"
    - "leakage only ever turns PASS into INCONCLUSIVE; changed item files make any verdict INCONCLUSIVE"
key-files:
  created:
    - crates/vox-ml-cli/src/commands/mens/eval_gate/relative_support.rs
  modified:
    - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative_tests.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs
    - crates/vox-ml-cli/src/commands/mens/eval_gate/mod.rs
    - crates/vox-populi/src/mens/frozen_baselines.rs
    - crates/vox-populi/src/mens/hub_sync.rs
    - crates/vox-populi/src/mens/gate_policy_tests.rs
    - crates/vox-populi/src/mens/serving/spoke_route.rs
    - contracts/mens/gate-receipt.v2.schema.json
    - contracts/mens/spoke-gate-state.v1.schema.json
    - contracts/mens/spoke_gates.v1.schema.json
  deleted:
    - mens/config/eval-gates-harness-v98.yaml
    - mens/config/eval-gates-harness-v99-{0_8b,2b,4b,9b,27b}.yaml
    - mens/config/eval-gates-rust-v99-{0_8b,2b,4b,9b,27b}.yaml
key-decisions:
  - "a spoke with no eval_gate is 'not gated': no receipt, exit code untouched"
  - "the run directory name is never read; a renamed directory yields the same policy"
  - "receipt paths are workspace-relative and argv keeps only the binary file name, so no home directory reaches a tracked receipt"
requirements-completed: [GATE-01, GATE-02, GATE-05, GATE-07]
actuals:
  tokens: 70000
  tasks: 3
  commits: 2
plan_head_before: b0bebca938c715189b91a3815348823441ca1259
plan_head_after: 36b54596a737619da52ea1db96fb7d9d38264694
---

# Phase 662 Plan 05: Honest CLI wiring, bound receipts, tri-state schemas, proofs

`vox mens eval-gate` now judges every claimed spoke through the same resolver, writes receipts that cannot be mistaken for something they are not, and the three measured claims of the phase hold on tracked data.

## What was built

- `run_gate.rs`: `TRAINED_SPOKE_POLICIES`, `spoke_has_eval_artifacts` and the v99 prefix override are gone. The spoke loop is one call to `check_relative::gate_claimed_spokes`; the exit code is 1 when any claimed spoke is refused or not passing, and a spoke without `eval_gate` adds nothing. The root receipt (`eval-gate` without `--spoke`) keeps its writer and now also binds `legacy_bound_inputs` (suites report/item hashes and scorer commit).
- `check_relative.rs`: `gate_spoke_with(run_dir, root, spoke, Option<PolicyCommit>, LeakageCheck)`; `policy_commit_from_git` (untracked and modified are distinct errors); `lint_policy_value` with `base_rates_from_index` before any judging; weights check against the card; relative and legacy receipt writers; `gate_claimed_spokes`; `run_spoke_gate` for the CLI. 427 non-blank lines.
- `relative_support.rs` (new): observation, scorer, weights and provenance helpers split out to keep `check_relative.rs` under the 450-line limit.
- Schemas: `inconclusive` added to `spoke-gate-state.v1` and both enums in `spoke_gates.v1`; `gate-receipt.v2` gains optional `verdict`, `verdict_reason`, `prompt_layout`, `policy_commit`, `policy_commit_unix`, `training_data_scanned`, `relative`, `provenance` (required list unchanged).
- Eleven per-size YAMLs removed with `git rm`; `eval-gates-rust-v103-2b.yaml` kept.

## Measured results (tracked data, no tuning)

- Tracer, 4B harness: PASS, 31 gains / 13 losses over 200 items, p = 0.0096, design power 0.861, eight gate rows (seven suites plus leakage).
- Tracked 27B adapter answers: FAIL, agent_episodes named; primary 20 gains / 30 losses, p within 5e-3 of 0.203; agent_episodes base 65/72, adapter 47/72. This matches the plan's expectation, so nothing was stopped.
- Null control (each frozen base copied in as its own adapter), all five sizes, harness and rust: INCONCLUSIVE, 0 gains, 0 losses, p = 1.0 for every suite; never FAIL.
- Rust v113 shape (30/80 against 32/80), a strong gain (20 gains / 2 losses) and a missing frozen rust base: all INCONCLUSIVE with design power below 0.80 or "no frozen base for rust_bench"; none reads passed in `gate_status::collect_rows` or `gate_flag`.

## Verification

- `cargo nextest run -p vox-ml-cli check_relative run_gate gate_status policy_lint receipt_schema`: 39 run, 38 passed, 1 failed (`run_gate::tests::receipt_v2`, the known leakage failure). `check_relative` alone: 24 tests, all pass (the plan-01 tracer test kept, converted to a temp workspace with injected commit and leakage).
- Full `cargo nextest run -p vox-ml-cli`: 294 run, 277 passed, 17 failed. All 17 fail on the missing `mens/data/vuv_v2_bench/items.v1.jsonl` (pre-existing, not touched): five `eval_gate` tests including `receipt_v2`, two `eval_spoke` vuv tests, ten `corpus` tests whose firewall reads that file.
- Full `cargo nextest run -p vox-populi --features mens-hf-hub`: 545 run, 543 passed, 2 failed (`spoke_route` fixture, fixed after the run and re-run green in the `spoke_route gate_ hub_sync` filter: 70 passed; `metal_optimization_probe_test` fails on this host Apple memory probe, unrelated and untouched).
- Mutation proofs (marker confirmed present, expected test seen failing, file restored from backup, marker count 0 after):
  - dirty-policy refusal disabled: `the_policy_commit_comes_from_a_clean_committed_file` fails.
  - leakage allowed to turn FAIL into INCONCLUSIVE: `a_leakage_failure_turns_pass_into_inconclusive_and_never_softens_fail` fails.
  - suite with a missing frozen base skipped instead of inconclusive: `rust_without_a_frozen_base_is_inconclusive_and_never_falls_back` fails.
  - judge treats a non-significant (zero-discordance) primary as FAIL: `a_frozen_base_judged_against_itself_is_inconclusive_never_fail`, `a_v113_shaped_rust_run_never_reads_passed` and `schemas_accept_the_tri_state_and_reject_the_rest` fail.
- Acceptance greps empty: `TRAINED_SPOKE_POLICIES`, `spoke_has_eval_artifacts`, `eval-gates-rust.yaml` in the gate code; no `eval-gates-harness-v9`/`eval-gates-rust-v9` outside `gate_flag.rs` and `*_tests.rs` in crates and `mens/config`; `ls mens/config | grep -cE -- '-v9[89]'` is 0. Remaining mentions are in tracked v99 root receipts and one historical research page (`mens-v98-learner-compaction-and-spokes-research-2026.md`), which record what was run and were left alone.
- `check_run.rs`, `eval_spoke.rs`, `eval_harness_suites.rs`, `dispatch.rs`, `mens_tail_subcommands.rs`: unchanged.

## Deviations from Plan

**1. [Rule 3 - size limit] `relative_support.rs` added and one line in `eval_gate/mod.rs`.** `check_relative.rs` was 549 non-blank lines; the plan caps it at 450. Helpers moved with no behaviour change.

**2. [Rule 1 - Bug] Fixture fallout from the fail-closed resolver (662-04) fixed in a separate commit (36b54596a).** `hub_sync` (two tests), `needs_re_gate::publish_requires_applying_rows` and `spoke_route` wrote hand-made passing receipts with no pin, or a pin that disagreed with the manifest, so they now read `needs_re_gate`/`not_run`. They use the shared helpers (`write_relative_receipt`, new `write_bound_receipt`, `copy_tracked_reports`). The rust staging test moved to the `harness` spoke: a rust run can never read passed (80 items), so a passing rust receipt is no longer constructible. These tests were not in 662-04's run filter, so the break surfaced here.

**3. [Rule 1] `frozen_baselines::base_pin_of` delegates to `run_base_pin`** (carried from 662-04, committed here) so bound inputs and the resolver share one pin source.

**4. Tasks 1 to 3 landed as one commit (b0c10b904).** The schema change, the receipt writers and the tests that assert them depend on each other (the schema-acceptance test fails without the schema edits), so a per-task split would leave red commits.

**5. `check_relative_tests.rs` rewritten** for the new API; `a_legacy_spoke_is_refused` removed because legacy spokes are now gated, not refused.

## Known stubs

None.

## Carry-overs for later plans

- Real CLI gates in this worktree read INCONCLUSIVE: `mens/data/vuv_v2_bench/items.v1.jsonl` is missing here, so the leakage precondition fails blocking and turns any PASS into INCONCLUSIVE. Plans 06 to 08 (re-gating against real run directories) need `origin/main` merged first or that file restored. Tests inject the leakage function and the policy commit, so they are unaffected.
- Legacy `vox-lang` receipts written before bound inputs existed read `needs_re_gate`; they need a re-gate.
- `policy_lint::lint_receipt` is still uncalled (plan 08 applies it to the tracked receipts); it produces a dead-code warning until then.
- `policy_commit_from_git` needs the policy file committed: policy edits must be committed before any gate run.

## Self-Check: PASSED

Commits b0c10b904 and 36b54596a are ancestors of HEAD; `relative_support.rs` exists; the eleven YAMLs are absent while `eval-gates-rust-v103-2b.yaml` remains.
