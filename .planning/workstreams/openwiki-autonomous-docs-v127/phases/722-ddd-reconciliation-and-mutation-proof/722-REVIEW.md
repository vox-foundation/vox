---
phase: 722-ddd-reconciliation-and-mutation-proof
reviewed: 2026-12-26T18:45:00Z
depth: deep
files_reviewed: 65
files_reviewed_list:
  - .github/workflows/docs-deploy.yml
  - .github/workflows/docs-drift-refresh.yml
  - .github/workflows/docs-self-heal.yml
  - README.md
  - contracts/README.md
  - contracts/reports/docs-freshness/bot-metrics.v1.json
  - contracts/reports/docs-freshness/phase-720-ratchet-burndown.v1.json
  - contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json
  - crates/vox-cli-ci/src/cmd_enums.rs
  - crates/vox-cli-research/src/audit.rs
  - crates/vox-cli-research/src/audit_claim_judge.rs
  - crates/vox-cli/src/commands/ci/docs_system_parity.rs
  - crates/vox-cli/src/commands/ci/pre_push.rs
  - crates/vox-cli/src/commands/ci/run_body.rs
  - crates/vox-cli/src/commands/ci/run_body_helpers/ssot_drift.rs
  - crates/vox-cli/tests/ci_workflow_contract.rs
  - crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs
  - crates/vox-config/src/config_registry.rs
  - crates/vox-config/src/lib.rs
  - crates/vox-config/src/paths.rs
  - crates/vox-config/src/rollout.rs
  - crates/vox-db/src/store/ops_memory/kb_heal_proposals.rs
  - crates/vox-doc-pipeline/src/claims/consolidation.rs
  - crates/vox-doc-pipeline/src/claims/extractor.rs
  - crates/vox-doc-pipeline/src/claims/gate.rs
  - crates/vox-doc-pipeline/src/claims/golden_mine.rs
  - crates/vox-doc-pipeline/src/claims/lifecycle.rs
  - crates/vox-doc-pipeline/src/claims/llm_verifier.rs
  - crates/vox-doc-pipeline/src/claims/mod.rs
  - crates/vox-doc-pipeline/src/claims/reverse_index.rs
  - crates/vox-doc-pipeline/src/claims/self_heal_bot.rs
  - crates/vox-doc-pipeline/src/pipeline/mod.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_heal_tests.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs
  - crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs
  - crates/vox-doc-pipeline/tests/openwiki_e2e_integration.rs
  - crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.test.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/DocReaderPanels.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiDiffPane.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.tsx
  - crates/vox-gui/ui/src/components/surfaces/Memory/MemoryView.tsx
  - crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs
  - crates/vox-orchestrator-d/src/daemon_steps/mod.rs
  - crates/vox-orchestrator-d/src/daemon_steps/run.rs
  - crates/vox-orchestrator-mcp/src/input_schemas/vcs_and_workspace.rs
  - crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs
  - crates/vox-orchestrator-mcp/src/kb_tools/library.rs
  - crates/vox-orchestrator-mcp/src/kb_tools/mod.rs
  - crates/vox-orchestrator-mcp/src/lib.rs
  - crates/vox-orchestrator-mcp/src/openwiki_llm.rs
  - crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs
  - crates/vox-search/src/promotion.rs
  - docs-astro/public/_redirects
  - docs-astro/scripts/setup-content.mjs
  - docs-astro/src/utils/docs-freshness.mjs
  - docs-astro/src/utils/page-index.mjs
  - docs-astro/src/utils/sidebar.mjs
  - docs-astro/tests/unit/docs-freshness.test.mjs
  - docs-astro/tests/unit/setup-content.test.mjs
  - docs-astro/tests/unit/workflow-paths.test.mjs
  - scripts/docs-fix-drafts.vox
  - scripts/ssot-regen.vox
findings:
  critical: 18
  warning: 25
  info: 11
  total: 54
status: issues_found
---

# Phase 722: Final Milestone v12.7 Code Review Report (DDD)

**Reviewed:** 2026-12-26T18:45:00Z
**Depth:** deep (3 parallel fresh-context adversarial lanes + retroactive-STRIDE security audit + authorized read-only Codex CLI `gpt-6-luna` cross-model review)
**Files Reviewed:** 65
**Diff Range:** `8cd57a0d2..HEAD` (`feat/openwiki-autonomous-docs-v127`)
**Status:** `issues_found`

## Summary

Deep fresh-context adversarial review across all 65 non-doc changed files of Milestone `v12.7` surfaced **18 Critical** (`2` pre-existing banned-crypto imports deferred pending `crate-edges` authorization, `16` actionable Milestone `v12.7` defects/security gaps), **24 Warning**, and **11 Info** findings. Retroactive-STRIDE security audit (`security-auditor`) corroborated **2 blocking (`high`) threats**: `T-722-02` (`validate_bot_target_path` path traversal/symlink bypass) and `T-722-14` (MCP `wiki_heal_*` ignoring `read_only`, unjailed `args["path"]`, and missing server-side `row.status == "approved"` enforcement in `apply_staged_heal_proposal`).

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: `apply_staged_heal_proposal` and `wiki_heal_apply` / `wiki-sync --apply-proposal` bypass approval gate and hash check on missing files (`T-722-14`, external: codex)

**File:** `crates/vox-search/src/promotion.rs:829-864` (also `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs:1087-1114`, `crates/vox-cli/src/commands/ci/run_body.rs:180-191`)
**Issue:** `apply_staged_heal_proposal` never checks `row.status == "approved"` before writing `row.patched_markdown` to disk and forcing status to `"applied"`. Both MCP `wiki_heal_apply` and CLI `vox ci wiki-sync --apply-proposal` inherit this bypass, allowing `pending`, `rejected`, or already-`applied` proposals to be written directly (approval gating exists only in the UI button state). Additionally, it skips `original_hash` verification when `!target.is_file()` (allowing creation of arbitrary new files under `docs/`) and checks only `starts_with("docs/") && !contains("..")` without symlink rejection or canonical containment.
**Fix:** Require `row.status == "approved"` inside `apply_staged_heal_proposal` (and guard the DB status update on current status `'approved'`), require `target.is_file()`, and enforce canonical non-symlink containment under `repo_root/docs/` via component check + `symlink_metadata` + `canonicalize().starts_with(canon_root)`. Update `repo_catalog_tools.rs` test at lines 1395-1409 to approve before applying.

### CR-02: MCP `execute_openwiki_heal_mcp_action` ignores `read_only` and accepts unjailed caller `args["path"]` (`T-722-14`, external: codex)

**File:** `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs:300-328,797-1240`
**Issue:** Caller-supplied `args["path"]` sets `target_root` to arbitrary absolute or `..` paths with no containment check against `state.repository.root` or the registered repo catalog, while `eff_read_only` checks `state.repository.root` rather than the target repo. Worse, `read_only` is forwarded only to `execute_openwiki_mcp_action` (`:799`) and completely ignored across all mutating `wiki_heal_*` arms (`wiki_heal_propose`, `wiki_heal_scan`, `wiki_heal_approve`, `wiki_heal_apply`, `wiki_heal_reject`, `wiki_heal_demote`).
**Fix:** Canonicalize and confine `target_root` to `state.repository.root` or a registered repository catalog entry, derive `eff_read_only` from that target entry, and fail closed at the top of mutating/LLM-egress arms when `read_only` is `true`.

### CR-03: `validate_bot_target_path` allows `..` traversal, `RootDir`, and symlink escapes (`T-722-02`)

**File:** `crates/vox-doc-pipeline/src/claims/self_heal_bot.rs:64-75`
**Issue:** Checks only `norm.starts_with("docs/src/")`, `.md`/`.mdx` suffix, `.generated.md`, and `/archive/`. Inputs such as `docs/src/../../README.md`, `docs/src/../superpowers/evil.md`, `.generated.mdx`, `.well-known/`, and `SUMMARY.md` bypass `BOT-02` and can be written via `std::fs::write(&wt_dir.join(target_rel), ...)`.
**Fix:** Reject `Component::ParentDir`, `RootDir`, `Prefix`, NUL bytes, `.generated.mdx`, `.well-known/`, and `SUMMARY.md`, and add a jailed variant checking `symlink_metadata` + canonical containment inside `wt_dir` / `repo_root`.

### CR-04: `is_valid_line_range_citation_on_disk` allows absolute-path & traversal bypass

**File:** `crates/vox-doc-pipeline/src/claims/llm_verifier.rs:315-334`
**Issue:** Calls `repo_root.join(path_part.trim()).is_file()`. In Rust, `Path::join("/etc/passwd")` replaces `repo_root` completely; `../../etc/passwd` escapes `repo_root`; symlinks and out-of-range line spans (`end > line_count`) are not checked.
**Fix:** Reuse `load_evidence_spans_jailed`'s component, symlink, canonical containment, and line-bounds validation (rejecting empty/malformed/absolute/`..`/backslash/symlink/OOB citations).

### CR-05: Symlink path-jail bypasses across heal, demote, and promotion doc writers/readers (`T-722-03`, external: codex)

**File:** `crates/vox-search/src/kb_staleness.rs:440-472`, `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:2313-2344`, `crates/vox-doc-pipeline/src/claims/lifecycle.rs:565-605`, `crates/vox-search/src/promotion.rs:146-153,643-647`
**Issue:** `demote_docs_batch`, `apply_heal_patch_to_file`, `demote_doc_to_legacy_with_target`, `apply_lifecycle_demotions`, and `stage_verified_prose_heal_proposal` rely on string `contains("..")` without `symlink_metadata` or `canonicalize().starts_with(canon_root)` checks, allowing symlinks under `docs/` to read or overwrite files outside the repository.
**Fix:** Validate every path via component inspection + per-segment `symlink_metadata` + canonical `starts_with(canon_root)` containment before reading or writing.

### CR-06: `BotMetricsLedger::load_or_default` silently resets auto-pause and draft-PR cap on corrupt JSON

**File:** `crates/vox-doc-pipeline/src/claims/self_heal_bot.rs:248-255`
**Issue:** Swallows both `fs::read_to_string` and `serde_json::from_str` errors and returns `Self::default()` (`is_auto_paused() == false`, empty `open_draft_branches`), fail-opening the bot cap and auto-pause on corruption or unreadable state.
**Fix:** Return `Result<Self>` distinguishing `ErrorKind::NotFound` (default) from read/parse errors, and fail closed in `run_self_heal_bot_check` and CLI callers.

### CR-07: Empty `allowed_files` widens `heal_tier1_deterministic_with_range` to rewrite anchors across the entire repo

**File:** `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:1544-1567`
**Issue:** `let allowed_opt = (!allowed_files.is_empty()).then_some(&allowed_files);` turns an empty `allowed_files` set (e.g., docs-only commit range or unmatched symbol names) into `None`, instructing `AnchorIndex::from_snapshot_filtered` to index and rewrite anchors for every source file in the repository.
**Fix:** Pass `Some(&allowed_files)` unconditionally when `blast_radius.changed_inputs` is non-empty (or skip anchor repair when `allowed_files.is_empty()` and `--since-commit` was specified).

### CR-08: `openwiki_heal::auto_region_marker` mixes `.md`/`.mdx` delimiters and breaks on inline double markers

**File:** `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:756-775,1005-1019`
**Issue:** Ignores `.mdx` vs `.md` format rules and does not reject embedded `-->` / `*/}` closing delimiters. An inline line `<!-- openwiki:auto:start id="x" --> prose <!-- openwiki:auto:end -->` leaves `active_auto_region` permanently open until EOF, silently disabling anchor healing for the remainder of the document.
**Fix:** Enforce format-specific delimiters (`.md` = HTML only, `.mdx` = JSX only) and reject embedded closing delimiters / trailing text, matching `openwiki_inplace.rs`.

### CR-09: Redirect chain generation across existing rules and multiple consolidation clusters

**File:** `crates/vox-doc-pipeline/src/claims/consolidation.rs:1100-1193`
**Issue:** `plan_verified_duplicate_consolidation` checks `existing_froms` and `creates_redirect_cycle`, but does not check whether `from_norm` is already a redirect *target* (`to`) of an existing unmanaged rule or an earlier accepted plan, permitting `A -> B -> C` redirect chains.
**Fix:** Track `existing_tos` (existing targets + accepted `canonical_norm` values) and reject/flatten any rule where `from_norm` is already a target.

### CR-10: Golden benchmark promotion gate gaps (`h_tn` inflation, duplicates, placeholder stamps, digest omission)

**File:** `crates/vox-doc-pipeline/src/claims/golden_mine.rs:208-269,321-396`
**Issue:** (1) `fixed_line` regressions inflate `h_tn`, allowing high benign FPR or 0 benign / 2% recall drift sets to pass. (2) Duplicate `id` or `(doc_path, stale_line)` rows are not rejected inside `score()`. (3) `FORBIDDEN_HUMAN_HANDLE_PREFIXES` only checks prefixes and omits `projected`, `placeholder`, `todo`, `tbd`, `temp`, `test`, `pending`, `unknown`, `anon`, `llm`, `ai`, `cursor`, `copilot`, `anthropic`, `openai`, `sonnet`, `opus`, `haiku`, `assistant`, `system`, `ci`, `human`, `reviewer`, `none`, `nobody`. (4) `compute_case_fields_sha256` omits `id`, `fix_commit`, and `reviewed_by`.
**Fix:** Deduplicate `id` and `(doc_path, stale_line)` inside `score()`, tokenize handles on `[-_.]` and reject forbidden tokens anywhere (plus reject future dates `> today + 1d`), enforce minimum benign count / non-inflated benign FPR, and note `case_sha256` schema v2 preservation (do NOT invalidate the existing user-attested 76-case v2 file without explicit re-attestation!).

### CR-11: Raw `git` invocations in `audit.rs` skip `GIT_*` scrubbing, error checks, and silently emit all-zero `HEAD` SHA (`T-722-15`)

**File:** `crates/vox-cli-research/src/audit.rs:487-498,808-816,990-998`
**Issue:** (a) `pr-impact`/`dod` runs raw `Command::new("git").args(["diff", "--name-only", base, head])` without `git_cmd_isolated`, `-c core.quotePath=false`, `-z`, `--`, leading-`-` rejection, or exit-status checks — git failure silently reports `Docs Definition-of-Done PASSED`. (b) `--update-ledger` and `--attest` run raw `git rev-parse HEAD` and silently fall back to `"0000000000000000000000000000000000000000"`.
**Fix:** Route all three through `git_cmd_isolated(root)` with `-c core.quotePath=false`, `--`, leading-`-` rejection, and fail closed on non-zero exit / empty output.

### CR-12: Duplicate/corrupted stdout under `--format json` and `--json`

**File:** `crates/vox-cli-research/src/audit.rs:568-589,733,1082,1107,1153,1164,1178,1181,1192,1253,1268,1310,1326,1440,1472,1500,1525,1528,1545,2130`, `crates/vox-cli/src/commands/ci/run_body.rs:161-280`
**Issue:** Combining structured flags in `audit.rs` emits two JSON documents to `out` or leaks `println!` prose lines; `vox ci wiki-sync --heal --auto-apply --json` prints plain-text `"Auto-applied ..."` after JSON output.
**Fix:** Route status prose lines to `eprintln!` when emitting structured JSON/JSONL, guard conflicting structured report owners, and emit JSON-clean output in `run_body.rs` when `json == true`.

### CR-13: `vox ci wiki-sync --heal` mutates files without `--write`

**File:** `crates/vox-cli/src/commands/ci/run_body.rs:156`
**Issue:** Passes `write || !read_only` to `heal_tier1_deterministic_with_range`. Because `read_only` defaults to `false`, running `--heal` without `--write` silently mutates docs on disk.
**Fix:** Pass `write && !read_only`.

### CR-14: `detect_worktree_kb_isolation` is fail-open on unreadable `.git` and misclassifies submodules/mixed separators

**File:** `crates/vox-config/src/paths.rs:795-827`
**Issue:** An unreadable `.git` file silently falls back to `PrimaryCheckout`. `target.contains("/worktrees/") || target.contains("\\worktrees\\")` false-positives on clones under a `/worktrees/` parent folder and misses mixed separators (`C:/repo/.git/worktrees\wt1`).
**Fix:** Normalize `\` → `/`, match `/.git/worktrees/`, and treat an unreadable `.git` file as `UnstampedSecondaryWorktree` (fail closed).

### CR-15: `docs-self-heal.yml` Job 2 holds LLM API keys alongside `contents: write` + `pull-requests: write`

**File:** `.github/workflows/docs-self-heal.yml:166-168`
**Issue:** Job 2 (`open-self-heal-draft-prs`) injects `OPENROUTER_API_KEY` and `GEMINI_API_KEY` into the exact step that holds `GH_TOKEN: ${{ secrets.SSOT_AUTOREGEN_TOKEN || github.token }}` and runs `gh auth setup-git`, breaking the advertised two-job secret-isolation boundary (and `docs_self_heal_two_job_clavis_env_only_verified` in the proof JSON).
**Fix:** Split or clarify the exact boundary — synthesize candidate Draft-PR patches in a read-only step/job (`contents: read` + LLM keys -> JSON artifact) and keep Job 2 (`contents: write` + `pull-requests: write` + `GH_TOKEN`) free of LLM API keys; or if CLI requires live LLM during `scripts/docs-fix-drafts.vox`, adjust the workflow to split synthesis from git push and update the contract test + proof report.

### CR-16: Fetching remote branch immediately before `--force-with-lease` defeats lease protection

**File:** `.github/workflows/docs-drift-refresh.yml:232-233,286-287`, `.github/workflows/docs-self-heal.yml:228-229`, `crates/vox-cli-research/src/audit.rs:2511-2515`
**Issue:** Calling `git fetch origin "refs/heads/${branch}:refs/remotes/origin/${branch}" 2>/dev/null || true` right before `git push --force-with-lease` resets the local tracking ref to remote HEAD immediately prior to pushing, silently overwriting any concurrent human commit on the bot branch.
**Fix:** Capture the expected remote SHA once *before* building the commit (via `git ls-remote`) and push with explicit `--force-with-lease=refs/heads/${branch}:${EXPECTED_SHA}` (empty SHA if branch did not exist), aborting on unexpected `ls-remote` errors.

### CR-17: `docs-self-heal.yml` drops paid verification cache persistence on Job 1 failure

**File:** `.github/workflows/docs-self-heal.yml:101-115`
**Issue:** Job 1's upload step lacks `if: ${{ !cancelled() }}`, and Job 2 omits `always()` / `needs.verify-claims-readonly.result` so GitHub Actions skips Job 2 entirely when Job 1 fails after spending tokens updating `llm-verify-cache.v1.json`.
**Fix:** Add `if: ${{ !cancelled() }}` and `if-no-files-found: ignore` to Job 1's upload step; update Job 2's `if:` to run on `success` or `failure` when `!cancelled()`, tolerating a missing cache artifact on early failure.

### CR-18: `OpenWikiDiffPane` silently discards user textarea edits on Approve / Apply / Demote / Reject

**File:** `crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiDiffPane.tsx:78-86,117-125`, `OpenWikiHealStudio.tsx:110`
**Issue:** Edits in `editingMarkdown` are cleared and reported as completed without sending the modified markdown to the backend RPC.
**Fix:** Disable `Approve`/`Apply Patch`/`Demote`/`Reject` while `editingMarkdown !== null` with an inline prompt (`"Exit Edit mode to approve/apply original proposed patch"`), clearly preventing silent data loss.

### Pre-Existing Workspace Crypto Policy Findings (Require User Authorization for `Cargo.toml` Edges)

- **Pre-existing `sha2` import (`T-722-07`):** `crates/vox-doc-pipeline/src/claims/llm_verifier.rs:15-27` (introduced prior to `8cd57a0d2`; `vox-crypto` is not in `crates/vox-doc-pipeline/Cargo.toml`).
- **Pre-existing `blake3` calls (`T-722-07`):** `crates/vox-search/src/promotion.rs:781,849` (introduced prior to `8cd57a0d2`; `vox-crypto` is only in `[dev-dependencies]` of `crates/vox-search/Cargo.toml`).

## Warnings

- **WR-01 (`T-722-04`)** `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:2352,2361,2366` & `crates/vox-search/src/kb_staleness.rs:277,290`: `superseded_by` is interpolated unescaped into double-quoted YAML frontmatter; escape with `serde_json::to_string` or reject `"` and control chars.
- **WR-02** `crates/vox-cli-research/src/audit.rs:2314-2323,2419-2452`: `git_cmd_isolated` omits `-c core.quotePath=false`; `git diff --cached --name-only` should use `-z`; `git commit` should pass `-c core.hooksPath=/dev/null`.
- **WR-03** `crates/vox-cli-research/src/audit.rs:2356-2362`: `materialize_draft_pr_branch_in_temp_worktree` silently falls back to `HEAD` on bad `target_base`, accepts leading `-`, and writes `wt_dir.join(target_rel)` without non-symlink check.
- **WR-04** `crates/vox-cli/src/commands/ci/run_body.rs:214-279` & `repo_catalog_tools.rs:815`: Silent fallback on `VoxDb::connect_default()` failure; missing truncation notice on `wiki_heal_list`.
- **WR-05** `crates/vox-orchestrator-mcp/src/kb_tools/auto_refresh.rs:158-174,250`: Uses `user_home_dir()` instead of `dot_vox_user_dir()` (ignoring `$VOX_HOME`), swallows `ensure_global_library_indexed` errors, reads `head_commit` after indexing (cache race), drops blocking threads on `select!` cancel, and treats task panic as clean drain.
- **WR-06** `crates/vox-orchestrator-mcp/src/kb_tools/library.rs:310`, `git_exec.rs:84-90`, `ssot_drift.rs:5-21`: Sync `WalkDir` on Tokio worker; `GitExec::run` and `vox_git::read_only` omit `GIT_*` scrub; `ssot_drift.rs` swallows git errors silently.
- **WR-07** `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs:911-956,992-996`: Unslugified fallback `proposal_id`, empty line-1 drop in `section_target`, missing `<!-- /kb:summary -->` wipes rest of doc, hardcoded `has_mechanical_anchors: true`.
- **WR-08** `crates/vox-cli-research/src/audit.rs:928-968`: Mutates `baseline.v1.json` before validating `before_ratchet` exists.
- **WR-09** `crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs:316,365-368,383-386`: Discards `handle.shutdown(...)` `bool` return value.
- **WR-10** `crates/vox-cli/tests/v127_openwiki_autonomous_closed_loop_proof.rs:77-115,555-561,585-605,1011-1017,1091-1097`: Proof never calls `wiki_heal_apply` (missing CR-01), passes explicit `api_key` under `env_only`, omits symlink/absolute negative tests for `load_evidence_spans_jailed`.
- **WR-11** `crates/vox-cli/tests/ci_workflow_contract.rs:1113,1117,1213-1215,1476,1480`: Substring guards miss `-f`/`+<ref>`, unbraced `$GH_TOKEN`/`extraheader`, and `gh api .../merge`.
- **WR-12** `crates/vox-doc-pipeline/src/claims/consolidation.rs:196-226`: `starlight_doc_slug` deduplicates path segments globally (`docs/src/api/api.md` -> `/api/api-1/`).
- **WR-13** `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:2059-2075` & `extractor.rs:189-225`: Negative prohibitions (`"do not use"`, `"never use"`, `"must not"`, `"avoid "`) get rewritten to forbid the canonical crate.
- **WR-14** `crates/vox-doc-pipeline/src/claims/golden_mine.rs:1015-1055`: `apply_human_attestation` accepts `FlaggedAmbiguous`, updates title on failing metrics, writes non-atomically.
- **WR-15** `crates/vox-doc-pipeline/src/claims/golden_mine.rs:475,495,751`: Unjailed reads/existence probes in `audit_golden_set_v2`, `broken_relative_links`, `shorthand_crate_missing_paths`.
- **WR-16** `crates/vox-doc-pipeline/src/claims/gate.rs:47-58,233-247`: `contains_deficit` allows duplicate grandfathered deficits and lacks `\`→`/` normalization.
- **WR-17** `crates/vox-doc-pipeline/src/pipeline/mod.rs:321-343` & `kb_heal_proposals.rs:66-67,127-170,198-221`: Swallowed ratchet save / JSON decode errors; missing SQL transition matrix and `limit` clamp.
- **WR-18** `crates/vox-doc-pipeline/src/claims/lifecycle.rs:512-605`: `apply_lifecycle_demotions` omits protected-path re-check; empty/null `training_rationale` accepted; multiline `status:` leaves orphan lines.
- **WR-19** `crates/vox-doc-pipeline/src/claims/self_heal_bot.rs:95-100,202-211,661-685,748-765`: Naive fence scanners bypass `CodeFenceTracker`; unsanitized `patch.subsystem` branch name; corrupt cache reset; unjailed `filter_paths`.
- **WR-20** `crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs:146-215,265-272`: `merge_openwiki_auto_regions` lacks `.md`/`.mdx` enforcement, duplicate-ID detection, and end-ID validation.
- **WR-21** `crates/vox-doc-pipeline/src/claims/extractor.rs:114-160,367`: CRLF offset drift and split `Event::Text` `// vox:skip` mis-classification.
- **WR-22** `.github/workflows/docs-drift-refresh.yml:69-75,153,165-170,187-191,205,218`: `.lycheeignore` deletion/untracked/predictable `/tmp` handling; missing `-A` for deletions of the 6 `allowed_paths`; case-sensitive `.mdx?$` regex; missing hex SHA check on `PREV_LEDGER_HEAD`.
- **WR-23** `.github/workflows/docs-self-heal.yml:79,83-99,183-212`: Missing `jq` validation before staging `bot-metrics.v1.json`; non-NUL diff check; unanchored `grep -q "promotion_eligible=true"`; `dry_run: true` still invokes `--verify-llm`.
- **WR-24** `scripts/docs-fix-drafts.vox:21-35`, `docs-astro/scripts/setup-content.mjs:98,122,177`, `docs-astro/src/utils/sidebar.mjs:180,187`, `docs-astro/public/_redirects:54-58`, `OpenWikiDiffPane.tsx:24,66-72,134-164`, `OpenWikiHealStudio.tsx:26-68,74-122,156-188,224`, `README.md:155`: Unrecognized flag silently runs live mode; `SUMMARY.md`/symlink walker inconsistency; missing bare-path `_redirects`; `supersededByInput` not reset across proposal switch; gate badges fail open as `PASS`; missing `loadSeqRef`/`busyRef`; fallback `'docs/openwiki'`; `README.md:155` mentions `docs/wiki/`.
- **WR-25 (external: codex)** `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs:205,224`: `git diff --name-only` split on lines is not NUL-safe (filenames with newlines or non-UTF-8 bytes get misparsed); switch to `--name-only -z` and split on `\0`.

## Info

- **IN-01** `crates/vox-orchestrator-mcp/src/openwiki_llm.rs:183-190`: `parse_rewrite_reply` leaves language tag on ```` ```md ```` / ```` ```text ```` fences.
- **IN-02** `crates/vox-orchestrator-mcp/src/openwiki_llm.rs:27-29`: `omlx` / `omlx_local` check Ollama URL Clavis vars.
- **IN-03** `crates/vox-orchestrator-mcp/src/openwiki_llm.rs:95-110`: `call_llm_sync` creates a new OS thread and Tokio runtime per call.
- **IN-04** `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs:868-878`: `line_start` / `line_end` truncate on 32-bit targets.
- **IN-05** `crates/vox-cli/tests/ci_workflow_contract.rs:1201`: Test name `self_heal_has_no_write_job` contradicts its assertions.
- **IN-06** `crates/vox-orchestrator-d/src/daemon_steps/run.rs:190-200`: Checks `ctx.db_is_memory_fallback` rather than `db.is_memory()`.
- **IN-07** `crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs:115-169,281-295`: `CodeFenceTracker` ignores tab stops; `validate_file_symbols_target` allows in-repo symlinks to `.env*`.
- **IN-08** `crates/vox-doc-pipeline/src/claims/consolidation.rs:542,948-959`: External URL normalization and dotted filenames (`with_extension("md")`).
- **IN-09** `crates/vox-doc-pipeline/src/claims/llm_verifier.rs:167`: Compiles `Regex` per call instead of `LazyLock`.
- **IN-10** `crates/vox-doc-pipeline/tests/openwiki_e2e_integration.rs:124,175-190`: `phase_192` accepts both `Ok` and `Err`; `phase_190` calls legacy planner.
- **IN-11** `.github/workflows/docs-drift-refresh.yml:95`, `.github/workflows/docs-self-heal.yml:102,125`, `docs-astro/src/utils/docs-freshness.mjs:49,57,81-82`, `DocReader.test.tsx:170,174,450,454`, `phase-720-ratchet-burndown.v1.json:40`, `scripts/docs-fix-drafts.vox:19`: Unpinned floating action tags (`lychee-action@v2`, `upload-artifact@v7`, `download-artifact@v8`), duplicate `loadManagedRedirectFroms`, test fixtures referencing `docs/wiki/`, missing trailing newline / `x-vox-version`, unused `import json`.

---

_Reviewed: 2026-12-26T18:45:00Z_
_Reviewer: 3 parallel adversarial code-reviewer lanes + security-auditor (retroactive-STRIDE) + Codex CLI (`gpt-6-luna`, read-only sandbox)_
_Depth: deep_
