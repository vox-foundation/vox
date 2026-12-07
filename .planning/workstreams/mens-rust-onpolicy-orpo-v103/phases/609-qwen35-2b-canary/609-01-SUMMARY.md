# Phase 609 Summary — `Qwen3.5-2B` Canary (`CANARY-01`)

- **Phase:** 609 (`qwen35-2b-canary`)
- **Requirement:** `CANARY-01`
- **Status:** `complete` (**PASS**: `16/80` = `20.0%` vs `8/80` = `10.0%` base, paired `(b=9, c=1)`, one-sided McNemar `p = 0.01074 < 0.05`)

## Outcomes

1. **On-Policy 2B Harvest + Option 1 Rejected-Pair Alignment:**
   - Evaluated `Qwen/Qwen3.5-2B` across all `568` `curated_rust_v99` tasks in `target/dogfood_v103/rust_onpolicy_2b_rft/distill_ckpt.jsonl`: `76` pure-`2B` solved (`45` greedy anchors + `31` stochastic STaR wins incl. `26` with `2B` rejected), plus `451` failed tasks carrying `2B` on-policy `compile_fail`/`test_fail`/`parse_fail` rejected candidates.
   - Because pure `2B` alone yielded `< 100` unique kept rows (`~13.4%` raw solve ceiling on `568` tasks), materialized Option 1 checkpoint [rust_onpolicy_2b_option1_ckpt.jsonl](file:///Users/brbrainerd/dev/vox/target/dogfood_v103/rust_onpolicy_2b_option1_ckpt.jsonl) (`307` Qwen3.5-native rows): `45` `2B` greedy anchors + `31` `2B` stochastic wins + `231` `rustc`-verified `Qwen3.5-4B` `chosen` trajectories paired 1:1 with `2B`'s own on-policy `rejected_attempts`.
2. **Mix (`Arm C`: `orpo_lambda=0.15`, `anchor_weight=1.5`):**
   - Built `target/dogfood_v103/rust_2b_mix_canary/train.jsonl` (`305` rows: `45` anchors, `260` SFT, `255` ORPO pairs — `compile_fail=152`, `parse_fail=29`, `test_fail=74`; `dropped_firewall=0`, `dropped_tok_cap=2`, `truncated_at_seq_len=0`). Archived provenance to `contracts/reports/mens-rust-onpolicy-2b-v103-provenance.json`.
3. **Training (`mens/runs/v103-rust-2b-canary`):**
   - `142` optimizer steps (`562` micro-steps, `epochs=2`, `rank=16`, `alpha=16`, `lr=1.5e-5`, `grad_accum=4`, `warmup=8`, `orpo_lambda=0.15`, `wall_secs=1508.57s`, `peak_metal_allocated_bytes=12373228482`, `no_supervised_skip_rate=0.00%`, `orpo_steps=483`, epoch mean train loss `0.3250 -> 0.2674`, val loss `0.1517 -> 0.1491`).
4. **Fresh Evaluation & Gate (`eval-gates-rust-v103-2b.yaml`):**
   - Fresh `eval-spoke` (`temperature=0`, `seed=42`, `max_tokens=1024`, `cached=0, generated=80`): `16/80 (20.0%)` vs frozen `2B` base `8/80 (10.0%)` (`gains=9, losses=1, both_pass=7, both_fail=63`, one-sided exact McNemar `p = 0.01074`).
   - Compiler error reduction: `base_compile_failed=58` -> `adapter_compile_failed=43` (`compile_failed_delta = -15`).
   - `mens eval-gate --policy mens/config/eval-gates-rust-v103-2b.yaml --no-hf-sync`: `exit 0` (`leakage`, `supervised_ratio 65.7% >= 10.0%`, `suite.rust_bench passed`).
