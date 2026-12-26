---
phase: 721-ci-workflows-and-voxlang-deploy-loop
status: verified
requirements:
  - CI-01
  - CI-02
  - CI-03
  - CI-04
---

# Phase 721 Verification — Conflict-Free Scheduled CI, Clavis-Backed Draft PRs & `voxlang.org` Deploy Loop

| Requirement | Status | Evidence |
|---|---|---|
| `CI-01` | PASS | Daily `docs-drift-refresh.yml` (`docs-drift-refresh-single-writer`, squash-merge `PREV_LEDGER_HEAD` fallback, NUL-delimited staging incl. `.mdx` & deletions, `SSOT_AUTOREGEN_TOKEN` merge queue, isolated `bot/docs-lychee-triage` draft PR, zero `--force` / token-in-URL); `docs-freshness.mjs` & `sidebar.mjs` return `'unanchored'` on missing entries and exclude managed `_redirects` routes; `docs-deploy.yml` watches `contracts/reports/docs-freshness/ledger.v1.json` specifically (`workflow-paths.test.mjs` `10/10`, `docs-freshness.test.mjs` `6/6`). |
| `CI-02` | PASS | Two-job `docs-self-heal.yml` (`schedule`/`workflow_dispatch` only, `persist-credentials: false`, `gh auth setup-git`, `VOX_SECRETS_BACKEND=env_only`, `!cancelled()` cache/metrics persistence, zero `pr merge`/`--auto`), per-run token delta + `max_tokens_per_run: 0` halt + no failed-judge cache poisoning + `dirty: bool` churn suppression (`self_heal_bot` `13/13`, `llm_verifier` `8/8`, `phase_721_budget_tests` `1/1`, `ci_workflow_contract` `35/35`). |
| `CI-03` | PASS | `workflow_policy_guard` `9/9`, `workflow-concurrency-guard --strict` OK, `cache-key-lint` OK, `docs_system_parity` `4/4`, `secret-env-guard` OK, `vox-doc-pipeline --lint-only` OK, `CI=1 vox ci ssot-drift` OK. |
| `CI-04` | PASS | `docs-astro` unit tests `1137/1138` (`0` fail), `pnpm --dir docs-astro build` exit `0` (`953` pages, `starlight-links-validator` OK, 5 consolidated stub routes absent from `dist/`), offline `lychee` exit `0` (`0` errors across `943,500` checks), Playwright `tests/build-output/` `41 passed, 1 skipped, 0 failed` (`llms.spec.ts`, `honesty.spec.ts`, `v89-quality.spec.ts`). |
