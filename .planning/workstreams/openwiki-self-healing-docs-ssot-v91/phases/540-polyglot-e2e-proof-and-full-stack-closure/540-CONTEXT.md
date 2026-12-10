---
phase: 540-polyglot-e2e-proof-and-full-stack-closure
workstream: openwiki-self-healing-docs-ssot-v91
milestone: v9.1
status: planned
---

# Phase 540 Context: Polyglot External-Repo E2E Proof, Axis Studio Verification & Full-Stack Closure

## Goal

Prove seamless zero-touch multi-repo operation on external polyglot repositories (`Rust + TypeScript + Python + Go + SQL`, zero `docs/src/` or `layers.toml`) in both read-write (`<docs_root>/`) and `--read-only` (`~/.vox/repos/<id>/`) modes (`VERIFY-01`), verify Axis `OpenWikiHealStudio`, `DocReader`, `MemoryView`, and `RepositoryCatalogPanel` end-to-end via Vitest and Playwright (`VERIFY-02`), pass every documentation site, tutorial, doctest, KB eval, and Starlight Playwright gate (`VERIFY-03`), and pass all workspace audit guards plus `/gsd-code-review --fix` to publish `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json` (`VERIFY-04`).

## Remaining Phase 536 Items Folded into Phase 540

- **External repo onboarding & scaffold canonical docs-root alignment:** `vox-repository` (`onboard_repository_harness_with_home` in `catalog.rs`), `vox-project-scaffold/src/lib.rs`, and `vox-cli/src/commands/init.rs` currently hardcode creating `docs/wiki/README.md` even when an external repository already has `docs/src/` or `docs/`. Align onboarding to discover an existing canonical `<docs_root>/` (`docs/src/` -> `docs/wiki/` -> `docs/`) in-place while retaining clean greenfield scaffolding when no `docs/` directory exists yet.
- **Axis `OpenWikiDiffPane.tsx` 4-gate badge parity:** `OpenWikiDiffPane.tsx:55` checks `proposal.gate_report_json?.vox_diagram_passed`, whereas `Tier2GateReport` in `openwiki_heal.rs` serializes `diagram_check_passed`. Support `diagram_check_passed ?? vox_diagram_passed` so all 4 gate badges render accurately in Vitest and Playwright.

## Architectural Decisions

- **D-01 — Hermetic zero-egress E2E polyglot Tier-1 + Tier-2 LLM proof (`VERIFY-01`):** Implement `crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs` onboarding 3 repositories (`poly-ext-rw` with `Rust + TS + Python + Go + SQL` under `docs/`, `poly-sibling` for cross-repo isolation, and `poly-ext-ro` in `--read-only` mode), driving live `vox_actor_runtime::llm` against an in-process local `wiremock` OpenAI-compatible server (blocking external paid egress!) to prove: onboarding -> scoped KB auto-index -> 5-layer in-place AST living docs -> multi-language signature/line/behavior mutation -> Tier-1 zero-LLM anchor heal + Tier-2 4-gate NLI section prose heal -> immediate KB retrieval update -> `0` cross-repo result leakage.
- **D-02 — Axis Studio Vitest + Playwright & zero-DB-leak verification (`VERIFY-02`):** Add `OpenWikiHealStudio.test.tsx` and Playwright `e2e/openwiki-self-heal-studio.spec.ts` verifying `OpenWikiHealStudio` (`doc_path` routing, `Scan & Propose Heals`, 4-gate badges, `Apply Patch` / `Edit` / `Demote to Legacy` / `Reject`), `DocReader`, `MemoryView`, and `RepositoryCatalogPanel` with a static source scan asserting `0` direct `VoxDb` / `turso` / `rusqlite` imports inside `crates/vox-gui/`.
- **D-03 — Full Starlight, tutorial, doctest & BEIR KB evaluation gate closure (`VERIFY-03`):** Run `tutorial-verify.vox`, `vox-doc-pipeline --lint-only`, `vox ci doctest-md --strict`, `vox kb eval`, `pnpm --dir docs-astro build`, `node --test`, and Playwright `docs-astro/tests/build-output` against the finalized `docs/src/` corpus.
- **D-04 — Workspace audit umbrella, `/gsd-code-review --fix` & signed JSON proof (`VERIFY-04`):** Run `vox audit arch`, `vox audit code`, `vox audit docs --check-drift`, `vox ci ssot-drift`, resolve any code-review findings, and write `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json`.

## Constraints & Invariants

- **Paid-LLM Egress Safety (`vox-tests-can-reach-paid-llm`):** Automated Rust tests in `v91_self_healing_openwiki_e2e_proof.rs` must bind `LlmConfig` to the local `wiremock` URI (`127.0.0.1:<ephemeral>`) and never spend real Clavis API keys during `cargo test`.
- **Zero Mocks in Production GUI Bundles & Zero `VoxDb` IPC Leaks:** `vox-gui` communicates solely over `voxTransport` IPC -> `vox-orchestrator-d`.
