`$BASE` = `0f782531cc070e85fde0e8b040f3822cead4afef`

---
phase: 664-local-first-prediction-engine
plan: 03
subsystem: prediction-privacy-core
tags: [privacy, egress, cloud-gate, context-scrub, loopback, wiremock, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-01 tiers file (S1 sharing verdict, dedicated endpoint) and 664-02 chat_predict() selector and predict candidate"
provides:
  - "predict::route: PredictPrivacyCfg, EndpointSource, resolve_endpoint, CloudGrant, CloudDenied, evaluate_cloud_grant, PredictRoute, RouteRefusal, select_local_route, select_cloud_route, is_loopback_base_url"
  - "predict::context: PredictContext, TurnRef, ContextRefusal, build_context, scrub_turn, scrub_draft"
  - "predict::messages::build_messages (three messages, byte-identical prefix)"
  - "predict::dispatch::{dispatch, DispatchRequest, Dispatched, Source, DispatchError}: the one llm_stream call site"
  - "keys VOX_PREDICT_CLOUD_FALLBACK (Bool, false) and VOX_PREDICT_LOCAL_ENDPOINT (Url, empty)"
  - "tests/predict_egress.rs and tests/fixtures/predict_canary.json"
affects: [664-04, 664-05, 664-06, 664-07]
requirements-completed: []
actuals:
  tokens: 19400
  tasks: 3
  commits: 3
plan_head_before: 0f782531cc070e85fde0e8b040f3822cead4afef
plan_head_after: 0ecbb6032ebd7590a3cb6b19d4ec11d0835cbafe
tech-stack:
  added: []
  patterns:
    - "A capability is a value: a cloud route needs a CloudGrant that only evaluate_cloud_grant can produce"
    - "A canary test counts what reaches a socket and carries an unscrubbed positive control"
    - "Layered refusal: hard registry reduction, LocalOnly scope, post-selection recheck, parsed-host loopback check"
key-files:
  created:
    - crates/vox-orchestrator-mcp/src/predict/mod.rs
    - crates/vox-orchestrator-mcp/src/predict/route.rs
    - crates/vox-orchestrator-mcp/src/predict/context.rs
    - crates/vox-orchestrator-mcp/src/predict/messages.rs
    - crates/vox-orchestrator-mcp/src/predict/dispatch.rs
    - crates/vox-orchestrator-mcp/tests/predict_egress.rs
    - crates/vox-orchestrator-mcp/tests/fixtures/predict_canary.json
  modified:
    - crates/vox-orchestrator-mcp/src/lib.rs
    - crates/vox-llm-config/src/keys.rs
key-decisions:
  - "Cloud is unrepresentable without a CloudGrant; the flag is read only in PredictPrivacyCfg::from_env"
  - "Only the last assistant turn is ever read; user text, tool output and context files are not inputs"
  - "A non-blank VOX_PREDICT_LOCAL_ENDPOINT wins; otherwise the recorded S1 verdict decides (dedicated: tracked loopback URL), so an empty key never silently means the chat engine"
---

# Phase 664 Plan 03: Privacy core of the prediction engine Summary

The cloud-fallback key, a typed `CloudGrant` that makes a cloud route unconstructible without the flag, a parsed-host loopback check, a context builder that scrubs the last assistant turn, the three-message assembly, the single outbound call site, and a wiremock egress suite written before any of it and mutation-proven.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `daa2cfca1` | `predict` module, hard tag-and-loopback registry reduction, `is_loopback_base_url`, `build_messages`, `dispatch` (local only), `tests/predict_egress.rs` |
| 2 | `67333a11f` | `context.rs` scrubber, shared canary fixture, canary egress test with an unscrubbed positive control |
| 3 | `0ecbb6032` | two config keys, `CloudGrant` and `evaluate_cloud_grant`, `select_cloud_route`, S1-verdict endpoint resolution, cloud branch of `dispatch`, the egress matrix |

## Tests

| Run | Result |
| --- | ------ |
| `cargo nextest run -p vox-orchestrator-mcp --lib --test predict_egress -E 'test(predict::) \| binary(predict_egress)'` (final) | 47 run, 47 passed: 33 lib (context 15, route 13, messages 3, mod 2) and 14 egress |
| `cargo nextest run -p vox-llm-config -E 'test(keys)'` | 3 run, 3 passed (includes `local_lifecycle_and_privacy_keys_registered` with both new rows) |
| `cargo check -p vox-llm-config -p vox-orchestrator-mcp --lib` | clean, no warnings |

Red steps (before the code they test):

- Task 1: `cargo check -p vox-orchestrator-mcp --test predict_egress` failed with E0433 x2 and E0432 (`predict` not found in `vox_orchestrator_mcp`), before `predict/` existed.
- Task 2: `cargo check -p vox-orchestrator-mcp --lib --tests` failed with 23 errors in the lib test target (`TurnRef`, `build_context`, `scrub_turn`, `scrub_draft`, `ContextRefusal` not found); the canary egress test was added in the same step.
- Task 3: `cargo nextest run -p vox-llm-config -E 'test(local_lifecycle_and_privacy_keys_registered)'` failed (`missing key VOX_PREDICT_CLOUD_FALLBACK`), and `cargo check -p vox-orchestrator-mcp --test predict_egress` failed with 13 errors (`CloudDenied`, `EndpointSource`, `resolve_endpoint`, `from_parts`, `resolved_endpoint`, `endpoint_source`, `DispatchError::CloudDenied` missing).

Egress tests (all `#[serial]` where they touch env, every variable restored in a drop guard, a per-process hermetic `VOX_HOME`): local prediction with three messages; canary turn never on the wire (plus unscrubbed control); flag off sends nothing for every kind (plus flag-on control); flag on reaches cloud for `next_prompt` and `reply_chips` with a clean body; `live_ghost` never reaches cloud; privacy `local_only` and `mesh_only` block cloud; healthy local never asks cloud; a stronger untagged local model never turns into a cloud request (candidate healthy: 1 request to it, 0 to the chat engine and cloud; candidate down: 1 cloud request, 0 to the chat engine; flag off: nothing); LAN endpoint refused as local; cloud-only registry with flag off sends nothing (plus control); flag read only from its own key; unset endpoint follows the committed verdict; dedicated default keeps predictions off the chat engine (plus `shared` control).

## Mutation proofs

Every mutation carried a `MUTATION-MARKER`: count 0 before, 1 during, 0 after; every restore was byte-identical by sha1; `grep -rl MUTATION-MARKER crates` was 0 before each commit. Failing tests are those named.

| # | File | Mutation | Failing tests |
| - | ---- | -------- | ------------- |
| T2-1 | context.rs | envelope strip skipped | `terminal_envelopes_are_removed_whole_and_fail_closed_when_unterminated`, `the_whole_pipeline_leaves_no_canary_and_keeps_the_safe_sentence`, egress `the_canary_turn_never_reaches_the_wire` |
| T2-2 | context.rs | credential-line drop disabled | `prompt_and_credential_lines_are_dropped_whole`, `the_whole_pipeline_...`, `a_turn_with_nothing_left_is_refused`, egress canary |
| T2-3 | context.rs | `redact_with_count` skipped | `tokens_and_emails_are_masked_and_counted`, `more_than_eight_redactions_is_refused`, `a_draft_is_masked_...`, `the_whole_pipeline_...`, egress canary |
| T2-4 | context.rs | first assistant turn instead of last | `only_the_last_assistant_turn_is_used` |
| T2-5 | context.rs | configured-secret scrub skipped | `a_configured_secret_value_is_removed` |
| T3-1 | route.rs | local request scope `LocalOnly` to `AllProviders` | `the_local_attempt_is_local_only_and_the_cloud_attempt_cloud_only` only (see deviation 1) |
| T3-2 | route.rs | grant ignores the flag | `a_grant_needs_a_non_ghost_kind_privacy_any_and_the_flag_in_that_order`, egress `flag_off_sends_nothing_...`, `a_lan_endpoint_...`, `a_stronger_local_model_...`, `with_only_a_cloud_model_registered_...` |
| T3-3 | route.rs | `LiveGhost` exclusion removed | grant unit test, egress `live_ghost_never_goes_to_the_cloud_...`, `flag_off_sends_nothing_...` |
| T3-4 | route.rs | privacy check removed | grant unit test, egress `a_privacy_boundary_other_than_any_blocks_the_cloud_for_every_kind` |
| T3-5 | route.rs | `is_loopback_base_url` true for every parsable URL | `a_lan_override_is_not_a_local_route`, `loopback_hosts_are_parsed_never_substring_matched`, egress `a_lan_endpoint_is_refused_as_local_...` |
| T3-6 | route.rs | host compare becomes substring match | `loopback_hosts_are_parsed_never_substring_matched`, `a_lan_override_is_not_a_local_route` (lookalike hosts) |
| T3-7 | route.rs | empty override under `dedicated` falls to the chat engine | `resolve_endpoint_prefers_the_override_then_the_recorded_verdict`, egress `a_dedicated_default_keeps_predictions_off_the_chat_engine`, `an_unset_endpoint_resolves_through_the_recorded_s1_verdict` |
| T3-8 | route.rs | tag and loopback reduction removed (rerun after the premise fix, deviation 2) | `a_stronger_untagged_local_model_never_displaces_the_candidate`, egress `a_stronger_local_model_never_turns_into_a_cloud_request`, `with_only_a_cloud_model_registered_...` |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Design] Mutation 1 (`LocalOnly` widened) is caught by a unit assertion, not by the egress tests.** The registry reduction, the `LocalOnly` scope, the post-selection tag recheck and the base-URL loopback check are four independent refusals, so widening the scope alone changes no wire behaviour. I extracted `local_request()` and `cloud_request()` and asserted their scopes in `the_local_attempt_is_local_only_and_the_cloud_attempt_cloud_only`; that is what fails. A combined run (scope widened and the reduction removed) also left every egress test green, because the recheck and the loopback check still refuse; that run is reported here and not counted as a proof. This is the honest reading of "each guard mutation-proven": scope, reduction and loopback check each have a failing test; the recheck is unreachable while the reduction holds (deferred-items).

**2. [Rule 1 - Test design] The first outranking test was vacuous.** Its "stronger" untagged model did not actually beat the predict candidate through the selector (the predict bonus is 1.0, the lead was smaller), so removing the reduction changed nothing; mutation 8 passed every test, which is how I noticed. The selector ranks health ahead of score (`select_local_first_in_set`), so the real hazard is a candidate with a non-operational status: a `Degraded` candidate is `Regressed` and any healthy local model outranks it. Both outranking tests now degrade the candidate and assert the premise first (the selector alone, restricted to local models, returns the untagged model), and mutation 8 was rerun against them (table above). The reduction copies each kept model's operational status so a degraded or outage candidate stays degraded (`an_outage_status_survives_the_reduction`).

**3. [Rule 1 - Plan inconsistency] Mesh-only predict model returns `NotLoopback`, a plain local model without the tag returns `MissingPredictTag`.** The plan asks for both and also says the reduction keeps only loopback tagged models; a registry whose only tagged model is `PopuliMesh` would otherwise reduce to empty and report `MissingPredictTag`. `select_local_route` remembers that a tagged non-loopback model exists and reports `NotLoopback` in that case.

**4. [Rule 3 - Interface] `DispatchError` gained `CloudDenied { local, why }` and `Cloud(String)`.** The plan says a denied grant returns "the local failure" and also that `live_ghost` returns "an error naming the kind rule". `CloudDenied` wraps the local failure and names the denial (`KindNotAllowed`, `PrivacyNotAny`, `FlagOff`); the flag-off tests assert the inner local failure. `PredictRoute` is `Debug` only (it holds a non-`Clone` grant), and `RouteRefusal::NotCloud` was added for the cloud selector returning a local-provider model.

**5. [Rule 2 - Missing] `PredictPrivacyCfg::from_parts(configured, DefaultEndpoint, cloud_fallback, privacy_any)`.** A pure constructor so the S1 verdict can be exercised with either value without editing the tracked tiers file; `from_env` calls it with `predict_tier::default_endpoint(embedded_tiers())`.

**6. [Rule 3 - Interface] `select_local_route(registry, cfg)` does not take the kind or deadline.** Limits (`temperature` 0, `max_tokens` per kind, `timeout_ms`, `telemetry_skip_interaction`) are applied by `PredictRoute::tuned(kind, deadline)` in `dispatch` for both routes. Selection is called with `decide_with_telemetry(.., false)`: a prediction per keystroke must not emit a selection-decision event each time (plan 05 owns the counts-only event).

**7. [Rule 1 - Constraint] The home-path canary is `/home/canary-user/project`, not a `$HOME` path.** The tree must hold no `<macos-home>/` string; the redactor masks both shapes. The canary fixture is a JSON file read by both the inline unit tests and the egress test (`include_str!`), so there is one hazard list.

**8. [Process] Branch.** As in plans 01 and 02 the branch is `feat/v117-harness-gates` (not protected, chosen by the orchestrator), not an `agent-*` branch. The plan commit ledger for 664-03 did not exist at start and was written with `$BASE` before the first commit.

Pre-existing, not touched: `tests/autonomous_chat_research_test.rs` still fails to compile (`missing fields cv_max_passes and cv_mode`), recorded in deferred-items; every run here used `--lib` and `--test predict_egress`, never `--tests`.

## Gate checks

- `git diff --stat $BASE..HEAD` shows no `Cargo.toml` and no `contracts/` change; `vox_populi::mens::predict_tier` resolved without a manifest edit.
- `llm_stream` appears once under `predict/` (`dispatch.rs`); no vendor hostname; `CLOUD_FALLBACK_POLICY` is not read under `predict/`; `VOX_PREDICT_CLOUD_FALLBACK` has exactly one read site (`PredictPrivacyCfg::from_env`).
- `CloudGrant` derives `Debug` only (no `Clone`, `Default`, `new`); `select_cloud_route` takes it by value.
- `vox ci config-registry-parity` and `vox ci secret-env-guard`: no `vox` binary in this worktree's `target/`, left to hosted CI (the keys are plain settings, not secrets; generated docs come from `ssot-autoregen`).
- Hygiene: `TERM_MENTION_RE` is imported from `term_mentions`, no second `@term` pattern; no `<macos-home>/` string in tracked files; `mens/data/` and `.vox/worktree-setup.marker` not committed.

## Deferred Issues

In `deferred-items.md` (section 664-03): the unreachable recheck, the per-attempt deadline (plan 04 owns the whole-request budget), the two `vox ci` checks left to CI.

## Known Stubs

None. The only hardcoded strings are the three prompt instructions in `messages.rs`, which are the intended content.

## Threat Flags

None beyond the plan's register. T-664-08 (cloud with flag off): egress zero-request tests plus mutations T3-2, T3-3, T3-4. T-664-09 (terminal and credential text): canary test and T2-1 to T2-3. T-664-10 (LAN or mesh as local): T3-5, T3-6, mesh test. T-664-11 (enabling cloud through input or legacy policy): flag read once, grep gate, `the_flag_is_read_only_from_its_own_key`. T-664-12 (secrets in the turn): T2-3, T2-5, residual and count refusals. T-664-34 (outranking then cloud): T3-8 with a verified premise. T-664-35 (empty key means chat engine): T3-7 with a `shared` positive control.

## Owner decisions

None needed. Notes for later plans: plan 04 should call `scrub_draft` on the user's draft before `dispatch` (the draft is placed in the last message as given), should map `DispatchError::CloudDenied { local, .. }` to the local failure for the user-facing result, and owns the whole-request deadline and cancellation.

## Self-Check: PASSED

- Files exist: `predict/{mod,route,context,messages,dispatch}.rs`, `tests/predict_egress.rs`, `tests/fixtures/predict_canary.json`.
- Commits `daa2cfca1`, `67333a11f`, `0ecbb6032` are ancestors of HEAD; `git rev-list --count 0f782531c..HEAD` was 3 before this SUMMARY.
- `grep -rl MUTATION-MARKER crates` is 0.
