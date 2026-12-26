---
title: "Self-Maintaining & Evidence-Cited Documentation Engine SSOT (2026)"
description: "Canonical architecture and operational contract for Vox's self-maintaining subsystem hubs, source-anchored crate API generators, zero-deficit freshness gates, evidence-cited LLM claim verification, and guarded self-healing draft-PR bot."
category: "Architecture SSOTs"
status: "current"
topic: "doc-pipeline"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "crates/vox-doc-pipeline/src/pipeline/openwiki.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_symbols.rs"
  - "crates/vox-doc-pipeline/src/claims/resolver.rs"
  - "crates/vox-doc-pipeline/src/claims/gate.rs"
  - "crates/vox-doc-pipeline/src/claims/consolidation.rs"
  - "crates/vox-doc-pipeline/src/claims/lifecycle.rs"
  - "crates/vox-doc-pipeline/src/claims/llm_verifier.rs"
  - "crates/vox-doc-pipeline/src/claims/self_heal_bot.rs"
  - "crates/vox-doc-pipeline/src/claims/golden_mine.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs"
  - "crates/vox-orchestrator-mcp/src/openwiki_llm.rs"
  - "crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs"
  - "crates/vox-cli-research/src/audit_claim_judge.rs"
  - "crates/vox-cli-ci/src/crate_api_docs.rs"
---

# Self-Maintaining & Evidence-Cited Documentation Engine SSOT (2026)

<!-- kb:summary -->
Vox's Self-Maintaining Documentation Engine treats `docs/src/` (the Starlight site on `voxlang.org`) as the single canonical OpenWiki documentation database on Vox and resolves external repositories from `<canonical_docs_root>/` (`docs/src/` -> `docs/` -> root Markdown). It couples deterministic AST/source extraction (`#Lstart-Lend` anchors, reverse-dependent tables, and `vox-diagram` topologies) with an honest ground-truth claim resolver (`vox-graph-reader` symbol checks, `catalog.toml` bundles, `vox-cli` registry groups, real path existence), a zero-deficit reader-facing baseline plus full-corpus shrink-only ratchet, an evidence-cited LLM claim verifier, and a guarded self-healing pipeline.
<!-- /kb:summary -->

## Architecture Overview

```vox-diagram
graph {
    direction: down
    node layers: "docs/src/architecture/layers.toml + Cargo.toml + source ASTs"
    node wiki: "vox ci wiki-sync (subsystems/*.generated.md + in-place docs/src/ openwiki:auto)"
    node api_sync: "vox ci crate-api-sync (docs/src/api/*.generated.md)"
    node drift_wf: "docs-drift-refresh.yml (--since-commit Tier-1 + ledger.v1.json merge-queue)"
    node org: "vox audit docs --triage-lifecycle & --consolidate-duplicates"
    node lint: "vox ci ssot-drift & vox-doc-pipeline --lint-only"
    node deploy: "docs-deploy.yml -> voxlang.org (Starlight)"
    node verify: "docs-self-heal.yml (VOX_SECRETS_BACKEND=env_only --verify-llm)"
    node drafts: "open-self-heal-draft-prs (scripts/docs-fix-drafts.vox, <= 3 Draft PRs)"
    layers -> wiki
    layers -> api_sync
    wiki -> drift_wf
    api_sync -> lint
    drift_wf -> lint
    org -> lint
    lint -> deploy
    lint -> verify
    verify -> drafts
}
```

## Five Pillars of Self-Maintaining & Evidence-Cited Documentation

### 1. Deep Source-Anchored Crate API Reference

`vox ci crate-api-sync [--write]` (`crates/vox-cli-ci/src/crate_api_docs.rs` + `crates/vox-doc-pipeline/src/pipeline/openwiki_symbols.rs`) walks each workspace crate's `src/lib.rs` (or `src/main.rs`) and its declared `pub mod` submodule files (`src/<mod>.rs`, `src/<mod>/mod.rs`) to emit:

- **`## Dependency Topology`**: Validated `vox-diagram` graph (`direction: right`) showing direct workspace dependencies and reverse dependents.
- **`## Reverse Dependents (Used By)`**: Cross-linked table of consumer crates computed via `compute_reverse_dependents`.
- **`### Deep Public Symbols (Source-Anchored)`**: Signatures, doc summaries, and 1-based `#L<start>-L<end>` source links.

### 2. L0–L5 Subsystem Atlas, In-Place Living Regions & Commit-Range Anchor Healing

`vox ci wiki-sync [--write]` (`crates/vox-doc-pipeline/src/pipeline/openwiki.rs` + `openwiki_inplace.rs` + `openwiki_heal.rs`) maintains Vox's canonical `docs/src/` architecture corpus deterministically with zero LLM calls:

- **L0–L5 Subsystem Hubs**: Parses `docs/src/architecture/layers.toml` and synthesizes 7 deterministic pages under `docs/src/architecture/subsystems/` (`index.generated.md` plus `l0-pure-types.generated.md` through `l5-binaries.generated.md`) with VoxDiagram topologies and crate budget tables (`Fan-In Cap`, `LoC Baseline`).
- **In-Place `openwiki:auto` Living Regions (`sync_canonical_docs_auto_regions`)**: Scans canonical `docs/src/**/*.{md,mdx}` pages (excluding `archive/`, `openwiki/`, `.well-known/`, `SUMMARY.md`, and `*.generated.md`) and refreshes fenced living regions in place while preserving 100% of surrounding human prose. Markdown (`.md`) pages use HTML comment fences (`<!-- openwiki:auto:start id="..." -->` / `<!-- openwiki:auto:end -->`), while MDX (`.mdx`) pages use MDX v3 JSX comment fences (`{/* openwiki:auto:start id="..." */}` / `{/* openwiki:auto:end */}`). CommonMark blockquote-aware `CodeFenceTracker` protects illustrative markers inside fenced code blocks, and malformed, unclosed, nested, or unknown markers fail loudly with `file:line` diagnostics before mutating disk. Canonical Vox `wiki-sync` never creates `docs/src/openwiki/` or `docs/wiki/`.
- **Commit-Range Dual Anchor Healing (`--since-commit <sha>`)**: `vox ci wiki-sync --write --since-commit <sha>` invokes `heal_tier1_deterministic_with_range` / `check_or_heal_git_diff_anchors` to resolve changed Rust/source files across `<sha>..HEAD` on clean checkouts and repair shifted Markdown line-range links (`#Lstart-Lend`) and bracket evidence citations (`[path:Lstart-Lend]`) in human prose via `AnchorIndex::from_snapshot_filtered`, skipping `openwiki:auto` blocks and fenced code blocks.
- **External-Repo Polyglot Fallback (`--polyglot`)**: Polyglot five-layer pages (`vox ci wiki-sync --polyglot`) target external repositories via `openwiki_pages_rel` (`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs`): an existing `docs/wiki/` is kept for back-compat, otherwise `docs/src/openwiki/` when `docs/src/` exists, otherwise `docs/openwiki/`. The scan has no file or entry caps; layer tables over 400 rows split into a rollup index plus per-module detail pages with depth-aware source anchors. MCP `wiki_*` actions share this engine (`crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`), and `wiki_sync` runs inside `vox ci ssot-drift` with `VOX_AUTO_HEAL=1` support.

### Live OpenWiki Pipeline Entrypoints (Auto-Synced)

<!-- openwiki:auto:start id="openwiki-engine-anchors" -->
```vox-diagram
graph {
    direction: right
    node openwiki: "openwiki.rs (Facade & Hubs)"
    node openwiki_inplace: "openwiki_inplace.rs (In-Place Sync)"
    node openwiki_polyglot: "openwiki_polyglot.rs (5-Layer Polyglot)"
    node openwiki_heal: "openwiki_heal.rs (Tier-1 & Tier-2 Heal)"
    openwiki -> openwiki_inplace
    openwiki -> openwiki_polyglot
    openwiki -> openwiki_heal
    openwiki_inplace -> openwiki_polyglot
    openwiki_heal -> openwiki_inplace
    openwiki_heal -> openwiki_polyglot
}
```

| Kind | Module | Symbol | Source Anchor |
|---|---|---|---|
| `fn` | `openwiki` | `parse_layers_toml` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L92`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L92) |
| `fn` | `openwiki` | `source_anchor_markdown` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L170-L187`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L170-L187) |
| `fn` | `openwiki` | `extract_deep_crate_symbols` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L192`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L192) |
| `fn` | `openwiki` | `compute_reverse_dependents` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L301`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L301) |
| `fn` | `openwiki` | `render_crate_dependency_diagram` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L337`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L337) |
| `fn` | `openwiki` | `render_subsystem_layer_diagram` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L367`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L367) |
| `fn` | `openwiki` | `generate_subsystem_hubs` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L392-L463`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L392-L463) |
| `fn` | `openwiki_inplace` | `is_marker_syntax_error` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L42-L44`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L42-L44) |
| `fn` | `openwiki_inplace` | `step` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L100-L153`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L100-L153) |
| `fn` | `openwiki_inplace` | `is_in_fence` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L157-L159`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L157-L159) |
| `fn` | `openwiki_inplace` | `sync_canonical_docs_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L1416`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L1416) |
| `fn` | `openwiki_inplace` | `sync_canonical_docs_auto_regions_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L1425`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs#L1425) |
| `fn` | `openwiki_polyglot` | `extract_openwiki_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L135-L167`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L135-L167) |
| `fn` | `openwiki_polyglot` | `merge_openwiki_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L171`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L171) |
| `fn` | `openwiki_polyglot` | `extract_polyglot_wiki_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L402`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L402) |
| `fn` | `openwiki_polyglot` | `render_polyglot_openwiki_pages` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1740`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1740) |
| `fn` | `openwiki_polyglot` | `render_polyglot_openwiki_pages_at` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1748`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1748) |
| `fn` | `openwiki_polyglot` | `openwiki_pages_rel` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2027-L2035`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2027-L2035) |
| `fn` | `openwiki_polyglot` | `openwiki_pages_dir` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2039-L2041`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2039-L2041) |
| `fn` | `openwiki_polyglot` | `openwiki_init` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2066`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2066) |
| `fn` | `openwiki_polyglot` | `openwiki_build` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2074`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2074) |
| `fn` | `openwiki_polyglot` | `openwiki_build_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2084`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2084) |
| `fn` | `openwiki_polyglot` | `openwiki_status` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2209`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2209) |
| `fn` | `openwiki_polyglot` | `openwiki_diff` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2264`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2264) |
| `fn` | `openwiki_polyglot` | `openwiki_diff_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2273`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2273) |
| `fn` | `openwiki_heal` | `resolve_git_changed_files_since` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L126`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L126) |
| `fn` | `openwiki_heal` | `resolve_blast_radius` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L248`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L248) |
| `fn` | `openwiki_heal` | `resolve_blast_radius_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L264`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L264) |
| `fn` | `openwiki_heal` | `build` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L589-L591`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L589-L591) |
| `fn` | `openwiki_heal` | `from_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L593-L595`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L593-L595) |
| `fn` | `openwiki_heal` | `from_snapshot_filtered` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L600`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L600) |
| `fn` | `openwiki_heal` | `repair_shifted_line_anchors_in_markdown` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L667`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L667) |
| `fn` | `openwiki_heal` | `repair_shifted_line_anchors_with_index` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L942`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L942) |
| `fn` | `openwiki_heal` | `check_or_heal_git_diff_anchors` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1217`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1217) |
| `fn` | `openwiki_heal` | `check_or_heal_git_diff_anchors_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1235`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1235) |
| `fn` | `openwiki_heal` | `heal_tier1_deterministic` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1339`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1339) |
| `fn` | `openwiki_heal` | `heal_tier1_deterministic_with_range` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1359`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1359) |
| `fn` | `openwiki_heal` | `render_unified_diff` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1605-L1647`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1605-L1647) |
| `fn` | `openwiki_heal` | `verify_tier2_candidate_four_gates` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1654`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1654) |
| `fn` | `openwiki_heal` | `extract_cited_numbers_from_evidence` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1890`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1890) |
| `fn` | `openwiki_heal` | `synthesize_line_scoped_fix` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1943`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L1943) |
| `fn` | `openwiki_heal` | `is_autofix_eligible_path` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2010-L2030`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2010-L2030) |
| `fn` | `openwiki_heal` | `plan_retired_symbol_fixes` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2081`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2081) |
| `fn` | `openwiki_heal` | `apply_retired_symbol_fixes` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2157`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2157) |
| `fn` | `openwiki_heal` | `derive_doc_subsystem` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2189-L2230`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2189-L2230) |
| `fn` | `openwiki_heal` | `synthesize_grounded_prose_patch` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2232`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2232) |
| `fn` | `openwiki_heal` | `apply_heal_patch_to_file` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2313`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2313) |
| `fn` | `openwiki_heal` | `demote_doc_to_legacy` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2328-L2330`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2328-L2330) |
| `fn` | `openwiki_heal` | `demote_doc_to_legacy_with_target` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2334`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2334) |
| `fn` | `openwiki_heal` | `extract_enclosing_prose_section` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2410`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2410) |
| `fn` | `openwiki_heal` | `synthesize_section_scoped_prose_heal` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2546`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2546) |
| `fn` | `openwiki_heal` | `synthesize_section_scoped_prose_heal_from_markdown` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2574`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs#L2574) |
<!-- openwiki:auto:end -->

### 3. Honest Ground-Truth Resolution, Lifecycle Triage, Consolidation, Ratchet & KB Auto-Refresh

- **Canonical Corpus (`docs/src/` on `voxlang.org`)**: Vox hosts all OpenWiki features in-place inside `docs/src/` (never a separate `docs/wiki/` or `docs/src/openwiki/` tree); external repositories discover `<canonical_docs_root>/` (`docs/src/`, else `docs/`, else root Markdown).
- **Honest Ground-Truth Registry (`crates/vox-doc-pipeline/src/claims/resolver.rs`)**: Zero hardcoded crate alias lists. Resolves crates solely from `crates/*/Cargo.toml`, distribution bundles from `crates/vox-plugin-catalog/catalog.toml`, multi-repo entries from `.vox/repositories.yaml`, deleted crates via `RETIRED_CRATE_REPLACEMENTS`, CLI commands strictly against active `vox-cli` parent/leaf paths in `contracts/cli/command-registry.yaml`, file paths by exact disk existence, and `RustSymbol` paths via `vox-graph-reader` AST extraction and module/re-export scanning.
- **Role-Aware Extraction (`crates/vox-doc-pipeline/src/claims/extractor.rs`)**: Historical, archive (`/archive/`), `legacy`, `deprecated`, `archived`, `research`, and `roadmap` documents downgrade extracted tokens to `MentionRole::Mentions`; `status: "current"` active docs remain `Prescribes`.
- **Lifecycle Triage & Demotion (`crates/vox-doc-pipeline/src/claims/lifecycle.rs`)**: `vox audit docs --triage-lifecycle [--apply]` classifies stale historical/dated `architecture/` and superseded `adr/` docs and demotes eligible pages to `status: "research"` (routing to Starlight `Internals` with `noindex` while leaving `docs-astro/src/utils/page-status.mjs` `legacy`/`deprecated` handling untouched). Canonical SSOTs, `canonical-map.v1.yaml` entries, `layers.toml` hubs, pinned hubs, and `.well-known/llms.txt` targets are protected from automatic demotion.
- **Dynamic Loop-Free Duplicate Consolidation (`crates/vox-doc-pipeline/src/claims/consolidation.rs`)**: `vox audit docs --consolidate-duplicates` discovers duplicate clusters, verifies no redirect cycles or `/archive/*` wildcard loops exist, and manages `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS` / `# END OPENWIKI-CONSOLIDATED-REDIRECTS` `301` rules idempotently in `docs-astro/public/_redirects`. `docs-astro/scripts/setup-content.mjs`, `docs-astro/src/utils/sidebar.mjs`, and `docs-astro/src/utils/page-index.mjs` all omit managed redirect sources from the Starlight mirror, sidebar, and page index.
- **Zero-Deficit Baseline, Shrink-Only Ratchet & 5-Category Burn-Down**: `contracts/reports/docs-freshness/baseline.v1.json` remains ratcheted to **0 grandfathered reader-facing deficits** (`[]`), while non-reader-facing active `docs/src/` pages and root guides (`README.md`, `AGENTS.md`) are gated by `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (`evaluate_corpus_ratchet`). `vox audit docs --ratchet-report` emits a 5-category burn-down (`README`, `adr`, `dated`, `arch-other`, `other`) distinguishing fixed active prose from demoted/excluded deficits. `vox audit docs --write-findings` writes live UTC timestamps to `contracts/reports/docs-freshness/{findings,metrics}.v1.json`, and `vox audit docs --update-ledger` updates `contracts/reports/docs-freshness/ledger.v1.json`.
- **Daemon Coalesced KB Auto-Refresh (`vox-orchestrator-d` + `crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs`)**: `vox-orchestrator-d` runs a bounded single-slot coalesced refresher with exponential backoff that re-indexes the repo KB on git `HEAD` change or staleness. Controlled via `VOX_DISABLE_AUTO_KB_REINDEX` (`vox_config`), with strict worktree isolation (`WorktreeKbIsolationMode` inspecting `.vox/worktree-setup.marker` and `.git` `gitdir:` `/worktrees/` paths so unstamped secondary worktrees never spawn and stamped isolated worktrees skip `~/.vox/library`).

### 4. Evidence-Cited Advisory Claim Verifier & Human-Attested Golden Gate

`vox audit docs --verify-llm`, `vox audit docs --audit-golden-set`, `vox audit docs --attest-golden-set`, and `vox audit docs --eval-golden-drift` (`crates/vox-doc-pipeline/src/claims/llm_verifier.rs`, `self_heal_bot.rs`, `golden_mine.rs`, and `crates/vox-orchestrator-mcp/src/openwiki_llm.rs`) enforce:

- **Pure Traits + Shared Clavis-Gated Async Implementations**: `ClaimEntailmentJudge` and `SectionProseRewriter` are pure traits in `vox-doc-pipeline`; concrete Clavis-gated async-safe implementations (`LlmEntailmentJudge`, `LlmSectionProseRewriter`) live in `crates/vox-orchestrator-mcp/src/openwiki_llm.rs` (routing exclusively through `vox_actor_runtime::llm::llm_chat`, shared by MCP `wiki_heal_scan` and re-exported by `crates/vox-cli-research/src/audit_claim_judge.rs`).
- **Grounded Offline Baseline & Path-Jailed Evidence Spans**: `verify_claim_grounded` resolves anchors against ground truth (retired symbols become `Drifted` cited to `retired-symbols.v1.yaml`; existing files/crates remain `Uncertain` offline without claiming `Verified`). Before invoking an entailment judge or prose rewriter, `load_evidence_spans_jailed` slices real on-disk lines inside the repository root and fails closed on path traversal (`../`), symlinks escaping root, self-citations, or out-of-range line spans.
- **Citation & Cache Hygiene**: Every `Verified` or `Drifted` verdict requires a valid non-self `[path:Lstart-Lend]` citation (`is_valid_line_range_citation`, `!is_doc_self_citation`); `LlmVerifyCache::purge_invalid_or_self_citing` strips invalid legacy entries. Verdicts cache by `(claim_hash, symbol_span_hash)` in `contracts/reports/docs-freshness/llm-verify-cache.v1.json`. Failed-judge fallbacks are never cached (`!is_failed_judge_fallback`), a `dirty: bool` guard prevents unnecessary writes when nothing changed, and per-run `DocVerifyBudget` delta caps enforce `--verify-max-claims` and `--verify-max-tokens`.
- **Tamper-Evident Golden Drift Benchmark (v2)**: `vox audit docs --mine-golden-drift <patch>` mines unlabeled pairs from `git log -p`; `--audit-golden-set` validates deterministic resolver behavior and emits a human-review packet; `--attest-golden-set` stamps `human:<handle>-<YYYY-MM-DD>` together with tamper-evident `case_sha256` digests. `evaluate_golden_set_v2` requires unweakened thresholds (`MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, `false_positive_rate <= 10%`) on verified human-attested cases before licensing autonomous Draft-PR creation.

### 5. Guarded Self-Healing Draft-PR Bot & Two-Job CI Workflow

`.github/workflows/docs-self-heal.yml`, `vox audit docs --self-heal-plan` / `--open-draft-prs` / `--sync-bot-metrics`, and `vox run scripts/docs-fix-drafts.vox` (`crates/vox-doc-pipeline/src/claims/self_heal_bot.rs`) enforce:

- **Least-Privilege Two-Job `docs-self-heal.yml` Architecture**: Triggers strictly on `schedule` and `workflow_dispatch` (never `pull_request` / `pull_request_target`) with `persist-credentials: false` and `VOX_SECRETS_BACKEND=env_only`:
  - **`verify-claims-readonly`** (`contents: read` only): Runs `--eval-golden-drift` and bounded `--verify-llm` (`--verify-max-claims`, `--verify-max-tokens`) and uploads `llm-verify-cache.v1.json` as a build artifact.
  - **`open-self-heal-draft-prs`** (`contents: write`, `pull-requests: write`): Restores the validated cache artifact, authenticates pushes via `gh auth setup-git`, reconciles live PR outcomes via `--sync-bot-metrics`, runs `scripts/docs-fix-drafts.vox` when `promotion_eligible == 'true'` to open/update `<= 3` `bot/doc-self-heal-<subsystem>` Draft PRs (zero auto-merge), and acts as the single writer of `contracts/reports/docs-freshness/bot-metrics.v1.json` and `llm-verify-cache.v1.json` onto `--draft` branch `bot/docs-self-heal-state`.
  - Meanwhile, `.github/workflows/docs-drift-refresh.yml` handles daily conflict-free deterministic `--since-commit` Tier-1 living-region/anchor syncs, `ledger.v1.json`, `findings.v1.json`, `metrics.v1.json`, `test-inventory.v1.json`, and curated `llms.txt` on `bot/docs-drift-refresh` (enqueued into `main-merge-queue` via `SSOT_AUTOREGEN_TOKEN` with `--draft` fallback), plus isolated `--draft` `.lycheeignore` triage proposals on `bot/docs-lychee-triage`.
- **Benchmark Gate & Cold-Start Auto-Pause**: `run_self_heal_bot_check` refuses to stage Draft PRs unless the v2 golden benchmark licenses the bot. `BotMetricsLedger` caps concurrent open bot branches at `MAX_CONCURRENT_BOT_DRAFT_PRS = 3`, updates existing subsystem branches in place, maintains cold-start `is_auto_paused() == false` while `accepted_prs + rejected_prs < 5`, and auto-pauses once `>= 5` human PR outcomes drop rolling acceptance precision below `80%`.
- **In-Place `SectionRewriteTarget` Prose Diffs & Surgical Retired-Symbol Fixes**: `synthesize_section_scoped_prose_heal` replaces only the drifted enclosing prose section in place (`SectionRewriteTarget`, zero `"- Grounded heal note:"` footer appends) and verifies all 4 gates (`verify_tier2_candidate_four_gates`: RewriteGuard, DocLint, VoxDiagram, Doctest) plus post-patch entailment check rejecting `Drifted` verdicts (`None` and `Uncertain` do not reject). `vox audit docs --heal-retired` (dry run; `--apply` writes) applies exact single-line retired-crate replacements (`exact_retired_crate_replacement`) while excluding ADRs, changelogs, and ISO-dated docs (`is_autofix_eligible_path`).
- **Approved-Only Local Application (`wiki_heal_approve`)**: Staged `kb_heal_proposals` enter `"pending"` status; `vox ci wiki-sync --auto-apply` only applies proposals with `status == "approved"` set via MCP `wiki_heal_approve` (exposed in Axis GUI `OpenWikiHealStudio` / `OpenWikiDiffPane`).
- **Path Scope & Pre-PR Verification**: Only `docs/src/**` prose files may be patched (`*.generated.md`, `docs/src/archive/**`, `.rs`, `.vox`, `Cargo.toml`, and `contracts/**` are rejected by `validate_bot_target_path`), and every candidate patch passes `validate_bot_patch_scope_and_gates` before staging in an isolated temporary git worktree.
