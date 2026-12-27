---
title: "Mens training data (JSONL) contract"
description: "Contract for Mens JSONL: preflight rules, loader policies (VOX_MENS_TRAIN_JSONL_STRICT), mix/filter semantics, optional lane metadata, and how documentation extraction relates to the default code-only production mix."
category: "Language Reference"

schema_type: "TechArticle"
code_anchors:
  - "crates/vox-corpus/src/corpus/extract_docs.rs"
  - "crates/vox-ml-cli/src/commands/mens/pipeline.rs"
  - "contracts/cli/command-registry.yaml"
---

# Mens training data (JSONL) contract

Status note: Mens currently defaults to **code-oriented** production mixes. Documentation extraction exists, but documentation Q&A is **not** the default production training lane.

## Preflight (`preflight_train_jsonl`)

Before loading, native Candle QLoRA training runs `preflight_train_jsonl`:

- **No blank lines** — empty lines are errors (fail fast).
- **Line length cap** — default large cap (bytes); oversize lines error.
- **Non-empty file** required.

## Loading (`vox_tensor::data::load_all_with_policy`)

| Policy | Env | Behavior |
|--------|-----|----------|
| **Skip** (default) | (default) | Non-empty lines that are not valid `TrainingPair` JSON are **silently skipped** (`vox_tensor::data`). |
| **Fail fast** | `VOX_MENS_TRAIN_JSONL_STRICT=1` | First malformed non-empty line aborts with `InvalidData` and line context. |

Use **strict** in CI or when preparing golden corpora so silent data loss is visible.

## Mix / filter semantics

- **`min_rating`**: pairs below rating threshold are excluded after parse.
- **`--context-filter`**: retains only rows whose category contains the needle; **empty result** errors (`No training pairs found`).
- **In-loop skips** (short sequences, curriculum, etc.) are counted in training logs/telemetry; see Candle QLoRA training loop.
- **Lane metadata contract** (backward compatible):
  - optional `lane` (`vox_codegen`, `vox_docs_qa`, `vox_tooling`, `vox_speech`, `vox_trajectory_repair`, `vox_retrieval_grounded`),
  - optional `response_mode` (`code_only`, `prose_only`),
  - optional `task_family` (freeform short tag).
  Missing fields are backfilled by corpus mix before write.
- **Default production lane policy**: code-only by default (`include_lanes: [vox_codegen]` in `mens/config/mix.yaml`).
  Docs QA/prose rows are excluded unless operators explicitly opt in.

## Trajectory and retrieval lanes (moonshot alignment)

To improve compact-plan generation and self-healing behavior without embedding repository internals into model weights, keep trajectory/retrieval rows explicit and opt-in:

- **`vox_trajectory_repair`**: failed-attempt -> corrected-attempt pairs with tool/action traces.
- **`vox_retrieval_grounded`**: rows where output cites retrieved docs/contracts/artifacts rather than hidden memory.
- Recommended `task_family` tags:
  - `planner_brief`,
  - `repair_loop`,
  - `contract_reconciliation`,
  - `artifact_summary`.

Promotion guidance:

- Keep `vox_codegen` as default production lane.
- Enable trajectory/retrieval lanes in staged evaluation profiles first.
- Track `cost_per_success_step` and repair-convergence metrics before broad rollout.

## Documentation extraction today

- `crates/vox-corpus/src/corpus/extract_docs.rs` can emit:
  - `lane: "vox_codegen"` rows from fenced ` ```vox ` blocks,
  - `lane: "vox_docs_qa"` rows from section-level prose extraction.
- `crates/vox-ml-cli/src/commands/mens/pipeline.rs` writes documentation extraction output to `mens/data/mix_sources/docs.jsonl`.
- The default `mens/config/mix.yaml` includes the `vox_codegen`, `vox_tooling`, `vox_docs_qa` and `vox_lang_tier_b` lanes. Documentation Q&A reaches it through `v7_docs_idiom_qa.jsonl`, capped at 80 lines.
- `mens/config/training_contract.yaml` currently affects the resolved `train_path`; its `context_filter` comment is advisory unless another training path explicitly wires that value into runtime config.

## Documentation metadata

Documentation-derived JSONL rows may carry extra metadata fields beyond the core `TrainingPair` shape. Those fields are for provenance and future retrieval or docs-QA workflows; current training loaders ignore unknown fields unless a stricter downstream consumer opts in.

## `vox mens corpus validate-batch` (compiler gate)

- With **recheck** enabled (default; use `--no-recheck` to skip), rows whose `response` / `code` / fenced Vox markdown bodies look like codegen are run through the same **`vox` frontend** as `vox check` (lex → parse → typecheck → HIR validation). Rows with `response_mode: prose_only` or docs-only lanes without Vox bodies are skipped.
- **`--quarantine <path>`** — JSONL of rejected rows with reasons.
- **`--report <path>`** — JSON summary (`rejected_malformed_json`, `rejected_compiler`, samples).
- **`VOX_MENS_TRAIN_JSONL_STRICT=1`** — fail the command if any row is rejected (use in CI when promoting a golden mix).

## Milestone `v9.7` Curated Spoke Corpora & Held-Out Firewall

Milestone `v9.7` introduced dedicated curated spoke builders, expanded fail-closed decontamination, and portable mix-report validation:

- **`build-rust-v97` (`contracts/reports/mens-rust-corpus-v97-provenance.json`):** Pruned `50,880` scanned workspace Rust rows down to `5,500` curated rows (`target/dogfood_v97/rust/train_v97.jsonl`), dropping `454` parse failures, `8,248` orphan `self` snippets, `4,238` forbidden-API rows, `526` over-token-cap rows, and `32,904` MinHash/FPS duplicates (`0` decontaminated). The final corpus mixes `4,510` `rust_authoring_v97` rows (`5,000` `syn_parse_verified` total) with `990` `rust_reasoning_replay_v97` rows (`18.0%` reasoning replay).
- **`build-harness-v97` (`contracts/reports/mens-harness-corpus-v97-provenance.json`):** Emits `3,500` schema-validated mono harness rows (`target/dogfood_v97/harness/train_mono_v97.jsonl`) comprising `1,004` `tool_selection`, `756` `argument_generation`, `778` `gsd_workflow`, `472` `error_recovery`, and `490` `out_of_scope_refusal` rows (`8` secrets redacted, `0` schema-invalid, `3` decontaminated, `588` deduplicated).
- **8-suite fail-closed `HeldoutFirewall`:** Leakage checks cover all `8` held-out suites (`21` files total) — the `6` `v9.6` suites (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`, `gsm8k_think`, `math500_think`, `vox_think`) plus the `40`-item `rust_bench` and `72`-episode `agent_episodes` suites — and fail closed on any missing suite or n-gram containment violation.
- **Clean-checkout mix sources & portable reports:** Mix validation recognizes declared generated targets via `is_declared_generated_mix_source` so clean checkouts without prebuilt `target/` artifacts pass contract checks, and `*.mix_report.json` outputs normalize paths to workspace-relative form for reproducible diffs.

## Related

- `docs/src/reference/mens-training.md` — tooling overview.
- [Review Anti-Pattern Catalog Contract](review-antipattern-catalog-contract.md) — schema for `review_antipattern_memory` rows.
- [Review Fix Pairs Contract](review-fix-pairs-contract.md) — dataset contract for `review_fix_pairs` rows exported from VoxDB.
- [Review Regression Challenges Contract](review-regression-challenges-contract.md) — schema for `review_regression_challenges` rows.
- `docs/src/operations/voxdb-cutover-runbook.md` — DB + telemetry sidecar rollout.
