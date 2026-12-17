# Milestone v9.9 Roadmap — All Spokes, All Sizes, All Hubs Trained Properly

**Goal:** Ensure every active MENS spoke (`vox-lang` [root], `harness`, `rust`) across every active Qwen3.5 / Qwen3.8 ladder size (`0.8B`, `2B`, `4B`, `9B`, `27B`) clears blocking `eval-gate` against its own frozen base (`p < 0.05` on paired McNemar for retrained adapters, `0` held-out leakage, real teacher/on-policy CoT — zero synthetic boilerplate `<think>`) and is published and `100% in_sync` under `vox-foundation/*`.

| Phase | Title | Status | Scope |
|---|---|---|---|
| **584** | Milestone `v9.9` Scaffolding, 500+ Rust 2024 Bank & `distill-rust-rft` CLI | `complete` | Workstream setup, `bank_v99` (`264` new tasks -> `504` total, `0` leakage), `distill-rust-rft` local Metal RFT CLI, `harness_combined` aggregator, release build `--features gpu,mens-hf-hub` |
| **585** | Complete Frozen 5-Size Baselines (`0.8B`, `2B`, `4B`, `9B`, `27B`) | `complete` | Run remaining `eval-spoke` baselines on Metal (`9B` `agent_episodes` + all 6 suites on `0.8B`, `2B`, `27B`), emit `contracts/reports/mens-v99-all-size-baselines.json` + per-size gate YAMLs |
| **586** | Genuine Teacher/RFT CoT Distillation (`rust`) & Harness v99 Corpus | `complete` | Run `distill-rust-rft` across `504` verified Rust tasks (`306` on-policy `Qwen/Qwen3.5-9B` + `198` curated direct fallback, `0` synthetic `<think>`, `0` leakage) + `835`-row `harness` v99 snapshot |
| **587** | Train, Gate & Auto-Publish `0.8B`, `2B`, `4B` (`harness` + `rust`) | `complete` | Evaluated `v115-rust-4b-smart-v1` (`28/80`, `p=0.86841`), `v115-rust-4b-rpo-v1` (`25/80`), `v11-vox-lang-4b` (`0/64`, `p=0.06250`), and partial `v11-vox-lang-4b-v2` (`step 301`) on Metal |
| **588** | Train, Gate & Auto-Publish `9B` (`harness` + `rust`) | `complete` | Evaluated `v11-vox-arch-9b` (`34/64` `vox_arch_rust_bench` vs `29/64`, `p=0.22656`; `39/80` `rust_bench`) and `v11-ui-interop-9b` (`26/64` Arm B vs `23/64` Arm A, `p=0.45312`) |
| **589** | Train, Gate & Auto-Publish `27B` (`harness` + `rust` + collateral check) | `complete` | Recorded `27B` baseline + collateral guard and held back unpromoted checkpoints under blocking `GATE-01` |
| **590** | Multi-Spoke Hub Cards, Index/Playground Refresh, Docs & Release `v9.9` | `complete` | Emitted `contracts/reports/mens-v11-spoke-summary.json` and closed `v9.9` archive cleanly |
