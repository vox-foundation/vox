---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 07
subsystem: axis-gui
tags: [axis, gate-badge, mens-training-view, playwright, run-reports]
status: complete
requires:
  - phase: "662-04"
    provides: "gate_flag reader and retired_root_receipt predicate"
  - phase: "662-06"
    provides: "vox_orchestrator::catalog re-exports and gate_test_support fixtures"
provides:
  - "MensRunReportsDto.gate_flag (null for the workspace scorecard)"
  - "GateBadge component and parseGateFlag (IPC boundary validation)"
  - "Playwright stepper over failed, inconclusive, needs_re_gate, unknown (+ malformed, passed) with screenshots"
  - "Axis auto-select keeps a run whose root receipt came from a retired harness policy"
affects: [662-08]
tech-stack:
  added: []
  patterns:
    - "badge text carries the meaning, colour only the severity; a pass renders nothing, malformed data renders 'Gate: unknown'"
    - "vox-gui reaches the gate reader only through vox_orchestrator::catalog (no new crate edge)"
key-files:
  created:
    - crates/vox-gui/ui/src/components/surfaces/Models/GateBadge.tsx
    - crates/vox-gui/ui/src/components/surfaces/Models/GateBadge.test.tsx
    - crates/vox-gui/ui/e2e/mens-gate-badge.spec.ts
  modified:
    - crates/vox-gui/src/commands/mens_run_reports.rs
    - crates/vox-gui/src/commands/mens_serve.rs
    - crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx
    - crates/vox-gui/ui/e2e/lib/tauriMock.ts
key-decisions:
  - "read_run_reports takes the workspace root through a private read_run_reports_in so tests pass a temp workspace"
  - "root_receipt_blocks replaces read_json_field_bool (its only caller) in mens_serve.rs"
  - "MensTrainingView.tsx changed by exactly two added lines (import and element)"
requirements-completed: [GATE-06]
actuals:
  tokens: 60000
  tasks: 2
  commits: 2
plan_head_before: 9f1077552fe328c75472c4ffd357b6ad6237dac8
plan_head_after: 8ed4782b828e46a10d5da92935d6c44912392453
---

# Phase 662 Plan 07: Axis gate badge

In the Axis Training view, a run whose gate is failing, inconclusive, stale or unknown shows one text badge with the reason as title and accessible description; a pass shows nothing; unreadable data shows `Gate: unknown`, never nothing and never a pass.

## Tasks

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 | 5c40066b0 | `MensRunReportsDto.gate_flag`; auto-select keeps a run whose failed root receipt is from a retired harness policy on `suite.*` rows alone |
| 2 | 8ed4782b8 | `GateBadge.tsx` + unit test, two wiring lines in `MensTrainingView.tsx`, mock fixture default, Playwright stepper |

## Measured results

- `cargo nextest run -p vox-gui mens_run_reports mens_serve`: 50 run, 50 passed (each test runs in both `bin/vox-gui` and `search_probe_test`). New: `the_gate_flag_is_the_shared_reader_per_run_and_absent_for_the_workspace` (failed, passed, unknown for a claimed spoke with no receipt; workspace mode null; serialised key present) and `a_failed_root_receipt_hides_a_run_unless_a_retired_harness_policy_judged_it` (tracked 27B root receipt kept; same receipt under the rust policy and a failing ladder-policy receipt still skipped). Two existing tests were adapted to split the gate flag off before comparing with `default()` (a run with no gate data now reads `unknown`).
- `pnpm exec vitest run GateBadge.test.tsx`: 13 passed (four states, no badge for pass/null/absent, five malformed shapes including a prototype key, title and aria-describedby text, tone tokens, parser).
- `pnpm exec vitest run MensTrainingView.test.tsx`: 10 passed. `pnpm typecheck`: clean.
- `pnpm exec playwright test e2e/mens-gate-badge.spec.ts --project=chromium`: 6 passed (four states each asserting text, accessible description and title; malformed gives unknown; passed gives no badge). Screenshots written to `crates/vox-gui/ui/review-bundle/latest/mens-gate-badge-<state>.png` (four files); `git status` lists none of them (the directory is ignored) and none are staged. The viewed `needs_re_gate` shot shows the badge in the Run Reports panel under the run directory field.
- `git diff --numstat` for MensTrainingView.tsx: 2 added, 0 removed. `contracts/ci/crate-edges.allow.v1.json`, vox-gui/Cargo.toml and the lockfile are unchanged.

## Mutation proofs (marker confirmed present, tests seen failing, file restored, marker count 0 after)

- GateBadge: `parseGateFlag` made to return `null` instead of `'malformed'`: 4 vitest cases failed (missing state, unknown state, prototype key, wrong type).
- Auto-select: `root_receipt_blocks` made to never block (`&& false`): `a_failed_root_receipt_hides_a_run_unless_a_retired_harness_policy_judged_it` failed in both test binaries.

## Deviations from Plan

**1. [Rule 3 - blocking] Fixtures come from `vox_orchestrator::catalog::gate_test_support` (plan 06), not from `vox_populi`.** vox-gui has no `vox-populi` dependency and a new edge is forbidden, so the bound-receipt fixtures are shared through the existing `test-support` feature. They stage the tracked 4B data only; the failing-run case uses an inline `fail` verdict on 4B data instead of 27B.

**2. Environment setup, nothing committed.** `pnpm install --frozen-lockfile` and `pnpm build` in `crates/vox-gui/ui` (frontend dist), and the two triple-suffixed sidecar files under `target/release/` were put in place by copying the installed `vox` and `vox-ml-cli` binaries (stand-ins: tauri-build only checks the files exist, and `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1` avoided a release build). All are ignored paths.

**3. Screenshots scroll the badge into view.** The Run Reports panel sits below the fold at 1440x900, so the spec calls `scrollIntoViewIfNeeded()` before capturing.

**4. `GateFlagDto` is not exported.** Only `GateBadge` and `parseGateFlag` are, as the plan lists.

## Known stubs

None.

## Carry-overs for 662-08

- GATE-06 was already marked complete by 662-04; with this plan the CLI, serve, catalog and Axis surfaces are all in place.
- `read_run_reports` reads the gate with the vox-gui crate's own workspace root (`CARGO_MANIFEST_DIR`), so it only resolves for runs under that workspace; a run elsewhere reads `unknown` ("workspace root not found"), which is the safe direction.
- Real gates in plan 08 need `mens/data/vox_arch_rust_bench/` copied in as well (see deferred-items.md).

## Self-Check: PASSED

Commits 5c40066b0 and 8ed4782b8 are ancestors of HEAD; `GateBadge.tsx`, `GateBadge.test.tsx` and `mens-gate-badge.spec.ts` exist.
