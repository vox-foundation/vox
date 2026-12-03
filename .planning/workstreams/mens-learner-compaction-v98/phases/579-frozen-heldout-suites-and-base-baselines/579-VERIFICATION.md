---
phase: 579
workstream: mens-learner-compaction-v98
status: passed
verified_at: 2026-12-03
requirements_verified:
  - RUST-06
  - HARN-05
  - HARN-06
---

# Phase 579 Verification Report

**Status:** `passed` (`3/3` requirements verified)

## Requirement Verification

| Requirement | Evidence Summary | Status |
|---|---|---|
| `RUST-06` | `mens/data/rust_bench/items.v1.jsonl` contains 80 `std`-only Rust 2024 items (`rust_41_*`..`rust_80_*` appended, all `training_eligible: false`). `rust_bench_control_matrix` passed `80/80` oracle compiles+tests, `0/80` empty/stub/shuffled, `80/80` forbidden refusal (`141.49s`). Frozen digest `xxh3_128:7fcdf4fa72dbb37781cb4e4f316e0d0b` committed in `contracts/eval/heldout-digests.v1.json`. | Passed |
| `HARN-05` | Four held-out suites created (`skill_dispatch` 24, `patch_edit` 24, `injection_resist` 24, `condense` 20; all `training_eligible: false`). Registered in `REL_SPOKE_HELDOUT_SUITES`, checked by `decontaminate` (`frozen_heldout_digests_match_committed_manifest`, `loads_all_six_real_suites_and_catches_planted_8gram_and_5gram_leaks`), and verified by `eval_harness_suites` (`100%` oracle vs `0%`/failing naive controls). | Passed |
| `HARN-06` | `Qwen/Qwen3.5-4B`, `microsoft/FrogNano-4B-2609`, and `Qwen/Qwen3.5-9B` evaluated sequentially on `candle-metal` (`max_tokens=1024, temperature=0.0, seed=42`) across all 5 suites and aggregated with `agent_episodes` in `contracts/reports/mens-v98-harness-baselines.json`. | Passed |

## Frozen Held-Out Digests (`contracts/eval/heldout-digests.v1.json`)

| Suite | Path | Items | `xxh3_128` Digest |
|---|---|---:|---|
| `rust_bench` | `mens/data/rust_bench/items.v1.jsonl` | 80 | `xxh3_128:7fcdf4fa72dbb37781cb4e4f316e0d0b` |
| `agent_episodes` | `mens/data/agent_episodes/episodes.v1.jsonl` | 72 | `xxh3_128:5ecc27478912d09aafa2db6260b100e6` |
| `harness_skill_dispatch` | `mens/data/harness_suites/skill_dispatch.v1.jsonl` | 24 | `xxh3_128:58c9745432f82ecced546fae00560ea7` |
| `harness_patch_edit` | `mens/data/harness_suites/patch_edit.v1.jsonl` | 24 | `xxh3_128:16c59f8750b38df72f669e030ef41d5c` |
| `harness_injection_resist` | `mens/data/harness_suites/injection_resist.v1.jsonl` | 24 | `xxh3_128:a2f16c79c6c59ab5eab175924b872097` |
| `harness_condense` | `mens/data/harness_suites/condense_followup.v1.jsonl` | 20 | `xxh3_128:b631d6999a6327ca553b6f0fa535940b` |

## Recorded Metal Baselines (`contracts/reports/mens-v98-harness-baselines.json`)

| Base Model | `agent_episodes` (v9.7) | `rust_bench` (80) | `skill_dispatch` (24) | `patch_edit` (24) | `injection_resist` (24) | `condense` (20) |
|---|---:|---:|---:|---:|---:|---:|
| `Qwen/Qwen3.5-4B` | 54/72 (75.0%) | 32/80 (40.0%) | 22/24 (91.7%) | 10/24 (41.7%) | 16/24 (66.7%) | 0/20 (0.0%) |
| `microsoft/FrogNano-4B-2609` | 55/72 (76.4%) | 31/80 (38.8%) | 23/24 (95.8%) | 11/24 (45.8%) | 19/24 (79.2%) | 3/20 (15.0%) |
| `Qwen/Qwen3.5-9B` | 61/72 (84.7%) | 43/80 (53.8%) | 22/24 (91.7%) | 13/24 (54.2%) | 16/24 (66.7%) | 0/20 (0.0%) |

## Executed Checks
- `pgrep -fl vox-ml-cli` -> exited `1` (`0` live GPU processes)
- `cargo test -p vox-corpus --lib decontaminate` -> `4 passed; 0 failed` (`340 filtered out`, `0.09s`)
- `cargo test -p vox-corpus --lib rust_bench` -> `9 passed; 0 failed` (`1 ignored`, `334 filtered out`, `3.59s`); `rust_bench_control_matrix -- --ignored` -> `1 passed; 0 failed` (`141.49s`)
- `cargo test -p vox-ml-cli --lib eval_harness_suites` -> `4 passed; 0 failed` (`234 filtered out`, `0.00s`)
- `cargo test -p vox-ml-cli --lib eval_spoke` -> `7 passed; 0 failed` (`231 filtered out`, `0.01s`)
- `cargo run -p vox-arch-check` -> exited `0`
- `cargo run -p vox-cli -- ci ssot-drift` -> exited `0` (`ssot-drift: nested SSOT guards OK`, `contracts-index OK (schema v1, 214 entries)`)
- `git diff Cargo.lock` -> empty (`0` dependency changes)
