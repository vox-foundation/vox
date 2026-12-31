---
title: "RCICD coverage and cost matrix (2026)"
description: "Maps CI workflows and jobs to risk coverage, local equivalents, and optimization notes. Companion to runner-contract and local pre-push docs."
category: "CI & Quality"
status: "current"
training_eligible: true
training_rationale: "Explains where CI spend goes and what belongs in GitHub Actions vs local gates."
schema_type: "TechArticle"
---

# RCICD coverage and cost matrix (2026)

This document implements the RCICD audit plan: what is covered where, what belongs in CI versus `vox ci pre-push`, known gaps, and cost hotspots.

## Principles

- **Merge gate:** [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) on `pull_request` and `merge_group`. It does not run on pushes to `main`: the merge queue has already tested that commit.
- **Shift-left:** Prefer [`vox ci pre-push`](../contributors/local-ci-pre-push.md) (and crate-scoped tests) for deterministic checks developers can run before push; keep environment-heavy work in Actions.
- **Single bundle:** `vox ci ssot-drift` runs `check-docs-ssot`, `check-codex-ssot`, `command-compliance`, SQL/query guards, operations verify, contracts index, docs-reality-audit verify, exec policy, completion audit (verify path), scientia contracts, and data SSOT guards — see `run_ssot_drift` in [`crates/vox-cli/src/commands/ci/run_body_helpers/docs.rs`](../../../crates/vox-cli/src/commands/ci/run_body_helpers/docs.rs).

## Workflow summary

[Workflow enumeration](workflow-enumeration.md) lists every workflow with its triggers, purpose and measured cost. A test keeps it complete.

For runner labels, see [runner-contract.md](runner-contract.md).

## `ci.yml` job → coverage → local parity

`vox ci check-changed` runs the clippy and test selection for your change locally. The merge queue tests more crates than a PR run can need, so a green local run does not speak for it.

| Job | What it covers | Local equivalent |
|-----|----------------|------------------|
| `build` | Builds `vox` and the CI tools once, picks the affected crates, plans the tests, and runs `cargo deny` when dependencies change | `vox ci affected-crates` |
| `linux` | The `vox ci pre-push` fast tier (format, guards, SSOT drift), test-health and DOM test bans, the architecture check, and clippy on the affected crates | `vox ci pre-push`, `cargo clippy -p <crate>` |
| `tests` | nextest on the affected crates, in up to five shards. Skipped, with `linux`, when a PR changes only files nothing reads | `vox ci check-changed` |
| `ui` | Typecheck, Vitest and Playwright when the GUI or what it reads changes; the VS Code extension and visualizer checks when theirs change | `pnpm --dir crates/vox-gui/ui typecheck`, `vitest related` |
| `gui-rust` | `cargo test -p vox-gui` and the cargo shim tests, each when its inputs change | `cargo test -p vox-gui` |
| `metal` | `cargo check` of the Metal plugin on macOS, when its inputs change. Runs no Metal tests | `cargo check -p vox-plugin-mens-candle-metal --all-targets` (macOS) |
| `changes`, `windows` | Merge queue only: decides whether a Windows compile check is due, and runs it. Advisory | none |
| `ssot-autoregen` | Commits generated files that are out of date to the PR branch. Not required | `vox run scripts/ssot-regen.vox` |
| `gate` | The one required check, `Check, Build, and Test (Rust)`: passes only when the jobs that were due succeeded | none |

Coverage reports, doctests, audits, compiler gates and the full workspace run live in `nightly.yml`.

## Coverage gaps addressed in-repo

- **Recursive golden strict-parse:** [`golden_examples_strict_parse`](../../../crates/vox-compiler/tests/golden_examples_strict_parse.rs) now walks `examples/golden/**/*.vox`, matching [`golden_vox_test_runner`](../../../crates/vox-integration-tests/tests/golden_vox_test_runner.rs).

## Ongoing gaps / debt (monitor)

- **Ignored tests:** Inventory in `contracts/reports/test-inventory.v1.json`; governance via `vox ci ignored-test-age`, `test-inventory`. Large ignored counts hide regressions if ignored-only lanes are skipped.
- **Mutation scope:** the nightly mutation gate (`mutation-nightly.yml`) is limited to `vox-compiler`; other crates rely on unit/integration coverage only. The former PR-scoped lane (`mutation-pr.yml`) was deleted 2026-09 as a fully duplicated, non-required lane (95 min median / 407 min max).
- **GitLab mirror retired (2026-06-03):** the `.gitlab-ci.yml` mirror and its **`vox-ci-guards`** job have been deleted; GitLab CI is no longer a supported target, so GitLab↔GitHub parity is no longer tracked.

## Cost optimizations applied

The jobs `guards-fast` and `compiler-gates` below are in `nightly.yml` today.

1. **`guards-fast`:** Removed standalone `check-codex-ssot`, `check-docs-ssot`, and `command-compliance` before `ssot-drift` (they run inside `run_ssot_drift`).
2. **`compiler-gates`:** Removed redundant first `web_ir_lower_emit_test` nextest invocation; the `VOX_WEBIR_VALIDATE=1` ignored-only run executes the full ignored set including the former filtered test.
3. **`guards-fast`:** Removed standalone **`data-ssot-guards`** after **`ssot-drift`** (already invoked at end of `run_ssot_drift`).
4. **`deploy-hetzner.yml` Gate 1:** Dropped duplicate **`cargo fmt`** / **`cargo clippy`**; kept **`cargo build -p vox-cli --locked`** on **`ubuntu-latest`** only (merge already validated by **`ci.yml`**).
5. **GitLab CI mirror removed (2026-06-03):** the parallel `.gitlab-ci.yml` pipeline was deleted; maintaining a second pipeline alongside GitHub Actions was not worth the upkeep. (Earlier optimizations that bundled its guard steps are moot now that the file is gone.)

## Rollback

- Re-add explicit `ci command-compliance` (and codex/docs steps) in `ci.yml` if `ssot-drift` is split or reordered without preserving those calls.
- Re-add standalone **`ci data-ssot-guards`** in **`guards-fast`** only if **`ssot-drift`** stops calling **`run_data_ssot_guards`**.
- Restore **`deploy-hetzner`** fmt/clippy smoke if branch protection no longer requires green **`ci.yml`** before merge.

## References

- [Local CI pre-push](../contributors/local-ci-pre-push.md)
- [Runner contract](runner-contract.md)
- [Command compliance](../reference/command-compliance.md)
