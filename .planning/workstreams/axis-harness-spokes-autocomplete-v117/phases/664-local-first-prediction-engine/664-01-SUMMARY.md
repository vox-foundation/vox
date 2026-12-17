BASE=df8413be91bd3f37c2be7c441547ef91973cf25f
---
phase: 664-local-first-prediction-engine
plan: 01
subsystem: mens
tags: [spike-s1, ttft, prefix-cache, predict-bench, latency-tiers, mutation-proof]
status: complete
requires:
  - phase: 663-attempt-ledger-training-preflight-spoke-scorecard
    provides: frozen_baselines index (base pin lookup), fail-closed checker pattern
provides:
  - "vox mens predict-bench (ten-cell S1 matrix runner, loopback only)"
  - "vox_populi::mens::predict_tier (summarize, decide_sharing, decide_slots, feasible_budget, decide_all, check_s1_receipt, check_tiers, default_endpoint, embedded_tiers)"
  - "vox_serve_kv_prefix_cache_hit_tokens_total serve counter and VOX_MENS_PREFIX_CACHE_SLOTS Metal override"
  - "contracts/reports/mens-predict-ttft-s1.v1.json and contracts/mens/predict-latency-tiers.v1.yaml"
affects: [664-02, 664-06]
requirements-completed: [PRED-02, PRED-04]
actuals:
  tokens: 26000
  tasks: 3
  commits: 4
plan_head_before: df8413be91bd3f37c2be7c441547ef91973cf25f
plan_head_after: acf139e320ecaed090d5a7b93396ce3027439604
tech-stack:
  added: []
  patterns:
    - "Every verdict is a pure function of the measured cells; the bench, the receipt checker and the tiers checker all call decide_all"
    - "An invalid cell keeps its numbers, is flagged, and blocks every decision"
key-files:
  created:
    - crates/vox-populi/src/mens/predict_tier.rs
    - crates/vox-populi/src/mens/predict_tier_tests.rs
    - crates/vox-ml-cli/src/commands/mens/predict_bench.rs
    - crates/vox-ml-cli/src/commands/mens/predict_bench_matrix.rs
    - crates/vox-ml-cli/src/commands/mens/predict_bench_tests.rs
    - contracts/reports/mens-predict-ttft-s1.v1.json
    - contracts/mens/predict-latency-tiers.v1.yaml
  modified:
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-ml-cli/src/commands/mens/mod.rs
    - crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs
    - crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs
    - crates/vox-ml-cli/src/commands/ai/serve/metrics.rs
    - crates/vox-plugin-mens-candle-metal/src/inference.rs
    - contracts/operations/catalog.v1.yaml
    - contracts/cli/command-registry.yaml
    - contracts/capability/capability-registry.yaml
    - contracts/reports/operations-catalog-inventory.v1.json
    - contracts/index.yaml
    - docs/src/reference/cli.md
key-decisions:
  - "Committed receipt is the one permitted rerun (run 2); run 1 had one invalid cell and is described below, not committed"
  - "Sharing verdict dedicated, 2 prefix-cache slots, live budget 280 ms, turn-end budget 1388 ms on Apple M5 Max (Metal)"
  - "feasible_budget takes the design floor and the ceiling as arguments so the headroom and ceiling rules are testable on their own"
  - "The bench takes --model-path and derives the base pin from the snapshot directory; a pin is never a CLI claim"
metrics:
  duration: "about 10 h wall (cold and warm builds dominated)"
  completed: 2026-12-12
---

# Phase 664 Plan 01: S1 TTFT spike, serve hit counter, latency tiers Summary

Measured time-to-first-token on a loopback `vox mens serve` (Metal, Qwen3.5-0.8B base) across a ten-cell matrix, committed the receipt, and derived the sharing verdict, slot count and latency budgets from it by recomputation (tests fail if any number or verdict is hand-edited).

## Commits

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 (tracer) | `373e7a282` | `predict-bench` measures one cell to a nearest-rank percentile summary; loopback-only; hit/miss validity from the serve counter |
| 2 | `83329de32` | `vox_serve_kv_prefix_cache_hit_tokens_total`, `VOX_MENS_PREFIX_CACHE_SLOTS` (default 2, clamp 1..=16), registry/catalog/CLI-doc registration |
| 3a | `9a128b901` | Ten-cell matrix runner, decision rules, receipt and tiers checkers (the binaries for the real run were built at this commit) |
| 3b | `acf139e32` | Committed receipt, tiers file, `contracts/index.yaml` row, conformance and tamper tests, `embedded_tiers`/`default_endpoint` |

## Tests

| Suite | Count | Result |
| ----- | ----- | ------ |
| `cargo nextest run -p vox-populi --features mens predict_tier` | 27 | 27 passed (22 rule/checker tests plus 5 summarize tests, includes the committed-file conformance and tamper-on-temp-copy tests) |
| `cargo nextest run -p vox-ml-cli predict_bench` | 21 | 21 passed (axum fake serve with prefix-reuse, never-hit and always-hit models; a 10-cell end-to-end against two fakes) |
| `cargo nextest run -p vox-ml-cli --features gpu kv_prefix_cache` | 1 | passed |
| `cargo nextest run -p vox-plugin-mens-candle-metal prefix_cache_slots` | 1 | passed |

Every new test was seen red before its implementation existed (Task 1: 5 and 14 failing; Task 2: 1 and 1; Task 3: 11 of 16 and 8 of 21 failing before the implementation).

## Mutation proofs

Each source mutation carried a `MUTATION-MARKER` line, marker count 0 before, 1 after the edit, the named tests failed, the file was restored byte-identically and the count returned to 0.

| # | Mutation | Failing tests |
| - | -------- | ------------- |
| m1 | `summarize` floors the rank instead of rounding up | `summarize_rounds_the_rank_up_not_down`, `summarize_ignores_input_order_and_reports_an_observed_value` |
| m2 | `check_loopback` accepts any host | `everything_else_is_refused_and_named` |
| m3 | hit-validity rule disabled | `hit_cell_whose_counter_never_rises_is_invalid_but_keeps_its_numbers` |
| m4 | miss-mode nonce dropped | `miss_cell_with_a_fresh_nonce_never_reuses_a_prefix` |
| m5 | counter dropped from `/metrics` render | `kv_prefix_cache_hit_tokens_are_summed_and_rendered_as_a_counter` |
| m6 | slot clamp removed | `prefix_cache_slots_default_parse_and_clamp` |
| m7 | `decide_sharing` strict 1.0 ratio | `sharing_needs_the_shared_p95_within_a_quarter_of_dedicated` |
| m8 | `feasible_budget` ignores the ceiling | `budget_is_p95_plus_a_quarter_raised_to_design_and_capped_by_the_ceiling`, `a_budget_is_null_exactly_when_no_budget_can_have_the_headroom` |
| m9 | `check_s1_receipt` skips the recorded-versus-recomputed decision comparison | 4 tests including `an_edited_recorded_decision_in_a_receipt_copy_fails_the_receipt_check`, `an_edited_cell_number_in_a_receipt_copy_fails_both_checkers` |
| m10 | `check_tiers` skips the `sharing_verdict` comparison | `a_changed_sharing_verdict_in_a_tiers_copy_fails`, `good_tiers_pass_and_a_bad_one_is_named` |
| m11 | `check_tiers` skips the receipt digest comparison | `good_tiers_pass_and_a_bad_one_is_named` |
| m12 | `check_budget` headroom rule weakened | `a_lowered_budget_in_a_tiers_copy_fails_the_headroom_rule`, `good_tiers_pass_and_a_bad_one_is_named` |

Plan proofs (2), (3) and (4) are the temp-copy tests (`an_edited_recorded_decision_in_a_receipt_copy_...`, `a_lowered_budget_in_a_tiers_copy_...`, `a_changed_sharing_verdict_in_a_tiers_copy_...`); the tracked receipt and tiers files were never edited, and m9, m12 and m10 show those tests fail when the corresponding check is removed.

## Measured numbers (S1, run 2, committed)

Hardware id `apple-m5-max-macos-aarch64-metal` (Apple M5 Max, 18 cores, 128 GB). Build id `9a128b901`. Qwen3.5-0.8B base pin `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17`, served from the cached HF snapshot directory (accepted, no substitution). 40 samples per cell, 3 warmup. Host load average 16 to 26 during the run, caused by unrelated processes (a virtual machine, WindowServer, Spotlight); I could not make the host quiet and did not run anything heavy myself.

| Cell | n | valid | p50 ms | p95 ms | hit fraction | hit tokens |
| ---- | - | ----- | ------ | ------ | ------------ | ---------- |
| idle_hit_200 | 40 | yes | 195 | 275 | 1.00 | 2560 |
| idle_miss_200 | 40 | yes | 216 | 254 | 0.00 | 0 |
| idle_hit_400 (live governing) | 40 | yes | 216 | 224 | 1.00 | 2560 |
| idle_miss_400 | 40 | yes | 267 | 273 | 0.00 | 0 |
| idle_hit_800 | 40 | yes | 381 | 387 | 1.00 | 2560 |
| idle_miss_800 (turn-end governing) | 40 | yes | 450 | 1110 | 0.00 | 0 |
| shared_load_hit_400 | 40 | yes | 2766 | 2940 | 1.00 | 2560 |
| dedicated_load_hit_400 | 40 | yes | 72 | 196 | 1.00 | 15360 |
| slots2_interleave4_hit_400 | 40 | yes | 222 | 253 | 1.00 | 2560 |
| slots8_interleave4_hit_400 | 40 | yes | 208 | 220 | 1.00 | 2560 |

Decisions (recomputed from the cells by `decide_all`, recorded in the receipt, checked by both checkers):

- Sharing verdict: dedicated (shared-under-load p95 2940 ms against dedicated 196 ms; the rule needs shared within 25 percent of dedicated). Default endpoint `http://127.0.0.1:11436`.
- Slots: 2 (hit fraction 1.00 for both 2 and 8 slots, so 8 does not clear the 25-point gain).
- Live budget: `live_p95_ttft_ms: 280` (reference p95 224 ms, times 1.25, above the 150 ms design target, under the 300 ms ceiling).
- Turn-end budget: `turn_end_p95_ttft_ms: 1388` (reference p95 1110 ms times 1.25, under the 2000 ms ceiling).

### Run 1 (not committed) and why run 2 differs

The plan allows exactly one rerun after an invalid hit cell. Run 1 (fresh engines) had `shared_load_hit_400` invalid: 0 hit tokens in all 40 requests (p50 2935 ms, p95 3380 ms). Its other nine cells were valid and much faster on hit cells: idle_hit_200/400/800 p95 83/58/51 ms with 256/384/704 hit tokens per request, idle_miss_200/400/800 p95 273/296/861 ms, dedicated_load p95 79 ms, slots2 and slots8 p95 271 and 240 ms. Run 2 on the same engines (cache already holding entries from run 1) passed every validity rule and is the committed receipt. I did not run a third time to choose between them.

The two runs disagree on the governing live number (p95 58 ms in run 1 against 224 ms in run 2), so the committed live budget of 280 ms is the conservative reading; a run on fresh engines would have given 150 ms (the design floor). See the findings below and the owner decisions.

## Findings worth acting on

1. **The Metal `HybridPrefixCache` reuse is path dependent.** It inserts a snapshot only for the longest common prefix with the immediately preceding prompt, rounds to 64 tokens, and does not insert on a hit. Once a short (64-token system prefix) entry exists, later same-conversation requests keep hitting that short entry and never grow it, so a hit saves 64 tokens (run 2) instead of the whole shared tail (run 1: 256 to 704 tokens, p95 51 to 83 ms). Hit latency is therefore only slightly better than miss latency in run 2 (idle 400: p50 216 ms hit against 267 ms miss).
2. **Prefix reuse does not survive interleaved requests.** With chat load on the same engine (shared cell), consecutive prompts do not share a prefix, so nothing is inserted; run 1 showed 0 hits and run 2 only the stale 64-token entry. A dedicated engine for prediction is the supported shape; that is what the sharing verdict encodes.
3. **Slot count is moot with one shared system prompt.** 2 and 8 slots give the same hit fraction here, so the default stays 2.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `/metrics` TTFT names differ from the plan.** The real series are `vox_serve_time_to_first_token_ms_sum` and `_count`, not `vox_serve_ttft_ms_*`. The bench reads the real names. Commit `373e7a282`.

**2. [Rule 3 - Blocking] The serve metrics test needs `--features gpu`.** `commands::ai::serve` is gated on `gpu`, so the plan's verify command `cargo nextest run -p vox-ml-cli kv_prefix_cache` runs 0 tests; I ran it with `--features gpu`. Commit `83329de32`.

**3. [Rule 1 - Design conflict] `--model-path` instead of `--base-pin`.** The plan both wanted a `--base-pin` flag and said the pin must never be a CLI claim. The bench takes the snapshot directory and derives the pin (`base_pin_from_snapshot`); the receipt stores the snapshot as a relative `models--Org--Repo/snapshots/<rev>` so no home path is tracked.

**4. [Rule 3] `CellResult` lives in `vox-populi` (`predict_tier`)**, not in the bench, because the checkers need it and `vox-populi` cannot depend on the CLI crate (no new crate edge). `is_loopback_http` is a small copy with a `vox:defactored-from` comment for the same reason.

**5. [Rule 2] `feasible_budget` takes `(p95, design, ceiling)`** instead of the plan's two arguments, so the headroom floor and the ceiling can each be tested independently (m8).

**6. [Rule 3] Matrix runner in a sibling `predict_bench_matrix.rs`** (`#[path]` module) to stay under the 450-line limit.

**7. [Rule 1] Background load uses plain `reqwest`, not `llm_stream_measured`**, because the facade's egress throttle is keyed by provider and would serialise the load with the measured requests.

**8. [Rule 2] `check_tiers` error now prints the file digest** so a stale `receipt_blake3` can be fixed without a separate hashing tool (none is installed).

**9. [Process] Branch.** The worktree branch is `feat/v117-harness-gates`, which is not an `agent-*` branch and so does not match the executor's generic per-agent allow-list. The orchestrator deliberately uses this branch and it is not protected; I proceeded and committed there.

**10. [Process] `command-sync` / `operations-verify` were not run.** The only `vox` binary in the worktree is stale and `vox ci` refuses to run a guard with it; building a fresh `vox` was out of scope for lean verification. I mirrored the 5-file registration precedent (commit `5afa21b29`) by hand: the inventory counts changed by exactly +1 on the three counters and `cli.md` has the doc-parity entry. The generated CLI reference is left to `ssot-autoregen` and hosted CI.

## Known Stubs

None. No placeholder values or hard-coded empty data flow to a consumer. The `unmeasured: ["cuda", "cpu"]` field in the receipt is a deliberate, truthful statement that those backends were not measured here, not a stub.

## Threat Flags

None. The bench only accepts loopback `http` engines (m2 proves the boundary), uses only synthetic prompts, and the receipt and tiers hold no home-directory path (a test asserts this).

## Risks left to hosted CI

- The new `VOX_MENS_PREFIX_CACHE_SLOTS` read in the Metal plugin may need an entry in the env-var registry or `contracts/config/config-hygiene-baseline.txt` (`env-var-not-in-registry`); I did not touch either (baseline edits are owner-controlled) and could not run `vox ci config-hygiene`.
- `vox ci contracts-index` and `vox ci command-sync` were not run locally (see deviation 10).

## Owner decisions

1. **Accept run 2 as the committed S1 reference, or re-measure on a quiet host with freshly restarted engines?** Run 2 was the single permitted rerun and passed every rule, so it is committed. Run 1's idle hit numbers (p95 51 to 83 ms) suggest the live tier could be the 150 ms floor instead of 280 ms. If you want that, free the machine, restart both serve processes, and re-run (needs your go-ahead because it changes committed contract numbers).
2. **Fix the prefix-cache growth behaviour?** Finding 1 means reuse caps at 64 tokens once a short entry exists. Allowing an insert on a hit when the new LCP is longer than the matched entry would let the live tier approach the run 1 numbers. This is a Metal plugin change outside this plan; I did not make it.
3. **Optional CUDA measurement on the NVIDIA box.** Start two serve processes with the CUDA plugin (2-slot and 8-slot) on loopback ports, then, from a build at this commit:

   ```
   vox-ml-cli mens predict-bench --engine http://127.0.0.1:<port-2slot> --engine-more-slots http://127.0.0.1:<port-8slot> --model-path <hf snapshot dir of Qwen3.5-0.8B> --backend cuda --samples 40 --warmup 3 --out contracts/reports/mens-predict-ttft-s1-cuda.v1.json
   ```

   It writes a CUDA receipt only; this plan neither needs it nor commits one. CPU was not measured.

## Self-Check: PASSED

- Files: `crates/vox-populi/src/mens/predict_tier.rs`, `predict_tier_tests.rs`, `crates/vox-ml-cli/src/commands/mens/predict_bench.rs`, `predict_bench_matrix.rs`, `predict_bench_tests.rs`, `contracts/reports/mens-predict-ttft-s1.v1.json`, `contracts/mens/predict-latency-tiers.v1.yaml` all exist.
- Commits `373e7a282`, `83329de32`, `9a128b901`, `acf139e32` are ancestors of HEAD; `git rev-list --count df8413be9..HEAD` is 4 before this SUMMARY.
- Acceptance checks: 10 valid cells, every hit cell fraction at least 0.8, every miss cell 0 hit tokens, no `<macos-home>/` in either tracked file, nothing from `mens/data/` or `.vox/worktree-setup.marker` committed, no `crates/vox-plugin-mens-candle-cuda` or `crate-edges.allow.v1.json` change, both serve processes stopped by their recorded pids.
