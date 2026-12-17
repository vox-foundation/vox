# Phase 606 Verification — `ORPO-01`, `ORPO-02`, `ORPO-03`

**Verdict:** PASSED

| Check | Command | Observed Result |
|---|---|---|
| Schema deserialization | `/opt/homebrew/bin/timeout 600s cargo test -p vox-tensor` | `44` lib + `3` jsonl_and_replay_smoke + `3` tokenizer_chatml_smoke = `50 passed; 0 failed` |
| ORPO scalar + autograd + mask + sameness gate | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-mens-candle-core` | `103 passed; 0 failed` unit + `1 passed` `sameness_gate` |
| Metal λ=0 parity + ORPO Eager/Checkpointed + grad direction | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-mens-candle-metal --lib` | `98 passed; 0 failed; 3 ignored` |
| CUDA compile parity | `/opt/homebrew/bin/timeout 600s cargo check -p vox-plugin-mens-candle-cuda` | `exit 0` (`Finished dev profile in 2.60s`) |
| RFT rejected candidate capture | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub distill_rust_rft` | `5 passed; 0 failed; 559 filtered out` (incl. `mixed_attempts_capture_rejected_with_failure_class_and_emit_orpo_triple`) |
