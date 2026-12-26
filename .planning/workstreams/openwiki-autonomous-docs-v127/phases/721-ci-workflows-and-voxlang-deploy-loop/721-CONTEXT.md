# Phase 721: Conflict-Free Scheduled CI, Clavis-Backed Draft PRs & `voxlang.org` Deploy Loop - Context

**Gathered:** 2026-12-25
**Status:** Ready for planning
**Mode:** Autonomous (locked by Milestone v12.7 decision A3 + Doubt Cycles 1 & 2)
**Worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-autonomous-docs-v127`)

<domain>
## Phase Boundary

Deliver `CI-01`, `CI-02`, `CI-03`, and `CI-04`:
- **`CI-01`**: Redesign `.github/workflows/docs-drift-refresh.yml` to eliminate multi-week merge conflicts on `contracts/reports/docs-freshness/ledger.v1.json` (`7.1 MB`), run dynamic `--since-commit` Tier-1 anchor/auto-fence healing + `ci wiki-sync --write`, fix `docs-astro/src/utils/docs-freshness.mjs:60-71` so missing ledger entries always return `state: 'unanchored'` (never fake `'verified'`, locked by a unit test), keep `docs-astro/tests/build-output/llms.spec.ts:104-166` in lockstep, watch **`contracts/reports/docs-freshness/ledger.v1.json`** specifically in `.github/workflows/docs-deploy.yml` (NOT wildcard `docs-freshness/**`), and document/verify `SSOT_AUTOREGEN_TOKEN` vs `GITHUB_TOKEN` push behavior.
- **`CI-02`**: Upgrade `.github/workflows/docs-self-heal.yml` (adding `persist-credentials: false`) into a least-privilege two-job workflow under a dedicated single-writer `concurrency:` group: (1) read-only verify/eval job (`openwiki_e2e_integration`, `--eval-golden-drift`, `--verify-llm`), and (2) guarded Draft-PR job triggered strictly on `schedule`/`workflow_dispatch` (never untrusted fork PRs) passing Actions LLM secrets (`OPENROUTER_API_KEY` / `GEMINI_API_KEY`) into `vox-secrets`'s documented env backend (`VOX_SECRETS_BACKEND=env_only`, zero direct env reads in consumers, all LLM calls via `vox_actor_runtime::llm`), enforcing single-writer `<= 3` open `bot/doc-self-heal-*` Draft PRs, zero auto-merge, persisting refreshed `llm-verify-cache.v1.json` + `bot-metrics.v1.json`. Deliberately update `crates/vox-cli/tests/ci_workflow_contract.rs` (`docs_drift_refresh_opens_draft_pr_only` and `self_heal_has_no_write_job`), `docs_system_parity.rs`, and `docs-system-ssot.md:151`.
- **`CI-03`**: Keep all workflow guards passing (`timeout-minutes: 30`, `concurrency:` with `cancel-in-progress: true`, `main`-only cache-save, `workflow-policy-guard`, `docs_system_parity`, `secret-env-guard`).
- **`CI-04`**: Verify `pnpm --dir docs-astro build`, `node --test "docs-astro/tests/unit/*.test.mjs"` (incl. `page-status.test.mjs`), and build-output Playwright specs (incl. `llms.spec.ts`, `honesty.spec.ts`).
</domain>

<decisions>
## Implementation Decisions

- Single writer for `bot-metrics.v1.json` and `bot/doc-self-heal-*` Draft PRs is `docs-self-heal.yml`.
- Single writer for `ledger.v1.json`, `findings.v1.json`, `metrics.v1.json`, `external-links.v1.json`, `.lycheeignore` is `docs-drift-refresh.yml`.
- Live Draft-PR activation in `docs-self-heal.yml` automatically respects `run_self_heal_bot_check` (gated on Phase 718 human sign-off — exits safely until unlocked).
</decisions>
