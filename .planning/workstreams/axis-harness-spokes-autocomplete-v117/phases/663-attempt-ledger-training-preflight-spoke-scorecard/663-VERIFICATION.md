---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
verified: 2026-12-11T19:55:00Z
status: passed
score: 5/5 must-haves verified
covered_files:
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-01-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-01-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-02-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-02-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-03-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-03-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-04-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-04-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-05-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-05-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-06-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-06-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-07-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-07-SUMMARY.md
  - contracts/mens/attempt-ledger/harness/0.8B.v1.json
  - contracts/mens/attempt-ledger/harness/27B.v1.json
  - contracts/mens/attempt-ledger/harness/2B.v1.json
  - contracts/mens/attempt-ledger/harness/4B.v1.json
  - contracts/mens/attempt-ledger/harness/9B.v1.json
  - crates/vox-gui/src/commands/mens_cell_scorecard.rs
  - crates/vox-gui/ui/e2e/mens-cell-scorecard.spec.ts
  - crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx
  - crates/vox-ml-cli/src/commands/mens/attempt.rs
  - crates/vox-populi/src/mens/attempt_ledger.rs
  - crates/vox-populi/src/mens/attempt_preflight.rs
  - crates/vox-populi/src/mens/attempt_rules.rs
  - crates/vox-populi/src/mens/attempt_run.rs
  - crates/vox-populi/src/mens/cell_scorecard.rs
covered_digest: "v3:sha256:9cae61ed57b449750160651e699d05e9a6a789beea645310b8fc5d065f99c41c"
behavior_unverified: 0
overrides_applied: 0
---

# Phase 663: Attempt Ledger, Training Preflight & Spoke Scorecard Verification Report

**Phase Goal:** Every training attempt on a spoke cell (spoke x size) is recorded with its receipt and a diagnosis, capped at three, and blocked unless it changes the diagnosed cause. The Axis `mens` view shows the true state of every cell instead of a hard-coded green ladder.
**Verified:** 2026-12-11
**Status:** passed
**Re-verification:** No, initial verification

Verification was done against the code and data in the worktree, not the SUMMARY files. Evidence was gathered by reading the implementation, running the named tests, running the Playwright spec, and running the CLI `status` against the seeded ledger.

## Goal Achievement

### Observable Truths (ROADMAP success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `vox mens attempt record` stores an attempt with receipt + one diagnosis class; `status` prints n/3 with diagnoses | VERIFIED | `crates/vox-ml-cli/src/commands/mens/attempt.rs` defines `RecordArgs` (`--run-dir --spoke --size --receipt --diagnosis --cause-field --evidence --observe --amend --dry-run --write-preflight`; no kind flag) and `StatusArgs`. `vox-ml-cli attempt::tests` 14/14 pass (incl. `record_a_finished_run_writes_one_trained_entry`, `the_kind_comes_from_the_run_not_the_operator`, `status_json_has_the_schema_and_one_row_per_size`). Real run against the seeded ledger: `harness 27B  0/3 counted, 1 logged  diagnosis: hyperparameters (steps, max_runtime_secs, lora_alpha, use_rslora, seq_len)`; `harness 2B  1/3 counted`. Documented in `docs/src/reference/cli.md` and `contracts/cli/command-registry.yaml`. |
| 2 | Ledger refuses a 4th counted attempt, any counted attempt after capacity_limit, any attempt leaving the cause unchanged; regate and capped/incomplete leave the count unchanged | VERIFIED | `attempt_rules.rs::check_trained`: `is_ended` -> `CellEnded`; `counted >= MAX_COUNTED_ATTEMPTS` -> `CapReached`; `changed_fields(prev,new,blamed).is_empty()` -> `CauseUnchanged` (seed and unverified fields never count); `counted_attempts` counts only `Kind::Trained`. `attempt_run.rs::derive_kind` allow-lists `trained`/`capped` status and maps an already-recorded adapter hash to `Regate`, a capped run to `Capped`, anything else to `Incomplete`. Tests (68/68 pass in `vox-populi --features mens`): `fourth_trained_attempt_is_refused`, `capped_regate_incomplete_do_not_count`, `capacity_limit_ends_the_cell_for_trained_attempts_only`, `unchanged_blamed_field_is_refused`, `incomplete_run_cannot_count`, `only_the_exact_strings_trained_and_capped_can_count`. CLI: `a_refusal_exits_1_and_writes_nothing` passes. D-663-14 holds: after capacity_limit only log-only kinds are accepted. |
| 3 | Preflight marks a capped run `incomplete` before it counts; reports over-length/truncation and LoRA scale vs siblings (27B alpha 8 vs 16) | VERIFIED | `attempt_preflight.rs` plus tests `a_capped_run_is_incomplete_and_not_clean`, `truncation_is_unknown_for_v1_stats_never_zero`, `truncation_is_known_and_rate_checked_for_v2_stats`, `the_27b_alpha_8_with_rslora_reads_as_raw_lower_effective_higher`, `raw_alpha_is_never_compared_alone` pass. Stored preflight in `27B.v1.json`: `complete:false`, flags `incomplete_capped, scale_direction_disagrees, scale_effective_higher, scale_raw_alpha_lower, truncation_unknown`; `truncation.state:"unknown"` (v1 stats), effective scale 2.0 vs sibling median 1.0, `formula_status:"unverified_in_trainer"`. `check_trained` also refuses a counted attempt whose preflight is `!complete` (`IncompleteRunCannotCount`). Truncation counters: `truncated_rows`/`prompt_trimmed_rows` exist in both Candle plugin `finalize.rs` files and `vox_mens_training_skip_stats_v2` is emitted; `vox-plugin-mens-candle-core` 118/118 tests pass (candle-metal/cuda finalize tests were not re-run, checked by reading only). |
| 4 | Harness cells seeded from the Phase 662 receipts; 27B diagnosis covers steps, alpha, seq_len; 4B seq 1536 vs 1024 comparison recorded | VERIFIED | `contracts/mens/attempt-ledger/harness/{0.8B,2B,4B,9B,27B}.v1.json`: 2B `trained`/pass (the one counted attempt, 1/3); 0.8B, 4B, 9B `capped`/pass; 27B `capped`/fail with `diagnosis.class: hyperparameters`, `cause_fields: [steps, max_runtime_secs, lora_alpha, use_rslora, seq_len]` (44 of 319 optimizer steps, rsLoRA effective scale 2.0 vs 1.0, seq_len listed as unverified candidate). 4B carries observation `field: seq_len, status: confounded` (1024 vs 1536, different data hash, overwritten manifest) and records the unrecoverable earlier run as unverified and not counted. `crates/vox-populi/tests/attempt_ledger_seed.rs` (verdicts and blake3 hashes match tracked receipt cards, chains valid, schema valid) passes. Seeded by `scripts/mens/seed-attempt-ledger.vox` (a `.vox` script, per D-663-18). Forward rule (retrain must change the diagnosed cause, abandon after 3 or capacity_limit) is enforced by criterion 2 code. |
| 5 | Axis `mens` view shows spoke x size scorecard from ledger + receipts; no "TRAINED + GATED" from the hard-coded ladder; Playwright stepper with screenshots | VERIFIED | `cell_scorecard.rs` builds the 3-spoke x 5-size grid; Tauri `mens_cell_scorecard` registered (`main.rs:307`); `CellScorecard.tsx` mounted in `MensTrainingView.tsx:1872`. Greps over `crates/vox-gui/ui/src`: `INITIAL_LADDER`, `TRAINED + GATED`, `afk_running`, `CellStateKind` have no hits outside a negative test (`MensTrainingView.test.tsx:487` asserts those invented strings are absent). `git show cafa7b218` shows deletion of the seeded `cells` map, the matrix and the five handler writes that faked trained/gated/queued states. Only `INITIAL_RUNGS` (rung metadata: name/sha/floor) remains, with no verdict or state. Playwright `e2e/mens-cell-scorecard.spec.ts --project=chromium`: 9/9 pass (not-trained, trained-1-of-3-pass, capped-not-counted, capacity-limit-ended, exhausted-3-of-3, failed, needs-re-gate, rejected, unavailable); the screenshots are in `review-bundle/latest/` (untracked per evidence-asset policy) and the capped-not-counted one shows `not trained` x14, harness 0.8B `no receipt 0/3 . 1 logged (not counted)`. Vitest `CellScorecard.test.tsx` + `MensTrainingView.test.tsx` 24/24 pass. Real-data check: `cell_scorecard::tests::the_real_harness_cells_follow_the_receipts` and `the_real_workspace_has_fifteen_rows_in_a_fixed_order` pass. |

**Score:** 5/5 truths verified, 0 behavior-unverified.

### Requirements Coverage

| Requirement | Status | Evidence |
|-------------|--------|----------|
| LEDG-01 record/status CLI with receipt + diagnosis class | SATISFIED | criterion 1 |
| LEDG-02 4th attempt, post-capacity-limit, unchanged-cause refusals | SATISFIED | criterion 2 |
| LEDG-03 re-gate and capped/incomplete logged, not counted (D-1) | SATISFIED | `derive_kind`, `counted_attempts`; seed has 4 capped logged-not-counted cells |
| LEDG-04 preflight: capped -> incomplete; truncation counts; scale vs siblings | SATISFIED | criterion 3 |
| LEDG-05 harness seed incl. 27B diagnosis and 4B comparison | SATISFIED | criterion 4 |
| LEDG-06 Axis scorecard replaces hard-coded ladder, with Playwright stepper | SATISFIED | criterion 5 |

D-1 (re-gate/capped do not consume attempts), D-3 (harness diagnosed, not required to retrain), D-663-12 (2B counted 1/3, others capped) through D-663-18 all hold in the code and seeded data.

### Specific confirmations requested

- 4th counted attempt refused: yes (`CapReached`, test passes).
- Capacity-limit blocks counted attempts: yes (`CellEnded`; log-only kinds still allowed).
- Unchanged cause refused: yes (`CauseUnchanged`).
- regate/capped/incomplete leave count unchanged: yes (`derive_kind` + `counted_attempts`).
- Preflight marks capped runs incomplete; truncation `unknown` for v1 stats (never 0): yes.
- 27B scale flag in the seeded ledger: yes (`scale_raw_alpha_lower`, `scale_effective_higher`, `scale_direction_disagrees`).
- 4B comparison recorded as confounded: yes.
- No TRAINED + GATED from a hard-coded ladder: yes (no `INITIAL_LADDER` and no fabricated state writes).

### Anti-Patterns Found

No blockers. No `TBD`/`FIXME`/`XXX` introduced in the verified files that lack follow-up references.

### Advisories (non-blocking)

1. **Planning bookkeeping is stale.** `REQUIREMENTS.md` still shows LEDG-01..04 and LEDG-06 unchecked (and "Pending" in the traceability table), and the `ROADMAP.md` Phase 663 plan list and phase checkbox are unchecked. The orchestrator should tick these on phase completion.
2. **Nextest LEAK flag.** `vox-ml-cli ... attempt::tests::status_marks_unreadable_cells` passed but nextest reported it as LEAK (a child holds an open handle). Not a failure; worth a look when the next owner touches `attempt_tests.rs`.
3. **Candle-metal/cuda plugin counters** were verified by reading the code and by the candle-core suite, not by running the plugin-specific finalize tests (heavy GPU-crate builds).
4. **4B attempt count may be under-reported.** The ledger itself records that an earlier completed 4B run (20261204T203737Z) was overwritten and cannot be counted; an owner may append an amended entry if the artifacts exist. This is an honest limitation in the seed, not a defect.
5. Mutation proofs for the three refusals were taken from the executors' logs and not re-run here (no source edits were permitted); the tests were run green against the unmodified code and the rule code was read directly.

### Human Verification Required

None.

## Gaps Summary

No gaps. All five roadmap success criteria and LEDG-01..06 are met by real code, real seeded data and passing tests.

---

_Verified: 2026-12-11_
_Verifier: Claude (gsd-verifier)_
