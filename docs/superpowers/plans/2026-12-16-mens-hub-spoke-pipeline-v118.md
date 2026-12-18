# MENS Hub-and-Spoke Pipeline (`v11.8`) Implementation Plan — Antigravity Multi-Model Edition

> **For agentic workers:** REQUIRED SUB-SKILL: Use [`crates/vox-skills/skills/superpowers/subagent-driven-development.skill.md`](../../../crates/vox-skills/skills/superpowers/subagent-driven-development.skill.md) to execute wave-by-wave, [`crates/vox-skills/skills/superpowers/dispatching-parallel-agents.skill.md`](../../../crates/vox-skills/skills/superpowers/dispatching-parallel-agents.skill.md) for `[PARALLEL-SAFE]` fan-out, [`crates/vox-skills/skills/superpowers/test-driven-development.skill.md`](../../../crates/vox-skills/skills/superpowers/test-driven-development.skill.md) for red-green-refactor, and [`crates/vox-skills/skills/superpowers/verification-before-completion.skill.md`](../../../crates/vox-skills/skills/superpowers/verification-before-completion.skill.md) before every commit. Steps use checkbox (`- [ ]`) syntax.

> **🤖 EXECUTION TARGET — ANTIGRAVITY HANDOFF (`docs/src/contributors/antigravity-handoff-and-skill-gaps-2026-06-18.md`).**
> This plan covers **Milestone `v11.8` (`mens-hub-spoke-pipeline-v118`, Phases `670–677`)** across **5 Waves (`Wave 0`–`Wave 4`)**. It replaces ad-hoc shell mixing, under-powered `n=24` gates, `--use-rslora` $5.66\times$ LR traps, and recursive subagent spawning with a decoupled Control/Data-Plane Hub-and-Spoke architecture, 4-tier execution triage, 4-layer semantic decontamination, `0.8B`-first canary gating (`G0..G5`), and 6-hub precision-matched serving before any `>= 2B` multi-epoch GPU training runs start.

---

## 1. Antigravity Multi-Model Role Allocation & Operating Rules

### 1.1 Model Roster by Role

| Model Role | Antigravity Model / Config | Assigned Responsibilities |
|---|---|---|
| **Gemini 4 Hydrogen** | Coordinator (`inherit`) | Single-thread wave coordinator, `[SEQUENTIAL]` integration, `cargo test -p <crate>`, `cargo clippy -p <crate> -- -D warnings`, `rustfmt --edition 2024 <files>`, `cargo run -p vox-arch-check`, 1-Metal-GPU training/canary execution, git commits. |
| **Gemini Flash** | `Model: "flash"` | Parallel disjoint implementation subagents (3–4 concurrent workers per wave on `[PARALLEL-SAFE]` tasks with strictly non-overlapping file lists). |
| **Gemini Flash-Lite** | `Model: "flash_lite"` | High-volume read-only corpus, JSONL, HIR diagnostic, and JSON-schema surface scans (`CORPUS-AUDIT`, post-purge leakage scans, schema spacing audits). |
| **Gemini 4 Neon** | `High` / `Extra` | Statistical and math verification, exact binomial McNemar power audits, `effective_lora_lr` / $\alpha/r$ math checks, quantization parity checks, and **doubt audits between waves**. |
| **Gemini 4 Carbon** | Architect / Reviewer | Architectural planning, SSOT ownership (`mens-hub-spoke-pipeline-v118-ssot-2026.md`), layers/crate-boundary compliance, and **`[plan review]` wave transitions** (Wave 0 → 1 → 2 → 3 → 4). |

### 1.2 Non-Negotiable Operating Rules

1. **Disjoint Parallelism:** Never dispatch two `Gemini Flash` subagents that touch the same file. Shared index/registry files (`lib.rs`, `mod.rs`, `domain-profiles.yaml`) are assigned to **at most one** task per wave or deferred to `Gemini 4 Hydrogen` in the wave's `[SEQUENTIAL]` integration task.
2. **Two-Strike Circuit Breaker:** If a subagent or verification command fails twice on the same failure mode, STOP, record a 1-paragraph handoff note, and escalate to `Gemini 4 Carbon` / `Gemini 4 Neon` before re-dispatching.
3. **Foreground + Timeout Discipline:** Prefix every build/test command with GNU `timeout` (e.g., `timeout 600s cargo test -p <crate>`). Never run `cargo test --workspace` or `cargo fmt --all`. Format only edited Rust files with `rustfmt --edition 2024 <files>` (or `cargo fmt -p <crate>`).
4. **VoxLang-First Automation:** All automation scripts are `.vox` files run via `vox run` (e.g., `scripts/mens-canary-pipeline.vox`). Never create `.ps1`, `.sh`, or `.py` glue scripts.
5. **Docs & Hub-Card Lint Traps:**
   - Every new file under `docs/src/` MUST start with valid YAML frontmatter + `<!-- kb:summary -->` and MUST write `` `spoke:vox-lang` `` (never bare `` `vox-lang` ``, which trips `vox audit docs --check-drift`).
   - `mens/config/hub-cards.yaml` prose (`spokes[*].purpose`, `sizes[*].why`) MUST contain zero stray ASCII digits outside `SIZES` tokens (`has_stray_digit` in `crates/vox-populi/src/mens/hub_card/config.rs`).
6. **1-Metal-GPU Mutual Exclusion:** Never run QLoRA training (`vox-plugin-mens-candle-metal`) concurrently with a resident `oMLX` serving process on Apple Silicon.

---

## 2. Six-Gate Canary Pipeline (`G0..G5`) & Deployed Promotion Contract

Every spoke trained under `v11.8` MUST pass `G0` through `G5` in sequence before `2B -> 4B -> 9B -> 27B` ladder escalation, and the resulting quantized artifact MUST pass all 6 deployed-artifact `eval-gate` checks inside its live target engine (`oMLX`, `vLLM`, `llama.cpp`, `Candle`):

| Gate | Stage | Hard Pass / Stop Criteria |
|---|---|---|
| **`G0`** | Distillation Contract | Capability-only distillation; static cache-stabilized `mens/config/system_prompt.txt` across train and eval. |
| **`G1`** | Corpus Construction | Deterministic `vox-ml-cli mens corpus build-spoke-dataset`: `100%` `vox check` + all 5 VUV v2 static passes; `0` `import react.*` / `use_state` / `className=` / `raw_class=` / `onClick=` leaks; 30-primitive minimum floor (`scroll_region >= 15`); `70%` core / `20%` edge+repair / `10%` OOS refusal; `--max-anchor-ratio 0.35`. |
| **`G2`** | Decontamination & Power | 4-layer `HeldoutFirewall` pre-split (n-gram + Type-2 AST clone + `Qwen3-Embedding-0.6B` cosine $\tau \ge 0.80$ + borderline judge); primary suites `n >= 105` (`>= 80%` statistical power at `+12 pp`) + sealed confirmation split (`training_eligible: false`). |
| **`G3`** | Hyperparameters & Objective | `all-linear` (`--lora-exclude-lm-head`), standard $\alpha/r = 2.0$ ($r \in \{16, 32\}$; `--use-rslora` blocked for $r \le 32$), `effective_batch_seqs <= 16`, `seq_len: 4096`, `effective_lora_lr` preflight clean, SFT primary (or frozen-ref KL/RPO for base-refinement spokes). |
| **`G4`** | `0.8B` Micro-Overfit Probe | `Qwen3.5-0.8B` `32` steps (~2 min): monotonic loss drop `> 40%`, non-zero grads on all 7 linear projections, `0` skipped `SyntaxSpan` alignments, `>= 28/32` train-slice compile rate. |
| **`G5`** | `0.8B` Learning Curve | `500 -> 1,500 -> 5,000` rows on `0.8B`; Epoch-1 / 50-step `sequential_mcnemar` non-regression (`b_only <= 3`, `>= +1.5 pp` lift per data doubling, $p < 0.05$) before any `2B -> 4B -> 9B -> 27B` escalation. |
| **Deployed `eval-gate`** | Live Endpoint Promotion | Against the actual quantized artifact (`Q8_0` / `Q4_K_M` / `MLX-4bit` / Candle NF4+LoRA): (1) `n_infra_errors == 0`, (2) `n_cheated == 0`, (3) `b_only <= 3`, (4) `paired_ni` collateral pass, (5) Holm-corrected exact McNemar $p < 0.05$, (6) FP16-vs-quantized OOS refusal parity + CSA LoRA backdoor scan clean. |

---

## 3. Master Wave & File Ownership Matrix

| Wave | Phases | Requirements | Parallel Workers (`Flash` / `Flash-Lite` / `Carbon`) | Coordinator + Auditor |
|---|---|---|---|---|
| **Wave 0** | Phase 670 | `SSOT-01..06`, `GATE-10..15`, `CORP-02` prep | `0.1` (`Flash`), `0.2` (`Flash`), `0.3` (`Flash-Lite`), `0.4` (`Carbon`) | `Hydrogen` -> `Neon` -> `Carbon` |
| **Wave 1** | Phase 671 | `CORP-01..06` (`G0..G2`) | `1.1` (`Flash`), `1.2` (`Flash`), `1.3` (`Flash`), `1.4` (`Flash-Lite`) | `Hydrogen` -> `Neon` -> `Carbon` |
| **Wave 2** | Phases 672–674 | `TRIAGE-01..06`, `CTRL-01..06`, `GRAM-01..05` | `2.1` (`Flash`), `2.2` (`Flash`), `2.3` (`Flash`), `2.4` (`Flash`), `2.5` (`Flash-Lite`) | `Hydrogen` -> `Neon` -> `Carbon` |
| **Wave 3** | Phase 675 | `HUBS-01..07` | `3.1` (`Flash`), `3.2` (`Flash`), `3.3` (`Flash`) | `Hydrogen` -> `Neon` -> `Carbon` |
| **Wave 4** | Phases 676–677 | `CANARY-01..07` (`G4..G5` + Escalation) | `4.1` (`Flash`), then sequential GPU/gate chain `4.2 -> 4.3 -> 4.4 -> 4.5` | `Hydrogen` -> `Neon` -> `Carbon` |

---

## Wave 0 — Phase 670: SSOT Collapse, Tri-State Relative Gate, 3-Attempt Ledger & Corpus Audit

**Target Requirements:** `SSOT-01..06`, `GATE-10..15`, `CORP-02` (audit prep).
**Reference Phase Plan:** [`.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/670-PLAN.md`](../../../.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/670-PLAN.md).

### Pre-flight `[SEQUENTIAL]` (`Gemini 4 Hydrogen`)
- [ ] Run baseline architectural & crate-scoped checks before dispatching Wave 0 subagents:
  - `timeout 300s cargo run -p vox-arch-check`
  - `timeout 600s cargo test -p vox-eval --lib`
  - `timeout 600s cargo test -p vox-populi --features mens-train spoke_policy_guard`
  - Confirm `DEFAULT_MODEL_ID` in `crates/vox-populi/src/mens/mod.rs` and `has_stray_digit` in `crates/vox-populi/src/mens/hub_card/config.rs:94`.

### Task 0.1 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Spoke, Preset, Profile & Serving Handoff SSOT Unification (`SSOT-01..05`)
- **Disjoint Files:**
  - Modify:
    - `contracts/mens/spoke-scope-policy.v1.yaml`
    - `contracts/mens/training-presets.v1.yaml`
    - `mens/config/gpu-specs.yaml`
    - `mens/config/domain-profiles.yaml`
    - `mens/config/hub-cards.yaml`
    - `crates/vox-populi/src/mens/tensor/external_serving_handoff.rs`
  - Create:
    - `mens/config/mix-vox-arch.yaml`
    - `mens/config/mix-oratio.yaml`
    - `mens/config/eval-gates-vox-arch.yaml`
    - `mens/config/eval-gates-oratio.yaml`
- **Steps:**
  - [ ] Bump `contracts/mens/spoke-scope-policy.v1.yaml` (`x-vox-version: 2`, `seq_len: 4096`, `max_loras: 4`), codifying canonical active (`vox-lang`, `harness`, `vox-arch`, `oratio`), experimental gated (`ui-interop`, `predict`), Tier-1 non-LoRA (`embedder`, `SelectionIntent` router), retired (`tool-selection`, `argument-generation`), and 8 compiler-owned forbidden spokes.
  - [ ] Update `contracts/mens/training-presets.v1.yaml` and `mens/config/gpu-specs.yaml` for the `qwen3_5_code` (`0.8B`–`27B`) ladder (`seq_len: 4096`, standard $\alpha/r = 2.0$ for $r \in \{16, 32\}$, `effective_batch_seqs <= 16`) while preserving `DEFAULT_MODEL_ID` and `agentic_default`/`strong_code_default`/`small_code_default` contract pins.
  - [ ] Update `mens/config/domain-profiles.yaml` so active spokes point to `qwen3_5_code`, `preset: qwen35_4b`, `seq_len: 4096` (retaining `rust` for `spokes_for_lanes` compatibility) and create `mix-{vox-arch,oratio}.yaml` + `eval-gates-{vox-arch,oratio}.yaml`.
  - [ ] Audit `mens/config/hub-cards.yaml` to ensure zero `SpokeStatus::Planned`, golden-aligned index copy, and zero digits outside `SIZES` (`has_stray_digit`).
  - [ ] Extend `ExternalServingHandoffV1` in `crates/vox-populi/src/mens/tensor/external_serving_handoff.rs` with `min_engine_versions`, `training_base_precision`, `serving_precision_rule`, `banned_quant_tiers`, and unit-tested `validate_serving_precision_compat` (rejecting unmerged NF4-on-BF16, `mxfp4`, `Q3_*`/`Q2_*`, `vLLM < 0.35.0`, `mlx-lm == 0.31.0`).
- **Task Verification:**
  - `timeout 600s cargo test -p vox-populi --features mens-train spoke_policy_guard`
  - `timeout 600s cargo test -p vox-populi --features mens-train hub_card`
  - `timeout 600s cargo test -p vox-populi --features mens-train domain_profiles`
  - `timeout 600s cargo test -p vox-populi --features mens-train spoke_validate`
  - `timeout 600s cargo test -p vox-populi --features mens-train external_serving_handoff`

### Task 0.2 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Tri-State Relative Gate, 3-Attempt Ledger & LoRA-Scale Preflight (`GATE-10..15`, `SSOT-03`)
- **Disjoint Files:**
  - Create:
    - `crates/vox-eval/src/relative_gate.rs`
    - `crates/vox-eval/src/attempt_ledger.rs`
  - Modify:
    - `crates/vox-eval/src/lib.rs`
- **Steps:**
  - [ ] Write failing unit tests first (TDD) in `crates/vox-eval/src/relative_gate.rs` covering: base-vs-base null control (`Inconclusive`, never `Pass`), `v9.9` 4B (`31` gains / `13` losses, exact $p = 0.0096$ -> `Pass`), under-powered `n=24` -> `Inconclusive`, and `lint_gate_policy` rejecting `0.0` floors, sub-base floors, `max_mcnemar_p >= 1.0`, and missing base SHA pins.
  - [ ] Implement `SuiteRole` (`PrimaryMcNemar`, `GuardNonInferiority`, `DiagnosticHolm`), `TriStateVerdict` (`Pass | Fail | Inconclusive`), `exact_mcnemar_power`, `evaluate_relative_gate`, and `lint_gate_policy` in `relative_gate.rs`.
  - [ ] Write failing unit tests first in `crates/vox-eval/src/attempt_ledger.rs` covering: `max_completed_attempts = 3`, `D-1` non-burning `ReGateOnly`/`IncompleteCapped` receipts, `manifest_diff_axes` enforcement against prior `DiagnosisClass`, hard block on `CapacityLimit` or attempt `#4`, and `audit_lora_hyperparam_preflight` catching `--use-rslora` $5.66\times$ LR amplification, `effective_batch_seqs >= 32`, `seq_len < 2048`, and `truncated_rows_ratio > 0.05`.
  - [ ] Implement `DiagnosisClass`, `AttemptStatus`, `CellAttemptLedger`, and `audit_lora_hyperparam_preflight` in `attempt_ledger.rs`, and export both modules in `crates/vox-eval/src/lib.rs`.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-eval --lib relative_gate`
  - `timeout 600s cargo test -p vox-eval --lib attempt_ledger`

### Task 0.3 `[PARALLEL-SAFE]` (`Gemini Flash-Lite`, `Model: "flash_lite"`): Full-Corpus Contamination, JSX/Legacy & Primitive Coverage Audit (`CORP-02` prep)
- **Disjoint Files:**
  - Create (read-only scan over `mens/data/**` + `mens/data/train/v11_vox_lang/RECIPE.md`):
    - `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/CORPUS-AUDIT.json`
    - `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/670-ssot-collapse-relative-gate-and-attempt-ledger/CORPUS-AUDIT.md`
- **Steps:**
  - [ ] Scan all JSONL files under `mens/data/` (including `verified_vox_codegen_v2.jsonl`, `train_mixed_*.jsonl`, `mix_sources/`, `vuv_v2_heldout/`, `harness_suites/`, `vox_arch_rust_bench/`) and `mens/data/train/v11_vox_lang/RECIPE.md`.
  - [ ] Record exact row counts, file paths, and sample IDs for: (a) legacy React/JSX tokens (`import react.`, `use_state`, `className=`, `raw_class=`, `onClick=`), (b) `/recipes` (`v11_cov_route_recipes`) route overlaps against `vuv_v2_heldout`, (c) 30-primitive VUV v2 histogram gaps (`scroll_region`, `@live`, etc.), and (d) all eval suites with `n < 105`.

### Task 0.4 `[PARALLEL-SAFE]` (`Gemini 4 Carbon`): Author `v11.8` Architecture SSOT (`SSOT-06`)
- **Disjoint Files:**
  - Create:
    - `docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md`
- **Steps:**
  - [ ] Author `docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md` with valid YAML frontmatter (`title`, `description`, `category: "Architecture SSOTs"`, `topic`, `domain`, `authorship: "llm-assisted"`, `authorship_model`), 40–120 word `<!-- kb:summary -->`, and `spoke:vox-lang` naming hygiene (zero bare `` `vox-lang` ``).
  - [ ] Document the decoupled Control/Data-Plane architecture, 4-tier execution triage, `G0..G5` gates, 4-layer decontamination, `relative_gate` + `attempt_ledger`, and 6-hub precision/CVE contract.

### Task 0.5 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` -> `Gemini 4 Neon` -> `Gemini 4 Carbon`): Wave 0 Integration, Doubt Audit & `[plan review]`
- [ ] (`Hydrogen`) Format modified Rust files (`rustfmt --edition 2024 crates/vox-eval/src/relative_gate.rs crates/vox-eval/src/attempt_ledger.rs crates/vox-eval/src/lib.rs crates/vox-populi/src/mens/tensor/external_serving_handoff.rs`).
- [ ] (`Hydrogen`) Run full Wave 0 gate commands:
  - `timeout 600s cargo test -p vox-eval --lib`
  - `timeout 600s cargo clippy -p vox-eval -- -D warnings`
  - `timeout 600s cargo test -p vox-populi --features mens-train` (`spoke_policy_guard`, `hub_card`, `domain_profiles`, `spoke_validate`, `external_serving_handoff`)
  - `timeout 300s cargo run -p vox-doc-pipeline -- --lint-only --paths docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md`
  - `timeout 300s cargo run -p vox-cli -- audit docs --check-drift`
  - `timeout 300s cargo run -p vox-arch-check`
- [ ] (`Gemini 4 Neon` — Doubt Audit): Independently verify exact binomial McNemar power math in `relative_gate.rs`, `--use-rslora` $5.66\times$ `effective_lora_lr` arithmetic in `attempt_ledger.rs`, and `CORPUS-AUDIT.json` counts.
- [ ] (`Gemini 4 Carbon` — `[plan review]`): Confirm Wave 0 green + sign off transition to Wave 1.
- **Wave 0 Re-plan If:**
  - `DEFAULT_MODEL_ID` or `hub_card::config::has_stray_digit` breaks existing contract tests (`size_select.rs`, `training_selection.rs`) -> isolate `DEFAULT_MODEL_ID` shim vs `domain-profiles.yaml` pins before proceeding.
  - `CORPUS-AUDIT.json` reveals `> 50%` of `vuv_v2_bench` or `harness_suites` requires synthetic regeneration -> allocate dedicated seed synthesis batch in Wave 1 Task 1.2 before running `G2`.

---

## Wave 1 — Phase 671: 4-Layer Semantic Decontamination, Clean Corpus Rebuild & `n >= 105` Suites

**Target Requirements:** `CORP-01..06` (implements `G0`, `G1`, and `G2`).

### Task 1.1 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): 4-Layer `HeldoutFirewall` Upgrade (`CORP-01`, `G2`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-corpus/src/corpus/v7/structural_dedup.rs`
    - `crates/vox-corpus/src/corpus/v7/decontaminate.rs`
- **Steps:**
  - [ ] Add Type-2 AST clone normalizer (alpha-renaming identifiers & literals) to `structural_dedup.rs` with unit tests proving renamed-variable clones hash identically.
  - [ ] Upgrade `HeldoutFirewall` in `decontaminate.rs` to execute all 4 layers strictly **before** train/val/test splitting: (1) exact/5-8-gram lexical filter, (2) Type-2 AST clone hash match, (3) `Qwen3-Embedding-0.6B` dense top-100 cosine similarity screen ($\tau \ge 0.80$), and (4) borderline judge quarantine log (`quarantine.jsonl`) for scores near $\tau$.
  - [ ] Add unit tests proving a paraphrased / alpha-renamed duplicate at cosine $\ge 0.80$ is caught even with `0%` 8-gram overlap.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-corpus v7::`

### Task 1.2 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Deterministic Rust `build-spoke-dataset` Builder & Legacy Purge (`CORP-03..05`, `G0`, `G1`)
- **Disjoint Files:**
  - Create:
    - `crates/vox-ml-cli/src/commands/corpus/build_spoke_dataset.rs`
  - Modify:
    - `crates/vox-ml-cli/src/commands/corpus/mod.rs`
    - `crates/vox-ml-cli/src/commands/corpus/rust_spoke_mix.rs`
    - `mens/config/system_prompt.txt`
    - `mens/data/train/v11_vox_lang/RECIPE.md`
- **Steps:**
  - [ ] Freeze `mens/config/system_prompt.txt` as the static, cache-stabilized `G0` prompt (capability-only distillation; no bloated task-specific prompt leakage).
  - [ ] Implement `build_spoke_dataset.rs` (wired in `corpus/mod.rs`) replacing `mens/data/train/v11_vox_lang/RECIPE.md` shell `awk`/`shuf` scripts:
    - Enforce `100%` `vox check` + all 5 VUV v2 static passes.
    - Purge or `vox import-ui` lift every `import react.*`, `use_state`, `className=`, `raw_class=`, and `onClick=` row.
    - Strip `v11_cov_route_recipes` / `/recipes` held-out route collisions identified in `CORPUS-AUDIT.json`.
    - Enforce minimum floor across all 30 VUV v2 primitives (`scroll_region >= 15`).
    - Enforce `70%` core / `20%` edge + leak-free `--compiler-repair` / `10%` OOS refusal mix with `--max-anchor-ratio 0.35` and permissive-license filter (`rust_spoke_mix.rs`).
    - Apply Hammer 2.1 + CIPR function/parameter randomization for `harness` training rows.
  - [ ] Retire `mens/data/train/v11_vox_lang/RECIPE.md` with a deprecation header pointing to `vox-ml-cli mens corpus build-spoke-dataset`.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-ml-cli --lib corpus`

### Task 1.3 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Expand Primary Suites to `n >= 105` & Sealed Confirmation Splits (`CORP-06`, `G2`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-corpus/src/corpus/v11_heldout_suites.rs`
    - `crates/vox-corpus/src/corpus/harness_v98/slices.rs`
  - Create:
    - `contracts/mens/frozen-baselines/README.md`
- **Steps:**
  - [ ] Expand `vuv_v2_heldout`, `harness_v98`, and `vox_arch_rust_bench` generators/fixtures in `v11_heldout_suites.rs` and `harness_v98/slices.rs` to **`n >= 105`** primary items (`>= 80%` statistical power at `+12 pp`), plus a separate **sealed confirmation split** (`training_eligible: false`) and **HumanEval-Vox** cross-language control fixtures.
  - [ ] Create `contracts/mens/frozen-baselines/README.md` defining tracked frozen-baseline schema, BLAKE3 suite item digests, and base checkpoint commit-SHA pins (`D-2`).
- **Task Verification:**
  - `timeout 600s cargo test -p vox-corpus v11_heldout_suites`
  - `timeout 600s cargo test -p vox-corpus harness_v98`

### Task 1.4 `[PARALLEL-SAFE]` (`Gemini Flash-Lite`, `Model: "flash_lite"`): Post-Purge Dataset & Suite Power Verification Scan
- **Disjoint Files:**
  - Create (read-only audit after 1.1–1.3 build):
    - `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/671-4-layer-decontamination-and-clean-corpus/CORPUS-VERIFICATION.md`
- **Steps:**
  - [ ] Scan emitted spoke datasets and `vuv_v2_heldout`, `harness_v98`, `vox_arch_rust_bench` manifests to verify: `0` JSX/React tokens, `0` `/recipes` overlaps, `scroll_region >= 15`, all 30 VUV primitives represented, and `n >= 105` on all primary suites.

### Task 1.5 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` -> `Gemini 4 Neon` -> `Gemini 4 Carbon`): Wave 1 Integration, `G0..G2` Verification & `[plan review]`
- [ ] (`Hydrogen`) Format modified Rust files (`rustfmt --edition 2024 ...`).
- [ ] (`Hydrogen`) Run full Wave 1 tests & architecture gates:
  - `timeout 600s cargo test -p vox-corpus`
  - `timeout 600s cargo test -p vox-ml-cli --lib corpus`
  - `timeout 600s cargo clippy -p vox-corpus -- -D warnings`
  - `timeout 300s cargo run -p vox-arch-check`
- [ ] (`Gemini 4 Neon` — Doubt Audit): Verify `exact_mcnemar_power` yields `>= 0.80` at `+12 pp` on all `n >= 105` suites, verify 4-layer decontamination catches synthetic Type-2 & cosine-`0.82` paraphrases, and confirm sealed confirmation split has zero overlap with train/val.
- [ ] (`Gemini 4 Carbon` — `[plan review]`): Sign off `G0..G2` completion and transition to Wave 2.
- **Wave 1 Re-plan If:**
  - `Qwen3-Embedding-0.6B` inference throughput on large JSONL pools exceeds local CPU budget -> shard embedding index into `contracts/kb/eval/` precomputed cache or run Metal-accelerated batch embed pass (never concurrently with training).
  - Purging React/JSX + `/recipes` leaves `< 1,500` clean `spoke:vox-lang` rows -> run deterministic AST template expansion in `build_spoke_dataset.rs` before Wave 4 canary.

---

## Wave 2 — Phases 672–674: 4-Tier Triage, Control-Plane Star Topology & Full-Module Grammar Export

**Target Requirements:** `TRIAGE-01..06`, `CTRL-01..06`, `GRAM-01..05`.
**Parallelism Design:** Five tasks target strictly disjoint files across `vox-orchestrator-mcp`, `vox-compiler`, `vox-orchestrator`, `vox-populi`, `vox-grammar-export`, and `vox-constrained-gen`.

### Task 2.1 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Tier-0 RTK Stdout Pruning, `31/31` HIR `correction_hint` & Tier-2 Edge Hooks (`TRIAGE-01`, `TRIAGE-02`, `TRIAGE-06`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/lifecycle_hooks.rs`
    - `crates/vox-compiler/src/typeck/diagnostics.rs`
    - `crates/vox-orchestrator-mcp/src/llm_bridge/provider_adapter.rs`
    - `crates/vox-orchestrator-mcp/src/llm_bridge/local_health.rs`
- **Steps:**
  - [ ] Implement `<25 ms` Tier-0 RTK-style CLI stdout pruning inside `lifecycle_hooks.rs` (`PostToolBatch`), stripping passing-test noise by `60%–90%` while persisting full raw stdout under `.vox/cache/tee/` (unit test latency + tee file creation + failure preservation).
  - [ ] Populate structured `correction_hint` payloads across all `31/31` HIR diagnostic sites in `crates/vox-compiler/src/typeck/diagnostics.rs` with exhaustive test coverage verifying zero `None` hints across HIR error variants.
  - [ ] Wire Tier-2 edge hooks in `provider_adapter.rs` and `local_health.rs` for `LFM3-1.7B` (`Q4_0` 128K log triage on 8–16 GB hosts) and macOS `SystemLanguageModel` zero-VRAM prose-formatting offload.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-compiler typeck::diagnostics`
  - `timeout 600s cargo test -p vox-orchestrator-mcp lifecycle_hooks`
  - `timeout 600s cargo test -p vox-orchestrator-mcp llm_bridge::local_health`

### Task 2.2 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Calibrated Tier-1 Encoder Router & KV-Cache-Preserving MCP Shortlisting (`TRIAGE-03`, `TRIAGE-04`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/types.rs`
    - `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs`
    - `crates/vox-orchestrator-mcp/src/llm_bridge/tool_selection.rs`
- **Steps:**
  - [ ] Update `model_route_policy/{types,resolve}.rs` to populate `SelectionIntent` via calibrated Tier-1 encoders (`Qwen3-Embedding-0.6B` / `GLiNER2.5-Decide` with `ECE < 0.06` temperature-scaling config and `>= 97%` OOS abstention), removing generative `0.8B` LoRA router dispatch and keeping GPU KV slots uncontended.
  - [ ] Upgrade `select_tools_for_turn_ranked` in `tool_selection.rs` to partition tool definitions into an **immutable spoke-pinned core prefix (`<= 6` tools)** at index `0` plus an **append-only session-monotonic semantic shortlist (`<= 4` overflow tools)**, adding multi-turn prefix-stability tests proving index `0..core_len` never mutates across turns.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-orchestrator-mcp model_route_policy`
  - `timeout 600s cargo test -p vox-orchestrator-mcp tool_selection`

### Task 2.3 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Control-Plane Star Topology, Meta Rule-of-2, `BLAKE3` Pinning, `SchemaShield-Lite` & `--offline` Privacy Ledger (`CTRL-01..06`, `TRIAGE-05`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-orchestrator/src/subagent_dispatch.rs`
    - `crates/vox-compiler/src/typeck/boilerplate_grafts.rs`
    - `crates/vox-orchestrator-mcp/src/profiles.rs`
    - `crates/vox-orchestrator-mcp/src/dispatch.rs`
    - `crates/vox-populi/src/transport/router.rs`
    - `crates/vox-populi/src/transport/mod.rs`
  - Create:
    - `contracts/kb/redteam/injecagent-wasp.v1.jsonl`
- **Steps:**
  - [ ] In `crates/vox-orchestrator/src/subagent_dispatch.rs` (and synced invariant comment/check in `boilerplate_grafts.rs`), tighten `DispatchConfig::max_chain_depth` from `5` to `1` (`chain_depth >= 1 -> DispatchDecision::Reject` + `ChainDepthAlertEvent`), cap concurrent fan-out at `<= 7` workers, force single-file `.vox` edits to `DispatchDecision::Inline`, strip `Edit`/`Write` from the lead hub during active fan-out (Kernel Mode), and strip `Task` from `<150`-line leaf workers returning typed JSON receipts only (User Mode).
  - [ ] In `crates/vox-orchestrator-mcp/src/profiles.rs`, enforce Meta Rule-of-2 capability intersection (`UntrustedInput` + `PrivateWorkspaceOrClavis` + `ExternalEgressOrMutation` forbidden simultaneously).
  - [ ] In `crates/vox-orchestrator-mcp/src/dispatch.rs`, enforce `BLAKE3` `tools/list` schema/description pinning (fail-closed on mid-session metadata drift) and `SchemaShield-Lite` pre-call `serde_json::Value` validation + 1-shot constrained repair ahead of handler dispatch.
  - [ ] In `crates/vox-populi/src/transport/{router,mod}.rs`, enforce `--offline` loopback-only socket binding (`127.0.0.1`, proxies/redirects disabled) and expose `GET /v1/privacy/ledger` returning tagged `privacy_class` egress audit records.
  - [ ] Create `contracts/kb/redteam/injecagent-wasp.v1.jsonl` and unit tests verifying `InjecAgent` / WASP prompt-injection and adapter-exfiltration attempts are blocked by Meta Rule-of-2 and `BLAKE3` pin checks.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-orchestrator subagent_dispatch`
  - `timeout 600s cargo test -p vox-orchestrator-mcp profiles`
  - `timeout 600s cargo test -p vox-orchestrator-mcp dispatch`
  - `timeout 600s cargo test -p vox-populi transport`

### Task 2.4 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Full-Module Grammar Export, Unconstrained `<think>` & Discriminator-First Schemas (`GRAM-01..05`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-grammar-export/src/gbnf.rs`
    - `crates/vox-grammar-export/src/lark.rs`
    - `crates/vox-grammar-export/src/x_grammar_2.rs`
    - `crates/vox-grammar-export/src/json_schema.rs`
    - `crates/vox-constrained-gen/src/grammar_mode.rs`
    - `crates/vox-constrained-gen/src/constrained_sampler.rs`
- **Steps:**
  - [ ] Replace the 33-line expression stub in `gbnf.rs` with bounded full-module/script `Grammar` IR lowering (`@table`, `@server`, `@query`, `@mutation`, VUV v2 views, `RunMode::Script`), guarded behind `llama.cpp > 55abc39` (`PR #18993`) CVE-safe bounds.
  - [ ] Sync `lark.rs` (`llguidance`) and `x_grammar_2.rs` full-module/script IR lowering with safe fallback around XGrammar-2 recursive/`minItems` edge cases.
  - [ ] Canonicalize `json_schema.rs` to place union discriminators (`type` / `kind`) and `reasoning` at position `0` (before `verified`) with exact `": "` BPE token spacing.
  - [ ] Update `vox-constrained-gen/src/{grammar_mode,constrained_sampler}.rs` to stream `<think>...</think>` unconstrained and activate `strict: true` grammar masks only after `</think>` or code-fence open, disabling CPU-side grammar masking on discrete-GPU Ollama fallbacks.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-grammar-export`
  - `timeout 600s cargo test -p vox-constrained-gen`

### Task 2.5 `[PARALLEL-SAFE]` (`Gemini Flash-Lite`, `Model: "flash_lite"`): HIR Diagnostic & Schema Discriminator Surface Audit
- **Disjoint Files:**
  - Create (read-only audit after 2.1/2.4 edits):
    - `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/672-674-triage-control-grammar/SURFACE-AUDIT.md`
- **Steps:**
  - [ ] Scan `crates/vox-compiler/src/typeck/` for all diagnostic constructors (confirming `31/31` non-empty `correction_hint`) and scan emitted JSON schemas from `vox-grammar-export` to verify position-0 discriminator/`reasoning` ordering and `": "` spacing.

### Task 2.6 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` -> `Gemini 4 Neon` -> `Gemini 4 Carbon`): Wave 2 Integration, Doubt Audit & `[plan review]`
- [ ] (`Hydrogen`) Format all modified `.rs` files (`rustfmt --edition 2024 ...`).
- [ ] (`Hydrogen`) Run crate-scoped tests & clippy across all 6 touched crates:
  - `timeout 600s cargo test -p vox-compiler --lib typeck`
  - `timeout 600s cargo test -p vox-orchestrator --lib subagent_dispatch`
  - `timeout 600s cargo test -p vox-orchestrator-mcp --lib`
  - `timeout 600s cargo test -p vox-grammar-export`
  - `timeout 600s cargo test -p vox-constrained-gen`
  - `timeout 600s cargo test -p vox-populi --lib transport`
  - `timeout 300s cargo run -p vox-arch-check`
- [ ] (`Gemini 4 Neon` — Doubt Audit): Audit `ECE < 0.06` calibration bounds, KV-prefix immutability invariants (`select_tools_for_turn_ranked`), Meta Rule-of-2 lattice exhaustiveness, `<think>`-tolerant Earley/PDA transitions, and `SchemaShield-Lite` 1-shot repair termination.
- [ ] (`Gemini 4 Carbon` — `[plan review]`): Sign off Wave 2 green and transition to Wave 3.
- **Wave 2 Re-plan If:**
  - `vox-orchestrator-mcp` tests reveal `guard_tool` callers expecting legacy `chain_depth > 1` -> inspect caller fixtures in `crates/vox-integration-tests/` and update only stale multi-hop expectations to star-topology (`max_chain_depth = 1`).
  - `XGrammar-2` recursive rule lowering triggers stack/state explosion on nested VUV v2 components -> route recursive UI productions to `llguidance` (`lark.rs`) fallback automatically.

---

## Wave 3 — Phase 675: Six-Hub Hardening, 2-Step Precision-Matched Quantization & Live-Endpoint Promotion

**Target Requirements:** `HUBS-01..07`.

### Task 3.1 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): 2-Step Precision-Matched Quantization & Quant-Tier Bans (`HUBS-01`, `HUBS-02`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-quantize/src/policy.rs`
    - `crates/vox-quantize/src/recombine.rs`
    - `crates/vox-plugin-mens-candle-core/src/mlx_export.rs`
- **Steps:**
  - [ ] Enforce 2-step `16-bit dequantize + fuse -> Q8_0 / Q4_K_M` in `vox-quantize/src/{policy,recombine}.rs`, keeping `TensorRole::KeepF32` norms/biases/rotary at `F32` and upgrading `DownProj`/`VProj`/`Embedding`/`Output` to `GgmlDType::Q6K`.
  - [ ] Hard-ban `Q3_*`, `Q2_*`, and unmerged NF4-trained adapters on BF16 bases across `vox-quantize`.
  - [ ] Update `crates/vox-plugin-mens-candle-core/src/mlx_export.rs` to enforce 2-step `16-bit dequantize + fuse -> MLX-4bit affine` (`q_group_size = 64`), hard-ban `mxfp4` fusion, and enforce `mlx >= 0.32.5` + `mlx-lm >= 0.32.2` (hard-blocking yanked `0.31.0`).
- **Task Verification:**
  - `timeout 600s cargo test -p vox-quantize`
  - `timeout 600s cargo test -p vox-plugin-mens-candle-core mlx_export`

### Task 3.2 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Serving Engine CVE Floors, `oMLX` 1-GPU Mutex & Ollama Demotion (`HUBS-03`, `HUBS-07`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-populi/src/mens/serving/vllm_lora.rs`
    - `crates/vox-populi/src/mens/serving/spoke_route.rs`
    - `crates/vox-ml-cli/src/commands/mens/preflight.rs`
- **Steps:**
  - [ ] In `vllm_lora.rs`, enforce `vLLM >= 0.35.0` (`CVE-2026-114053`, `CVE-2026-151508`), `--max-loras 4`, `--max-lora-rank <= 32`, `--kv-cache-dtype fp8`, and reject unmerged NF4-on-BF16 adapter loads.
  - [ ] In `spoke_route.rs`, enforce `SGLang >= 1.0.0` + `llama.cpp > 55abc39` version floors and demote Ollama (`127.0.0.1:11434`) strictly to zero-config single-model fallback only.
  - [ ] In `crates/vox-ml-cli/src/commands/mens/preflight.rs`, enforce `oMLX` 1-Metal-GPU mutual exclusion + dynamic Apple Silicon `vm_stat` reclaimable-memory budget check before launching training or serving.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-populi serving`
  - `timeout 600s cargo test -p vox-ml-cli --lib mens::preflight`

### Task 3.3 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Live-Endpoint `eval-gate`, OOS Refusal Parity, CSA Backdoor Scan & Hub Card VRAM Separation (`HUBS-04`, `HUBS-05`, `HUBS-06`)
- **Disjoint Files:**
  - Modify:
    - `crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs`
    - `crates/vox-ml-cli/src/commands/mens/http_endpoint_infer.rs`
    - `crates/vox-populi/src/mens/hub_sync.rs`
    - `crates/vox-populi/src/mens/hub_card/facts.rs`
    - `crates/vox-populi/src/mens/hub_card/card_facts.rs`
- **Steps:**
  - [ ] Upgrade `eval_gate/run_gate.rs` and `http_endpoint_infer.rs` so `PublishAndRefresh` requires a live-endpoint (`oMLX`, `vLLM`, `llama.cpp`, or `Candle` `:11435`) evaluation receipt on the **actual quantized deliverable**, plus `FP16`-vs-quantized OOS refusal-preservation parity and CSA-style LoRA backdoor trigger probes (`2027` / secret-exfiltration triggers).
  - [ ] Update `hub_sync.rs` to reject un-scanned / un-gated / placeholder-revision pulls (`vox mens hub pull` must carry immutable 40-char `--revision` SHA).
  - [ ] Update `hub_card/{facts,card_facts}.rs` to separate `run_summary` training peak VRAM from measured serving inference VRAM on Hub cards while keeping `has_stray_digit` and golden tests green.
- **Task Verification:**
  - `timeout 600s cargo test -p vox-ml-cli --lib mens::eval_gate`
  - `timeout 600s cargo test -p vox-populi --features mens-train,mens-hf-hub hub_sync`
  - `timeout 600s cargo test -p vox-populi --features mens-train hub_card`

### Task 3.4 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` -> `Gemini 4 Neon` -> `Gemini 4 Carbon`): Wave 3 Integration, Doubt Audit & `[plan review]`
- [ ] (`Hydrogen`) Format modified `.rs` files (`rustfmt --edition 2024 ...`).
- [ ] (`Hydrogen`) Run full Wave 3 gate suite:
  - `timeout 600s cargo test -p vox-quantize`
  - `timeout 600s cargo test -p vox-plugin-mens-candle-core`
  - `timeout 600s cargo test -p vox-populi --features mens-train,mens-hf-hub`
  - `timeout 600s cargo test -p vox-ml-cli --lib mens`
  - `timeout 300s cargo run -p vox-arch-check`
- [ ] (`Gemini 4 Neon` — Doubt Audit): Verify semver/commit-floor comparisons (`vLLM >= 0.35.0`, `mlx-lm != 0.31.0`, `llama.cpp > 55abc39`), OOS refusal parity statistical tolerance, and live-endpoint receipt provenance binding.
- [ ] (`Gemini 4 Carbon` — `[plan review]`): Sign off Wave 3 green and unlock Wave 4 (`0.8B` Canary & Escalation).
- **Wave 3 Re-plan If:**
  - `Q4_K_M` OOS refusal rate drops `> 5 pp` below `FP16` on `0.8B`/`2B` during live-endpoint verification -> escalate default serving floor for small rungs to `Q8_0` in `external_serving_handoff.rs` and `policy.rs`.
  - `hub_card` golden tests fail due to serving-VRAM field formatting -> hydrate numeric serving VRAM strictly via structured facts fields, never prose `why`/`purpose` strings.

---

## Wave 4 — Phases 676–677: `.vox` Canary Runner, `v9.9` Re-Gate Postmortem, `0.8B` `G4`/`G5` Canary, Ladder Escalation & `vLLM` aLoRA Prototype

**Target Requirements:** `CANARY-01..07`.
**GPU Discipline:** Strictly sequential GPU execution under `oMLX` 1-Metal-GPU mutual exclusion (`Gemini 4 Hydrogen`) with `Gemini 4 Neon` statistical verification between rungs.

### Task 4.1 `[PARALLEL-SAFE]` (`Gemini Flash`, `Model: "flash"`): Author `.vox` Canary Pipeline Runner (`CANARY-01`)
- **Disjoint Files:**
  - Create:
    - `scripts/mens-canary-pipeline.vox`
- **Steps:**
  - [ ] Author `scripts/mens-canary-pipeline.vox` (pure `.vox`, executed via `vox run scripts/mens-canary-pipeline.vox`) orchestrating:
    - `G1` (`build-spoke-dataset` + static checks) -> `G2` (`HeldoutFirewall` 4-layer scan + `n >= 105` check) -> `G3` (`audit_lora_hyperparam_preflight`, $\alpha/r = 2.0$, `effective_batch_seqs <= 16`, `seq_len: 4096`) -> `G4` (`Qwen3.5-0.8B` 32-step micro-overfit probe) -> `G5` (`0.8B` `500 -> 1,500 -> 5,000` curve with Epoch-1 / 50-step `sequential_mcnemar` stop).
- **Task Verification:**
  - `timeout 300s cargo run -p vox-cli -- check scripts/mens-canary-pipeline.vox`

### Task 4.2 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` + `Gemini 4 Neon`): `v9.9` Batch Re-Gate Postmortem (`CANARY-02`)
- **Files:**
  - Create:
    - `.planning/workstreams/mens-hub-spoke-pipeline-v118/phases/676-vox-canary-runner-v99-re-gate-and-08b-canary/V99-REGATE-POSTMORTEM.md`
- **Steps:**
  - [ ] (`Hydrogen`) Re-evaluate recorded `v9.9` checkpoints (`0.8B`, `2B`, `4B`, `9B`, `27B`) using `relative_gate` (`--no-hf-sync`), logging `D-1` `ReGateOnly` provenance receipts without burning attempt budgets.
  - [ ] (`Gemini 4 Neon`) Verify exact McNemar $p$-values, statistical power, `b_only` counts, and `TriStateVerdict` classifications across all 5 `v9.9` rungs and write `V99-REGATE-POSTMORTEM.md`.

### Task 4.3 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` + `Gemini 4 Neon`): `0.8B` `G4`/`G5` Canary & `4B` Floor Canary (`CANARY-03`, `CANARY-04`)
- **Steps:**
  - [ ] (`Hydrogen`) Confirm `oMLX` is unloaded (`preflight_omlx_metal_residency` clean).
  - [ ] (`Hydrogen`) Run `vox run scripts/mens-canary-pipeline.vox -- --spoke vox-lang --seeds 3` and `--spoke oratio --seeds 3` on `Qwen3.5-0.8B`:
    - Verify **`G4` Pass:** 32 steps (~2 min), `>40%` monotonic loss drop, all 7 linear-projection grads `!= 0`, `0` skipped `SyntaxSpan`, `>= 28/32` compile.
    - Verify **`G5` Pass:** `500 -> 1,500 -> 5,000` curve shows `>= +1.5 pp` lift per data doubling, `b_only <= 3`, exact McNemar $p < 0.05$.
  - [ ] (`Hydrogen`) Run the `4B` floor canary for `vox-arch` and `harness` using `v11.5` SFT+KL (`--kl-beta 0.05`, `--diff-focus-weight 2.5`, `--max-anchor-ratio 0.35`, $\alpha/r = 2.0$) under `CellAttemptLedger` (max 3 attempts; halt on `CapacityLimit`).
  - [ ] (`Gemini 4 Neon`) Audit 3-seed variance, `G4`/`G5` curve slope, and `4B` paired receipts before unlocking `>= 2B` multi-spoke escalation.
- **Canary Re-plan If (`G4`/`G5` Circuit Breaker):**
  - `G4` fails (`< 40%` loss drop, zeroed proj grad, or `SyntaxSpan` skips > 0) -> STOP immediately (`0` GPU hours wasted on `>= 2B`); diagnose `ce_mask_align.rs` or `training_text.rs` ChatML `<think>` boundaries before attempt `#2` (`DiagnosisClass::HyperparametersOrScale`).
  - `G5` `500 -> 1,500 -> 5,000` curve plateaus (`< +1.5 pp` per doubling or `b_only > 3`) -> DO NOT escalate to `2B..27B`; audit `CORP-01..05` data distribution (`DiagnosisClass::DataContaminationOrCoverage`) before attempt `#2`.

### Task 4.4 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` + `Gemini 4 Neon`): Ladder Escalation (`2B -> 4B -> 9B -> 27B`), Post-SFT RLVR Cleanup & `vLLM` aLoRA Prototype (`CANARY-05..07`)
- **Files:**
  - Modify (only after `>= 2` spokes promote):
    - `crates/vox-populi/src/mens/serving/vllm_lora.rs`
- **Steps:**
  - [ ] (`Hydrogen`) Escalate strictly gate-passed recipes up `2B -> 4B -> 9B -> 27B`, gating each rung against the **sealed confirmation split** (`training_eligible: false`) and live-endpoint quantized `eval-gate`. Any spoke failing to beat pinned base retains base routing.
  - [ ] (`Hydrogen`) Apply short post-SFT RLVR/DAPO cleanup on fresh prompts strictly for any SFT-passing spoke exhibiting residual format or tool-hallucination leakage (`> 0%`).
  - [ ] (`Hydrogen` + `Gemini 4 Neon`) Once `>= 2` canonical spokes promote, enable Phase-2 late-prompted Activated LoRA (`aLoRA`, $r=32$, `all-linear`, $t_{\text{invoke}}$ prefix block-hash KV masking) in `crates/vox-populi/src/mens/serving/vllm_lora.rs` on `vLLM >= 0.35.0` and verify zero `-4.6` EM KV-sharing degradation (`arXiv:2609.17109`).

### Task 4.5 `[SEQUENTIAL]` (`Gemini 4 Hydrogen` -> `Gemini 4 Neon` -> `Gemini 4 Carbon`): Final Milestone Verification & Closure
- [ ] (`Hydrogen`) Run final repo-wide invariants:
  - `timeout 300s cargo run -p vox-arch-check`
  - `timeout 600s cargo test -p vox-populi --features mens-train,mens-hf-hub spoke_policy_guard`
  - `timeout 300s cargo run -p vox-cli -- audit docs --check-drift`
  - `timeout 600s cargo test -p vox-eval --lib`
  - `timeout 600s cargo test -p vox-quantize`
  - `timeout 600s cargo test -p vox-grammar-export`
  - `timeout 600s cargo test -p vox-constrained-gen`
- [ ] (`Gemini 4 Neon` — Final Doubt Audit): Confirm every promoted spoke carries: `relative_gate` `Pass`, sealed confirmation split pass, `CellAttemptLedger` `<= 3` completed attempts, live-endpoint quantized `eval-gate` `6/6` pass, OOS refusal parity, and clean LoRA backdoor scan.
- [ ] (`Gemini 4 Carbon` — Milestone Close): Mark Phases `670–677` complete in `.planning/workstreams/mens-hub-spoke-pipeline-v118/{ROADMAP,STATE}.md`.

---

## 4. Global Re-Plan Triggers (Cross-Wave Circuit Breakers)

| Trigger | Wave(s) | Mandatory Action |
|---|---|---|
| Two-strike verification failure on any `[PARALLEL-SAFE]` task | All | Stop worker; surface handoff note to `Gemini 4 Carbon` + `Gemini 4 Neon`; do not re-dispatch blind. |
| `vox-arch-check` fails or requires a new workspace crate / `layers.toml` edge | All | STOP; `v11.8` forbids new crates or `crate-edges` exceptions — re-route module inside existing `L1`/`L2`/`L3` crates. |
| `n < 105` or `exact_mcnemar_power < 0.80` on any primary suite | 1, 4 | Treat verdict as `Inconclusive`; expand suite items before running `G5` or promoting adapters. |
| Attempt `#3` fails with `DiagnosisClass::CapacityLimit` | 4 | Hard-block attempt `#4`; keep unadapted frozen base routing for that spoke × size cell. |
| Live-endpoint quantized `eval-gate` OOS refusal drops `> 5 pp` vs `FP16` | 3, 4 | Block promotion (`PublishAndRefresh` denied); raise rung minimum quant tier from `Q4_K_M` to `Q8_0`. |
