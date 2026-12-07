# Phase 609 Verification (`CANARY-01`)

**Requirement:** `CANARY-01`
**Verdict:** `PASS` (`16/80` = `20.0%` vs `8/80` = `10.0%` frozen `Qwen/Qwen3.5-2B` base; `gains=9`, `losses=1`, one-sided McNemar `p = 0.01074 < 0.05`)

## Mix Provenance (`contracts/reports/mens-rust-onpolicy-2b-v103-provenance.json`)
- `total_rows: 305`, `anchor_rows: 45`, `sft_only_rows: 260`, `orpo_paired_rows: 255` (`compile_fail: 152`, `parse_fail: 29`, `test_fail: 74`)
- `dropped_firewall: 0`, `dropped_tok_cap: 2`, `truncated_at_seq_len: 0`, `tokenizer_used: true`

## Fresh `rust_bench` Evaluation (`NO --resume`)
```text
✓ rust_bench: 16/80 passed (20.0%) [cached=0, generated=80] -> mens/runs/v103-rust-2b-canary/suite_report.rust_bench.json
```
Paired contingency vs `mens/runs/v99_baselines/qwen35_2b/suite_report.rust_bench.json` (`8/80`):
- `both_pass: 7`, `gains (b): 9`, `losses (c): 1`, `both_fail: 63` (`regressed: [rust_08_run_length_encode]`)
- `base_compile_failed: 58` -> `adapter_compile_failed: 43` (`compile_failed_delta: -15`)
- `base_tests_failed: 13` -> `adapter_tests_failed: 20`

## Eval Gate Output (`mens/runs/v103-rust-2b-canary/gate_receipt.json`)
```text
  ✓ leakage: no bench-answer / corpus-completion n-gram overlap detected (8 suite(s), 21 file(s))
  ✓ supervised_ratio: supervised_ratio 65.7% >= 10.0%
  ✓ suite.rust_bench: passed (n=80, pass_rate=0.200, base_rate=0.100)

  ✓ All blocking gates passed.
  Receipt: mens/runs/v103-rust-2b-canary/gate_receipt.json
  ⚠ HF auto-publish is off (`VOX_MENS_HF_SYNC=0` or `--no-hf-sync`)
```
