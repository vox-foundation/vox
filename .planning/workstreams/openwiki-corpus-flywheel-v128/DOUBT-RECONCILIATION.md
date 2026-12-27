# Doubt Reconciliation Log (`v12.8` — `openwiki-corpus-flywheel-v128`)

## Cycle 1 — Pre-Execution 4-Lane 5-Axis Adversarial Audit (Live Code + `v12.8` Spec)

- **Lanes (fresh context, `ARTIFACT + CONTRACT` only, zero `CLAIM`):**
  1. Cross-model Codex CLI (`codex-cli 0.175.0`, `gpt-6-luna`, `--ephemeral --sandbox read-only`): `12` findings (`10` Required, `2` Consider)
  2. `security-auditor` (`199d0f04`): `11` findings (`5` Critical, `4` Required, `2` Consider)
  3. `code-reviewer` (`bc4cc159`): `15` findings (`6` Critical, `8` Required, `1` Consider)
  4. `research` (`0c44938b`): `10` findings (`4` Critical, `4` Required, `2` Consider)
- **Totals:** `48` raw findings → `22` deduplicated items (`2` Contract misread, `18` Valid + actionable, `2` Valid trade-off, `0` Noise).

| # | Class | Summary | Folded Into |
|---|---|---|---|
| 1 | Contract misread | Fixed pre-change denominators + `fixed_in_active_prose` vs `demoted_to_research` vs `consolidated_redirect` separation (`corpus-ratchet < 150` and `>= 50%` decisive NLI). | `AUDIT-01`, `NLI-04`, `TRIAGE-03` |
| 2 | Contract misread | One global `<= 3` open Draft-PR cap across `bot/doc-self-heal-*`, `bot/doc-scaffold-*`, `bot/docs-corpus-triage`, `bot/docs-lychee-triage`; no Draft PR for `bot/docs-self-heal-state`. | `AUDIT-03`, `TRIAGE-02` |
| 3 | Valid + actionable | `arch/god_object` (`> 500` non-blank LOC) blockers in `audit.rs`, `self_heal_bot.rs`, `openwiki_inplace.rs`, `openwiki_heal.rs`, plus `vox-orchestrator-mcp` `max_loc` debt and dead `demote_doc_frontmatter_to_legacy`. | Phase `723` Wave `723-A` |
| 4 | Valid + actionable | `CR-15` Job 2 blind trust of `gate_report.passed` & `patched_markdown`, floating `HEAD` checkout, missing `isDraft` check, and `0`/`1` numeric wildcard bypass in body + summary guards. | Phase `723` Wave `723-B1` |
| 5 | Valid + actionable | Unpinned `taiki-e/install-action@v2` in `setup-rust/action.yml` + floating tags in `docs-quality.yml`, `SSOT_AUTOREGEN_TOKEN` Draft-PR CI stampedes, MCP `"init"`/`"add"` unconfined paths, `lychee-triage.vox` DNS regex hardening. | Phase `723` Wave `723-B2` |
| 6 | Valid + actionable | `ClaimEntailmentJudge` trait compatibility (`judge_detailed` default method) + `JudgeFailureKind` / `JudgeRunDiagnostics` counters + two-pass multiset snapshot deltas. | Phase `723` Wave `723-B3` |
| 7 | Valid + actionable | `hasher.rs` `"nonexistent"` / `Cargo.toml` fallbacks + cross-doc `.md` circular evidence loophole + git-tracked source/contract allowlist + `vox_secrets` scrub. | Phase `724` Wave `724-A1` |
| 8 | Valid + actionable | Uncached `WalkDir + syn` & multi-KB YAML re-reads → extend `GroundTruthRegistry` `CrateSymbolIndex` with `Impl::method` + 1-hop & contract block spans. | Phase `724` Wave `724-A1` |
| 9 | Valid + actionable | System-role + nonce XML prompt fencing, unclosed-`<think>` rejection + string-aware balanced JSON scanner, paid-only 2-tier failover (no `:free` `free_floor`), `15s` cap, real `LlmResponse.usage`. | Phase `724` Wave `724-A2` |
| 10 | Valid + actionable | Keep `vox-doc-pipeline` free of `vox-search` via `VerifyRunOptions`; bounded fail-closed cache (`<= 8 MiB`, `<= 20k` entries), `--paths` exclusion fix, evidence-digest cache key, dead-claim GC, frozen cursor on outage. | Phase `725` Wave `725-A1` |
| 11 | Valid + actionable | Bounded `git show origin/bot/docs-self-heal-state` union + live-`HEAD` claim/hash match before `--write-patch-plan`. | Phase `725` Wave `725-A1` |
| 12 | Valid + actionable | Wrap MCP OpenWiki actions in `spawn_blocking`, short-circuit `repo_status` via manifest, single `PolyglotWikiSnapshot` reuse. | Phase `725` Wave `725-A2` |
| 13 | Valid + actionable | Surgical BOM/CRLF/comment-preserving YAML splice for `wiki-enroll`, `vox_kb_facets::frontmatter_yaml` in `ledger.rs`, `unverified-enrolled` initial hash, `documentation-governance.md` vs `doctest.rs` `vox:skip` alignment. | Phase `726` Wave `726-A1` |
| 14 | Valid + actionable | Fast contract-indexed (`needs_polyglot = false`) parameterized `openwiki:auto` renderers, uppercase `<prefix>` allowed, MDX `{`/`}`/`<`/`>` escaping, summarized catalog. | Phase `726` Wave `726-A2` |
| 15 | Valid + actionable | Declare `code_anchors` & facets in `docs-astro/src/content.config.ts`; ignore enrollment commit subjects in `git-dates.mjs` & `prune.rs`. | Phase `726` Wave `726-A3` |
| 16 | Valid + actionable | Unify `.generated` slugs (`consolidation.rs`, `llms_verified.rs`, `doc-slug.mjs`, `sidebar.mjs`); `remark-doc-links.mjs` `_redirects` rewrite + `gate.rs` exclusion + duplicate demotion + `<= 1,500` CF rule cap + collision test + `honesty.spec.ts` / `llms.spec.ts` fixes + `docs-deploy.yml:112` label. | Phase `727` Wave `727-A1` |
| 17 | Valid + actionable | `docs-system-ssot.md` + `docs_system_parity.rs` registration for Lane-3 `bot/docs-corpus-triage`, EOF-only `--scaffold-undocumented` (`CR-15` split, zero `kb-facet-backlog` edits). | Phase `727` Wave `727-A2` |
| 18 | Valid + actionable | Ratchet `317 -> < 150` requires real active-prose fixes (`>= 50%` `fixed_in_active_prose`), not demotion alone (`150` outside `architecture/`+`adr/`, `112` protected). | Phase `727` Wave `727-B` |
| 19 | Valid trade-off | Enroll high-confidence `#Symbol`/CLI/MCP/contract-anchored reader pages (`>= 90 / 180`, `>= 50%`, zero whole-crate `lib.rs` spam) instead of forcing weak anchors onto conceptual essays. | `ENROLL-01` |
| 20 | Valid trade-off | Push `bot/docs-self-heal-state` branch ref via `GITHUB_TOKEN` without opening a noisy nightly Draft PR; Job 1 reads back strictly via bounded `git show` + live-`HEAD` verification. | `AUDIT-03`, `BLAST-03` |
| 21 | Valid + actionable | Apply `validate_jailed_doc_path` in `lifecycle.rs::apply_lifecycle_demotions` and fix CRLF handling in frontmatter demotion. | `TRIAGE-01` |
| 22 | Valid + actionable | `docs-drift-refresh.yml` runs `vox-doc-pipeline --lint-only` before committing healed Tier-1 docs. | `AUDIT-03` |

**Cycle 1 Stop Condition:** All 48 findings reconciled and folded into Phases `723–728`. Proceeding to Phase `723` execution.

## Cycle 2 — Phase 723 Baseline Snapshot & Live Cloud Dry-Run (`52083775810`) Reconciliation

- **Immutable Baseline (`contracts/reports/docs-freshness/audit-baseline-v128-before.v1.json`):** `authored_reader_pages=179`, `active_non_archive_pages=799`, `openwiki_auto_reader_pages=2`, `code_anchors_reader_pages=5`, `baseline_deficits=0`, `ratchet_deficits=317`, `open_p0=0`, `open_p1=872`, `redirects_rule_count=34`.
- **Live Cloud Run (`https://github.com/vox-foundation/vox/actions/runs/52083775810`, `main` @ `a0f32ec8b`):**
  - **Job 1 (`161046394901`, `verify-claims-readonly`):** `success`. Live OpenRouter + Clavis confirmed (`452` cached entries, `hits: 309`, `misses: 480`, `tokens: 7707`, `25` passing 4-gate prose heal candidates synthesized to `patch-plan.v1.json`; Golden Drift v2 `89` cases, `76` human, `precision=100.0%`, `recall=74.6%`, `fp_rate=0.0%`, `promotion_eligible=true`).
  - **Job 2 (`161051436028`, `open-self-heal-draft-prs`):** Caught a real live defect in step 10 (`scripts/docs-fix-drafts.vox` iterated `std.env.args()` starting at `i = 0`, treating `argv[0]` script path as an unknown flag). Checkout, artifact downloads, build, `--sync-bot-metrics --dry-run`, and state persistence step all succeeded.
- **Action Taken (Wave 723-C):** Fixed `scripts/docs-fix-drafts.vox` (`i = 1`, skip `"--"`, added `--self-test` verified OK), wired `OpenWikiAuditSnapshot::same_semantic_content` in `docs_openwiki.rs`, and verified `clippy -D warnings`. Note: real cloud dispatch caught a defect that local Rust unit tests and future cron schedules would never have caught.
