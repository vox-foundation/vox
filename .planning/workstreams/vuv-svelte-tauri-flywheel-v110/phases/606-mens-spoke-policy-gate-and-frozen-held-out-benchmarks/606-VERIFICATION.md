# Phase 606 Verification: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks

**Result:** PASSED (`6 / 6` verification suites green after final edits)

| Check | Command | Result |
|---|---|---|
| Spoke policy guard + negative tests | `cargo test -p vox-populi --features mens --lib spoke_policy_guard` | `2 passed; 0 failed` (rejects all `8` forbidden spokes across all `5` surfaces) |
| CLI spoke policy gate | `cargo run -p vox-cli -- ci spoke-policy-guard` | Exit `0` (`spoke-policy-guard OK`) |
| Operations catalog verify | `cargo run -p vox-cli -- ci operations-verify` | Exit `0` (`operations-verify OK (1443 catalog rows, inventory report updated)`) |
| `v11.0` 3-suite oracle builder | `cargo test -p vox-corpus --lib v11_heldout_suites -- --nocapture` | `1 passed; 0 failed` (`64` + `64` + `64` items oracle-verified & written) |
| WebIR VUV v2 validation on held-out `.vox` | `cargo test -p vox-codegen --test vuv_v2_heldout_oracle_test` | `1 passed; 0 failed` (`76` `.vox` items pass `validate_web_ir_with_metrics`) |
| Held-out firewall & 16-suite digests | `cargo test -p vox-corpus --lib decontaminate` | `4 passed; 0 failed` (`frozen_heldout_digests_match_committed_manifest` + `16`-suite leak checks) |

## Frozen Digests Recorded (`contracts/eval/heldout-digests.v1.json`)
- `vuv_v2_bench` (`64` items): `xxh3_128:6afed71fdbb904ed9d460a44a8b8bee9`
- `vox_arch_rust_bench` (`64` items): `xxh3_128:f35048865cfab76cf8e4471caf15fbe4`
- `polyglot_ui_interop_bench` (`64` items): `xxh3_128:4208df3b3cd104f4864c292311659cf4`
