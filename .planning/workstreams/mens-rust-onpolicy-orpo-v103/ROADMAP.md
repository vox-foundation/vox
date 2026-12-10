# Milestone v10.3 Roadmap — On-Policy Rust Spoke: Verified Optimizations, ORPO, Anchors & Small-Model Canary

**Goal:** Produce a Rust spoke adapter that beats its frozen base on `rust_bench` with McNemar `p < 0.05`, using a combined on-policy recipe (STaR + anchors + ORPO) that is first confirmed working end-to-end without training, then proven on a `Qwen3.5-2B` canary, tuned, and only then promoted to `Qwen3.5-4B`.

**Gate rule:** Phases 609–611 cannot start until Phase 608 (VERIFY-01) passes.

| Phase | Title | Status | Requirements | Scope |
|---|---|---|---|---|
| **605** | Land Verified Fixes & Plugin Drift Guard | `complete` | LAND-01, GUARD-01 | Re-run scoped tests on the uncommitted v9.9 fixes; user/driver commits them in scoped commits; add installed-plugin SHA3 guard + one-command install path so a stale dylib can never silently serve again |
| **606** | On-Policy ORPO: Rejected Capture + Trainer Loss | `complete` | ORPO-01, ORPO-02, ORPO-03 | Record failing attempts in `distill-rust-rft`; add `--orpo-lambda` ORPO objective to Metal `candle_qlora_train` (CUDA compiles); unit tests for loss math, `λ=0` == SFT, gradient direction, no pair leakage |
| **607** | Anchors, STaR Round 2 & Mix Builder | `complete` | DATA-01, DATA-02, DATA-03 | Base-greedy anchor set; `--retry-failed` round-2 sampling; one mix builder (SFT + anchors + ORPO pairs) with provenance, `0` firewall overlap, `0` truncation. Code + tests only — no large sampling runs yet |
| **608** | Pre-Training Confirmation Gate (no full training) | `complete` | VERIFY-01 | All scoped tests; ≤10-step smoke train on `0.8B` with finite SFT+ORPO loss and non-zero delta; guarded serving round-trip shows outputs differ from base; plugin guard passes. **Blocks 609–611** |
| **609** | `Qwen3.5-2B` Canary (combined recipe) | `complete` | CANARY-01 | Harvest 2B on-policy SFT rows, rejected pairs, and anchors from 2B itself; train; fresh `rust_bench` eval; gate vs `8/80` base with new `eval-gates-rust-v103-2b.yaml` |
| **610** | Improve Outcomes: 2B Ablations & Recipe Lock | `complete` | TUNE-01 | Pre-registered grid (ORPO `λ` × anchor weight) on 2B; pick the recipe with most wins and fewest regressions; write findings doc under `docs/src/architecture/` |
| **611** | Promote to `Qwen3.5-4B` & Pause | `complete` | PROMO-01 | Apply locked recipe to 4B (reuse v9.9 on-policy data + 4B pairs/anchors); gate `>= 36/80`, `p < 0.05`; **pause for user review** — no ladder continuation, no HF sync |

## Phase Details

### 605 — Land Verified Fixes & Plugin Drift Guard
- **Success criteria:**
  1. Scoped tests pass on the current tree: `vox-corpus rust_v98_exec`, `vox-plugin-mens-candle-core`, `vox-plugin-mens-candle-metal --lib`, `vox-populi mens::hub` + `domain_profiles`, `vox-ml-cli distill_rust_rft` + `eval_spoke`, `cargo check -p vox-plugin-mens-candle-cuda`.
  2. Verified fixes are committed in scoped commits by the user/driver (agent prepares the file lists and messages only).
  3. Running eval/train with a stale installed dylib fails with an error naming both SHA3s and the install command; after install, the same command runs.

### 606 — On-Policy ORPO
- **Success criteria:**
  1. A distill run on a toy/limited task set writes `rejected` attempts with failure class into the checkpoint and materializes `(prompt, chosen, rejected)` rows.
  2. `--orpo-lambda 0` training loss equals current SFT loss on the same batch (bit-for-bit in test).
  3. Toy-model unit test: one optimizer step raises chosen and lowers rejected length-normalized log-prob.

### 607 — Anchors, STaR Round 2 & Mix Builder
- **Success criteria:**
  1. Anchor builder emits only base-greedy, `rustc`-verified solutions, tagged `data_slice=anchor`.
  2. `--retry-failed` resamples only non-kept tasks and preserves kept rows.
  3. Mix provenance reports per-source counts, `dropped_firewall=0`, `dropped_tok_cap=0`.

### 608 — Pre-Training Confirmation Gate
- **Success criteria:** all four VERIFY-01 checks recorded with raw output in the phase verification file. Any failure → fix in 605–607 scope and re-run 608; no 609 until green.

### 609 — 2B Canary
- **Success criteria:** fresh `rust_bench` report + `gate_receipt.json` for the 2B adapter; regressions-vs-base and `compile_failed` delta reported alongside pass count and McNemar `p`.

### 610 — Improve Outcomes
- **Success criteria:** every ablation arm evaluated under identical decode settings; locked recipe documented with all arm results.

### 611 — Promote to 4B & Pause
- **Success criteria:** `eval-gate` exit `0` against `eval-gates-rust-v99-4b.yaml`, or a documented miss with root-cause; then stop and report.
