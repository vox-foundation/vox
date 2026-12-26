---
phase: 720-corpus-reorg-demotion-and-ratchet
plan: 01
status: complete
requirements:
  - ORG-01
  - ORG-02
  - ORG-03
  - ORG-04
---

# Phase 720 Plan 01 Summary — Corpus Reorganization, Automated Demotion, Duplicate Consolidation & Ratchet Burn-Down

## What Was Built
- **Task 1 (`consolidation.rs`, `lifecycle.rs`, `extractor.rs`, `gate.rs`, `openwiki_heal.rs`):**
  - High-precision duplicate discovery (`discover_duplicate_clusters`), shared `starlight_doc_slug`, tier-`0..4` canonical ranking (`canon_doc` > `.generated.md` > active `*-ssot*`/`index.md` > active `status: current` > non-current real docs > redirect stubs), disk-existence check, wildcard-aware loop/chain guards, strict managed marker validation, and idempotent `# BEGIN/END OPENWIKI-CONSOLIDATED-REDIRECTS` writing to `docs-astro/public/_redirects`.
  - Deterministic `triage_corpus_lifecycle` across `docs/src/architecture/` (`505` files) and `docs/src/adr/` (`49` files), protecting true SSOT stems, `canonical-map.v1.yaml` `canon_doc`s, `layers.toml` paths and bare `.md`/`.mdx` filenames, and curated `docs/src/.well-known/llms.txt` targets; `demote_to_research_markdown` auto-inserts `training_rationale` when `training_eligible: true` and skips frontmatter-less files; `page_is_demoted_or_excluded` aligned with `claims/extractor.rs`; one-for-one `(page_path, raw_text)` counting + deduplication in `tighten_with_findings` and `compute_ratchet_burndown_report`.
  - Added negative/historical/planned framing guard in `plan_retired_symbol_fixes` (`openwiki_heal.rs`).
- **Task 2 (`vox-config`, `vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs`, `vox-orchestrator-d`):**
  - Registered `VOX_DISABLE_AUTO_KB_REINDEX` in `CONFIG_KEYS` (`ConfigClass::NodeLocal`, `gui: None`), added `auto_kb_reindex_enabled` and `detect_worktree_kb_isolation` (distinguishing git worktrees via `gitdir:` `/worktrees/` from submodules).
  - Implemented `KbRefreshCancelToken`, `KbAutoRefreshConfig`, overflow-safe `compute_exponential_backoff` (`<= 300s` total including error retry skipping extra debounce), `KbAutoRefreshHandle` (single-slot `AtomicBool` `cap = 1`, `shutdown()` drain), `GitExec` `head_commit`, `scoped_lexical_dir_for_repo` isolating both `IsolatedWorktree` and `UnstampedSecondaryWorktree`, `!isolated` guard in `ensure_kb_indexed_for_repo`, staleness logging + skip-when-unchanged cache, and `global_library_stamp` on `ensure_global_library_indexed`.
  - Hardened `vox-orchestrator-d` `step_server_state` (skipping poller on `DbConfig::Memory` fallback, missing `Subsystem::SearchIndex`, or stdio one-shot mode) and graceful cancellation/drain (`KbRefreshCancelOnDrop` + shutdown hook). All `DAEMON_STEPS` unit tests untouched.
- **Task 3 (`crates/vox-cli-research/src/audit.rs`):**
  - Replaced hardcoded duplicate stub with live `--consolidate-duplicates`, added `--triage-lifecycle [--apply]` and `--ratchet-report [--ratchet-before] [--ratchet-report-out]`, ordered triage/consolidation before `scan_corpus`/`--tighten-baseline`/`--ratchet-report`, fixed duplicate stdout JSON on `--ratchet-report --format json`, and added Phase 720 flags to `!only_pr_or_dod`.
- **Task 4 & Doubt Cycle 5 Remediation (`74f9d919-8374-4345-aa41-68d5aaf400f4`):**
  - Updated `docs-astro/scripts/setup-content.mjs` (+ `setup-content.test.mjs` test `(e)`) to omit the 5 consolidated redirect-stub routes from Starlight's mirror so Cloudflare Pages' `301` rules fire instead of being shadowed by static HTML; updated `docs/src/reference/cli.md:104` to avoid a broken link.
  - Restored `status: "current"` on 4 falsely demoted active docs (`037-tauri-convergence.md`, `adr-042-vox-populi-types.md`, `adr-043-quantized-safetensors-ondisk-format.md`, `cross-platform-guarantees-audit-and-enforcement-2026-06-15.md`), fixed 7 false `--heal-retired` prose lines (including `where-things-live.md` planned crate table and `how-to-train-mens-macos-metal.md`), and updated `model-orchestration-ssot-audit-2026.md` `training_rationale`.
  - Burned `corpus-ratchet.v1.json` down from **`775 -> 317`** (`317` unique fingerprints, `0` duplicates; `README: 3 -> 0`, `adr: 47 -> 4`, `arch-other: 313 -> 82`, `dated: 252 -> 89`, `other: 160 -> 142`; `64` fixed in active prose + `394` demoted/excluded; `baseline.v1.json: 0`).
  - Consolidated `4` duplicate clusters (`5` `301` rules in `docs-astro/public/_redirects`, idempotent on pass 2).
  - Synced `docs/src/api/vox-cli-research.generated.md` via `vox ci crate-api-sync --write`.

## Verification
- `setup-content.test.mjs`: `5/5`; `page-status.test.mjs`: `7/7`
- `vox-doc-pipeline --lib claims::`: `77/77`; `pipeline::openwiki_heal`: `24/24`
- `vox-config --lib`: `156/156`
- `vox-orchestrator-mcp --lib kb_tools::`: `32/32`
- `vox-orchestrator-d`: `52/52` (`39` lib + `10` bin + `3` `boot_profiles`)
- `vox-cli-research --lib phase_720_org_audit_tests`: `4/4`
- `clippy -D warnings` on `vox-doc-pipeline`, `vox-config`, `vox-orchestrator-mcp`, `vox-orchestrator-d`, `vox-cli-research`: exit `0`
- `baseline.v1.json == 0`, `corpus-ratchet.v1.json == 317` unique (`README == 0`), `phase-720-ratchet-burndown.v1.json` invariants valid
- `vox audit docs --check-drift`, `canonical-map-verify` (`18` domains), `llms-verified`, `check-links` (`9618` checked), `vox-doc-pipeline --lint-only`, `secret-env-guard`, `vox-arch-check`: all exit `0`.
