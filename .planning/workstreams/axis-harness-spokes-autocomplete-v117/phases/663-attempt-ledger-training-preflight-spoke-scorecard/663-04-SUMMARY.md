---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 04
subsystem: mens
tags: [attempt-ledger, cli, vox-mens-attempt, registry, mutation-proof]
status: complete
requires:
  - phase: 663-01
    provides: attempt_ledger (append, load_cell, ledger_path, Entry, Kind, Diagnosis)
  - phase: 663-02
    provides: truncation counters
  - phase: 663-03
    provides: attempt_run (read_run_facts, derive_kind, read_receipt_ref, resolve_pin_size), attempt_preflight
provides:
  - "vox mens attempt record and vox mens attempt status (crates/vox-ml-cli/src/commands/mens/attempt.rs)"
  - "attempt::{AttemptArgs, AttemptCmd, RecordArgs, StatusArgs, DiagnosisArg, Outcome, record_output, status_output, run}"
  - "JSON status schema vox_mens_attempt_status_v1"
  - "mens.attempt.record and mens.attempt.status in the catalog, command registry, capability registry, inventory and cli.md"
affects: [663-05, 663-06, 663-07]
actuals:
  tokens: 60000
  tasks: 2
  commits: 3
plan_head_before: 441ece88fb7a29515f67c353ee68390675be8ca3
plan_head_after: 5afa21b29e9f52e16f3e959658ad4f2c087410b4
tech-stack:
  added: []
  patterns:
    - "Output functions take a workspace root and return text plus accepted, so tests run against a tempdir workspace"
    - "The kind is never an input: no flag, derived from the run files, mutation-proven"
key-files:
  created:
    - crates/vox-ml-cli/src/commands/mens/attempt.rs
    - crates/vox-ml-cli/src/commands/mens/attempt_tests.rs
  modified:
    - crates/vox-ml-cli/src/commands/mens/mod.rs
    - crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs
    - crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs
    - crates/vox-populi/src/mens/attempt_run.rs
    - crates/vox-populi/src/mens/attempt_run_tests.rs
    - contracts/operations/catalog.v1.yaml
    - contracts/cli/command-registry.yaml
    - contracts/capability/capability-registry.yaml
    - contracts/reports/operations-catalog-inventory.v1.json
    - docs/src/reference/cli.md
key-decisions:
  - "A trainer argv that never names --use-rslora reads use_rslora = Some(false); empty, unrecognisable or unreadable-flag argvs stay None (owner request, pre-task)"
  - "The path allow-list (load_cell) runs before the spoke-claim check, so a spoke with no eval_gate gets the allow-list error and a gated but unclaimed spoke gets the claimed-spokes error"
  - "--diagnosis needs --evidence except capacity-limit, where an empty summary is left to the rule refusal"
requirements-completed: [LEDG-01, LEDG-02, LEDG-03]
---

# Phase 663 Plan 04: `vox mens attempt record` and `status` Summary

One finished run directory now records as one ledger entry through `vox mens attempt record` (kind, receipt, manifest snapshot and preflight all read from the run's own files, no kind flag), refusals print the rule and exit 1 with nothing written, `--amend` appends a later diagnosis, and `vox mens attempt status` prints n/3 per cell and shows an unreadable ledger as unreadable.

## What was built

- Pre-task (`6eaa0042b`): `parse_launch_argv_checked` reads a missing `--use-rslora` as `Some(false)` when the recorded argv is recognisably the trainer (the `train` token or one of `--lr --alpha --rank --data-dir --max-runtime-secs --curriculum --no-curriculum`) and the argv names neither `--use-rslora` nor `--no-use-rslora`. Empty or unrecognisable argvs stay `None`, and a named but unreadable flag (`--use-rslora=maybe`) stays `None` with the problem reported. The earlier hardening (no swallowing of the next flag, explicit signals) is intact. 663-03-SUMMARY deviation 8 records it.
- Task 1, tracer (`0cc2792e9`): `attempt.rs` (488 non-blank lines) with tests in `attempt_tests.rs`; `pub(crate) mod attempt;` in `mens/mod.rs`; `Attempt` variant in `PopuliMensTail` and the dispatch arm `std::process::exit(attempt::run(args)?)`.
- Task 2 (`5afa21b29`): the five registry and doc files, nested rows with no parent row.

Behaviour notes:

- `record` flow: `read_run_facts`, require a derived size (a card with no pin prints `resolve_pin_size`'s `missing base pin: ...` message), cross-check `--size`, `load_cell` (allow-list), spoke must be claimed by the card when it claims any, `derive_kind`, receipt (explicit path that fails is an error; a missing default path means no receipt; the receipt is hash-bound by `read_receipt_ref`), `post_run_preflight` against `sibling_scales`, then `append` (or `check_new_attempt` for `--dry-run`). `Refusal` and `AppendError` are printed through `Display`.
- `--write-preflight` merges only after a successful non-dry-run append; a merge failure keeps `accepted: true` and says the entry was recorded but `training-preflight.json` was not updated.
- `--evidence` and every `--observe` item are rejected when they contain a home-directory prefix or a drive-letter path (the check builds its home-directory patterns at run time, so no tracked file carries a machine path).
- `status` crosses every spoke with an `eval_gate` (or `--spoke`) with every frozen size, smallest first (`0.8B, 2B, 4B, 9B, 27B`); a cell with no file prints `0/3  no ledger`; the `3` comes from `MAX_COUNTED_ATTEMPTS`.

## Verification

| Command | Result |
|---|---|
| `cargo nextest run -p vox-populi --features mens-train attempt` (after the pre-task) | 55 passed |
| `cargo nextest run -p vox-ml-cli attempt` | 14 run, 14 passed: 12 new `commands::mens::attempt::tests::*`, plus 2 unrelated `distill_rust_rft` tests that match the filter |
| `cargo check -p vox-ml-cli` | clean for the new files (compiled by nextest and `cargo run`; the pre-existing warnings in `distill_rust_rft.rs` and `rust_spoke_mix.rs` are not from this plan) |
| `cargo run -p vox-ml-cli -- mens attempt --help` | lists `record`, `status`, `help` (output below) |
| `cargo run -p vox-ml-cli -- mens attempt status --spoke harness` | five lines, `harness 0.8B  0/3  no ledger` through `harness 27B  0/3  no ledger`, exit 0 |
| `VOX_SKIP_FRESHNESS_CHECK=1 target/debug/vox ci command-compliance` | capability-registry OK, `contracts/cli/command-registry.yaml` OK, `operations-verify OK (1453 catalog rows, inventory report updated)`, cli-synonyms OK; then stops at the known stale generated page (see Deviations) |
| `jq . contracts/reports/operations-catalog-inventory.v1.json` | parses; `catalog_operations` 1451 to 1453, `cli_only_operations` 1021 to 1023, `cli_path_count` 1070 to 1072 (each exactly +2; the verifier recomputed 1453 itself) |
| `git diff --name-only` for this plan | no `contracts/ci/`, no `Cargo.toml`, no `*.generated.md`, no `gui-surface-*.json` |

`mens attempt --help`:

```text
Record a finished training run in the per-cell attempt ledger, or print each cell's n/3 status

Usage: vox-ml-cli mens attempt [OPTIONS] <COMMAND>

Commands:
  record  Record one finished run as one ledger entry (kind derived from the run's files)
  status  Print counted attempts, logged entries and the active diagnosis per cell
  help    Print this message or the help of the given subcommand(s)
```

New tests (all in `attempt_tests.rs`, tempdir workspace with copies of `domain-profiles.yaml` and `frozen-baselines.v1.json`): `record_a_finished_run_writes_one_trained_entry`, `the_kind_comes_from_the_run_not_the_operator` (includes the clap rejection of `--kind`), `a_refusal_exits_1_and_writes_nothing`, `size_cross_check_and_spoke_claim`, `dry_run_writes_nothing_and_reports_the_would_be_entry`, `an_explicit_receipt_that_fails_is_an_error_a_missing_default_receipt_is_not`, `status_marks_unreadable_cells`, `free_text_with_a_home_path_is_refused`, `status_json_has_the_schema_and_one_row_per_size`, plus three extra: `bad_observe_and_stray_diagnosis_flags_are_errors`, `amend_appends_a_diagnosis_update_to_an_earlier_attempt`, `write_preflight_merges_only_after_a_recorded_entry`. Pre-task test: `launch_argv_gives_lr_rslora_cap_and_curriculum_only_when_present` extended (trainer argv absent flag, trainer flag alone, three opaque argvs, unreadable named flag).

## Mutation proofs

Marker `MUTATION-MARKER` on the mutated line: count 0 before, 1 after the edit, test seen to fail, file restored (`cmp` against a pre-mutation copy), count 0 after; no marker anywhere in `crates/vox-ml-cli/src` or `crates/vox-populi/src` at the end.

| # | Mutation | Tests that failed |
|---|----------|-------------------|
| P-1 | `parse_launch_argv_checked` never defaults an absent `--use-rslora` to `Some(false)` | `launch_argv_gives_lr_rslora_cap_and_curriculum_only_when_present` |
| T1-1 (plan) | `record_output` passes `Kind::Trained` regardless of `derive_kind` | `the_kind_comes_from_the_run_not_the_operator`, `an_explicit_receipt_that_fails_is_an_error_a_missing_default_receipt_is_not`, `write_preflight_merges_only_after_a_recorded_entry` (11 passed, 3 failed) |
| T1-2 (extra) | `--dry-run` falls through to `append` (`if false && args.dry_run`) | `dry_run_writes_nothing_and_reports_the_would_be_entry` |

## Deviations from Plan

**1. [Owner request, pre-task] rsLoRA absence.** Described above; supersedes the owner decision in 663-03.

**2. [Rule 3 - Blocking] `blake3_hex` is `pub(crate)` in `vox-populi`.** The record test needed the receipt digest from another crate, so it uses the public `frozen_baselines::file_blake3`. No production change.

**3. [Rule 3 - Blocking] `command-compliance` could not run un-overridden.** The installed `vox` and `target/debug/vox` are both built at commit 7286 against a working tree at 7356, and `vox ci` refuses a stale binary. I ran it with `VOX_SKIP_FRESHNESS_CHECK=1` (a cold rebuild of `vox-cli` was out of the lean-verification budget). Result as in the table: the registry, capability and operations checks pass; the command-registry embedded-registry comparison is skipped by that override ("Hosted CI re-checks it"); and it ends with `docs/src/reference/cli-command-surface.generated.md is stale; run vox ci command-sync --write`. That last item is the generated page that the plan and AGENTS.md leave to the hosted `ssot-autoregen` job, so it was not hand-edited. `ssot-drift` was not run (same stale binary).

**4. [Convention] Test helper not reused from plan 03.** The plan-03 fixture helpers are private to `vox-populi` and cross-crate reuse would need a shared test crate or a crate edge, so `attempt_tests.rs` has its own small fixture builder (as the plan allowed).

**5. [Convention] Branch name vs the worktree allow-list.** Same as plans 01 to 03: the worktree is on `feat/v117-harness-gates`; commits went there.

Plan-text notes, no deviation: the catalog rows were inserted in id order (`mens.attempt.*` before `mens.bench-completion`), which is not where the precedent put `mens.gate-status`; the `jq -e` verify is vacuous on its own, so the `+2` diff and grep-count criteria were run (grep counts for `mens.attempt.record`, `cli.mens.attempt.record` and both `status` forms are all at least 1).

## Owner decisions

- **Refused `--diagnosis` without `--evidence`.** The CLI treats a diagnosis with no summary sentence as an input error (except `capacity-limit`, which the ledger rule refuses itself). Say if an empty summary should be allowed for the other classes.
- **A default receipt that exists but fails is an error, even for a capped run.** For example a stale `gate_receipt.<spoke>.json` bound to another adapter blocks logging until it is removed or an explicit `--receipt` is given. This is the strict reading of "an explicit path that fails is an error"; relax if seeding hits it.
- **`--spoke` not claimed by the card.** Enforced only when the card claims at least one spoke; a card with no `spokes` is accepted for any gated spoke, as the plan worded it.

## Known Stubs

None.

## Threat Flags

None. T-663-11 (no kind flag asserted by clap, size cross-check, claimed-spoke check, hash-bound receipt, mutation T1-1), T-663-12 (allow-list through `load_cell`, receipt must canonicalize inside the root and is stored relative) and T-663-13 (free text checked, manifest whitelist from plan 03) are covered by the tests above.

## Notes for later plans

- Plan 05 seeding can call `vox mens attempt record --run-dir <v99 run> --spoke harness --receipt <contracts/reports/...gate_receipt.harness.json> --diagnosis ... --observe field:status:text` per run; the receipt must be inside the workspace and carry `inputs.adapter_sha256` equal to the run's card.
- The status JSON row shape (`spoke, size, counted, cap, logged, ended, exhausted, diagnosis, latest_kind, latest_receipt, unreadable`) is what plan 06's scorecard command can reuse; `status_output` is `pub` for that.
- `docs/src/reference/cli-command-surface.generated.md` still needs the hosted regeneration.

## Self-Check: PASSED

`attempt.rs`, `attempt_tests.rs` exist; commits `6eaa0042b`, `0cc2792e9`, `5afa21b29` are ancestors of HEAD; marker count 0 after every mutation; 12 plus 55 tests pass.
