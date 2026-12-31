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
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/contract_renderers.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_symbols.rs"
  - "crates/vox-doc-pipeline/src/claims/resolver.rs"
  - "crates/vox-doc-pipeline/src/claims/gate.rs"
  - "crates/vox-doc-pipeline/src/claims/consolidation.rs"
  - "crates/vox-doc-pipeline/src/claims/lifecycle.rs"
  - "crates/vox-doc-pipeline/src/claims/llm_verifier.rs"
  - "crates/vox-doc-pipeline/src/claims/wiki_enroll.rs"
  - "crates/vox-doc-pipeline/src/claims/self_heal_bot/mod.rs"
  - "crates/vox-doc-pipeline/src/claims/golden_mine.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs"
  - "crates/vox-doc-pipeline/src/pipeline/openwiki_heal/mod.rs"
  - "crates/vox-orchestrator-mcp/src/openwiki_llm.rs"
  - "crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs"
  - "crates/vox-cli-research/src/audit_claim_judge.rs"
  - "crates/vox-cli-research/src/audit/scaffold_cli.rs"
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

`vox ci wiki-sync [--write]` (`crates/vox-doc-pipeline/src/pipeline/openwiki.rs` + `openwiki_inplace/mod.rs` + `openwiki_heal/mod.rs`) maintains Vox's canonical `docs/src/` architecture corpus deterministically with zero LLM calls:

- **L0–L5 Subsystem Hubs**: Parses `docs/src/architecture/layers.toml` and synthesizes 7 deterministic pages under `docs/src/architecture/subsystems/` (`index.generated.md` plus `l0-pure-types.generated.md` through `l5-binaries.generated.md`) with VoxDiagram topologies and crate budget tables (`Fan-In Cap`, `LoC Baseline`).
- **In-Place `openwiki:auto` Living Regions (`sync_canonical_docs_auto_regions`)**: Scans canonical `docs/src/**/*.{md,mdx}` pages (excluding `archive/`, `openwiki/`, `.well-known/`, `SUMMARY.md`, and `*.generated.md(x)`) and refreshes fenced living regions in place while preserving 100% of surrounding human prose. Markdown (`.md`) pages use HTML comment fences (`<!-- openwiki:auto:start id="..." -->` / `<!-- openwiki:auto:end -->`), while MDX (`.mdx`) pages use MDX v3 JSX comment fences (`{/* openwiki:auto:start id="..." */}` / `{/* openwiki:auto:end */}`). Fast contract-indexed parameterized families (`crate-overview:<crate>`, `cli-subcommand:<prefix>`, `mcp-tools:<prefix>`, `env-vars:<prefix>` in `openwiki_inplace/contract_renderers.rs`, `needs_polyglot = false`, MDX-escaped, canonical path-jailed with bounded reads) power **80 / 179** (`44.7%`) authored reader pages without running full-repo polyglot scans. CommonMark blockquote-aware `CodeFenceTracker` protects illustrative markers inside fenced code blocks, and malformed, unclosed, nested, or unknown markers fail loudly with `file:line` diagnostics before mutating disk. Canonical Vox `wiki-sync` never creates `docs/src/openwiki/` or `docs/wiki/`.
- **Surgical Reader Anchor Enrollment (`vox ci wiki-sync --enroll-anchors [--write]`)**: `crates/vox-doc-pipeline/src/claims/wiki_enroll.rs` splices BOM/CRLF/comment-preserving `code_anchors:` (normalizing directory anchors to concrete files, rejecting `..`/absolute traversal, never emitting `code_anchors: null`) across **162 / 179** (`90.5%`) reader pages. Newly enrolled anchors seed with `verified_hash = "unverified-enrolled"` (even when absent from `ledger.v1.json`) while sparing pre-existing `Verified` curated `llms.txt` targets; synthetic structural fallback anchors carry `AnchorSource::Fallback` (`id: "fallback:..."`) and are excluded from enrollment telemetry.
- **Commit-Range Dual Anchor Healing (`--since-commit <sha>`)**: `vox ci wiki-sync --write --since-commit <sha>` invokes `heal_tier1_deterministic_with_range` / `check_or_heal_git_diff_anchors` to resolve changed Rust/source files across `<sha>..HEAD` on clean checkouts and repair shifted Markdown line-range links (`#Lstart-Lend`) and bracket evidence citations (`[path:Lstart-Lend]`) in human prose via `AnchorIndex::from_snapshot_filtered`, skipping `openwiki:auto` blocks and fenced code blocks.
- **External-Repo Polyglot Fallback (`--polyglot`)**: Polyglot five-layer pages (`vox ci wiki-sync --polyglot`) target external repositories via `openwiki_pages_rel` (`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs`): an existing `docs/wiki/` is kept for back-compat, otherwise `docs/src/openwiki/` when `docs/src/` exists, otherwise `docs/openwiki/`. Scoped `extract_polyglot_wiki_snapshot_for_paths` rejects parent traversal and symlinks escaping `repo_root`. MCP `wiki_*` actions share this engine inside `tokio::task::spawn_blocking` (`crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`), and Axis `OpenWikiHealStudio` surfaces bounded flywheel telemetry (enrollment %, living region %, NLI decisive rate, Tier-0 queue depth, scaffold proposals, and open Draft PRs).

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
| `fn` | `openwiki` | `parse_layers_toml` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L94`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L94) |
| `fn` | `openwiki` | `source_anchor_markdown` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L172-L189`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L172-L189) |
| `fn` | `openwiki` | `extract_deep_crate_symbols` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L194`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L194) |
| `fn` | `openwiki` | `compute_reverse_dependents` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L303`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L303) |
| `fn` | `openwiki` | `render_crate_dependency_diagram` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L339`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L339) |
| `fn` | `openwiki` | `render_subsystem_layer_diagram` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L369`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L369) |
| `fn` | `openwiki` | `generate_subsystem_hubs` | [`crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L394-L465`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki.rs#L394-L465) |
| `fn` | `openwiki_inplace` | `is_marker_syntax_error` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L51-L53`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L51-L53) |
| `fn` | `openwiki_inplace` | `sync_canonical_docs_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L211`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L211) |
| `fn` | `openwiki_inplace` | `sync_canonical_docs_auto_regions_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L220`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs#L220) |
| `fn` | `openwiki_polyglot` | `extract_openwiki_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L135-L167`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L135-L167) |
| `fn` | `openwiki_polyglot` | `merge_openwiki_auto_regions` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L171`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L171) |
| `fn` | `openwiki_polyglot` | `extract_polyglot_wiki_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L402-L404`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L402-L404) |
| `fn` | `openwiki_polyglot` | `extract_polyglot_wiki_snapshot_for_paths` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L408`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L408) |
| `fn` | `openwiki_polyglot` | `render_polyglot_openwiki_pages` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1783`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1783) |
| `fn` | `openwiki_polyglot` | `render_polyglot_openwiki_pages_at` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1791`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L1791) |
| `fn` | `openwiki_polyglot` | `openwiki_pages_rel` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2070-L2078`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2070-L2078) |
| `fn` | `openwiki_polyglot` | `openwiki_pages_dir` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2082-L2084`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2082-L2084) |
| `fn` | `openwiki_polyglot` | `openwiki_init` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2109`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2109) |
| `fn` | `openwiki_polyglot` | `openwiki_build` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2117`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2117) |
| `fn` | `openwiki_polyglot` | `openwiki_build_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2127`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2127) |
| `fn` | `openwiki_polyglot` | `openwiki_status` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2252`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2252) |
| `fn` | `openwiki_polyglot` | `openwiki_status_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2261`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2261) |
| `fn` | `openwiki_polyglot` | `openwiki_fast_manifest_status` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2318`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2318) |
| `fn` | `openwiki_polyglot` | `openwiki_diff` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2432`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2432) |
| `fn` | `openwiki_polyglot` | `openwiki_diff_with_snapshot` | [`crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2441`](../../../crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs#L2441) |
<!-- openwiki:auto:end -->

### 3. Honest Ground-Truth Resolution, Lifecycle Triage, Consolidation, Ratchet & KB Auto-Refresh

- **Canonical Corpus (`docs/src/` on `voxlang.org`)**: Vox hosts all OpenWiki features in-place inside `docs/src/` (never a separate `docs/wiki/` or `docs/src/openwiki/` tree); external repositories discover `<canonical_docs_root>/` (`docs/src/`, else `docs/`, else root Markdown).
- **Honest Ground-Truth Registry (`crates/vox-doc-pipeline/src/claims/resolver.rs`)**: Zero hardcoded crate alias lists. Resolves crates solely from `crates/*/Cargo.toml`, distribution bundles from `crates/vox-plugin-catalog/catalog.toml`, multi-repo entries from `.vox/repositories.yaml`, deleted crates via `RETIRED_CRATE_REPLACEMENTS`, CLI commands strictly against active `vox-cli` parent/leaf paths in `contracts/cli/command-registry.yaml`, file paths by exact disk existence, and `RustSymbol` paths via `vox-graph-reader` AST extraction and module/re-export scanning.
- **Role-Aware Extraction (`crates/vox-doc-pipeline/src/claims/extractor.rs`)**: Historical, archive (`/archive/`), `legacy`, `deprecated`, `archived`, `research`, and `roadmap` documents downgrade extracted tokens to `MentionRole::Mentions`; `status: "current"` active docs remain `Prescribes`.
- **Lifecycle Triage & Demotion (`crates/vox-doc-pipeline/src/claims/lifecycle.rs`)**: `vox audit docs --triage-lifecycle [--min-age-days <N>] [--apply]` classifies stale historical/dated `architecture/` and superseded `adr/` docs and demotes eligible pages through `validate_jailed_doc_path` to `status: "research"` (routing to Starlight `Internals` with `noindex` while leaving `docs-astro/src/utils/page-status.mjs` `legacy`/`deprecated` handling untouched). When `min_age_days > 0`, `prune.rs::try_get_substantive_git_dates` strips inherited `GIT_*` env vars, passes `-c core.quotePath=false`, tracks fallback commit timestamps, propagates git errors, and fails closed to `KeepActive` whenever history is missing. Canonical SSOTs, `canonical-map.v1.yaml` entries, `layers.toml` hubs, pinned hubs, and `.well-known/llms.txt` targets are protected from automatic demotion.
- **Dynamic Loop-Free Duplicate Consolidation (`crates/vox-doc-pipeline/src/claims/consolidation.rs`)**: `vox audit docs --consolidate-duplicates` discovers duplicate clusters using Starlight-unified `.generated` slugs (`doc-slug.mjs` / `sidebar.mjs` / `llms_verified.rs`), enforces `MAX_CLOUDFLARE_REDIRECT_RULES = 1_500` with target collision/cycle rejection, jails duplicate source demotions, and manages `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS` / `# END OPENWIKI-CONSOLIDATED-REDIRECTS` `301` rules idempotently in `docs-astro/public/_redirects`. `docs-astro/src/plugins/remark-doc-links.mjs` rewrites links pointing at managed redirect sources (max 5 hops, cycle guard), and `setup-content.mjs`, `sidebar.mjs`, `page-index.mjs`, and `gate.rs` all exclude managed redirect sources.
- **Zero-Deficit Baseline, Shrink-Only Ratchet, Snapshot Deltas & EOF Scaffolding**: `contracts/reports/docs-freshness/baseline.v1.json` remains ratcheted to **0 grandfathered reader-facing deficits** (`[]`), while non-reader-facing active `docs/src/` pages and root guides (`README.md`, `AGENTS.md`) are gated by `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (`317 -> 145` in `v12.8`, `172` fixed in active prose, `0` demoted). `vox audit docs --snapshot-out <FILE>` and `--compare-before/--compare-after` (`schema_version: 1`) emit deterministic timestamp-stripped deltas separating `fixed_in_active_prose`, `demoted_to_research`, `consolidated_redirect`, and `newly_introduced`. `vox audit docs --scaffold-undocumented` (`crates/vox-cli-research/src/audit/scaffold_cli.rs`, `CR-15` split via `--write-scaffold-plan` / `--from-scaffold-plan`) appends idempotent, CRLF-preserving, 4-gate-verified starter rows at EOF of `cli.md` / `mcp-tool-registry-contract.md` only (strict `(surface, doc_path)` allowlist, active registry cross-check, schema-versioned JSONL on `--format jsonl`). `vox audit docs --write-findings` writes `contracts/reports/docs-freshness/{findings,metrics}.v1.json`, and `vox audit docs --update-ledger` updates `contracts/reports/docs-freshness/ledger.v1.json`.
- **Daemon Coalesced KB Auto-Refresh (`vox-orchestrator-d` + `crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs`)**: `vox-orchestrator-d` runs a bounded single-slot coalesced refresher with exponential backoff that re-indexes the repo KB on git `HEAD` change or staleness. Controlled via `VOX_DISABLE_AUTO_KB_REINDEX` (`vox_config`), with strict worktree isolation (`WorktreeKbIsolationMode` inspecting `.vox/worktree-setup.marker` and `.git` `gitdir:` `/worktrees/` paths so unstamped secondary worktrees never spawn and stamped isolated worktrees skip `~/.vox/library`).

### 4. Evidence-Cited Advisory Claim Verifier & Human-Attested Golden Gate

`vox audit docs --verify-llm`, `vox audit docs --audit-golden-set`, `vox audit docs --attest-golden-set`, and `vox audit docs --eval-golden-drift` (`crates/vox-doc-pipeline/src/claims/llm_verifier.rs`, `self_heal_bot/mod.rs`, `golden_mine.rs`, and `crates/vox-orchestrator-mcp/src/openwiki_llm.rs`) enforce:

- **Pure Traits + Shared Clavis-Gated Async Implementations**: `ClaimEntailmentJudge` (with defaulted `judge_detailed` + `JudgeFailureKind`/`JudgeRunDiagnostics`) and `SectionProseRewriter` are pure traits in `vox-doc-pipeline`; concrete Clavis-gated implementations (`LlmEntailmentJudge`, `LlmSectionProseRewriter`) live in `crates/vox-orchestrator-mcp/src/openwiki_llm.rs` using system-role + randomized nonce XML prompt fencing, unclosed-`<think>` rejection, escape-aware balanced JSON scanning, paid-only `classifier_primary -> classifier_fallback` failover (`15s` cap, no `:free` egress), and full `LlmResponse.usage` budget accounting through `vox_actor_runtime::llm::llm_chat`.
- **Fail-Closed Grounded Baseline, 1-Hop AST/Contract Spans & Path-Jailed Evidence**: `hasher.rs` fails closed with zero `"nonexistent"` / `Cargo.toml` fallbacks, and `GroundTruthRegistry` caches container-qualified `Impl::method` + 1-hop AST and YAML contract block spans once (`O(1)` lookup). Cross-doc `docs/**/*.md(x)` evidence is banned; git-tracked source/contract allowlists, dotfile/key/DB/`-wal`/`-shm` denylists, symlink component `symlink_metadata` + canonical root checks, `vox_bounded_fs::read_utf8_path_capped`, and `vox_secrets` scrubbing gate every LLM call. Inherited frontmatter/section anchors require lexical symbol overlap.
- **Citation, Blast-Radius Priority & Bounded Cache Hygiene (`JUDGE_CACHE_SCHEMA_VERSION = 3`)**: Every `Verified` or `Drifted` verdict requires a valid non-self `[path:Lstart-Lend]` citation (`is_valid_line_range_citation`, `!is_doc_self_citation`); `LlmVerifyCache::purge_invalid_or_self_citing` strips invalid legacy entries. `VerifyRunOptions` orders verification across Tier 0 (`since_commit` blast radius) -> Tier 1 (caller-supplied `kb_staleness` priority scores, keeping `vox-doc-pipeline` free of `vox-search`) -> Tier 2 (round-robin cursor frozen on `unconfigured_provider` or transport outages). Tier 0 starts at the cursor as well, because on most days changed code touches nearly every page. `LlmVerifyCache::load_bounded` / `save_bounded` enforce `<= 8 MiB` and `<= 20,000` entries with `./`-normalized dead-claim GC on full scans. Failed-judge fallbacks are never cached (`!is_failed_judge_fallback`), and delta caps enforce `--verify-max-claims` and `--verify-max-tokens`.
- **What gets judged, and on what evidence**: A full scan reads only pages that describe the present: decision records, dated pages, the changelog and any page whose `status` is research, roadmap, legacy or similar are skipped, and rewrites of them are refused. Within a page that is read, sections whose heading carries a full `YYYY-MM-DD` date are skipped too. Besides the symbol, contract or file header a claim names, `relevant_windows` gives the judge up to three stretches of non-test code that share names or words with the claim; the cache key covers those stretches and, for a named file, its first 25 lines, so changing them retires the verdict and an edit elsewhere in the file does not. Claims settled without a model call do not count against `--verify-max-claims`. A rewrite fails the rewrite guard if it loses a list item or table row, or keeps less than two thirds of the words of the passage it edits.
- **Tamper-Evident Golden Drift Benchmark (v2)**: `vox audit docs --mine-golden-drift <patch>` mines unlabeled pairs from `git log -p`; `--audit-golden-set` validates deterministic resolver behavior and emits a human-review packet; `--attest-golden-set` stamps `human:<handle>-<YYYY-MM-DD>` together with tamper-evident `case_sha256` digests. `evaluate_golden_set_v2` requires unweakened thresholds (`MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, `false_positive_rate <= 10%`) on verified human-attested cases before licensing autonomous Draft-PR creation.

### 5. Guarded Self-Healing Draft-PR Bot & Two-Job CI Workflow

`.github/workflows/docs-self-heal.yml`, `vox audit docs --self-heal-plan` / `--open-draft-prs` / `--sync-bot-metrics`, and `vox run scripts/docs-fix-drafts.vox` (`crates/vox-doc-pipeline/src/claims/self_heal_bot/mod.rs`) enforce:

- **Least-Privilege Two-Job `docs-self-heal.yml` Architecture**: Triggers strictly on `schedule` and `workflow_dispatch` (never `pull_request` / `pull_request_target`) with `persist-credentials: false` and `VOX_SECRETS_BACKEND=env_only`:
  - **`verify-claims-readonly`** (`contents: read` only): Runs `--eval-golden-drift` and bounded `--verify-llm` (`--verify-max-claims`, `--verify-max-tokens`) and uploads `llm-verify-cache.v1.json` as a build artifact.
  - **`open-self-heal-draft-prs`** (`contents: write`, `pull-requests: write`): Restores the validated cache artifact, authenticates pushes via `gh auth setup-git` (re-verifying `original_hash`, `section_edit` recompute, 4-gate + body `verify_section_rewrite`, and `isDraft` in `CR-15` Job 2), reconciles live PR outcomes via `--sync-bot-metrics`, runs `scripts/docs-fix-drafts.vox` when `promotion_eligible == 'true'` to open/update Draft PRs subject to the global `MAX_CONCURRENT_BOT_DRAFT_PRS = 3` cap across all bot Draft lanes (`bot/doc-self-heal-*`, `bot/docs-lychee-triage`, `bot/docs-corpus-triage`, `bot/docs-scaffold-*`, and draft `bot/docs-drift-refresh`; zero auto-merge; only the draft-PR step uses `SSOT_AUTOREGEN_TOKEN`, because the repo bars `github.token` from creating PRs, so each draft runs PR CI), and acts as the single writer of `contracts/reports/docs-freshness/bot-metrics.v1.json` and `llm-verify-cache.v1.json` onto state branch `bot/docs-self-heal-state` (read back by Job 1 via bounded `git show` with live-`HEAD` claim match).
  - Meanwhile, `.github/workflows/docs-drift-refresh.yml` handles daily conflict-free deterministic `--since-commit` Tier-1 living-region/anchor syncs, `ledger.v1.json`, `findings.v1.json`, `metrics.v1.json`, `test-inventory.v1.json`, and curated `llms.txt` on `bot/docs-drift-refresh` (enqueued into `main-merge-queue` via `SSOT_AUTOREGEN_TOKEN`, with `--draft` fallback gated by the global `< 3` Draft PR cap), isolated `--draft` `.lycheeignore` triage proposals on `bot/docs-lychee-triage` (Lane 2), and isolated `--draft` aged (`--min-age-days 45`) corpus lifecycle demotion proposals on `bot/docs-corpus-triage` (Lane 3).
- **Benchmark Gate & Cold-Start Auto-Pause**: `run_self_heal_bot_check` refuses to stage Draft PRs unless the v2 golden benchmark licenses the bot. `BotMetricsLedger` caps concurrent open bot branches at `MAX_CONCURRENT_BOT_DRAFT_PRS = 3`, updates existing subsystem branches in place, maintains cold-start `is_auto_paused() == false` while `accepted_prs + rejected_prs < 5`, and auto-pauses once `>= 5` human PR outcomes drop rolling acceptance precision below `80%`.
- **In-Place `SectionRewriteTarget` Prose Diffs & Surgical Retired-Symbol Fixes**: `synthesize_section_scoped_prose_heal` replaces only the drifted paragraph, list item or table row in place (`SectionRewriteTarget`, zero `"- Grounded heal note:"` footer appends) and verifies all 4 gates (`verify_tier2_candidate_four_gates`: RewriteGuard, DocLint, VoxDiagram, Doctest) plus post-patch entailment check rejecting `Drifted` verdicts (`None` and `Uncertain` do not reject). `vox audit docs --heal-retired` (dry run; `--apply` writes) applies exact single-line retired-crate replacements (`exact_retired_crate_replacement`) while excluding ADRs, changelogs, and ISO-dated docs (`is_autofix_eligible_path`).
- **Approved-Only Local Application (`wiki_heal_approve`)**: Staged `kb_heal_proposals` enter `"pending"` status; `vox ci wiki-sync --auto-apply` only applies proposals with `status == "approved"` set via MCP `wiki_heal_approve` (exposed in Axis GUI `OpenWikiHealStudio` / `OpenWikiDiffPane`).
- **Path Scope & Pre-PR Verification**: Only `docs/src/**` prose files may be patched (`*.generated.md`, `docs/src/archive/**`, `.rs`, `.vox`, `Cargo.toml`, and `contracts/**` are rejected by `validate_bot_target_path`), and every candidate patch passes `validate_bot_patch_scope_and_gates` before staging in an isolated temporary git worktree.
