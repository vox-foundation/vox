---
title: Affected-Crate Selective CI
description: PR and merge-queue CI test only the crates a change affects; nightly runs the full workspace. Shadow records measure a narrower selection.
category: "CI & Quality"
---

# Affected-Crate Selective CI

> **Status (2026-12-28):** the "Affected crates" step of the `linux` job in
> `.github/workflows/ci.yml` picks the crates; the `tests` job runs them in up to five shards.
> Tooling: `vox-cli-ci` (`crates/vox-cli-ci/src/affected.rs`, `affected_cmd.rs`); graph SSOT:
> `contracts/ci/crate-graph.v1.json`.

## The rule

- **`pull_request` and `merge_group`:** clippy and tests for the changed crates plus everything that depends on them (reverse-dependency closure). The merge queue diffs against the base of its merge group.
- **`nightly.yml`:** the full workspace.

## Intentional gaps (PR-time)

- PR and merge-queue runs do **not** run doctests, llvm-cov coverage gates, the slow `#[ignore]` partition, or workspace rustdoc (except on a toolchain bump). Those run in `nightly.yml`.
- A doctest-only regression can therefore reach `main` and shows up in the next nightly run.
- Adding or removing a crate requires regenerating `crate-graph.v1.json` in the same PR; `vox ci ssot-drift` calls `affected-crates --check` and fails with a regenerate hint when the graph drifts.

## Sentinels (force full)

`Cargo.toml` (root), `Cargo.lock`, `.cargo/config.toml`, `rust-toolchain.toml`, `contracts/ci/crate-graph.v1.json`, `crates/workspace-hack/**`, `.config/hakari.toml`.

Non-graph `contracts/**` edits (anything under `contracts/` except `crate-graph.v1.json` and the generated `contracts/reports/**`) also force `full=true` because SSOT surfaces can affect the whole workspace. So does any edit under `.github/workflows/`.

## The graph

`contracts/ci/crate-graph.v1.json` — regenerate with `vox ci affected-crates --regen --out contracts/ci/crate-graph.v1.json`,
verify with `vox ci affected-crates --check`. Drift is enforced inside `vox ci ssot-drift` (blocking).

## Command outputs

`vox ci affected-crates --github-output FILE` writes:

| Output | Meaning |
|--------|---------|
| `full` | `true` when a sentinel, contract or workflow path changed |
| `affected_crates` | space-separated reverse-dep closure |
| `affected_p_args` | `-p crate1 -p crate2` for cargo scoping |
| `affects_compiler` | `vox-compiler` / `vox-codegen` / `vox-integration-tests` in the closure, a golden change, or `full` |
| `affects_golden` | `examples/golden/**` changed |
| `affects_contracts` | `contracts/**` changed |
| `affects_scripts` | `scripts/**` or `examples/mesh-compose.yml` changed |
| `affects_gui` | `crates/vox-gui/**` or `apps/editor/vox-vscode/**` |
| `affects_web` | web/vite/visualizer integration paths |
| `affects_plugins` | `crates/vox-plugin-*` |

The "Affected crates" step writes the final cargo arguments to the GitHub job step summary.

## Fail-closed

When a Rust-relevant path changed but the affected set is empty, the step runs the whole workspace. Graph drift fails `ssot-drift` with `::error::crate-graph drift: …`.

## Shadow records (measuring a narrower selection)

Every PR run also records what a **narrow rule** would have run: the changed crates plus their direct dependents, instead of the full closure. Recording never picks tests and cannot fail a PR; `ci_workflow_contract` pins both.

- **Narrow rule** (`compute_narrow`): full for the sentinels above, `.github/workflows/ci.yml` and `.github/actions/**`. An `examples/**` change adds the crates whose tests read `examples/`. A path that belongs to no crate in the graph adds nothing, but stays in `changed_paths`.
- **Where:** the `linux` job uploads `shadow-plan`, each test shard uploads `shadow-shard-N`, and `ci-telemetry.yml` appends one line per run to `shadow/YYYY-MM-DD.jsonl` on the `ci-metrics` branch. The record format and its limits are in the comment at the top of that workflow.
- **Miss:** a failed crate outside the narrow set (`misses`). `misses_beyond_closure` lists failed crates that even today's closure does not contain.
- **Unscored is not clean:** a missing result, a failed setup script or a job that broke without a failed test puts the shard in `unscored_shards`. Count such a run as unknown.

```bash
git fetch origin ci-metrics
# Fully scored runs, and the runs with a miss:
git show origin/ci-metrics:shadow/2026-12-29.jsonl | jq -s '
  {scored: map(select(.plan and .unscored_shards == [])) | length,
   missed: map(select(any(.parts[]; .misses != [])) | {run_id, misses: [.parts[].misses[]]})}'
```

A run without test jobs (docs only, or a failed `linux` job) has no parts and says nothing about the rule; check `jobs`.

**Agents:** after CI edits run `cargo nextest run -p vox-cli-ci shadow narrow junit` and `cargo nextest run -p vox-cli --test ci_workflow_contract`.

## Future work

- **F1:** Decide on the narrow rule once 30 PRs are recorded.
- **F3:** ✅ `vox ci check-changed` + `contracts/ci/changed-path-owners.v1.yaml` (v5.4 Phase 301).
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

- `vox ci affected-crates --changed <file>` — same closure as CI.
- `vox ci check-changed [--base origin/main] [--dry-run] [--changed <list>]` — t3code `check:changed` analog over `contracts/ci/changed-path-owners.v1.yaml`. Inert-only diffs (e.g. `.planning/**`) exit 0 without spawning cargo; non-inert diffs print owners/gates and optional `$GITHUB_OUTPUT` (`inert`/`owners`/`file_count`).
- `vox ci pre-push --full --since origin/main` — mirrors PR scope (note: pre-push may use a broader fallback for docs/scripts locally).
- `vox ci pre-push --full --with-coverage --include-slow` — broader than the merge queue; closest to nightly.
