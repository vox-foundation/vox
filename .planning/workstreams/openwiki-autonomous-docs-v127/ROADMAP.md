# Roadmap: Autonomous OpenWiki Living Docs, End-to-End Tier-1/Tier-2 Self-Healing, Corpus Triage & Conflict-Free `voxlang.org` Synchronization (`v12.7`)

**Milestone:** `v12.7`
**Workstream:** `openwiki-autonomous-docs-v127`
**Branch / Worktree:** `feat/openwiki-autonomous-docs-v127` (`/Users/brbrainerd/dev/vox-wt-openwiki-v127`)
**Phase Numbering:** Continuing cleanly after `v12.6` (`Phases 712–716`) → **`Phases 717–722`**

## Overview

Fix every concrete wiring defect, mock implementation, dropped diff, empty evidence span, locked benchmark gate, missing living region, corpus-organization gap, and CI merge bottleneck that kept Vox's OpenWiki AI documentation engine inert — and prove the complete self-updating, self-organizing loop end-to-end (including `voxlang.org` redeploys) under **Doubt-Driven Development**.

## Phases

- [ ] **Phase 717: Tier-2 Prose Heal Core, Shared LLM Rewriter & Draft-PR Engine** — `HEAL-01..04`
- [ ] **Phase 718: Human-Attested Golden Drift Benchmark Verification & Gate Unlock** — `BENCH-01..04` *(runs in parallel after 717; gates only `CI-02` promotion live runs, NOT `CI-01`/`CI-03`/`CI-04`)*
- [ ] **Phase 719: In-Place `docs/src/` Living OpenWiki Regions & Commit-Range Tier-1 Anchor Healing** — `WIKI-01..04`
- [ ] **Phase 720: Corpus Reorganization, Automated Demotion, Duplicate Consolidation & Ratchet Burn-Down** — `ORG-01..04`
- [ ] **Phase 721: Conflict-Free Scheduled CI, Clavis-Backed Draft PRs & `voxlang.org` Deploy Loop** — `CI-01..04`
- [ ] **Phase 722: Doubt-Driven Reconciliation & Adversarial Live Mutation Closed-Loop Proof** — `DDD-01..04`

---

## Phase Details

### Phase 717: Tier-2 Prose Heal Core, Shared LLM Rewriter & Draft-PR Engine

**Goal:** Eliminate `DummyOfflineRewriter`, empty `evidence_spans`, corrupted retired-symbol citations, dropped `section_target` / `patched_markdown` diffs, unpersisted Draft-PR planning, `wiki-sync --auto-apply` bypasses, and synthetic `bot-metrics.v1.json` / self-citing `llm-verify-cache.v1.json` data with zero new workspace crate edges.  
**Depends on:** Nothing  
**Requirements:** `HEAL-01`, `HEAL-02`, `HEAL-03`, `HEAL-04`  
**Doubt Hypotheses:**
- Moving `LlmEntailmentJudge` / `LlmSectionProseRewriter` into `vox-orchestrator-mcp` must preserve `vox-doc-pipeline` purity, avoid cycles (`vox-cli-research` depends on `vox-orchestrator-mcp`), avoid blocking Tokio worker threads (`std::thread::scope` + `block_on`), and check Clavis provider availability before HTTP egress.
- Both `audit.rs` and `repo_catalog_tools.rs` currently pass `evidence_spans: &[]`, strip `:Lstart-Lend` on retired-symbol citations (breaking Gate 1), swallow `.await.is_ok()` errors, and discard `cand.patched_markdown`.
- `docs-drift-refresh.yml`'s `head:bot/doc` cap matches `bot/docs-drift-refresh` itself unless narrowed to `head:bot/doc-self-heal-`.  
**Success Criteria:**
1. `wiki_heal_scan` uses the shared async-safe `vox_actor_runtime::llm`-backed rewriter/judge (no `DummyOfflineRewriter` in production code) and degrades cleanly offline when Clavis has no LLM key.
2. Both `--self-heal-plan` and `wiki_heal_scan` pass real on-disk `EvidenceSpan` text, preserve `:Lstart-Lend` citations, surface errors instead of swallowing them, assign unique per-section proposal IDs, and stage real `SectionRewriteTarget` diffs (zero `- Grounded heal note:` footer appends).
3. `synthesize_grounded_prose_patch` accepts `&mut BotMetricsLedger`, `vox audit docs --open-draft-prs` + `scripts/docs-fix-drafts.vox` enforce `<= 3` concurrent `bot/doc-self-heal-*` branches with zero auto-merge, `wiki-sync --auto-apply` requires approved status, and `docs-drift-refresh.yml` narrows its cap filter to `head:bot/doc-self-heal-`.
4. `bot-metrics.v1.json` reflects real PR counts (no synthetic `accepted_prs: 5`; cold-start `accepted + rejected < 5` behavior documented), and the 28 self-citing `verified` entries are purged and replaced with real non-self-citing `--verify-llm` verdicts (including `Drifted` entries).

### Phase 718: Human-Attested Golden Drift Benchmark Verification & Gate Unlock

**Goal:** Audit all `89` git-mined cases in `golden-drift-eval-set.v2.json` against `HEAD`, present `>= 50` verified cases for explicit human sign-off, and unlock `run_self_heal_bot_check` honestly without weakening any threshold.  
**Depends on:** Phase 717  
**Requirements:** `BENCH-01`, `BENCH-02`, `BENCH-03`, `BENCH-04`  
**Doubt Hypotheses:**
- Some of the `89` agent-labeled cases may have drifted since `2026-11-19` (`c2edb14ae`) or been mislabeled relative to `origin/main` ground truth.
- Agents must never forge `human:*` `reviewed_by` stamps — promotion requires explicit human confirmation on the verified packet.  
**Success Criteria:**
1. Audit report checks all `89` cases against `HEAD` file existence, retired-symbol tables, CLI registries, and AST anchors, flagging every stale or ambiguous case.
2. After explicit human sign-off, `>= 50` cases carry `reviewed_by: "human:<handle>-<YYYY-MM-DD>"` with `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, and `false_positive_rate <= 10%` unchanged in source.
3. `vox audit docs --eval-golden-drift` prints `promotion_eligible=true` and `vox audit docs --self-heal-plan --dry-run` passes `run_self_heal_bot_check` with exit code `0`.
4. Mutation unit tests prove `run_self_heal_bot_check` fails closed on `human < 50`, `precision < 80%`, or `fpr > 10%`.

### Phase 719: In-Place `docs/src/` Living OpenWiki Regions & Commit-Range Tier-1 Anchor Healing

**Goal:** Activate real non-destructive `<!-- openwiki:auto:start id="..." -->` living-region synchronization directly inside canonical `docs/src/` pages alongside `architecture/subsystems/*.generated.md` (without creating duplicate `docs/src/openwiki/` `current` SSOTs or `docs/wiki/`), and make Tier-1 `#Lstart-Lend` / `[path:Lstart-Lend]` anchor healing work on clean CI checkouts via explicit commit ranges.  
**Depends on:** Phase 717  
**Requirements:** `WIKI-01`, `WIKI-02`, `WIKI-03`, `WIKI-04`  
**Doubt Hypotheses:**
- `openwiki_build` currently only writes standalone `docs/src/openwiki/` pages with non-`.generated.md` filenames (`category: "Architecture SSOTs", status: "current"`), which would trip `docs_orphan_pages` and `corpus-ratchet.v1.json`; canonical pages need a dedicated in-place region syncer instead.
- `resolve_blast_radius_with_snapshot` also hardcodes `git diff --name-only HEAD` and re-parses `AnchorIndex::build` redundantly; `repair_shifted_line_anchors_with_index` only handles Markdown links and clobbers duplicate matches on one line.
- Passing dynamic `--since-commit <sha>` inside `scripts/ssot-regen.vox` would break `ssot_regen_parity`'s literal-array check; dynamic commit-range healing belongs in scheduled `docs-drift-refresh.yml`.  
**Success Criteria:**
1. `vox ci wiki-sync --write` updates both `docs/src/architecture/subsystems/*.generated.md` and in-place `<!-- openwiki:auto:start id="..." -->` regions inside canonical `docs/src/` pages with zero `docs/wiki/` or duplicate `docs/src/openwiki/` pages.
2. At least 5 canonical `docs/src/` pages contain live deterministic `openwiki:auto` blocks verified clean by `vox-doc-pipeline --lint-only` and `vox ci wiki-sync`.
3. `check_or_heal_git_diff_anchors`, `heal_tier1_deterministic`, and `resolve_blast_radius_with_snapshot` accept `--since-commit <sha>`, reuse `&PolyglotWikiSnapshot`, propagate errors cleanly, and accurately heal both `[label](path#Lstart-Lend)` and `[path:Lstart-Lend]` anchors across duplicate occurrences on a single line.
4. Parameterless in-place `openwiki:auto` sync passes `vox ci ssot-drift` (including `ssot_regen_parity`) with `0` errors.

### Phase 720: Corpus Reorganization, Automated Demotion, Duplicate Consolidation & Ratchet Burn-Down

**Goal:** Reorganize `docs/src/` so `voxlang.org` separates current reader docs from historical plans/spikes/superseded ADRs, consolidate real duplicate clusters with loop-free `301` redirects, burn down the `775` grandfathered deficits, and harden `vox-orchestrator-d`'s existing startup KB reindexer with `HEAD`-change/staleness tracking.  
**Depends on:** Phase 719  
**Requirements:** `ORG-01`, `ORG-02`, `ORG-03`, `ORG-04`  
**Doubt Hypotheses:**
- `docs-astro/src/utils/page-status.mjs` maps `legacy`/`deprecated` to `internals: false` (pinned by `page-status.test.mjs`), so moving dated plans/spikes into `Internals` requires `status: "research"` while guarding curated `docs/src/.well-known/llms.txt` targets (`llms.spec.ts:172-180`).
- `prune-report.v1.json` naive token clustering mixes unrelated files (`expl-security.md` + `expl-memory-model.md`) and `docs/src/archive/` entries; consolidation must filter `archive/` and verify targets exist before writing `_redirects`.
- `corpus-ratchet.v1.json` holds `775` deficits (`README: 3`, `adr: 47`, `dated: 252`, `arch-other: 313`, `other: 160`); `is_autofix_eligible_path` skips `299` (`adr/` + dated files), so burn-down needs both `--heal-retired --apply` and targeted remediation/demotion.
- `vox-orchestrator-d` already spawns startup KB reindexing (`daemon_steps/run.rs:182-198`) and enforces strict `DAEMON_STEPS` unit tests; additions must respect `.vox/worktree-setup.marker` and avoid new direct crate deps on `vox-orchestrator-d`.  
**Success Criteria:**
1. `vox audit docs --consolidate-duplicates` detects real duplicate clusters dynamically (filtering `archive/` and false-positive token overlaps), validates redirect targets on disk, avoids `/archive/*` loops, and writes idempotent `301` rules to `docs-astro/public/_redirects`.
2. `vox audit docs --triage-lifecycle --apply` demotes dated plans/spikes/superseded docs across the `505` `.md`/`.mdx` files in `docs/src/architecture/` and stale `docs/src/adr/` entries to `status: "research"` (`internals: true`) without touching active SSOTs, `layers.toml`-referenced docs, or `llms.txt`-linked pages.
3. Burn-down materially reduces `corpus-ratchet.v1.json` below `775` (verified via `--tighten-baseline`), including fixing the `3` `README.md` mentions, while keeping reader-facing `baseline.v1.json` at `0`.
4. `vox-orchestrator-d` guards startup/HEAD-change KB reindexing with `.vox/worktree-setup.marker` isolation, config-registered disable flag, debounced refresh via `vox-orchestrator-mcp`, and all `DAEMON_STEPS` unit tests passing.

### Phase 721: Conflict-Free Scheduled CI, Clavis-Backed Draft PRs & `voxlang.org` Deploy Loop

**Goal:** Remove the `7.1 MB` `ledger.v1.json` merge-conflict stall, wire Clavis/GitHub Actions LLM secrets into scheduled Tier-2 self-healing Draft PRs, and ensure `docs-deploy.yml` automatically updates `voxlang.org` freshness state and living regions (only `CI-02` live bot promotion waits on Phase 718; `CI-01`, `CI-03`, and `CI-04` proceed immediately after Phase 720).  
**Depends on:** Phases 719, 720 *(and Phase 718 for live `CI-02` Draft-PR activation)*  
**Requirements:** `CI-01`, `CI-02`, `CI-03`, `CI-04`  
**Doubt Hypotheses:**
- Watching `contracts/reports/docs-freshness/**` in `docs-deploy.yml` would cause wasteful full deploys on `findings.v1.json`/`prune-report.v1.json` changes; watch `contracts/reports/docs-freshness/ledger.v1.json` specifically.
- `docs-freshness.mjs:60-71` falsely returns `state: 'verified'` for missing ledger entries carrying `code_anchors:`, and `llms.spec.ts:104-166` hardcodes `ledger.v1.json` / `ledger.pages`.
- Pushing with `GITHUB_TOKEN` will not trigger `docs-deploy.yml`'s `push:` event (`SSOT_AUTOREGEN_TOKEN` triggers both `docs-deploy.yml` and `docs-quality.yml`). `docs-self-heal.yml` also lacks `persist-credentials: false`.
- `ci_workflow_contract.rs` locks both `docs_drift_refresh_opens_draft_pr_only` and `self_heal_has_no_write_job`, and `docs-system-ssot.md:151` prose calls `docs-self-heal.yml` strictly read-only.  
**Success Criteria:**
1. `docs-drift-refresh.yml` performs conflict-free deterministic freshness + `--since-commit` Tier-1 anchor/auto-fence updates; `docs-deploy.yml` watches `contracts/reports/docs-freshness/ledger.v1.json` specifically; `docs-freshness.mjs` fixes the false `verified` fallback; `llms.spec.ts` remains green.
2. `docs-self-heal.yml` uses `persist-credentials: false`, a read-only verification/eval job, and a least-privilege `schedule`/`workflow_dispatch`-only Draft-PR job consuming Clavis/Actions LLM credentials via `vox_secrets` + `vox_actor_runtime::llm` (`<= 3` open `bot/doc-self-heal-*` PRs, zero auto-merge, persisted `llm-verify-cache.v1.json`), with `ci_workflow_contract.rs`, `docs_system_parity.rs`, and `docs-system-ssot.md:151` updated in lockstep.
3. Workflow guards (`workflow-policy-guard`, `workflow-concurrency-guard`, `cache-key-lint`, `docs_system_parity`, `secret-env-guard`) all pass.
4. `pnpm --dir docs-astro build`, `node --test "docs-astro/tests/unit/*.test.mjs"` (incl. `page-status.test.mjs`), and build-output Playwright specs (incl. `llms.spec.ts`, `honesty.spec.ts`) pass with `Internals` separation and zero broken internal links.

### Phase 722: Doubt-Driven Reconciliation & Adversarial Live Mutation Closed-Loop Proof

**Goal:** Prove every single component of the autonomous OpenWiki system works together for real — not by stubs or mocks — under adversarial mutation testing and Doubt-Driven Development.  
**Depends on:** Phases 718, 721  
**Requirements:** `DDD-01`, `DDD-02`, `DDD-03`, `DDD-04`  
**Doubt Hypotheses:**
- Passing isolated unit tests does not prove the pipeline fires end-to-end when real code drifts; only an un-mocked mutation fixture exercising commit range → AST anchor shift (`#L` and `[path:Lstart-Lend]`) → retired symbol → contradicted prose with real evidence spans → 4-gate section rewrite → Draft PR spec → `status: "research"` demotion → loop-free `_redirects` → Starlight build proves the loop is alive.
- SSOT docs (`openwiki-self-healing-docs-ssot-2026.md` and `docs-system-ssot.md`) often regress into aspirational claims unless audited directly against shipped code paths.  
**Success Criteria:**
1. `DOUBT-RECONCILIATION.md` records `CLAIM` → `EXTRACT` → adversarial `DOUBT` → cross-model decision → `RECONCILE` → `STOP` (`<= 3` cycles/unit) for every non-trivial artifact across Phases `717–722`.
2. `crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs` passes 100% on an isolated temp repo covering all 4 injected mutations.
3. All touch-scoped verification gates pass (`vox-doc-pipeline`, `vox-cli`, `vox-orchestrator-mcp`, `vox-cli-research`, `vox-search`, `OpenWikiHealStudio` / `DocReader` Vitest, `vox-arch-check` noting pre-existing `vox-orchestrator-mcp` `max_loc`, `secret-env-guard`, `llm_provider_call`, `ssot-drift`, `doctest-md --strict`).
4. `openwiki-self-healing-docs-ssot-2026.md` and `docs-system-ssot.md` reflect exact shipped behavior (`0` reader-facing deficits), and `contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json` is committed with real receipts.

---
*Roadmap created: 2026-12-25*
*Last updated: 2026-12-25 after Doubt Cycle 1 reconciliation (12/12 findings folded)*
*Workstream: `openwiki-autonomous-docs-v127` (`v12.7`, Phases `717–722`)*
