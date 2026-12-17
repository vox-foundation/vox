---
phase: 662-honest-relative-gate-v99-harness-re-gate
verified: 2026-12-11T13:40:00Z
status: gaps_found
score: 5/5 roadmap success criteria verified (one stale test assertion left red)
covered_files:
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-01-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-01-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-02-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-02-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-03-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-03-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-04-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-04-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-05-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-05-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-06-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-06-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-07-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-07-SUMMARY.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-08-PLAN.md"
  - ".planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/662-honest-relative-gate-v99-harness-re-gate/662-08-SUMMARY.md"
  - "contracts/reports/mens/v99-regate/batch.v1.json"
  - "crates/vox-eval/src/relative_gate.rs"
  - "crates/vox-ml-cli/src/commands/mens/eval_gate/check_relative.rs"
  - "crates/vox-ml-cli/src/commands/mens/eval_gate/policy_lint.rs"
  - "crates/vox-populi/src/mens/frozen_baselines.rs"
  - "crates/vox-populi/src/mens/gate_flag.rs"
  - "crates/vox-populi/src/mens/gate_policy.rs"
covered_digest: "v3:sha256:e4d7ace772711ee91c93c37e9ecfd46121ce7f874a8e4a0b8590adca5e4951c8"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "Tracked frozen-baseline and v99-regate files are checked by a green guard test (SC4 data hygiene)"
    status: partial
    reason: "vox-populi frozen_baselines::tests::no_tracked_baseline_or_regate_file_holds_a_home_path asserts seen == 85 but the tree has 90 files; plan 662-08 added five gate_receipt.harness.json files (one per size) without updating the count. Fails on all 3 nextest retries."
    artifacts:
      - path: "crates/vox-populi/src/mens/frozen_baselines.rs"
        issue: "line 350-351: comment and assert_eq!(seen, 85) predate the five tracked receipts; correct value is 90 (5 x 8 frozen + 5 x 10 regate files)"
    missing:
      - "Change the expected count to 90 and the comment to '5 x (8 frozen files) + 5 x (7 suite reports + card + root receipt + gate_receipt.harness.json)'. No behavior change."
---

# Phase 662: Honest Relative Gate and v99 Harness Re-Gate Verification Report

**Phase Goal:** Every spoke verdict judges the adapter against its own frozen base on the same items, is bound to the exact inputs that produced it, and reads PASS, FAIL or INCONCLUSIVE. The user gets a receipt-backed answer for each v99 harness size.
**Verified:** 2026-12-11
**Status:** gaps_found (goal achieved; one minor stale test assertion is red)
**Re-verification:** No, initial verification

## Goal Achievement

All five roadmap success criteria hold in the code and data. The single gap is a hard-coded file count in a hygiene test that plan 662-08 invalidated. It does not affect any gate behavior, but the test is red on the phase's final tree, so it is reported as a gap rather than waved through.

### Observable Truths (ROADMAP Success Criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | No base pin fails closed naming the pin; `TRAINED_SPOKE_POLICIES`, the five `eval-gates-harness-v99-*.yaml`, `v98` yaml and the path heuristics are gone; policy resolves from `domain-profiles.yaml` + base pin only; breaking the resolver fails a test | VERIFIED | `rg TRAINED_SPOKE_POLICIES` over the repo (excluding .planning/archive): 0 hits. `mens/config/` has no `eval-gates-harness-v98/v99-*` or `eval-gates-rust-v99-*` file (only `eval-gates-harness.v2.yaml`, `eval-gates-rust.v2.yaml`). No `starts_with("v99")` or `suite_report.vox_native` probe in non-test code (the remaining `v99-` strings are tracked-data paths, a retired-policy name list in `gate_flag.rs`, and test fixtures). `gate_policy::resolve_spoke_gate` reads `eval_gate` from `domain-profiles.yaml` and `run_base_pin` (card/manifest only, "the run directory's name is never read"); `missing base pin: ...` error names the file. Tests pass: `no_pin_means_no_receipts_and_exit_one`, `renaming_the_run_directory_changes_nothing`, `an_unfrozen_base_pin_stops_without_a_receipt`, `rust_with_an_unindexed_pin_has_no_fallback_policy`. |
| 2 | Receipt shows suite roles (primary exact McNemar, guard `paired_ni` with margin, diagnostic Holm), tri-state verdict, exact power; under-powered primary yields INCONCLUSIVE; base-vs-base null returns no difference | VERIFIED | `vox-eval/src/relative_gate.rs::judge`: `design_power` via `mcnemar_power` (exact), `power < min_power` sets `unproven` (INCONCLUSIVE), `paired_difference_ci`/`ni_verdict` for guards at `min_n`, `holm_reject` over side suites, precedence FAIL > INCONCLUSIVE > PASS. Real receipts carry `relative.design_power` 0.8610, suite `role` and counts. `a_v113_shaped_rust_run_never_reads_passed` (30/80 vs 32/80): receipt `inconclusive`, design_power < 0.80, gate-status row `inconclusive`, serve flag `inconclusive` (passes). `a_strong_rust_gain_is_still_inconclusive_for_want_of_power` passes. `a_frozen_base_judged_against_itself_is_inconclusive_never_fail` passes (0 gains, 0 losses, p = 1). vox-eval full run: 271 passed, 0 failed. |
| 3 | Policy linter rejects 0.0 floor, floor below base, `max_mcnemar_p >= 1`, policy committed after the receipt; passes on committed v2 policy | VERIFIED | `policy_lint.rs` `lint_legacy`, `lint_relative`, `lint_receipt` (policy_commit_unix > timestamp_unix is an error). Tests pass: `a_zero_floor_and_a_disabled_mcnemar_test_are_rejected`, `a_floor_below_the_frozen_base_is_rejected`, `a_receipt_must_name_a_policy_commit_not_later_than_itself`, `the_committed_policies_are_sound_and_say_the_results_were_seen`, `every_profile_eval_gate_policy_lints_clean`, `a_policy_that_fails_the_lint_gets_no_receipt` (lint runs at gate time in `check_relative.rs:351`). Policy commit 5153769fd (ts 1797007560) precedes every receipt (ts 1797019909 to 1797019912). Caveat: `lint_receipt` has no non-test caller (compiler warns `never used`); receipt-after-policy is enforced only by the test over tracked receipts, which runs in CI. |
| 4 | Frozen baselines in `contracts/mens/frozen-baselines/`; any hash-bound input change gives `needs_re_gate`; `gate-status` works without a GPU; serve, plugin catalog and Axis flag stale/failing adapters | VERIFIED | Five size dirs x 8 tracked reports + `frozen-baselines.v1.json` index. Receipt `inputs` bind `adapter_sha256`, `base_pin`, `decode_blake3`, `scorer`, `scorer_commit`, `slice_blake3`, `grader`, `datasets`, `suites`, plus top-level `policy_blake3`. `editing_a_bound_input_after_gating_makes_the_receipt_stale` and `bound_change_of_any_input_needs_re_gate_and_names_it` pass. `gate_status::collect_rows` reads files only (`every_cell_reports_verdict_staleness_and_the_regate_command` passes); command registered in `command-registry.yaml`/`cli.md`. Serve: `dispatch.rs:387` prints `warning_for` (warn-only by design). Catalog: `MensCatalog.gate_warning` (`catalog.rs:1163/1679`); orchestrator gate tests: 129/130 pass (the one failure is the pre-existing network-dependent `test_huggingface_catalog_known_models_modern`, listed in deferred-items.md). Axis: `GateBadge.tsx` wired in `MensTrainingView.tsx:667`; vitest 13/13 pass; Playwright `e2e/mens-gate-badge.spec.ts` 6/6 pass (failed, inconclusive, needs_re_gate, unknown, passed-shows-none, unreadable-shows-unknown). Hub publish: `verify_publish_gates_with` refuses unless ladder and every applying spoke row is `Passed`; `auto_sync_plan_for_gate` publishes only Passed spokes; `gate_of` blocks on Failed/Inconclusive/NeedsReGate (vox-populi hub/gate tests pass, 37/38). |
| 5 | Five v99 harness adapters have receipts from one recorded batch with HF sync off; postmortem generated from receipts gives per-size verdicts; 4B 31/13 p = 0.0096; 27B harness_combined 20/30 not significant; 27B `agent_episodes` reported separately | VERIFIED | `contracts/reports/mens/v99-regate/batch.v1.json`: one batch, `hf_sync: false`, five runs with `--no-hf-sync`, exit codes equal expected (0,0,0,0,1), policy_commit 5153769fd. Five `gate_receipt.harness.json` tracked in git and lint clean (`every_tracked_receipt_passes_the_receipt_lint` passes). Receipts: 0.8B pass (73/7), 2B pass (53/20, p 1.4e-4), 4B pass (31/13, p = 0.00956), 9B pass (34/12, p = 0.0016), 27B fail: harness_combined 20 gains / 30 losses, p = 0.2026 (not significant), agent_episodes 3 / 21, p = 0.00028, Holm-significant regression, which is what flips the verdict to FAIL. Postmortem `docs/src/architecture/mens-v99-harness-regate-findings-2026.md` reproduces these numbers and `v99_regate_postmortem_table_matches_receipts` passes. `the_tracked_27b_answers_fail_on_the_agent_episodes_regression` and `a_flipped_agent_episodes_answer_breaks_reproduction_and_stales_the_receipt` pass. |

**Score:** 5/5 roadmap truths verified; 0 behavior-unverified.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/vox-eval/src/relative_gate.rs` | Verdict logic | VERIFIED | 421 lines, real precedence, power, NI, Holm; tests in `relative_gate_tests.rs` |
| `crates/vox-populi/src/mens/gate_policy.rs` | Fail-closed resolver, bound staleness | VERIFIED | wired from eval_gate, hub, serve, catalog |
| `crates/vox-populi/src/mens/gate_flag.rs` | One flag reader | VERIFIED | used by serve, orchestrator catalog, GUI run reports |
| `crates/vox-populi/src/mens/frozen_baselines.rs` | Tracked frozen-base index loader | VERIFIED (one stale test assertion, see gap) | |
| `contracts/mens/frozen-baselines/**` | 5 sizes x 8 reports | VERIFIED | 40 tracked reports + index |
| `eval_gate/check_relative.rs`, `policy_lint.rs`, `gate_status.rs` | CLI gate, lint, status | VERIFIED | 130 targeted vox-ml-cli tests pass |
| `contracts/reports/mens/v99-regate/**` | Five receipts + batch | VERIFIED | tracked, lint clean |
| `GateBadge.tsx` + e2e spec | Axis flag | VERIFIED | wired, tests pass |
| `scripts/mens/regate-v99-harness.vox` | Recorded batch | VERIFIED | produced `batch.v1.json` |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| `domain-profiles.yaml` `eval_gate` | `resolve_spoke_gate` | `eval_gate_of` | WIRED |
| eval-gate CLI | `judge` + frozen base | `check_relative` | WIRED |
| `gate_flag` | serve / catalog / GUI DTO / routing | `warning_for`, `local_gate_warning`, `mens_run_reports.rs:586`, `mens_spoke_routing.rs:7` | WIRED |
| `gate_flag` DTO | `GateBadge` | `reports.gate_flag` in `MensTrainingView` | WIRED |
| spoke rows | hub publish | `verify_publish_gates_with`, `auto_sync_plan_for_gate` | WIRED |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Gate stats and verdicts | `cargo nextest run -p vox-eval` | 271 passed | PASS |
| CLI gate, lint, status, reproduction | `cargo nextest run -p vox-ml-cli -E 'test(eval_gate) \| test(gate_status) \| test(v99_regate) \| test(policy_lint)'` | 130 passed | PASS |
| Flag, resolver, hub, baselines | `cargo nextest run -p vox-populi --features mens -E 'test(gate) \| test(frozen_baselines) \| test(hub_sync) \| test(hub_card) \| test(hub_cards_push)'` | 37 passed, 1 failed | FAIL (stale count, see gap) |
| Catalog and routing | `cargo nextest run -p vox-orchestrator -E 'test(gate) \| test(mens_spoke_routing) \| test(catalog)'` | 129 passed, 1 failed (pre-existing network test) | PASS for 662 scope |
| Axis badge | `vitest run GateBadge.test.tsx`; `playwright test e2e/mens-gate-badge.spec.ts` | 13/13; 6/6 | PASS |

I did not run mutation checks myself; SUMMARY mutation claims were not relied on. The tests named above were read to confirm they assert the verdicts, not only that they run.

### Requirements Coverage

| Requirement | Description | Status | Evidence |
|-------------|-------------|--------|----------|
| GATE-01 | Policy from domain-profiles + base pin; per-size YAMLs, table, heuristics gone | SATISFIED | SC1 |
| GATE-02 | Paired McNemar primary, `paired_ni` guards, Holm diagnostics vs frozen base | SATISFIED | SC2; `judge` |
| GATE-03 | PASS/FAIL/INCONCLUSIVE with exact power; low power never PASS | SATISFIED in code and tests (REQUIREMENTS.md still shows `[ ]` and "Pending": bookkeeping to update) | SC2 |
| GATE-04 | Linter rejects 0.0 floors, floors below base, `max_mcnemar_p >= 1`, late policy | SATISFIED (REQUIREMENTS.md still `[ ]`/"Pending": bookkeeping to update) | SC3 |
| GATE-05 | Frozen bases tracked; receipts hash-bound; mismatch gives `needs_re_gate` | SATISFIED | SC4 |
| GATE-06 | `gate-status [--write]` without GPU; serve, catalog, Axis flag | SATISFIED | SC4 |
| GATE-07 | Base-vs-base null returns no difference | SATISFIED | SC2 |
| GATE-08 | Five adapters re-gated in one batch, HF sync off, receipt-generated postmortem | SATISFIED | SC5 |

No orphaned requirements: GATE-01..08 are the full set mapped to Phase 662.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `crates/vox-populi/src/mens/frozen_baselines.rs` | 350-351 | Hard-coded file count (85) stale after plan 662-08 | Blocker for a clean test run (not for behavior) | Test red on final tree; one-line fix |
| `crates/vox-ml-cli/.../policy_lint.rs` | 101 | `lint_receipt` has no non-test caller (dead-code warning) | Warning | Late-policy check is test-time only, not a runtime or `vox ci` check |
| `crates/vox-ml-cli/.../populi/dispatch.rs` | 1081 | Failed root receipt under a retired harness policy serves with a warning | Info | Deliberate (`retired_root_receipt`, only for failing `suite.*` rows); serve is warn-only per plan |

No TBD/FIXME/XXX markers inspected beyond targeted files; none seen.

### Honest Caveats Carried in the Receipts (not defects)

- Every verdict says "adapter scorer unrecorded, not compared" for `harness_combined`; `outputs_commit` is `unrecorded`. The v99 verdicts describe the legacy eval prompt layout only.
- `design_discordance: 0.30` was fixed on 2026-12-11 after the results had been seen; the policy `note` and receipts say so.
- 27B `agent_episodes` report predates its other six suites; the postmortem flags a possible partial artefact.
- Bookkeeping: ROADMAP.md line 26 still shows Phase 662 as `[ ]`, REQUIREMENTS.md GATE-03/04 unchecked and "Pending". Not verifier-editable; for the orchestrator.
- deferred-items.md items 1-3 (leakage firewall needs untracked `mens/data/*` benches) did not reproduce here: with the untracked `vuv_v2_bench` present, all leakage-dependent eval_gate tests passed. The catalog network test remains pre-existing and unrelated.

### Human Verification Required

None. (Visual stepper screenshots land in the gitignored review-bundle by policy; the Playwright spec that produces them passed.)

### Gaps Summary

One gap, minor: `frozen_baselines::tests::no_tracked_baseline_or_regate_file_holds_a_home_path` expects 85 tracked files but there are 90 since plan 662-08 added five `gate_receipt.harness.json` receipts. Fix: update the constant and comment (90). Everything else in the five success criteria is verified from code, tracked data and passing targeted tests.

---

_Verified: 2026-12-11_
_Verifier: Claude (gsd-verifier)_
