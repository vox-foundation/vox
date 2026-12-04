---
phase: 581-exec-verified-rust-corpus-and-retrain
plan: 01
milestone: v9.8
workstream: mens-learner-compaction-v98
requirements: [RUST-05, RUST-07]
status: complete
date: 2026-12-03
---

# Phase 581 Summary — Exec-Verified Rust Corpus & `rust` Spoke Retrain

## What Was Built
- **Curated Exec-Verified Rust 2024 Corpus (`RUST-05`):**
  - `crates/vox-corpus/src/corpus/rust_v98_exec/mod.rs`, `bank.rs` (`120` core tasks), and `bank_ext.rs` (`120` extended tasks across 12 additional families: `240` tasks total across 24 families).
  - Every candidate compiles under `rustc --edition 2024 --test` with `#![forbid(unsafe_code)]`, passes unit tests in a cleaned temporary environment (`env_clear()`), passes `scan_forbidden`, and clears the fail-closed 12-suite `HeldoutFirewall` with `0` `rust_bench` overlaps.
  - Emits AST-grounded concise `<think>...</think>` blocks (`205` `thinking_code` rows + `35` `code_only` rows) so `training_text.rs` trains from bare `<|im_start|>assistant\n` aligned with `eval_spoke::format_rust_bench_chatml`.
  - Materialized via `vox-ml-cli mens corpus build-rust-v98` to `target/dogfood_v98/rust_train/train.jsonl` with provenance at `contracts/reports/mens-rust-corpus-v98-provenance.json` (`sha256=fa6fd310bb1bfcb9fe28e34b62843422e7d9e50f006c13e3fb7d5d93a8a537f7`).
- **Sequential Metal Retrain & Honest Blocking Gate (`RUST-07`):**
  - **v1 Diagnostic (`120` non-`<think>` rows, 3 epochs, `lr=5e-5`, `--use-rslora`):** `v98-rust-4b` collapsed to `8/80` (`52/80` 2-token `empty_think_eos`); `v98-rust-9b` hit `52/61` `max_tokens=1024` unclosed-`<think>` runaway before timeout.
  - **v2 `<think>`-Aligned (`240` rows, `205` thinking / `35` direct, 2 epochs):**
    - `v98-rust-4b-v2` (`rank=16 alpha=16 --use-rslora lr=2e-5`): `empty_think_eos=0/80`, `stops={eos:79, max_tokens:1}`, `27/80` (`33.8%`) vs Base 4B `32/80` (`40.0%`); McNemar `gains=6, losses=11, p=0.92827` (gate FAIL).
    - `v98-rust-9b-v2` (`rank=8 alpha=16 lr=1e-5`, standard LoRA without `--use-rslora`): `empty_think_eos=0/80`, `stops={eos:78, max_tokens:2}`, `37/80` (`46.2%`) vs Base 9B `43/80` (`53.8%`); McNemar `gains=8, losses=14, p=0.93310` (gate FAIL).
  - Neither adapter is promoted or published (`publish_eligible: false`). All metrics and root-cause findings are recorded in `contracts/reports/mens-v98-rust-spoke-summary.json`.
