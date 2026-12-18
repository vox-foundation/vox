---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 01
subsystem: mens
tags: [attempt-ledger, hash-chain, json-schema, refusal-rules, mutation-proof]
status: complete
requires:
  - phase: 662-honest-relative-gate
    provides: frozen_baselines size list, gate_flag and eval_gate spoke profiles
provides:
  - "vox_populi::mens::attempt_ledger (types, ledger_path allow-list, hash chain, load_cell, append)"
  - "vox_populi::mens::attempt_rules (check_new_attempt, cell_summary, changed_fields, active_diagnosis)"
  - "contracts/mens/attempt-ledger.v1.schema.json"
affects: [663-02, 663-03, 663-04, 663-05, 663-06, 663-07]
actuals:
  tokens: 12300
  tasks: 2
  commits: 2
plan_head_before: 521de762b116e4cc966502cc61f92165f86697c8
plan_head_after: ac9362c057f28120e70740d08926ff1603235fb6
tech-stack:
  added: []
  patterns:
    - "Hash-chained append-only JSON ledger, one tracked file per cell"
    - "Pure rule function called by append before any write; a refusal writes nothing"
key-files:
  created:
    - contracts/mens/attempt-ledger.v1.schema.json
    - crates/vox-populi/src/mens/attempt_ledger.rs
    - crates/vox-populi/src/mens/attempt_ledger_tests.rs
    - crates/vox-populi/src/mens/attempt_rules.rs
    - crates/vox-populi/src/mens/attempt_rules_tests.rs
  modified:
    - contracts/index.yaml
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-populi/src/mens/frozen_baselines.rs
key-decisions:
  - "Added one Refusal variant, EntryInvalid(String), for a non-relative receipt path or an empty observation; the plan's list had no home for these"
  - "A diagnosis_update with no diagnosis is DiagnosisInvalid, a missing or wrong target is UnknownTarget"
  - "Preflight is only checked for completeness when present; a trained entry with no preflight snapshot is accepted (plan 03 fills it)"
requirements-completed: [LEDG-01, LEDG-02, LEDG-03]
---

# Phase 663 Plan 01: Attempt Ledger Core Summary

Pure, hash-chained, append-only attempt ledger per (spoke, size) cell in `vox_populi::mens`, with the three refusals (cap of 3, capacity limit ends the cell, blamed field must change) and log-only kinds that never count.

## What was built

- Task 1 (tracer), commit `2fc05c7d1`: schema, `attempt_ledger.rs`, `ledger_path` allow-list (charset check, then profiles with an `eval_gate`, then frozen-baseline sizes), `entry_blake3`/`verify_chain`, `load_cell` (missing file is an empty ledger), `append` (never overwrites an unreadable or tampered file). `frozen_baselines::blake3_hex` made `pub(crate)` (one word). Schema registered in `contracts/index.yaml` as `mens-attempt-ledger-schema-v1`.
- Task 2, commit `ac9362c05`: `attempt_rules.rs` with `Refusal` (plain-sentence `Display`), `check_new_attempt`, `counted_attempts`, `active_diagnosis`, `changed_fields`, `cell_summary`; `append` now calls `check_new_attempt` after the chain-verified load and before the write (`AppendError::Refused`).

## Verification

- `cargo nextest run -p vox-populi --features mens attempt_ledger attempt_rules`: 21 passed, 0 failed (6 ledger tests, 15 rules tests; includes the schema test and the "refusal leaves file byte-identical" test).
- `cargo clippy -p vox-populi --features mens --all-targets`: no warning in the new files. (With `-D warnings` the run stops on a pre-existing lint in `crates/vox-config/src/paths.rs:99`, unrelated; and there is a pre-existing dead-code warning for `write_bound_receipt` in `gate_policy_tests.rs`. Both left alone.)
- Files formatted with `rustfmt --config-path . --edition 2024` on the touched files only. `attempt_ledger.rs` 278 and `attempt_rules.rs` 303 non-blank lines.
- `contracts/ci/crate-edges.allow.v1.json` and every Cargo.toml unchanged; `frozen_baselines.rs` diff is the one line; no `<macos-home>/` string in the new files; tests wrote only into tempdirs (`git status contracts/mens/attempt-ledger` is empty).
- `contracts/index.yaml`: one entry added in the shape of its neighbours; `yq` and `vox ci contracts-index` were not run here, so the index check is left to hosted CI.

## Mutation proofs

Each: marker `MUTATION-MARKER` on the mutated line, count 0 before and 1 after the edit, named test run and seen to fail, edit restored, count 0 again. Final `grep -rc MUTATION-MARKER crates/vox-populi/src/mens/` is clean.

| # | Mutation | Test that failed |
|---|----------|------------------|
| 1 | cap check never fires (`if false && counted >= MAX`) | `fourth_trained_attempt_is_refused` |
| 2 | cell-ended check skipped for trained candidates | `capacity_limit_ends_the_cell_for_trained_attempts_only` |
| 3 | cause-change rule skipped | `unchanged_blamed_field_is_refused` |
| 4 | `counted_attempts` also counts `capped` | `capped_regate_incomplete_do_not_count` |
| 5 | `seed` added to `COMPARABLE_FIELDS` | `seed_only_change_is_refused` |
| 6 | missing value treated as changed | `unverified_side_counts_as_unchanged` |
| 7 | `verify_chain` skipped in `load_cell` | `editing_an_earlier_entry_breaks_load_and_append` |
| 8 | incomplete-run refusal dropped | `incomplete_run_cannot_count` |

## Deviations from Plan

**1. [Rule 2 - Missing critical functionality] Extra `Refusal::EntryInvalid(String)` variant.** The plan requires receipt paths free of `..`, absolute and home prefixes, and non-empty observations, but its `Refusal` list had no variant for them. Added one additive variant; later plans matching on `Refusal` exhaustively need an arm for it (plan 04 CLI should just print `Display`).

**2. [Convention] Branch name vs the worktree allow-list.** The commit-protocol check expects a worktree branch matching `agent-*`; this worktree is on the orchestrator-assigned `feat/v117-harness-gates`, which is not a protected branch. Commits went there as instructed.

**3. [Note] Task 1 shipped `AppendError` with only `Failed`.** The `Refused` variant arrived in Task 2 together with `attempt_rules`, since the type it wraps did not exist yet; the plan itself defers wiring the rules to Task 2.

No stubs, no new network or auth surface, no threat flags.

## Notes for later plans

- `attempt_ledger_tests` is `pub(crate) mod tests` and exposes `workspace()` (tempdir with real profiles and frozen-baselines index) and `entry(kind)`; reuse them for plan 03/04 tests.
- `Entry` serialization is the hash input; adding or reordering `Entry` fields later changes every hash and breaks existing ledger files. Treat the struct as frozen once plan 05 seeds files.
- Pitfall for seeding: the receipt `file` must be workspace-relative and the diagnosis `data`/`hyperparameters` classes need a manifest snapshot on the blamed entry.

## Self-Check: PASSED

Created files exist (schema, 4 Rust files), commits `2fc05c7d1` and `ac9362c05` are ancestors of HEAD, 21 tests pass, marker count 0.
