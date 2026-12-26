---
phase: 719-inplace-living-wiki-and-anchors
plan: 01
status: complete
requirements:
  - WIKI-01
  - WIKI-02
  - WIKI-03
  - WIKI-04
---

# Phase 719 Plan 01 Summary — In-Place `docs/src/` Living OpenWiki Regions & Commit-Range Tier-1 Anchor Healing

## What Was Built
- **Task 1 (`openwiki_inplace.rs`, `openwiki_polyglot.rs`):** CommonMark blockquote-depth-aware `CodeFenceTracker`, HTML (`.md`) vs MDX v3 JSX (`.mdx`) `openwiki:auto` parser with fail-loud `file:line` diagnostics (rejecting malformed/duplicate/unclosed/nested/mismatched/unknown/inline/cross-delimiter markers and `{/* ... */}` in `.md` / `<!-- ... -->` in `.mdx`), two-pass sync engine with 5 fast Vox SSOT renderers + 6 lazy polyglot/source-scoped renderers, normalized `file-symbols:` targets, exact `Test / Other` layer row arithmetic (`total = 123` crates), fence-safe `merge_openwiki_auto_regions`, and snapshot-reusing `openwiki_build_with_snapshot` / `openwiki_diff_with_snapshot`.
- **Task 2 (`openwiki_heal.rs`, `openwiki_heal_tests.rs`, `openwiki.rs`):** `resolve_git_changed_files_since` (`sanitized_git_command` with `-c core.quotePath=false`, `git cat-file -e`, `git merge-base --is-ancestor`, empty-range no-op, warn+skip vs `--strict`), filtered `AnchorIndex::from_snapshot_filtered` with ambiguity tracking, dual-syntax `#Lstart-Lend` + `[path:Lstart-Lend]` byte-offset non-clobbering repair (skipping fenced code blocks and `openwiki:auto` regions, CRLF-preserving, strict symbol matching without English-word or catch-all YAML fallbacks), early SHA validation & dry-run preview in `heal_tier1_deterministic_with_range`, and single `&PolyglotWikiSnapshot` reuse.
- **Task 3 (`cmd_enums.rs`, `run_body.rs`, `pre_push.rs`, `ssot_drift.rs`, `scripts/ssot-regen.vox`):** Added `--since-commit <SHA>` and `--strict` to `vox ci wiki-sync`, dropped the `layers.toml` mutual-exclusion guard, added canonical `--json` support, preflighted `openwiki:auto` marker syntax before mutating shifted anchors, surfaced warnings instead of dropping them, wired parameterless in-place sync into `ssot_drift.rs` (`wiki_sync` stage), and kept literal-argv `ssot_regen_parity` green.
- **Task 4 (5 canonical `docs/src/` pages + API sync):** Embedded live `openwiki:auto` regions into `expl-architecture.md`, `where-things-live.md`, `docs-system-ssot.md` (§3 before §4), `openwiki-self-healing-docs-ssot-2026.md`, and `tut-knowledgebase-and-openwiki.mdx` (MDX JSX comments), regenerated stale `docs/src/api/{vox-cli-research,vox-doc-pipeline,vox-orchestrator-mcp}.generated.md`, and healed shifted Rust symbol anchors in `self-healing-openwiki-and-docs-reality-findings-2026.md`.
- **Doubt Cycle 4 (`258d4d90-384a-4909-888c-ed0c2095f3cf`):** Fixed all 12 findings (10 fully resolved in code/docs; multi-line `regen([...])` and `openwiki-engine-anchors` end-line estimator noted as deferred trade-offs; `.mdx` workflow staging covered by Phase 721 Task 3).

## Verification
- `cargo test -p vox-doc-pipeline`: `217` unit + `4` + `1` + `5` integration = `227 passed; 0 failed`
- `cargo test -p vox-cli --lib canonical_wiki_sync_runs_hubs`: `1 passed; 0 failed`
- `cargo test -p vox-cli --lib wiki_sync_stage_auto_heals`: `1 passed; 0 failed`
- `cargo test -p vox-cli --lib real_tree_regen_parity`: `1 passed; 0 failed`
- `cargo test -p vox-cli --lib real_tree_docs_system_ssot_parity`: `1 passed; 0 failed`
- `cargo test -p vox-cli --test v91_self_healing_openwiki_e2e_proof`: `1 passed; 0 failed`
- `cargo clippy --no-deps -p vox-doc-pipeline -p vox-cli-ci -p vox-cli -- -D warnings`: exit `0`
- `vox ci wiki-sync --write` / `vox ci wiki-sync` / `vox ci wiki-sync --json` / `vox ci wiki-sync --since-commit HEAD --strict`: exit `0`
- `vox ci check-links`: `9618` checked, PASS
- `vox-doc-pipeline --lint-only`: PASS
- `vox audit docs --check-drift`: PASS
- `CI=1 vox ci ssot-drift`: PASS (`crate-api-sync OK (121 crates)`, `wiki_sync OK`, `docs-reality-audit verify OK`, `nested SSOT guards OK`)
- `vox-arch-check`: exit `0`
- `test ! -d docs/wiki && test ! -d docs/src/openwiki`: PASS
