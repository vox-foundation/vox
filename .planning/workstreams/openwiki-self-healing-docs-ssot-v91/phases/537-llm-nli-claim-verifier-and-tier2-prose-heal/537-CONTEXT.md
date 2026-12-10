---
phase: 537-llm-nli-claim-verifier-and-tier2-prose-heal
workstream: openwiki-self-healing-docs-ssot-v91
milestone: v9.1
status: planned
---

# Phase 537 Context: Model-Agnostic LLM Claim NLI Verifier, Polyglot AST Spans & Section-Scoped Tier-2 Self-Heal

## Goal

Complete the AST-span foundation carried forward from Phase 536 (`WIKI-UNIFY-03` + sub-page pruning) and deliver full AST-grounded NLI claim verification and 4-gate section/paragraph Tier-2 prose self-healing (`LLM-HEAL-01..04`) without adding any crate or npm dependencies.

## Observed `HEAD` Baseline vs Open Gaps

- **Already at `HEAD` (`537-PROGRESS.md`):**
  - `ClaimEntailmentJudge` trait seam in `crates/vox-doc-pipeline/src/claims/llm_verifier.rs` with `is_doc_self_citation` downgrade and `(claim_hash, symbol_span_hash)` `LlmVerifyCache`.
  - Registry-selected `LlmEntailmentJudge` in `crates/vox-cli-research/src/audit_claim_judge.rs` using `SelectionIntent::nli_classifier()` over `vox_actor_runtime::llm::llm_chat`.
  - `GoldenSetV2` miner/evaluator in `crates/vox-doc-pipeline/src/claims/golden_mine.rs` and single-token retired-crate fixer (`synthesize_line_scoped_fix`).
- **Open Gaps Closed by Phase 537:**
  - `vox-graph-reader` `ExtractedNode` carries no line spans, signatures, or docstrings, forcing `openwiki_polyglot.rs` (`WIKI-UNIFY-03`) to fall back to shallow line regexes and preventing `openwiki_build` from pruning stale `<stem>/*.md` sub-pages.
  - `openwiki_heal.rs::heal_tier1_deterministic` strips `<stem>/` subdirectories via `.file_name()` when scanning sub-pages for shifted `#Lstart-Lend` anchors.
  - `hasher.rs::hash_anchor` short-circuits `target.contains("::")` to hash the symbol name string rather than its AST body, so Rust function body edits never invalidate `LlmVerifyCache`.
  - `self_heal_bot.rs::verify_claim_grounded_with` reads only the first 25 lines of `FilePath` / `CrateName` (`file_head`) and produces zero evidence spans for `RustSymbol`, `CliCommand`, `EnvVar`, or symbols past line 25.
  - `golden-drift-eval-set.v2.json` is skewed (65 drift / 4 benign) and only checks mention resolution rather than code-anchor claim verification (`>= 50` balanced pairs, `precision >= 0.80`, `false_positive_rate <= 0.10`).
  - `vox-search/src/promotion.rs::stage_verified_prose_heal_proposal` only rewrites `<!-- kb:summary -->` or appends an EOF bullet, rejects legitimate citation-backed numeric updates, and does not enforce `verify_tier2_candidate_four_gates` or post-patch NLI entailment.

## Architectural Decisions

- **D-01 — Optional AST line spans & docstrings in `vox-graph-reader`:** Extend `ExtractedNode` with `#[serde(default, skip_serializing_if = "Option::is_none")]` `start_line`, `end_line`, `signature`, and `doc_summary` populated via `proc_macro2::Span` (`syn`), `tree_sitter::Node::{start_position,end_position}`, `ast_vox`, and `polyglot` (Go/SQL), bumping `EXTRACTOR_VERSION` to `"6"` with zero `Cargo.toml` changes (`span-locations` is already active in `workspace-hack`).
- **D-02 — Polyglot OpenWiki AST consumption & sub-page pruning (`WIKI-UNIFY-03`):** Drive `openwiki_polyglot.rs` symbol tables from `vox_graph_reader::ast::extract_ast_in_module` + Leiden `cluster_nodes` + `materialize_cross_edges`, fix sub-page relative paths in `heal_tier1_deterministic`, and prune orphaned `<stem>/*.md` sub-pages during `openwiki_build(..., write = true, ...)`.
- **D-03 — Real AST-span NLI evidence & `hash_anchor` body hashing (`LLM-HEAL-01`):** Resolve `RustSymbol` and `file#symbol` in `hash_anchor` and `verify_claim_grounded_with` to exact `[path:Lstart-Lend]` AST spans (and contract line spans for `CliCommand`/`EnvVar`), enforcing `DocVerifyBudget` and forbidding doc-to-self citations.
- **D-04 — Balanced `>= 50`-pair on-disk code-anchor benchmark (`LLM-HEAL-02`):** Curate `>= 60` balanced drift + benign real code-anchor claim pairs in `golden-drift-eval-set.v2.json` (preserving honest `reviewed_by` provenance — never forging `human:` tags) and add `evaluate_code_anchor_benchmark` scoring deterministic AST/contract + verifier precision (`>= 0.80`) and FPR (`<= 0.10`).
- **D-05 — Zero-new-edge 4-gate + NLI section prose healing (`LLM-HEAL-03`, `LLM-HEAL-04`):** Keep `vox-search` and `vox-doc-pipeline` decoupled at Layer 3 (zero `Cargo.toml` changes): add citation-justified numeric replacement + section-scoped rewrite validation in `vox-search` (`kb_rewrite_guard.rs`, `promotion.rs` via `SectionRewriteTarget` and fail-closed `ExternalFourGateVerdict`), implement section extraction + 4-gate + post-patch NLI check in `vox-doc-pipeline` (`openwiki_heal.rs`), and wire both together in `vox-cli-research` (`--self-heal-plan`) and `vox-orchestrator-mcp` (`wiki_heal_propose`, `wiki_heal_scan`) using registry-selected `SelectionIntent` over `vox_actor_runtime::llm`.

## Constraints & Invariants

- Zero edits to any `Cargo.toml`, `Cargo.lock`, `package.json`, or `contracts/ci/crate-edges.allow.v1.json`.
- All LLM calls route exclusively through `vox_actor_runtime::llm::llm_chat` with registry-driven model selection (`SelectionIntent`); offline / keyless execution degrades deterministically without panicking or claiming `Verified`.
- Never forge `human:` review provenance in `golden-drift-eval-set.v2.json` or `human_attested_by` in frontmatter.
