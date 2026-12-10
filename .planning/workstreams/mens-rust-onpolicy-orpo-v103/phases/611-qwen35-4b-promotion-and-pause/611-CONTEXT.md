# Phase 611 Context — Promote to `Qwen3.5-4B` & Hard Pause (`PROMO-01`)

- **Goal:** Apply the Phase 610 locked recipe (`--orpo-lambda 0.0 --anchor-weight 1.0 --include-orpo-pairs false`) to `Qwen/Qwen3.5-4B` on expanded pure-`4B` on-policy data (reusing v9.9's `315` verified `4B` rows + `4B` greedy rejected backfill + STaR Round 2 `--retry-failed` over unresolved tasks), evaluate fresh on `rust_bench` (`NO --resume`), gate against frozen `32/80` `4B` base using `mens/config/eval-gates-rust-v99-4b.yaml` (`>= 36/80`, McNemar `p < 0.05`, `--no-hf-sync`), then **pause immediately** for user review.
- **Constraints:** No ladder continuation (`0.8B`/`9B`/`27B`), always `--no-hf-sync`.
