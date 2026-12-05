# Requirements — Milestone `v9.10`: True Hourglass CI, Test Census & Gate Hardening

**Isolated Workstream:** `--ws ci-hourglass`
**Defined:** 2026-12-04
**Phases:** `591–596` (`6` phases)
**Target Ratio:** `50% Bottom` (pure Rust `#[test]` + pure UI unit) / `20% Middle` (DB/FS/multi-crate orchestrator integration) / `30% Top` (CLI/MCP/GUI E2E + Playwright + `@require`/`@ensure` contracts)

---

## v9.10 Requirements

### 1. Timing Benchmark & 1–5 Truth-Table Census (`CENSUS`)
- [ ] **CENSUS-01**: Provision `/Users/brbrainerd/dev/_wt/vox-ci-hourglass` and `--ws ci-hourglass` GSD files.
- [ ] **CENSUS-02**: Measure `crates/vox-gui/ui` Vitest JSON timings, Playwright inventory/smoke timing, and timed `cargo nextest` benchmarks across core crates (`vox-cli`, `vox-eval`, `vox-corpus`, `vox-populi`, `vox-arch-check`) under dead-proxy egress isolation + `lockf -k ~/.cache/local-ci.lock`.
- [ ] **CENSUS-03**: Classify all Rust `#[test]`, `crates/*/tests/*.rs`, and `vox-gui/ui` suites (`Bottom`, `Middle`, `Top`, `Static-Grep`) and grade `1–5` via Truth-Table heuristics; commit `BEFORE-BENCHMARK.{json,md}` with composite `0–100` score.
- [ ] **CENSUS-04**: Rank top link-time, coverage, flakiness, and redundancy wins.

### 2. Static Source-Grep Eviction (`STATIC`)
- [ ] **STATIC-04**: Consolidate standalone `crates/*/tests/*.rs` files that only run static `include_str!` / `fs::read_to_string` scans (preserving `.config/nextest.toml` / `vox-cli` contract binaries) into per-crate `static_contracts.rs` or `vox-arch-check` checks.

### 3. Runner Pool Split & Binary Consolidation (`HARNESS`)
- [ ] **HARNESS-04**: Consolidate fragmented `crates/*/tests/*.rs` suites into unified `tests/integration/main.rs` binaries (respecting `.config/nextest.toml` `binary_id` filters) and make `vox` binary available in `tests` shards so `golden_behavioral_gate::golden_expect_blocks_match_interp_stdout` can be un-quarantined from `[profile.ci-gate]`.

### 4. Redundant Test Pruning & Hourglass Rebalancing (`PRUNE`)
- [ ] **PRUNE-01**: Prune/consolidate Rating `1–2` shallow/mock-heavy `vox-gui/ui` unit boilerplate (`383` files, `85.3%` unit) and duplicate Rust tests without coverage loss.
- [ ] **PRUNE-02**: Re-tier mismatched suites (pure logic -> `Bottom`, contract/E2E -> `Top`).
- [ ] **PRUNE-03**: Add high-ROI contract / `@require` / `@ensure` / GUI route tests where critical paths lack assertions.
- [ ] **PRUNE-04**: Shift `vox-gui/ui` and overall `vox` distribution closer to `50% Bottom / 20% Middle / 30% Top`.

### 5. Hermetic Top-Bulb E2E & Zero-Flake Determinism (`TOP`)
- [ ] **TOP-03**: Set `retries = 0` on `[profile.ci-gate]` in `.config/nextest.toml` and `retries: 0` in `crates/vox-gui/ui` Vitest & Playwright configs; verify zero sleep waits.
- [ ] **TOP-04**: Bake dead-proxy egress isolation (`HTTPS_PROXY=http://127.0.0.1:9`, `HTTP_PROXY=http://127.0.0.1:9`, `NO_PROXY=127.0.0.1,localhost`) into `.config/nextest.toml`, `.github/workflows/ci.yml`, and `crates/vox-gui/ui/vitest.config.ts`.

### 6. CI Gate Ratchets & Unified `test:health` Scorer (`GATE`)
- [ ] **GATE-01**: Ship `scripts/ci/test-health.mjs` (`--check`) computing `50/20/30` Hourglass ratio, `1–5` rubric adequacy, binary link count, and `0–100` Composite Score.
- [ ] **GATE-04**: Wire `test-health.mjs --check` and `vox-gui/ui` V8 coverage floor into `.github/workflows/ci.yml` while keeping `cargo test -p vox-cli` (`ci_workflow_contract`, `workflow_policy_guard`) and `./target/debug/vox ci pre-push --ci` green; commit `AFTER-BENCHMARK.{json,md}`.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| CENSUS-01..04 | Phase 591 | Pending |
| STATIC-04 | Phase 592 | Pending |
| HARNESS-04 | Phase 593 | Pending |
| PRUNE-01..04 | Phase 594 | Pending |
| TOP-03..04 | Phase 595 | Pending |
| GATE-01, GATE-04 | Phase 596 | Pending |
