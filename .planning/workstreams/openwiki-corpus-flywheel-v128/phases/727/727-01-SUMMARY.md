# Phase 727 Summary: Unified Starlight Slugs, Active-Prose Ratchet Burn-Down, Lane-3 Triage, EOF Scaffolding & GUI Telemetry

- **Milestone:** `v12.8` (`openwiki-corpus-flywheel-v128`)
- **Requirements:** `TRIAGE-01..04` — Complete
- **Worktree / Branch:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (`feat/openwiki-corpus-flywheel-v128`)

## What Shipped

1. **Unified `.generated` Slugs & Redirect Consolidation (`TRIAGE-01`):**
   - Unified `.generated` slugging across `consolidation.rs`, `llms_verified.rs`, and `sidebar.mjs` to match `doc-slug.mjs`.
   - Added managed `_redirects` rewriting in `remark-doc-links.mjs` (max 5 hops, cycle guard).
   - Enforced `MAX_CLOUDFLARE_REDIRECT_RULES = 1_500`, target collision/loop rejection, and jailed BOM/CRLF-preserving duplicate demotion in `consolidation.rs`.
   - Added repo-aware `is_active_corpus_page_in_repo` / `evaluate_corpus_ratchet_in_repo` in `gate.rs` and jailed `apply_lifecycle_demotions` + `triage_corpus_lifecycle_with_min_age` in `lifecycle.rs`.
   - Updated `honesty.spec.ts` `listDocPages` filtering and renamed `docs-deploy.yml:112` step to `Run Docs Pipeline (lint frontmatter, governance, and doctests)`.

2. **Global Bot Draft PR Cap & Lane-3 Corpus Triage (`TRIAGE-02`):**
   - Enforced global `MAX_CONCURRENT_BOT_DRAFT_PRS = 3` across `bot/doc-self-heal-*`, `bot/docs-lychee-triage`, `bot/docs-corpus-triage`, `bot/docs-scaffold-*`, and draft `bot/docs-drift-refresh` in `self_heal_pr.rs` (keeping `self_heal_metrics.rs` scoped strictly to `bot/doc-self-heal-*`).
   - Added `--min-age-days` on `--triage-lifecycle`, hoisted `count_global_bot_draft_prs` above Lane 1 in `docs-drift-refresh.yml`, added Lane 3 (`bot/docs-corpus-triage`, `DEFAULT_GH_TOKEN`, `--draft`, `--min-age-days 45`, strict path guard), and updated `docs-system-ssot.md`, `docs_system_parity.rs`, and `ci_workflow_contract.rs`.

3. **EOF-Only Scaffolding & Honest Ratchet Burn-Down (`TRIAGE-03`):**
   - Added `CR-15`-split `crates/vox-cli-research/src/audit/scaffold_cli.rs` (`391` non-blank LOC) + `scaffold_cli_tests.rs` wired via `--scaffold-undocumented` / `--write-scaffold-plan` / `--from-scaffold-plan` (strict `(surface, doc_path)` allowlist, active MCP status filter, row-level registry cross-check, CRLF preservation, idempotent H2 table appends, schema-versioned JSONL output).
   - Burned down `corpus-ratchet.v1.json` from `317` to `145` (`172` `fixed_in_active_prose`, `0` demoted, `baseline.v1.json == 0`) across 19 active docs; fixed 2 `--check-drift` findings (`vox-ludus` → `vox-gamify`, `self_heal_bot.rs` → `self_heal_bot/mod.rs`); kept 7 real shipped `build-broker-usage.md` env vars/CLI tokens intact as registry-sync gaps.
   - Consolidated 4 duplicate clusters (5 301 rules), ran `--triage-lifecycle --min-age-days 45` dry-run (`demote_to_research=0`), re-attested 3 generated-block hubs (`cli.md`, `gui-navigation.md`, `mcp-tool-registry-contract.md`), and refreshed `contracts/documentation/tutorial-verification.v1.json` after honestly passing all 4 checks on all 7 tutorials (`notes=0`).

4. **Axis `OpenWikiHealStudio` Flywheel Telemetry (`TRIAGE-04`):**
   - Added bounded `compute_flywheel_telemetry_fast` in `repo_catalog_tools.rs` (excluding synthetic `AnchorSource::Fallback` anchors from enrollment %, including `.mdx` + `status == "current"` + `CodeFenceTracker` in living region %, and computing live fallbacks for `blast_radius_tier0_count` and `scaffold_candidate_count`).
   - Added `open_draft_pr_count` to `OpenWikiStatusDto` and rendered the full telemetry strip + `Scaffold` badge in `OpenWikiHealStudio.tsx` with Vitest coverage.

5. **Cycle 4 Adversarial DDD Audit (`adc05fa9`) — All 9/9 Findings Fixed:**
   - Fail-closed `--min-age-days` (`prune.rs::try_get_substantive_git_dates` stripping `GIT_*`, `-c core.quotePath=false`, fallback timestamps, `Result` return; `lifecycle.rs` keeps missing-history files `KeepActive`).
   - `CR-15` `scaffold_cli.rs` hardening + JSONL + CRLF + H2 idempotency + MCP active filter.
   - `wiki_enroll.rs` `is_permitted_evidence_rel_path` guard and omitting empty `code_anchors:` instead of serializing `null`.
   - `advisory_runner.rs` `./`-normalized dead-claim GC keys.
   - `ledger.rs` `AnchorSource::Fallback` (`30` anchors tagged cleanly in regenerated `ledger.v1.json`) + fresh-ledger/new-doc `UNVERIFIED_ENROLLED_HASH` seeding.
   - `contract_renderers.rs` & `openwiki_polyglot.rs` symlink path-jail & bounded reads.
   - `docs-drift-refresh.yml` Lane 1 fallback draft PR global `<= 3` cap.
   - Case-insensitive `.generated.md`/`.generated.mdx` exclusions across `consolidation.rs`, `lifecycle.rs`, `scaffold_cli.rs`, and `docs-drift-refresh.yml`.

## Before → After Audit Delta (`audit-baseline-v128-before.v1.json` → `/tmp/v128-after-727.json`)

| Metric | Before | After | Delta |
|---|---:|---:|---:|
| Reader `code_anchors` | `5 / 179` (`2.8%`) | `162 / 179` (`90.5%`) | `+157` |
| Reader `openwiki:auto` | `2 / 179` (`1.1%`) | `80 / 179` (`44.7%`) | `+78` |
| Baseline deficits | `0` | `0` | `+0` |
| Ratchet deficits | `317` | `145` | `-172` |
| Open P0 / Open P1 | `0 / 872` | `0 / 241` | `0 / -631` |
| Newly introduced deficits | — | `0` | `0` |
| Redirect rules | `34` | `34` | `+0` |
| Ledger `verified / drifting / broken / historical` | `263 / 153 / 96 / 719` | `159 / 274 / 78 / 723` | `-104 / +121 / -18 / +4` |

## Verification Receipts

- `rustfmt --edition 2024` (11 modified/new `.rs` files): exit `0`
- `cargo clippy --tests -D warnings` (`vox-doc-pipeline`, `vox-cli-ci`, `vox-cli-research`, `vox-orchestrator-mcp`, `vox-cli`): exit `0`
- `cargo nextest run -p vox-doc-pipeline --lib`: exit `0`
- `cargo nextest run -p vox-cli-research --lib audit`: exit `0`
- `cargo nextest run -p vox-orchestrator-mcp --lib -E 'test(openwiki) | test(repo_catalog)'`: exit `0`
- `cargo nextest run -p vox-cli --test ci_workflow_contract -p vox-arch-check --test static_contracts`: exit `0`
- `pnpm --dir crates/vox-gui/ui typecheck`: exit `0`
- `vitest related src/components/surfaces/DocReader/OpenWikiHealStudio.tsx --run`: `5/5` files, `53/53` passed
- `vox audit docs --update-ledger --write-findings`: exit `0` (`1234 pages, 159 verified, 274 drifting, 78 broken, 723 historical, 0 unanchored`; `30` `"source": "fallback"` anchors)
- `vox ci llms-verified --write`: `llms-verified: ok`
- `tutorial-verify.vox`: all `7/7` tutorials `commands=pass snippets=pass install=pass links=pass notes=0`
- `node --test docs-astro/tests/unit/tutorial-record.test.mjs docs-astro/tests/unit/remark-doc-links.test.mjs`: `17/17` passed
- `vox-doc-pipeline --lint-only`: no hard errors
- `vox ci check-links`: `9932` internal links valid
- `vox audit docs --check-drift`: PASSED (`145` ratcheted/baselined deficits)
- `vox ci pre-push` (`fast`): passed in `41769ms` (`real 43.26s`, `< 60s`)
- `pnpm --dir docs-astro build`: `956` pages built in `2m 21s`, all internal links valid
- `pnpm --dir docs-astro exec playwright test tests/build-output/`: `41 passed, 1 skipped (26.1s)`
