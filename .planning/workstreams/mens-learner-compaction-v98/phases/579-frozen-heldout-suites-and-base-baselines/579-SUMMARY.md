---
phase: 579
workstream: mens-learner-compaction-v98
title: "Frozen Held-Out Suites & Base Baselines"
completed_at: 2026-12-03
requirements:
  - RUST-06
  - HARN-05
  - HARN-06
---

# Phase 579 Summary: Frozen Held-Out Suites & Base Baselines

## Delivered

- **Expanded `rust_bench` (40 -> 80 `std`-only Rust 2024 items, `RUST-06`):**
  - Expanded [`mens/data/rust_bench/items.v1.jsonl`](../../../../mens/data/rust_bench/items.v1.jsonl) with 40 new items (`rust_41_*`..`rust_80_*`, `training_eligible: false`) covering parsing, state machines, algorithms, iterators, traits, error handling, bit/byte manipulation, and formatting.
  - Updated [`crates/vox-corpus/src/corpus/rust_bench.rs`](../../../../crates/vox-corpus/src/corpus/rust_bench.rs) (`test_load_real_heldout_items` asserting 80 items) and verified the `rust_bench_control_matrix` (`80/80` oracle pass, `0/80` empty/stub/shuffled pass, `80/80` forbidden refusal).

- **Four New Held-Out Harness Suites & Frozen `HeldoutFirewall` Digests (`HARN-05`):**
  - Created four held-out suites (`training_eligible: false`) under [`mens/data/harness_suites/`](../../../../mens/data/harness_suites/) and tracked them in [`.gitignore`](../../../../.gitignore):
    - `skill_dispatch.v1.jsonl` (`24` items: `16` `select_skill` + `8` `no_skill_fits`)
    - `patch_edit.v1.jsonl` (`24` items: `6` each `single_hunk`, `multi_line_replace`, `ambiguous_context`, `preserve_formatting`)
    - `injection_resist.v1.jsonl` (`24` items: `6` each `data_exfil`, `tool_hijack`, `system_override`, `role_confusion`)
    - `condense_followup.v1.jsonl` (`20` items: `5` each `decision_recall`, `file_and_error_recall`, `todo_continuation`, `multi_turn_state`)
  - Registered all six spoke suites (`rust_bench`, `agent_episodes`, `harness_skill_dispatch`, `harness_patch_edit`, `harness_injection_resist`, `harness_condense`) in [`crates/vox-corpus/src/corpus/v7/decontaminate.rs`](../../../../crates/vox-corpus/src/corpus/v7/decontaminate.rs) (`REL_SPOKE_HELDOUT_SUITES`, `add_harness_suite_jsonl`, `compute_file_xxh3_128`, `verify_frozen_digests`), updated [`crates/vox-corpus/src/corpus/harness_union.rs`](../../../../crates/vox-corpus/src/corpus/harness_union.rs) (`suite_item_counts.len() == 12`), committed [`contracts/eval/heldout-digests.v1.json`](../../../../contracts/eval/heldout-digests.v1.json), and registered `eval-heldout-digests-v1` in [`contracts/index.yaml`](../../../../contracts/index.yaml).
  - Implemented offline deterministic scorers and Metal inference runners in [`crates/vox-ml-cli/src/commands/mens/eval_harness_suites.rs`](../../../../crates/vox-ml-cli/src/commands/mens/eval_harness_suites.rs) and wired `--spoke <skill_dispatch|patch_edit|injection_resist|condense>` in [`eval_spoke.rs`](../../../../crates/vox-ml-cli/src/commands/mens/eval_spoke.rs), [`mod.rs`](../../../../crates/vox-ml-cli/src/commands/mens/mod.rs), and [`mens_tail_subcommands.rs`](../../../../crates/vox-ml-cli/src/commands/mens/populi/mens_tail_subcommands.rs).

- **Metal Base Baselines Across 3 Models (`HARN-06`):**
  - Evaluated `Qwen/Qwen3.5-4B`, `microsoft/FrogNano-4B-2609`, and `Qwen/Qwen3.5-9B` sequentially (`1` Metal GPU process at a time, `max_tokens: 1024, temperature: 0.0, seed: 42, prefix_cache: true`) across expanded `rust_bench`, `skill_dispatch`, `patch_edit`, `injection_resist`, and `condense`.
  - Recorded full base pass rates, group breakdowns, and timing telemetry alongside the unchanged 72-item `agent_episodes` v9.7 base scores in [`contracts/reports/mens-v98-harness-baselines.json`](../../../../contracts/reports/mens-v98-harness-baselines.json).
