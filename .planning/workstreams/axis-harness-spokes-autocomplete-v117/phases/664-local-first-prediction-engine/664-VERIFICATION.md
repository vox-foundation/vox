---
phase: 664-local-first-prediction-engine
verified: 2026-12-12T15:00:00Z
status: human_needed
score: 4/5 success criteria verified, 1 partially met (SC4 real-serve cancel); 6/6 PRED requirements met in code, 1 with a documented deviation
covered_files:
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-01-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-01-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-02-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-02-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-03-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-03-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-04-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-04-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-05-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-05-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-06-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-06-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-07-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-07-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-08-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-08-SUMMARY.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-09-PLAN.md
  - .planning/workstreams/axis-harness-spokes-autocomplete-v117/phases/664-local-first-prediction-engine/664-09-SUMMARY.md
  - contracts/mens/predict-offline.v1.json
  - crates/vox-orchestrator-mcp/src/capture_exempt.rs
  - crates/vox-orchestrator-mcp/src/predict/engine.rs
  - crates/vox-orchestrator-mcp/src/predict/route.rs
  - crates/vox-orchestrator-mcp/src/predict/status.rs
  - docs/src/architecture/local-first-prediction-engine-ssot-2026.md
covered_digest: "v3:sha256:1fab637dd8bac8856380af0fb68397205fc7cda6c43a15af85d6a83dc2d63825"
behavior_unverified: 1
overrides_applied: 0
behavior_unverified_items:
  - truth: "SC4: a newer prediction request cancels the in-flight one on the backend and serve /metrics records the cancelled stop"
    test: "Start the Metal serve, issue two overlapping vox_predict_complete calls for one session and kind with a generation long enough to be mid-decode when the newer one arrives (or raise max_tokens for one run), then read serve /metrics stop_cancelled before and after."
    expected: "stop_cancelled increases by 1 and the older call returns superseded."
    why_human: "The one real-serve attempt (664-09 live smoke) saw delta 0: the older request ended eos because one-line generations finish before the dropped connection can stop them. The chain is proven link by link against mocks and a slow-drip server, and serve counting a disconnect was seen once ad hoc on a 256-token generation, but no run shows supersede causing a serve-side cancel end to end."
---

# Phase 664: Local-First Prediction Engine Verification Report

**Phase Goal:** Axis can ask a local model for a next-prompt, live-ghost or reply-chips prediction through the one LLM facade; the latency tier is measured on the user's own machine; no text leaves the machine unless the user turns cloud fallback on; quality is measured offline before any kind reaches the UI.
**Verified:** 2026-12-12
**Status:** human_needed (no BLOCKER; one criterion partially evidenced on the real server, and four owner decisions that the phase deliberately left open)
**Re-verification:** No, initial verification.

## How this was verified

By execution (run by the verifier in this worktree, `-j 2`, specific targets only):

| Run | Result |
|-----|--------|
| `cargo nextest run -p vox-orchestrator-mcp --test predict_recorded --test predict_egress --test predict_core_golden` | 26 passed, 0 failed |
| `cargo nextest run -p vox-orchestrator-mcp --lib -E 'test(predict::) \| test(capture)'` | 162 passed, 0 failed |
| `cargo nextest run -p vox-ml-cli --features gpu -E 'test(predict_eval) \| test(predict_bench) \| test(cancelled) \| test(skip_closed)'` | 43 passed, 0 failed |
| `git diff b33ecdef9..HEAD --name-only` and `git grep` hygiene checks | see Hygiene |

Everything else below is by reading code, contract files and docs (file:line given). Not executed by me: the vox-gui Tauri tests (stub-sidecar fresh-worktree build), the live Metal smoke (`tests/predict_live_smoke.rs`), `vox ci` gates (no current `vox` binary), `predict_engine`/`predict_bench` integration targets. The `vox-orchestrator-mcp` full test build was avoided (pre-existing compile error in `tests/autonomous_chat_research_test.rs`).

## Goal Achievement: Success Criteria

| # | Success criterion | Verdict | Evidence |
|---|-------------------|---------|----------|
| 1 | `vox_predict_complete` / Tauri command returns a local prediction via `SelectionIntent::chat_predict()` and `vox_actor_runtime::llm`, no vendor host or SDK at the call site | MET | `chat_predict()` at `crates/vox-orchestrator/src/models/select_predict.rs:12` (with `required_param: Some("predict")` at :22, bonus at `select.rs:1727`); route built from it at `predict/route.rs:260-263`; the one call site is `llm_stream` at `predict/dispatch.rs` (`send`), no vendor hostname in `predict/`, `gui_ops/dto/predict.rs`, `vox-gui/src/commands/predict.rs` (grep empty; `e2e_tests.rs:252` asserts it). Tauri commands `predict_complete/status/feedback` registered, manifest row `contracts/gui/command-backends.v1.yaml:64`. Executed: `predict::e2e_tests::*` and `predict_egress::local_prediction_reaches_a_loopback_server_with_three_messages` pass. |
| 2 | Self-benchmark records host TTFT and assigns `local-live` / `local-turn-end` / `off`; over-budget host never gets `local-live` | MET | `predict/tier_runtime.rs:268-288` (`check`, `servable`): no valid measurement -> `Unmeasured`, `Tier::Off` -> `Off`, `LiveGhost` only at `LocalLive`; tier derived by `tier_from_measurement` against budgets (`vox-populi/src/mens/predict_tier.rs`). Executed: `tier_runtime_tests::an_over_budget_measurement_refuses_all_three_as_off`, `an_unmeasured_host_is_refused_for_every_kind_and_never_live`, `tier_trigger_tests::ten_checks_on_an_unmeasured_host_start_one_benchmark_and_not_more`; the `vox-populi` budget-policy tests were read, not run by me. Budgets and measurement exist in `contracts/reports/mens-predict-ttft-s1.v1.json` (decisions: sharing `dedicated`, live budget 280 ms, turn-end 1388 ms; hardware `apple-m5-max-macos-aarch64-metal`; `unmeasured: [cuda, cpu]`). |
| 3 | Cloud fallback off by default, egress test sees zero outbound; with it on only the redacted last turn goes, never terminal/shell history or credential prompts; test fails if either leaks | MET | `route.rs:108` reads only `VOX_PREDICT_CLOUD_FALLBACK` with default `false` (key declared `vox-llm-config/src/keys.rs:179,539`, default "false"); `evaluate_cloud_grant` (`route.rs:160-174`) is the only producer of a `CloudGrant` and denies on `live_ghost`, privacy != any, or flag off; `select_cloud_route` consumes the grant by value (:275). Local attempt is `LocalOnly` plus a reduction to predict-tagged loopback models and a loopback URL check (:297-352). Executed: `predict_egress::flag_off_sends_nothing_to_the_cloud_for_every_kind` (asserts 0 cloud requests for all three kinds), positive control `positive_control_the_same_setup_with_the_flag_on_reaches_the_cloud_once`, `the_canary_turn_never_reaches_the_wire`, `a_lan_endpoint_is_refused_as_local_...`, `the_flag_is_read_only_from_its_own_key` (legacy chat policy `always` does not enable it): all pass. |
| 4 | A newer request cancels the in-flight one on client and backend (serve `/metrics` records the cancelled stop); repeat within a turn answered from per-turn memo and prefix cache; telemetry counts and latencies only | PARTIALLY MET | Client: `vox-gui/src/commands/predict.rs` `Tracker` (:38-94), restart-safe ids (`predict/restart_tests.rs`). Backend: `SupersedeRegistry::guarded` (`predict/supersede.rs`), engine wraps `timeout(run_inner)` in `guarded` (`engine.rs:289-300`), dropping the stream closes the connection. Serve: `worker.rs:99-107` (`skip_closed`, queued request counted `cancelled`), `metrics.rs:88`. Memo: `predict/memo.rs`, gate and tier run before the memo (`engine.rs:263-268`); `predict_engine::a_repeated_request_in_the_same_turn_is_answered_from_the_memo` (1 completion request, 1 models request). Prefix cache: S1 cells record `hit_request_fraction` (e.g. `idle_hit_200` = 1.0, `hit_tokens_delta` 2560). Executed: all `predict::` lib tests (162) and `vox-ml-cli` `cancelled`/`skip_closed` tests pass. NOT shown: a supersede-driven `stop_cancelled` increment on the real server (see Gaps, G1). |
| 5 | Offline run on a frozen set reports per-kind quality for the local base; a kind with no recorded result cannot be enabled | MET (as a record-only floor) | `contracts/mens/predict-offline.v1.json` has entries for all three kinds for `Qwen/Qwen3.5-0.8B@2fc06364...`, each with report, items, prompt and caps hashes, `logic_version` 1, scorer, n, passed, echo baseline. Gate: `predict/gate.rs` -> `engine.rs:112` `production_gate`; executed `predict_recorded::every_kind_without_a_recorded_result_makes_zero_requests_through_the_production_gate`, `the_tracked_files_agree_and_the_gate_enables_exactly_the_recorded_kinds`, `a_one_byte_change_to_a_recorded_report_fails_the_conformance_check`, `the_offline_file_has_exactly_the_kinds_that_have_a_report` all pass. The UI half ("cannot be enabled in the UI") is Phase 665; the backend gate that the UI must obey exists. |

## Requirements Coverage (PRED not ticked, per instruction)

| Req | Status | Evidence |
|-----|--------|----------|
| PRED-01 | MET | SC1 evidence. MCP tool `vox_predict_complete` (`predict/tool.rs`), Tauri `predict_complete` (`vox-gui/src/commands/predict.rs`). Tauri layer not executed by me. |
| PRED-02 | MET | SC2 evidence. Local default (`route.rs`), tier from measured p95 (`tier_runtime.rs`). Only Metal measured; CUDA and CPU hosts self-benchmark on first use and stay refused (`unmeasured`) until then. |
| PRED-03 | MET | SC3 evidence; egress test is red-capable (positive control with flag on reaches the cloud once, bodies carry only the scrubbed last turn). Scrubber: `predict/context.rs` (shell fences, prompts, credentials; WR-02 fix). |
| PRED-04 | MET, with deviation | Newest-wins exists on client and backend and memo and prefix cache are evidenced; the real-server cancel counter was not observed (G1). The Tauri half is verified by reading and by SUMMARY-named tests only. |
| PRED-05 | MET | `contracts/telemetry/predict-event.v1.schema.json` `predict.event` has `additionalProperties: false` and only `kind, outcome, reason, source, tier, ttft_ms` (verified with jq); Rust row `PredictEvent` has closed enums and no string field (`predict/telemetry.rs`, `vox_telemetry::predict_events`); outcomes include `shown, accepted, dismissed`; feedback tool takes two closed enums (`status.rs` `parse_feedback`). Executed: `predict::telemetry_tests::*` pass. |
| PRED-06 | MET, quality caveat | Result recorded for all three kinds, hash-bound, gate fails closed. Recorded rates are weak and the sets are LLM-authored (G2, G3). The requirement text says "measured offline on a frozen set before any kind is shown": it is measured; it does not say the result must be good. |

## The seven specific checks

1. **Non-loopback egress with `VOX_PREDICT_CLOUD_FALLBACK` unset: cannot happen. VERIFIED by reading and execution.**
   Flag defaults false (`route.rs:108`; config key default `"false"`, `keys.rs:539`). Without it `evaluate_cloud_grant` returns `FlagOff` (`route.rs:170`) so `select_cloud_route` is unreachable (`dispatch.rs` calls it only after a grant). The local attempt cannot select a cloud model (`LocalOnly`, hard registry reduction, `route.rs:260-263,301-322`) and its base URL must satisfy `is_loopback_base_url`, which needs both the egress layer's predicate and a real URL parse with http, no userinfo and host `127.0.0.1`/`localhost`/`[::1]` (`route.rs:234-250`), so `VOX_PREDICT_LOCAL_ENDPOINT=http://lan-host` yields `NotLoopback`. The served-model check also refuses non-loopback with no request (`model_check.rs` `verify`), and the check client is no-proxy (`model_check.rs:114-120`). Executed tests above pass. Caveat: `resolve_config_bool` also consults the user config file (`vox-config/src/env_parse.rs:92-105`), so "unset" means unset in env and in the user config; that is a user opt-in path, default stays off.
2. **Unmeasured host refuses. VERIFIED.** `tier_runtime.rs:268-281` returns `Err(TierRefusal::Unmeasured)` for every kind when no valid, same-endpoint, unexpired measurement exists, and starts exactly one benchmark; test `an_unmeasured_host_is_refused_for_every_kind_and_never_live` and the engine order (gate then tier before any model call, `engine.rs:263-268`) executed green. The live smoke recorded first call `refused / tier_unmeasured` on a fresh host (SUMMARY, not re-run).
3. **Offline gate result file matches the SUMMARY claims. VERIFIED.** `predict-offline.v1.json` read directly: `next_prompt` 3/30 = 0.1 (echo 1/30 = 0.0333), `live_ghost` 2/30 = 0.0667 (echo 0/30), `reply_chips` 13/30 = 0.4333 (echo 5/30 = 0.1667); n = 30 for each and for each baseline; one shared `prompt_blake3` (`86b53c4c...`) and `caps_blake3` (`6a2bb397...`), per-kind `items_blake3` and `report_blake3`; logic_version 1; `hardware: macos-aarch64`. I could not recompute blake3 (`b3sum` is not allowed in this shell), so hash binding is verified by the executed conformance tests (`offline::conformance` over the tracked files, plus the one-byte-mutation test) rather than by an independent digest. The 664-07/08 SUMMARY numbers match the file; the SSOT doc table (`local-first-prediction-engine-ssot-2026.md:61-65`) matches too.
4. **The three prediction tools are exempt from capture sinks. VERIFIED.** `capture_exempt.rs:11-15` lists `vox_predict_complete`, `_status`, `_feedback`. Sinks gated: `agent_operations` capture (`dispatch.rs:516-519`), Ludus tool-call event args (`dispatch.rs:597` -> `Value::Null`), agent-loop trace args and result (`agent_loop.rs:683`, `:780-781`), and chat tool selection excludes them (`llm_bridge/tool_selection.rs:222`). A table-and-file canary sweep with a positive control exists (`capture_exempt_canary.rs`, header :1-5) and `e2e_tests::a_real_prediction_through_the_dispatch_leaves_no_canary_anywhere` and the capture tests passed in my 162-test run. I did not enumerate every possible sink in the repo beyond these; the sweep over all tables is the guard for that.
5. **Status surface does not overstate quality. VERIFIED, with a design caveat.** `predict/status.rs` `kind_status` returns per kind `gate_open`, `quality_floor: "record_only"` (hard-coded), and `offline {n, passed, pass_rate, echo_pass_rate, beats_echo}`; `enabled` is true for a weak kind (3/30, 2/30) because the floor is record-only. The weak numbers and the echo baseline are therefore visible, the floor label is in the same object, and the doc states it plainly (`ssot-2026.md:21-23`, :67, :157, :163: "`enabled` ... is not a quality claim"). The caveat: a consumer that reads only `enabled` sees `true` for `live_ghost` at 2/30; the protection is the doc, the extra fields and Phase 665 reading them, not the status gate itself.
6. **Supersede/cancel claim. VERIFIED honest in the docs and SUMMARYs; the success-criterion wording is the exposure.** 664-09 SUMMARY (lines 126-127, 191) states delta 0, older request ended `eos`, "does not demonstrate a supersede-driven cancel on the real server". The SSOT doc says only that prefill cannot be interrupted and the counter "can legitimately stay at zero" (`:103`), and `deferred-items.md` records it. No doc claims a demonstrated real-server supersede cancel. But ROADMAP SC4 and PRED-04 are written as if the `/metrics` cancelled stop is a result; it is not demonstrated. The only real-server `cancelled` evidence is a separate ad hoc, non-asserted 256-token check (0 to 1). The 664-09 SUMMARY intro (line 54) says the live run "exercised a real-serve supersede step", which is accurate but easy to over-read.
7. **Hygiene. VERIFIED, two minor notes.** `git diff b33ecdef9..HEAD --name-only` = 146 files; none under `mens/data`, none under `review-bundle`, none named `worktree-setup.marker`. `.vox/worktree-setup.marker` shows as untracked (`??`) in `git status`, not tracked and not in the range. Tracked `mens/data/...` files exist but pre-date the range. Added lines outside `.planning` containing the string a macOS home-path prefix: two, both negative assertions in tests (a "no home path" `contains` check), not paths. Added lines under `.planning/workstreams` containing a macOS home-path prefix: 10, almost all prose in plan/summary/research docs, including the literal worktree path in 664-RESEARCH and 664-0x-SUMMARY. Pre-existing a macOS home-path prefix strings elsewhere (reports, corpus, `.planning/intel`) are untouched by this range.

## Gaps

No BLOCKER. Items for the owner (all are explicit in `deferred-items.md` or the SUMMARYs; none were hidden):

| ID | Severity | Gap | Suggested resolution |
|----|----------|-----|----------------------|
| G1 | WARNING | SC4/PRED-04 parenthetical "serve `/metrics` records the cancelled stop" was not shown for a superseded request on the real server (delta 0; generation is one line and ends `eos` before the disconnect lands). Each link is tested (slow-drip mock closes on supersede, serve counts a cancelled generation, serve counted a real long-generation disconnect once ad hoc). | Either accept as a documented deviation (override below) or run a long-generation supersede on the Metal serve and assert delta 1. Phase 665 decision on a smaller `max_tokens` for `next_prompt` is already recorded. |
| G2 | WARNING | Recorded rates are weak for `next_prompt` (3/30, echo 1/30) and `live_ghost` (2/30, echo 0/30) and the record-only floor still opens both. `reply_chips` 13/30 vs echo 5/30. | Owner decision: add a minimum or echo-margin floor, a few-shot prompt, or a stronger model, before Phase 665 enables these kinds by default. UI must show rate with `n` and not as quality. |
| G3 | WARNING | The 120 gate items are LLM-authored (`llm-generated`, `independent_human_review` false, `human_attested_by` null). The rates are a coarse regression signal only. | A human reviews the items and a new set version is recorded; not needed for the gate to function. |
| G4 | WARNING | Measured only on Apple M5 Max / Metal; the offline gate binds by base pin and digests not chip, and `predict_eval` records `hardware` as `macos-aarch64` only. CUDA and CPU are unmeasured (S1 `unmeasured: [cuda, cpu]`). | Optional user-only S1 on the NVIDIA machine (per ROADMAP). |
| G5 | WARNING | `live_ghost` whole-request latency 747-914 ms against a 1000 ms deadline while the tier budget is TTFT-based (p95 61-77 ms vs 280 ms budget). | Phase 665 must weigh this before enabling live ghost by default. |
| G6 | WARNING | Not run by me or only run by the executor: Tauri commands (vox-gui tests, live window, remote-daemon mode), live Metal smoke, `vox ci operations-verify / command-sync / config-registry-parity / gui-catalog-parity / contracts-index`. Generated registries for the three tools were hand-mirrored. | Hosted `ssot-drift` and `ssot-autoregen` are the check; confirm they are green on the PR. |
| G7 | INFO | `Refusal::CloudDenied` is declared but never produced (a denied cloud fallback reports the local failure); `vox-gui/src/commands/predict.rs` is 481 non-blank lines against a 500 error limit; timing tests (`predict_engine::the_whole_request_runs_under_one_deadline`, several `predict_egress`) flake under heavy machine load and pass alone or with `-j 2` (all passed in my runs); hygiene a macOS home-path prefix strings in planning prose. | Track; none affects the goal. |

### Override suggestion for G1 (if the owner accepts the deviation)

```yaml
overrides:
  - must_have: "A newer prediction request cancels the in-flight one on both the client and the backend (serve /metrics records the cancelled stop)"
    reason: "Backend cancel and serve cancel counting are each proven by tests and a slow-drip server; the real-serve supersede step showed delta 0 because one-line generations finish before the disconnect lands (prefill is uninterruptible). Documented in 664-09-SUMMARY and the SSOT doc."
    accepted_by: "{owner}"
    accepted_at: "{ISO timestamp}"
```

## Human Verification Required

### 1. Real-server supersede-driven cancel (G1)

**Test:** With the Metal serve running, issue two overlapping `vox_predict_complete` calls (ids 1 then 2, same session and kind) while the first is mid-decode (long enough generation), and compare `stop_cancelled` on `/metrics` before and after.
**Expected:** older call `superseded`, `stop_cancelled` delta 1.
**Why human:** needs a running real serve and a generation long enough to be interruptible; the executor's one attempt gave delta 0.

### 2. Owner decision on the quality floor (G2, G3)

**Test:** Read the recorded rates (3/30, 2/30, 13/30 with echo baselines) and decide whether to keep the record-only floor, add a minimum, or change the prompt or model before Phase 665.
**Expected:** a recorded decision (D-664-3 successor).
**Why human:** product judgement; the data is final and honest, the threshold is not set.

## Anti-patterns

None blocking. Grep of added lines in `crates`, `contracts`, `docs`, `scripts` over `b33ecdef9..HEAD` for `TBD`, `FIXME`, `XXX`: no hits (debt-marker gate clear).

---

_Verified: 2026-12-12_
_Verifier: Claude (gsd-verifier)_
