---
phase: 536-uncapped-polyglot-openwiki-and-tier1-ast-heal
workstream: openwiki-self-healing-docs-ssot-v91
status: completed
completed_at: "2026-12-09T21:48:00Z"
---

# Phase 536 Summary: Uncapped In-Place Living Code-to-Docs Sync & Unified CLI/MCP/GUI Engine

## What Changed

- **`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs`:**
  - Added canonical docs-root discovery (`openwiki_pages_rel` / `openwiki_pages_dir`) preferring existing `docs/wiki` (legacy back-compat), then `docs/src/openwiki` (Starlight/`voxlang.org`), then `docs/openwiki` (external polyglot repos), guaranteeing zero separate `docs/wiki/` folder on Vox.
  - Removed `MAX_SCAN_FILES = 6_000`, `MAX_ENTRIES_PER_LAYER = 60`, and `layers.toml` `.take(40)` truncation caps in favor of `ignore::WalkBuilder` traversal (excluding build/vendor/third-party trees) and hierarchical module rollup sub-pages (`> 400` rows split into `<stem>/<slug>.md` with orphaned sub-page pruning on write).
  - Upgraded polyglot extraction across Rust, TypeScript/JS, Python, Go, Vox, and SQL to consume `vox-graph-reader` AST line spans (`start_line..end_line`), signatures, docstrings, Leiden communities (`cluster_nodes`), and `Code <-> Doc <-> Decision` cross-edges (`materialize_cross_edges`).
- **`crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`:**
  - Unified zero-LLM Tier-1 deterministic healing (`heal_tier1_deterministic`) across canonical discovered docs roots and nested `<stem>/<slug>.md` sub-pages, repairing shifted `#Lstart-Lend` anchors, symbol signatures, and `<!-- openwiki:auto:start -->` fences in-place while preserving human prose outside fences.
- **`crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`:**
  - Deleted the 1-node placeholder stub generator and delegated all `wiki_init`, `wiki_build`, `wiki_status`, `wiki_diff`, `wiki_sync`, and `wiki_heal_tier1` actions to the shared `vox-doc-pipeline` engine, emitting `doc_path` per page for Axis GUI navigation.

## Verification Highlights

- `cargo test -p vox-doc-pipeline --lib`: `177 passed; 0 failed` (covering `openwiki_polyglot` uncapped snapshots, graph-reader multi-line AST spans, sub-page pruning, and `openwiki_heal` Tier-1 nested sub-page repair).
- `cargo test -p vox-graph-reader --lib`: `98 passed; 0 failed` (1-based AST spans, signatures, docstrings, and polyglot cross-edges).
- `test ! -d docs/wiki`: `exit 0` (zero `docs/wiki/` directory created on Vox).
- `./target/debug/vox-arch-check`: `exit 0` (`0` errors).
