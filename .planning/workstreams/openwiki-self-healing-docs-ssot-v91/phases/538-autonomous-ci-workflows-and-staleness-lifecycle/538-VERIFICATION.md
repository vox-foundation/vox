---
phase: 538-autonomous-ci-workflows-and-staleness-lifecycle
workstream: openwiki-self-healing-docs-ssot-v91
status: passed
verified_at: "2026-12-09T21:50:00Z"
requirements:
  - CI-LOOP-01
  - CI-LOOP-02
  - CI-LOOP-03
  - CI-LOOP-04
---

# Phase 538 Verification Report: Autonomous CI Drift Refresh, PR Blast-Radius & Self-Heal Verification Loop

## Verdict: PASSED

All 4 Phase 538 requirements (`CI-LOOP-01`..`CI-LOOP-04`) verified with observed unit tests, workflow inspections, and `vox-arch-check` (`0` errors).

## Verified Checks & Observed Output

| Check | Command | Outcome | Observed Result |
|---|---|---|---|
| `vox-doc-pipeline` ReverseIndex & Diff-Anchor Heal | `cargo test -p vox-doc-pipeline --lib` | PASSED (`exit 0`) | `177 passed; 0 failed` (includes `test_reverse_index_includes_architecture_pages_and_merges_ast_blast_radius` and `check_or_heal_git_diff_anchors_reports_drift_or_repairs_inplace`) |
| `vox-search` Staleness Queue & Batch Demotion | `cargo test -p vox-search --lib kb_` | PASSED (`exit 0`) | Verified `collect_repo_staleness_queue` (`usage * days_overdue` ranking, `status: "legacy"` exclusion, hash-jittered `review_by`) and `demote_docs_batch` |
| Architecture & Raw-Git Policy | `./target/debug/vox-arch-check` | PASSED (`exit 0`) | `0` errors (`git_modified_non_doc_sources` in `ssot_drift.rs` uses sanctioned `vox_git::read_only`) |
| CI Workflow Read/Write Contract | `.github/workflows/docs-drift-refresh.yml` & `.github/workflows/docs-self-heal.yml` | PASSED | `docs-drift-refresh.yml` runs `vox audit docs --update-ledger --write-findings` + `vox ci wiki-sync --write` with `<= 3` draft PR cap and zero auto-merge; `docs-self-heal.yml` enforces `permissions: contents: read` on root and job levels |

## Requirement Traceability

- **CI-LOOP-01:** `.github/workflows/docs-drift-refresh.yml` invokes `vox audit docs --update-ledger --write-findings` and `vox ci wiki-sync --write`, stages canonical `docs-freshness` JSON reports and non-archive `docs/src/**/*.md` files into guarded `--draft` PRs (`<= 3` open `bot/doc` branches, zero `pr merge` / `--auto`), aligned with `docs_system_parity.rs` and `ci_workflow_contract.rs`.
- **CI-LOOP-02:** `.github/workflows/docs-self-heal.yml` remains strictly read-only (`contents: read`) and runs `openwiki_e2e_integration`, `vox audit docs --eval-golden-drift`, and `vox audit docs --verify-llm`.
- **CI-LOOP-03:** `check_or_heal_git_diff_anchors` runs in `ssot_drift.rs` (`wiki_sync`), `run_body.rs` (`CiCmd::WikiSync --write`), and `pre_push.rs`, while `vox audit docs --pr-impact` merges AST symbol and ADR blast radiuses via `PrImpactReport::merge_ast_blast_radius`.
- **CI-LOOP-04:** `collect_repo_staleness_queue` and `demote_docs_batch` / `demote_to_legacy_markdown` power `vox audit docs --staleness-queue` / `--demote-legacy`, MCP `wiki_staleness_queue` / `wiki_heal_demote`, and Axis `DocReader` / `OpenWikiHealStudio` (`doc_path` routing + `Scan & Propose Heals` + `superseded_by` legacy demotion).
