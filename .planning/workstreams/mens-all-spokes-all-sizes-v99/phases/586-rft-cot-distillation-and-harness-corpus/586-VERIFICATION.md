---
phase: 586
status: passed
verified_at: "2026-12-04T13:31:00Z"
---

# Phase 586 Verification

## Checks Run & Observed Results
1. `timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub --lib distill_rust_rft`:
   - Result: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 553 filtered out; finished in 1.77s`
2. `timeout 900s cargo build --release -p vox-ml-cli --features gpu,mens-hf-hub`:
   - Result: `Finished \`release\` profile [optimized] target(s) in 57.66s` (`exit 0`, zero warnings in `vox-ml-cli`)
3. `wc -l target/dogfood_v99/harness_train/train.jsonl`:
   - Result: `835 target/dogfood_v99/harness_train/train.jsonl`
4. `target/release/vox-ml-cli mens corpus distill-rust-rft --teacher Qwen/Qwen3.5-9B ...` (`20`-task pilot + full `504`-task checkpointed run):
   - Result: `[distill-rust-rft] done: kept=504/504 (thinking=19 direct_rft=287 fallback=198) failed=0 tok_cap=0 firewall=0`
   - Verified `target/dogfood_v99/rust_rft/provenance.json`: `tasks_processed=504`, `kept_rows=504`, `dropped_firewall=0`, `wc -l train.jsonl` = `504`.
