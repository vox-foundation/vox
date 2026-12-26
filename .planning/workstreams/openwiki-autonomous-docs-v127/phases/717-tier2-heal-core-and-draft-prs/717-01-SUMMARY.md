# Phase 717 Summary: Tier-2 Prose Heal Core, Shared LLM Rewriter & Draft-PR Engine

**Plan:** `717-01-PLAN.md`
**Status:** Complete (2026-12-25)
**Requirements Verified:** `HEAL-01`, `HEAL-02`, `HEAL-03`, `HEAL-04`
**Doubt Review:** Fresh-context adversarial review (`099cbfae-e90a-4a27-a4cc-8664e96a2c82`) returned 13 findings; #3–#13 fixed & regression-tested (#2 deferred cleanly to Phase 721 alongside `ci_workflow_contract.rs`; #1 legacy `prose_note` fallback preserved strictly for existing `mcp_wiki_heal_propose_list_apply_demote_and_reject_cycle` compatibility).

## Key Artifacts
- `crates/vox-doc-pipeline/src/claims/{llm_verifier.rs,self_heal_bot.rs}` — `load_evidence_spans_jailed` (canonical doc/path jail + `vox_bounded_fs::read_utf8_path_capped` + CRLF normalization), `validate_jailed_doc_path`, `contains_whole_identifier_token`, `LlmVerifyCache::purge_invalid_or_self_citing`, hyphenated `vox-*` crate extraction, active-doc prioritization, re-eval of `(no NLI judge)` rows when `judge.is_some()`.
- `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs` — `Tier2SectionEdit`, `section_edit`, `derive_doc_subsystem` (hash-suffixed >48 chars), `&mut BotMetricsLedger` on `synthesize_grounded_prose_patch`, `synthesize_section_scoped_prose_heal_from_markdown`, jailed `extract_cited_numbers_from_evidence`, CRLF normalization, replacement-line citations in `plan_retired_symbol_fixes`.
- `crates/vox-db/src/store/ops_memory/kb_heal_proposals.rs` — `"approved"` added to `VALID_PROPOSAL_STATUSES`; `ON CONFLICT(id) DO UPDATE ... WHERE kb_heal_proposals.status = 'pending'`.
- `crates/vox-search/src/promotion.rs` — jailed `extract_cited_numbers_from_evidence` + CRLF normalization.
- `crates/vox-orchestrator-mcp/src/{openwiki_llm.rs,lib.rs,repo_catalog_tools.rs,input_schemas/vcs_and_workspace.rs}` — deleted `DummyOfflineRewriter`, shared async-safe Clavis-gated `LlmEntailmentJudge`/`LlmSectionProseRewriter` (zero blocking `thread::scope`/`block_on` on MCP paths, snapshot consistency check after async LLM return), `wiki_heal_approve` (strictly from `pending`), fail-closed `section_target` bounds + required `replacement_prose`, jailed `doc_path`, whole-token `grounded_backtick_symbols_from_spans`, unique `heal:<repo>:<slug>:L<start>-L<end>` IDs, surfaced `errors[]`.
- `crates/vox-cli-research/src/{audit_claim_judge.rs,audit.rs}` — re-exports `vox_orchestrator_mcp::openwiki_llm`, loads real jailed `EvidenceSpan`s, preserves `:Lstart-Lend` retired-symbol citations, stages `SectionRewriteTarget` edits, surfaces cache/DB/staging errors, adds `--open-draft-prs` (live GH cap check, per-PR ledger save, `fetch_origin_branch_if_exists`, branch dedup, zero auto-merge) and `--sync-bot-metrics` (limit-200 truncation warning).
- `crates/vox-cli/src/commands/ci/run_body.rs` + `crates/vox-cli-ci/src/cmd_enums.rs` — `wiki-sync --auto-apply` restricted strictly to `status == "approved"` across direct `VoxDb` + daemon IPC (+ page-limit notice).
- `scripts/docs-fix-drafts.vox` & `.github/workflows/docs-drift-refresh.yml` — `--open-draft-prs` wired; `bot-metrics.v1.json` removed from `docs-drift-refresh.yml`; `head:bot/doc-self-heal-` narrowed.
- `contracts/reports/docs-freshness/bot-metrics.v1.json` — reset from synthetic `accepted_prs: 5` to honest `0/0`.
- `contracts/reports/docs-freshness/llm-verify-cache.v1.json` — purged `28` self-citing `verified` entries (`0` self-citations); refreshed offline to `448` entries (`441` uncertain, `7` real `drifted`, `0` paid API calls).
