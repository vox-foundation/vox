---
title: Affected-Crate Selective CI
description: A PR tests the changed crates, their direct dependents and the crates that read a changed file. The merge queue adds the indirect dependents, and nightly runs the full workspace.
category: "CI & Quality"
---

# Affected-Crate Selective CI

> **Status (2026-12-29):** the "Affected crates" step of the `build` job in
> `.github/workflows/ci.yml` picks the crates; the `tests` job runs them in up to five shards.
> Tooling: `vox-cli-ci` (`crates/vox-cli-ci/src/affected.rs`, `affected_cmd.rs`); graph SSOT:
> `contracts/ci/crate-graph.v1.json`.

## The rule

- **`pull_request`** (`compute_narrow`, option `--narrow`): clippy and tests for the changed crates, the crates that depend on them directly, and the crates that read a changed file.
- **`merge_group`** (`compute_affected`): the same, plus everything that depends on those crates, directly or not (reverse-dependency closure). It diffs against the base of its merge group. Any run that is not a `pull_request` uses this rule.
- **`vox-gui`** has its own job, `gui-rust`. The merge queue always runs it; a PR runs it when a path in its list changed.
- **`nightly.yml`:** the full workspace.

### When only the merge queue fails

The PR broke a crate that depends on the change only indirectly. The failed test shard names the crate. Run `cargo nextest run -p <crate>` and `cargo clippy -p <crate> --all-targets -- -D warnings` locally, fix it on the branch, push, and queue the PR again.

## Intentional gaps (PR-time)

- PR and merge-queue runs do **not** run doctests, llvm-cov coverage gates, the slow `#[ignore]` partition, or workspace rustdoc (except on a toolchain bump). Those run in `nightly.yml`.
- A doctest-only regression can therefore reach `main` and shows up in the next nightly run.
- Adding or removing a crate requires regenerating `crate-graph.v1.json` in the same PR; `vox ci ssot-drift` calls `affected-crates --check` and fails with a regenerate hint when the graph drifts.

## What a changed path selects

`touched` in `affected.rs` is the only rule. `ci.yml` has no path filter of its own for clippy and tests. For each path, the first match counts:

1. **Build-wide path** (`SENTINEL_EXACT`, `SENTINEL_PREFIX`): the whole workspace. These are the root `Cargo.toml` and `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `.cargo/**`, `.config/**`, `contracts/toolchain/**`, `crates/workspace-hack/**`, `contracts/ci/crate-graph.v1.json`, `.github/workflows/ci.yml` and `.github/actions/**`.
2. **File in a workspace crate:** that crate.
3. **Path in the reader map** (`ROWS` in `crates/vox-cli-ci/src/reader_map.rs`; the longest row wins): the crates that read it. A row without readers selects nothing.
4. **Any other path:** the whole workspace, because nobody has said who reads it.

An empty list of changed paths also selects the whole workspace: it means that the change is unknown.

A PR that changes only top-level paths without readers, such as `.planning/**`, compiles nothing: the `scope` step of the `build` job decides this from the reader map, and the `linux` and `tests` jobs are skipped. The merge queue skips nothing, so checks that look at every file, such as line endings, still run before the merge.

Other workflows and contracts have no special rule: they select their readers. The nightly run still tests the whole workspace, so it also catches a reader that the map does not list.

### Adding a row to the reader map

`vox ci ssot-drift` fails when a tracked path has no row, or when a crate names a path without being listed. The message says which row to change. List a crate as a reader if its build or tests open the file. If it only names the path, put it in the third column and give the reason in the comment.

## The graph

`contracts/ci/crate-graph.v1.json` — regenerate with `vox ci affected-crates --regen --out contracts/ci/crate-graph.v1.json`,
verify with `vox ci affected-crates --check`. Drift is enforced inside `vox ci ssot-drift` (blocking).

## Command outputs

`vox ci affected-crates --github-output FILE` writes:

| Output | Meaning |
|--------|---------|
| `full` | `true` when the change selects the whole workspace; the crate lists are then empty |
| `affected_crates` | the selected crates, separated by spaces: the closure, or less with `--narrow`; empty with `full=false` means that nothing reads the changed files |
| `affected_p_args` | `-p crate1 -p crate2` for cargo scoping |
| `affects_compiler` | `vox-compiler` / `vox-codegen` / `vox-integration-tests` selected, a golden change, or `full` |
| `affects_golden` | `examples/golden/**` changed |
| `affects_contracts` | `contracts/**` changed |
| `affects_scripts` | `scripts/**` or `examples/mesh-compose.yml` changed |
| `affects_gui` | `crates/vox-gui/**` or `apps/editor/vox-vscode/**` |
| `affects_web` | web/vite/visualizer integration paths |
| `affects_plugins` | `crates/vox-plugin-*` |

The "Affected crates" step writes the final cargo arguments to the GitHub job step summary.

## Fail-closed

- The command fails, and with it the step, when the list of changed paths or the graph cannot be read.
- The step runs the whole workspace when the output has no `full=false` line or no `affected_p_args` line.
- A line that is there but empty means that nothing is selected. Clippy and the test shards are then skipped, and the required check still reports success.
- Every diff that feeds a decision uses `--no-renames`, so a moved file counts at its old and its new path.
- The `ui` and `gui-rust` jobs start without waiting for `build`, so each has its own filter. `ci_workflow_contract` keeps the `gui-rust` filter in step with the reader map.
- The `metal` job (macOS) runs unless `build` reports `metal=false`. A missing answer counts as due, and the required check accepts a skipped job only with that explicit `false`. The same test keeps its filter in step with the reader map.

Graph drift fails `ssot-drift` with `::error::crate-graph drift: …`.

## Shadow records (how the narrow rule was measured)

PR runs recorded what the narrow rule would have run while they still ran the full closure. Records made since PRs use the narrow rule show no miss, because a run then tests exactly the narrow set. Recording never picks tests and cannot fail a PR; `ci_workflow_contract` pins both.

- **Narrow rule** (`compute_narrow`): the same rule for each path as above. It adds the direct dependents of a changed crate, and readers without their dependents. All paths stay in `changed_paths`.
- **Where:** the `build` job uploads `shadow-plan`, each test shard uploads `shadow-shard-N`, and `ci-telemetry.yml` appends one line per run to `shadow/YYYY-MM-DD.jsonl` on the `ci-metrics` branch. The record format and its limits are in the comment at the top of that workflow.
- **Miss:** a failed crate outside the narrow set (`misses`). `misses_beyond_closure` lists failed crates that even today's closure does not contain.
- **Unscored is not clean:** a missing result, a failed setup script or a job that broke without a failed test puts the shard in `unscored_shards`. Count such a run as unknown.

```bash
git fetch origin ci-metrics
# Fully scored runs, and the runs with a miss:
git show origin/ci-metrics:shadow/2026-12-29.jsonl | jq -s '
  {scored: map(select(.plan and .unscored_shards == [])) | length,
   missed: map(select(any(.parts[]; .misses != [])) | {run_id, misses: [.parts[].misses[]]})}'
```

A run without test jobs (no crate reads the change, or a failed `build` job) has no parts and says nothing about the rule; check `jobs`.

**Agents:** after CI edits run `cargo nextest run -p vox-cli-ci affected reader_map shadow narrow junit` and `cargo nextest run -p vox-cli --test ci_workflow_contract`.

## Future work

- **F3:** ✅ `vox ci check-changed` uses the same selection code as CI.
- **F4:** Complete `pr_scope` on all CI checks.
- **F5:** Update `rcicd-coverage-cost-matrix-2026.md`.


## Weighted sharding (`--shards`)

`vox ci affected-crates --shards N` partitions crates with longest-processing-time
greedy balancing. Weights prefer `contracts/ci/shard-weights.v1.json` (seeded
duration/size units); crates absent from that file fall back to `.rs` file-count.
Ratchet: `contracts/reports/shard-balance-ratchet.v1.json`.

Transfer-budget CI artifact: `vox ci transfer-budget-report` writes
`contracts/reports/transfer-budget-ci.v1.json`; trusted PR comments come from
`.github/workflows/thread-transfer-report.yml` (default-branch publisher only).

## Local parity

- `vox ci affected-crates --changed <file> --github-output <out>` — the crates of the merge queue run; add `--narrow` for those of the PR run.
- `vox ci check-changed [--base origin/main] [--dry-run] [--changed <list>]` — the one command before a push. It runs the fast tier, then clippy and tests for the crates with changed files, then `vitest related` for changed UI sources. It prints how many crates the PR run will test; that is usually more, because CI adds direct dependents and readers. The merge queue also adds indirect dependents. An older installed `vox` gives a warning, not a refusal.
- `vox ci pre-push --full --since origin/main` — mirrors PR scope (note: pre-push may use a broader fallback for docs/scripts locally).
- `vox ci pre-push --full --with-coverage --include-slow` — broader than the merge queue; closest to nightly.
