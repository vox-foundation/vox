---
phase: 539-vox-corpus-truth-sweep-and-wiki-bootstrap
plan: 01
type: execute
wave: 1
depends_on:
  - 538-autonomous-ci-workflows-and-staleness-lifecycle
files_modified:
  - crates/vox-doc-pipeline/src/claims/extractor.rs
  - AGENTS.md
  - README.md
  - docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx
  - docs/src/explanation/expl-architecture.md
  - docs/src/explanation/expl-compiler-lowering.md
  - docs/src/reference/mens-training.md
  - docs/src/reference/mens-serving-ssot.md
  - docs/src/reference/cli.md
  - docs/src/reference/oratio-speech.md
  - docs/src/reference/codex-http-api.md
  - docs/src/reference/populi.md
  - docs/src/adr/001-burn-backend-selection.md
  - docs/src/adr/004-codex-arca-turso-ssot.md
  - docs/src/adr/006-mens-full-graph-qlora-qlora-rs.md
  - docs/src/adr/007-qlora-rs-multi-layer-training-api.md
  - docs/src/adr/015-vox-docker-oci-portability-ssot.md
  - docs/src/adr/024-dashboard-axum-spa.md
  - docs/src/adr/037-tauri-convergence.md
  - docs/src/adr/048-interpreter-is-the-execution-and-sandbox-tier.md
  - docs/src/adr/index.md
  - docs/src/architecture/docs-system-ssot.md
  - docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md
  - docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md
  - contracts/documentation/kb-facet-backlog.v1.yaml
  - contracts/reports/docs-freshness/baseline.v1.json
  - contracts/reports/docs-freshness/corpus-ratchet.v1.json
  - contracts/reports/docs-freshness/ledger.v1.json
  - contracts/reports/docs-freshness/findings.v1.json
  - contracts/reports/docs-freshness/metrics.v1.json
  - docs/agents/doc-inventory.json
autonomous: true
requirements:
  - CORPUS-01
  - CORPUS-02
  - CORPUS-03
  - CORPUS-04
must_haves:
  truths:
    - "Flagship docs (tut-knowledgebase-and-openwiki.mdx, expl-architecture.md, expl-compiler-lowering.md, mens-training.md, mens-serving-ssot.md, cli.md, oratio-speech.md, codex-http-api.md, populi.md, AGENTS.md, docs-system-ssot.md) contain 0 phantom crates, retired commands, mock pipeline claims, or docs/wiki/ Vox split-brain dogma."
    - "In-place living OpenWiki pages and auto-fences (subsystems/*.generated.md, api/*.generated.md, docs/src/openwiki/**) exist inside docs/src/ with zero docs/wiki/ directory on Vox and pass vox-doc-pipeline --lint-only and docs_orphan_pages."
    - "Superseded ADRs (001, 004, 006, 007, 015, 024, 037, and historical siblings) carry status: legacy|deprecated + superseded_by, and archived plans carry status: archived, training_eligible: false, and archived_date."
    - "vox kb reindex succeeds and baseline.v1.json + corpus-ratchet.v1.json + findings.v1.json yield 0 unsuppressed deficits across all status: current pages."
  artifacts:
    - path: "docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx"
      provides: "Accurate in-place docs/src/ living OpenWiki tutorial matching shipped CLI/MCP/GUI"
    - path: "docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md"
      provides: "Synced Architecture SSOT linking docs/src/openwiki/README.md and 4-gate NLI self-healing"
    - path: "contracts/reports/docs-freshness/corpus-ratchet.v1.json"
      provides: "Tightened zero-deficit corpus ratchet across all status: current docs"
  key_links:
    - from: "docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md"
      to: "docs/src/openwiki/README.md"
      via: "Inbound markdown link satisfying docs_orphan_pages"
    - from: "crates/vox-cli-research/src/audit.rs"
      to: "contracts/reports/docs-freshness/{ledger,findings,metrics,corpus-ratchet}.v1.json"
      via: "vox audit docs --update-ledger --write-findings --tighten-baseline"
---

# Phase 539 Plan 01: Vox `docs/src/` (`voxlang.org`) Truth Sweep, Living Docs Enrichment & Superseded Doc Remediation

<objective>
Remediate Vox's documentation corpus across 4 strictly disjoint parallel directory lanes (`Wave 1`: Lanes A–D, preceded by a surgical prohibition-role fix in `extractor.rs` inside Lane A), then materialize in-place `docs/src/` OpenWiki pages, run live `vox kb reindex`, and lock `baseline.v1.json` + `corpus-ratchet.v1.json` at `0` `status: "current"` deficits (`Wave 2`).
</objective>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1 [PARALLEL-SAFE] [Wave 1 / Lane A]: Refine negative-prohibition & SKILL metadata extraction and remediate Tutorials, Explanations & Root Guides (D-01, D-02)</name>
  <files>crates/vox-doc-pipeline/src/claims/extractor.rs, AGENTS.md, README.md, docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx, docs/src/explanation/expl-architecture.md, docs/src/explanation/expl-compiler-lowering.md, docs/src/explanation/</files>
  <action>
    1. **RED -> GREEN (`extractor.rs`):** Add unit tests in `crates/vox-doc-pipeline/src/claims/extractor.rs` proving that lines expressing explicit negative prohibitions (`"Do not create or edit docs/src/SUMMARY.md"`, `"retired"`, `"was deleted"`, `"never create"`) and `SKILL.md` frontmatter `vox-*` metadata key examples (`vox-id`, `vox-category`, `vox-tools`, `vox-permissions`) extract as `MentionRole::Mentions` rather than false-positive `Prescribes` deficits, while positive claims (`"See docs/src/missing.md"`, `"Use crate vox-codex"`) stay `Prescribes`. Implement in `extractor.rs` and format with `rustfmt --edition 2024`.
    2. Remediate `docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx` (`CORPUS-01`): align on in-place `docs/src/` (`voxlang.org`) living docs (zero `docs/wiki/` on Vox), accurate `vox audit docs --verify-llm` / `--self-heal-plan` / `Scan & Propose Heals` behavior, and valid code/CLI citations.
    3. Remediate `docs/src/explanation/expl-architecture.md`, `docs/src/explanation/expl-compiler-lowering.md`, and remaining `status: "current"` files under `docs/src/explanation/`: replace retired `vox-codegen-rust`, `vox-compiler::codegen_rust`, and Burn `model_final.bin` claims with shipped `vox-ast`, `vox-codegen`, `vox-codegen-ts`, `vox-rn-codegen`, and Candle + `qlora-rs` (`vox-populi`), and fix contiguous compiler lowering stage numbering.
    4. Remediate `AGENTS.md` and `README.md` deficits (updating `32` -> `33` `SURFACE_REGISTRY` surfaces to match `crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts`, fixing stale path/command mentions while preserving every anchor required by `contracts/documentation/overlay-claims.v1.yaml`).
  </action>
  <verify>`timeout 900s cargo test -p vox-doc-pipeline --lib extractor` and `timeout 600s cargo run -p vox-doc-pipeline -- --lint-only --paths tutorials/tut-knowledgebase-and-openwiki.mdx explanation/expl-architecture.md explanation/expl-compiler-lowering.md` pass with 0 errors.</verify>
</task>

<task type="auto">
  <name>Task 2 [PARALLEL-SAFE] [Wave 1 / Lane B]: Remediate Reference & How-To corpus untruths (D-02)</name>
  <files>docs/src/reference/mens-training.md, docs/src/reference/mens-serving-ssot.md, docs/src/reference/cli.md, docs/src/reference/oratio-speech.md, docs/src/reference/codex-http-api.md, docs/src/reference/populi.md, docs/src/reference/, docs/src/how-to/</files>
  <action>
    1. Never touch any `*.generated.md` file or `docs/src/reference/changelog.md`.
    2. Remediate flagship reference pages (`CORPUS-01`):
       - `mens-training.md` & `mens-serving-ssot.md`: remove active-lane claims for deleted Burn 0.19 / `wgpu` / `burn_hf_load.rs` / `vox-schola serve` / `scripts/check_cuda_feature_builds.sh`, and update `--lora-exclude-lm-head` to reflect shipped support in `vox-populi` / Candle `qlora-rs`;
       - `cli.md`: remove retired `vox pm`, `vox codex`, `vox oratio`, and `commands::schola` references in favor of `contracts/cli/command-registry.yaml` commands;
       - `oratio-speech.md`, `codex-http-api.md`, `populi.md`: replace retired `vox-oratio`, `vox-codex`, `vox-arca`, `vox-dei` crate names with `vox-speech`, `vox-db`, `vox-orchestrator`, `vox-populi`.
    3. Sweep all remaining `status: "current"` pages in `docs/src/reference/` and `docs/src/how-to/` flagged in `contracts/reports/docs-freshness/corpus-ratchet.v1.json` (using `vox audit docs --heal-retired --apply --paths ...` for exact crate renames plus targeted prose fixes for missing paths/commands, or `status: "legacy"` + `superseded_by` on genuinely retired migration notes like `migration-0.5-to-0.6.md` / `shipped-v0.4.md`).
  </action>
  <verify>`timeout 600s cargo run -p vox-doc-pipeline -- --lint-only --paths reference/mens-training.md reference/mens-serving-ssot.md reference/cli.md reference/oratio-speech.md reference/codex-http-api.md reference/populi.md` passes and `vox audit docs --paths docs/src/reference docs/src/how-to` reports 0 actionable deficits on `status: "current"` pages.</verify>
</task>

<task type="auto">
  <name>Task 3 [PARALLEL-SAFE] [Wave 1 / Lane C]: Triage Superseded ADRs and remediate Contributors, CI, Operations & Community docs (D-02, D-03)</name>
  <files>docs/src/adr/, docs/src/contributors/, docs/src/ci/, docs/src/operations/, docs/src/community/</files>
  <action>
    1. Audit `docs/src/adr/*.md` (`CORPUS-03`):
       - Set explicit `status: "legacy"` or `status: "deprecated"`, `superseded_by: "<canonical_adr_or_ssot>"`, and `training_eligible: false` in YAML frontmatter (without rewriting historical decision prose) on superseded ADRs: `001-burn-backend-selection.md` (`superseded_by: "docs/src/adr/006-mens-full-graph-qlora-qlora-rs.md"`), `004-codex-arca-turso-ssot.md` (`status: "legacy"`, `superseded_by: "docs/src/reference/env-vars.md"`), `006`, `007`, `015`, `024-dashboard-axum-spa.md` (`superseded_by: "docs/src/adr/045-tauri-gui-replaces-axum-dashboard.md"`), `037-tauri-convergence.md` (`superseded_by: "docs/src/adr/045-tauri-gui-replaces-axum-dashboard.md"`), and any remaining un-statused historical ADRs citing retired pre-reorg crates.
       - For active `status: "current"` ADRs (including `048-interpreter-is-the-execution-and-sandbox-tier.md` and `index.md` / `README.md`), update any broken link or stale path reference so they resolve cleanly.
    2. Remediate all active `status: "current"` deficits across `docs/src/contributors/`, `docs/src/ci/`, `docs/src/operations/`, and `docs/src/community/` (updating stale file/command references to current `crates/` and `vox ci` paths, or marking superseded dated handoff notes `status: "legacy"` with `superseded_by`).
  </action>
  <verify>`timeout 600s cargo run -p vox-doc-pipeline -- --lint-only --paths adr/index.md adr/001-burn-backend-selection.md adr/004-codex-arca-turso-ssot.md adr/048-interpreter-is-the-execution-and-sandbox-tier.md` passes and `vox audit docs --paths docs/src/adr docs/src/contributors docs/src/ci docs/src/operations docs/src/community` reports 0 actionable deficits.</verify>
</task>

<task type="auto">
  <name>Task 4 [PARALLEL-SAFE] [Wave 1 / Lane D]: Triage docs/src/architecture/ SSOTs vs Historical Plans/Archive & Sync Core Docs SSOTs (D-02, D-03)</name>
  <files>docs/src/architecture/, docs/src/archive/, docs-astro/public/_redirects</files>
  <action>
    1. Do NOT edit `docs/src/architecture/subsystems/*.generated.md` or `docs/src/architecture/layers.toml`.
    2. Sync `docs/src/architecture/docs-system-ssot.md` (preserving all `<!-- gate: ... -->` and `<!-- gap: ... -->` markers enforced by `docs_system_parity.rs`), `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md`, and `docs/src/architecture/self-healing-openwiki-and-docs-reality-findings-2026.md` with the shipped v9.1 architecture (`CORPUS-01`, `CORPUS-03`).
    3. Triage the remaining deficits in `docs/src/architecture/`:
       - Move obsolete point-in-time sprint/migration plan snapshots with zero active operational authority into `docs/src/archive/` (setting `status: "archived"`, `training_eligible: false`, and `archived_date: "2026-12-09"` as enforced by `check_archival_pipeline` in `docs.rs`, updating any inbound links in `docs/src/`, and appending 301 redirect rules to `docs-astro/public/_redirects` where appropriate);
       - Set accurate `status: "research"`, `status: "roadmap"`, or `status: "legacy"` (+ `superseded_by`) on point-in-time research/findings/roadmap pages that were mistakenly stamped `status: "current"`;
       - Fix every broken path, command, symbol, or retired crate reference in all genuine `status: "current"` Architecture SSOTs (`*-ssot*.md`, `where-things-live.md`, `telemetry-trust-ssot.md`, etc.).
  </action>
  <verify>`timeout 600s cargo run -p vox-doc-pipeline -- --lint-only --paths architecture/docs-system-ssot.md architecture/openwiki-self-healing-docs-ssot-2026.md architecture/self-healing-openwiki-and-docs-reality-findings-2026.md` passes and `vox audit docs --paths docs/src/architecture` reports 0 actionable deficits on `status: "current"` pages.</verify>
</task>

<task type="auto">
  <name>Task 5 [SEQUENTIAL] [Wave 2 / Lane A]: Materialize In-Place Living OpenWiki Sections in docs/src/ & Verify Zero docs/wiki/ Silo (D-04)</name>
  <files>docs/src/architecture/subsystems/, docs/src/api/, docs/src/openwiki/, docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md</files>
  <action>
    1. Build `vox-cli` (`timeout 900s cargo build -p vox-cli`) and run:
       - `./target/debug/vox ci crate-api-sync --write`
       - `./target/debug/vox ci wiki-sync --write`
       - `./target/debug/vox ci wiki-sync --polyglot --write --heal`
    2. Verify `test ! -d docs/wiki` (confirming zero separate `docs/wiki/` folder exists on Vox) and verify `docs/src/openwiki/README.md` + all 5 layer hubs + per-module sub-pages exist under `docs/src/openwiki/` with deterministic `<!-- openwiki:auto:start -->` fences.
    3. Ensure `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md` links to `../openwiki/README.md` (and `docs/src/openwiki/README.md` links to its 5 layer pages, which link to every `<stem>/<slug>.md` sub-page) so `docs_orphan_pages` and `check-links` report 0 orphans and 0 broken links.
    4. Run `timeout 600s cargo run -p vox-doc-pipeline -- --lint-only` across the full `docs/src/` tree.
  </action>
  <verify>`test ! -d docs/wiki`, `timeout 600s cargo run -p vox-doc-pipeline -- --lint-only`, and `./target/debug/vox ci check-links` all exit 0.</verify>
</task>

<task type="auto">
  <name>Task 6 [SEQUENTIAL] [Wave 2 / Lane B]: Live vox kb reindex & Tighten All Freshness Ratchets to Zero Current Deficits (D-05)</name>
  <files>contracts/reports/docs-freshness/baseline.v1.json, contracts/reports/docs-freshness/corpus-ratchet.v1.json, contracts/reports/docs-freshness/ledger.v1.json, contracts/reports/docs-freshness/findings.v1.json, contracts/reports/docs-freshness/metrics.v1.json, contracts/documentation/kb-facet-backlog.v1.yaml, docs/agents/doc-inventory.json</files>
  <action>
    1. Run `./target/debug/vox ci doc-inventory generate` to sync `docs/agents/doc-inventory.json`.
    2. Shrink `contracts/documentation/kb-facet-backlog.v1.yaml` (removing archived/fixed entries only; verify `git diff` adds 0 new backlog rows).
    3. Run `./target/debug/vox kb reindex` and `./target/debug/vox kb status`, confirming `indexed: true` and `consistent: true` across Vox's `docs/src/` corpus.
    4. Run `./target/debug/vox audit docs --update-ledger --write-findings --tighten-baseline` and `./target/debug/vox audit docs --check-drift`.
    5. Verify via `jq`:
       - `jq '.deficits | length' contracts/reports/docs-freshness/baseline.v1.json` equals `0`;
       - `jq '.deficits | length' contracts/reports/docs-freshness/corpus-ratchet.v1.json` equals `0`;
       - `jq '.findings_open' contracts/reports/docs-freshness/metrics.v1.json` equals `0`.
  </action>
  <verify>`./target/debug/vox audit docs --check-drift`, `./target/debug/vox kb status`, and `./target/debug/vox ci retired-symbol-check` pass with 0 open deficits on `status: "current"` pages.</verify>
</task>

</tasks>
