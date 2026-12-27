---
phase: 724
plan: "01"
subsystem: openwiki-nli-and-evidence-spans
tags: [openwiki, nli, hasher, ast-spans, prompt-fencing, failover, clavis]
status: complete
completed_at: "2026-12-27"
---

# Phase 724 Summary — Fail-Closed Hasher, Cached 1-Hop AST Spans & Fenced NLI Judge

## Waves Executed

- **Wave 724-A1 (`ast.rs`, `hasher.rs`, `resolver.rs`, `evidence_spans.rs`):**
  - Container-qualified `find_symbol_span_in_file` matching (`Widget::run`, `<Widget as Trait>::run`) preventing wrong-container method resolution in `vox-graph-reader/src/ast.rs`.
  - Fail-closed `hash_anchor` in `hasher.rs` (removed `!file_rel.contains("nonexistent")`, silent `Cargo.toml` fallback on missing subpaths, and silent string-hashing on unresolved `RustSymbol` / missing crates); AST-first `file#symbol` hashing.
  - Canonical `is_permitted_evidence_rel_path` policy rejecting cross-doc `.md`/`.mdx`, root prose, `.planning/`, `contracts/reports/`, `.env*`/dotfiles (except `.github/**/*.yml|yaml`), keys/DBs, and gitignored paths.
  - Cached multi-line YAML contract block spans (`command-registry.yaml`, `tool-registry.canonical.yaml`, `env-vars.v1.yaml`) and lazy per-crate AST + 1-hop same-crate span cache on `GroundTruthRegistry` (`resolve_symbol_evidence_spans`, `resolve_cli_command_span`, `resolve_mcp_tool_span`, `resolve_env_var_span`, `resolve_crate_overview_spans`).
  - Added `extract_frontmatter_code_anchors` and lexical-overlap `inherit_relevant_doc_anchors` in `evidence_spans.rs`.
- **Wave 724-A2 (`llm_verifier.rs`, `openwiki_llm.rs`):**
  - Enforced `is_prohibited_evidence_path` across `load_evidence_spans_jailed`, `enforce_citation_requirement`, and `LlmVerifyCache::purge_invalid_or_self_citing`.
  - Added nonce-fenced `[system, user]` message builders (`build_fenced_nli_messages`, `build_fenced_rewrite_messages`) with closing-tag breakout neutralization and Clavis `vox_secrets::scrub_resolved_secrets` before egress.
  - Added `parse_reply_detailed` stripping closed `<think>...</think>`, rejecting unclosed `<think` as `JudgeFailureKind::TruncatedReasoning`, and scanning string/escape-aware balanced JSON selecting the last valid verdict.
  - Implemented paid-only 2-tier failover (`CLASSIFIER_PRIMARY` → `CLASSIFIER_FALLBACK`, hard-blocking `:free` / `openrouter/free` / `FREE_FLOOR`), 15s per-tier timeout, real `LlmResponse.usage` token accounting across all attempted tiers, and `ClaimEntailmentJudge::judge_detailed`.
- **Wave 724-B (`advisory_runner.rs`, `llm_verifier.rs`, `self_heal_bot/tests.rs`):**
  - Wired cached contract/AST/1-hop resolvers, prohibited-path checks, and `judge_detailed` into `verify_claim_grounded_with`.
  - Added `extract_claim_candidates_with_doc_anchors` skipping YAML frontmatter, HTML comments, and `openwiki:auto` regions while inheriting lexically overlapping frontmatter `code_anchors:` for inline-anchorless prose claims.
  - Resolved inherited `claim.symbol_anchors` in `verify_claim_grounded_with` and added regression test `advisory_verifier_skips_frontmatter_and_inherits_relevant_code_anchors_for_anchorless_prose`.

## Verification

- `vox-graph-reader --lib`: `99 passed; 0 failed`
- `vox-doc-pipeline --lib`: `242 passed; 0 failed`
- `vox-doc-pipeline --test openwiki_e2e_integration`: `5 passed; 0 failed`
- `vox-orchestrator-mcp --lib openwiki`: `8 passed; 0 failed`
- `vox-orchestrator-mcp --lib repo_catalog`: `8 passed; 0 failed`
- `vox-cli-research --lib audit`: `54 passed; 0 failed`
- `cargo clippy --tests -p vox-graph-reader -p vox-doc-pipeline -p vox-orchestrator-mcp -p vox-cli-research -- -D warnings`: `0` warnings (exit `0`)
- `cargo build -p vox-cli`: exit `0`
- `vox audit docs --eval-golden-drift`: `cases=89 (human=76, agent=13, pending=0), scored=89, precision=100.0%, recall=74.6%, fp_rate=0.0%, promotion_eligible=true, technical_thresholds_met=true`
- Snapshot delta (`audit-baseline-v128-before.v1.json` → `/tmp/v128-after-724.json`): `0` newly introduced deficits, all metrics unchanged (structural NLI/evidence upgrade ready for Phase 725 live runs).
