# Phase 719: In-Place `docs/src/` Living OpenWiki Regions & Commit-Range Tier-1 Anchor Healing - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous (locked by Milestone v12.7 + Doubt Cycles 1 & 2)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `WIKI-01`, `WIKI-02`, `WIKI-03`, and `WIKI-04`:
- **`WIKI-01`**: Dedicated in-place `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` region sync engine scanning existing canonical `docs/src/` pages (distinct from `openwiki_build`'s standalone `docs/src/openwiki/` generator — NO `docs/wiki/` and NO duplicate `docs/src/openwiki/` `current` SSOTs!). Drop the `layers.toml` mutual-exclusion guard in `vox ci wiki-sync` so Vox runs **both** `generate_subsystem_hubs` AND in-place `docs/src/` living-region sync. Malformed/duplicate/unclosed/mismatched markers fail loudly with file+line errors; valid regions replace inner generated content in full (removed items vanish cleanly) leaving human prose untouched.
- **`WIKI-02`**: Embed real, non-destructive `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` living inventory/topology blocks inside at least 5 canonical `docs/src/` pages (`expl-architecture.md`, `where-things-live.md`, `docs-system-ssot.md`, `openwiki-self-healing-docs-ssot-2026.md`, `tut-knowledgebase-and-openwiki.mdx`), keeping `vox-diagram` blocks valid and `vox-doc-pipeline --lint-only` green.
- **`WIKI-03`**: Upgrade `check_or_heal_git_diff_anchors`, `heal_tier1_deterministic`, and `resolve_blast_radius_with_snapshot` (`openwiki_heal.rs`) to accept an explicit commit range (`--since-commit <sha>` / `ledger.head_commit..HEAD`), validate SHAs via `git cat-file -e <sha>^{commit}` (empty range = clean no-op; absent/unreachable/force-pushed SHA = explicit warning & skip unless `--strict`), reuse `&PolyglotWikiSnapshot` (no duplicate `AnchorIndex::build` at line 552), stop swallowing errors at `run_body.rs:329`, and update `repair_shifted_line_anchors_with_index` to handle both `[label](path#Lstart-Lend)` and `[path:Lstart-Lend]` without clobbering duplicate occurrences on one line.
- **`WIKI-04`**: Register parameterless in-place `docs/src/` auto-fence sync in `vox ci ssot-drift` (`ssot_drift.rs`) and `scripts/ssot-regen.vox` so literal-argv `ssot_regen_parity` stays green; dynamic `--since-commit <sha>` healing runs in scheduled `docs-drift-refresh.yml` (Phase 721), outside `scripts/ssot-regen.vox`.
</domain>

<decisions>
## Implementation Decisions

- Zero new workspace crate dependencies and zero `layers.toml` edits.
- Never run `openwiki_build` into `docs/src/openwiki/` on Vox; keep canonical `docs/src/` as the single documentation database.
</decisions>
