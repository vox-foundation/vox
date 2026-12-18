`$BASE` = `0cbbcb4cb94f98e0fc6100dec62b4cb1abfd5f0a`

---
phase: 664-local-first-prediction-engine
plan: 04
subsystem: prediction-engine-and-capture-exemption
tags: [capture-exemption, canary, predict-complete, memo, output-filter, model-identity, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-02 predict candidate and chat_predict selector; 664-03 privacy core (route, context, messages, dispatch)"
provides:
  - "capture_exempt: CAPTURE_EXEMPT_TOOLS, is_exempt, mcp_args_for_storage, trace_value, and the canary sweep (with positive control)"
  - "predict::engine: run, EngineDeps, PredictRequest, PredictOutcome, Refusal (17 slugs), production_gate/production_tier (closed)"
  - "predict::tool: the vox_predict_complete handler (closed schema, no cloud switch in the arguments)"
  - "predict::candidate: local_registry, registry_for (flag off means a registry with no cloud model)"
  - "predict::memo, predict::filter, predict::model_check, dispatch::LineCollector and DispatchRequest::skip_local"
affects: [664-05, 664-06, 664-07]
requirements-completed: []
actuals:
  tokens: 61000
  tasks: 3
  commits: 3
plan_head_before: 0cbbcb4cb94f98e0fc6100dec62b4cb1abfd5f0a
plan_head_after: c9c3caf4126c2a6e4fbfb05e8685f7d843e9b761
tech-stack:
  added: []
  patterns:
    - "Exemption before registration: the tool is not registered anywhere until every capture path already skips it"
    - "Closed hooks: the production gate and tier refuse, so the registered tool cannot send anything until plans 06 and 07 open them"
    - "Identity before traffic: the endpoint's own model list must contain the pinned served name before a request is built"
key-files:
  created:
    - crates/vox-orchestrator-mcp/src/capture_exempt.rs
    - crates/vox-orchestrator-mcp/src/capture_exempt_canary.rs
    - crates/vox-orchestrator-mcp/src/predict/candidate.rs
    - crates/vox-orchestrator-mcp/src/predict/engine.rs
    - crates/vox-orchestrator-mcp/src/predict/filter.rs
    - crates/vox-orchestrator-mcp/src/predict/memo.rs
    - crates/vox-orchestrator-mcp/src/predict/model_check.rs
    - crates/vox-orchestrator-mcp/src/predict/supersede.rs
    - crates/vox-orchestrator-mcp/src/predict/tool.rs
    - crates/vox-orchestrator-mcp/tests/predict_engine.rs
  modified:
    - crates/vox-orchestrator-mcp/src/dispatch.rs
    - crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs
    - crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs
    - crates/vox-orchestrator-mcp/src/predict/dispatch.rs
    - crates/vox-orchestrator-mcp/src/predict/mod.rs
    - crates/vox-orchestrator-mcp/src/dispatch_domains/chat_session.rs
    - crates/vox-orchestrator-mcp/src/input_schemas/chat_and_memory.rs
    - crates/vox-orchestrator-mcp/src/lib.rs
    - crates/vox-orchestrator-mcp/tests/predict_egress.rs
    - crates/vox-orchestrator-mcp/tests/fixtures/dev-advertised-tools.default-features.txt
    - contracts/operations/catalog.v1.yaml
    - contracts/mcp/tool-registry.canonical.yaml
    - contracts/capability/capability-registry.yaml
    - contracts/reports/operations-catalog-inventory.v1.json
key-decisions:
  - "The three prediction tools (vox_predict_complete, vox_predict_status, vox_predict_feedback) are exempt from every generic capture path and from chat tool selection, by canonical name"
  - "The engine verifies the served model on a loopback endpoint before any request; a mismatch never falls through to cloud, an unreadable listing only skips the local attempt"
  - "A denied cloud fallback reports the local failure as the refusal; the cloud_denied slug exists but is never produced"
---

# Phase 664 Plan 04: Capture exemption and the prediction engine Summary

Prediction arguments and results are kept out of every persistence path, proven by a database-and-trace-file canary sweep that has a positive control; only then is `vox_predict_complete` registered, behind two fail-closed hooks, with a per-turn memo, single-line stop, secret-free output filters and a served-model identity check.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `a0b7841c2` | `capture_exempt.rs`, canary sweep with control, edits in `dispatch.rs`, `agent_loop.rs`, `tool_selection.rs` |
| 2 | `f8ffbb47e` | `engine.rs`, `candidate.rs`, `tool.rs`, schema, catalog row and mirrored registries, fixture, `tests/predict_engine.rs`, registered-tool canary |
| 3 | `c9c3caf41` | memo, `LineCollector`, `skip_local`, `filter.rs`, `model_check.rs`, engine wiring, wire tests |

`commits:` is measured (`git rev-list --count $BASE..HEAD` = 3). The commits sit on `feat/v117-harness-gates`, the branch the orchestrator chose for this phase (same as plans 01-03); it is not an `agent-*` branch.

## Persistence paths audited

| Path | Where | Decision |
| ---- | ----- | -------- |
| `agent_operations` (operation capture) | `dispatch.rs`, flag `operations_capture_enabled` | exempt: the capture flag is ANDed with `!is_exempt(name)` |
| Ludus event args | `dispatch.rs`, `prepare_mcp_tool_args_for_storage` into `agent_events` | exempt: arguments stored as `Null` for exempt tools |
| Agent-loop trace `tool_call` / `tool_result` | `agent_loop.rs` `emit_trace_event` into `agent_session_events` | exempt: fixed marker `{"private_to_prediction":true}` in place of arguments and result; the large-text store is skipped |
| `chat_hops.jsonl` | `chat_hop` | kept: records name and ids only |
| HarnessUsage | usage accounting | kept: tool kind only |
| Receipt ledger | receipts | kept: hash only, no content |
| `vox_mcp::trace` log line | dispatch trace | kept: tool name only |
| Chat tool selection | `tool_selection.rs` `admissible` | exempt tools are never admissible, so the chat model is never offered them |

The agent-loop end-to-end test ran: a wiremock voxlocal model scripts a tool call to `vox_predict_complete`, the canary stays out of `agent_session_events`, and the control call (an ordinary tool with the same canary) is found there.

## Tests

- Lib: 3 `capture_exempt` unit tests, 3 canary tests (database tables plus the dogfood trace directory; one for the generic dispatch path with control tool `vox_chat_stream_cancel`, one for the agent loop, one for the registered prediction tool), 1 tool-selection test, plus inline unit tests in `predict::{engine,tool,candidate,filter,memo,model_check,dispatch}` (filter 13, tool 7, engine 5, memo 4, model_check 4, line collector 4, candidate 3).
- `tests/predict_engine.rs`: 17 wiremock tests (hooks closed and open, draft required, privacy refusals, stronger-untagged-local never selected, whole-request deadline, memo, key fields, empty/secret not cached, TTL on an injected clock, prefix stability on the wire, stop rule, served-model match / mismatch / unreadable / cached).
- `tests/predict_egress.rs`: 16 existing plus 4 new in `engine_cloud` (mismatch never reaches cloud; unverified local with a grant reaches cloud once and local zero; unverified with no grant sends nothing; confirmed local never touches cloud).
- Final runs: `predict::` lib plus `predict_engine` plus `predict_egress` = 108 passed, 0 retries; the broad regression filter (registry, capture_exempt, schema, wiring, handles, tool_selection, trace_log, chat_session, dispatch) = 221 run, 220 passed and one timing flake fixed afterwards (see Deviations); both prediction binaries 35 of 35 after the fix.
- Task 2 broad run: 162 passed; Task 1 combined run: 30 passed.
- Red evidence: Task 1 canary test failed with `exempt canary leaked into [table:agent_events, table:agent_operations]` while its control assertion passed; Task 2 `cargo check --test predict_engine` failed with 7 unresolved-import errors before wiring.

## Mutation proofs

All with a presence check (marker count 1 while applied), byte-identical restore verified by `shasum` against backups, marker count 0 at every commit.

Task 1 (tests: canary, trace, tool selection):
1. `is_exempt` returns false: all 6 tests failed, canary leaks reported.
2. Dispatch capture flag without the exemption: canary test leaked into `agent_operations` and `agent_events`; loop test leaked as well.
3. Ludus args stored raw: canary test leaked into `agent_events`.
4. `trace_value` passes arguments through: `trace_value_is_a_fixed_marker...` failed and the loop test leaked into `agent_session_events`.
5. `admissible` without the exemption: `prediction_tools_are_never_admissible_nor_offered_to_the_chat_model` failed.
6. Sweep skips `agent_operations`: canary test failed with "the sweep is blind: control canary not found".

Proofs 2-5 were applied together in one run and attributed by assertion text (see Deviations); proofs 1 and 6 ran alone.

Task 2: (1) `production_gate` returns `Ok(())`: production-hooks tests failed (engine unit, `predict_engine`, registered-tool refusal); (2) `deny_unknown_fields` removed: `unknown_properties_are_rejected_and_named...` failed; (3) `registry_for` always uses the server registry: `with_the_flag_off_the_server_registry_is_never_used` failed; (4) exemption removed from the dispatch capture flag: the three canary tests, including the registered-tool one, failed. These four ran in one batch (8 failures, attributed by test name).

Task 3, each in its own run:
1. Memo lookup removed: `a_repeated_request...`, `every_part_of_the_memo_key_matters`, `a_memo_entry_expires...` failed.
2. Draft dropped from `MemoKey`: `every_part_of_the_memo_key_matters`, the prefix-stability test and the listing-cache test failed.
3. Newline stop removed: two `LineCollector` unit tests failed. The wire-level stop test did not fail, because the mock delivers one SSE piece and the filter also cuts at the first line; the `LineCollector` unit tests carry this proof.
4. `contains_secret` removed in `filter_next_prompt`: its unit test and `empty_and_filtered_out_outcomes_are_never_stored` failed.
5. `Empty` stored in the memo: `empty_and_filtered_out_outcomes_are_never_stored` failed.
6. Served-model check skipped: 9 failures, including mismatch, unreadable and both cloud-route tests.
7. `verify` accepts any listed model: `the_listing_must_contain_the_exact_served_name`, the wire mismatch test and the cloud mismatch test failed.
8. Check cache removed: listing-cache, mismatch and memo-TTL tests failed.
9. Mismatch falls through to cloud: wire mismatch test and `a_mismatch_never_falls_through_to_the_cloud` failed.

## Deviations from Plan

**1. [Rule 3 - Blocking] Mirrored registries by hand.** The installed `vox` binary (build 7286) is older than the worktree (7403) and refuses `vox ci operations-sync`; the catalog row, canonical registry, capability registry, advertised-tools fixture and inventory counts were edited by hand (the plan's allowed fallback). Not marked `@generated-hash`; `ssot-autoregen` can regenerate and will show any drift.

**2. [Rule 1 - Bug] Exposure `public`, not `operator`.** The registry build rejects `operator` exposure for a `read_only` tool, so the catalog row and canonical row use `public` (still not http-read eligible, `requires: []`).

**3. [Rule 3 - Blocking] Advertised-tools fixture carried five stale lines.** The snapshot test failed in this worktree because `vox_local_model_{down,pull,status,swap,up}` were registered upstream but missing from the fixture; they were added with `vox_predict_complete` (sorted).

**4. [Rule 1 - Bug] Engine futures were not `Send`.** The hook type aliases and the clock lacked `Send + Sync`, so the handler future could not be boxed; added.

**5. [Rule 1 - Bug] Cold-start flakes.** First attempts failed intermittently because a cold process blocks on startup work longer than the one-second ghost budget. The model check now uses one lazily built plain-http client without TLS root loading; tests that are not about timing use a 10 or 30 second budget, and the deadline test now compares against a 4 second server delay with a 3 second bound.

**6. Process.** Tests were written alongside implementation for the pure modules (`filter`, `memo`, `model_check`, `LineCollector`, engine and tool inline tests), so there is no separate red run for those; their guards are covered by the mutation proofs above. Task 1 mutation proofs 2-5 and Task 2's four proofs were batched.

**7. Branch.** Commits are on `feat/v117-harness-gates`, not an `agent-*` branch (orchestrator's choice, same as plans 01-03).

## Known gaps

- `Refusal::CloudDenied` exists with a slug but is never produced: a denied cloud fallback reports the local failure (plan 03 note). A granted cloud attempt that fails is also reported as `local_failed`.
- `production_gate` and `production_tier` are closed on purpose; the registered tool refuses every request until plans 06 and 07 supply the offline result and the measured tier. `SupersedeRegistry` is an empty placeholder for plan 05.
- `vox ci operations-sync`, `vox ci command-sync`, `vox ci config-registry-parity` and the generated MCP tool docs were not regenerated (installed `vox` stale); CI's `ssot-autoregen` owns that.

## Self-Check: PASSED

Commits `a0b7841c2`, `f8ffbb47e` and `c9c3caf41` are on the branch; the files listed above exist; `grep -rl MUTATION-MARKER crates` prints nothing; no `Cargo.toml` changed; `filter.rs` has no `regex`; the five size-limited files are 246 (filter), 160 (memo), 220 (model_check), 220 (dispatch) and 403 (engine) non-blank lines.
