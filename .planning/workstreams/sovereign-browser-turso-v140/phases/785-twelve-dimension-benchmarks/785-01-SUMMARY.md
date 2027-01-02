---
phase: 785
plan: 01
status: passed
requirements: [P785-01, P785-02, P785-03, P785-04]
---

# Phase 785-01 Summary — 12-Dimension Empirical Benchmark Harness

## Measured Report (`contracts/reports/v14-sovereign-web-benchmarks.v1.json`)

- **Meta**: `schema_version: 1`, `milestone: "v14.0-path-a"`, `os: "macos"`, `arch: "aarch64"`, `crate_version: "0.7.0"`, `build_profile: "dev/test"`, `measured_at_utc: "2027-01-02T08:51:45.980776+00:00"`.
- **Repro**: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140 cargo nextest run -p vox-codegen --test v14_sovereign_benchmarks_test`.
- **`syntax_k`**: `5` fixtures, `68.02%` source savings, `-1300.16%` emitted savings, `47,252 B` raw, `12,049 B` compressed (`K_est` ratio `0.255`, NCD median `0.9675`).
- **`bpe_token_efficiency`**: `813` Vox source vs `2,542` React/Tauri baseline tokens (`68.02%` savings); `35,592` emitted UI tokens.
- **`compile_time_catch_ratio`**: `11/11` (`1.0`).
- **`llm_efficacy_contract`**: `100.0%` code & remediation coverage; `stage1` CV digest `193/250` tokens.
- **`compiled_output_bytes`**: `21` files, `49,710 B` raw, `13,412 B` gzip, `12,804 B` zstd (`vox-signals.ts`: `9,993 B` raw / `2,602 B` gzip).
- **`wasm_compute_plane`**: `0` files when absent; `3` files / `7,583 B` active; `1.3516 us` native vs `1,045.875 us` interp (`773.83x`).
- **`tursodb_data_plane`**: `0` `last_insert_rowid` sites; `3` topologies verified; `256/256` unique IDs, `0` misuse errors, `542.556 ms` (`471.84 writes/s`).
- **`interp_mode_latency_ms`**: cold `48.5627 ms`, warm median `34.4203 ms`, warm p95 `134.8534 ms` (`9` samples).
- **`compile_and_bundle_latency_ms`**: total `217.3814 ms` (frontend+VUV `20.1268`, projection `0.2208`, TS web `48.9466`, Rust Axum `148.3068`).
- **`react19_ecosystem_interop`**: `20/20`, `0` `any` fallbacks.
- **`python_ai_interop`**: `15/15`, `12` curated sidecars, `0` `any` fallbacks.
