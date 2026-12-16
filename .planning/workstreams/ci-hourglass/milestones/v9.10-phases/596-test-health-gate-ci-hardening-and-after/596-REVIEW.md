---
phase: 596-test-health-gate-ci-hardening-and-after
reviewed: 2026-12-05
depth: standard
files_reviewed: 567
findings:
  critical: 1
  warning: 4
  info: 4
  total: 9
status: issues_found
---

# Phase 596 Code Review (`ci-hourglass` / Milestone `v9.10`)

**Reviewed:** 2026-12-05 · standard depth · scope: Milestone `v9.10` changes across CI workflows, `.config/nextest.toml`, `scripts/ci/test-health.mjs`, Rust consolidated harnesses, `crates/vox-gui/ui` tests/config, and docs.

## Findings

| # | Severity | Location | Finding |
|---|---|---|---|
| 1 | **Critical** | `.github/workflows/ci.yml:344-346`, `scripts/ci/test-health.mjs:308-364`, `crates/vox-gui/ui/vitest.config.ts:15-22`, `crates/vox-gui/ui/package.json` | `NODE_V8_COVERAGE` does not capture TypeScript/TSX transformed by `vite-node`, so `measureUiV8Coverage()` returns `null` and `node scripts/ci/test-health.mjs --check --ui-v8-dir ... --min-ui-lines 50` fails unconditionally in CI unless `@vitest/coverage-v8` and `--coverage --coverage.reporter=json-summary` are wired. |
| 2 | **Warning** | `docs/src/architecture/docs-system-ssot.md:111` | Stale test command `cargo test -p vox-doc-pipeline` remains in `§4` row `frontmatter-governance-parity` after consolidation into `vox-arch-check` (`crates/vox-cli/src/commands/ci/docs_system_parity.rs:128`). |
| 3 | **Warning** | `crates/vox-gui/ui/src/components/surfaces/Activity/ActivitySurface.test.tsx:58`, `crates/vox-gui/ui/src/components/surfaces/Tasks/TasksView.test.tsx:304` | Consolidated listener-rejection unmount tests use single `await Promise.resolve()` instead of macrotask flush `await new Promise((r) => setTimeout(r, 0))`, risking missed async rejection handlers queued on a subsequent turn. |
| 4 | **Warning** | `crates/vox-gui/ui/src/components/gamify/urbs/layout.test.ts:117-129` | Test name promises deterministic layout without district overlap on 5,000 files, but assertions only checked `byPath` count, `districts` length, and `roads` length without asserting pairwise district non-overlap or output equality across two `layoutTown(...)` calls. |
| 5 | **Warning** | `scripts/ci/test-health.mjs:259-272` | `scanConfigInvariants()` checks `golden_behavioral_gate` against all of `ciGateSection` (including comments!) instead of `quarantineMatch[1]` (`default-filter`), validates `HTTPS_PROXY` only once across all of `ci.yml` instead of per job (`linux`, `tests`, `ui`), and does not verify `retries = 0` under `[profile.ci]`. |
| 6 | **Info** | `scripts/ci/test-health.mjs:20` | `import.meta.dirname` requires Node >= 20.11; `path.dirname(fileURLToPath(import.meta.url))` works cleanly across Node 18/20+. |
| 7 | **Info** | `scripts/ci/test-health.mjs:279-284` | `ciHasUiCoverageFloor` relies on substring matching across `ci.yml` rather than checking that the `ui` job specifically runs Vitest coverage before `test-health.mjs --check`. |
| 8 | **Info** | `crates/vox-gui/ui/vitest.config.ts:15-22` | `coverage.provider: 'v8'` is configured without `@vitest/coverage-v8` installed in `crates/vox-gui/ui/package.json` and `pnpm-lock.yaml`. |
| 9 | **Info** | `.planning/workstreams/ci-hourglass/BEFORE-BENCHMARK.json`, `AFTER-BENCHMARK.json` | JSON benchmark snapshots remain under `.planning/` (included in `pr-size.yml` non-test diff count); acceptable for workstream evidence, tracked as informational only. |
