---
phase: 572
plan: 572-01..572-05
status: completed
completed_at: "2026-12-01T11:22:05Z"
requirements: [DATA-01, DATA-02, DATA-03, DATA-04]
---

# Phase 572 Summary: Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines

## Completed Work

1. **572-01 (`DATA-01` — Curated `rust` v97 Spoke Corpus):**
   - Added `build_rust_v97_corpus` in `crates/vox-corpus/src/corpus/rust_authoring.rs` (`syn::parse_file`, orphan-`&self` rejection, `rust_bench::scan_forbidden`, `<= 1,850` tokens, `16×4` MinHash + Greedy FPS, ~18% `<think>` reasoning replay, fail-closed 8-suite `HeldoutFirewall`).
   - Curated `50,880` raw rows -> **`5,500` verified rows** (`4,510` `rust_authoring_v97` + `990` `rust_reasoning_replay_v97`, `0` leaked; provenance in `contracts/reports/mens-rust-corpus-v97-provenance.json`).
   - Excluded `vox_rust_review` from `mens/config/mix-rust.yaml` and pointed `optional: false` at `target/dogfood_v97/rust/train_v97.jsonl`.

2. **572-02 (`DATA-02` — Curated `harness` v97 Spoke Corpus):**
   - Added `build_harness_v97_corpus` in `crates/vox-corpus/src/corpus/harness_union.rs` (secret & vendor-model redaction, JSON-Schema + `vox_eval::episode::parse_tool_call` verification across ~50/50 XML + JSON envelopes, multi-turn error-recovery trajectories, 8-suite + salvage-cases decontamination).
   - Materialized **`3,500` mono rows** (`1,248` `tool_selection`, `853` `argument_generation`, `883` `gsd_workflow`, `516` `error_recovery`; `8` secret/vendor drops, `3` decontaminated; provenance in `contracts/reports/mens-harness-corpus-v97-provenance.json`).
   - Updated `mens/config/{mix-harness,mix-tool-selection,mix-argument-generation}.yaml` to `optional: false` against `target/dogfood_v97/harness/*.jsonl`.

3. **572-03 (`DATA-03` — Clean-Checkout CI Hygiene & Workspace-Relative Mix Reports):**
   - Added declarative `is_declared_generated_mix_source` in `crates/vox-corpus/src/training/mix_prepare.rs` and `normalize_report_path` in `crates/vox-corpus/src/corpus/mix/mod.rs` (zero `/Users/...` host paths in `*.mix_report.json`).

4. **572-04 & 572-05 (`DATA-04` — CLI Wire-Up & 4-Base Unadapted Metal Baselines):**
   - Wired `vox-ml-cli mens corpus build-rust-v97` and `build-harness-v97` in `crates/vox-ml-cli/src/commands/corpus/mod.rs`.
   - Sequentially benchmarked all 4 unadapted base models on Metal (`1` GPU process at a time, Phase `570` prefix-KV cache active) across `agent_episodes` (`72`) and `rust_bench` (`40`), recorded in `contracts/reports/mens-v97-spoke-baselines.json`:
     - **`Qwen/Qwen3.5-4B`**: `agent_episodes` **54/72 (75.0%)**, `rust_bench` **20/40 (50.0%)**
     - **`microsoft/FrogNano-4B-2609`**: `agent_episodes` **55/72 (76.4%)**, `rust_bench` **22/40 (55.0%)** *(beats Qwen3.5-4B on both at ~2.2× faster agent wall time!)*
     - **`Qwen/Qwen3.5-9B`**: `agent_episodes` **61/72 (84.7%)**, `rust_bench` **30/40 (75.0%)**
     - **`XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`**: `agent_episodes` **26/72 (36.1%)**, `rust_bench` **17/40 (42.5%)**
