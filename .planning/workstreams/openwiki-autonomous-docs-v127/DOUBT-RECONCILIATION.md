# Doubt-Driven Development Reconciliation — Vox v12.7 (`openwiki-autonomous-docs-v127`)

**Date:** 2026-12-25
**Reviewer (Cycle 1, single-model fresh context):** `research` subagent (`c68b9cf0-8f29-4a04-bcc3-56d45b5f71cf`) — adversarial prompt only, zero `CLAIM` or author reasoning supplied.
**Cross-model status:** Pending explicit user choice (`Codex CLI`, `Gemini CLI`, `manual`, or `skip`) per `doubt-driven-development/SKILL.md` Step 3.1.
**Protocol:** `CLAIM` → `EXTRACT` → adversarial `DOUBT` → `RECONCILE` → `STOP` (`<= 3` cycles/unit).

## Cycle 1 — Milestone `v12.7` Spec (`REQUIREMENTS.md` + `ROADMAP.md`)

**Withheld CLAIM:** The initial `v12.7` spec completely resolves all root causes keeping Vox's OpenWiki system and `voxlang.org` synchronization inert, with zero new workspace crate edges, safe CI security boundaries, conflict-free redeploys, and non-destructive docs organization.

### Findings & Reconciliation (12/12 Processed)

Precedence: `Contract misread > Valid + actionable > Valid trade-off > Noise`.

| # | Area | Finding Summary | Verified | Classification | Action Taken |
|---|------|----------------|----------|----------------|--------------|
| 1 | `ORG-02` | `status: "legacy"` has `internals: false` in `docs-astro/src/utils/page-status.mjs:23-32` (pinned by `page-status.test.mjs:37-44`); only `research` and `roadmap` move pages into `Internals`. | Yes (read `page-status.mjs`) | **Valid + actionable** | Changed `ORG-02` & Phase 720/722 to demote dated plans/spikes/superseded docs to `status: "research"` (`internals: true`) and explicitly preserve `page-status.mjs` / `page-status.test.mjs`. |
| 2 | `HEAL-01/02` | `audit.rs:1105` & `repo_catalog_tools.rs:867` pass `evidence_spans: &[]`; `audit.rs:1142` strips `:Lstart-Lend` on retired-symbol fixes; both swallow `.await.is_ok()`; `audit_claim_judge.rs` blocks Tokio threads with `std::thread::scope` + unconditional OpenRouter fallback. | Yes (source-cited) | **Valid + actionable** | Added real on-disk `EvidenceSpan` loading, citation preservation, error propagation, Clavis availability check before egress, and async-safe MCP invocation to `HEAL-01/02`. |
| 3 | `HEAL-04` | `llm-verify-cache.v1.json` has `28 verified` (self-citing), `44 uncertain`, `0 drifted`; purging self-citations starves `wiki_heal_scan` / `--self-heal-plan` unless real `--verify-llm` verdicts are generated and persisted. | Yes | **Valid + actionable** | Expanded `HEAL-04` and `CI-02` to persist refreshed non-self-citing `--verify-llm` verdicts (including `Drifted` entries). |
| 4 | `HEAL-03` | `synthesize_grounded_prose_patch` (`openwiki_heal.rs:1122`) calls `plan_or_update_draft_pr` on `BotMetricsLedger::default()`; `scripts/docs-fix-drafts.vox` already exists; `wiki-sync --auto-apply` (`run_body.rs:206-225`) bypasses human review; `head:bot/doc` cap collides with `bot/docs-drift-refresh`. | Yes | **Valid + actionable** | Added `&mut BotMetricsLedger` refactor, `--open-draft-prs` flag + `scripts/docs-fix-drafts.vox` update, `--auto-apply` approval gating, and narrowing cap query to `head:bot/doc-self-heal-`. |
| 5 | `WIKI-01/02/03` | `openwiki_build` writes standalone `docs/src/openwiki/` (`status: "current"`, non-`.generated.md`), NOT in-place regions inside canonical `docs/src/`; `resolve_blast_radius_with_snapshot` hardcodes `git diff --name-only HEAD` and re-parses `AnchorIndex::build`; `run_body.rs:329` swallows errors. | Yes | **Valid + actionable** | Scoped `WIKI-01` to a dedicated in-place `openwiki:auto` region syncer for canonical `docs/src/` pages (no duplicate `docs/src/openwiki/` files) and updated `WIKI-03` to fix `resolve_blast_radius_with_snapshot`, snapshot reuse, error propagation, and `[path:Lstart-Lend]` bracket citations + duplicate-match bug. |
| 6 | `WIKI-04` | `ssot_regen_parity` (`ssot_drift.rs:76-152`) checks literal `regen([...])` argvs; dynamic `--since-commit <sha>` inside `scripts/ssot-regen.vox` breaks parity. | Yes | **Valid + actionable** | Split parameterless in-place fence sync (`ssot-drift` + `scripts/ssot-regen.vox`) from dynamic `--since-commit <sha>` healing (scheduled `docs-drift-refresh.yml`). |
| 7 | `ORG-03` | `corpus-ratchet.v1.json` has **775** deficits on `origin/main` (not `872`); `is_autofix_eligible_path` skips `299` (`adr/` + dated); `README.md`'s 3 deficits aren't exact retired-crate renames. | Yes (`jq '.deficits \| length'` = `775`) | **Valid + actionable** | Updated count to `775` and scoped `ORG-03` to cover `--heal-retired --apply` + direct `README.md` fixes + `adr/`/dated triage. |
| 8 | `ORG-01` | `prune-report.v1.json` naive clustering mixes unrelated docs & `archive/`; `consolidation.rs` skips target existence checks and `/archive/*` loop checks; `docs/src/architecture/` has **505** `.md`/`.mdx` files (`477` top-level). | Yes (read `consolidation.rs`) | **Valid + actionable** | Added `archive/` filtering, false-positive guard, disk-target existence check, `/archive/*` loop guard, and corrected count (`505`). |
| 9 | `ORG-04` | `vox-orchestrator-d` **already** spawns startup KB reindexing (`daemon_steps/run.rs:182-198`, lacking `.vox/worktree-setup.marker` guard and reading `VOX_DISABLE_AUTO_KB_REINDEX` directly); lacks direct `vox-search`/`vox-git` deps; enforces strict `DAEMON_STEPS` unit tests. | Yes (read `daemon_steps/run.rs`) | **Valid + actionable** | Reframed `ORG-04` to harden the existing startup loop + add debounced `HEAD`-change/staleness refresh via `vox-orchestrator-mcp` preserving all `DAEMON_STEPS` tests. |
| 10 | `CI-01` | Watch `ledger.v1.json` (`7.1 MB`) specifically, not `docs-freshness/**`; keep `docs-freshness.mjs` & `llms.spec.ts:104-166` aligned; fix `docs-freshness.mjs`'s false `verified` fallback; add `persist-credentials: false` to `docs-self-heal.yml`; document `SSOT_AUTOREGEN_TOKEN` vs `GITHUB_TOKEN` push behavior. | Yes | **Valid + actionable** | Folded all 5 details into `CI-01` and `CI-02`. |
| 11 | `CI-02` / `ORG-02` | `ci_workflow_contract.rs` also locks `docs_drift_refresh_opens_draft_pr_only`; `docs-system-ssot.md:151` prose calls `docs-self-heal.yml` read-only; `llms.spec.ts:172-180` fails if `llms.txt`-linked pages become `internals`/`noindex`. | Yes | **Valid + actionable** | Added `docs_drift_refresh_opens_draft_pr_only`, `docs-system-ssot.md:151`, and `llms.txt` demotion guard. |
| 12 | `ROADMAP` / `HEAL-04` | Phase 721 shouldn't hard-block `CI-01/03/04` on human sign-off in Phase 718; `vox-orchestrator-mcp` has pre-existing `max_loc` debt (`140,839` vs `40_000`); `is_auto_paused()` returns `false` while `accepted + rejected < 5` (cold-start trade-off); `fetch-depth: 0` is already set in both scheduled workflows. | Yes | **Valid + actionable / Valid trade-off** | Decoupled Phase 721 (`CI-01/03/04`) from Phase 718 (only live `CI-02` waits on `718`), noted `max_loc` debt in `HEAL-01`/`DDD-03`, documented `is_auto_paused()` `< 5` cold-start trade-off in `HEAL-04`, and dropped shallow-clone hypothesis from Phase 719. |

## Cycle 2 — Cross-Model Spec Review (OpenAI Codex CLI `gpt-6-luna`, `--sandbox read-only --ephemeral`)

**Output file:** `scratch/doubt-spec-codex-out.md` (17 findings, `43,791` tokens, zero `CLAIM` or Cycle 1 notes supplied).

| # | Area | Finding | Classification | Action Taken |
|---|------|---------|----------------|--------------|
| C1 | `CI-02` | Clavis credential bridge from GitHub Actions secrets to `vox_secrets` unspecified | **Valid + actionable** | Specified `VOX_SECRETS_BACKEND=env_only` with repo Actions secrets passed into the workflow step env and resolved solely via `vox_secrets` + `vox_actor_runtime::llm`. |
| C2 | `HEAL-01` | Trait/impl ownership direction ambiguous (`vox-doc-pipeline` vs `vox-orchestrator-mcp` vs `vox-cli-research`) | **Contract misread / clarification** | Explicitly documented pure traits in `vox-doc-pipeline`, concrete impls in `vox-orchestrator-mcp` (cycle-free; `vox-cli-research` depends on `vox-orchestrator-mcp`). |
| C3 | `HEAL-04`/`CI-01` | Concurrent writers to `bot-metrics.v1.json` | **Valid + actionable** | Designated `docs-self-heal.yml` as the single writer of `bot-metrics.v1.json`. |
| C4 | `HEAL-03`/`CI-02` | Racy 3-PR cap across two separate workflows | **Valid + actionable** | Designated `docs-self-heal.yml` as the single Draft-PR writer under one concurrency group; `docs-drift-refresh.yml` manages only `bot/docs-drift-refresh`. |
| C5 | `HEAL-02` | `EvidenceSpan` mapping, repo-jail, and fail-closed rules unspecified | **Valid + actionable** | Added exact `[rel:Lstart-Lend]` path-jail + bounds check + self-citation rejection + fail-closed contract. |
| C6 | `HEAL-02` | Unsafe caller-supplied `line_end` in `repo_catalog_tools.rs:720` and fragile diff heuristic | **Valid + actionable** | Added `1 <= line_start <= line_end <= orig_lines.len()` bounds check and derive `SectionRewriteTarget` directly from enclosing `ProseSectionSlice`. |
| C7 | `BENCH-02` | Stamp not bound to reviewed case content | **Valid + actionable** | Added `case_sha256` over `(doc_path, stale_line, fixed_line, label)` so edits invalidate stamps. |
| C8 | `CI-01` | Missing-entry fallback & `llms.spec.ts` honesty contract | **Valid + actionable** | Explicitly required missing ledger entries to return `state: 'unanchored'` with a unit test. |
| C9 | `CI-02` | Token deploy trigger on `docs-self-heal.yml` | **Valid + actionable** | Clarified Draft PRs merge by human → normal `push: main` triggers `docs-deploy.yml`. |
| C10 | `WIKI-01/02` | Deletion & malformed-marker contract for `openwiki:auto` regions | **Valid + actionable** | Added fail-loud on duplicate/unclosed/mismatched tags + full inner replacement removing stale items cleanly. |
| C11 | `WIKI-03` | First-run, empty, unreachable/force-pushed SHA handling | **Valid + actionable** | Added `git cat-file -e` validation, empty-range no-op, and explicit warning/skip fallback unless `--strict`. |
| C12 | `ORG-02` | Protected `llms.txt` links vs demotion | **Valid + actionable** | Clarified `status: "research"` keeps URLs reachable (`noindex` + `Internals`) and direct `llms.txt` hits are reported for manual review. |
| C13 | `ORG-03` | Ratchet burn-down could hide unresolved deficits behind exclusions | **Valid + actionable** | Required before/after per-category reporting distinguishing fixed vs. demoted/excluded deficits. |
| C14 | `ORG-04` | Daemon HEAD-change refresh bounds undefined | **Valid + actionable** | Specified single-slot coalesced worker (`cap = 1`, `2s` debounce, backoff `<= 5m`, shutdown cancellation). |
| C15 | `ORG-01` | Duplicate canonical-selection rule unspecified | **Valid + actionable** | Added explicit ranking rule (`.generated.md` > `*-ssot*.md` > active `current` > shorter path) + high-similarity threshold. |
| C16 | `DDD-02/03` | Temp-repo test cannot prove real GitHub PRs/concurrency | **Valid + actionable** | Split deterministic local mutation proof from live GitHub workflow receipts. |
| C17 | `ROADMAP` | Phase 722 omitted deps on 717/719/720; Phase 721 text polluted `dep_phases` | **Valid + actionable** | Fixed both `Depends on:` lines in `ROADMAP.md`. |

**Cycle 2 Stop Condition:** Spec fully hardened across both single-model fresh-context review (12 findings) and cross-model Codex review (17 findings). Proceeding to autonomous Phase 717–722 execution (`Carbon` planning → `Neon`/`Helium` execution).

## Cycle 3 — Phase 717 Implementation Diff Review (`research` subagent `099cbfae-e90a-4a27-a4cc-8664e96a2c82`)

- **13 findings raised;** #3–#13 fixed & regression-tested (`vox-doc-pipeline`, `vox-db`, `vox-search`, `vox-orchestrator-mcp`, `vox-cli-research`, `vox-cli` all green, `0` new deps, `0` `layers.toml` edits).
- **#1 (`- Grounded heal note:` fallback in `wiki_heal_propose` / `promotion.rs`):** Classified as **Valid trade-off** for backward compatibility with existing `mcp_wiki_heal_propose_list_apply_demote_and_reject_cycle`; neither `--self-heal-plan` nor `wiki_heal_scan` can hit it.
- **#2 (`docs-drift-refresh.yml` `head:bot/doc-self-heal-` early-exit gate):** Scheduled explicitly for **Phase 721** alongside `ci_workflow_contract.rs` update.
- **#7 note (`apply_staged_heal_proposal` direct-apply on `pending`):** Backward compatibility retained for existing direct-apply tests (`v91_self_healing_openwiki_e2e_proof`, `mcp_wiki_heal_propose_list_apply_demote_and_reject_cycle`); `wiki-sync --auto-apply` enforces `status == "approved"` on both DB & IPC paths and `wiki_heal_approve` rejects non-`pending` rows.


## Cycle 4 — Phase 719 Implementation Doubt Review (`WIKI-01..04`)

- **Reviewer:** Fresh-context `research` subagent `258d4d90-384a-4909-888c-ed0c2095f3cf` (`ARTIFACT + CONTRACT` only, withheld `CLAIM`).
- **Cross-model:** Skipped for intermediate autonomous phase cycle (final Codex CLI cross-model review runs in Phase 722).
- **Findings (`12` total):**
  1. `high` — Silent warning drop on skipped `--since-commit` / non-JSON `--heal` -> **Valid + actionable (FIXED)** (`eprintln!` warning + surfaced `warnings` in `CanonicalWikiSyncReport`).
  2. `high` — Wrong-symbol fallback / citation-before-symbol / prose English-word match in `disambiguate_symbol_span` -> **Valid + actionable (FIXED)** (strict backtick/exact label match returning `None` on miss + bounded neighbor windows).
  3. `high` — Duplicate short-name overwrites in `AnchorIndex::from_snapshot` -> **Valid + actionable (FIXED)** (ambiguity tracking via `Option<(usize, usize)>`).
  4. `high` — Unfiltered `AnchorIndex` & bare basename blast radius across `docs/` -> **Valid + actionable (FIXED)** (`AnchorIndex::from_snapshot_filtered`, ambiguous basename skip, pruned single walk).
  5. `high` — `{/* ... */}` accepted in `.md` & inline markers ignored -> **Valid + actionable (FIXED)** (`parse_marker_line` rejects JSX in `.md` and inline/prefixed markers with `rel_path:line`).
  6. `high` — `merge_openwiki_auto_regions` lacked `CodeFenceTracker` / cross-delimiter & whitespace checks -> **Valid + actionable (FIXED)**.
  7. `medium` — `workspace-layer-summary` dropped `test-only` crates from row arithmetic -> **Valid + actionable (FIXED)** (added `Test / Other` column; re-synced `where-things-live.md`).
  8. `medium` — `CodeFenceTracker` ignored blockquote depth -> **Valid + actionable (FIXED)** (`blockquote_depth` stored on `ActiveFence`).
  9. `medium` — Canonical `CiCmd::WikiSync` ignored `--json` -> **Valid + actionable (FIXED)** (`CanonicalWikiSyncReport` serialized cleanly).
  10. `medium` — `heal_tier1_deterministic_with_range` parsed before SHA check, aborted on dry-run, over-reported `updated_pages` -> **Valid + actionable (FIXED)**.
  11. `medium` — Anchor mutation ran before `openwiki:auto` syntax preflight -> **Valid + actionable (FIXED)** (marker preflight runs first).
  12. `low` — `file-symbols:` normalization, CRLF preservation, colon link-label rewrite, `-c core.quotePath=false` -> **Valid + actionable (FIXED)**; multi-line `regen([...])` and `openwiki-engine-anchors` end-line estimator -> **Valid trade-off (deferred)**; `.mdx` staging in `docs-drift-refresh.yml` -> **Covered in Phase 721 Task 3**.
- **Stop condition:** All `12` findings reconciled; `227/227` `vox-doc-pipeline`, `canonical_wiki_sync_runs_hubs`, `wiki_sync_stage_auto_heals`, `clippy -D warnings`, `vox ci wiki-sync`, `vox ci wiki-sync --json`, and `CI=1 vox ci ssot-drift` exit `0`.


## Cycle 5 — Phase 720 Implementation Doubt Review (`ORG-01..04`)

- **Reviewer:** Fresh-context `research` subagent `74f9d919-8374-4345-aa41-68d5aaf400f4` (`ARTIFACT + CONTRACT` only, withheld `CLAIM`).
- **Cross-model:** Skipped for intermediate autonomous phase cycle (final Codex CLI cross-model review runs in Phase 722).
- **Findings (`16` total — all `16` Valid + actionable, all FIXED & re-verified):**
  1. `high` — Redirect stubs tied with non-current docs at tier `3` and `canon_doc` tied with `-ssot` aliases -> **FIXED** (`canonical_rank_detailed` tiers `0..4`).
  2. `high` — Cloudflare Pages serves static HTML before `_redirects` -> **FIXED** (`setup-content.mjs` omits managed `_redirects` source routes from Starlight mirror; `cli.md:104` link updated).
  3. `medium` — Wildcard cycle/chain gaps, slug divergence, unclosed managed block -> **FIXED** (shared `starlight_doc_slug`, wildcard cycle traversal, `validate_managed_redirects_markers`).
  4. `high` — `RE_ADR_SUPERSEDED_BODY` falsely demoted `ADR 037` -> **FIXED** (anchored header regex + `037-tauri-convergence.md` restored to `current`).
  5. `high` — `^adr-\d+-` falsely demoted Accepted ADRs `adr-042`/`adr-043` -> **FIXED** (removed from `RE_ARCH_HISTORICAL_STEM` + both restored to `current`).
  6. `high` — `demote_to_research_markdown` missed `training_rationale` & broke frontmatter-less files -> **FIXED**.
  7. `high` — Manual `-ssot` demotions, `AlreadyNonCurrent` hiding protected stale pages, `layers.toml` bare filenames -> **FIXED** (`RE_TRUE_SSOT_STEM`, bare filename scan, protection check before `AlreadyNonCurrent`, `cross-platform-guarantees-audit-and-enforcement-2026-06-15.md` restored, `model-orchestration-ssot-audit-2026.md` rationale fixed).
  8. `medium` — `HashSet` collapse & duplicate fingerprint in `corpus-ratchet.v1.json` + frontmatter parser split -> **FIXED** (one-for-one count consumption + dedup + `extractor::is_non_prescriptive_document`).
  9. `high` — False `--heal-retired` rewrites in `where-things-live.md`, `how-to-train-mens-macos-metal.md`, `codex-http-api.md`, `crate-hardening-matrix.md`, `workflow-enumeration.md`, `external-app-bootstrap.md`, `build-profiles.md` -> **FIXED** (prose restored/corrected + negative/planned framing filter in `plan_retired_symbol_fixes`).
  10. `high` — Concatenated JSON on `--ratchet-report --format json`, wrong triage ordering, `only_pr_or_dod` omission -> **FIXED** (tested via `run_docs_audit_with_writer`).
  11. `medium` — `--consolidate-duplicates` doc comment mismatch -> **FIXED**.
  12. `high` — Missing `!isolated` guard in `ensure_kb_indexed_for_repo` & `UnstampedSecondaryWorktree` sharing `data_dir()/kb/` -> **FIXED**.
  13. `high` — Staleness-queue dead work / discarded count -> **FIXED** (`tracing::info!` + skip walk when `HEAD` unchanged).
  14. `medium` — `302s` retry wait, `read_head()` outside `select!`, no shutdown drain -> **FIXED** (`skip_debounce`, `select!`, `KbAutoRefreshHandle::shutdown`, `KbRefreshCancelOnDrop`).
  15. `medium` — Memory-DB fallback & missing `SearchIndex` spawning poller + unconditional `ensure_global_library_indexed` -> **FIXED** (`global_library_stamp` + `db_is_memory_fallback`/`is_stdio_oneshot` guards).
  16. `low` — Submodule `.git` file misclassified as worktree -> **FIXED** (`gitdir:` `/worktrees/` check).
- **Stop condition:** All `16` findings fixed & verified (`corpus-ratchet.v1.json` `775 -> 317` unique, `baseline.v1.json == 0`, `setup-content.test.mjs` `5/5`, `page-status.test.mjs` `7/7`, all Rust unit/clippy checks exit `0`, `check-links` `9618` OK, `vox-arch-check` exit `0`).


## Cycle 6 — Phase 721 Implementation Doubt Review (`CI-01..04`)

- **Reviewer:** Fresh-context `research` subagent `3f46398c-c934-4af8-91dd-d64c098abc35` (`ARTIFACT + CONTRACT` only, withheld `CLAIM`).
- **Cross-model:** Skipped for intermediate autonomous phase cycle (final Codex CLI cross-model offer runs in Phase 722).
- **Findings (`12` total — all `12` reconciled & fixed):**
  1. `high` — Unauthenticated `git push origin` in `docs-self-heal.yml` Job 2 aborting before cache/metrics persistence -> **FIXED** (`gh auth setup-git` + `!cancelled()` persistence step).
  2. `high` — Failed/secretless judge caching permanent `Uncertain` entries -> **FIXED** (skip caching fallback `Uncertain` + retry `"no NLI judge"` / `"entailment judge gave no usable verdict"`).
  3. `high` — Squash-merged branch-local `PREV_LEDGER_HEAD` silently skipping `--since-commit` anchor heal -> **FIXED** (`cat-file -e` + `merge-base --is-ancestor` fallback to `git log -1 --format=%H -- contracts/reports/docs-freshness/ledger.v1.json`).
  4. `medium` — Daily no-op Draft PR churn from `cache_hits` rewriting `llm-verify-cache.v1.json` -> **FIXED** (`LlmVerifyCache::insert -> bool` + `dirty: bool` write guard).
  5. `medium` — `--verify-max-tokens 0` unbounded spend & GHA falsy-`0` `||` coercion -> **FIXED** (unconditional `max_tokens_per_run` check + `case ... in ''|null)` defaulting).
  6. `medium` — Fragile `git status --porcelain` parsing & `-e` skipping deleted `docs/src/` files -> **FIXED** (`-c core.quotepath=false -z` + `git add -A -- "$candidate"`).
  7. `medium` — `|| git push --force` & token-in-URL argv -> **FIXED** (strict `--force-with-lease` + `gh auth setup-git`).
  8. `medium` — `sidebar.mjs` `.mdx -> .md` fallback, `setup-content.mjs` wildcard ordering bug, missing `SUMMARY.md`/case-insensitive checks & unit tests -> **FIXED**.
  9. `medium` — `ci_workflow_contract.rs` blind spots -> **FIXED** (asserted absent PR/push triggers, scoped `gh pr merge`, Job 2 `env_only`, artifact upload/download, zero `--force`/URL-token).
  10. `low` — Lychee omitted `docs/src/**/*.mdx` -> **FIXED** (kept `--accept "200..=299,429"` to avoid transient 429 churn).
  11. `low` — Stale header comment in `scripts/docs-fix-drafts.vox:11-12` -> **FIXED** (`openwiki-self-healing-docs-ssot-2026.md:170` scheduled for full Phase 722 Task 3 reconciliation).
  12. `low` — `docs-freshness.mjs` missing optional `docs-astro/` prefix strip -> **FIXED**.
- **Stop condition:** All `12` findings reconciled; `self_heal_bot` `13/13`, `llm_verifier` `8/8`, `ci_workflow_contract` `35/35`, `workflow_policy_guard` `9/9`, `clippy -D warnings` clean, `docs-freshness.test.mjs` `6/6`, `setup-content.test.mjs` `5/5`, `workflow-paths.test.mjs` `10/10`, `workflow-concurrency-guard --strict`, `cache-key-lint`, `secret-env-guard`, `vox-parse-check scripts/docs-fix-drafts.vox` all exit `0`.


## Cycle 7 — Phase 722 Final Doubt Review (`DDD-01..04`, Units A/B/C)

- **Reviewer:** Fresh-context `research` subagent `a4cb44d4-7e35-45fd-bfb4-70745a9a14a8` (`ARTIFACT + CONTRACT` only, withheld `CLAIM`).
- **Cross-model:** Per `doubt-driven-development/SKILL.md` Step 3.2, final external `codex exec --sandbox read-only` cross-model confirmation command is presented to the user at closeout so each external CLI invocation remains explicitly authorized.
- **Findings (`9` total — all `9` reconciled & fixed):**
  1. `high` — `v127-openwiki-autonomous-closed-loop-proof.v1.json` stale `head_commit` & stitched `707+2` `vox-cli-research` result -> **FIXED** (renamed to `base_commit_before_phase_722`, ran real full `vox-cli-research --lib` `709/709` exit `0`).
  2. `high` — `v127_openwiki_autonomous_closed_loop_proof.rs` unasserted `wiremock` mocks & private `auto_apply_approved_heal_proposals` seam -> **FIXED** (`.expect(1)` + `received_requests() == 3` + explicit `pending`/`approved` queue & on-disk unchanged assertions + documented private helper visibility).
  3. `high` — `openwiki-self-healing-docs-ssot-2026.md:183` overstated post-patch entailment check -> **FIXED** (accurately states `Drifted`-only rejection matching `openwiki_heal.rs:2627-2642`).
  4. `medium` — Retired `docs/wiki/` labels remaining in `MemoryView.tsx:762,1264` -> **FIXED** (`MemoryView.test.tsx` `17/17` pass).
  5. `medium` — `OpenWikiDiffPane`/`OpenWikiHealStudio` Approve/Apply status gating, stale `lastOutcomeMsg`, `listRes` error & overwrite -> **FIXED** (`DocReader` Vitest `12/12` pass).
  6. `medium` — `page-index.mjs` fragile `dirname(dirname(docsSrc))` path, missing `SUMMARY.md` exclusion & test -> **FIXED** (`options.repoRoot ?? DEFAULT_REPO_ROOT`, `SUMMARY.md` skip, `docs-freshness.test.mjs` `7/7`).
  7. `medium` — `audit.rs:3656` hardcoded `76` -> **FIXED** (compares `before_metrics.human_reviewed == metrics.human_reviewed`).
  8. `low` — SSOT redirect-omission inventory omitted `page-index.mjs` -> **FIXED** (added to both SSOTs).
  9. `low` — Missing negative post-heal `kb_search` assertion -> **FIXED** (`"\"30 seconds\""` and `"\"vox-pm\""` absent from `ssot_rel` matches & on-disk prose).
- **Stop condition:** All `9` findings fixed & verified (`vox-cli-research --lib` `709/709`, `v127_openwiki_autonomous_closed_loop_proof` `1/1`, `DocReader` `12/12`, `MemoryView` `17/17`, `tsc --noEmit` exit `0`, `docs-freshness.test.mjs` `7/7`, `vox-doc-pipeline --lint-only` OK, `doctest-md --strict` `1231` files OK, proof JSON `jq -e` valid).

## Cycle 8 — Final `/gsd-code-review --fix`, Codex CLI Cross-Model & Retroactive-STRIDE Reconciliation

- **Reviewers:** 3 parallel fresh-context `code-reviewer` lanes (`65` non-doc files, `8cd57a0d2..HEAD`), `security-auditor` (retroactive-STRIDE, ASVS L1, `block_on: high`), and authorized read-only Codex CLI (`codex-cli 0.175.0`, `gpt-6-luna`, unanchored `ARTIFACT + CONTRACT` stdin prompt).
- **Artifacts:** `722-REVIEW.md` (`c457259de`, `18` Critical [`16` actionable + `2` pre-existing crypto], `25` Warning, `11` Info), `722-REVIEW-FIX.md`, `722-SECURITY.md` (`threats_open: 0`, `status: verified`).
- **Disposition:**
  - `T-722-02`, `T-722-14` (`high` blocking) + `CR-01`..`CR-14`, `CR-16`..`CR-18` + `WR-01`..`WR-03`, `WR-13`, `WR-14`, `WR-17`, `WR-19`, `WR-22`..`WR-25` (incl. Codex `WR-25`: `openwiki_heal.rs` `--name-only -z`) -> **FIXED** across atomic commits `437ad8f8b`, `0cc0f9708`, and `c24cf7795`.
  - Pre-existing `sha2` (`vox-doc-pipeline`) and `blake3` (`vox-search`) (`T-722-07`) -> **DEFERRED** per user decision `A2` (no `Cargo.toml` workspace edge edits).
  - `CR-15` (Job 2 `docs-self-heal.yml` holding env-only LLM keys for `--self-heal-plan --open-draft-prs`) -> **VALID TRADE-OFF** documented honestly in `722-REVIEW-FIX.md` and proof JSON (`two_job_secret_boundary_note`).
- **Post-fix verification:** `vox-config` `156/156`, `vox-db kb_heal_proposals` `2/2`, `vox-doc-pipeline --lib` `228/228`, `openwiki_e2e_integration` `5/5`, `vox-search` `293/293`, `vox-orchestrator-mcp repo_catalog` `7/7`, `vox-cli-research --lib` `709/709`, `vox-cli --lib` `654/654`, `ci_workflow_contract` `35/35`, `v127_openwiki_autonomous_closed_loop_proof` `1/1`, `v91_self_healing_openwiki_e2e_proof` `1/1`, `clippy -D warnings` (7 crates) exit `0`, `vox-arch-check` exit `0`, `secret-env-guard` OK, `crate-api-sync --write` OK, `wiki-sync --write` OK, `OpenWikiHealStudio` + `DocReader` Vitest `12/12`, `typecheck` exit `0`, `lefthook honesty-guard` `32/32`.
- **Stop condition:** All blocking review & STRIDE issues resolved and re-verified; ready for `/gsd-ship`.
