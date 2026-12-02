---
phase: 574
plan: 574-01..574-04
status: completed
completed_at: "2026-12-01T23:47:00Z"
requirements: [RUST-01, RUST-02, RUST-03, RUST-04]
---

# Phase 574 Summary: `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate

## Completed Work

1. **574-01 (`RUST-01` — `Qwen3.5-4B` `rust` QLoRA):**
   - Trained `mens/runs/v97-rust-4b` on `5,500` curated, 8-suite-decontaminated Rust rows (`W-BFD`, `seq_len=2048`, `--lora-exclude-lm-head`, `30` optimizer steps, `loss 2.1483 -> 1.0604`, `0.00%` skip rate).
   - Scored on 40-item `rust_bench`: **`16/40 (40.0%)`** vs unadapted `20/40 (50.0%)` (`-10.0 pp`).
   - Blocking `eval-gate` passed 8-suite decontamination (`8 suites, 21 files`) and rejected promotion (`gains=1, losses=5, p=0.98438 >= 0.05`).

2. **574-02 & 574-03 (`RUST-02` & `RUST-03` — `Qwen3.5-9B` `rust` QLoRA & Gate):**
   - Trained `mens/runs/v97-rust-9b` sequentially on `5,500` curated Rust rows (`W-BFD`, `seq_len=2048`, untied `lm_head`, `19` optimizer steps, `loss 2.0234 -> 1.1643`, `0.00%` skip rate).
   - Scored on 40-item `rust_bench`: **`23/40 (57.5%)`** vs unadapted `30/40 (75.0%)` (`-17.5 pp`).
   - Blocking `eval-gate` passed 8-suite decontamination (`8 suites, 21 files`) and rejected promotion (`gains=2, losses=9, p=0.99414 >= 0.05`).

3. **574-04 (`RUST-04` — Evidence Summary & Next-Gen Corpus Diagnosis):**
   - Published paired Before/After evidence and root-cause diagnosis in `contracts/reports/mens-v97-rust-spoke-summary.json`.
   - Unadapted `Qwen/Qwen3.5-9B` (`75.0%`) and `microsoft/FrogNano-4B-2609` (`55.0%`) remain the production Rust authoring leaders; next-iteration Rust SFT must target exec-verified standalone Rust functions + unit tests rather than short crate-internal struct fragments.
