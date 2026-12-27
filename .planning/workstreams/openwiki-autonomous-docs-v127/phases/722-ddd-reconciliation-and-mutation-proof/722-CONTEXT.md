# Phase 722: Doubt-Driven Reconciliation & Adversarial Live Mutation Closed-Loop Proof - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous (final verification & SSOT closure)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `DDD-01`, `DDD-02`, `DDD-03`, and `DDD-04`:
- **`DDD-01`**: Final Doubt-Driven reconciliation across Phases `717–722` (including offering/running Codex cross-model verification per `doubt-driven-development/SKILL.md`), persisted in `DOUBT-RECONCILIATION.md`.
- **`DDD-02`**: Separate deterministic local proof from live GitHub integration verification: `crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs` runs un-mocked on an isolated temp git repo injecting (a) a code signature & line-number shift across two git commits, (b) a retired symbol in active prose, (c) a contradicted numeric/behavioral prose claim with real on-disk AST evidence spans, and (d) a dated stale architecture plan + real duplicate doc page — proving Tier-1 auto-fence/anchor heal (`#L` links and `[path:Lstart-Lend]` citations), Tier-2 4-gate section rewrite (`SectionRewriteTarget` patching actual prose, not footer notes), local `BotMetricsLedger` `<= 3` Draft-PR spec generation, `status: "research"` demotion to `Internals`, and loop-free `301` `_redirects` consolidation. Real GitHub PR/workflow behavior verified separately via dry-run/dispatch receipts.
- **`DDD-03`**: Touch-scoped CLI, MCP, and Axis GUI parity checks pass (`OpenWikiHealStudio` / `DocReader` Vitest, Rust tests on touched crates, `vox-arch-check` noting pre-existing `vox-orchestrator-mcp` `max_loc`, `vox ci secret-env-guard`, `vox-code-audit` `llm_provider_call`, `vox ci ssot-drift`, `vox-doc-pipeline --lint-only`, `vox ci doctest-md --strict`).
- **`DDD-04`**: Update `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md` and `docs/src/architecture/docs-system-ssot.md` to match exact shipped reality (`0` aspirational claims, `0` reader-facing deficits) and emit `contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json`.
</domain>
