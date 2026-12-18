---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 03
subsystem: mens
tags: [attempt-ledger, run-facts, preflight, truncation, lora-scale, rslora, mutation-proof]
status: complete
requires:
  - phase: 663-01
    provides: attempt_ledger types, load_cell, CellLedger, ManifestSnapshot, PreflightSnapshot, ReceiptRef
  - phase: 663-02
    provides: truncation counters and skip-stats schema v2 (old runs hold v1 stats with none)
provides:
  - "vox_populi::mens::attempt_run (RunFacts, read_run_facts, derive_kind, parse_launch_argv, parse_launch_argv_checked, resolve_pin_size, read_receipt_ref)"
  - "vox_populi::mens::attempt_preflight (post_run_preflight, effective_scale, sibling_scales, summary_line, merge_post_run)"
  - "optional post_run object in contracts/mens/training-preflight.schema.json"
affects: [663-04, 663-05, 663-06, 663-07]
actuals:
  tokens: 40000
  tasks: 2
  commits: 3
plan_head_before: eeef944de11262947f4acee11f2b8dc6c86a4184
plan_head_after: f64471f4d98a50605450a6d88b5d0ab49f55ab6a
tech-stack:
  added: []
  patterns:
    - "Run directories are untrusted: lenient parse, missing evidence is never agreement"
    - "Allowlist for anything that can count; everything else is incomplete"
key-files:
  created:
    - crates/vox-populi/src/mens/attempt_run.rs
    - crates/vox-populi/src/mens/attempt_run_tests.rs
    - crates/vox-populi/src/mens/attempt_preflight.rs
    - crates/vox-populi/src/mens/attempt_preflight_tests.rs
  modified:
    - crates/vox-populi/src/mens/mod.rs
    - contracts/mens/training-preflight.schema.json
    - crates/vox-populi/tests/training_preflight_schema_validation.rs
key-decisions:
  - "use_rslora is read only from an explicit signal (--use-rslora, --use-rslora=<bool>, --no-use-rslora); absence stays None (coordinator finding 5)"
  - "Without a train record, status is missing unless run_summary says capped false AND the matching telemetry train_complete says the run finished"
  - "resolve_pin_size added as a pub fn so plan 04 can print the named missing-pin error while read_run_facts keeps base_pin/size None"
requirements-completed: [LEDG-03, LEDG-04]
---

# Phase 663 Plan 03: Run facts, derived kind and post-run preflight Summary

A run directory now yields facts, a ledger kind and a hash-bound receipt reference with nothing caller-supplied, and the post-run preflight marks capped runs incomplete, reports truncation as known or `unknown`, and compares rsLoRA-aware effective LoRA scale to sibling sizes.

## What was built

- Task 1 (`7405aab8d`): `attempt_run.rs`. `read_run_facts` (card required, every other file optional), `derive_kind` (incomplete, regate, capped, trained; first match wins), `parse_launch_argv`, `read_receipt_ref`, whitelist `ManifestSnapshot` with no paths.
- Task 2 (`48e4bdf92`): `attempt_preflight.rs`, `post_run` in `training-preflight.json` schema (additive; `required` and `additionalProperties: true` unchanged, verified with `jq -e`), schema test.
- Hardening (`f64471f4d`): five coordinator findings, below.

## Verification

| Command | Result |
|---|---|
| `cargo nextest run -p vox-populi --features mens attempt_ledger attempt_rules attempt_run attempt_preflight` | 51 passed (21 plan-01, 20 attempt_run, 10 attempt_preflight), 0 failed |
| `cargo nextest run -p vox-populi --features mens-train training_preflight` | 2 passed (existing case plus the new post_run case) |
| `cargo check -p vox-populi --features mens` | clean |

`attempt_run.rs` 476 and `attempt_preflight.rs` 243 non-blank lines. No Cargo.toml and no `crate-edges.allow.v1.json` change. Touched files formatted with `rustfmt --config-path . --edition 2024`. No test touches anything outside its tempdir; the real v99 run directories were read only for shape, no test depends on them.

## Mutation proofs

Marker `MUTATION-MARKER` on the mutated line, count 0 before, 1 after the edit, test seen to fail, file restored byte-identical (`cmp` against a pre-mutation copy), count 0 after. `grep -rc MUTATION-MARKER crates/vox-populi/src/mens/` is clean.

| # | Mutation | Test that failed |
|---|----------|------------------|
| T1-1 | `derive_kind` capped branch never fires (capped run reads trained) | `a_capped_run_derives_capped_not_trained`, `epoch_events_counts_epoch_complete_events_after_the_matching_train_start` |
| T1-2 | record-versus-summary consistency check dropped | `mismatched_run_files_derive_incomplete` |
| T1-3 | receipt adapter-hash comparison dropped | `receipt_for_another_adapter_is_refused` |
| T2-1 | unknown truncation coerced to known zero | `truncation_is_unknown_for_v1_stats_never_zero` |
| T2-2 | `effective_scale` ignores rsLoRA | `the_27b_alpha_8_with_rslora_reads_as_raw_lower_effective_higher`, `effective_scale_formula_values`, `raw_alpha_is_never_compared_alone`, `sibling_scales_read_other_cells_of_the_same_spoke` |
| T2-3 | `complete` ignores `capped` | `a_capped_run_is_incomplete_and_not_clean` (needed a new assertion: a record-status `capped` run was already incomplete through its status, so the test now also builds status `trained` with `capped` true) |
| H-1 | summary-only run counts as trained | `a_summary_alone_never_makes_a_trained_run` |
| H-2 | allowlist replaced by the old denylist | `only_the_exact_strings_trained_and_capped_can_count` |
| H-3 | telemetry with no matching `train_complete` accepted | `telemetry_that_cannot_vouch_for_the_run_forces_incomplete` |
| H-4 | receipt/root not canonicalized (`std::path::absolute` instead) | `a_symlink_inside_the_workspace_cannot_smuggle_an_outside_receipt`, `receipt_for_another_adapter_is_refused` |
| H-5 | value flag swallows the next `--flag` | `a_value_flag_never_swallows_the_next_flag` |

## Deviations from Plan

### Coordinator hardening (post-commit review of tasks 1 and 2)

**1. [Rule 1 - Bug] Status fail-open.** With no `train-record.json`, `run_summary.json` alone used to infer `trained` (or `capped`). Now the status is `missing` (so `Incomplete`) unless the summary has an explicit `capped: false` AND the matching telemetry `train_complete` says capped false (the positive completion marker I chose). A train record or summary that exists but cannot be parsed is recorded as an inconsistency. Commit `f64471f4d`.

**2. [Rule 1 - Bug] Allowlist, not denylist.** Only the exact strings `trained` and `capped` (no trimming: ` trained` and `TRAINED` fail) reach `Trained` or `Capped`; any other status maps to `Incomplete` with the raw status quoted in the reason. Commit `f64471f4d`.

**3. [Rule 1 - Bug] Missing telemetry evidence was treated as agreement.** `telemetry.jsonl` that exists but cannot be read or has a non-JSON line, a telemetry file when no run id resolves, and a file with `train_complete` events but none for the run's id, are each an inconsistency (so `Incomplete`). This reverses a behaviour bullet of this plan ("a `train_complete` with no matching run id is ignored"): it is still ignored when the run's own `train_complete` is present, but alone it now fails the run. A missing telemetry file is still just "unavailable". Commit `f64471f4d`.

**4. [Rule 1 - Bug] Receipt TOCTOU and symlink escape.** `read_receipt_ref` canonicalizes the receipt and the root, checks containment on the canonical paths, reads the canonical file once and computes the blake3 from that same in-memory buffer, then parses from it (it no longer calls `file_blake3`, which re-read the file). Consequence: a `..` path inside the workspace now resolves to its real relative path instead of being refused; a symlink out of the workspace is refused. Test changed accordingly. Commit `f64471f4d`.

**5. [Rule 1 - Bug] launch_argv parsing.** A value flag (`--lr`, `--max-runtime-secs`) never consumes a following `--token`; the fact stays `None` and a sentence goes into `inconsistencies` (also for a missing or unparseable value). `use_rslora` is `Some(true)` for `--use-rslora`, `Some(v)` for `--use-rslora=<bool>`, `Some(false)` for `--no-use-rslora`, otherwise `None` (it used to default to `Some(false)` for any non-empty argv). New `parse_launch_argv_checked` returns the problems; `parse_launch_argv` keeps its signature. Commit `f64471f4d`.

**8. [Owner request, applied in plan 04] rsLoRA absence is `Some(false)` for a trainer argv.** `parse_launch_argv_checked` now reads a `launch_argv` that contains the `train` subcommand or a trainer flag (`--lr`, `--alpha`, `--rank`, `--data-dir`, `--max-runtime-secs`, `--curriculum`, `--no-curriculum`) and never names `--use-rslora` or `--no-use-rslora` as `use_rslora = Some(false)`, so v99 siblings read as not-rsLoRA; an empty or unrecognisable argv, and a flag that is named but unreadable (`--use-rslora=maybe`), stay `None`. This supersedes the first owner decision below. Mutation-proven (the default dropped) by `launch_argv_gives_lr_rslora_cap_and_curriculum_only_when_present`.

### Plan-text conflicts

**6. [Rule 3 - Blocking] "a card with no pin is an error" vs "leave base_pin and size None".** The plan text contradicts itself. `read_run_facts` leaves both `None` (as the interface says) and the new `resolve_pin_size(run_dir, root)` returns the named error (`missing base pin: ...`) for plan 04 to print.

**7. [Convention] Branch name vs the worktree allow-list.** Same as plans 01 and 02: the worktree is on `feat/v117-harness-gates`, not an `agent-*` branch; it is not protected and commits went there.

## Owner decisions

- **(Superseded by deviation 8: absence in a trainer argv now means off.) rsLoRA absence is now "unknown", not "off".** The real CLI flag is a bare bool, so absence in practice means off. Under finding 5 a sibling run trained without `--use-rslora` has no effective scale, so it is left out of the sibling median and a cell with only such siblings reports `scale_unverified` (which does not block `clean`). If the owner wants absence-means-off for argvs that clearly come from the real trainer CLI, that is a one-line change in `parse_launch_argv_checked`; it was not made without being asked.
- **Telemetry strictness.** One malformed telemetry line (for example a final line cut by a killed process) now forces `Incomplete`. Conservative; relax only if real runs show it.

## Known Stubs

None.

## Threat Flags

None. T-663-07 (kind from the run's own files, plus allowlist and telemetry evidence), T-663-08 (hash-bound, canonicalized receipt), T-663-09 (whitelist snapshot, test finds no path), T-663-10 (unknown truncation is its own state) are all mutation-proven above.

## Notes for later plans

- Old run directories hold schema v1 skip stats with no truncation keys, so their preflight reports truncation `unknown`; counters also restart on resume, noted in the `known` output.
- `epoch_events` counts events, not finished epochs; the 27B shape (one event, 44 of 319 optimizer steps) is still `Capped`.
- Plan 04 should print `Refusal` and `AppendError` via `Display`; use `resolve_pin_size` for the missing-pin message.

## Self-Check: PASSED

Created files exist, commits `7405aab8d`, `48e4bdf92`, `f64471f4d` are ancestors of HEAD, 51 plus 2 tests pass, marker count 0, `cmp` identical after every mutation.
