# Phase 609 Context — `Qwen3.5-2B` Canary (`CANARY-01`)

- **Goal:** Prove the combined v10.3 on-policy recipe (greedy anchors + stochastic STaR + on-policy rejected ORPO pairs) end-to-end on `Qwen/Qwen3.5-2B` against its frozen `8/80` `rust_bench` base before tuning (`Phase 610`) and `4B` promotion (`Phase 611`).
- **Precondition:** Phase 608 (`VERIFY-01`) passed (`4/4` empirical checks green).
- **Gate Target (`eval-gates-rust-v103-2b.yaml`):** `min_problem_count: 80`, `min_pass_rate: 0.175` (`>= 14/80`), `max_mcnemar_p: 0.05` vs `mens/runs/v99_baselines/qwen35_2b/suite_report.rust_bench.json` (`8/80`).
- **Reporting Requirements:** Record fresh `rust_bench` pass rate, paired `(b gains, c regressions)` vs `8/80` base, `compile_failed` delta, McNemar `p`, and `eval-gate --no-hf-sync` output.
