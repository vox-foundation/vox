# Phase 725 Summary (`BLAST-01..04` + Cycle 3 Adversarial DDD Fixes)

**Workstream:** `openwiki-corpus-flywheel-v128`
**Branch:** `feat/openwiki-corpus-flywheel-v128`
**Status:** Complete & Verified (ready to commit)

## Delivered Scope

- **`BLAST-01` — Decoupled Blast-Radius Queue (`0` new crate edges):**
  - Added `VerifyRunOptions` (`since_commit`, caller-computed `kb_staleness` priority scores, cursor options) so `vox-doc-pipeline` remains free of `vox-search`.
  - Implemented 3-tier verification queue: Tier 0 git blast radius (`resolve_blast_radius_with_snapshot`), Tier 1 `kb_staleness` priority scores, Tier 2 anti-starvation `round_robin_cursor`.
- **`BLAST-02` — Fail-Closed Bounded Cache, Exclusions & Cursor Freeze:**
  - Bumped `JUDGE_CACHE_SCHEMA_VERSION = 2` with `LlmVerifyCache::load_bounded` / `save_bounded` (`<= 8 MiB`, `<= 20,000` entries, enforced on `insert` and `save_bounded`).
  - Excluded `/archive/`, `.generated.md`, and non-`docs/src/` from `--paths` verification scans; added dead-claim GC on full scans and memoized evidence-grounded `build_doc_symbol_span_hashes`.
  - Froze `round_robin_cursor` on `unconfigured_provider`, 100% transport outages, and Tier-2 partial outage failures (`tier2_outage_seen`).
- **`BLAST-03` — Bounded State Union & Live-`HEAD` Claim Verification:**
  - Added bounded `git show origin/bot/docs-self-heal-state` restore in `.github/workflows/docs-self-heal.yml` (both Job 1 and Job 2 fallback when cache restore misses) with `gh auth setup-git`, `+` refspec, and `git cat-file -t == "blob"`.
  - Enforced `union_merge_from_with_cursor` (`adopt_cursor = true` for `--verify-merge-cache`) and live-`HEAD` exact `(doc_path, line, claim_key)` + deterministic citation verification (`match_live_head_drifted_claim`) in `self_heal_staging.rs` and `scan_and_stage_openwiki_heals`.
- **`BLAST-04` — Async Non-Blocking MCP & Single-Pass Polyglot Snapshot:**
  - Added `openwiki_status_with_snapshot` and `openwiki_fast_manifest_status` (`stale = !stale_regions.is_empty()`).
  - Wrapped synchronous OpenWiki disk/4-gate handlers (`repo_status`, `wiki_staleness_queue`, `wiki_heal_propose`, `wiki_heal_demote`, `wiki_heal_scan`) in `tokio::task::spawn_blocking`.
  - Reused a single `PolyglotWikiSnapshot` across `repo_catalog_tools.rs` and `run_canonical_wiki_sync` (`run_body.rs`).

## Cycle 3 Fresh-Context DDD Fixes (`16/17` Resolved)

- Symlink component `symlink_metadata` + canonical containment + `vox_bounded_fs::read_utf8_path_capped` across evidence span readers.
- Unconditional `None` on missing uppercase container-qualified lookup (`Missing::validate`).
- Updated cached `entry.line` & `entry.doc_path` (`dirty = true`) on line-shifted cache hits.
- Rejected leading `/` and Windows drive prefixes before `./` stripping; added `"-wal"` / `"-shm"` to prohibited evidence paths.
- Clavis-scrubbed `section.section_heading` in `openwiki_llm.rs` and moved `HEADING CONTEXT:` inside `<untrusted_prose nonce="...">`.
- Fixed false-positive `TruncatedReasoning` when valid JSON rationale mentions `<think`.

## Verification Results

- `vox-graph-reader --lib`: `99 passed; 0 failed`
- `vox-doc-pipeline --lib`: `255 passed; 0 failed`
- `vox-orchestrator-mcp --lib -- openwiki repo_catalog`: `17 passed; 0 failed`
- `vox-cli --test ci_workflow_contract`: `36 passed; 0 failed`
- `vox-cli --lib run_body`: `49 passed; 0 failed`
- `vox-cli-research --lib audit`: `55 passed; 0 failed`
- `cargo clippy --tests -p vox-graph-reader -p vox-doc-pipeline -p vox-orchestrator-mcp -p vox-cli-research -p vox-cli -- -D warnings`: `0` warnings (exit `0`)
- `vox ci crate-edges`: `OK (679 live in-tree edges within baseline)`
- `vox ci secret-env-guard`: `OK`
- Snapshot delta (`audit-baseline-v128-before.v1.json` → `/tmp/v128-after-725.json`): `0` newly introduced deficits.
