---
phase: 607
verified: "2026-12-07"
status: pre_gpu_passed_gpu_deferred_a4
---

# Phase 607 Verification

| Check | Command | Outcome |
|---|---|---|
| Corpora + 16-suite firewall + McNemar + report JSON | `/opt/homebrew/bin/timeout 600s cargo test -p vox-corpus --lib v11_spoke_corpora -- --nocapture` | Passed (`3/3` with `spoke_summary_report_json_parses_cleanly`) |
| WebIR oracle across 76 held-out + 52 training `.vox` rows | `/opt/homebrew/bin/timeout 600s cargo test -p vox-codegen --test vuv_v2_heldout_oracle_test` | Passed (`2/2`) |
| Spoke policy guard across mix/profile/preset configs | `/opt/homebrew/bin/timeout 600s cargo test -p vox-populi --features mens --lib spoke_policy_guard` | Passed (`2/2`) |
| Candle -> MLX LoRA exporter | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-mens-candle-core --lib mlx_export` | Passed (`3/3`) |
| 1-GPU oMLX Metal residency preflight | `NO_PROXY=127.0.0.1,localhost /opt/homebrew/bin/timeout 60s cargo test -p vox-ml-cli --features gpu --lib preflight` | Passed (`9/9`) |
| Secret env guard | `/opt/homebrew/bin/timeout 120s cargo run -p vox-cli -- ci secret-env-guard` | `secret-env-guard OK` |
| `vox-gui` `chat_turn` regression | `/opt/homebrew/bin/timeout 600s cargo test -p vox-gui --bin vox-gui chat_turn` | Passed (`20/20`) |

**Operator `A4` Decision Recorded:** Multi-hour Apple Silicon Metal QLoRA training & McNemar GPU evaluation deferred to an overnight `/goal` session; pre-GPU infrastructure and frozen held-out gates are 100% verified.
