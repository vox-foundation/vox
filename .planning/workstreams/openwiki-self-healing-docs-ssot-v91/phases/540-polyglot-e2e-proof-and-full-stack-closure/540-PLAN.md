---
phase: 540-polyglot-e2e-proof-and-full-stack-closure
plan: 01
type: execute
wave: 1
depends_on:
  - 539-vox-corpus-truth-sweep-and-wiki-bootstrap
files_modified:
  - crates/vox-repository/src/repo_catalog/catalog.rs
  - crates/vox-repository/src/repo_catalog/tests.rs
  - crates/vox-project-scaffold/src/lib.rs
  - crates/vox-cli/src/commands/init.rs
  - crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiDiffPane.tsx
  - crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx
  - crates/vox-gui/ui/src/components/surfaces/Memory/MemoryView.test.tsx
  - crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.test.tsx
  - crates/vox-gui/ui/e2e/openwiki-self-heal-studio.spec.ts
  - contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json
  - .planning/workstreams/openwiki-self-healing-docs-ssot-v91/STATE.md
  - .planning/workstreams/openwiki-self-healing-docs-ssot-v91/ROADMAP.md
  - .planning/workstreams/openwiki-self-healing-docs-ssot-v91/REQUIREMENTS.md
autonomous: true
requirements:
  - VERIFY-01
  - VERIFY-02
  - VERIFY-03
  - VERIFY-04
must_haves:
  truths:
    - "External polyglot repos (Rust + TS + Python + Go + SQL, zero docs/src/ or layers.toml) onboard in both read-write (<docs_root>/) and --read-only (~/.vox/repos/<id>/) modes, auto-index into isolated Tantivy/VoxDb shards with 0 cross-repo leakage, build 5-layer living docs, and pass Tier-1 + Tier-2 4-gate LLM self-healing with immediate KB retrieval updates."
    - "Axis OpenWikiHealStudio (including Scan & Propose Heals and doc_path navigation), DocReader, MemoryView, and RepositoryCatalogPanel pass Vitest and Playwright verification with 0 production fallback mocks and 0 VoxDb IPC boundary leaks."
    - "tutorial-verify.vox, vox-doc-pipeline --lint-only, vox ci doctest-md --strict, vox kb eval, pnpm --dir docs-astro build, node:test, and Playwright tests/build-output all pass with 0 broken links or vox-diagram errors."
    - "vox audit arch, vox audit code, vox audit docs --check-drift, vox ci ssot-drift, and code review pass cleanly and emit contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json."
  artifacts:
    - path: "crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs"
      provides: "End-to-end polyglot RW + --read-only onboarding, KB isolation, Tier-1 AST heal, and Tier-2 4-gate LLM NLI prose heal proof"
    - path: "crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx"
      provides: "Vitest coverage for Scan & Propose Heals, doc_path routing, 4-gate badges, and VoxDb IPC boundary check"
    - path: "crates/vox-gui/ui/e2e/openwiki-self-heal-studio.spec.ts"
      provides: "Playwright E2E verification across OpenWikiHealStudio, DocReader, MemoryView, and RepositoryCatalogPanel"
    - path: "contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json"
      provides: "Machine-readable Milestone v9.1 full-stack verification & audit closure receipt"
  key_links:
    - from: "crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs"
      to: "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs"
      via: "heal_tier1_deterministic + synthesize_section_scoped_prose_heal + stage_verified_prose_heal_proposal"
    - from: "crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiDiffPane.tsx"
      to: "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs"
      via: "diagram_check_passed ?? vox_diagram_passed 4-gate badge parity"
---

# Phase 540 Plan 01: Polyglot External-Repo E2E Proof, Axis Studio Verification & Full-Stack Closure

<objective>
Close Milestone `v9.1` (`VERIFY-01..04`) across two parallel implementation lanes (`Wave 1`: Rust external polyglot E2E proof vs TypeScript Axis Studio Vitest/Playwright verification) followed by sequential full-site and workspace audit closure (`Wave 2`).
</objective>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1 [PARALLEL-SAFE] [Wave 1 / Lane A]: Align external repo onboarding with canonical <docs_root>/ & build v91_self_healing_openwiki_e2e_proof (D-01)</name>
  <files>crates/vox-repository/src/repo_catalog/catalog.rs, crates/vox-repository/src/repo_catalog/tests.rs, crates/vox-project-scaffold/src/lib.rs, crates/vox-cli/src/commands/init.rs, crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs</files>
  <action>
    1. **RED:** Add a test in `crates/vox-repository/src/repo_catalog/tests.rs` asserting that onboarding an existing repo with `docs/src/` or `docs/` (`docs/README.md`) points `VOX.md` / `AGENTS.md` / `.well-known/llms.txt` at the discovered canonical docs root (`docs/src/openwiki/README.md` or `docs/openwiki/README.md`) instead of creating a parallel `docs/wiki/` folder, while greenfield repos with no `docs/` folder continue to scaffold cleanly without breaking `v79_polyglot_flywheel_proof`. Write `crates/vox-cli/tests/v91_self_healing_openwiki_e2e_proof.rs` testing:
       - External polyglot RW repo (`Rust + TS + Python + Go + SQL`, `docs/guide.md`, zero `docs/src/`, zero `layers.toml`), sibling repo (`sibling_secret_token`), and `--read-only` upstream repo (`zero` writes inside checkout);
       - Scoped KB auto-index (`ensure_kb_indexed_for_repo`) + strict `0` cross-repo leakage on `repo_local` search;
       - In-place 5-layer OpenWiki build (`docs/openwiki/`) verifying AST multi-line spans across all 4 languages;
       - Source mutation (inserting 15 lines above Rust/TS/Python/Go symbols, adding a required parameter + changing numeric timeout `30` -> `45` in source, and deleting a module sub-page group);
       - Tier-1 heal (`heal_tier1_deterministic`) repairing `#Lstart-Lend` anchors + auto-fences + pruning the deleted sub-page with `llm_calls == 0`;
       - Tier-2 4-gate NLI verification & section-scoped prose heal via a local `wiremock` OpenAI-compatible chat endpoint plugged into `LlmConfig` (`vox_actor_runtime::llm`, zero external network egress), asserting `Drifted` detection -> 4-gate + citation-justified numeric (`30` -> `45`) section diff staged in `kb_heal_proposals` -> `apply_staged_heal_proposal` -> incremental KB reindex -> immediate Tantivy/VoxDb search hit on the healed `45`s prose claim.
       Run `timeout 900s cargo test -p vox-repository` and `timeout 900s cargo test -p vox-cli --test v91_self_healing_openwiki_e2e_proof` to observe RED failure.
    2. **GREEN:** Update canonical docs-root detection in `crates/vox-repository/src/repo_catalog/catalog.rs`, `crates/vox-project-scaffold/src/lib.rs`, and `crates/vox-cli/src/commands/init.rs`, and complete `v91_self_healing_openwiki_e2e_proof.rs`.
    3. Format all touched `.rs` files with `rustfmt --edition 2024`.
  </action>
  <verify>`timeout 900s cargo test -p vox-repository`, `timeout 900s cargo test -p vox-project-scaffold`, `timeout 900s cargo test -p vox-cli --test v79_polyglot_flywheel_proof`, and `timeout 900s cargo test -p vox-cli --test v91_self_healing_openwiki_e2e_proof` all pass.</verify>
</task>

<task type="auto" tdd="true">
  <name>Task 2 [PARALLEL-SAFE] [Wave 1 / Lane B]: Verify Axis OpenWikiHealStudio, DocReader, MemoryView & RepositoryCatalogPanel via Vitest & Playwright (D-02)</name>
  <files>crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiDiffPane.tsx, crates/vox-gui/ui/src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx, crates/vox-gui/ui/src/components/surfaces/Memory/MemoryView.test.tsx, crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.test.tsx, crates/vox-gui/ui/e2e/openwiki-self-heal-studio.spec.ts</files>
  <action>
    1. **RED:** Write `OpenWikiHealStudio.test.tsx` asserting:
       - `OpenWikiDiffPane` renders `VoxDiagram: FAIL` when `gate_report_json.diagram_check_passed === false` (currently fails because `OpenWikiDiffPane.tsx` only reads `vox_diagram_passed`);
       - `OpenWikiHealStudio` routes page tile clicks via `pg.doc_path`, triggers `wiki_heal_scan` from `Scan & Propose Heals`, renders side-by-side unified diff columns, and invokes `wiki_heal_apply`, `wiki_heal_demote` (with `superseded_by`), and `wiki_heal_reject`;
       - Static IPC boundary check over `crates/vox-gui/src/` and `crates/vox-gui/ui/src/` confirms `0` direct `VoxDb::open`, `turso::`, or `rusqlite` opens in GUI frontend/shell code.
       Run `timeout 300s pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx` and observe RED failure on `diagram_check_passed`.
    2. **GREEN:** Update `OpenWikiDiffPane.tsx` to read `proposal.gate_report_json?.diagram_check_passed ?? proposal.gate_report_json?.vox_diagram_passed`, expand multi-repo KB scope & switching assertions in `MemoryView.test.tsx` and `RepositoryView.test.tsx`, and add Playwright E2E spec `crates/vox-gui/ui/e2e/openwiki-self-heal-studio.spec.ts` covering `RepositoryCatalogPanel` -> `MemoryView` -> `DocReader` -> `OpenWikiHealStudio`.
  </action>
  <verify>`timeout 300s pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/DocReader/OpenWikiHealStudio.test.tsx src/components/surfaces/DocReader/DocReader.test.tsx src/components/surfaces/Memory/MemoryView.test.tsx src/components/surfaces/Repository/RepositoryView.test.tsx` and `timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/openwiki-self-heal-studio.spec.ts` pass.</verify>
</task>

<task type="auto">
  <name>Task 3 [SEQUENTIAL] [Wave 2 / Lane A]: Run Starlight Build, Tutorial Verify, Doctest-MD, KB Eval & Build-Output Playwright Gates (D-03)</name>
  <files>docs-astro/src/utils/links-validator-exclude.mjs</files>
  <action>
    Execute every documentation site and retrieval verification gate sequentially (fixing any exposed broken link in the source doc rather than adding suppressions unless an intentional non-page route requires config):
    1. `timeout 600s cargo run -p vox-doc-pipeline -- --lint-only`
    2. `timeout 600s ./target/debug/vox ci doctest-md --strict`
    3. `timeout 600s ./target/debug/vox run scripts/docs/tutorial-verify.vox`
    4. `timeout 600s ./target/debug/vox kb eval`
    5. `timeout 600s pnpm --dir docs-astro build`
    6. `timeout 300s pnpm --dir docs-astro test` (runs `node --test`)
    7. `timeout 600s pnpm --dir docs-astro exec playwright test tests/build-output`
  </action>
  <verify>All 7 documentation, tutorial, doctest, KB BEIR eval, Starlight build, `node:test`, and Playwright `tests/build-output` commands exit 0 with 0 broken links and 0 `vox-diagram` errors.</verify>
</task>

<task type="auto">
  <name>Task 4 [SEQUENTIAL] [Wave 2 / Lane B]: Run Workspace Audit Umbrella, Code-Review Fix Sweep & Publish v9.1 Audit Proof (D-04)</name>
  <files>contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json, .planning/workstreams/openwiki-self-healing-docs-ssot-v91/STATE.md, .planning/workstreams/openwiki-self-healing-docs-ssot-v91/ROADMAP.md, .planning/workstreams/openwiki-self-healing-docs-ssot-v91/REQUIREMENTS.md</files>
  <action>
    1. Run all workspace architectural, source-policy, drift, and SSOT gates:
       - `timeout 600s ./target/debug/vox audit arch`
       - `timeout 600s ./target/debug/vox audit code`
       - `timeout 600s ./target/debug/vox audit docs --check-drift`
       - `timeout 900s ./target/debug/vox ci ssot-drift`
    2. Perform the `/gsd-code-review --fix` review sweep across all files touched in Phases 534–540 (verifying `0` new dependencies in `Cargo.lock` / `package.json`, `0` TOESTUB / `llm_provider_call` findings, `0` hardcoded vendor URLs, and `0` `docs/wiki/` directory on Vox) and fix any identified defect with targeted tests.
    3. Write `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json` summarizing gate statuses, golden drift benchmark metrics (`scored >= 50`, `precision >= 0.80`, `false_positive_rate <= 0.10`), Vox corpus deficit counts (`baseline: 0`, `corpus_ratchet: 0`, `open_findings: 0`), KB BEIR eval metrics, and polyglot E2E proof results.
    4. Mark Phases `536–540` and all 28 requirements complete in `ROADMAP.md`, `REQUIREMENTS.md`, and `STATE.md`.
  </action>
  <verify>`./target/debug/vox audit arch`, `./target/debug/vox audit code`, `./target/debug/vox audit docs --check-drift`, and `./target/debug/vox ci ssot-drift` all exit 0, and `jq -e '.all_gates_passed == true' contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json` succeeds.</verify>
</task>

</tasks>
