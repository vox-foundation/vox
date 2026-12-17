---
phase: 538-autonomous-ci-workflows-and-staleness-lifecycle
workstream: openwiki-self-healing-docs-ssot-v91
milestone: v9.1
status: planned
---

# Phase 538 Context: Autonomous CI Drift Refresh, PR Blast-Radius & Staleness/Demotion Lifecycle

## Goal

Repair the broken documentation CI workflows while preserving the strict read/write permission split enforced by `ci_workflow_contract.rs`, wire zero-LLM `git diff` AST blast-radius anchor healing and prose impact reporting into `vox ci ssot-drift` / `pre-push` and `vox audit docs --pr-impact`, and expose `review_by` usage-weighted staleness queues and `status: "legacy"` (`superseded_by`) demotion across CLI, MCP, and Axis `OpenWikiHealStudio` (`CI-LOOP-01..04`).

## Observed `HEAD` Baseline vs Open Gaps

- **`CI-LOOP-01` (Broken at `HEAD`):** `.github/workflows/docs-drift-refresh.yml` invokes `./target/debug/vox audit docs-reality` (a nonexistent CLI subcommand) without `--write-findings`, and `docs_system_parity.rs:149` + `ci_workflow_contract.rs:933` lock in the broken `"docs-reality --update-ledger"` substring. Its staging allowlist also omits Tier-1 auto-healed `docs/src/**` and `bot-metrics.v1.json`.
- **`CI-LOOP-02` (Placeholder at `HEAD`):** `.github/workflows/docs-self-heal.yml` runs only `cargo test -p vox-doc-pipeline --test openwiki_e2e_integration` (with unpinned `actions/checkout@v7` and raw `apt-get`), never invoking live AST/NLI claim verification, `evaluate_code_anchor_benchmark`, or `BotMetricsLedger` precision checks (`auto_pause < 0.80`). `scripts/docs-fix-drafts.vox` still comments on v1 golden drift and needs `--draft` branch-cap (`<= 3`) check coverage.
- **`CI-LOOP-03` (Partial at `HEAD`):** `ssot_drift.rs` `wiki_sync` checks only `generate_subsystem_hubs` (ignoring shifted `#Lstart-Lend` anchors and `openwiki:auto` fences in impacted docs), and `ReverseIndex` in `reverse_index.rs` filters exclusively to `is_reader_facing_page` without merging `resolve_blast_radius` AST symbol impacts.
- **`CI-LOOP-04` (Unwired at `HEAD`):** `crates/vox-search/src/kb_staleness.rs` implements `compute_review_by_date`, `build_verification_queue`, and `demote_to_legacy_markdown(md, superseded_by)`, but CLI, MCP, and GUI (`DocReaderPanels.tsx` `kb-verify-stale-btn` + `OpenWikiHealStudio.tsx`) are not wired to it, and `OpenWikiHealStudio.tsx:177` still hardcodes `docs/wiki/${pg.rel_path}`.

## Architectural Decisions

- **D-01 — Lockstep CI workflow & parity contract repair (`CI-LOOP-01`, `CI-LOOP-02`):** Update `docs-drift-refresh.yml`, `docs_system_parity.rs`, and `ci_workflow_contract.rs` together so `docs-drift-refresh.yml` runs `./target/debug/vox audit docs --update-ledger --write-findings` and `./target/debug/vox ci wiki-sync --write`, stages `contracts/reports/docs-freshness/{ledger,findings,metrics,external-links,bot-metrics}.v1.json`, `.lycheeignore`, and Tier-1 healed non-archive `docs/src/**` into `--draft` PRs (`<= 3` bot branches, zero `pr merge`/`--auto`), while `docs-self-heal.yml` stays strictly `contents: read` (no `pull-requests: write`, no `stage-draft-prs`) and executes OpenWiki AST/NLI verification, golden drift eval, and `BotMetricsLedger` precision checks.
- **D-02 — Zero-LLM AST blast-radius in `ssot-drift` / `pre-push` & `--pr-impact` (`CI-LOOP-03`):** Add `check_or_heal_git_diff_anchors` in `openwiki_heal.rs` and invoke it inside `ssot_drift.rs` (`wiki_sync` stage, preserving `scripts/ssot-regen.vox` stage-argv parity!) and `pre_push.rs` so `git diff` source edits auto-heal shifted `#Lstart-Lend` anchors locally (`auto_heal == true`) and fail/report in CI; expand `ReverseIndex` across all active `status: "current"` pages and merge `resolve_blast_radius` AST symbol hits into `vox audit docs --pr-impact`.
- **D-03 — End-to-end `review_by` staleness queue & `superseded_by` legacy demotion (`CI-LOOP-04`):** Add `collect_repo_staleness_queue` and `demote_docs_batch` in `vox-search/src/kb_staleness.rs`; expose `--staleness-queue` and `--demote-legacy <PATH> [--superseded-by <TARGET>]` in `vox audit docs`; expose `wiki_staleness_queue` and `superseded_by`-aware `wiki_heal_demote` (accepting `proposal_id` or `doc_path`/`doc_paths`) in `repo_catalog_tools.rs` (keeping `kb_tools/library.rs` untouched to honor `AP-15`); and wire `DocReaderPanels.tsx` + `OpenWikiHealStudio.tsx` (fixing `pg.doc_path` routing and adding 1-click `Scan & Propose Heals`).

## Constraints & Invariants

- **`AP-15` Guard:** Never add `std::fs`, `tokio::fs`, `File::open`, or `read_to_string` above `#[cfg(test)]` in `crates/vox-orchestrator-mcp/src/kb_tools/library.rs`.
- **`ssot_regen_parity` Guard:** Do not add an unmatched `regen: Some(...)` argv in `ssot_drift.rs` unless `scripts/ssot-regen.vox` has the identical `regen([...])` call; fold zero-LLM diff anchor verification into the existing `wiki_sync` stage (`regen: Some(&["ci", "wiki-sync", "--write"])`) and `CiCmd::WikiSync`.
- **`ci_workflow_contract` Guard:** `.github/workflows/docs-self-heal.yml` must keep `permissions: contents: read` on the root and every job, with zero `contents: write`, zero `pull-requests: write`, and zero `stage-draft-prs` job name.
