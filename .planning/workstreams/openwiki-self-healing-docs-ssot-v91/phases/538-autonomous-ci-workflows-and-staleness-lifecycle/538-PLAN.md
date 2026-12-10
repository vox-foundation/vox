---
phase: 538-autonomous-ci-workflows-and-staleness-lifecycle
plan: 01
type: execute
wave: 1
depends_on:
  - 537-llm-nli-claim-verifier-and-tier2-prose-heal
files_modified:
  - .github/workflows/docs-drift-refresh.yml
  - .github/workflows/docs-self-heal.yml
  - scripts/docs-fix-drafts.vox
  - crates/vox-cli/src/commands/ci/docs_system_parity.rs
  - crates/vox-cli/tests/ci_workflow_contract.rs
  - crates/vox-doc-pipeline/src/claims/reverse_index.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal_tests.rs
  - crates/vox-search/src/kb_staleness.rs
  - crates/vox-cli/src/commands/ci/run_body_helpers/ssot_drift.rs
  - crates/vox-cli/src/commands/ci/run_body.rs
  - crates/vox-cli/src/commands/ci/pre_push.rs
  - crates/vox-cli-research/src/audit.rs
  - crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs
  - crates/vox-gui/ui/src/components/surfaces/DocReader/docReaderHelpers.ts
  - crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/DocReaderPanels.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.test.tsx
autonomous: true
requirements:
  - CI-LOOP-01
  - CI-LOOP-02
  - CI-LOOP-03
  - CI-LOOP-04
must_haves:
  truths:
    - "docs-drift-refresh.yml runs valid vox audit docs --update-ledger --write-findings and vox ci wiki-sync --write, staging canonical docs-freshness JSON reports and Tier-1 healed docs/src/** into guarded --draft PRs (<= 3 branches, never auto-merged), with docs_system_parity and ci_workflow_contract green."
    - "docs-self-heal.yml stays strictly read-only (contents: read) and runs OpenWiki AST/NLI claim verification, golden drift eval, and BotMetricsLedger precision checks (auto_pause < 0.80)."
    - "vox ci ssot-drift / pre-push auto-heals shifted #Lstart-Lend anchors and deterministic fences locally on git diff edits (reporting in CI), and vox audit docs --pr-impact surfaces AST symbol blast radiuses across all active current docs."
    - "kb_staleness review_by + usage * days_overdue queues and status: legacy (superseded_by) demotion work identically across CLI, MCP, and Axis DocReader / OpenWikiHealStudio (which navigates via doc_path rather than hardcoded docs/wiki/)."
  artifacts:
    - path: ".github/workflows/docs-drift-refresh.yml"
      provides: "Weekly/dispatched write-side ledger/findings/Tier-1 refresh opening guarded --draft PRs"
    - path: ".github/workflows/docs-self-heal.yml"
      provides: "Daily/dispatched strictly read-only OpenWiki AST/NLI + golden drift + BotMetricsLedger verifier"
    - path: "crates/vox-search/src/kb_staleness.rs"
      provides: "collect_repo_staleness_queue and demote_docs_batch lifecycle helpers"
    - path: "crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.tsx"
      provides: "doc_path-aware page navigation, 1-click Scan & Propose Heals, and superseded_by legacy demotion"
  key_links:
    - from: "crates/vox-cli/src/commands/ci/docs_system_parity.rs"
      to: ".github/workflows/docs-drift-refresh.yml"
      via: "GATE_PROBES needle audit docs --update-ledger"
    - from: "crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx"
      to: "crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs"
      via: "vox_repo_catalog_refresh wiki_staleness_queue, wiki_heal_scan, and wiki_heal_demote"
---

# Phase 538 Plan 01: Autonomous CI Drift Refresh, PR Blast-Radius & Staleness/Demotion Lifecycle

<objective>
Deliver `CI-LOOP-01..04` in two parallel waves (`Wave 1`: 3 disjoint lanes across CI workflows, `vox-doc-pipeline`, and `vox-search`; `Wave 2`: 2 disjoint lanes splitting Rust CLI/MCP wiring from TypeScript Axis GUI wiring).
</objective>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1 [PARALLEL-SAFE] [Wave 1 / Lane A]: Repair docs-drift-refresh.yml, docs-self-heal.yml & scripts/docs-fix-drafts.vox with workflow contract tests (D-01)</name>
  <files>.github/workflows/docs-drift-refresh.yml, .github/workflows/docs-self-heal.yml, scripts/docs-fix-drafts.vox, crates/vox-cli/src/commands/ci/docs_system_parity.rs, crates/vox-cli/tests/ci_workflow_contract.rs</files>
  <action>
    1. **RED:** Update `crates/vox-cli/tests/ci_workflow_contract.rs` (`docs_drift_refresh_opens_draft_pr_only` and `self_heal_has_no_write_job`) and `crates/vox-cli/src/commands/ci/docs_system_parity.rs` (`GATE_PROBES` entry `docs-drift-refresh`) to require:
       - `docs-drift-refresh.yml` contains `audit docs --update-ledger --write-findings` and `ci wiki-sync --write`, does NOT contain the broken subcommand `audit docs-reality`, stages `contracts/reports/docs-freshness/{ledger,findings,metrics,external-links}.v1.json`, `.lycheeignore`, and non-archive `docs/src/` Tier-1 updates while rejecting `docs/src/archive/` and non-doc source files, enforces `<= 3` open `bot/doc` draft branches, and never calls `pr merge` or `--auto`;
       - `docs-self-heal.yml` keeps `permissions: contents: read` on root and every job (no `contents: write`, no `pull-requests: write`, no `stage-draft-prs`), uses `./.github/actions/install-linux-system-deps` + `./.github/actions/setup-rust`, and runs `openwiki_e2e_integration`, `audit docs --eval-golden-drift`, and read-only `audit docs --verify-llm` + `BotMetricsLedger` precision verification.
       Run `timeout 900s cargo test -p vox-cli --test ci_workflow_contract` and observe RED failure against the current YAML files.
    2. **GREEN:** Update `.github/workflows/docs-drift-refresh.yml`, `.github/workflows/docs-self-heal.yml`, and `scripts/docs-fix-drafts.vox` (updating v2 golden drift comments and `--dry-run` / branch-cap check). Run `vox check scripts/docs-fix-drafts.vox` (or `cargo test -p vox-cli --test ci_workflow_contract`).
    3. Format touched `.rs` files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-cli --test ci_workflow_contract` and `timeout 900s cargo test -p vox-cli --lib docs_system_parity` pass.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 2 [PARALLEL-SAFE] [Wave 1 / Lane B]: Expand ReverseIndex AST blast-radius & add zero-LLM git-diff anchor check/heal in vox-doc-pipeline (D-02, D-03)</name>
  <files>crates/vox-doc-pipeline/src/claims/reverse_index.rs, crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs, crates/vox-doc-pipeline/src/pipeline/openwiki_heal_tests.rs</files>
  <action>
    1. **RED:** Add failing unit tests in `reverse_index.rs` and `openwiki_heal_tests.rs`:
       - `ReverseIndex::build` indexes active `status == "current"` `docs/src/architecture/` SSOT pages in addition to reader-facing pages, and `PrImpactReport::merge_ast_blast_radius` appends `cites_symbol:<sym>` and `governed_by_adr:<path>` matches from `BlastRadiusReport` into `affected_pages` and `markdown_comment`;
       - `check_or_heal_git_diff_anchors(repo_root, &changed_files, false)` returns an actionable drift error when a cited symbol's `#Lstart-Lend` span shifted in `changed_files`, while `check_or_heal_git_diff_anchors(repo_root, &changed_files, true)` repairs the shifted anchor in-place with `0` LLM calls;
       - `demote_doc_to_legacy_with_target(repo_root, doc_rel_path, Some("docs/src/adr/045.md"))` sets `status: "legacy"` and `superseded_by: "docs/src/adr/045.md"` without touching body text.
       Run `timeout 900s cargo test -p vox-doc-pipeline --lib reverse_index` and `timeout 900s cargo test -p vox-doc-pipeline --lib openwiki_heal` to observe RED failure.
    2. **GREEN:** Update `ReverseIndex::build` in `reverse_index.rs` to use `is_active_corpus_page` and add `merge_ast_blast_radius`. In `openwiki_heal.rs`, implement `check_or_heal_git_diff_anchors` and `demote_doc_to_legacy_with_target` (delegating `demote_doc_to_legacy` to it with `None`).
    3. Format changed `.rs` files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-doc-pipeline --lib reverse_index` and `timeout 900s cargo test -p vox-doc-pipeline --lib openwiki_heal` pass.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 3 [PARALLEL-SAFE] [Wave 1 / Lane C]: Add corpus-backed review_by staleness queue scanner & batch legacy demotion in vox-search (D-03)</name>
  <files>crates/vox-search/src/kb_staleness.rs</files>
  <action>
    1. **RED:** Add failing unit tests in `crates/vox-search/src/kb_staleness.rs`:
       - `collect_repo_staleness_queue_discovers_overdue_docs_and_ranks_by_usage_times_overdue`: creates a temp repo with `docs/src/` pages carrying explicit `review_by` / `verified_at` dates plus one `status: "legacy"` page, passes a `BTreeMap<String, u64>` usage map, and asserts `status: "legacy"` is excluded, hash-jittered `review_by` is computed when only `verified_at` is present, and overdue items sort descending by `usage.max(1) * days_overdue`;
       - `demote_docs_batch_writes_legacy_and_superseded_by_and_rejects_generated_or_escape`: verifies batch demotion updates frontmatter cleanly and refuses `..` traversal or `*.generated.md`.
       Run `timeout 900s cargo test -p vox-search --lib kb_staleness` and observe RED failure.
    2. **GREEN:** Implement `collect_repo_staleness_queue` (using `crate::kb_ids::KbCorpusManifest::discover_for_repo`) and `demote_docs_batch` in `kb_staleness.rs`.
    3. Format `crates/vox-search/src/kb_staleness.rs` with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-search --lib kb_staleness` passes.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 4 [PARALLEL-SAFE] [Wave 2 / Lane A]: Wire AST diff-anchor heal into ssot-drift/pre-push & wire staleness/demotion into CLI and MCP (D-02, D-03)</name>
  <files>crates/vox-cli/src/commands/ci/run_body_helpers/ssot_drift.rs, crates/vox-cli/src/commands/ci/run_body.rs, crates/vox-cli/src/commands/ci/pre_push.rs, crates/vox-cli-research/src/audit.rs, crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs</files>
  <action>
    1. **RED:** Add unit tests in `repo_catalog_tools.rs` asserting:
       - `action: "wiki_staleness_queue"` returns prioritized overdue `VerificationQueueItem` entries for a repo fixture;
       - `action: "wiki_heal_demote"` accepts direct `doc_path` (or `doc_paths` array) + `superseded_by` (as well as `proposal_id`), sets `status: "legacy"` and `superseded_by` in frontmatter, and triggers scoped KB reindex.
       Run `timeout 900s cargo test -p vox-orchestrator-mcp --lib repo_catalog_tools` and observe RED failure.
    2. **GREEN:**
       - In `ssot_drift.rs` (`wiki_sync` stage) and `run_body.rs` (`CiCmd::WikiSync` when `--write` is passed) plus `pre_push.rs` (fast changed-files check), invoke `vox_doc_pipeline::pipeline::openwiki_heal::check_or_heal_git_diff_anchors` on `git diff` modified non-doc source paths (auto-healing when `auto_heal`/`write` is true, reporting drift otherwise) while keeping `wiki_sync`'s `regen: Some(&["ci", "wiki-sync", "--write"])` unchanged so `real_tree_regen_parity` stays green.
       - In `audit.rs`, wire `resolve_blast_radius` + `merge_ast_blast_radius` into `--pr-impact`, and add `--staleness-queue` plus `--demote-legacy <PATH>` / `--superseded-by <TARGET>`.
       - In `repo_catalog_tools.rs`, add `"wiki_staleness_queue"` and upgrade `"wiki_heal_demote"` to support `proposal_id`, `doc_path`, `doc_paths`, and `superseded_by` via `vox_search::kb_staleness::demote_to_legacy_markdown` (do NOT touch `kb_tools/library.rs`).
    3. Format all 5 touched `.rs` files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-orchestrator-mcp --lib repo_catalog_tools`, `timeout 900s cargo test -p vox-cli --lib ssot_drift`, and `timeout 900s cargo test -p vox-orchestrator-mcp --lib kb_tools` (confirming `AP-15` remains green) pass.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 5 [PARALLEL-SAFE] [Wave 2 / Lane B]: Wire doc_path navigation, Scan & Propose Heals, staleness queue & superseded_by demotion in Axis GUI (D-03)</name>
  <files>crates/vox-gui/ui/src/components/surfaces/DocReader/docReaderHelpers.ts, crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx, crates/vox-gui/ui/src/components/surfaces/DocReader/DocReaderPanels.tsx, crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.tsx, crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.test.tsx</files>
  <action>
    1. **RED:** Update `DocReader.test.tsx` to assert:
       - Clicking an OpenWiki page tile in `OpenWikiHealStudio` calls `onSelectDocPath` with `pg.doc_path` (e.g. `docs/src/openwiki/interfaces-and-apis.md`), NEVER hardcoding `docs/wiki/${pg.rel_path}`;
       - Clicking `data-testid="openwiki-scan-propose-btn"` (`Scan & Propose Heals`) calls `vox_repo_catalog_refresh` with `{ action: 'wiki_heal_scan' }` and refreshes the staged proposals list;
       - Clicking `data-testid="kb-verify-stale-btn"` in `DocReaderHealthPanel` calls `vox_repo_catalog_refresh` with `{ action: 'wiki_staleness_queue' }`, renders returned overdue items (`priority_score`, `days_overdue`), and allows 1-click `Demote to Legacy` forwarding `{ action: 'wiki_heal_demote', doc_path, superseded_by }` when provided.
       Run `timeout 300s pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/DocReader/DocReader.test.tsx` and observe RED failures.
    2. **GREEN:** Add `doc_path?: string` to `OpenWikiPageSummaryDto` and `StalenessQueueItemDto` to `docReaderHelpers.ts`. Update `OpenWikiHealStudio.tsx` to navigate via `pg.doc_path ?? \`${wikiStatus?.wiki_dir ?? 'docs/openwiki'}/${pg.rel_path}\``, add the `Scan & Propose Heals` button (`wiki_heal_scan`), and support optional `superseded_by` input on demotion. Update `DocReader.tsx` and `DocReaderPanels.tsx` to fetch and render `wiki_staleness_queue` items with 1-click demotion.
  </action>
  <verify>`timeout 300s pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/DocReader/DocReader.test.tsx` passes 100%.</verify>
</task>

</tasks>
