# Phase 611 Verification — `PROMO-01`

**Result:** VERIFIED (Documented Gate Miss + Root-Cause; Hard Pause Honored)
**Policy:** `mens/config/eval-gates-rust-v99-4b.yaml` (`min_problem_count: 80`, `min_pass_rate: 0.44`, `max_mcnemar_p: 0.05`)

## Raw Tool Outputs

### 1. Training Completion (`task-39059`, `exit 0`, `59m27s`)
```text
[mens] Epoch 1/2 complete — mean train loss=0.1016 val_loss=0.0618 (122 steps, 17 val steps)
[mens] Epoch 2/2 complete — mean train loss=0.0886 val_loss=0.0603 (122 steps, 17 val steps)
[mens] Finalizing QLoRA adapter manifest v3 (rank=16, raw_alpha=16, effective_alpha=16, use_rslora=false)
[mens] Training complete — micro_steps=244 optimizer_steps=62 no_supervised_skip_rate=0.00% — adapter: /Users/brbrainerd/dev/vox/mens/runs/v103-rust-4b-v1/candle_qlora_adapter.safetensors
⚠️ HF auto-publish is off (`VOX_MENS_HF_SYNC=0` or `--no-hf-sync`)
```

### 2. Fresh `eval-spoke` (`task-39065`, `exit 0`, `19m36s`)
```text
✓ rust_bench: 34/80 passed (42.5%) [cached=0, generated=80] -> mens/runs/v103-rust-4b-v1/suite_report.rust_bench.json
```

### 3. `eval-gate` (`exit 1`)
```text
  Run dir: mens/runs/v103-rust-4b-v1
  Policy: mens/config/eval-gates-rust-v99-4b.yaml

  ✓ leakage: no bench-answer / corpus-completion n-gram overlap detected (8 suite(s), 21 file(s))
  ✓ supervised_ratio: supervised_ratio 65.3% >= 10.0%
  ✗ suite.rust_bench: overall pass_rate 0.4250 below min_pass_rate 0.4400; paired improvement over base not significant (gains=8, losses=6, p=0.39526 >= alpha=0.05000)

  ✗ Blocking gates failed.
  Receipt: mens/runs/v103-rust-4b-v1/gate_receipt.json
```

### 4. Paired Contingency & Failure Modes
- `base_passed`: `32` (`compile_failed=31`, `tests_failed=17`)
- `adapter_passed`: `34` (`compile_failed=30`, `tests_failed=16`)
- `gains`: `8` (`rust_06_word_frequency`, `rust_11_balanced_brackets`, `rust_16_parse_kv_pairs`, `rust_21_top_k_by_score`, `rust_26_document_workflow_fsm`, `rust_56_equal_range_bounds`, `rust_59_range_coverage_queries`, `rust_67_is_bipartite`)
- `losses`: `6` (`rust_02_count_vowels`, `rust_28_tokenize_expr`, `rust_44_kebab_slugify`, `rust_45_parse_ini_sections`, `rust_54_sliding_window_max`, `rust_69_interval_scheduling_max`)
- `both_pass`: `26`, `both_fail`: `40`

## Hard Pause Verification
- `--no-hf-sync` enforced on both `train` and `eval-gate`; no Hugging Face push performed.
- No ladder continuation (`0.8B`/`9B`/`27B`) and no unapproved `v2` training launched.

## Follow-Up Verification (`v103-rust-4b-v2`, User-Approved Option 1)
- Training (`task-39117`, `exit 0`, `1h13m26s`): `micro_steps=479 optimizer_steps=121 no_supervised_skip_rate=0.00% mean train loss=0.1688 val_loss=0.0652`.
- Fresh `eval-spoke` (`task-39123`, `exit 0`, `20m31s`): `31/80 passed (38.8%) [cached=0, generated=80]`.
- `eval-gate` (`exit 1`): `leakage` PASS, `supervised_ratio 88.4%` PASS, `suite.rust_bench` FAIL (`0.3875 < 0.4400; gains=5, losses=6, p=0.72559 >= 0.05`).
- Receipt: `mens/runs/v103-rust-4b-v2/gate_receipt.json` (`--no-hf-sync`).
