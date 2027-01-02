---
phase: 782
status: passed
verified_from: contracts/reports/v14-sovereign-web-benchmarks.v1.json
requirements: [P782-01, P782-02, P782-03, P782-04]
---

# Phase 782 Verification

**Status:** `passed`

## Evidence

| Requirement | Status | Evidence |
| :--- | :---: | :--- |
| `P782-01` | passed | `compile_time_catch_ratio`: `wasm_compute_native_fs_unsat` caught (`vox/placement/unsat`, `has_remediation_hint: true`). |
| `P782-02` | passed | `wasm_compute_plane`: `zero_cost_when_absent: true` (`0` files), `active_bundle_file_count: 3`, `emitted_wasm_bundle_bytes: 7583`. |
| `P782-03` | passed | `i64_above_2_pow_53_verified: true`, `ieee754_f64_loss_confirmed: true`, `native_kernel_time_us: 1.3516`, `interp_kernel_time_us: 1045.875`, `native_vs_interp_speedup: 773.83`. |
| `P782-04` | passed | Adjacent unit tests added alongside `wasm_compute` and `placement.rs` changes. |
