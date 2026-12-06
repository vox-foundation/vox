# BEFORE-BENCHMARK — Milestone `v9.10` (`--ws ci-hourglass`)

**Captured:** 2026-12-05 (commit `986a04797`, branch `feat/ci-hourglass-v9.10`)  
**Isolation:** `HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1,localhost`, `RUSTC_WRAPPER=sccache`

---

## 1. Composite Score: `23.4 / 100`

| Dimension | Score | Max | Key Evidence |
|---|---:|---:|---|
| **Hourglass (`50/20/30`)** | **0.0** | 25 | Case-weighted: `87.7% B / 6.0% M / 6.2% T` (`base 6.2` - `10.0` penalty for `41` static-grep binaries) |
| **Quality (`1–5` Truth-Table)** | **16.3** | 25 | Mean rating `3.6` (`1: 58`, `2: 60`, `3: 1283`, `4: 2163`, `5: 68`) |
| **Speed** | **0.0** | 20 | `fastWallS = 224.85s`, `fullWallS = 838.77s`, `arch = 0/6` (`746` standalone `tests/*.rs` binaries) |
| **Coverage** | **7.1** | 15 | `.config/coverage-gates.toml` Rust floor `50.0%` (`7.1/10`), no UI coverage floor (`0/3`), no `coverage.include` (`0/2`) |
| **Determinism** | **0.0** | 15 | `retries > 0` (`nextest` + `playwright`), `golden_behavioral_gate` quarantined, `10` E2E sleeps, no config dead-proxy lock, no `test-health --check` CI gate |
| **Total** | **23.4** | **100** | — |

---

## 2. Measured Timings & Failures (`BEFORE`)

### UI (`crates/vox-gui/ui`)
- **Vitest (`vitest run --reporter=json`):** `186.39s` wall (`966` test suites, `2,491` tests: `2,489` passed, `2` failed)
  - Failure 1: `e2e/review/v79CvFlywheelConvergence.test.ts` — **132.05s** (`STACK_TRACE_ERROR` timeout at `120_000ms` mounting 5 views + 80 synthetic loop iterations)
  - Failure 2: `src/components/gamify/urbs/layout.test.ts` — `93.09ms` vs `<50ms` wall-clock contention assertion
  - Slowest suites: `v79CvFlywheelConvergence.test.ts` (`132.05s`), `src/App.test.tsx` (`126.06s`), `ChatSurface.test.tsx` (`39.10s`), `Loquela.test.tsx` (`28.67s`), `ResearchView.test.tsx` (`25.02s`)
- **Playwright (`playwright test --list --project=chromium`):** `518` tests in `59` spec files (`52` PR-gate specs with `164` top-level `test()` blocks; `7` `@review-capture` specs; `10` `waitForTimeout` calls in `5` PR-gate specs)

### Rust Core (`cargo nextest --profile ci-gate --locked`)
- **`cargo build -p vox-cli --locked`:** `1082.63s` (`18m 01s` cold build)
- **Fast Rust Slice (`vox-arch-check` + `vox-eval`):** `38.46s` wall (`6.684s` nextest execution; `313` passed, `5` skipped, `0` failed)
- **Core Rust Slice (`vox-cli` + `vox-eval` + `vox-corpus` + `vox-populi` + `vox-arch-check`):** `652.38s` wall (`100.269s` nextest execution + **`552.11s` compile/link tax**; `2,030` run: `2,029` passed, `1` flaky, `1` leaky, `1` failed, `15` skipped)
  - Flaky (`RETRY 2/2`): `vox-corpus corpus::rust_bench::tests::test_run_item_lifecycle` (`TRY 1 TimedOut 30.04s` -> `TRY 2 PASS 15.746s`)
  - Failed (`TRY 2 FAIL`): `vox-populi::metal_optimization_probe_test test_probe_apple_silicon_memory_invariants` (`110101` vs `98304` on 128 GB Apple Silicon host)
  - Slowest tests: `rust_v98_exec::tests::builder_drops_heldout_overlap_and_curated_bank_passes_100pct` (`79.294s`), `rust_bench_controls_quick` (`29.121s`), `build_harness_v97_corpus_end_to_end...` (`17.875s`)

---

## 3. Hourglass Census & Top Targets

- **Rust Unit (`crates/*/src/**/*.rs`):** `15,083` tests across `2,330` files
- **Rust `crates/*/tests/`:** `3,744` cases across **`746` standalone test binaries** (`4` consolidated `tests/it/main.rs` binaries, **`41` pure static-grep standalone binaries**)
- **Case-Weighted Hourglass:** `87.7% Bottom / 6.0% Middle / 6.2% Top` (target `50/20/30`)
- **File-Level Hourglass:** `83.8% Bottom / 7.7% Middle / 8.6% Top`

### Top Binary Link-Tax Crates (`tests/*.rs` standalone binaries)
| Crate | Standalone Binaries | Consolidated | Static-Grep Standalone |
|---|---:|---:|---:|
| `vox-compiler` | 71 | 1 | 2 |
| `vox-cli` | 55 | 1 | 4 |
| `vox-db` | 53 | 0 | 1 |
| `vox-orchestrator` | 51 | 0 | 2 |
| `vox-codegen` | 49 | 1 | 1 |
| `vox-diagram` | 48 | 0 | 1 |
| `vox-integration-tests` | 47 | 1 | 8 |
| `vox-search` | 33 | 0 | 0 |
| `vox-orchestrator-mcp` | 32 | 0 | 5 |
| `vox-research-shim` | 26 | 0 | 1 |

### Ranked High-ROI Action Targets (Phases 592–596)
1. **Link-time tax (`HARNESS-04`, `STATIC-04`):** Consolidate `41` standalone static-grep `tests/*.rs` binaries + `400+` fragmented standalone `tests/*.rs` binaries across top 15 crates into `tests/it/main.rs` / `tests/static_contracts.rs` (`552s` compile/link tax on core slice alone).
2. **UI Vitest wall time & flakes (`PRUNE-01..04`):** Evict/fix `e2e/review/v79CvFlywheelConvergence.test.ts` (`132.05s` timeout/synthetic test), fix `urbs/layout.test.ts` wall-clock flake, remove duplicate shim `Console/__tests__/BlockStreamView.test.tsx`, merge `16+` shallow/tiny UI test files (`*.listeners`, `*.a11y`, `*.tokens`, `*.counts`), and add real `@require`/`@ensure`/contract tests.
3. **Zero-flake determinism (`TOP-03..04`):** Set `retries = 0` on `[profile.ci-gate]`, Vitest, and Playwright; remove `10` `waitForTimeout` calls across `5` PR-gate Playwright specs; bake `HTTPS_PROXY=http://127.0.0.1:9` into `.config/nextest.toml`, `ci.yml`, and `vitest.config.ts`.
4. **Artifact sharing & un-quarantine (`HARNESS-04`, `GATE-01/04`):** Share `target/debug/vox` artifact from `linux` to `tests` shards in `ci.yml`, un-quarantine `golden_behavioral_gate::golden_expect_blocks_match_interp_stdout`, and wire `node scripts/ci/test-health.mjs --check` + UI coverage floor into `ci.yml`.
