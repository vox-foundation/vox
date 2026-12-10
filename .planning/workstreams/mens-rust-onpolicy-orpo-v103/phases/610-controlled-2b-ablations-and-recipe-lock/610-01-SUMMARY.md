# Phase 610 Summary — Controlled `2B` Ablations & Recipe Lock (`TUNE-01`)

- **Phase:** 610 (`controlled-2b-ablations-and-recipe-lock`)
- **Requirement:** `TUNE-01`
- **Status:** `complete` (**Winner Locked:** Arm A — `--orpo-lambda 0.0`, `--anchor-weight 1.0`, `--include-orpo-pairs false`)

## Four-Arm `Qwen/Qwen3.5-2B` Ablation Results

Evaluated fresh (`NO --resume`, `temperature=0.0`, `seed=42`, `max_tokens=1024`) vs frozen `Qwen/Qwen3.5-2B` base (`8/80 = 10.0%`, `compile_failed=58`, `tests_failed=13`):

| Arm | `orpo_lambda` | `anchor_weight` | ORPO Pairs | Passed (`/80`) | Gains (`b`) | Losses (`c`) | `compile_failed` (`Δ`) | `tests_failed` | McNemar `p` | Gate |
|---|---|---|---|---|---|---|---|---|---|---|
| **Arm A** | **`0.0`** | **`1.0`** | **`0`** | **`18/80 (22.5%)`** | **`11`** | **`1`** | **`48 (-10)`** | **`13`** | **`0.00317`** | **PASS (`0`)** |
| Arm B | `0.15` | `0.0` | `255` | `14/80 (17.5%)` | `8` | `2` | `49 (-9)` | `16` | `0.05469` | FAIL (`1`) |
| Arm C | `0.15` | `1.5` | `255` | `16/80 (20.0%)` | `9` | `1` | `43 (-15)` | `20` | `0.01074` | PASS (`0`) |
| Arm D | `0.35` | `2.0` | `255` | `14/80 (17.5%)` | `8` | `2` | `48 (-10)` | `18` | `0.05469` | FAIL (`1`) |

## Deliverables
- Architecture research doc: [mens-rust-onpolicy-orpo-ablation-findings-2026.md](file:///Users/brbrainerd/dev/vox/docs/src/architecture/mens-rust-onpolicy-orpo-ablation-findings-2026.md) (linted cleanly via `cargo run -p vox-doc-pipeline -- --lint-only --paths architecture/mens-rust-onpolicy-orpo-ablation-findings-2026.md`, `exit 0`).
- Locked `4B` promotion recipe: `--orpo-lambda 0.0 --anchor-weight 1.0 --include-orpo-pairs false` over the expanded `4B` RFT + STaR Round 2 checkpoint.
