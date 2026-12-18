# Phase 670 Summary: SSOT Collapse, Tri-State Relative Gate, 3-Attempt Ledger & Corpus Audit

**Status:** Complete (`2026-12-16`)
**Requirements Covered:** `SSOT-01..06`, `GATE-10..15`, `CORP-02`

## Delivered Artifacts
1. **Spoke & Serving SSOT Unification (`SSOT-01..05`):**
   - `contracts/mens/spoke-scope-policy.v1.yaml` (`x-vox-version: 2`, `schema_version: 1`): pinned Dec 2026 CVE/precision baselines across all 7 serving backends (`oMLX`, `vLLM >= 0.35.0`, `SGLang >= 1.0.0`, `llama.cpp > 55abc39`, `CandleNative :11435`, `PopuliMesh`, `Ollama` fallback-only) and registered `predict` (`experimental_gated`).
   - `mens/config/domain-profiles.yaml` + `mix-{vox-arch,oratio}.yaml` + `eval-gates-{vox-arch,oratio}.yaml`: migrated active spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`, `ui-interop`) onto `qwen3_5_code` and `seq_len: 4096` (up to `2048` on `oratio`) while preserving `DEFAULT_MODEL_ID` and `hub-cards.yaml` contract pins; updated `domain_profiles::spoke_base_tests::v1_finetuned_spoke_set_is_exactly_four`.
   - `crates/vox-populi/src/mens/tensor/external_serving_handoff.rs`: added `min_engine_versions`, `training_base_precision`, `serving_precision_rule`, `banned_quant_tiers`, `with_precision_contract`, and `validate_serving_precision_compat` blocking `Q2_*`/`Q3_*`, `mxfp4`, unmerged NF4-on-BF16 (`-33 pp` EM cliff), `vllm < 0.35.0`, `sglang < 1.0.0`, and `mlx-lm == 0.31.0` / `< 0.32.2`.
2. **Tri-State Relative Gate & 3-Attempt Ledger (`GATE-10..15`):**
   - `crates/vox-eval/src/relative_gate.rs`: implemented `SuiteRole`, `TriStateVerdict` (`Pass | Fail | Inconclusive`), `exact_mcnemar_power`, `min_n_for_power`, `lint_gate_policy`, and `evaluate_relative_gate`.
   - `crates/vox-eval/src/attempt_ledger.rs`: implemented `DiagnosisClass`, `AttemptStatus` (`D-1` non-burning `ReGateOnly`/`IncompleteCapped`), `CellAttemptLedger` (`max_completed_attempts = 3`, `CapacityLimit` lock, single-cause `changed_axes` enforcement), and `audit_lora_hyperparam_preflight` (catching the `--use-rslora` $5.66\times$ LR multiplier, under-scaled `alpha/rank < 1.0`, `effective_batch_seqs >= 32`, `seq_len < 2048`, and `truncated_ratio > 0.05`).
3. **Architecture SSOT, Wave Plan & Corpus Audit (`SSOT-06`, `CORP-02`):**
   - `docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md` & `docs/superpowers/plans/2026-12-16-mens-hub-spoke-pipeline-v118.md`.
   - `CORPUS-AUDIT.json` & `CORPUS-AUDIT.md`: proved all 10 eval suites are under-powered (`n = 20..80 < 105`), found `181` React/JSX/Tailwind leaks, and uncovered the real VUV v2 shell primitive starvation (`scroll_area` appears `3` times in `v11_vox_lang_vuv2.jsonl`, `app_shell`/`dock_shell` `3`, `split_pane` `6`, explaining `scroll_region` hallucinations on `7/8` `vuv_shells` eval tasks).
