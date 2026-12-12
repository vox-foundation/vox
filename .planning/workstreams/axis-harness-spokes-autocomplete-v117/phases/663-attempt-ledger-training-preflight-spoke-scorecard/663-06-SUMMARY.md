---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 06
subsystem: mens
tags: [cell-scorecard, gate-flag, tauri-command, attempt-ledger, mutation-proof]
status: complete
requires:
  - phase: 663-05
    provides: "seeded harness attempt ledger files and the tracked v99 re-gate receipts"
provides:
  - "vox_populi::mens::cell_scorecard (CellScorecard, CellRow, Attempts, DiagnosisView, cell_scorecard, cell_scorecard_with)"
  - "vox_orchestrator::catalog re-export of the same names"
  - "Tauri command mens_cell_scorecard and testable scorecard_in"
affects: [663-07]
actuals:
  tokens: 6500
  tasks: 2
  commits: 2
plan_head_before: 4a216de20bc68d9d2c28f936fb0b4349505ae735
plan_head_after: 5b006106947abc8b6a37c0c5efd7568f7a6e9d82
key-files:
  created:
    - crates/vox-populi/src/mens/cell_scorecard.rs
    - crates/vox-populi/src/mens/cell_scorecard_tests.rs
    - crates/vox-gui/src/commands/mens_cell_scorecard.rs
  modified:
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-orchestrator/src/catalog.rs
    - crates/vox-gui/src/commands/mens_run_reports.rs
    - crates/vox-gui/src/commands/mod.rs
    - crates/vox-gui/src/main.rs
key-decisions:
  - "The scorecard verdict is the state gate_flag recomputes from the directory of the cell's latest receipt; the ledger's stored receipt verdict is never read"
  - "reason is filled only for verdicts the scorecard itself decides (no_receipt, unknown); gate verdicts keep their reason inside gate_flag"
requirements-completed: [LEDG-06]
---

# Phase 663 Plan 06: Cell scorecard backend Summary

The library now returns the 15-cell spoke x size grid from the ledgers and the gate receipts, and the Axis backend serves it as one Tauri command, `mens_cell_scorecard`, through the shared gate reader. On the real tracked workspace harness reads passed x4 (0.8B, 2B, 4B, 9B), failed for 27B with its `hyperparameters` diagnosis (cause fields include `steps`), and all ten rust and vox-lang cells read `not_trained`.

## Commits

| Hash | Message |
|---|---|
| `5ae7fd99d` | feat(663-06): library spoke x size scorecard from ledgers and gate receipts |
| `5b0061069` | feat(663-06): mens_cell_scorecard Tauri command over the shared gate reader |

## What was built

- Task 1 (tracer): `cell_scorecard.rs` (195 non-blank lines) and `cell_scorecard_tests.rs`. Spokes are the profiles with an `eval_gate`, sorted; sizes are the distinct frozen-index sizes in numeric order (unparsable sorts last). Per cell: `load_cell` error gives `unknown` with the reason (absolute ledger root stripped) and no attempts; no entries gives `not_trained`; entries without a receipt give `no_receipt`; otherwise the receipt path must be plain relative (absolute, `~`, backslash, `..` and `.` components are `unknown`), its digest must equal the ledger's stored `blake3` (else `unknown`, "receipt changed since it was recorded"), then `gate_flag(receipt dir, gate_root)` decides. Each cell runs under `catch_unwind`, so every cell yields one row. `cell_scorecard_with(ledger_root, gate_root)` is the seam; `cell_scorecard(root)` calls it with one root twice. `Err` only when the profiles file or frozen index cannot be read, or either list is empty.
- Task 2: one `pub use` statement in `catalog.rs` under the same `runtime` gate as the `gate_flag` re-export (rustfmt lays it out over four lines), `mens_cell_scorecard.rs` (`scorecard_in` plus the async command on `tauri::async_runtime::spawn_blocking`), `workspace_root_dir` made `pub(super)` (the only change in `mens_run_reports.rs`), module line in `commands/mod.rs`, registration in `main.rs` right after `mens_ladder_status`.

## Tests

| Command | Result |
|---|---|
| `cargo nextest run -p vox-populi --features mens cell_scorecard` | 12 run, 12 passed |
| `cargo check -p vox-orchestrator --features runtime` | clean |
| `cargo nextest run -p vox-gui mens_cell_scorecard` | 4 run, 4 passed (the 2 new tests, each listed under both the `vox-gui` bin and the `search_probe_test` binary that compiles the same module) |

The 12 library tests: `the_real_workspace_has_fifteen_rows_in_a_fixed_order`, `the_real_harness_cells_follow_the_receipts`, `cells_without_a_ledger_are_not_trained`, `entries_without_a_receipt_are_no_receipt_never_green`, `the_stored_verdict_never_decides`, `a_changed_receipt_file_is_unknown`, `receipt_paths_that_escape_the_workspace_are_unknown`, `a_broken_ledger_only_breaks_its_own_cell`, `ended_and_exhausted_are_reported`, `attempts_cap_comes_from_the_ledger_constant`, `unreadable_grid_inputs_are_an_error_not_an_empty_grid`, `the_json_shape_is_the_contract`. The two GUI tests: `scorecard_in_serialises_the_library_scorecard`, `an_unreadable_workspace_is_an_error_string`. Real-workspace tests are read-only: `git status --porcelain` is identical before and after the run.

Tracer gate: re-ran `<verify>` end to end after the commit (12/12), then expanded.

## Mutation proofs

Marker `MUTATION-MARKER` on the mutated line, presence check of the original text (count 1) before each edit, marker count 1 during, file restored and compared byte for byte, marker count 0 after. Mutations applied to `cell_scorecard.rs` only.

| # | Mutation | Test that failed |
|---|---|---|
| 1 | `no_receipt` mapped to `passed` | `entries_without_a_receipt_are_no_receipt_never_green` |
| 2 | verdict taken from the stored receipt verdict (`pass` gives `passed`) instead of `gate_flag` | `the_stored_verdict_never_decides` |
| 3 | digest comparison skipped (`if false && ...`) | `a_changed_receipt_file_is_unknown` (the test first asserts the gate alone still reads the edited file as passed, so the digest is the only guard) |
| 4 | ledger error turned into `not_trained` | `a_broken_ledger_only_breaks_its_own_cell` |

## Acceptance checks

- `git diff --stat 4a216de20..HEAD` for source: `catalog.rs` (+4), `mens_run_reports.rs` (1 line, `fn` to `pub(super) fn`), `commands/mod.rs` (+1), `main.rs` (+1), the new module, and the three new populi files plus `mens/mod.rs` (+3).
- `git grep -c mens_cell_scorecard` is 1 in `main.rs` and 1 in `commands/mod.rs`.
- No Cargo.toml and nothing under `contracts/` changed (`contracts/ci/crate-edges.allow.v1.json` untouched, no new crate edge); no home-directory path string in the new files; no `MUTATION-MARKER` left.
- `git grep mens_ladder_status` hand-maintained hits are only `mens_run_reports.rs`, `main.rs`, `ui/e2e/lib/tauriMock.ts` and `MensTrainingView.tsx` (plus the generated coverage report and planning docs): no other registry to mirror here. `tauriMock.ts` and the TypeScript mirror are plan 07's.

## Deviations from Plan

**1. [Note] The re-export is one `pub use` statement but four lines**, because rustfmt wraps six names. Nothing else in `catalog.rs` changed.

**2. [Note] Tauri sidecar and UI dist were already present** in this worktree (`target/release/vox-aarch64-apple-darwin`, `vox-ml-cli-aarch64-apple-darwin`, `crates/vox-gui/ui/dist`), so `cargo nextest run -p vox-gui` built without the one-time `gui-build` fix; nothing was built or committed for it.

**3. [Rule 2 - extra hardening, within plan intent] Receipt paths** `~`-prefixed, backslash-prefixed and `.` components are also rejected (plan named absolute and `..`), and ledger error text has the ledger root replaced by `.` so the UI payload carries no machine path. Covered by `receipt_paths_that_escape_the_workspace_are_unknown` and `a_broken_ledger_only_breaks_its_own_cell`.

**4. [Note] Test-first order.** Implementation and tests were written together and the tests passed on the first run; the four mutation proofs then show each guard is load-bearing, which is the evidence the plan asks for.

## Follow-ups and notes

- The legacy `TRAINED · GATED` derivation in `mens_run_reports.rs` (`read_ladder_status` cells) is untouched, as the plan directs; plan 07's UI ignores `cells`. Removing the legacy code is a follow-up.
- `gate_policy_tests.rs` still has the pre-existing dead-code warning for `write_bound_receipt` (seen in every populi test build); not touched.
- For plan 07: the TypeScript mirror must use these exact field names: `CellScorecard { schema, spokes, sizes, rows }`, `CellRow { spoke, size, verdict, reason, attempts, ended, exhausted, diagnosis, latest_kind, gate_flag }` (explicit nulls), `Attempts { counted, cap, logged }`, `DiagnosisView { class, cause_fields, summary }`, `GateFlag { state, spoke, reason }`; verdict strings `not_trained`, `no_receipt`, `passed`, `failed`, `inconclusive`, `needs_re_gate`, `unknown`. Tauri command name `mens_cell_scorecard`, no arguments.

No stubs, no new network or auth surface, no threat flags.

## Self-Check: PASSED

Created files exist (`cell_scorecard.rs`, `cell_scorecard_tests.rs`, `mens_cell_scorecard.rs`); commits `5ae7fd99d` and `5b0061069` are ancestors of HEAD; 12 + 4 tests pass; marker count 0.
