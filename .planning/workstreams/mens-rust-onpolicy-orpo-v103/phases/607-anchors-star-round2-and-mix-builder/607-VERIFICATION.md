# Phase 607 Verification — `DATA-01`, `DATA-02`, `DATA-03`

**Verdict:** PASSED

| Check | Command | Observed Result |
|---|---|---|
| Anchors + STaR Round 2 unit tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub distill_rust_rft` | `7 passed; 0 failed; 561 filtered out` (`anchors_only_emits_rustc_verified_greedy_rows_tagged_anchor`, `retry_failed_preserves_kept_resamples_only_failed_and_attaches_round1_rejected`, plus 5 prior) |
| Mix builder + firewall + anchor ablation | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub rust_spoke_mix` | `2 passed; 0 failed; 566 filtered out` (`mix_builder_combines_sft_anchors_and_orpo_with_zero_firewall_and_zero_truncation`, `mix_builder_drops_leaked_rust_bench_row_in_firewall`) |
| No-default-features feature gate check | `/opt/homebrew/bin/timeout 600s cargo check -p vox-ml-cli --no-default-features` | `exit 0` (`Finished dev profile`) |
