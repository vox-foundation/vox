---
phase: 723
plan: "01"
subsystem: openwiki-hardening-and-baseline
tags: [openwiki, decomposition, cr-15, sha-pinning, snapshot-delta, baseline]
status: complete
completed_at: "2026-12-27"
---

# Phase 723 Summary — Decomposition, CR-15/CI Hardening & Immutable v12.8 Baseline

## Waves Executed

- **Wave 723-A (`cf5b485d8`, 42 files):**
  - Decomposed `crates/vox-cli-research/src/audit.rs` (`4,640` LOC) into 12 cohesive submodules under `src/audit/`.
  - Decomposed `self_heal_bot.rs`, `openwiki_inplace.rs`, and `openwiki_heal.rs` into focused submodules (`< 400` non-blank prod LOC each).
  - Moved pure NLI prompt/reply helpers to `crates/vox-doc-pipeline/src/claims/llm_verifier.rs` and removed dead `demote_doc_frontmatter_to_legacy` in `repo_catalog_tools.rs`.
- **Wave 723-B (Security, CI Pins & Audit Telemetry):**
  - Hardened `CR-15` `load_self_heal_patch_plan` (`self_heal_staging.rs`) to verify `original_hash`, recompute `patched_markdown` from `section_edit` preserving LF/CRLF, reload `evidence_spans` from disk, and re-run 4-gate + `verify_section_rewrite` guards.
  - Closed the `0`/`1` numeric wildcard bypass in `tier2_gates.rs` and `kb_rewrite_guard.rs`; added `isDraft == false` force-push refusal (`self_heal_pr.rs`); keyed ephemeral CI staging off `from_patch_plan` (zero unregistered env vars).
  - SHA-pinned `taiki-e/install-action` in `.github/actions/setup-rust/action.yml` and floating tags + `persist-credentials: false` in `.github/workflows/docs-quality.yml`; pinned `ref: ${{ github.sha }}` in `docs-self-heal.yml` and moved Job 2 + `bot/docs-lychee-triage` to `github.token`; persisted `bot/docs-self-heal-state` via `--force-with-lease` without opening a nightly Draft PR; added `./target/debug/vox-doc-pipeline --lint-only` in `docs-drift-refresh.yml`.
  - Confined MCP `"init"`/`"add"` paths (`repo_catalog_tools.rs`) and hardened `scripts/lychee-triage.vox` DNS host validation.
  - Added `JudgeFailureKind`, `JudgeRunDiagnostics`, defaulted `ClaimEntailmentJudge::judge_detailed`, and `--snapshot-out` / `--compare-before` / `--compare-after` (`openwiki_snapshot.rs`, `snapshot_compare.rs`) with two-pass multiset deficit matching.
- **Wave 723-C (Live Cloud Dry-Run Fix & Idempotent Snapshots):**
  - Fixed `argv[0]` indexing defect in `scripts/docs-fix-drafts.vox` (discovered live in GitHub Actions run `52083775810` Job 2) — iteration now starts at `i = 1`, skips `"--"`, and adds `--self-test`.
  - Wired `OpenWikiAuditSnapshot::same_semantic_content` in `docs_openwiki.rs` to skip rewriting unchanged snapshot JSON files.

## Immutable Pre-Change Baseline (`audit-baseline-v128-before.v1.json`)

- `authored_reader_pages`: `179`
- `active_non_archive_pages`: `799`
- `openwiki_auto_reader_pages`: `2`
- `code_anchors_reader_pages`: `5`
- `baseline_deficits`: `0`
- `ratchet_deficits`: `317`
- `open_p0`: `0`, `open_p1`: `872`
- `redirects_rule_count`: `34`

## Live Cloud "Before" Dry-Run (`https://github.com/vox-foundation/vox/actions/runs/52083775810`)

- **Job 1 (`161046394901`, `verify-claims-readonly`):** `success` — `Golden Drift Eval v2`: `cases=89 (human=76, agent=13, pending=0), precision=100.0%, recall=74.6%, fp_rate=0.0%, promotion_eligible=true`; `LLM Claim Verifier OK`: `452 cached entries (hits: 309, misses: 480, tokens: 7707)`; wrote `25` passing 4-gate prose heal candidates to `patch-plan.v1.json`.
- **Job 2 (`161051436028`, `open-self-heal-draft-prs`):** Caught live `scripts/docs-fix-drafts.vox` `argv[0]` bug (`unknown flag '/home/runner/work/vox/vox/scripts/docs-fix-drafts.vox'`); checkout, artifact downloads, build, `--sync-bot-metrics --dry-run`, and persist step all passed. Fixed in Wave 723-C and verified locally via `docs-fix-drafts.vox -- --self-test`.

## Verification

- `vox-doc-pipeline --lib`: `232 passed; 0 failed`
- `vox-search --lib kb_rewrite_guard`: `5 passed; 0 failed`
- `vox-orchestrator-mcp --lib repo_catalog`: `8 passed; 0 failed`
- `vox-cli-research --lib audit::`: `36 passed; 0 failed`
- `vox-cli --test ci_workflow_contract`: `36 passed; 0 failed`
- `scripts/lychee-triage.vox -- --self-test`: `lychee-triage: self-test OK`
- `scripts/docs-fix-drafts.vox -- --self-test`: `docs-fix-drafts: self-test OK`
- `vox ci secret-env-guard`: `secret-env-guard OK`
- `cargo clippy --tests -- -D warnings` on touched Wave 723-B crates.
