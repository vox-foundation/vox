---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 05
subsystem: mens
tags: [attempt-ledger, seeding, v99, harness, vox-script, mutation-proof]
status: complete
requires:
  - phase: 663-04
    provides: "vox mens attempt record and status"
provides:
  - "contracts/mens/attempt-ledger/harness/{0.8B,2B,4B,9B,27B}.v1.json: the seeded v99 harness history"
  - "scripts/mens/seed-attempt-ledger.vox: re-runnable once-only seeding recipe"
  - "crates/vox-populi/tests/attempt_ledger_seed.rs: 8 assertions over the tracked ledger, cards and receipts"
affects: [663-06, 663-07]
actuals:
  tokens: 60000
  tasks: 2
  commits: 4
plan_head_before: ce33b6d746ed92f0cb13371178fbc1d90495a92a
plan_head_after: 7d95ae7be32be388d0454e20b07cef637edd292b
key-files:
  created:
    - crates/vox-populi/tests/attempt_ledger_seed.rs
    - scripts/mens/seed-attempt-ledger.vox
    - contracts/mens/attempt-ledger/harness/0.8B.v1.json
    - contracts/mens/attempt-ledger/harness/2B.v1.json
    - contracts/mens/attempt-ledger/harness/4B.v1.json
    - contracts/mens/attempt-ledger/harness/9B.v1.json
    - contracts/mens/attempt-ledger/harness/27B.v1.json
  modified: []
key-decisions:
  - "Every kind was derived by the command from the run files and matched the expected one (2B trained, the other four capped); the stop rule did not fire"
  - "The skip_curriculum observation says the counter is equal exactly within the data-hash groups AND that those groups coincide with the sequence-length groups, so the five runs cannot separate them (the plan context said it follows the data file and not the sequence length; the files do not show the second half)"
requirements-completed: [LEDG-05]
---

# Phase 663 Plan 05: Seed the harness attempt ledger Summary

The ledger now holds the real v99 harness history: harness 2B is one counted `trained` attempt (1/3, pass), harness 0.8B, 4B, 9B and 27B are `capped` entries that are logged and not counted (0/3), and 27B carries a `hyperparameters` diagnosis written as a candidate list, not a finding. Nothing was retrained and the source runs were not touched.

## Commits

| Hash | Message |
|---|---|
| `3cf5edb4e` | test(663-05): seed assertions and the re-runnable attempt ledger seeding script |
| `79fa6b94a` | test(663-05): let the seed test run against a scratch copy for mutation proofs |
| `83f8991ca` | fix(663-05): seed script quotes plain numbers and checks every claim in its text |
| `7d95ae7be` | feat(663-05): seed the harness attempt ledger with the five v99 runs |

## Tests

| Command | Result |
|---|---|
| `cargo nextest run -p vox-populi --features mens --test attempt_ledger_seed` before seeding (red) | 8 run, 8 failed (ledger files missing): `seeded_cells_have_the_expected_counts`, `verdicts_are_the_tracked_receipt_verdicts`, `hashes_match_the_tracked_cards`, `the_27b_cell_records_the_hyperparameter_diagnosis`, `the_4b_cell_records_the_confound_and_the_unrecoverable_earlier_run`, `the_2b_cell_is_the_only_counted_attempt`, `every_file_is_schema_valid_chained_and_clean`, `only_the_harness_spoke_has_ledger_files` |
| same, after seeding (final tracked state) | 8 run, 8 passed |
| `vox check scripts/mens/seed-attempt-ledger.vox` | passed, 0 warnings |

Added beyond the plan's list: the 4B test also asserts the earlier-run observation (amendment 1); the 27B test also asserts the preflight carries `scale_effective_higher`, `scale_direction_disagrees`, `effective_scale` 2.0 and `sibling_median_effective` 1.0 (amendment 2). The real facts produced the flags, so the stop rule for amendment 2 did not fire.

## The seeded cells

`vox mens attempt status --spoke harness` (freshly built `target/debug/vox-ml-cli`) against the expected state from the plan:

| Cell | Output | Expected | Match |
|---|---|---|---|
| 0.8B | `harness 0.8B  0/3 counted, 1 logged` | 0/3, 1 logged, capped, pass | yes |
| 2B | `harness 2B  1/3 counted, 0 logged` | 1/3, trained, pass, no diagnosis | yes |
| 4B | `harness 4B  0/3 counted, 1 logged` | 0/3, 1 logged, capped, pass | yes |
| 9B | `harness 9B  0/3 counted, 1 logged` | 0/3, 1 logged, capped, pass | yes |
| 27B | `harness 27B  0/3 counted, 1 logged  diagnosis: hyperparameters (steps, max_runtime_secs, lora_alpha, use_rslora, seq_len)` | 0/3, 1 logged, capped, fail, hyperparameters | yes |

Kinds and verdicts (`jq` over the tracked files): trained-entry count is 1 for 2B and 0 for the other four; entry kinds are `capped` for 0.8B, 4B, 9B, 27B and `trained` for 2B; receipt verdicts are pass, pass, pass, pass, fail for 0.8B, 2B, 4B, 9B, 27B; `.entries[0].diagnosis.class` of 27B is `hyperparameters`. The command's own kind reasons: 0.8B capped at 169 of 837 planned optimizer steps, 4B at 114 of 637, 9B at 138 of 637, 27B at 44 of 319, 2B `trained` ("finished without a cap and its files agree", preflight `COMPLETE with warnings: truncation_unknown`: complete true, truncation `unknown`, never zero).

27B stored manifest: alpha 8.0, rsLoRA true, steps 44, seq_len 1024, lr 1.2e-5, grad_accum 8, rank 16. Its stored preflight: `complete` false, flags `incomplete_capped`, `scale_raw_alpha_lower`, `scale_effective_higher`, `scale_direction_disagrees`, `truncation_unknown`; scale block `effective_scale` 2.0, `sibling_median_effective` 1.0, four siblings, formula marked `unverified_in_trainer`. Diagnosis evidence: steps verified, lora_alpha verified, seq_len unverified. Observation texts as recorded:

- 27B `steps` (verified): "the run executed 44 of 319 planned optimizer steps and was stopped by the 16200 second runtime cap. It used gradient accumulation 8 against 4 at the other sizes, so one optimizer step covers more micro-steps."
- 27B `lora_alpha` (verified): raw alpha 8 is lower than the 16 of the other sizes, but rsLoRA is on only here, so the effective scale is higher (stored preflight scale block; formula not confirmed in the trainer).
- 27B `seq_len` (unverified): 27B, 4B and 9B all used 1024, and the 4B and 9B receipts are a pass, so length alone is unlikely to explain the fail, but it was not isolated.
- 4B `seq_len` (confounded): 4B used 1024 while 0.8B and 2B used 1536; the training data hash differs between those groups and the 4B manifest was overwritten by a second run, so the length effect cannot be isolated.
- 4B `skip_curriculum` (verified): 222 for 0.8B and 2B, 239 for 4B, 9B and 27B; equal exactly within the data-hash groups; those groups coincide with the sequence-length groups so these runs cannot separate the two; no truncation counters in the old format.
- 4B `attempt_count` (unverified, amendment 1): an earlier completed run exists in the 4B telemetry (run id `20261204T203737Z`), its artifacts were overwritten and are unrecoverable; it is NOT counted because kind is derived from files that no longer exist; the 4B count may be under-reported; an owner may add an amended entry if they have the artifacts. No counted entry was added.

## Number cross-check (observation texts against the run files)

Each number in the texts above was re-read with `jq` from the source run files: 27B `optimizer_steps` 44, `max_runtime_secs` 16200, `seq_len` 1024, `planned_optimizer_steps_total` 319 (its `train_start`); alpha 16.0 and grad_accum 4 and rank 16 for 0.8B, 2B, 4B, 9B, alpha 8.0 and grad_accum 8 for 27B; seq_len 1536, 1536, 1024, 1024, 1024; `skip_curriculum` 222, 222, 239, 239, 239; the only 4B `train_complete` with `capped:false` is `20261204T203737Z`. All match. The script also reads each of these at run time and stops (exit 2, nothing written) if a statement in its text would be false (hash or sequence-length groups, rsLoRA on 27B only, the 4B and 9B pass verdicts, the 27B fail verdict).

## Source untouched, refusal on re-run

- Fingerprint (size and mtime of 203 files under the five `v99-harness-v2-*` directories, taken before the first seeding run and after the last): `cmp` identical. `find ... -type f -newer <start marker>` printed 0 files. The marker predates all three seeding runs (the first two were discarded, see Deviations), so the evidence covers all of them.
- Second run of the script: exit 2, message `refusing to seed: ledger file(s) already exist (the ledger is append-only): contracts/mens/attempt-ledger/harness/0.8B.v1.json, ... 27B.v1.json`; `shasum` of the five ledger files identical before and after.
- A `git grep` for the macOS and Linux home-directory prefixes over `contracts/mens/attempt-ledger` printed nothing; the script has no home marker, no preflight-write flag and no kind flag (checked with grep); the test's drive-letter and home scans pass.
- `git status` shows nothing under `mens/data/` staged, no `.vox/worktree-setup.marker`, no change to any receipt, card or run directory. No training command was run.

## Mutation proofs

Scratch workspace copy under the session scratchpad (never the tracked files); presence check before each edit, `cmp` against a saved original after each restore, tracked 27B file digest verified unchanged (`shasum -c`) and containing neither mutation.

| # | Mutation (scratch 27B file) | Result |
|---|---|---|
| M1 | `"prev_blake3": "genesis"` to `"genesiz"` (presence count 1 before, `genesiz` count 1 after) | `mens attempt status` printed `harness 27B  UNREADABLE: ledger chain broken at seq 1: an earlier entry was edited or removed` |
| M2 | `"steps": 44,` to `"steps": 45,` (count 1 after) | `status` still loads it (a sole, newest entry is not chain-covered, as the `verify_chain` doc comment says); the seed test run with `VOX_SEED_TEST_ROOT` on the scratch copy failed `the_27b_cell_records_the_hyperparameter_diagnosis` (`left: Some(45)`, `right: Some(44)`) |

M2 is the honest limit of the chain: the seed test, not the chain, is what protects the newest entry's content until a later append chains to it.

## Deviations from Plan

**1. [Rule 1 - Bug] First seeding wrote `Some(1024)` into observation text.** The script's map values were `Option`s and `str()` printed `Some(...)`. Found by reading the written text before running the test. The five generated files were deleted (the script refuses to overwrite) and the script fixed (typed `Map[str, int]` with `unwrap`) and rerun; a second reseed followed after adding two more truthfulness checks (the other sizes agree on alpha, accumulation, rank and no rsLoRA). Only the third, final seed is committed. This was not a hand edit of a ledger file. Commit `83f8991ca`.

**2. [Rule 3 - Blocking] Test root override.** The plan's mutation proof needs the seed test to run against a scratch copy; added an optional `VOX_SEED_TEST_ROOT` environment variable to the test (`79fa6b94a`). Default behaviour unchanged.

**3. [Plan wording] `skip_curriculum` text is weaker than the plan context.** The context says the counter follows the data file "and not the sequence length". The five runs cannot show that: every data-hash group is also exactly one sequence-length group (0.8B and 2B: 1536 and hash `9d9bf14c`; 4B, 9B, 27B: 1024 and hash `461cf6c2`). The recorded text says what the files show (equal within hash groups, groups coincide with length groups, cannot separate). The 4B telemetry is suggestive (the earlier 4B run had 222 skips and 2230 planned micro-steps like 2B, the later 239 and 2548), but its sequence length is unknown, so it does not separate them either.

**4. [Convention] `vox run` used the installed `vox` (build 7286)** and did not need `VOX_SKIP_FRESHNESS_CHECK=1`; `vox check` passed with it.

**5. [Process] Commit grouping.** One commit briefly swept the staged ledger files in with the script fix; the unpushed commit was soft-reset and recommitted as the two commits above.

## Owner decisions and findings to flag

- **27B also differs in `lr` and `grad_accum`.** Its manifest has lr 1.2e-5 against 2.5e-5 for 2B (its launch argv; other sizes not all re-read) and gradient accumulation 8 against 4. Neither is in the diagnosis' `cause_fields` (the plan names steps, runtime cap, alpha, rsLoRA, sequence length). `grad_accum` is mentioned in the `steps` observation. A retrain rule needs only one blamed field to change, so a retrain that changes only the runtime cap would satisfy it without touching alpha or rsLoRA; say if `lr` or `grad_accum` should be added as an amended diagnosis (`vox mens attempt record --amend 1 --size 27B ...`). This summary does not claim a retrain would change only the diagnosed cause.
- **4B count may be under-reported** (earlier completed run, artifacts gone, not counted); an owner with the artifacts can add an amended entry.
- **The newest ledger entry in a cell is not chain-protected** (M2). Review of the tracked file and the seed test are the controls until a later entry chains to it.

## Known Stubs

None.

## Threat Flags

None. T-663-14: no option that writes into the source run is passed, identical fingerprint, 0 files newer than the start marker. T-663-15: no home path in the ledger (scan plus test), every number in observation text read from run files at run time and cross-checked with `jq`.

## Self-Check: PASSED

Seven created files exist; commits `3cf5edb4e`, `79fa6b94a`, `83f8991ca`, `7d95ae7be` are ancestors of HEAD; final test run 8 of 8 passed.
