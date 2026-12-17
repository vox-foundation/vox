---
phase: 662-honest-relative-gate-v99-harness-re-gate
fixed_at: 2026-12-11T00:00:00Z
review_path: .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-REVIEW.md
iteration: 1
findings_in_scope: 15
fixed: 11
skipped: 4
status: partial
---

# Phase 662: Code Review Fix Report

**Fixed at:** 2026-12-11
**Source review:** `662-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 15 (CR-01..03, WR-01..12). INFO items were not in scope.
- Fixed: 11 (CR-01, CR-02, CR-03, WR-05..WR-12), plus the verification gap (frozen_baselines count).
- Skipped: 4 (WR-01..WR-04). These are pre-registered policy and statistics choices and were deliberately left unchanged. They are open decisions for the user, listed below.

**Where verification ran:** the isolated worktree `vox-wt-v117` (branch `feat/v117-harness-gates`), against the tracked frozen baselines and receipts, not the main checkout. v99 source runs were read from the main checkout's `mens/runs` (read only) for the re-gate batch. The numbers are reproducible from this worktree's tracked files.

## Verdict impact

No verdict changed. 0.8B, 2B, 4B and 9B still read PASS and 27B still reads FAIL (batch exit codes 0,0,0,0,1, regenerated twice). What changed is the label: every PASS now carries "training leakage not verified" in the receipt (`leakage_verified: false`), the PASS reason, `gate-status` and the postmortem, because the v99 training file named in each `training_manifest.json` (`target/dogfood_v99/harness_train_v2/train.jsonl`) does not exist anywhere on this machine. Generic training data does exist in the main checkout's `mens/data`, but it is not the file those adapters were trained on, so a real leakage scan was not possible and no data was copied. This needs the user's call: either regenerate that file from the v99 recipe and re-gate, or accept the unverified label.

Behaviour changes to know about:
- A 27B-style run with a retired root receipt and a non-passing spoke verdict is no longer served, auto-selected or listed as serveable (WR-06). Before, the retired receipt alone waived the failure.
- The gate workspace root is now derived from the current directory or the crate's build location, never from the run dir (CR-02). Serving from a directory outside the workspace reads "Gate: unknown".
- Receipts written before this fix read `needs_re_gate` (they lack `inputs.relative_gate_version`). The five tracked receipts were regenerated.

## Fixed Issues

### CR-01: `stale_aggregate` false reason when `combined_of` is empty
**Files modified:** `crates/vox-eval/src/relative_gate.rs`, `crates/vox-eval/src/relative_gate_tests.rs`
**Commit:** 1540225d2
**Applied fix:** `stale_aggregate` returns `None` when the policy has no `combined_of`. Test `a_rust_shaped_run_with_enough_power_passes_without_a_stale_aggregate_reason` was red first (INCONCLUSIVE with a bogus stale reason), green after. vox-eval: 272 passed.

### CR-02: workspace root trusted the run dir
**Files modified:** `crates/vox-populi/src/mens/gate_flag.rs`, `gate_flag_tests.rs`, `crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs`, `crates/vox-orchestrator/src/catalog.rs`, `crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs`
**Commit:** d2720419b
**Applied fix:** `workspace_root_for(run_dir)` removed; `workspace_root()` takes the Cargo workspace around the cwd, else the one this crate was built in, filtered by `mens/config/domain-profiles.yaml`. Two tests: the root is never a run dir, and a run dir planting its own doctored policy, baselines and passing receipt reads "passed" only against itself, not against the real root. Proof is that planted-tree contrast, not a literal revert.

### CR-03: vacuous leakage recorded as passed
**Files modified:** `crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs`, `check_relative.rs`, `check_relative_tests.rs`, `gate_status.rs`, five `gate_receipt.harness.json`, `batch.v1.json`, `docs/src/architecture/mens-v99-harness-regate-findings-2026.md`
**Commit:** be39c21b0
**Applied fix:** a leakage row with 0 training files scanned is `not verified` (non-blocking, not passed); the receipt gets `leakage_verified`, the PASS reason says "training leakage not verified", and `gate-status` appends it to the verdict. Mutation proof: with `true || training_targets > 0` the test failed, restored, marker count 0. Verdicts unchanged.

### WR-05: verdict algorithm not in the staleness binding
**Files modified:** `crates/vox-eval/src/relative_gate.rs`, `crates/vox-populi/src/mens/frozen_baselines.rs`, `gate_policy_tests.rs`, five receipts, `batch.v1.json`
**Commit:** aaabdb235
**Applied fix:** `RELATIVE_GATE_VERSION = "relative_v2.1"` is bound into receipt `inputs` via `bound_inputs`; another version or none reads `needs_re_gate`. Bound in inputs, not the policy hash, so the pre-registered policy pins do not move. Test red first.

### WR-06: retired-policy downgrade ignored the spoke verdict
**Files modified:** `crates/vox-populi/src/mens/gate_flag.rs`, `gate_flag_tests.rs`, `crates/vox-orchestrator/src/catalog.rs`, `catalog_gate_tests.rs`, `crates/vox-gui/src/commands/mens_serve.rs`, `crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs`
**Commit:** eb42475c4
**Applied fix:** `root_failure_waived` (retired receipt AND the run's gate reads passed) at all four sites (serve precondition, GUI auto-select, catalog receipt status, catalog ServeablePassed). `ServeablePassed` now also needs a run that claims gated spokes to read passed. Status: fixed, requires human verification (logic change). `vox-gui` and `vox-ml-cli --features gpu` compile (`cargo check`); the GUI filter and serve precondition have no direct test of their own, the shared predicate and catalog paths do.

### WR-07: publish fallback to the root ladder on `not_run`
**Files modified:** `crates/vox-populi/src/mens/hub_sync.rs`
**Commit:** 87592765e
**Applied fix:** fallback removed. Test `a_spoke_with_no_receipt_does_not_borrow_the_root_ladder_receipt` was red first (returned Passed). Two existing tests were adjusted: the NOTICE.md test stages with `force_ungated` (it tests NOTICE, not the gate) and the spoke-bundle test's card now carries `adapter_sha256`. Note: hub_sync tests need `--features mens,mens-hf-hub`; they were not compiled in my earlier `mens`-only runs and were run in full afterwards (198 passed).

### WR-08: `ladder_bound_inputs` swallowed errors
**Files modified:** `crates/vox-populi/src/mens/gate_policy.rs`, `gate_policy_tests.rs`, `hub_sync.rs`
**Commit:** 6c578b0c4
**Applied fix:** returns `Result`; new `ladder_gate_state` maps an error to `needs_re_gate` (receipt present) or `not_run`; used by `spoke_gate_rows` and the Hub publish check. Test red first. Not changed: the root-receipt writer in `run_gate.rs` still drops `inputs.suites` on a bound-input error (`.ok()`); this is fail-closed because the reader recomputes the binding and reads the missing key as a difference.

### WR-09: adapter binding optional
**Files modified:** `crates/vox-populi/src/mens/gate_policy.rs`, `gate_policy_tests.rs`, `crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs`, `check_relative_tests.rs`
**Commit:** aab4a9d8a
**Applied fix:** the writer refuses a relative gate when the card has no `adapter_sha256`; the reader reads a relative receipt with no card hash as `needs_re_gate`. Two tests, red first.

### WR-10: GateBadge missing `gate_flag` key
**Files modified:** `crates/vox-gui/ui/src/components/surfaces/Models/GateBadge.tsx`, `GateBadge.test.tsx`, `crates/vox-gui/ui/e2e/mens-gate-badge.spec.ts`
**Commit:** 7f9e7daef
**Applied fix:** a loaded report without the key renders "Gate: unknown". vitest Models: 49 passed (GateBadge 14); Playwright mens-gate-badge: 7/7.

### WR-11: absolute paths in gate reasons and receipts
**Files modified:** `crates/vox-populi/src/mens/gate_policy.rs`, `gate_flag.rs`, `gate_policy_tests.rs`, `crates/vox-ml-cli/src/commands/mens/eval_gate/relative_support.rs`, `check_relative_tests.rs`
**Commit:** 20b92c7b1
**Applied fix:** `redact_paths` on bound-input errors, file-name-only for an unreadable card, and `rel_to` reduces an absolute path outside the root to its file name. Two tests, red first.

### WR-12: batch script
**Files modified:** `scripts/mens/regate-v99-harness.vox`, five receipts, `batch.v1.json`
**Commit:** 3e53d998f
**Applied fix:** the retired source receipt is no longer staged; a verdict outside pass/fail/inconclusive fails the batch (exit 3); literal replace instead of sed; home-path guard covers Unix, `/home` and drive-letter forms. Verified by `vox check` and a full re-run (exit codes 0,0,0,0,1). No mutation proof for the script itself.

### Verification gap: frozen_baselines file count
**Files modified:** `crates/vox-populi/src/mens/frozen_baselines.rs`
**Commit:** c9bada2a4
**Applied fix:** expected tracked-file count 85 to 90 and the comment (5 x 8 frozen + 5 x 10 regate, including `gate_receipt.harness.json`).

### Planning bookkeeping
**Commit:** ff507c4f3. GATE-03 and GATE-04 marked complete via `gsd-tools requirements mark-complete`. `roadmap update-plan-progress` reported no change needed, so Phase 662 was marked complete in `ROADMAP.md` by hand (checkbox and progress row).

## Skipped Issues (open decisions, not changed on purpose)

### WR-01: NI guard path is dead for the shipped harness policy
**File:** `mens/config/eval-gates-harness.v2.yaml` (`guards.min_n: 100`), `relative_gate.rs:355`
**Reason:** policy choice. `guards.min_n=100` never runs on side suites of size 72/36/24/24/24/20. Decision needed: lower `min_n` (re-registering the policy) or accept that the guard is advisory.

### WR-02: unrecorded adapter scorer is noted, not refused
**File:** `relative_gate.rs:203-224, 392-403`, `relative_support.rs:43-53, 70`
**Reason:** policy choice. `harness_combined` has no checkpoint; refusing would turn current PASS verdicts INCONCLUSIVE. Decision needed.

### WR-03: "items changed since frozen" binds current file state
**File:** `check_relative.rs:150-160`
**Reason:** statistics/binding design choice (binding what the adapter was scored on needs a scored-item hash in the adapter reports).

### WR-04: policy-after-result rule not enforced against the results
**File:** `policy_lint.rs:99-122`, `eval-gates-harness.v2.yaml`, `regate-v99-harness.vox`
**Reason:** the v99 verdicts are post hoc by construction, `lint_receipt` compares only against the receipt's own timestamp, and the batch script hard-codes expected exit codes. Decision needed on how to treat post-hoc verdicts.

## Test evidence (local, targeted)

- `cargo nextest run -p vox-eval`: 272 passed.
- `cargo nextest run -p vox-populi --features mens,mens-hf-hub -E 'test(gate_) | test(frozen_baselines) | test(hub_sync) | test(hub_card) | test(gate_flag)'`: 198 passed.
- `cargo nextest run -p vox-ml-cli -E 'test(check_relative) | test(v99_regate) | test(gate_status) | test(policy_lint) | test(eval_gate)'`: 133 passed.
- `cargo nextest run -p vox-orchestrator -E 'test(catalog) | test(mens_spoke_routing)'`: 58 passed; 1 failed and 1 timed out, both network tests unrelated to this work (`catalog::tests::test_huggingface_catalog_known_models_modern`, same failure as before; `catalog_classifier::...classify_models_tags_uptime_and_long_context`). A `test(gate)` run also matches the network test `hub::tests::hf_token_propagates_to_hugging_face_hub_token` (substring "propagates"), which times out.
- Frontend: vitest Models 49 passed; Playwright `mens-gate-badge` 7 passed.
- `cargo check -p vox-gui` and `cargo check -p vox-ml-cli --features gpu`: clean for the touched code.
- No `<macos-home>/` strings were added to tracked files; no `mens/data/*` was committed.

---

_Fixed: 2026-12-11_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
