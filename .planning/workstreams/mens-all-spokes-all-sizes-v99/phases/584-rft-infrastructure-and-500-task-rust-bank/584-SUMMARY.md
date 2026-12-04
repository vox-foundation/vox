---
phase: 584
plan: 1
milestone: v9.9
status: complete
completed_at: "2026-12-04T03:38:00Z"
---

# Phase 584 Summary: Expanded Rust 2024 Task Bank (504 Tasks), `distill-rust-rft` RFT Distiller, & `harness_combined` Offline Aggregator

## Delivered
1. **Milestone `v9.9` Scaffolding:** Created workstream `.planning/workstreams/mens-all-spokes-all-sizes-v99/` (`ROADMAP.md`, `REQUIREMENTS.md`, `STATE.md`, `state.json`) tracking Phases `584–590` and all 15 hub-spoke cells (`vox-lang`, `harness`, `rust` across `0.8B`, `2B`, `4B`, `9B`, `27B`).
2. **504-Task Standalone Rust 2024 Problem Bank (`bank_v99`):**
   - Authored `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v99/{mod,ownership_numeric,collections_graph,parsing_bits,fsm_algorithms}.rs` adding 264 net-new curated `std`-only Rust 2024 tasks (`rv99_001`..`rv99_264`, 66 per module) targeting concrete compiler failure classes (`E0308`, `E0382`, `E0277`, Rust 2024 pattern-deref, `E0599`, `E0689`, `E0434`), disjoint from held-out `mens/data/rust_bench/items.v1.jsonl`.
   - Wired `pub mod bank_v99;` and `pub fn all_rust_v99_tasks()` into `crates/vox-corpus/src/corpus/rust_v98_exec/mod.rs` and updated `builder_drops_heldout_overlap_and_curated_bank_passes_100pct` assertions to `kept_exec_verified >= 500`, `thinking_mode_rows >= 420`, `direct_mode_rows >= 60`.
3. **Rejection-Sampling Fine-Tuning (`distill-rust-rft`) CLI:**
   - Implemented `crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs` and wired `CorpusAction::DistillRustRft` in `crates/vox-ml-cli/src/commands/corpus/mod.rs`.
   - Samples `K` trajectories per task via local Metal (`with_backend_timed`) using ChatML matching `eval_spoke::format_rust_bench_chatml`, enforces closed non-empty `<think>...</think>` (`has_reasoning_trace`, min 16 chars), verifies extracted code under `rustc --edition 2024 --test` via `verify_standalone_rust_2024`, enforces token budget (`max_keep_tokens`) and `HeldoutFirewall::load_all_spoke_suites`, and fsyncs append-only `distill_ckpt.jsonl` per task with torn-tail recovery.
4. **`harness_combined` Offline Aggregator:**
   - Added `SpokeEvalSuite::HarnessCombined` and `aggregate_harness_combined_reports` in `crates/vox-ml-cli/src/commands/mens/eval_spoke.rs` combining the 5 sub-suite reports (`condense`, `patch_edit`, `injection_resist`, `skill_dispatch`, `agent_episodes`) into a unified `SuiteReport` (`suite: "harness_combined"`, `items` prefixed with `"{sub_suite}::"`).
5. **Release Binary Built:** Built `target/release/vox-ml-cli` (`--features gpu,mens-hf-hub`).
