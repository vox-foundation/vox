# Phase 605 Verification — `LAND-01` & `GUARD-01`

**Verdict:** PASSED (`0` failures across all scoped test suites and CUDA compile check)

| Check | Command | Observed Result |
|---|---|---|
| Plugin host unit + integration | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-host` | `64 passed; 0 failed` lib unit tests (incl. both `workspace_freshness_guard_tests`) + all 9 integration targets passed (`abi_mismatch`, `discover_basics`, `load_noop_code`, `load_noop_skill`, `plugin_skill_frontmatter_migration`, `registry_basics`, `smoke`, `telemetry`, `telemetry_load_failure`) |
| Plugin heal guard tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub plugin_heal` | `2 passed; 0 failed; 561 filtered out` |
| Spoke eval tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub eval_spoke` | `8 passed; 0 failed; 555 filtered out` |
| RFT distiller tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-ml-cli --features gpu,mens-hf-hub distill_rust_rft` | `4 passed; 0 failed; 559 filtered out` |
| Rust 2024 exec task bank | `/opt/homebrew/bin/timeout 600s cargo test -p vox-corpus rust_v98_exec` | `2 passed; 0 failed; 351 filtered out` (568 tasks verified in 149.70s) |
| Candle core + sameness gate | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-mens-candle-core` | `101 passed; 0 failed` unit + `1 passed` `sameness_gate` |
| Candle Metal lib tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-plugin-mens-candle-metal --lib` | `96 passed; 0 failed; 3 ignored` |
| Populi domain profiles | `/opt/homebrew/bin/timeout 600s cargo test -p vox-populi --lib --features mens-train domain_profiles` | `15 passed; 0 failed; 579 filtered out` |
| Populi HF hub tests | `/opt/homebrew/bin/timeout 600s cargo test -p vox-populi --lib --features mens-train mens::hub` | `188 passed; 0 failed; 2 ignored; 404 filtered out` |
| Candle CUDA parity check | `/opt/homebrew/bin/timeout 600s cargo check -p vox-plugin-mens-candle-cuda` | `exit 0` (`Finished dev profile`) |
