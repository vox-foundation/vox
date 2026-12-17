---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
reviewed: 2026-12-11T00:00:00Z
depth: standard
files_reviewed: 31
files_reviewed_list:
  - crates/vox-populi/src/mens/attempt_ledger.rs
  - crates/vox-populi/src/mens/attempt_rules.rs
  - crates/vox-populi/src/mens/attempt_run.rs
  - crates/vox-populi/src/mens/attempt_preflight.rs
  - crates/vox-populi/src/mens/cell_scorecard.rs
  - crates/vox-populi/src/mens/attempt_ledger_tests.rs
  - crates/vox-populi/src/mens/attempt_rules_tests.rs
  - crates/vox-populi/src/mens/cell_scorecard_tests.rs
  - crates/vox-populi/src/mens/frozen_baselines.rs
  - crates/vox-populi/src/mens/gate_flag.rs
  - crates/vox-ml-cli/src/commands/mens/attempt.rs
  - crates/vox-gui/src/commands/mens_cell_scorecard.rs
  - crates/vox-gui/src/commands/mens_run_reports.rs
  - crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx
  - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/encoding.rs
  - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/finalize.rs
  - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/mod.rs
  - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs
  - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/finalize.rs
  - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/mod.rs
  - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs
  - scripts/mens/seed-attempt-ledger.vox
  - contracts/mens/attempt-ledger.v1.schema.json
  - contracts/mens/training-preflight.schema.json
  - contracts/mens/attempt-ledger/harness/0.8B.v1.json
  - contracts/mens/attempt-ledger/harness/2B.v1.json
  - contracts/mens/attempt-ledger/harness/4B.v1.json
  - contracts/mens/attempt-ledger/harness/9B.v1.json
  - contracts/mens/attempt-ledger/harness/27B.v1.json
  - crates/vox-orchestrator/src/catalog.rs
findings:
  critical: 2
  warning: 10
  info: 4
  total: 16
status: issues_found
---

# Phase 663: Code Review Report

**Reviewed:** 2026-12-11
**Depth:** standard (cross-file trace of ledger -> rules -> run facts -> scorecard -> UI)
**Files Reviewed:** 31
**Status:** issues_found

## Summary

The core design is sound: the kind is derived from run files, there is no `--kind` flag, the
ledger path is an allow-list over real profile and baseline names, receipts are canonicalised
and stored relative, and the scorecard recomputes its verdict instead of reading the stored one.
I found two defects that defeat stated guarantees:

1. The scorecard shows a green "Gate: pass" for cells whose only entry is `capped`. Three of the
   five seeded harness cells do this today, and a test pins it.
2. A `diagnosis_update` may re-anchor the cause-change rule to any earlier entry, so the
   "next attempt must change a blamed field" rule can be satisfied by repeating the previous
   attempt's configuration.

The rest are weaker controls (no append lock, non-atomic write, deletion and truncation reset
the cap, adapter hash taken from the card, a hash over non-canonical JSON), UI fallbacks that
fabricate a state, and a compile-time workspace root in the GUI.

No `<macos-home>/` or other machine-path strings were found in tracked files of this range (checked
with a repo-wide pattern over every changed non-planning file; the only hits are `https://`,
`vox://`, `xpath:/` and similar). No secrets found.

## Critical Issues

### CR-01: Scorecard shows green "Gate: pass" for capped cells

**File:** `crates/vox-populi/src/mens/cell_scorecard.rs:181-208` (verdict), `crates/vox-populi/src/mens/attempt_rules.rs:169` (`latest_receipt`), `crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx:140,154-156`, `contracts/mens/attempt-ledger/harness/{0.8B,4B,9B}.v1.json`
**Issue:** `verdict_of` takes `latest_receipt` from the newest entry of any kind that carries a
receipt, then reports whatever `gate_flag` says for that receipt's directory. It never looks at
the entry kind, `counted`, `ended` or `exhausted`. The three seeded cells 0.8B, 4B and 9B each
hold one `capped` entry (0 counted, `complete: false`, `clean: false`) with a `pass` receipt.
The scorecard therefore returns `verdict = "passed"` for them, and `CellScorecard.tsx:140`
renders the green `Gate: pass` text. The capped state appears only as a grey sub-line
("latest run: capped (not counted)"), and only when `latest_kind` is the latest non-update entry.
`cell_scorecard_tests.rs:98-103` and `mens_cell_scorecard.rs:49-52` assert `["passed","passed","passed","passed","failed"]`
for harness while asserting that four of those cells are `capped`, so the tests lock the bug
in. The `CellScorecard.test.tsx:95-109` "capped is not a pass" test uses `verdict: 'no_receipt'`,
not `passed`, so it never exercises the real case. The same applies to a cell whose entries are
`incomplete`, and to a cell that is `ended` or `exhausted`: a stale pass receipt stays green.
**Fix:** Decide the verdict from the receipt of the latest entry that is eligible to pass, and
refuse green unless that entry is a complete counted run.
```rust
// cell_scorecard.rs, verdict_of
let latest = cell.entries.iter().rev().find(|e| e.kind != Kind::DiagnosisUpdate);
let green_eligible = latest.is_some_and(|e|
    matches!(e.kind, Kind::Trained | Kind::Regate)
    && e.preflight.as_ref().is_some_and(|p| p.complete));
// ... after gate_flag:
let state = if flag.state == "passed" && !green_eligible { "unverified_run" } else { flag.state.clone() };
```
Add a verdict (for example `passed_uncounted`) rendered amber, extend `VERDICTS` and the UI, and
change the two tests above to expect it for capped cells. Also add a `CellScorecard` test where
`verdict: 'passed'` and `latest_kind: 'capped'`.

### CR-02: A diagnosis_update can re-anchor the cause-change rule to an older entry

**File:** `crates/vox-populi/src/mens/attempt_rules.rs:117-131,279-286,294-303`
**Issue:** `active_diagnosis` anchors an update at `target_seq`, and `check_new_attempt` accepts
any earlier non-update entry as target. `check_trained` then compares the new manifest only with
that anchor's manifest. Sequence: attempt 1 (lr=A, fail, blames `lr`), attempt 2 (lr=B, fail,
blames `lr`). Append `diagnosis_update` target_seq=1 blaming `lr`. Attempt 3 with lr=B now passes
because B differs from the anchor (attempt 1), although it is identical to attempt 2, the run
that just failed. `seed` is not comparable, so only a new seed is needed to burn the third
counted attempt on a repeat. Amends are unlimited and unlogged against any rule. No test covers
a target other than the latest attempt (`attempt_rules_tests.rs:133,247` both use `target_seq = Some(1)` on a one-entry cell).
**Fix:** Compare against the most recent counted (or most recent non-update) entry's manifest,
not the update's target, and keep the target only for evidence.
```rust
let anchor = cell.entries.iter().rev()
    .find(|e| e.kind == Kind::Trained)      // last counted attempt
    .or_else(|| cell.entries.iter().find(|e| e.seq == active.anchor_seq));
```
Add a rules test: two trained attempts with different blamed values, update targeting seq 1,
third attempt equal to seq 2 must be `CauseUnchanged`.

## Warnings

### WR-01: `append` has no lock and a non-atomic write, so concurrent records lose entries

**File:** `crates/vox-populi/src/mens/attempt_ledger.rs:272-298`
**Issue:** `append` does load, check, `std::fs::write` with no file lock and no temp-file rename.
Two concurrent `vox mens attempt record` runs (two shells, or CLI plus a script) both read N
entries, both pass the cap check, and the later write overwrites the earlier: a recorded
attempt disappears and the chain is still valid. A crash or full disk mid-write truncates the
file, which then fails to parse and blocks the cell until restored from git. The sibling
`merge_post_run` (`attempt_preflight.rs:250-252`) already does temp plus rename, so the pattern
is inconsistent. No test exercises concurrency.
**Fix:** Take an exclusive advisory lock on `<cell>.v1.json.lock` around load+write, write to
`<path>.tmp`, `sync_all`, then `rename`.

### WR-02: Deleting or truncating a ledger resets the cap with no trace

**File:** `crates/vox-populi/src/mens/attempt_ledger.rs:245-268,223-243`
**Issue:** A missing file is an empty ledger, and `append` then writes a new genesis chain. So
`rm contracts/mens/attempt-ledger/harness/2B.v1.json` (or `git checkout` of an older version)
returns the cell to 0/3, and `status` shows "no ledger". Dropping trailing entries also verifies
cleanly (the doc comment concedes only that the newest entry is unprotected; it does not say a
tail of any length, or the whole file, can be removed). Only PR review stops it. Because the
cap and capacity-limit rules are the point of the phase, a cheap machine check is warranted.
**Fix:** Add a tracked head registry (for example `contracts/mens/attempt-ledger/heads.v1.json`
with per-cell `seq` and last-entry hash) checked by `vox ci`, or a CI test that fails when a
tracked ledger's entry count decreases against the base branch.

### WR-03: Entry hash is over non-canonical `serde_json::to_vec`, with `preserve_order` toggled by feature unification

**File:** `crates/vox-populi/src/mens/attempt_ledger.rs:218-221`, `crates/workspace-hack/Cargo.toml:151,343`, `crates/vox-kb-facets/Cargo.toml:14`
**Issue:** `PreflightSnapshot.details` and `Diagnosis`/`Evidence` text pass through
`serde_json::Value`. With `preserve_order` off the map is sorted, with it on it keeps insertion
order. The workspace enables `preserve_order` for any build that unifies workspace-hack or
`vox-kb-facets`. The tracked 27B ledger has `details` keys in sorted order
(`progress, scale, skips, truncation`), although `post_run_preflight` builds them as
`truncation, skips, progress, scale`, so it was written by a build without the feature. An entry
appended by a build with the feature stores insertion order; a later build without it sorts on
load, re-serialises differently, and `verify_chain` reports "an earlier entry was edited"
for an untouched file. Which binary wrote the entry decides whether the chain verifies.
**Fix:** Hash a canonical form: recursively sort object keys before `to_vec`, or store the
canonical bytes (RFC 8785) and hash those. Add a test that hashes the same entry under both
orders.

### WR-04: Adapter identity and kind rest on a self-declared `adapter_sha256`

**File:** `crates/vox-populi/src/mens/attempt_run.rs:402,433-446`
**Issue:** `derive_kind` makes a run a `regate` (never counted) when its card's `adapter_sha256`
already appears in the ledger. The value is read from `adapter_card.json`, not recomputed from
the adapter weights. Editing the card of a new run to carry an earlier hash logs it as a
`regate`; the attempt is not counted. Receipts bind to the same unverified string, so a
receipt for the old adapter satisfies `read_receipt_ref`.
**Fix:** Recompute the digest from the adapter file named by the card and add it to
`inconsistencies` when it differs; derive `Regate` only on a verified match.

### WR-05: Counting evidence is fail-open when sibling run files are absent

**File:** `crates/vox-populi/src/mens/attempt_run.rs:226-237,297-328,399`
**Issue:** `capped` is true only if some source says so. A run with `train-record.json`
`status: "trained"` and no `run_summary.json` and no `telemetry.jsonl` is `Trained`, `consistent`
and `complete` with nothing corroborating it. Conversely an unparsable optional file turns the
run `Incomplete` (never counted), so an operator who wants a fourth attempt only has to damage
one file; `incomplete` entries have no cap. `read_stats` accepts operator-edited
`training_skip_stats.json`, and `clean` (the evidence `capacity_limit` demands,
`attempt_rules.rs:247`) is computed from it (`attempt_preflight.rs:87-97,182`).
**Fix:** Require `run_summary.json` and a matching `train_complete` for `Trained`; bound the
number of consecutive `incomplete` entries per cell, or count an `incomplete` whose adapter
differs from earlier ones; bind `clean` to a hash of the stats file stored in the entry.

### WR-06: Run-derived strings persisted to tracked JSON without validation

**File:** `crates/vox-populi/src/mens/attempt_run.rs:60-66,269-272,365-367`, `crates/vox-populi/src/mens/attempt_preflight.rs:100-106`, `crates/vox-ml-cli/src/commands/mens/attempt.rs:121-144`
**Issue:** `run_id`, `adapter_sha256`, `corpus_hash`, `train_data_sha256`, `base_revision` and the
stats `schema` string come from untrusted run files and are stored verbatim (the schema string
goes into `details.truncation.reason`). The ledger schema accepts any string. `has_machine_path`
guards only `--evidence` and `--observe`, and only for `<macos-home>/`, `/home/` and drive letters
(not `/private/`, `/var/folders/`, `/Volumes/`, `/root/`, `~`). A run file containing a home
path ends up in a tracked contract file.
**Fix:** Validate hash fields as `^[0-9a-f]{16,64}$` and `run_id` as `[A-Za-z0-9_.-]{1,64}` in
`attempt_rules::check_shape`; run the path check over every string leaf of the entry before
write; tighten the JSON schema with the same patterns.

### WR-07: Scorecard does not tie the receipt to the cell or the entry

**File:** `crates/vox-populi/src/mens/cell_scorecard.rs:189-208`, `crates/vox-populi/src/mens/gate_flag.rs:80-111`
**Issue:** The verdict is `gate_flag(receipt_dir)`, which judges the spokes claimed by the card in
that directory (worst wins) or, with none claimed, the root ladder row. It is never checked that
`flag.spoke` equals the row's spoke, nor that the directory's `adapter_card.json` hash equals the
entry's `adapter_sha256`. The receipt blake3 check does not help for the newest entry, which the
chain does not protect (it is recomputed against whatever the entry says). A path pointing to
another cell's receipt directory shows that cell's verdict.
**Fix:** After `gate_flag`, require `flag.spoke.as_deref() == Some(spoke)` and that the directory
card's `adapter_sha256` equals the latest eligible entry's; otherwise `unknown` with the reason.

### WR-08: Scorecard and CLI do not replay the rules on load

**File:** `crates/vox-populi/src/mens/attempt_ledger.rs:227-268`, `crates/vox-populi/src/mens/cell_scorecard.rs:138-151`
**Issue:** `load_cell` verifies only seq and chain. A ledger edited by hand and re-chained (the
hash is unkeyed) with four `trained` entries, or a `trained` entry with no receipt, loads and
reports `counted = 4`, `exhausted`, and a green verdict. There is no pass that re-runs
`check_new_attempt` over the prefix.
**Fix:** In `load_cell` (or a separate `verify_cell`), replay `check_new_attempt` for each entry
against its prefix and return an error naming the first violating `seq`; the scorecard then
shows `unknown`.

### WR-09: `check_trained` treats a missing preflight as complete

**File:** `crates/vox-populi/src/mens/attempt_rules.rs:264-266`
**Issue:** `entry.preflight.as_ref().is_some_and(|p| !p.complete)` lets a `Trained` entry with
`preflight: None` through. The CLI always supplies a snapshot, but `append` is public API and
the rule is the documented guard ("an incomplete run cannot count"). `capacity_limit` correctly
requires a clean preflight; this check is inconsistent with it.
**Fix:** `if !entry.preflight.as_ref().is_some_and(|p| p.complete) { return Err(IncompleteRunCannotCount) }` and update `attempt_ledger_tests.rs::trained_pass`.

### WR-10: GUI resolves the workspace from a compile-time path; spoke claim check is skipped for cards with no spokes

**File:** `crates/vox-gui/src/commands/mens_run_reports.rs:595-600`, `crates/vox-ml-cli/src/commands/mens/attempt.rs:268-274`
**Issue:** `workspace_root_dir()` (now `pub(super)` and used by the scorecard command) is
`CARGO_MANIFEST_DIR/../..`, a build-machine absolute path baked into the binary. An installed app
reads the builder's checkout or fails with "workspace root not found". `gate_flag::workspace_root`
exists for exactly this and documents why a run dir must not pick the policy root. Separately,
`draft_run` rejects `--spoke` only when the card claims spokes and omits it; a card with no
`spokes` accepts any spoke, so the spoke is whatever the operator typed (the receipt check then
depends on a hand-made receipt, WR-04/07).
**Fix:** Call `vox_populi::mens::gate_flag::workspace_root()` in `mens_cell_scorecard`; refuse to
record when `spokes_claimed` is empty.

## Info

### IN-01: UI invents "not trained" for a missing row and keeps fixture rung data

**File:** `crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx:249`, `crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx:326-385,1210-1215`
**Issue:** A spoke x size pair with no row renders `not trained`, a claim the backend never made;
it should read `unknown`. `INITIAL_RUNGS` still ships fixture Qwen3 sizes (0.6B to 32B) with
hard-coded SHA pins, "LOCAL == MASTER v2.4" badges and floors that do not match the frozen
sizes in the scorecard (0.8B, 2B, 4B, 9B, 27B); real values overwrite them only when the backend
answers. In `handleEvalSelectedCellGate` the inner `mens eval-gate` is fired with
`.catch(() => {})`, the scorecard reload runs before it finishes, and the success toast is
`backend-ok` even when it failed.
**Fix:** Render `unknown` ("no row from the backend") for a missing row; start the rung list empty
until loaded; await the eval-gate call and report its error.

### IN-02: Real-ledger assertions in unit tests are brittle

**File:** `crates/vox-gui/src/commands/mens_cell_scorecard.rs:35-56`, `crates/vox-populi/src/mens/cell_scorecard_tests.rs:85-106`
**Issue:** The tests assert exact verdicts of the tracked ledgers, so appending any real entry
breaks them, and (CR-01) they encode the capped-is-green behaviour.
**Fix:** Test with a temp workspace and keep one small "seed still loads and verifies" test.

### IN-03: Schema is weaker than the Rust rules

**File:** `contracts/mens/attempt-ledger.v1.schema.json:77` (receipt `file`), `:99-110`
**Issue:** The receipt `file` pattern `^[^/\s]\S*$` allows `..`, `\`, drive letters and `~`;
hashes and `prev_blake3` have no pattern; `seq` has no uniqueness. CLI, library and schema
disagree on what is a valid entry. `status_output` also accepts an empty `eval_gate`
(`attempt.rs:458`, `attempt_ledger.rs:202`) while the scorecard drops those spokes
(`cell_scorecard.rs:74`), and the size sort is implemented twice (`attempt.rs:471`,
`cell_scorecard.rs:104`).
**Fix:** Reuse one predicate for "gated spoke" and one size sort; add patterns to the schema.

### IN-04: Truncation counters duplicated across the two plugins

**File:** `crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/finalize.rs:142-191`, `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/finalize.rs:122-171`
**Issue:** Identical helper code and tests in both plugins (and `skip_stats` schema bumped to
`_v2`). Counting itself is correct (`rows_encoded` after the skip branches, `raw_token_len > seq_len`,
exact-length not truncated), and a resumed run under-counts, which the preflight note states;
`clean` still treats such a run as within limits.
**Fix:** Move `truncation_counts_json`/`skip_stats_json` into candle-core; record `resumed: true`
in the stats file and force `truncation_unknown` when set.

---

_Reviewed: 2026-12-11_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
