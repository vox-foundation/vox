# Requirements: Autonomous OpenWiki Living Docs, End-to-End Tier-1/Tier-2 Self-Healing, Corpus Triage & Conflict-Free `voxlang.org` Synchronization (`v12.7`)

**Defined:** 2026-12-25 (Reconciled after Doubt Cycle 1 — 12/12 findings folded)
**Workstream:** `openwiki-autonomous-docs-v127`
**Branch / Worktree:** `feat/openwiki-autonomous-docs-v127` (`/Users/brbrainerd/dev/vox-wt-openwiki-v127`, branched from `origin/main` @ `8cd57a0d2`)
**Core Value:** Eliminate every dead wire, mocked rewriter, dropped diff, empty evidence span, locked benchmark gate, missing living region, corpus-organization gap, and CI merge bottleneck preventing Vox's OpenWiki documentation engine from keeping `docs/src/` and `voxlang.org` accurate, current, and well-organized as the codebase changes — verified end-to-end under Doubt-Driven Development with zero new workspace crate edges.

## v12.7 Requirements

### Tier-2 Prose Heal & Draft-PR Engine (`HEAL`)

- [x] **HEAL-01**: Keep pure `ClaimEntailmentJudge` and `SectionProseRewriter` traits in `vox-doc-pipeline` (zero LLM/network deps); place concrete async-safe `vox_actor_runtime::llm`-backed impls in `crates/vox-orchestrator-mcp` (cycle-free: both `vox-orchestrator-mcp` and `vox-cli-research` depend on `vox-doc-pipeline`, and `vox-cli-research` already depends on `vox-orchestrator-mcp`) with zero new workspace crate edges. Replace `DummyOfflineRewriter` in `repo_catalog_tools.rs` (`wiki_heal_scan`), share the impls with `crates/vox-cli-research/src/audit_claim_judge.rs`, check Clavis (`vox_secrets`) provider availability before HTTP egress (deterministic offline fallback when unconfigured), and eliminate blocking `std::thread::scope` + `block_on` on async MCP paths. Note: keep additions minimal in `vox-orchestrator-mcp` (pre-existing `max_loc` debt acknowledged).
- [x] **HEAL-02**: Both CLI (`--self-heal-plan` in `crates/vox-cli-research/src/audit.rs`) and MCP (`wiki_heal_scan` in `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`) load real on-disk `EvidenceSpan` text via a canonical path-jailed helper (`[rel:Lstart-Lend]` inside `repo_root`, rejecting `..`/absolute/symlinks/self-citations, failing closed on missing or out-of-range spans; replacing `evidence_spans: &[]`), preserve `:Lstart-Lend` citations on retired-symbol fixes (`audit.rs:1142-1146`), validate caller-supplied `section_target` bounds (`1 <= line_start <= line_end <= orig_lines.len()`) in `repo_catalog_tools.rs:720`, log/surface staging errors instead of swallowing `.await.is_ok()`, assign unique proposal IDs per section (`heal:<repo>:<slug>:L<start>-L<end>`), and derive `SectionRewriteTarget` directly from the enclosing `ProseSectionSlice` so diffs rewrite drifted prose rather than appending `- Grounded heal note:` footers.
- [x] **HEAL-03**: Refactor `synthesize_grounded_prose_patch` (`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:1122`) to accept `&mut BotMetricsLedger` (never `BotMetricsLedger::default()`), add `--open-draft-prs` to `DocsAuditArgs` and update `scripts/docs-fix-drafts.vox` (removing outdated comments that `docs-drift-refresh.yml` owns write-side draft PRs) to materialize 4-gate-passing Tier-2 patches onto `bot/doc-self-heal-<subsystem>` branches (`<= 3` concurrent open PR cap enforced by a single Draft-PR writer workflow, never auto-merging prose), and restrict `wiki-sync --auto-apply` (`run_body.rs:206-225`) strictly to proposals with `status == "approved"`. Narrow `docs-drift-refresh.yml`'s PR cap check so `bot/docs-drift-refresh` never collides with `bot/doc-self-heal-*`.
- [x] **HEAL-04**: Make `docs-self-heal.yml` the single writer of `contracts/reports/docs-freshness/bot-metrics.v1.json` reconciled from real GitHub `bot/doc-self-heal-*` PR outcomes (removing synthetic `accepted_prs: 5`; documenting intentional cold-start `is_auto_paused() == false` while `accepted + rejected < 5`), purge the 28 legacy self-citing `verified` entries from `contracts/reports/docs-freshness/llm-verify-cache.v1.json` (currently `28 verified / 44 uncertain / 0 drifted`), and persist real non-self-citing `--verify-llm` verdicts (including `Drifted` entries) so downstream `wiki_heal_scan` / `--self-heal-plan` are not starved.

### Human-Attested Golden Drift Benchmark Unlock (`BENCH`)

- [x] **BENCH-01**: A deterministic audit command (`vox audit docs --audit-golden-set` or structured report) checks all `89` git-mined cases in `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` against `HEAD` file existence, retired-symbol contracts, CLI registries, and AST anchors, flagging any stale, drifted, or mislabeled case since `2026-11-19`.
- [x] **BENCH-02**: An auditable review packet presents `>= 50` verified real `drift`/`benign` pairs for explicit human sign-off; only human-confirmed cases are stamped `reviewed_by: "human:<handle>-<YYYY-MM-DD>"` together with an optional `case_sha256` digest over `(doc_path, stale_line, fixed_line, label)` so edited/stale cases invalidate the stamp and fail closed. Keep `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, and `false_positive_rate <= 10%` completely unweakened.
- [x] **BENCH-03**: `vox audit docs --eval-golden-drift` reports `promotion_eligible=true` (`human >= 50`) and unlocks `run_self_heal_bot_check` with zero test-only bypasses or synthetic fixtures.
- [x] **BENCH-04**: Mutation regression tests prove `run_self_heal_bot_check` re-locks immediately if human-reviewed count falls `< 50`, precision drops `< 80%`, or false-positive rate exceeds `10%`.

### In-Place Living OpenWiki Regions & Commit-Range Tier-1 Healing (`WIKI`)

- [x] **WIKI-01**: Add an in-place `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` region sync engine for existing canonical `docs/src/` pages (distinct from `openwiki_build`'s standalone `docs/src/openwiki/` generator, avoiding duplicate `category: "Architecture SSOTs", status: "current"` files that trip `docs_orphan_pages` and `corpus-ratchet.v1.json`) and drop the `layers.toml` mutual-exclusion guard in `vox ci wiki-sync`. Malformed/duplicate/unclosed markers fail loudly with file+line errors; valid regions replace inner generated content in full (removed items disappear cleanly) while leaving human prose outside markers untouched, with zero `docs/wiki/` split-brain.
- [x] **WIKI-02**: Embed real, non-destructive `<!-- openwiki:auto:start id="..." --> ... <!-- openwiki:auto:end -->` living inventory/topology blocks directly inside at least 5 canonical `docs/src/` pages (`expl-architecture.md`, `where-things-live.md`, `docs-system-ssot.md`, `openwiki-self-healing-docs-ssot-2026.md`, and `tut-knowledgebase-and-openwiki.mdx`), preserving 100% of surrounding human prose and `vox-diagram` validity.
- [x] **WIKI-03**: Upgrade `check_or_heal_git_diff_anchors`, `heal_tier1_deterministic`, and `resolve_blast_radius_with_snapshot` (`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`) to accept an explicit commit range (`--since-commit <sha>` / `ledger.head_commit..HEAD`), handle empty ranges as clean no-ops and validate SHAs with `git cat-file -e` (graceful warning/skip on absent/unreachable/force-pushed SHA unless `--strict`), reuse `&PolyglotWikiSnapshot` (eliminating duplicate `AnchorIndex::build` at line `552`), stop swallowing errors at `run_body.rs:329`, and update `repair_shifted_line_anchors_with_index` to handle both `[label](path#Lstart-Lend)` and `[path:Lstart-Lend]` without clobbering duplicate occurrences on one line.
- [x] **WIKI-04**: Register parameterless in-place `docs/src/` auto-fence sync in `vox ci ssot-drift` (`ssot_drift.rs`) and `scripts/ssot-regen.vox` so literal-argv `ssot_regen_parity` (`ssot_drift.rs:76-152`) stays green; run dynamic `--since-commit <sha>` anchor healing inside scheduled `docs-drift-refresh.yml` (outside `scripts/ssot-regen.vox`) to avoid breaking `ssot_regen_parity` or causing infinite bot-commit loops.

### Corpus Reorganization, Automated Demotion, Consolidation & Ratchet Burn-Down (`ORG`)

- [x] **ORG-01**: Replace the hardcoded 1-cluster stub in `vox audit docs --consolidate-duplicates` (`crates/vox-cli-research/src/audit.rs`) with high-precision duplicate detection (filtering out `docs/src/archive/` and naive unrelated token overlaps seen in `prune-report.v1.json`), deterministic canonical selection (`.generated.md` > `*-ssot*.md` > active `status: current` > shorter path; only high-similarity pairs eligible), disk-existence validation before emitting rules (`crates/vox-doc-pipeline/src/claims/consolidation.rs`), loop guards against existing `/archive/* /retired/ 301` rules, and idempotent `301` redirects in `docs-astro/public/_redirects`.
- [x] **ORG-02**: Implement deterministic lifecycle classification & demotion (`vox audit docs --triage-lifecycle [--apply]`) across the **505** `.md`/`.mdx` files in `docs/src/architecture/` (`477` top-level) and `docs/src/adr/`: demote dated sprint plans (`2026-MM-DD-*`), historical spikes/outcomes, and superseded docs to `status: "research"` (`internals: true`, URLs remain reachable so internal links stay valid, `noindex` set; `legacy`/`deprecated` semantics and `page-status.test.mjs` untouched). Protect active SSOTs, `layers.toml`-referenced docs, and direct curated `docs/src/.well-known/llms.txt` targets (`llms.spec.ts:172-180`), reporting any stale protected page explicitly for manual replacement.
- [x] **ORG-03**: Burn down the **775** actual grandfathered deficits in `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (`README: 3`, `adr: 47`, `dated: 252`, `arch-other: 313`, `other: 160` on `origin/main`) with before/after per-category reporting (distinguishing fixed vs. demoted/excluded): run `vox audit docs --heal-retired --apply` on eligible active paths, fix the 3 unresolved `README.md` mentions directly, and triage/remediate the `299` `adr/` + dated-file deficits that `is_autofix_eligible_path` (`openwiki_heal.rs:956-976`) intentionally skips — tightening `corpus-ratchet.v1.json` downward (`--tighten-baseline`) while keeping reader-facing `baseline.v1.json` at `0`.
- [x] **ORG-04**: Harden the **existing** startup background KB reindexer in `crates/vox-orchestrator-d/src/daemon_steps/run.rs:182-198` (adding `.vox/worktree-setup.marker` isolation awareness and routing `VOX_DISABLE_AUTO_KB_REINDEX` via `vox_config` / registry instead of raw env read) and extend it with a bounded single-slot coalesced `HEAD`-change & staleness-queue refresh (queue cap = `1`, `2s` debounce, capped exponential backoff `<= 5m`, cancellation token on daemon shutdown) delegated through `vox-orchestrator-mcp` (zero new crate deps on `vox-orchestrator-d`; preserve all `DAEMON_STEPS` unit tests in `daemon_steps/mod.rs:195-290`).

### Conflict-Free Scheduled CI, Clavis LLM Self-Heal & `voxlang.org` Deploy Loop (`CI`)

- [x] **CI-01**: Redesign `.github/workflows/docs-drift-refresh.yml` to eliminate multi-week merge conflicts on `contracts/reports/docs-freshness/ledger.v1.json` (`7.1 MB` on `origin/main`), keep `docs-astro/src/utils/docs-freshness.mjs` and `docs-astro/tests/build-output/llms.spec.ts:104-166` in lockstep, fix `docs-freshness.mjs:60-71` so missing ledger entries always return `state: 'unanchored'` (never fake `'verified'`, with a unit test locking this honesty invariant), watch **`contracts/reports/docs-freshness/ledger.v1.json`** specifically (not wildcard `contracts/reports/docs-freshness/**`) in `.github/workflows/docs-deploy.yml`, and use `SSOT_AUTOREGEN_TOKEN` only where bot pushes must trigger `docs-deploy.yml` (documenting `GITHUB_TOKEN` non-triggering behavior and loop prevention).
- [x] **CI-02**: Upgrade `.github/workflows/docs-self-heal.yml` (adding `persist-credentials: false` on checkout) into a least-privilege two-job workflow under a dedicated single-writer `concurrency:` group: a read-only verification/eval job plus a guarded Draft-PR job triggered strictly on `schedule`/`workflow_dispatch` (never untrusted fork PRs). Provision LLM credentials solely by passing GitHub Actions secret env (`OPENROUTER_API_KEY` / `GEMINI_API_KEY`) into `vox-secrets`'s documented env backend (`VOX_SECRETS_BACKEND=env_only`, zero direct env reads in consumer crates, all calls via `vox_actor_runtime::llm`), enforce bounded token/cost budget and single-writer `<= 3` open `bot/doc-self-heal-*` Draft PRs (human merge triggers `docs-deploy.yml` on `main`), zero auto-merge, and persist refreshed `llm-verify-cache.v1.json` + `bot-metrics.v1.json`. Update `crates/vox-cli/tests/ci_workflow_contract.rs` (both `docs_drift_refresh_opens_draft_pr_only` and `self_heal_has_no_write_job`), `docs_system_parity.rs`, and `docs-system-ssot.md:151` prose deliberately.
- [x] **CI-03**: All workflow policy guards pass: `timeout-minutes: 30`, `concurrency:` with `cancel-in-progress: true`, `main`-only cache-save (`vox ci cache-key-lint`), `workflow-policy-guard`, `docs_system_parity`, and `secret-env-guard`.
- [x] **CI-04**: `docs-astro` Starlight build (`pnpm --dir docs-astro build`), sidebar organization (`Internals` separation for `research`/`roadmap` pages), `starlight-links-validator`, offline `lychee`, `node --test "docs-astro/tests/unit/*.test.mjs"` (including `page-status.test.mjs`), and build-output Playwright specs (including `llms.spec.ts` and `honesty.spec.ts`) pass cleanly against the reorganized corpus.

### Doubt-Driven Development & Live Mutation Closed-Loop Proof (`DDD`)

- [x] **DDD-01**: Every non-trivial phase artifact undergoes fresh-context Doubt-Driven Development (`CLAIM` -> `EXTRACT` -> adversarial `DOUBT` -> interactive cross-model offer -> `RECONCILE` -> `STOP`, `<= 3` cycles per unit), recorded in `.planning/workstreams/openwiki-autonomous-docs-v127/DOUBT-RECONCILIATION.md`.
- [x] **DDD-02**: Separate deterministic local proof from live GitHub integration verification: `crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs` runs un-mocked on an isolated temp git repo injecting (a) a code signature & line-number shift across two git commits, (b) a retired symbol in active prose, (c) a contradicted numeric/behavioral prose claim with real on-disk AST evidence spans, and (d) a dated stale architecture plan + real duplicate doc page — proving Tier-1 auto-fence/anchor heal (`#L` links and `[path:Lstart-Lend]` citations), Tier-2 4-gate section rewrite (`SectionRewriteTarget` patching actual prose, not footer notes), local `BotMetricsLedger` `<= 3` Draft-PR spec generation, `status: "research"` demotion to `Internals`, and loop-free `301` `_redirects` consolidation. Real GitHub PR/workflow behavior is verified separately via `docs-self-heal.yml` / `docs-drift-refresh.yml` dry-run/dispatch receipts.
- [x] **DDD-03**: Touch-scoped CLI, MCP, and Axis GUI parity checks pass (`OpenWikiHealStudio` / `DocReader` Vitest, Rust nextest on touched crates, `vox-arch-check` noting pre-existing `vox-orchestrator-mcp` `max_loc`, `vox ci secret-env-guard`, `vox-code-audit` `llm_provider_call`, `vox ci ssot-drift`, `vox-doc-pipeline --lint-only`, `vox ci doctest-md --strict`).
- [x] **DDD-04**: `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md` and `docs/src/architecture/docs-system-ssot.md` match exact shipped reality (`0` aspirational claims, `0` reader-facing deficits) and emit `contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json`.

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
| HEAL-01 | Phase 717 | Complete |
| HEAL-02 | Phase 717 | Complete |
| HEAL-03 | Phase 717 | Complete |
| HEAL-04 | Phase 717 | Complete |
| BENCH-01 | Phase 718 | Complete |
| BENCH-02 | Phase 718 | Complete |
| BENCH-03 | Phase 718 | Complete |
| BENCH-04 | Phase 718 | Complete |
| WIKI-01 | Phase 719 | Complete |
| WIKI-02 | Phase 719 | Complete |
| WIKI-03 | Phase 719 | Complete |
| WIKI-04 | Phase 719 | Complete |
| ORG-01 | Phase 720 | Complete |
| ORG-02 | Phase 720 | Complete |
| ORG-03 | Phase 720 | Complete |
| ORG-04 | Phase 720 | Complete |
| CI-01 | Phase 721 | Complete |
| CI-02 | Phase 721 | Complete |
| CI-03 | Phase 721 | Complete |
| CI-04 | Phase 721 | Complete |
| DDD-01 | Phase 722 | Complete |
| DDD-02 | Phase 722 | Complete |
| DDD-03 | Phase 722 | Complete |
| DDD-04 | Phase 722 | Complete |

**Coverage:**
- v12.7 requirements: 24 total
- Mapped to phases: 24
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-25*
*Last updated: 2026-12-25 after Doubt Cycle 1 reconciliation (12/12 findings folded)*
