# Phase 717: Tier-2 Prose Heal Core, Shared LLM Rewriter & Draft-PR Engine - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous (locked by Milestone v12.7 decisions + Doubt Cycles 1 & 2)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `HEAL-01`, `HEAL-02`, `HEAL-03`, and `HEAL-04`:
- Replace `DummyOfflineRewriter` in MCP/Axis GUI (`wiki_heal_scan`) with a shared, async-safe `vox_actor_runtime::llm`-backed `ClaimEntailmentJudge` + `SectionProseRewriter` in `crates/vox-orchestrator-mcp` (consumed by `crates/vox-cli-research/src/audit_claim_judge.rs`; pure traits stay in `vox-doc-pipeline`; zero new workspace crate edges).
- Load real on-disk `EvidenceSpan` text via a path-jailed helper (`[rel:Lstart-Lend]` inside `repo_root`, rejecting `..`, absolute paths, symlinks escaping root, self-citations; failing closed on missing/out-of-range spans).
- Fix `audit.rs:1142-1146` retired-symbol citation overwrite, validate caller `section_target` bounds in `repo_catalog_tools.rs:720`, propagate/log staging errors, assign unique per-section proposal IDs (`heal:<repo>:<slug>:L<start>-L<end>`), and stage real `SectionRewriteTarget` edits derived from the enclosing `ProseSectionSlice` (zero `- Grounded heal note:` footer appends).
- Refactor `synthesize_grounded_prose_patch` (`openwiki_heal.rs:1122`) to take `&mut BotMetricsLedger`, add `--open-draft-prs` to `DocsAuditArgs` + update `scripts/docs-fix-drafts.vox`, gate `wiki-sync --auto-apply` (`run_body.rs:206-225`) strictly to `status == "approved"`, and narrow `docs-drift-refresh.yml`'s PR cap query from `head:bot/doc` to `head:bot/doc-self-heal-`.
- Reset `contracts/reports/docs-freshness/bot-metrics.v1.json` from synthetic `accepted_prs: 5` to honest `0/0` (with `--sync-bot-metrics`), purge the 28 legacy self-citing `verified` entries from `llm-verify-cache.v1.json`, and run/wire real non-self-citing `--verify-llm` verdicts.
</domain>

<decisions>
## Implementation Decisions

- **Crate seam:** Pure traits stay in `vox-doc-pipeline`; concrete LLM impls live in `crates/vox-orchestrator-mcp/src/openwiki_llm.rs` (compact `< 220` LoC module); `crates/vox-cli-research/src/audit_claim_judge.rs` re-exports/delegates to it. Zero new `Cargo.toml` edges and zero `layers.toml` edits.
- **Clavis gating:** Check key/provider availability via `vox_secrets::resolve_secret` before issuing any LLM HTTP request; when unavailable, return `None` immediately (zero 45s hangs, zero direct env reads).
- **Async safety:** MCP async paths call `llm_chat(...).await` directly (never `std::thread::scope` + `block_on` inside Tokio worker threads).
- **Single writer:** `docs-self-heal.yml` is the sole writer of `bot-metrics.v1.json` and `bot/doc-self-heal-*` Draft PRs; `docs-drift-refresh.yml` manages only `bot/docs-drift-refresh`.
</decisions>
