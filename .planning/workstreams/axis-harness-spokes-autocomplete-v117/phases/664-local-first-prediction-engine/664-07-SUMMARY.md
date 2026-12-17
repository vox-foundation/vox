BASE=50bf71531651f5a090d44e0f5b023baa4093bfc1

---
phase: 664-local-first-prediction-engine
plan: 07
subsystem: offline-prediction-evaluation-and-gate
tags: [offline-eval, frozen-sets, fail-closed-gate, shared-prompt-core, mutation-proof]
status: complete
requires:
  - phase: 664-local-first-prediction-engine
    provides: "664-01 base pin and serve, 664-03 route and model check, 664-04 engine and gate hook, 664-06 tiers"
provides:
  - "vox_populi::mens::predict_core: Kind, build_messages, filters, caps digest, LOGIC_VERSION, prompts digest (one copy shared by engine and evaluation)"
  - "vox_populi::mens::predict_score: SCORER_ID, F1_PASS, score_item, echo_passed"
  - "vox_populi::mens::predict_set: SetFile, validate_set, validate_pair, hygiene_violation"
  - "vox_populi::mens::predict_offline: OfflineFile, kind_enabled, kind_enabled_from_text, embedded, conformance, upsert_entry"
  - "predict::gate (engine_refusal, gate_with, production) and engine::production_gate delegating to it"
  - "vox mens predict-eval (run, score, optionally record)"
  - "contracts/mens: predict-prompts.v1.json, predict-offline.v1.json (empty), predict-suites/ six frozen sets"
affects: [664-08, 664-09]
requirements-completed: []
actuals:
  tokens: 55800
  tasks: 3
  commits: 4
plan_head_before: 50bf71531651f5a090d44e0f5b023baa4093bfc1
plan_head_after: 6233d57ae47d2f0cbef7ad0b8fc64da3212c43bc
tech-stack:
  added: []
  patterns:
    - "One prompt/cap/filter core in vox-populi, golden-tested before the engine delegates to it"
    - "Recorded result bound by digest to set, prompt, caps, logic version and scorer; any mismatch refuses"
    - "Record-only floor: the gate checks freshness and self-consistency, never a minimum score"
key-files:
  created:
    - contracts/mens/predict-prompts.v1.json
    - contracts/mens/predict-offline.v1.json
    - contracts/mens/predict-suites/*.v1.json (six)
    - crates/vox-populi/src/mens/predict_core.rs
    - crates/vox-populi/src/mens/predict_score.rs
    - crates/vox-populi/src/mens/predict_set.rs
    - crates/vox-populi/src/mens/predict_offline.rs
    - crates/vox-ml-cli/src/commands/mens/predict_eval.rs
    - crates/vox-orchestrator-mcp/src/predict/gate.rs
    - crates/vox-orchestrator-mcp/tests/predict_core_golden.rs
    - crates/vox-orchestrator-mcp/tests/predict_gate.rs
    - crates/vox-orchestrator-mcp/tests/predict_sets.rs
  modified:
    - crates/vox-orchestrator-mcp/src/predict/{messages,filter,mod,engine}.rs
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-ml-cli/src/commands/mens/{mod.rs,populi/dispatch.rs,populi/mens_tail_subcommands.rs}
    - contracts/index.yaml, contracts/operations/catalog.v1.yaml, contracts/cli/command-registry.yaml, contracts/capability/capability-registry.yaml, contracts/reports/operations-catalog-inventory.v1.json
    - docs/src/reference/cli.md
key-decisions:
  - "The gate has no quality floor: a kind opens on a fresh, self-consistent recorded result whatever its pass rate; the number and an echo baseline are recorded for readers (D-664-3)."
  - "The committed offline file is empty, so the production gate refuses every kind with NoOfflineResult until plan 08 records a real result. No number is fabricated anywhere."
  - "Output filters in the shared core carry no secret check; the MCP wrappers add vox_redact::contains_secret, so vox-populi gains no dependency."
  - "Filters and prompts are pinned by a behavior digest tied to LOGIC_VERSION: a behavior change without a bump fails a test."
---

# Phase 664 Plan 07: Offline evaluation, frozen sets and the fail-closed gate Summary

One prompt, one set of caps and one set of filters now serve both the engine and the offline evaluation; six frozen synthetic sets exist; `vox mens predict-eval` runs a set against a loopback model and can record a hash-bound result; and the engine's production gate reads the embedded result file, which is empty, so every kind stays refused.

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | e1e843ee6 | Shared core, scorer, offline gate, MCP delegation with move-safety goldens |
| 2 | 0fb241ea8 | Set validators and the six authored sets, echo-baseline lint |
| 3 | b7822b470 | `vox mens predict-eval`, registration, production gate over the embedded file |
| fix | 6233d57ae | Test fixture without a literal user-directory string (house rule) |

`commits: 4` is measured with `git rev-list --count 50bf71531651f5a090d44e0f5b023baa4093bfc1..HEAD` before this SUMMARY commit. The plan-commit ledger file under the git dir could not be created (the shell refused `mkdir`), so the base was taken from the saved `plan07-base` value, which equals the parent of the first task commit (verified with `git rev-parse e1e843ee6^`).

## What changed

- **Shared core (`predict_core`)**: prompt text moved to `contracts/mens/predict-prompts.v1.json`; per-kind caps, `build_messages` and the three filters live once. The MCP `messages.rs` and `filter.rs` became thin wrappers. Goldens in `tests/predict_core_golden.rs` were recorded green on the unchanged plan 03/04 code before the move and are green after it.
- **Scorer (`predict_score`)**: `predict_score v1: content-token F1 >= 0.25`, pre-registered, id bound into every result. Exactly 0.25 passes (boundary test), 2/9 fails.
- **Gate (`predict_offline`)**: `kind_enabled` is total; refusals `NoOfflineResult, Unreadable, NoBasePin, NoKindEntry, StaleSet, StalePrompt, StaleCaps, StaleLogic, StaleScorer, Malformed`. `predict::gate` maps them onto the engine's three (`NoOfflineResult`, `Unreadable`, `Stale`).
- **Sets (`predict_set`)**: schema `vox_predict_set_v1`, strict parse, `validate_set` / `validate_pair`; six files under `contracts/mens/predict-suites/` (dev 10 items = 2 per group, gate 30 items = 6 per group, five groups).
- **Command**: `vox mens predict-eval` (see Exact flags).
- **Production gate**: `engine::production_gate` delegates to `gate::production` over `embedded()`; the committed `predict-offline.v1.json` is `{"schema":"vox_predict_offline_v1","entries":{}}`.

## Provenance and review

**No independent human review took place.** The six frozen sets are synthetic: every item was authored by the executing model (`claude-sonnet-5-5`) in this session, invented, generic and short, with no model called to produce pairs and no real names, hosts, keys or paths. Each file carries `authorship: llm-generated`, `independent_human_review: false` and `human_attested_by: null`, and `validate_set` rejects any committed set that claims otherwise (an agent never sets an attestation). The only checks applied were a mechanical lint (schema, spread, lengths, draft rules, hygiene for URLs, e-mail shapes, home paths, private addresses, PEM headers and token shapes, reference-not-contained-in-context, dev/gate disjointness) plus the author's own self-checklist, and the engine's scrubber and secret check leave every context and draft unchanged. D-664-2 says "reviewed"; that has not happened and this summary does not claim it. See "Owner decisions needed".

Echo baselines (last message echoed as the prediction, scored by the same rule; limits 0.35 gate, 0.40 dev):

| Set | Echo pass rate |
| --- | --- |
| next_prompt gate | 0.033 |
| next_prompt dev | 0.100 |
| live_ghost gate | 0.000 |
| live_ghost dev | 0.000 |
| reply_chips gate | 0.167 |
| reply_chips dev | 0.200 |

All six are within their limits; no limit was changed and no item was revised after measuring.

## Exact predict-eval flags

`vox mens predict-eval --kind <next_prompt|live_ghost|reply_chips> --set <dev|gate> --endpoint <loopback http url> --model-dir <models--Org--Repo/snapshots/<rev> dir> [--report-out <path>] [--record] [--repo-root <dir>]`

- `--record` is accepted for the gate set only; with the dev set it is refused before any request.
- The pin is derived from `--model-dir` and must equal `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17`; the endpoint must list `qwen3.5-0.8b`.
- Requests use temperature 0, `max_tokens` = the kind's cap, a 60 s timeout, and `telemetry_skip_interaction`. A failed request aborts the run with no report and no record.
- The prompts file and the set file read from `--repo-root` (default the current directory) must equal the copies compiled into the binary; otherwise rebuild first.
- Recording writes the report to `contracts/reports/predict-offline/<kind>.gate.v1.json` (or a plain relative `--report-out`) and upserts one entry in `contracts/mens/predict-offline.v1.json`, leaving every other pin and kind untouched.

## Tests

| Target | Command | Result |
| ------ | ------- | ------ |
| vox-populi | `cargo nextest run -p vox-populi --features mens predict_set predict_core predict_score predict_offline` | 66 passed |
| vox-ml-cli | `cargo nextest run -p vox-ml-cli --features gpu predict_eval` | 15 passed (zero tests run without `--features gpu`) |
| vox-orchestrator-mcp (new binaries) | `--test predict_core_golden --test predict_gate --test predict_sets` | 17 passed (4 golden, 5 gate, 8 sets) |
| vox-orchestrator-mcp (plans 03-06 regression) | `--lib --test predict_engine ... predict` | 120 passed |

Red evidence: the move-safety goldens were run on the unchanged code first (4/4 green) and again after the move. The behavior-pin test was run red with a placeholder digest, then pinned. For most other modules the tests were written alongside the code, so red evidence is the mutation proofs below; the file-driven set tests could not be red-before-files because the sets were authored before the first run of the validators (stated honestly under Deviations).

## Mutation proofs

Each mutation inserted exactly one `MUTATION-MARKER`, was run against the named test, and was restored byte-identical (shasum equal, marker count 0 afterwards, checked for every run).

Task 1 (12 runs): skip set-digest compare: `each_stale_input_is_its_own_refusal`, `a_set_digest_of_another_kind_is_stale`; skip prompt compare, skip caps compare, skip logic compare, skip scorer compare: `each_stale_input_is_its_own_refusal`; pin fallback to the first entry: `an_entry_for_another_model_never_enables_the_pinned_one`; parse failure returns Ok: `text_that_does_not_parse_or_has_the_wrong_schema_is_unreadable`, `the_gate_is_total_over_truncated_and_pseudo_random_input`; add a quality floor: `the_floor_is_record_only_a_zero_pass_rate_against_a_perfect_echo_is_still_enabled`; `F1_PASS` 0.25 to 0.3: `the_boundary_one_quarter_precision_and_recall_is_exactly_0_25_and_passes`, `the_scorer_id_is_pre_registered_verbatim`; GHOST_CAP 120 to 110 without a bump: `behavior_pin_a_behavior_change_must_come_with_a_logic_version_bump` plus three cap tests; behavior change (smart quotes) without a bump: the behavior pin alone fails. Removing the draft-equality rule in `filter_ghost` initially passed all 21 tests (a real gap: the echo strip hid it); I added `" hello"` cases to the unit test and the MCP golden, and the re-run mutation now fails `ghost_returns_none_for_empty_or_the_draft_itself`.

Task 2 (6 runs): skip the independent-review check and skip the attestation check: `a_set_can_claim_neither_an_independent_review_nor_a_human_attestation`; skip the `@` hygiene check: `text_with_a_url_email_home_path_private_address_pem_header_or_token_shape_is_rejected`; skip the per-group spread: `the_gate_set_is_thirty_items_six_per_group_and_the_dev_set_ten_two_per_group`; skip the shared-context rule: `dev_and_gate_sets_share_no_id_and_no_context_and_the_same_group_vocabulary`; skip reference-in-context: `a_reference_equal_to_or_contained_in_its_context_is_rejected`.

Task 3 (9 runs): production gate returns Ok: `the_production_gate_refuses_every_kind_over_the_committed_file_with_zero_requests`; drop the record-with-dev refusal: `record_with_the_dev_set_is_refused_before_any_request`; drop the pin check: `a_model_dir_that_is_not_a_snapshot_or_not_the_pinned_base_is_refused`; drop the embedded-set compare: `a_set_or_prompts_file_that_differs_from_the_embedded_one_is_refused_before_any_request`; drop the served-model check: `an_endpoint_that_does_not_serve_the_pinned_model_is_refused`; skip the conformance set digest and the report digest: `a_tampered_copy_is_refused_by_the_gate_and_by_the_conformance_check`. The first loopback mutation (`check_loopback` removed) was NOT caught: the test only asserted the URL appeared in the error, which a connection failure also contains (and it took 106 s trying to reach 10.0.0.1). I tightened the test to require `refusing endpoint ... host is not loopback`, and the re-run mutation now fails `a_non_loopback_endpoint_is_refused_before_any_request`.

After all runs: no `MUTATION-MARKER` under `crates/`, `contracts/` or `docs/`.

## Deviations from Plan

1. **[Rule 1 - test gap] Two guards survived their first mutation** (draft-equality in `filter_ghost`; loopback refusal in `predict-eval`). Tests were strengthened as described above and the mutations re-run to a failing test.
2. **Tests written with or after code** for most modules rather than strictly first; red evidence is the golden run on unchanged code, the pin placeholder run and the mutation proofs. The file-driven set tests were not run before the files existed.
3. **New sibling test files** (`*_tests.rs` via `#[path]`, plus `tests/predict_core_golden.rs`, `predict_gate.rs`, `predict_sets.rs`) instead of growing the 1066-line `predict_engine.rs`.
4. **`--repo-root` flag added** to `predict-eval` (not in the plan) so a run from another directory can find the set and prompts files.
5. **Valid-result test for the production path is built by hand** in the MCP crate from `embedded().inputs`; the MCP crate has no edge to the CLI crate, so it cannot call the recording path. The CLI tests prove the recording path against a fake server and feed its output to `kind_enabled` over the embedded inputs.
6. **`predict_sets` scrubber test split into six tests**: `scrub_turn` resolves configured secrets on every call (about 1 s each, 160 s serially under load), so one test per set lets nextest parallelise them.
7. **`echo_passed` lives in `predict_score.rs`; `embedded` and `conformance` live in `predict_offline.rs`**; `KindStatus` carries the recorded numbers; `GateRefusal` mapping choices (NoBasePin and NoKindEntry map to `NoOfflineResult`, Malformed to `Unreadable`) are mine.
8. Plan-commit ledger file not created (see Commits).

## Known Stubs

None. `contracts/mens/predict-offline.v1.json` is intentionally empty (not a stub of a feature): recording a real result is plan 08.

## Threat Flags

None. No new network endpoint, auth path or schema change at a trust boundary. `predict-eval` reaches only a loopback endpoint (refused otherwise) and writes only a report path and the tracked result file.

T-664-26 limit: the gate proves a recorded result is fresh and self-consistent against this build's embedded inputs; it cannot prove the result was measured on an honest run. Anyone who can commit the result file can write an entry that parses, and the conformance check only catches digests that do not match the files in the tree. The guard against that is review of the commit that changes `predict-offline.v1.json`.

## Owner decisions needed

1. **Reviewer for the frozen gate sets.** Gate sets are `llm-generated` with no independent review. If plan 08 should rely on them as reviewed, a person must read all 120 items and attest; that requires a new set version (the validator rejects a committed `llm-generated` set claiming a human review), so it is a deliberate step, not a field edit.
2. **CUDA and CPU quality remain unmeasured.** Only the Metal host is in scope for plan 08's first recording; decide whether the other backends stay off.
3. **Chip string in recorded entries.** `hardware` is `<os>-<arch>` only; say if plan 08 should record the chip name there as well.

## Self-Check: PASSED

- Created files exist: the six sets, `predict-prompts.v1.json`, `predict-offline.v1.json`, the four new populi modules and their tests, `predict_eval.rs`, `gate.rs` and the three MCP test files (all in `git diff --name-only $BASE..HEAD`).
- Commits e1e843ee6, 0fb241ea8, b7822b470 and 6233d57ae are ancestors of HEAD.
- No `mens/data/`, Cargo manifest or `crate-edges.allow.v1.json` change in `git diff --name-only $BASE..HEAD`; no `<macos-home>/` string in new tracked files; no marker left; not pushed.
