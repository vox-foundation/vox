# Phase 671 Verification

| Command | Result |
|---|---|
| `cargo test -p vox-corpus --lib` | 365/367 then fixed 2 failures; `shipped_mix_configs_never_read_their_own_output`, `zero_leakage_against_rust_bench` now pass; `v118_powered_oracles_and_counts_pass` passes |
| `cargo test -p vox-corpus --lib decontaminate` | 9 passed |
| `cargo test -p vox-corpus --lib corpus_readiness` | 8 passed |
| `cargo test -p vox-ml-cli --lib corpus` | 72 passed, 0 failed, 2 ignored |
| `cargo run -p vox-arch-check` | exit 0 (pre-existing warnings only) |
