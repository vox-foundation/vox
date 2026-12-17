---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 06
subsystem: mens-eval-gate
tags: [mens, gate-status, serve-warning, catalog, condense-registration]
status: complete
requires:
  - phase: "662-04"
    provides: "gate_flag, warning_for, retired_root_receipt, workspace_root_for, resolve_spoke_gate, frozen bases"
  - phase: "662-05"
    provides: "relative receipts with a `relative` block, bound inputs"
provides:
  - "`vox mens gate-status` with --spoke, --json (vox_mens_gate_status_v1), --markdown, --write; `render_markdown` for plan 08"
  - "serve prints the gate warning and keeps serving; only a retired harness root receipt is warn-only"
  - "MensRunStatusEntry.gate_warning plus a re-export of the gate reader from `vox_orchestrator::catalog`"
  - "register_harness_condense_candidate(model_id, run_dir, ..) -> Result, gate read from the run directory"
  - "vox_orchestrator::catalog::gate_test_support (test-support feature): bound-receipt fixtures shared with vox-gui tests"
affects: [662-07, 662-08]
tech-stack:
  added: []
  patterns:
    - "surfaces warn and keep serving; registration (a new use of the adapter) refuses unless the gate reads passed"
    - "gate state is recomputed by one reader (gate_flag); callers cannot hand a state in"
key-files:
  created:
    - crates/vox-ml-cli/src/commands/mens/eval_gate/gate_status_tests.rs
    - crates/vox-orchestrator/src/catalog_gate_tests.rs
    - crates/vox-orchestrator/src/catalog_gate_support.rs
  modified:
    - crates/vox-ml-cli/src/commands/mens/eval_gate/gate_status.rs
    - crates/vox-ml-cli/src/commands/mens/populi/dispatch.rs
    - crates/vox-orchestrator/src/catalog.rs
    - crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs
key-decisions:
  - "gate-status output logic is `output(args, root) -> String` so every flag is tested on the string; `run` only prints it"
  - "a spoke with an eval_gate that no run claims appears as a not_run cell with run_dir null"
  - "markdown shows every cell (dashes where a cell has no relative block) so a missing receipt is visible, and states, not receipt verdicts, fill the verdict column so a stale pass reads needs_re_gate"
  - "condense registration returns Result and takes the run directory; there are no other callers"
requirements-completed: [GATE-06]
actuals:
  tokens: 70000
  tasks: 2
  commits: 2
plan_head_before: f5b43a6783e8180518db6bbd9024f3ef4c83ab5b
plan_head_after: 0d3fb18a6a9f6f80f542a01119209cf3e24685f6
---

# Phase 662 Plan 06: Truthful CLI, serve and catalog

Every operator surface except Axis (plan 07) now reports gate state from the same reader: a full `vox mens gate-status`, a serve warning that never blocks, a catalog warning field, and a registration refusal for new condense candidates.

## Tasks

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 | 96221587e | Full gate-status (rows for every spoke cell, --spoke/--json/--markdown/--write, re-gate commands, `render_markdown`); serve warning; retired root receipt downgrades to a warning |
| 2 | 0d3fb18a6 | `MensRunStatusEntry.gate_warning`; retired root receipts stop counting as failed; gate-checked `register_harness_condense_candidate`; shared gate fixtures |

## Measured results

- `cargo nextest run -p vox-ml-cli gate_status`: 7 passed (every cell with verdict/staleness/re-gate command; no-run cells; stale bound input; claimed spoke without a receipt; --json/--markdown/--spoke; --write idempotence). With the plan 05 tests that call `collect_rows`: `check_relative gate_status run_gate` 37 run, 36 passed, 1 failed (`run_gate::tests::receipt_v2`, see Known environment limits).
- `cargo nextest run -p vox-ml-cli --features gpu serve_preconditions`: 4 passed, one new (`only_a_retired_harness_root_receipt_downgrades_to_a_warning`: the tracked 27B root receipt serves; the same receipt under the rust policy still blocks).
- `cargo nextest run -p vox-orchestrator mens_spoke_routing catalog`: 58 run, 57 passed, 1 failed (`catalog::tests::test_huggingface_catalog_known_models_modern`, a live Hugging Face listing, unrelated). New: 4 `catalog::gate_tests`, 1 refusal test and the adapted selection test in `mens_spoke_routing`.
- Markdown for the 4B harness_combined cell reads `harness_combined 116/200 (58.0%)` (base) and `harness_combined 134/200 (67.0%)` (adapter), asserted in the test.
- `cargo check -p vox-ml-cli --features gpu`: serve path compiles (the gpu nextest run above builds it). `cargo check -p vox-orchestrator-mcp`: exit 0.
- `cargo check -p vox-orchestrator --no-default-features`: exit 0 before the first commit and exit 0 after (non-runtime branch compiles).
- catalog.rs grew 38 lines (limit 40); `contracts/ci/crate-edges.allow.v1.json`, vox-orchestrator/Cargo.toml and every Cargo.toml are unchanged. dispatch.rs hunks: the serve block, `assert_serve_preconditions`, and one test in its existing preconditions test module; nothing in the EvalSpoke arm.

## Mutation proofs (marker confirmed present, tests seen failing, file restored, marker count 0 after)

- gate-status: `collect_rows` mapped `needs_re_gate` to `passed`: `a_changed_bound_input_reads_needs_re_gate_naming_it` failed (3 tries), the other 6 passed; restored from backup, 0 markers.
- registration: `gate_refusal` made to return `None` (state check dropped): `a_condense_candidate_needs_a_passed_gate_read_from_its_run_directory` failed (3 tries); restored, 0 markers.

## Deviations from Plan

**1. [Rule 3 - blocking] Fixtures shared through a `test-support` module instead of per-crate copies.** Plan 07 builds bound receipts inside vox-gui tests, but a bound receipt needs `vox-populi` (frozen bases, `bound_inputs`) and vox-gui must not gain that edge. The fixtures therefore live in `crates/vox-orchestrator/src/catalog_gate_support.rs`, compiled under `#[cfg(all(feature = "runtime", any(test, feature = "test-support")))]`, an existing feature vox-gui already enables for dev builds. They take caller-owned directories (no `tempfile`, a dev-dependency only). The plan's file list for plan 06 did not name this file.

**2. [Plan wording] `local_gate_warning` and the registration use a small `cfg` helper, not an inline `cfg` return.** Non-runtime builds return "Gate: unknown — gate reader not built in" and refuse registration ("gate reader not built in") without unreachable-code warnings.

**3. markdown renders every cell, not only relative ones.** A cell with no receipt shows `n/a` rather than disappearing; verdict column shows the recomputed state (a stale receipt cannot read as a pass).

**4. Worktree branch allow-list skipped.** The executor's agent-branch assertion does not apply: the orchestrator designated `feat/v117-harness-gates` for this work; the protected-branch check passes.

**5. Tests in a separate file.** `gate_status_tests.rs` and `catalog_gate_tests.rs` (catalog.rs growth limit); catalog test fixtures use a temp workspace populated from tracked files, not symlinks.

## Known environment limits (not caused by this plan)

- `run_gate::tests::receipt_v2` still fails here: the leakage firewall reads `mens/data/vox_arch_rust_bench/items.v1.jsonl`, absent from this worktree (present in the main checkout, untracked). `vuv_v2_bench` was copied in, this suite was not. Same class as the 662-01/03/04/05 notes; needs the same copy before plan 08's real CLI gates (or the leakage precondition turns every PASS into INCONCLUSIVE).
- `catalog::tests::test_huggingface_catalog_known_models_modern` needs the live Hugging Face model listing (asserts Qwen2.5 is absent); unrelated, logged in deferred-items.md.

## Known stubs

None.

## Carry-overs for 662-07 and 662-08

- vox-gui tests reach bound-receipt fixtures through `vox_orchestrator::catalog::gate_test_support::{populate_workspace, stage_run, write_receipt, write_v98_receipt}` (4B only; the 27B data is not staged there).
- Plan 08: `gate_status::{collect_rows, render_markdown}` are the pair to compare against the postmortem table; `collect_rows(dir, root)` shows `run_dir` workspace-relative when under the root, absolute otherwise, so tracked fixtures must live under the root. `gate-status --write` rewrites `spoke_gates.json` byte-identically on a rerun.
- `--json` is now an object (`schema`, `generated_unix`, `source_commit`, `rows`), no longer a bare array; `source_commit` is the build-time `VOX_GIT_HASH`.

## Self-Check: PASSED

Commits 96221587e and 0d3fb18a6 are ancestors of HEAD; `gate_status_tests.rs`, `catalog_gate_tests.rs` and `catalog_gate_support.rs` exist.
