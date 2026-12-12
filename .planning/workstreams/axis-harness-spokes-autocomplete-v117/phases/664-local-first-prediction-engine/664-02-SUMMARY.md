`$BASE` = `c9ece6d6ed3450482efed65391148c32c9047733`

---
phase: 664-local-first-prediction-engine
plan: 02
subsystem: orchestrator-selector
tags: [selector, chat_predict, required_param, predict-candidate, fail-closed, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-01 S1 receipt (base_pin, served model name) and predict_tier"
provides:
  - "SelectionIntent::chat_predict() and the generic required_param field"
  - "models::select_predict::required_param_bonus (soft +1.0 for a matching supported_parameters key)"
  - "ModelRegistry::register_predict_local_candidate / PredictLocalCandidate (re-exported from vox_orchestrator::models)"
  - "vox_populi::mens::predict_base::{PREDICT_BASE_PIN, PREDICT_BASE_SIZE, served_model_name_of}"
affects: [664-03, 664-04, 664-06]
requirements-completed: []
actuals:
  tokens: 7700
  tasks: 3
  commits: 3
plan_head_before: c9ece6d6ed3450482efed65391148c32c9047733
plan_head_after: adb13f92f81a99d3ea62e63e2f190cca2c3e128d
tech-stack:
  added: []
  patterns:
    - "A soft score bonus keyed by data (supported_parameters) instead of another hard-coded caller_hint branch"
    - "A registry candidate carries measured latency only; no bench, scoreboard or arm statistics"
key-files:
  created:
    - crates/vox-orchestrator/src/models/select_predict.rs
    - crates/vox-orchestrator/src/models/select_predict_tests.rs
    - crates/vox-orchestrator/src/models/registry/predict_candidate.rs
    - crates/vox-populi/src/mens/predict_base.rs
  modified:
    - crates/vox-orchestrator/src/models/select.rs
    - crates/vox-orchestrator/src/models/mod.rs
    - crates/vox-orchestrator/src/models/registry.rs
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-cli-research/src/chat.rs
key-decisions:
  - "required_param is a soft bonus, never a filter; the engine (plan 04) re-checks the tag on the selected spec"
  - "The pin shape is re-validated inside vox-orchestrator (defactored copy) so no vox-populi edge is added"
  - "p95 is validated against p50 but not stored: ModelCapabilities has no p95 field"
---

# Phase 664 Plan 02: chat_predict selector entry and predict candidate Summary

`SelectionIntent::chat_predict()` plus a generic `required_param` bonus, a registry method that registers the pinned 0.8B base as a loopback-voxlocal `predict` candidate from measured TTFT with no invented evidence, and tests (mutation-proven) showing a local-only prediction request never returns a cloud model.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `0ad6c141a` | `required_param` field, `chat_predict()`, `required_param_bonus`, one added line in `score_for_intent`, five literal sites in `vox-cli-research/src/chat.rs` |
| 2 | `d16630278` | `predict_base.rs` (pin, size, served-name derivation) and `predict_candidate.rs` |
| 3 | `adb13f92f` | Fail-closed selector tests (tests only; no production edit was needed) |

## Tests

| Suite | Count | Result |
| ----- | ----- | ------ |
| `cargo nextest run -p vox-orchestrator predict_tests context_condense` (Task 1) | 9 | 9 passed (7 new plus the unedited `context_condense_intent_prefers_local_condense_capable_model` and `harness_condense_candidate_selected_for_context_condense_intent`) |
| `cargo nextest run -p vox-orchestrator predict_candidate` | 6 | 6 passed |
| `cargo nextest run -p vox-populi --features mens predict_base` | 4 | 4 passed |
| `cargo nextest run -p vox-orchestrator predict_tests` (Tasks 1 and 3) | 12 | 12 passed |

Red steps: Task 1, `cargo check -p vox-orchestrator --tests` failed with 7 errors (`chat_predict`, `required_param`, `required_param_bonus` not found) before any implementation. Task 2, `cargo check -p vox-populi --features mens --tests` failed with 9 errors (`PREDICT_BASE_PIN`, `PREDICT_BASE_SIZE`, `served_model_name_of` missing); the registry tests were written in the same step. Task 3 added tests only, against production code that already behaved correctly, so there is no red step for it; the mutation proofs below are what show they can fail.

Compile checks: `cargo check -p vox-orchestrator --features runtime --tests`, `cargo check -p vox-cli-research --tests`, `cargo check -p vox-orchestrator-mcp --lib` all pass. `cargo check -p vox-orchestrator-mcp --tests` fails only on the pre-existing `autonomous_chat_research_test.rs` error (see Deferred Issues).

Literal sites that needed `required_param: None`: `for_task` in `select.rs` and the five literals in `crates/vox-cli-research/src/chat.rs`. The compiler flagged no other site; the other files the plan named (`models_tools.rs`, `model_route_policy/types.rs`, `types/tasks.rs`, `registry_model_resolve.rs`) needed no edit, and `select_tests.rs` is unedited (spread literals).

Size checks (`git diff --stat $BASE..HEAD`): `select.rs` +9 lines (limit 12), `grep -c 'caller_hint == Some("context_condense")' select.rs` is 1 as before, no Cargo.toml and no `contracts/ci/crate-edges.allow.v1.json` change, no `select_tests.rs` change.

## Mutation proofs

Each mutation carried a `MUTATION-MARKER` line: marker count 0 before, 1 during, 0 after restore; every restore was checked byte-identical by sha1 of the file before and after; a whole-tree `grep -rn MUTATION-MARKER crates` returned 0 before each commit.

| # | File | Mutation | Failing tests |
| - | ---- | -------- | ------------- |
| 1 | `select_predict.rs` | `required_param_bonus` matching arm returns 0.0 | `bonus_is_one_for_a_matching_tag_in_any_case_else_zero`, `predict_tagged_local_beats_a_stronger_untagged_local_through_decide` |
| 2 | `select_predict.rs` | bonus returns 1.0 when the intent has no `required_param` | `bonus_is_zero_for_every_model_when_the_intent_names_no_param` |
| 3 | `predict_candidate.rs` | `bench.insert` of a BenchEvidence added to the registration | `no_bench_scoreboard_or_arm_evidence_is_fabricated` |
| 4 | `predict_candidate.rs` | p95-below-p50 refusal disabled (`&& false`) | `bad_candidates_are_refused_naming_the_field_and_leave_the_registry_unchanged` |
| 5 | `predict_candidate.rs` | registered `supported_parameters` made empty | `registers_a_local_predict_spec_from_the_measurement` |
| 6 | `select.rs` | `scope_allows` `LocalOnly` arm returns `true` | `a_cloud_only_registry_yields_nothing_for_a_local_only_request`, `a_forced_cloud_id_does_not_escape_a_local_only_request` |
| 7 | `select.rs` | forced-override arm's `scope_allows` check replaced by `false` | `a_forced_cloud_id_does_not_escape_a_local_only_request` |

After mutations 6 and 7 `git status` showed `select.rs` clean against HEAD (its diff against `$BASE` is the Task 1 +9 lines).

Mutation 7 note: the forced-override closure is only reached when the candidate set is non-empty, so the test pairs the forced cloud id with a local model in the registry; with a cloud-only registry the `candidates.is_empty()` early return would hide the mutation. The test therefore covers both shapes.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Test design] The "stronger local" model leads through the cacheable-workload bonus, not a quality prior.** `ModelRegistry::register` overwrites `capabilities.quality_prior` from the routing reference, so a prior set on a test spec never reaches the selector. The strong model sets `supports_prompt_caching` (+0.5 on a cacheable workload, below the predict bonus of 1.0), and the control test asserts the score gap directly so the premise cannot rot silently. Both test models use `ProviderType::VoxLocal`: an Ollama test model is ranked down by `select_local_first_in_set`'s endpoint-health check, which made the first control fail.

**2. [Rule 3 - Test design] Cloud models in Task 3 need a visible key.** A keyless OpenRouter model is rejected for "missing provider key", which would make every negative test pass vacuously; the tests install `set_test_key_availability(Some(vec![OpenRouter]))` (per-thread, restored on drop) and each negative has its AllProviders positive control.

**3. [Rule 1 - Design] `served_model` and pin shape are validated twice.** `served_model_name_of` lives in vox-populi; vox-orchestrator holds a small defactored copy (`// vox:defactored-from vox-populi predict_base::served_model_name_of 2026-12-11`) rather than take a crate edge. Re-export of `PredictLocalCandidate` from `models/mod.rs` was added (the plan named only `models::registry`, which is a private module).

**4. [Process] The worktree directory was deleted mid-run.** `/Users/brbrainerd/dev/vox-wt-v117` disappeared from disk during Task 2's mutation proofs (cause unknown, not the executor or orchestrator; the volume was at 96 percent). Task 1 survived as commit `0ad6c141a`; the uncommitted Task 2 files were lost with the directory and were restored from scratchpad copies kept outside the worktree. The orchestrator recreated the worktree on the same branch at `0ad6c141a` and re-ran `scripts/worktree-setup.vox`. The plan commit ledger lived in the git dir and was lost with it; it was rewritten with the same `$BASE` before the next commit. After recreation the Task 2 green run, all mutation proofs and the commit were redone, and every later task was committed immediately after going green. Nothing outside the worktree was moved or deleted.

**5. [Process] Branch.** As in plan 01, the branch is `feat/v117-harness-gates`, not an `agent-*` branch; it is not protected and the orchestrator chose it.

## Deferred Issues

Recorded in `deferred-items.md` in the phase directory:

- `crates/vox-orchestrator-mcp/tests/autonomous_chat_research_test.rs:11` fails to compile (`missing fields cv_max_passes and cv_mode in ChatMessageParams`). Pre-existing and unrelated to `SelectionIntent`.
- vox-populi test target warns `write_bound_receipt` is never used (`gate_policy_tests.rs`). Pre-existing.

## Known Stubs

None.

## Threat Flags

None. The only new surface is a registry method and an intent field; `chat_predict` never reaches the network by itself. T-664-05 (cloud model for a local-only request) is covered by mutations 6 and 7; T-664-06 (fabricated evidence) by mutation 3; T-664-07 (existing intents changed) by the pinned `ide_autocomplete()` snapshot, the every-other-intent test and the unedited condense test. The loopback-host check that closes the `PopuliMesh` gap is plan 03's, as the plan states.

## Owner decisions

None needed for this plan. One note for plan 04: the predict bonus is soft, so the engine must re-check that the selected spec carries the `predict` tag (`a_selected_model_carries_the_predict_tag_whenever_one_is_registered` documents this, and only holds while a tagged model is registered).

## Self-Check: PASSED

- Files exist: `select_predict.rs`, `select_predict_tests.rs`, `registry/predict_candidate.rs`, `predict_base.rs`.
- Commits `0ad6c141a`, `d16630278`, `adb13f92f` are ancestors of HEAD; `git rev-list --count c9ece6d6e..HEAD` was 3 before this SUMMARY.
- `grep -rn MUTATION-MARKER crates` is 0; `mens/data/` and `.vox/worktree-setup.marker` are not committed.
