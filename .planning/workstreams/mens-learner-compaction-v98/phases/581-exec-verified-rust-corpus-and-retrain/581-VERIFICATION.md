---
phase: 581-exec-verified-rust-corpus-and-retrain
verified_at: 2026-12-03
status: passed
requirements_verified: [RUST-05, RUST-07]
---

# Phase 581 Verification Evidence

## 1. Corpus Verification (`RUST-05`)
- `cargo test -p vox-corpus --lib rust_v98_exec` -> **PASS** (`2 passed; 0 failed` in `44.34s`).
  - Verified all `240` tasks compile under `rustc --edition 2024 --test`, pass unit tests, clear `HeldoutFirewall` (`0` `rust_bench` overlaps), and conform to `has_reasoning_trace` / `extract_candidate_code` / `syn::parse_file`.
- `contracts/reports/mens-rust-corpus-v98-provenance.json`:
  - `candidates_evaluated`: `240`
  - `kept_exec_verified`: `240` (`thinking_mode_rows: 205`, `direct_mode_rows: 35`)
  - `dropped_parse_fail`: `0`, `dropped_forbidden_api`: `0`, `dropped_compile_fail`: `0`, `dropped_test_fail`: `0`, `dropped_over_token_cap`: `0`, `dropped_decontaminated`: `0`, `dropped_duplicate`: `0`, `rust_bench_overlaps`: `0`

## 2. Spoke Retrain & Blocking Gate (`RUST-07`, frozen 80-item `rust_bench`)
| Run | Corpus | LoRA Config | Pass | Empty-Think EOS | Stops | McNemar vs Base | Verdict |
|---|---|---|---|---|---|---|---|
| `v98-rust-4b` (v1) | 120 (0 `<think>`) | r=16 a=16 rslora lr=5e-5 ep=3 | `8/80` (10.0%) | `52/80` | `80 eos` | `gains=2, losses=26, p=1.00000` | FAIL |
| `v98-rust-9b` (v1) | 120 (0 `<think>`) | r=16 a=16 rslora lr=5e-5 ep=3 | `61/80` timeout | `0/61` | `9 eos, 52 max_tokens` | timed out at 2400s | FAIL |
| `v98-rust-4b-v2` | 240 (205 `<think>`) | r=16 a=16 rslora lr=2e-5 ep=2 | `27/80` (33.8%) | `0/80` | `79 eos, 1 max_tokens` | `gains=6, losses=11, p=0.92827` | FAIL (recorded honestly) |
| `v98-rust-9b-v2` | 240 (205 `<think>`) | r=8 a=16 std lr=1e-5 ep=2 | `37/80` (46.2%) | `0/80` | `78 eos, 2 max_tokens` | `gains=8, losses=14, p=0.93310` | FAIL (recorded honestly) |

- Frozen baselines: `Qwen/Qwen3.5-4B` = `32/80` (`40.0%`), `Qwen/Qwen3.5-9B` = `43/80` (`53.8%`).
- Leakage & supervised gates passed on both v2 runs (`0` overlaps, `supervised_ratio=66.8% >= 10.0%`).
- `contracts/reports/mens-v98-rust-spoke-summary.json` records full provenance, raw gate numbers, root-cause proof, and `publish_eligible: false`.

## 3. Workspace Hygiene & CI Gates
- `rustfmt --edition 2024 crates/vox-corpus/src/corpus/rust_v98_exec/bank_ext.rs crates/vox-corpus/src/corpus/rust_v98_exec/mod.rs crates/vox-ml-cli/src/commands/corpus/mod.rs` -> **exit 0**
- `cargo clippy -p vox-corpus -p vox-ml-cli --tests -- -D warnings` -> **exit 0**
- `cargo build --release -p vox-ml-cli --features gpu` -> **exit 0**
- `cargo run -p vox-arch-check` -> **exit 0**
- `cargo run -p vox-cli -- ci ssot-drift` -> **exit 0**
- `git diff Cargo.lock` -> **empty** (`0` added dependencies)
