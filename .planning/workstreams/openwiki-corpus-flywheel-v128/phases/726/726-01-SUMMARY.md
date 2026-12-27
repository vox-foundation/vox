# Phase 726 Summary (`ENROLL-01..04` + Fast Scoped `pre-push`)

**Workstream:** `openwiki-corpus-flywheel-v128`
**Branch:** `feat/openwiki-corpus-flywheel-v128`
**Commit Subject:** `chore(docs): enroll openwiki code anchors and living regions across reader corpus (Phase 726)` *(matches `git-dates.mjs` and `prune.rs` ignore patterns so substantive "Last updated" dates are preserved)*

## Delivered Scope

- **`ENROLL-01` — Reader `code_anchors:` Enrollment & Honest `"unverified-enrolled"` Ledger Seeding:**
  - Switched `ledger.rs::parse_frontmatter_anchors` to `vox_kb_facets::frontmatter_yaml` (UTF-8 BOM + CRLF support).
  - Added `seed_unverified_enrolled_anchors_in_ledger` seeding `"unverified-enrolled"` on newly enrolled anchors while sparing pre-existing `DocState::Verified` curated `docs/src/.well-known/llms.txt` links (`llms-verified: ok`).
  - Added `claims/wiki_enroll.rs` (BOM/CRLF/comment-preserving raw YAML splice + directory-to-file normalization to `src/lib.rs`/`src/main.rs`/`mod.rs` so `evidence_spans.rs` always resolves file spans).
  - Wired opt-in `--enroll-anchors` onto existing `CiCmd::WikiSync` (`cmd_enums.rs`, `run_body.rs`) — zero `contracts/operations/catalog.v1.yaml` / `command-registry.yaml` churn and excluded from `ssot_drift_stages()`.
  - Aligned `docs/src/contributors/documentation-governance.md` with `doctest.rs` (`// vox:skip` prohibition).
  - Enrolled **`157`** previously unanchored reader pages (**`503`** hash-verified anchors; **`162 / 179 = 90.5%`** total vs `>= 50%` target) and normalized **`16`** directory anchors to file targets.
- **`ENROLL-02` — Fast Contract-Indexed Parameterized `openwiki:auto` Regions (`needs_polyglot = false`):**
  - Added `openwiki_inplace/contract_renderers.rs` implementing `crate-overview:<crate>`, `cli-subcommand:<prefix>`, `mcp-tools:<prefix>`, and `env-vars:<prefix>` (uppercase allowed, fail-closed validation, metadata-keyed `layers.toml` + `extract_deep_crate_symbols` + YAML caches).
  - Updated `marker_parser.rs` (`is_valid_id_chars`) with bounds-checked uppercase/space handling for the new families.
  - Added `.mdx` `{`/`}`/`<`/`>` escaping (`escape_region_cell`) and `> 25`-region catalog grouping in `render_canonical_regions_catalog`.
- **`ENROLL-03` — Starlight Schema, Git-Date Ignores & Corpus Living-Region Rollout:**
  - Extended `docs-astro/src/content.config.ts` with 18 optional governance/OpenWiki facet fields.
  - Added `chore(docs): enroll openwiki` and `chore(docs): refresh daily drift ledgers` ignores to `docs-astro/src/utils/git-dates.mjs` (+ unit test) and `crates/vox-doc-pipeline/src/claims/prune.rs` (+ unit test).
  - Embedded and populated `80` in-place `openwiki:auto` living regions across **`80` reader pages (`83` total docs with regions)** — `openwiki_auto_reader_pages: 2 -> 80 (+78)` (`44.7%` vs `>= 33%` target).
- **`ENROLL-04` — Fast `pre-push` Optimization (`153s -> 52.7s`) & Verification:**
  - Added `extract_polyglot_wiki_snapshot_for_paths` (`openwiki_polyglot.rs`), scoped `git_helpers.rs` & `advisory_runner.rs` (`since_commit`) to changed paths, removed eager full-repo snapshot from `run_canonical_wiki_sync` (`run_body.rs`), cached `layers.toml` and `extract_deep_crate_symbols` in `contract_renderers.rs`, and switched dead-claim GC in `advisory_runner.rs` to O(cached docs) after budget exhaustion.
  - `wiki_sync`: `60.9s -> 8.1s` (`7.5x` faster). `shifted-anchors`: `60.3s -> ~4s` (`15x` faster). `vox ci pre-push` (`fast`): **`52.7s` (`< 60s`)**, exit `0`.

## Verification Proofs

- `vox-doc-pipeline --lib`: `265 passed; 0 failed`
- `node --test docs-astro/tests/unit/git-dates.test.mjs`: `10 passed; 0 failed`
- `vox-arch-check --test static_contracts`: `26 passed; 0 failed`
- `vox-doc-pipeline --lint-only`: `0` hard errors
- `vox ci llms-verified`: `ok`
- `vox ci crate-api-sync --write`: `OK (121 crates)` (refreshed Phase 723 decomposed module links)
- `vox ci check-links`: `PASS` (`9931` internal links valid after updating 3 decomposed-file links in `self-healing-openwiki-and-docs-reality-findings-2026.md`)
- `pnpm --dir docs-astro build`: `956 page(s) built`, `All internal links are valid.`
- Playwright `llms.spec.ts`, `dates.spec.ts`, `honesty.spec.ts`: `14 passed, 1 skipped (26.1s)`, `Page date coverage: 952/955 (99.7%)`
- `vox ci pre-push` (`fast`): `all checks passed in 52663ms` (`< 60s`)
- Snapshot delta (`audit-baseline-v128-before.v1.json` → `/tmp/v128-after-726.json`): `openwiki_auto_reader_pages: 2 -> 80 (+78)`, `code_anchors_reader_pages: 5 -> 162 (+157)`, `drifting: 153 -> 235 (+82)`, `verified: 263 -> 181 (-82)`, `newly_introduced: 0`
- Live 25-claim `--verify-llm` smoke test (`gemma-4-26b-a4b-it`): `evaluated=25, tokens=6277, judge_failures=1 (timeout=1, malformed_json=0, truncated_reasoning=0)`; caught real drift (`SUMMARY.md` contradiction) + verified `docs-deploy.yml`; full cache restored afterwards (`llm-verify-cache.v1.json` remains single-writer owned by `docs-self-heal.yml`).
