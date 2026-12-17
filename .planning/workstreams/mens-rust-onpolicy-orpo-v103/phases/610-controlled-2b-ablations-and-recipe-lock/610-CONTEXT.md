# Phase 610 Context — Controlled `Qwen3.5-2B` Ablations & Recipe Lock (`TUNE-01`)

- **Goal:** Run a pre-registered 4-arm ablation over `ORPO λ × anchor_weight` on `Qwen/Qwen3.5-2B` under identical training hyperparameters (`rank=16`, `alpha=16`, `lr=1.5e-5`, `grad_accum=4`, `warmup=8`, `epochs=2`, `seq_len=1024`, `seed=42`) and identical fresh `rust_bench` decode settings (`temperature=0`, `seed=42`, `max_tokens=1024`, no `--resume`).
- **Precondition:** Phase 609 (`CANARY-01`) passed at `16/80` (`20.0%` vs `8/80` base, `p = 0.01074`).
- **Arms:**
  - **Arm A (SFT + uniform anchors, no ORPO):** `orpo_lambda=0.0`, `anchor_weight=1.0`, `include_orpo_pairs=false`
  - **Arm B (ORPO without anchors):** `orpo_lambda=0.15`, `anchor_weight=0.0`, `include_orpo_pairs=true`
  - **Arm C (Canary baseline, completed in Phase 609):** `orpo_lambda=0.15`, `anchor_weight=1.5`, `include_orpo_pairs=true`
  - **Arm D (Stronger ORPO + heavier anchors):** `orpo_lambda=0.35`, `anchor_weight=2.0`, `include_orpo_pairs=true`
- **Deliverable:** Lock the winning recipe `(orpo_lambda, anchor_weight, include_orpo_pairs)` and record all 4 arms in `docs/src/architecture/mens-rust-onpolicy-orpo-ablation-findings-2026.md` (linted via `vox-doc-pipeline --lint-only`).
