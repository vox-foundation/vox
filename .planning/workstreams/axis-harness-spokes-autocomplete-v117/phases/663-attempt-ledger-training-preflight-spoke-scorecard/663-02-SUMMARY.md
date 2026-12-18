---
phase: 663-attempt-ledger-training-preflight-spoke-scorecard
plan: 02
subsystem: mens
tags: [training, truncation, skip-stats, candle, cuda, metal, mutation-proof]
status: complete
requires:
  - phase: 663-01
    provides: attempt ledger core (not used by this plan; ordering only)
provides:
  - "vox_plugin_mens_candle_core::candle_qlora_train::training_loop::encoding::{truncation_flags, TruncationFlags}"
  - "truncated_rows, prompt_trimmed_rows, rows_encoded in train_complete telemetry, training_skip_stats.json (schema v2) and run_summary.json, both plugins"
affects: [663-03]
actuals:
  tokens: 9000
  tasks: 2
  commits: 2
plan_head_before: 9736d5024dd44a647745c715644a48d0de55a75c
plan_head_after: fedbb57ef3051f0ab14dd3cf0de5adb54aa4dd02
tech-stack:
  added: []
  patterns:
    - "One pure classification rule in the core crate; per-plugin finalize helpers (truncation_counts_json, skip_stats_json, merge_object) are duplicated by design, parity checked by grep"
key-files:
  created: []
  modified:
    - crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/encoding.rs
    - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/mod.rs
    - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/training_loop/mod.rs
    - crates/vox-plugin-mens-candle-cuda/src/candle_qlora_train/finalize.rs
    - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/mod.rs
    - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs
    - crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/finalize.rs
key-decisions:
  - "Pulled the existing no_supervised_skip_rate arithmetic out of finalize_training_run into a small helper, because the skip-stats helper and the closing log line both need it"
  - "Telemetry and run summary get the counters by merging truncation_counts_json into the existing json! object (merge_object), so the key list lives in one place per plugin"
---

# Phase 663 Plan 02: Truncation counters in both Candle plugins Summary

Both Candle plugins now count over-length and prompt-trimmed training rows, with a rows-encoded denominator, and write them to `train_complete` telemetry, `training_skip_stats.json` (schema bumped to `vox_mens_training_skip_stats_v2`) and `run_summary.json`.

## What was built

- `truncation_flags(raw_token_len, trunc_offset, seq_len)` in the core crate's `encoding.rs`: `truncated = raw_token_len > seq_len`, `prompt_trimmed = trunc_offset > 0`. A row exactly at `seq_len` is not truncated.
- `TrainingLoopStats` (both plugins) gained `truncated_rows`, `prompt_trimmed_rows`, `rows_encoded` (still `Copy` + `Default`). The training loop increments them in the `Encoded` arm right after the `total_tokens` update. The validation pass is untouched. Counts cover the current process only and a row counts once per epoch visited (doc-commented, identical in both plugins).
- Per-plugin `finalize.rs`: `truncation_counts_json`, `merge_object`, `skip_stats_json`, `no_supervised_skip_rate`. Every v1 key and value is unchanged; the three counters are added. Metal keeps `peak_metal_allocated_bytes` in telemetry and run summary.
- The existing readers of `truncated_rows` / `prompt_trimmed_rows` (`train_arm.rs` reads them as top-level `run_summary.json` keys) now find real numbers for runs made after this change. The manifest finalizer call (`0, 0, ...`) is untouched.

## Tests (all green)

| Command | Result |
|---|---|
| `cargo nextest run -p vox-plugin-mens-candle-core truncation_flags` | 1 run, 1 passed |
| `cargo nextest run -p vox-plugin-mens-candle-cuda truncation` | 2 run, 2 passed |
| `cargo nextest run -p vox-plugin-mens-candle-metal truncation` | 2 run, 2 passed |
| `cargo check -p vox-plugin-mens-candle-cuda` | clean (one pre-existing `generate_with_stats` dead-code warning in `inference.rs`, not from this plan) |
| `cargo check -p vox-plugin-mens-candle-metal` | clean |

Both plugins compile with default features on this host (Apple Silicon, no `cuda`/`metal` kernel features), as the plan predicted. The kernel-feature builds were not attempted and are left to CI.

## Mutation proof

`truncation_flags`: `prompt_trimmed: trunc_offset > 0` replaced with `prompt_trimmed: false`. Presence check before: original 1 / mutant 0; after mutating: original 0 / mutant 1. `truncation_flags_classifies_rows` failed (the (200, 30, 128) case; 3 tries, 0 passed). File restored from a scratchpad copy; after restore original 1 / mutant 0, and `git diff` shows only the intended 34 added lines.

## Acceptance checks

- CUDA and Metal `finalize.rs`: v1 schema string absent (`! grep -q`), v2 string present in each (code plus test).
- `truncation_counts_json` appears 8 times in CUDA `finalize.rs` (definition, skip-stats helper, telemetry, run summary, tests).
- Parity of field-name occurrences, CUDA vs Metal `finalize.rs`: `truncated_rows` 6/6, `prompt_trimmed_rows` 5/5, `rows_encoded` 5/5.
- `git grep vox_mens_training_skip_stats -- docs crates contracts` (excluding archive) finds only the two plugin writers and their tests; no live doc describes the v1 string, so no doc edit was needed.
- No `Cargo.toml` and no `contracts/ci/crate-edges.allow.v1.json` change; no new crate edge.

## Deviations from Plan

**1. [Rule 3 - Blocking] Extracted `no_supervised_skip_rate` helper.** The plan moved the skip-stats object into `skip_stats_json`, but the rate it computes is also used by the closing "Training complete" log line. Extracted a three-line helper rather than duplicate the arithmetic. Files: both `finalize.rs`. Commits: ed0db3069, fedbb57ef.

**2. Branch-namespace check.** The worktree is on `feat/v117-harness-gates`, which is not in the `agent-*` namespace the executor's per-commit assertion expects. It is not a protected branch and plan 01 committed on it, so commits proceeded; flagged for the orchestrator.

Otherwise the plan executed as written.

## Known Stubs

None.

## Threat Flags

None. T-663-05: schema string bumped, so a reader can tell a v2 zero from a v1 absence. T-663-06: one shared rule, identical tests in both plugins, parity grep recorded above.

## Notes for plan 03

- Old run directories hold v1 stats and no `truncated_rows`; the preflight must report truncation as `unknown` for those, never 0.
- Counters restart on resume (current process only), so a resumed run under-counts. Say so when reporting.

## Self-Check: PASSED

- Commits ed0db3069 and fedbb57ef exist on the branch.
- All seven modified files exist and are committed.
