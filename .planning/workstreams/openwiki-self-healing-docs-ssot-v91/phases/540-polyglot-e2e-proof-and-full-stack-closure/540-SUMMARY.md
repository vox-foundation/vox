---
phase: 540-polyglot-e2e-proof-and-full-stack-closure
workstream: openwiki-self-healing-docs-ssot-v91
status: completed
completed_at: "2026-12-09T21:50:00Z"
---

# Phase 540 Summary: Polyglot External-Repo E2E Proof, Axis Studio Verification & Full-Stack Closure

## What Changed

- **Canonical `<docs_root>/` Alignment Across Onboarding & Scaffolding (`crates/vox-repository/src/repo_catalog/{catalog.rs,tests.rs}`, `crates/vox-project-scaffold/src/lib.rs`, `crates/vox-cli/src/commands/init.rs`):**
  - Added `openwiki_pages_rel` canonical docs-root discovery (`docs/wiki` back-compat -> `docs/src/openwiki` -> `docs/openwiki` -> greenfield `docs/wiki`) so onboarding an existing repository with `docs/src/` or `docs/` points `VOX.md`, `AGENTS.md`, and `.well-known/llms.txt` directly at its canonical docs root without creating a parallel `docs/wiki/` silo, while preserving greenfield scaffold compatibility.
- **Hermetic Polyglot External-Repo E2E Proof (`crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs`):**
  - Built a comprehensive hermetic end-to-end integration test exercising:
    1. External polyglot repo onboarding (`Rust + TypeScript + Python + Go + SQL`, `docs/guide.md`, zero `docs/src/`, zero `layers.toml`), sibling repo onboarding, and `--read-only` upstream onboarding (`0` writes in target checkout);
    2. Scoped KB auto-indexing (`ensure_kb_indexed_for_repo`) and strict `0` cross-repo leakage on `repo_local` `kb_search`;
    3. In-place 5-layer OpenWiki synthesis (`docs/openwiki/`) with multi-line AST spans and `> 400`-symbol module sub-page generation;
    4. Source mutation (`+15`-line header shifts across Rust/TS/Python/Go, signature parameter addition, numeric timeout change `30 -> 45`, and module directory deletion) followed by zero-LLM Tier-1 heal (`heal_tier1_deterministic`, `llm_calls == 0`) repairing anchors/auto-fences, pruning the orphaned sub-page, and preserving operator prose;
    5. Tier-2 4-gate NLI verification & section-scoped prose heal via a loopback `wiremock` OpenAI-compatible server over `vox_actor_runtime::llm` (`LlmEntailmentJudge` + `LlmSectionProseRewriter`, zero external network egress), staging the 4-gate + citation-justified numeric (`30 -> 45`) diff into `kb_heal_proposals`, applying via `apply_staged_heal_proposal`, and confirming immediate Tantivy/`VoxDb` search retrieval on the healed `45`s prose claim.
- **Axis Studio Gate Parity & Vitest Verification (`crates/vox-gui/ui/src/components/surfaces/DocReader/{OpenWikiDiffPane.tsx,OpenWikiHealStudio.test.tsx}`):**
  - Updated `OpenWikiDiffPane.tsx` to read `diagram_check_passed ?? vox_diagram_passed` so all 4 deterministic gate badges (`RewriteGuard`, `DocLint`, `VoxDiagram`, `Doctest`) render accurately, and added `OpenWikiHealStudio.test.tsx` covering `doc_path` tile routing, `Scan & Propose Heals` (`wiki_heal_scan`), proposal apply/demote/reject actions, and static `VoxDb` IPC boundary verification across `crates/vox-gui/`.
- **Workspace Architecture & Audit Closure (`crates/vox-cli/src/commands/ci/run_body_helpers/ssot_drift.rs`, `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json`):**
  - Routed `git_modified_non_doc_sources` in `ssot_drift.rs` through sanctioned `vox_git::read_only(root, &["diff", "--name-only", "HEAD"])` so `vox-arch-check` exits `0` with `0` errors, and emitted `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json`.
