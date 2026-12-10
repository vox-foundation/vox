---
phase: 537-llm-nli-claim-verifier-and-tier2-prose-heal
workstream: openwiki-self-healing-docs-ssot-v91
status: passed
verified_at: "2026-12-09T21:50:00Z"
requirements:
  - WIKI-UNIFY-03
  - LLM-HEAL-01
  - LLM-HEAL-02
  - LLM-HEAL-03
  - LLM-HEAL-04
---

# Phase 537 Verification Report: Model-Agnostic LLM Claim NLI Verifier & Section-Scoped Tier-2 Self-Heal

## Verdict: PASSED

All Phase 537 requirements (`LLM-HEAL-01`..`LLM-HEAL-04` and carried-forward `WIKI-UNIFY-03`) verified with observed unit and integration test suites.

## Verified Checks & Observed Output

| Check | Command | Outcome | Observed Result |
|---|---|---|---|
| `vox-graph-reader` Polyglot AST Spans | `cargo test -p vox-graph-reader --lib` | PASSED (`exit 0`) | `98 passed; 0 failed` (1-based `start_line..end_line`, signatures, docstrings across Rust, TS/JS, Python, Vox, Go, SQL) |
| `vox-doc-pipeline` Claims, Golden v2 & 4-Gate Healer | `cargo test -p vox-doc-pipeline --lib` | PASSED (`exit 0`) | `177 passed; 0 failed` (includes `code_anchor_benchmark_clears_50_pairs_precision_and_fpr_thresholds`, `test_hash_anchor_on_rust_symbol_changes_when_function_body_changes`, `verify_claim_grounded_with_ast_span_and_contract_citations`, `doc_to_self_citation_is_downgraded`, `tier2_four_gates_accepts_grounded_patch_and_rejects_violations`, `synthesize_section_scoped_prose_heal_end_to_end`) |
| `vox-search` Promotion & 4-Gate Staging | `cargo test -p vox-search --lib promotion` | PASSED (`exit 0`) | `10 passed; 0 failed` (`stage_verified_prose_heal_proposal_enforces_rewrite_guard_and_applies` + fail-closed `require_four_gates` + `original_hash` CAS check) |
| Golden Drift Eval Set v2 Benchmark | `./target/debug/vox audit docs --eval-golden-drift` | PASSED (`exit 0`) | `Golden Drift Eval v2: cases=89 (human=0, agent=89, pending=0), scored=89, precision=97.9%, recall=73.0%, fp_rate=0.9%, promotion_eligible=false (only 0 human-reviewed cases; 50 required), technical_thresholds_met=true` (`63` drift, `26` benign) |

## Requirement Traceability

- **LLM-HEAL-01:** `verify_claim_grounded_with` resolves real `vox-graph-reader` AST symbol spans past line 25 plus CLI/env contract line citations, hashes resolved Rust symbol bodies in `hash_anchor` (`LlmVerifyCache` invalidation), calls `LlmEntailmentJudge` via `vox_actor_runtime::llm::llm_chat` (registry-selected `SelectionIntent::nli_classifier()`), enforces `DocVerifyBudget`, and rejects doc-to-self citations.
- **LLM-HEAL-02:** `evaluate_code_anchor_benchmark` (`evaluate_golden_drift_set`) scores `89` balanced real code-anchor pairs (`63` drift, `26` benign) against `GroundTruthRegistry` with `precision >= 0.80` and `false_positive_rate <= 0.10` (`technical_thresholds_met = true`), while keeping `eligible_for_bot_promotion` honestly gated on `>= 50` `human:` reviews.
- **LLM-HEAL-03:** `extract_enclosing_prose_section`, `synthesize_section_scoped_prose_heal`, and `LlmSectionProseRewriter` synthesize surgical section/paragraph-scoped unified diffs outside `<!-- kb:summary -->`, `openwiki:auto` fences, and code blocks.
- **LLM-HEAL-04:** `verify_tier2_candidate_four_gates` enforces all four deterministic gates (`kb_rewrite_guard` with citation-justified numeric replacement from on-disk `[path:Lstart-Lend]` spans, `vox-doc-pipeline --lint-only`, `vox-diagram`, `.vox` doctest check) plus post-patch `ClaimEntailmentJudge` verification before staging into `kb_heal_proposals` (`require_four_gates: true`).
