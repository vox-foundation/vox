---
phase: 722-ddd-reconciliation-and-mutation-proof
fixed_at: 2026-12-26T19:31:00Z
review_path: .planning/workstreams/openwiki-autonomous-docs-v127/phases/722-ddd-reconciliation-and-mutation-proof/722-REVIEW.md
iteration: 1
findings_in_scope: 43
fixed: 25
skipped: 3
status: partial
---

# Phase 722: Code Review Fix Report

**Fixed at:** 2026-12-26T19:31:00Z
**Source review:** `.planning/workstreams/openwiki-autonomous-docs-v127/phases/722-ddd-reconciliation-and-mutation-proof/722-REVIEW.md` (`c457259de`)
**Verification worktree:** `/Users/brbrainerd/dev/vox-wt-openwiki-v127` (all builds/tests ran directly in this worktree)
**Iteration:** 1

**Summary:**
- Critical actionable findings fixed: **15/16** (`CR-01`–`CR-14`, `CR-16`–`CR-18`; `CR-15` documented below as an explicit follow-up trade-off requiring a new CLI split flag)
- Pre-existing banned-crypto findings deferred by user (`A2`): **2** (`sha2` in `vox-doc-pipeline`, `blake3` in `vox-search` — both predate `8cd57a0d2`, no `Cargo.toml` edits authorized)
- High-value Warnings fixed: **10** (`WR-01`, `WR-02`, `WR-03`, `WR-13`, `WR-14`, `WR-17`, `WR-19` partial, `WR-22`, `WR-23`, `WR-24`, `WR-25` [external: codex])
- Blocking STRIDE threats closed: **2/2** (`T-722-02`, `T-722-14` -> `threats_open: 0` in `722-SECURITY.md`)

## Fixed Issues

### Commit `437ad8f8b` — `fix(722): CR-01..CR-05 jail doc paths, enforce approved-only apply and MCP read_only`

- **`CR-01` (`T-722-14`, external: codex)** — `crates/vox-search/src/promotion.rs`, `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`, `crates/vox-cli/tests/{v127_openwiki_autonomous_closed_loop_proof,v91_self_healing_openwiki_e2e_proof}.rs`, `crates/vox-cli/tests/it/v79_polyglot_flywheel_proof.rs`: enforced server-side `row.status == "approved"` before reading/writing, required regular file existence + hash check, wrote disk before DB status transition with rollback on `Err`/`Ok(false)`, and added direct negative tests verifying `pending` proposals are refused before approval.
- **`CR-02` (`T-722-14`, external: codex)** — `crates/vox-orchestrator-mcp/src/repo_catalog_tools.rs`: added `resolve_confined_wiki_target_root(state, args, cfg!(test))` (rejects `\0`, `ParentDir`, non-directories; confines to `state.repository.root`, active repo context, or registered catalog entries in prod), computed `eff_read_only` from both target and workspace context, and failed closed across all 6 mutating `wiki_heal_*` actions when `read_only` is true.
- **`CR-03` (`T-722-02`)** — `crates/vox-doc-pipeline/src/claims/self_heal_bot.rs`: hardened `validate_bot_target_path` to reject NUL bytes, backslashes, absolute paths, `ParentDir`/`RootDir`/`Prefix`, `.generated.mdx`, `.well-known/`, and `SUMMARY.md` (case-insensitive). Also validated `patch.subsystem` slug and rejected overwriting an open branch targeting a different doc (`WR-19`).
- **`CR-04`** — `crates/vox-doc-pipeline/src/claims/llm_verifier.rs`: routed `is_valid_line_range_citation_on_disk` through `load_evidence_spans_jailed` (rejecting absolute paths, traversal, symlinks, and out-of-range lines).
- **`CR-05` (`T-722-03`, external: codex)** — `crates/vox-search/src/promotion.rs`, `crates/vox-search/src/kb_staleness.rs`: added `validate_jailed_docs_path` (component + per-segment `symlink_metadata` + canonical containment + `is_file()`) and enforced it in `apply_staged_heal_proposal` and `demote_docs_batch` (also rejecting `.generated.mdx` and control chars / unescaped `superseded_by`).
- **`WR-17`** — `crates/vox-db/src/store/ops_memory/kb_heal_proposals.rs`: fail-closed JSON decode errors in `decode_row`, clamped `limit` to `1..=500`, enforced explicit SQL status transition `WHERE` clauses (`pending -> approved`, `approved -> applied`, `pending|approved -> rejected|demoted_to_legacy`).

### Commit `0cc0f9708` — `fix(722): CR-06..CR-14 harden Tier-1 heal, golden score dedup, git isolation, and worktree guard`

- **`CR-06`** — `crates/vox-doc-pipeline/src/claims/self_heal_bot.rs` (in `437ad8f8b`): added `BotMetricsLedger::load_strict` (default only on `ErrorKind::NotFound`, fail closed on read/parse errors) and switched `run_self_heal_bot_check` to `load_strict`.
- **`CR-07`** — `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`: prevented empty `allowed_files` from widening to `None` when `blast_radius.changed_inputs` is non-empty or `since_commit` is specified.
- **`CR-08`** — `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`, `openwiki_heal_tests.rs`: enforced `.md` HTML-only vs `.mdx` JSX-only `openwiki:auto` delimiters and rejected embedded `-->`/`*/}` closing delimiters (inline double markers).
- **`CR-09`** — `crates/vox-doc-pipeline/src/claims/consolidation.rs`: tracked `existing_tos` alongside `existing_froms` to prevent `A -> B -> C` redirect chains across existing rules and clusters.
- **`CR-10` & `WR-14`** — `crates/vox-doc-pipeline/src/claims/golden_mine.rs`: deduplicated `id` and `(doc_path, stale_line)` inside `score()`, tokenized forbidden human reviewer handle stamps, rejected `FlaggedAmbiguous` in `apply_human_attestation`, and gated title update on `eligible_for_bot_promotion` (kept v2 `case_sha256` 4-tuple so the user-attested 76-case dataset stays valid).
- **`CR-11`, `WR-02`, `WR-03`** — `crates/vox-cli-research/src/audit.rs`: routed `pr-impact`/`dod`, `--update-ledger`, and `--attest` through `git_cmd_isolated` (`-c core.quotePath=false`, `-z`, `--`, reject leading `-`, fail closed instead of `0000...` SHA); rejected bad/leading-`-` `target_base`, checked non-symlink inside temp worktree, passed `-c core.hooksPath=/dev/null` on commit, marked test-only `fetch_origin_branch_if_exists` `#[cfg(test)]`.
- **`CR-12` & `CR-13`** — `crates/vox-cli/src/commands/ci/run_body.rs`: fixed `write || !read_only` -> `write && !read_only` and routed status lines to `eprintln!` when `json` is true.
- **`CR-14`** — `crates/vox-config/src/paths.rs`: `detect_worktree_kb_isolation` normalizes `\`->`/`, matches `/.git/worktrees/`, and fails closed (`UnstampedSecondaryWorktree`) on unreadable `.git` pointer files.
- **`CR-05` & `WR-01` & `WR-13` & `WR-25` (external: codex)** — `crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs`: switched `git diff --name-only` to `--name-only -z` + NUL split, expanded `RETIRED_HEAL_SKIP_PHRASES` (`do not use`, `never use`, `must not`, `avoid `, `don't use`, `not yet`, `renamed from`), jailed `apply_heal_patch_to_file` & `demote_doc_to_legacy_with_target` via `validate_jailed_doc_path`, and escaped `superseded_by` with `serde_json::to_string`.
- Re-ran `vox ci crate-api-sync --write` and `vox ci wiki-sync --write`, refreshing `docs/src/api/vox-cli-research.generated.md`, `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md`, and 3 shifted line anchors in `docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md`.

### Commit `c24cf7795` — `fix(722): CR-16..CR-18 harden CI workflow leases, cache persistence, VoxScript args, and HealStudio UI`

- **`CR-16`** — `.github/workflows/docs-drift-refresh.yml`, `.github/workflows/docs-self-heal.yml`, `crates/vox-cli-research/src/audit.rs` (in `0cc0f9708`): pre-captured remote branch tips via `git ls-remote` before committing and pushed with explicit `--force-with-lease=refs/heads/<branch>:<expected_sha>`.
- **`CR-17`** — `.github/workflows/docs-self-heal.yml`: added `if: ${{ !cancelled() }}` + `if-no-files-found: ignore` to Job 1 cache upload and updated Job 2 `if:` to run on `success`/`failure` when `!cancelled()` with `continue-on-error: true` on download/restore.
- **`CR-18` & `WR-24`** — `OpenWikiDiffPane.tsx`, `OpenWikiHealStudio.tsx`, `OpenWikiHealStudio.test.tsx`: disabled `Approve`/`Apply`/`Demote`/`Reject` while editing (preventing silent discard), reset `supersededByInput` on `proposal.id` change, made missing gate badges render `UNKNOWN` (fail-closed), disabled `Demote`/`Reject` on terminal statuses, added `loadSeqRef` and `busyRef`, disabled action buttons while `loading`, cleared `selectedId` on empty list, cleared `lastOutcomeMsg` on `loadErrors`, updated fallback `'docs/openwiki'` -> `'docs/src/openwiki'`.
- **`WR-22`** — `.github/workflows/docs-drift-refresh.yml`: hex SHA guard on `PREV_LEDGER_HEAD`, case-insensitive `\.[mM][dD]([xX])?$`, `git add -A` for `allowed_paths` deletions, `mktemp` + deletion/untracked-safe `.lycheeignore` isolation (preserved `triage_branch="bot/docs-lychee-triage"` Lane 2 split marker).
- **`WR-23`** — `.github/workflows/docs-self-heal.yml`: anchored `grep -Eq` for `promotion_eligible=true`, `jq -e` validation before staging `bot-metrics.v1.json`, NUL-delimited staged path check.
- **`WR-24` (VoxScript & README)** — `scripts/docs-fix-drafts.vox` (removed unused `import json;`, fail fast on unknown CLI flags), `README.md:155` (canonical `docs/src/` label).

## Skipped / Deferred Issues

### Pre-Existing `sha2` (`vox-doc-pipeline`) and `blake3` (`vox-search`) Direct Imports (`T-722-07`)

**Reason:** Explicitly deferred by user decision (`A2`) — both imports predate `8cd57a0d2`, and migrating them to `vox-crypto` requires adding new workspace `Cargo.toml` edges (`vox ci crate-edges` user-authorized-only). Tracked as follow-up PR.

### CR-15: `docs-self-heal.yml` Job 2 Holds Env-Only LLM Keys Alongside Write Token

**Reason:** Valid trade-off for `v12.7` — `scripts/docs-fix-drafts.vox` calls `vox audit docs --eval-golden-drift --self-heal-plan --open-draft-prs` in a single CLI invocation, so isolating LLM synthesis into Job 1 requires a new `--write-patch-plan` / `--from-patch-plan` CLI split flag. Recorded honestly in `contracts/reports/v127-openwiki-autonomous-closed-loop-proof.v1.json` (`two_job_secret_boundary_note`); Job 2 already enforces `VOX_SECRETS_BACKEND=env_only`, `persist-credentials: false`, Draft-PR-only (`<= 3`), and zero `pr merge`/`--auto`.

## Verification Summary (Post-Fix)

- `vox-config --lib`: **156/156 passed**
- `vox-db --lib kb_heal_proposals`: **2/2 passed**
- `vox-doc-pipeline --lib`: **228/228 passed**
- `vox-doc-pipeline --test openwiki_e2e_integration`: **5/5 passed**
- `vox-search --lib`: **293/293 passed** (`1` ignored)
- `vox-orchestrator-mcp --lib repo_catalog`: **7/7 passed**
- `vox-cli-research --lib`: **709/709 passed** (`2` ignored)
- `vox-cli --lib`: **654/654 passed**
- `vox-cli --test ci_workflow_contract`: **35/35 passed**
- `vox-cli --test v127_openwiki_autonomous_closed_loop_proof`: **1/1 passed**
- `vox-cli --test v91_self_healing_openwiki_e2e_proof`: **1/1 passed**
- `cargo clippy -- -D warnings` (all 7 touched crates): **exit 0, 0 warnings**
- `cargo build -p vox-cli --bin vox`: **exit 0**
- `vox-arch-check`: **exit 0**
- `vox ci secret-env-guard`: **OK**
- `vox ci crate-api-sync --write`: **OK (121 crates)**
- `vox ci wiki-sync --write`: **OK (healed 3 shifted anchors + 1 live region)**
- `OpenWikiHealStudio.test.tsx` + `DocReader.test.tsx`: **12/12 passed**
- `pnpm --dir crates/vox-gui/ui typecheck`: **exit 0**
- `lefthook` `honesty-guard`: **32/32 surfaces clean**

---

_Fixed: 2026-12-26T19:31:00Z_
_Fixer: Antigravity (in-place inside `/Users/brbrainerd/dev/vox-wt-openwiki-v127`)_
_Iteration: 1_
