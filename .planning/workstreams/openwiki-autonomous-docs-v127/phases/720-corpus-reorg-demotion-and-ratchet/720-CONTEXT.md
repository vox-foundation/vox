# Phase 720: Corpus Reorganization, Automated Demotion, Duplicate Consolidation & Ratchet Burn-Down - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous (locked by Milestone v12.7 decision A4 + Doubt Cycles 1 & 2)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `ORG-01`, `ORG-02`, `ORG-03`, and `ORG-04`:
- **`ORG-01`**: Replace hardcoded 1-cluster stub in `vox audit docs --consolidate-duplicates` with high-precision duplicate detection (filter `docs/src/archive/` + unrelated token-overlap noise seen in `prune-report.v1.json`), deterministic canonical selection (`.generated.md` > `*-ssot*.md` > active `status: current` > shorter path), disk-target verification, `/archive/*` loop guards, and idempotent `301` writes to `docs-astro/public/_redirects`.
- **`ORG-02`**: Add `vox audit docs --triage-lifecycle [--apply]` across the **505** `.md`/`.mdx` files in `docs/src/architecture/` (`477` top-level) and `docs/src/adr/` demoting dated sprint plans (`2026-MM-DD-*`), historical spikes/outcomes, and superseded docs to `status: "research"` (`internals: true` in `page-status.mjs`, URLs stay live, `noindex` set; `legacy`/`deprecated` semantics and `page-status.test.mjs` untouched). Protect active SSOTs, `layers.toml`-referenced docs, and direct curated `docs/src/.well-known/llms.txt` targets (`llms.spec.ts:172-180`), reporting any stale protected page explicitly.
- **`ORG-03`**: Burn down the **775** deficits in `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (`README: 3`, `adr: 47`, `dated: 252`, `arch-other: 313`, `other: 160`) with before/after per-category reporting (distinguishing fixed vs. demoted/excluded), fixing `README.md`'s 3 mentions directly, running `--heal-retired --apply` on eligible active paths, and tightening `corpus-ratchet.v1.json` downward while keeping `baseline.v1.json` at `0`.
- **`ORG-04`**: Harden the existing startup background KB reindexer in `crates/vox-orchestrator-d/src/daemon_steps/run.rs:182-198` (adding `.vox/worktree-setup.marker` isolation awareness, config-registered disable flag instead of raw `VOX_DISABLE_AUTO_KB_REINDEX` env read, and bounded single-slot coalesced `HEAD`-change + staleness-queue refresh: cap = `1`, `2s` debounce, backoff `<= 5m`, shutdown cancellation token via `vox-orchestrator-mcp`; zero new crate deps on `vox-orchestrator-d`; all `DAEMON_STEPS` unit tests green).
</domain>

<decisions>
## Implementation Decisions

- Keep `page-status.mjs` and `page-status.test.mjs` completely unchanged (`status: "research"` moves pages into `Internals` cleanly).
- Zero new crate dependencies on `vox-orchestrator-d` (delegate KB/HEAD refresh via `vox-orchestrator-mcp`).
</decisions>
