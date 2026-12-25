# Phase 670 Plan: SSOT Collapse, Tri-State Relative Gate, 3-Attempt Ledger & Corpus Audit

**Workstream:** `mens-hub-spoke-pipeline-v118` (`v11.8`)
**Requirements:** `SSOT-01..06`, `GATE-10..15`, `CORP-02` (audit prep)
**Execution Strategy:** 3 parallel `[PARALLEL-SAFE]` slices with disjoint file ownership (`670-A`, `670-B`, `670-C`), followed by sequential verification gates (`Hydrogen` -> `Carbon`/`Neon` `[plan review]`).

## Slice 670-A (`[PARALLEL-SAFE]` — `Flash` Subagent): Spoke, Preset, Profile & Serving Handoff SSOT Unification
- **Files:** `contracts/mens/spoke-scope-policy.v1.yaml`, `mens/config/domain-profiles.yaml`, `mens/config/mix-vox-arch.yaml`, `mens/config/mix-oratio.yaml`, `mens/config/eval-gates-vox-arch.yaml`, `mens/config/eval-gates-oratio.yaml`, `crates/vox-populi/src/mens/tensor/external_serving_handoff.rs`
- **Invariants:**
  - Preserve `DEFAULT_MODEL_ID` (`Qwen/Qwen3-8B@...`) and `agentic_default`/`strong_code_default`/`small_code_default` pins in `gpu-specs.yaml` and `training-presets.v1.yaml` so existing contract tests pass.
  - Keep `mens/config/hub-cards.yaml` golden-aligned (`index_card.rs` forbids `SpokeStatus::Planned` and enforces byte-exact golden `index.md` + `has_stray_digit`).
  - Point active spokes in `mens/config/domain-profiles.yaml` (`vox-lang`, `harness`, `vox-arch`, `oratio`, `ui-interop`) to `qwen3_5_code`, `preset: qwen35_4b`, `seq_len: 4096` (keeping `rust` for `spokes_for_lanes` test compatibility).
  - Add precision/quantization/CVE guard fields + `validate_serving_precision_compat` unit-tested validator to `external_serving_handoff.rs`.

## Slice 670-B (`[PARALLEL-SAFE]` — `Flash` Subagent): Tri-State Relative Gate & 3-Attempt Ledger + LoRA-Scale Preflight
- **Files:** `crates/vox-eval/src/relative_gate.rs`, `crates/vox-eval/src/attempt_ledger.rs`, `crates/vox-eval/src/lib.rs`
- **Invariants:**
  - `relative_gate.rs`: `SuiteRole`, `TriStateVerdict` (`Pass | Fail | Inconclusive`), `exact_mcnemar_power`, `evaluate_relative_gate`, `lint_gate_policy`, plus unit tests (`base-vs-base null`, `v9.9 4B 31/13 p=0.0096`, `n=24` under-powered `Inconclusive`, policy linter rejections).
  - `attempt_ledger.rs`: `DiagnosisClass`, `AttemptStatus` (`Completed | ReGateOnly | IncompleteCapped`), `CellAttemptLedger` (`max_completed_attempts = 3`, `D-1` non-burning re-gates/caps, single-cause `manifest_diff_axes` check), and `audit_lora_hyperparam_preflight` catching `--use-rslora` $5.66\times$ LR multiplier, `effective_batch_seqs >= 32`, `seq_len < 2048`, and `truncated_rows_ratio > 0.05`.

## Slice 670-C (`[PARALLEL-SAFE]` — `Flash-Lite` Subagent): Full-Corpus Contamination, JSX/Legacy & Primitive Coverage Audit
- **Files:** `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/CORPUS-AUDIT.json`, `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/CORPUS-AUDIT.md`
- **Scope:** Read-only scan of `mens/data/**` reporting exact counts and sample IDs for JSX/React leaks, `/recipes` route/held-out collisions, 30-primitive histogram gaps (`scroll_region`, `@live`, etc.), and under-powered suites (`n < 105`).

## Verification Criteria
1. `rustfmt --edition 2024` clean on all modified `.rs` files.
2. `timeout 600s cargo test -p vox-eval --lib` passes (`0` failures).
3. `timeout 600s cargo test -p vox-populi --features mens-train spoke_policy_guard`, `hub_card`, `domain_profiles`, `spoke_validate`, and `external_serving_handoff` all pass.
4. `timeout 300s cargo run -p vox-doc-pipeline -- --lint-only --paths docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md` passes.
5. `timeout 300s cargo run -p vox-arch-check` exits `0`.
