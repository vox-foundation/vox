# Live `0.8B` Canary Execution Report (`G1 -> G2 -> G4 -> G5-500` Smoke)

**Date:** 2026-12-17  
**Host:** Apple M5 Max (`silicon-gpu-metal`, `50.5 GiB` usable Metal budget)  
**Model Rung:** `Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17`  
**Verdict:** **NO-GO for `>= 2B` or multi-epoch runs until Eval Bug #5 (greedy `temperature=0.0` repetition loops on Qwen3.5-0.8B) is resolved.**  
**Compute Saved:** Caught and resolved 4 real pipeline/data/plugin bugs plus diagnosed 1 critical decoding blocker in `< 10` minutes of real compute — avoiding hours of wasted `1500`/`5000`/`>= 2B` training and blocked gate runs.

---

## 1. Stage-by-Stage Real Receipts

| Stage | Outcome | Key Measured Telemetry & Artifacts |
|---|---|---|
| **G1 Preflight & Probe** | **PASS** | `vox ci spoke-policy-guard` exited `0` (`spoke-policy-guard OK`). `mens probe --detailed --model Qwen/Qwen3.5-0.8B`: `Apple M5 Max`, working set `57.4 GiB`, usable budget `50.5 GiB`, cached snapshot `2fc06364715b967f1860aea9cf38778875588b17` (`1.6 GiB`), `verdict: FITS`. |
| **G2 Dataset Build (`rows_500`)** | **PASS (after Fix #1)** | [build_report.json](../../../../../../mens/data/canary/vox-lang/rows_500/build_report.json): `input_rows=3952`, `quarantined`: `compiler_admission_failed=189`, `react_jsx_contamination=26`, `heldout_firewall_four_layer=119`, `heldout_firewall_borderline=61`, `structural_dedup_pruned=2011`. Final: `500` rows (`core=350` [`227` real `.vox` + `123` balanced water-filled gapfill], `edge_or_repair=100`, `refusal_or_clarification=50`), `anchor_ratio=0.0`, all `51` canonical VUV v2 primitives `>= 4` occurrences (`train_blake3: 6b213a6fdd61c8f149f3d186ad9ef40454c163d7abc34ab829c069ca13ceea47`). |
| **G4 `0.8B` Metal Sanity Probe** | **PASS (after Fixes #2–#3)** | [run_summary.json](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/run_summary.json) & [train-record.json](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/train-record.json): `126.05s` wall (`max_runtime_secs=120`), `6` optimizer steps (`48` micro-steps, `49,660` tokens), loss `2.3293 -> 1.3361` EMA (`avg=1.5179`), `16,601 MiB` peak Metal allocation, `no_supervised_skip_rate=0.0%` (`0` skipped/NaN/OOB), `54M` [candle_qlora_adapter.safetensors](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/candle_qlora_adapter.safetensors). |
| **G5-500 Eval Smoke** | **BLOCKED ON BUG #5 (after Fix #4)** | `eval-spoke --spoke vuv_v2_bench --limit 5` ([suite_report.vuv_v2_bench.smoke5.json](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/suite_report.vuv_v2_bench.smoke5.json)): `0/5` (`1m46s`, `80.5 tok/s` decode, `2304` KV prefix-cache tokens reused, `truncation_rate=0.8`). `eval-reasoning-compare --slices vox_think --sequential`: `0/9` before intentional abort (`20s/item` hitting `2048` tokens at `98.5–103.0 tok/s`). `eval-gate` ([gate_receipt.json](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/gate_receipt.json)): `leakage` & `supervised_ratio` (`15.7% >= 10.0%`) passed; fail-closed on missing `eval_local_report.json` / `benchmark_passatk.json`. |

---

## 2. Five Real Issues Caught by the `0.8B` Canary

1. **Bug #1 (G2 Corpus Crowd-Out — FIXED):**
   - **Symptom:** On `rows_500`, `min_vuv_primitive_count=15` generated `484` synthetic `v118_gapfill_*` stubs that matched `helps_floor` ahead of real `.vox` modules, crowding out real corpus data to `320/350` Core slots (`91.4%` synthetic, leaving only `30` real Core rows) while still starving `36` primitives below floor.
   - **Fix:** Updated [build_spoke_dataset.rs](../../../../../../crates/vox-ml-cli/src/commands/corpus/build_spoke_dataset.rs) (`selected_core`) to reserve `>= 65%` of `target_core` (`227` rows at `500`) for real non-gapfill `.vox` rows and fill the remaining synthetic budget via min-count water-filling across all `51` canonical VUV v2 primitives. Verified with `cargo test -p vox-ml-cli build_spoke_dataset` (`8/8` passed, including `preserves_real_core_share_when_gapfill_and_plentiful_real_rows_compete`).

2. **Bug #2 (Stale `mens-candle-metal` Plugin Binary — FIXED):**
   - **Symptom:** `mens train --device metal` aborted immediately because the installed plugin under `~/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0/` had a stale SHA3-256 relative to the fresh release build.
   - **Fix:** Synced by hand via `./target/release/vox-ml-cli mens sync-local-plugin --plugin mens-candle-metal` (`abi_or_format_version=13`). **Not in the script:** an earlier version of this report said a `G1:sync-local-plugin` step was added to [mens-canary-pipeline.vox](../../../../../../scripts/mens-canary-pipeline.vox); no such step exists. On Darwin, run the sync command by hand before G4 after any plugin rebuild.

3. **Bug #3 (G4 sanity check read the wrong fields — FIXED in Rust, not in the script):**
   - **Symptom:** the G4 sanity check used during the live run read non-existent `steps_executed` / `final_loss` keys instead of the `vox_mens_run_summary_v1` fields (`optimizer_step_count`, `final_loss_ema`). An earlier version of this report placed a `verify_g4_sanity` function in the script; the committed script never had one.
   - **Fix (2026-12-17 reconciliation):** G4 is now checked by `vox mens canary verify-g4` (`crates/vox-ml-cli/src/commands/mens/canary.rs`), which reads `optimizer_step_count` and `final_loss_ema` from `run_summary.json` and the first step loss from `telemetry.jsonl`, and fails unless there are `>= 32` optimizer steps and a `>= 10%` loss drop. Under that rule the G4 run in the table above (`6` optimizer steps) **fails**; the script now runs G4 at `--batch-size 1 --grad-accum 1` so the 120 s cap yields about 46 optimizer steps at the measured ~2.6 s/step.

4. **Bug #4 (Missing `eval-local` Before `eval-gate` — FIXED 2026-12-17):**
   - **Symptom:** Stage G5 jumped directly from `eval-reasoning-compare` to `eval-gate`, causing `anti_stub` (`eval_local_report.json`) and `pass_at_k` (`benchmark_passatk.json`) blocking failures on every `vox-lang` run ([gate_receipt.json](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/gate_receipt.json)).
   - **Fix:** [mens-canary-pipeline.vox](../../../../../../scripts/mens-canary-pipeline.vox) now runs `G5:eval-local` (`-o <run>/eval_local_report.json`, which also writes `benchmark_passatk.json`) before `G5:eval-gate` when `spoke is "vox-lang"`. **Not in the script:** `VOX_CANARY_MAX_STAGE`, `--report-out`/`--quarantine-out` and release Metal binary resolution, which an earlier version of this report listed; none were ever added.

5. **Bug #5 (Greedy `temperature=0.0` Repetition Loops in Qwen3.5-0.8B Eval — OPEN BLOCKER BEFORE SCALING):**
   - **Evidence:**
     - [suite_report.vuv_v2_bench.smoke5.ckpt.jsonl](../../../../../../mens/runs/canary-vox-lang-0.8B-g4/suite_report.vuv_v2_bench.smoke5.ckpt.jsonl): `4/5` items (`vuv_shell_01/03/04/05`) hit `completion_tokens=2048` (`stop_reason=max_tokens`) repeating `state active_...` identifiers (`vuv_shell_02` terminated cleanly at `134` tokens / `2.13s`).
     - [vox_think-49f5f1d89e07e0f4.jsonl](../../../../../../mens/runs/reasoning_compare/checkpoints/db1a422ce03b7b12/vox_think-49f5f1d89e07e0f4.jsonl): Even unadapted `Qwen/Qwen3.5-0.8B` base (`seed=0`, `temperature=0.0`) hit `2048` tokens on all `9/9` inspected `vox_think` items (`"Wait, let me recheck the cents function..."` looping inside `<think>`).
   - **Next Action Before Any `1500`/`5000`/`>= 2B` Run:** Add presence/repetition penalty (or Qwen3.5 non-greedy recommended decoding / `<think>` token budget cap) in the eval generator and re-verify on the `5`-item `vuv_v2_bench` and `vox_think` smoke tests before running full `500`-row G5 training (`~22 min` estimated on `0.8B` Metal at `batch=1, seq_len=4096`) or larger rungs.

---

## 3. What the script contains now (reconciled 2026-12-17)

The live run above used a hand-driven sequence, not the committed script. As of this reconciliation, `scripts/mens-canary-pipeline.vox` (`vox check` passes) does this, and every gate between stages is a `vox mens canary` subcommand that exits non-zero to stop the pipeline:

| Stage | Command | Gate |
|---|---|---|
| G1 | `vox ci spoke-policy-guard`, `mens probe --detailed` | exit code |
| G2 | `mens corpus build-spoke-dataset` at 500 / 1500 / 5000 rows (first seed) | exit code |
| per seed (`VOX_CANARY_SEEDS`, default `42,43,44`) | | |
| pre-train | `mens canary check` | LoRA audit (alpha/r == 2.0 at r 16/32, no rsLoRA below r 64, effective batch <= 16), 4B floor recipe for vox-arch/harness (kl-beta, diff-focus weight from `build_report.json`, anchor ratio), attempt ledger not locked |
| G4 | `mens train` (batch 1, grad-accum 1, 120 s cap) then `mens canary verify-g4` | >= 32 optimizer steps, >= 10% loss drop |
| G5 per cut | `mens train`, `eval-reasoning-compare --sequential --out`, `mens canary curve`, `eval-local` (vox-lang), `eval-gate` | curve halts on `early_fail` or a lift < 2 pp versus the previous cut |
| CANARY-03 | `mens canary three-seed` | verdict Pass on every seed, b_only <= 3, 0 skipped SyntaxSpans, spread <= 7.7 pp |
| CANARY-05/06 | `mens canary decide` | primary n >= 105, sealed split disjoint by item id and Pass before the RLVR trigger; writes `mens/runs/ledger/<spoke>__<rung>.decision.json` with `fresh_prompts_only` when RLVR cleanup is triggered |
| GATE-13..15 | `mens canary record` | appends to `mens/runs/ledger/<spoke>__<rung>.json`; refuses a 4th completed attempt, anything after `capacity_limit`, and a failed attempt without a diagnosis |

Still open:

- **No producer for the receipts.** `three-seed` and `decide` read `<run>/canary_receipt.json` and `<run>/sealed_canary_receipt.json` (`vox_mens_canary_receipt_v1`: `verdict`, `primary` paired counts, `item_ids`, `skipped_syntax_spans`, residual leakage rates). Nothing writes them yet, so a real run stops at `CANARY-03:three-seed` until the relative-gate eval emits them.
- **diff-focus weight is not applied to vox-arch/harness data.** Only `rust_spoke_mix` has it. `canary check` reads it from `build_report.json` and treats a missing value as 1.0, so the 4B floor canary for those spokes is refused until `build-spoke-dataset` applies and reports it.
- **Bug #5** (greedy decoding loops) is unchanged; the NO-GO verdict above stands.
- **GPU runs are operator-only.** Run `VOX_CANARY_DRY_RUN=0 vox run scripts/mens-canary-pipeline.vox` on the Metal or CUDA host; the default (`VOX_CANARY_DRY_RUN=1`) only prints the commands.
