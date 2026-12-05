---
phase: 596-test-health-gate-ci-hardening-and-after
fixed_at: 2026-12-05
status: passed
findings_fixed:
  critical: 1
  warning: 4
  info: 1
total_fixed: 6
---

# Phase 596 Review Fix Report (`--fix`)

Applied fixes for all `1` Critical finding, all `4` Warning findings, and Info `#1` from [596-REVIEW.md](596-REVIEW.md).

## Fixes Applied

1. **Critical — Real Vitest V8 UI Coverage & CI Gate Wiring**
   - **Files:** `crates/vox-gui/ui/package.json`, `crates/vox-gui/ui/pnpm-lock.yaml`, `crates/vox-gui/ui/vitest.config.ts`, `.github/workflows/ci.yml`, `scripts/ci/test-health.mjs`, `crates/vox-gui/ui/e2e/review/v79CvFlywheelConvergence.test.ts`
   - Pinned `"@vitest/coverage-v8": "3.2.6"` matching `vitest@3.2.6` and updated `pnpm-lock.yaml` (verified clean under `pnpm install --frozen-lockfile` and `knip:files`).
   - Added `reporter: ['text', 'json-summary']` under `coverage` in `crates/vox-gui/ui/vitest.config.ts` and updated `.github/workflows/ci.yml` `ui` job to run `pnpm exec vitest run --coverage --coverage.reporter=json-summary --coverage.reportsDirectory=/tmp/vox-ui-cov` under the dead-proxy env lock before `test-health.mjs --check --ui-v8-dir /tmp/vox-ui-cov --min-ui-lines 50`.
   - Updated `scripts/ci/test-health.mjs` (`measureUiV8Coverage` + `--ui-cov-summary`) to read `total.lines.pct` from `coverage-summary.json` (with fallback to raw V8 JSON if `coverage-summary.json` is absent).
   - Raised `v79CvFlywheelConvergence.test.ts` test timeout from `30_000` to `60_000` for V8 coverage instrumentation headroom (`2x` below original `120_000`).
2. **Warning #1 — Docs System SSoT Stale Command**
   - **File:** `docs/src/architecture/docs-system-ssot.md:111`
   - Updated `frontmatter-governance-parity` test command from `cargo test -p vox-doc-pipeline` to `cargo test -p vox-arch-check` (matching `crates/vox-cli/src/commands/ci/docs_system_parity.rs:128`).
3. **Warning #2 — Macrotask Rejection Flush in Listener Unmount Tests**
   - **Files:** `crates/vox-gui/ui/src/components/surfaces/Activity/ActivitySurface.test.tsx:58`, `crates/vox-gui/ui/src/components/surfaces/Tasks/TasksView.test.tsx:304`
   - Restored `await new Promise((r) => setTimeout(r, 0));` after `unmount()` in both consolidated listener-rejection tests.
4. **Warning #3 — Pairwise Non-Overlap & Determinism Assertions in `layout.test.ts`**
   - **File:** `crates/vox-gui/ui/src/components/gamify/urbs/layout.test.ts:117-139`
   - Added pairwise half-open rectangle non-overlap assertions across all `100` districts (`a.x1 <= b.x0 || b.x1 <= a.x0 || a.y1 <= b.y0 || b.y1 <= a.y0`) and deep equality check against a repeated `layoutTown(big, new Set())` call (no `performance.now()` timing check).
5. **Warning #4 — Tightened `scanConfigInvariants()` in `scripts/ci/test-health.mjs`**
   - **File:** `scripts/ci/test-health.mjs`
   - Scoped `goldenQuarantined` check strictly to `quarantineMatch[1]` (`default-filter`) under `[profile.ci-gate]` (never matching comments).
   - Verified `retries = 0` under both `[profile.ci]` and `[profile.ci-gate]`.
   - Verified dead-proxy (`HTTPS_PROXY=http://127.0.0.1:9`) independently across `linux`, `tests`, and `ui` jobs in `.github/workflows/ci.yml`, plus `test-health.mjs --check` in both `linux` and `ui` jobs.
6. **Info #1 — Node 18/20+ `import.meta.url` Compatibility**
   - **File:** `scripts/ci/test-health.mjs:20`
   - Replaced `import.meta.dirname` with `path.dirname(fileURLToPath(import.meta.url))`.

## Verification (Post-Final-Edit, Dead-Proxy Egress Lock)

- `pnpm --dir crates/vox-gui/ui install --frozen-lockfile` — **exit 0**
- `pnpm --dir crates/vox-gui/ui run knip:files` — **exit 0** (`Excellent, Knip found no issues.`)
- `pnpm --dir crates/vox-gui/ui exec vitest run --coverage --maxWorkers=6 --coverage.reporter=json-summary --coverage.reportsDirectory=/tmp/vox-ui-cov` — **exit 0** (`382/382` test files passed, `2,483/2,483` tests passed; `82.07%` line coverage `73,363 / 89,381` in `/tmp/vox-ui-cov/coverage-summary.json`)
- `node scripts/ci/test-health.mjs --check --ui-v8-dir /tmp/vox-ui-cov --min-ui-lines 50` — **exit 0** (`test-health --check OK (composite=58.5/100)` without wall-time CLI overrides)
- `cargo check -p vox-arch-check --tests --locked` — **exit 0**
- `cargo test -p vox-arch-check --test static_contracts --locked` — **exit 0** (`25 passed; 0 failed`)
- `cargo test -p vox-cli --test ci_workflow_contract --locked` — **exit 0** (`35 passed; 0 failed`)
- `cargo build -p vox-cli --locked` — **exit 0**
- `./target/debug/vox ci check-docs-ssot` — **exit 0** (`Docs SSOT guard OK`)
- `./target/debug/vox ci command-sync` — **exit 0** (`command-sync OK`)
