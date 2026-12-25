# Requirements: Autonomous OpenWiki Living Docs, End-to-End Tier-1/Tier-2 Self-Healing, Corpus Triage & Conflict-Free `voxlang.org` Synchronization (`v12.7`)

**Defined:** 2026-12-25 (Reconciled after Doubt Cycle 1 — 12/12 findings folded)
**Workstream:** `openwiki-autonomous-docs-v127`
**Branch / Worktree:** `feat/openwiki-autonomous-docs-v127` (`/Users/brbrainerd/dev/vox-wt-openwiki-v127`, branched from `origin/main` @ `8cd57a0d2`)
**Core Value:** Eliminate every dead wire, mocked rewriter, dropped diff, empty evidence span, locked benchmark gate, missing living region, corpus-organization gap, and CI merge bottleneck preventing Vox's OpenWiki documentation engine from keeping `docs/src/` and `voxlang.org` accurate, current, and well-organized as the codebase changes — verified end-to-end under Doubt-Driven Development with zero new workspace crate edges.

## v12.7 Requirements

### Tier-2 Prose Heal & Draft-PR Engine (`HEAL`)

- [ ] **HEAL-01**: `wiki_heal_scan` in `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs` replaces `DummyOfflineRewriter` with a real async-safe `SectionProseRewriter` and `ClaimEntailmentJudge` backed by `vox_actor_runtime::llm`, shared with `crates/vox-cli-research/src/audit_claim_judge.rs` without adding any new workspace crate edges (`vox-cli-research` already depends on `vox-orchestrator-mcp`). Before making HTTP egress, it checks real provider/key availability via Clavis (`vox_secrets`), falling back cleanly to deterministic offline behavior when unconfigured, and avoids blocking Tokio worker threads (`std::thread::scope` + `block_on` removed on async MCP paths). Note: keep additions minimal in `vox-orchestrator-mcp` (pre-existing `max_loc` debt acknowledged).
- [ ] **HEAL-02**: Both CLI (`--self-heal-plan` in `crates/vox-cli-research/src/audit.rs`) and MCP (`wiki_heal_scan` in `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`) load real on-disk `EvidenceSpan` text (replacing `evidence_spans: &[]`), preserve `:Lstart-Lend` citations on retired-symbol fixes (fixing `audit.rs:1142-1146`), log/surface staging failures instead of silently swallowing `.await.is_ok()`, assign unique proposal IDs per drifted section, and pass real line-range `SectionRewriteTarget` edits (derived from `cand.patched_markdown`) into `vox_search::promotion::stage_verified_prose_heal_proposal` so diffs rewrite drifted prose rather than appending `- Grounded heal note:` footer bullets.
- [ ] **HEAL-03**: Refactor `synthesize_grounded_prose_patch` (`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:1122`) to accept a caller-owned `&mut BotMetricsLedger` (instead of constructing `BotMetricsLedger::default()`), add `--open-draft-prs` to `DocsAuditArgs` and update `scripts/docs-fix-drafts.vox` (removing outdated comments that `docs-drift-refresh.yml` owns write-side draft PRs) to materialize 4-gate-passing Tier-2 patches onto `bot/doc-self-heal-<subsystem>` branches (`<= 3` concurrent open PR cap, never auto-merging prose), and restrict `wiki-sync --auto-apply` (`run_body.rs:206-225`) behind explicit human-reviewed/approved proposal status. Also narrow `docs-drift-refresh.yml`'s PR cap query from `head:bot/doc` to `head:bot/doc-self-heal-` so `bot/docs-drift-refresh` never collides with the 3-PR self-heal cap.
- [ ] **HEAL-04**: Reconcile `contracts/reports/docs-freshness/bot-metrics.v1.json` from real GitHub `bot/doc-self-heal-*` PR outcomes (removing the static `accepted_prs: 5` placeholder; explicitly noting `is_auto_paused()` starts unpaused while `accepted + rejected < 5` to permit cold-start PRs), purge the 28 legacy self-citing `verified` entries from `contracts/reports/docs-freshness/llm-verify-cache.v1.json` (currently `28 verified / 44 uncertain / 0 drifted`), and persist real non-self-citing `--verify-llm` verdicts (including `Drifted` entries) so downstream `wiki_heal_scan` / `--self-heal-plan` are not starved.

### Human-Attested Golden Drift Benchmark Unlock (`BENCH`)

- [ ] **BENCH-01**: A deterministic audit command (`vox audit docs --audit-golden-set` or structured report) checks all `89` git-mined cases in `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` against `HEAD` file existence, retired-symbol contracts, CLI registries, and AST anchors, flagging any stale, drifted, or mislabeled case since `2026-11-19`.
- [ ] **BENCH-02**: An auditable review packet presents `>= 50` verified real `drift`/`benign` pairs for explicit human sign-off; only human-confirmed cases are stamped `reviewed_by: "human:<handle>-<YYYY-MM-DD>"`, keeping `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, and `false_positive_rate <= 10%` completely unweakened.
- [ ] **BENCH-03**: `vox audit docs --eval-golden-drift` reports `promotion_eligible=true` (`human >= 50`) and unlocks `run_self_heal_bot_check` with zero test-only bypasses or synthetic fixtures.
- [ ] **BENCH-04**: Mutation regression tests prove `run_self_heal_bot_check` re-locks immediately if human-reviewed count falls `< 50`, precision drops `< 80%`, or false-positive rate exceeds `10%`.

### In-Place Living OpenWiki Regions & Commit-Range Tier-1 Healing (`WIKI`)

- [ ] **WIKI-01**: Add an in-place `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` region sync engine for existing canonical `docs/src/` pages (distinct from `openwiki_build`'s standalone `docs/src/openwiki/` layer-page generator, avoiding duplicate `category: "Architecture SSOTs", status: "current"` files that would trip `docs_orphan_pages` and `corpus-ratchet.v1.json`) and drop the `layers.toml` mutual-exclusion guard in `vox ci wiki-sync` (`run_body.rs`) so Vox runs **both** `generate_subsystem_hubs` (`docs/src/architecture/subsystems/*.generated.md`) **and** in-place `docs/src/` living-region sync with zero `docs/wiki/` split-brain.
- [ ] **WIKI-02**: Embed real, non-destructive `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` living inventory/topology blocks directly inside at least 5 canonical `docs/src/` pages (`expl-architecture.md`, `where-things-live.md`, `docs-system-ssot.md`, `openwiki-self-healing-docs-ssot-2026.md`, and `tut-knowledgebase-and-openwiki.mdx`), preserving 100% of surrounding human prose and `vox-diagram` validity.
- [ ] **WIKI-03**: Upgrade `check_or_heal_git_diff_anchors`, `heal_tier1_deterministic`, and `resolve_blast_radius_with_snapshot` (`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`) to accept an explicit commit range (`--since-commit <sha>` / `ledger.head_commit..HEAD`), reuse the passed `&PolyglotWikiSnapshot` (eliminating duplicate `AnchorIndex::build` parsing at line `552`), stop silently swallowing errors at `run_body.rs:329`, and update `repair_shifted_line_anchors_with_index` to handle both Markdown links `[label](path#Lstart-Lend)` and bracket citations `[path:Lstart-Lend]` without clobbering duplicate occurrences on one line.
- [ ] **WIKI-04**: Register parameterless in-place `docs/src/` auto-fence sync in `vox ci ssot-drift` (`ssot_drift.rs`) and `scripts/ssot-regen.vox` so literal-argv `ssot_regen_parity` (`ssot_drift.rs:76-152`) stays green; run dynamic `--since-commit <sha>` anchor healing inside scheduled `docs-drift-refresh.yml` (outside `scripts/ssot-regen.vox`) to avoid breaking `ssot_regen_parity` or causing infinite bot-commit loops.

### Corpus Reorganization, Automated Demotion, Consolidation & Ratchet Burn-Down (`ORG`)

- [ ] **ORG-01**: Replace the hardcoded 1-cluster stub in `vox audit docs --consolidate-duplicates` (`crates/vox-cli-research/src/audit.rs`) with high-precision duplicate detection (filtering out `docs/src/archive/` and naive unrelated token overlaps seen in `prune-report.v1.json`), validate redirect targets exist on disk before emitting rules (`crates/vox-doc-pipeline/src/claims/consolidation.rs`), guard against loops against existing `/archive/* /retired/ 301` rules, and write idempotent `301` redirects to `docs-astro/public/_redirects`.
- [ ] **ORG-02**: Implement deterministic lifecycle classification & demotion (`vox audit docs --triage-lifecycle [--apply]`) across the **505** `.md`/`.mdx` files in `docs/src/architecture/` (`477` top-level) and `docs/src/adr/`: demote dated sprint plans (`2026-MM-DD-*`), historical spikes/outcomes, and superseded docs to `status: "research"` (the actual `internals: true` status in `docs-astro/src/utils/page-status.mjs:11-22`, leaving `legacy`/`deprecated` semantics and `page-status.test.mjs` intact — or if `legacy` is retained for superseded APIs, label it explicitly without claiming `Internals` placement). Never demote active SSOTs, `layers.toml`-referenced docs, or any page linked by curated `docs/src/.well-known/llms.txt` (`llms.spec.ts:172-180`).
- [ ] **ORG-03**: Burn down the **775** actual grandfathered deficits in `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (`README: 3`, `adr: 47`, `dated: 252`, `arch-other: 313`, `other: 160` on `origin/main`) by running `vox audit docs --heal-retired --apply` on eligible active paths, fixing the 3 unresolved `README.md` mentions directly, and resolving/demoting the `299` `adr/` + dated-file deficits that `is_autofix_eligible_path` (`openwiki_heal.rs:956-976`) intentionally skips — tightening `corpus-ratchet.v1.json` downward (`--tighten-baseline`) while keeping reader-facing `baseline.v1.json` at `0`.
- [ ] **ORG-04**: Harden the **existing** startup background KB reindexer in `crates/vox-orchestrator-d/src/daemon_steps/run.rs:182-198` (adding `.vox/worktree-setup.marker` isolation awareness and routing `VOX_DISABLE_AUTO_KB_REINDEX` via `vox_config` / registry instead of raw env read) and extend it with bounded, debounced `HEAD`-change & staleness-queue refresh delegated through `vox-orchestrator-mcp` (zero new crate deps on `vox-orchestrator-d`; preserve all `DAEMON_STEPS` unit tests in `daemon_steps/mod.rs:195-290`).

### Conflict-Free Scheduled CI, Clavis LLM Self-Heal & `voxlang.org` Deploy Loop (`CI`)

- [ ] **CI-01**: Redesign `.github/workflows/docs-drift-refresh.yml` to eliminate multi-week merge conflicts on `contracts/reports/docs-freshness/ledger.v1.json` (`7.1 MB` on `origin/main`), keep `docs-astro/src/utils/docs-freshness.mjs` and `docs-astro/tests/build-output/llms.spec.ts:104-166` in lockstep if the ledger representation changes, fix `docs-freshness.mjs:60-71`'s false `state: 'verified'` fallback for missing entries carrying `code_anchors:`, watch **`contracts/reports/docs-freshness/ledger.v1.json`** specifically (not wildcard `contracts/reports/docs-freshness/**`) in `.github/workflows/docs-deploy.yml`, and document/verify `SSOT_AUTOREGEN_TOKEN` vs `GITHUB_TOKEN` push behavior so automated updates actually trigger `docs-deploy.yml` without creating deploy loops.
- [ ] **CI-02**: Upgrade `.github/workflows/docs-self-heal.yml` (adding `persist-credentials: false` on checkout) into a least-privilege two-job workflow: a read-only verification/eval job plus a guarded Draft-PR job triggered strictly on `schedule`/`workflow_dispatch` (never untrusted fork PRs) wired to Clavis/Actions LLM credentials resolved solely via `vox_secrets` + `vox_actor_runtime::llm` (bounded token/cost budget, `<= 3` open `bot/doc-self-heal-*` Draft PRs, zero auto-merge, staging refreshed `llm-verify-cache.v1.json` verdicts). Update `crates/vox-cli/tests/ci_workflow_contract.rs` (both `docs_drift_refresh_opens_draft_pr_only` and `self_heal_has_no_write_job`), `docs_system_parity.rs`, and `docs-system-ssot.md:151` prose deliberately to lock in the new least-privilege contract.
- [ ] **CI-03**: All workflow policy guards pass: `timeout-minutes: 30`, `concurrency:` with `cancel-in-progress: true`, `main`-only cache-save (`vox ci cache-key-lint`), `workflow-policy-guard`, `docs_system_parity`, and `secret-env-guard`.
- [ ] **CI-04**: `docs-astro` Starlight build (`pnpm --dir docs-astro build`), sidebar organization (`Internals` separation for `research`/`roadmap` pages), `starlight-links-validator`, offline `lychee`, `node --test "docs-astro/tests/unit/*.test.mjs"` (including `page-status.test.mjs`), and build-output Playwright specs (including `llms.spec.ts` and `honesty.spec.ts`) pass cleanly against the reorganized corpus.

### Doubt-Driven Development & Live Mutation Closed-Loop Proof (`DDD`)

- [ ] **DDD-01**: Every non-trivial phase artifact undergoes fresh-context Doubt-Driven Development (`CLAIM` -> `EXTRACT` -> adversarial `DOUBT` -> interactive cross-model offer -> `RECONCILE` -> `STOP`, `<= 3` cycles per unit), recorded in `.planning/workstreams/openwiki-autonomous-docs-v127/DOUBT-RECONCILIATION.md`.
- [ ] **DDD-02**: An un-mocked multi-stage adversarial mutation E2E test (`crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs`) injects (a) a code signature & line-number shift across two git commits, (b) a retired symbol in active prose, (c) a contradicted numeric/behavioral prose claim with real on-disk AST evidence spans, and (d) a dated stale architecture plan + real duplicate doc page — proving Tier-1 auto-fence/anchor heal (`#L` links and `[path:Lstart-Lend]` citations), Tier-2 4-gate section rewrite (`SectionRewriteTarget` patching actual prose, not footer notes), Draft-PR spec generation (`<= 3` cap), `status: "research"` demotion to `Internals`, and loop-free `301` `_redirects` consolidation all fire and pass verification.
- [ ] **DDD-03**: Touch-scoped CLI, MCP, and Axis GUI parity checks pass (`OpenWikiHealStudio` / `DocReader` Vitest, Rust nextest on touched crates, `vox-arch-check` noting pre-existing `vox-orchestrator-mcp` `max_loc`, `vox ci secret-env-guard`, `vox-code-audit` `llm_provider_call`, `vox ci ssot-drift`, `vox-doc-pipeline --lint-only`, `vox ci doctest-md --strict`).
- [ ] **DDD-04**: `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md` and `docs/src/architecture/docs-system-ssot.md` match exact shipped reality (`0` aspirational claims, `0` reader-facing deficits) and emit `contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json`.

## Future Requirements (Deferred)

- **AUTO-L10N**: Autonomous Tier-A translated docs refresh for healed `openwiki:auto` sections across all 7 non-English locales.
- **GRAPH-CLUSTER**: Automatic Leiden community sub-page synthesis for newly created multi-crate domains exceeding 20 crates.

## Out of Scope

| Feature | Reason |
|---------|--------|
| Auto-merging Tier-2 LLM prose rewrites without human review | Violates `BOT-01` safety contract; prose Draft PRs (`<= 3` cap) always require human approval. |
| Weakening `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, or `FPR <= 10%` | User explicitly chose honest human-attested promotion over lowering safety gates. |
| Changing `page-status.mjs` semantics for `legacy`/`deprecated` | Existing `page-status.test.mjs` pins `legacy` as `internals: false`; demoted historical plans/spikes use `status: "research"` (`internals: true`). |
| Creating a separate `docs/wiki/` tree on Vox | `docs/src/` (`docs-astro` → `voxlang.org`) is the single canonical documentation database. |
| New workspace crate dependencies or `layers.toml` baseline edits | `vox-orchestrator-mcp` already has `vox-actor-runtime` + `vox-doc-pipeline` + `vox-search`; zero new edges needed. |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| HEAL-01 | Phase 717 | Pending |
| HEAL-02 | Phase 717 | Pending |
| HEAL-03 | Phase 717 | Pending |
| HEAL-04 | Phase 717 | Pending |
| BENCH-01 | Phase 718 | Pending |
| BENCH-02 | Phase 718 | Pending |
| BENCH-03 | Phase 718 | Pending |
| BENCH-04 | Phase 718 | Pending |
| WIKI-01 | Phase 719 | Pending |
| WIKI-02 | Phase 719 | Pending |
| WIKI-03 | Phase 719 | Pending |
| WIKI-04 | Phase 719 | Pending |
| ORG-01 | Phase 720 | Pending |
| ORG-02 | Phase 720 | Pending |
| ORG-03 | Phase 720 | Pending |
| ORG-04 | Phase 720 | Pending |
| CI-01 | Phase 721 | Pending |
| CI-02 | Phase 721 | Pending |
| CI-03 | Phase 721 | Pending |
| CI-04 | Phase 721 | Pending |
| DDD-01 | Phase 722 | Pending |
| DDD-02 | Phase 722 | Pending |
| DDD-03 | Phase 722 | Pending |
| DDD-04 | Phase 722 | Pending |

**Coverage:**
- v12.7 requirements: 24 total
- Mapped to phases: 24
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-25*
*Last updated: 2026-12-25 after Doubt Cycle 1 reconciliation (12/12 findings folded)*
