---
phase: 537-llm-nli-claim-verifier-and-tier2-prose-heal
plan: 01
type: execute
wave: 1
depends_on:
  - 536-uncapped-polyglot-openwiki-and-tier1-ast-heal
files_modified:
  - crates/vox-graph-reader/src/ast.rs
  - crates/vox-graph-reader/src/ast_ts.rs
  - crates/vox-graph-reader/src/ast_vox.rs
  - crates/vox-graph-reader/src/polyglot.rs
  - crates/vox-search/src/kb_rewrite_guard.rs
  - crates/vox-search/src/promotion.rs
  - crates/vox-doc-pipeline/src/claims/golden_mine.rs
  - contracts/reports/docs-freshness/golden-drift-eval-set.v2.json
  - crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot_tests.rs
  - crates/vox-doc-pipeline/src/claims/hasher.rs
  - crates/vox-doc-pipeline/src/claims/self_heal_bot.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal_tests.rs
  - crates/vox-cli-research/src/audit_claim_judge.rs
  - crates/vox-cli-research/src/audit.rs
  - crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs
autonomous: true
requirements:
  - WIKI-UNIFY-03
  - LLM-HEAL-01
  - LLM-HEAL-02
  - LLM-HEAL-03
  - LLM-HEAL-04
must_haves:
  truths:
    - "vox-graph-reader ExtractedNode emits 1-based start_line, end_line, signature, and doc_summary across Rust (syn), TS/JS/Python (Tree-sitter), Vox, Go, and SQL without Cargo.toml changes."
    - "openwiki_polyglot consumes vox-graph-reader AST spans, Leiden communities, and cross-edges, and openwiki_build prunes orphaned <stem>/*.md sub-pages when modules disappear."
    - "hash_anchor hashes resolved RustSymbol AST spans (invalidating LlmVerifyCache on body edits), and verify_claim_grounded_with extracts real AST symbol spans past line 25 plus CLI/env contract line citations while rejecting doc-to-self citations."
    - "golden-drift-eval-set.v2.json holds >= 50 balanced real on-disk code-anchor vs claim pairs scoring precision >= 0.80 and false_positive_rate <= 0.10 with honest reviewed_by provenance."
    - "Tier-2 prose synthesis generates surgical section/paragraph-scoped unified diffs for Drifted NLI verdicts and reality deficits, enforcing all 4 deterministic gates (with citation-justified numeric replacement) + NLI entailment before persisting in kb_heal_proposals."
  artifacts:
    - path: "crates/vox-graph-reader/src/ast.rs"
      provides: "1-based AST line spans, signatures, docstrings, and find_symbol_span_in_file across polyglot grammars"
    - path: "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs"
      provides: "Graph-reader-backed polyglot symbol tables, cross-edge annotations, and orphaned sub-page pruning"
    - path: "crates/vox-doc-pipeline/src/claims/self_heal_bot.rs"
      provides: "AST-span-grounded claim evidence resolution under DocVerifyBudget"
    - path: "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs"
      provides: "Section/paragraph-scoped Tier-2 prose synthesis and 4-gate + NLI verification"
    - path: "crates/vox-search/src/promotion.rs"
      provides: "Fail-closed 4-gate + citation-justified numeric section staging into kb_heal_proposals"
  key_links:
    - from: "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs"
      to: "crates/vox-graph-reader/src/ast.rs"
      via: "extract_ast_in_module + cluster_nodes + materialize_cross_edges"
    - from: "crates/vox-cli-research/src/audit.rs"
      to: "crates/vox-search/src/promotion.rs"
      via: "stage_verified_prose_heal_proposal gated by verify_tier2_candidate_four_gates and LlmEntailmentJudge"
---

# Phase 537 Plan 01: Model-Agnostic LLM Claim NLI Verifier, Polyglot AST Spans & Section-Scoped Tier-2 Self-Heal

<objective>
Close `WIKI-UNIFY-03` and `LLM-HEAL-01..04` across three conflict-free execution waves (`Wave 1`: 3 parallel lanes; `Wave 2`: 2 parallel lanes; `Wave 3`: 1 sequential integration lane) with strict TDD (`RED -> GREEN`) and zero new Cargo/npm dependencies.
</objective>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1 [PARALLEL-SAFE] [Wave 1 / Lane A]: Add 1-based AST line spans, signatures & docstrings to vox-graph-reader (D-01)</name>
  <files>crates/vox-graph-reader/src/ast.rs, crates/vox-graph-reader/src/ast_ts.rs, crates/vox-graph-reader/src/ast_vox.rs, crates/vox-graph-reader/src/polyglot.rs</files>
  <action>
    1. **RED:** Write unit tests in `ast.rs` and `polyglot.rs` asserting that `extract_ast_in_module` populates 1-based `start_line`, `end_line`, `signature`, and `doc_summary` on `ExtractedNode` for:
       - Rust (`pub struct`, `pub enum`, `pub trait`, `pub fn`, `impl` methods, `///` doc attributes) past line 30;
       - TypeScript/TSX (`export interface`, `export type`, `export function`, `export const MyComp = () => ...`, JSDoc comments) and Python (`def`, `class`, triple-quoted docstrings);
       - Vox (`component`, `table`, `query`, `mutation`, `workflow`, `actor`, `fn`) and Go/SQL (`func`, `type ... struct`, `CREATE TABLE`);
       - plus a helper `pub fn find_symbol_span_in_file(path: &Path, content: &str, symbol: &str) -> Option<(usize, usize, String)>` returning `(start_line, end_line, slice_text)`.
       Run `timeout 900s cargo test -p vox-graph-reader` and confirm compilation/assertion failure before implementation.
    2. **GREEN:** Add `#[serde(default, skip_serializing_if = "Option::is_none")]` fields `start_line: Option<usize>`, `end_line: Option<usize>`, `signature: Option<String>`, `doc_summary: Option<String>` to `ExtractedNode` in `ast.rs` and bump `EXTRACTOR_VERSION` to `"6"`. Populate spans via `proc_macro2::Span` (`ident.span().start().line` through item brace/semi end line) and `#[doc = ...]` attributes in `RustVisitor`; via `node.start_position().row + 1` and `node.end_position().row + 1` (adding `interface_declaration` and `type_alias_declaration` nodes) in `ast_ts.rs`; via 1-based line + brace-depth close tracking in `ast_vox.rs`; and via 1-based line + brace/semicolon close tracking in `polyglot.rs`. Implement `find_symbol_span_in_file` in `ast.rs`.
    3. Format changed `.rs` files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-graph-reader` passes 100% with zero `Cargo.toml` or `Cargo.lock` modifications.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 2 [PARALLEL-SAFE] [Wave 1 / Lane B]: Upgrade kb_rewrite_guard and promotion.rs for section-scoped diffs & 4-gate enforcement (D-05)</name>
  <files>crates/vox-search/src/kb_rewrite_guard.rs, crates/vox-search/src/promotion.rs</files>
  <action>
    1. **RED:** Add failing unit tests in `kb_rewrite_guard.rs` and `promotion.rs` proving:
       - `verify_section_rewrite` allows a paragraph/section edit outside `<!-- kb:summary -->`, rejects any edit touching fenced code blocks, `openwiki:auto` / `vox:auto` blocks, or lines outside `(line_start, line_end)`, rejects ungrounded numeric changes, and ALLOWS a numeric literal change (e.g. `32` -> `33`) when `cited_numbers` extracted from on-disk `[path:Lstart-Lend]` spans contains `33`.
       - `stage_verified_prose_heal_proposal` accepts `section_target: Option<SectionRewriteTarget>` (`line_start`, `line_end`, `replacement_prose`) and `four_gate_verdict: Option<ExternalFourGateVerdict>` + `require_four_gates: bool`, rejects staging when `require_four_gates` is true and any gate failed, avoids creating `docs/wiki/` when `docs/src/` exists (`PromotionTargetScope::RepoLocalWiki` resolves to `docs/src/openwiki/promoted` if `docs/src/` exists, else existing `docs/wiki/promoted` or `docs/openwiki/promoted`), and `apply_staged_heal_proposal` refuses to overwrite if on-disk `blake3` hash diverged from `row.original_hash`.
       Run `timeout 900s cargo test -p vox-search --lib kb_rewrite_guard` and `timeout 900s cargo test -p vox-search --lib promotion` to observe RED failure.
    2. **GREEN:** Implement `verify_section_rewrite` and `verify_page_one_rewrite_with_cited_numbers` in `kb_rewrite_guard.rs`. In `promotion.rs`, add `SectionRewriteTarget` and `ExternalFourGateVerdict`, extract `cited_numbers` from the exact spanned lines of on-disk `evidence_citations`, apply section-scoped replacements cleanly, enforce fail-closed `require_four_gates`, update `target_dir_for_scope` precedence, and check `original_hash` before writing in `apply_staged_heal_proposal`.
    3. Run `rustfmt --edition 2024 crates/vox-search/src/kb_rewrite_guard.rs crates/vox-search/src/promotion.rs`.
  </action>
  <verify>`timeout 900s cargo test -p vox-search --lib kb_rewrite_guard` and `timeout 900s cargo test -p vox-search --lib promotion` pass.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 3 [PARALLEL-SAFE] [Wave 1 / Lane C]: Expand golden-drift-eval-set.v2.json (>= 50 balanced code-anchor pairs) & deterministic benchmark evaluator (D-04)</name>
  <files>crates/vox-doc-pipeline/src/claims/golden_mine.rs, contracts/reports/docs-freshness/golden-drift-eval-set.v2.json</files>
  <action>
    1. **RED:** Add a unit test `code_anchor_benchmark_clears_50_pairs_precision_and_fpr_thresholds` in `golden_mine.rs` calling a new `evaluate_code_anchor_benchmark(&eval_path, repo_root, &registry)` (and re-exporting `evaluate_golden_drift_set` as a non-cheating alias) asserting `metrics.scored >= 50`, `metrics.precision >= 0.80`, `metrics.false_positive_rate <= 0.10`, at least `20` benign cases and `30` drift cases, zero duplicate `(doc_path, stale_line)` rows, and honest `reviewed_by` provenance (keeping `eligible_for_bot_promotion` gated on `human:` count while exposing `technical_thresholds_met: bool`). Run `timeout 900s cargo test -p vox-doc-pipeline --lib golden_mine` and observe RED failure (current set has only 4 benign cases).
    2. **GREEN:** Add real historical/on-disk benign and AST-anchored drift cases to `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` (`>= 60` total pairs: `>= 35` drift, `>= 25` benign across file paths, CLI subcommands, env vars, retired crates, and `RustSymbol` paths, keeping `reviewed_by` honestly tagged `agent:...`, NEVER faking `human:`). Implement `evaluate_code_anchor_benchmark` + `technical_thresholds_met` in `golden_mine.rs` combining `line_is_flagged` with deterministic AST/contract verification.
    3. Format `crates/vox-doc-pipeline/src/claims/golden_mine.rs` with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-doc-pipeline --lib golden_mine` passes with `scored >= 50`, `precision >= 0.80`, and `false_positive_rate <= 0.10`.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 4 [PARALLEL-SAFE] [Wave 2 / Lane A]: Upgrade openwiki_polyglot to vox-graph-reader AST spans, Leiden rollups & orphaned sub-page pruning (D-02)</name>
  <files>crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs, crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot_tests.rs</files>
  <action>
    1. **RED:** Add failing tests in `openwiki_polyglot_tests.rs`:
       - `polyglot_snapshot_uses_graph_reader_multiline_ast_spans_and_docstrings` (verifying multi-line Rust, TSX, Python, Go, Vox, and SQL symbols get exact `start_line..end_line` > `start_line` and extracted doc summaries from `vox-graph-reader`, plus `Code <-> Doc <-> Decision` cross-edge count in `README.md` `repo-overview`);
       - `openwiki_build_prunes_orphaned_module_subpages_on_write` (creating > 400 symbols across two module groups, running `openwiki_build(..., true, ...)`, deleting one module directory, re-running `openwiki_build(..., true, ...)`, and asserting the deleted module's `<stem>/<slug>.md` sub-page is removed from disk while human prose in surviving pages is untouched).
       Run `timeout 900s cargo test -p vox-doc-pipeline --lib openwiki_polyglot` and observe RED failure.
    2. **GREEN:** Update `extract_polyglot_wiki_snapshot` in `openwiki_polyglot.rs` to extract Rust, TS/JS/TSX/JSX, Python, Go, Vox, and SQL symbols via `vox_graph_reader::ast::extract_ast_in_module` (reading `start_line`, `end_line`, `signature`, `doc_summary`), retain HTTP/MCP/CLI endpoint & SQL FK enrichment, compute Leiden community labels via `vox_graph_reader::cluster::cluster_nodes` + cross-edge counts via `vox_graph_reader::polyglot::materialize_cross_edges`, and prune stale `<stem>/*.md` sub-pages inside managed layer subdirectories (`interfaces-and-apis/`, `data-models-and-schemas/`, `gui-surfaces-and-flows/`, `workflows-and-runbooks/`) when `write` is true.
    3. Run `rustfmt --edition 2024 crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot_tests.rs`.
  </action>
  <verify>`timeout 900s cargo test -p vox-doc-pipeline --lib openwiki_polyglot` passes all existing and new tests.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 5 [PARALLEL-SAFE] [Wave 2 / Lane B]: Ground NLI claim evidence & hash_anchor on AST spans and implement 4-gate section prose healer (D-03, D-05)</name>
  <files>crates/vox-doc-pipeline/src/claims/hasher.rs, crates/vox-doc-pipeline/src/claims/self_heal_bot.rs, crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs, crates/vox-doc-pipeline/src/pipeline/openwiki_heal_tests.rs</files>
  <action>
    1. **RED:** Add failing unit tests across `hasher.rs`, `self_heal_bot.rs`, and `openwiki_heal_tests.rs`:
       - `hash_anchor` on `vox_doc_pipeline::claims::hash_normalized_code` changes digest when the target function's body changes (eliminating the `target.contains("::")` name-only short-circuit);
       - `verify_claim_grounded_with` resolves a `RustSymbol` defined past line 25 to its real `[crates/.../foo.rs:Lstart-Lend]` AST span, resolves `CliCommand`/`EnvVar` to contract line citations, emits `Drifted` on a prescriptive retired symbol, enforces `DocVerifyBudget.max_tokens_per_run` on non-zero judge token spend, and rejects doc-to-self citations;
       - `heal_tier1_deterministic` repairs shifted `#Lstart-Lend` anchors inside nested `<stem>/<slug>.md` sub-pages (fixing the `.file_name()` path bug);
       - `synthesize_section_scoped_prose_heal` locates the enclosing paragraph/section of a drifted claim (outside `openwiki:auto` and code fences), applies a surgical section diff (supporting citation-justified numeric updates in `verify_tier2_candidate_four_gates` and ignoring pre-existing untouched ratcheted Mermaid blocks outside `openwiki/` while blocking new/broken Mermaid and all `vox-diagram` or `.vox` doctest errors), and rejects the patch if an attached `ClaimEntailmentJudge` still scores the patched paragraph as `Drifted`.
       Run `timeout 900s cargo test -p vox-doc-pipeline --lib` and observe RED failures.
    2. **GREEN:**
       - Fix `hash_anchor` in `hasher.rs` to resolve workspace crate + module/file via `vox_graph_reader::ast::find_symbol_span_in_file` / `extract_symbol_span` for `::` Rust symbols before falling back.
       - Upgrade `verify_claim_grounded_with` in `self_heal_bot.rs` to resolve AST symbol spans (`RustSymbol`, `FilePath#sym`, file-level symbol mentions) via `find_symbol_span_in_file` and contract citations (`contracts/cli/command-registry.yaml`, `contracts/config/env-vars.v1.yaml`) for `CliCommand` and `EnvVar`.
       - In `openwiki_heal.rs`, fix sub-page relative path resolution in `heal_tier1_deterministic`, upgrade `verify_tier2_candidate_four_gates` (citation-justified numbers from on-disk cited line ranges, `openwiki:auto` fence preservation, newly-introduced Mermaid check on non-`openwiki` legacy docs), and implement `ProseSectionSlice`, `SectionProseRewriter` trait, `extract_enclosing_prose_section`, and `synthesize_section_scoped_prose_heal` (with post-patch `ClaimEntailmentJudge` entailment check).
    3. Format all 4 touched files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-doc-pipeline` passes all unit and integration tests.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 6 [SEQUENTIAL] [Wave 3 / Lane A]: Wire registry-selected Tier-2 section prose synthesis & 4-gate + NLI staging into CLI and MCP (D-05)</name>
  <files>crates/vox-cli-research/src/audit_claim_judge.rs, crates/vox-cli-research/src/audit.rs, crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs</files>
  <action>
    1. **RED:** Add unit tests in `audit_claim_judge.rs` and `repo_catalog_tools.rs`:
       - `LlmSectionProseRewriter` builds a section-scoped prompt carrying only the drifted paragraph, heading context, and `[path:Lstart-Lend]` evidence spans, uses registry-selected `SelectionIntent` (no hardcoded vendor URLs), and parses surgical replacement prose;
       - MCP `wiki_heal_propose` and new `wiki_heal_scan` reject a candidate failing `verify_tier2_candidate_four_gates` (e.g. broken `vox-diagram` or ungrounded number drop) and stage a passing section-scoped candidate into `VoxDb` `kb_heal_proposals` with all 4 gate flags (`rewrite_guard_passed`, `doc_lint_passed`, `diagram_check_passed`, `doctest_passed`) recorded in `gate_report_json`.
       Run `timeout 900s cargo test -p vox-cli-research --lib audit_claim_judge` and `timeout 900s cargo test -p vox-orchestrator-mcp --lib repo_catalog_tools` to observe RED failure.
    2. **GREEN:**
       - Implement `LlmSectionProseRewriter` (implementing `SectionProseRewriter` over `vox_actor_runtime::llm::llm_chat` + registry selection) in `audit_claim_judge.rs`.
       - Update `audit.rs` (`--eval-golden-drift` and `--self-heal-plan`) to report `evaluate_code_anchor_benchmark` metrics and synthesize + 4-gate-verify section/paragraph diffs from `Drifted` NLI cache entries and autofix-eligible reality deficits, staging passing candidates into `VoxDb::connect_default()` via `stage_verified_prose_heal_proposal` (`require_four_gates: true`) unless `--dry-run` is set.
       - Update `repo_catalog_tools.rs` (`wiki_heal_propose` and new `wiki_heal_scan` action) to run `verify_tier2_candidate_four_gates` + optional registry-selected LLM rewrite (with deterministic offline fallback) and pass `ExternalFourGateVerdict` (`require_four_gates: true`) to `stage_verified_prose_heal_proposal`.
    3. Format all 3 files with `rustfmt --edition 2024` and run `vox-arch-check`.
  </action>
  <verify>`timeout 900s cargo test -p vox-cli-research --lib audit_claim_judge`, `timeout 900s cargo test -p vox-orchestrator-mcp --lib repo_catalog_tools`, and `timeout 900s cargo run -p vox-arch-check` pass with 0 `Cargo.lock` changes.</verify>
</task>

</tasks>
