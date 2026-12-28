# Roadmap: Corpus-Wide OpenWiki Flywheel, Before/After Audit Telemetry, Evidence-Rich NLI & Live Cloud Verification (`v12.8`)

**Milestone:** `v12.8`
**Workstream:** `openwiki-corpus-flywheel-v128`
**Branch / Worktree:** `feat/openwiki-corpus-flywheel-v128` (`/Users/brbrainerd/dev/vox-wt-openwiki-v127`, off `origin/main` @ `a0f32ec8b`)
**Phase Numbering:** Continuing cleanly after `v12.7` (`Phases 717–722`) → **`Phases 723–728`**

## Overview

Eliminate the live verification blind spots, `arch/god_object` blockers, trust-boundary gaps, `2.8%` reader-corpus enrollment, unscheduled lifecycle sprawl, and cold-start blank-page toil surfaced by our 4-lane fresh-context 5-axis adversarial DDD audit (`Codex gpt-6-luna` + `security-auditor` + `code-reviewer` + `research`), proving every phase with deterministic Before → After audit diffs and real post-merge GitHub Actions `workflow_dispatch` + `voxlang.org` runs.

## Phases (Archived — Shipped via PR #937 @ `ee3b1f32e64cfba81d5a19c6f4d79b49fc846ea3`)

- [x] **Phase 723: Module Decomposition (`<400` LOC), Trust-Boundary Hardening, Snapshot Engine & Live Cloud "Before" Receipt** — `AUDIT-01..04`
- [x] **Phase 724: Fail-Closed Anchor Hasher, Cached 1-Hop AST/Contract Spans & Fenced NLI Judge** — `NLI-01..04`
- [x] **Phase 725: Decoupled Blast-Radius Priority, Anti-Starvation Cursor, Bounded State Union & Async MCP** — `BLAST-01..04` *(Mandatory scheduled `Carbon` review checkpoint completed after Phase 725 verification)*
- [x] **Phase 726: Surgical Reader Enrollment (`#Symbol` `code_anchors:` & Fast Contract-Indexed `openwiki:auto`)** — `ENROLL-01..04`
- [x] **Phase 727: Unified Starlight Slugs, Honest Active-Prose Ratchet Burn-Down (`< 150`), Lane-3 Triage, EOF Scaffolding & GUI Telemetry** — `TRIAGE-01..04`
- [x] **Phase 728: Final DDD Review, PR Merge, Live Cloud `workflow_dispatch` & `voxlang.org` E2E Confirmation** — `LIVE-01..04`

See `milestones/v12.8-ARCHIVE.md`, `milestones/v12.8-ROADMAP.md`, and `milestones/v12.8-REQUIREMENTS.md`.

## Phase Details

### Phase 723: Module Decomposition (`<400` LOC), Trust-Boundary Hardening, Snapshot Engine & Live Cloud "Before" Receipt
- **Requirements:** `AUDIT-01..04`
- **Scope:** Decompose `audit.rs`, `self_heal_bot.rs`, `openwiki_inplace.rs`, and `openwiki_heal.rs` into `<400`-non-blank-LOC submodules; move pure NLI prompt/reply parsers to `vox-doc-pipeline`; delete dead `repo_catalog_tools.rs:593`; harden `CR-15` Job 2 (`original_hash`, `section_edit` recompute, 4-gate + body `verify_section_rewrite` re-run, `isDraft` guard, `0`/`1` numeric wildcard fix); SHA-pin `taiki-e/install-action` in `setup-rust` and all floating tags in `docs-quality.yml`; pin `ref: ${{ github.sha }}` in `docs-self-heal.yml` and switch `--draft` lanes to `github.token`; confine MCP `"init"`/`"add"` and validate DNS hostnames in `lychee-triage.vox`; ship `--snapshot-out` / `--compare-before/--compare-after` + defaulted `judge_detailed` failure counters; capture immutable `audit-baseline-v128-before.v1.json` and run live cloud "Before" `docs-self-heal.yml` dry-run.

### Phase 724: Fail-Closed Anchor Hasher, Cached 1-Hop AST/Contract Spans & Fenced NLI Judge
- **Requirements:** `NLI-01..04`
- **Scope:** Delete `hasher.rs` `"nonexistent"` / `Cargo.toml` fallbacks; ban cross-doc `docs/**/*.md(x)` as ground-truth evidence + enforce git-tracked source/contract allowlist + `vox_secrets` scrub; cache container-qualified `Impl::method` + 1-hop AST & YAML contract spans on `GroundTruthRegistry`; lexical-overlap guard on inherited `code_anchors:`; system-role + randomized nonce XML prompt fencing, unclosed-`<think>` rejection + string-aware balanced JSON scanner, paid-only `classifier_primary -> classifier_fallback` failover (`15s` cap, full `LlmResponse.usage` charged to `DocVerifyBudget`).

### Phase 725: Decoupled Blast-Radius Priority, Anti-Starvation Cursor, Bounded State Union & Async MCP
- **Requirements:** `BLAST-01..04`
- **Scope:** Keep `vox-doc-pipeline` free of `vox-search` via `VerifyRunOptions` (`since_commit` + caller-supplied `kb_staleness` priority scores); fail-closed bounded cache load (`<= 8 MiB`, `<= 20k` entries), `--paths` archive/generated filter, evidence-digest cache key, dead-claim GC, frozen cursor on outages; bounded `git show origin/bot/docs-self-heal-state` union + live-`HEAD` claim match before `--write-patch-plan`; wrap MCP OpenWiki calls in `spawn_blocking` and reuse a single `PolyglotWikiSnapshot`.

### Phase 726: Surgical Reader Enrollment (`#Symbol` `code_anchors:` & Fast Contract-Indexed `openwiki:auto`)
- **Requirements:** `ENROLL-01..04`
- **Scope:** BOM/CRLF/comment-preserving `vox ci wiki-enroll [--write]` (`unverified-enrolled` initial `verified_hash` so `llms.txt` stays honest) across `>= 90 / 180` reader pages; declare `code_anchors` + facets in `docs-astro/src/content.config.ts` and ignore enrollment subjects in `git-dates.mjs`/`prune.rs`; fix `documentation-governance.md` `vox:skip` mismatch; add fast contract-indexed (`needs_polyglot = false`) `crate-overview:<crate>`, `cli-subcommand:<prefix>`, `mcp-tools:<prefix>`, `env-vars:<prefix>` with MDX escaping and summarized catalog across `>= 60 / 180` reader pages.

### Phase 727: Unified Starlight Slugs, Honest Active-Prose Ratchet Burn-Down (`< 150`), Lane-3 Triage, EOF Scaffolding & GUI Telemetry
- **Requirements:** `TRIAGE-01..04`
- **Scope:** Unify `.generated` slugs across `consolidation.rs`, `llms_verified.rs`, `doc-slug.mjs`, `sidebar.mjs`; rewrite managed `_redirects` links in `remark-doc-links.mjs` + exclude in `gate.rs` + demote retired duplicates (`<= 1,500` CF rule cap + collision check + `honesty.spec.ts`/`llms.spec.ts` fixes); global `MAX_CONCURRENT_BOT_DRAFT_PRS = 3` cap across all bot Draft lanes; Lane 3 (`bot/docs-corpus-triage`, `GITHUB_TOKEN`, `--draft`) in `docs-drift-refresh.yml`; `--scaffold-undocumented` EOF starter sections (`CR-15` split, zero `kb-facet-backlog` edits); surface metrics in `OpenWikiHealStudio`; burn `corpus-ratchet.v1.json` `317 -> < 150` with `>= 50%` `fixed_in_active_prose`.

### Phase 728: Final DDD Review, PR Merge, Live Cloud `workflow_dispatch` & `voxlang.org` E2E Confirmation
- **Requirements:** `LIVE-01..04`
- **Scope:** Fresh-context `code-reviewer` + `security-auditor` (`728-SECURITY.md`) + `codex exec` review; merge to `main`; run live post-merge `gh workflow run docs-drift-refresh.yml` and `docs-self-heal.yml` (`dry_run=true` & bounded `dry_run=false`) + `docs-deploy.yml` / `voxlang.org` `smoke.spec.ts` verification; fix any live cloud friction; commit `audit-baseline-v128-after.v1.json` + `v128-openwiki-before-after-proof.v1.json` with real Run IDs; archive `v12.8`.
