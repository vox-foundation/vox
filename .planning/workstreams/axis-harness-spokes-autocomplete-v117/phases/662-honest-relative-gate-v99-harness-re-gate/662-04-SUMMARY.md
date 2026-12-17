---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 04
subsystem: mens-eval-gate
tags: [mens, eval-gate, frozen-baselines, resolver, bound-inputs, gate-flag]
status: complete
requires:
  - phase: "662-02"
    provides: "GateState::Inconclusive, gate_state_bound"
  - phase: "662-03"
    provides: "relative_v2 judge, policy lint"
provides:
  - "contracts/mens/frozen-baselines.v1.json: all five v99 bases (0.8B, 2B, 4B, 9B, 27B) with eight suites each, rust_bench included"
  - "tracked v99 adapter answers and cards under contracts/reports/mens/v99-regate/<label>/"
  - "vox_populi::mens::gate_policy::{run_base_pin, resolve_spoke_gate, ladder_bound_inputs, policy_suite_files}"
  - "vox_populi::mens::frozen_baselines::legacy_bound_inputs"
  - "vox_populi::mens::gate_flag::{gate_flag, warning_for, retired_root_receipt}"
affects: [662-05, 662-06, 662-07, 662-08]
tech-stack:
  added: []
  patterns:
    - "policy comes only from domain-profiles eval_gate plus the base pin; the run directory name is never read"
    - "a gated spoke that cannot be resolved is not_run (no receipt) or needs_re_gate (receipt), never passed"
    - "staleness compares only the keys the receipt bound (gate_state_bound with Some(bound))"
key-files:
  created:
    - crates/vox-populi/src/mens/gate_policy_tests.rs
    - crates/vox-populi/src/mens/gate_flag.rs
    - crates/vox-populi/src/mens/gate_flag_tests.rs
    - contracts/mens/frozen-baselines/ (qwen35_0_8b, qwen35_2b, qwen35_9b, qwen38_27b; 4B from plan 01 plus rust_bench for all five)
    - contracts/reports/mens/v99-regate/ (adapter reports, cards, v99 root receipts)
  modified:
    - contracts/mens/frozen-baselines.v1.json
    - contracts/index.yaml
    - crates/vox-populi/src/mens/gate_policy.rs
    - crates/vox-populi/src/mens/frozen_baselines.rs
    - crates/vox-populi/src/mens/hub_repo.rs
    - crates/vox-populi/src/mens/hub_sync.rs
    - crates/vox-populi/src/mens/mod.rs
    - crates/vox-populi/Cargo.toml
    - crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs
key-decisions:
  - "base pin comes from the card (base_hf_id, else base_model) cross-checked with training_manifest.json; disagreement or absence is an error naming the card path"
  - "an empty legacy bound is {} so suite-less ladder receipts are not made stale by keys they never bound"
  - "gate_policy, frozen_baselines and gate_flag moved from the mens-hf-hub feature to mens (mens gains dep:vox-eval) so vox-orchestrator reaches them with no new crate edge"
  - "base_pin_of in frozen_baselines delegates to run_base_pin so bound inputs and the resolver cannot disagree about the pin"
requirements-completed: [GATE-01, GATE-05, GATE-06]
actuals:
  tokens: 60000
  tasks: 3
  commits: 3
plan_head_before: 69b5a94acef58527c211acf25a2ac5ef0ebb10b1
plan_head_after: babc15226f6613fa267d60117720ff95ef216ea1
---

# Phase 662 Plan 04: Five frozen bases, fail-closed resolver, shared gate flag

Every v99 harness size now has a tracked frozen base and tracked adapter answers; one resolver replaces the per-size YAML and run-directory-name guessing; and one reader (`gate_flag`) answers passed/failed/inconclusive/needs_re_gate/unknown for any run so no caller re-reads a stale ladder row.

## Tasks

| Task | Commit | What |
| ---- | ------ | ---- |
| 1 | 50ce68ea1 | Freeze 0.8B/2B/9B/27B bases and the rust_bench base for all five sizes; copy adapter reports and cards; index entries and digests; index registered in contracts/index.yaml |
| 2 | 7cb581426 | `resolve_spoke_gate`, bound-input `spoke_gate_rows`, `hub_sync` bound-aware ladder check, `size_policy_slug` deleted |
| 3 | babc15226 | `gate_flag` / `warning_for` / `retired_root_receipt`, modules moved under the `mens` feature |

## Measurements and findings

- No run-directory base report differed from the tracked `v99_baselines` copies (byte-identical, every size).
- No size lacked a rust base: all five (including 4B) have `rust_bench`, 80 items, scorer `eval_spoke::rust_bench v1`.
- Tracked files hold no `<macos-home>/` path (85 files checked).
- Carry-overs from 662-03 handled: `spoke_gate_rows` and `hub_sync` pass the bound; no remaining policy or test relies on a deleted per-size YAML (`size_policy_slug` and the `v99-` prefix override are gone; `git grep` is empty for both).

## Verification

- `cargo nextest run -p vox-populi --features mens-hf-hub frozen_baselines gate_policy gate_flag`: 37 passed (frozen_baselines 7, gate_policy 17, gate_flag 13 including the hub-publication test).
- `cargo nextest run -p vox-populi --features mens gate_flag`: 12 passed.
- `cargo check -p vox-ml-cli` and `cargo check -p vox-populi --features mens`: exit 0. vox-orchestrator is built as a dependency of vox-ml-cli in the later `cargo check -p vox-ml-cli --tests`; no vox-orchestrator file changed and `contracts/ci/crate-edges.allow.v1.json` is untouched.
- Mutation proofs (marker confirmed present, tests seen to fail, file restored, marker count 0 after):
  - resolver defaults a pin when the card has none: 3 failures (`a_card_without_a_pin_fails_closed_naming_the_card`, `spoke_gate_rows_ladder_passed_spokes_not_run`, `a_resolution_error_is_not_run_without_a_receipt_and_stale_with_one`).
  - an uncomputable relative row reads Passed: 2 failures (`a_resolution_error_is_not_run_without_a_receipt_and_stale_with_one`, `rust_without_a_frozen_base_can_never_read_passed`).
  - `gate_flag` maps NotRun to "passed": 4 failures.
  - `retired_root_receipt` drops the `suite.`-only check: 1 failure (`the_retired_27b_root_receipt_qualifies_and_nothing_else_does`).
  - ladder row kept in the fold of a claimed-spoke run: 4 failures including `a_claimed_spoke_run_ignores_its_ladder_row`.

## Deviations from Plan

**1. [Rule 1 - Consistency] `base_pin_of` delegated to `run_base_pin`.** Two readers of the pin could disagree; `bound_inputs` now uses the resolver's pin source. Its test asserts "missing base pin".

**2. [Documented behaviour change] gated spoke without a card reads not_run with "missing base pin".** The old reason "no receipt" no longer applies to profile rows of gated spokes; the existing test was updated.

**3. `pub(crate) mod tests` in gate_policy** so plan 05 reuses the workspace helpers.

**4. `run_gate.rs`:** one line changed (`resolve_spoke_policy_rel` call replaced by the policy path as given) because the removed function had no other caller; plan 05 replaces the spoke loop.

**5. Legacy vox-lang ladder receipts written before bound inputs existed read needs_re_gate** (missing bound key is a difference). Expected per plan; they need a re-gate.

## Known environment limit (pre-existing, not touched)

`mens/data/vuv_v2_bench/items.v1.jsonl` is absent on this branch, so the leakage precondition fails blocking against the real repo and `run_gate::tests::receipt_v2` (plus four others) fail. Real CLI gates here would read INCONCLUSIVE until `origin/main` is merged; tests inject a leakage function.

## Self-Check: PASSED

Commits 50ce68ea1, 7cb581426, babc15226 are ancestors of HEAD; `gate_flag.rs`, `gate_flag_tests.rs`, `gate_policy_tests.rs` and the frozen-baseline index exist.
