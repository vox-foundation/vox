BASE=d039884c22e2aca76ba691672e0f9a33389be3a9

---
phase: 664-local-first-prediction-engine
plan: 08
subsystem: real-metal-offline-result-and-prediction-tools
tags: [offline-eval, recorded-result, predict-status, predict-feedback, capture-exempt, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-01 base pin and serve, 664-04 engine, 664-05 capture exemption, 664-06 tiers and telemetry, 664-07 predict-eval and the fail-closed gate"
provides:
  - "contracts/mens/predict-offline.v1.json recording a real Qwen3.5-0.8B Metal result for all three kinds, hash-bound to sets, prompts, caps, logic version and scorer"
  - "contracts/reports/predict-offline/{next_prompt,live_ghost,reply_chips}.v1.json per-item reports"
  - "gui_ops::dto::predict: PredictCompleteDto, PredictStatusDto, KindStatusDto, OfflineDto, MeasurementDto, BudgetsDto"
  - "predict::deps::PredictDeps (production() and a cfg(test) override) so the real handler runs under injected gate, sink, feedback sink and tier runtime"
  - "vox_predict_status (read-only, optional run_benchmark) and vox_predict_feedback (accepted|dismissed, calls predict::telemetry::emit_feedback)"
affects: [664-09]
requirements-completed: []
actuals:
  tokens: 22300
  tasks: 3
  commits: 3
plan_head_before: d039884c22e2aca76ba691672e0f9a33389be3a9
plan_head_after: 2d986d85b9db7b4509fad6752158fcc503716ffc
tech-stack:
  added: []
  patterns:
    - "Handler body takes an injected PredictDeps; the registered tool resolves deps::current() (production, or a serial-test override)"
    - "Status DTO has no text-capable field; endpoint is reported as a source slug, never a URL"
key-files:
  created:
    - contracts/reports/predict-offline/*.v1.json (three)
    - crates/vox-orchestrator-mcp/src/gui_ops/dto/predict.rs
    - crates/vox-orchestrator-mcp/src/predict/{deps,status,e2e_tests}.rs
    - crates/vox-orchestrator-mcp/tests/predict_recorded.rs
  modified:
    - contracts/mens/predict-offline.v1.json
    - contracts/mens/predict-prompts.v1.json
    - contracts/operations/catalog.v1.yaml
    - contracts/mcp/tool-registry.canonical.yaml
    - contracts/capability/capability-registry.yaml
    - contracts/reports/operations-catalog-inventory.v1.json
    - crates/vox-orchestrator-mcp/src/predict/{tool,tier_runtime,mod,engine}.rs
    - crates/vox-orchestrator-mcp/src/{capture_exempt_canary,dispatch_domains/chat_session,input_schemas/chat_and_memory}.rs
    - crates/vox-orchestrator-mcp/tests/{predict_engine,predict_gate,predict_telemetry,predict_core_golden}.rs
    - crates/vox-populi/src/mens/predict_offline_tests.rs
    - crates/vox-ml-cli/src/commands/mens/predict_eval_tests.rs
key-decisions:
  - "The real result is recorded exactly as measured. The gate has a record-only floor (D-664-3), so all three kinds are now enabled even though two of them pass fewer than one item in ten."
  - "Prompt wording was tuned on the dev sets for at most two rounds and then frozen; the gate sets were never read or run for tuning, and each gate run happened once."
  - "The feedback tool is the plan-06 emit_feedback caller (closes the deferred item)."
---

# Phase 664 Plan 08: Real Metal result and the status and feedback tools Summary

The Qwen3.5-0.8B base now has a recorded, hash-bound offline result on Apple M5 Max (Metal), measured through loopback `vox mens serve` and `vox mens predict-eval --record`. The numbers are poor for two of three kinds, and they are recorded as measured. The gate opens for all three because it has a record-only floor. `vox_predict_status` and `vox_predict_feedback` exist, are capture-exempt, and are proven by seven mutation proofs.

## The real numbers (one run per kind, gate sets, n = 30 each)

Scorer `predict_score v1: content-token F1 >= 0.25`. Echo baseline = repeating the last assistant message.

| Kind | Model passed | Model rate | Echo baseline | Recorded |
|---|---|---|---|---|
| next_prompt | 3/30 | 0.100 | 1/30 (0.033) | 2026-12-12T11:18:27Z |
| live_ghost | 2/30 | 0.067 | 0/30 (0.000) | 2026-12-12T11:18:40Z |
| reply_chips | 13/30 | 0.433 | 5/30 (0.167) | 2026-12-12T11:18:58Z |

Entry fields: `hardware` `macos-aarch64` (the entry only stores os-arch; the chip is `apple-m5-max-macos-aarch64-metal` per the plan-01 receipt), `build` `vox-ml-cli 0.6.0` (git `91f773e5a`), base pin `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17`, plugin `mens-candle-metal` (sha3-256 `1a178513...23f0f3`). Serve: loopback `127.0.0.1:18436`, pid 84523, started and stopped by pid (Bash task `bfpz1l4ii`). Host load average at the three gate runs was 62, 88 and 98 (unrelated processes; the run is not latency-sensitive, only the scoring is recorded here).

Exact commands (one per kind, no reruns), from the worktree root:

```text
target/release/vox-ml-cli mens predict-eval --kind <kind> --set gate --record \
  --endpoint http://127.0.0.1:18436 --model-dir <hf snapshot 2fc06364...> \
  --report-out contracts/reports/predict-offline/<kind>.v1.json
```

Reading the numbers honestly: `live_ghost` at 2/30 is 28 failures, 6 of them "empty filtered prediction" (the filter removed an echo of the draft). The base model mostly repeats the draft or produces text with almost no word overlap with the reference. `next_prompt` at 3/30 is similar: the model writes plausible user turns that share few content words with the single reference. The F1 scorer against one reference is a harsh measure for open-ended text, so these low rates do not by themselves say the output is useless. They also do not say it is good. The recorded floor means the gate cannot tell the difference.

## Prompt tuning log (dev sets only; gate sets never read for tuning)

| Round | Change | Dev pass next_prompt / live_ghost / reply_chips |
|---|---|---|
| 0 (plan 07 prompts) | original wording | 0/10, 1/10, 6/10 |
| 1 | system: "The person is the user, never the assistant"; next_prompt "send back to the assistant, in the person's own voice"; live_ghost "Do not repeat the draft"; reply_chips "three different short replies, one per line" | 0/10, 1/10, 6/10 |
| 2 (last, frozen) | next_prompt "Ask for the one concrete next thing, using words from the assistant's message"; live_ghost "Begin with the very next word; never begin with words that are already written" | 0/10, 1/10, 6/10 |

Two rounds changed nothing in the dev pass counts. The prompts were frozen after round 2 regardless, as planned, and committed (`91f773e5a`) before the gate runs. Wording is excluded from the behavior pin, so `LOGIC_VERSION` was not bumped; the move-safety golden constants in `tests/predict_core_golden.rs` were updated to the frozen wording, layout unchanged.

## Commits

1. `91f773e5a` chore: freeze prompts (round 2) and the matching golden constants
2. `56b59db5b` feat (Task 1, tracer): record the real result; the three reports, the offline file, `tests/predict_recorded.rs`, tests made independent of the previously-empty file
3. `2d986d85b` feat (Tasks 2 and 3 together): DTO, deps, status, feedback, registrations, e2e tests
4. docs commit (this summary, STATE, ROADMAP, deferred-items); the frontmatter commits count (3) is measured before it

## Tests

- `vox-populi --features mens predict_offline predict_core`: 35 passed.
- `vox-ml-cli --features gpu predict_eval`: 15 passed (after making `temp_root` start from an explicit empty offline file).
- `vox-orchestrator-mcp` integration (`predict_engine`, `predict_telemetry`, `predict_gate`, `predict_recorded`, `predict_core_golden`): 42 passed (1 flaky pass, `predict_engine::the_whole_request_runs_under_one_deadline`, a known load-sensitive timing test).
- `vox-orchestrator-mcp --lib predict registry input_schemas capture_exempt advertised`: 181 passed (1 slow). `--lib predict` alone: 138 passed, including 19 new e2e tests, the byte-exact envelope golden, status and feedback tests, the closed-schema and routing test, and a no-parking test.

## Mutation proofs (each: presence marker count 1 before, 0 after restore; restore verified by `grep -rl MUTATION-MARKER crates contracts` empty)

Task 1:
1. Conformance skips the report digest comparison: `a_one_byte_change_to_a_recorded_report_fails_the_conformance_check` fails.

Task 2:
2. `predict_complete_with` ignores the gate hook: `a_kind_the_gate_does_not_enable_is_refused_with_a_gate_reason_and_no_request` and the registered-tool closed-gate test fail.
3. The dispatch capture exemption check (`dispatch.rs`) removed: `a_real_prediction_through_the_dispatch_leaves_no_canary_anywhere` (canary leaked into `agent_operations`) and the status/feedback capture test fail.
4. The DTO serializes `chips` for non-chip kinds: `the_envelope_carries_exactly_one_of_text_or_chips` and `the_envelope_bytes_are_those_of_the_original_handler` fail.

Task 3:
5. `enabled` forced true: the status tests (`status_reports_tier_...`, the unmeasured status test) fail.
6. Feedback accepts `shown`: `feedback_rejects_shown_unknown_kinds_and_extra_properties_before_emitting` fails.
7. A `text` field added to `KindStatusDto`: `status_reports_tier_...` (no text keys) fails.
8. `run_benchmark` absent also starts a benchmark: `run_benchmark_starts_one_benchmark_once_and_an_absent_flag_never_does` fails.
9. `additionalProperties:false` dropped from the feedback schema: `both_new_tools_are_routed_and_have_closed_schemas_without_a_cloud_property` fails.
10. `vox_predict_status` replaced in `CAPTURE_EXEMPT_TOOLS`: `status_and_feedback_leave_no_operation_row_and_no_canary_anywhere` fails.
11. Endpoint URL reported instead of the source slug: `status_reports_tier_..._verdict_source_...` fails.

(Mutation 10 first tried deleting the array element, which is a compile error on the fixed-size array, so it was redone by renaming the entry. `git diff --numstat` on `dispatch.rs` and `capture_exempt.rs` against HEAD is empty.)

## Deviations from Plan

**1. [Rule 3 - Blocking] Tracked-file-dependent tests rewritten.** Six tests asserted the offline file was empty (`predict_offline_tests`, `predict_gate`, `predict_engine`, `predict_telemetry`, `engine.rs` unit test, `predict_eval_tests`). They now hold for any content (enabled iff recorded) or use an injected closed gate. Commit `56b59db5b`.

**2. [Rule 1 - Bug avoidance] Old `the_registered_tool_refuses_while_the_hooks_are_closed` moved.** With a recorded file, production deps would hit the real global tier runtime (and could start a benchmark writing to the live user data dir). It was rewritten in `e2e_tests.rs` over an injected closed gate and a temp-dir runtime.

**3. Tasks 2 and 3 are one commit.** `status.rs`, `tool.rs`, `mod.rs` and the e2e test file are entangled; an intermediate Task 2 commit would not have had green tests.

**4. `tests were written alongside the code`.** No separate red run was recorded for Tasks 2 and 3; red evidence is the mutation proofs. The envelope golden was captured and passed on the unchanged original handler before the refactor (`golden-before.log`).

**5. Generated registries hand-mirrored.** `catalog.v1.yaml`, `tool-registry.canonical.yaml`, `capability-registry.yaml` and the inventory counts (`catalog_operations` 1458, `mcp_only_operations` 384, `mcp_tool_count` 433) were edited by hand because the installed `vox` binary is stale for the generator; `ssot-autoregen` regenerates the generated docs on the PR.

## Known limits (stated, not hidden)

- The gate sets are 30 items each and LLM-authored with no independent human review (`independent_human_review` false). A pass rate on them is a coarse regression signal, not a human-validated quality claim.
- CUDA and CPU are unmeasured; only Apple M5 Max Metal is recorded. The gate's host binding is by base pin and digests, not by chip.
- Record-only floor (D-664-3): a result of 2/30 enables a kind just as 30/30 would. The echo baseline is recorded beside it, and `live_ghost`'s echo baseline (0/30) is a weak comparison by construction.
- The wire model name the engine sends is `predict/qwen3.5-0.8b`; the real serve ignores the model name (both it and `qwen3.5-0.8b` work), so nothing exercised the prefix against a strict server.
- The plan-05 note about the supersede client half keeping ids monotonic was not changed by this plan.
- Pre-existing: `tests/autonomous_chat_research_test.rs` does not compile; `benchmark::tests::the_drafts_pass_the_draft_scrub_unchanged` is slow.

## Owner decisions

1. Whether a record-only floor is acceptable now that real numbers exist (two kinds below 0.11). Recommendation: keep it for the alpha but surface the rate in `vox_predict_status` (done) and decide a minimum before default-on in plan 09 or later; options are a minimum-rate floor or an echo-margin floor.
2. Whether to commission an independent human review of the 120 gate items before anyone treats these rates as meaningful.
3. Whether to try a stronger local model or a few-shot prompt for `next_prompt` and `live_ghost`; that is a new prompt version and a new recorded result, not an edit.

## Threat Flags

None. The two new tools are in-process MCP tools with closed schemas, no network surface of their own, and no prediction text in their results or capture rows.

## Self-Check: PASSED
