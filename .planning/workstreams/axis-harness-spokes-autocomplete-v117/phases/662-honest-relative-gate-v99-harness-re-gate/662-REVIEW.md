---
phase: 662-honest-relative-gate-v99-harness-re-gate
reviewed: 2026-12-11T00:00:00Z
depth: deep
files_reviewed: 24
files_reviewed_list:
  - crates/vox-eval/src/relative_gate.rs
  - crates/vox-eval/src/gate_state.rs
  - crates/vox-eval/src/corpus_stats.rs
  - crates/vox-eval/src/paired_ni.rs
  - crates/vox-eval/src/reasoning_slice.rs
  - crates/vox-populi/src/mens/gate_policy.rs
  - crates/vox-populi/src/mens/gate_flag.rs
  - crates/vox-populi/src/mens/frozen_baselines.rs
  - crates/vox-populi/src/mens/hub_sync.rs
  - crates/vox-populi/src/mens/hub_card/facts.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/relative_support.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/gate_status.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/policy_lint.rs
  - crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs
  - crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs
  - crates/vox-orchestrator/src/catalog.rs
  - crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs
  - crates/vox-gui/src/commands/mens_run_reports.rs
  - crates/vox-gui/src/commands/mens_serve.rs
  - crates/vox-gui/ui/src/components/surfaces/Models/GateBadge.tsx
  - scripts/mens/regate-v99-harness.vox
  - mens/config/eval-gates-harness.v2.yaml
  - mens/config/eval-gates-rust.v2.yaml
findings:
  critical: 3
  warning: 12
  info: 4
  total: 19
status: issues_found
---

# Phase 662: Code Review Report

**Reviewed:** 2026-12-11
**Depth:** deep (cross-file: gate resolver -> receipt -> reader -> serve/catalog/GUI/publish)
**Files Reviewed:** 24 (plus tracked v99 receipts and the frozen-baseline index as data)
**Status:** issues_found

## Summary

The statistics core is sound. I checked these by hand against the code:

- Exact two-sided McNemar: `mcnemar_exact_p(3, 21)` gives 2.77e-4, matching the receipt's 0.0003.
- `design_power` is the same exact enumeration as the existing `mcnemar_power`, with the level halved to match the "2 x one-sided tail" p-value. The test oracle vectors agree.
- The Newcombe/MOVER paired interval is wired with the right orientation (`a = both`, `b = gains`, `c = losses`, delta = adapter minus base).
- Holm is a correct step-down.
- The verdict precedence (FAIL over INCONCLUSIVE over PASS) is implemented as documented.
- The tri-state staleness check runs before the verdict, and an unknown verdict string maps to `needs_re_gate`, not pass.

The defects are at the seams.

- **The aggregate check is wrong when `combined_of` is empty**, which is exactly the rust policy.
- **The workspace trust anchor is derived from the untrusted run directory.**
- **A contamination check that scanned zero files is recorded as a pass** inside every tracked PASS receipt.
- **Several "fail-closed" claims leak** through optional bindings, a pre-existing publish fallback, and warn-only serve/catalog paths that ignore the new verdict.

Nothing here was fixed. This is a read-only review.

## Critical Issues

### CR-01: `stale_aggregate` fires for every policy with an empty `combined_of`, so the rust gate can never PASS

**File:** `crates/vox-eval/src/relative_gate.rs:266-291` (called unconditionally at `:388`)
**Issue:** With `combined_of: []` (the shipped `eval-gates-rust.v2.yaml`), the `for name in &policy.combined_of` loop builds nothing, so `adapter` and `base` are `[]`. `differs(primary.adapter.clone(), adapter)` compares the real 80-item primary against `[]` and is always true. `judge` then sets `unproven = true` and pushes `rust_bench: stale aggregate, its adapter items are not the union of the side suites`.

Consequences:
1. Every rust receipt carries a false "stale aggregate" reason today. The tests pass only because they assert Inconclusive and `contains("design power")`, never the absence of the bogus reason.
2. The rust policy note promises the gate can PASS "until the suite is enlarged". After enlargement it still cannot, because this guard keeps `unproven` set. The pre-registered rule is not what the code implements.
3. No test covers a PASS with `combined_of = []` at high n.

**Fix:**
```rust
fn stale_aggregate(policy: &RelativePolicy, observations: &[SuiteObservation]) -> Option<String> {
    if policy.combined_of.is_empty() {
        return None; // no aggregate to verify
    }
    // ...unchanged
}
```
Add a test: `combined_of = []`, n = 200, 60 gains / 10 losses, expect `Pass` and no "stale aggregate" in the reasons.

### CR-02: The workspace trust anchor is searched upward from the untrusted run dir, including the run dir itself

**File:** `crates/vox-populi/src/mens/gate_flag.rs:156-161` (consumers: `dispatch.rs:386-392`, `catalog.rs` `workspace_root_for(&path)`, `mens_spoke_routing.rs:332-341`)
**Issue:** `workspace_root_for` returns the first ancestor of `run_dir` that contains `mens/config/domain-profiles.yaml`. `Path::ancestors()` starts at `run_dir` itself. A run directory (for example a pulled adapter bundle) that ships its own `mens/config/domain-profiles.yaml`, policy YAML, `contracts/mens/frozen-baselines.v1.json`, reports and a receipt self-consistently produces `gate_flag.state == "passed"`.

Every hash the resolver "binds" is then computed over attacker-supplied files. `register_harness_condense_candidate` was rewritten so the gate is "read from `run_dir` here, never taken from the caller". It is therefore defeated by anything that can place a directory. The serve warning and the catalog `gate_warning` also read PASS.

**Fix:** Anchor to the real workspace, the way `vox_corpus::training::contract::find_workspace_root()` or the binary/cwd does, and never derive policy or baseline locations from the run dir. If run-dir-relative lookup must stay, require the discovered root to equal the canonical workspace root, or stop the ancestor walk before the run dir's own contents.

### CR-03: A PASS verdict ships with a vacuous leakage check recorded as passed (0 training files scanned)

**File:** `crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs:93-117, 213-215, 235`
**Evidence:** In all four tracked PASS receipts under `contracts/reports/mens/v99-regate/*/gate_receipt.harness.json`:
- `training_data_scanned` is `0`.
- The `leakage` gate row reads `passed: true, block: true, "no bench-answer / corpus-completion n-gram overlap detected (8 suite(s), 0 file(s))"`.

**Issue:** `apply_findings` only reacts to `!r.passed && r.block`. A leakage scan that resolved zero corpus files, because the staged run's `training_manifest.json` points at data that is absent here, is reported as "no overlap detected" and leaves the PASS intact. The receipt asserts a contamination check that did not happen. `training_data_scanned` is recorded but never consulted. The leakage result is also not tied to the verdict through the bound inputs.

**Fix:** After the scan, treat `training_data_scanned == 0` as an unverified precondition that caps a PASS at INCONCLUSIVE (or as an explicit blocking row). Reword the row to "0 files scanned; leakage not established". Re-gate the four PASS receipts once the training corpora are resolvable, or downgrade them.

## Warnings

### WR-01: The non-inferiority guard path is dead for the shipped harness policy

**File:** `mens/config/eval-gates-harness.v2.yaml` (`guards.min_n: 100`), `relative_gate.rs:355`
**Issue:** The side suites hold 72, 36, 24, 24, 24 and 20 items (sum 200). No suite reaches `min_n = 100`, so `side.role = Guard`, the NI interval and the "inferior beyond margin" FAIL never execute. The only protection against a side-suite regression is the Holm test over six suites at n <= 72, which has very low power.

Example: `agent_episodes` at 2 gains / 12 losses (about -14 points over 72 items) has p = 0.0129. That is above the Holm threshold alpha/6 = 0.0083, so it is not rejected. The adapter can PASS on a significant aggregate gain while one capability regresses by double digits. `lint_relative` does not warn that no suite can ever be a guard.

**Fix:** Lower `min_n` to a size the suites can meet, or add a lint that fails a policy where no `combined_of` suite can reach `min_n`. Add a test with a real side-suite regression that Holm misses and that NI would catch.

### WR-02: An unrecorded adapter scorer is "noted, not refused", and it hits the deciding primary suite

**File:** `relative_gate.rs:203-224, 392-403`, `relative_support.rs:43-53, 70`
**Evidence:** Every tracked PASS verdict reason ends with `adapter scorer unrecorded, not compared: harness_combined`.
**Issue:** `tag_mismatch` skips the scorer comparison when either side is `unrecorded`, and `judge` only appends a note without setting `unproven`. The adapter scorer comes from an unbound sidecar (`suite_report.<s>.ckpt.jsonl`), and `harness_combined` has no checkpoint at all. The PASS therefore rests on an unverified scorer match for the suite that decides. The `union` check only proves item pass-flags equal the side suites'. It does not prove the scorer. A missing base-side scorer is not reported anywhere.

**Fix:** Either compare `scorer_commit` (bound) instead, or set `unproven` when the primary's adapter scorer is `unrecorded`. Report the base-side case symmetrically.

### WR-03: "items changed since frozen" binds current file state, not what the adapter was scored on

**File:** `check_relative.rs:150-160`
**Issue:** `items_blake3(root, frozen.items)` is compared to the frozen digest at gate time. The adapter report's own `inputs.items` is never hashed or compared, and the recorded `report_mtimes_unix` is never checked against item-file history. An adapter scored on an earlier or later variant of an item file, with the file restored by gate time, is judged as if comparable. Same ids with different contents pair cleanly.

**Fix:** Have the scorer record `items_blake3` in the adapter report and require equality with the frozen digest in `observe`.

### WR-04: "A policy written after the result is not a gate" is not enforced against the results, and the v99 verdicts are post hoc

**File:** `policy_lint.rs:99-122` (`lint_receipt`), `eval-gates-harness.v2.yaml` note, `regate-v99-harness.vox` (`sizes` with expected exit codes)
**Issue:**
- `lint_receipt` compares `policy_commit_unix` only to the receipt's own `timestamp_unix`. The receipt always post-dates its policy by construction.
- The adapter report mtimes are recorded in provenance but never compared to the policy commit. The v99 reports (mtimes about 1.7964e9) predate the policy (preregistered 2026-12-11).
- The policy note admits `design_discordance 0.30` was fixed after the results were seen.
- The batch script hard-codes the expected outcome (`0,0,0,0,1`).

These verdicts are disclosed as post hoc, but the machine check gives false assurance.

**Fix:** In `lint_receipt`, require `policy_commit_unix <= min(report_mtimes_unix)` or add an explicit `post_hoc: true` receipt field that the UI and status surfaces show. Drop the hard-coded expectations or label them regression pins.

### WR-05: The verdict algorithm is not part of the staleness binding

**File:** `gate_state.rs:75-85` (`policy_hash_input`), `check_relative.rs:222`
**Issue:** The policy hash folds in `paired_rule`, `grader` and `slice_size`, but not the relative-gate rule or its code version. `source_commit` is recorded as "information only". Fixing `judge` (for example CR-01) leaves every existing PASS receipt reading `passed`, because policy, reports, baselines and items are unchanged.

**Fix:** Add a `RELATIVE_GATE_VERSION` constant to `policy_hash_input.code` (or bind it in `inputs`) so a rule fix invalidates old receipts.

### WR-06: The retired-policy downgrade is self-attested and independent of the new spoke verdict; the 27B FAIL adapter is servable and auto-selectable

**Files:** `gate_flag.rs:129-152`, `dispatch.rs:1080-1086`, `mens_serve.rs` (`root_receipt_blocks`), `catalog.rs:1193-1199, 1300-1304`
**Issue:**
- The predicate trusts the receipt's own `policy` string and gate-row names. Anything that writes a root `gate_receipt.json` with `policy: ...v99-27b.yaml` and `suite.*` failing rows becomes warn-only.
- It never consults the run's relative spoke row. The tracked 27B run has a FAIL spoke verdict (Holm-significant agent_episodes regression, 3 gains / 21 losses). Before this phase its failing root receipt blocked serve. Now `assert_serve_preconditions` returns Ok, `root_receipt_blocks` keeps it in auto-select, and the only signal is a warning or badge.
- The downgrade is applied before the spoke gate is read, so the spoke FAIL never reaches a gate.
- In the catalog, `gate_ok = receipt_passed || (...)` marks a run `ServeablePassed` whenever any root receipt has `overall_passed: true`, even when `gate_flag` says `needs_re_gate`, `failed` or `inconclusive`. This includes v98 receipts from retired policies.

**Fix:** Downgrade a retired failing root receipt only when the run's claimed spoke gate row is `passed`. Otherwise keep blocking. In `mens_run_gate_status`, require the spoke rows (not just a legacy root pass) to be `passed` for `ServeablePassed`.

### WR-07: A pre-existing publish fallback turns the new fail-closed `not_run` into publishable

**File:** `crates/vox-populi/src/mens/hub_sync.rs:349-357` (`verify_non_root_spoke_publish_gates`)
**Issue:** The resolver returns `NotRun` for a missing pin, missing baseline or unreadable policy (`gate_policy.rs:226-233`). For `Some(r)` with `NotRun`, publish falls back to `verify_publish_gates(run_dir, false)` and returns `Passed` if only the root ladder passes. The fallback does not fail when the adapter card does not claim the spoke. A harness bundle with no pin or baseline and a passing ladder is therefore publishable. This is the exact "missing baseline never reads PASS" failure the phase set out to remove.

**Fix:** For spokes whose policy is `relative_v2`, never fall back on `NotRun`.

### WR-08: `ladder_bound_inputs` turns any error into "no binding"

**File:** `gate_policy.rs:187-191` (used at `:256` and `hub_sync.rs:290`), `run_gate.rs:~170` (`.ok()`)
**Issue:** `.ok()?` converts a read or parse failure into `None`, and `gate_state_bound(.., None)` skips the bound-input check, so staleness detection silently turns off. The spoke path handles the same error correctly (`gated_state` -> `needs_re_gate`). The ladder currently has no `suites`, so this is latent today, but any ladder policy that gains suites is exposed. `run_eval_gate` also drops the root receipt's `inputs.suites` binding on error.

**Fix:** Return `Result` and map `Err` to `NeedsReGate` (receipt present) or `NotRun`, as `gated_state` does.

### WR-09: The adapter binding is optional

**File:** `gate_state.rs:152-160`, `relative_support.rs:121-136`
**Issue:** If `adapter_card.json` has no `adapter_sha256`, `current.adapter_sha256` is `None` and the adapter check is skipped. A receipt written with `adapter_sha256: null` is then valid for any adapter whose card also omits the hash. `verify_weights` returns `Ok(false, ...)` when no weights file exists, which is accepted. Report hashes are still bound, but the adapter identity is not.

**Fix:** For relative gating, refuse (or cap at `needs_re_gate`) when the card has no `adapter_sha256`.

### WR-10: The GateBadge treats an absent `gate_flag` as "nothing to show"

**File:** `crates/vox-gui/ui/src/components/surfaces/Models/GateBadge.tsx:23-25, 41-46`
**Issue:** `parseGateFlag(undefined)` returns `null`, so no badge renders. A backend that omits the field renders as passing. This covers an older build, a serialization drop, or a mock. `null` means "workspace mode" only by convention, but `undefined` is conflated with it. The `'malformed'` path is unreachable for a missing key, so the strongest fail-closed branch covers only wrong shapes.

**Fix:** Treat `gate_flag === undefined` as `'malformed'` when a run is selected, or pass an `isWorkspace` prop and render "unknown" otherwise. Add a test for `{}`.

### WR-11: Absolute filesystem paths leak into persisted and published artifacts

**Files:** `gate_policy.rs:84-90` (`card_path.display()`), `frozen_baselines.rs:46-49, 97-101` (`path.display()`), `relative_support.rs:116-118` (`rel_to`), `check_relative.rs:196-207`
**Issue:**
- Gate failure reasons embed absolute paths such as `$HOME>/.../adapter_card.json`. `gated_state` writes them into `SpokeGateRow.reason`, then `spoke_gates.json`, which `stage_publish_bundle_spoke` stages for the Hub as `spokes/<spoke>/spoke_gates.json`. They also reach the GUI tooltip and the CLI.
- `rel_to` returns the path unchanged when it is not under `root`. A run dir or `--runs-dir` argument outside the workspace puts `$HOME` into `run_dir` and `argv` in tracked receipts.
- The batch script's `contains("<macos-home>/")` guard does not cover `/home/...` or Windows layouts.

**Fix:** Emit root-relative or basename-only paths in reasons. Make `rel_to` return the basename (or error) for paths outside the root. Scan for the platform-neutral home prefix, not a literal `<macos-home>/`.

### WR-12: The batch script cannot distinguish "refused" from "failed" and can ship a stale source receipt

**File:** `scripts/mens/regate-v99-harness.vox` (stage: `prov` copies `gate_receipt.harness.json` from the source run; gate step; receipt-copy step)
**Issue:**
- Staging copies the retired source `gate_receipt.harness.json` into the staging dir. If `eval-gate --spoke harness` refuses (exit 1, no receipt written), `is_file(receipt_path)` is still true. For the 27B, expected exit is `1`, so a refusal matches the expectation.
- The script would then copy the old retired-policy receipt into `contracts/reports/mens/v99-regate/...` and record `"verdict": ""` in the batch row without failing.
- `sed "s#<repo_prefix>##g"` treats the prefix as a regex (unescaped `.`) and can mis-normalise.
- Nothing asserts that the receipt's verdict, `timestamp_unix` and `policy_commit` are fresh.

**Fix:** Remove the pre-existing receipt from the staging dir after capturing its commit for provenance, and require `verdict in {pass, fail, inconclusive}` plus `timestamp_unix >= start`. Fail with exit 3 on an empty verdict. Escape the sed prefix, or use a literal string replace.

## Info

### IN-01: Items-changed downgrades FAIL to INCONCLUSIVE

**File:** `check_relative.rs:102-108`
**Issue:** `verdict.verdict = Verdict::Inconclusive` is set unconditionally, so a Holm-significant regression becomes INCONCLUSIVE once an item file changes. That is defensible, but it silently weakens a FAIL.
**Fix:** Keep FAIL, or record the pre-downgrade verdict in the receipt.

### IN-02: Unused imports masked by a blanket `allow(unused_imports)`

**File:** `check_relative.rs:9-28`
**Issue:** `NiVerdict`, `canonical_json`, `PairTags`, `SuiteObservation`, `SuiteResult`, `SuiteRole`, `SuiteReport`, `FrozenBaselineEntry`, `locate_adapter`, `sha256_file_hex`, `items_of`, `tags_of`, `checkpoint_scorer` and `verify_weights` look moved to `relative_support`. `eval_gate/mod.rs` has `#![allow(unused_imports)]`, which hides this. `relative_receipt` is about 135 lines with mixed concerns.
**Fix:** Delete the dead imports and split receipt assembly from judging.

### IN-03: The `--spoke` value is unvalidated and the printed re-gate command is unquoted

**File:** `gate_policy.rs:112` (JSON-pointer interpolation), `check_relative.rs:178` (filename interpolation), `gate_status.rs:119-123`
**Issue:** The spoke name goes into a JSON pointer and a receipt filename without an identifier check. It only reaches a write if a profile of that exact path exists, so risk is low. The printed command interpolates the run dir unquoted, so a path with spaces breaks it.
**Fix:** Validate `^[a-z0-9-]+$`, and quote the printed path.

### IN-04: Inconsistent significance comparators

**File:** `relative_gate.rs:325` vs `corpus_stats.rs` (`holm_reject`, `<=`)
**Issue:** The primary uses `p < alpha` and Holm uses `p <= alpha/(m-rank)`. Both are internally consistent with the power calculation (strict `<`), but the mismatch should be documented.
**Fix:** Comment it, or unify on strict `<`.

---

_Reviewed: 2026-12-11_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: deep_
