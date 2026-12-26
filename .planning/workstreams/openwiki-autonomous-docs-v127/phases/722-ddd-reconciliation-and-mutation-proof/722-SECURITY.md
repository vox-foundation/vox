---
phase: "722"
slug: "ddd-reconciliation-and-mutation-proof"
status: verified
threats_open: 0
asvs_level: 1
block_on: high
created: "2026-12-26"
updated: "2026-12-26"
---

# Phase 722 — Security (Milestone v12.7 Final Gate)

> Retroactive-STRIDE security audit across Milestone `v12.7` (`8cd57a0d2..HEAD`, `openwiki-autonomous-docs-v127`), with both blocking (`high`) findings remediated and re-verified before `/gsd-ship`.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Filesystem path-jailing | Doc writers/readers, evidence span loaders, `file-symbols:` targets, and `docs-astro` mirror | Repo-relative doc paths, citation spans, Markdown content |
| Clavis & LLM egress | Secret resolution and model-agnostic LLM calls across MCP, CLI, and CI | API keys (`VOX_SECRETS_BACKEND=env_only`), doc prose, source slices |
| GitHub Actions CI | Scheduled/dispatch workflows creating refresh/triage/self-heal Draft PRs | `GH_TOKEN`, provider keys, git refs, verification cache JSON |
| Golden benchmark gate | Tamper-evident eval set unlocking Tier-2 Draft-PR synthesis | Human reviewer stamps, RFC 8259 SHA-256 digests |
| Worktree, subprocess & Axis GUI | Multi-worktree KB isolation, `git` subprocess calls, MCP/IPC actions | `GIT_*` env vars, `args["path"]`, proposal statuses, rendered diffs |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-722-01 | Tampering / Info Disclosure | `llm_verifier.rs`, `openwiki_llm.rs`, `promotion.rs` | high | mitigate | `load_evidence_spans_jailed` & `validate_jailed_doc_path` reject `..`, `\`, absolute paths, symlinks, doc-to-self, non-files, OOB lines; `is_valid_line_range_citation_on_disk` now delegates directly to `load_evidence_spans_jailed` (`437ad8f8b`). | closed |
| T-722-02 | Tampering (Path Traversal) | `self_heal_bot.rs` (`validate_bot_target_path`) | high | mitigate | Remediated in `437ad8f8b`: rejects NUL bytes, `\`, absolute paths, `ParentDir`/`RootDir`/`Prefix`, `.generated.mdx`, `.well-known/`, and `SUMMARY.md`; `materialize_draft_pr_branch_in_temp_worktree` checks non-symlink before write (`0cc0f9708`). | closed |
| T-722-03 | Tampering / EoP (Symlink Follow) | `promotion.rs`, `kb_staleness.rs`, `openwiki_heal.rs` | medium | mitigate | Remediated in `437ad8f8b` & `0cc0f9708`: `validate_jailed_docs_path` / `validate_jailed_doc_path` enforce component, per-segment `symlink_metadata`, canonical containment, and `is_file()` checks before read/write. | closed |
| T-722-04 | Tampering (YAML Injection) | `openwiki_heal.rs`, `kb_staleness.rs` | medium | mitigate | Remediated in `437ad8f8b` & `0cc0f9708`: rejects `\n`/`\r`/`\0` and escapes `superseded_by` via `serde_json::to_string`. | closed |
| T-722-05 | Info Disclosure / Tampering | `openwiki_inplace.rs`, `docs-astro` | low | mitigate | `validate_file_symbols_target` rejects traversal/absolute/root/prefix & enforces canonical containment; `docs-astro` excludes `archive`, `.well-known`, `SUMMARY.md`, managed `_redirects`. | closed |
| T-722-06 | Info Disclosure / Spoofing | `openwiki_llm.rs`, `audit_claim_judge.rs`, `docs-fix-drafts.vox` | high | mitigate | All secrets via `vox_secrets::resolve_secret` (`VOX_SECRETS_BACKEND=env_only`); all LLM calls via `vox_actor_runtime::llm::llm_chat` with 45s timeout; `secret-env-guard OK`. | closed |
| T-722-07 | Repudiation / Policy | `llm_verifier.rs` (`sha2`), `promotion.rs` (`blake3`) | low | accept | Pre-existing direct imports predating `8cd57a0d2`; deferred by explicit user decision (`A2`) pending authorized `Cargo.toml` `vox-crypto` workspace edge PR. | closed |
| T-722-08 | DoS / Unbounded Consumption | `audit.rs`, `self_heal_bot.rs` | medium | mitigate | Bounded `verify_max_claims` / `verify_max_tokens`, `max_tokens_per_run: 0` executes 0 calls; `BotMetricsLedger::load_strict` fails closed on corrupt state (`437ad8f8b`). | closed |
| T-722-09 | Elevation of Privilege / Spoofing | `docs-self-heal.yml`, `docs-drift-refresh.yml` | critical | mitigate | `schedule`/`workflow_dispatch` only, `persist-credentials: false`, `VOX_SECRETS_BACKEND: env_only`, `${{ }}` via `env:`, Draft PR only with zero `pr merge`/`--auto` on Tier-2/triage, pre-captured `ls-remote` `--force-with-lease` (`c24cf7795`). | closed |
| T-722-10 | Tampering (CI Supply Chain) | `.github/workflows/docs-*.yml` | medium | accept | `actions/checkout` pinned to SHA; follow-up to SHA-pin `lychee-action@v2`, `upload-artifact@v7`, `download-artifact@v8`. Below `block_on: high`. | closed |
| T-722-11 | Tampering / DoS (CI Staging Hygiene) | `docs-self-heal.yml` | low | mitigate | Remediated in `c24cf7795`: `jq -e` validation on `bot-metrics.v1.json` and `llm-verify-cache.v1.json` before staging + NUL-delimited `git diff --cached --name-only -z`. | closed |
| T-722-12 | Repudiation / Tampering | `golden_mine.rs`, `audit.rs` | high | mitigate | Tamper-evident `case_sha256`, tokenized forbidden human handle stamps, duplicate `id`/pair rejection, `FlaggedAmbiguous` rejected in `apply_human_attestation`, `MIN_HUMAN_REVIEWED_CASES = 50`, `precision >= 80%`, `fpr <= 10%` (`0cc0f9708`). | closed |
| T-722-13 | Tampering / Info Disclosure | `vox-config/src/paths.rs`, `auto_refresh.rs`, `library.rs` | high | mitigate | `detect_worktree_kb_isolation` normalizes `\`->`/`, checks `/.git/worktrees/`, fails closed on unreadable `.git` pointer files (`0cc0f9708`); secondary worktrees never contend on live user KB. | closed |
| T-722-14 | Elevation of Privilege / Authz Bypass | `repo_catalog_tools.rs`, `promotion.rs`, `kb_heal_proposals.rs` | high | mitigate | Remediated in `437ad8f8b`: `eff_read_only` enforced across all 6 mutating `wiki_heal_*` actions, `resolve_confined_wiki_target_root` jails `args["path"]`, `apply_staged_heal_proposal` requires `row.status == "approved"` + regular file + hash match + rollback, SQL transition guards in `kb_heal_proposals.rs`. Verified by `repo_catalog` `7/7` and `v127` proof `1/1`. | closed |
| T-722-15 | Tampering (Git Env / Option Injection) | `crates/vox-cli-research/src/audit.rs` | medium | mitigate | Remediated in `0cc0f9708`: `pr-impact`/`dod`, `--update-ledger`, and `--attest` use `git_cmd_isolated` (`GIT_*` scrubbed, `-c core.quotePath=false`, `-z`, `--`, reject leading `-`, fail closed instead of `0000...` SHA). | closed |
| T-722-16 | Tampering (XSS / UI Injection) | `DocReader/`, `Memory/` | high | mitigate | Zero `dangerouslySetInnerHTML`/`innerHTML`/`eval` sinks; `OpenWikiDiffPane` disables buttons while editing and on terminal statuses, fails closed (`UNKNOWN`) on missing gate fields, and resets `supersededByInput` across proposal switches (`c24cf7795`). | closed |

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-722-01 | T-722-07 | Pre-existing `sha2` (`vox-doc-pipeline`) and `blake3` (`vox-search`) imports predate Milestone `v12.7` (`8cd57a0d2`); adding `vox-crypto` requires user-authorized `crate-edges` PR. | brbrainerd (`A2`) | 2026-12-26 |
| AR-722-02 | T-722-10 | `actions/checkout` is SHA-pinned; remaining floating action tags (`lychee-action@v2`, `upload-artifact@v7`, `download-artifact@v8`) are medium-severity (below `block_on: high`) and tracked for follow-up SHA pinning. | Automated gate (`asvs_level: 1`, `block_on: high`) | 2026-12-26 |

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-26 | 16 | 14 (2 blocking open: `T-722-02`, `T-722-14`) | 2 | `security-auditor` (initial retroactive-STRIDE) |
| 2026-12-26 | 16 | 16 (incl. 2 accepted low/medium risks) | 0 | Post-fix verification (`437ad8f8b`, `0cc0f9708`, `c24cf7795`) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-26
