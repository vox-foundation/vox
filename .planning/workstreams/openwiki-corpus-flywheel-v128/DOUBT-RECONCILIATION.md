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

## Cycle 3 — Phases 724–725 Fresh-Context Adversarial DDD Audit (`7736a0eb`)

- **Lane:** Fresh-context `research` auditor (`7736a0eb`) across Phases `724–725`.
- **Totals:** `17` findings (`3` Critical, `9` Required, `5` Consider) → **`16/17` fixed immediately** (all `3` Critical, all `9` Required, `4` Consider).
- **Key Fixes Applied (`fa5f3df9`, `6843c9c1`, Coordinator):**
  - #1 Symlink component `symlink_metadata` + canonical containment + `vox_bounded_fs::read_utf8_path_capped` across evidence span readers.
  - #2 Preserved prior `llm-verify-cache.v1.json` from `origin/bot/docs-self-heal-state` in `docs-self-heal.yml` Job 2 whenever `steps.restore_cache.outcome != 'success'`.
  - #3 `scan_and_stage_openwiki_heals` switched to `LlmVerifyCache::load_bounded` + live-`HEAD` `extract_doc_claims_at_head` & `verify_claim_grounded` citation verification.
  - #4 `gh auth setup-git` before `git ls-remote`/`git fetch` in both `docs-self-heal.yml` jobs (`persist-credentials: false`), `+` refspec, and `git cat-file -t == "blob"`.
  - #5 Unconditional `None` on missing uppercase container-qualified lookup (`Missing::validate`).
  - #6 Updated cached `entry.line` & `entry.doc_path` (`dirty = true`) on line-shifted cache hits.
  - #7 Froze `round_robin_cursor` past any Tier-2 doc recording a partial outage failure (`tier2_outage_seen`).
  - #8 Enforced `MAX_VERIFY_CACHE_ENTRIES` in `LlmVerifyCache::insert` and `MAX_VERIFY_CACHE_BYTES` in `save_bounded`.
  - #9 Adopted `prior.round_robin_cursor` (`adopt_cursor = true`) when merging `--verify-merge-cache`.
  - #10 Rejected leading `/` and Windows drive prefixes before `./` stripping and added `"-wal"` / `"-shm"` to prohibited evidence paths.
  - #11 Clavis-scrubbed `section.section_heading` in `openwiki_llm.rs` and moved `HEADING CONTEXT:` inside `<untrusted_prose nonce="...">`.
  - #12 Wrapped `wiki_staleness_queue`, `wiki_heal_propose`, `wiki_heal_demote`, and `wiki_heal_scan` in `tokio::task::spawn_blocking`.
  - #13 Eliminated duplicate `PolyglotWikiSnapshot` extraction in `run_canonical_wiki_sync`.
  - #14 Fixed false-positive `TruncatedReasoning` when valid JSON rationale mentions `<think`.
  - #16 Aligned `openwiki_fast_manifest_status` `stale = !stale_regions.is_empty()` so human prose edits outside `openwiki:auto` fences do not mark pages stale.
- **Verification:** `vox-graph-reader` `99/99`, `vox-doc-pipeline` `255/255`, `vox-orchestrator-mcp` `17/17`, `ci_workflow_contract` `36/36`, `run_body` `49/49`, `vox-cli-research` `55/55`, `clippy --tests -D warnings` `0`, `vox ci crate-edges` OK, `vox ci secret-env-guard` OK.

## Cycle 4 — Phases 726–727 Fresh-Context Adversarial DDD Audit (`adc05fa9`)

- **Lane:** Fresh-context `research` auditor (`adc05fa9`) across Phases `726–727`.
- **Totals:** `9` findings (`1` Critical, `6` Required, `2` Consider) → **`9/9` fixed and verified**.

| # | Severity | Finding & Fix |
|---|---|---|
| 1 | Critical | Fail-open `--min-age-days` gate in `lifecycle.rs` & `prune.rs`: added `try_get_substantive_git_dates` stripping `GIT_*`, `-c core.quotePath=false`, non-substantive fallback timestamps, and `Result` return; `triage_corpus_lifecycle_inner` fails closed to `KeepActive` when git history is missing. |
| 2 | Required | `CR-15` `scaffold_cli.rs` hardening: allowlisted `(surface, doc_path)` pairs (`("cli", CLI_HUB)` / `("mcp", MCP_HUB)`), filtered MCP `status != "active"`, cross-checked appended rows vs registries, preserved CRLF, appended idempotently into existing H2 tables, and emitted schema-versioned JSONL on `--format jsonl`. |
| 3 | Required | `wiki_enroll.rs`: guarded `root.join(base).is_dir()` with `is_permitted_evidence_rel_path` and stripped empty `code_anchors:` header blocks instead of emitting YAML `code_anchors: null`. |
| 4 | Required | `advisory_runner.rs`: normalized `./` prefixes via `normalize_doc_path_str` across `cached_docs`, `live_doc_keys`, and dead-claim GC `retain`. |
| 5 | Required | Flywheel telemetry (`ledger.rs`, `repo_catalog_tools.rs`, `OpenWikiHealStudio.tsx`, `docReaderHelpers.ts`): introduced `AnchorSource::Fallback` (`30` synthetic anchors excluded from enrollment %), included `.mdx` + `status == "current"` + `CodeFenceTracker` in region coverage %, added live fallbacks for `blast_radius_tier0_count` & `scaffold_candidate_count`, and surfaced `open_draft_pr_count` in GUI. |
| 6 | Required | Symlink path-jail & bounded reads: added `jailed_canon` + `read_utf8_path_capped` in `contract_renderers.rs` and canonical root + component checks in `openwiki_polyglot.rs::extract_polyglot_wiki_snapshot_for_paths` (with Unix symlink tests). |
| 7 | Required | `docs-drift-refresh.yml`: hoisted `count_global_bot_draft_prs()` above Lane 1 and gated Lane 1's fallback `--draft` PR with the global `< 3` cap. |
| 8 | Consider | `ledger.rs::seed_unverified_enrolled_anchors_in_ledger`: creates a fresh ledger / `PageLedgerRecord` (`DocState::Drifting`, `UNVERIFIED_ENROLLED_HASH`) when a newly enrolled doc is absent from `ledger.v1.json`. |
| 9 | Consider | Case-insensitive `.generated.md`/`.generated.mdx` exclusions across `consolidation.rs`, `lifecycle.rs`, `scaffold_cli.rs`, and `docs-drift-refresh.yml`. |

- **Verification:** `clippy --tests -D warnings` (`vox-doc-pipeline`, `vox-cli-ci`, `vox-cli-research`, `vox-orchestrator-mcp`, `vox-cli`), `vox-doc-pipeline --lib`, `vox-cli-research --lib audit`, `vox-orchestrator-mcp --lib`, `ci_workflow_contract`, `static_contracts`, `typecheck`, Vitest (`53/53`), `tutorial-verify.vox` (`7/7`), `tutorial-record.test.mjs` + `remark-doc-links.test.mjs` (`17/17`), `--lint-only`, `check-links` (`9932`), `--check-drift`, `pre-push` (`41.8s`), `docs-astro build` (`956` pages).

## Cycle 5 — Phase 728 Final 3-Lane Adversarial Audit (`code-reviewer` + `security-auditor` + `codex exec`)

- **Lanes (fresh context, read-only over `origin/main..HEAD`):**
  1. `code-reviewer` (`1774cb7c`, `Gemini Neon High`): `4` Critical, `6` Required, `5` Consider
  2. `security-auditor` (`e7cd2f3a`, `Gemini Neon High`): `1` Critical, `7` Required, `3` Consider (`threats_open: 11 -> 0`)
  3. `codex exec` (`task-3075`, `gpt-6-luna`, `--ephemeral --sandbox read-only`): `1` Required (cross-workflow Draft PR cap race), `1` Consider (`origin/main` drift note on `release-binaries/gui.yml`, not from branch diff)
- **Execution:** Fixed via 4 disjoint parallel workers (`5A` `719b6763`, `5B` `2b5119c6`, `5C` `a78c4976`, `5D` `b25ce12d`) covering `T-01..T-11`, `CR-#1..#15`, and `Codex-#1`:
  - `T-01` (`repo_catalog_tools.rs`): forced `read_only = true` for external/read-only catalog repos + `.git` requirement on `action: "add"`.
  - `T-02` / `CR-#1` / `CR-#7` (`hasher.rs`): `is_safe_jailed_anchor_rel_path`, `::` identifier regex, sorted single-read `WalkDir`, bounded reads, missing bare-extension fail-closed.
  - `T-03` (`llm_verifier.rs`, `evidence_numbers.rs`): `is_permitted_evidence_rel_path` enforced in both `load_evidence_spans_jailed` and `resolve_jailed_repo_file`.
  - `CR-#3` (`openwiki_polyglot.rs`): canonical jail + symlink rejection in `openwiki_fast_manifest_status`.
  - `CR-#4` (`repo_catalog_tools.rs`): non-following `file_type()` walk in `count_reader_auto_regions_pct` (prevents symlink cycles) + `"status_mode": "manifest_cache"` (`CR-#13`).
  - `T-04` / `CR-#14` (`self_heal_pr.rs`): prefix-component `symlink_metadata` check catching dangling leaf & intermediate dir symlinks.
  - `T-05` / `CR-#2` (`scaffold_cli.rs`, `self_heal_patch_plan.rs`): bounded `read_utf8_path_capped` plan loads + strict line-by-line table allowlist rejecting prose/HTML/links.
  - `T-06` (`llm_verifier.rs`): closed `<think>` stripping and unclosed `<think>` fail-closed rejection in `parse_rewrite_reply`.
  - `T-07` / `T-09` / `T-11` / `Codex-#1` / `CR-#5` / `CR-#12` (workflows + `lychee-triage.vox` + `openwiki_llm.rs` + `remark-doc-links.mjs`): shared job-level `openwiki-bot-draft-pr-writer` concurrency serialization (`cancel-in-progress: false`), Lane 1 cap check before push, `ref: ${{ github.sha }}`, Job 2 `bot-metrics.v1.json` hydration, `ledger.v1.json` `head_commit` ancestor check for `--verify-since-commit`, clamped dispatch budgets, `docs-quality.yml` top-level `contents: read` + pinned `markdownlint-cli2@0.25.0` + env-routed `${{ ... }}`, CSPRNG `vox_crypto` nonce, anchored `.lycheeignore` regexes + `sanitize_triage_date` + control-char JSON escaping, `remark-doc-links.mjs` `mounted_from` + `realpathSync` confinement.
  - `T-08` (`wiki_enroll.rs`, `advisory_runner.rs`, `tier1_heal.rs`, `git_helpers.rs`, `blast_radius.rs`): non-following `WalkDir` + `read_utf8_path_capped` + `validate_jailed_doc_path`.
  - `CR-#6` (`arch/god_object`): split `advisory_runner.rs` (`387`) / `verify_grounded.rs` (`380`), `tier2_gates.rs` (`336`) / `evidence_numbers.rs` (`219`), `self_heal_staging.rs` (`384`) / `self_heal_patch_plan.rs` (`217`); compacted `region_renderers.rs` (`351`), `contract_renderers.rs` (`381`); `scaffold_cli.rs` (`396`).
  - `CR-#8` / `CR-#9` / `CR-#11`: same-doc cache hit guard, live-`HEAD` shared cache lookup in `self_heal_staging.rs`, non-outage malformed-claim cursor advance, reused `consolidation::starlight_doc_slug`.
- **Security Outcome:** `phases/728/728-SECURITY.md` (`threats_open: 0`).
