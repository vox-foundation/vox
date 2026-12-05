# Roadmap — Milestone `v9.10`: True Hourglass CI, Test Census & Gate Hardening (`--ws ci-hourglass`)

| Phase | Name | Goal | Requirements | Status |
|---|---|---|---|---|
| `591` | Baseline Census & Timing Benchmark | Measure `vox-gui/ui` + core Rust `nextest` timings, classify & rate (`1–5`) all tests, record `BEFORE-BENCHMARK.{json,md}` | `CENSUS-01..04` | Pending |
| `592` | Static Source-Grep Consolidation | Fold standalone `include_str!`/`read_to_string` test binaries into per-crate `static_contracts.rs` / `vox-arch-check` | `STATIC-04` | Pending |
| `593` | Integration Binary Merge & Un-Quarantine | Merge fragmented `crates/*/tests/*.rs` into `main.rs` binaries and supply `vox` bin in `tests` shards to un-quarantine `golden_behavioral_gate` | `HARNESS-04` | Pending |
| `594` | Prune UI Boilerplate & Rebalance `50/20/30` | Prune/merge Rating `1–2` `vox-gui/ui` boilerplate, re-tier & strengthen contract tests toward `50/20/30` | `PRUNE-01..04` | Pending |
| `595` | `retries = 0` & Dead-Proxy Egress Lock | Enforce `retries = 0` and `HTTPS_PROXY=http://127.0.0.1:9` in `nextest.toml`, `ci.yml`, and `vox-gui/ui` configs | `TOP-03..04` | Pending |
| `596` | `test-health` Gate, CI Hardening & `AFTER` | Wire `scripts/ci/test-health.mjs --check` + UI coverage into `ci.yml`, pass `vox-cli` contracts + `pre-push`, record `AFTER-BENCHMARK.{json,md}` | `GATE-01, GATE-04` | Pending |
