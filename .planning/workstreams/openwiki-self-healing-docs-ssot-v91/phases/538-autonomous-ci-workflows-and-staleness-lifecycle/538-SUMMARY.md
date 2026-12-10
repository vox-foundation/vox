---
phase: 538-autonomous-ci-workflows-and-staleness-lifecycle
workstream: openwiki-self-healing-docs-ssot-v91
status: completed
completed_at: "2026-12-09T21:48:00Z"
---

# Phase 538 Summary: Autonomous CI Drift Refresh, PR Blast-Radius & Self-Heal Verification Loop

## What Changed

- **`.github/workflows/docs-drift-refresh.yml`, `.github/workflows/docs-self-heal.yml` & `scripts/docs-fix-drafts.vox`:**
  - Repaired `docs-drift-refresh.yml` to execute `vox audit docs --update-ledger --write-findings` and `vox ci wiki-sync --write`, enforcing `<= 3` open `bot/doc` draft PRs, rejecting `docs/src/archive/` and non-doc files, and never calling `pr merge` or `--auto`.
  - Kept `docs-self-heal.yml` strictly read-only (`permissions: contents: read`) running `openwiki_e2e_integration`, `vox audit docs --eval-golden-drift`, and `vox audit docs --verify-llm` (`BotMetricsLedger` precision checks).
  - Synced `crates/vox-cli/src/commands/ci/docs_system_parity.rs` and `crates/vox-cli/tests/ci_workflow_contract.rs` in lockstep.
- **`crates/vox-doc-pipeline/src/claims/reverse_index.rs` & `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`:**
  - Expanded `ReverseIndex::build` to cover active `status == "current"` `docs/src/architecture/` SSOTs and added `PrImpactReport::merge_ast_blast_radius`.
  - Added `check_or_heal_git_diff_anchors` (zero-LLM shifted `#Lstart-Lend` detection/repair) and `demote_doc_to_legacy_with_target` (`status: "legacy"` + `superseded_by`).
- **`crates/vox-search/src/kb_staleness.rs`:**
  - Added `collect_repo_staleness_queue` (ranking overdue `review_by` / hash-jittered `verified_at` active docs by `usage.max(1) * days_overdue`, excluding `status: "legacy"`) and `demote_docs_batch`.
- **`crates/vox-cli/src/commands/ci/{run_body_helpers/ssot_drift.rs,run_body.rs,pre_push.rs}`, `crates/vox-cli-research/src/audit.rs` & `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`:**
  - Wired `check_or_heal_git_diff_anchors` into `ssot-drift` (`wiki_sync`, using sanctioned `vox_git::read_only`), `wiki-sync --write`, and `pre-push`, plus `--pr-impact`, `--staleness-queue`, `--demote-legacy`, and MCP `wiki_staleness_queue` / `wiki_heal_demote`.
- **Axis GUI (`crates/vox-gui/ui/src/components/surfaces/DocReader/{docReaderHelpers.ts,DocReader.tsx,DocReaderPanels.tsx,OpenWikiHealStudio.tsx,DocReader.test.tsx}`):**
  - Replaced hardcoded `docs/wiki/` tile navigation with `pg.doc_path` routing, added 1-click `Scan & Propose Heals` (`wiki_heal_scan`), and wired `wiki_staleness_queue` + `superseded_by` legacy demotion into `DocReaderHealthPanel` and `OpenWikiHealStudio`.

## Verification Highlights

- `cargo test -p vox-doc-pipeline --lib`: `177 passed; 0 failed` (includes `test_reverse_index_includes_architecture_pages_and_merges_ast_blast_radius` and `check_or_heal_git_diff_anchors_reports_drift_or_repairs_inplace`).
- `./target/debug/vox-arch-check`: `exit 0` (`0` errors; `ssot_drift.rs` uses sanctioned `vox_git::read_only`).
