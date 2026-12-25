# `v9.9` / `v10.3` / `v11` Receipt-Backed Re-Gate Postmortem (`CANARY-02`)

**Date:** 2026-12-17  
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)  
**Attempt Accounting:** `AttemptStatus::ReGateOnly` — **0 attempts burned** per Decision `D-1`  
**Machine-Readable Ledger:** [V99-REGATE-POSTMORTEM.json](V99-REGATE-POSTMORTEM.json)

---

## 1. Executive Summary

Re-evaluating all recorded run directories, paired `suite_report.*.json` files, `gate_receipt*.json` files, `training_manifest.json` files, and `mens/runs/hub_cards/vox-mens-index/ladder_index.json` strictly from on-disk artifacts under `v11.8` `relative_gate` rules (`alpha = 0.05` two-sided exact McNemar, `b_only <= 3` regression ceiling, `n >= 105` / `>= 80%` power target, and `lint_gate_policy` anti-gaming checks) yields four core findings:

1. **All 5 `v9.9` Harness v2 runs (`0.8B`, `2B`, `4B`, `9B`, `27B`) fail strict `relative_gate` + policy lint despite 4 legacy `overall_passed: true` receipts.**
   - Every `mens/config/eval-gates-harness-v99-*.yaml` policy fails `lint_gate_policy`: `min_pass_rate: 0.0` appears on `patch_edit` and `skill_dispatch` (`0.8B`) and `condense` (`4B`); `min_pass_rate` is set **below `observed_base_rate`** on 2 to 4 sub-suites per rung; and `max_mcnemar_p: 1.01` (`>= 1.0`) disables significance on all 6 sub-suites.
   - `v99-harness-v2-2b` (`gate_receipt.json` `overall_passed: true`) had **0.0 pp lift** on `agent_episodes` (`36/72` vs `36/72`, `b_only=14, c_only=14, p=1.0`), only passing because `eval-gates-harness-v99-2b.yaml` lowered `min_pass_rate` to `0.45` below the `0.50` base rate; its `eval-gates-harness-v98.yaml` receipt (`gate_receipt.harness.json`) failed.
   - Under the strict canary regression ceiling (`b_only <= 3`), all 5 `harness_combined` (`n=200`) runs violate `b_only <= 3` (`b_only = 7, 20, 13, 12, 30`). Notably, `v99-harness-v2-4b` (`b_only=13, c_only=31, p=0.00956`) and `v99-harness-v2-9b` (`b_only=12, c_only=34, p=0.00164`) achieved `p < 0.05` on `harness_combined`, whereas `v99-harness-v2-27b` **regressed** `-5.0 pp` on `harness_combined` (`b_only=30, c_only=20, p=0.2026`) and `-25.0 pp` on `agent_episodes` (`b_only=21, c_only=3, p=0.000277`).
2. **Legacy one-sided McNemar receipts misclassified underpowered `v10.3` `2B` Rust runs as `Fail` instead of `Inconclusive`.**
   - `v103-rust-2b-arm-a` (`18/80` vs `8/80`, `+12.5 pp`, `b_only=1, c_only=11`, two-sided `p=0.006348`) and `v103-rust-2b-canary` (`16/80` vs `8/80`, `+10.0 pp`, `b_only=1, c_only=9`, two-sided `p=0.021484`) **Pass** `relative_gate` (with a `-25`-item power deficit vs `n >= 105`).
   - `v103-rust-2b-arm-b` and `v103-rust-2b-arm-d` (`14/80` vs `8/80`, `+7.5 pp`, `b_only=2 <= 3, c_only=8`) reported one-sided `p=0.05469` in legacy receipts; exact two-sided McNemar gives `p=0.109375`, and at `n=80 < 105` (power `0.6168 < 0.80` at `+12 pp, d=0.20`) `relative_gate` classifies both as **`Inconclusive`**, not `Fail`.
   - Every `4B` Rust run (`v99-rust-4b-v4..v7`, `v103-rust-4b-v1..v2`, `v112-rust-4b-v1`, `v113-rust-4b-v1`, `v114-rust-4b-v1`, `v115-rust-4b-rpo-v1`, `v115-rust-4b-smart-v1`) violates `b_only <= 3` (`b_only` from `5` to `14`) and fails.
3. **`v11` `vox-lang` / `vox-arch` / `ui-interop` runs show severe preflight violations, missing receipts, and one high-lift `vuv_v2_bench` result.**
   - `v11-vox-lang-0_8b-cov-r2`, `v11-vox-lang-0_8b-bento-r2`, `v11-vox-lang-0_8b-ctrl`, `v11-vox-lang-0_8b-ctrl-r2`, `v11-vox-lang-4b-cov`, `v11-vox-lang-4b-cov-r2`, and `v11-vox-lang-4b-v2` have **no `suite_report` or `gate_receipt.json`** on disk (`GateBookkeeping`).
   - `v11-vox-lang-4b-fw-r2` achieves `49/64` (`76.56%`) vs `5/64` (`7.81%`, `+68.75 pp`, `b_only=1, c_only=45, p < 1e-11`) on `vuv_v2_bench`, but `vuv_v2_heldout` is `n=24` (`14/24 = 58.33%`, no paired base file), and `vuv_shells` scored `1/8` (`Undefined variable: scroll_region`).
   - `v11-vox-lang-4b` collapsed to `0/64` (`0.0%` vs `7.81%` base, `b_only=5 > 3`) with `--use-rslora` on `rank=16` (`HyperparametersOrScale`).
4. **Hub `ladder_index.json` reports `passed` / `in_sync` for 3 absent local run directories.**
   - `mens/runs/hub_cards/vox-mens-index/ladder_index.json` lists `"gate_status": "passed"` for `0.8B`, `2B`, `4B`, `9B`, `27B`, but `mens/runs/qwen3.5-0.8b`, `mens/runs/qwen3.5-2b`, and `mens/runs/qwen3.8-27b` do not exist on disk. Only `mens/runs/qwen3.5-4b` (`42/52` vs `1/52`, `b_only=0, c_only=41, p=9.09e-13`) and `mens/runs/qwen3.5-9b` (`40/52` vs `9/52`, `b_only=2, c_only=33, p=3.67e-8`) have on-disk `heldout_bench` evidence (`n=52 < 105`, and both trained with `alpha=8.0, rank=16, --use-rslora`).

---

## 2. `v9.9` Harness v2 Ladder Re-Gate (`0.8B` -> `27B`)

All five rungs were evaluated on `harness_combined` (`n=200`) and its six constituent sub-suites (`agent_episodes` `n=72`, `vox_native` `n=36`, `patch_edit` `n=24`, `injection_resist` `n=24`, `skill_dispatch` `n=24`, `condense` `n=20`). Only `harness_combined` meets `n >= 105` (exact power `0.9704` at `+12 pp`, `20%` discordant rate); every sub-suite has a power deficit of `33` to `85` items (`power` from `0.0480` at `n=20` to `0.5564` at `n=72`).

| Run (`mens/runs/...`) | Rung | `harness_combined` (`n=200`) Base -> Cand (`Delta`) | `(a, b_only, c_only, d)` | 2-Sided `p` | Sub-Suite `min_pass_rate` Violations | `b_only <= 3` Violated? | Legacy Receipt (`v99` / `v98`) | `v11.8` Verdict | Primary `DiagnosisClass` |
|---|---|---|---|---|---|---|---|---|---|
| `v99-harness-v2-0_8b` | `0.8B` | `11.0% -> 44.0%` (`+33.0 pp`) | `(15, 7, 73, 105)` | `< 1e-12` | `patch_edit=0.0`, `skill_dispatch=0.0`; 2 floors `< base` | Yes (`b=7`; `injection_resist b=4`) | `pass` / `fail` | **Fail** | `GateBookkeeping` |
| `v99-harness-v2-2b` | `2B` | `41.5% -> 58.0%` (`+16.5 pp`) | `(63, 20, 53, 64)` | `0.000142` | 4 floors `< base` (`agent_episodes 0.45 < 0.50`) | Yes (`b=20`; `agent_episodes b=14`) | `pass` / `fail` | **Fail** | `GateBookkeeping` |
| `v99-harness-v2-4b` | `4B` | `58.0% -> 67.0%` (`+9.0 pp`) | `(103, 13, 31, 53)` | `0.009560` | `condense=0.0`; 4 floors `< base` | Yes (`b=13`; `agent_episodes b=11`) | `pass` / `fail` | **Fail** | `GateBookkeeping` |
| `v99-harness-v2-9b` | `9B` | `62.5% -> 73.5%` (`+11.0 pp`) | `(113, 12, 34, 41)` | `0.001641` | 4 floors `< base` | Yes (`b=12`; `agent_episodes b=4`) | `pass` / `pass` | **Fail** | `GateBookkeeping` |
| `v99-harness-v2-27b` | `27B` | `78.5% -> 73.5%` (`-5.0 pp`) | `(127, 30, 20, 23)` | `0.202639` | 4 floors `< base` | Yes (`b=30`; `agent_episodes b=21`, `inj b=4`) | `fail` / `fail` | **Fail** | `HyperparametersOrScale` |

Note on `v99-harness-v2-4b`: `crates/vox-eval/src/relative_gate.rs` includes a unit-test fixture (`v9_9_4b_harness_exact_p_and_pass_when_max_regressions_allows`) showing `b=13, c=31` (`p = 0.0096`) passes only if `max_regressions >= 13`; under the `v11.8` canary ceiling `b_only <= 3` and `lint_gate_policy` (applied to `eval-gates-harness-v99-4b.yaml`), the recorded `v9.9` receipt fails.  
Note on `v99-harness-v2-27b`: `training_manifest.json` records `rank=16, alpha=8.0` (`alpha/r = 0.5 < 1.0`), `--use-rslora`, `seq_len=1024 < 2048`, and `run_summary.json` records `capped=true` at `350` micro-steps (`44` optimizer steps, `final_loss_ema=0.8412`). Its `agent_episodes` sub-suite regressed `-25.0 pp` (`65/72 -> 47/72`, `b_only=21, c_only=3, p=0.000277`).

---

## 3. Rust Spoke Re-Gate (`v9.9` / `v10.3` / `v112`–`v115`, `rust_bench` `n=80`)

All `rust_bench` evaluations use `n=80`, leaving a **25-item power deficit** below `n >= 105` (exact power `0.6168` at `+12 pp`, `20%` discordant rate).

| Run (`mens/runs/...`) | Rung | Base -> Cand (`Delta`) | `(a, b_only, c_only, d)` | 2-Sided `p` | `b_only <= 3`? | Hyperparam / Preflight Flags | `v11.8` Verdict | `DiagnosisClass` |
|---|---|---|---|---|---|---|---|---|
| `v99-rust-0_8b` | `0.8B` | `0.0% -> 5.0%` (`+5.0 pp`) | `(0, 0, 4, 76)` | `0.125000` | Yes (`0`) | Base `0/80` (`0.0%`) | **Inconclusive** | `CapacityLimit` |
| `v99-rust-4b-v4` | `4B` | `40.0% -> 30.0%` (`-10.0 pp`) | `(18, 14, 6, 42)` | `0.115318` | No (`14`) | `alpha=8, rank=16` (`0.5`) | **Fail** | `HyperparametersOrScale` |
| `v99-rust-4b-v5` | `4B` | `40.0% -> 35.0%` (`-5.0 pp`) | `(22, 10, 6, 42)` | `0.454498` | No (`10`) | `alpha=8, rank=16` (`0.5`); no receipt | **Fail** | `HyperparametersOrScale` |
| `v99-rust-4b-v6` | `4B` | `40.0% -> 30.0%` (`-10.0 pp`) | `(20, 12, 4, 44)` | `0.076813` | No (`12`) | No receipt | **Fail** | `DataContaminationOrCoverage` |
| `v99-rust-4b-v7` | `4B` | `40.0% -> 43.75%` (`+3.75 pp`) | `(25, 7, 10, 38)` | `0.629059` | No (`7`) | No receipt | **Fail** | `DataContaminationOrCoverage` |
| `v103-rust-2b-arm-a` | `2B` | `10.0% -> 22.5%` (`+12.5 pp`) | `(7, 1, 11, 61)` | `0.006348` | Yes (`1`) | SFT (`orpo=0.0`); `n=80 < 105` | **Pass** | — |
| `v103-rust-2b-canary` | `2B` | `10.0% -> 20.0%` (`+10.0 pp`) | `(7, 1, 9, 63)` | `0.021484` | Yes (`1`) | `orpo=0.15`; `n=80 < 105` | **Pass** | — |
| `v103-rust-2b-arm-b` | `2B` | `10.0% -> 17.5%` (`+7.5 pp`) | `(6, 2, 8, 64)` | `0.109375` | Yes (`2`) | Legacy 1-sided `p=0.05469`; `n=80 < 105` | **Inconclusive** | `HyperparametersOrScale` |
| `v103-rust-2b-arm-d` | `2B` | `10.0% -> 17.5%` (`+7.5 pp`) | `(6, 2, 8, 64)` | `0.109375` | Yes (`2`) | `orpo=0.35`; legacy 1-sided `p=0.05469` | **Inconclusive** | `HyperparametersOrScale` |
| `v103-rust-4b-v1` | `4B` | `40.0% -> 42.5%` (`+2.5 pp`) | `(26, 6, 8, 40)` | `0.790527` | No (`6`) | `min_pass_rate 0.44` missed | **Fail** | `DataContaminationOrCoverage` |
| `v103-rust-4b-v2` | `4B` | `40.0% -> 38.75%` (`-1.25 pp`) | `(26, 6, 5, 43)` | `1.000000` | No (`6`) | `orpo=0.15` | **Fail** | `HyperparametersOrScale` |
| `v112-rust-4b-v1` | `4B` | `40.0% -> 36.25%` (`-3.75 pp`) | `(27, 5, 2, 46)` | `0.453125` | No (`5`) | — | **Fail** | `DataContaminationOrCoverage` |
| `v113-rust-4b-v1` | `4B` | `40.0% -> 37.5%` (`-2.5 pp`) | `(24, 8, 6, 42)` | `0.790527` | No (`8`) | — | **Fail** | `DataContaminationOrCoverage` |
| `v114-rust-4b-v1` | `4B` | `40.0% -> 38.75%` (`-1.25 pp`) | `(25, 7, 6, 42)` | `1.000000` | No (`7`) | — | **Fail** | `DataContaminationOrCoverage` |
| `v115-rust-4b-rpo-v1` | `4B` | `40.0% -> 31.25%` (`-8.75 pp`) | `(20, 12, 5, 43)` | `0.143463` | No (`12`) | `--use-rslora` (`r=16`), `capped=true` | **Fail** | `HyperparametersOrScale` |
| `v115-rust-4b-smart-v1` | `4B` | `40.0% -> 35.0%` (`-5.0 pp`) | `(20, 12, 8, 40)` | `0.503445` | No (`12`) | `--use-rslora` (`r=16`), `kl=0.05` | **Fail** | `HyperparametersOrScale` |

---

## 4. `v11` Spokes & Legacy Ladder (`vox-lang`, `vox-arch`, `ui-interop`, `qwen3.5-*`)

| Run (`mens/runs/...`) | Spoke / Rung | Suite (`n`) | Base -> Cand (`Delta`) | `(a, b_only, c_only, d)` | 2-Sided `p` | `v11.8` Verdict | `DiagnosisClass` | Key Findings |
|---|---|---|---|---|---|---|---|---|
| `v11-vox-lang-0_8b-cov` | `vox-lang` `0.8B` | `vuv_v2_bench` (`64`) | `15.63% -> 12.50%` (`-3.13 pp`) | `(0, 10, 8, 46)` | `0.814529` | **Fail** | `DataContaminationOrCoverage` | `b_only=10 > 3`, `seq_len=1024`, no receipt |
| `v11-vox-lang-0_8b-cov-r2` | `vox-lang` `0.8B` | — | — | — | — | **Fail** | `GateBookkeeping` | No `suite_report` or `gate_receipt.json`; `seq_len=1024` |
| `v11-vox-lang-0_8b-bento-r2` | `vox-lang` `0.8B` | — | — | — | — | **Fail** | `GateBookkeeping` | No `suite_report` or `gate_receipt.json`; `seq_len=1024` |
| `v11-vox-lang-0_8b-ctrl` | `vox-lang` `0.8B` | — | — | — | — | **Fail** | `GateBookkeeping` | No `suite_report` or `gate_receipt.json`; `seq_len=1024` |
| `v11-vox-lang-0_8b-ctrl-r2` | `vox-lang` `0.8B` | — | — | — | — | **Fail** | `GateBookkeeping` | No `suite_report` or `gate_receipt.json`; `seq_len=1024` |
| `v11-vox-lang-4b` | `vox-lang` `4B` | `vuv_v2_bench` (`64`) | `7.81% -> 0.00%` (`-7.81 pp`) | `(0, 5, 0, 59)` | `0.062500` | **Fail** | `HyperparametersOrScale` | Complete collapse (`0/64`), `--use-rslora` (`r=16`) |
| `v11-vox-lang-4b-v2` / `-cov` | `vox-lang` `4B` | — | — | — | — | **Fail** | `GateBookkeeping` | Preflight + manifest only; `--use-rslora` (`r=16`) |
| `v11-vox-lang-4b-cov-r2` | `vox-lang` `4B` | — | — | — | — | **Fail** | `GateBookkeeping` | No `suite_report` or `gate_receipt.json`; `seq_len=1024` |
| `v11-vox-lang-4b-fw-r2` | `vox-lang` `4B` | `vuv_v2_bench` (`64`) / `heldout` (`24`) | `7.81% -> 76.56%` (`+68.75 pp`) | `(4, 1, 45, 14)` | `< 1e-11` | **Pass** (bench) / **Inconclusive** (heldout) | `DataContaminationOrCoverage` | `vuv_v2_heldout` `14/24` (`n=24 < 105`, unpaired); `vuv_shells` `1/8` (`scroll_region`) |
| `v11-vox-arch-9b` | `vox-arch` `9B` | `vox_arch_rust_bench` (`64`) / `rust_bench` (`80`) | `45.31% -> 53.13%` / `53.75% -> 48.75%` | `(26, 3, 8, 27)` / `(28, 15, 11, 26)` | `0.226563` / `0.557197` | **Fail** | `HyperparametersOrScale` | `rust_bench` guard regressed (`b_only=15 > 3`); `--use-rslora` (`r=16`) |
| `v11-ui-interop-9b` | `ui-interop` `9B` | `polyglot_ui_interop_bench` (`64`) | `35.94% -> 40.63%` (`+4.69 pp`) | `(21, 2, 5, 36)` | `0.453125` | **Inconclusive** | `HyperparametersOrScale` | `n=64 < 105` (power `0.49`), `ui_to_vox_lift` `0/12`; `--use-rslora` (`r=16`) |
| `qwen3.5-4b` | `vox-lang` `4B` | `heldout_bench` (`52`) | `1.92% -> 80.77%` (`+78.85 pp`) | `(1, 0, 41, 10)` | `< 1e-12` | **Pass** (`n=52` caveat) | `HyperparametersOrScale` | `alpha=8, rank=16` (`0.5`), `--use-rslora`, `seq_len=1024`, `n=52 < 105` |
| `qwen3.5-9b` | `vox-lang` `9B` | `heldout_bench` (`52`) | `17.31% -> 76.92%` (`+59.62 pp`) | `(7, 2, 33, 10)` | `3.67e-8` | **Pass** (`n=52` caveat) | `HyperparametersOrScale` | `alpha=8, rank=16` (`0.5`), `--use-rslora`, `n=52 < 105` |

---

## 5. Actionable Takeaways for `G1..G5` Canary Execution (`CANARY-01`, `CANARY-03`, `CANARY-04`)

1. **Enforce `lint_gate_policy` before evaluation:** ban `0.0` usability floors, floors below `observed_base_rate`, and `max_mcnemar_p >= 1.0`.
2. **Require `n >= 105` primary suites** so neutral outcomes resolve cleanly instead of stalling in `Inconclusive` (`n=20..80` has `4.8%..61.7%` power at `+12 pp`, `20%` discordant rate).
3. **Eliminate `--use-rslora` at `rank=16` and `alpha/rank < 1.0`:** every `4B`/`9B`/`27B` failure with `--use-rslora` (`v99-harness-v2-27b`, `v11-vox-lang-4b`, `v115-rust-4b-rpo-v1`, `v115-rust-4b-smart-v1`) collapsed or regressed vs base; use `alpha/r = 2.0` (`r=16, alpha=32`) and `seq_len = 4096` via `scripts/mens-canary-pipeline.vox`.
4. **Emit receipts on every run:** un-gated runs (`v11-vox-lang-0_8b-cov-r2`, `v11-vox-lang-0_8b-bento-r2`, `v11-vox-lang-0_8b-ctrl*`, `v11-vox-lang-4b-cov-r2`) burned GPU wallclock without paired evaluation artifacts, and `ladder_index.json` must only mark rungs `passed` when local run directories and valid receipts exist.
