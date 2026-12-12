`$BASE` = `3be5bbee3067acab023d5fa9fe0a6ce7c2be40b5`

---
phase: 664-local-first-prediction-engine
plan: 05
subsystem: newest-request-wins
tags: [supersede, serve-cancel, stream-close, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-04 engine, dispatch, EngineDeps.supersede placeholder"
provides:
  - "predict::supersede: SupersedeRegistry (register, finish, guarded, len), SupersedeToken (id, is_cancelled, cancelled), Stale"
  - "serve: skip_closed, skip_if_closed (worker), Generation::cancelled(), token loop that also waits on the client body closing"
affects: [664-06, 664-07, 664-09]
requirements-completed: []
actuals:
  tokens: 10000
  tasks: 2
  commits: 2
plan_head_before: 3be5bbee3067acab023d5fa9fe0a6ce7c2be40b5
plan_head_after: 1033c7305541c67329f9cabc4cf12080f777ec52
tech-stack:
  added: []
  patterns:
    - "Guarded future: register, run under select against the cancel token, drop-guard removes the entry on every exit"
    - "Skip, not fail: a queued request nobody waits for is answered with a cancelled generation so it is counted under stop_cancelled"
key-files:
  created: []
  modified:
    - crates/vox-ml-cli/src/commands/ai/serve/stream.rs
    - crates/vox-ml-cli/src/commands/ai/serve/worker.rs
    - crates/vox-orchestrator-mcp/src/predict/supersede.rs
    - crates/vox-orchestrator-mcp/src/predict/engine.rs
    - crates/vox-orchestrator-mcp/tests/predict_engine.rs
key-decisions:
  - "Registration happens after the gate, tier, draft and context refusals, so no refused request can cancel a good one"
  - "The supersede select lives in SupersedeRegistry::guarded (supersede.rs), keeping engine.rs at 412 non-blank lines"
---

# Phase 664 Plan 05: Newest request wins Summary

A gone client is noticed before the first token and a queued request nobody waits for is skipped and counted as cancelled; in the backend a newer request for the same session and kind drops the older request's model call, which closes its connection.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `5720fead3` | serve: `select!` on the client body closing, `skip_if_closed`, `Generation::cancelled()` |
| 2 | `1033c7305` | `SupersedeRegistry` with `guarded`, engine integration, 8 unit and 5 wire tests |

`commits:` is measured (`git rev-list --count $BASE..HEAD` = 2).

## What changed

- **Serve (`stream.rs`, `worker.rs`):** the token loop now waits on `tok_rx.recv()` and `ev_tx.closed()`, so a disconnect during prefill drops the token receiver at once. The worker loop calls `skip_if_closed(req)` first: a request whose receiver is gone is answered `Ok(Generation::cancelled())` and not run. Production lines added: about 37 including doc comments (limit 60). Prefill itself is still uninterruptible (plugin limit); the win is not starting prefill for requests nobody waits for and stopping decode after the client left.
- **Registry (`supersede.rs`):** keyed by session and kind, 256-entry cap (oldest registration dropped), `register(session, kind, Option<u64>) -> Result<SupersedeToken, Stale>`, `finish` removes only the still-current id, `guarded(session, kind, id, work)` runs `work` under `select! { biased; token.cancelled() => Stale, work }` with a drop guard that calls `finish`. A stale arrival never polls `work`.
- **Engine (`engine.rs`):** the context is built before registering (so no refusal cancels a good request), then `timeout(budget, run_inner)` runs inside `guarded`; `Stale` maps to `Superseded`. `dispatch::send` needed no change: dropping its future drops the stream.

## Tests

- Serve (`cargo nextest run -p vox-ml-cli --features gpu serve::`): 82 passed, 0 failed (6 new: `skip_closed_is_true_only_for_a_sender_whose_receiver_is_gone`, `a_cancelled_generation_is_counted_under_stop_cancelled`, `a_queued_request_nobody_waits_for_is_answered_cancelled_and_not_run`, `a_queued_request_with_a_live_client_is_handed_back_untouched`, `a_disconnect_during_prefill_closes_the_token_channel_before_any_token`, `a_queued_request_whose_client_left_is_skipped_and_counted_as_cancelled`); the existing disconnect test is unchanged and passes.
- Backend lib (`--lib predict`): 85 passed (8 new in `predict::supersede::tests`).
- `--test predict_engine`: 23 passed (5 new: older superseded at once, late older refused with zero model calls, kinds/sessions independent, refusals do not cancel, no memo or registry leak on supersede/success/timeout/refusal, plus the connection-close test on a raw drip server); `--test predict_egress`: 18 passed (unchanged).
- Red evidence: Task 1 red run (stubs that skip nothing) failed all 5 new serve tests meaningfully (e.g. `a closed request must not run`, `left: None right: Some("cancelled")`); Task 2 red run (stub registry) failed 8 supersede unit tests and 4 engine tests (`superseding_drops_the_model_stream...` timed out waiting for the connection to close).

## Mutation proofs

Each with a presence check (marker count 1 while applied, 0 after restore), byte-identical restore verified by `shasum` against backups, one mutation per run, marker count 0 at each commit.

Task 1:
1. `ev_tx.closed()` arm replaced by `pending()`: `a_disconnect_during_prefill_closes_the_token_channel_before_any_token` and `a_queued_request_whose_client_left_is_skipped_and_counted_as_cancelled` failed.
2. `skip_if_closed` never skips: `a_queued_request_nobody_waits_for_is_answered_cancelled_and_not_run` and the stream-level queued test failed.
3. Skip replies `Err("cancelled")` instead of `Generation::cancelled()`: the same two tests failed (the stream test on the `reason="cancelled"} 1` count).

Task 2:
1. `register` never returns `Stale`: 4 unit tests (`a_higher_id_cancels...`, `finish_removes...`, `the_table_never_holds_more_than_256...`, `guarded_cancels_the_older_work_and_refuses_a_stale_arrival...`) and the wire test `an_older_request_arriving_late_is_refused_without_a_model_call` failed.
2. `finish` removes unconditionally: `finish_removes_the_entry_only_when_that_id_is_still_current` failed.
3. `guarded` without the cancel arm (engine never drops its call): `guarded_cancels_the_older_work...`, `a_newer_request_for_the_same_session_and_kind_supersedes_the_older_one_at_once` and `superseding_drops_the_model_stream_so_the_connection_closes` failed.
4. Registering before the gate hook (and, separately, after the tier hook but before the input checks): `a_refused_request_does_not_cancel_a_good_one_in_flight` failed both times (`a refused request cancelled the good one: Superseded`).
5. Registry keyed by session only: `sessions_and_kinds_are_independent` and the wire test `different_kinds_and_different_sessions_never_cancel_each_other` failed.

## Deviations from Plan

**1. [Rule 3 - Blocking] The plan's serve verify command is vacuous.** `crates/vox-ml-cli/src/commands/ai/mod.rs` gates `pub mod serve` behind the `gpu` feature, so `cargo nextest run -p vox-ml-cli serve` (default features) compiled and ran none of the serve tests (it matched 3 unrelated tests). All serve verification here used `--features gpu` (no CUDA/Metal plugin feature, no kernel touched). Plan 09's live smoke and any later plan that quotes the plan-05 verify line should add `--features gpu`.

**2. [Rule 1 - Bug] Integration test filter.** The plan's `cargo nextest run -p vox-orchestrator-mcp --lib predict` also filters integration test names, so `--test predict_engine` must be run without a name filter (done).

**3. Registration placement.** The plan says register right after the gate and tier hooks and before building context; here the context is built first so that an input refusal (`PrivacyNoTurn`, `DraftRequired`) also cannot cancel a good request (the behavior bullet requires it). Mutation 4 covers both positions.

**4. Interface shape.** `SupersedeToken` has an `id()` accessor (used by the drop guard), and `SupersedeRegistry` gained `guarded`, `len` and `is_empty`; `register` and `finish` match the planned signatures.

**5. Timing test hardening.** The first wire test measured the older call from its own start; under a loaded machine a cold first poll blocks the single-threaded test runtime for seconds, which failed the assertion for a reason unrelated to the model wait. It now measures from the moment the newer request starts.

**6. Process.** Tests were written first for both tasks and run red against stubs; every guard has its own mutation run (Task 2 proof 4 has two positions).

## Known gaps and limits

- `Superseded` is returned only while the newer request is registered. After the newer request finishes and its entry is removed, a very late older request with an explicit lower id is accepted again (the plan's `finish` rule removes the entry). Plan 09's client half (monotonic ids, ignore stale replies) closes that.
- `memo.put` runs inside the engine future with no await between the last model byte and the put; a supersede landing in that instant could leave a valid entry (its key includes turn and draft, so it is never wrong data). Not testable deterministically, not claimed as proven.
- The "no telemetry on cancel" property of `dispatch::send` is structural (it calls `llm_stream`, which records nothing), not asserted by a test.
- The real-serve `stop_cancelled` delta is plan 09's live smoke; here it is asserted with an in-process fake worker that calls the real `skip_if_closed` and the real stream task.

## Self-Check: PASSED

Commits `5720fead3` and `1033c7305` are on `feat/v117-harness-gates`; `grep -rq MUTATION-MARKER crates` finds nothing; no `Cargo.toml` and no `server_state.rs` change; `supersede.rs` (298) and `engine.rs` (412) are under 450 non-blank lines; `.vox/worktree-setup.marker` and `mens/data/` are not committed.
