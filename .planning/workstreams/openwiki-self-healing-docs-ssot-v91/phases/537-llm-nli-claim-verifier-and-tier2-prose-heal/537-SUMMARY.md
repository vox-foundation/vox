---
phase: 537-llm-nli-claim-verifier-and-tier2-prose-heal
workstream: openwiki-self-healing-docs-ssot-v91
status: completed
completed_at: "2026-12-09T21:48:00Z"
---

# Phase 537 Summary: Model-Agnostic LLM Claim NLI Verifier & Section-Scoped Tier-2 Self-Heal

## What Changed

- **`crates/vox-graph-reader/src/{ast.rs,ast_ts.rs,ast_vox.rs,polyglot.rs}`:** Added 1-based `start_line`, `end_line`, `signature`, and `doc_summary` to `ExtractedNode` (`EXTRACTOR_VERSION = "6"`) plus `find_symbol_span_in_file` across Rust (`syn`), TypeScript/TSX/Python (`tree-sitter`), Vox, Go, and SQL.
- **`crates/vox-doc-pipeline/src/claims/{hasher.rs,self_heal_bot.rs,llm_verifier.rs}`:** Replaced name-only `::` short-circuits in `hash_anchor` with AST symbol body hashing; upgraded `verify_claim_grounded_with` to resolve real AST symbol spans past line 25 plus CLI/env contract line citations while enforcing `DocVerifyBudget` and rejecting doc-to-self citations.
- **`crates/vox-doc-pipeline/src/claims/golden_mine.rs` & `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json`:** Replaced the synthetic v1 string-diff loop with an `89`-case on-disk code-anchor benchmark (`63` drift, `26` benign, zero duplicate `(doc_path, stale_line)` rows, honest `agent:...` provenance gating `eligible_for_bot_promotion` on `>= 50` `human:` reviews while verifying `technical_thresholds_met`: `precision >= 0.80`, `false_positive_rate <= 0.10`).
- **`crates/vox-search/src/{kb_rewrite_guard.rs,promotion.rs}` & `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`:** Implemented surgical section/paragraph-scoped Tier-2 prose diff synthesis (`extract_enclosing_prose_section`, `synthesize_section_scoped_prose_heal`, `verify_section_rewrite`) with citation-justified numeric replacement from on-disk `[path:Lstart-Lend]` spans, fail-closed 4-gate verification (`verify_tier2_candidate_four_gates`: `kb_rewrite_guard`, `vox-doc-pipeline --lint-only`, `vox-diagram`, `.vox` doctests) + post-patch `ClaimEntailmentJudge` verification, and `original_hash` CAS check in `apply_staged_heal_proposal`.
- **`crates/vox-cli-research/src/{audit_claim_judge.rs,audit.rs}` & `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`:** Implemented `LlmEntailmentJudge` and `LlmSectionProseRewriter` over the model-agnostic `vox_actor_runtime::llm::llm_chat` facade with registry-driven `SelectionIntent::nli_classifier()` selection, and wired 4-gate staging into `vox audit docs --self-heal-plan` and MCP `wiki_heal_propose` / `wiki_heal_scan`.

## Verification Highlights

- `cargo test -p vox-graph-reader --lib`: `98 passed; 0 failed`.
- `cargo test -p vox-doc-pipeline --lib`: `177 passed; 0 failed` (including `code_anchor_benchmark_clears_50_pairs_precision_and_fpr_thresholds`, `test_hash_anchor_on_rust_symbol_changes_when_function_body_changes`, `verify_claim_grounded_with_ast_span_and_contract_citations`, `tier2_four_gates_accepts_grounded_patch_and_rejects_violations`, and `synthesize_section_scoped_prose_heal_end_to_end`).
- `cargo test -p vox-search --lib promotion`: verified fail-closed 4-gate + citation-justified numeric staging into `kb_heal_proposals`.
