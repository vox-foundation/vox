BASE=ab27c6be5003009c4ce11b317ca72eea76c8e6b9

---
phase: 664-local-first-prediction-engine
plan: 06
subsystem: measured-tiers-and-prediction-telemetry
tags: [latency-tiers, self-benchmark, demotion, telemetry-allowlist, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-01 tier rule and tiers file, 664-03 route and model check, 664-04 engine and dispatch, 664-05 supersede"
provides:
  - "vox_populi::mens::predict_tier_policy: Policy, Thresholds, HostKey, Measurement, tier_from_measurement, TierFile, write, read_valid, Invalid"
  - "predict::tier_runtime::TierRuntime (check, observe, status, global) replacing the fail-closed production tier"
  - "predict::benchmark::run_self_benchmark (synthetic prompts only), predict::refusal (Refusal moved out of engine.rs, TierUnmeasured added)"
  - "vox_telemetry::predict_events (PredictEvent, validate_predict_event_row, ALLOWLIST) enforced inside validate_research_metric_row"
  - "predict::telemetry (outcome_event, benchmark_event, emit, emit_feedback), EngineDeps.sink and EngineDeps.observe"
affects: [664-07, 664-08, 664-09]
requirements-completed: []
actuals:
  tokens: 120000
  tasks: 3
  commits: 3
plan_head_before: ab27c6be5003009c4ce11b317ca72eea76c8e6b9
plan_head_after: ea3b1df2b612ac0dc365bcd725d18d46ca0ccdef
tech-stack:
  added: []
  patterns:
    - "Per-host measurement file decides the tier; missing, invalid, expired or foreign files are Unmeasured and start one benchmark"
    - "Closed-vocabulary telemetry: enums with SLUGS, constant session, u32 numbers, persistence-time allowlist"
key-files:
  created:
    - crates/vox-populi/src/mens/predict_tier_policy.rs
    - crates/vox-populi/src/mens/predict_tier_policy_tests.rs
    - crates/vox-orchestrator-mcp/src/predict/refusal.rs
    - crates/vox-orchestrator-mcp/src/predict/tier_runtime.rs
    - crates/vox-orchestrator-mcp/src/predict/tier_runtime_tests.rs
    - crates/vox-orchestrator-mcp/src/predict/tier_trigger_tests.rs
    - crates/vox-orchestrator-mcp/src/predict/benchmark.rs
    - crates/vox-orchestrator-mcp/src/predict/telemetry.rs
    - crates/vox-orchestrator-mcp/src/predict/telemetry_tests.rs
    - crates/vox-orchestrator-mcp/tests/predict_tier.rs
    - crates/vox-orchestrator-mcp/tests/predict_bench.rs
    - crates/vox-orchestrator-mcp/tests/predict_telemetry.rs
    - crates/vox-telemetry/src/json_entries.rs
    - crates/vox-telemetry/src/predict_events.rs
    - crates/vox-telemetry/src/predict_events_tests.rs
    - contracts/telemetry/predict-event.v1.schema.json
    - crates/vox-telemetry/src/fixtures/predict-event.v1.schema.json
  modified:
    - contracts/mens/predict-latency-tiers.v1.yaml
    - crates/vox-populi/src/mens/predict_tier.rs
    - crates/vox-populi/src/mens/predict_tier_tests.rs
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-orchestrator-mcp/src/predict/{engine,dispatch,mod,tool}.rs
    - crates/vox-orchestrator-mcp/tests/{predict_engine,predict_egress}.rs
    - crates/vox-telemetry/src/{lib,research_trial,types}.rs
key-decisions:
  - "The tier decision reads only the tracked tiers file and the per-host file; the host key is derived from the machine (os, arch, chip, base pin, endpoint), never from a flag or env claim"
  - "A host with no valid measurement is Unmeasured (refused, starts one benchmark); a valid but slow host is Off and is not benchmarked again until its file expires"
  - "Telemetry rows carry counts, latencies and closed-enum slugs only; the persistence path rejects everything else in the predict family"
---

# Phase 664 Plan 06: Measured tiers and prediction telemetry Summary

Each host now earns its prediction tier from its own synthetic self-benchmark (p95 against the committed budgets), a host with no measurement is `off`, `live_ghost` is demoted at runtime after three over-budget live answers, and every run reports exactly one counts-and-latencies-only event whose persistence is gated by an allowlist.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `0c577bf40` | per-host measurement file decides the tier; `TierRuntime`, policy section in the tiers file, `Refusal::TierUnmeasured`, `refusal.rs` split |
| 2 | `56beaf340` | self-benchmark, one-shot background trigger with failure backoff, demotion, first-chunk timing, engine `observe` hook |
| 3 | `ea3b1df2b` | `predict.event` telemetry, allowlist inside `validate_research_metric_row`, contract schema plus vendored copy, `EngineDeps.sink`, `benchmarked` event |

`commits:` is measured (`git rev-list --count $BASE..HEAD` = 3; the docs commit comes after).

## What changed

- **Tier rule (vox-populi):** `tier_from_measurement` reads p95 only; fewer than `min_samples` or a null turn-end budget is `off`, a null live budget caps at `local-turn-end`, a value exactly at a budget is in budget. `TierFile` is written atomically and validated on read by host-key hash, thresholds fingerprint, TTL (168 h) and a future-timestamp clamp. The tiers file gained a `policy:` section; `Tiers` now rejects unknown fields.
- **Runtime (`tier_runtime.rs`):** `check(kind, now)` answers per kind (`live_ghost` only at `local-live`; `next_prompt` and `reply_chips` at `local-live` or `local-turn-end`); the only `data_dir()` call in `predict/` is inside `TierRuntime::global()`. `observe` counts consecutive over-budget first chunks of fresh local `live_ghost` answers (3 demote, a fast one resets, a missing first chunk and other kinds are ignored); a later successful benchmark clears the demotion.
- **Benchmark (`benchmark.rs`):** synthetic corpus only (about 1400 characters, no digits, emails or URLs; passes the privacy filter at the worst-case size for every variant), loopback route first, model identity verified before any completion request, cloud flag forced off, a live cell with a stable prefix and a turn-end cell with fresh prefixes, warmup discarded, any failed or first-chunk-less request fails the whole run (no partial file). One benchmark at a time per host, retried only after 300 s.
- **Telemetry:** `vox_telemetry::predict_events` has closed vocabularies (kind, source, tier, outcome, reason), `latency_ms` and `ttft_ms` as `u32`, the constant session `predict`, and `validate_predict_event_row` called from `validate_research_metric_row`, so any `predict*` metric type other than `predict.event`, any other key, any out-of-set string, any duplicate key and any other session is rejected at persistence. `engine::run` is a thin wrapper that emits the single event after `run_unreported`.

## Tests

- `cargo nextest run -p vox-populi --features mens predict_tier`: 47 passed (27 earlier, 20 new policy tests).
- `cargo nextest run -p vox-telemetry`: 149 passed (16 in `predict_events`, all existing research-trial and taxonomy tests still pass).
- `cargo nextest run -p vox-orchestrator-mcp -j 4 --lib --test predict_engine --test predict_egress --test predict_bench --test predict_tier --test predict_telemetry` (name filter `predict::` plus the five binaries): 177 passed, 0 failed, 0 flaky at `-j 4`.
- `cargo check` passes for `vox-populi --features mens`, `vox-telemetry` and `vox-orchestrator-mcp` (lib and the five predict test targets). `cargo check -p vox-orchestrator-mcp --tests` fails only on the pre-existing `autonomous_chat_research_test.rs`.
- Under machine load 13 to 19, five timing tests in `predict_engine` and `predict_egress` flaked on the first try and passed on nextest retry; at `-j 2` the 41 tests of those two binaries all passed first time (see deferred items).

## Mutation proofs

Each with a presence check (marker count 1 while applied, 0 after restore) and a byte-identical `cmp` restore, one mutation per run, marker count 0 at every commit.

Task 1 (7): p50 read instead of p95 (`the_rule_reads_p95_never_p50`, boundary test); null live budget falls through (`a_null_budget_is_never_satisfied`); host-key comparison dropped (`another_chip_base_pin_or_endpoint_invalidates...`); thresholds-hash comparison dropped (`a_changed_budget_or_policy_number_invalidates_every_stored_file`); TTL comparison dropped (`an_expired_or_future_file_is_invalid...`); missing file returns `local-live` (unmeasured, deleted-file and `no_measurement_sends_nothing_and_is_tier_unmeasured` failed); `live_ghost` allowed at turn-end (two tests failed).

Task 2 (10 runs): (1) benchmark guard removed entirely: `ten_checks_on_an_unmeasured_host_start_one_benchmark_and_not_more` and both failed-benchmark backoff tests failed; (1b) only the in-flight guard removed: the exactly-once test failed (its in-flight-beyond-backoff check); (2) only the backoff guard kept out: two backoff tests failed; (3) a failed run still writes a measurement: both no-partial-file tests failed; (3b) missing first chunk accepted: `a_response_without_a_first_chunk_fails_the_run` failed; (4) consecutive counter not reset: `a_fast_observation_resets_the_consecutive_counter` failed; (5) cloud flag not forced off: `with_the_cloud_flag_on_a_failing_local_model_still_never_reaches_a_cloud_route` failed; (6) `None` first chunk counted: `an_observation_without_a_first_chunk_does_not_count` failed; (7) `verify` skipped: the model-mismatch and unreadable-listing tests failed; (8) canary env var prepended to the benchmark text: `nothing_but_the_synthetic_corpus_is_ever_sent` failed. A first batch of the same runs was cut off by a tool timeout after run 1; the script was re-run from run 1b and every run restored byte-identical.

Task 3 (6): (1) `"text"` added to `ALLOWLIST`: `allowlist_never_contains_content_keys` and `contract_schema_matches_the_allowlist_and_the_vocabularies` failed; (2) validator call removed from `validate_research_metric_row`: `the_persistence_path_enforces_the_allowlist_not_only_this_module` failed; (3) converter writes a non-constant session: `the_converter_writes_the_constant_session_the_metric_type_and_the_latency` and `every_row_the_converter_can_produce_validates` failed; (4) free strings allowed for `reason`: `a_string_outside_the_closed_set_for_its_key_is_rejected` failed; (5) sink called twice in `run`: 6 of 7 `predict_telemetry` tests failed (exactly-once checks); (6) vendored schema edited: `vendored_schema_matches_workspace_contract` failed.

## Deviations from Plan

**1. [Process] No separate red run recorded.** Tests were written with the code for tasks 1 and 2 and for the MCP half of task 3; the proof that they can fail is the 23 mutation runs above, not a recorded red phase.

**2. [Design] Thresholds fingerprint hashes values, not file bytes.** The fingerprint is a hash of the budget and policy values, so a comment-only edit of the tiers file keeps stored measurements valid while any number change invalidates them (tested).

**3. [Design] Shapes differing from the plan text.** `TierRuntime::new` takes `Option<BenchFn>` so tests inject a benchmark; `Measurement` is stored as one `measurement` block; `Refusal`, `GateRefusal` and `TierRefusal` moved to `refusal.rs` to keep `engine.rs` under the size limit; new test files (`predict_tier.rs`, `predict_bench.rs`, `predict_telemetry.rs`, `tier_trigger_tests.rs`) replace growing the 1066-line `predict_engine.rs`; `ObjectEntries` moved to `json_entries.rs` and `research_trial.rs` imports it.

**4. [Rule 1 - Bug] Benchmark corpus too short for its own test.** The worst-case-size privacy test requires 1200 or more characters and the first corpus was 1156; the corpus was lengthened (neutral prose, still zero redactions).

**5. [Rule 3] `observe` and `sink` on `EngineDeps`.** Both are required hooks; all existing constructors got `no_observe` and `no_sink`.

**6. Cloud and observe.** "Cloud prediction does not call observe" is true by construction: cloud never serves `live_ghost`.

**7. Canary mutation not run.** `PredictEvent` has no text-capable field, so a temporary free-text-field mutation would need a type change; the canary test over every row produced by the engine (draft, history and model output carry the canary and a control confirms it appears in the prediction) passes, and the guarantee rests on the type plus the allowlist mutations (3-1, 3-4).

## Known Stubs

None. `Refusal::CloudDenied` has a slug but is never produced (carried from 664-04, listed in deferred items). `emit_feedback` has no caller yet; plan 08 calls it.

## Threat Flags

None. The only new network surface is the benchmark's loopback POST to the already-configured predict endpoint, behind the same loopback and model-identity checks as the engine; the new persistence rules only narrow what `research_metrics` accepts.

## Owner decisions needed

- Whether the endpoint should be re-resolved per call instead of being fixed at the first `TierRuntime::global()` call (currently a restart is needed to move a measured host to another endpoint).
- Plan 07 and 08 wiring: `emit_feedback` and the gate open; see deferred items.

## Self-Check: PASSED

Commits `0c577bf40`, `56beaf340` and `ea3b1df2b` are on `feat/v117-harness-gates`; `grep -rq MUTATION-MARKER crates contracts` finds nothing; no `Cargo.toml`, `crate-edges.allow.v1.json` or `collection-taxonomy.v1.json` change; `diff` of the two schema copies is empty and `jq '."$defs" | keys'` is `["predict.event"]`; `.vox/worktree-setup.marker` and `mens/data/` are not committed; no `<macos-home>/` string in added tracked files; `benchmark.rs` (239), `tier_runtime.rs` (275), `dispatch.rs` (248), `engine.rs` (329) are under 450 non-blank lines.
