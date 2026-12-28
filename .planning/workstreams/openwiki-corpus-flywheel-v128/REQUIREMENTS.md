# Requirements: Corpus-Wide OpenWiki Flywheel, Before/After Audit Telemetry, Evidence-Rich NLI & Live Cloud Verification (`v12.8`)

**Defined:** 2026-12-27 (Reconciled after Cycle 1 4-lane fresh-context 5-axis adversarial DDD audit)
**Workstream:** `openwiki-corpus-flywheel-v128`
**Branch / Worktree:** `feat/openwiki-corpus-flywheel-v128` (`/Users/brbrainerd/dev/vox-wt-openwiki-v127`, off `origin/main` @ `a0f32ec8b`)

## v12.8 Requirements (`24` total)

### Before/After Audit Telemetry & Trust-Boundary Hardening (`AUDIT`)
- [x] **AUDIT-01**: Deterministic `vox audit docs --snapshot-out <FILE>` and `--compare-before <BEFORE> --compare-after <AFTER>` (`schema_version: 1`) emitting JSON + Markdown deltas with fixed corpus denominators, two-pass multiset deficit matching (`fixed_in_active_prose`, `demoted_to_research`, `consolidated_redirect`, `newly_introduced`), stripped wall-clock timestamps, and incompatible-version rejection.
- [x] **AUDIT-02**: Capture and commit immutable `contracts/reports/docs-freshness/audit-baseline-v128-before.v1.json` plus a live cloud "Before" `docs-self-heal.yml` (`dry_run=true`) dispatch receipt before functional phase changes land.
- [x] **AUDIT-03**: Decompose `audit.rs`, `self_heal_bot.rs`, `openwiki_inplace.rs`, and `openwiki_heal.rs` into `<400`-non-blank-LOC submodules (`arch/god_object` clean) and harden `CR-15` Job 2 (`original_hash`, `section_edit` recompute, 4-gate + body `verify_section_rewrite` re-run, `isDraft` guard, `0`/`1` numeric wildcard fix, `ref: ${{ github.sha }}`, SHA-pinned `taiki-e/install-action` & `docs-quality.yml`, `github.token` on `--draft` lanes, MCP `"init"`/`"add"` confinement, `lychee-triage.vox` DNS validation).
- [x] **AUDIT-04**: Add `JudgeFailureKind` + `JudgeRunDiagnostics` counters and defaulted `fn judge_detailed` on `ClaimEntailmentJudge` (preserving `fn judge` signature compatibility) with zero silent `None` swallows.

### Fail-Closed Anchor Hasher, Cached 1-Hop AST/Contract Spans & Fenced NLI (`NLI`)
- [x] **NLI-01**: Fix `hasher.rs` fail-closed (no `"nonexistent"` hack, no silent `Cargo.toml` fallback on missing files, no string-literal hashing of unresolved `RustSymbol`), ban cross-doc `docs/**/*.md(x)` evidence, enforce git-tracked source/contract allowlist + dotfile/key/DB denylist + `vox_secrets` scrub before LLM egress.
- [x] **NLI-02**: Cache container-qualified `ImplType::method` + 1-hop AST spans and multi-KB YAML contract block spans (`command-registry.yaml`, `tool-registry.canonical.yaml`, `env-vars.v1.yaml`) once on `GroundTruthRegistry` (`O(1)` lookup, replacing 25-line `file_head` fallbacks).
- [x] **NLI-03**: System-role + randomized nonce XML prompt fencing, unclosed-`<think>` rejection + escape-aware balanced JSON scanner, paid-only `classifier_primary -> classifier_fallback` failover (no `:free` `free_floor` repo-code egress!), `15s` per-tier timeout, and full `LlmResponse.usage` token budget accounting across retries.
- [x] **NLI-04**: Require lexical symbol/identifier overlap when inheriting enclosing section/frontmatter `code_anchors:` for inline-anchorless claims; achieve `>= 50%` decisive (`Verified` + `Drifted`) verdicts on the fixed anchored-claim denominator while preserving Golden Drift Eval v2 (`>= 80%` precision, `<= 10%` FPR, `>= 50` human-attested).

### Decoupled Blast-Radius Priority, Anti-Starvation Cursor & Bounded State Union (`BLAST`)
- [x] **BLAST-01**: Keep `vox-doc-pipeline` free of `vox-search` (`0` new crate edges) via `VerifyRunOptions` (`since_commit` git blast radius at Tier 0 + caller-computed `kb_staleness` priority scores at Tier 1 + round-robin cursor at Tier 2).
- [x] **BLAST-02**: Fail-closed bounded cache loading (`<= 8 MiB`, `<= 20,000` entries), `--paths` archive/generated exclusion enforcement, evidence-digest + `JUDGE_CACHE_SCHEMA_VERSION` cache key, dead-claim GC on full scans, and frozen cursor on `unconfigured_provider` / 100% transport outages.
- [x] **BLAST-03**: Read `origin/bot/docs-self-heal-state` `llm-verify-cache.v1.json` in Job 1 strictly via bounded `git show` (`<= 8 MiB`), union-merge valid entries with `main`, and re-extract claims at `HEAD` requiring exact `(doc_path, line, claim_hash, symbol_span_hash)` + deterministic citation match before `--write-patch-plan` synthesizes any patch.
- [x] **BLAST-04**: Wrap MCP `inspect_openwiki_summary` and `execute_openwiki_mcp_action` in `tokio::task::spawn_blocking`, short-circuit `repo_status` via cached manifest metadata, and reuse a single `PolyglotWikiSnapshot` across `execute_openwiki_mcp_action` and `run_canonical_wiki_sync`.

### Surgical Reader Enrollment & Fast Contract-Indexed `openwiki:auto` (`ENROLL`)
- [x] **ENROLL-01**: Switch `ledger.rs` to `vox_kb_facets::frontmatter_yaml`, initialize auto-enrolled anchors with `verified_hash = "unverified-enrolled"`, and build `vox ci wiki-sync --enroll-anchors [--write]` (zero-contract-churn flag on `CiCmd::WikiSync`, raw line-span YAML splice preserving BOM/CRLF/comments, kept out of `ssot_drift_stages()`, enrolling `>= 90 / 180` reader pages — achieved `162 / 179`). Also align `documentation-governance.md` with `doctest.rs` (`vox:skip` ban).
- [x] **ENROLL-02**: Add fast contract-indexed (`needs_polyglot = false`) parameterized `openwiki:auto` region families (`crate-overview:<crate>`, `cli-subcommand:<prefix>`, `mcp-tools:<prefix>`, `env-vars:<prefix>` allowing uppercase prefixes), escape `{`/`}`/`<`/`>` for `.mdx` cells, and summarize `openwiki-canonical-regions-catalog` above `25` regions.
- [x] **ENROLL-03**: Declare `code_anchors` + facets in `docs-astro/src/content.config.ts`, ignore enrollment commit subjects in `git-dates.mjs` & `prune.rs`, and embed `openwiki:auto` regions across `>= 60 / 180` reader pages (achieved `80 / 179`).
- [x] **ENROLL-04**: Verify `vox ci pre-push` fast-tier `< 60s` (`52.7s`), `vox-doc-pipeline --lint-only`, `llms.spec.ts`, `dates.spec.ts`, and `pnpm --dir docs-astro build` all green.

### Unified Starlight Slugs, Active-Prose Ratchet Burn-Down, Lane-3 Triage & EOF Scaffolding (`TRIAGE`)
- [x] **TRIAGE-01**: Unify `.generated` slugs across `consolidation.rs`, `llms_verified.rs`, `doc-slug.mjs`, and `sidebar.mjs`; rewrite managed `_redirects` links in `remark-doc-links.mjs`, exclude them in `gate.rs`, demote retired duplicates (`<= 1,500` CF rule cap + collision check), route `apply_lifecycle_demotions` through `validate_jailed_doc_path`, fix `honesty.spec.ts` / `llms.spec.ts`, and rename misleading `docs-deploy.yml:112` step.
- [x] **TRIAGE-02**: Enforce one global `MAX_CONCURRENT_BOT_DRAFT_PRS = 3` cap across all bot Draft lanes (`self-heal > triage > scaffold`, including `lychee-triage`); add isolated Lane 3 (`bot/docs-corpus-triage`, `GITHUB_TOKEN`, `--draft`, age-gated `>= 45d`) inside `docs-drift-refresh.yml`; register in `docs-system-ssot.md` + `docs_system_parity.rs`.
- [x] **TRIAGE-03**: Implement `--scaffold-undocumented` (`CR-15` split) appending grounded, 4-gate-verified, `docs_cli_claims`-checked starter sections at EOF of existing reader hubs (zero new orphan files, zero `kb-facet-backlog` edits, zero `vox:skip`), and burn `corpus-ratchet.v1.json` `317 -> < 150` with `>= 50%` `fixed_in_active_prose` while reader `baseline.v1.json == 0`.
- [x] **TRIAGE-04**: Surface reader enrollment %, NLI decisive rate, blast-radius Tier-0 queue depth, and scaffold proposals in Axis `OpenWikiHealStudio` with Vitest coverage.

### Live Cloud `workflow_dispatch` Proof & Final DDD Gate (`LIVE`)
- [x] **LIVE-01**: Complete final `code-reviewer`, `security-auditor` (`728-SECURITY.md`, ASVS L1, `threats_open: 0`), and `codex exec` cross-model review over `origin/main..HEAD`; update `openwiki-self-healing-docs-ssot-2026.md` & `docs-system-ssot.md` to match shipped `v12.8`.
- [x] **LIVE-02**: Merge `v12.8` PR onto `main` and dispatch live `docs-drift-refresh.yml` + `docs-self-heal.yml` (`dry_run=true` & bounded `dry_run=false`), fixing any cloud-runner defects until `conclusion: success`.
- [x] **LIVE-03**: Verify `docs-deploy.yml` onto `https://voxlang.org` (`smoke.spec.ts` green) and confirm zero Draft-PR CI stampedes (`GITHUB_TOKEN` on drafts).
- [x] **LIVE-04**: Commit `audit-baseline-v128-after.v1.json` + `contracts/reports/v128-openwiki-before-after-proof.v1.json` with real Run IDs and monotonic Before → After deltas, and archive `v12.8`.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| AUDIT-01..04 | Phase 723 | Complete |
| NLI-01..04 | Phase 724 | Complete |
| BLAST-01..04 | Phase 725 | Complete |
| ENROLL-01..04 | Phase 726 | Complete |
| TRIAGE-01..04 | Phase 727 | Complete |
| LIVE-01..04 | Phase 728 | Complete |
