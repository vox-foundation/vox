---
phase: 721-ci-workflows-and-voxlang-deploy-loop
plan: 01
status: complete
requirements:
  - CI-01
  - CI-02
  - CI-03
  - CI-04
---

# Phase 721 Plan 01 Summary — Conflict-Free Scheduled CI, Clavis-Backed Draft PRs & `voxlang.org` Deploy Loop

## What Was Built
- **Task 1 (`docs-freshness.mjs`, `sidebar.mjs`, `docs-deploy.yml`, `docs-freshness.test.mjs`, `workflow-paths.test.mjs`):**
  - Eliminated dishonest missing-ledger `'verified'` spoofing in `docs-freshness.mjs` and `sidebar.mjs` (always returns `state: 'unanchored'`, `anchorsCount: 0` when absent from `ledger.v1.json`).
  - Narrowed `.github/workflows/docs-deploy.yml` `on.push.paths` to watch `contracts/reports/docs-freshness/ledger.v1.json` specifically (never wildcard `docs-freshness/**`).
  - Excluded managed `# BEGIN/END OPENWIKI-CONSOLIDATED-REDIRECTS` routes from `sidebar.mjs` (`collectPages`) matching `setup-content.mjs`, fixing all 4,766 offline `lychee` sidebar errors and `v89-quality.spec.ts`.
- **Task 2 (`self_heal_bot.rs`, `llm_verifier.rs`, `audit.rs`):**
  - Fixed `run_advisory_claim_verification_with_judge` to enforce true per-run token deltas (`cache.tokens_spent.saturating_sub(start_tokens)`) across persisted `llm-verify-cache.v1.json` files and added `--verify-max-claims` (default `250`) / `--verify-max-tokens` (default `50_000`) to `vox audit docs`.
- **Task 3 (`docs-drift-refresh.yml`, `docs-self-heal.yml`, `ci_workflow_contract.rs`, `docs_system_parity.rs`, `docs-system-ssot.md`, `detector-coverage-ledger.md`):**
  - Redesigned `docs-drift-refresh.yml` as daily single-writer (`docs-drift-refresh-single-writer`), running `--since-commit` Tier-1 `wiki-sync --write` (`.md`/`.mdx` excluding `docs/src/archive/`), `test-inventory`, `--update-ledger --write-findings`, `llms-verified --write`, non-blocking `lychee` + `scripts/lychee-triage.vox`, landing deterministic refreshes via `SSOT_AUTOREGEN_TOKEN` (`gh pr merge --auto --squash`, `--draft` fallback) on `bot/docs-drift-refresh`, and isolating `.lycheeignore` proposals onto `--draft` `bot/docs-lychee-triage`.
  - Redesigned `docs-self-heal.yml` as strictly `schedule`/`workflow_dispatch` two-job workflow (`verify-claims-readonly` + `open-self-heal-draft-prs`, `timeout-minutes: 30`, `persist-credentials: false`, `VOX_SECRETS_BACKEND=env_only`), single writer of `bot-metrics.v1.json` and `llm-verify-cache.v1.json` (`--draft` `bot/docs-self-heal-state`), gating `scripts/docs-fix-drafts.vox` (`<= 3` `bot/doc-self-heal-*` Draft PRs, zero auto-merge) on `promotion_eligible == 'true'`.
  - Aligned `ci_workflow_contract.rs`, `docs_system_parity.rs`, `docs-system-ssot.md` (§2, §4, §6; §3 auto-region untouched), and `detector-coverage-ledger.md`.
- **Task 4 (`ledger.v1.json`, `llms.txt`, `contracts/README.md`, `docs/agents/governance.md`, `docs/src/api/vox-cli-research.generated.md`, `openwiki-self-healing-docs-ssot-2026.md`):**
  - Refreshed `ledger.v1.json` (`1,231` pages), re-attested `docs/src/reference/cli.md` (`broken_mentions == []`), synced `llms.txt` (`llms-verified` OK), fixed 2 mounted repo-doc links to consolidated stubs, and synced `crate-api-sync --write`.
- **Doubt Cycle 6 (`3f46398c-c934-4af8-91dd-d64c098abc35`, all `12` findings fixed):**
  - Configured `gh auth setup-git` + `!cancelled()` state persistence on `docs-self-heal.yml` Job 2; avoided caching failed-judge `Uncertain` entries and tracked `dirty: bool` to stop daily PR churn; fixed `max_tokens_per_run: 0` halt & GHA falsy-`0` input handling; added squash-merge `PREV_LEDGER_HEAD` fallback, NUL-delimited `git status`/`diff` + `git add -A`, removed `|| git push --force` and token-in-URL argv, added `.mdx` to lychee scan, aligned `sidebar.mjs`/`setup-content.mjs`/`docs-freshness.mjs` (incl. optional `docs-astro/` prefix), strengthened `ci_workflow_contract.rs`, and updated `scripts/docs-fix-drafts.vox` header comment.

## Verification
- `docs-astro` unit tests: `1137 pass, 0 fail, 1 skip` (plus `docs-freshness.test.mjs` `6/6`, `setup-content.test.mjs` `5/5`, `workflow-paths.test.mjs` `10/10` post-Cycle 6)
- `pnpm --dir docs-astro build`: exit `0` (`953` pages, `971` HTML files, `200` diagrams, `starlight-links-validator`: All internal links valid, all 5 consolidated stub routes absent from `dist/` and present in `dist/_redirects`)
- Offline `lychee` on `docs-astro/dist`: exit `0` (`943,500` total, `932,986` OK, `0` errors)
- Playwright `tests/build-output/`: exit `0` (`41 passed, 1 skipped, 0 failed` — `llms.spec.ts`, `honesty.spec.ts`, `v89-quality.spec.ts`, etc.)
- `CI=1 vox ci ssot-drift`: exit `0` (`crate-api-sync OK (121 crates)`, `ssot-drift: nested SSOT guards OK`)
- `claims::self_heal_bot` `13/13`, `claims::llm_verifier` `8/8`, `phase_721_budget_tests` `1/1`, `ci_workflow_contract` `35/35`, `docs_system_parity` `4/4`, `workflow_policy_guard` `9/9`, `clippy -D warnings` clean
- `workflow-concurrency-guard --strict`, `cache-key-lint`, `secret-env-guard`, `vox-doc-pipeline --lint-only`, `vox-parse-check scripts/docs-fix-drafts.vox`, `llms-verified`, `--check-drift`: all exit `0`.
