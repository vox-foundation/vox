---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
fixed_at: 2026-12-11T00:00:00Z
review_path: .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/663-attempt-ledger-training-preflight-spoke-scorecard/663-REVIEW.md
iteration: 1
findings_in_scope: 9
fixed: 9
skipped: 0
status: all_fixed
---

# Phase 663: Code Review Fix Report

**Fixed at:** 2026-12-11
**Source review:** 663-REVIEW.md
**Iteration:** 1

**Summary:**
- Findings in scope (as directed by the caller): 9 (CR-01, CR-02, WR-01, WR-03, WR-07, WR-08, WR-09, WR-05, WR-06)
- Fixed: 9
- Not attempted, by direction: 7 (WR-02, WR-04, WR-10, IN-01 to IN-04), listed below
- Verification ran in the main checkout (`workflow.use_worktrees` is `false`); no worktree was created.

## Fixed Issues

### CR-01: Scorecard shows green "Gate: pass" for capped cells

**Files modified:** `crates/vox-populi/src/mens/cell_scorecard.rs`, `crates/vox-populi/src/mens/cell_scorecard_tests.rs`, `crates/vox-gui/src/commands/mens_cell_scorecard.rs`, `crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx`, `CellScorecard.test.tsx`, `crates/vox-gui/ui/e2e/mens-cell-scorecard.spec.ts`, `crates/vox-gui/ui/e2e/lib/tauriMock.ts`
**Commit:** 516c5bccf
**Applied fix:** The verdict stays the recomputed gate state. A new `provisional` field (`capped`, `incomplete`, `regate`, `unverified`, `ended`) is set when the verdict is `passed` but the newest receipt-bearing entry, or for a re-gate the entry that first recorded the same adapter, is not a counted `trained` run with a complete preflight, or when a capacity limit ended the cell. `CellScorecard.tsx` renders "pass (capped run, not counted)" (and the incomplete, re-gate, ended and unverified variants) in the warning colour and never "Gate: pass" for such a row; an unreadable qualifier fails closed to unknown. The tests that asserted the old green behaviour now run over the real seeded ledgers: 0.8B, 4B and 9B (capped plus pass) are provisional, 2B (counted trained pass) is a plain pass, 27B (fail) stays failed, in Rust (`cell_scorecard`, `vox-gui`), vitest and Playwright (new `capped-pass` spec with screenshot).
**Interpretation note:** "respect `ended`/`exhausted`" was implemented as follows. `ended` qualifies a pass (`provisional = ended`). `exhausted` does not: a pass on the last allowed attempt is still a plain pass, and the row already carries `EXHAUSTED: 3/3`.
**Needs human verification:** the provisional-origin rule for re-gate entries (a re-gate inherits the kind of the entry that first recorded the adapter).

### CR-02: A diagnosis_update can re-anchor the cause-change rule

**Files modified:** `crates/vox-populi/src/mens/attempt_rules.rs`, `attempt_rules_tests.rs`
**Commit:** a6100715f
**Applied fix:** A new counted attempt is compared with the latest counted attempt's manifest (the blamed entry itself only while nothing is counted yet) and must change a blamed field of every standing diagnosis. Standing diagnoses are those recorded at or after the latest counted attempt, latest per blamed attempt, so an update retargeted at an older attempt adds a diagnosis but cannot move the baseline. Any standing `gate_bookkeeping` still blocks retraining. Tests: update targeting a non-latest attempt (two variants), two simultaneous standing diagnoses, diagnosis on a capped run.
**Needs human verification:** a counted attempt discharges diagnoses recorded before it, so a retrain after a passing attempt with no diagnosis of its own is no longer held to an older diagnosis. Previously the latest diagnosis anywhere applied.

### WR-01: `append` has no lock and a non-atomic write

**Files modified:** `crates/vox-populi/src/mens/attempt_ledger.rs`, `attempt_ledger_tests.rs`, `.gitignore`
**Commit:** beb131e48
**Applied fix:** `append` holds an exclusive `std::fs::File::lock` on an untracked `<cell>.v1.json.lock` sidecar across load, rule check and write, and writes through a synced temp file plus rename. No new dependency. The sidecar pattern is gitignored. A 16-thread test checks that every entry lands in a valid chain with no temp file left over. A refused append still creates the empty sidecar.

### WR-03: Entry hash over non-canonical JSON

**Files modified:** `crates/vox-populi/src/mens/attempt_ledger.rs`, `attempt_ledger_tests.rs`, `crates/vox-populi/tests/attempt_ledger_seed.rs`
**Commit:** f322f10d6
**Applied fix:** `entry_blake3` key-sorts `preflight.details` (the only free-form value) before hashing. Struct fields already serialize in declaration order, so the `Entry` field set is unchanged. Tests: the same entry with two `details` key orders hashes the same (fails if the sorting is removed, which also shows `preserve_order` is active in the test build); the five tracked harness ledgers load, verify, and their seeded entries keep pinned canonical digests.
**Finding that differs from the review:** all five tracked ledgers store `details` in insertion order (`truncation, skips, progress, scale`), not sorted, so a build with `preserve_order` computed a different digest for them than a build without it. No tracked file records any entry digest (every `prev_blake3` is `genesis`), so no recorded hash changed and no reseed was needed. The files are untouched. The canonical digest equals what a build without `preserve_order` computes. If the caller wants the old insertion-order digest preserved instead, that needs a decision before the first append to any seeded cell.

### WR-07: Scorecard does not tie the receipt to the cell or the entry

**Files modified:** `crates/vox-populi/src/mens/cell_scorecard.rs`, `cell_scorecard_tests.rs`
**Commit:** 4463d1d82
**Applied fix:** The verdict reads `unknown` unless the gate that judged the receipt directory is the row's spoke (`gate_flag.spoke`) and the adapter card next to the receipt names the entry's `adapter_sha256`. A harness receipt filed under another cell, a mismatched hash and an entry with no hash all read unknown. The real seeded cells still pass the check.

### WR-08: Scorecard and CLI do not replay the rules on load

**Files modified:** `crates/vox-populi/src/mens/attempt_rules.rs`, `attempt_ledger.rs`, `attempt_ledger_tests.rs`, `cell_scorecard_tests.rs`
**Commit:** f1065207a
**Applied fix:** `load_cell` also runs `verify_counted_invariants`: no counted attempt beyond the cap, after a capacity-limit diagnosis, without a complete preflight or without a receipt, and no diagnosis after a capacity limit. The error names the first bad `seq`; the scorecard reads that cell `unknown`; `append` refuses to extend it. This is the narrower set named in the direction, not a full replay of `check_new_attempt` (the cause-change rule is not re-run on load).

### WR-09: `check_trained` treats a missing preflight as complete

**Files modified:** `crates/vox-populi/src/mens/attempt_rules.rs`, `attempt_rules_tests.rs`
**Commit:** 06f756e96
**Applied fix:** A trained entry needs a preflight that says `complete`; none is refused as `IncompleteRunCannotCount`. Test helpers that built bare trained entries now carry a complete preflight.

### WR-05: Counting evidence is fail-open when sibling run files are absent

**Files modified:** `crates/vox-populi/src/mens/attempt_run.rs`, `attempt_run_tests.rs`
**Commit:** fd213c978
**Applied fix:** `derive_kind` now decides the cap first: a capped signal from any source (record, summary, telemetry) yields `capped` (or `regate` for a known adapter), even when the run's files contradict each other. It is still never counted. `training_manifest.json` and `training_skip_stats.json` now report an unparsable file as an inconsistency, like the record, summary and telemetry already did, so a corrupt file turns a would-be counted run incomplete.
**Behaviour change:** several existing tests asserted `incomplete` for runs that carry a capped signal plus a contradiction or a missing sibling (including "a summary alone that says capped"); they now assert `capped`. Counted vs not counted is unchanged.
**Not done from the review text:** requiring `run_summary.json` and a matching `train_complete` for `trained`, bounding consecutive `incomplete` entries, and binding `clean` to a hash of the stats file. The direction named only the two items above.

### WR-06: Run-derived strings persisted without validation

**Files modified:** `crates/vox-populi/src/mens/attempt_rules.rs`, `attempt_rules_tests.rs`, `attempt_run.rs`, `attempt_run_tests.rs`, `crates/vox-ml-cli/src/commands/mens/attempt.rs`, `attempt_tests.rs`, `contracts/mens/attempt-ledger.v1.schema.json`
**Commits:** 585d7457c, dbb101e71 (follow-up: fixtures built without literal home paths)
**Applied fix:** `read_run_facts` drops and reports any run id, adapter digest, corpus hash, train-data hash, base revision or skip-stats schema that is not `[A-Za-z0-9_.-]{1,64}` or a 16-64 digit hex digest. The append rules re-check the same at the sink, and every string leaf of an entry (including `preflight.details`) is screened for machine paths (home, temp, volume, drive and `~` forms). The CLI shares that one definition. The schema carries the same patterns; the tracked ledgers still validate.
**Test fixtures changed:** card fixtures in `attempt_run_tests.rs` and the CLI `attempt_tests.rs` used `c1`/`t1` as hashes; they are now 16-digit hex.

## Verification

All runs in the main checkout, backgrounded with `timeout`, scoped as directed.

- `cargo nextest run -p vox-populi --features mens -E 'binary(attempt_ledger_seed) | test(attempt) | test(cell_scorecard)'`: 91 passed (84 unit, 7 seed).
- `cargo nextest run -p vox-ml-cli -E 'test(attempt)'`: 14 passed.
- `cargo nextest run -p vox-gui -E 'test(mens_cell_scorecard)'`: 4 passed.
- `pnpm --dir crates/vox-gui/ui typecheck`: clean.
- vitest `CellScorecard` and `MensTrainingView`: 27 passed (15 + 12).
- Playwright `mens-cell-scorecard` and `mens-gate-badge`: 17 passed (the capped-pass screenshot is in the git-ignored review-bundle and is not committed).

**Mutation proofs (each restored, with a presence check before and after):**
- CR-01 Rust: provisional computation replaced by `None`; 3 tests fail. CR-01 UI: `provisional` parsed as `null`; 2 vitest tests fail.
- CR-02: baseline forced back to the blamed entry; `a_retargeted_update_is_still_measured_against_the_latest_attempt` fails. (The first test alone did not catch this mutation, so the second scenario was added.)
- WR-01: lock call removed; the 16-thread test fails on every run (3 of 3).
- WR-03: key sorting removed; the two-key-order test fails.
- WR-07: spoke check removed, then adapter check removed; the new test fails each time.
- WR-08: the load-time check removed; both new tests fail.
- WR-09: old condition restored; the new test fails.
- WR-05: cap-first branch gated on `consistent`, then the stats file read without the inconsistency report; 3 and 1 tests fail.
- WR-06: sink check removed, then the adapter-digest validation removed; each new test fails.

## Skipped Issues (not attempted, by direction)

### WR-02: Deleting or truncating a ledger resets the cap with no trace

**File:** `crates/vox-populi/src/mens/attempt_ledger.rs`
**Reason:** Known limit. Detecting removal needs an external anchor (a tracked head registry checked in CI, or a base-branch comparison) that the ledger cannot supply about itself. PR review of the tracked file stays the only control for tail removal and for deleting a ledger file.

### WR-04: Adapter identity and kind rest on a self-declared `adapter_sha256`
**Reason:** Not in the requested set.

### WR-10: GUI compile-time workspace root; spoke claim skipped for cards with no spokes
**Reason:** Not in the requested set. WR-07 means a card claiming no spokes now reads `unknown` on the scorecard, but `workspace_root_dir()` in `mens_run_reports.rs` and the `draft_run` empty-claim path are unchanged.

### IN-01 to IN-04
**Reason:** Info items, not in scope. IN-01 (UI "not trained" fallback, fixture ladder, swallowed eval-gate error), IN-02 (brittle real-ledger assertions; the tests touched here still assert the real seeded ledgers, as directed), IN-03 (schema weaker than rules, partly improved by the WR-06 patterns), IN-04 (duplicated truncation counters in the two plugins) remain open.

---

_Fixed: 2026-12-11_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
