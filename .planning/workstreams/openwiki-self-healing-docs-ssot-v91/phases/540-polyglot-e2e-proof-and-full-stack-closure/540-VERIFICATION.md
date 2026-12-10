---
phase: 540-polyglot-e2e-proof-and-full-stack-closure
workstream: openwiki-self-healing-docs-ssot-v91
status: passed
verified_at: "2026-12-09T22:30:00Z"
requirements:
  - VERIFY-01
  - VERIFY-02
  - VERIFY-03
  - VERIFY-04
---

# Phase 540 Verification Report: Polyglot External-Repo E2E Proof, Axis Studio Verification & Full-Stack Closure

## Verdict: PASSED

All 4 Phase 540 requirements (`VERIFY-01`..`VERIFY-04`) are verified green with observed Rust E2E, unit, Axis Vitest, full-corpus `vox-doc-pipeline --lint-only`, doctest, link-check, KB BEIR eval, and `vox-arch-check` (`0` errors) runs.

## Verified Checks & Observed Output

| Check | Command | Outcome | Observed Result |
|---|---|---|---|
| Canonical Docs-Root Onboarding (`vox-repository`) | `cargo test -p vox-repository --lib repo_catalog` | PASSED (`exit 0`) | `14 passed; 0 failed` (`onboard_repository_harness_aligns_with_discovered_docs_root`, `onboard_repository_harness_read_only_leaves_external_repo_untouched`) |
| Canonical Docs-Root Scaffolding (`vox-project-scaffold` & `vox-cli`) | `cargo test -p vox-project-scaffold --lib` & `cargo test -p vox-cli --lib commands::init` | PASSED (`exit 0`) | `14 passed; 0 failed` (`scaffold_with_harness_in_existing_docs_repo_aligns_with_canonical_docs_root`) + `1 passed; 0 failed` (`harness_docs_root_aligns_with_canonical_openwiki_discovery`) |
| Hermetic Polyglot Multi-Repo Self-Healing E2E Proof | `cargo test -p vox-cli --test v91_self_healing_openwiki_e2e_proof` | PASSED (`exit 0`) | `1 passed; 0 failed` (`v91_polyglot_external_repo_self_healing_openwiki_e2e_proof` finished in `8.13s`) |
| Axis `OpenWikiHealStudio`, `DocReader`, `MemoryView` & `RepositoryView` Vitest | `pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx src/components/surfaces/DocReader/DocReader.test.tsx src/components/surfaces/Memory/MemoryView.test.tsx src/components/surfaces/Repository/RepositoryView.test.tsx` | PASSED (`exit 0`) | `34 passed; 0 failed` across 4 test files (including `VoxDiagram: FAIL` badge parity, `doc_path` routing, `wiki_heal_scan`/`apply`/`demote`/`reject`, and `0` `VoxDb`/Turso/rusqlite GUI IPC boundary violations) |
| Full-Repo Markdown, Facet & Diagram Lint | `./target/debug/vox-doc-pipeline --lint-only` | PASSED (`exit 0`) | `vox-doc-pipeline lint complete — no hard errors.` |
| Strict Markdown `.vox` Doctest Compilation | `./target/debug/vox ci doctest-md --strict` | PASSED (`exit 0`) | `Doctests OK. Checked 1235 files.` |
| Internal Link Integrity & Retired Symbol Guard | `./target/debug/vox ci check-links` & `./target/debug/vox ci retired-symbol-check` | PASSED (`exit 0`) | `Checked 9650 internal links. PASS All internal links and structures are valid!` + `retired-symbol-check OK` |
| KB BEIR Retrieval Evaluation | `./target/debug/vox kb eval` | PASSED (`exit 0`) | `split=dev queries=76`, `dev/all recall@5=0.5520 recall@10=0.6879 mrr@10=0.6077`, `dev/seed recall@5=0.5986 recall@10=0.7795 mrr@10=0.7015` |
| Zero `docs/wiki/` Silo & Architecture Layer Guard | `test ! -d docs/wiki` & `./target/debug/vox-arch-check` | PASSED (`exit 0`) | `docs/wiki/` absent on Vox; `vox-arch-check` `0` errors |
| Audit Receipt Schema Check | `jq -e '.all_gates_passed == true' contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json` | PASSED (`exit 0`) | `true` |

## Requirement Traceability

- **VERIFY-01:** `crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs` verifies an external polyglot repo (`Rust + TS + Python + Go + SQL`, `docs/guide.md`, zero `docs/src/`, zero `layers.toml`), sibling repo, and `--read-only` upstream repo (`0` writes in checkout), scoped KB isolation (`0` cross-repo leakage), 5-layer OpenWiki synthesis (`docs/openwiki/`), source mutation + sub-page deletion, zero-LLM Tier-1 heal (`llm_calls == 0`), and Tier-2 4-gate NLI prose heal (`30s -> 45s`) over loopback `wiremock` + `vox_actor_runtime::llm` with immediate Tantivy/`VoxDb` search retrieval.
- **VERIFY-02:** `OpenWikiDiffPane.tsx` reads `diagram_check_passed ?? vox_diagram_passed`; `OpenWikiHealStudio.test.tsx`, `DocReader.test.tsx`, `MemoryView.test.tsx`, and `RepositoryView.test.tsx` (`34/34` tests) verify `doc_path` navigation, `Scan & Propose Heals`, proposal lifecycle actions, and strict `VoxDb` IPC boundaries across `crates/vox-gui/`.
- **VERIFY-03:** `vox-doc-pipeline --lint-only` (`0` hard errors), `vox ci doctest-md --strict` (`1,235` files), `vox ci check-links` (`9,650` links), `committed_docs_diagram_fences_are_valid`, and `vox kb eval` (`76` dev queries) pass cleanly.
- **VERIFY-04:** `./target/debug/vox-arch-check` (`0` errors), `toestub --rules skeleton --mode enforce-strict` (`0` issues), `vox ci retired-symbol-check` (`OK`), and `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json` (`all_gates_passed: true`) close Milestone `v9.1`.
